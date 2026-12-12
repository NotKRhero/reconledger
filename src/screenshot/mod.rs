//! Headless Chrome screenshot capture.
//!
//! The browser object is not `Send` on every platform, so the whole pipeline
//! runs inside one blocking task started by the async wrapper.

use crate::error::RlError;
use anyhow::{Context, Result};
use headless_chrome::protocol::cdp::Page;
use headless_chrome::Browser;
use std::path::PathBuf;

const CANDIDATES: [&str; 4] = [
    "google-chrome",
    "google-chrome-stable",
    "chromium",
    "chromium-browser",
];

/// Return the path of an installed Chrome/Chromium binary, if any.
pub fn find_chrome() -> Option<PathBuf> {
    CANDIDATES.iter().find_map(|name| which::which(name).ok())
}

/// Capture `url` as PNG bytes. Blocks the calling thread.
pub fn capture_blocking(url: &str, width: u32, height: u32) -> Result<Vec<u8>> {
    if width == 0 || height == 0 {
        return Err(RlError::Invalid(
            "screenshot width and height must be greater than zero".to_string(),
        )
        .into());
    }
    if find_chrome().is_none() {
        return Err(RlError::MissingChrome.into());
    }
    tracing::debug!("capturing {url} with a {width}x{height} viewport");
    let browser = Browser::default().context("launch headless chrome")?;
    let tab = browser.new_tab().context("open a chrome tab")?;
    tab.navigate_to(url)
        .with_context(|| format!("navigate to {url}"))?;
    tab.wait_until_navigated()
        .context("wait for the page to load")?;
    let png = tab
        .capture_screenshot(Page::CaptureScreenshotFormatOption::Png, None, None, true)
        .context("capture screenshot")?;
    Ok(png)
}

/// Capture `url` as PNG bytes without blocking the async runtime.
pub async fn capture(url: &str, width: u32, height: u32) -> Result<Vec<u8>> {
    let url = url.to_string();
    let png = tokio::task::spawn_blocking(move || capture_blocking(&url, width, height))
        .await
        .context("screenshot task failed")??;
    Ok(png)
}

/// Turn a URL into a safe file name for `--out` directories.
pub fn file_name_for_url(url: &str) -> String {
    let mut name = String::with_capacity(url.len());
    for ch in url.chars() {
        if ch.is_ascii_alphanumeric() || ch == '-' || ch == '.' {
            name.push(ch);
        } else if !name.ends_with('_') {
            name.push('_');
        }
    }
    let trimmed: String = name.trim_matches('_').to_string();
    if trimmed.is_empty() {
        "screenshot.png".to_string()
    } else {
        format!("{trimmed}.png")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_zero_viewport() {
        assert!(capture_blocking("https://example.com", 0, 800).is_err());
    }

    #[test]
    fn builds_safe_file_names() {
        assert_eq!(
            file_name_for_url("https://example.com/a?b=c"),
            "https_example.com_a_b_c.png"
        );
        assert_eq!(file_name_for_url("///"), "screenshot.png");
    }
}
