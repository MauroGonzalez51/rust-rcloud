mod cli;
mod config;
mod engine;
mod hooks;
mod ports;
mod prompts;
mod rclone;
mod tui;
mod utils;

use crate::{cli::run, prompts::is_cancelled, utils::logger};
use dotenvy::dotenv;

fn main() {
    dotenv().ok();

    #[cfg(debug_assertions)]
    unsafe {
        std::env::set_var("RUST_BACKTRACE", "1");
    }

    if let Err(err) = run::run() {
        if is_cancelled(&err) {
            crate::log_warn!("cancelled");
            std::process::exit(130);
        }

        logger().with_context(&err);
        std::process::exit(1);
    }
}
