//! Putting a session out of the lists for a while, from the Sessions list (`session_snooze` says what a snooze is and keeps the file): the line `Snooze…` of the menu of a row and its menu of
//! times, the line `Unsnooze`, the funnel's line `Snoozed` where the snoozed ones are found, the words at the end of a row, and what ends a snooze: its time (a timer that waits only while a
//! snooze is asleep, and every read of the marks), an agent that stops for the person, and the person opening, archiving or deleting the session.
//!
//! A snooze hides a ROW and nothing else. The session, its pane, its draft, where its Thread was scrolled to and the files of its folder are not touched, an agent is never stopped or started
//! by it (`stop_background_of` is the archive's and is not called here), and the marks (`session_marks`: archive, hidden, pin) are another file that this one never writes.

use super::session_rows::{Item, SessionDo, SessionMenu};
use super::session_stands::Posture;
use super::*;
use crate::session_snooze::{self as snooze, Refused, Snoozes, Stand, Whose, Why, Woken};
use crate::zone::Zone;

/// The longest the timer waits before it looks at the clock again: a Mac that slept through the moment, or a clock that was set, is found out within this.
const RECHECK_MS: i64 = 60_000;
/// How long past the moment the timer looks, so that the clock has passed it.
const SLACK_MS: i64 = 250;

/// The timer that brings a snooze back at its time: what it waits for, when it was set, and the task.
pub(super) struct Wake {
    due: i64,
    set: i64,
    _task: Task<()>,
}

/// The account that a session's file is kept under: the second part of its place in the store of accounts (`<store>/<agent>/<account>/..`). A file in the agent's own folders has none.
/// The place is read part by part, as a system reads it and not as text (`after_store`): a variable of the person's shell (`CLAUDE_CONFIG_DIR` and the others) names a folder in the person's own spelling, and on Windows one folder is `C:\x`, `c:\X` and `\\?\C:\x`.
/// The account is named as the file spells it, never in lowered letters, so that two names that differ in their letters stay two accounts where the system tells them apart. A place that cannot be told to be in the store has no account: a file is never given the name of another.
pub(super) fn account_in(store: &Path, file: &Path) -> Option<String> {
    let names = after_store(store, file)?;
    let [_agent, account, _inside, ..] = names.as_slice() else { return None };
    account.to_str().map(str::to_string)
}

/// What follows the store in the place of `file`, as names: the parts of `file` after the parts of `store`, each part of the store being matched with the part of the file at its place (`same_part`). `Path::strip_prefix` takes a name by its exact letters and `\\?\C:\` for another drive than `C:\`, which is not how Windows names a folder.
/// None where anything but a name follows: `..` leads somewhere that the text does not say.
/// The root of a share is the folder that the files of the share are in. `\\host\share` has a root part of its own, and `\\?\UNC\host\share` has none until a `\` follows the name of the share, so for a store that is the share by itself in the long spelling the root part of the file is left over, and it is no name: it is taken off here.
fn after_store<'a>(store: &Path, file: &'a Path) -> Option<Vec<&'a std::ffi::OsStr>> {
    use std::path::{Component, Prefix};
    let mut parts = file.components();
    let mut last = None;
    for own in store.components() {
        if !same_part(own, parts.next()?) {
            return None;
        }
        last = Some(own);
    }
    if matches!(last, Some(Component::Prefix(prefix)) if matches!(prefix.kind(), Prefix::VerbatimUNC(..))) && parts.clone().next() == Some(Component::RootDir) {
        parts.next();
    }
    parts.map(|part| if let Component::Normal(name) = part { Some(name) } else { None }).collect()
}

/// Whether two parts of a path stand for one place: a drive or a share is one with or without the `\\?\` that a path can begin with, a name is one in other letters on Windows (which keeps the letters of a name but does not tell them apart), and any other part is one only where it is equal.
fn same_part(a: std::path::Component<'_>, b: std::path::Component<'_>) -> bool {
    use std::path::Component::{Normal, Prefix};
    match (a, b) {
        (Prefix(a), Prefix(b)) => same_prefix(a.kind(), b.kind()),
        (Normal(a), Normal(b)) => same_name(a, b),
        (a, b) => a == b,
    }
}

/// Whether two names are the same: equal, or on Windows equal but for the case of their ASCII letters. A letter that is not ASCII is told apart by its case there as everywhere: the system's own table for the rest is not guessed at, and what is not told to be the same is not.
fn same_name(a: &std::ffi::OsStr, b: &std::ffi::OsStr) -> bool {
    a == b || (cfg!(windows) && a.to_str().zip(b.to_str()).is_some_and(|(a, b)| a.eq_ignore_ascii_case(b)))
}

/// Whether two prefixes of a path (`C:`, `\\?\C:`, `\\host\share`, `\\?\UNC\host\share`) are one drive or one share: the letter of a drive has no case, the names of a host and a share are `same_name`. A device (`\\.\C:`) or a volume (`\\?\Volume{..}`) is the same only as itself.
fn same_prefix(a: std::path::Prefix<'_>, b: std::path::Prefix<'_>) -> bool {
    use std::path::Prefix::{Disk, UNC, VerbatimDisk, VerbatimUNC};
    match (a, b) {
        (Disk(a) | VerbatimDisk(a), Disk(b) | VerbatimDisk(b)) => a.eq_ignore_ascii_case(&b),
        (UNC(host, share) | VerbatimUNC(host, share), UNC(other_host, other_share) | VerbatimUNC(other_host, other_share)) => same_name(host, other_host) && same_name(share, other_share),
        (a, b) => a == b,
    }
}

fn account_of(seen: &Seen, store: &Path) -> Option<String> {
    match seen {
        Seen::File(past) => account_in(store, past.file.as_deref()?),
        Seen::Said(_) => None,
    }
}

/// How a row stands to its snooze at `now`. Who a snooze belongs to is the Computer, the account, the folder and the session, and never a name (`session_snooze::Whose`): a title that
/// two Threads have, a name that two projects or two accounts have and an id that two Computers have each leave the others awake.
fn stand_of(snoozes: &Snoozes, machine: Option<&str>, store: &Path, item: &Item, seen: &Seen, now: i64) -> Stand {
    let account = account_of(seen, store);
    snoozes.stand(&Whose { computer: machine, account: account.as_deref(), project: &item.cwd, session: &item.key }, now)
}

/// What a snooze of a row is kept under, whole: the same four as `stand_of` asks with, so that a row and its snooze are told by one thing wherever they are met.
fn stored_of(machine: Option<&str>, store: &Path, item: &Item, seen: &Seen) -> String {
    let account = account_of(seen, store);
    Whose { computer: machine, account: account.as_deref(), project: &item.cwd, session: &item.key }.stored()
}

/// How each of the items stands to its snooze, by its place: none while nothing is snoozed, so that a list with no snooze is made as it always was.
pub(super) fn stands_of(snoozes: &Snoozes, machine: Option<&str>, store: &Path, rows: &[Seen], items: &[Item], now: i64) -> Vec<Stand> {
    if snoozes.is_empty() {
        return Vec::new();
    }
    items.iter().zip(rows).map(|(item, seen)| stand_of(snoozes, machine, store, item, seen, now)).collect()
}

impl Workspace {
    /// How a row stands to its snooze at `now`.
    fn sleep_of(&self, item: &Item, seen: &Seen, store: &Path, now: i64) -> Stand {
        stand_of(&self.files.card.snoozes, self.machine.as_deref(), store, item, seen, now)
    }

    /// How each of the items stands to its snooze, by its place (`stands_of`).
    pub(super) fn sleeps_of(&self, rows: &[Seen], items: &[Item]) -> Vec<Stand> {
        if self.files.card.snoozes.is_empty() {
            return Vec::new();
        }
        stands_of(&self.files.card.snoozes, self.machine.as_deref(), &crate::accounts::accounts_dir(), rows, items, snooze::now_ms())
    }

    /// What a row says at its end in the place of its time: until when it sleeps, or that its snooze ended (before its time, when the agent needed the person), with the age after it.
    pub(super) fn snooze_meta(&self, item: &Item, seen: &Seen, meta: String) -> String {
        if self.files.card.snoozes.is_empty() {
            return meta;
        }
        let now = snooze::now_ms();
        match self.sleep_of(item, seen, &crate::accounts::accounts_dir(), now) {
            Stand::Asleep { until: Some(until) } => tr_f!("Until {when}", when = snooze::when_words(until, now, &Zone::local())),
            Stand::Asleep { until: None } => snooze::Choice::Event.words().to_string(),
            Stand::Woke(_) if meta.is_empty() => tr!("Snooze ended").to_string(),
            Stand::Woke(_) => format!("{}{}{meta}", tr!("Snooze ended"), super::session_show::SEP),
            Stand::Awake => meta,
        }
    }

    /// The line of a row's menu for its snooze: `Unsnooze` where it sleeps, `Snooze…` otherwise (a row whose snooze ended is snoozed again by it).
    pub(super) fn snooze_line(&self, item: &Item, seen: &Seen) -> (String, String, SessionDo) {
        let asleep = !self.files.card.snoozes.is_empty() && matches!(self.sleep_of(item, seen, &crate::accounts::accounts_dir(), snooze::now_ms()), Stand::Asleep { .. });
        if asleep {
            (tr!("Unsnooze").to_string(), "unsnooze".to_string(), SessionDo::Unsnooze)
        } else {
            (tr!("Snooze\u{2026}").to_string(), "snooze".to_string(), SessionDo::Snooze)
        }
    }

    // ---- the menu of times ---------------------------------------------------------------------------------------------

    /// Opens the menu of times where the menu of the row was: each line is a way to choose when the session is back, with the time it comes to on the person's clock at its end, and the
    /// last has no time (`session_snooze::presets`).
    pub(super) fn open_snooze_menu(&mut self, item: Item, seen: Seen, at: gpui_kit::Point<gpui_kit::Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        let (theme, this) = (self.theme, cx.entity().downgrade());
        let (now, zone) = (snooze::now_ms(), Zone::local());
        let lines: Vec<(snooze::Choice, Option<i64>, Option<SharedString>)> =
            snooze::presets(now, &zone).into_iter().map(|preset| (preset.choice, preset.until, preset.until.map(|until| SharedString::from(snooze::when_words(until, now, &zone))))).collect();
        let popup = crate::controls::build_menu(window, cx, None, move |mut menu, _, _| {
            menu = menu.min_w(px(216.0));
            for (choice, until, note) in lines {
                let (this, item, seen) = (this.clone(), item.clone(), seen.clone());
                menu = menu.item(
                    crate::controls::menu_item(move |_, _| {
                        let look = controls::MenuLook { note: note.clone(), ..Default::default() };
                        probe::named(controls::menu_line(choice.words(), look, true, theme), move || choice.probe().to_string())
                    })
                    .on_click(move |_, window, cx| {
                        this.update(cx, |this, cx| this.snooze_session(&item, &seen, until, window, cx)).ok();
                    }),
                );
            }
            menu
        });
        self.remember_menu_return_focus(window, cx);
        let let_go = cx.subscribe_in(&popup, window, |this, _, _: &DismissEvent, window, cx| this.close_session_menu(window, cx));
        let focus = popup.focus_handle(cx);
        Self::focus_popup_menu_first_item(&focus, window, cx);
        let card = &mut self.files.card;
        card.menu_focus = Some(focus);
        card.menu = Some(SessionMenu { at: (f32::from(at.x), f32::from(at.y)), popup, _let_go: let_go });
        self.files_menu = None;
        cx.notify();
    }

    // ---- making and ending a snooze ------------------------------------------------------------------------------------

    /// Takes in what `snooze::edit` made of the file: the list is made again where it differs from what the window had.
    fn take_snoozes(&mut self, snoozes: Option<Snoozes>, cx: &mut Context<Self>) {
        let Some(all) = snoozes else { return };
        let card = &mut self.files.card;
        if card.snoozes != all {
            card.snoozes = all;
            card.marks_version = card.marks_version.wrapping_add(1);
            cx.notify();
        }
    }

    /// One change to the snoozes, made on what the file says now (another window may have written it) and written whole or not at all. It says what the change said, and none
    /// where the file could not be kept; where it was not written the person is told, and what the window has is what the file will say at its next read.
    fn change_snoozes<T>(&mut self, cx: &mut Context<Self>, change: impl FnOnce(&mut Snoozes) -> T) -> Option<T> {
        let edited = snooze::edit(&snooze::path(), change);
        self.take_snoozes(edited.snoozes, cx);
        if let Err(why) = edited.saved {
            cx.emit(WorkspaceEvent::Tell(tr_f!("The snooze could not be saved: {why}", why = crate::io_words::why(&why))));
        }
        edited.out
    }

    /// A line of the menu of times was chosen: the session is out of the lists until then (none: until its agent needs the person), and the line that says so has an Undo. A time that is no
    /// longer ahead (the menu stood open) is refused with a word and nothing is made.
    pub(super) fn snooze_session(&mut self, item: &Item, seen: &Seen, until: Option<i64>, window: &mut Window, cx: &mut Context<Self>) {
        self.files.card.menu = None;
        self.focus_current(window, cx);
        let now = snooze::now_ms();
        let account = account_of(seen, &crate::accounts::accounts_dir());
        let machine = self.machine.clone();
        let whose = Whose { computer: machine.as_deref(), account: account.as_deref(), project: &item.cwd, session: &item.key };
        let pressed = match self.change_snoozes(cx, |all| all.snooze_pressed(&whose, until, now)) {
            Some(Ok(pressed)) => pressed,
            Some(Err(Refused::Past)) => {
                cx.emit(WorkspaceEvent::Tell(tr!("That time has already passed").to_string()));
                return;
            }
            Some(Err(Refused::TooFar)) => {
                cx.emit(WorkspaceEvent::Tell(tr!("A snooze lasts a year at most").to_string()));
                return;
            }
            None => return,
        };
        let said = match until {
            Some(until) => tr_f!("Snoozed until {when}", when = snooze::when_words(until, now, &Zone::local())),
            None => tr!("Snoozed until it needs you").to_string(),
        };
        self.notice_offering(&said, notice::Action::UndoSnooze(pressed), cx);
        cx.emit(WorkspaceEvent::Tell(said));
        self.arm_snooze_timer(cx);
        cx.notify();
    }

    /// `Unsnooze`: the row is back in the list, and has no mark of having been away.
    pub(super) fn unsnooze_session(&mut self, item: &Item, seen: &Seen, cx: &mut Context<Self>) {
        let account = account_of(seen, &crate::accounts::accounts_dir());
        let machine = self.machine.clone();
        let whose = Whose { computer: machine.as_deref(), account: account.as_deref(), project: &item.cwd, session: &item.key };
        self.change_snoozes(cx, |all| all.forget(&whose));
        self.arm_snooze_timer(cx);
    }

    /// The Undo of the line that follows a snooze: the session stands as it did before that press (`Snoozes::undo`), and is in the list again where it was awake. It takes back that press for
    /// that session in that folder and nothing else, so another folder's snooze of an id that two share is left as it is.
    pub(in crate::workspace) fn undo_session_snooze(&mut self, pressed: &snooze::Pressed, cx: &mut Context<Self>) {
        self.change_snoozes(cx, |all| all.undo(pressed));
        self.arm_snooze_timer(cx);
    }

    /// Lets go of the snoozes of a session of this window's Computer, asleep or back: what opening it, archiving it and deleting it do (a session that is gone from its agent has
    /// nothing to come back to). It reads nothing where there is no file, so that a person who never snoozes has nothing written, locked or read for it.
    pub(in crate::workspace) fn forget_snooze_of(&mut self, machine: Option<String>, key: &str, cx: &mut Context<Self>) {
        if !snooze::path().exists() && self.files.card.snoozes.is_empty() {
            return;
        }
        self.change_snoozes(cx, |all| all.forget_session(machine.as_deref(), key));
        self.arm_snooze_timer(cx);
    }

    /// The snooze of a session is over because the person took the session up (`session_taken_up`), put it in the fold (`mark_all`) or had it deleted (`session_deleted`): it is no longer put away,
    /// and has no mark of having come back.
    pub(in crate::workspace) fn snooze_over(&mut self, key: &str, cx: &mut Context<Self>) {
        let machine = self.machine.clone();
        self.forget_snooze_of(machine, key, cx);
    }

    // ---- the time ------------------------------------------------------------------------------------------------------

    /// The one look at the snoozes that the clock has brought to their time: each that this window's list has is marked as back, once, on what the file says now, and the line that says which
    /// came back is said once. The timer calls it at the moment, every read of the marks calls it too (a window that was closed over the moment, or a Mac that slept through it, finds it
    /// there), and it asks the agent of nothing.
    pub(in crate::workspace) fn wake_snoozes(&mut self, cx: &mut Context<Self>) {
        self.files.card.snooze_wake = None;
        let now = snooze::now_ms();
        if self.files.card.snoozes.has_due(now) {
            // Only what this window's list has is marked back, and said: the mark is made once for every window, so a window that cannot name the session (it opened a moment ago and has read no
            // list, or it lists another folder) would use up the one line that tells it. What it leaves is marked and said by the first window that lists it; the row is back by the clock meanwhile.
            // The list has a snooze by the whole of what it is kept under (Computer, account, folder and session): an id that two folders share is two snoozes, and the window that lists one of
            // them leaves the other's, asleep or due, as it is.
            let listed = self.listed_snoozes();
            if self.files.card.snoozes.has_due_named(now, |stored| listed.contains_key(stored)) {
                let woken = self.change_snoozes(cx, |all| all.wake_due_named(now, |stored| listed.contains_key(stored))).unwrap_or_default();
                self.say_snoozes_back(&woken, &listed, cx);
            }
        }
        self.arm_snooze_timer(cx);
    }

    /// Sets the timer for the next snooze that comes to its time, to look again within a minute at the latest; none is set while no snooze is asleep.
    pub(in crate::workspace) fn arm_snooze_timer(&mut self, cx: &mut Context<Self>) {
        let now = snooze::now_ms();
        let card = &mut self.files.card;
        let Some(due) = card.snoozes.next_due(now) else {
            card.snooze_wake = None;
            return;
        };
        // What is set for this moment and is not older than a minute stays: a read of the marks every few seconds does not set it again each time.
        if card.snooze_wake.as_ref().is_some_and(|wake| wake.due == due && now.saturating_sub(wake.set) < RECHECK_MS) {
            return;
        }
        let wait = Duration::from_millis((due.saturating_sub(now).clamp(0, RECHECK_MS) + SLACK_MS) as u64);
        let task = cx.spawn(async move |this, cx| {
            cx.background_executor().timer(wait).await;
            let _ = this.update(cx, |this, cx| this.wake_snoozes(cx));
        });
        card.snooze_wake = Some(Wake { due, set: now, _task: task });
    }

    /// What the window says when snoozes came back at their time: the session where one did, how many where more. What the list does not have is not woken here (`wake_snoozes`), so every one
    /// that is said has its name, and a name is the one of the row of that folder (`listed`), never of a row of another folder that has the same id.
    fn say_snoozes_back(&mut self, woken: &[Woken], listed: &std::collections::HashMap<String, String>, cx: &mut Context<Self>) {
        let titles: Vec<&String> = woken.iter().filter_map(|woken| listed.get(woken.stored())).collect();
        let said = match titles.as_slice() {
            [] => return,
            [title] => tr_f!("Back from snooze: {title}", title = (*title).clone()),
            many => tr_n!(many.len(), "{n} snoozed Thread is back", "{n} snoozed Threads are back"),
        };
        cx.emit(WorkspaceEvent::Tell(said));
    }

    /// The rows that the list has read, each by what a snooze of it is kept under (`stored_of`) and with what it is called: what a window can name, and say. The same id in two folders is two
    /// of them. Empty while the list has not been read.
    fn listed_snoozes(&self) -> std::collections::HashMap<String, String> {
        let store = crate::accounts::accounts_dir();
        let cache = self.files.card.sessions_cache.borrow();
        let Some(cache) = cache.as_ref() else { return std::collections::HashMap::new() };
        cache
            .items
            .iter()
            .zip(cache.rows.iter())
            .map(|(item, seen)| (stored_of(self.machine.as_deref(), &store, item, seen), self.session_given(&item.key).unwrap_or_else(|| item.title.clone())))
            .collect()
    }

    /// What the state of the agent of a pane says to a snooze of its session: that it stopped for the person (a question, a permission), or on an error, ends it, once, on what the file says now. Nothing
    /// else does (an agent at work, a finished turn), and a pane whose agent has not said its session has none to wake. Called when the state CHANGED, so that a question that was there when the
    /// snooze was made (the person snoozed it to be asked later) is not news (`Snoozes::wake_early_session`).
    pub(in crate::workspace) fn snooze_pane_news(&mut self, id: PaneId, state: crate::wire::AgentState, cx: &mut Context<Self>) {
        let why = match state {
            crate::wire::AgentState::Waiting => Why::Asked,
            crate::wire::AgentState::Error => Why::Failed,
            crate::wire::AgentState::Working | crate::wire::AgentState::Done => return,
        };
        // No file is no snooze: nothing is locked or read for a person who never snoozes.
        if !snooze::path().exists() {
            return;
        }
        let Some(key) = self.pane_session_key(id, cx) else { return };
        let (machine, now) = (self.machine.clone(), snooze::now_ms());
        self.change_snoozes(cx, |all| all.wake_early_session(machine.as_deref(), &key, why, now, now));
        self.arm_snooze_timer(cx);
    }

    // ---- for the scripted runs -----------------------------------------------------------------------------------------

    /// One word before a row in the dump of the list: `snoozed ` for a session that sleeps and `woke ` for one that came back and was not opened.
    pub(super) fn snooze_dump_word(&self, item: &Item, seen: &Seen) -> &'static str {
        if self.files.card.snoozes.is_empty() {
            return "";
        }
        match self.sleep_of(item, seen, &crate::accounts::accounts_dir(), snooze::now_ms()) {
            Stand::Asleep { .. } => "snoozed ",
            Stand::Woke(_) => "woke ",
            Stand::Awake => "",
        }
    }

    /// A line of the dump of the list for the snoozes, said only where some are kept, so that every other report is what it was: how many sleep (the count of the funnel's line), how many are
    /// back and not looked at, and whether the sleeping ones are listed.
    pub(super) fn snoozes_describe(&self, cached: &super::session_rows::SessionsCache, filter: &super::session_rows::Filter, out: &mut String) {
        if self.files.card.snoozes.is_empty() {
            return;
        }
        let (store, now) = (crate::accounts::accounts_dir(), snooze::now_ms());
        let back = cached.items.iter().zip(cached.rows.iter()).filter(|(item, seen)| matches!(self.sleep_of(item, seen, &store, now), Stand::Woke(_))).count();
        out.push_str(&format!(
            "sessions snoozed: {} asleep, {} back, {}\n",
            cached.arranged.snoozed,
            back,
            if filter.states.contains(&Posture::Snoozed) { "listed" } else { "hidden" }
        ));
    }
}
