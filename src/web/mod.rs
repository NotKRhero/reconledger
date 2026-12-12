//! Local web user interface.
//!
//! A small HTTP server on `127.0.0.1` with one page and a JSON API. The page
//! reads the ledger and can also add a target, find subdomains, run the
//! scanner and download a report. It needs no login, so it binds to loopback
//! only.

use crate::model::{Endpoint, Finding, Note, ParamView, Subdomain, Target, TargetSummary};
use crate::report::{self, ReportFormat};
use crate::scan::{self, discover, live, scope, CheckKind, ScanOptions};
use crate::store::{Store, Upsert};
use anyhow::{bail, Context, Result};
use serde::Serialize;
use serde_json::{json, Value};
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

const INDEX: &str = include_str!("index.html");
const MAX_BODY: usize = 2 * 1024 * 1024;

/// One target with every row that belongs to it.
#[derive(Debug, Serialize)]
pub struct TargetView {
    /// The target row.
    pub target: Target,
    /// Subdomains of the target.
    pub subdomains: Vec<Subdomain>,
    /// Endpoints of the target.
    pub endpoints: Vec<Endpoint>,
    /// Parameters joined with their endpoint.
    pub params: Vec<ParamView>,
    /// Notes of the target.
    pub notes: Vec<Note>,
    /// Findings of the target.
    pub findings: Vec<Finding>,
}

/// Everything the page shows.
#[derive(Debug, Serialize)]
pub struct Snapshot {
    /// Version of the tool.
    pub version: String,
    /// Per target counts.
    pub summaries: Vec<TargetSummary>,
    /// Full data for each target.
    pub targets: Vec<TargetView>,
}

/// Build the JSON snapshot served by the page.
pub fn snapshot(store: &Store) -> Result<Snapshot> {
    let summaries = store.target_summaries()?;
    let mut targets = Vec::new();
    for summary in &summaries {
        targets.push(TargetView {
            target: store
                .get_target(summary.id)?
                .context("target disappeared during snapshot")?,
            subdomains: store.list_subdomains(summary.id)?,
            endpoints: store.list_endpoints(summary.id)?,
            params: store.list_params_by_target(summary.id)?,
            notes: store.list_notes_by_target(summary.id)?,
            findings: store.list_findings_by_target(summary.id)?,
        });
    }
    Ok(Snapshot {
        version: env!("CARGO_PKG_VERSION").to_string(),
        summaries,
        targets,
    })
}

/// Serve the page and the JSON API until the process is stopped.
///
/// `open` asks the desktop to open the page in the default browser.
pub async fn serve(store: Store, port: u16, open: bool) -> Result<()> {
    let listener = TcpListener::bind(("127.0.0.1", port))
        .await
        .with_context(|| {
            format!(
                "cannot listen on 127.0.0.1:{port}: {}\nhint: the port may be in use or reserved by the system. Try another one, for example --port {fallback}",
                bind_hint(),
                fallback = if port == 8787 { 8788 } else { 8787 }
            )
        })?;
    let url = format!("http://127.0.0.1:{port}");
    println!("web ui: {url}");
    println!("add targets, find subdomains, scan and download reports on that page");
    println!("press ctrl-c to stop the server and seal the vault");
    if open {
        open_browser(&url);
    }
    // The ledger is a single SQLite connection, so requests are answered one
    // at a time. One local user never needs more.
    loop {
        let (mut socket, _) = listener.accept().await?;
        if let Err(error) = respond(&store, &mut socket).await {
            tracing::debug!("web request failed: {error:#}");
        }
    }
}

/// Ask the desktop to open a URL in the default browser.
pub fn open_browser(url: &str) {
    use std::process::{Command, Stdio};
    let program = if cfg!(windows) {
        "cmd"
    } else if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    };
    let mut command = Command::new(program);
    #[cfg(windows)]
    command.args(["/C", "start", ""]);
    let _ = command
        .arg(url)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
}

/// Platform note added to a failed bind.
fn bind_hint() -> &'static str {
    if cfg!(windows) {
        "on Windows some port ranges belong to Hyper-V, WSL or Docker. Run `netsh interface ipv4 show excludedportrange protocol=tcp` to see them"
    } else {
        "another program is probably already listening on it"
    }
}

struct Request {
    method: String,
    path: String,
    query: String,
    body: Vec<u8>,
}

struct Response {
    status: &'static str,
    content_type: &'static str,
    body: Vec<u8>,
    headers: Vec<(String, String)>,
}

impl Response {
    fn html(body: &str) -> Self {
        Self {
            status: "200 OK",
            content_type: "text/html; charset=utf-8",
            body: body.as_bytes().to_vec(),
            headers: Vec::new(),
        }
    }

    fn json(body: Value) -> Self {
        Self {
            status: "200 OK",
            content_type: "application/json",
            body: body.to_string().into_bytes(),
            headers: Vec::new(),
        }
    }

    fn empty() -> Self {
        Self {
            status: "204 No Content",
            content_type: "text/plain; charset=utf-8",
            body: Vec::new(),
            headers: Vec::new(),
        }
    }

    fn error(status: &'static str, message: &str) -> Self {
        Self {
            status,
            content_type: "application/json",
            body: json!({ "ok": false, "error": message })
                .to_string()
                .into_bytes(),
            headers: Vec::new(),
        }
    }

    fn download(name: &str, body: String) -> Self {
        Self {
            status: "200 OK",
            content_type: "text/markdown; charset=utf-8",
            body: body.into_bytes(),
            headers: vec![(
                "Content-Disposition".to_string(),
                format!("attachment; filename=\"{name}\""),
            )],
        }
    }
}

async fn respond(store: &Store, socket: &mut TcpStream) -> Result<()> {
    let request = read_request(socket).await?;
    let response = match route(store, &request).await {
        Ok(response) => response,
        Err(error) => Response::error("400 Bad Request", &format!("{error:#}")),
    };
    write_response(socket, &response).await
}

async fn route(store: &Store, request: &Request) -> Result<Response> {
    match (request.method.as_str(), request.path.as_str()) {
        ("GET", "/") | ("GET", "/index.html") => Ok(Response::html(INDEX)),
        ("GET", "/api/data") => Ok(Response::json(serde_json::to_value(snapshot(store)?)?)),
        ("GET", "/api/report") => report_download(store, request).await,
        ("POST", "/api/target") => add_target(store, request).await,
        ("POST", "/api/discover") => run_discovery(store, request).await,
        ("POST", "/api/scan") => run_scan(store, request).await,
        ("GET", "/favicon.ico") => Ok(Response::empty()),
        _ => Ok(Response::error("404 Not Found", "unknown page")),
    }
}

async fn add_target(store: &Store, request: &Request) -> Result<Response> {
    let body = parse_body(request)?;
    let name = text_field(&body, "name")?;
    let scope_text = body
        .get("scope")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string();
    let (id, outcome) = store.upsert_target(&name, &scope_text, "")?;
    Ok(Response::json(json!({
        "ok": true,
        "id": id,
        "name": name,
        "added": outcome == Upsert::Inserted,
    })))
}

async fn run_discovery(store: &Store, request: &Request) -> Result<Response> {
    let name = target_field(request)?;
    let target = store
        .target_by_name(&name)?
        .with_context(|| format!("target not found: {name}"))?;
    let domain = scope::scope_domain(&target.scope).with_context(|| {
        format!(
            "no domain in the scope of {}. Add a scope like acme.test or *.acme.test first",
            target.name
        )
    })?;
    let domain = scope::normalize_host(&domain);
    let words: Vec<String> = discover::WORDLIST
        .iter()
        .map(|word| (*word).to_string())
        .collect();
    let result = discover::discover(&domain, &words, 20, Duration::from_secs(5)).await?;
    let mut added = 0;
    let mut updated = 0;
    for host in &result.found {
        match store.upsert_subdomain(target.id, host, "rl-discover", false, &[])? {
            Upsert::Inserted => added += 1,
            Upsert::Updated => updated += 1,
        }
    }
    let live_hosts = live::probe(store, target.id, &result.found, Duration::from_secs(5)).await?;
    Ok(Response::json(json!({
        "ok": true,
        "domain": domain,
        "found": result.found.len(),
        "added": added,
        "updated": updated,
        "live": live_hosts.len(),
        "wildcard": !result.wildcard.is_empty(),
    })))
}

async fn run_scan(store: &Store, request: &Request) -> Result<Response> {
    let name = target_field(request)?;
    let target = store
        .target_by_name(&name)?
        .with_context(|| format!("target not found: {name}"))?;
    let options = ScanOptions {
        checks: CheckKind::ALL.to_vec(),
        max_endpoints: 50,
        timeout: Duration::from_secs(10),
    };
    let summary = scan::run(store, &target, &options).await?;
    let hits: Vec<Value> = summary
        .hits
        .iter()
        .map(|hit| {
            json!({
                "kind": hit.kind.label(),
                "url": hit.url,
                "param": hit.param,
                "payload": hit.payload,
                "evidence": hit.evidence,
                "severity": hit.severity,
            })
        })
        .collect();
    Ok(Response::json(json!({
        "ok": true,
        "endpoints": summary.endpoints,
        "requests": summary.requests,
        "skipped": summary.skipped,
        "new_findings": summary.new_findings,
        "hits": hits,
    })))
}

async fn report_download(store: &Store, request: &Request) -> Result<Response> {
    let name = query_value(&request.query, "target")
        .context("add ?target=<name> to the address to download a report")?;
    let format_name = query_value(&request.query, "format").unwrap_or_else(|| "generic".into());
    let format = match format_name.as_str() {
        "hackerone" => ReportFormat::HackerOne,
        "bugcrowd" => ReportFormat::Bugcrowd,
        _ => ReportFormat::Generic,
    };
    let target_id = store.target_id(&name)?;
    let context = report::build_context(store, target_id, store.now()?)?;
    let text = report::render(format, &context)?;
    Ok(Response::download(&report::file_name(&name, format), text))
}

fn target_field(request: &Request) -> Result<String> {
    let body = parse_body(request)?;
    text_field(&body, "target")
}

fn text_field(body: &Value, key: &str) -> Result<String> {
    let value = body
        .get(key)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .with_context(|| format!("the request needs a \"{key}\" value"))?;
    Ok(value.to_string())
}

fn parse_body(request: &Request) -> Result<Value> {
    if request.body.is_empty() {
        return Ok(json!({}));
    }
    serde_json::from_slice(&request.body).context("the request body is not valid JSON")
}

fn query_value(query: &str, key: &str) -> Option<String> {
    query.split('&').find_map(|pair| {
        let (name, value) = pair.split_once('=').unwrap_or((pair, ""));
        if name == key {
            Some(decode(value))
        } else {
            None
        }
    })
}

fn decode(value: &str) -> String {
    let bytes = value.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        match bytes[index] {
            b'%' if index + 2 < bytes.len() => {
                let pair = std::str::from_utf8(&bytes[index + 1..index + 3]).unwrap_or_default();
                match u8::from_str_radix(pair, 16) {
                    Ok(byte) => {
                        out.push(byte);
                        index += 3;
                    }
                    Err(_) => {
                        out.push(bytes[index]);
                        index += 1;
                    }
                }
            }
            b'+' => {
                out.push(b' ');
                index += 1;
            }
            byte => {
                out.push(byte);
                index += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).to_string()
}

fn header_end(buffer: &[u8]) -> Option<usize> {
    buffer.windows(4).position(|window| window == b"\r\n\r\n")
}

async fn read_request(socket: &mut TcpStream) -> Result<Request> {
    let mut buffer = Vec::new();
    let mut chunk = [0u8; 4096];
    let end = loop {
        let read = tokio::time::timeout(Duration::from_secs(10), socket.read(&mut chunk))
            .await
            .context("web request timed out")??;
        if read == 0 {
            bail!("the request closed before its header was complete");
        }
        buffer.extend_from_slice(&chunk[..read]);
        if let Some(end) = header_end(&buffer) {
            break end;
        }
        if buffer.len() > 64 * 1024 {
            bail!("the request header is too big");
        }
    };
    let head = String::from_utf8_lossy(&buffer[..end]).to_string();
    let mut lines = head.lines();
    let mut first = lines.next().unwrap_or_default().split_whitespace();
    let method = first.next().unwrap_or("GET").to_string();
    let target = first.next().unwrap_or("/").to_string();
    let (path, query) = match target.split_once('?') {
        Some((path, query)) => (path.to_string(), query.to_string()),
        None => (target, String::new()),
    };
    let length: usize = lines
        .filter_map(|line| {
            let (name, value) = line.split_once(':')?;
            if name.trim().eq_ignore_ascii_case("content-length") {
                value.trim().parse::<usize>().ok()
            } else {
                None
            }
        })
        .next()
        .unwrap_or(0);
    let mut body = buffer[end + 4..].to_vec();
    while body.len() < length && body.len() < MAX_BODY {
        let read = tokio::time::timeout(Duration::from_secs(10), socket.read(&mut chunk))
            .await
            .context("web request timed out")??;
        if read == 0 {
            break;
        }
        body.extend_from_slice(&chunk[..read]);
    }
    body.truncate(length.min(MAX_BODY));
    Ok(Request {
        method,
        path,
        query,
        body,
    })
}

async fn write_response(socket: &mut TcpStream, response: &Response) -> Result<()> {
    let mut head = format!(
        "HTTP/1.1 {}\r\nContent-Type: {}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n",
        response.status,
        response.content_type,
        response.body.len()
    );
    for (name, value) in &response.headers {
        head.push_str(&format!("{name}: {value}\r\n"));
    }
    head.push_str("\r\n");
    socket.write_all(head.as_bytes()).await?;
    socket.write_all(&response.body).await?;
    socket.flush().await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn snapshot_has_one_view_per_target() {
        let store = Store::open_in_memory().expect("store");
        let id = store
            .insert_target("acme", "*.acme.test", "")
            .expect("target");
        store
            .upsert_endpoint(id, None, "https://acme.test/", "GET", Some(200), Some(1))
            .expect("endpoint");
        let snapshot = snapshot(&store).expect("snapshot");
        assert_eq!(snapshot.targets.len(), 1);
        assert_eq!(snapshot.targets[0].endpoints.len(), 1);
        assert_eq!(snapshot.summaries[0].name, "acme");
        assert!(!snapshot.version.is_empty());
    }

    #[test]
    fn query_values_are_decoded() {
        let query = "target=acme&format=hackerone&note=a%20b+c";
        assert_eq!(query_value(query, "target").as_deref(), Some("acme"));
        assert_eq!(query_value(query, "format").as_deref(), Some("hackerone"));
        assert_eq!(query_value(query, "note").as_deref(), Some("a b c"));
        assert_eq!(query_value(query, "missing"), None);
        assert_eq!(decode("100%"), "100%");
    }

    #[test]
    fn bodies_need_a_name() {
        let request = Request {
            method: "POST".to_string(),
            path: "/api/scan".to_string(),
            query: String::new(),
            body: br#"{"target":"  "}"#.to_vec(),
        };
        assert!(target_field(&request).is_err());
        let request = Request {
            method: "POST".to_string(),
            path: "/api/scan".to_string(),
            query: String::new(),
            body: br#"{"target":"acme"}"#.to_vec(),
        };
        assert_eq!(target_field(&request).expect("target"), "acme");
    }
}
