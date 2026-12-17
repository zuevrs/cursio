//! The answer of Claude Code to `/context`, read into a snapshot.
//!
//! Claude Code writes the answer as markdown: a line `**Tokens:** 21.6k / 270k (8%)`, the table `Estimated usage by category` (`Category | Tokens | Percentage`) with a row for each category, and
//! for the free space and the buffer that it keeps for its own compaction, and after it a table for some of the categories that lists what is in them (the tools of an MCP server, the custom agents, the
//! memory files, the skills), each with its tokens. The counts are estimates of the agent's, written to a tenth of a thousand.
//!
//! What is read, and what is not:
//! - A category is a row of the category table with a count. The rows `Free space` and `Autocompact buffer` are the room and the reserve, never a category, and a row of what is `(deferred)` is not
//!   in the context at all: none of the three is added to what is used.
//! - A table after it is read for the items of the category it is the table of, by its title, and only where that category is in the table of categories: no category is made for a list.
//! - A number that is not a count, or a table that has no `Tokens` column, is not read; an answer with no category table is no snapshot at all.
//!
//! Where Claude Code says the categories with no `/context` typed (read in the adapter `claude-agent-acp` 0.115.1 and its SDK 0.3.337, on 2026-12-17): it does not. The adapter asks the SDK for
//! `getContextUsage({ detail: "summary" })` to learn the window and keeps `rawMaxTokens` only (`context-window.js`); the SDK says the summary is an answer from the last response's usage and local
//! estimates, and its type has a list of categories (`sdk.d.ts`), but the adapter passes none of it on: its `usage_update` carries the tokens used, the window and the model's name, and its raw messages
//! (`_claude/sdkMessage`, which a client has to ask for) carry no context usage. Whether a summary has categories in it can be known only from a live session, which nothing here starts for it. So the
//! person's own `/context` is the one source, a Thread of Claude Code has its totals until the person presses it in the tray, and no category is made up. Nothing asks the SDK for a `full` count (one
//! `count_tokens` call for each category), sends a hidden command, or counts the categories here.

use super::{amount_of, id_of};
use crate::chat::parts::{Category, Item, Known, Kind, Measure, Scope, Snapshot, Source};

/// The line `**Tokens:** 21.6k / 270k (8%)`: what is used and the window, each where it is a count.
fn tokens_line(answer: &str) -> (Option<u64>, Option<u64>) {
    let Some(line) = answer.lines().map(|line| line.replace('*', "")).find(|line| line.trim_start().starts_with("Tokens:")) else {
        return (None, None);
    };
    let figures = line.trim_start().strip_prefix("Tokens:").unwrap_or_default();
    let Some((used, window)) = figures.split_once('/') else { return (None, None) };
    let window = window.trim().split(|ch: char| ch.is_whitespace() || ch == '(').next().and_then(amount_of).filter(|window| *window >= 1_000);
    (amount_of(used.trim()), window)
}

/// A table of the answer: the words of the heading above it, the names of its columns and its rows, each a list of cells.
struct Table {
    title: String,
    columns: Vec<String>,
    rows: Vec<Vec<String>>,
}

fn cells(line: &str) -> Option<Vec<String>> {
    let line = line.trim();
    let inner = line.strip_prefix('|')?;
    let inner = inner.strip_suffix('|').unwrap_or(inner);
    Some(inner.split('|').map(|cell| cell.trim().replace('`', "").trim().to_string()).collect())
}

fn is_rule(cells: &[String]) -> bool {
    !cells.is_empty() && cells.iter().all(|cell| !cell.is_empty() && cell.chars().all(|ch| matches!(ch, '-' | ':' | ' ')))
}

fn tables_of(answer: &str) -> Vec<Table> {
    let mut tables: Vec<Table> = Vec::new();
    let mut title = String::new();
    let mut open: Option<Table> = None;
    for line in answer.lines() {
        match cells(line) {
            Some(row) => match open.as_mut() {
                None => open = Some(Table { title: title.clone(), columns: row, rows: Vec::new() }),
                Some(table) if is_rule(&row) && table.rows.is_empty() => {}
                Some(table) => table.rows.push(row),
            },
            None => {
                tables.extend(open.take());
                let heading = line.trim().trim_start_matches('#').trim().replace('*', "");
                if line.trim_start().starts_with('#') {
                    title = heading;
                }
            }
        }
    }
    tables.extend(open.take());
    tables
}

fn column(table: &Table, names: &[&str]) -> Option<usize> {
    table.columns.iter().position(|column| names.iter().any(|name| column.eq_ignore_ascii_case(name)))
}

/// What the kind of an item of a category is.
fn kind_of(id: &str) -> Kind {
    match id {
        Known::TOOLS | Known::MCP => Kind::Tool,
        Known::SUBAGENTS => Kind::Helper,
        Known::RULES => Kind::Rule,
        Known::SKILLS => Kind::Skill,
        _ => Kind::Other,
    }
}

/// The snapshot that the answer of Claude Code to `/context` makes, or none where it is not that answer: no table of categories with a count in it. The Thread, the agent, the model and the moment are the
/// caller's to put in.
pub(crate) fn read(answer: &str) -> Option<Snapshot> {
    let (used, window) = tokens_line(answer);
    let tables = tables_of(answer);
    let by_category = tables.iter().find(|table| table.title.to_lowercase().contains("by category") && column(table, &["Tokens"]).is_some() && column(table, &["Category"]).is_some())?;
    let (name_at, tokens_at) = (column(by_category, &["Category"])?, column(by_category, &["Tokens"])?);
    let (mut free, mut buffer) = (None, None);
    let mut categories: Vec<Category> = Vec::new();
    for row in &by_category.rows {
        let (Some(name), Some(count)) = (row.get(name_at), row.get(tokens_at)) else { continue };
        let lower = name.to_lowercase();
        if name.is_empty() {
            continue;
        }
        let tokens = amount_of(count);
        if lower == "free space" {
            free = tokens;
        } else if lower.starts_with("autocompact buffer") || lower.starts_with("auto-compact buffer") {
            buffer = tokens;
        } else if lower.contains("(deferred)") {
            // Not in the context: the tools that Claude Code loads when they are called.
        } else {
            let id = id_of(name);
            if categories.iter().any(|category| category.id == id) {
                continue;
            }
            categories.push(Category { id, name: name.clone(), tokens, measure: Measure::Estimated, items: Vec::new() });
        }
    }
    if !categories.iter().any(|category| category.tokens.is_some()) {
        return None;
    }
    // The tables of what is in a category.
    for table in &tables {
        let title = table.title.to_lowercase();
        if std::ptr::eq(table, by_category) || title.contains("(deferred)") {
            continue;
        }
        let Some(tokens_at) = column(table, &["Tokens"]) else { continue };
        let id = id_of(table.title.trim());
        let Some(category) = categories.iter_mut().find(|category| category.id == id) else { continue };
        let path_at = column(table, &["Path"]);
        let detail_at = (0..table.columns.len()).find(|at| *at != 0 && *at != tokens_at && Some(*at) != path_at);
        for row in &table.rows {
            let (name, detail) = match path_at.and_then(|at| row.get(at)).filter(|path| !path.is_empty()) {
                // A table of files has the kind in its first column and the path in another (`Type | Path | Tokens`): the file's own name is the item, and the path is where it is from.
                Some(path) => (path.rsplit(['/', '\\']).find(|part| !part.is_empty()).unwrap_or(path).to_string(), Some(path.clone())),
                None => (row.first().cloned().unwrap_or_default(), detail_at.and_then(|at| row.get(at)).filter(|detail| !detail.is_empty()).cloned()),
            };
            if name.is_empty() {
                continue;
            }
            let number = category.items.len() + 1;
            category.items.push(Item {
                id: format!("{}/{number}", category.id),
                name,
                kind: kind_of(&category.id),
                tokens: row.get(tokens_at).and_then(|count| amount_of(count)),
                measure: Measure::Estimated,
                detail,
                turn: None,
            });
        }
    }
    Some(Snapshot { source: Source::ClaudeContext, scope: Scope::Window, window, total: used, free, buffer, categories, ..Snapshot::default() }.bounded())
}
