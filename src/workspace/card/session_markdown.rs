//! `Copy session as markdown` in the menu of the row of an earlier session: what was said in the file of a session of Claude Code, Codex, omp or pi, put on the clipboard as the same
//! document that `Copy Thread as markdown` makes of a Thread in front of the person. The file is read away from the window's thread and the clipboard is touched only when there are
//! words to put on it. A session of an agent that keeps no file of its own (Cursor Agent, OpenCode), one whose file is gone, and one on another computer have no such line.

use super::*;
use crate::chat::Item;
use crate::session_index::{self, Said, Who};

/// The document of what a session said: the words in the order that they were written, under the name of the agent. Empty where nothing was said, which is the rule of a Thread's
/// document too.
pub(super) fn document(agent: &str, said: &[Said]) -> String {
    let items: Vec<Item> = said
        .iter()
        .map(|said| match said.who {
            Who::You => Item::User { text: said.text.to_string(), queued: false, files: Vec::new() },
            Who::Agent => Item::Said(said.text.to_string()),
        })
        .collect();
    crate::chat::export::thread_markdown(agent, &items)
}

/// Whether the menu of a row has the line: the session is a file of this computer, of an agent whose files the reader knows.
pub(super) fn offered(seen: &Seen, local: bool) -> bool {
    local && matches!(seen, Seen::File(past) if session_index::Source::of(past).is_some())
}

impl Workspace {
    /// The session of `seen` goes on the clipboard as a Markdown document, and the shell is told so; where the file cannot be read, or nothing was said in it, the clipboard is left as
    /// it was and the shell says why.
    pub(super) fn copy_session_markdown(&mut self, seen: &Seen, cx: &mut Context<Self>) {
        let Seen::File(past) = seen else { return };
        let Some(path) = past.file.clone() else { return };
        let (product, agent) = (past.product, past.product.name());
        cx.spawn(async move |this, cx| {
            let read = cx.background_executor().spawn(async move { session_index::read_messages(product, &path).map(|said| document(agent, &said)) }).await;
            let _ = this.update(cx, |_, cx| {
                let line = match read {
                    None => tr!("That session could not be read").to_string(),
                    Some(text) if text.is_empty() => tr!("Nothing was said in that session").to_string(),
                    Some(text) => {
                        cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string(text));
                        tr!("Session copied as Markdown").to_string()
                    }
                };
                cx.emit(WorkspaceEvent::Tell(line));
            });
        })
        .detach();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn said(who: Who, text: &str) -> Said {
        Said { who, at: None, text: text.into() }
    }

    #[test]
    fn a_session_is_the_document_of_a_thread_with_the_words_in_order() {
        let log = [said(Who::You, "Fix the login page"), said(Who::Agent, "I changed the form."), said(Who::You, "And the tests?")];
        let text = document("Claude Code", &log);
        assert!(text.starts_with("# Thread with Claude Code\n"), "{text}");
        let (fix, changed, tests) = (text.find("Fix the login page"), text.find("I changed the form."), text.find("And the tests?"));
        assert!(fix < changed && changed < tests && fix.is_some(), "the words stand in the order that they were said: {text}");
        assert_eq!(text.matches("## You").count(), 2, "{text}");
        assert_eq!(text.matches("## Claude Code").count(), 1, "{text}");
    }

    #[test]
    fn a_session_with_nothing_said_has_no_document() {
        assert_eq!(document("Claude Code", &[]), "");
        assert_eq!(document("Claude Code", &[said(Who::Agent, "   ")]), "");
    }
}
