//! `rl endpoint` commands.

use crate::cli::outcome_label;
use crate::store::Store;
use anyhow::Result;
use clap::Subcommand;

/// Subcommands of `rl endpoint`.
#[derive(Subcommand, Debug)]
pub enum EndpointCmd {
    /// Add or update an endpoint.
    Add {
        /// Target name.
        target: String,
        /// Full URL.
        url: String,
        /// HTTP method.
        #[arg(long, default_value = "GET")]
        method: String,
        /// Last seen status code.
        #[arg(long)]
        status: Option<i64>,
        /// Last seen response length.
        #[arg(long)]
        length: Option<i64>,
    },
    /// List the endpoints of a target.
    List {
        /// Target name.
        target: String,
    },
}

/// Run an `endpoint` subcommand.
pub fn run(store: &Store, cmd: EndpointCmd) -> Result<()> {
    match cmd {
        EndpointCmd::Add {
            target,
            url,
            method,
            status,
            length,
        } => {
            let target_id = store.target_id(&target)?;
            let subdomain_id = crate::importers::host_from_url(&url)
                .map(|host| store.find_subdomain(target_id, &host))
                .transpose()?
                .flatten();
            let outcome =
                store.upsert_endpoint(target_id, subdomain_id, &url, &method, status, length)?;
            println!("{} endpoint {} {}", outcome_label(outcome), method, url);
        }
        EndpointCmd::List { target } => {
            let target_id = store.target_id(&target)?;
            let endpoints = store.list_endpoints(target_id)?;
            if endpoints.is_empty() {
                println!("no endpoints for {target}");
            }
            for endpoint in endpoints {
                let status = endpoint
                    .status
                    .map(|value| value.to_string())
                    .unwrap_or_else(|| "-".to_string());
                let length = endpoint
                    .content_length
                    .map(|value| value.to_string())
                    .unwrap_or_else(|| "-".to_string());
                println!(
                    "{}\t{}\t{}\t{}",
                    endpoint.method, status, length, endpoint.url
                );
            }
        }
    }
    Ok(())
}
