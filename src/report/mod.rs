//! Markdown report rendering with embedded Tera templates.

use crate::error::RlError;
use crate::model::{Endpoint, Finding, Note, ParamView, Screenshot, Subdomain, Target};
use crate::store::Store;
use anyhow::Result;
use clap::ValueEnum;
use serde::Serialize;
use std::path::Path;
use tera::{Context as TeraContext, Tera};

const GENERIC: &str = include_str!("templates/generic.md.tera");
const HACKERONE: &str = include_str!("templates/hackerone.md.tera");
const BUGCROWD: &str = include_str!("templates/bugcrowd.md.tera");

/// Output format of `rl report`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum ReportFormat {
    /// Neutral internal report.
    Generic,
    /// HackerOne style submission.
    HackerOne,
    /// Bugcrowd style submission.
    Bugcrowd,
}

impl ReportFormat {
    /// Template name registered with Tera.
    pub fn template_name(self) -> &'static str {
        match self {
            ReportFormat::Generic => "generic.md",
            ReportFormat::HackerOne => "hackerone.md",
            ReportFormat::Bugcrowd => "bugcrowd.md",
        }
    }

    /// Lower case label used in file names.
    pub fn as_str(self) -> &'static str {
        match self {
            ReportFormat::Generic => "generic",
            ReportFormat::HackerOne => "hackerone",
            ReportFormat::Bugcrowd => "bugcrowd",
        }
    }
}

impl std::fmt::Display for ReportFormat {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Every value a template can use.
#[derive(Debug, Clone, Serialize)]
pub struct ReportContext {
    /// The target itself.
    pub target: Target,
    /// All subdomains of the target.
    pub subdomains: Vec<Subdomain>,
    /// All endpoints of the target.
    pub endpoints: Vec<Endpoint>,
    /// All parameters, joined with endpoint URLs.
    pub params: Vec<ParamView>,
    /// All notes of the target.
    pub notes: Vec<Note>,
    /// All findings of the target.
    pub findings: Vec<Finding>,
    /// All screenshots of the target, metadata only.
    pub screenshots: Vec<Screenshot>,
    /// Timestamp printed in the report.
    pub generated_at: String,
    /// Version of the tool.
    pub generated_by: String,
}

/// Collect every row that belongs to a target.
pub fn build_context(store: &Store, target_id: i64, generated_at: String) -> Result<ReportContext> {
    let target = store
        .get_target(target_id)?
        .ok_or_else(|| RlError::NotFound(format!("target {target_id}")))?;
    Ok(ReportContext {
        target,
        subdomains: store.list_subdomains(target_id)?,
        endpoints: store.list_endpoints(target_id)?,
        params: store.list_params_by_target(target_id)?,
        notes: store.list_notes_by_target(target_id)?,
        findings: store.list_findings_by_target(target_id)?,
        screenshots: store.list_screenshots_by_target(target_id)?,
        generated_at,
        generated_by: env!("CARGO_PKG_VERSION").to_string(),
    })
}

/// Render a report as Markdown.
pub fn render(format: ReportFormat, context: &ReportContext) -> Result<String> {
    let mut tera = Tera::default();
    tera.add_raw_templates(vec![
        ("generic.md", GENERIC),
        ("hackerone.md", HACKERONE),
        ("bugcrowd.md", BUGCROWD),
    ])
    .map_err(|error| RlError::Template(error.to_string()))?;
    let tera_context = TeraContext::from_serialize(context)
        .map_err(|error| RlError::Template(error.to_string()))?;
    let rendered = tera
        .render(format.template_name(), &tera_context)
        .map_err(|error| RlError::Template(error.to_string()))?;
    Ok(rendered)
}

/// Suggested file name for a report, safe on every platform.
pub fn file_name(target: &str, format: ReportFormat) -> String {
    let cleaned: String = target
        .chars()
        .map(|ch| {
            if ch.is_ascii_alphanumeric() || ch == '-' || ch == '_' {
                ch
            } else {
                '-'
            }
        })
        .collect();
    let cleaned = if cleaned.is_empty() {
        "target".to_string()
    } else {
        cleaned
    };
    format!("{cleaned}-{}.md", format.as_str())
}

/// Write the report to stdout, or to `out` when given.
pub fn write_output(content: &str, out: Option<&Path>) -> Result<()> {
    match out {
        Some(path) => {
            std::fs::write(path, content)?;
            println!("wrote {}", path.display());
        }
        None => print!("{content}"),
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_all_formats() {
        let store = Store::open_in_memory().expect("store");
        let target = store
            .insert_target("acme", "*.acme.test", "")
            .expect("target");
        store
            .insert_finding(target, "XSS", "high", Some(6.1), "open", "reflected")
            .expect("finding");
        let context = build_context(&store, target, "2026-01-01".to_string()).expect("context");
        for format in [
            ReportFormat::Generic,
            ReportFormat::HackerOne,
            ReportFormat::Bugcrowd,
        ] {
            let output = render(format, &context).expect("render");
            assert!(output.contains("acme"));
            assert!(output.contains("XSS"));
        }
    }

    #[test]
    fn format_names_are_stable() {
        assert_eq!(ReportFormat::HackerOne.as_str(), "hackerone");
        assert_eq!(ReportFormat::Bugcrowd.template_name(), "bugcrowd.md");
    }

    #[test]
    fn file_names_are_safe() {
        assert_eq!(
            file_name("acme.test", ReportFormat::Generic),
            "acme-test-generic.md"
        );
        assert_eq!(
            file_name("a/b", ReportFormat::HackerOne),
            "a-b-hackerone.md"
        );
    }
}
