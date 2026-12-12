//! `rl note` commands.

use crate::cli::InputArgs;
use crate::store::Store;
use anyhow::Result;
use clap::Subcommand;

/// Subcommands of `rl note`.
#[derive(Subcommand, Debug)]
pub enum NoteCmd {
    /// Add a note to a target.
    Add {
        /// Target name.
        target: String,
        /// Note title.
        #[arg(long)]
        title: Option<String>,
        /// Source of the Markdown body.
        #[command(flatten)]
        input: InputArgs,
    },
    /// List the notes of a target.
    List {
        /// Target name.
        target: String,
    },
    /// Print a single note.
    Show {
        /// Note id.
        id: i64,
    },
}

/// Run a `note` subcommand.
pub fn run(store: &Store, cmd: NoteCmd) -> Result<()> {
    match cmd {
        NoteCmd::Add {
            target,
            title,
            input,
        } => {
            let target_id = store.target_id(&target)?;
            let body = if input.is_empty() {
                String::new()
            } else {
                input.read_to_string()?
            };
            let title = title.unwrap_or_else(|| "untitled note".to_string());
            let id = store.insert_note(target_id, &title, &body)?;
            println!("added note {id}: {title}");
        }
        NoteCmd::List { target } => {
            let target_id = store.target_id(&target)?;
            let notes = store.list_notes_by_target(target_id)?;
            if notes.is_empty() {
                println!("no notes for {target}");
            }
            for note in notes {
                println!("{}\t{}\t{}", note.id, note.updated_at, note.title);
            }
        }
        NoteCmd::Show { id } => {
            let note = store
                .get_note(id)?
                .ok_or_else(|| crate::error::RlError::NotFound(format!("note {id}")))?;
            println!("# {}\n", note.title);
            println!("{}", note.body_md);
        }
    }
    Ok(())
}
