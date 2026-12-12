//! `rl serve` command.

use crate::store::Store;
use crate::web;
use anyhow::Result;
use clap::Args;

/// Arguments of `rl serve`.
#[derive(Args, Debug)]
pub struct ServeArgs {
    /// Port of the local web user interface.
    #[arg(long, default_value_t = 8787)]
    pub port: u16,
    /// Do not open the browser.
    #[arg(long)]
    pub no_open: bool,
}

/// Run `rl serve`.
pub async fn run(store: Store, args: ServeArgs) -> Result<()> {
    web::serve(store, args.port, !args.no_open).await
}
