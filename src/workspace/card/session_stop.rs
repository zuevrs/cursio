//! What Archive does to the background commands of a Thread (`ChatView::stop_background_commands`): putting a session away, by its row, its menu, the palette, a chosen group of
//! rows or `Archive all`, ends the programs and tasks that the agent of the session's open Thread left going, and the line that says it was put away says how many. Only the
//! Threads of the window that are in one of the sessions put away are asked, never another Thread, and never a pane with the agent in its own screen: the processes of a
//! Terminal are not the window's to end, and Archive has always only folded their session's row.

use super::*;
use crate::chat_ui::ChatView;

/// How many background commands were stopped, as the line of an Archive says it.
fn stopped_words(count: usize) -> String {
    tr_n!(count, "Stopped {n} background command.", "Stopped {n} background commands.")
}

/// `said`, the line of an Archive, and after it what was stopped: the line is as it was where nothing was.
pub(super) fn with_stopped(said: &str, stopped: usize) -> String {
    if stopped == 0 { said.to_string() } else { format!("{said} {}", stopped_words(stopped)) }
}

impl Workspace {
    /// Asks the background commands of the Threads that are open in the sessions `keys` to end, and gives how many were asked (`ChatView::stop_background_commands`). The Thread
    /// says which session it is in and who its agent is, and the key is made as the key of a pane's session always is (`focused_session_key`). A session that no pane of this window
    /// has open has nothing to stop here, and a pane with no session yet is in none.
    pub(super) fn stop_background_of(&self, keys: &[String], cx: &mut Context<Self>) -> usize {
        let threads: Vec<Entity<ChatView>> = self
            .panes
            .values()
            .filter_map(|pane| {
                let thread = pane.chat.clone()?;
                let terminal = pane.terminal.read(cx);
                let id = terminal.session()?.trim();
                let who = terminal.chat()?.who.as_str();
                (!id.is_empty() && keys.contains(&session_marks::key_of(who, id))).then_some(thread)
            })
            .collect();
        threads.into_iter().map(|thread| thread.update(cx, |thread, cx| thread.stop_background_commands(cx))).sum()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_stopped_leaves_the_line_as_it_was_and_something_stopped_is_said_after_it() {
        assert_eq!(with_stopped("Archived.", 0), "Archived.");
        let said = with_stopped("Archived.", 2);
        assert!(said.starts_with("Archived.") && said.contains('2'), "the count is said after the line: {said}");
    }
}
