//! The settings that projects say for themselves, as a list: what the search of Settings gives for `@project` (`search_filters.rs`).
//!
//! It is read from the config the window holds, which is the file as it was last taken up, and asks the same layer that every page asks (`Config::for_folder`), so a table that does not hold (a
//! project that asks for more tools than the general level gives, a second table of one folder) is no line here. A project that says what the general settings say is a line too: it still says
//! it, and it stays when the general value changes. Nothing is kept.

use super::*;
use crate::config::project::{self, Key, View};
use std::path::PathBuf;

/// One setting that a project's own table says, with what the general settings say of it beside.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Own {
    /// The folder as the file wrote it in the header of the table: what a change to the table is written under.
    pub(super) table: String,
    /// The same as a cleaned path: how the project is told from another one, and what `This project` is chosen by.
    pub(super) folder: PathBuf,
    pub(super) key: Key,
    /// What the project says, and what the general settings say, in words.
    pub(super) now: String,
    pub(super) general: String,
    /// Whether the two read the same now (the project's line stays all the same: it is what it says when the general value changes).
    pub(super) same: bool,
}

/// Every setting that a project's own table says and that holds, project by project in the order of the file, and in the order of `project::ALLOWED` within a project. The scene behind a project's
/// Threads is the Thread's own to choose (`chat_ui::scene_card`) and no row of Settings tells it, so it is not here.
pub(super) fn own(config: &Config) -> Vec<Own> {
    let general_view = config.general_view();
    let mut found = Vec::new();
    for (table, folder) in config.project_tables() {
        let view = config.for_folder(&folder);
        // The table that holds for a folder is one: where two tables name the same folder the second says nothing.
        if view.project_key() != Some(table.as_str()) {
            continue;
        }
        for row in project::ALLOWED {
            if row_title(row.key).is_none() || !view.is_set(row.key) {
                continue;
            }
            let (now, general) = (words(&view, row.key), words(&general_view, row.key));
            found.push(Own { table: table.clone(), folder: folder.clone(), key: row.key, same: now == general, now, general });
        }
    }
    found
}

/// The title of the row that tells a setting that a project may say, in English: where a line of the list goes to. None for a setting that no row of Settings tells.
pub(super) fn row_title(key: Key) -> Option<&'static str> {
    Some(match key {
        Key::DefaultChatAgent => catalogue_page::agent_page::everyone::DEFAULT_AGENT,
        Key::ChatTools => crate::mcp_setup::TOOLS_FOR_THREADS,
        Key::Checkpoints => checkpoints_page::CHECKPOINTS,
        Key::NotifyEnabled => tr_const!("Banners"),
        Key::NotifyBell => tr_const!("Bell banner"),
        Key::NotifyPrograms => tr_const!("Messages from programs"),
        Key::NotifyFinishedAfter => tr_const!("Long commands"),
        Key::NotifyAgentIdle => tr_const!("Agent goes quiet"),
        Key::WorktreeCleanDays => clean_rows::CLEAN_TITLE,
        Key::WorktreeIdleDays => clean_rows::IDLE_TITLE,
        Key::ThreadBackground => return None,
    })
}

/// What a folder sees for a setting, in words: a switch is on or off, a number of seconds or days is itself and none is off, an agent is its name, and no name is the first one that is ready.
fn words(view: &View, key: Key) -> String {
    let on = |yes: bool| if yes { tr!("On").to_string() } else { tr!("Off").to_string() };
    let count = |number: u64| if number == 0 { tr!("Off").to_string() } else { number.to_string() };
    match key {
        Key::DefaultChatAgent => view.default_chat_agent.clone().filter(|name| !name.is_empty()).unwrap_or_else(|| tr!("First ready").to_string()),
        Key::ChatTools => view.chat_tools.word().to_string(),
        Key::Checkpoints => on(view.checkpoints_in_chats()),
        Key::NotifyEnabled => on(view.notifications.enabled),
        Key::NotifyBell => on(view.notifications.bell),
        Key::NotifyPrograms => on(view.notifications.programs),
        Key::NotifyFinishedAfter => count(view.notifications.finished_after),
        Key::NotifyAgentIdle => count(view.notifications.agent_idle),
        Key::WorktreeCleanDays => count(u64::from(view.worktree_clean_days)),
        Key::WorktreeIdleDays => count(u64::from(view.worktree_idle_days)),
        Key::ThreadBackground => String::new(),
    }
}
