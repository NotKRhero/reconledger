//! katana JSONL importer.

use super::{endpoint_for_url, parse_lines, ImportStats, Importer};
use crate::store::Store;
use anyhow::Result;
use std::io::BufRead;

/// Importer for `katana -json` output.
pub struct Katana;

impl Importer for Katana {
    fn name(&self) -> &'static str {
        "katana"
    }

    fn import<R: BufRead>(&self, store: &Store, target_id: i64, reader: R) -> Result<ImportStats> {
        parse_lines(reader, |value| {
            let request = value.get("request");
            let response = value.get("response");
            let url = request
                .and_then(|r| r.get("url"))
                .and_then(|v| v.as_str())
                .or_else(|| value.get("url").and_then(|v| v.as_str()));
            let url = match url {
                Some(url) if !url.is_empty() => url,
                _ => return Ok(None),
            };
            let method = request
                .and_then(|r| r.get("method"))
                .and_then(|v| v.as_str())
                .unwrap_or("GET");
            let status = response
                .and_then(|r| r.get("status_code"))
                .and_then(|v| v.as_i64());
            let length = response
                .and_then(|r| r.get("content_length"))
                .and_then(|v| v.as_i64());
            let outcome = endpoint_for_url(store, target_id, url, method, status, length)?;
            Ok(Some(outcome))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn imports_crawled_endpoints() {
        let store = Store::open_in_memory().expect("store");
        let target = store.insert_target("acme", "", "").expect("target");
        let data = concat!(
            "{\"request\":{\"url\":\"https://acme.test/admin\",\"method\":\"GET\"},\"response\":{\"status_code\":200,\"content_length\":900}}\n",
            "{\"request\":{\"url\":\"https://acme.test/login\",\"method\":\"POST\"},\"response\":{\"status_code\":302}}\n",
            "broken\n",
            "{\"request\":{\"url\":\"https://acme.test/admin\",\"method\":\"GET\"},\"response\":{\"status_code\":200}}\n"
        );
        let stats = Katana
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
        let endpoints = store.list_endpoints(target).expect("endpoints");
        assert_eq!(endpoints.len(), 2);
        assert!(endpoints.iter().any(|ep| ep.method == "POST"));
    }
}
