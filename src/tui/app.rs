//! TUI application state and background row loading.
//!
//! Rows are loaded on a plain background thread that opens its own [`Store`]
//! from the decrypted database path, then sent to the UI over a channel. No
//! async runtime is needed, so the interface also runs from the `rl-tui`
//! program, which has no Tokio runtime.

use crate::store::Store;
use anyhow::{anyhow, Result};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, Sender};

/// The eight data panes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    /// Targets with their record counts.
    Overview,
    /// Subdomains of the current target.
    Subdomains,
    /// Endpoints of the current target.
    Endpoints,
    /// Parameters of the current target.
    Params,
    /// Notes of the current target.
    Notes,
    /// Raw HTTP captures of the current target.
    HttpRaw,
    /// Screenshots of the current target.
    Screenshots,
    /// Findings of the current target.
    Findings,
}

impl Tab {
    /// Every tab, in display order.
    pub const ALL: [Tab; 8] = [
        Tab::Overview,
        Tab::Subdomains,
        Tab::Endpoints,
        Tab::Params,
        Tab::Notes,
        Tab::HttpRaw,
        Tab::Screenshots,
        Tab::Findings,
    ];

    /// Zero based position of the tab.
    pub fn index(self) -> usize {
        Tab::ALL.iter().position(|tab| *tab == self).unwrap_or(0)
    }

    /// Tab at a position, wrapping around.
    pub fn from_index(index: usize) -> Tab {
        Tab::ALL[index % Tab::ALL.len()]
    }

    /// Short label used in the sidebar and status line.
    pub fn label(self) -> &'static str {
        match self {
            Tab::Overview => "Overview",
            Tab::Subdomains => "Subdomains",
            Tab::Endpoints => "Endpoints",
            Tab::Params => "Params",
            Tab::Notes => "Notes",
            Tab::HttpRaw => "HTTP raw",
            Tab::Screenshots => "Screenshots",
            Tab::Findings => "Findings",
        }
    }

    /// Column headers of the tab.
    pub fn headers(self) -> &'static [&'static str] {
        match self {
            Tab::Overview => &["NAME", "SUBS", "EPS", "FINDINGS"],
            Tab::Subdomains => &["HOST", "SOURCE", "ALIVE", "TECH"],
            Tab::Endpoints => &["METHOD", "STATUS", "URL"],
            Tab::Params => &["NAME", "KIND", "ENDPOINT"],
            Tab::Notes => &["TITLE", "UPDATED"],
            Tab::HttpRaw => &["ID", "CAPTURED", "REQ", "RESP"],
            Tab::Screenshots => &["URL", "CAPTURED", "BYTES"],
            Tab::Findings => &["SEVERITY", "STATUS", "TITLE"],
        }
    }
}

/// One rendered row: a database id plus the visible cells.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RowItem {
    /// Primary key of the underlying row.
    pub id: i64,
    /// Visible cell values, aligned with the tab headers.
    pub cells: Vec<String>,
}

/// The rows and headers currently shown in the centre pane.
#[derive(Debug, Clone, Default)]
pub struct TabData {
    /// Column headers.
    pub headers: Vec<&'static str>,
    /// Table rows.
    pub rows: Vec<RowItem>,
}

impl TabData {
    /// Empty data set for a tab.
    pub fn empty(tab: Tab) -> Self {
        Self {
            headers: tab.headers().to_vec(),
            rows: Vec::new(),
        }
    }
}

/// Result of a background load.
#[derive(Debug, Clone)]
pub struct LoadResult {
    /// Tab the rows belong to.
    pub tab: Tab,
    /// Loaded rows.
    pub data: TabData,
    /// Error message when the load failed.
    pub error: Option<String>,
}

/// What a pending text input is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InputKind {
    /// Filter the current tab.
    Filter,
    /// Add a subdomain to the current target.
    AddSubdomain,
    /// Add an endpoint to the current target.
    AddEndpoint,
    /// Add a note to the current target.
    AddNote,
    /// Add a finding to the current target.
    AddFinding,
}

impl InputKind {
    /// The line shown above the input field.
    pub fn prompt(self) -> &'static str {
        match self {
            InputKind::Filter => "filter",
            InputKind::AddSubdomain => "new subdomain host",
            InputKind::AddEndpoint => "new endpoint URL",
            InputKind::AddNote => "new note title",
            InputKind::AddFinding => "new finding title",
        }
    }
}

/// A pending one line text input.
#[derive(Debug, Clone)]
pub struct InputState {
    /// What the value is used for.
    pub kind: InputKind,
    /// Prompt text.
    pub prompt: String,
    /// Current value.
    pub value: String,
}

/// Whole terminal application state.
pub struct App {
    /// Decrypted database path.
    pub db_path: PathBuf,
    /// Active tab.
    pub tab: Tab,
    /// Targets known to the ledger.
    pub targets: Vec<crate::model::TargetSummary>,
    /// Index of the active target.
    pub target_index: usize,
    /// Data of the active tab.
    pub data: TabData,
    /// Selected row index.
    pub selected: usize,
    /// Active filter string.
    pub filter: String,
    /// Pending text input, when any.
    pub input: Option<InputState>,
    /// True while the help overlay is open.
    pub help: bool,
    /// True while the record overlay is open.
    pub detail: bool,
    /// Status line text.
    pub status: String,
    /// True while a background load is running.
    pub loading: bool,
    /// Spinner frame counter.
    pub spinner: usize,
    /// Set to true to leave the event loop.
    pub quit: bool,
    tx: Sender<LoadResult>,
    rx: Receiver<LoadResult>,
}

impl App {
    /// Build the application state and start the first loads.
    pub fn new(db_path: PathBuf) -> Self {
        let (tx, rx) = mpsc::channel();
        let mut app = Self {
            db_path,
            tab: Tab::Overview,
            targets: Vec::new(),
            target_index: 0,
            data: TabData::empty(Tab::Overview),
            selected: 0,
            filter: String::new(),
            input: None,
            help: false,
            detail: false,
            status: "loading".to_string(),
            loading: true,
            spinner: 0,
            quit: false,
            tx,
            rx,
        };
        app.reload_targets();
        app.reload();
        app
    }

    /// Id of the active target.
    pub fn target_id(&self) -> Option<i64> {
        self.targets.get(self.target_index).map(|target| target.id)
    }

    /// Name of the active target, or an empty string.
    pub fn target_name(&self) -> String {
        self.targets
            .get(self.target_index)
            .map(|target| target.name.clone())
            .unwrap_or_default()
    }

    /// Re-read the target list synchronously.
    pub fn reload_targets(&mut self) {
        match Store::open(&self.db_path).and_then(|store| store.target_summaries()) {
            Ok(targets) => {
                self.targets = targets;
                if self.target_index >= self.targets.len() {
                    self.target_index = 0;
                }
            }
            Err(error) => self.status = format!("target list failed: {error:#}"),
        }
    }

    /// Start a background load of the active tab.
    pub fn reload(&mut self) {
        self.loading = true;
        let db_path = self.db_path.clone();
        let tab = self.tab;
        let target_id = self.target_id();
        let filter = self.filter.clone();
        let tx = self.tx.clone();
        // A plain thread keeps the interface independent from Tokio. A load that
        // fails must not stop the UI, so the error goes into the status line.
        std::thread::spawn(move || {
            let payload = match load_data(&db_path, tab, target_id, &filter) {
                Ok(data) => LoadResult {
                    tab,
                    data,
                    error: None,
                },
                Err(error) => LoadResult {
                    tab,
                    data: TabData::empty(tab),
                    error: Some(format!("{error:#}")),
                },
            };
            let _ = tx.send(payload);
        });
    }

    /// Apply any finished background load.
    pub fn poll(&mut self) {
        while let Ok(result) = self.rx.try_recv() {
            if result.tab == self.tab {
                self.data = result.data;
                self.selected = 0;
                self.loading = false;
                self.status = match result.error {
                    Some(error) => error,
                    None => format!("{} row(s)", self.data.rows.len()),
                };
            }
        }
    }

    /// The row under the cursor.
    pub fn selected_row(&self) -> Option<&RowItem> {
        self.data.rows.get(self.selected)
    }

    /// Move the cursor by `delta`, clamped to the rows.
    pub fn move_selection(&mut self, delta: isize) {
        if self.data.rows.is_empty() {
            self.selected = 0;
            return;
        }
        let last = self.data.rows.len() as isize - 1;
        let next = (self.selected as isize + delta).clamp(0, last);
        self.selected = next as usize;
    }

    /// Select the first row.
    pub fn select_first(&mut self) {
        self.selected = 0;
    }

    /// Select the last row.
    pub fn select_last(&mut self) {
        self.selected = self.data.rows.len().saturating_sub(1);
    }

    /// Switch to the next or previous tab.
    pub fn cycle_tab(&mut self, forward: bool) {
        let index = self.tab.index();
        let next = if forward {
            (index + 1) % Tab::ALL.len()
        } else {
            (index + Tab::ALL.len() - 1) % Tab::ALL.len()
        };
        self.tab = Tab::from_index(next);
        self.selected = 0;
        self.reload();
    }

    /// Switch to a specific tab.
    pub fn set_tab(&mut self, tab: Tab) {
        if self.tab != tab {
            self.tab = tab;
            self.selected = 0;
            self.reload();
        }
    }

    /// Switch to the next or previous target.
    pub fn cycle_target(&mut self, forward: bool) {
        if self.targets.is_empty() {
            return;
        }
        let last = self.targets.len() as isize - 1;
        let next = if forward {
            (self.target_index as isize + 1).min(last)
        } else {
            (self.target_index as isize - 1).max(0)
        };
        self.target_index = next as usize;
        self.selected = 0;
        self.reload();
    }

    /// Make the row under the cursor the active target and show its data.
    /// Only the Overview tab lists targets.
    pub fn open_selected_target(&mut self) {
        let Some(row) = self.selected_row().cloned() else {
            self.status = "no row selected".to_string();
            return;
        };
        let Some(index) = self.targets.iter().position(|target| target.id == row.id) else {
            self.status = "press 1 for the target list, then enter".to_string();
            return;
        };
        self.target_index = index;
        self.tab = Tab::Subdomains;
        self.selected = 0;
        self.reload();
        self.status = format!("target {}", self.target_name());
    }

    /// Open the one line input overlay.
    pub fn open_input(&mut self, kind: InputKind) {
        self.input = Some(InputState {
            kind,
            prompt: kind.prompt().to_string(),
            value: String::new(),
        });
    }

    /// Apply the pending input.
    pub fn commit_input(&mut self) -> Result<()> {
        let Some(input) = self.input.take() else {
            return Ok(());
        };
        let value = input.value.trim().to_string();
        if value.is_empty() {
            self.status = "empty input, nothing changed".to_string();
            return Ok(());
        }
        match input.kind {
            InputKind::Filter => {
                self.filter = value;
                self.selected = 0;
                self.reload();
            }
            InputKind::AddSubdomain => {
                let target_id = self.target_id().ok_or_else(|| anyhow!("no target yet"))?;
                let store = Store::open(&self.db_path)?;
                store.upsert_subdomain(target_id, &value, "tui", false, &[])?;
                self.status = format!("added subdomain {value}");
                self.reload_targets();
                self.reload();
            }
            InputKind::AddEndpoint => {
                let target_id = self.target_id().ok_or_else(|| anyhow!("no target yet"))?;
                let store = Store::open(&self.db_path)?;
                let host = crate::importers::host_from_url(&value);
                let subdomain_id = match host {
                    Some(host) => store.find_subdomain(target_id, &host)?,
                    None => None,
                };
                store.upsert_endpoint(target_id, subdomain_id, &value, "GET", None, None)?;
                self.status = format!("added endpoint {value}");
                self.reload_targets();
                self.reload();
            }
            InputKind::AddNote => {
                let target_id = self.target_id().ok_or_else(|| anyhow!("no target yet"))?;
                let store = Store::open(&self.db_path)?;
                store.insert_note(target_id, &value, "")?;
                self.status = format!("added note {value}");
                self.reload_targets();
                self.reload();
            }
            InputKind::AddFinding => {
                let target_id = self.target_id().ok_or_else(|| anyhow!("no target yet"))?;
                let store = Store::open(&self.db_path)?;
                store.insert_finding(target_id, &value, "info", None, "open", "")?;
                self.status = format!("added finding {value}");
                self.reload_targets();
                self.reload();
            }
        }
        Ok(())
    }

    /// Delete the selected row of the active tab.
    pub fn delete_selected(&mut self) -> Result<()> {
        let row = self.selected_row().cloned();
        let Some(row) = row else {
            self.status = "nothing selected".to_string();
            return Ok(());
        };
        let store = Store::open(&self.db_path)?;
        let removed = match self.tab {
            Tab::Subdomains => store.delete_subdomain(row.id)?,
            Tab::Endpoints => store.delete_endpoint(row.id)?,
            Tab::Params => store.delete_param(row.id)?,
            Tab::Notes => store.delete_note(row.id)?,
            Tab::HttpRaw => store.delete_http_raw(row.id)?,
            Tab::Screenshots => store.delete_screenshot(row.id)?,
            Tab::Findings => store.delete_finding(row.id)?,
            Tab::Overview => 0,
        };
        drop(store);
        if removed == 0 {
            self.status = "delete is not available on this tab".to_string();
        } else {
            self.status = format!("deleted {removed} row(s)");
            self.reload_targets();
            self.reload();
        }
        Ok(())
    }
}

fn load_data(db_path: &Path, tab: Tab, target_id: Option<i64>, filter: &str) -> Result<TabData> {
    let store = Store::open(db_path)?;
    let needle = filter.to_lowercase();
    let matches = |cells: &[String]| {
        needle.is_empty()
            || cells
                .iter()
                .any(|cell| cell.to_lowercase().contains(&needle))
    };
    let mut rows: Vec<RowItem> = Vec::new();
    match tab {
        Tab::Overview => {
            for summary in store.target_summaries()? {
                let cells = vec![
                    summary.name.clone(),
                    summary.subdomains.to_string(),
                    summary.endpoints.to_string(),
                    summary.findings.to_string(),
                ];
                if matches(&cells) {
                    rows.push(RowItem {
                        id: summary.id,
                        cells,
                    });
                }
            }
        }
        Tab::Subdomains => {
            if let Some(target_id) = target_id {
                for subdomain in store.list_subdomains(target_id)? {
                    let cells = vec![
                        subdomain.host,
                        subdomain.source,
                        if subdomain.alive { "yes" } else { "no" }.to_string(),
                        subdomain.tech,
                    ];
                    if matches(&cells) {
                        rows.push(RowItem {
                            id: subdomain.id,
                            cells,
                        });
                    }
                }
            }
        }
        Tab::Endpoints => {
            if let Some(target_id) = target_id {
                for endpoint in store.list_endpoints(target_id)? {
                    let cells = vec![
                        endpoint.method,
                        endpoint
                            .status
                            .map(|value| value.to_string())
                            .unwrap_or_else(|| "-".to_string()),
                        endpoint.url,
                    ];
                    if matches(&cells) {
                        rows.push(RowItem {
                            id: endpoint.id,
                            cells,
                        });
                    }
                }
            }
        }
        Tab::Params => {
            if let Some(target_id) = target_id {
                for param in store.list_params_by_target(target_id)? {
                    let cells = vec![param.name, param.kind, param.endpoint_url];
                    if matches(&cells) {
                        rows.push(RowItem {
                            id: param.id,
                            cells,
                        });
                    }
                }
            }
        }
        Tab::Notes => {
            if let Some(target_id) = target_id {
                for note in store.list_notes_by_target(target_id)? {
                    let cells = vec![note.title, note.updated_at];
                    if matches(&cells) {
                        rows.push(RowItem { id: note.id, cells });
                    }
                }
            }
        }
        Tab::HttpRaw => {
            if let Some(target_id) = target_id {
                for raw in store.list_http_raw_by_target(target_id)? {
                    let cells = vec![
                        raw.id.to_string(),
                        raw.captured_at,
                        format!("{} B", raw.request.len()),
                        format!("{} B", raw.response.len()),
                    ];
                    if matches(&cells) {
                        rows.push(RowItem { id: raw.id, cells });
                    }
                }
            }
        }
        Tab::Screenshots => {
            if let Some(target_id) = target_id {
                for shot in store.list_screenshots_by_target(target_id)? {
                    let cells = vec![
                        shot.url,
                        shot.captured_at,
                        format!("{} B", shot.image_png.len()),
                    ];
                    if matches(&cells) {
                        rows.push(RowItem { id: shot.id, cells });
                    }
                }
            }
        }
        Tab::Findings => {
            if let Some(target_id) = target_id {
                for finding in store.list_findings_by_target(target_id)? {
                    let cells = vec![finding.severity, finding.status, finding.title];
                    if matches(&cells) {
                        rows.push(RowItem {
                            id: finding.id,
                            cells,
                        });
                    }
                }
            }
        }
    }
    Ok(TabData {
        headers: tab.headers().to_vec(),
        rows,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    /// The interface must load rows with no async runtime present. This is the
    /// situation in the `rl-tui` program, which used to panic at start up.
    #[test]
    fn app_loads_rows_without_a_runtime() {
        let dir = std::env::temp_dir().join(format!("rl-tui-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("temp dir");
        let db_path = dir.join("ledger.sqlite");
        {
            let store = Store::open(&db_path).expect("store");
            store
                .insert_target("acme", "*.acme.test", "")
                .expect("target");
        }
        let mut app = App::new(db_path);
        let deadline = Instant::now() + Duration::from_secs(5);
        while app.loading && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(20));
            app.poll();
        }
        assert!(!app.loading, "the load did not finish");
        assert_eq!(app.targets.len(), 1);
        assert_eq!(app.data.rows.len(), 1);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
