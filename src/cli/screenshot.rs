//! `rl screenshot` commands.

use crate::cli::InputArgs;
use crate::config::Config;
use crate::store::Store;
use anyhow::{anyhow, Result};
use clap::Args;
use std::path::PathBuf;

/// Arguments of `rl screenshot`.
///
/// Two forms are accepted:
///
/// * `rl screenshot <target> <url> [--out <dir>]`
/// * `rl screenshot batch <target> [--file <f> | --stdin] [--out <dir>]`
#[derive(Args, Debug)]
pub struct ScreenshotArgs {
    /// Target name, or the literal word `batch`.
    pub target: String,
    /// URL to capture, or the target name in batch mode.
    pub url: Option<String>,
    /// Read the URL list from a file in batch mode.
    #[arg(long, value_name = "FILE")]
    pub file: Option<PathBuf>,
    /// Read the URL list from stdin in batch mode.
    #[arg(long)]
    pub stdin: bool,
    /// Directory that receives the PNG files.
    #[arg(long, value_name = "DIR")]
    pub out: Option<PathBuf>,
}

/// Run `rl screenshot`.
pub async fn run(store: &Store, args: ScreenshotArgs) -> Result<()> {
    let config = Config::load()?;
    let (target_name, urls) = if args.target == "batch" {
        let target = args
            .url
            .ok_or_else(|| anyhow!("usage: rl screenshot batch <target> [--file <f> | --stdin]"))?;
        let input = InputArgs {
            file: args.file.clone(),
            stdin: args.stdin,
        };
        let text = input.read_to_string()?;
        let urls: Vec<String> = text
            .lines()
            .map(str::trim)
            .filter(|line| !line.is_empty() && !line.starts_with('#'))
            .map(str::to_string)
            .collect();
        (target, urls)
    } else {
        let url = args
            .url
            .ok_or_else(|| anyhow!("usage: rl screenshot <target> <url>"))?;
        (args.target.clone(), vec![url])
    };

    if urls.is_empty() {
        println!("no URLs to capture");
        return Ok(());
    }

    let target_id = store.target_id(&target_name)?;
    let mut captured = 0usize;
    for url in &urls {
        let png =
            crate::screenshot::capture(url, config.screenshot_width, config.screenshot_height)
                .await?;
        store.insert_screenshot(target_id, url, &png)?;
        if let Some(dir) = &args.out {
            std::fs::create_dir_all(dir)?;
            let path = dir.join(crate::screenshot::file_name_for_url(url));
            std::fs::write(&path, &png)?;
        }
        captured += 1;
        println!("captured {url}");
    }
    println!("stored {captured} screenshot(s) for {target_name}");
    Ok(())
}
