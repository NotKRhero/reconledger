//! nuclei JSONL importer.

use super::{parse_lines, ImportStats, Importer};
use crate::store::Store;
use anyhow::Result;
use std::io::BufRead;

/// Importer for `nuclei -json` output.
pub struct Nuclei;

impl Importer for Nuclei {
    fn name(&self) -> &'static str {
        "nuclei"
    }

    fn import<R: BufRead>(&self, store: &Store, target_id: i64, reader: R) -> Result<ImportStats> {
        parse_lines(reader, |value| {
            let info = value.get("info");
            let template = value
                .get("template-id")
                .and_then(|v| v.as_str())
                .unwrap_or("nuclei-template");
            let name = info
                .and_then(|info| info.get("name"))
                .and_then(|v| v.as_str())
                .unwrap_or(template);
            let severity = info
                .and_then(|info| info.get("severity"))
                .and_then(|v| v.as_str())
                .unwrap_or("info");
            let matched = value
                .get("matched-at")
                .and_then(|v| v.as_str())
                .or_else(|| value.get("host").and_then(|v| v.as_str()));
            let matched = match matched {
                Some(matched) if !matched.is_empty() => matched,
                _ => return Ok(None),
            };
            let body = format!("Template: `{template}`\n\nMatched at: {matched}");
            store.insert_finding(target_id, name, severity, None, "open", &body)?;
            Ok(Some(crate::store::Upsert::Inserted))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn imports_findings() {
        let store = Store::open_in_memory().expect("store");
        let target = store.insert_target("acme", "", "").expect("target");
        let data = concat!(
            "{\"template-id\":\"cve-2021-44228\",\"info\":{\"name\":\"Log4j RCE\",\"severity\":\"critical\"},\"matched-at\":\"https://api.acme.test/login\"}\n",
            "{\"template-id\":\"tech-detect\",\"info\":{\"name\":\"Nginx\",\"severity\":\"info\"},\"host\":\"https://www.acme.test\"}\n",
            "oops\n"
        );
        let stats = Nuclei
            .import(&store, target, Cursor::new(data))
            .expect("import");
        assert_eq!(
            stats,
            ImportStats {
                added: 2,
                updated: 0,
                skipped: 1
            }
        );
        let findings = store.list_findings_by_target(target).expect("findings");
        assert_eq!(findings.len(), 2);
        assert!(findings.iter().any(|f| f.severity == "critical"));
        assert!(findings[0].body_md.contains("Template:"));
    }
}
