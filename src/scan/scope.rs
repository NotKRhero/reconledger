//! Scope handling for active work.
//!
//! Every request made by the scanner must pass through [`in_scope`]. The scope
//! text is the same text you paste from the program brief: one entry per line,
//! `*.example.com` for wildcards, `example.com` for one host.

/// Lowercase a host or URL and drop the scheme, port, path and trailing dot.
pub fn normalize_host(input: &str) -> String {
    let trimmed = input.trim().to_lowercase();
    let no_scheme = match trimmed.split_once("://") {
        Some((_, rest)) => rest.to_string(),
        None => trimmed,
    };
    let authority = no_scheme
        .split(['/', '?', '#'])
        .next()
        .unwrap_or(&no_scheme)
        .to_string();
    let host_port = authority.rsplit('@').next().unwrap_or(&authority);
    let host = if host_port.starts_with('[') {
        host_port.to_string()
    } else {
        host_port.split(':').next().unwrap_or(host_port).to_string()
    };
    host.trim_end_matches('.').to_string()
}

/// Split scope text into entries, ignoring comments and blank lines.
pub fn entries(scope: &str) -> Vec<String> {
    scope
        .lines()
        .flat_map(|line| line.split([' ', ',', ';', '\t']))
        .map(|part| part.trim())
        .filter(|part| !part.is_empty() && !part.starts_with('#'))
        .map(normalize_host)
        .filter(|part| !part.is_empty())
        .collect()
}

/// True when `host` is allowed by the scope text.
pub fn in_scope(host: &str, scope: &str) -> bool {
    let host = normalize_host(host);
    if host.is_empty() {
        return false;
    }
    for entry in entries(scope) {
        if entry == host {
            return true;
        }
        if let Some(base) = entry.strip_prefix("*.") {
            if host == base || host.ends_with(&format!(".{base}")) {
                return true;
            }
        }
    }
    false
}

/// First plain domain in the scope text, used as the discovery root.
pub fn scope_domain(scope: &str) -> Option<String> {
    entries(scope)
        .into_iter()
        .map(|entry| entry.trim_start_matches("*.").to_string())
        .find(|entry| entry.contains('.') && !entry.contains('*'))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_urls_and_ports() {
        assert_eq!(
            normalize_host("https://API.Example.com:8443/x?y=1"),
            "api.example.com"
        );
        assert_eq!(normalize_host("example.com."), "example.com");
        assert_eq!(normalize_host("user@host.test"), "host.test");
    }

    #[test]
    fn exact_and_wildcard_entries() {
        let scope = "acme.test\n*.acme.test\n# comment\n";
        assert!(in_scope("acme.test", scope));
        assert!(in_scope("api.acme.test", scope));
        assert!(in_scope("https://v2.api.acme.test/x", scope));
        assert!(!in_scope("evil.test", scope));
        assert!(!in_scope("acme.test.evil.test", scope));
    }

    #[test]
    fn bare_domain_does_not_cover_subdomains() {
        assert!(!in_scope("api.acme.test", "acme.test"));
        assert!(in_scope("api.acme.test", "*.acme.test"));
        assert_eq!(scope_domain("*.acme.test"), Some("acme.test".to_string()));
        assert_eq!(
            scope_domain("*.example.com\nhttps://example.com"),
            Some("example.com".to_string())
        );
    }
}
