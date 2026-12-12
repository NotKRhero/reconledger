//! Plain data structures that mirror the database schema.

pub mod ids;

pub use ids::*;

use serde::{Deserialize, Serialize};

/// A row of the `targets` table.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Target {
    /// Primary key.
    pub id: i64,
    /// Unique program or host name.
    pub name: String,
    /// Free form scope description.
    pub scope: String,
    /// Free form notes.
    pub notes: String,
    /// Creation timestamp (UTC, SQLite format).
    pub created_at: String,
}

/// A row of the `subdomains` table.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Subdomain {
    /// Primary key.
    pub id: i64,
    /// Owning target.
    pub target_id: i64,
    /// Host name.
    pub host: String,
    /// Tool that first reported the host.
    pub source: String,
    /// True when an HTTP probe answered.
    pub alive: bool,
    /// JSON encoded list of detected technologies.
    pub tech: String,
    /// First time the host was recorded.
    pub first_seen: String,
}

/// A row of the `endpoints` table.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Endpoint {
    /// Primary key.
    pub id: i64,
    /// Owning target.
    pub target_id: i64,
    /// Optional owning subdomain.
    pub subdomain_id: Option<i64>,
    /// Full URL.
    pub url: String,
    /// HTTP method.
    pub method: String,
    /// Last seen status code.
    pub status: Option<i64>,
    /// Last seen response length.
    pub content_length: Option<i64>,
    /// First time the endpoint was recorded.
    pub first_seen: String,
}

/// A row of the `params` table.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Param {
    /// Primary key.
    pub id: i64,
    /// Owning endpoint.
    pub endpoint_id: i64,
    /// Parameter name.
    pub name: String,
    /// Parameter location: `query`, `body`, `header` or `path`.
    pub kind: String,
    /// Example value.
    pub sample: String,
}

/// A parameter joined with its endpoint URL, used by reports and the TUI.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ParamView {
    /// Primary key.
    pub id: i64,
    /// URL of the owning endpoint.
    pub endpoint_url: String,
    /// Parameter name.
    pub name: String,
    /// Parameter location.
    pub kind: String,
    /// Example value.
    pub sample: String,
}

/// A row of the `notes` table.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Note {
    /// Primary key.
    pub id: i64,
    /// Owning target.
    pub target_id: i64,
    /// Short title.
    pub title: String,
    /// Markdown body.
    pub body_md: String,
    /// Creation timestamp.
    pub created_at: String,
    /// Last update timestamp.
    pub updated_at: String,
}

/// A row of the `http_raw` table.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HttpRaw {
    /// Primary key.
    pub id: i64,
    /// Owning target.
    pub target_id: i64,
    /// Optional owning endpoint.
    pub endpoint_id: Option<i64>,
    /// Raw request bytes.
    pub request: Vec<u8>,
    /// Raw response bytes.
    pub response: Vec<u8>,
    /// Capture timestamp.
    pub captured_at: String,
}

/// A row of the `screenshots` table.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Screenshot {
    /// Primary key.
    pub id: i64,
    /// Owning target.
    pub target_id: i64,
    /// URL that was captured.
    pub url: String,
    /// PNG bytes.
    pub image_png: Vec<u8>,
    /// Capture timestamp.
    pub captured_at: String,
}

/// A row of the `findings` table.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Finding {
    /// Primary key.
    pub id: i64,
    /// Owning target.
    pub target_id: i64,
    /// Finding title.
    pub title: String,
    /// Severity label (`info`, `low`, `medium`, `high`, `critical`).
    pub severity: String,
    /// Optional CVSS score.
    pub cvss: Option<f64>,
    /// Workflow status (`open`, `triaged`, `reported`, `closed`).
    pub status: String,
    /// Markdown body.
    pub body_md: String,
    /// Creation timestamp.
    pub created_at: String,
}

/// Per-target counts shown by the overview tab and `target show`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TargetSummary {
    /// Primary key.
    pub id: i64,
    /// Target name.
    pub name: String,
    /// Scope text.
    pub scope: String,
    /// Number of subdomains.
    pub subdomains: i64,
    /// Number of endpoints.
    pub endpoints: i64,
    /// Number of findings.
    pub findings: i64,
}
