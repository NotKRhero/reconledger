//! httpx JSONL importer.

use super::{endpoint_for_url, parse_lines, ImportStats, Importer};
use crate::store::Store;
use anyhow::Result;
use std::io::BufRead;

/// Importer for `httpx -json` output.
pub struct Httpx;

impl Importer for Httpx {
    fn name(&self) -> &'static str {
        "httpx"
    }

    fn import<R: BufRead>(&self, store: &Store, target_id: i64, reader: R) -> Result<ImportStats> {
        parse_lines(reader, |value| {
            let url = match value.get("url").and_then(|v| v.as_str()) {
                Some(url) if !url.is_empty() => url,
                _ => return Ok(None),
            };
            let status = value.get("status_code").and_then(|v| v.as_i64());
            let length = value.get("content_length").and_then(|v| v.as_i64());
            let tech: Vec<String> = value
                .get("tech")
                .and_then(|v| v.as_array())
                .map(|items| {
                    items
                        .iter()
                        .filter_map(|item| item.as_str().map(str::to_string))
                        .collect()
                })
                .unwrap_or_default();

            if let Some(host) = super::host_from_url(url) {
                store.upsert_subdomain(target_id, &host, "httpx", true, &tech)?;
            }
            let outcome = endpoint_for_url(store, target_id, url, "GET", status, length)?;
            Ok(Some(outcome))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn imports_live_hosts_and_endpoints() {
        let store = Store::open_in_memory().expect("store");
        let target = store.insert_target("acme", "", "").expect("target");
        let data = concat!(
            "{\"url\":\"https://www.acme.test/\",\"status_code\":200,\"content_length\":120,\"tech\":[\"nginx\"]}\n",
            "{\"url\":\"https://api.acme.test/v1\",\"status_code\":401,\"content_length\":4,\"tech\":[\"express\"]}\n",
            "garbage\n",
            "{\"url\":\"https://api.acme.test/v1\",\"status_code\":401,\"content_length\":4}\n"
        );
        let stats = Httpx
            .import(&store, target, Cursor::new(data))
            .expect("import");
        assert_eq!(
            stats,
            ImportStats {
                added: 2,
                updated: 1,
                skipped: 1
            }
        );
        let subdomains = store.list_subdomains(target).expect("subdomains");
        assert_eq!(subdomains.len(), 2);
        assert!(subdomains.iter().all(|sub| sub.alive));
        let endpoints = store.list_endpoints(target).expect("endpoints");
        assert_eq!(endpoints.len(), 2);
        assert!(endpoints.iter().any(|ep| ep.content_length == Some(4)));
    }
}
