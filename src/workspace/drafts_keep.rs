//! What the fields of a window hold is on the disk before the window goes.
//!
//! The field of a Thread and the prompt bar write their words at a pause in the typing (`ChatView::draft_touch`), and a pause that is not over when the window is closed goes with its view: the
//! red button and Close Window take the window away with its panes, and the end of the app that may follow finds no view to ask. `Shell::closing` writes down what the window keeps before it goes,
//! and this is the part of that which is the fields' own.

use super::*;

impl Workspace {
    /// Writes the words of every Thread and prompt bar of this window that a pause in the typing has not written yet. A field whose pause is over is left as it is.
    pub(crate) fn keep_drafts(&mut self, cx: &mut Context<Self>) {
        for pane in self.panes.values() {
            if let Some(chat) = &pane.chat {
                chat.update(cx, |chat, cx| chat.keep_draft(cx));
            }
            pane.view.update(cx, |view, cx| view.keep_prompt_words(cx));
        }
    }

    /// Writes the words of the prompt bar of the pane `id` that its pause in the typing has not written yet, for a pane that the window lets go of without closing it: its shell started
    /// again, its agent switched to the other form, made again after its server was replaced, or taken out into a window of its own. The view goes with the bar and the pause goes with it,
    /// so what was typed in the last moments is written now, under the keys of that pane only (`PromptBar::draft_keys`), where the pane that takes its place and the next bar of the
    /// folder look for it. A pane with no bar, or with a bar whose pause is over, writes nothing.
    pub(super) fn keep_prompt_words_of(&self, id: PaneId, cx: &mut Context<Self>) {
        if let Some(pane) = self.panes.get(&id) {
            pane.view.update(cx, |view, cx| view.keep_prompt_words(cx));
        }
    }
}

/// What the tests of the shell need of a window to leave words in the fields of its panes (`shell/draft_close_tests.rs`).
#[cfg(all(test, feature = "offscreen"))]
impl Workspace {
    /// A Thread in the pane `thread` (told `events`) with its field, and a shell pane `shell` with its prompt bar open, each in a tab of its own.
    pub(crate) fn fields_for_test(
        &mut self,
        thread: PaneId,
        shell: PaneId,
        events: &[crate::chat::Event],
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> (Entity<ChatView>, Entity<super::prompt_bar::PromptBar>) {
        self.thread_for_test(thread, events, window, cx);
        let chat = match self.panes[&thread].chat.clone() {
            Some(chat) => chat,
            None => {
                let terminal = self.panes[&thread].terminal.clone();
                let theme = self.theme;
                let chat = cx.new(|cx| ChatView::new(terminal, theme, "Menlo".into(), true, window, cx));
                self.panes.get_mut(&thread).expect("the pane was just made").chat = Some(chat.clone());
                chat
            }
        };
        super::door_tests::tab_of(self, &[shell], "shell", window, cx);
        let view = self.panes[&shell].view.clone();
        view.update(cx, |view, cx| view.toggle_prompt_bar(window, cx));
        let bar = view.read(cx).prompt_bar.clone().expect("the bar is open");
        (chat, bar)
    }
}
