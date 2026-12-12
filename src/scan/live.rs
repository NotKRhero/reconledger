//! HTTP probe of hosts that DNS returned.
//!
//! A host that answers becomes a live subdomain, and its URL becomes an
//! endpoint, so `rl scan` and both user interfaces can use it.

use crate::store::Store;
use anyhow::{Context, Result};
use std::time::Duration;

/// A host that answered an HTTP request.
#[derive(Debug, Clone, PartialEq)]
pub struct LiveHost {
    /// Host name that was probed.
    pub host: String,
    /// URL that answered.
    pub url: String,
    /// Status code of the answer.
    pub status: i64,
    /// Content length header, when the server sends one.
    pub length: Option<i64>,
}

/// Send one GET to each host over HTTPS, then HTTP, and save what answers.
pub async fn probe(
    store: &Store,
    target_id: i64,
    hosts: &[String],
    timeout: Duration,
) -> Result<Vec<LiveHost>> {
    if hosts.is_empty() {
        return Ok(Vec::new());
    }
    let client = reqwest::Client::builder()
        .timeout(timeout)
        .redirect(reqwest::redirect::Policy::limited(5))
        .user_agent(format!("reconledger/{}", env!("CARGO_PKG_VERSION")))
        .build()
        .context("build the http client")?;
    let mut live = Vec::new();
    for host in hosts {
        let mut answer = None;
        for scheme in ["https", "http"] {
            let url = format!("{scheme}://{host}/");
            if let Ok(response) = client.get(&url).send().await {
                let length = response
                    .headers()
                    .get(reqwest::header::CONTENT_LENGTH)
                    .and_then(|value| value.to_str().ok())
                    .and_then(|value| value.parse::<i64>().ok());
                let status = i64::from(response.status().as_u16());
                answer = Some(LiveHost {
                    host: host.clone(),
                    url,
                    status,
                    length,
                });
                break;
            }
        }
        let Some(answer) = answer else {
            continue;
        };
        store.upsert_subdomain(target_id, host, "rl-discover", true, &[])?;
        let subdomain_id = store.find_subdomain(target_id, host)?;
        store.upsert_endpoint(
            target_id,
            subdomain_id,
            &answer.url,
            "GET",
            Some(answer.status),
            answer.length,
        )?;
        live.push(answer);
    }
    Ok(live)
}
