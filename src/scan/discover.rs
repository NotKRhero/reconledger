//! Subdomain discovery with DNS lookups.
//!
//! The tool tries a built-in word list (or your own file) and keeps the names
//! that resolve. It also detects a wildcard DNS record, so a `*.example.com`
//! catch-all does not fill the ledger with false hosts.

use anyhow::Result;
use std::net::IpAddr;
use std::time::Duration;

/// Common subdomain names. Small on purpose: fast and quiet by default.
pub const WORDLIST: &[&str] = &[
    "www",
    "api",
    "app",
    "admin",
    "dev",
    "staging",
    "stage",
    "test",
    "testing",
    "beta",
    "alpha",
    "demo",
    "prod",
    "portal",
    "dashboard",
    "panel",
    "login",
    "auth",
    "sso",
    "oauth",
    "account",
    "accounts",
    "billing",
    "pay",
    "payments",
    "checkout",
    "shop",
    "store",
    "cart",
    "blog",
    "news",
    "docs",
    "help",
    "support",
    "status",
    "cdn",
    "static",
    "assets",
    "media",
    "images",
    "img",
    "files",
    "upload",
    "uploads",
    "download",
    "downloads",
    "ftp",
    "mail",
    "email",
    "smtp",
    "imap",
    "webmail",
    "mx",
    "ns1",
    "ns2",
    "dns",
    "vpn",
    "remote",
    "git",
    "gitlab",
    "github",
    "ci",
    "jenkins",
    "build",
    "deploy",
    "monitor",
    "grafana",
    "kibana",
    "prometheus",
    "metrics",
    "logs",
    "db",
    "database",
    "mysql",
    "postgres",
    "redis",
    "cache",
    "queue",
    "mq",
    "kafka",
    "elastic",
    "search",
    "internal",
    "intranet",
    "corp",
    "office",
    "vpn2",
    "proxy",
    "gateway",
    "gw",
    "edge",
    "lb",
    "api2",
    "v1",
    "v2",
    "sandbox",
    "preview",
    "review",
    "staging2",
    "uat",
    "qa",
    "partner",
];

/// Result of one discovery run.
#[derive(Debug, Clone)]
pub struct Discovery {
    /// Domain that was searched.
    pub domain: String,
    /// Hosts that resolve to a real address.
    pub found: Vec<String>,
    /// Addresses returned by the wildcard probe, empty when there is none.
    pub wildcard: Vec<IpAddr>,
}

/// Search `domain` for every word in `words`.
pub async fn discover(
    domain: &str,
    words: &[String],
    concurrency: usize,
    timeout: Duration,
) -> Result<Discovery> {
    let wildcard = resolve(
        &format!("rl-wildcard-{}.{domain}", rand::random::<u32>()),
        timeout,
    )
    .await;
    let mut found = Vec::new();
    for chunk in words.chunks(concurrency.max(1)) {
        let mut tasks = tokio::task::JoinSet::new();
        for word in chunk {
            let host = format!("{}.{}", word.trim().trim_matches('.'), domain);
            tasks.spawn(async move {
                let ips = resolve(&host, timeout).await;
                (host, ips)
            });
        }
        while let Some(result) = tasks.join_next().await {
            if let Ok((host, ips)) = result {
                if ips.is_empty() {
                    continue;
                }
                if !wildcard.is_empty() && ips.iter().all(|ip| wildcard.contains(ip)) {
                    continue;
                }
                found.push(host);
            }
        }
    }
    found.sort();
    found.dedup();
    Ok(Discovery {
        domain: domain.to_string(),
        found,
        wildcard,
    })
}

/// Resolve a host to every address it has. Returns an empty list on failure.
pub async fn resolve(host: &str, timeout: Duration) -> Vec<IpAddr> {
    let target = (host, 443u16);
    match tokio::time::timeout(timeout, tokio::net::lookup_host(target)).await {
        Ok(Ok(addresses)) => addresses.map(|address| address.ip()).collect(),
        _ => Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wordlist_is_clean() {
        assert!(WORDLIST.len() >= 60);
        for word in WORDLIST {
            assert!(!word.contains('.'));
            assert_eq!(*word, word.trim());
        }
        let unique: std::collections::HashSet<_> = WORDLIST.iter().collect();
        assert_eq!(unique.len(), WORDLIST.len());
    }
}
