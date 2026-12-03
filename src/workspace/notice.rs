//! The line at the foot of the window that says what the window just did: "Task cancelled. Its worktree is still there", "Worktree
//! removed", and whatever else the window is told to say (`WorkspaceEvent::Tell`). A banner of the system says the same, but it is easy
//! to miss, it can be switched off, and it is gone a moment later; this is the answer that is in the window. It is one line over the
//! panes' edge at the foot (clear of the composer, which stands above it), in the colours of the theme, and one at a time: a new line
//! takes the place of the one that was up. The foot of the middle is where it stands until the file says another of six places
//! (`notifications.position`, `config::NoticePosition`; Settings, Notifications has the row), always over the panes.
//!
//! A line goes by itself after `SETTLED`, or after `TROUBLED` when it says that something went wrong. A line with a button waits instead:
//! the person answers it with the button, puts it away with Esc or by clicking it, or has it replaced by what the next thing says.
//! A line may have a button and go by itself as well (`Notices::offer`: what the window did and the person may take back, the Undo after
//! Archive): it is held for as long as the pointer is on it, so that the button is not taken from under the hand, and it takes no Esc,
//! which a pane may be waiting for. What a line says and how long it stays is `Notices`, which knows no window, so that its rules are
//! tests; the rest of this file is the window's side of it: the timer, the key, the click, the pointer and the drawing.
//!
//! A line that is held and goes by itself shows how long it has: a hairline along its foot that is whole when the line comes and shortens over the
//! line's time (`Ebb`), so that a person who wants the Undo sees it. It stands where it is while the pointer is on the line, as the line does, goes
//! on from there when the pointer leaves, and has run out when the line goes. A run that wants no motion has none.

use super::pill::{AFTER_POINTER, Timer, WORDS};
use super::*;
use crate::design::{self, Surface as _, Tone};
use crate::design::{Form, Shaped};

/// How high the line is, and how far above the foot of the window it stands: over the strip that the panes leave (`INSET`) and a little
/// of the panes, below the row under a composer.
const HEIGHT: f32 = 28.0;
const FOOT: f32 = 2.0;
/// How far under the top of the panes the line stands where the person has put it at the top (`notifications.position`): clear of the pane's own edge.
const TOP: f32 = design::MD;
/// The most the line is wide: longer words are cut, with a mark where.
const WIDTH_MOST: f32 = 640.0;

/// How long a line stays that is a sentence or two and not a word (`Notices::tell_to_read`): about as long as it takes to read them.
const READ: Duration = Duration::from_secs(8);

/// How long the Undo line after an archive stays (`Notices::offer`, b3724): five seconds, which is the toast of the agents' list in Cursor and
/// long enough for a hand to find a button, where the two and a half seconds of any other words were not. The key that takes the archive back
/// outlives the line by two seconds (`session_archive_history::KEYS_FOR`).
pub(super) const UNDO_LINE: Duration = Duration::from_secs(5);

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
}

impl Action {
    /// The words on the button.
    pub fn label(&self) -> &'static str {
        match self {
            Action::RemoveWorktree(_) => tr!("Remove worktree"),
            Action::UndoArchive { .. } | Action::UndoArchiveMany { .. } | Action::UndoBranches { .. } | Action::UndoKeys { .. } => tr!("Undo"),
            Action::CancelClone(_) => tr!("Stop"),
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
        }
    }

    /// Every name that `probe` gives, so that the registry forgets the ones that the line that is up has not got.
    pub const PROBES: [&'static str; 5] = ["window-notice-action", "session-archive-undo", "branch-cleanup-undo", "open-repository-stop", "key-remap-undo"];
}

/// What the pointer has done to a line that is held while it is on it (`Notice::holds`). A new line starts with neither: a pointer that
/// rests where the line before it stood is not told to it again by the frame (the hover is of the element and not of the line), and a line
/// that is not held for a hand that was there before it is the safe way to be wrong, a line that stays for ever is not.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Hold {
    /// The pointer is on the line now.
    pub on: bool,
    /// The line's time ran out while the pointer was on it: it was kept, and goes `AFTER_POINTER` after the pointer leaves.
    pub due: bool,
}

impl Hold {
    /// Whether the line is drawn as it is and not as its time would have it: under the pointer, and for the moment after it.
    pub fn keeps(self) -> bool {
        self.on || self.due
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
    /// It says that something went wrong.
    pub bad: bool,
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
}

impl Notice {
    /// Whether the line is held while the pointer is on it: it has a button and goes by itself. Words alone are not (there is nothing on them to
    /// reach for), and a line that waits for the person is not (it does not go).
    pub fn holds(&self) -> bool {
        self.action.is_some() && self.lasts.is_some()
    }
}

/// The words on one line: a line break or a run of blanks is one space.
fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The one line that may be up, and the count that tells a line, and the timer that was started for it, from the ones before it.
#[derive(Default)]
pub(super) struct Notices {
    shown: Option<Notice>,
    notes: u64,
    /// Esc is heard for a line that waits (see `Workspace::notice_asking`): kept for as long as the window lives, once it was asked for.
    escape: Option<Subscription>,
}

impl Notices {
    pub fn shown(&self) -> Option<&Notice> {
        self.shown.as_ref()
    }

    /// Whether the line that is up has a button that was asked for (`ask`) and was not pressed: it is waiting for the person, and Esc is
    /// for it. A line that has a button and goes by itself (`offer`) does not wait for anyone, and a key that is meant for a pane is not
    /// taken from it.
    pub fn waits(&self) -> bool {
        self.shown.as_ref().is_some_and(|notice| notice.action.is_some() && notice.lasts.is_none())
    }

    /// Words for a moment: `SETTLED`, or `TROUBLED` when something went wrong. They take the place of the line that was up, and the
    /// timer to start is returned. Words that are only blanks say nothing, and the line that was up stays.
    pub fn say(&mut self, text: &str, bad: bool) -> Option<Timer> {
        let lasts = if bad { TROUBLED } else { SETTLED };
        let id = self.put(text, bad, None, Some(lasts))?;
        Some(Timer { serial: id, wait: lasts })
    }

    /// Words with a button. The line stays until the person answers it, so there is no timer.
    pub fn ask(&mut self, text: &str, action: Action) {
        self.put(text, false, Some(action), None);
    }

    /// Words with a button that go by themselves, after `UNDO_LINE`: what the window did and the person may take back (the Undo after
    /// Archive). They are held for as long as the pointer is on them (`pointed`), so that the button is not taken from under the
    /// hand, and they take no Esc (`waits`). They take the place of the line that was up, and the timer to start is returned.
    pub fn offer(&mut self, text: &str, action: Action) -> Option<Timer> {
        let id = self.put(text, false, Some(action), Some(UNDO_LINE))?;
        Some(Timer { serial: id, wait: UNDO_LINE })
    }

    /// `offer` for a line that is more than a word or two and has a button that matters (the Undo of a clean-up of branches): it stays for
    /// `READ`, as a sentence does, and not for `SETTLED`. It is held under the pointer and takes no Esc, as `offer`'s are.
    pub fn offer_to_read(&mut self, text: &str, action: Action) -> Option<Timer> {
        let id = self.put(text, false, Some(action), Some(READ))?;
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
        if on || !notice.hold.due {
            return None;
        }
        // The time of the line is past and the pointer was the reason it stayed: only the timer of this leaving can end it now.
        self.notes += 1;
        notice.timer = self.notes;
        Some(Timer { serial: self.notes, wait: AFTER_POINTER })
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
        let id = self.put(text, false, None, Some(READ))?;
        Some(Timer { serial: id, wait: READ })
    }

    fn put(&mut self, text: &str, bad: bool, action: Option<Action>, lasts: Option<Duration>) -> Option<u64> {
        let text = one_line(text);
        if text.is_empty() {
            return None;
        }
        self.notes += 1;
        let ebb = Ebb::begin(widgets::now(), lasts.unwrap_or_default());
        self.shown = Some(Notice { id: self.notes, text, bad, action, lasts, hold: Hold::default(), ebb, timer: self.notes });
        Some(self.notes)
    }

    /// A timer ran out: the line goes if the timer is the one that was started for it. A line that waits for the person does not go by
    /// a timer, and a line that the pointer is on is kept: its time is marked as past, and the pointer's leaving ends it. True when the
    /// line went.
    pub fn expire(&mut self, serial: u64) -> bool {
        let Some(notice) = self.shown.as_mut().filter(|notice| notice.timer == serial && notice.lasts.is_some()) else {
            return false;
        };
        if notice.hold.on {
            notice.hold.due = true;
            return false;
        }
        self.shown = None;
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
            self.shown = None;
            return true;
        }
        false
    }

    /// Esc, or a click on the words: the line is put away, whatever it was. True when there was one.
    pub fn dismiss(&mut self) -> bool {
        self.shown.take().is_some()
    }

    /// The button was pressed: the line is over, and what the button does is given back. A line that has no button gives nothing and stays
    /// (the line that was up when the press came is not always the one that was pressed).
    pub fn press(&mut self) -> Option<Action> {
        if self.shown.as_ref().is_none_or(|notice| notice.action.is_none()) {
            return None;
        }
        self.shown.take()?.action
    }
}

// ---- the window's side ----------------------------------------------------------------------------------------------------

impl Workspace {
    /// What the shell was told to say (`WorkspaceEvent::Tell`), said in the window as well as in the banner.
    pub fn tell(&mut self, text: String, cx: &mut Context<Self>) {
        self.notice_of_the_foot(&text, false, cx);
        if let Some(timer) = self.notices.tell(&text) {
            self.notice_timer(timer, cx);
        }
        cx.notify();
    }

    /// What the shell was told to say that takes a moment to read: the same line, for `READ`.
    pub fn tell_to_read(&mut self, text: String, cx: &mut Context<Self>) {
        self.notice_of_the_foot(&text, false, cx);
        if let Some(timer) = self.notices.tell_to_read(&text) {
            self.notice_timer(timer, cx);
        }
        cx.notify();
    }

    /// Words from the window's own code, for a moment (longer when something went wrong).
    pub(super) fn notice(&mut self, text: impl AsRef<str>, bad: bool, cx: &mut Context<Self>) {
        self.notice_of_the_foot(text.as_ref(), bad, cx);
        if let Some(timer) = self.notices.say(text.as_ref(), bad) {
            self.notice_timer(timer, cx);
        }
        cx.notify();
    }

    /// Words with a button, which stay until the person answers them: with the button, with Esc, or by clicking them.
    pub(super) fn notice_asking(&mut self, text: impl AsRef<str>, action: Action, window: &mut Window, cx: &mut Context<Self>) {
        self.notices.ask(text.as_ref(), action);
        self.listen_for_escape(window, cx);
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

    /// Esc puts away a line that waits, wherever the keyboard is (a pane takes every key, and so the window's own key handlers would
    /// never see it), and it is not typed into what has the keyboard. Asked for once, when the first such line comes; the window that
    /// is asked is this one (the rail's card and the settings are windows of their own, and their Esc is theirs).
    fn listen_for_escape(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.notices.escape.is_some() {
            return;
        }
        let mine = window.window_handle();
        let this = cx.entity().downgrade();
        self.notices.escape = Some(cx.intercept_keystrokes(move |event, window, cx| {
            let keystroke = &event.keystroke;
            if keystroke.key != "escape" || keystroke.modifiers.modified() || window.window_handle() != mine {
                return;
            }
            if this.update(cx, |this, cx| this.notice_escaped(window, cx)).unwrap_or(false) {
                cx.stop_propagation();
            }
        }));
    }

    /// Esc came: the line that waits is put away. What is open over the window has the first Esc (the palette, a form, a menu: each is
    /// put away by its own), and so has what has the keyboard of the cards (`escape_has_a_layer`); a line that does not wait is not Esc's.
    /// True when the line went, which is when the key is used up.
    fn notice_escaped(&mut self, window: &Window, cx: &mut Context<Self>) -> bool {
        if !self.notices.waits() || self.escape_has_a_layer(window, cx) {
            return false;
        }
        self.notices.dismiss();
        cx.notify();
        true
    }

    /// Whether something that has its own Esc is open, and so has the first one before the line that waits: what is over the window
    /// (`over_the_window`), the menu of a session's row, and the card that shows a change or a file while the keyboard is in it (with the
    /// keyboard in a pane the card has no Esc to give, and the pane's is the line's).
    fn escape_has_a_layer(&self, window: &Window, cx: &gpui_kit::App) -> bool {
        self.over_the_window() || self.files.card.has_menu() || ((self.card_peeking() || self.previewing()) && self.peek_focus.contains_focused(window, cx))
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
    }

    /// The button was pressed: what it does is done, and the line is over (what it says next, if it says anything, is the line of what
    /// was done).
    fn notice_press(&mut self, cx: &mut Context<Self>) {
        match self.notices.press() {
            Some(Action::RemoveWorktree(path)) => self.remove_kept_worktree(path, cx),
            Some(Action::UndoArchive { key, before }) => self.undo_session_archive(&key, before, cx),
            Some(Action::UndoArchiveMany { entries }) => self.undo_sessions_archive(entries, cx),
            Some(Action::UndoBranches { machine, root, batch }) => self.undo_branch_cleanup(machine, root, batch, cx),
            Some(Action::UndoKeys { before }) => self.undo_key_remap(before, cx),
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

    /// A click on the words puts the line away.
    fn notice_away(&mut self, cx: &mut Context<Self>) {
        if self.notices.dismiss() {
            cx.notify();
        }
    }

    /// The line, over the panes, or nothing. `area` is where the panes are.
    pub(super) fn render_notice(&mut self, area: Rect, cx: &mut Context<Self>) -> Option<gpui_kit::AnyElement> {
        let Some(notice) = self.notices.shown() else {
            probe::forget_named("window-notice");
            Action::PROBES.iter().for_each(|name| probe::forget_exact(name));
            return None;
        };
        // A button that the line has not got is not where it was last drawn: a script that clicks its name must not find a stale box.
        let own = notice.action.as_ref().map(Action::probe);
        Action::PROBES.iter().filter(|name| Some(**name) != own).for_each(|name| probe::forget_exact(name));
        if !(notice.holds() && widgets::moves()) {
            probe::forget_exact("window-notice-ebb");
        }
        let id = notice.id;
        // The line stands over the foot of the panes by what it always stood: where the cards leave the gutter of 8 at the window's foot (a Mac, in either style, since design34) it is raised
        // by the 4 points they no longer leave of the rim of 12.
        // The strip of the tabs at the window's foot (`strip_at = "bottom"`) is a row under the panes: the line stands over it, over the foot of the panes, not over the strip.
        let rise = INSET - self.surface.get().margins.bottom + self.strip_foot();
        // Where in the panes it stands is the person's (`notifications.position`, b3506): the foot of the middle until the file says another place.
        Some(line(
            notice,
            Stand { area, rise, place: self.config.notifications.position },
            self.theme,
            cx.listener(|this, _: &ClickEvent, _, cx| this.notice_press(cx)),
            cx.listener(|this, _: &ClickEvent, _, cx| this.notice_away(cx)),
            cx.listener(move |this, on: &bool, _, cx| this.notice_pointed(id, *on, cx)),
        ))
    }

    /// What a script reads of the line: what it says, its button, and whether it says that something went wrong.
    pub(super) fn notice_report(&self) -> String {
        let Some(notice) = self.notices.shown() else {
            return String::new();
        };
        format!(
            "window notice: \"{}\"{}{}{}\n",
            notice.text,
            notice.action.as_ref().map(|action| format!(", button \"{}\"", action.label())).unwrap_or_default(),
            if notice.bad { " [trouble]" } else { "" },
            if notice.hold.keeps() { " [kept]" } else { "" },
        )
    }
}

/// What the line is made of: a frame of step 1 (`design::POP`: a control's corner, `MD` across, `HALF` above and below, the one ring and the tight shadow) that is `HEIGHT`
/// high, with `design::MD` at its right too, or 2 points where a button stands in a well of its own (build168, s8).
fn frame(theme: &Theme, button: bool) -> gpui_kit::Div {
    div()
        .elevated(theme, design::POP)
        .h(px(HEIGHT))
        .pr(px(if button { 2.0 } else { design::MD }))
        .flex()
        .items_center()
        .gap(px(design::SM))
        .text_size(px(WORDS))
        .text_color(theme.text)
}

/// The hairline along the foot of a line that is held and goes by itself: one point of the dim ink, in the room that the foot has between the two ends,
/// as long as what is left of the line's time (`Ebb::left`) and shorter as it goes (`window-notice-ebb`). It is drawn under the button's well and not
/// over it, and clear of the ring, in the 6 points that the frame leaves under its words. It stands, and asks for no frame, while the pointer is on the
/// line; otherwise its frames are asked for as long as the stretch it is in lasts. Nothing where motion is not wanted: a hairline that did not move would
/// say nothing, and a scripted run draws none.
fn ebb_line(notice: &Notice, theme: &Theme) -> Option<gpui_kit::AnyElement> {
    if !notice.holds() || !widgets::moves() {
        return None;
    }
    let ebb = notice.ebb;
    let stands = ebb.stands();
    let bar = probe::named(div().h_full().bg(theme.text_dim), || "window-notice-ebb".to_string()).w(gpui_kit::relative(ebb.left(widgets::now())));
    let key = (ElementId::from(("window-notice-ebb", notice.id)), ebb.stretch.to_string());
    let bar = widgets::eased(!stands, bar, key, ebb.span(), move |bar, _| bar.w(gpui_kit::relative(ebb.left(widgets::now()))));
    Some(div().absolute().left(px(design::MD)).right(px(design::MD)).bottom(px(1.0)).h(px(1.0)).child(bar).into_any_element())
}

/// Where the line stands: the panes it is over, how much higher than its own `FOOT` it is raised at the foot, and the place in the panes that the person asked for.
#[derive(Clone, Copy)]
struct Stand {
    area: Rect,
    rise: f32,
    place: crate::config::NoticePosition,
}

/// The line as it is drawn: a floating banner of 28 points (a control's corner, 10) with the words, and the button when there is one, at the place of the panes that `stand` says:
/// at the foot, its `rise` points higher than the foot of the window's own `FOOT`, or at the top, `TOP` under the top of its `area`; in the middle, or `design::MD` from the left
/// or the right edge of `area`. It takes the pointer where it is (what is under it is not clicked through it) and no keyboard: nothing in it can be focused.
/// The words are not selectable. It comes in over `widgets::FADE`, and a line that goes by itself fades out over `Motion::SLOW` before it
/// does, where motion is wanted; where it is not, the line is there and then it is not. A line that has a button and goes by itself is told
/// when the pointer is on it (`pointed`) and is drawn as it is for as long as it is kept: clear, and not fading under the hand.
fn line(
    notice: &Notice,
    stand: Stand,
    theme: Theme,
    press: impl Fn(&ClickEvent, &mut Window, &mut gpui_kit::App) + 'static,
    away: impl Fn(&ClickEvent, &mut Window, &mut gpui_kit::App) + 'static,
    pointed: impl Fn(&bool, &mut Window, &mut gpui_kit::App) + 'static,
) -> gpui_kit::AnyElement {
    let Stand { area, rise, place } = stand;
    let words = SharedString::from(notice.text.clone());
    // A click on the button is not also a click on the words, which put the line away. The button stands in a well of its own, so that it
    // is not read as the last words of the sentence.
    let button = notice.action.as_ref().map(|action| {
        let name = action.probe();
        let chip = controls::chip(name, action.label(), theme).on(Tone::Sunken).bright(true).on_click(move |event, window, cx| {
            cx.stop_propagation();
            press(event, window, cx);
        });
        div().flex_none().shaped(Form::Chip).tone(&theme, Tone::Sunken).child(probe::named(chip, || name.to_string()))
    });
    let body = frame(&theme, button.is_some())
        .id("window-notice")
        .max_w(px(WIDTH_MOST.min((area.w - 2.0 * design::MD).max(0.0))))
        .occlude()
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_click(away)
        .when(notice.holds(), |body| body.on_hover(pointed))
        .children(ebb_line(notice, &theme))
        .when(notice.bad, |body| body.child(glyph(assets::ALERT, controls::ICON, theme.danger)))
        .child(div().min_w_0().truncate().child(words))
        .children(button);
    let body = probe::named(body, || "window-notice".to_string());
    let (id, lasts, kept) = (notice.id, notice.lasts, notice.hold.keeps());
    let body = match lasts {
        // The same coming and going as the words below, drawn so that the element keeps its place on GPUI's stack (`widgets::Eased`):
        // `with_animation` puts its own id on it, and a pointer that is on the line when that changes is lost to the hover. While the
        // line is kept it is clear, whatever the time of the line says.
        Some(lasts) if notice.holds() => widgets::eased(widgets::moves(), body, ("window-notice-in", id), lasts, move |body, done| {
            body.opacity(if kept { 1.0 } else { widgets::Motion::clear(done, lasts, widgets::FADE, widgets::Motion::SLOW) })
        })
        .into_any_element(),
        Some(lasts) if widgets::moves() => body
            .with_animation(("window-notice-in", id), Animation::new(lasts), move |body, delta| {
                body.opacity(widgets::Motion::clear(delta, lasts, widgets::FADE, widgets::Motion::SLOW))
            })
            .into_any_element(),
        _ => widgets::eased(widgets::moves(), body, ("window-notice-in", id), widgets::FADE, |body, done| body.opacity(widgets::settle(done)))
            .into_any_element(),
    };
    let holder = div().absolute().left(px(area.x)).w(px(area.w)).flex();
    let holder = if place.at_top() { holder.top(px(area.y + TOP)) } else { holder.bottom(px(FOOT + rise)) };
    // The edge that the line leans on is kept clear by `design::MD`, which is also what the line's width leaves free (`WIDTH_MOST.min(area.w - 2 * MD)`).
    let holder = match (place.at_left(), place.at_right()) {
        (true, _) => holder.justify_start().pl(px(design::MD)),
        (_, true) => holder.justify_end().pr(px(design::MD)),
        _ => holder.justify_center(),
    };
    holder.child(body).into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// build168 s8: the line is a banner of step 1 (`design::POP`: a control's corner, `MD` across, `HALF` above and below, the one ring and the tight shadow), of the height
    /// that it was, in every scheme; the room at its right is the step's `MD` or the 2 points that a button stands in from the edge.
    #[test]
    fn the_line_is_a_step_one_banner_in_every_scheme() {
        use crate::design::frame_check::{assert_frame, assert_room, themes, told};
        for (name, theme) in themes() {
            for (button, right) in [(false, design::MD), (true, 2.0)] {
                let style = told(&mut frame(&theme, button));
                assert_frame(&style, &theme, design::POP, name);
                assert_room(&style, (design::MD, right, design::HALF, design::HALF), name);
                assert_eq!(style.size.height, Some(px(HEIGHT).into()), "{name}: still {HEIGHT} high, which is more than the step's two rooms and a line");
            }
        }
    }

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
        assert!(notices.shown().is_some_and(|notice| !notice.bad && notice.action.is_none() && notice.lasts == Some(SETTLED)));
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
        assert!(notices.shown().is_some_and(|notice| !notice.bad && notice.action.is_none() && notice.lasts == Some(READ)));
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
        assert!(notices.shown().is_some_and(|notice| notice.bad && notice.lasts == Some(TROUBLED)));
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
    fn a_line_with_a_button_waits_for_the_person_and_keeps_its_button_while_it_shows() {
        let mut notices = Notices::default();
        let earlier = notices.say("Archived", false).expect("a timer");
        notices.ask("Task cancelled. Its worktree is still there", remove("/p/w"));
        assert!(notices.waits());
        assert_eq!(notices.shown().and_then(|notice| notice.action.clone()), Some(remove("/p/w")));
        assert_eq!(notices.shown().and_then(|notice| notice.lasts), None, "it has no time: it waits");
        assert!(!notices.expire(earlier.serial), "the timer of the line before does not take it");
        assert!(!notices.expire(notices.shown().map_or(0, |notice| notice.id)), "nor does its own id: a timer is never started for it");
        assert!(notices.waits());
        // What the shell tells of the same thing, in the same words, is the line itself: the button stays and no timer starts.
        assert!(notices.tell("Task cancelled. Its worktree is still there").is_none());
        assert_eq!(notices.shown().and_then(|notice| notice.action.clone()), Some(remove("/p/w")));
        assert!(notices.tell("Task cancelled.  Its worktree\nis still there").is_none(), "the same words are the same, whatever the blanks");
    }

    #[test]
    fn other_words_take_the_place_of_a_line_that_waits_and_its_button_goes_with_it() {
        let mut notices = Notices::default();
        notices.ask("Task cancelled. Its worktree is still there", remove("/p/w"));
        let timer = notices.tell("alpha was archived.").expect("a timer");
        assert_eq!(words_of(&notices), "alpha was archived.");
        assert!(!notices.waits());
        assert!(notices.press().is_none(), "the button is gone");
        assert!(notices.expire(timer.serial));
    }

    #[test]
    fn pressing_the_button_gives_its_action_once_and_ends_the_line() {
        let mut notices = Notices::default();
        notices.ask("Task cancelled. Its worktree is still there", remove("/p/w"));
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
        notices.ask("Task cancelled. Its worktree is still there", remove("/p/w"));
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
        assert!(notices.shown().is_some_and(|notice| notice.hold == Hold { on: true, due: true }));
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
        // Words are not held: they have nothing on them to reach for, and a line that waits does not go.
        let words = notices.say("Copied", false).expect("a timer");
        let id = id_of(&notices);
        assert!(notices.pointed(id, true).is_none());
        assert!(notices.shown().is_some_and(|notice| notice.hold == Hold::default()));
        assert!(notices.expire(words.serial), "words go by their time, a pointer on them or not");
        notices.ask("Task cancelled. Its worktree is still there", remove("/p/w"));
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
        let all = [remove("/p/w"), undo("claude:a"), branches, stop, keys];
        for action in &all {
            assert!(Action::PROBES.contains(&action.probe()), "{} is not in PROBES, and a stale box of it would stay in the registry", action.probe());
        }
        assert_eq!(Action::PROBES.len(), all.len(), "one name for each kind of button");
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
        // Words are not held: the pointer is nothing to them.
        notices.say("Copied", false).expect("a timer");
        let id = id_of(&notices);
        notices.pointed(id, true);
        assert_eq!(stretch(&notices), 0);
    }
}

#[cfg(all(test, feature = "offscreen"))]
mod window_tests {
    use super::*;
    use crate::workspace::popover_kit as kit;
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
                    let id = notice.id;
                    line(
                        notice,
                        Stand { area: self.area, rise: 0.0, place: crate::config::NoticePosition::default() },
                        kit::theme(),
                        move |_, _, _| pressed.set(pressed.get() + 1),
                        move |_, _, _| away.set(away.get() + 1),
                        cx.listener(move |stage, on: &bool, _, cx| {
                            stage.notices.pointed(id, *on);
                            cx.notify();
                        }),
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
                notices.ask("Task cancelled. Its worktree is still there", Action::RemoveWorktree(PathBuf::from("/p/w")));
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
                stage.notices.ask("Task cancelled. Its worktree is still there", Action::RemoveWorktree(PathBuf::from("/p/w")));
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
