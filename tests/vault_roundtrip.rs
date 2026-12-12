use reconledger::store::Store;
use reconledger::vault;
use secrecy::SecretString;
use tempfile::TempDir;

#[test]
fn vault_roundtrip_keeps_rows_and_cleans_temp() {
    let dir = TempDir::new().expect("temp dir");
    let vault_path = dir.path().join("vault.age");
    let passphrase = SecretString::new("correct horse battery staple".to_string().into());

    vault::init(&vault_path, &passphrase).expect("init vault");
    assert!(vault_path.exists());

    {
        let opened = vault::open(&vault_path, &passphrase).expect("open vault");
        let store = Store::open(&opened.db_path).expect("open store");
        store
            .insert_target("acme", "*.acme.test", "first pass")
            .expect("insert target");
        store
            .upsert_subdomain(
                store.target_id("acme").expect("target id"),
                "www.acme.test",
                "test",
                true,
                &[],
            )
            .expect("insert subdomain");
        drop(store);
        drop(opened);
    }

    {
        let opened = vault::open(&vault_path, &passphrase).expect("reopen vault");
        let store = Store::open(&opened.db_path).expect("open store");
        let names: Vec<String> = store
            .list_targets()
            .expect("list targets")
            .into_iter()
            .map(|target| target.name)
            .collect();
        assert_eq!(names, vec!["acme".to_string()]);
        let subdomains = store
            .list_subdomains(store.target_id("acme").expect("target id"))
            .expect("list subdomains");
        assert_eq!(subdomains.len(), 1);
        assert_eq!(subdomains[0].host, "www.acme.test");
        drop(store);
        drop(opened);
    }

    let leftovers: Vec<String> = std::fs::read_dir(std::env::temp_dir())
        .expect("read temp dir")
        .filter_map(|entry| entry.ok())
        .map(|entry| entry.file_name().to_string_lossy().to_string())
        .filter(|name| name.starts_with("reconledger-"))
        .collect();
    assert!(
        leftovers.is_empty(),
        "temporary work dirs were not removed: {leftovers:?}"
    );

    let wrong = SecretString::new("not the passphrase".to_string().into());
    assert!(vault::open(&vault_path, &wrong).is_err());
}
