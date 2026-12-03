//! Looking up and describing a configured remote: what rclone knows about it
//! and what the registry holds.

use crate::{config::prelude::*, log_warn, ports::RcloneRunner};
use anyhow::Context;

pub struct Utils;

impl Utils {
    pub fn remote_by_id(
        registry: std::sync::Arc<std::sync::Mutex<Registry>>,
        id: &String,
    ) -> anyhow::Result<Remote> {
        registry
            .lock()
            .map_err(|e| anyhow::anyhow!("{}", e))?
            .remotes
            .iter()
            .find(|r| r.id == *id)
            .cloned()
            .ok_or_else(|| anyhow::anyhow!("remote not found"))
    }

    /// What rclone knows about the remote named `name`: its provider type and
    /// the features its backend supports.
    ///
    /// # Errors
    /// Fails when rclone has no remote with that name, or cannot be run.
    pub fn detect(
        rclone: &dyn RcloneRunner,
        name: &str,
    ) -> anyhow::Result<(String, std::collections::BTreeSet<String>)> {
        let provider = rclone
            .list_remotes()
            .context("failed to list rclone remotes")?
            .into_iter()
            .find(|(remote, _)| remote == name)
            .map(|(_, provider)| provider)
            .ok_or_else(|| {
                anyhow::anyhow!(
                    "rclone has no remote named '{}' (see `rclone listremotes`)",
                    name
                )
            })?;

        let features = rclone
            .features(name)
            .with_context(|| format!("failed to read the features of '{}'", name))?;

        Ok((provider, features))
    }

    /// Returns `remote` with its features filled in. Remotes registered before
    /// features were tracked get them detected here and saved to the registry.
    /// A failed detection is reported and leaves the remote unchanged.
    pub fn ensure_features(
        registry: std::sync::Arc<std::sync::Mutex<Registry>>,
        rclone: &dyn RcloneRunner,
        remote: Remote,
    ) -> Remote {
        if !remote.supported_features.is_empty() {
            return remote;
        }

        let features = match rclone.features(&remote.remote_name) {
            Ok(features) => features,
            Err(err) => {
                log_warn!(
                    "could not detect the features of '{}': {}",
                    remote.remote_name,
                    err
                );
                return remote;
            }
        };

        let saved = registry
            .lock()
            .map_err(|e| anyhow::anyhow!("{}", e))
            .and_then(|mut guard| {
                guard.tx(|rgx| {
                    if let Some(entry) = rgx.remotes.iter_mut().find(|r| r.id == remote.id) {
                        entry.supported_features = features.clone();
                    }
                })
            });

        if let Err(err) = saved {
            log_warn!(
                "could not save the features of '{}': {}",
                remote.remote_name,
                err
            );
        }

        Remote {
            supported_features: features,
            ..remote
        }
    }
}
