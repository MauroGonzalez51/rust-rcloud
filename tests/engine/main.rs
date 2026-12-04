//! Characterization tests for the sync engine (`push` / `pull`).
//!
//! They drive the engine end to end with `MockRcloneRunner`, a fixed password
//! and a fixed metadata resolver, against a temporary storage directory, and pin
//! the behavior the engine must keep across the restructuring.

#[path = "../support/mod.rs"]
#[allow(dead_code)]
mod support;

mod harness;
mod location_test;
mod mirror_test;
mod payload_test;
mod pool_test;
mod pull_test;
mod push_test;
mod shape_test;
mod status_test;
mod upload_test;
