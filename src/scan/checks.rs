//! Pure helper functions used by the scanner.
//!
//! They are separate from the network code so they can be tested without a
//! target.

/// Database error strings. A hit means the input probably reached SQL.
pub const SQL_ERRORS: [&str; 14] = [
    "you have an error in your sql syntax",
    "unclosed quotation mark",
    "quoted string not properly terminated",
    "sqlstate[",
    "ora-00933",
    "ora-01756",
    "pg_query",
    "syntax error at or near",
    "sqlite error",
    "sqlite3::",
    "warning: mysql",
    "mysqli_sql_exception",
    "unterminated string literal",
    "invalid input syntax for type",
];

/// Parameter names that commonly carry a redirect target.
pub const REDIRECT_PARAMS: [&str; 12] = [
    "url",
    "uri",
    "next",
    "redirect",
    "redirect_uri",
    "redirect_url",
    "return",
    "returnurl",
    "return_url",
    "continue",
    "dest",
    "destination",
];

/// Return the first SQL error signature found in `body`.
pub fn sql_error(body: &str) -> Option<&'static str> {
    let lower = body.to_lowercase();
    SQL_ERRORS
        .iter()
        .find(|signature| lower.contains(*signature))
        .copied()
}

/// True when the payload came back unchanged, so `<` and `>` are not encoded.
pub fn reflected_raw(body: &str, canary: &str) -> bool {
    body.contains(&format!("<{canary}>"))
}

/// True when the payload came back HTML encoded.
pub fn reflected_encoded(body: &str, canary: &str) -> bool {
    let lower = body.to_lowercase();
    lower.contains(&format!("&lt;{canary}&gt;")) || lower.contains("&amp;lt;")
}

/// True when a parameter name looks like a redirect target.
pub fn looks_like_redirect(name: &str) -> bool {
    let lower = name.to_lowercase();
    REDIRECT_PARAMS
        .iter()
        .any(|candidate| lower == *candidate || lower.ends_with(candidate))
}

/// Replace the value of one query parameter and keep the rest.
pub fn with_param(url: &str, name: &str, value: &str) -> Option<String> {
    let mut parsed = reqwest::Url::parse(url).ok()?;
    let pairs: Vec<(String, String)> = parsed
        .query_pairs()
        .map(|(key, val)| (key.into_owned(), val.into_owned()))
        .collect();
    parsed.set_query(None);
    {
        let mut query = parsed.query_pairs_mut();
        for (key, val) in pairs {
            if key == name {
                query.append_pair(&key, value);
            } else {
                query.append_pair(&key, &val);
            }
        }
    }
    Some(parsed.to_string())
}

/// Query parameter names present in a URL.
pub fn query_names(url: &str) -> Vec<String> {
    reqwest::Url::parse(url)
        .map(|parsed| {
            parsed
                .query_pairs()
                .map(|(key, _)| key.into_owned())
                .collect::<Vec<String>>()
        })
        .unwrap_or_default()
}

/// Shorten text for the evidence line of a finding.
pub fn clip(text: &str, limit: usize) -> String {
    let cleaned = text.replace(['\n', '\r'], " ");
    if cleaned.chars().count() <= limit {
        return cleaned;
    }
    let mut out: String = cleaned.chars().take(limit).collect();
    out.push('…');
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_sql_errors() {
        assert!(sql_error("Warning: mysql_fetch_array(): ...").is_some());
        assert_eq!(
            sql_error("You have an error in your SQL syntax near '1''"),
            Some("you have an error in your sql syntax")
        );
        assert!(sql_error("<html>all good</html>").is_none());
    }

    #[test]
    fn detects_reflection() {
        assert!(reflected_raw("<p><rlcanary1></p>", "rlcanary1"));
        assert!(!reflected_raw("&lt;rlcanary1&gt;", "rlcanary1"));
        assert!(reflected_encoded("&lt;rlcanary1&gt;", "rlcanary1"));
    }

    #[test]
    fn builds_urls_with_new_values() {
        let url = with_param("https://a.test/x?q=1&page=2", "q", "<c>").expect("url");
        assert!(url.contains("q=%3Cc%3E") || url.contains("q=<c>"));
        assert!(url.contains("page=2"));
        assert_eq!(query_names("https://a.test/?a=1&b=2"), vec!["a", "b"]);
        assert!(with_param("not a url", "q", "1").is_none());
    }

    #[test]
    fn matches_redirect_names_and_clips() {
        assert!(looks_like_redirect("next"));
        assert!(looks_like_redirect("return_url"));
        assert!(!looks_like_redirect("email"));
        assert_eq!(clip("a\nb", 10), "a b");
        assert_eq!(clip("abcdef", 3), "abc…");
    }
}
