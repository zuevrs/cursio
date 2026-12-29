//! Current wire names are independent of the historical connection notice.
//! A report changes availability only. It can never edit an assistant's policy.
use std::collections::BTreeMap;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Roster {
    // Keep negative reports too. A preview can withdraw a tool before the
    // older replay arrives, and the latest event for each name wins.
    present: BTreeMap<String, bool>,
}

impl Roster {
    pub(super) fn names(&self) -> impl Iterator<Item = &str> {
        self.present.iter().filter_map(|(name, active)| active.then_some(name.as_str()))
    }

    pub(super) fn withdrawn(&self) -> impl Iterator<Item = &str> {
        self.present.iter().filter_map(|(name, active)| (!active).then_some(name.as_str()))
    }

    pub(super) fn add(&mut self, names: &[String]) {
        self.record(names.iter().map(String::as_str), true);
    }

    /// A removal can arrive alone as quiet output or alongside an addition,
    /// which goes straight to the window's connection notice on a live run.
    pub(super) fn removed(&mut self, text: &str, commands: &str, device: &str) {
        if !text.contains("removed ") && !text.contains("unmounted ") {
            return;
        }
        let text = text.trim();
        let line = text.strip_prefix('[').and_then(|s| s.strip_suffix(']')).map_or(text, str::trim);
        let list = if let Some(parts) = line.strip_prefix(commands) {
            parts.split(';').find_map(|part| part.trim().strip_prefix("removed "))
        } else {
            let fact = line.strip_prefix(device).map_or(line, |tail| tail.trim_start_matches(':').trim_start());
            fact.strip_prefix("unmounted ")
        };
        if let Some(list) = list {
            self.withdraw(list);
        }
    }

    fn withdraw(&mut self, list: &str) {
        // A roster can mix ordinary commands and MCP names. Reject prose and
        // incomplete tokens instead of guessing which part to discard.
        let list = list.trim();
        if list.split(',').map(str::trim).any(|part| part.is_empty() || part.contains(char::is_whitespace)) {
            return;
        }
        self.record(list.split(',').map(str::trim), false);
    }

    fn record<'a>(&mut self, names: impl Iterator<Item = &'a str>, active: bool) {
        for name in names {
            if let Some(raw) = name.strip_prefix("mcp__")
                && raw.contains('_') && raw.chars().all(|c| c.is_alphanumeric() || "_.:-".contains(c)) {
                self.present.insert(name.to_owned(), active);
            }
        }
    }

    pub(super) fn merge(&mut self, newer: Self) {
        self.present.extend(newer.present);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_mixed_notice_replaces_only_the_withdrawn_names_and_reconnects() {
        use crate::chat::{ChatLog, Event};
        let mut log = ChatLog::default();
        let note = |text: &str| Event::Note { text: text.to_owned(), bad: false };
        log.apply(note("Tool commands: added mcp__tree_grow, mcp__tree_trim"));
        log.apply(note("Tool commands: removed mcp__tree_trim from this list"));
        log.apply(Event::Note { text: "Tool commands: removed mcp__tree_grow".into(), bad: true });
        assert_eq!(log.mounts.toolbox_wire_names().count(), 2);
        log.apply(Event::Thought { text: "[Tool commands: added mcp__tree_prune; removed mcp__tree_grow]".into() });
        assert!(!log.mounts.toolbox_wire_names().any(|name| name == "mcp__tree_grow"));
        assert!(log.mounts.toolbox_wire_names().any(|name| name == "mcp__tree_prune"));
        log.apply(note("Tool commands: removed retry, mcp__tree_trim"));
        log.apply(note("xd://: unmounted mcp__tree_prune"));
        assert!(log.mounts.toolbox_entries().is_empty());
        log.apply(note("xd://: mounted mcp__tree_trim"));
        assert!(log.mounts.toolbox_wire_names().eq(["mcp__tree_trim"]));
    }

    #[test]
    fn replay_does_not_resurrect_withdrawn_names_and_reconnect_can_replace_them() {
        let mut replay = Roster::default();
        let mut preview = Roster::default();
        let old = "mcp__files_list_all".to_owned();
        let new = "mcp__files_list_recent".to_owned();
        let other = "mcp__files_list".to_owned();
        replay.add(&[old.clone(), other.clone()]);
        preview.withdraw(&old);
        preview.add(std::slice::from_ref(&new));
        let opened = replay.clone();
        for invalid in ["removed mcp__files_list", "ordinary: removed mcp__files_list", "unmounted mcp__files_list and more"] {
            replay.removed(invalid, "Tool commands:", "xd://");
        }
        assert_eq!(opened, replay);
        replay.merge(preview);
        assert_ne!(opened, replay);
        assert!(replay.withdrawn().eq([old.as_str()]));
        assert!(!replay.names().any(|item| item == old));
        assert!(replay.names().any(|item| item == other));
        replay.add(std::slice::from_ref(&old));
        replay.withdraw(&new);
        assert!(replay.names().eq(opened.names()));
    }
}
