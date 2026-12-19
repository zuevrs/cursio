//! The line at the foot of the window that says what the window just did: "Task cancelled. Its worktree is still there", "Worktree
//! removed", and whatever else the window is told to say (`WorkspaceEvent::Tell`). A banner of the system says the same, but it is easy
//! to miss, it can be switched off, and it is gone a moment later; this is the answer that is in the window. It is one line over the
//! panes' edge (clear of the composer, which stands above it), in the colours of the theme, and one at a time: a new line
//! takes the place of the one that was up. The foot of the middle is where it stands until the file says another of six places
//! (`notifications.position`, `config::NoticePosition`; Settings, Notifications has the row), always over the panes.
//!
//! How a line stands is its `Level` (`plugins::Level`, the one tone that every notice of the window has): plain words and what was done go by themselves after
//! `SETTLED`, something that could not be done (a refusal) after `TROUBLED`, and something that FAILED stays until it is put away: an error with a reason is read,
//! and a red line that went in seven seconds was not. Words that come after an error do not take its place: it stays beside them (`Notices::kept`), and the same error
//! said again is the one that is up. A line with a button that was asked for waits instead: the person answers it with the button, puts it away with Esc or by
//! clicking it, or has it replaced by what the next thing says.
//! A line may have a button and go by itself as well (`Notices::offer`: what the window did and the person may take back, the Undo after
//! Archive), and any line that goes by itself is held for as long as the pointer is on it, so that neither the button nor the words are taken from under the
//! hand or the eye. It takes no Esc, which a pane may be waiting for, and nor does an error: Esc interrupts the agent in a pane, and a key that does that is not also
//! a way to lose what failed. What a line says and how long it stays is `Notices`, which knows no window, so that its rules are
//! tests; the rest of this file is the window's side of it: the timer, the key, the click, the pointer and the drawing.
//!
//! A line that is held and has a button shows how long it has: a hairline along its foot that is whole when the line comes and shortens over the
//! line's time (`Ebb`), so that a person who wants the Undo sees it. It stands where it is while the pointer is on the line, as the line does, goes
//! on from there when the pointer leaves, and has run out when the line goes. A run that wants no motion has none.

use super::notice_card::{BUTTON_MOST, CROSS, Face, GO, Handler, Stand, card, come, go, in_place, is_long, look_at, over, quiet_link, shut_words, stack, width_of};
#[cfg(test)]
use super::notice_card::HEIGHT;
use super::pill::{AFTER_POINTER, Timer};
use super::plugins::Level;
use super::*;
use crate::design::{self, Surface as _, Tone};
use crate::design::{Form, Shaped};

/// How long a line stays that is a sentence or two and not a word (`Notices::tell_to_read`): about as long as it takes to read them.
const READ: Duration = Duration::from_secs(8);

/// How long the Undo line after an archive stays (`Notices::offer`, b3724): five seconds, which is the toast of the agents' list in Cursor and
/// long enough for a hand to find a button, where the two and a half seconds of any other words were not. The key that takes the archive back
/// outlives the line by two seconds (`session_archive_history::KEYS_FOR`).
pub(super) const UNDO_LINE: Duration = Duration::from_secs(5);

/// The room that the controls of a line that has `Use new` and a link beside its button take at its end (`Action::room`): the two buttons in one well, and the words of the link.
const ALSO_ROOM: f32 = 290.0;

// ---- what the line is -----------------------------------------------------------------------------------------------------

/// What the button on a line does when it is pressed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Action {
    /// Takes away the worktree that a task left behind when it was cancelled once it was made (`tasks.rs`).
    RemoveWorktree(PathBuf),
    /// Puts the session that a press of Archive took out of the list back as it was (`Workspace::undo_session_archive`): `before` is how it
    /// stood when that press came. The line that has it is the one of that press, so each press has its own.
    UndoArchive { key: String, before: card::Archiving },
    /// Brings back the branches that one clean-up deleted together (`Workspace::undo_branch_cleanup`): `batch` is the name that git gave them
    /// when it deleted them, and `machine` the Computer whose folder it was (none: this Mac).
    UndoBranches { machine: Option<String>, root: PathBuf, batch: String },
    /// Stops the clone that `Open repository...` is making (`open_repo.rs`): the switch is the one that clone looks at. The line that has it is that
    /// clone's, and says how far it has got (`Notices::refresh`).
    CancelClone(crate::gitops::clone::Cancel),
    /// Puts the sessions that ONE press put away (`Archive older sessions`, `Archive all`) back as each stood before it (`Workspace::undo_sessions_archive`): the same button as
    /// `UndoArchive`, for a run. One session is `UndoArchive`.
    UndoArchiveMany { entries: Vec<(String, card::Archiving)> },
    /// Puts the keys that were set on a command in the palette back as the file had them (`Workspace::undo_key_remap`): the lines of `[keys]` that the press changed, each as it was.
    UndoKeys { before: crate::keymap::remap::Lines },
    /// The default keys that an update changed are asked about once (`shortcut_change.rs`): this is its first button, `Keep previous`; `Use new` and the link to the list stand beside it (`also`).
    ShortcutsChanged,
    /// Takes the answer to that back: the keys as the file had them and the record of shipped keys as it was (`keymap::shipped::undo`).
    UndoShortcutChange,
    /// Takes back a press of Snooze (`Workspace::undo_session_snooze`): the session stands as it did before that press. The line that has it is the one of that press, which the button carries
    /// with whose it was, as the Undo of an archive does.
    UndoSnooze(crate::session_snooze::Pressed),
}

/// A control that stands beside the button of a line: what it says, what a script calls it, and whether it is a link (quiet words) and not a button.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Also {
    pub label: &'static str,
    pub probe: &'static str,
    pub link: bool,
}

impl Action {
    /// The words on the button.
    pub fn label(&self) -> &'static str {
        match self {
            Action::RemoveWorktree(_) => tr!("Remove worktree"),
            Action::UndoArchive { .. } | Action::UndoArchiveMany { .. } | Action::UndoBranches { .. } | Action::UndoKeys { .. } | Action::UndoShortcutChange | Action::UndoSnooze(_) => tr!("Undo"),
            Action::CancelClone(_) => tr!("Stop"),
            Action::ShortcutsChanged => tr!("Keep previous"),
        }
    }

    /// The controls that stand beside the button, in the order they are drawn after it: the line that asks about changed shortcuts has `Use new` and a link to the list on the Keyboard page.
    pub fn also(&self) -> Vec<Also> {
        match self {
            Action::ShortcutsChanged => vec![
                Also { label: tr!("Use new"), probe: "shortcut-change-use", link: false },
                Also { label: tr!("Show list"), probe: "shortcut-change-list", link: true },
            ],
            _ => Vec::new(),
        }
    }

    /// The room that the controls of the line take at the end of it, which what the words may have is what is left of the card (`is_long`).
    pub fn room(&self) -> f32 {
        match self {
            Action::ShortcutsChanged => ALSO_ROOM,
            _ => BUTTON_MOST,
        }
    }

    /// What the button is called to a script (`ctl NAME`) and in the registry of the controls: one name for each kind of button.
    pub fn probe(&self) -> &'static str {
        match self {
            Action::RemoveWorktree(_) => "window-notice-action",
            Action::UndoArchive { .. } | Action::UndoArchiveMany { .. } => "session-archive-undo",
            Action::UndoBranches { .. } => "branch-cleanup-undo",
            Action::CancelClone(_) => "open-repository-stop",
            Action::UndoKeys { .. } => "key-remap-undo",
            Action::ShortcutsChanged => "shortcut-change-keep",
            Action::UndoShortcutChange => "shortcut-change-undo",
            Action::UndoSnooze(_) => "session-snooze-undo",
        }
    }

    /// Every name that `probe` and `also` give, so that the registry forgets the ones that the line that is up has not got.
    pub const PROBES: [&'static str; 10] = [
        "window-notice-action",
        "session-archive-undo",
        "branch-cleanup-undo",
        "open-repository-stop",
        "key-remap-undo",
        "shortcut-change-keep",
        "shortcut-change-undo",
        "shortcut-change-use",
        "shortcut-change-list",
        "session-snooze-undo",
    ];
}

/// What the pointer has done to a line that is held while it is on it (`Notice::holds`). A new line starts with neither: a pointer that
/// rests where the line before it stood is not told to it again by the frame (the hover is of the element and not of the line), and a line
/// that is not held for a hand that was there before it is the safe way to be wrong, a line that stays for ever is not.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Hold {
    /// The pointer is on the line now.
    pub on: bool,
    /// The line's time ran out while the pointer was on it, or while it was open: it was kept, and goes `AFTER_POINTER` after the pointer leaves or the message is closed.
    pub due: bool,
    /// The person opened the message to read it: it stays for as long as it is open, as it does under the pointer.
    pub read: bool,
}

impl Hold {
    /// Whether the time of the line may not end it now: the pointer is on it, or it is open.
    pub fn pinned(self) -> bool {
        self.on || self.read
    }

    /// Whether the line is drawn as it is and not as its time would have it: under the pointer, open, and for the moment after the pointer.
    pub fn keeps(self) -> bool {
        self.on || self.read || self.due
    }
}

/// How much of its time a line that is held has left, which is how long the hairline along its foot is (1.0 is the whole of it): a line that comes has all
/// of it, and what is left shortens evenly to the end of the line. It stands where it is while the pointer is on the line, and goes on from there when the
/// pointer leaves, over what the line has left: to the end that its own timer gives it, or, where its time had run out under the pointer, over the time
/// that leaving gives it (`AFTER_POINTER`), so that the hairline has run out when the line goes and never before or after. It reads no clock: what time it
/// is comes with each question.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Ebb {
    /// What was left when the stretch that runs now began, and when it began.
    from: f32,
    since: Instant,
    /// When the stretch has run out: the end of the line's own time, or the end of the time that leaving gave it.
    until: Instant,
    /// The end of the line's own time, which a stretch that begins before it runs to.
    ends: Instant,
    /// The pointer is on the line: what is left stands still.
    held: bool,
    /// Which stretch it is: the frames that draw it are asked for by this number, so that a stretch that begins again asks for its own.
    pub stretch: u32,
}

impl Ebb {
    /// A line that came at `now` and has `lasts`.
    pub fn begin(now: Instant, lasts: Duration) -> Ebb {
        Ebb { from: 1.0, since: now, until: now + lasts, ends: now + lasts, held: false, stretch: 0 }
    }

    /// What is left at `now`, from 1.0 down to 0.0.
    pub fn left(&self, now: Instant) -> f32 {
        if self.held {
            return self.from;
        }
        let span = self.until.saturating_duration_since(self.since).as_secs_f32();
        if span <= 0.0 {
            return 0.0;
        }
        let gone = now.saturating_duration_since(self.since).as_secs_f32();
        (self.from * (1.0 - gone / span)).clamp(0.0, 1.0)
    }

    /// The pointer came onto the line at `now`: what is left stands where it is.
    pub fn hold(&mut self, now: Instant) {
        if self.held {
            return;
        }
        self.from = self.left(now);
        self.since = now;
        self.held = true;
        self.stretch += 1;
    }

    /// The pointer left the line at `now`; `due` says that the line's time had run out while it was on, so that the line has only the time that leaving gives it.
    /// What is left goes on from where it stands.
    pub fn release(&mut self, now: Instant, due: bool) {
        if !self.held {
            return;
        }
        self.since = now;
        self.until = if due { now + AFTER_POINTER } else { self.ends };
        self.held = false;
        self.stretch += 1;
    }

    /// Whether it stands still.
    pub fn stands(&self) -> bool {
        self.held
    }

    /// How long the stretch that runs now lasts from where it began: what the frames that draw it are asked for.
    pub fn span(&self) -> Duration {
        self.until.saturating_duration_since(self.since)
    }
}

/// The line that is up.
#[derive(Clone, Debug)]
pub(super) struct Notice {
    /// Which line it is: what it fades in by, and what the pointer's news is for. The line that replaces it is another.
    pub id: u64,
    /// What it says, on one line.
    pub text: String,
    /// What it said, with its line breaks, when it had any: what the card shows when it is opened (`Face::full`).
    pub raw: Option<String>,
    /// How it stands: plain words, something that was done, something that could not be done here (it goes by itself), or something that failed (it stays
    /// until it is put away).
    pub level: Level,
    /// The button on it, when it has one.
    pub action: Option<Action>,
    /// How long it stays when nobody answers it. None for a line with a button that was asked for (`Notices::ask`), which waits to be answered.
    pub lasts: Option<Duration>,
    /// What the pointer has done to it, when it is held (`holds`).
    pub hold: Hold,
    /// What is left of its time, which the hairline along its foot shows (only a line that is held has one).
    pub ebb: Ebb,
    /// The one timer that ends the line: the one that was started with it, or the later one that `Notices::pointed` starts when the
    /// pointer leaves a line that was kept. A timer that is not this one is of a time that has passed, and takes nothing.
    timer: u64,
    /// When it came: how clear and how big it is at any moment of its time (`notice_card::look_at`), which is how it stands when it is taken away (`Going`).
    pub born: Instant,
}

/// A line that was taken away while it could still be seen (`Notices::let_go`): put away with a click or Esc, answered with its button, taken the place of by another line, or let go by the pointer that had held it. It stays in
/// the list for the moment that its going takes (`notice_card::GO`), so that the window draws it going, from how clear and how big it was, and not gone from one frame to the next as it was. It is only a picture: nothing of it is pressed.
#[derive(Clone, Debug)]
pub(super) struct Going {
    pub notice: Notice,
    /// Whether it was the error that stands beside the line that is up (`Notices::kept`), whose place is the second.
    pub kept: bool,
    /// How clear and how big it was at the moment that it was taken away (`look_at`).
    pub from: (f32, f32),
    /// When it was taken away.
    pub since: Instant,
}

/// The most lines that go at once: a burst of words that each take the place of the last has no use for more than the few that can be seen.
pub(super) const MOST_GOING: usize = 4;

/// A card clearer than this when it is taken away is worth a going; one that had faded out by its own time has nothing left to show, and is not brought back to be put away.
pub(super) const SEEN: f32 = 0.05;

impl Notice {
    /// Whether the line is held while the pointer is on it: it goes by itself. A person who is reading it, or reaching for its button, is not to have it
    /// taken from under the eye or the hand, whether it has a button or not; a line that stays until it is put away does not go and needs no hold.
    pub fn holds(&self) -> bool {
        self.lasts.is_some()
    }

    /// It says that something went wrong, or could not be done: what the list of notices counts as a problem.
    pub fn bad(&self) -> bool {
        self.level.bad()
    }

    /// It stays until the person puts it away: an error with no button, which no timer ends and no other words take the place of (`Notices::put` keeps it).
    pub fn stays(&self) -> bool {
        self.level == Level::Error && self.lasts.is_none() && self.action.is_none()
    }

    /// Whether the hairline along its foot is drawn: only a line with a button that goes by itself, which a person who wants the button should see run out.
    pub fn ebbs(&self) -> bool {
        self.holds() && self.action.is_some()
    }
}

/// How long a line of this level stays when nobody answers it: plain words and a thing that was done for `SETTLED`, a refusal for `TROUBLED`, and an error for no
/// time at all. An error that said why something failed and went in seven seconds was never read.
fn lasts_of(level: Level) -> Option<Duration> {
    match level {
        Level::Error => None,
        Level::Warn => Some(TROUBLED),
        Level::Info | Level::Ok => Some(SETTLED),
    }
}

/// How long a note of a pane stays when the code that said it gave no time (`Workspace::say`): a word that something was done goes in a moment (`NOTED`, which is for
/// "Copied"), and a refusal is read as long as a refusal at the foot is (`lasts_of`), where it went in a second and was gone before it was read.
pub(super) fn note_lasts(bad: bool) -> Duration {
    if bad { TROUBLED } else { NOTED }
}

/// The panes whose note says `line` in the same words and does not say that something failed: what a copy told both ways (the pane, then the line at the foot) would stand as two
/// cards of one sentence in the column. An error is kept: it is read, and the line at the foot is not its place.
fn notes_saying<'a>(notes: impl Iterator<Item = (PaneId, &'a PaneNote)>, line: &str) -> Vec<PaneId> {
    notes.filter(|(_, note)| !note.error && note.text == line).map(|(id, _)| id).collect()
}

/// The words on one line: a line break or a run of blanks is one space.
pub(super) fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The one line that may be up, and the count that tells a line, and the timer that was started for it, from the ones before it.
#[derive(Default)]
pub(super) struct Notices {
    shown: Option<Notice>,
    /// An error that other words came after: it stays beside them until it is put away (`put`, `dismiss_kept`), and is never the line that Esc, a timer or the pointer is for.
    kept: Option<Notice>,
    notes: u64,
    /// The lines that were taken away a moment ago and are going (`Going`), oldest first. Nothing reads them but the drawing.
    going: Vec<Going>,
}

impl Notices {
    pub fn shown(&self) -> Option<&Notice> {
        self.shown.as_ref()
    }

    /// The lines that are still going at `now` (`Going`), oldest first: what the window draws over the place of the line that is up, or in the place of the one that is not.
    pub fn going(&self, now: Instant) -> impl Iterator<Item = &Going> {
        self.going.iter().filter(move |going| now.saturating_duration_since(going.since) < GO)
    }

    /// Lets go of the lines whose going is over at `now`: the window asks before it draws, so that a card that has gone is not left in the frame as a clear box that takes the pointer.
    pub fn forget_gone(&mut self, now: Instant) {
        self.going.retain(|going| now.saturating_duration_since(going.since) < GO);
    }

    /// A line is taken away: where motion is wanted and the line could still be seen, it goes (`Going`) from how it stood: whole while the pointer held it or its message was open, else as `look_at` says of its time. A
    /// line that had faded out by its own time has nothing to show, and where motion is not wanted (a scripted run, Reduce motion) a line is gone in the frame that took it away, as it always was.
    fn let_go(&mut self, notice: Notice, kept: bool) {
        if widgets::moves() {
            self.let_go_at(widgets::now(), notice, kept);
        }
    }

    /// `let_go` at `now`, for a run that shows motion: what it does with the line.
    fn let_go_at(&mut self, now: Instant, notice: Notice, kept: bool) {
        let from = if notice.hold.keeps() { (1.0, 1.0) } else { look_at(now.saturating_duration_since(notice.born), notice.lasts) };
        if from.0 < SEEN {
            return;
        }
        self.forget_gone(now);
        if self.going.len() >= MOST_GOING {
            self.going.remove(0);
        }
        self.going.push(Going { notice, kept, from, since: now });
    }

    /// The error that stays beside the line that is up, when another line came after it.
    pub fn kept(&self) -> Option<&Notice> {
        self.kept.as_ref()
    }

    /// Whether the line that is up has a button that was asked for (`ask`) and was not pressed: it is waiting for the person, and Esc is
    /// for it. A line that has a button and goes by itself (`offer`) does not wait for anyone, and a key that is meant for a pane is not
    /// taken from it.
    pub fn waits(&self) -> bool {
        self.shown.as_ref().is_some_and(|notice| notice.action.is_some() && notice.lasts.is_none())
    }

    /// Words for a moment: `SETTLED`, or `TROUBLED` when something could not be done (`bad`). They take the place of the line that was up, and the
    /// timer to start is returned. Words that are only blanks say nothing, and the line that was up stays.
    pub fn say(&mut self, text: &str, bad: bool) -> Option<Timer> {
        self.say_at(text, if bad { Level::Warn } else { Level::Info })
    }

    /// `say` at a level: an error has no time and so no timer, it stays until it is put away (`dismiss`); the same error said again while it is up is the one that is up.
    pub fn say_at(&mut self, text: &str, level: Level) -> Option<Timer> {
        let lasts = lasts_of(level);
        let id = self.put(text, level, None, lasts)?;
        lasts.map(|wait| Timer { serial: id, wait })
    }

    /// Words with a button. The line stays until the person answers it, so there is no timer.
    pub fn ask(&mut self, text: &str, action: Action) {
        self.put(text, Level::Info, Some(action), None);
    }

    /// Words with a button that go by themselves, after `UNDO_LINE`: what the window did and the person may take back (the Undo after
    /// Archive). They are held for as long as the pointer is on them (`pointed`), so that the button is not taken from under the
    /// hand, and they take no Esc (`waits`). They take the place of the line that was up, and the timer to start is returned.
    pub fn offer(&mut self, text: &str, action: Action) -> Option<Timer> {
        let id = self.put(text, Level::Info, Some(action), Some(UNDO_LINE))?;
        Some(Timer { serial: id, wait: UNDO_LINE })
    }

    /// `offer` for a line that is more than a word or two and has a button that matters (the Undo of a clean-up of branches): it stays for
    /// `READ`, as a sentence does, and not for `SETTLED`. It is held under the pointer and takes no Esc, as `offer`'s are.
    pub fn offer_to_read(&mut self, text: &str, action: Action) -> Option<Timer> {
        let id = self.put(text, Level::Info, Some(action), Some(READ))?;
        Some(Timer { serial: id, wait: READ })
    }

    /// The pointer came onto the line `id` or left it (`on` says which): a line that is held (`Notice::holds`) stays while it is on. The
    /// news of a line that is not up any more, or of one that is not held, changes nothing. Where the line's time ran out under the pointer,
    /// leaving starts the time that the pointer's going gives it (`AFTER_POINTER`): the timer to start is returned.
    pub fn pointed(&mut self, id: u64, on: bool) -> Option<Timer> {
        let notice = self.shown.as_mut().filter(|notice| notice.id == id && notice.holds())?;
        if notice.hold.on == on {
            return None;
        }
        notice.hold.on = on;
        if on {
            notice.ebb.hold(widgets::now());
        } else {
            notice.ebb.release(widgets::now(), notice.hold.due);
        }
        if on || notice.hold.read || !notice.hold.due {
            return None;
        }
        // The time of the line is past and the pointer was the reason it stayed: only the timer of this leaving can end it now.
        self.notes += 1;
        notice.timer = self.notes;
        Some(Timer { serial: self.notes, wait: AFTER_POINTER })
    }

    /// The person opened the message of the line `id` to read it, or closed it again (`open` says which): a line that goes by itself stays while its message is open, as it does
    /// under the pointer. Closing a message whose line ran out of time meanwhile starts the time that the line is given after that (`AFTER_POINTER`): the timer to start is returned.
    pub fn opened(&mut self, id: u64, open: bool) -> Option<Timer> {
        let notice = self.shown.as_mut().filter(|notice| notice.id == id)?;
        if notice.hold.read == open {
            return None;
        }
        notice.hold.read = open;
        if open || notice.hold.on || !notice.hold.due {
            return None;
        }
        self.notes += 1;
        notice.timer = self.notes;
        Some(Timer { serial: self.notes, wait: AFTER_POINTER })
    }

    /// `opened` for the error that stays beside the line that is up: it has no time, so there is nothing to start.
    pub fn kept_opened(&mut self, open: bool) {
        if let Some(notice) = self.kept.as_mut() {
            notice.hold.read = open;
        }
    }

    /// What the shell was told to say (`WorkspaceEvent::Tell`): plain words for a moment. A line with a button that says just these words
    /// is the window's own answer to the very thing the shell tells of, and it said it first: it stays as it is, with its button.
    pub fn tell(&mut self, text: &str) -> Option<Timer> {
        let words = one_line(text);
        if self.shown.as_ref().is_some_and(|notice| notice.action.is_some() && notice.text == words) {
            return None;
        }
        self.say(&words, false)
    }

    /// What the shell was told to say that is more than a word or two (what a first run did, and where it is undone): plain words that stay
    /// for `READ` and not for `SETTLED`, which is for "Copied". It takes the place of the line that was up.
    pub fn tell_to_read(&mut self, text: &str) -> Option<Timer> {
        let id = self.put(text, Level::Info, None, Some(READ))?;
        Some(Timer { serial: id, wait: READ })
    }

    fn put(&mut self, said: &str, level: Level, action: Option<Action>, lasts: Option<Duration>) -> Option<u64> {
        let text = one_line(said);
        if text.is_empty() {
            return None;
        }
        let raw = Some(said.trim()).filter(|raw| raw.contains('\n')).map(str::to_string);
        // The same error again, while it is up, is the one that is up: it is not drawn twice.
        let said = |notice: &Notice| notice.stays() && notice.text == text;
        if level == Level::Error && action.is_none() && (self.shown.as_ref().is_some_and(said) || self.kept.as_ref().is_some_and(said)) {
            return None;
        }
        self.notes += 1;
        let now = widgets::now();
        let ebb = Ebb::begin(now, lasts.unwrap_or_default());
        // An error stays until it is put away: other words do not take its place, they come beside it, and the older of two errors goes to the list of notices only. What they take the place of goes (`let_go`).
        match self.shown.take() {
            Some(old) if old.stays() => {
                if let Some(older) = self.kept.replace(old) {
                    self.let_go(older, true);
                }
            }
            Some(old) => self.let_go(old, false),
            None => {}
        }
        self.shown = Some(Notice { id: self.notes, text, raw, level, action, lasts, hold: Hold::default(), ebb, timer: self.notes, born: now });
        Some(self.notes)
    }

    /// A timer ran out: the line goes if the timer is the one that was started for it. A line that waits for the person does not go by
    /// a timer, and a line that the pointer is on is kept: its time is marked as past, and the pointer's leaving ends it. True when the
    /// line went.
    pub fn expire(&mut self, serial: u64) -> bool {
        let Some(notice) = self.shown.as_mut().filter(|notice| notice.timer == serial && notice.lasts.is_some()) else {
            return false;
        };
        if notice.hold.pinned() {
            notice.hold.due = true;
            return false;
        }
        // A line that went by its own time has faded as it went; one that the pointer or its open message held was drawn whole, and goes now (`let_go` tells the two apart).
        if let Some(gone) = self.shown.take() {
            self.let_go(gone, false);
        }
        true
    }

    /// The words of the line that is up change where they stand, when it is the line that has `action`: it keeps its place, its number and so its
    /// fade (a line that is put again comes in again, and a figure that counts up must not). A line that is not up any more, or has another button,
    /// is left as it is. True when the words changed.
    pub fn refresh(&mut self, action: &Action, text: &str) -> bool {
        let text = one_line(text);
        match self.shown.as_mut().filter(|notice| notice.action.as_ref() == Some(action)) {
            Some(notice) if notice.text != text && !text.is_empty() => {
                notice.text = text;
                true
            }
            _ => false,
        }
    }

    /// The line that is up goes when it is the one that has `action`: what ends a line that was waiting for something, without taking the place of
    /// a line that has come since. True when it went.
    pub fn withdraw(&mut self, action: &Action) -> bool {
        if self.shown.as_ref().is_some_and(|notice| notice.action.as_ref() == Some(action)) {
            if let Some(gone) = self.shown.take() {
                self.let_go(gone, false);
            }
            return true;
        }
        false
    }

    /// Esc, or a click on the words: the line is put away, whatever it was, and goes (`let_go`). True when there was one.
    pub fn dismiss(&mut self) -> bool {
        match self.shown.take() {
            Some(gone) => {
                self.let_go(gone, false);
                true
            }
            None => false,
        }
    }

    /// The error that stays beside the line is put away, and goes. True when there was one.
    pub fn dismiss_kept(&mut self) -> bool {
        match self.kept.take() {
            Some(gone) => {
                self.let_go(gone, true);
                true
            }
            None => false,
        }
    }

    /// The button was pressed: the line is over, and goes, and what the button does is given back. A line that has no button gives nothing and stays
    /// (the line that was up when the press came is not always the one that was pressed).
    pub fn press(&mut self) -> Option<Action> {
        if self.shown.as_ref().is_none_or(|notice| notice.action.is_none()) {
            return None;
        }
        let gone = self.shown.take()?;
        let action = gone.action.clone();
        self.let_go(gone, false);
        action
    }
}

// ---- the window's side ----------------------------------------------------------------------------------------------------

impl Workspace {
    /// What the shell was told to say (`WorkspaceEvent::Tell`), said in the window as well as in the banner.
    pub fn tell(&mut self, text: String, cx: &mut Context<Self>) {
        self.notice_of_the_foot(&text, false, cx);
        self.drop_notes_saying(&text);
        if let Some(timer) = self.notices.tell(&text) {
            self.notice_timer(timer, cx);
        }
        cx.notify();
    }

    /// A pane that said the same words a moment ago (a copy tells the pane and then the window) gives them up to the line at the foot: one card, not two.
    fn drop_notes_saying(&mut self, line: &str) {
        let doubled = notes_saying(self.panes.iter().filter_map(|(id, pane)| Some((*id, pane.note.as_ref()?))), line);
        for id in doubled {
            if let Some(pane) = self.panes.get_mut(&id) {
                pane.note = None;
            }
        }
    }

    /// What the shell was told to say that takes a moment to read: the same line, for `READ`.
    pub fn tell_to_read(&mut self, text: String, cx: &mut Context<Self>) {
        self.notice_of_the_foot(&text, false, cx);
        self.drop_notes_saying(&text);
        if let Some(timer) = self.notices.tell_to_read(&text) {
            self.notice_timer(timer, cx);
        }
        cx.notify();
    }

    /// `tell_to_read` for words that name what was just pressed (`Explain a shortcut`): the line at the foot says them for as long as they are read, and the list of notices, which keeps
    /// what the foot says, does not take them in, so that a letter that was typed is written down nowhere.
    pub fn tell_to_read_unlisted(&mut self, text: String, cx: &mut Context<Self>) {
        self.drop_notes_saying(&text);
        if let Some(timer) = self.notices.tell_to_read(&text) {
            self.notice_timer(timer, cx);
        }
        cx.notify();
    }

    /// What a script says in the window (`notice`, `note` and `toast` of `harness.rs`): the words at a level, in the line at the foot, as the note of the pane in front, or as the
    /// message of the plugin that the script names with `plugin` (its key and its name; what comes after a `|` is the message's second line). They go the way the code's own words go. The
    /// level `offer` or `ask` makes the line at the foot one with the button of a worktree that a task left behind (`Remove worktree`, of a folder that is not there), which goes by itself or waits.
    pub(crate) fn say_by_script(&mut self, how: &str, level: &str, words: &str, plugin: (&str, &str), window: &mut Window, cx: &mut Context<Self>) {
        let button = || Action::RemoveWorktree(PathBuf::from("cursio-script-worktree-that-is-not-there"));
        match (how, level) {
            ("notice", "offer") => return self.notice_offering(words, button(), cx),
            ("notice", "ask") => return self.notice_asking(words, button(), window, cx),
            _ => {}
        }
        let level = Level::of(level);
        let bad = level.bad();
        match how {
            // An error is what failed and why: it stays until it is put away, as the code's own errors do (`say_here_error`), where a refusal goes by itself.
            "note" if level == Level::Error => self.say_here_error(words.to_string(), cx),
            "note" => self.say_here(words.to_string(), bad, cx),
            "toast" => {
                let (title, more) = match words.split_once('|') {
                    Some((title, more)) => (title.trim(), Some(more.trim())),
                    None => (words.trim(), None),
                };
                self.plugin_say(plugin, level, title, more, Some(window), cx);
            }
            _ => self.notice_at(words, level, cx),
        }
    }

    /// Words from the window's own code, for a moment (longer when something could not be done: a refusal, which goes by itself).
    pub(super) fn notice(&mut self, text: impl AsRef<str>, bad: bool, cx: &mut Context<Self>) {
        self.notice_at(text, if bad { Level::Warn } else { Level::Info }, cx);
    }

    /// What failed, and why: the line stays until the person puts it away (a click on it, or its X), where `notice(.., true)` goes after seven seconds. For a failure that
    /// has a reason worth reading, not for a request that cannot be done here (`No tab to close`).
    pub fn notice_error(&mut self, text: impl AsRef<str>, cx: &mut Context<Self>) {
        self.notice_at(text, Level::Error, cx);
    }

    /// The line at the foot says `text` at `level`, and the list of notices keeps it (a refusal and an error are problems there).
    pub(super) fn notice_at(&mut self, text: impl AsRef<str>, level: Level, cx: &mut Context<Self>) {
        self.notice_of_the_foot(text.as_ref(), level.bad(), cx);
        if let Some(timer) = self.notices.say_at(text.as_ref(), level) {
            self.notice_timer(timer, cx);
        }
        cx.notify();
    }

    /// Words with a button, which stay until the person answers them: with the button, with Esc (the window's chain of Escape asks for it: `notice_escaped`), or by clicking them.
    pub(super) fn notice_asking(&mut self, text: impl AsRef<str>, action: Action, _window: &mut Window, cx: &mut Context<Self>) {
        self.notices.ask(text.as_ref(), action);
        cx.notify();
    }

    /// Words with a button that go by themselves and are held while the pointer is on them (`Notices::offer`): what the window did that
    /// the person may take back. There is no Esc for it, so it needs no window.
    pub(super) fn notice_offering(&mut self, text: impl AsRef<str>, action: Action, cx: &mut Context<Self>) {
        self.notice_of_the_foot(text.as_ref(), false, cx);
        if let Some(timer) = self.notices.offer(text.as_ref(), action) {
            self.notice_timer(timer, cx);
        }
        cx.notify();
    }

    /// `notice_offering` for words that are read: they stay for `READ`.
    pub(super) fn notice_offering_to_read(&mut self, text: impl AsRef<str>, action: Action, cx: &mut Context<Self>) {
        self.notice_of_the_foot(text.as_ref(), false, cx);
        if let Some(timer) = self.notices.offer_to_read(text.as_ref(), action) {
            self.notice_timer(timer, cx);
        }
        cx.notify();
    }

    fn notice_timer(&mut self, timer: Timer, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(timer.wait).await;
            let _ = this.update(cx, |this, cx| {
                if this.notices.expire(timer.serial) {
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// Esc came: the line that waits is put away, wherever the keyboard is (a pane takes every key, and so the window's own key handlers would never see it), and it is not typed
    /// into what has the keyboard. The window's listener of Escape asks for it (`Workspace::build`), after the cards of the panes, so that one press puts away one of them. What is
    /// open over the window has the first Esc (the palette, a form, a menu: each is put away by its own), and so has what has the keyboard of the cards (`escape_has_a_layer`);
    /// a line that does not wait is not Esc's. True when the line went, which is when the key is used up.
    pub(super) fn notice_escaped(&mut self, window: &Window, cx: &mut Context<Self>) -> bool {
        if !self.notices.waits() || self.escape_has_a_layer(window, cx) {
            return false;
        }
        self.notices.dismiss();
        cx.notify();
        true
    }

    /// Whether something that has its own Esc is open, and so has the first one before the line that waits and the tabs that are chosen: what is over the window
    /// (`over_the_window`), a sheet over it (`a_sheet_is_over_the_line`), the menu of a session's row, and the card that shows a change or a file
    /// while the keyboard is in it (with the keyboard in a pane the card has no Esc to give, and the pane's is the line's).
    pub(super) fn escape_has_a_layer(&self, window: &Window, cx: &gpui_kit::App) -> bool {
        self.over_the_window()
            || self.a_sheet_is_over_the_line()
            || self.files.card.has_menu()
            || ((self.card_peeking() || self.previewing()) && self.peek_focus.contains_focused(window, cx))
    }

    /// Whether a sheet that puts itself away on Esc stands over the line that waits: the picture of a Thread and the gallery of its pictures, the list of agents that Control-Tab
    /// holds open, the two lists that the marks of the bar open (what can be updated, and the notices that were told), and a sheet of the shell (the first-run screen, the import,
    /// the Looks editor, a question about a remote machine), which the shell tells the window of (`update_covered`). The order of the layers puts the line under each of them
    /// (`layers.rs`), so the sheet has the first Esc and the line the second.
    fn a_sheet_is_over_the_line(&self) -> bool {
        self.viewer.is_some()
            || self.picture_gallery.is_some()
            || self.recent.is_some()
            || self.update.list
            || self.notices_list.open
            || self.update_covered()
    }

    /// Whether something that Esc puts away is open over the panes.
    pub(super) fn over_the_window(&self) -> bool {
        self.palette.is_some()
            || self.task.is_some()
            || self.pick.is_some()
            || self.mark_menu.is_some()
            || self.files_menu.is_some()
            || self.pane_menu.is_some()
            || self.sidebar.menu.is_some()
            || self.overview.is_some()
            || self.schedules_open.is_some()
            || self.renaming.is_some()
            || self.reply.is_some()
    }

    /// The button was pressed: what it does is done, and the line is over (what it says next, if it says anything, is the line of what
    /// was done).
    fn notice_press(&mut self, nth: usize, cx: &mut Context<Self>) {
        match self.notices.press() {
            Some(Action::RemoveWorktree(path)) => self.remove_kept_worktree(path, cx),
            Some(Action::UndoArchive { key, before }) => self.undo_session_archive(&key, before, cx),
            Some(Action::UndoArchiveMany { entries }) => self.undo_sessions_archive(entries, cx),
            Some(Action::UndoBranches { machine, root, batch }) => self.undo_branch_cleanup(machine, root, batch, cx),
            Some(Action::UndoKeys { before }) => self.undo_key_remap(before, cx),
            Some(Action::ShortcutsChanged) => self.shortcut_change_press(nth, cx),
            Some(Action::UndoShortcutChange) => self.undo_shortcut_change(cx),
            Some(Action::UndoSnooze(pressed)) => self.undo_session_snooze(&pressed, cx),
            // The clone ends by itself in a moment and its words come then (`open_repo.rs`).
            Some(Action::CancelClone(cancel)) => cancel.stop(),
            None => {}
        }
        cx.notify();
    }

    /// The pointer came onto the line `id` or left it: a line that is held stays while the pointer is on it, and the frame is drawn as it
    /// is when it is kept.
    fn notice_pointed(&mut self, id: u64, on: bool, cx: &mut Context<Self>) {
        if let Some(timer) = self.notices.pointed(id, on) {
            self.notice_timer(timer, cx);
        }
        cx.notify();
    }

    /// The words that open the message of the line `id` or close it again were pressed.
    fn notice_opened(&mut self, id: u64, open: bool, cx: &mut Context<Self>) {
        if let Some(timer) = self.notices.opened(id, open) {
            self.notice_timer(timer, cx);
        }
        cx.notify();
    }

    /// The same for the error that stays beside the line.
    fn notice_kept_opened(&mut self, open: bool, cx: &mut Context<Self>) {
        self.notices.kept_opened(open);
        cx.notify();
    }

    /// A click on the words puts the line away.
    fn notice_away(&mut self, cx: &mut Context<Self>) {
        if self.notices.dismiss() {
            cx.notify();
        }
    }

    /// A click on the words of the error that stays beside the line puts it away.
    fn notice_kept_away(&mut self, cx: &mut Context<Self>) {
        if self.notices.dismiss_kept() {
            cx.notify();
        }
    }

    /// The notes of the panes in front as cards, and how far over the foot of the panes the Thread's field reaches where a note is about it (what git refused, why a choice of agent did not go
    /// on): the column is raised that far while that note is up, so that it stands over the field and not over the lower edge of its buttons. A pane's note stands in the column with the rest
    /// of what the window says and never over it, and not in the pane's own corner, where a window of one pane showed two places for what it said.
    fn pane_note_cards(&mut self, width: f32, cx: &mut Context<Self>) -> (Vec<gpui_kit::AnyElement>, f32) {
        let (mut cards, mut over_field) = (Vec::new(), 0.0_f32);
        // The column's memory is told which notes stand, so that one that was put away or taken the place of goes where it stood.
        let (ids, now) = (self.panes_with_notes(), widgets::now());
        let standing = ids.iter().filter_map(|id| self.panes.get(id)?.note.as_ref()).map(|note| (note.id, note.clone(), (!note.error).then_some(note.lasts), note.hold.keeps())).collect();
        self.going_cards.notes.frame(now, standing, widgets::moves());
        for id in ids {
            let pane = &self.panes[&id];
            let Some(note) = pane.note.as_ref() else { continue };
            let open = note.hold.read;
            if note.above_field {
                let room = pane.chat.as_ref().filter(|_| pane.shows_chat()).and_then(|chat| chat.read(cx).field_room());
                over_field = over_field.max(room.map_or(0.0, |room| BODY_FOOT + room + NOTE_GAP));
            }
            cards.push(pane_note(
                note,
                self.theme,
                cx,
                width,
                cx.listener(move |this, on: &bool, _, cx| this.note_pointed(id, *on, cx)),
                cx.listener(move |this, _: &ClickEvent, _, cx| {
                    cx.stop_propagation();
                    this.note_away(id, cx);
                }),
                cx.listener(move |this, _: &ClickEvent, _, cx| this.note_opened(id, !open, cx)),
                cx.listener(move |this, _: &ClickEvent, _, cx| this.note_away(id, cx)),
                None,
            ));
        }
        let going = self
            .going_cards
            .notes
            .going(now)
            .map(|gone| {
                let picture = pane_note(
                    &gone.what,
                    self.theme,
                    cx,
                    width,
                    |_: &bool, _: &mut Window, _: &mut gpui_kit::App| {},
                    |_: &ClickEvent, _: &mut Window, _: &mut gpui_kit::App| {},
                    |_: &ClickEvent, _: &mut Window, _: &mut gpui_kit::App| {},
                    |_: &ClickEvent, _: &mut Window, _: &mut gpui_kit::App| {},
                    Some(gone.from),
                );
                (gone.at, picture)
            })
            .collect();
        (super::notice_going::laid(cards, going), over_field)
    }

    /// What the window says, over the panes in the place that the person chose, or nothing: the line that is up, the error that stays beside it, the messages of plugins and the note of a tab that a
    /// program opened, in ONE column (`notice_card::stack`), nearest the edge first, one card over the next and none over another. `area` is where the panes are.
    pub(super) fn render_notice(&mut self, area: Rect, cx: &mut Context<Self>) -> Option<gpui_kit::AnyElement> {
        let mut cards = Vec::new();
        let place = self.config.notifications.position;
        // The lines that were taken away a moment ago go where they stood (`Going`): over the card that took their place, or in its place where none has. A card whose going is over is let go before the frame is laid out,
        // so that it is never left as a clear box that takes the pointer.
        let now = widgets::now();
        self.notices.forget_gone(now);
        let going: Vec<Going> = self.notices.going(now).cloned().collect();
        let (going_shown, going_kept) = (going_lines(&going, false, cx, area.w, self.theme), going_lines(&going, true, cx, area.w, self.theme));
        match self.notices.shown() {
            Some(notice) => {
                // A button that the line has not got is not where it was last drawn: a script that clicks its name must not find a stale box.
                let own: Vec<&str> = notice.action.iter().flat_map(|action| std::iter::once(action.probe()).chain(action.also().into_iter().map(|one| one.probe))).collect();
                Action::PROBES.iter().filter(|name| !own.contains(*name)).for_each(|name| probe::forget_exact(name));
                if !(notice.ebbs() && widgets::moves()) {
                    probe::forget_exact("window-notice-ebb");
                }
                let (id, open) = (notice.id, notice.hold.read);
                let live = line(
                    notice,
                    false,
                    None,
                    cx,
                    area.w,
                    self.theme,
                    {
                        let weak = cx.weak_entity();
                        move |nth: usize, _: &ClickEvent, _: &mut Window, cx: &mut gpui_kit::App| {
                            let _ = weak.update(cx, |this, cx| this.notice_press(nth, cx));
                        }
                    },
                    cx.listener(|this, _: &ClickEvent, _, cx| this.notice_away(cx)),
                    cx.listener(move |this, on: &bool, _, cx| this.notice_pointed(id, *on, cx)),
                    cx.listener(move |this, _: &ClickEvent, _, cx| this.notice_opened(id, !open, cx)),
                    cx.listener(|this, _: &ClickEvent, _, cx| this.notice_away(cx)),
                );
                cards.push(over(live, going_shown, place));
            }
            None => {
                probe::forget_exact("window-notice");
                probe::forget_exact("window-notice-ebb");
                Action::PROBES.iter().for_each(|name| probe::forget_exact(name));
                cards.extend(in_place(going_shown, place));
            }
        }
        match self.notices.kept() {
            Some(notice) => {
                let open = notice.hold.read;
                let live = line(
                    notice,
                    true,
                    None,
                    cx,
                    area.w,
                    self.theme,
                    |_: usize, _: &ClickEvent, _: &mut Window, _: &mut gpui_kit::App| {},
                    cx.listener(|this, _: &ClickEvent, _, cx| this.notice_kept_away(cx)),
                    |_: &bool, _: &mut Window, _: &mut gpui_kit::App| {},
                    cx.listener(move |this, _: &ClickEvent, _, cx| this.notice_kept_opened(!open, cx)),
                    cx.listener(|this, _: &ClickEvent, _, cx| this.notice_kept_away(cx)),
                );
                cards.push(over(live, going_kept, place));
            }
            None => {
                for name in ["window-notice-kept", "window-notice-kept-disclosure", "window-notice-kept-away", "window-notice-kept-full"] {
                    probe::forget_exact(name);
                }
                cards.extend(in_place(going_kept, place));
            }
        }
        let (notes, over_field) = self.pane_note_cards(width_of(area.w), cx);
        cards.extend(notes);
        // The messages that stand now, newest first as they are laid, are told to the column's memory before they are drawn (`toast_cards` draws the ones that went).
        let standing = self.plugin_state.toasts.shown().iter().rev().map(|toast| (toast.id, toast.clone(), None, toast.hold.keeps())).collect();
        self.going_cards.toasts.frame(now, standing, widgets::moves());
        cards.extend(self.toast_cards(width_of(area.w), cx));
        cards.extend(self.pill_card(width_of(area.w), cx));
        if cards.is_empty() {
            return None;
        }
        // The cards stand over the foot of the panes by what the line always stood: where the cards leave the gutter of 8 at the window's foot (a Mac, in either style, since design34) it is raised
        // by the 4 points they no longer leave of the rim of 12.
        // The strip of the tabs at the window's foot (`strip_at = "bottom"`) is a row under the panes: the cards stand over it, over the foot of the panes, not over the strip.
        let margin = self.surface.get().margins.bottom;
        let rise = INSET - margin + self.strip_foot();
        // A note about a Thread's field lifts the column over the field where the column stands at the foot: the card's own foot is where the note's was, `over_field` over the foot of the panes.
        let rise = if over_field > 0.0 && !place.at_top() { rise + over_field - notice_card::FOOT + margin } else { rise };
        // Where in the panes they stand is the person's (`notifications.position`, b3506): the foot of the middle until the file says another place.
        Some(stack(Stand { area, rise, place, reach: self.first_row_head_reach() }, cards))
    }

    /// What a script reads of the line: what it says, its button, and whether it says that something went wrong.
    pub(super) fn notice_report(&self) -> String {
        // A fact that a script looks for is a word between brackets after the line: a name that is not read, so that it is not counted as English that the window says.
        let fact = |on: bool, name: &str, (open, close): (&str, &str)| if on { format!("{open}{name}{close}") } else { String::new() };
        let one = |notice: &Notice, kept: bool| {
            format!(
                "window notice{}: \"{}\"{}{}{}{}\n",
                fact(kept, "kept", (" (", ")")),
                notice.text,
                notice.action.as_ref().map(|action| format!(", button \"{}\"", action.label())).unwrap_or_default(),
                if notice.bad() { " [trouble]" } else { "" },
                fact(notice.stays(), "stays", (" [", "]")),
                if notice.hold.keeps() { " [kept]" } else { "" },
            )
        };
        self.notices.shown().map(|notice| one(notice, false)).into_iter().chain(self.notices.kept().map(|notice| one(notice, true))).collect()
    }
}

/// The hairline along the foot of a line that has a button and goes by itself: one point of the dim ink, in the room that the foot has between the two ends,
/// as long as what is left of the line's time (`Ebb::left`) and shorter as it goes (`window-notice-ebb`). It is drawn under the button's well and not
/// over it, and clear of the ring, in the 6 points that the frame leaves under its words. It stands, and asks for no frame, while the pointer is on the
/// line; otherwise its frames are asked for as long as the stretch it is in lasts. Nothing where motion is not wanted: a hairline that did not move would
/// say nothing, and a scripted run draws none.
fn ebb_line(notice: &Notice, theme: &Theme) -> Option<gpui_kit::AnyElement> {
    if !notice.ebbs() || !widgets::moves() {
        return None;
    }
    let ebb = notice.ebb;
    let stands = ebb.stands();
    let bar = probe::named(div().h_full().bg(theme.text_dim), || "window-notice-ebb".to_string()).w(gpui_kit::relative(ebb.left(widgets::now())));
    let key = (ElementId::from(("window-notice-ebb", notice.id)), ebb.stretch.to_string());
    let bar = widgets::eased(!stands, bar, key, ebb.span(), move |bar, _| bar.w(gpui_kit::relative(ebb.left(widgets::now()))));
    Some(div().absolute().left(px(design::MD)).right(px(design::MD)).bottom(px(1.0)).h(px(1.0)).child(bar).into_any_element())
}

/// The lines of `going` that stood in the place of the line that is up (`kept` is false) or of the error that stays beside it, each drawn as a card that goes (`line` with where it was going from): pictures that
/// take no press, whose handlers do nothing.
fn going_lines(going: &[Going], kept: bool, cx: &gpui_kit::App, area_width: f32, theme: Theme) -> Vec<gpui_kit::AnyElement> {
    going
        .iter()
        .filter(|going| going.kept == kept)
        .map(|going| {
            line(
                &going.notice,
                kept,
                Some(going.from),
                cx,
                area_width,
                theme,
                |_: usize, _: &ClickEvent, _: &mut Window, _: &mut gpui_kit::App| {},
                |_: &ClickEvent, _: &mut Window, _: &mut gpui_kit::App| {},
                |_: &bool, _: &mut Window, _: &mut gpui_kit::App| {},
                |_: &ClickEvent, _: &mut Window, _: &mut gpui_kit::App| {},
                |_: &ClickEvent, _: &mut Window, _: &mut gpui_kit::App| {},
            )
        })
        .collect()
}

/// The line as it is drawn: the card (`notice_card::card`) with the mark of how it stands, the words, and the button when there is one. A line that goes by itself is told when the pointer is on it
/// (`pointed`) and is drawn as it is for as long as it is kept: clear, and not fading under the hand. Its message has the words that open it (`toggle`) where it is longer than its line, and an
/// error that stays has a cross (`close`). `kept` is the error that stays beside the line that is up: it has its own names. `going` is where a line that was taken away is going from (`Going::from`):
/// it is then drawn as the picture of the card that it was, with names and keys of its own (the one that took its place has the live ones) and no probes, and it fades out where the live card fades in.
#[allow(clippy::too_many_arguments)]
fn line(
    notice: &Notice,
    kept: bool,
    going: Option<(f32, f32)>,
    cx: &gpui_kit::App,
    area_width: f32,
    theme: Theme,
    press: impl Fn(usize, &ClickEvent, &mut Window, &mut gpui_kit::App) + 'static,
    away: impl Fn(&ClickEvent, &mut Window, &mut gpui_kit::App) + 'static,
    pointed: impl Fn(&bool, &mut Window, &mut gpui_kit::App) + 'static,
    toggle: impl Fn(&ClickEvent, &mut Window, &mut gpui_kit::App) + 'static,
    close: impl Fn(&ClickEvent, &mut Window, &mut gpui_kit::App) + 'static,
) -> gpui_kit::AnyElement {
    let width = width_of(area_width);
    let whole = notice.raw.as_deref().unwrap_or(notice.text.as_str());
    // The room that the words have on their line is what is left of the card when its cross and its button have theirs: a sentence that fits is not offered to be opened, which would open nothing.
    let long = is_long(cx, whole, width, if notice.stays() { CROSS } else { 0.0 } + notice.action.as_ref().map_or(0.0, Action::room));
    type Press = std::rc::Rc<dyn Fn(usize, &ClickEvent, &mut Window, &mut gpui_kit::App)>;
    // A click on the button is not also a click on the words, which put the line away. The button stands in a well of its own, so that it
    // is not read as the last words of the sentence.
    let press: Press = std::rc::Rc::new(press);
    let button = notice.action.as_ref().map(|action| {
        // One control at the end of the line, the `nth` of them (0 is the button of the line itself). The picture of a line that went is no control: a script that asks for a name finds the live
        // line's, never this one, and a press on it is the live line's press, so it has no handler of its own (one that stops the press would keep it from the button of the line that took its
        // place, which stands under this one for the time of its going).
        let chip = |nth: usize, name: &'static str, label: &'static str, bright: bool| -> gpui_kit::AnyElement {
            let chip = controls::chip(name, label, theme).on(Tone::Sunken).bright(bright);
            if going.is_some() {
                return chip.into_any_element();
            }
            let press = press.clone();
            let chip = chip.on_click(move |event, window, cx| {
                cx.stop_propagation();
                press(nth, event, window, cx);
            });
            probe::named(chip, || name.to_string()).into_any_element()
        };
        let also = action.also();
        let name = if going.is_some() { "window-notice-going-action" } else { action.probe() };
        let buttons_also: Vec<(usize, &Also)> = also.iter().enumerate().filter(|(_, one)| !one.link).map(|(at, one)| (at + 1, one)).collect();
        // A line with one button has it bright, as it always had; with two they are a pair in one well and the last is the bright one.
        let mut buttons = vec![chip(0, name, action.label(), buttons_also.is_empty())];
        buttons.extend(buttons_also.iter().map(|(nth, one)| chip(*nth, one.probe, one.label, true)));
        let well = div().flex_none().shaped(Form::Chip).tone(&theme, Tone::Sunken).when(buttons.len() > 1, |well| well.flex().items_center()).children(buttons);
        let links: Vec<gpui_kit::AnyElement> = also
            .iter()
            .enumerate()
            .filter(|(_, one)| one.link)
            .map(|(at, one)| {
                let (nth, name) = (at + 1, one.probe);
                let link = quiet_link(&theme, ("notice-also", nth), one.label);
                if going.is_some() {
                    return link.into_any_element();
                }
                let press = press.clone();
                let link = link.on_click(move |event, window, cx| {
                    cx.stop_propagation();
                    press(nth, event, window, cx);
                });
                probe::named(link, || name.to_string()).into_any_element()
            })
            .collect();
        if links.is_empty() {
            well.into_any_element()
        } else {
            div().flex_none().flex().items_center().gap(px(design::MD)).children(links).child(well).into_any_element()
        }
    });
    let (name, arrival) = match (going.is_some(), kept) {
        (true, true) => ("window-notice-kept-going", "window-notice-kept-going-in"),
        (true, false) => ("window-notice-going", "window-notice-going-in"),
        (false, true) => ("window-notice-kept", "window-notice-kept-in"),
        (false, false) => ("window-notice", "window-notice-in"),
    };
    let face = Face {
        level: notice.level,
        who: None,
        title: SharedString::from(shut_words(whole)),
        more: None,
        full: long.then(|| SharedString::from(whole.to_string())),
        open: notice.hold.read,
        button,
        toggle: long.then(|| Box::new(toggle) as Handler),
        away: notice.stays().then(|| Box::new(close) as Handler),
        picture: going.is_some(),
    };
    let body = card(&theme, name, name, notice.id, width, face)
        .on_click(away)
        .when(notice.holds(), |body| body.on_hover(pointed))
        .children(if going.is_none() { ebb_line(notice, &theme) } else { None });
    match going {
        // It goes from how it stood when it was taken away, and is no control of the window: no probe, no hairline.
        Some(from) => go(body, (arrival, notice.id), from),
        None => come(widgets::moves(), probe::named(body, || name.to_string()), (arrival, notice.id), notice.lasts, notice.hold.keeps()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn remove(path: &str) -> Action {
        Action::RemoveWorktree(PathBuf::from(path))
    }

    fn words_of(notices: &Notices) -> String {
        notices.shown().map(|notice| notice.text.clone()).unwrap_or_default()
    }

    #[test]
    fn a_line_shows_its_words_until_its_time_is_up_and_then_it_is_gone() {
        let mut notices = Notices::default();
        assert!(notices.shown().is_none());
        let timer = notices.say("Archived", false).expect("a timer for the line");
        assert_eq!(words_of(&notices), "Archived");
        assert_eq!(timer.wait, SETTLED);
        assert!(notices.shown().is_some_and(|notice| !notice.bad() && notice.action.is_none() && notice.lasts == Some(SETTLED)));
        assert!(notices.expire(timer.serial));
        assert!(notices.shown().is_none());
        assert!(!notices.expire(timer.serial), "there is nothing left for the timer to take");
    }

    #[test]
    fn a_line_of_two_sentences_stays_long_enough_to_be_read_and_the_next_line_takes_its_place() {
        let mut notices = Notices::default();
        let said = notices
            .tell_to_read("Cursio is set up for Claude Code and Codex. You can undo it in Settings, Agents.")
            .expect("a timer");
        assert_eq!(said.wait, READ);
        assert!(READ > SETTLED, "more than the time of a word");
        assert!(notices.shown().is_some_and(|notice| !notice.bad() && notice.action.is_none() && notice.lasts == Some(READ)));
        // Blanks say nothing, and what is up stays.
        assert!(notices.tell_to_read("   ").is_none());
        assert_eq!(words_of(&notices), "Cursio is set up for Claude Code and Codex. You can undo it in Settings, Agents.");
        let next = notices.say("Archived", false).expect("a timer");
        assert_eq!(words_of(&notices), "Archived");
        assert!(!notices.expire(said.serial), "the timer of the old line takes nothing of the new one");
        assert!(notices.expire(next.serial));
    }

    #[test]
    fn a_line_that_says_something_went_wrong_stays_longer() {
        let mut notices = Notices::default();
        let plain = notices.say("Worktree removed", false).expect("a timer");
        let bad = notices.say("Worktree kept: notes.txt is not committed", true).expect("a timer");
        assert_eq!((plain.wait, bad.wait), (SETTLED, TROUBLED));
        assert!(bad.wait > plain.wait);
        assert!(notices.shown().is_some_and(|notice| notice.bad() && notice.lasts == Some(TROUBLED)));
    }

    #[test]
    fn a_new_line_takes_the_place_of_the_one_that_was_up_and_the_timer_of_the_old_one_takes_nothing() {
        let mut notices = Notices::default();
        let first = notices.say("one", false).expect("a timer");
        let first_id = notices.shown().map(|notice| notice.id);
        let second = notices.say("two", true).expect("a timer");
        assert_eq!(words_of(&notices), "two");
        assert_ne!(notices.shown().map(|notice| notice.id), first_id, "it is another line: it comes in again");
        assert!(!notices.expire(first.serial), "the first line's timer finds another line");
        assert_eq!(words_of(&notices), "two");
        assert!(notices.expire(second.serial));
        // Words that are only blanks are no line, and the one that is up stays.
        notices.say("three", false);
        assert!(notices.say(" \n\t ", false).is_none());
        assert_eq!(words_of(&notices), "three");
    }

    #[test]
    fn the_words_are_one_line() {
        let mut notices = Notices::default();
        notices.say("Stopped.\n  The setup said   \"no\"\t", false);
        assert_eq!(words_of(&notices), "Stopped. The setup said \"no\"");
    }

    #[test]
    fn the_time_of_a_line_is_by_how_it_stands_and_an_error_has_none() {
        assert_eq!(lasts_of(Level::Info), Some(SETTLED));
        assert_eq!(lasts_of(Level::Ok), Some(SETTLED));
        assert_eq!(lasts_of(Level::Warn), Some(TROUBLED));
        assert_eq!(lasts_of(Level::Error), None, "what failed is read, and a time that ends it is a time in which it may not be");
    }

    #[test]
    fn a_refusal_in_a_pane_is_read_as_long_as_a_refusal_at_the_foot() {
        assert_eq!(Some(note_lasts(true)), lasts_of(Level::Warn), "what could not be done stays as long wherever it is said");
        assert!(note_lasts(false) <= lasts_of(Level::Info).expect("plain words go by themselves"), "a word that something was done is no longer than plain words");
        assert!(note_lasts(true) > note_lasts(false), "a refusal outlasts a tick");
    }

    fn note_of(text: &str, error: bool) -> PaneNote {
        PaneNote { id: 1, text: text.to_string(), bad: false, lasts: NOTED, above_field: false, error, plain: false, hold: Default::default() }
    }

    #[test]
    fn the_line_at_the_foot_takes_the_words_that_a_pane_said_too_and_never_an_error() {
        // (what the panes' notes say, what the line at the foot says, the panes that give their note up)
        type Case<'a> = (&'a [(PaneId, &'a str, bool)], &'a str, &'a [PaneId]);
        let table: [Case<'_>; 6] = [
            (&[(1, "Link copied", false)], "Link copied", &[1]),
            (&[(1, "Link copied", false), (2, "Link copied", false)], "Link copied", &[1, 2]),
            (&[(1, "Copied", false)], "Link copied", &[]),
            (&[(1, "Link copied", true)], "Link copied", &[]),
            (&[(1, "link copied", false)], "Link copied", &[]),
            (&[], "Link copied", &[]),
        ];
        for (panes, line, gone) in table {
            let notes: Vec<(PaneId, PaneNote)> = panes.iter().map(|(id, text, error)| (*id, note_of(text, *error))).collect();
            let mut said = notes_saying(notes.iter().map(|(id, note)| (*id, note)), line);
            said.sort();
            assert_eq!(said, gone, "notes {panes:?} against the line {line:?}");
        }
    }

    #[test]
    fn an_error_has_no_timer_and_stays_until_it_is_put_away() {
        let mut notices = Notices::default();
        assert!(notices.say_at("Push failed: the remote said no", Level::Error).is_none(), "no time, so no timer");
        assert!(notices.shown().is_some_and(|notice| notice.stays() && notice.bad() && notice.lasts.is_none() && !notice.holds()));
        assert!(!notices.waits(), "an error asks for nothing, and no Esc is taken for it: Esc is the agent's, in a pane");
        assert!(!notices.expire(notices.shown().map_or(0, |notice| notice.id)), "no timer takes it");
        assert!(notices.shown().is_some());
        assert!(notices.dismiss(), "a click on it puts it away");
        assert!(notices.shown().is_none());
    }

    #[test]
    fn words_that_come_after_an_error_stand_beside_it_and_it_stays_when_they_go() {
        let mut notices = Notices::default();
        notices.say_at("The remote refused the key", Level::Error);
        let later = notices.say("Copied", false).expect("a timer");
        assert_eq!(words_of(&notices), "Copied");
        assert_eq!(notices.kept().map(|notice| notice.text.as_str()), Some("The remote refused the key"), "beside the words that came after it");
        assert!(notices.expire(later.serial));
        assert!(notices.shown().is_none());
        assert!(notices.kept().is_some_and(Notice::stays), "it stays when they go");
        assert!(!notices.dismiss(), "the words are gone, and the click that puts away the kept error is its own");
        assert!(notices.dismiss_kept());
        assert!(notices.kept().is_none());
    }

    #[test]
    fn the_same_error_said_again_is_the_one_that_is_up_and_a_newer_error_keeps_the_older_beside_it() {
        let mut notices = Notices::default();
        notices.say_at("Push failed: no route to host", Level::Error);
        let id = id_of(&notices);
        assert!(notices.say_at("Push failed:   no route to host", Level::Error).is_none());
        assert_eq!(id_of(&notices), id, "it is not drawn twice and does not come in again");
        notices.say_at("Pull failed: the branch is gone", Level::Error);
        assert_eq!(words_of(&notices), "Pull failed: the branch is gone");
        assert_eq!(notices.kept().map(|notice| notice.text.as_str()), Some("Push failed: no route to host"));
        assert!(notices.say_at("Push failed: no route to host", Level::Error).is_none(), "an error that is kept is not said again beside itself");
        assert_eq!(words_of(&notices), "Pull failed: the branch is gone");
    }

    #[test]
    fn a_message_of_several_lines_has_its_words_on_one_line_and_keeps_its_lines_to_be_read_when_it_is_opened() {
        let mut notices = Notices::default();
        notices.say_at("Push failed:\n  the remote said no\n\nhook declined\n", Level::Error);
        assert_eq!(words_of(&notices), "Push failed: the remote said no hook declined", "its words, which the list and the check for the same error read, are one line");
        assert_eq!(
            notices.shown().and_then(|notice| notice.raw.as_deref()),
            Some("Push failed:\n  the remote said no\n\nhook declined"),
            "and what was said, with its lines, is kept for the message that opens"
        );
        notices.say_at("One line only", Level::Error);
        assert_eq!(notices.shown().and_then(|notice| notice.raw.clone()), None, "a message of one line has no more to open");
    }

    #[test]
    fn a_line_stays_while_its_message_is_open_and_goes_when_it_is_closed_after_its_time_is_up() {
        let mut notices = Notices::default();
        let timer = notices.say("Worktree kept: notes.txt is not committed", true).expect("a timer");
        let id = id_of(&notices);
        assert!(notices.opened(id, true).is_none(), "opening starts no timer");
        assert!(!notices.expire(timer.serial), "its time is up while it is open, and it stays");
        assert!(notices.shown().is_some_and(|notice| notice.hold.read && notice.hold.due && notice.hold.pinned()));
        let after = notices.opened(id, false).expect("closed with its time past: it gets the time that closing gives");
        assert_eq!(after.wait, AFTER_POINTER);
        assert!(!notices.expire(timer.serial), "the first timer is of a time that has passed");
        assert!(notices.expire(after.serial));
        // Closed before its time is up, the time is as it was.
        let timer = notices.say("Worktree kept again", true).expect("a timer");
        let id = id_of(&notices);
        notices.opened(id, true);
        assert!(notices.opened(id, false).is_none());
        assert!(notices.expire(timer.serial));
    }

    #[test]
    fn the_pointer_and_an_open_message_each_hold_a_line_and_the_last_to_let_go_ends_it() {
        let mut notices = Notices::default();
        let timer = notices.say("Worktree kept: notes.txt is not committed", true).expect("a timer");
        let id = id_of(&notices);
        notices.opened(id, true);
        notices.pointed(id, true);
        assert!(!notices.expire(timer.serial));
        assert!(notices.pointed(id, false).is_none(), "the message is still open: the pointer's going starts no time");
        let after = notices.opened(id, false).expect("now nothing holds it");
        assert!(notices.expire(after.serial));
    }

    #[test]
    fn the_message_of_the_error_that_stays_opens_and_closes_without_a_timer_and_leaves_the_line_beside_it_alone() {
        let mut notices = Notices::default();
        notices.say_at("Push failed:\nthe remote said no", Level::Error);
        notices.say("Copied", false);
        notices.kept_opened(true);
        assert!(notices.kept().is_some_and(|notice| notice.hold.read));
        notices.kept_opened(false);
        assert!(notices.kept().is_some_and(|notice| !notice.hold.read));
        assert!(notices.shown().is_some_and(|notice| !notice.hold.read), "the line beside it is not touched");
    }

    #[test]
    fn a_line_that_goes_by_itself_is_held_while_the_pointer_is_on_it_and_an_error_is_not_held_because_it_does_not_go() {
        let mut notices = Notices::default();
        let timer = notices.say("Worktree kept: notes.txt is not committed", true).expect("a timer");
        let id = id_of(&notices);
        assert!(notices.pointed(id, true).is_none());
        assert!(!notices.expire(timer.serial), "the line stays while the pointer is on it");
        let after = notices.pointed(id, false).expect("a timer for the time that leaving gives it");
        assert_eq!(after.wait, AFTER_POINTER);
        assert!(notices.expire(after.serial));
        notices.say_at("Push failed", Level::Error);
        let id = id_of(&notices);
        assert!(notices.pointed(id, true).is_none());
        assert!(notices.shown().is_some_and(|notice| notice.hold == Hold::default()), "an error is not held: it is not going anywhere");
    }

    #[test]
    fn a_line_with_a_button_waits_for_the_person_and_keeps_its_button_while_it_shows() {
        let mut notices = Notices::default();
        let earlier = notices.say("Archived", false).expect("a timer");
        notices.ask("Task canceled. Its worktree is still there", remove("/p/w"));
        assert!(notices.waits());
        assert_eq!(notices.shown().and_then(|notice| notice.action.clone()), Some(remove("/p/w")));
        assert_eq!(notices.shown().and_then(|notice| notice.lasts), None, "it has no time: it waits");
        assert!(!notices.expire(earlier.serial), "the timer of the line before does not take it");
        assert!(!notices.expire(notices.shown().map_or(0, |notice| notice.id)), "nor does its own id: a timer is never started for it");
        assert!(notices.waits());
        // What the shell tells of the same thing, in the same words, is the line itself: the button stays and no timer starts.
        assert!(notices.tell("Task canceled. Its worktree is still there").is_none());
        assert_eq!(notices.shown().and_then(|notice| notice.action.clone()), Some(remove("/p/w")));
        assert!(notices.tell("Task canceled.  Its worktree\nis still there").is_none(), "the same words are the same, whatever the blanks");
    }

    #[test]
    fn other_words_take_the_place_of_a_line_that_waits_and_its_button_goes_with_it() {
        let mut notices = Notices::default();
        notices.ask("Task canceled. Its worktree is still there", remove("/p/w"));
        let timer = notices.tell("alpha was archived.").expect("a timer");
        assert_eq!(words_of(&notices), "alpha was archived.");
        assert!(!notices.waits());
        assert!(notices.press().is_none(), "the button is gone");
        assert!(notices.expire(timer.serial));
    }

    #[test]
    fn pressing_the_button_gives_its_action_once_and_ends_the_line() {
        let mut notices = Notices::default();
        notices.ask("Task canceled. Its worktree is still there", remove("/p/w"));
        assert_eq!(notices.press(), Some(remove("/p/w")));
        assert!(notices.shown().is_none());
        assert_eq!(notices.press(), None, "a second press finds nothing");
        // A line that has no button is not ended by a press that was meant for another line.
        notices.say("Worktree removed", false);
        assert_eq!(notices.press(), None);
        assert_eq!(words_of(&notices), "Worktree removed");
    }

    #[test]
    fn esc_or_a_click_puts_away_any_line_and_says_whether_there_was_one() {
        let mut notices = Notices::default();
        assert!(!notices.dismiss(), "no line, nothing put away");
        notices.ask("Task canceled. Its worktree is still there", remove("/p/w"));
        assert!(notices.dismiss());
        assert!(notices.shown().is_none() && !notices.waits());
        notices.say("Worktree removed", false);
        assert!(notices.dismiss());
        assert!(!notices.dismiss());
    }

    fn undo(key: &str) -> Action {
        Action::UndoArchive { key: key.to_string(), before: card::Archiving::default() }
    }

    fn id_of(notices: &Notices) -> u64 {
        notices.shown().map(|notice| notice.id).expect("a line is up")
    }

    #[test]
    fn a_line_that_is_offered_has_a_button_and_goes_by_itself_and_keeps_esc_for_the_panes() {
        let mut notices = Notices::default();
        let timer = notices.offer("Archived, not deleted: it is under Archived at the foot of the list.", undo("claude:a")).expect("a timer");
        // b3724 mends this pin to the new fact: the Undo line is five seconds (`UNDO_LINE`), where it was the two and a half of any words (`SETTLED`).
        assert_eq!(timer.wait, UNDO_LINE, "five seconds, the time of an Undo");
        assert_eq!(UNDO_LINE, Duration::from_secs(5), "and that is five seconds");
        assert!(UNDO_LINE > SETTLED, "longer than the time of any words");
        assert!(notices.shown().is_some_and(|notice| notice.action == Some(undo("claude:a")) && notice.lasts == Some(UNDO_LINE) && notice.holds()));
        assert!(!notices.waits(), "it does not wait for the person, so Esc is not taken from the pane that is waiting for it");
        // Its time up, it is gone, with its button.
        assert!(notices.expire(timer.serial));
        assert!(notices.shown().is_none() && notices.press().is_none());
        // Or the button is pressed in its time: the action is given once and the line is over, and the timer finds nothing.
        let timer = notices.offer("Archived", undo("claude:b")).expect("a timer");
        assert_eq!(notices.press(), Some(undo("claude:b")));
        assert_eq!(notices.press(), None);
        assert!(!notices.expire(timer.serial));
    }

    #[test]
    fn a_line_that_is_offered_stays_while_the_pointer_is_on_it_and_goes_two_seconds_after_it_leaves() {
        let mut notices = Notices::default();
        let first = notices.offer("Archived", undo("claude:a")).expect("a timer");
        let id = id_of(&notices);
        assert!(notices.pointed(id, true).is_none(), "coming on to it starts no timer");
        assert!(!notices.expire(first.serial), "its time is up under the pointer, and it stays");
        assert_eq!(words_of(&notices), "Archived");
        assert!(notices.shown().is_some_and(|notice| notice.hold == Hold { on: true, due: true, read: false }));
        let after = notices.pointed(id, false).expect("the pointer leaves a line whose time is past: it gets the time that leaving gives");
        assert_eq!(after.wait, AFTER_POINTER);
        assert_eq!(AFTER_POINTER, Duration::from_secs(2));
        assert!(!notices.expire(first.serial), "the first timer was of a time that has passed: it takes nothing");
        assert_eq!(words_of(&notices), "Archived");
        assert!(notices.expire(after.serial), "the time after the pointer left ends it");
        assert!(notices.shown().is_none());
    }

    #[test]
    fn a_pointer_that_leaves_before_the_time_is_up_leaves_the_time_as_it_was() {
        let mut notices = Notices::default();
        let timer = notices.offer("Archived", undo("claude:a")).expect("a timer");
        let id = id_of(&notices);
        assert!(notices.pointed(id, true).is_none());
        assert!(notices.pointed(id, false).is_none(), "its time is not up: leaving starts no other, and its own timer ends it");
        assert!(notices.shown().is_some_and(|notice| !notice.hold.keeps()), "it is as if nothing had touched it");
        assert!(notices.expire(timer.serial));
    }

    #[test]
    fn the_pointer_that_comes_back_in_the_time_after_it_left_keeps_the_line_and_only_the_last_leaving_ends_it() {
        let mut notices = Notices::default();
        let first = notices.offer("Archived", undo("claude:a")).expect("a timer");
        let id = id_of(&notices);
        notices.pointed(id, true);
        assert!(!notices.expire(first.serial));
        let left = notices.pointed(id, false).expect("a timer for the leaving");
        // It is back on the line before that time is up: the timer finds the pointer on it, and the line stays.
        assert!(notices.pointed(id, true).is_none());
        assert!(!notices.expire(left.serial), "under the pointer again: kept");
        let again = notices.pointed(id, false).expect("a timer for the second leaving");
        assert_ne!(again.serial, left.serial);
        assert!(!notices.expire(left.serial), "the first leaving's timer is of a time that is past");
        assert_eq!(words_of(&notices), "Archived");
        assert!(notices.expire(again.serial));
    }

    #[test]
    fn what_the_pointer_does_to_another_line_or_to_a_line_that_is_not_held_changes_nothing() {
        let mut notices = Notices::default();
        notices.offer("Archived", undo("claude:a")).expect("a timer");
        let old = id_of(&notices);
        let next = notices.offer("Archived again", undo("claude:b")).expect("a timer");
        assert!(notices.pointed(old, true).is_none());
        assert!(notices.shown().is_some_and(|notice| notice.hold == Hold::default()), "the line before is not the one that was pointed at");
        // b5261 mends this pin to the new fact: words are held too, a person who is reading them is not to have them taken from under the eye (they were not: only a line with a button was).
        // What is never held is a line that waits, which does not go.
        let words = notices.say("Copied", false).expect("a timer");
        let id = id_of(&notices);
        assert!(notices.pointed(id, true).is_none());
        assert!(notices.shown().is_some_and(|notice| notice.hold == Hold { on: true, due: false, read: false } && notice.holds()));
        assert!(!notices.expire(words.serial), "words stay while the pointer is on them");
        assert!(notices.shown().is_some_and(|notice| notice.hold == Hold { on: true, due: true, read: false }));
        assert!(notices.pointed(id, false).is_some(), "and go after the pointer has left, as a line with a button does");
        notices.ask("Task canceled. Its worktree is still there", remove("/p/w"));
        let id = id_of(&notices);
        assert!(notices.pointed(id, true).is_none());
        assert!(notices.shown().is_some_and(|notice| notice.hold == Hold::default() && !notice.holds()));
        assert!(!notices.expire(next.serial), "and the timer of the offered line before takes nothing of it");
        assert!(notices.waits());
    }

    #[test]
    fn a_line_that_is_kept_can_still_be_pressed_and_put_away() {
        let mut notices = Notices::default();
        notices.offer("Archived", undo("claude:a")).expect("a timer");
        let id = id_of(&notices);
        notices.pointed(id, true);
        assert_eq!(notices.press(), Some(undo("claude:a")), "the button of a line under the pointer is the one that is pressed");
        notices.offer("Archived", undo("claude:b")).expect("a timer");
        let id = id_of(&notices);
        notices.pointed(id, true);
        assert!(notices.dismiss(), "a click on the words puts it away, held or not");
        assert!(notices.shown().is_none());
    }

    #[test]
    fn a_line_that_waits_for_a_clone_changes_its_words_where_it_stands_and_is_withdrawn_only_by_its_own_button() {
        let clone_of = |name: &str| (name.to_string(), Action::CancelClone(crate::gitops::clone::Cancel::default()));
        let (_, mine) = clone_of("owner/repo");
        let (_, other) = clone_of("owner/other");
        let mut notices = Notices::default();
        notices.ask("Cloning owner/repo\u{2026}", mine.clone());
        let id = id_of(&notices);
        assert!(notices.refresh(&mine, "Cloning owner/repo\u{2026} downloading 12%"));
        assert_eq!(words_of(&notices), "Cloning owner/repo\u{2026} downloading 12%");
        assert_eq!(id_of(&notices), id, "the line keeps its number, so a figure that counts up does not make it come in again");
        assert!(!notices.refresh(&mine, "Cloning owner/repo\u{2026} downloading 12%"), "the same words are no change");
        assert!(!notices.refresh(&mine, "   "), "blanks say nothing and the words stay");
        assert!(!notices.refresh(&other, "Cloning owner/other\u{2026} counting"), "another clone's words are not put on this line");
        assert!(!notices.withdraw(&other));
        assert_eq!(words_of(&notices), "Cloning owner/repo\u{2026} downloading 12%");
        assert!(notices.waits(), "it still waits for the person: Esc puts it away");
        assert!(notices.withdraw(&mine));
        assert!(notices.shown().is_none());
        // A line that came since is not touched by what the clone says or does after it.
        notices.ask("Cloning owner/repo\u{2026}", mine.clone());
        notices.say("Copied", false).expect("a timer");
        assert!(!notices.refresh(&mine, "Cloning owner/repo\u{2026} unpacking 3%"));
        assert!(!notices.withdraw(&mine));
        assert_eq!(words_of(&notices), "Copied");
        // And one that was put away is not brought back by the next step.
        notices.ask("Cloning owner/repo\u{2026}", mine.clone());
        assert!(notices.dismiss());
        assert!(!notices.refresh(&mine, "Cloning owner/repo\u{2026} unpacking 3%"));
        assert!(notices.shown().is_none());
    }

    #[test]
    fn every_button_has_a_name_for_scripts_and_the_registry_forgets_the_names_of_the_buttons_that_are_not_up() {
        let branches = Action::UndoBranches { machine: None, root: PathBuf::from("/p"), batch: "1".to_string() };
        let stop = Action::CancelClone(crate::gitops::clone::Cancel::default());
        // MENDED to the new fact (b2510): the Undo of a key set in the palette is a kind of button too, so the list that pins `PROBES` has five.
        let keys = Action::UndoKeys { before: vec![("new-tab", None)] };
        // MENDED to the new fact (snoozing a session): the Undo of a snooze is a kind of button too, so the list that pins `PROBES` has six.
        let snoozed = {
            let whose = crate::session_snooze::Whose { computer: None, account: None, project: std::path::Path::new("/p"), session: "claude:a" };
            Action::UndoSnooze(crate::session_snooze::Snoozes::default().snooze_pressed(&whose, None, 0).expect("a snooze that waits for the agent"))
        };
        let all = [remove("/p/w"), undo("claude:a"), branches, stop, keys, snoozed];
        // MENDED to the new fact (the line about shortcuts that an update changed): its two kinds of button are in the list, and so are the two controls that stand beside the first of them
        // (`Use new` and the link to the list), so the list is a name for each kind of button and for each control that stands beside one.
        let (asks, takes_back) = (Action::ShortcutsChanged, Action::UndoShortcutChange);
        let beside: Vec<&str> = asks.also().iter().map(|also| also.probe).collect();
        for action in all.iter().chain([&asks, &takes_back]) {
            assert!(Action::PROBES.contains(&action.probe()), "{} is not in PROBES, and a stale box of it would stay in the registry", action.probe());
        }
        for name in &beside {
            assert!(Action::PROBES.contains(name), "{name} is not in PROBES, and a stale box of it would stay in the registry");
        }
        assert_eq!(Action::PROBES.len(), all.len() + 2 + beside.len(), "one name for each kind of button, and one for each control that stands beside one");
        assert_ne!(all[0].probe(), all[1].probe());
        assert_eq!((all[2].probe(), all[2].label()), ("branch-cleanup-undo", "Undo"), "the Undo of a clean-up of branches has a name of its own");
        assert_eq!((all[3].probe(), all[3].label()), ("open-repository-stop", "Stop"), "the button of a clone that goes on (b873) has a name of its own");
        assert_eq!((all[4].probe(), all[4].label()), ("key-remap-undo", "Undo"), "the Undo of a key set in the palette has a name of its own");
        assert_eq!(undo("claude:a").probe(), "session-archive-undo", "the name that scripts press: `ctl session-archive-undo`");
        assert_eq!(undo("claude:a").label(), "Undo");
        assert_eq!(remove("/p/w").probe(), "window-notice-action", "the name that the scripts of the cancelled task know");
    }

    fn after(start: Instant, secs: f32) -> Instant {
        start + Duration::from_secs_f32(secs)
    }

    fn near(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-4
    }

    #[test]
    fn the_hairline_is_whole_when_the_line_comes_and_shortens_evenly_to_the_end_of_its_time() {
        let start = Instant::now();
        let ebb = Ebb::begin(start, READ);
        for (secs, left) in [(0.0, 1.0), (2.0, 0.75), (4.0, 0.5), (6.0, 0.25), (8.0, 0.0), (30.0, 0.0)] {
            assert!(near(ebb.left(after(start, secs)), left), "after {secs} s it is {}", ebb.left(after(start, secs)));
        }
        // Archive's own time is `UNDO_LINE` since b3724 (it was `SETTLED`): the hairline is read against the time the line really has.
        let archive = Ebb::begin(start, UNDO_LINE);
        assert!(near(archive.left(start + UNDO_LINE / 2), 0.5), "half of Archive's own time is half of it, and not an eighth");
        assert_eq!(Ebb::begin(start, Duration::ZERO).left(start), 0.0, "a line with no time has none to show");
    }

    #[test]
    fn a_hairline_under_the_pointer_stands_and_goes_on_from_where_it_stood_to_the_end_of_the_line() {
        let start = Instant::now();
        let mut ebb = Ebb::begin(start, READ);
        ebb.hold(after(start, 2.0));
        assert!(ebb.stands());
        for secs in [2.0, 3.5, 6.0, 7.9] {
            assert!(near(ebb.left(after(start, secs)), 0.75), "it stands at {secs} s");
        }
        // The pointer leaves at 6 s, before the time is up: what is left (three quarters) is what two seconds are left for, so it is quicker than it was.
        ebb.release(after(start, 6.0), false);
        assert!(!ebb.stands());
        assert!(near(ebb.left(after(start, 6.0)), 0.75), "no jump where it goes on");
        assert!(near(ebb.left(after(start, 7.0)), 0.375));
        assert!(near(ebb.left(after(start, 8.0)), 0.0), "it has run out when the line's own timer ends the line");
    }

    #[test]
    fn where_the_time_ran_out_under_the_pointer_it_runs_over_the_time_that_leaving_gives() {
        let start = Instant::now();
        let mut ebb = Ebb::begin(start, READ);
        ebb.hold(after(start, 3.0));
        assert!(near(ebb.left(after(start, 40.0)), 0.625), "it stood while the time went by");
        ebb.release(after(start, 40.0), true);
        assert!(near(ebb.left(after(start, 40.0)), 0.625));
        assert!(near(ebb.left(after(start, 41.0)), 0.3125), "half of it a second into the two seconds");
        assert!(near(ebb.left(after(start, 40.0) + AFTER_POINTER), 0.0));
        // Back on the line, and away again: it stands where it was, and has the two seconds again.
        let mut again = ebb;
        again.hold(after(start, 40.5));
        let stood = again.left(after(start, 99.0));
        assert!(stood > 0.3 && stood < 0.625, "{stood}");
        again.release(after(start, 99.0), true);
        assert!(near(again.left(after(start, 100.0)), stood / 2.0));
    }

    #[test]
    fn a_pointer_that_leaves_after_the_end_finds_nothing_left_and_each_stretch_has_its_own_number() {
        let start = Instant::now();
        let mut ebb = Ebb::begin(start, READ);
        assert_eq!(ebb.stretch, 0);
        ebb.hold(after(start, 7.0));
        assert_eq!(ebb.stretch, 1);
        ebb.hold(after(start, 7.5));
        assert_eq!(ebb.stretch, 1, "a second news of the same pointer is none");
        // The line's timer has not fired yet when the pointer leaves, a moment after the end: nothing is left, and nothing runs.
        ebb.release(after(start, 8.2), false);
        assert_eq!(ebb.stretch, 2);
        assert_eq!(ebb.left(after(start, 8.2)), 0.0);
        assert_eq!(ebb.span(), Duration::ZERO);
        ebb.release(after(start, 9.0), false);
        assert_eq!(ebb.stretch, 2, "leaving a line that is not held is no news");
    }

    #[test]
    fn a_line_that_is_offered_carries_a_hairline_that_the_pointer_holds_and_lets_go_and_words_have_none_to_run() {
        let mut notices = Notices::default();
        notices.offer_to_read("Deleted 3 merged branches", undo("claude:a")).expect("a timer");
        let id = id_of(&notices);
        let stretch = |notices: &Notices| notices.shown().map(|notice| notice.ebb.stretch).expect("a line");
        assert_eq!(stretch(&notices), 0);
        notices.pointed(id, true);
        assert_eq!(stretch(&notices), 1);
        assert!(notices.shown().is_some_and(|notice| notice.ebb.stands()));
        notices.pointed(id, false);
        assert_eq!(stretch(&notices), 2);
        assert!(notices.shown().is_some_and(|notice| !notice.ebb.stands()));
        // b5261 mends this pin to the new fact: words are held under the pointer too, but they draw no hairline (only a line with a button has one to run).
        notices.say("Copied", false).expect("a timer");
        let id = id_of(&notices);
        assert!(notices.shown().is_some_and(|notice| notice.holds() && !notice.ebbs()));
        notices.pointed(id, true);
        assert!(notices.shown().is_some_and(|notice| notice.hold.on && !notice.ebbs()));
    }

    // ---- the going of a line that is taken away (`Going`) ---------------------------------------------------------------

    /// The line that is up, as if it had come `ms` ago: it has come in, and has most of its time left unless `ms` says otherwise.
    fn aged(notices: &mut Notices, ms: u64) {
        if let Some(notice) = notices.shown.as_mut() {
            notice.born -= Duration::from_millis(ms);
        }
    }

    #[test]
    fn a_line_that_is_taken_away_whole_goes_from_whole_and_a_moment_later_it_is_nothing() {
        let mut notices = Notices::default();
        notices.say("Archived", false);
        aged(&mut notices, 500);
        let line = notices.shown().cloned().expect("a line");
        let at = widgets::now();
        notices.let_go_at(at, line, false);
        let going: Vec<&Going> = notices.going(at).collect();
        assert_eq!(going.len(), 1);
        assert!(!going[0].kept && going[0].notice.text == "Archived");
        assert!((going[0].from.0 - 1.0).abs() < 1e-3 && (going[0].from.1 - 1.0).abs() < 1e-3, "it had come in: {:?}", going[0].from);
        assert_eq!(notices.going(at + GO / 2).count(), 1, "half way through its going it is still drawn");
        assert_eq!(notices.going(at + GO).count(), 0, "when its going has taken `GO` it is nothing");
        notices.forget_gone(at + GO);
        assert!(notices.going.is_empty(), "and the window lets it go before it draws the next frame");
    }

    #[test]
    fn a_line_that_has_not_come_in_or_has_gone_by_its_own_time_has_nothing_to_go_with() {
        let mut notices = Notices::default();
        notices.say("Archived", false);
        let line = notices.shown().cloned().expect("a line");
        let at = line.born;
        notices.let_go_at(at, line, false);
        assert_eq!(notices.going(at).count(), 0, "a line put away in its first moments was never seen: it is not brought in to go");
        notices.say("Worktree removed", false);
        aged(&mut notices, SETTLED.as_millis() as u64 + 20);
        let line = notices.shown().cloned().expect("a line");
        notices.let_go_at(widgets::now(), line, false);
        assert_eq!(notices.going(widgets::now()).count(), 0, "a line that went by its own time faded as it went, and is not brought back to be put away");
    }

    #[test]
    fn a_line_that_the_pointer_held_goes_from_whole_where_its_time_had_gone() {
        let mut notices = Notices::default();
        let timer = notices.say("Archived", false).expect("a timer");
        let id = notices.shown().map(|notice| notice.id).expect("a line");
        aged(&mut notices, SETTLED.as_millis() as u64 + 20);
        notices.pointed(id, true);
        assert!(!notices.expire(timer.serial), "the pointer keeps it");
        let line = notices.shown().cloned().expect("a line");
        assert!(line.hold.keeps(), "it was drawn whole while it was kept");
        let at = widgets::now();
        notices.let_go_at(at, line, false);
        assert_eq!(notices.going(at).map(|going| going.from).collect::<Vec<_>>(), vec![(1.0, 1.0)], "it was clear and whole to the last, so it goes from clear and whole");
    }

    #[test]
    fn the_lines_that_go_together_are_the_few_that_can_be_seen_and_each_knows_whether_it_was_the_kept_error() {
        // Each line is made by a list of its own, so that none of them takes the place of another on the way.
        let made = |text: &str| {
            let mut one = Notices::default();
            one.say(text, false);
            aged(&mut one, 500);
            one.shown().cloned().expect("a line")
        };
        let mut notices = Notices::default();
        let at = widgets::now();
        for n in 0..MOST_GOING + 3 {
            notices.let_go_at(at, made(&format!("line {n}")), n % 2 == 1);
        }
        let all: Vec<&Going> = notices.going(at).collect();
        assert_eq!(all.len(), MOST_GOING, "no more than the few");
        assert_eq!(all.last().map(|going| going.notice.text.as_str()), Some(format!("line {}", MOST_GOING + 2).as_str()), "the newest are the ones that stay");
        assert!(all.iter().all(|going| going.kept == (going.notice.text["line ".len()..].parse::<usize>().is_ok_and(|n| n % 2 == 1))), "each says which place it stood in");
    }

    #[test]
    fn a_line_that_is_put_away_answered_withdrawn_or_taken_the_place_of_goes_and_one_that_is_kept_beside_another_does_not() {
        // The ways a line is taken away, one by one, in a run that shows motion; a run that does not has none of it, and says so below.
        if !widgets::moves() {
            return;
        }
        let button = || Action::RemoveWorktree(PathBuf::from("/p/w"));
        let seen = |notices: &mut Notices| notices.going(widgets::now()).map(|going| (going.notice.text.clone(), going.kept)).collect::<Vec<_>>();
        let mut notices = Notices::default();
        notices.say("one", false);
        aged(&mut notices, 500);
        notices.say("two", false);
        assert_eq!(notices.going(widgets::now()).map(|going| going.notice.text.as_str()).collect::<Vec<_>>(), vec!["one"], "taken the place of by the line that came after it");
        let mut notices = Notices::default();
        notices.say("one", false);
        aged(&mut notices, 500);
        assert!(notices.dismiss());
        assert_eq!(seen(&mut notices), vec![("one".to_string(), false)], "put away with a click or Esc");
        let mut notices = Notices::default();
        notices.ask("Task canceled", button());
        aged(&mut notices, 500);
        assert!(notices.press().is_some());
        assert_eq!(seen(&mut notices), vec![("Task canceled".to_string(), false)], "answered with its button");
        let mut notices = Notices::default();
        notices.ask("Cloning", button());
        aged(&mut notices, 500);
        assert!(notices.withdraw(&button()));
        assert_eq!(seen(&mut notices), vec![("Cloning".to_string(), false)], "taken away by what it waited for");
        // An error that other words came after is kept beside them and does not go; put away from there it goes as the kept one.
        let mut notices = Notices::default();
        notices.say_at("The remote refused the key", Level::Error);
        aged(&mut notices, 500);
        notices.say("Copied", false);
        assert_eq!(notices.going(widgets::now()).count(), 0, "the error stays beside the words that came after it: nothing goes");
        assert!(notices.dismiss_kept());
        assert_eq!(seen(&mut notices), vec![("The remote refused the key".to_string(), true)], "put away from its place beside them");
    }

    #[test]
    fn where_motion_is_not_wanted_a_line_is_gone_in_the_frame_that_takes_it_away() {
        let mut notices = Notices::default();
        notices.say("Archived", false);
        aged(&mut notices, 500);
        crate::widgets::still(|| assert!(notices.dismiss()));
        assert_eq!(notices.going(widgets::now()).count(), 0, "a run that is kept still, as a scripted one and Reduce motion are, has no going");
    }
}

#[cfg(all(test, feature = "offscreen"))]
mod window_tests {
    use super::*;
    use crate::workspace::popover_kit as kit;
    use crate::workspace::notice_card::FOOT;
    use gpui_kit::{AnyWindowHandle, Entity, FocusHandle, Render, TestAppContext};
    use std::cell::Cell;

    /// A window with the line over a field that has the keyboard, as the workspace has it over a pane. Where the panes are, and how often
    /// the button was pressed and the words were clicked, are the test's.
    struct Stage {
        notices: Notices,
        area: Rect,
        keys: FocusHandle,
        pressed: Rc<Cell<u32>>,
        away: Rc<Cell<u32>>,
    }

    impl Render for Stage {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let (pressed, away) = (self.pressed.clone(), self.away.clone());
            div()
                .size_full()
                .relative()
                .child(div().id("keys").track_focus(&self.keys).size_full())
                .children(self.notices.shown().map(|notice| {
                    let (id, open) = (notice.id, notice.hold.read);
                    stack(
                        Stand { area: self.area, rise: 0.0, place: crate::config::NoticePosition::default(), reach: 0.0 },
                        vec![line(
                            notice,
                            false,
                            None,
                            cx,
                            self.area.w,
                            kit::theme(),
                            move |_, _, _, _| pressed.set(pressed.get() + 1),
                            move |_, _, _| away.set(away.get() + 1),
                            cx.listener(move |stage, on: &bool, _, cx| {
                                stage.notices.pointed(id, *on);
                                cx.notify();
                            }),
                            cx.listener(move |stage, _: &ClickEvent, _, cx| {
                                stage.notices.opened(id, !open);
                                cx.notify();
                            }),
                            |_, _, _| {},
                        )],
                    )
                }))
        }
    }

    type Staged = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Stage>, Rc<Cell<u32>>, Rc<Cell<u32>>);

    fn stage(cx: &mut TestAppContext, asking: bool, bad: bool) -> Staged {
        let (pressed, away) = (Rc::new(Cell::new(0)), Rc::new(Cell::new(0)));
        let (heard_pressed, heard_away) = (pressed.clone(), away.clone());
        let (guard, handle, view) = kit::window(cx, move |window, cx| {
            let mut notices = Notices::default();
            if asking {
                notices.ask("Task canceled. Its worktree is still there", Action::RemoveWorktree(PathBuf::from("/p/w")));
            } else {
                notices.say("Worktree removed", bad);
            }
            let keys = cx.focus_handle();
            window.focus(&keys, cx);
            Stage { notices, area: Rect::new(100.0, 44.0, 600.0, 400.0), keys, pressed: heard_pressed, away: heard_away }
        });
        (guard, handle, view, pressed, away)
    }

    fn spot(cx: &mut TestAppContext, handle: AnyWindowHandle, name: &str) -> Option<[f32; 4]> {
        kit::spots(cx, handle, "window-notice").get(name).copied()
    }

    #[gpui_kit::test]
    fn the_line_is_28_points_high_at_the_foot_of_the_window_in_the_middle_of_the_panes_with_its_button_inside_it(cx: &mut TestAppContext) {
        let (_guard, handle, _view, _, _) = stage(cx, true, false);
        let body = spot(cx, handle, "window-notice").expect("the line is drawn");
        let button = spot(cx, handle, "window-notice-action").expect("the button is drawn");
        assert!((body[3] - HEIGHT).abs() <= 1.0, "28 points high: {body:?}");
        assert!((body[0] + body[2] / 2.0 - (100.0 + 600.0 / 2.0)).abs() <= 1.5, "in the middle of the panes: {body:?}");
        let window = cx.update_window(handle, |_, window, _| f32::from(window.viewport_size().height)).expect("the window is open");
        assert!((window - (body[1] + body[3]) - FOOT).abs() <= 1.5, "{FOOT} points above the foot of the window, over the edge of the panes: {body:?} in {window}");
        assert!(window - body[1] - body[3] < INSET, "so the line stands over the strip the panes leave at the foot");
        assert!(
            button[0] >= body[0] && button[0] + button[2] <= body[0] + body[2] && button[1] >= body[1] && button[1] + button[3] <= body[1] + body[3],
            "the button is in the line: {body:?} {button:?}"
        );
        assert!(button[0] > body[0] + body[2] / 2.0, "and at its end, after the words: {body:?} {button:?}");
    }

    #[gpui_kit::test]
    fn a_line_without_a_button_draws_none_and_one_that_went_wrong_is_one_row_as_well(cx: &mut TestAppContext) {
        let (_guard, handle, view, _, _) = stage(cx, false, false);
        assert!(spot(cx, handle, "window-notice").is_some());
        assert!(spot(cx, handle, "window-notice-action").is_none(), "no action, no button");
        let plain = spot(cx, handle, "window-notice").expect("the line");
        cx.update_window(handle, |_, _, cx| {
            view.update(cx, |stage, cx| {
                stage.notices.say("Worktree kept: notes.txt is not committed", true);
                cx.notify();
            })
        })
        .expect("the window is open");
        let bad = spot(cx, handle, "window-notice").expect("the line");
        assert!((plain[3] - bad[3]).abs() <= 0.5, "one row, whatever it says: {plain:?} {bad:?}");
        assert!(spot(cx, handle, "window-notice-action").is_none(), "a line that says what went wrong has no button of its own");
        // One that waits takes the place of it, and has its button.
        cx.update_window(handle, |_, _, cx| {
            view.update(cx, |stage, cx| {
                stage.notices.ask("Task canceled. Its worktree is still there", Action::RemoveWorktree(PathBuf::from("/p/w")));
                cx.notify();
            })
        })
        .expect("the window is open");
        assert!(spot(cx, handle, "window-notice-action").is_some(), "a line that waits has its button");
    }

    #[gpui_kit::test]
    fn the_button_is_pressed_once_for_a_click_the_words_put_the_line_away_and_the_keyboard_stays_where_it_was(cx: &mut TestAppContext) {
        let (_guard, handle, view, pressed, away) = stage(cx, true, false);
        let focused = |cx: &mut TestAppContext| cx.update_window(handle, |_, window, cx| view.read(cx).keys.is_focused(window)).expect("the window is open");
        assert!(focused(cx), "the field has the keyboard to begin with");
        kit::click(cx, handle, "window-notice", "window-notice-action");
        assert_eq!((pressed.get(), away.get()), (1, 0), "the button is not also a click on the words");
        assert!(focused(cx), "a click on the button does not take the keyboard");
        let body = spot(cx, handle, "window-notice").expect("the line");
        kit::click_at(cx, handle, body[0] + 20.0, body[1] + body[3] / 2.0);
        assert_eq!((pressed.get(), away.get()), (1, 1), "a click on the words is a click on the words");
        assert!(focused(cx), "and does not take the keyboard either");
    }
}
