use reconledger::importers::{
    httpx::Httpx, katana::Katana, nuclei::Nuclei, subfinder::Subfinder, ImportStats, Importer,
};
use reconledger::store::Store;
use std::fs::File;
use std::io::BufReader;

fn open_fixture(name: &str) -> BufReader<File> {
    let path = format!("fixtures/{name}.jsonl");
    BufReader::new(File::open(&path).expect("open fixture"))
}

fn fresh_target() -> (Store, i64) {
    let store = Store::open_in_memory().expect("store");
    let target = store
        .insert_target("example.com", "*.example.com", "")
        .expect("target");
    (store, target)
}

#[test]
fn subfinder_fixture_counts() {
    let (store, target) = fresh_target();
    let stats = Subfinder
        .import(&store, target, open_fixture("subfinder"))
        .expect("import");
    assert_eq!(
        stats,
        ImportStats {
            added: 3,
            updated: 1,
            skipped: 1
        }
    );
    assert_eq!(store.list_subdomains(target).expect("list").len(), 3);
}

#[test]
fn httpx_fixture_counts() {
    let (store, target) = fresh_target();
    let stats = Httpx
        .import(&store, target, open_fixture("httpx"))
        .expect("import");
    assert_eq!(
        stats,
        ImportStats {
            added: 3,
            updated: 1,
            skipped: 1
        }
    );
    let endpoints = store.list_endpoints(target).expect("endpoints");
    assert_eq!(endpoints.len(), 3);
    let subdomains = store.list_subdomains(target).expect("subdomains");
    assert_eq!(subdomains.len(), 3);
    assert!(subdomains.iter().all(|sub| sub.alive));
    assert!(subdomains.iter().any(|sub| sub.tech.contains("react")));
}

#[test]
fn nuclei_fixture_counts() {
    let (store, target) = fresh_target();
    let stats = Nuclei
        .import(&store, target, open_fixture("nuclei"))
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
    assert!(findings
        .iter()
        .any(|finding| finding.severity == "critical"));
}

#[test]
fn katana_fixture_counts() {
    let (store, target) = fresh_target();
    let stats = Katana
        .import(&store, target, open_fixture("katana"))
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
    assert!(endpoints.iter().any(|endpoint| endpoint.method == "POST"));
}
