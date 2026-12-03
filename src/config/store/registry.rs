use crate::{config::prelude::*, log_debug, log_info, log_warn};
use anyhow::{Context, bail};
use fs2::FileExt;
use serde::{Deserialize, Serialize};
use std::fs::OpenOptions;
use std::io::{Read, Write};
use std::path::PathBuf;
use thiserror::Error;
use transaction::prelude::*;

#[allow(dead_code)]
type RegistryTx<'a, T> = Box<dyn Transaction<Ctx = Registry, Item = T, Err = RegistryError> + 'a>;

/// Errors raised while reading, parsing, or writing the registry file.
#[derive(Error, Debug)]
pub enum RegistryError {
    /// Underlying filesystem error.
    #[error("failed to read/write registry file")]
    Io(#[from] std::io::Error),

    /// JSON (de)serialization error.
    #[error("registry file is corrupted or has invalid format")]
    Serde(#[from] serde_json::Error),

    /// Arbitrary error message.
    #[allow(dead_code)]
    #[error("{0}")]
    Custom(String),

    /// Registry file contents could not be parsed as valid JSON.
    #[error("registry is corrupted")]
    Corrupted {
        #[source]
        source: serde_json::Error,
    },
}

/// Persistent store of configured remotes and sync paths.
///
/// Backed by a JSON file (`registry.json` by default). Reads take an exclusive
/// advisory file lock (via `fs2`); mutations should go through [`Registry::tx`]
/// so a failed save rolls the in-memory state back to its prior value.
///
/// `registry_path` is runtime-only and never serialized.
#[derive(Debug, Clone, Deserialize, Serialize, Default)]
pub struct Registry {
    /// Path of the backing JSON file (not serialized).
    #[serde(skip)]
    pub registry_path: PathBuf,

    /// Configured remotes.
    #[serde(default)]
    pub remotes: Vec<Remote>,

    /// Configured sync paths.
    #[serde(default)]
    pub paths: Vec<PathConfig>,
}

impl Registry {
    /// Loads the registry from `registry_path`, creating an empty one if the
    /// file is missing or blank.
    ///
    /// # Errors
    /// Returns [`RegistryError::Corrupted`] if the file exists but is not valid
    /// registry JSON, or an I/O error if it cannot be opened/read.
    pub fn load(registry_path: &PathBuf) -> anyhow::Result<Self> {
        let mut file = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(registry_path)
            .context("failed to open registry file")?;

        file.lock_exclusive()
            .context("failed to acquire lock on registry")?;

        let mut contents = String::new();
        file.read_to_string(&mut contents)
            .context("failed to read registry contents")?;

        fs2::FileExt::unlock(&file).context("failed to release lock on registry")?;

        if contents.trim().is_empty() {
            log_warn!(
                "registry file is empty, creating new one at: {}",
                registry_path.display()
            );

            let mut registry = Registry {
                registry_path: registry_path.clone(),
                remotes: vec![],
                paths: vec![],
            };

            registry.save().context("failed to save new registry")?;

            return Ok(registry);
        }

        match serde_json::from_str::<Registry>(&contents) {
            Ok(mut loaded) => {
                loaded.registry_path = registry_path.clone();
                log_debug!("file loaded");
                Ok(loaded)
            }
            Err(err) => {
                bail!(RegistryError::Corrupted { source: err })
            }
        }
    }

    /// Checks the invariants a hand-edited registry must keep: ids are unique
    /// and every path points at a remote that exists.
    ///
    /// # Errors
    /// Returns an error naming the first problem found.
    pub fn validate(&self) -> anyhow::Result<()> {
        for (i, remote) in self.remotes.iter().enumerate() {
            if self.remotes[..i].iter().any(|r| r.id == remote.id) {
                bail!("remote id '{}' is used more than once", remote.id);
            }
        }

        for (i, path) in self.paths.iter().enumerate() {
            if self.paths[..i].iter().any(|p| p.id == path.id) {
                bail!("path id '{}' is used more than once", path.id);
            }

            if !self.remotes.iter().any(|r| r.id == path.remote_id) {
                bail!(
                    "path '{}' points at remote id '{}', which does not exist",
                    path.id,
                    path.remote_id
                );
            }
        }

        Ok(())
    }

    /// The path, other than `except`, whose remote directory is the same as
    /// `remote_path` on `remote_id`, holds it, or is held by it.
    ///
    /// A remote directory has one owner: two paths in the same one overwrite
    /// each other's marker and objects. Not part of [`validate`](Self::validate),
    /// so a registry saved before this rule still loads.
    pub fn overlapping(
        &self,
        remote_id: &str,
        remote_path: &str,
        except: Option<&str>,
    ) -> Option<&PathConfig> {
        self.paths.iter().find(|other| {
            other.remote_id == remote_id
                && Some(other.id.as_str()) != except
                && remote_paths_overlap(&other.remote_path, remote_path)
        })
    }

    /// Fails naming the path that already owns an overlapping remote directory.
    ///
    /// # Errors
    /// Returns an error when [`overlapping`](Self::overlapping) finds one.
    pub fn ensure_free_remote_path(
        &self,
        remote_id: &str,
        remote_path: &str,
        except: Option<&str>,
    ) -> anyhow::Result<()> {
        match self.overlapping(remote_id, remote_path, except) {
            Some(other) => bail!(
                "remote path '{}' overlaps with path {} ({} -> {}): a remote directory \
                 belongs to a single path",
                remote_path,
                other.id,
                other.local_path,
                other.remote_path
            ),
            None => Ok(()),
        }
    }

    /// Runs `function` against a mutable registry and persists the result.
    ///
    /// If saving fails, the in-memory state is restored to the snapshot taken
    /// before `function` ran, so a failed write leaves the registry unchanged.
    #[allow(dead_code)]
    pub fn tx<F, T>(&mut self, function: F) -> anyhow::Result<()>
    where
        F: FnOnce(&mut Registry) -> T,
    {
        log_debug!("executing transaction in registry file");

        let backup = self.clone();

        function(self);

        match self.save() {
            Ok(_) => {}
            Err(_err) => {
                *self = backup;
            }
        }

        Ok(())
    }

    fn save(&mut self) -> anyhow::Result<()> {
        let mut file = OpenOptions::new()
            .write(true)
            .truncate(true)
            .open(&self.registry_path)
            .context("failed to open registry file")?;

        file.lock_exclusive()
            .context("failed to acquire lock on registry")?;

        let contents = serde_json::to_string_pretty(&self).context("failed to parse contents")?;

        fs2::FileExt::unlock(&file).context("failed to release lock on registry")?;

        log_info!("saving file");

        file.write_all(contents.as_bytes())
            .context("failed to write contents to file")?;

        Ok(())
    }
}

impl std::fmt::Display for Registry {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match serde_json::to_string_pretty(self) {
            Ok(json) => write!(f, "{}", json),
            Err(_) => write!(f, "[ Error ] config could not be serialized"),
        }
    }
}

/// Whether two remote paths are the same directory or one is inside the other.
/// Compared by whole components, so `a/b` and `a/bc` do not overlap.
fn remote_paths_overlap(a: &str, b: &str) -> bool {
    let components = |path: &str| -> Vec<String> {
        path.split('/')
            .filter(|part| !part.is_empty())
            .map(str::to_string)
            .collect()
    };
    let (a, b) = (components(a), components(b));
    let shared = a.len().min(b.len());

    a[..shared] == b[..shared]
}
