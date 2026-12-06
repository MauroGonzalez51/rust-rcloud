use std::env;
use std::path::PathBuf;
use std::process::Command;

/// The package in this directory: librclone's exports plus rclone's CLI.
const LIBRCLONE_PACKAGE: &str = ".";

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=go.mod");
    println!("cargo:rerun-if-changed=go.sum");
    println!("cargo:rerun-if-changed=main.go");

    if env::var_os("CARGO_FEATURE_EMBEDDED").is_none() {
        return;
    }

    let (target, host) = (env::var("TARGET"), env::var("HOST"));
    assert!(
        target == host,
        "the `embedded` feature builds librclone with Go for the machine it runs on, so it cannot \
         cross-compile (building for {target:?} on {host:?}); build on a runner of the target"
    );

    let out_dir = PathBuf::from(env::var_os("OUT_DIR").expect("cargo sets OUT_DIR"));
    let archive = out_dir.join("librclone.a");

    let status = Command::new("go")
        .args(["build", "-buildmode=c-archive", "-o"])
        .arg(&archive)
        .arg(LIBRCLONE_PACKAGE)
        .current_dir(env::var_os("CARGO_MANIFEST_DIR").expect("cargo sets CARGO_MANIFEST_DIR"))
        .status();

    match status {
        Ok(status) if status.success() => {}
        Ok(status) => panic!("`go build` of librclone failed ({status})"),
        Err(error) => panic!(
            "the `embedded` feature needs Go to build librclone, but `go` could not be run: {error}"
        ),
    }

    println!("cargo:rustc-link-search=native={}", out_dir.display());
    println!("cargo:rustc-link-lib=static=rclone");

    match env::var("CARGO_CFG_TARGET_OS").as_deref() {
        Ok("macos") => {
            println!("cargo:rustc-link-lib=framework=CoreFoundation");
            println!("cargo:rustc-link-lib=framework=Security");
            println!("cargo:rustc-link-lib=resolv");
        }
        Ok("linux") => println!("cargo:rustc-link-lib=pthread"),
        _ => {}
    }
}
