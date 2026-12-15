//! `cursio import --keys`: the keys that other terminals left on this computer, read for what each comes to in Cursio, as text or as JSON. It only
//! reads and tells: nothing is written to the config, which is done by the button `Add these keys` of the window and by nothing else. The window shows
//! the same plan (`import_ui`), and what a person has set in `[keys]` already is told in the same words.

use super::key_files::{KeyFound, KeySource, keys_found, read_keys};
use super::keys::{KeyPlan, KeyRead, PrefixPlan};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/// What was asked of one file and what came of it.
pub struct Block {
    pub source: KeySource,
    pub path: PathBuf,
    pub read: Result<KeyRead, String>,
}

/// Reads each file that was found, one after the other.
pub fn read_all(found: &[KeyFound]) -> Vec<Block> {
    found.iter().map(|one| Block { source: one.source, path: one.path.clone(), read: read_keys(one.source, &one.path) }).collect()
}

/// How the window words what becomes of each key (`keymap::keys_apply::remarks`): the table of commands that a key can be given to is the window's,
/// so the program that has one tells it here (`set_remarks`, at its start), and one that has none says nothing of what a person has set.
pub type Remarks = fn(&[Block]) -> Vec<Vec<Option<String>>>;

static REMARKS: OnceLock<Remarks> = OnceLock::new();

/// Tells how the keys are worded. The first word stands.
pub fn set_remarks(remarks: Remarks) {
    let _ = REMARKS.set(remarks);
}

/// What a program finds that was told nothing: nothing in a program of its own, and what the window says in a test of a build that has one.
#[cfg(not(test))]
fn untold() -> Option<Remarks> {
    None
}

#[cfg(test)]
fn untold() -> Option<Remarks> {
    #[cfg(feature = "gui")]
    {
        Some(crate::keymap::keys_apply::remarks)
    }
    #[cfg(not(feature = "gui"))]
    {
        None
    }
}

/// What becomes of each key, in the words of a row, where the window's keys are known (a program that has none says nothing of what a person
/// has set).
fn remarks(blocks: &[Block]) -> Vec<Vec<Option<String>>> {
    match REMARKS.get().copied().or_else(untold) {
        Some(remarks) => remarks(blocks),
        None => blocks.iter().map(|block| block.read.as_ref().map(|read| vec![None; read.plans.len()]).unwrap_or_default()).collect(),
    }
}

/// The prefix of a file in a line: what it is there and what it comes to.
fn prefix_line(prefix: &PrefixPlan) -> String {
    match (&prefix.word, &prefix.why) {
        (Some(word), _) => format!("prefix {} comes along as Cursio's prefix ({word}); the keys after it are written as `prefix KEY`", prefix.found.key),
        (None, Some(why)) => format!("prefix {} is not Cursio's prefix: {}", prefix.found.key, why),
        (None, None) => format!("prefix {}", prefix.found.key),
    }
}

/// The text of `cursio import --keys`.
pub fn report(blocks: &[Block]) -> String {
    let remarks = remarks(blocks);
    let mut out = String::new();
    for (block, remarks) in blocks.iter().zip(&remarks) {
        out.push_str(&format!("{} ({})\n", block.source.title(), crate::install::shown(&block.path)));
        let read = match &block.read {
            Ok(read) => read,
            Err(problem) => {
                out.push_str(&format!("  {problem}\n\n"));
                continue;
            }
        };
        if read.is_empty() {
            out.push_str("  no keys in it\n");
        }
        if let Some(prefix) = &read.prefix {
            out.push_str(&format!("  {}\n", prefix_line(prefix)));
        }
        if read.mapped() > 0 {
            out.push_str(&format!("  {} along:\n", count_with(read.mapped(), "key", "comes", "come")));
            for (plan, remark) in read.plans.iter().zip(remarks).filter(|(plan, _)| plan.is_mapped()) {
                let line = plan.line.as_deref().unwrap_or_default();
                out.push_str(&format!("    {:<24} {:<22} {line}{}\n", plan.found.key, plan.ours.unwrap_or_default(), remark.as_ref().map(|remark| format!("   ({remark})")).unwrap_or_default()));
            }
        }
        if read.left() > 0 {
            out.push_str(&format!("  {} no counterpart in Cursio:\n", count_with(read.left(), "key", "has", "have")));
            for plan in read.plans.iter().filter(|plan| !plan.is_mapped()) {
                out.push_str(&format!("    {:<24} {:<22} {}\n", plan.found.key, plan.found.does, plan.why.as_deref().unwrap_or_default()));
            }
        }
        for note in &read.notes {
            out.push_str(&format!("  note: {note}\n"));
        }
        out.push('\n');
    }
    out
}

/// `1 key comes` and `12 keys come`.
fn count_with(number: usize, what: &str, one: &str, many: &str) -> String {
    format!("{number} {what}{} {}", if number == 1 { "" } else { "s" }, if number == 1 { one } else { many })
}

fn plan_json(plan: &KeyPlan, remark: Option<&String>) -> serde_json::Value {
    serde_json::json!({
        "key": plan.found.key,
        "does": plan.found.does,
        "command": plan.ours,
        "line": plan.line,
        "why": plan.why,
        "remark": remark,
    })
}

/// The JSON of `cursio import --keys --json`.
pub fn json_of(blocks: &[Block]) -> serde_json::Value {
    let remarks = remarks(blocks);
    let terminals: Vec<serde_json::Value> = blocks
        .iter()
        .zip(&remarks)
        .map(|(block, remarks)| match &block.read {
            Err(problem) => serde_json::json!({ "source": block.source.word(), "path": block.path.to_string_lossy(), "problem": problem }),
            Ok(read) => serde_json::json!({
                "source": block.source.word(),
                "path": block.path.to_string_lossy(),
                "prefix": read.prefix.as_ref().map(|prefix| serde_json::json!({ "key": prefix.found.key, "word": prefix.word, "why": prefix.why })),
                "keys": read.plans.iter().enumerate().map(|(at, plan)| plan_json(plan, remarks.get(at).and_then(|remark| remark.as_ref()))).collect::<Vec<_>>(),
                "notes": read.notes,
            }),
        })
        .collect();
    serde_json::json!({ "writes": false, "terminals": terminals })
}

/// `cursio import --keys [--from NAME] [--file PATH] [--json]`.
pub fn command(from: Option<KeySource>, file: Option<&Path>, json: bool) -> i32 {
    let found: Vec<KeyFound> = match (from, file) {
        (Some(source), Some(path)) => vec![KeyFound { source, path: path.to_path_buf() }],
        (None, Some(_)) => {
            eprintln!("cursio import: --file with --keys wants --from NAME, to say which terminal's file it is");
            return 2;
        }
        (Some(source), None) => {
            let Some(home) = crate::procinfo::home() else {
                eprintln!("cursio import: no home folder is known");
                return 1;
            };
            let found: Vec<KeyFound> = super::key_files::keys_found_with(&home, super::xdg_config().as_deref(), &super::AppData::here(&home)).into_iter().filter(|one| one.source == source).collect();
            if found.is_empty() {
                eprintln!("cursio import: no keys of {} were found (--file PATH reads a file from another place)", source.title());
                return 1;
            }
            found
        }
        (None, None) => keys_found(),
    };
    let blocks = read_all(&found);
    if json {
        println!("{}", json_of(&blocks));
        return i32::from(blocks.iter().any(|block| block.read.is_err()));
    }
    if blocks.is_empty() {
        println!("no keys of another terminal were found (looked for tmux, zellij, kitty, Herdr, WezTerm, Alacritty, Ghostty and iTerm2)");
        return 0;
    }
    print!("{}", report(&blocks));
    println!("Nothing was written. The window's Import (Settings, Appearance) shows the same keys and has the button that adds them to [keys].");
    i32::from(blocks.iter().any(|block| block.read.is_err()))
}

#[cfg(test)]
mod tests;
