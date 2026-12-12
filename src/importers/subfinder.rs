//! subfinder JSONL importer.

use super::{parse_lines, ImportStats, Importer};
use crate::store::Store;
use anyhow::Result;
use std::io::BufRead;

/// Importer for `subfinder -json` output.
pub struct Subfinder;

impl Importer for Subfinder {
    fn name(&self) -> &'static str {
        "subfinder"
    }

    fn import<R: BufRead>(&self, store: &Store, target_id: i64, reader: R) -> Result<ImportStats> {
        parse_lines(reader, |value| {
            let host = value.get("host").and_then(|v| v.as_str());
            let source = value
                .get("source")
                .and_then(|v| v.as_str())
                .unwrap_or("subfinder");
            match host {
                Some(host) if !host.is_empty() => {
                    let outcome = store.upsert_subdomain(target_id, host, source, false, &[])?;
                    Ok(Some(outcome))
                }
                _ => Ok(None),
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn imports_hosts_and_skips_garbage() {
        let store = Store::open_in_memory().expect("store");
        let target = store.insert_target("acme", "", "").expect("target");
        let data = concat!(
            "{\"host\":\"www.acme.test\",\"source\":\"crtsh\"}\n",
            "not json\n",
            "{\"host\":\"api.acme.test\",\"source\":\"amass\"}\n",
            "{\"host\":\"www.acme.test\",\"source\":\"crtsh\"}\n"
        );
        let stats = Subfinder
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
        assert_eq!(store.list_subdomains(target).expect("list").len(), 2);
    }
}
