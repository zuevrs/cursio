//! The line at the foot of the window about default keys that an update changed (`keymap::shipped`, his A1404: keep what he set).
//!
//! The first window of a start reads the record of the keys that the last version shipped and compares it with today's table. Where a command lost a key and the person never gave it keys of their
//! own, ONE line says so: `N shortcuts changed in the last update`, with `Keep previous`, `Use new` and a link to the list on the Keyboard page (`notice::Action::ShortcutsChanged`). A line that
//! went away with no press is not asked again as a line; the Keyboard page keeps a quiet line with the same two buttons until the person answers (`settings_ui/keyboard_page.rs`).
//! `Keep previous` writes the old keys as the person's own through `Pick::Keys`, as the Keyboard page writes them; `Use new` writes none and takes today's table as the record. Each says what it did,
//! with Undo (`UndoShortcutChange`), which puts the keys and the record back. A trial window, which keeps its data apart, and a window of another computer neither ask nor write.

use super::*;
use crate::keymap::moved::Keyboard;
use crate::keymap::shipped::{self, Answer};

/// The line of the window that asks, and what it was pressed for: the buttons of it are numbered as they stand (`Action::also`).
const KEEP: usize = 0;
const USE: usize = 1;

/// The commands that a staged update changed, with the key each had before it (`stage_shortcut_change`).
#[cfg(feature = "offscreen")]
const STAGED: [(&str, &str); 3] = [("find", "alt-cmd-f"), ("hide", "ctrl-cmd-h"), ("quit-and-end-sessions", "shift-cmd-q")];

impl Workspace {
    /// The window starts: the record is read and compared with the table, and the line asks when something that was not asked is waiting (`shipped::learn`). A window of another computer has none:
    /// the keys are this computer's.
    pub(super) fn start_shortcut_change(&mut self, cx: &mut Context<Self>) {
        self.learn_shortcut_changes(crate::remarks::is_trial(), cx);
    }

    /// The start of the window, for a window that is a trial or is not, so that a scripted run can stage the ask in the folder that it was given (`stage_shortcut_change`).
    fn learn_shortcut_changes(&mut self, trial: bool, cx: &mut Context<Self>) {
        if self.machine.is_some() {
            return;
        }
        let learned = shipped::learn_as(&shipped::path(), env!("CARGO_PKG_VERSION"), Keyboard::here(), &self.config.keys, trial);
        if learned.ask {
            self.notice_offering_to_read(shipped::count_words(learned.waiting.len()), notice::Action::ShortcutsChanged, cx);
        }
    }

    /// For a picture, in a scripted run: the record says that an update moved the default keys of three commands from other keys, as `start_shortcut_change` finds it at the start after such an
    /// update, so that the line at the foot asks and the Keyboard page keeps its strip. The record is written in the data folder that the run was given.
    #[cfg(feature = "offscreen")]
    pub fn stage_shortcut_change(&mut self, cx: &mut Context<Self>) {
        let mut then = shipped::Record::of_today("0.0.1", Keyboard::here());
        for (id, was) in STAGED {
            then.keys.insert(id.to_string(), vec![was.to_string()]);
        }
        then.save(&shipped::path());
        self.learn_shortcut_changes(false, cx);
    }

    /// A press on one of the controls of the line: `Keep previous`, `Use new`, or the link, which opens the Keyboard page where the list is (the page lights no row).
    pub(super) fn shortcut_change_press(&mut self, nth: usize, cx: &mut Context<Self>) {
        match nth {
            KEEP => self.shortcut_change_answer(Answer::Keep, cx),
            USE => self.shortcut_change_answer(Answer::Use, cx),
            _ => cx.emit(WorkspaceEvent::SettingRow { page: crate::settings_ui::Page::Shortcuts, title: "", group: None }),
        }
    }

    /// An answer: the record takes today's table, the old keys are written when they are kept, and the line says what was done with a button that takes it back.
    fn shortcut_change_answer(&mut self, how: Answer, cx: &mut Context<Self>) {
        let Some(done) = shipped::answer(how, &shipped::path(), env!("CARGO_PKG_VERSION"), Keyboard::here(), &self.config.keys) else { return };
        if !done.lines.is_empty() {
            cx.emit(WorkspaceEvent::Setting(Pick::Keys(done.lines)));
        }
        self.notice_offering(shipped::answered_words(how), notice::Action::UndoShortcutChange, cx);
    }

    /// The Undo of that line: the keys are as the file had them and the changes wait again, as a quiet line on the Keyboard page. It says nothing more: the keys coming back is the answer.
    pub(super) fn undo_shortcut_change(&mut self, cx: &mut Context<Self>) {
        let Some(before) = shipped::undo(&shipped::path(), &self.config.keys) else { return };
        if !before.is_empty() {
            cx.emit(WorkspaceEvent::Setting(Pick::Keys(before)));
        }
    }
}
