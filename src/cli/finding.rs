//! `rl finding` commands.

use crate::cli::InputArgs;
use crate::store::Store;
use anyhow::Result;
use clap::Subcommand;

/// Subcommands of `rl finding`.
#[derive(Subcommand, Debug)]
pub enum FindingCmd {
    /// Add a finding to a target.
    Add {
        /// Target name.
        target: String,
        /// Finding title.
        #[arg(long)]
        title: String,
        /// Severity label.
        #[arg(long, default_value = "info")]
        severity: String,
        /// Optional CVSS score.
        #[arg(long)]
        cvss: Option<f64>,
        /// Source of the Markdown body.
        #[command(flatten)]
        input: InputArgs,
    },
    /// List the findings of a target.
    List {
        /// Target name.
        target: String,
    },
    /// Print a single finding.
    Show {
        /// Finding id.
        id: i64,
    },
}

/// Run a `finding` subcommand.
pub fn run(store: &Store, cmd: FindingCmd) -> Result<()> {
    match cmd {
        FindingCmd::Add {
            target,
            title,
            severity,
            cvss,
            input,
        } => {
            let target_id = store.target_id(&target)?;
            let body = if input.is_empty() {
                String::new()
            } else {
                input.read_to_string()?
            };
            let id = store.insert_finding(target_id, &title, &severity, cvss, "open", &body)?;
            println!("added finding {id}: {title} [{severity}]");
        }
        FindingCmd::List { target } => {
            let target_id = store.target_id(&target)?;
            let findings = store.list_findings_by_target(target_id)?;
            if findings.is_empty() {
                println!("no findings for {target}");
            }
            for finding in findings {
                println!(
                    "{}\t{}\t{}\t{}",
                    finding.id, finding.severity, finding.status, finding.title
                );
            }
        }
        FindingCmd::Show { id } => {
            let finding = store
                .get_finding(id)?
                .ok_or_else(|| crate::error::RlError::NotFound(format!("finding {id}")))?;
            println!("# {}", finding.title);
            println!("severity: {}", finding.severity);
            println!("status:   {}", finding.status);
            if let Some(cvss) = finding.cvss {
                println!("cvss:     {cvss}");
            }
            println!();
            println!("{}", finding.body_md);
        }
    }
    Ok(())
}
