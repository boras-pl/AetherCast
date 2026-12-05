// Copyright © 2026 AetherCast Contributors
// SPDX-License-Identifier: MIT

//! Logging initialization.
//!
//! Sets up tracing-subscriber with both console and file output.
//! Log file location is configurable via config.

use std::fs;
use std::path::PathBuf;
use std::sync::Arc;
use tracing_subscriber::{
    fmt,
    layer::SubscriberExt,
    util::SubscriberInitExt,
    EnvFilter,
};

/// Initialize the global tracing subscriber.
///
/// # Arguments
/// * `log_dir` — Directory for log files
/// * `log_level` — Log level filter (e.g. "info", "debug")
pub fn init_logging(log_dir: &str, log_level: &str) -> Result<(), Box<dyn std::error::Error>> {
    // Create log directory if it doesn't exist
    let log_dir_path = PathBuf::from(log_dir);
    fs::create_dir_all(&log_dir_path)?;

    let log_file_path = log_dir_path.join("app.log");

    // Filter — controls log levels for both layers
    let env_filter = EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| EnvFilter::new(log_level));

    // Console layer
    let console_layer = fmt::layer()
        .with_target(false)
        .with_thread_ids(true)
        .with_file(true)
        .with_line_number(true)
        .with_writer(std::io::stdout);

    // File layer — append to app.log, plain text (no ANSI escapes)
    let log_file = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&log_file_path)?;
    let file_layer = fmt::layer()
        .with_target(false)
        .with_thread_ids(true)
        .with_file(true)
        .with_line_number(true)
        .with_ansi(false)
        .with_writer(Arc::new(log_file));

    tracing_subscriber::registry()
        .with(env_filter)
        .with(console_layer)
        .with(file_layer)
        .init();

    tracing::info!(
        log_file = %log_file_path.display(),
        log_level = log_level,
        "Logging initialized"
    );

    Ok(())
}

/// Get the default log directory path.
pub fn default_log_dir() -> PathBuf {
    dirs::data_local_dir()
        .unwrap_or_else(|| PathBuf::from("~"))
        .join("AetherCast")
}
