//! `rl target` commands.

use crate::cli::outcome_label;
use crate::store::Store;
use anyhow::{Context, Result};
use clap::Subcommand;
use std::path::PathBuf;

/// Subcommands of `rl target`.
#[derive(Subcommand, Debug)]
pub enum TargetCmd {
    /// Add a target, or update its scope and notes.
    Add {
        /// Unique target name.
        name: String,
        /// Read the scope from a file.
        #[arg(long, value_name = "FILE")]
        scope_file: Option<PathBuf>,
        /// Free form notes.
        #[arg(long, default_value = "")]
        notes: String,
    },
    /// List every target.
    List,
    /// Show one target with its record counts.
    Show {
        /// Target name.
        name: String,
    },
    /// Remove a target and all of its child rows.
    Rm {
        /// Target name.
        name: String,
    },
}

/// Run a `target` subcommand.
pub fn run(store: &Store, cmd: TargetCmd) -> Result<()> {
    match cmd {
        TargetCmd::Add {
            name,
            scope_file,
            notes,
        } => {
            let scope = match scope_file {
                Some(path) => std::fs::read_to_string(&path)
                    .with_context(|| format!("read scope file {}", path.display()))?,
                None => String::new(),
            };
            let (id, outcome) = store.upsert_target(&name, &scope, &notes)?;
            println!("{} target {} (id {})", outcome_label(outcome), name, id);
        }
        TargetCmd::List => {
            let targets = store.list_targets()?;
            if targets.is_empty() {
                println!("no targets yet — add one with: rl target add <name>");
            }
            for target in targets {
                let (subdomains, endpoints, findings) = store.counts(target.id)?;
                println!(
                    "{}\tsubs={} eps={} findings={}",
                    target.name, subdomains, endpoints, findings
                );
            }
        }
        TargetCmd::Show { name } => {
            let target = store
                .target_by_name(&name)?
                .ok_or_else(|| crate::error::RlError::TargetNotFound(name.clone()))?;
            let (subdomains, endpoints, findings) = store.counts(target.id)?;
            println!("target:     {}", target.name);
            println!("created:    {}", target.created_at);
            println!("scope:      {}", target.scope);
            println!("notes:      {}", target.notes);
            println!("subdomains: {subdomains}");
            println!("endpoints:  {endpoints}");
            println!("findings:   {findings}");
        }
        TargetCmd::Rm { name } => {
            let changed = store.delete_target(&name)?;
            if changed == 0 {
                return Err(crate::error::RlError::TargetNotFound(name).into());
            }
            println!("removed target {name}");
        }
    }
    Ok(())
}
