//! Binary entry point for `rl`.

use anyhow::Result;
use clap::Parser;
use reconledger::cli::{self, Cli};
use std::io::{IsTerminal, Write};
use std::sync::atomic::Ordering;
use tracing_subscriber::EnvFilter;

fn main() -> Result<()> {
    let no_args = std::env::args_os().len() == 1;

    // A double click on rl.exe gives the process one plain console window. Open
    // a real terminal window instead, then exit.
    #[cfg(windows)]
    if no_args && reconledger::launcher::open_terminal_window() {
        return Ok(());
    }

    let cli = Cli::parse();
    init_tracing(cli.debug);

    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()?;

    let outcome = runtime.block_on(async {
        tokio::select! {
            result = cli::run(cli) => result,
            _ = tokio::signal::ctrl_c() => {
                reconledger::SHUTDOWN.store(true, Ordering::SeqCst);
                eprintln!("interrupted — sealing the vault");
                Err(anyhow::anyhow!("interrupted"))
            }
        }
    });

    drop(runtime);

    // The console window of a double click closes as soon as the process ends,
    // so hold it open after an error.
    if outcome.is_err() && no_args && std::io::stdin().is_terminal() {
        eprintln!("\npress enter to close this window");
        let mut line = String::new();
        let _ = std::io::stdin().read_line(&mut line);
        let _ = std::io::stdout().flush();
    }

    outcome
}

fn init_tracing(debug: bool) {
    let default_level = if debug { "debug" } else { "warn" };
    let filter =
        EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new(default_level));
    let _ = tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_target(false)
        .try_init();
}
