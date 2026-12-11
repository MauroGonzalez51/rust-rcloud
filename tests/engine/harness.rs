//! A temporary world for one engine run: local files, a registry, a storage
//! directory and doubles for everything outside.

use crate::support::{MockPasswordProvider, MockRcloneRunner};
use rcloud::config::app::CoreConfig;
use rcloud::engine::{
    EngineDeps,
    pull::{PullOptions, PullOptionsPaths},
    push::{PushOptions, PushOptionsPaths},
};
use rcloud::{
    AppConfig, Confirmer, EncryptionHookConfig, HookConfig, HookExecType, MetadataResolver,
    PathConfig, PathConfigHooks, Registry, Remote, Shards, ZipHookConfig, ZipLayout,
};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

type Entries = Vec<(String, String)>;

pub const PASSWORD: &str = "engine-test-password";

/// Answers every `resolve` with a fixed list and remembers how it was asked.
pub struct FixedMetadata {
    pub entries: Vec<(String, String)>,
    pub calls: AtomicUsize,
    pub requested: Mutex<Option<Option<Entries>>>,
}

impl FixedMetadata {
    pub fn new(entries: &[(&str, &str)]) -> Self {
        Self {
            entries: entries
                .iter()
                .map(|(k, v)| (k.to_string(), v.to_string()))
                .collect(),
            calls: AtomicUsize::new(0),
            requested: Mutex::new(None),
        }
    }

    pub fn calls(&self) -> usize {
        self.calls.load(Ordering::SeqCst)
    }
}

impl MetadataResolver for FixedMetadata {
    fn resolve(
        &self,
        _remote: &BTreeMap<String, String>,
        requested: Option<&[(String, String)]>,
    ) -> anyhow::Result<Vec<(String, String)>> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        *self.requested.lock().unwrap() = Some(requested.map(<[_]>::to_vec));
        Ok(self.entries.clone())
    }
}

/// Answers every `confirm` with `answer` and counts the questions.
#[derive(Default)]
pub struct FixedConfirm {
    pub answer: AtomicBool,
    pub calls: AtomicUsize,
}

impl FixedConfirm {
    pub fn answer(&self, value: bool) {
        self.answer.store(value, Ordering::SeqCst);
    }

    pub fn calls(&self) -> usize {
        self.calls.load(Ordering::SeqCst)
    }
}

impl Confirmer for FixedConfirm {
    fn confirm(&self, _message: &str) -> anyhow::Result<bool> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        Ok(self.answer.load(Ordering::SeqCst))
    }
}

pub struct Env {
    _dir: tempfile::TempDir,
    pub local: PathBuf,
    pub storage: PathBuf,
    pub runner: Arc<MockRcloneRunner>,
    pub resolver: Arc<FixedMetadata>,
    pub confirm: Arc<FixedConfirm>,
    pub registry: Arc<Mutex<Registry>>,
    pub deps: EngineDeps,
    pub remote: Remote,
    pub path: PathConfig,
    pub config: AppConfig,
}

pub fn zip(exec: HookExecType, layout: ZipLayout) -> HookConfig {
    HookConfig::Zip(ZipHookConfig {
        exec,
        level: matches!(exec, HookExecType::Push).then_some(3),
        exclude: None,
        layout,
        shards: Default::default(),
    })
}

/// A Zip hook with the Pool layout and `shards`; `exclude` patterns apply to push.
pub fn pool(exec: HookExecType, shards: Shards, exclude: &[&str]) -> HookConfig {
    HookConfig::Zip(ZipHookConfig {
        exec,
        level: matches!(exec, HookExecType::Push).then_some(3),
        exclude: (!exclude.is_empty()).then(|| exclude.iter().map(|p| p.to_string()).collect()),
        layout: ZipLayout::Pool,
        shards,
    })
}

pub fn encryption(exec: HookExecType) -> HookConfig {
    static HASH: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    let hash = HASH.get_or_init(|| EncryptionHookConfig::derive_hash(PASSWORD).unwrap());

    HookConfig::Encryption(EncryptionHookConfig {
        exec,
        hash: hash.clone(),
    })
}

impl Env {
    /// `files` are created under the local path; `None` leaves it absent.
    pub fn new(
        runner: MockRcloneRunner,
        resolver: FixedMetadata,
        files: Option<&[(&str, &str)]>,
    ) -> Self {
        let dir = tempfile::tempdir().unwrap();
        let local = dir.path().join("docs");
        let storage = dir.path().join("storage");
        let scratch = dir.path().join("scratch");
        std::fs::create_dir_all(&storage).unwrap();

        if let Some(files) = files {
            for (name, content) in files {
                let file = local.join(name);
                std::fs::create_dir_all(file.parent().unwrap()).unwrap();
                std::fs::write(file, content).unwrap();
            }
        }

        let remote = Remote {
            id: "r1".into(),
            remote_name: "drive".into(),
            provider: "drive".into(),
            supported_features: ["UserMetadata", "ReadMetadata", "WriteMetadata"]
                .into_iter()
                .map(String::from)
                .collect(),
        };

        let path = PathConfig {
            id: "p1".into(),
            remote_id: "r1".into(),
            local_path: local.to_string_lossy().into_owned(),
            remote_path: "backups/docs".into(),
            hash: None,
            remote_filename: None,
            tags: vec![],
            hooks: PathConfigHooks {
                push: vec![],
                pull: vec![],
            },
        };

        let mut registry = Registry::load(&dir.path().join("registry.json")).unwrap();
        registry.remotes.push(remote.clone());
        registry.paths.push(path.clone());

        let runner = Arc::new(runner);
        let resolver = Arc::new(resolver);
        let confirm = Arc::new(FixedConfirm::default());
        let deps = EngineDeps {
            runner: runner.clone(),
            password: Arc::new(MockPasswordProvider::new(PASSWORD)),
            metadata: resolver.clone(),
            confirm: confirm.clone(),
            hook_progress: None,
            storage_dir: storage.clone(),
        };

        Self {
            _dir: dir,
            local,
            storage,
            runner,
            resolver,
            confirm,
            registry: Arc::new(Mutex::new(registry)),
            deps,
            remote,
            path,
            config: AppConfig {
                // Push renames its processed output to `<temp>/<remote name>`, replacing
                // whatever is there: a temp dir per run keeps parallel tests apart.
                core: CoreConfig {
                    temp_path: Some(scratch),
                },
                ..AppConfig::default()
            },
        }
    }

    pub fn push(
        &self,
        hooks: &[HookConfig],
        force: bool,
        metadata: Option<&[(String, String)]>,
    ) -> anyhow::Result<()> {
        let path = self.stored();

        rcloud::engine::push(PushOptions {
            config: &self.config,
            deps: &self.deps,
            registry: Arc::clone(&self.registry),
            paths: PushOptionsPaths {
                remote: &self.remote,
                path_config: &path,
            },
            hooks,
            force: &force,
            metadata,
        })
    }

    pub fn pull(&self, hooks: &[HookConfig], force: bool, clean: bool) -> anyhow::Result<()> {
        let path = self.stored();

        rcloud::engine::pull(PullOptions {
            config: &self.config,
            deps: &self.deps,
            registry: Arc::clone(&self.registry),
            paths: PullOptionsPaths {
                remote: &self.remote,
                path_config: &path,
            },
            hooks,
            force: &force,
            clean: &clean,
        })
    }

    /// The path as the registry holds it now.
    pub fn stored(&self) -> PathConfig {
        self.registry.lock().unwrap().paths[0].clone()
    }

    /// Edits the stored path (a hash left by an earlier sync, say).
    pub fn edit(&self, change: impl FnOnce(&mut PathConfig)) {
        change(&mut self.registry.lock().unwrap().paths[0]);
    }

    /// Hash of the local content, as push computes it.
    pub fn local_hash(&self) -> String {
        rcloud::utils::Hash::scan(&self.local).unwrap().hash
    }

    /// Local files, relative path -> content.
    pub fn local_tree(&self) -> BTreeMap<String, String> {
        walkdir::WalkDir::new(&self.local)
            .into_iter()
            .filter_map(Result::ok)
            .filter(|e| e.file_type().is_file())
            .map(|e| {
                (
                    e.path()
                        .strip_prefix(&self.local)
                        .unwrap()
                        .to_string_lossy()
                        .into_owned(),
                    std::fs::read_to_string(e.path()).unwrap(),
                )
            })
            .collect()
    }
}
