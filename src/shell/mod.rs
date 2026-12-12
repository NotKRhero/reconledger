//! The interactive console: what `rl` opens when you give it no command.
//!
//! One passphrase opens the vault, then you type short commands in the same
//! window. Nothing else is needed: no `rl` prefix, no second terminal.

mod ui;

use crate::cli::scan::{run_discover, run_scan, DiscoverArgs, ScanArgs};
use crate::config::Config;
use crate::model::Target;
use crate::report::{self, ReportFormat};
use crate::scan::CheckKind;
use crate::store::{Store, Upsert};
use crate::web;
use anyhow::{bail, Context, Result};
use crossterm::cursor::MoveTo;
use crossterm::execute;
use crossterm::terminal::{Clear, ClearType};
use std::io::{self, BufRead};
use std::path::{Path, PathBuf};

/// Run the console against an open vault until the user leaves it.
pub async fn run(store: &Store, db_path: &Path, vault_path: &Path) -> Result<()> {
    let mut shell = Shell::new(store, db_path, vault_path);
    shell.banner();
    ui::note("type help for the commands, exit to close the vault");

    let stdin = io::stdin();
    loop {
        shell.prompt();
        let mut line = String::new();
        if stdin.lock().read_line(&mut line)? == 0 {
            ui::say("");
            break;
        }
        let words: Vec<&str> = line.split_whitespace().collect();
        let Some(command) = words.first().copied() else {
            continue;
        };
        match shell.command(command, &words[1..]).await {
            Ok(Leaving::Yes) => break,
            Ok(Leaving::No) => {}
            Err(error) => ui::fail(&format!("{error:#}")),
        }
    }
    ui::ok("vault sealed, see you next time");
    Ok(())
}

enum Leaving {
    Yes,
    No,
}

struct Shell<'a> {
    store: &'a Store,
    db_path: PathBuf,
    vault_path: PathBuf,
    target: Option<String>,
    web_port: Option<u16>,
}

impl<'a> Shell<'a> {
    fn new(store: &'a Store, db_path: &Path, vault_path: &Path) -> Self {
        let target = store
            .list_targets()
            .ok()
            .filter(|targets| targets.len() == 1)
            .and_then(|targets| targets.first().map(|target| target.name.clone()));
        Self {
            store,
            db_path: db_path.to_path_buf(),
            vault_path: vault_path.to_path_buf(),
            target,
            web_port: None,
        }
    }

    fn banner(&self) {
        let version = env!("CARGO_PKG_VERSION");
        let summary = self.store.target_summaries().unwrap_or_default();
        let findings: i64 = summary.iter().map(|target| target.findings).sum();
        let lines = [
            format!("reconledger {version}  -  interactive console"),
            format!("vault    {}", self.vault_path.display()),
            format!(
                "{} targets  -  {findings} findings  -  all of it stays in one file",
                summary.len()
            ),
        ];
        let width = lines
            .iter()
            .map(|line| line.chars().count())
            .max()
            .unwrap_or(0);
        let border = format!("  +{}+", "-".repeat(width + 2));
        ui::say("");
        ui::line(&[(border.as_str(), ui::DIM)]);
        for (index, line) in lines.iter().enumerate() {
            let color = if index == 0 { ui::ACCENT } else { ui::TEXT };
            let padding = " ".repeat(width - line.chars().count());
            ui::line(&[
                ("  | ", ui::DIM),
                (line.as_str(), color),
                (padding.as_str(), ui::TEXT),
                (" |", ui::DIM),
            ]);
        }
        ui::line(&[(border.as_str(), ui::DIM)]);
        ui::say("");
    }

    fn prompt(&self) {
        let name = self
            .target
            .clone()
            .unwrap_or_else(|| "no-target".to_string());
        let tag = format!(":{name}");
        ui::part(&[
            ("rl", ui::ACCENT),
            (tag.as_str(), ui::CYAN),
            (" > ", ui::TEXT),
        ]);
    }

    async fn command(&mut self, command: &str, args: &[&str]) -> Result<Leaving> {
        match command {
            "help" | "?" | "h" => self.help(),
            "exit" | "quit" | "q" => return Ok(Leaving::Yes),
            "clear" | "cls" => self.clear(),
            "version" | "--version" => {
                ui::ok(&format!("reconledger {}", env!("CARGO_PKG_VERSION")))
            }
            "targets" | "target" | "list" => {
                if args.first() == Some(&"add") {
                    self.add(args.get(1..).unwrap_or_default())?;
                } else {
                    self.targets()?;
                }
            }
            "use" | "cd" => self.use_target(args)?,
            "add" | "new" => self.add(args)?,
            "subs" | "subdomains" => self.subs(args)?,
            "endpoints" | "eps" => self.endpoints(args)?,
            "findings" | "bugs" => self.findings(args)?,
            "notes" => self.notes(args)?,
            "discover" | "find" => self.discover(args).await?,
            "scan" | "test" => self.scan(args).await?,
            "report" => self.report(args)?,
            "tui" => self.tui()?,
            "web" | "serve" => self.web(args)?,
            "settings" | "config" => self.settings()?,
            "set" => self.set(args)?,
            other => {
                ui::fail(&format!("unknown command: {other}"));
                ui::note("type help to see every command");
            }
        }
        Ok(Leaving::No)
    }

    fn help(&self) {
        ui::title("commands");
        let rows = [
            ("targets", "list every target"),
            ("use <name>", "pick the target for the next commands"),
            (
                "add <name> [scope]",
                "add a target, scope is free text: *.example.com",
            ),
            ("subs [target]", "list subdomains"),
            ("endpoints [target]", "list endpoints"),
            ("findings [target]", "list findings"),
            ("notes [target]", "list notes"),
            (
                "discover [target]",
                "find subdomains, check which answer HTTP",
            ),
            (
                "scan [target]",
                "safe checks: SQL error, XSS canary, redirect, CRLF",
            ),
            ("report [target]", "save a Markdown report into reports/"),
            ("report --print", "show the report in this window"),
            (
                "report --format hackerone",
                "also bugcrowd, default is generic",
            ),
            ("report --out <file>", "write the report to your own path"),
            ("tui", "open the full screen terminal interface"),
            ("web [port]", "start the local web interface and open it"),
            ("settings", "show the settings file and the values"),
            (
                "set <key> <value>",
                "change editor, pager, viewer, width or height",
            ),
            ("clear", "clear this window"),
            ("version", "show the version"),
            ("exit", "close the vault and quit"),
        ];
        for (name, description) in rows {
            let key = format!("{name:<30}");
            ui::line(&[
                ("  ", ui::TEXT),
                (key.as_str(), ui::ACCENT),
                (description, ui::TEXT),
            ]);
        }
        ui::say("");
        ui::note("the target name in brackets is optional: the current one is used");
    }

    fn clear(&self) {
        let _ = execute!(io::stdout(), Clear(ClearType::All), MoveTo(0, 0));
        self.banner();
    }

    fn targets(&self) -> Result<()> {
        let summaries = self.store.target_summaries()?;
        if summaries.is_empty() {
            ui::warn("no targets yet");
            ui::note("add one like this: add acme *.acme.test");
            return Ok(());
        }
        ui::title("targets");
        let rows: Vec<Vec<String>> = summaries
            .iter()
            .map(|summary| {
                vec![
                    summary.name.clone(),
                    summary.subdomains.to_string(),
                    summary.endpoints.to_string(),
                    summary.findings.to_string(),
                ]
            })
            .collect();
        ui::table(&["name", "subdomains", "endpoints", "findings"], &rows);
        if let Some(current) = &self.target {
            ui::note(&format!("current target: {current}"));
        }
        Ok(())
    }

    fn use_target(&mut self, args: &[&str]) -> Result<()> {
        let Some(name) = args.first().copied() else {
            bail!("usage: use <name>");
        };
        let target = self
            .store
            .target_by_name(name)?
            .ok_or_else(|| crate::error::RlError::TargetNotFound(name.to_string()))?;
        let (subdomains, endpoints, findings) = self.store.counts(target.id)?;
        self.target = Some(target.name.clone());
        ui::ok(&format!(
            "now working on {}: {subdomains} subdomains, {endpoints} endpoints, {findings} findings",
            target.name
        ));
        Ok(())
    }

    fn add(&mut self, args: &[&str]) -> Result<()> {
        let Some(name) = args.first().copied() else {
            bail!("usage: add <name> [scope]\nexample: add acme *.acme.test api.acme.test");
        };
        let scope = args[1..].join(" ");
        let (id, outcome) = self.store.upsert_target(name, &scope, "")?;
        self.target = Some(name.to_string());
        let label = if outcome == Upsert::Inserted {
            "added"
        } else {
            "updated"
        };
        ui::ok(&format!("{label} target {name} (id {id})"));
        if scope.trim().is_empty() {
            ui::warn("no scope yet. the scanner needs one: add <name> *.example.com");
        } else {
            ui::note("next: discover finds subdomains, scan tests them");
        }
        Ok(())
    }

    fn subs(&self, args: &[&str]) -> Result<()> {
        let target = self.resolve_target(args.first().copied())?;
        let subdomains = self.store.list_subdomains(target.id)?;
        ui::title(&format!("subdomains of {}", target.name));
        if subdomains.is_empty() {
            ui::note("none yet. run discover to fill this list.");
            return Ok(());
        }
        let rows: Vec<Vec<String>> = subdomains
            .iter()
            .map(|row| {
                let tech: Vec<String> = serde_json::from_str(&row.tech).unwrap_or_default();
                vec![
                    row.host.clone(),
                    if row.alive {
                        "yes".to_string()
                    } else {
                        "-".to_string()
                    },
                    row.source.clone(),
                    tech.join(", "),
                ]
            })
            .collect();
        ui::table(&["host", "alive", "source", "tech"], &rows);
        Ok(())
    }

    fn endpoints(&self, args: &[&str]) -> Result<()> {
        let target = self.resolve_target(args.first().copied())?;
        let endpoints = self.store.list_endpoints(target.id)?;
        ui::title(&format!("endpoints of {}", target.name));
        if endpoints.is_empty() {
            ui::note("none yet. run discover, or import httpx output.");
            return Ok(());
        }
        let rows: Vec<Vec<String>> = endpoints
            .iter()
            .map(|row| {
                vec![
                    row.method.clone(),
                    row.status
                        .map(|status| status.to_string())
                        .unwrap_or_default(),
                    row.url.clone(),
                ]
            })
            .collect();
        ui::table(&["method", "status", "url"], &rows);
        Ok(())
    }

    fn findings(&self, args: &[&str]) -> Result<()> {
        let target = self.resolve_target(args.first().copied())?;
        let findings = self.store.list_findings_by_target(target.id)?;
        ui::title(&format!("findings of {}", target.name));
        if findings.is_empty() {
            ui::note("no findings yet. run scan, or add one with rl finding add.");
            return Ok(());
        }
        for finding in &findings {
            let label = format!("[{}]", finding.severity.to_uppercase());
            let title = format!("  {}", finding.title);
            let status = format!("  ({})", finding.status);
            ui::line(&[
                ("  ", ui::TEXT),
                (label.as_str(), ui::severity_color(&finding.severity)),
                (title.as_str(), ui::TEXT),
                (status.as_str(), ui::DIM),
            ]);
        }
        ui::say("");
        ui::note(&format!(
            "{} findings. report writes them into one file.",
            findings.len()
        ));
        Ok(())
    }

    fn notes(&self, args: &[&str]) -> Result<()> {
        let target = self.resolve_target(args.first().copied())?;
        let notes = self.store.list_notes_by_target(target.id)?;
        ui::title(&format!("notes of {}", target.name));
        if notes.is_empty() {
            ui::note("no notes yet. add one with: rl note add <target> --title \"...\"");
            return Ok(());
        }
        let rows: Vec<Vec<String>> = notes
            .iter()
            .map(|row| vec![row.title.clone(), row.updated_at.clone()])
            .collect();
        ui::table(&["title", "updated"], &rows);
        Ok(())
    }

    async fn discover(&mut self, args: &[&str]) -> Result<()> {
        let target = self.resolve_target(args.first().copied())?;
        self.target = Some(target.name.clone());
        ui::step(&format!(
            "looking up subdomains of {} and checking which ones answer HTTP",
            target.name
        ));
        let options = DiscoverArgs {
            target: target.name,
            domain: None,
            wordlist: None,
            concurrency: 20,
            timeout: 5,
            http: true,
        };
        run_discover(self.store, options).await?;
        ui::ok("subdomains stored. run scan to test the endpoints.");
        Ok(())
    }

    async fn scan(&mut self, args: &[&str]) -> Result<()> {
        let target = self.resolve_target(args.first().copied())?;
        self.target = Some(target.name.clone());
        ui::step(&format!(
            "testing the in-scope endpoints of {} with harmless probes",
            target.name
        ));
        ui::note("one request every 40 ms. stop with ctrl-c.");
        let options = ScanArgs {
            target: target.name,
            checks: CheckKind::ALL.to_vec(),
            max_endpoints: 50,
            timeout: 10,
            yes: true,
        };
        run_scan(self.store, options).await?;
        Ok(())
    }

    fn report(&self, args: &[&str]) -> Result<()> {
        let mut print = false;
        let mut format = ReportFormat::Generic;
        let mut out: Option<PathBuf> = None;
        let mut name: Option<&str> = None;
        let mut index = 0;
        while index < args.len() {
            match args[index] {
                "--print" | "-p" => print = true,
                "--format" | "-f" => {
                    index += 1;
                    format = parse_format(args.get(index).copied())?;
                }
                "--out" | "-o" => {
                    index += 1;
                    let Some(path) = args.get(index) else {
                        bail!("--out needs a file name");
                    };
                    out = Some(PathBuf::from(path));
                }
                other if other.starts_with('-') => bail!("unknown flag for report: {other}"),
                other => name = Some(other),
            }
            index += 1;
        }

        let target = self.resolve_target(name)?;
        let context = report::build_context(self.store, target.id, self.store.now()?)?;
        let text = report::render(format, &context)?;
        if print {
            print!("{text}");
            return Ok(());
        }
        let default_name = report::file_name(&target.name, format);
        let file = match out {
            Some(path) if path.is_dir() => path.join(default_name),
            Some(path) => path,
            None => PathBuf::from("reports").join(default_name),
        };
        if let Some(parent) = file.parent().filter(|path| !path.as_os_str().is_empty()) {
            std::fs::create_dir_all(parent)
                .with_context(|| format!("create {}", parent.display()))?;
        }
        std::fs::write(&file, &text).with_context(|| format!("write {}", file.display()))?;
        ui::ok(&format!("report saved to {}", absolute(&file).display()));
        ui::note("open it, check it, then send it to the program");
        Ok(())
    }

    fn tui(&self) -> Result<()> {
        ui::step("opening the terminal interface. press q there to come back here");
        crate::tui::run(&self.db_path)?;
        ui::ok("back in the console");
        Ok(())
    }

    fn web(&mut self, args: &[&str]) -> Result<()> {
        if let Some(port) = self.web_port {
            ui::note(&format!(
                "the web interface already runs on http://127.0.0.1:{port}"
            ));
            return Ok(());
        }
        let port = match args.first() {
            Some(value) => value.parse::<u16>().context("the port must be a number")?,
            None => 8787,
        };
        let db_path = self.db_path.clone();
        std::thread::spawn(move || {
            let runtime = match tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
            {
                Ok(runtime) => runtime,
                Err(error) => {
                    ui::fail(&format!("cannot start the web interface: {error}"));
                    return;
                }
            };
            match Store::open(&db_path) {
                Ok(store) => {
                    web::open_browser(&format!("http://127.0.0.1:{port}"));
                    if let Err(error) = runtime.block_on(web::serve(store, port, false)) {
                        ui::fail(&format!("web interface stopped: {error:#}"));
                    }
                }
                Err(error) => ui::fail(&format!("cannot open the ledger: {error:#}")),
            }
        });
        self.web_port = Some(port);
        ui::ok(&format!("web interface started on http://127.0.0.1:{port}"));
        ui::note("it keeps running while you use this console. it stops when you exit.");
        Ok(())
    }

    fn settings(&self) -> Result<()> {
        let config = Config::load()?;
        ui::title("settings");
        ui::table(
            &["key", "value"],
            &[
                vec![
                    "file".to_string(),
                    Config::config_path()?.display().to_string(),
                ],
                vec![
                    "vault_file".to_string(),
                    config.vault_path.display().to_string(),
                ],
                vec!["editor".to_string(), config.editor],
                vec!["pager".to_string(), config.pager],
                vec!["viewer".to_string(), config.viewer],
                vec![
                    "screenshot".to_string(),
                    format!("{}x{}", config.screenshot_width, config.screenshot_height),
                ],
            ],
        );
        ui::note("change one with: set editor notepad");
        Ok(())
    }

    fn set(&self, args: &[&str]) -> Result<()> {
        let (Some(key), Some(value)) = (args.first().copied(), args.get(1).copied()) else {
            bail!("usage: set <key> <value>   keys: editor, pager, viewer, width, height");
        };
        let mut config = Config::load()?;
        match key {
            "editor" => config.editor = value.to_string(),
            "pager" => config.pager = value.to_string(),
            "viewer" => config.viewer = value.to_string(),
            "width" => config.screenshot_width = value.parse().context("width must be a number")?,
            "height" => {
                config.screenshot_height = value.parse().context("height must be a number")?
            }
            other => bail!("unknown setting: {other}   keys: editor, pager, viewer, width, height"),
        }
        config.save()?;
        ui::ok(&format!("{key} = {value}"));
        Ok(())
    }

    fn resolve_target(&self, name: Option<&str>) -> Result<Target> {
        let name = match name {
            Some(name) => name.to_string(),
            None => match &self.target {
                Some(name) => name.clone(),
                None => {
                    let targets = self.store.list_targets()?;
                    match targets.len() {
                        0 => bail!("no target yet. add one with: add <name> *.example.com"),
                        1 => targets[0].name.clone(),
                        _ => bail!("more than one target. pick one with: use <name>"),
                    }
                }
            },
        };
        self.store
            .target_by_name(&name)?
            .with_context(|| format!("target not found: {name}"))
    }
}

fn parse_format(value: Option<&str>) -> Result<ReportFormat> {
    match value.unwrap_or("generic").to_lowercase().as_str() {
        "generic" | "md" => Ok(ReportFormat::Generic),
        "hackerone" | "h1" => Ok(ReportFormat::HackerOne),
        "bugcrowd" | "bc" => Ok(ReportFormat::Bugcrowd),
        other => bail!("unknown format: {other}   use generic, hackerone or bugcrowd"),
    }
}

fn absolute(path: &Path) -> PathBuf {
    if path.is_absolute() {
        return path.to_path_buf();
    }
    std::env::current_dir()
        .map(|dir| dir.join(path))
        .unwrap_or_else(|_| path.to_path_buf())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_have_short_names() {
        assert_eq!(
            parse_format(Some("h1")).expect("h1"),
            ReportFormat::HackerOne
        );
        assert_eq!(parse_format(None).expect("default"), ReportFormat::Generic);
        assert!(parse_format(Some("nope")).is_err());
    }
}
