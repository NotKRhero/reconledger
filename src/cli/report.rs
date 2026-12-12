//! `rl report` command.

use crate::report::{self, ReportFormat};
use crate::store::Store;
use anyhow::Result;
use clap::Args;
use std::path::PathBuf;

/// Arguments of `rl report`.
#[derive(Args, Debug)]
pub struct ReportArgs {
    /// Target name.
    pub target: String,
    /// Report format.
    #[arg(long, value_enum, default_value_t = ReportFormat::Generic)]
    pub format: ReportFormat,
    /// Write the report to this file, or into this folder.
    #[arg(long, value_name = "FILE")]
    pub out: Option<PathBuf>,
}

/// Run `rl report`. Without `--out` the report goes to the terminal.
pub fn run(store: &Store, args: ReportArgs) -> Result<()> {
    let target_id = store.target_id(&args.target)?;
    let context = report::build_context(store, target_id, store.now()?)?;
    let rendered = report::render(args.format, &context)?;
    let out = match args.out {
        Some(path) if path.is_dir() => {
            Some(path.join(report::file_name(&args.target, args.format)))
        }
        other => other,
    };
    report::write_output(&rendered, out.as_deref())?;
    Ok(())
}
