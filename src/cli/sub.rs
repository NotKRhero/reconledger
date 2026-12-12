//! `rl sub` commands.

use crate::cli::outcome_label;
use crate::store::Store;
use anyhow::Result;
use clap::Subcommand;

/// Subcommands of `rl sub`.
#[derive(Subcommand, Debug)]
pub enum SubCmd {
    /// Add or update a subdomain.
    Add {
        /// Target name.
        target: String,
        /// Host name.
        host: String,
        /// Tool that reported the host.
        #[arg(long, default_value = "manual")]
        source: String,
        /// Mark the host as responding.
        #[arg(long)]
        alive: bool,
    },
    /// List the subdomains of a target.
    List {
        /// Target name.
        target: String,
    },
}

/// Run a `sub` subcommand.
pub fn run(store: &Store, cmd: SubCmd) -> Result<()> {
    match cmd {
        SubCmd::Add {
            target,
            host,
            source,
            alive,
        } => {
            let target_id = store.target_id(&target)?;
            let outcome = store.upsert_subdomain(target_id, &host, &source, alive, &[])?;
            println!("{} subdomain {}", outcome_label(outcome), host);
        }
        SubCmd::List { target } => {
            let target_id = store.target_id(&target)?;
            let subdomains = store.list_subdomains(target_id)?;
            if subdomains.is_empty() {
                println!("no subdomains for {target}");
            }
            for subdomain in subdomains {
                let state = if subdomain.alive { "alive" } else { "unprobed" };
                println!(
                    "{}\t{}\t{}\t{}",
                    subdomain.host, state, subdomain.source, subdomain.tech
                );
            }
        }
    }
    Ok(())
}
