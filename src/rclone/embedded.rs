//! The embedded [`RcloneRunner`]: rclone running inside this process through
//! librclone, no `rclone` binary needed. Everything is an rclone RPC call.

use crate::ports::{RcloneRunner, TransferObserver, TransferOutcome, TransferStats};
use anyhow::Context;
use rcloud_librclone::{RpcError, rpc};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use std::time::Duration;

/// Runs the embedded rclone's own command line with `args`, as the `rclone`
/// binary would (`rcloud rclone config`, say). rclone ends the process with its
/// own exit code, so this only returns when the arguments cannot be passed.
///
/// # Errors
/// Returns an error when an argument cannot be handed to rclone.
pub fn run_cli(args: &[String]) -> anyhow::Result<std::convert::Infallible> {
    rcloud_librclone::main(args).map_err(Into::into)
}

/// How often a running transfer's stats are read for the bar.
const POLL_INTERVAL: Duration = Duration::from_millis(250);

/// Runs rclone in-process.
#[derive(Clone)]
pub struct LibRcloneRunner {
    observer: Option<Arc<dyn TransferObserver>>,
}

impl Default for LibRcloneRunner {
    fn default() -> Self {
        Self::new()
    }
}

impl LibRcloneRunner {
    /// Creates a runner. rclone's own log is silenced: failures that matter come
    /// back as call results and are shown by rcloud, while expected ones (a
    /// missing path being listed, say) would otherwise print on stderr.
    #[must_use]
    pub fn new() -> Self {
        let silenced = rpc(
            "options/set",
            &json!({ "main": { "LogLevel": "CRITICAL" } }),
        );
        if let Err(error) = silenced {
            crate::log_debug!("could not silence the embedded rclone log: {error}");
        }

        Self { observer: None }
    }

    /// Lets transfers show a bar of their own through `observer`.
    #[must_use]
    pub fn with_observer(mut self, observer: Arc<dyn TransferObserver>) -> Self {
        self.observer = Some(observer);
        self
    }

    /// The version of the embedded rclone, e.g. `v1.76.0`.
    ///
    /// # Errors
    /// Returns an error if rclone does not answer.
    pub fn version() -> anyhow::Result<String> {
        let answer = rpc("core/version", &json!({}))?;
        Ok(answer["version"].as_str().unwrap_or("unknown").to_owned())
    }

    /// Runs a copy of `src` to `dst`, whether `src` is a file or a directory.
    /// `Ok(Err(message))` is a copy that ran and failed; `Err` is a call that
    /// could not be made.
    fn copy(
        &self,
        src: &str,
        dst: &str,
        config: &Value,
        observer: Option<&dyn TransferObserver>,
    ) -> anyhow::Result<Result<(), String>> {
        let Some(item) = stat(src)? else {
            return Ok(Err(format!("source not found: {src}")));
        };

        let (method, mut params) = if item["IsDir"].as_bool() == Some(true) {
            ("sync/copy", json!({ "srcFs": src, "dstFs": dst }))
        } else {
            let (src_fs, src_name) = split(src);
            let (dst_fs, dst_name) = split(dst);
            (
                "operations/copyfile",
                json!({
                    "srcFs": src_fs, "srcRemote": src_name,
                    "dstFs": dst_fs, "dstRemote": dst_name,
                }),
            )
        };
        params["_config"] = config.clone();

        match observer {
            Some(observer) => run_with_bar(method, params, observer),
            None => run(method, &params),
        }
    }
}

impl RcloneRunner for LibRcloneRunner {
    fn transfer(
        &self,
        src: &str,
        dst: &str,
        metadata: &[(&str, &str)],
        overwrite: bool,
    ) -> anyhow::Result<TransferOutcome> {
        let config = json!({
            "Checksum": true,
            "Transfers": 8,
            "Checkers": 16,
            "IgnoreTimes": overwrite,
            "Metadata": !metadata.is_empty(),
            "MetadataSet": metadata.iter().copied().collect::<BTreeMap<_, _>>(),
        });
        let observer = self.observer.as_deref().filter(|o| o.wants_bar());

        crate::log_trace!("embedded rclone: transfer {src} {dst}");

        match self.copy(src, dst, &config, observer)? {
            Ok(()) => Ok(TransferOutcome::new(true)),
            Err(message) => {
                crate::log_error!("rclone: {message}");
                Ok(TransferOutcome::new(false))
            }
        }
    }

    fn metadata(&self, remote_path: &str) -> anyhow::Result<Option<BTreeMap<String, String>>> {
        Ok(stat(remote_path)?
            .and_then(|item| item.get("Metadata").and_then(Value::as_object).cloned())
            .map(|metadata| {
                metadata
                    .iter()
                    .filter_map(|(k, v)| v.as_str().map(|v| (k.clone(), v.to_owned())))
                    .collect()
            }))
    }

    fn copy_to(&self, src: &str, dst: &str) -> anyhow::Result<bool> {
        Ok(self.copy(src, dst, &json!({}), None)?.is_ok())
    }

    fn list_remotes(&self) -> anyhow::Result<Vec<(String, String)>> {
        let mut remotes = Vec::new();

        let answer = rpc("config/listremotes", &json!({}))?;
        for name in answer["remotes"].as_array().into_iter().flatten() {
            let Some(name) = name.as_str() else { continue };
            let config = rpc("config/get", &json!({ "name": name }))?;
            if let Some(provider) = config["type"].as_str() {
                remotes.push((name.to_owned(), provider.to_owned()));
            }
        }

        remotes.sort();
        Ok(remotes)
    }

    fn features(&self, remote_name: &str) -> anyhow::Result<BTreeSet<String>> {
        let answer = rpc(
            "operations/fsinfo",
            &json!({ "fs": format!("{remote_name}:") }),
        )
        .with_context(|| format!("rclone features failed for '{remote_name}'"))?;

        super::parse_features(answer.to_string().as_bytes())
    }

    fn list(&self, remote_path: &str) -> anyhow::Result<Vec<String>> {
        let answer = match rpc(
            "operations/list",
            &json!({ "fs": remote_path, "remote": "" }),
        ) {
            Ok(answer) => answer,
            Err(RpcError::Failed { .. }) => return Ok(Vec::new()),
            Err(error) => return Err(error.into()),
        };

        Ok(answer["list"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|entry| {
                let name = entry["Name"].as_str()?;
                let slash = if entry["IsDir"].as_bool() == Some(true) {
                    "/"
                } else {
                    ""
                };
                Some(format!("{name}{slash}"))
            })
            .collect())
    }

    fn purge(&self, remote_path: &str) -> anyhow::Result<()> {
        let fs = without_drive_trash(remote_path)?;

        if let Err(message) = run("operations/purge", &json!({ "fs": fs, "remote": "" }))? {
            crate::log_warn!("failed to purge remote path: {remote_path} ({message})");
        }

        Ok(())
    }

    fn delete_file(&self, remote_path: &str) -> anyhow::Result<()> {
        let (fs, name) = split(remote_path);

        if let Err(message) = run(
            "operations/deletefile",
            &json!({ "fs": fs, "remote": name }),
        )? {
            crate::log_warn!("failed to delete remote file: {remote_path} ({message})");
        }

        Ok(())
    }

    fn read_file(&self, remote_path: &str) -> anyhow::Result<Option<Vec<u8>>> {
        let (src_fs, name) = split(remote_path);
        let dir = tempfile::tempdir()?;

        let copied = run(
            "operations/copyfile",
            &json!({
                "srcFs": src_fs, "srcRemote": name,
                "dstFs": dir.path(), "dstRemote": "content",
            }),
        )?;

        match copied {
            Ok(()) => Ok(Some(std::fs::read(dir.path().join("content"))?)),
            Err(_) => Ok(None),
        }
    }
}

/// Calls `method`. `Ok(Err(message))` is rclone refusing or failing the call;
/// `Err` is a call that could not be made at all.
fn run(method: &str, params: &Value) -> anyhow::Result<Result<(), String>> {
    match rpc(method, params) {
        Ok(_) => Ok(Ok(())),
        Err(RpcError::Failed { message, .. }) => Ok(Err(message)),
        Err(error) => Err(error.into()),
    }
}

/// Runs `method` as a background job and feeds its stats to a bar until it ends.
fn run_with_bar(
    method: &str,
    mut params: Value,
    observer: &dyn TransferObserver,
) -> anyhow::Result<Result<(), String>> {
    params["_async"] = json!(true);
    let job = rpc(method, &params)?["jobid"]
        .as_i64()
        .context("rclone returned no job id")?;
    let mut bar = observer.begin();

    let status = loop {
        let status = rpc("job/status", &json!({ "jobid": job }))?;
        let finished = status["finished"].as_bool() == Some(true);

        let stats = rpc("core/stats", &json!({ "group": format!("job/{job}") }))?;
        if let (Some(bytes), Some(total_bytes)) =
            (stats["bytes"].as_u64(), stats["totalBytes"].as_u64())
        {
            bar.update(&TransferStats { bytes, total_bytes });
        }

        if finished {
            break status;
        }
        std::thread::sleep(POLL_INTERVAL);
    };

    match status["success"].as_bool() {
        Some(true) => Ok(Ok(())),
        _ => Ok(Err(status["error"]
            .as_str()
            .unwrap_or("transfer failed")
            .to_owned())),
    }
}

/// The item at `path` (`None` when there is nothing there), with its metadata.
fn stat(path: &str) -> anyhow::Result<Option<Value>> {
    let (fs, name) = split(path);

    match rpc(
        "operations/stat",
        &json!({ "fs": fs, "remote": name, "opt": { "metadata": true } }),
    ) {
        Ok(answer) => Ok(answer.get("item").filter(|item| !item.is_null()).cloned()),
        Err(RpcError::Failed { .. }) => Ok(None),
        Err(error) => Err(error.into()),
    }
}

/// Splits `remote:dir/name` (or a local path) into the parent that rclone opens
/// as a filesystem and the name inside it.
fn split(path: &str) -> (String, String) {
    let path = path.trim_end_matches('/');

    match path.rfind('/') {
        Some(0) => ("/".to_owned(), path[1..].to_owned()),
        Some(slash) => (path[..slash].to_owned(), path[slash + 1..].to_owned()),
        None => match path.split_once(':') {
            Some((remote, name)) => (format!("{remote}:"), name.to_owned()),
            None => (".".to_owned(), path.to_owned()),
        },
    }
}

/// `remote_path` as a filesystem string that deletes for good on Google Drive.
/// Drive is the only backend with the trash option, and an unknown option would
/// be an error on the others, so it is added only there.
fn without_drive_trash(remote_path: &str) -> anyhow::Result<String> {
    let Some((remote, path)) = remote_path.split_once(':') else {
        return Ok(remote_path.to_owned());
    };
    if remote.is_empty() {
        return Ok(remote_path.to_owned());
    }

    let config = rpc("config/get", &json!({ "name": remote }));
    match config.as_ref().ok().and_then(|c| c["type"].as_str()) {
        Some("drive") => Ok(format!("{remote},use_trash=false:{path}")),
        _ => Ok(remote_path.to_owned()),
    }
}

#[cfg(test)]
mod tests;
