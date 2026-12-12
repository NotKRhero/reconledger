//! Scope checked active checks.
//!
//! The scanner sends a small number of harmless requests to endpoints that are
//! already in the ledger. It looks for signs of a bug and writes a finding for
//! you to confirm. It never extracts data and never exploits a target.

pub mod checks;
pub mod discover;
pub mod live;
pub mod scope;

use crate::model::{Param, Target};
use crate::store::Store;
use anyhow::{Context, Result};
use clap::ValueEnum;
use std::time::Duration;

/// One kind of check the scanner can run.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum CheckKind {
    /// SQL injection, error based only.
    Sqli,
    /// Reflected cross site scripting.
    Xss,
    /// Open redirect.
    Redirect,
    /// CRLF injection.
    Crlf,
}

impl CheckKind {
    /// Every check, in run order.
    pub const ALL: [CheckKind; 4] = [
        CheckKind::Sqli,
        CheckKind::Xss,
        CheckKind::Redirect,
        CheckKind::Crlf,
    ];

    /// Label used in findings and output.
    pub fn label(self) -> &'static str {
        match self {
            CheckKind::Sqli => "SQL injection",
            CheckKind::Xss => "cross site scripting",
            CheckKind::Redirect => "open redirect",
            CheckKind::Crlf => "CRLF injection",
        }
    }
}

/// Settings of one scan.
#[derive(Debug, Clone)]
pub struct ScanOptions {
    /// Checks to run.
    pub checks: Vec<CheckKind>,
    /// Maximum number of endpoints to touch.
    pub max_endpoints: usize,
    /// Timeout of one request.
    pub timeout: Duration,
}

/// A single sign of a bug.
#[derive(Debug, Clone)]
pub struct Hit {
    /// Check that produced the hit.
    pub kind: CheckKind,
    /// Endpoint URL.
    pub url: String,
    /// Parameter name.
    pub param: String,
    /// Value that was sent.
    pub payload: String,
    /// What came back.
    pub evidence: String,
    /// Suggested severity.
    pub severity: &'static str,
    /// Suggested CVSS score.
    pub cvss: Option<f64>,
}

/// Counters and hits of one scan.
#[derive(Debug, Default)]
pub struct ScanSummary {
    /// Requests sent.
    pub requests: usize,
    /// Endpoints tested.
    pub endpoints: usize,
    /// Endpoints skipped because of method, scope or an error.
    pub skipped: usize,
    /// Every hit.
    pub hits: Vec<Hit>,
    /// Findings written to the ledger.
    pub new_findings: usize,
}

struct Response {
    status: u16,
    body: String,
    headers: Vec<(String, String)>,
}

impl Response {
    fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(key, _)| key.eq_ignore_ascii_case(name))
            .map(|(_, value)| value.as_str())
    }

    fn is_html(&self) -> bool {
        self.header("content-type")
            .map(|value| value.to_lowercase().contains("html"))
            .unwrap_or(false)
    }
}

async fn fetch(client: &reqwest::Client, url: &str) -> Result<Response> {
    let response = client.get(url).send().await?;
    let status = response.status().as_u16();
    let headers = response
        .headers()
        .iter()
        .map(|(key, value)| {
            (
                key.to_string(),
                value.to_str().unwrap_or_default().to_string(),
            )
        })
        .collect();
    let bytes = response.bytes().await?;
    let limit = bytes.len().min(512 * 1024);
    let body = String::from_utf8_lossy(&bytes[..limit]).to_string();
    Ok(Response {
        status,
        body,
        headers,
    })
}

/// Run every selected check against the GET endpoints of `target`.
pub async fn run(store: &Store, target: &Target, options: &ScanOptions) -> Result<ScanSummary> {
    if options.checks.is_empty() {
        anyhow::bail!("select at least one check");
    }
    if scope::entries(&target.scope).is_empty() {
        anyhow::bail!(
            "target {} has no scope. Add it with `rl target add {} --scope-file scope.txt`",
            target.name,
            target.name
        );
    }
    let client = reqwest::Client::builder()
        .timeout(options.timeout)
        .redirect(reqwest::redirect::Policy::none())
        .user_agent(format!(
            "reconledger/{} (scope checked, low rate)",
            env!("CARGO_PKG_VERSION")
        ))
        .build()
        .context("build the http client")?;

    let mut summary = ScanSummary::default();
    let mut jobs = Vec::new();
    for endpoint in store.list_endpoints(target.id)? {
        if jobs.len() >= options.max_endpoints {
            break;
        }
        if !endpoint.method.eq_ignore_ascii_case("GET") {
            summary.skipped += 1;
            continue;
        }
        if !scope::in_scope(&endpoint.url, &target.scope) {
            summary.skipped += 1;
            continue;
        }
        let mut names: Vec<String> = store
            .list_params_by_endpoint(endpoint.id)?
            .into_iter()
            .filter(|param| param.kind == "query")
            .map(|param| param.name)
            .collect();
        for name in checks::query_names(&endpoint.url) {
            if !names.contains(&name) {
                names.push(name);
            }
        }
        if names.is_empty() {
            continue;
        }
        jobs.push((endpoint.url.clone(), names));
    }

    for (url, names) in jobs {
        let baseline = match fetch(&client, &url).await {
            Ok(response) => {
                summary.requests += 1;
                response
            }
            Err(error) => {
                tracing::debug!("baseline request failed for {url}: {error}");
                summary.skipped += 1;
                continue;
            }
        };
        summary.endpoints += 1;
        for name in &names {
            for kind in &options.checks {
                let Some((payload, value)) = payload_for(*kind, &url, name) else {
                    continue;
                };
                let Some(probe_url) = checks::with_param(&url, name, &value) else {
                    continue;
                };
                tokio::time::sleep(Duration::from_millis(40)).await;
                let probe = match fetch(&client, &probe_url).await {
                    Ok(response) => {
                        summary.requests += 1;
                        response
                    }
                    Err(error) => {
                        tracing::debug!("probe failed for {probe_url}: {error}");
                        summary.skipped += 1;
                        continue;
                    }
                };
                if let Some(hit) = judge(*kind, &url, name, &payload, &baseline, &probe) {
                    if record(store, target, &hit)? {
                        summary.new_findings += 1;
                    }
                    summary.hits.push(hit);
                }
            }
        }
    }
    Ok(summary)
}

fn payload_for(kind: CheckKind, url: &str, name: &str) -> Option<(String, String)> {
    match kind {
        CheckKind::Sqli => {
            let original = param_value(url, name).unwrap_or_default();
            let payload = format!("{original}'");
            Some((payload.clone(), payload))
        }
        CheckKind::Xss => Some(("<rlcanary01>".to_string(), "<rlcanary01>".to_string())),
        CheckKind::Redirect => {
            if !checks::looks_like_redirect(name) {
                return None;
            }
            Some((
                "https://rl-canary.example/".to_string(),
                "https://rl-canary.example/".to_string(),
            ))
        }
        CheckKind::Crlf => Some((
            "\\r\\nX-RL-Canary: 1".to_string(),
            "\r\nX-RL-Canary: 1".to_string(),
        )),
    }
}

fn param_value(url: &str, name: &str) -> Option<String> {
    reqwest::Url::parse(url)
        .ok()?
        .query_pairs()
        .find(|(key, _)| key == name)
        .map(|(_, value)| value.into_owned())
}

fn judge(
    kind: CheckKind,
    url: &str,
    name: &str,
    payload: &str,
    baseline: &Response,
    probe: &Response,
) -> Option<Hit> {
    match kind {
        CheckKind::Sqli => {
            let signature = checks::sql_error(&probe.body)?;
            if checks::sql_error(&baseline.body).is_some() {
                return None;
            }
            Some(Hit {
                kind,
                url: url.to_string(),
                param: name.to_string(),
                payload: payload.to_string(),
                evidence: format!(
                    "status {} with database error text: \"{}\"",
                    probe.status,
                    checks::clip(signature, 120)
                ),
                severity: "high",
                cvss: Some(8.1),
            })
        }
        CheckKind::Xss => {
            if !probe.is_html() || !checks::reflected_raw(&probe.body, "rlcanary01") {
                return None;
            }
            Some(Hit {
                kind,
                url: url.to_string(),
                param: name.to_string(),
                payload: payload.to_string(),
                evidence: format!(
                    "payload came back unchanged in an HTML page (status {})",
                    probe.status
                ),
                severity: "medium",
                cvss: Some(5.4),
            })
        }
        CheckKind::Redirect => {
            let location = probe.header("location")?;
            if probe.status < 300 || probe.status >= 400 {
                return None;
            }
            if !location.starts_with("https://rl-canary.example") {
                return None;
            }
            Some(Hit {
                kind,
                url: url.to_string(),
                param: name.to_string(),
                payload: payload.to_string(),
                evidence: format!("status {} with Location: {location}", probe.status),
                severity: "medium",
                cvss: Some(4.3),
            })
        }
        CheckKind::Crlf => {
            let header = probe.header("x-rl-canary")?;
            Some(Hit {
                kind,
                url: url.to_string(),
                param: name.to_string(),
                payload: payload.to_string(),
                evidence: format!("response carried the injected header: x-rl-canary: {header}"),
                severity: "medium",
                cvss: Some(5.0),
            })
        }
    }
}

fn record(store: &Store, target: &Target, hit: &Hit) -> Result<bool> {
    let title = format!("Possible {} in parameter {}", hit.kind.label(), hit.param);
    let exists = store
        .list_findings_by_target(target.id)?
        .iter()
        .any(|finding| finding.title == title && finding.body_md.contains(&hit.url));
    if exists {
        return Ok(false);
    }
    let body = format!(
        "**URL:** {url}\n\n**Parameter:** `{param}`\n\n**Payload sent:** `{payload}`\n\n**Evidence:** {evidence}\n\nLogged by an automatic check. Confirm by hand before you report it.",
        url = hit.url,
        param = hit.param,
        payload = hit.payload,
        evidence = hit.evidence
    );
    store.insert_finding(target.id, &title, hit.severity, hit.cvss, "open", &body)?;
    Ok(true)
}

/// Parameters of an endpoint that the scanner can test.
pub fn query_params(params: &[Param]) -> Vec<String> {
    params
        .iter()
        .filter(|param| param.kind == "query")
        .map(|param| param.name.clone())
        .collect()
}
