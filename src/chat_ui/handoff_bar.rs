//! How much of the conversation goes along when it is handed to another agent or forked into a tab of its own (`handoff::HandoffMode`).
//!
//! The mode is set by the hand-off door of the workspace (`ChatView::set_handoff_mode`), and it is kept for the rest of the chat: what the
//! window does for a hand-off and a fork from a message reads it (`ChatView::handoff_choice_with`) when it makes the brief.
//! Where nothing was chosen at the door the level is what Settings say (`switch_carries`, all of it unless it was changed), which is what a hand-off
//! always was. The changes that Summary + Git Diff
//! carries are read when that mode is chosen or when the door is about to open (`ChatView::prepare_handoff_with`), and again when a turn has
//! ended since, away from the keys: the window's hand-off is synchronous and git is not to be waited for there.

use super::*;
use crate::gitops::{self, Scope};
use crate::handoff::payload::Choices;
use crate::handoff::{Extras, HandoffMode, MOST_DIFF};

/// The most of a patch that is kept in the window while it waits to be handed over: the brief keeps `MOST_DIFF` of it.
const MOST_KEPT: usize = MOST_DIFF * 4;

/// The uncommitted changes of a folder, as they were read.
struct Changes {
    /// Where they were read, and after which turn (the footer that ended the last one), to read them again when another ends.
    root: PathBuf,
    after: Option<usize>,
    /// Where git could not say (it is not a clone, or it is not there) there is none.
    patch: Option<String>,
}

/// What a chat keeps of the choice.
#[derive(Default)]
pub(super) struct State {
    /// What was chosen on the switch of the hand-off door for this conversation, or none where nothing was: the window's default is what goes along then
    /// (`handoff_choice_with`, Settings `switch_carries`).
    pub mode: Option<HandoffMode>,
    /// What the person pinned or left out of the preview of this switch: it is for that one switch, and it is gone when the preview is shut or the switch is made. A preview that is only pointed at another agent is still that switch.
    pub choices: Choices,
    /// The card that shows what another agent would receive (`handoff_preview.rs`), while one stands.
    pub preview: Option<super::handoff_preview::Preview>,
    /// What the person approved on that card and the window has not switched by yet.
    pub approved: Option<super::handoff_preview::Approved>,
    /// A switch of agent was begun in this Thread and has not ended: a second one is not begun.
    pub switching: bool,
    /// The asks for the card that the window has not answered yet (a press, a pin, a part left out), by number: only the answer of the newest one that was not put away is shown, so an answer that comes when the card was
    /// put away meanwhile, or after a newer ask, shows nothing (`handoff_request.rs`).
    pub requests: super::handoff_request::Requests,
    /// What a card that is asked for anew begins with, from the press of a look until the window begins to make the card: a press that the window refuses never gets that far, and the card that stands keeps what was chosen on it.
    pub look: Option<Choices>,
    changes: Option<Changes>,
    /// Where the changes are being read.
    reading: Option<PathBuf>,
}

/// The staged and the loose changes of a folder as one patch: none where git cannot say.
fn read_changes(root: &Path) -> Option<String> {
    let staged = gitops::diff_all(root, None, Scope::Staged).ok()?;
    let loose = gitops::diff_all(root, None, Scope::Unstaged).ok()?;
    Some(format!("{staged}{loose}").chars().take(MOST_KEPT).collect())
}

impl ChatView {
    /// What a hand-off or a fork of this conversation carries where nothing was ever chosen on its switch: all of it, as a hand-off always did.
    /// The window asks `handoff_choice_with` and gives what Settings say; this one is for the tests that never set it.
    #[cfg(test)]
    pub(crate) fn handoff_choice(&self, cx: &App) -> (HandoffMode, Extras) {
        self.handoff_choice_with(HandoffMode::Full, cx)
    }

    /// What a hand-off, a fork or a switch of the agent of this conversation carries: the mode that was chosen on its switch, `default` (what Settings
    /// say) where none was, and what goes with it (the changes only for the mode that has them, and only if they were read where the agent works).
    pub(crate) fn handoff_choice_with(&self, default: HandoffMode, cx: &App) -> (HandoffMode, Extras) {
        let mode = self.handoff.mode.unwrap_or(default);
        let todos = self.terminal.read(cx).chat().map(|log| log.todos.clone()).unwrap_or_default();
        let diff = if mode.carries_diff() {
            let root = self.agent_root(cx);
            self.handoff.changes.as_ref().filter(|changes| Some(&changes.root) == root.as_ref()).and_then(|changes| changes.patch.clone())
        } else {
            None
        };
        // Whether the Thread that takes the brief up has the tool that reads an earlier Thread is not the bar's to know: the window says it (`reads_threads`). Nor are the notes that were written down
        // for the work: they depend on the Project and the account that the switch goes to, so the window reads them (`recall`) where it makes the brief.
        (mode, Extras { diff, todos, reads_threads: false, choices: self.handoff.choices.clone(), recall: Default::default() })
    }

    /// A level of the hand-off door was chosen: the mode is this from now on, and its changes are read where it has some.
    pub(crate) fn set_handoff_mode(&mut self, mode: HandoffMode, cx: &mut Context<Self>) {
        self.handoff.mode = Some(mode);
        if mode.carries_diff() {
            self.read_handoff_changes(cx);
        }
        cx.notify();
    }

    /// What a window does when it is about to show the choice in its door of a hand-off: the changes of the folder are read
    /// if the mode that is chosen carries them, so they are there when the choice is made. The window asks `prepare_handoff_with`; this one
    /// is for the tests that never set what Settings say.
    #[cfg(test)]
    pub(crate) fn prepare_handoff(&mut self, cx: &mut Context<Self>) {
        self.prepare_handoff_with(HandoffMode::Full, cx);
    }

    /// The same where `default` is what goes along when nothing was chosen on the switch (Settings `switch_carries`).
    pub(crate) fn prepare_handoff_with(&mut self, default: HandoffMode, cx: &mut Context<Self>) {
        if self.handoff.mode.unwrap_or(default).carries_diff() {
            self.read_handoff_changes(cx);
        }
    }

    /// The footer that ended the last turn: what tells that another turn has ended since the changes were read.
    fn last_turn_end(&self, cx: &App) -> Option<usize> {
        self.terminal.read(cx).chat().and_then(|log| log.items.iter().rposition(|item| matches!(item, Item::Footer { .. })))
    }

    /// The changes are read again when a turn has ended since they were, for as long as the mode that carries them is the one that is chosen.
    /// It is called at every change of the conversation, so what it asks is cheap where nothing is to be done.
    pub(super) fn handoff_refresh(&mut self, cx: &mut Context<Self>) {
        if !self.handoff.mode.is_some_and(HandoffMode::carries_diff) || self.handoff.reading.is_some() {
            return;
        }
        if self.handoff.changes.as_ref().is_some_and(|changes| changes.after == self.last_turn_end(cx)) {
            return;
        }
        self.read_handoff_changes(cx);
    }

    /// The uncommitted changes of where the agent works are read, away from the keys. Where the agent is on another computer, git here
    /// would say something of the wrong folder: they are not read, and the brief says so.
    fn read_handoff_changes(&mut self, cx: &mut Context<Self>) {
        if !self.local || self.handoff.reading.is_some() {
            return;
        }
        let Some(root) = self.agent_root(cx) else { return };
        let after = self.last_turn_end(cx);
        self.handoff.reading = Some(root.clone());
        cx.spawn(async move |this, cx| {
            let folder = root.clone();
            let patch = cx.background_executor().spawn(async move { read_changes(&folder) }).await;
            this.update(cx, |this, cx| {
                this.handoff.reading = None;
                this.handoff.changes = Some(Changes { root, after, patch });
                cx.notify();
            })
            .ok();
        })
        .detach();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_changes_are_read_from_a_clone_the_staged_ones_first_and_no_more_than_the_window_keeps() {
        let dir = crate::testkit::scratch::fresh("handoff-bar");
        // Not a clone: git cannot say, and nothing is kept.
        assert_eq!(read_changes(&dir), None);
        let git = |args: &[&str]| {
            let ran = std::process::Command::new("git")
                .args(["-c", "user.name=t", "-c", "user.email=t@example.com", "-c", "commit.gpgsign=false"])
                .args(args)
                .current_dir(&dir)
                .output()
                .expect("git runs");
            assert!(ran.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&ran.stderr));
        };
        git(&["init", "-q"]);
        std::fs::write(dir.join("a.txt"), "one\n").unwrap();
        std::fs::write(dir.join("b.txt"), "x\n").unwrap();
        git(&["add", "."]);
        git(&["commit", "-q", "-m", "first"]);
        assert_eq!(read_changes(&dir).as_deref(), Some(""), "a clone with nothing changed has an empty patch, which is not no patch");
        std::fs::write(dir.join("b.txt"), "x\ny\n").unwrap();
        git(&["add", "b.txt"]);
        std::fs::write(dir.join("a.txt"), "uno\n").unwrap();
        let patch = read_changes(&dir).unwrap();
        assert!(patch.find("b/b.txt").unwrap() < patch.find("b/a.txt").unwrap(), "{patch}");
        assert_eq!(context::diff_counts(&patch), (2, 2, 1));
        let long: String = (0..30_000).map(|n| format!("line {n}\n")).collect();
        std::fs::write(dir.join("a.txt"), long).unwrap();
        assert_eq!(read_changes(&dir).unwrap().chars().count(), MOST_KEPT);
    }
}

/// What a window does before it shows the choice, in GPUI's test context over a chat that has a clone to look at.
#[cfg(all(test, feature = "offscreen"))]
mod in_a_window {
    use super::super::window_tests::chat_window;
    use super::*;
    use crate::chat::{Event, How};
    use gpui_kit::TestAppContext;

    #[gpui_kit::test]
    fn getting_ready_for_the_door_reads_the_changes_for_the_level_that_carries_them_and_reads_nothing_for_the_others(cx: &mut TestAppContext) {
        let said = vec![
            Event::User { text: "change the readme".into(), queued: false, files: Vec::new() },
            Event::Said { text: "Changed it.".into(), fresh: true },
            Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
        ];
        let (_guard, _handle, terminal, view) = chat_window(cx, true, said);
        let dir = crate::testkit::scratch::fresh("handoff-ready");
        let git = |args: &[&str]| {
            let ran = std::process::Command::new("git")
                .args(["-c", "user.name=t", "-c", "user.email=t@example.com", "-c", "commit.gpgsign=false"])
                .args(args)
                .current_dir(&dir)
                .output()
                .expect("git runs");
            assert!(ran.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&ran.stderr));
        };
        git(&["init", "-q"]);
        std::fs::write(dir.join("README.md"), "hello").unwrap();
        git(&["add", "."]);
        git(&["commit", "-q", "-m", "first"]);
        std::fs::write(dir.join("README.md"), "hello again").unwrap();
        terminal.update(cx, |terminal, _| terminal.cwd = Some(dir.clone()));
        // The whole of it has no changes to read: getting ready reads none, and the level is then set where nothing reads (the field itself).
        cx.update(|cx| view.update(cx, |view, cx| view.prepare_handoff(cx)));
        cx.run_until_parked();
        view.update(cx, |view, _| view.handoff.mode = Some(HandoffMode::SummaryAndDiff));
        cx.update(|cx| assert_eq!(view.read(cx).handoff_choice(cx).1.diff, None, "nothing was read for the whole of it"));
        // The level that carries them has them read when the door is to be shown, and read again the next time it is.
        cx.update(|cx| view.update(cx, |view, cx| view.prepare_handoff(cx)));
        cx.run_until_parked();
        let diff = cx.update(|cx| view.read(cx).handoff_choice(cx).1.diff).expect("the changes were read");
        assert!(diff.contains("+hello again"), "{diff}");
        std::fs::write(dir.join("README.md"), "hello once more").unwrap();
        cx.update(|cx| view.update(cx, |view, cx| view.prepare_handoff(cx)));
        cx.run_until_parked();
        let diff = cx.update(|cx| view.read(cx).handoff_choice(cx).1.diff).expect("they were read again");
        assert!(diff.contains("+hello once more") && !diff.contains("+hello again"), "{diff}");
    }
}
