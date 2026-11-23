//! What the switches of the card `Ask first` (Settings, General) make a press ask: closing a tab or a pane where a program runs in front of its shell, taking the pin off a tab, and Archive on a row
//! of the Sessions panel. Each asks the way that closing a pinned tab always did (`confirm.rs`): the first press says what it would do and does nothing, and the same press again, once the
//! question could be read and in a few seconds, does it. A switch that is off asks nothing, and the press does what it did.

use super::*;

/// What a press of Unpin or of Archive asked about, and of which tab or session: the question that the same press answers (`Workspace::asking`).
#[derive(Clone, PartialEq)]
pub(super) enum Ask {
    Unpin(u64),
    Archive(String),
}

/// What taking a pin off, and putting a session away, say the first time.
const UNPIN_ASKS: &str = tr_const!("Unpin this tab? Unpin it again to confirm");
const ARCHIVE_ASKS: &str = tr_const!("Archive this session? Archive it again to confirm");

/// What closing says when `running` programs run in the panes that go: nothing when none does.
pub(super) fn running_asks(running: usize) -> Option<String> {
    match running {
        0 => None,
        n => Some(tr_n!(n, "A program is running in it. Close it again to confirm", "{n} programs are running in them. Close it again to confirm")),
    }
}

impl Workspace {
    /// What closing `panes` asks because a program runs in one of them, where the person turned `Ask before closing a running terminal` on. It comes after the asks that closing always had
    /// (an agent that works or waits, a pinned tab, a locked project): where one of those asks, its words are said.
    pub(super) fn running_asks(&self, panes: &[PaneId], cx: &gpui_kit::App) -> Option<String> {
        if !self.config.ask_before_close_running {
            return None;
        }
        running_asks(panes.iter().filter(|id| self.runs_a_program(**id, cx)).count())
    }

    /// Whether a program (an editor, a server, a build: anything but a shell at its prompt) is in front of the shell of the pane.
    fn runs_a_program(&self, id: PaneId, cx: &gpui_kit::App) -> bool {
        self.panes.get(&id).is_some_and(|pane| pane.terminal.read(cx).process.as_deref().is_some_and(|process| !crate::procinfo::is_shell(process)))
    }

    /// Whether the press that takes the pin off tab `id` goes on. Where `Ask before unpinning a tab` is on, the first press says so and does nothing; the same press again answers it.
    pub(super) fn unpin_goes(&mut self, id: u64, cx: &mut Context<Self>) -> bool {
        if !self.config.ask_before_unpin || self.press_answers(Ask::Unpin(id)) {
            return true;
        }
        self.say_here(tr!(UNPIN_ASKS).to_string(), false, cx);
        false
    }

    /// Whether the press of Archive on the session `key` goes on, in the same way (`Ask before archiving a session`). It is said in the line at the foot of the window, where putting
    /// a session away says that it was.
    pub(super) fn archive_goes(&mut self, key: &str, cx: &mut Context<Self>) -> bool {
        if !self.config.ask_before_archive || self.press_answers(Ask::Archive(key.to_string())) {
            return true;
        }
        self.notice(tr!(ARCHIVE_ASKS), false, cx);
        false
    }

    /// Whether this press answers the question `ask` (the same press, once the question could be read: `confirm.rs`). Where it does not, it is the question, and the caller says it.
    fn press_answers(&mut self, ask: Ask) -> bool {
        self.asking.press(ask, std::time::Instant::now(), false)
    }
}
