//! `rl import` commands.

use crate::cli::InputArgs;
use crate::importers::{
    httpx::Httpx, katana::Katana, nuclei::Nuclei, subfinder::Subfinder, ImportStats, Importer,
};
use crate::store::Store;
use anyhow::Result;
use clap::{Args, ValueEnum};

/// Supported recon tools.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum ImportTool {
    /// subfinder JSONL.
    Subfinder,
    /// httpx JSONL.
    Httpx,
    /// nuclei JSONL.
    Nuclei,
    /// katana JSONL.
    Katana,
}

impl ImportTool {
    /// Human readable tool name.
    pub fn name(self) -> &'static str {
        match self {
            ImportTool::Subfinder => "subfinder",
            ImportTool::Httpx => "httpx",
            ImportTool::Nuclei => "nuclei",
            ImportTool::Katana => "katana",
        }
    }
}

/// Arguments of `rl import`.
#[derive(Args, Debug)]
pub struct ImportArgs {
    /// Tool whose JSONL output is imported.
    #[arg(value_enum)]
    pub tool: ImportTool,
    /// Target name.
    pub target: String,
    /// Source of the JSONL input.
    #[command(flatten)]
    pub input: InputArgs,
}

/// Run `rl import`.
pub fn run(store: &Store, args: ImportArgs) -> Result<()> {
    let target_id = store.target_id(&args.target)?;
    let reader = args.input.reader()?;
    let stats: ImportStats = match args.tool {
        ImportTool::Subfinder => Subfinder.import(store, target_id, reader)?,
        ImportTool::Httpx => Httpx.import(store, target_id, reader)?,
        ImportTool::Nuclei => Nuclei.import(store, target_id, reader)?,
        ImportTool::Katana => Katana.import(store, target_id, reader)?,
    };
    println!(
        "{}: {} added, {} updated, {} skipped",
        args.tool.name(),
        stats.added,
        stats.updated,
        stats.skipped
    );
    Ok(())
}
