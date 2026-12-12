//! `rl payload` and `rl checklist` commands.

use crate::error::RlError;
use crate::payloads::{self, checklist, Class, Level};
use anyhow::Result;
use clap::Args;

/// Arguments of `rl payload`.
#[derive(Args, Debug)]
pub struct PayloadArgs {
    /// Bug class, for example sqli, xss, ssrf, lfi, ssti, xxe.
    #[arg(long, value_name = "CLASS")]
    pub class: Option<String>,
    /// Only payloads for this level.
    #[arg(long, value_enum)]
    pub level: Option<Level>,
    /// Free text search in the payload and its note.
    #[arg(long, value_name = "TEXT")]
    pub search: Option<String>,
    /// List the available bug classes and exit.
    #[arg(long)]
    pub list_classes: bool,
}

/// Arguments of `rl checklist`.
#[derive(Args, Debug)]
pub struct ChecklistArgs {
    /// Level of the checklist.
    #[arg(value_enum, default_value_t = Level::Basic)]
    pub level: Level,
}

/// Run `rl payload`.
pub fn run_payload(args: PayloadArgs) -> Result<()> {
    if args.list_classes {
        for class in Class::ALL {
            println!("{:<16} {}", class.slug(), class.label());
        }
        return Ok(());
    }
    let class = match args.class.as_deref() {
        Some(value) => Some(
            Class::parse(value)
                .ok_or_else(|| RlError::Invalid(format!("unknown bug class: {value}")))?,
        ),
        None => None,
    };
    let search = args.search.unwrap_or_default();
    let payloads = payloads::filter(class, args.level, &search);
    if payloads.is_empty() {
        println!("no payloads match that filter");
        return Ok(());
    }
    let mut current: Option<(Class, Level)> = None;
    for payload in payloads {
        let key = (payload.class, payload.level);
        if current != Some(key) {
            println!("\n## {} — {}\n", payload.class.label(), payload.level);
            current = Some(key);
        }
        println!("  {:<44} {}", payload.value, payload.note);
    }
    println!("\nTest only assets that are in scope for your program.");
    Ok(())
}

/// Run `rl checklist`.
pub fn run_checklist(args: ChecklistArgs) -> Result<()> {
    let items = checklist::for_level(args.level);
    println!("# Checklist — {}\n", args.level);
    let mut phase = "";
    for item in items {
        if item.phase != phase {
            phase = item.phase;
            println!("\n## {phase}");
        }
        println!("- [ ] {}", item.text);
    }
    Ok(())
}
