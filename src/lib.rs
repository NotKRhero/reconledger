//! reconledger — a local-first, encrypted operations ledger for bug hunters
//! and pentesters.
//!
//! The library crate exposes every subsystem used by the `rl` binary: the
//! encrypted vault, the SQLite store, importers, screenshot capture, report
//! rendering, the CLI dispatch layer and the terminal user interface.

#![forbid(unsafe_code)]

use std::sync::atomic::AtomicBool;

pub mod cli;
pub mod config;
pub mod error;
pub mod importers;
/// Windows terminal launcher, used when `rl.exe` is started with no arguments.
#[cfg(windows)]
pub mod launcher;
pub mod model;
pub mod payloads;
pub mod report;
pub mod scan;
pub mod screenshot;
pub mod shell;
pub mod store;
pub mod tui;
pub mod vault;
pub mod web;

pub use error::RlError;

/// Set when the process received an interrupt signal. The TUI and the CLI
/// dispatch layer read it to stop cleanly so the vault guard can seal.
pub static SHUTDOWN: AtomicBool = AtomicBool::new(false);
