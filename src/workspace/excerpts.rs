//! The chip of a quote of a Terminal's words, pressed (`ChatEvent::ExcerptSource`): the lines are shown in the Terminal they were taken from, or the Thread says why they cannot be.
//!
//! The record of a quote (`excerpt::record_of`) names a pane and the run of a command in it, and is trusted for nothing: the lines are shown only where that pane still holds the same run, by the
//! moment its output began and the command that was typed, and its lines still say what the quote says (`Terminal::excerpt_standing`). A number that a later pane took over and a history that was
//! cut or erased answer "not here", and nothing else is shown in their place. A screen that was cleared keeps its lines in the history, and they are found there.

use super::*;
use crate::excerpt::{self, Standing};

impl Workspace {
    /// The chip of the quote in the file `path` was pressed in the Thread of the pane `from`. Where its lines are in the Terminal they came from, that pane is brought in front with them selected and
    /// at the top, and Back is the Thread (`nav.quote_return`). Where they are not, the foot line of `from` says why and the chip says that they are gone, if they are (`excerpt::mark_lost`), until a press finds them again (`excerpt::clear_lost`):
    /// a full-screen program in the Terminal only hides them until it ends, and a Terminal that let go of its older lines while it was out of sight has them back when it is shown. The words of the
    /// quote are the quote's whatever the Terminal does.
    pub(super) fn open_excerpt_source(&mut self, from: PaneId, path: &str, window: &mut Window, cx: &mut Context<Self>) {
        // Where nothing is kept of where the words came from (the record is gone) or the words are gone, it is not known whether they were taken from one command, and that is not said; no chip is marked either,
        // for nothing is known of the lines.
        let (Some(record), Some(words)) = (excerpt::record_of(path), excerpt::words_of_file(path)) else {
            self.say_for(from, tr!(excerpt::SOURCE_UNAVAILABLE).to_string(), true, TROUBLED, cx);
            return;
        };
        // The record says that they were taken from no one command, which is so.
        if record.run.is_none() {
            self.say_for(from, tr!(excerpt::NOT_ONE_COMMAND).to_string(), true, TROUBLED, cx);
            return;
        }
        let held = self.panes.get(&record.pane).filter(|pane| !pane.shows_chat() && pane.browser.is_none());
        let standing = held.map_or(Standing::Gone, |pane| pane.terminal.read(cx).excerpt_standing(&record, &words));
        let Standing::Here { .. } = standing else {
            if matches!(standing, Standing::Gone | Standing::Changed) {
                excerpt::mark_lost(path);
            }
            self.say_for(from, lines_not_here(standing).to_string(), true, TROUBLED, cx);
            if let Some(chat) = self.panes.get(&from).and_then(|pane| pane.chat.clone()) {
                chat.update(cx, |_, cx| cx.notify());
            }
            return;
        };
        // The lines are in the pane: a chip that an earlier press found gone (the Terminal was closed then) stops saying so.
        excerpt::clear_lost(path);
        // A Terminal that is shown after it was out of sight is not settled. It may have let go of its older lines, which the server gives back in a picture of the pane that begins with a reset;
        // and the frame that draws it first gives it the size of its space, which takes its selection away where the width is another. Either takes with it a selection and the place that the pane is
        // scrolled to, so the lines are shown once the pane has settled (`Terminal::show_excerpt_when_settled`). A pane that is in front already is settled.
        let in_sight = self.tabs.get(self.active).is_some_and(|tab| self.float.holds(tab, record.pane));
        let coming = held.and_then(|pane| pane.terminal.read(cx).picture_to_come());
        if !self.reveal(record.pane, window, cx) {
            self.say_for(from, tr!("That Terminal cannot be shown now").to_string(), true, TROUBLED, cx);
            return;
        }
        if let Some(pane) = self.panes.get(&record.pane) {
            pane.terminal.update(cx, |terminal, _| {
                if in_sight && coming.is_none() {
                    // The Terminal looks for the rows once more as it selects them, and looks after them for a few seconds: a width or a picture that comes late takes a selection away.
                    terminal.show_excerpt_of(&record, &words);
                } else {
                    terminal.show_excerpt_when_settled(record.clone(), words, coming, !in_sight);
                }
            });
            pane.view.update(cx, |_, cx| cx.notify());
        }
        self.nav.quote_return = Some((from, record.pane));
    }
}

/// What is said where the lines of a quote cannot be shown, by why.
fn lines_not_here(standing: Standing) -> &'static str {
    match standing {
        Standing::Here { .. } | Standing::Gone => tr!("Those lines are no longer in the Terminal"),
        Standing::Changed => tr!("The Terminal shows something else where those lines were"),
        Standing::Hidden => tr!("A program fills the Terminal now: its lines come back when it ends"),
        Standing::Unmarked => tr!(excerpt::NOT_ONE_COMMAND),
        Standing::Light => tr!("The Terminal is not holding its older lines now: open it, then press again"),
    }
}
