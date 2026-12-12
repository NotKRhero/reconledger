//! Command line parsing and dispatch.

pub mod endpoint;
pub mod finding;
pub mod import;
pub mod init;
pub mod note;
pub mod payload;
pub mod rekey;
pub mod report;
pub mod scan;
pub mod screenshot;
pub mod serve;
pub mod sub;
pub mod target;
pub mod tui;

use crate::store::{Store, Upsert};
use crate::vault;
use anyhow::{bail, Context, Result};
use clap::{Args, Parser, Subcommand};
use secrecy::SecretString;
use std::io::{self, BufRead, BufReader, Read};
use std::path::PathBuf;

/// The `rl` command line interface.
#[derive(Parser, Debug)]
#[command(
    name = "rl",
    version,
    about = "a local-first, encrypted operations ledger for bug hunters and pentesters"
)]
pub struct Cli {
    /// Path to the encrypted vault file.
    #[arg(long, global = true, env = "RL_VAULT", value_name = "PATH")]
    pub vault: Option<PathBuf>,
    /// Enable debug logging.
    #[arg(long, global = true)]
    pub debug: bool,
    /// Subcommand to run. Without one the terminal UI starts.
    #[command(subcommand)]
    pub command: Option<Commands>,
}

/// Top level commands.
#[derive(Subcommand, Debug)]
pub enum Commands {
    /// Create a new encrypted vault.
    Init {
        /// Replace an existing vault.
        #[arg(long)]
        force: bool,
    },
    /// Change the vault passphrase.
    Rekey,
    /// Manage targets.
    Target {
        /// Target subcommand.
        #[command(subcommand)]
        cmd: target::TargetCmd,
    },
    /// Manage subdomains.
    Sub {
        /// Subdomain subcommand.
        #[command(subcommand)]
        cmd: sub::SubCmd,
    },
    /// Manage endpoints.
    Endpoint {
        /// Endpoint subcommand.
        #[command(subcommand)]
        cmd: endpoint::EndpointCmd,
    },
    /// Manage notes.
    Note {
        /// Note subcommand.
        #[command(subcommand)]
        cmd: note::NoteCmd,
    },
    /// Manage findings.
    Finding {
        /// Finding subcommand.
        #[command(subcommand)]
        cmd: finding::FindingCmd,
    },
    /// Find subdomains for a target with DNS lookups.
    Discover(scan::DiscoverArgs),
    /// Test in-scope endpoints for common bugs.
    Scan(scan::ScanArgs),
    /// Import JSONL output from a recon tool.
    Import(import::ImportArgs),
    /// Capture screenshots with headless Chrome.
    Screenshot(screenshot::ScreenshotArgs),
    /// Render a Markdown report.
    Report(report::ReportArgs),
    /// Print payloads for a bug class.
    Payload(payload::PayloadArgs),
    /// Print a test checklist for your level.
    Checklist(payload::ChecklistArgs),
    /// Start the interactive console. This runs when you give no command.
    Shell,
    /// Open the terminal user interface.
    Tui,
    /// Open the local web user interface.
    Serve(serve::ServeArgs),
}

/// Input source flags shared by note, finding, import and screenshot.
#[derive(Args, Debug, Clone, Default)]
pub struct InputArgs {
    /// Read input from a file.
    #[arg(long, value_name = "FILE")]
    pub file: Option<PathBuf>,
    /// Read input from stdin.
    #[arg(long)]
    pub stdin: bool,
}

impl InputArgs {
    /// True when neither `--file` nor `--stdin` was given.
    pub fn is_empty(&self) -> bool {
        self.file.is_none() && !self.stdin
    }

    /// Read the whole input into a string.
    pub fn read_to_string(&self) -> Result<String> {
        if let Some(path) = &self.file {
            return std::fs::read_to_string(path)
                .with_context(|| format!("read input file {}", path.display()));
        }
        if self.stdin {
            let mut buffer = String::new();
            io::stdin().read_to_string(&mut buffer)?;
            return Ok(buffer);
        }
        bail!("provide --file <f> or --stdin")
    }

    /// Open the input as a buffered reader.
    pub fn reader(&self) -> Result<Box<dyn BufRead>> {
        if let Some(path) = &self.file {
            let file = std::fs::File::open(path)
                .with_context(|| format!("open input file {}", path.display()))?;
            return Ok(Box::new(BufReader::new(file)));
        }
        if self.stdin {
            return Ok(Box::new(BufReader::new(io::stdin())));
        }
        bail!("provide --file <f> or --stdin")
    }
}

/// Resolve the vault path from the flag, then the config file.
pub fn resolve_vault(flag: Option<PathBuf>) -> Result<PathBuf> {
    if let Some(path) = flag {
        return Ok(crate::config::defaults::expand_tilde(
            &path.to_string_lossy(),
        ));
    }
    Ok(crate::config::Config::load()?.vault_path)
}

/// Ask for a passphrase. `RL_PASSPHRASE` overrides the interactive prompt.
pub fn prompt_passphrase(confirm: bool) -> Result<SecretString> {
    if let Ok(value) = std::env::var("RL_PASSPHRASE") {
        if !value.is_empty() {
            return Ok(SecretString::new(value.into()));
        }
    }
    let passphrase = rpassword::prompt_password("Passphrase: ").map_err(|error| {
        anyhow::anyhow!(
            "cannot read the passphrase here ({error}).\nrun this in a terminal window, or set the RL_PASSPHRASE variable"
        )
    })?;
    if passphrase.is_empty() {
        bail!("the passphrase must not be empty");
    }
    if confirm {
        let again = rpassword::prompt_password("Confirm passphrase: ")?;
        if again != passphrase {
            bail!("the passphrases do not match");
        }
    }
    Ok(SecretString::new(passphrase.into()))
}

/// Label used in CLI output for an insert-or-update result.
pub fn outcome_label(outcome: Upsert) -> &'static str {
    match outcome {
        Upsert::Inserted => "added",
        Upsert::Updated => "updated",
    }
}

/// Run the command line interface.
pub async fn run(cli: Cli) -> Result<()> {
    let Cli {
        vault: vault_flag,
        debug: _,
        command,
    } = cli;
    let command = command.unwrap_or(Commands::Shell);

    match command {
        Commands::Init { force } => {
            let path = resolve_vault(vault_flag)?;
            init::run(&path, force)
        }
        Commands::Rekey => {
            let path = resolve_vault(vault_flag)?;
            rekey::run(&path)
        }
        Commands::Screenshot(args) => {
            let path = resolve_vault(vault_flag)?;
            let passphrase = prompt_passphrase(false)?;
            let mut opened = vault::open(&path, &passphrase)?;
            let store = Store::open(&opened.db_path)?;
            let outcome = screenshot::run(&store, args).await;
            drop(store);
            opened.seal()?;
            outcome
        }
        Commands::Shell => {
            let path = resolve_vault(vault_flag)?;
            ensure_vault(&path)?;
            let passphrase = prompt_passphrase(false)?;
            let mut opened = vault::open(&path, &passphrase)?;
            let store = Store::open(&opened.db_path)?;
            let outcome = crate::shell::run(&store, &opened.db_path, &path).await;
            drop(store);
            opened.seal()?;
            outcome
        }
        Commands::Tui => {
            let path = resolve_vault(vault_flag)?;
            ensure_vault(&path)?;
            let passphrase = prompt_passphrase(false)?;
            let mut opened = vault::open(&path, &passphrase)?;
            let outcome = tui::run(&opened.db_path);
            opened.seal()?;
            outcome
        }
        Commands::Scan(args) => {
            let path = resolve_vault(vault_flag)?;
            let passphrase = prompt_passphrase(false)?;
            let mut opened = vault::open(&path, &passphrase)?;
            let store = Store::open(&opened.db_path)?;
            let outcome = scan::run_scan(&store, args).await;
            drop(store);
            opened.seal()?;
            outcome
        }
        Commands::Discover(args) => {
            let path = resolve_vault(vault_flag)?;
            let passphrase = prompt_passphrase(false)?;
            let mut opened = vault::open(&path, &passphrase)?;
            let store = Store::open(&opened.db_path)?;
            let outcome = scan::run_discover(&store, args).await;
            drop(store);
            opened.seal()?;
            outcome
        }
        Commands::Serve(args) => {
            let path = resolve_vault(vault_flag)?;
            ensure_vault(&path)?;
            let passphrase = prompt_passphrase(false)?;
            let mut opened = vault::open(&path, &passphrase)?;
            let store = Store::open(&opened.db_path)?;
            let outcome = serve::run(store, args).await;
            opened.seal()?;
            outcome
        }
        Commands::Payload(args) => payload::run_payload(args),
        Commands::Checklist(args) => payload::run_checklist(args),
        other => {
            let path = resolve_vault(vault_flag)?;
            let passphrase = prompt_passphrase(false)?;
            let mut opened = vault::open(&path, &passphrase)?;
            let store = Store::open(&opened.db_path)?;
            let outcome = dispatch(&store, other);
            drop(store);
            opened.seal()?;
            outcome
        }
    }
}

/// Give a clear message when the vault file is not there yet.
pub fn ensure_vault(path: &std::path::Path) -> Result<()> {
    if path.exists() {
        return Ok(());
    }
    bail!(
        "no vault at {}.\nrun `rl init` first to create one",
        path.display()
    )
}

fn dispatch(store: &Store, command: Commands) -> Result<()> {
    match command {
        Commands::Target { cmd } => target::run(store, cmd),
        Commands::Sub { cmd } => sub::run(store, cmd),
        Commands::Endpoint { cmd } => endpoint::run(store, cmd),
        Commands::Note { cmd } => note::run(store, cmd),
        Commands::Finding { cmd } => finding::run(store, cmd),
        Commands::Import(args) => import::run(store, args),
        Commands::Report(args) => report::run(store, args),
        Commands::Payload(_) | Commands::Checklist(_) => {
            bail!("command runs without a vault")
        }
        Commands::Init { .. }
        | Commands::Rekey
        | Commands::Screenshot(_)
        | Commands::Shell
        | Commands::Tui
        | Commands::Scan(_)
        | Commands::Discover(_)
        | Commands::Serve(_) => {
            bail!("command is handled before the vault is opened")
        }
    }
}
