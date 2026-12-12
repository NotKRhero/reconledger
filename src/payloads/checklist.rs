//! Step by step test checklists per experience level.

use super::Level;

/// One checklist step.
#[derive(Debug, Clone, Copy)]
pub struct ChecklistItem {
    /// Level the step belongs to.
    pub level: Level,
    /// Phase of the test it belongs to.
    pub phase: &'static str,
    /// The step itself.
    pub text: &'static str,
}

/// All checklist steps for a level.
pub fn for_level(level: Level) -> Vec<&'static ChecklistItem> {
    ITEMS.iter().filter(|item| item.level == level).collect()
}

static ITEMS: &[ChecklistItem] = &[
    // Basic
    ChecklistItem {
        level: Level::Basic,
        phase: "Scope",
        text: "Read the program brief and write every asset you may test into `rl target add`.",
    },
    ChecklistItem {
        level: Level::Basic,
        phase: "Scope",
        text: "Mark out of scope assets and never touch them, even with a GET request.",
    },
    ChecklistItem {
        level: Level::Basic,
        phase: "Recon",
        text: "Run subfinder and httpx, then `rl import` the JSONL output.",
    },
    ChecklistItem {
        level: Level::Basic,
        phase: "Recon",
        text: "Capture the main pages with `rl screenshot` and read them.",
    },
    ChecklistItem {
        level: Level::Basic,
        phase: "Mapping",
        text: "Click every link and note forms, parameters and file uploads.",
    },
    ChecklistItem {
        level: Level::Basic,
        phase: "Testing",
        text: "Send a single quote, a script tag and a traversal string to every parameter.",
    },
    ChecklistItem {
        level: Level::Basic,
        phase: "Reporting",
        text: "Record each bug with `rl finding add`, severity and steps to reproduce.",
    },
    // Intermediate
    ChecklistItem {
        level: Level::Intermediate,
        phase: "Recon",
        text: "Crawl with katana and import the endpoints you did not see by hand.",
    },
    ChecklistItem {
        level: Level::Intermediate,
        phase: "Mapping",
        text: "Group endpoints by parameter name; the same name often shares a backend.",
    },
    ChecklistItem {
        level: Level::Intermediate,
        phase: "Testing",
        text: "Test access control on every object id: change one id at a time.",
    },
    ChecklistItem {
        level: Level::Intermediate,
        phase: "Testing",
        text: "Try each payload at basic and intermediate level, then note the filter behaviour.",
    },
    ChecklistItem {
        level: Level::Intermediate,
        phase: "Testing",
        text:
            "Test both GET and POST, JSON and form bodies, and every content type the API accepts.",
    },
    ChecklistItem {
        level: Level::Intermediate,
        phase: "Reporting",
        text: "Add a note with the raw request so triage can reproduce it in one step.",
    },
    // Advanced
    ChecklistItem {
        level: Level::Advanced,
        phase: "Mapping",
        text: "Diff responses across roles to find hidden fields and debug paths.",
    },
    ChecklistItem {
        level: Level::Advanced,
        phase: "Testing",
        text: "Test filter bypasses: encoding, case, comment splits and alternate syntax.",
    },
    ChecklistItem {
        level: Level::Advanced,
        phase: "Testing",
        text: "Chain low impact bugs: open redirect plus OAuth, SSRF plus metadata, XSS plus CSRF.",
    },
    ChecklistItem {
        level: Level::Advanced,
        phase: "Testing",
        text: "Use time based checks for blind injection and keep a baseline response.",
    },
    ChecklistItem {
        level: Level::Advanced,
        phase: "Reporting",
        text: "Write impact in business terms and attach the exact payload that worked.",
    },
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_level_has_steps() {
        for level in Level::ALL {
            let items = for_level(level);
            assert!(!items.is_empty(), "{level} has no checklist");
            assert!(items.iter().all(|item| item.level == level));
        }
    }
}
