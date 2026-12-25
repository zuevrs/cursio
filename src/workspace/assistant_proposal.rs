//! An ordinary send to an assistant can yield one proposed decision. Only its complete, successful answer can
//! make the proposal. A replay never starts a watch and Keep remains the only way to accept the suggestion.

use super::assistants::Of;
use super::*;
use crate::assistant_memory::{record::Source, scope::Anchor};
use crate::assistants::agent::Part;
use crate::chat::{ChatLog, How, Item};

pub(super) struct Turn {
    of: Of,
    session: String,
    revision: u64,
    at: usize,
    replays: u32,
    fingerprint: String,
}

/// The protocol in the assistant's standing note is a whole line, never a search in Markdown or a tool result.
fn suggestion(reply: &str) -> Option<&str> {
    if reply.len() > 2048 {
        return None;
    }
    let line = reply.trim_end_matches(['\r', '\n']);
    let words = line.strip_prefix("I suggest saving a project rule: ").or_else(|| line.strip_prefix("Предлагаю запомнить правило проекта: "))?;
    if !words.starts_with(char::is_alphabetic) || !words.chars().all(|c| c.is_alphanumeric() || " .,-'’–—".contains(c))
        || words.contains("--") || words.split_whitespace().count() < 2
        || crate::typeahead::looks_secret(words) || crate::elicit::says_secret(words) || crate::report::redact(words) != words
    {
        return None;
    }
    // A shell command can also be made up of ordinary words alone.
    let first = words.split_whitespace().next()?.to_ascii_lowercase();
    if matches!(first.as_str(), "git" | "rm" | "sudo" | "sh" | "bash" | "zsh" | "cmd" | "powershell" | "curl" | "wget" | "cargo" | "npm" | "python" | "python3" | "cursio") {
        return None;
    }
    Some(words)
}

impl Turn {
    fn answer<'a>(&self, log: &'a ChatLog) -> Option<(&'a str, u32)> {
        let Item::User { text, queued: false, files } = log.items.get(self.at)? else { return None };
        if log.author_of(self.at) != log.who || !files.is_empty() || crate::chat_restart::fork_at::fingerprint(text) != self.fingerprint {
            return None;
        }
        // An adapter can announce missing model metadata before the first word.
        // The notice itself must never become the source of a decision.
        let mut rows = log.items.iter().skip(self.at + 1).skip_while(|row| matches!(row, Item::Thought(_) | Item::Note { bad: false, .. }));
        let Item::Said(reply) = rows.next()? else { return None };
        if !matches!(rows.next()?, Item::Footer { how: How::Fine, .. }) {
            return None;
        }
        let words = suggestion(reply)?;
        let message = log.items.iter().take(self.at + 1).filter(|row| matches!(row, Item::User { queued: false, .. })).count();
        Some((words, u32::try_from(message).ok()?))
    }
}

impl Workspace {
    pub(super) fn watch_assistant_reply(&mut self, pane: PaneId, at: usize, replays: u32, session: &str, fingerprint: &str, cx: &mut Context<Self>) {
        self.assistants.notes.turns.remove(&pane);
        if self.machine.is_some() {
            return;
        }
        let look = self.assistants_seen();
        let Some(of) = self.tie_of_pane(pane, &look.snapshot, cx) else { return };
        let Some(one) = look.snapshot.get(&of.assistant) else { return };
        let Some(log) = self.panes.get(&pane).and_then(|p| p.terminal.read(cx).chat()) else { return };
        if log.session.as_deref() != Some(session) { return; }
        if of.binding.is_none() || !of.host.is_empty() || one.talks.agent != of.agent || log.replays != replays {
            return;
        }
        self.assistants.notes.turns.insert(pane, Turn { of, session: session.to_owned(), revision: one.revision, at, replays, fingerprint: fingerprint.to_owned() });
    }

    pub(super) fn assistant_reply(&mut self, pane: PaneId, cx: &mut Context<Self>) {
        // A failed or interrupted turn consumes the watch too. No later event can reuse it.
        let Some(turn) = self.assistants.notes.turns.remove(&pane) else { return };
        let Some(log) = self.panes.get(&pane).and_then(|p| p.terminal.read(cx).chat()) else { return };
        if log.over || log.replays != turn.replays || log.history > turn.at || log.session.as_ref() != Some(&turn.session) {
            return;
        }
        let Some((words, message)) = turn.answer(log) else { return };
        let base = self.assistants.store.read();
        if self.machine.is_some() || self.tie_of_pane(pane, &base, cx).as_ref() != Some(&turn.of) {
            return;
        }
        let Some((one, binding)) = base.sole_holder_of(&turn.session) else { return };
        // ACP shortens the home folder to ~ in the greeting. Check the actual local folder against the current grant.
        let Some(folder) = log.folder() else { return };
        if binding.part != Part::Talks || one.revision != turn.revision || one.talks.agent != turn.of.agent
            || !one.check_use("", &folder).is_ok_and(|clear| clear.project == turn.of.project)
        {
            return;
        }
        let Ok(at) = Anchor::check(&base, &turn.of.assistant, &turn.of.project) else { return };
        let title = log.title.as_deref().filter(|title| !crate::typeahead::looks_secret(title) && !crate::elicit::says_secret(title)).unwrap_or_default();
        let made = self.assistants.notes.memory.change(|book, now| {
            let from = Source {
                host: String::new(), agent: turn.of.agent, thread: turn.session, message: Some(message),
                task: None, title: title.to_string(), at: now,
            };
            book.put_forward(&at, words, Some(from), now)
        });
        if made.is_ok() {
            self.assistants.forget_decisions();
            self.notes_reload();
            cx.notify();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::suggestion;

    #[test]
    fn only_a_whole_explicit_proposal_in_plain_words_is_eligible() {
        let start = "I suggest saving a project rule: ";
        assert_eq!(suggestion(&format!("{start}Use short labels.\n")), Some("Use short labels."));
        assert_eq!(suggestion("Предлагаю запомнить правило проекта: Сохранять даты в UTC."), Some("Сохранять даты в UTC."));
        for words in ["", "git status", "rm -rf build", "let value = 2", "/run check", "Use `git status`", "Save the password", "Use tabs\nMore text", "Hi\u{202e} there"] {
            assert!(suggestion(&format!("{start}{words}")).is_none());
        }
        let line = format!("{start}Use short labels.");
        for text in ["Use short labels.".to_string(), format!("> {line}"), format!("```\n{line}\n```"), format!("Here is an example:\n{line}")] {
            assert!(suggestion(&text).is_none());
        }
    }
}
