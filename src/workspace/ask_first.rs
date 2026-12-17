//! What the switches of the card `Ask first` (Settings, General) make a press ask: closing a tab or a pane where something runs (a program in front of its shell, a command that an agent left
//! going, an agent that works), taking the pin off a tab, and Archive on a row of the Sessions panel. Each asks the way that closing a pinned tab always did (`confirm.rs`): the first press
//! says what it would do and does nothing, and the same press again, once the question could be read and in a few seconds, does it. A switch that is off asks nothing, and the press does
//! what it did (closing says at the foot what became of what ran: `close_words.rs`). The switch for closing is on as the window comes: a close that ended work with no word was a fault.

use super::*;

/// What a press of Unpin or of Archive asked about, and of which tab or session: the question that the same press answers (`Workspace::asking`).
#[derive(Clone, PartialEq)]
pub(super) enum Ask {
    Unpin(u64),
    Archive(String),
    /// The quote of a Terminal's words (its stem, `excerpt::Capture::stem`) that is to go to the Thread in this pane although that Thread works in another Project.
    Quote(PaneId, String),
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
    /// What closing `panes` asks because something runs in one of them (a program in front of a shell, or a command that the agent of a Thread left going), where `Ask before closing` is
    /// on, as it is as the window comes. It comes after the asks that closing always had (an agent that works or waits, a pinned tab, a locked project): where one of those asks, its
    /// words are said.
    pub(super) fn running_asks(&self, panes: &[PaneId], cx: &gpui_kit::App) -> Option<String> {
        if !self.config.ask_before_close_running {
            return None;
        }
        let roster = self.agents(cx);
        running_asks(panes.iter().filter(|id| self.program_in(&roster, **id, cx).is_some() || !self.commands_left_in(**id, cx).is_empty()).count())
    }

    /// The program (an editor, a server, a build: anything but a shell at its prompt) that is in front of the shell of the pane, by name. None for a pane that is a Thread's or a
    /// Browser's, one whose program ended or was lost, and one that is an agent's own screen: that is a session, which stays in Past sessions, and it counts only while it works (`busy_in`).
    pub(super) fn program_in(&self, roster: &[rail::Agent], id: PaneId, cx: &gpui_kit::App) -> Option<String> {
        let pane = self.panes.get(&id)?;
        if pane.browser.is_some() {
            return None;
        }
        let terminal = pane.terminal.read(cx);
        if terminal.exited.is_some() || terminal.lost || terminal.chat().is_some() {
            return None;
        }
        let process = terminal.process.as_deref().filter(|process| !crate::procinfo::is_shell(process))?;
        if roster.iter().any(|agent| agent.key.1 == id) {
            return None;
        }
        Some(self.program_name(process))
    }

    /// Whether the press that takes the pin off tab `id` goes on. Where `Ask before unpinning a tab` is on, the first press says so and does nothing; the same press again answers it.
    pub(super) fn unpin_goes(&mut self, id: u64, cx: &mut Context<Self>) -> bool {
        if !self.config.ask_before_unpin || self.press_answers(Ask::Unpin(id)) {
            return true;
        }
        self.put_question(tr!(UNPIN_ASKS).to_string(), cx);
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

    /// Whether a quote of a Terminal's words goes on to the Thread in `pane`. Words that were selected where one Project works do not go to a Thread of another Project until the same press says so a
    /// second time (`confirm.rs`): the first press says where the words are from and where they would go, and does nothing. It asks nothing where either place is not known or they are the same.
    pub(super) fn quote_goes(&mut self, pane: PaneId, capture: &crate::excerpt::Capture, cx: &mut Context<Self>) -> bool {
        let to = self.panes.get(&pane).and_then(|held| held.project.as_ref()).map(|found| found.root.to_string_lossy().into_owned());
        let Some((from, to)) = capture.record.project.clone().zip(to).filter(|(from, to)| from != to) else {
            return true;
        };
        if self.press_answers(Ask::Quote(pane, capture.stem())) {
            self.question_over(cx);
            return true;
        }
        let name = |root: &str| Path::new(root).file_name().map_or_else(|| root.to_string(), |name| name.to_string_lossy().into_owned());
        // Two folders that are called alike are told apart by where they are.
        let (from, to) = if name(&from) == name(&to) { (from, to) } else { (name(&from), name(&to)) };
        self.put_question(tr_f!("These words are from {from} and this Thread works in {to}. Quote them again to confirm", from = from, to = to), cx);
        false
    }

    /// Whether this press answers the question `ask` (the same press, once the question could be read: `confirm.rs`). Where it does not, it is the question, and the caller says it.
    fn press_answers(&mut self, ask: Ask) -> bool {
        self.asking.press(ask, std::time::Instant::now(), false)
    }
}
