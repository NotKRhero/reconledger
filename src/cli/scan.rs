//! `rl scan` and `rl discover` commands.

use crate::scan::discover::{self, WORDLIST};
use crate::scan::{self, live, scope, CheckKind, ScanOptions};
use crate::store::{Store, Upsert};
use anyhow::{bail, Context, Result};
use clap::Args;
use std::io::{self, Write};
use std::path::PathBuf;
use std::time::Duration;

/// Arguments of `rl scan`.
#[derive(Args, Debug)]
pub struct ScanArgs {
    /// Target name.
    pub target: String,
    /// Checks to run.
    #[arg(long, value_enum, value_delimiter = ',', default_values_t = CheckKind::ALL)]
    pub checks: Vec<CheckKind>,
    /// Maximum number of endpoints to test.
    #[arg(long, default_value_t = 50)]
    pub max_endpoints: usize,
    /// Timeout of one request, in seconds.
    #[arg(long, default_value_t = 10)]
    pub timeout: u64,
    /// Do not ask for confirmation.
    #[arg(long)]
    pub yes: bool,
}

/// Arguments of `rl discover`.
#[derive(Args, Debug)]
pub struct DiscoverArgs {
    /// Target name.
    pub target: String,
    /// Domain to search. Defaults to the first domain in the scope text.
    #[arg(long)]
    pub domain: Option<String>,
    /// File with one word per line. Defaults to the built-in list.
    #[arg(long, value_name = "FILE")]
    pub wordlist: Option<PathBuf>,
    /// Lookups that run at the same time.
    #[arg(long, default_value_t = 20)]
    pub concurrency: usize,
    /// Timeout of one lookup, in seconds.
    #[arg(long, default_value_t = 5)]
    pub timeout: u64,
    /// Also check which hosts answer HTTP, and save them as endpoints.
    #[arg(long)]
    pub http: bool,
}

/// Run `rl scan`.
pub async fn run_scan(store: &Store, args: ScanArgs) -> Result<()> {
    let target = store
        .target_by_name(&args.target)?
        .with_context(|| format!("target not found: {}", args.target))?;
    let endpoints = store.list_endpoints(target.id)?;
    println!(
        "target {} · {} endpoints · checks: {}",
        target.name,
        endpoints.len(),
        args.checks
            .iter()
            .map(|kind| kind.label())
            .collect::<Vec<_>>()
            .join(", ")
    );
    println!("scope: {}", target.scope.trim().replace('\n', " | "));
    if !args.yes && !confirm("Send requests to the in-scope endpoints?")? {
        println!("cancelled");
        return Ok(());
    }

    let options = ScanOptions {
        checks: args.checks,
        max_endpoints: args.max_endpoints,
        timeout: Duration::from_secs(args.timeout),
    };
    let summary = scan::run(store, &target, &options).await?;

    println!(
        "\n{} endpoints tested, {} requests, {} skipped",
        summary.endpoints, summary.requests, summary.skipped
    );
    for hit in &summary.hits {
        println!(
            "[{}] {}  {}  param {}  payload {}",
            hit.severity,
            hit.kind.label(),
            hit.url,
            hit.param,
            hit.payload.replace(['\r', '\n'], " ")
        );
        println!("       {}", hit.evidence);
    }
    println!(
        "\n{} hits, {} new findings written",
        summary.hits.len(),
        summary.new_findings
    );
    if summary.hits.is_empty() {
        println!("No signs found. This does not prove the target is safe.");
    }
    Ok(())
}

/// Run `rl discover`.
pub async fn run_discover(store: &Store, args: DiscoverArgs) -> Result<()> {
    let target = store
        .target_by_name(&args.target)?
        .with_context(|| format!("target not found: {}", args.target))?;
    let domain = match args.domain {
        Some(domain) => domain,
        None => scope::scope_domain(&target.scope).with_context(|| {
            format!(
                "no domain in the scope of {}. Add a scope or pass --domain",
                target.name
            )
        })?,
    };
    let domain = scope::normalize_host(&domain);
    let words = match &args.wordlist {
        Some(path) => read_words(path)?,
        None => WORDLIST.iter().map(|word| word.to_string()).collect(),
    };
    if words.is_empty() {
        bail!("the word list is empty");
    }
    println!(
        "discovering {domain} with {} words, {} at a time",
        words.len(),
        args.concurrency
    );
    let result = discover::discover(
        &domain,
        &words,
        args.concurrency,
        Duration::from_secs(args.timeout),
    )
    .await?;
    if !result.wildcard.is_empty() {
        println!(
            "warning: wildcard DNS answers for every name ({}). Some results may be false.",
            result
                .wildcard
                .iter()
                .map(|ip| ip.to_string())
                .collect::<Vec<_>>()
                .join(", ")
        );
    }
    let mut added = 0;
    let mut updated = 0;
    for host in &result.found {
        match store.upsert_subdomain(target.id, host, "rl-discover", false, &[])? {
            Upsert::Inserted => added += 1,
            Upsert::Updated => updated += 1,
        }
    }
    println!(
        "{} hosts resolved · {added} added, {updated} updated",
        result.found.len()
    );
    for host in &result.found {
        println!("  {host}");
    }
    if args.http && !result.found.is_empty() {
        check_http(
            store,
            target.id,
            &result.found,
            Duration::from_secs(args.timeout),
        )
        .await?;
    }
    Ok(())
}

async fn check_http(
    store: &Store,
    target_id: i64,
    hosts: &[String],
    timeout: Duration,
) -> Result<()> {
    let live = live::probe(store, target_id, hosts, timeout).await?;
    for host in &live {
        println!("  live: {} {}", host.status, host.url);
    }
    println!(
        "{} hosts answered HTTP and were saved as endpoints",
        live.len()
    );
    Ok(())
}

fn read_words(path: &std::path::Path) -> Result<Vec<String>> {
    let text = std::fs::read_to_string(path)
        .with_context(|| format!("read word list {}", path.display()))?;
    Ok(text
        .lines()
        .map(|line| line.trim().to_string())
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .collect())
}

fn confirm(question: &str) -> Result<bool> {
    print!("{question} [y/N] ");
    io::stdout().flush()?;
    let mut line = String::new();
    io::stdin().read_line(&mut line)?;
    Ok(matches!(line.trim().to_lowercase().as_str(), "y" | "yes"))
}
