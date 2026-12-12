//! Importers for common recon tool JSONL output.
//!
//! Every importer is line oriented: a malformed line is counted in `skipped`
//! and never aborts the run.

pub mod httpx;
pub mod katana;
pub mod nuclei;
pub mod subfinder;

use crate::store::{Store, Upsert};
use anyhow::Result;
use serde_json::Value;
use std::io::BufRead;

/// Counters returned by every importer.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct ImportStats {
    /// Number of newly created rows.
    pub added: usize,
    /// Number of updated rows.
    pub updated: usize,
    /// Number of lines that were malformed or unusable.
    pub skipped: usize,
}

impl ImportStats {
    /// Add another importer's counters to this one.
    pub fn merge(&mut self, other: ImportStats) {
        self.added += other.added;
        self.updated += other.updated;
        self.skipped += other.skipped;
    }
}

/// A tool specific JSONL importer.
pub trait Importer {
    /// Tool name used in CLI output.
    fn name(&self) -> &'static str;

    /// Read JSON lines from `reader` and write them into the ledger.
    fn import<R: BufRead>(&self, store: &Store, target_id: i64, reader: R) -> Result<ImportStats>;
}

pub(crate) fn parse_lines<R: BufRead>(
    mut reader: R,
    mut apply: impl FnMut(&Value) -> Result<Option<Upsert>>,
) -> Result<ImportStats> {
    let mut stats = ImportStats::default();
    let mut line = String::new();
    loop {
        line.clear();
        let read = reader.read_line(&mut line)?;
        if read == 0 {
            break;
        }
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        match serde_json::from_str::<Value>(trimmed) {
            Ok(value) => match apply(&value)? {
                Some(Upsert::Inserted) => stats.added += 1,
                Some(Upsert::Updated) => stats.updated += 1,
                None => stats.skipped += 1,
            },
            Err(error) => {
                tracing::debug!("skipping malformed json line: {error}");
                stats.skipped += 1;
            }
        }
    }
    Ok(stats)
}

pub(crate) fn host_from_url(url: &str) -> Option<String> {
    let rest = url.split_once("://").map(|(_, tail)| tail).unwrap_or(url);
    let authority = rest.split(['/', '?', '#']).next().unwrap_or(rest);
    let host_port = authority.rsplit('@').next().unwrap_or(authority);
    let host = if host_port.starts_with('[') {
        host_port
    } else {
        host_port.split(':').next().unwrap_or(host_port)
    };
    if host.is_empty() {
        None
    } else {
        Some(host.to_string())
    }
}

pub(crate) fn endpoint_for_url(
    store: &Store,
    target_id: i64,
    url: &str,
    method: &str,
    status: Option<i64>,
    content_length: Option<i64>,
) -> Result<Upsert> {
    let subdomain_id = match host_from_url(url) {
        Some(host) => store.find_subdomain(target_id, &host)?,
        None => None,
    };
    store.upsert_endpoint(target_id, subdomain_id, url, method, status, content_length)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_hosts_from_urls() {
        assert_eq!(
            host_from_url("https://api.example.com:8443/v1?q=1"),
            Some("api.example.com".to_string())
        );
        assert_eq!(
            host_from_url("example.com/path"),
            Some("example.com".to_string())
        );
        assert_eq!(
            host_from_url("https://user:pw@host.test/x"),
            Some("host.test".to_string())
        );
        assert_eq!(host_from_url(""), None);
    }
}
