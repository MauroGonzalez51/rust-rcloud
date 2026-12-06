//! rclone as a library: a safe wrapper over `librclone`'s RPC entry point.
//!
//! Everything here needs the `embedded` feature, which compiles rclone with Go
//! (see `build.rs`). Without it the crate is empty.
#![cfg(feature = "embedded")]

use std::ffi::{CStr, CString, c_char, c_int};
use std::sync::Once;

use serde_json::Value;

#[repr(C)]
struct RcloneRpcResult {
    output: *mut c_char,
    status: c_int,
}

unsafe extern "C" {
    fn RcloneInitialize();
    fn RcloneRPC(method: *mut c_char, input: *mut c_char) -> RcloneRpcResult;
    fn RcloneFreeString(string: *mut c_char);
    fn RcloneMain(argc: c_int, argv: *mut *mut c_char);
}

/// Why an rclone RPC call failed.
#[derive(Debug, thiserror::Error)]
pub enum RpcError {
    /// rclone answered with a non-200 status.
    #[error("rclone `{method}` failed (status {status}): {message}")]
    Failed {
        method: String,
        status: i32,
        message: String,
    },
    /// The method or parameters could not be sent, or the answer was not JSON.
    #[error("rclone `{method}`: {reason}")]
    Payload { method: String, reason: String },
}

/// Calls the rclone RPC `method` with `params` and returns its JSON answer.
///
/// Initializes rclone on the first call.
///
/// # Errors
/// Returns [`RpcError::Failed`] with rclone's own message when rclone rejects
/// the call, and [`RpcError::Payload`] when the call or the answer is not valid.
pub fn rpc(method: &str, params: &Value) -> Result<Value, RpcError> {
    static INIT: Once = Once::new();
    // SAFETY: `RcloneInitialize` takes no arguments; `Once` runs it a single time.
    INIT.call_once(|| unsafe { RcloneInitialize() });

    let payload = |reason: String| RpcError::Payload {
        method: method.to_owned(),
        reason,
    };
    let c_method = CString::new(method).map_err(|e| payload(e.to_string()))?;
    let c_input = CString::new(params.to_string()).map_err(|e| payload(e.to_string()))?;

    // SAFETY: both pointers are valid NUL-terminated strings that outlive the call;
    // rclone does not keep them. The returned string is owned by rclone and is
    // released exactly once below.
    let (text, status) = unsafe {
        let result = RcloneRPC(c_method.as_ptr().cast_mut(), c_input.as_ptr().cast_mut());
        let text = if result.output.is_null() {
            String::new()
        } else {
            let text = CStr::from_ptr(result.output).to_string_lossy().into_owned();
            RcloneFreeString(result.output);
            text
        };
        (text, result.status)
    };

    let answer: Value = serde_json::from_str(&text).map_err(|e| payload(e.to_string()))?;
    if status == 200 {
        return Ok(answer);
    }
    let message = answer
        .get("error")
        .and_then(Value::as_str)
        .unwrap_or(&text)
        .to_owned();
    Err(RpcError::Failed {
        method: method.to_owned(),
        status,
        message,
    })
}

/// Why the rclone command line could not be started.
#[derive(Debug, thiserror::Error)]
pub enum MainError {
    /// An argument holds a NUL byte, which a C string cannot carry.
    #[error("rclone argument {index} contains a NUL byte")]
    Nul { index: usize },
    /// More arguments than a C `int` counts.
    #[error("too many rclone arguments")]
    TooMany,
}

/// Runs the rclone command line with `args` (without the program name), as the
/// `rclone` binary would, on this process's terminal. rclone usually ends the
/// process itself with its own exit code; a command that returns instead ends
/// it with 0.
///
/// Call it before any [`rpc`]: it must own the rclone in this process.
///
/// # Errors
/// Returns an error, without running rclone, when `args` cannot be passed to C.
pub fn main(args: &[String]) -> Result<std::convert::Infallible, MainError> {
    let owned = args
        .iter()
        .enumerate()
        .map(|(index, arg)| CString::new(arg.as_str()).map_err(|_| MainError::Nul { index }))
        .collect::<Result<Vec<_>, _>>()?;
    let mut argv: Vec<*mut c_char> = owned.iter().map(|arg| arg.as_ptr().cast_mut()).collect();
    let argc = c_int::try_from(argv.len()).map_err(|_| MainError::TooMany)?;

    // SAFETY: `argv` holds `argc` valid NUL-terminated strings owned by `owned`,
    // which outlives the call; rclone copies them and never writes through them.
    unsafe { RcloneMain(argc, argv.as_mut_ptr()) };

    std::process::exit(0)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn copies_a_directory() {
        let src = tempfile::tempdir().unwrap();
        let dst = tempfile::tempdir().unwrap();
        std::fs::write(src.path().join("a.txt"), "hello").unwrap();

        rpc(
            "sync/copy",
            &json!({ "srcFs": src.path(), "dstFs": dst.path() }),
        )
        .unwrap();

        assert_eq!(
            std::fs::read_to_string(dst.path().join("a.txt")).unwrap(),
            "hello"
        );
    }

    #[test]
    fn reports_rclone_errors() {
        let error = rpc("no/such/method", &json!({})).unwrap_err();
        assert!(
            matches!(error, RpcError::Failed { status: 404, .. }),
            "{error}"
        );
    }
}
