//! The group `Changed in the last turn` of the Changes side. A Thread keeps a checkpoint at the start and at the end of each turn
//! (`checkpoint`), and the files that a turn changed are the difference of the two (`chat_checkpoint::changed_files`). Here is which
//! turn that is, when it is read, and how the list is cut into sections with it: the files of the turn that are still to stage come
//! out of Changes and Untracked and stand first after what is in conflict.
//!
//! Only a Thread has such a turn. A Terminal agent keeps no checkpoints unless it is asked to, a computer that is not this one keeps
//! them over there (the same reason that undo is local only), and a Thread that has none, or whose last turn changed nothing, has
//! none: for all of these the list has no group and no empty heading.

use super::session_rows::SessionMenu;
use super::ship_view::visible_group_rows;
use super::*;
use crate::chat_checkpoint::{self, Turn};
use crate::checkpoint;
use crate::workspace::ship::{Group, Row};
use std::cell::OnceCell;
use std::collections::HashSet;
use crate::design::{Form, Lit, Shaped};

/// A stretch of the list under one heading: a group of git, or the files that the last turn of a Thread changed, which are taken out
/// of the groups that are not staged.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::workspace) enum Section {
    Group(Group),
    /// What the last turn of the Thread changed and is not yet in the next commit.
    Turn,
}

#[cfg(test)]
thread_local! {
    /// How many looks `in_turn` made, for a test to count (`tests`): at the files of the turn, or at the folders that they are in, to say whether a row that is a folder is the turn's.
    pub(super) static FOLDER_LOOKS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    /// How many files of the turn were given by a walk over them (`walked::Files::walk`), for a test to count where a walk is really made (`walks_tests`).
    pub(super) static FILE_WALKS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// The paths of the files of the turn, which are walked only through `Files::walk`: the slice is private to this module, so no line of the file outside it can walk them another way, and a test counts
/// every file that a walk gives (`FILE_WALKS`), whoever walks (b3012: the counter that two lines raised could not see a walk that another line made).
mod walked {
    #[derive(Clone, Copy)]
    pub(super) struct Files<'a>(&'a [String]);

    impl<'a> Files<'a> {
        pub(super) fn of(paths: &'a [String]) -> Self {
            Files(paths)
        }

        /// The files, one after the other, each counted in a test.
        #[cfg(test)]
        pub(super) fn walk(self) -> impl Iterator<Item = &'a String> {
            self.0.iter().inspect(|_| super::FILE_WALKS.with(|walks| walks.set(walks.get() + 1)))
        }

        /// The files, one after the other.
        #[cfg(not(test))]
        pub(super) fn walk(self) -> impl Iterator<Item = &'a String> {
            self.0.iter()
        }
    }
}
use walked::Files;

/// The folders that the files of the turn are in, each as a row of git that is a folder is written (`a/b/c.rs` is in `a/` and in `a/b/`). The list is made again at every frame
/// that it is in sight, and a turn can have made thousands of folders and files: a row that is a folder is looked up here, and not asked of each file of the turn one after the other.
fn folders_of(all: Files<'_>) -> HashSet<&str> {
    let mut folders = HashSet::new();
    for file in all.walk() {
        // From the deepest folder up: one that is held already was put in with all the folders above it, so the walk ends there.
        for (at, _) in file.rmatch_indices('/') {
            #[cfg(test)]
            FOLDER_LOOKS.with(|looks| looks.set(looks.get() + 1));
            if !folders.insert(&file[..=at]) {
                break;
            }
        }
    }
    folders
}

/// Whether `path`, a row of the list, is one of the files of the turn. A folder that git lists as one row (it is all new) is one when any
/// file of the turn is in it: `folders` is made (`folders_of`) when the first row that is a folder asks.
fn in_turn<'a>(path: &str, files: &HashSet<&str>, folders: &OnceCell<HashSet<&'a str>>, all: Files<'a>) -> bool {
    files.contains(path)
        || (path.ends_with('/') && {
            let folders = folders.get_or_init(|| folders_of(all));
            #[cfg(test)]
            FOLDER_LOOKS.with(|looks| looks.set(looks.get() + 1));
            folders.contains(path)
        })
}

/// The list as it is drawn: the sections in their order, each with the places in `rows` of its files. The rows keep their own group,
/// because what ticking, discarding or opening a file does belongs to the group of the row and not to where the list stands it. A
/// file of the turn is in the section of the turn when it is changed and not staged, or new; one that is in conflict, or staged
/// (it is in the next commit already, and `Staged` says so), stays in its group, and a file that is staged in part has its unstaged part
/// in the section of the turn. With no turn the sections are the groups.
pub(in crate::workspace) fn sections(rows: &[Row], turn: &[String]) -> Vec<(Section, Vec<usize>)> {
    let turn = Files::of(turn);
    let named: HashSet<&str> = turn.walk().map(String::as_str).collect();
    let folders: OnceCell<HashSet<&str>> = OnceCell::new();
    let of_turn = |row: &Row| matches!(row.group, Group::Changes | Group::Untracked) && row.file.conflict.is_none() && in_turn(&row.file.path, &named, &folders, turn);
    let order = [Section::Group(Group::Conflicts), Section::Turn, Section::Group(Group::Staged), Section::Group(Group::Changes), Section::Group(Group::Untracked)];
    order
        .into_iter()
        .filter_map(|section| {
            let here: Vec<usize> = rows
                .iter()
                .enumerate()
                .filter(|(_, row)| match section {
                    Section::Turn => of_turn(row),
                    Section::Group(group) => row.group == group && !of_turn(row),
                })
                .map(|(place, _)| place)
                .collect();
            (!here.is_empty()).then_some((section, here))
        })
        .collect()
}

/// The files that `Stage all` puts in the next commit when the section of the turn has the button: the files shown in that section
/// (their unstaged part), and none of the files in conflict, in `Staged` or in `Other changes`. `None` when the section of the turn is
/// not shown, so `Stage all` sits on the changed or the new files and stages all of them as before.
pub(in crate::workspace) fn stage_paths(rows: &[Row], turn: &[String]) -> Option<Vec<String>> {
    sections(rows, turn)
        .into_iter()
        .find_map(|(section, places)| (section == Section::Turn).then(|| places.into_iter().flat_map(|place| rows[place].file.here()).collect()))
}

/// What the group knows: the turn that its files were read for, and the read that goes on.
#[derive(Default)]
pub(in crate::workspace) struct TurnGroup {
    /// The turn that `paths` are of, and what it changed by path from the top of the project.
    of: Option<(Turn, Vec<String>)>,
    /// The turn that is being read now, and the read.
    reading: Option<(Turn, Task<()>)>,
    /// The Thread that ended a turn that changed files last, and that turn: what the group is of when the pane in front has none.
    last: Option<(PaneId, Turn)>,
    /// The last turn that each Thread was seen to have, so that a Thread that goes on saying words is not the one that ended last.
    seen: HashMap<PaneId, Turn>,
    /// The turns that the picker offers for the Thread in front.
    listing: Option<Listing>,
    /// The older turn that each Thread was left on, so that a Thread that is gone from and come back to is found as it was. It lives as long
    /// as the window does and is not in `State`: a turn is a thing of one run of a Thread.
    picked: HashMap<PaneId, u32>,
    /// The older turn that is shown in place of the groups of git.
    past: Option<Past>,
}

/// The turns of one Thread that the picker offers, and what they were read for.
struct Listing {
    pane: PaneId,
    /// The newest turn the Thread had when it was asked (its scope and number): a Thread that ends another turn is asked again.
    newest: (String, u32),
    /// The turns, newest first, as git has said which of them are still there. The last answer stays while a new one is read, so that the
    /// picker does not go and come back at each turn.
    kept: Vec<turn_pick::Kept>,
    _reading: Task<()>,
}

/// An older turn that the person is looking at, and what was read of it.
struct Past {
    turn: Turn,
    state: PastState,
}

enum PastState {
    /// The read goes on; the task is held so that it is not stopped, and nothing reads it.
    Reading { _task: Task<()> },
    Read(turn_pick::Read),
    Said(String),
}

/// How tall the line of the picker is.
pub(in crate::workspace) const PICKER_H: f32 = 30.0;
/// How tall the note under it is, when an older turn is shown.
const NOTE_H: f32 = 24.0;

/// What the list of changes draws of the turns of the Thread in front (`Workspace::turn_list`).
pub(in crate::workspace) struct Turns {
    /// The picker and, under an older turn, its note and its rows.
    pub(in crate::workspace) parts: Vec<gpui_kit::AnyElement>,
    /// How tall `parts` are, so that the rows of git that follow are placed by it.
    pub(in crate::workspace) height: f32,
    /// An older turn is shown: the groups of git are not drawn under it.
    pub(in crate::workspace) past: bool,
    /// How many rows of the older turn were built (the rows that are not in view are not).
    pub(in crate::workspace) built: usize,
}

/// What a turn did to a file, as the mark of a row and of the head of the change.
pub(in crate::workspace) fn mark_of(kind: checkpoint::ChangeKind) -> files::Mark {
    match kind {
        checkpoint::ChangeKind::Added => files::Mark::Added,
        checkpoint::ChangeKind::Deleted => files::Mark::Deleted,
        checkpoint::ChangeKind::Renamed => files::Mark::Renamed,
        checkpoint::ChangeKind::Modified | checkpoint::ChangeKind::TypeChanged => files::Mark::Modified,
    }
}

/// Whether a turn is in the project that is shown: the Thread may have been begun in a folder inside it, or in the folder that it is in.
fn in_project(turn: &Turn, root: &Path) -> bool {
    turn.root.starts_with(root) || root.starts_with(&turn.root)
}

impl Workspace {
    /// The conversation in a pane changed: when it ended a turn that changed files, this Thread is the one that ended one last.
    pub(in crate::workspace) fn turn_noted(&mut self, pane: PaneId, cx: &mut Context<Self>) {
        let kept = self.panes.get(&pane).and_then(|held| held.terminal.read(cx).chat()?.items.memo(crate::chat::filed_rows::LAST_KEPT, chat_checkpoint::last_kept)).map(|(_, turn)| turn);
        let group = &mut self.files.card.turn;
        let Some(turn) = kept else { return };
        if group.seen.get(&pane) == Some(&turn) {
            return;
        }
        group.seen.retain(|id, _| self.panes.contains_key(id));
        group.seen.insert(pane, turn.clone());
        group.last = Some((pane, turn));
    }

    /// The turn that the group is of now: the last kept turn of the Thread in front, when it is in the project that is shown; else that of
    /// the Thread that ended a turn last, when it is in it. Nothing for a window that is on another computer: its checkpoints are over
    /// there and this computer's git would read other files.
    fn turn_wanted(&self, root: &Path, cx: &gpui_kit::App) -> Option<Turn> {
        if self.machine.is_some() {
            return None;
        }
        let kept = |pane: PaneId| {
            let log = self.panes.get(&pane)?.terminal.read(cx).chat()?;
            // Asked at every frame of the panel, and of a Thread that may lie in its file: the answer kept with the rows is the one (`turn_noted`).
            let (_, turn) = log.items.memo(crate::chat::filed_rows::LAST_KEPT, chat_checkpoint::last_kept)?;
            in_project(&turn, root).then_some(turn)
        };
        let front = self.tabs.get(self.active).map(|tab| tab.focused);
        front.and_then(kept).or_else(|| self.files.card.turn.last.as_ref().and_then(|(pane, _)| kept(*pane)))
    }

    /// Keeps the group on the turn that it is of now: the files of a turn are read when it is another one (a turn ended, or another
    /// Thread is in front), out of the way of the window, and let go of when there is no turn. Called with every frame of the panel; it
    /// does something only when something is different.
    pub(in crate::workspace) fn turn_follow(&mut self, root: &Path, cx: &mut Context<Self>) {
        self.turn_pick_follow(root, cx);
        let wanted = self.turn_wanted(root, cx);
        let group = &mut self.files.card.turn;
        let Some(turn) = wanted else {
            let (was_read, was_reading) = (group.of.take().is_some(), group.reading.take().is_some());
            if was_read || was_reading {
                cx.notify();
            }
            return;
        };
        if group.of.as_ref().is_some_and(|(of, _)| *of == turn) || group.reading.as_ref().is_some_and(|(reading, _)| *reading == turn) {
            return;
        }
        let asked = turn.clone();
        let task = cx.spawn(async move |this, cx| {
            let to_read = asked.clone();
            let read = cx.background_executor().spawn(async move { chat_checkpoint::changed_files(&to_read) }).await;
            let _ = this.update(cx, |this, cx| {
                let group = &mut this.files.card.turn;
                // Another turn was asked for while this one was read: its answer is the one that counts.
                if group.reading.as_ref().is_none_or(|(reading, _)| *reading != asked) {
                    return;
                }
                group.reading = None;
                let paths = read.unwrap_or_else(|why| {
                    log::info!("the files of the last turn are not shown as a group: {why}");
                    Vec::new()
                });
                group.of = Some((asked, paths));
                cx.notify();
            });
        });
        group.reading = Some((turn, task));
    }

    /// What the last turn of the Thread changed, for the project at `root`: nothing when there is no such turn, or it is of another
    /// project than the one that is shown.
    pub(in crate::workspace) fn turn_paths(&self, root: &Path) -> &[String] {
        match &self.files.card.turn.of {
            Some((turn, paths)) if self.machine.is_none() && in_project(turn, root) => paths,
            _ => &[],
        }
    }
}

impl Workspace {
    // ---- the picker: the turns of the Thread in front, and an older one looked at --------------------------------------------

    /// The Thread in front and its newest turn, when it has one that was kept in the project that is shown. Nothing for a window that is on
    /// another computer: its checkpoints are over there.
    fn turn_front(&self, root: &Path, cx: &gpui_kit::App) -> Option<(PaneId, (String, u32))> {
        if self.machine.is_some() {
            return None;
        }
        let pane = self.tabs.get(self.active)?.focused;
        let log = self.panes.get(&pane)?.terminal.read(cx).chat()?;
        let (_, newest) = turn_pick::latest(&log.items)?;
        in_project(&newest, root).then_some((pane, (newest.scope, newest.n)))
    }

    /// Keeps the picker on the Thread in front: which of its turns were kept, and the files of the older turn that was picked. Called with
    /// every frame of the panel, ahead of `turn_follow`; it does something only when something is different.
    fn turn_pick_follow(&mut self, root: &Path, cx: &mut Context<Self>) {
        let front = self.turn_front(root, cx);
        let live: HashSet<PaneId> = self.panes.keys().copied().collect();
        self.files.card.turn.picked.retain(|id, _| live.contains(id));
        let Some((pane, newest)) = front else {
            let group = &mut self.files.card.turn;
            let listed = group.listing.take().is_some();
            let past = group.past.take().is_some();
            if listed || past {
                cx.notify();
            }
            return;
        };
        if self.files.card.turn.listing.as_ref().is_none_or(|listing| listing.pane != pane || listing.newest != newest) {
            let told = self.panes.get(&pane).and_then(|held| held.terminal.read(cx).chat().map(|log| turn_pick::told(&log.items))).unwrap_or_default();
            let group = &mut self.files.card.turn;
            let before = group.listing.take().filter(|listing| listing.pane == pane).map(|listing| listing.kept).unwrap_or_default();
            let asked = newest.clone();
            let task = cx.spawn(async move |this, cx| {
                let dated = cx.background_executor().spawn(async move { turn_pick::dated(told) }).await;
                let _ = this.update(cx, |this, cx| {
                    if let Some(listing) = this.files.card.turn.listing.as_mut().filter(|listing| listing.pane == pane && listing.newest == asked) {
                        listing.kept = dated;
                        cx.notify();
                    }
                });
            });
            group.listing = Some(Listing { pane, newest, kept: before, _reading: task });
        }
        let group = &mut self.files.card.turn;
        let wanted = group.listing.as_ref().and_then(|listing| turn_pick::looking(&listing.kept, group.picked.get(&pane).copied())).map(|one| one.turn.clone());
        let Some(turn) = wanted else {
            if group.past.take().is_some() {
                cx.notify();
            }
            return;
        };
        if group.past.as_ref().is_some_and(|past| past.turn == turn) {
            return;
        }
        let asked = turn.clone();
        let task = cx.spawn(async move |this, cx| {
            let to_read = asked.clone();
            let read = cx.background_executor().spawn(async move { turn_pick::read(&to_read) }).await;
            let _ = this.update(cx, |this, cx| {
                let group = &mut this.files.card.turn;
                // Another turn was asked for while this one was read: its answer is the one that counts.
                if group.past.as_ref().is_none_or(|past| past.turn != asked) {
                    return;
                }
                let state = match read {
                    Ok(read) => PastState::Read(read),
                    Err(why) => PastState::Said(why),
                };
                group.past = Some(Past { turn: asked, state });
                cx.notify();
            });
        });
        group.past = Some(Past { turn, state: PastState::Reading { _task: task } });
        cx.notify();
    }

    /// The person picked turn `n` of the Thread in front, with an arrow or in the menu. The newest turn is no pick: the list is of the last
    /// turn as it always was. A change that is looked at is put away, for it is of the turn that was left.
    pub(in crate::workspace) fn turn_pick(&mut self, n: u32, window: &mut Window, cx: &mut Context<Self>) {
        let Some(pane) = self.tabs.get(self.active).map(|tab| tab.focused) else { return };
        let group = &mut self.files.card.turn;
        let newest = group.listing.as_ref().filter(|listing| listing.pane == pane).and_then(|listing| listing.kept.first()).map(|one| one.turn.n);
        let Some(newest) = newest else { return };
        if n == newest {
            group.picked.remove(&pane);
        } else {
            group.picked.insert(pane, n);
        }
        if self.files.card.peek.is_some() {
            self.close_peek(window, cx);
        }
        cx.notify();
    }

    /// Whether the list shows an older turn in place of the groups of git.
    pub(in crate::workspace) fn turn_past_shown(&self) -> bool {
        self.machine.is_none() && self.files.card.turn.past.is_some()
    }

    /// What the picker says of itself, in words, for the scripted runs: the turn that the list is of, the turns that were kept (newest
    /// first), and under an older turn what it read, a letter for each file as `ship turn:` has them. No line where there is no picker.
    pub(in crate::workspace) fn turn_describe(&self, out: &mut String) {
        let Some(pane) = self.tabs.get(self.active).map(|tab| tab.focused).filter(|_| self.machine.is_none()) else { return };
        let group = &self.files.card.turn;
        let Some(listing) = group.listing.as_ref().filter(|listing| listing.pane == pane && turn_pick::shown(&listing.kept)) else { return };
        let newest = listing.kept.first().map_or(0, |one| one.turn.n);
        let looked = turn_pick::looking(&listing.kept, group.picked.get(&pane).copied());
        let order: Vec<String> = listing.kept.iter().map(|one| one.turn.n.to_string()).collect();
        let mut line = format!("ship turns: {}, kept {}", turn_pick::label(looked.map_or(newest, |one| one.turn.n), newest), order.join(" "));
        if let Some(one) = looked {
            match group.past.as_ref().filter(|past| past.turn == one.turn).map(|past| &past.state) {
                Some(PastState::Read(read)) if read.files.is_empty() => line.push_str(", read only: no file"),
                Some(PastState::Read(read)) => {
                    let told: Vec<String> = read.files.iter().map(|file| format!("{} {}", file.change.path, mark_of(file.change.kind).letter())).collect();
                    line.push_str(&format!(", read only: {}", told.join(", ")));
                }
                Some(PastState::Said(why)) => line.push_str(&format!(", read only: {why}")),
                _ => line.push_str(", read only: reading"),
            }
        }
        line.push('\n');
        out.push_str(&line);
    }

    /// The files of the older turn `number`, in the order of its rows, when that turn is the one that was read: what `[` and `]` walk when a file
    /// of the turn is looked at in the panel (`Workspace::peek_neighbour`).
    pub(in crate::workspace) fn turn_files(&self, number: u32) -> Option<&[turn_pick::TurnFile]> {
        match self.files.card.turn.past.as_ref()? {
            Past { turn, state: PastState::Read(read) } if turn.n == number => Some(&read.files),
            _ => None,
        }
    }

    /// The job that reads the diff of one file of the older turn `number`, for the change that is looked at in the panel.
    pub(in crate::workspace) fn turn_patcher(&self, number: u32, file: &turn_pick::TurnFile) -> Option<impl FnOnce() -> Result<String, String> + std::marker::Send + 'static> {
        match self.files.card.turn.past.as_ref()? {
            Past { turn, state: PastState::Read(read) } if turn.n == number => Some(read.patcher(file)),
            _ => None,
        }
    }

    /// What the list of changes draws of the turns of the Thread in front: the picker, and under an older turn its note and its files.
    /// Those are not rows of git: they take no tick and no Discard, for a turn that is over is read only. `begins` is how far down the
    /// list this stands, for the rows that are not in view are not built.
    pub(in crate::workspace) fn turn_list(&self, begins: f32, width: f32, window: &Window, cx: &mut Context<Self>) -> Option<Turns> {
        // The checkpoints of a window on another computer are over there (`turn_front`): what was read before it was is not shown.
        if self.machine.is_some() {
            return None;
        }
        let pane = self.tabs.get(self.active)?.focused;
        let group = &self.files.card.turn;
        let listing = group.listing.as_ref().filter(|listing| listing.pane == pane && turn_pick::shown(&listing.kept))?;
        let kept = &listing.kept;
        let newest = kept.first()?.turn.n;
        let looked = turn_pick::looking(kept, group.picked.get(&pane).copied());
        let mut parts = vec![self.turn_picker_line(kept, looked.map(|one| one.turn.n), window, cx)];
        let mut height = PICKER_H;
        let Some(one) = looked else { return Some(Turns { parts, height, past: false, built: 0 }) };
        let theme = self.theme;
        parts.push(
            probe::named(
                div()
                    .flex_none()
                    .h(px(NOTE_H))
                    .px(px(design::SM))
                    .flex()
                    .items_center()
                    .text_size(px(11.5))
                    .text_color(theme.text_dim)
                    .child(SharedString::from(tr_f!("{turn}: read only", turn = turn_pick::label(one.turn.n, newest)))),
                || "turn-note".to_string(),
            )
            .into_any_element(),
        );
        height += NOTE_H;
        let mut built = 0;
        match group.past.as_ref().filter(|past| past.turn == one.turn).map(|past| &past.state) {
            Some(PastState::Read(read)) if read.files.is_empty() => parts.push(said(tr!("This turn changed no file."), theme).into_any_element()),
            Some(PastState::Read(read)) => {
                let row_h = calm::change_row_height();
                let shown = read.files.len().min(MOST_LISTED);
                // The rows that are in view, and a little more, are built; the others are the room that they take.
                let scroll_top = (-f32::from(self.files.card.scroll_changes.offset().y)).max(0.0);
                let bound_h = f32::from(self.files.card.scroll_changes.bounds().size.height);
                let viewport_h = if bound_h > 0.0 { bound_h } else { f32::from(window.viewport_size().height).max(400.0) };
                let (top, bottom) = ((scroll_top - 2.0 * row_h).max(0.0), scroll_top + viewport_h + 2.0 * row_h);
                let rows_begin = begins + height;
                let (first, last) = visible_group_rows(top - rows_begin, bottom - rows_begin, row_h, shown);
                if first > 0 {
                    parts.push(div().h(px(first as f32 * row_h)).flex_none().into_any_element());
                }
                let picked = self.files.card.peek.as_ref().filter(|peek| peek.turn == Some(one.turn.n)).map(|peek| peek.path.as_str());
                for (at, file) in read.files[first..last].iter().enumerate() {
                    built += 1;
                    parts.push(self.turn_file_row(first + at, file, one.turn.n, picked == Some(file.change.path.as_str()), width, cx));
                }
                if last < shown {
                    parts.push(div().h(px((shown - last) as f32 * row_h)).flex_none().into_any_element());
                }
                if read.files.len() > MOST_LISTED {
                    parts.push(said(tr_f!("and {more} more: the list is cut here", more = diff::thousands(read.files.len() - MOST_LISTED)), theme).into_any_element());
                }
            }
            Some(PastState::Said(why)) => parts.push(said(why.clone(), theme).into_any_element()),
            _ => parts.push(said(tr!("Reading\u{2026}"), theme).into_any_element()),
        }
        Some(Turns { parts, height, past: true, built })
    }

    /// The line of the picker: `Turn 3 of 7` that opens the menu of the turns, and the two arrows that go to the turn before and after it.
    /// `picked` is the older turn that the list is of, none for the newest.
    fn turn_picker_line(&self, kept: &[turn_pick::Kept], picked: Option<u32>, window: &Window, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let newest = kept.first().map_or(0, |one| one.turn.n);
        let label = turn_pick::label(picked.unwrap_or(newest), newest);
        let arrow = |id: &'static str, icon: &'static str, tip: &'static str, to: Option<u32>, cx: &mut Context<Self>| -> gpui_kit::AnyElement {
            let button = probe::named(
                widgets::round_button(id, icon, theme, 22.0)
                    .tooltip(widgets::tip(tip, None, None, theme))
                    .when(to.is_none(), |button| button.opacity(controls::DISABLED).cursor_default())
                    .when(to.is_some(), |button| {
                        button.on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                            if let Some(n) = to {
                                this.turn_pick(n, window, cx);
                            }
                        }))
                    }),
                move || id.to_string(),
            );
            match to {
                None => button.into_any_element(),
                Some(n) => self.card_stop(id, button, Form::Press.corner(), window, cx, move |this, window, cx| this.turn_pick(n, window, cx)).flex_none().into_any_element(),
            }
        };
        let older = arrow("turn-picker-older", assets::ARROW_LEFT, tr!("The turn before"), turn_pick::step(kept, picked, true), cx);
        let newer = arrow("turn-picker-newer", assets::ARROW_RIGHT, tr!("The turn after"), turn_pick::step(kept, picked, false), cx);
        let menu = self.card_stop(
            "turn-picker",
            probe::named(
                div()
                    .id("turn-picker")
                    .h(px(24.0))
                    .px(px(design::SM))
                    .flex()
                    .items_center()
                    .gap(px(design::XS))
                    .shaped(Form::Chip)
                    .cursor_pointer()
                    .lit_shaped(&theme, Lit::Row)
                    .text_size(px(12.0))
                    .font_weight(gpui_kit::FontWeight::MEDIUM)
                    .text_color(theme.text_dim)
                    .tooltip(widgets::tip(tr!("The turns of this Thread"), Some(tr!("Each is what the agent did for one message")), None, theme))
                    .child(SharedString::from(label))
                    .child(glyph(assets::CHEVRON_DOWN, controls::ICON_SMALL, theme.text_faint))
                    .on_click(cx.listener(|this, event: &ClickEvent, window, cx| this.open_turn_menu(event.position(), window, cx))),
                || "turn-picker".to_string(),
            ),
            Form::Chip.corner(),
            window,
            cx,
            |this, window, cx| this.open_turn_menu(window.mouse_position(), window, cx),
        );
        probe::named(
            div().flex_none().h(px(PICKER_H)).px(px(design::XS)).flex().items_center().gap(px(design::XS)).child(menu.flex_none()).child(div().flex_1()).child(older).child(newer),
            || "turn-picker-line".to_string(),
        )
        .into_any_element()
    }

    /// One file of an older turn: how the turn changed it (a quiet coloured letter), its name, and what it came to, as the rows of git draw
    /// them, with nothing to tick and nothing to throw away. A click looks at what the turn did to the file.
    fn turn_file_row(&self, ix: usize, file: &turn_pick::TurnFile, number: u32, picked: bool, width: f32, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let kind = file.change.kind;
        let tint = match kind {
            checkpoint::ChangeKind::Deleted => theme.diff_del(),
            checkpoint::ChangeKind::Added => theme.diff_add(),
            checkpoint::ChangeKind::Renamed => theme.text_dim,
            checkpoint::ChangeKind::Modified | checkpoint::ChangeKind::TypeChanged => theme.warn,
        };
        let (folders, name) = match file.change.path.rsplit_once('/') {
            Some((folders, name)) => (format!("{folders}/"), name.to_string()),
            None => (String::new(), file.change.path.clone()),
        };
        let spent = 100.0 + name.chars().count() as f32 * 6.6 + if file.count.is_some() { 44.0 } else { 0.0 };
        let room = ((width - spent) / 5.6).max(8.0) as usize;
        // A file that was moved says where it was, in the place of the folders.
        let aside = match &file.change.from {
            Some(from) => middle(&tr_f!("from {from}", from = from), room),
            None => middle(&folders, room),
        };
        let line = calm::list_row(("turn-file", ix), calm::change_row_height(), theme).gap(px(design::SM));
        let line = if picked { picked_row(line, theme) } else { line };
        let clicked = file.clone();
        probe::named(
            line.child(
                div()
                    .id(("turn-letter", ix))
                    .w(px(12.0))
                    .flex_none()
                    .flex()
                    .justify_center()
                    .text_size(px(11.0))
                    .font_weight(gpui_kit::FontWeight::MEDIUM)
                    .text_color(tint)
                    .tooltip(widgets::tip_of(kind.word().to_string(), None, theme))
                    .child(mark_of(kind).letter().to_string()),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .items_baseline()
                    .gap(px(design::XS))
                    .child(
                        div()
                            .flex_none()
                            .max_w_full()
                            .truncate()
                            .text_size(px(13.0))
                            .text_color(theme.text)
                            .when(kind == checkpoint::ChangeKind::Deleted, |name| name.line_through())
                            .child(SharedString::from(name)),
                    )
                    .when(!aside.is_empty(), |line| {
                        line.child(div().min_w_0().truncate().text_size(px(11.0)).text_color(theme.text_faint).child(SharedString::from(aside)))
                    }),
            )
            .children(counts_text(file.count.as_ref(), theme))
            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| this.card_peek_past(number, clicked.clone(), window, cx))),
            move || format!("turn-file-{ix}"),
        )
        .into_any_element()
    }

    /// Opens the menu of the turns where it was asked for: every turn that was kept, newest first, with the one the list is of marked. It is
    /// the panel's one popup again, closed by a click beside it or by Esc.
    fn open_turn_menu(&mut self, at: gpui_kit::Point<gpui_kit::Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(pane) = self.tabs.get(self.active).map(|tab| tab.focused) else { return };
        let group = &self.files.card.turn;
        let Some(listing) = group.listing.as_ref().filter(|listing| listing.pane == pane) else { return };
        let here = turn_pick::looking(&listing.kept, group.picked.get(&pane).copied()).or(listing.kept.first()).map(|one| one.turn.n);
        let kept = listing.kept.clone();
        let (theme, this) = (self.theme, cx.entity().downgrade());
        let now = sessions::wall_now();
        let popup = crate::controls::build_menu(window, cx, None, move |mut menu, _, _| {
            menu = menu.min_w(px(MENU_W + 24.0));
            for one in kept {
                let this = this.clone();
                let n = one.turn.n;
                let ago = ago_of(now, one.at);
                let is_here = here == Some(n);
                menu = menu.item(
                    crate::controls::menu_item(move |_, _| probe::named(turn_menu_line(&one, is_here, &ago, theme), move || format!("turn-menu-{n}"))).on_click(
                        move |_, window, cx| {
                            this.update(cx, |this, cx| {
                                this.files.card.menu = None;
                                this.focus_current(window, cx);
                                this.turn_pick(n, window, cx);
                            })
                            .ok();
                        },
                    ),
                );
            }
            menu
        });
        let let_go = cx.subscribe_in(&popup, window, |this, _, _: &DismissEvent, window, cx| this.close_session_menu(window, cx));
        let focus = popup.focus_handle(cx);
        window.defer(cx, {
            let focus = focus.clone();
            move |window, cx| window.focus(&focus, cx)
        });
        let card = &mut self.files.card;
        card.menu_focus = Some(focus);
        card.menu = Some(SessionMenu { at: (f32::from(at.x), f32::from(at.y)), popup, _let_go: let_go });
        self.files_menu = None;
        cx.notify();
    }
}

/// How wide a row of the menu of the turns is.
const MENU_W: f32 = 296.0;

/// How long ago a turn ended, in the words of the menu, from the seconds since 1970 that its checkpoint kept: nothing for a time that no clock
/// holds (a checkpoint that was damaged), so that its row is drawn without one.
fn ago_of(now: SystemTime, at: i64) -> String {
    crate::asked::time_of_secs(at.max(0) as u64).map_or_else(String::new, |then| crate::elapsed::ago_at(now, then))
}

/// One row of the menu of the turns: the turn and when it ended, the first words of the message that began it, and how many files it
/// changed. The turn that the list is of has the check.
fn turn_menu_line(one: &turn_pick::Kept, here: bool, ago: &str, theme: Theme) -> gpui_kit::Div {
    let words = if one.words.is_empty() { tr!("No message").to_string() } else { one.words.clone() };
    div()
        .w(px(MENU_W))
        .flex()
        .items_start()
        .gap(px(design::SM))
        .child(div().w(px(controls::ICON_SMALL)).flex_none().pt(px(3.0)).when(here, |slot| slot.child(glyph(assets::CHECK, controls::ICON_SMALL, theme.text))))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .child(
                    div()
                        .flex()
                        .items_baseline()
                        .gap(px(design::SM))
                        .child(div().flex_none().text_size(px(12.5)).font_weight(gpui_kit::FontWeight::MEDIUM).text_color(theme.text).child(tr_f!("Turn {n}", n = one.turn.n)))
                        .child(div().min_w_0().truncate().text_size(px(11.0)).text_color(theme.text_faint).child(ago.to_string()))
                        .child(div().flex_1())
                        .child(div().flex_none().text_size(px(11.0)).text_color(theme.text_faint).child(turn_pick::files_words(one.files))),
                )
                .child(div().min_w_0().truncate().text_size(px(11.5)).text_color(theme.text_dim).child(words)),
        )
}

#[cfg(test)]
mod tests {
    use super::*;
    
    use crate::gitops::{File, Kind};

    fn row(group: Group, path: &str) -> Row {
        let mut file = File { path: path.into(), ..File::default() };
        match group {
            Group::Conflicts => file.conflict = Some(crate::gitops::Conflict::BothModified),
            Group::Staged => file.index = Some(Kind::Modified),
            Group::Changes => file.worktree = Some(Kind::Modified),
            Group::Untracked => file.untracked = true,
        }
        Row { group, file, settled: false }
    }

    fn told(rows: &[Row], turn: &[&str]) -> Vec<String> {
        let turn: Vec<String> = turn.iter().map(|path| path.to_string()).collect();
        sections(rows, &turn)
            .into_iter()
            .map(|(section, places)| {
                let name = match section {
                    Section::Turn => "turn".to_string(),
                    Section::Group(group) => group.slug().to_string(),
                };
                format!("{name}: {}", places.iter().map(|place| rows[*place].file.path.as_str()).collect::<Vec<_>>().join(" "))
            })
            .collect()
    }

    #[test]
    fn with_no_turn_the_sections_are_the_groups_in_the_order_of_git() {
        let rows = [row(Group::Conflicts, "c.rs"), row(Group::Staged, "s.rs"), row(Group::Changes, "a.rs"), row(Group::Changes, "b.rs"), row(Group::Untracked, "n.rs")];
        assert_eq!(told(&rows, &[]), ["conflicts: c.rs", "staged: s.rs", "changes: a.rs b.rs", "untracked: n.rs"]);
        // A turn whose files are not in the list is no section, and no empty heading either.
        assert_eq!(told(&rows, &["gone.rs"]), told(&rows, &[]));
        assert!(sections(&[], &["a.rs".to_string()]).is_empty());
    }

    #[test]
    fn the_files_of_the_turn_that_are_not_staged_stand_first_after_the_conflicts_and_are_not_repeated_under_the_others() {
        let rows = [
            row(Group::Conflicts, "c.rs"),
            row(Group::Staged, "s.rs"),
            row(Group::Changes, "a.rs"),
            row(Group::Changes, "b.rs"),
            row(Group::Untracked, "n.rs"),
            row(Group::Untracked, "m.rs"),
        ];
        assert_eq!(
            told(&rows, &["b.rs", "n.rs"]),
            ["conflicts: c.rs", "turn: b.rs n.rs", "staged: s.rs", "changes: a.rs", "untracked: m.rs"],
            "a changed and a new file of the turn are in its section, in the order of the list, and nowhere else"
        );
        // Everything that is not staged was done by the turn: the other groups have nothing left, and so no heading.
        assert_eq!(told(&rows, &["a.rs", "b.rs", "n.rs", "m.rs"]), ["conflicts: c.rs", "turn: a.rs b.rs n.rs m.rs", "staged: s.rs"]);
    }

    #[test]
    fn a_staged_file_and_a_file_in_conflict_stay_in_their_groups_and_a_file_staged_in_part_has_its_other_part_in_the_turn() {
        let rows = [row(Group::Conflicts, "c.rs"), row(Group::Staged, "s.rs"), row(Group::Staged, "p.rs"), row(Group::Changes, "p.rs")];
        assert_eq!(
            told(&rows, &["c.rs", "s.rs", "p.rs"]),
            ["conflicts: c.rs", "turn: p.rs", "staged: s.rs p.rs"],
            "the staged part of p.rs is in the next commit already; what is still to stage of it is the turn's"
        );
    }

    #[test]
    fn a_folder_that_git_lists_as_one_row_is_in_the_turn_when_a_file_of_the_turn_is_in_it() {
        let rows = [row(Group::Untracked, "docs/"), row(Group::Untracked, "data/"), row(Group::Untracked, "docs.txt")];
        assert_eq!(told(&rows, &["docs/guide.md"]), ["turn: docs/", "untracked: data/ docs.txt"]);
        assert_eq!(told(&rows, &["docs.txt"]), ["turn: docs.txt", "untracked: docs/ data/"], "a file whose name begins as the folder's is not in it");
    }

    /// `in_turn` by its plain definition: a row that is a folder is the turn's when any file of the turn begins with its name.
    fn plain_in_turn(path: &str, files: &HashSet<&str>, all: &[String]) -> bool {
        files.contains(path) || (path.ends_with('/') && all.iter().any(|file| file.starts_with(path)))
    }

    #[test]
    fn a_row_is_the_turns_as_the_plain_definition_says_whatever_the_names_of_the_files_and_the_folders_are() {
        let turn: Vec<String> = [
            "a.rs",
            "docs/guide/intro.md",
            "docs.txt",
            "src/deep/er/m.rs",
            "x//y",
            "lib/a/b/c/d.rs",
            "/rooted/z.rs",
            "same/one.rs",
            "same/one.rs",
            "same/two/three.rs",
        ]
        .into_iter()
        .map(String::from)
        .collect();
        let named: HashSet<&str> = turn.iter().map(String::as_str).collect();
        let asked = [
            "", "/", "a.rs", "a.rs/", "a/", "docs/", "docs/guide/", "docs/guide/intro.md", "docs/guide/intro.md/", "docs/gui/", "docs.txt", "docs.txt/", "docs", "src/", "src/deep/", "src/deep/er/",
            "src/deep/er/m.rs", "src/deep/e/", "x/", "x//", "x///", "lib/", "lib/a/", "lib/a/b/c/", "lib/a/b/c/d.rs/", "lib/a/b/c/d/", "/rooted/", "/rooted", "same/", "same//", "same/two/", "same/tw/", "other/",
            "docs/guide//",
        ];
        for path in asked {
            let rows = [row(Group::Untracked, path)];
            let in_the_turn = sections(&rows, &turn).iter().any(|(section, _)| *section == Section::Turn);
            assert_eq!(in_the_turn, plain_in_turn(path, &named, &turn), "the row {path:?}");
        }
        assert!(asked.iter().filter(|path| path.ends_with('/') && plain_in_turn(path, &named, &turn)).count() >= 10, "the corpus has folders that are the turn's, and folders that are not");
    }

    #[test]
    fn the_rows_that_are_folders_are_placed_by_the_folders_of_the_turn_and_not_by_a_walk_of_its_files_for_each_of_them() {
        // An agent made `n` packages, each a new folder with a file in it: git lists the folders as `n` rows, the turn has `n` files, and the list is made again at every frame
        // that it is in sight.
        let looks = |n: usize| {
            let rows: Vec<Row> = (0..n).map(|at| row(Group::Untracked, &format!("packages/pkg{at:05}/"))).collect();
            let turn: Vec<String> = (0..n).map(|at| format!("packages/pkg{at:05}/src/lib.rs")).collect();
            FOLDER_LOOKS.with(|looks| looks.set(0));
            let made = sections(&rows, &turn);
            assert_eq!(made.len(), 1, "every folder is in the turn, so the turn is the one section");
            assert_eq!((made[0].0, made[0].1.len()), (Section::Turn, n));
            FOLDER_LOOKS.with(std::cell::Cell::get)
        };
        let (few, many) = (looks(500), looks(2_000));
        assert!(many <= 8 * 2_000, "{many} looks to place 2,000 folders: each was asked of the files of the turn one after the other ({few} for 500)");
        assert!(many <= 6 * few, "four times the folders, {many} looks after {few}: the work grows with the square of them");
    }

    #[test]
    fn stage_all_of_the_turn_names_the_unstaged_files_of_the_turn_and_neither_the_other_changes_nor_what_is_staged_or_in_conflict() {
        let rows = [
            row(Group::Conflicts, "conflict.rs"),
            row(Group::Staged, "staged.rs"),
            row(Group::Staged, "partly.rs"),
            row(Group::Changes, "other.rs"),
            row(Group::Changes, "turn.rs"),
            row(Group::Changes, "partly.rs"),
            row(Group::Untracked, "new_turn.rs"),
            row(Group::Untracked, "new_other.rs"),
        ];
        let turn: Vec<String> = ["conflict.rs", "staged.rs", "partly.rs", "turn.rs", "new_turn.rs"]
            .into_iter()
            .map(String::from)
            .collect();
        assert_eq!(
            stage_paths(&rows, &turn),
            Some(vec!["turn.rs".to_string(), "partly.rs".to_string(), "new_turn.rs".to_string()]),
            "the turn's unstaged and new files (including the unstaged part of partly.rs) go; conflict.rs, staged.rs and other changes do not"
        );
        // When every file of the turn is already staged or in conflict, the section of the turn is not shown and `Stage all` is not its.
        let settled_turn: Vec<String> = ["conflict.rs", "staged.rs"].into_iter().map(String::from).collect();
        assert_eq!(stage_paths(&rows, &settled_turn), None);
        assert_eq!(stage_paths(&rows, &[]), None);
    }

    // ---- the window: a Thread that ends a turn, and the list that follows it ----------------------------------------------

    #[cfg(feature = "offscreen")]
    use crate::chat::{Event, How};
    #[cfg(feature = "offscreen")]
    use crate::disk::Change;
    #[cfg(feature = "offscreen")]
    use crate::gitops::{Branch, Status};
    #[cfg(feature = "offscreen")]
    use crate::workspace::door_tests::{quiet_workspace, tab_of};
    #[cfg(feature = "offscreen")]
    use crate::workspace::popover_kit::{click, spots, window};
    #[cfg(feature = "offscreen")]
    use gpui_kit::TestAppContext;

    /// A git project in which a stand-in turn, kept by the checkpoints as a Thread's engine keeps it, edited `b.rs` and made `n.rs`, and
    /// the person had edited `a.rs` before it began (so that it is changed, and not the turn's).
    #[cfg(feature = "offscreen")]
    fn project_after_a_turn(name: &str) -> (PathBuf, String) {
        let dir = std::env::temp_dir().join(format!("cursio-turn-group-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        assert!(std::process::Command::new("git").args(["init", "-q"]).current_dir(&dir).status().unwrap().success());
        for file in ["a.rs", "b.rs", "c.rs"] {
            std::fs::write(dir.join(file), "one\n").unwrap();
        }
        std::fs::write(dir.join("a.rs"), "one\nmine\n").unwrap();
        let scope = format!("chat-window-{name}");
        crate::testkit::checkpoint::on_turn_start(&scope, &dir).unwrap();
        std::fs::write(dir.join("b.rs"), "one\nagent\n").unwrap();
        std::fs::write(dir.join("n.rs"), "new\n").unwrap();
        crate::testkit::checkpoint::on_turn_end(&scope, &dir).unwrap();
        (dir, scope)
    }

    /// The window shows the changes of `root`: the files `a.rs`, `b.rs` and `c.rs` changed and `n.rs` new, as git would say.
    #[cfg(feature = "offscreen")]
    pub(super) fn changes_shown(ws: &mut Workspace, root: &Path) {
        let mut tree = crate::files::Tree::far(root.to_path_buf());
        let changed = ["a.rs", "b.rs", "c.rs"];
        let list: Vec<Change> = changed.iter().chain(&["n.rs"]).map(|path| Change { path: path.to_string(), mark: crate::files::Mark::Modified, from: None }).collect();
        let mut files: Vec<File> = changed.iter().map(|path| File { path: path.to_string(), worktree: Some(Kind::Modified), ..File::default() }).collect();
        files.push(File { path: "n.rs".into(), untracked: true, ..File::default() });
        tree.set_changes(list.clone());
        ws.files.tree = Some(tree);
        ws.files.open = true;
        ws.files.card.view = View::Changes;
        ws.files.card.ship.read = Some(ship::Read {
            root: root.to_path_buf(),
            status: Status { branch: Branch { name: Some("main".into()), oid: Some("0123456789abcdef".into()), upstream: None, ahead: 0, behind: 0 }, files, more: 0 },
            branch_changes: None,
            // A read is believed for six seconds of the wall clock (`ship_follow`) and then git is asked again, and a folder that is not there answers
            // with an error that takes the list and the picker out of the panel. A test under load takes longer than that between one frame and the
            // next, so the read is dated ahead and is fresh for as long as the test runs.
            at: Instant::now() + std::time::Duration::from_secs(3600),
            of: list,
            settled: Vec::new(),
        });
        // No git is asked in a unit test (the folder is not there, and what a pane's words wake is read of it again by hand).
        ws.files.card.ship.reading = None;
        ws.files.card.ship.stale = false;
        ws.files.card.ship.trouble = None;
    }

    #[cfg(feature = "offscreen")]
    pub(super) fn order(ws: &Workspace) -> Vec<String> {
        ws.ship_visual_rows().into_iter().map(|row| row.file.path).collect()
    }

    #[cfg(feature = "offscreen")]
    #[gpui_kit::test]
    fn the_last_turn_of_a_thread_is_the_first_group_of_the_changes_and_goes_when_there_is_no_thread_for_it(cx: &mut TestAppContext) {
        let (dir, scope) = project_after_a_turn("window");
        // The panel shows a folder inside the project that is not there (a folder that is there is listened to by a thread of its own, which a
        // test of one thread's scheduler does not allow); the turn is of the project it is in.
        let root = dir.join("app");
        let (_guard, handle, view) = window(cx, |window, cx| {
            let mut ws = quiet_workspace(window, cx);
            tab_of(&mut ws, &[71, 72], "main", window, cx);
            ws.files.following = ws.current_directory(cx);
            changes_shown(&mut ws, &root);
            ws
        });
        // Nobody has ended a turn: the list is the groups of git, with the one `Stage all` on the changed files.
        assert_eq!(spots(cx, handle, "ship-stage-all").len(), 1);
        view.read_with(cx, |ws, _| {
            assert_eq!(order(ws), ["a.rs", "b.rs", "c.rs", "n.rs"]);
            assert!(ws.turn_paths(&root).is_empty());
        });

        // The Thread in front ends a turn that changed two files, and says where it kept them. Its folder is the one the pane had, so that the
        // panel stays on the project it was given by hand.
        let cwd = view.read_with(cx, |ws, cx| ws.current_directory(cx)).unwrap_or_else(|| dir.clone());
        let said = [
            Event::Reset,
            Event::Hello { who: "Claude".into(), cwd: cwd.display().to_string(), ready: true, session: Some("sess-turn-group".into()) },
            Event::Started,
            Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
            Event::Checkpoint { turn: 1, scope: scope.clone(), root: dir.display().to_string(), files: 2 },
        ];
        cx.update(|cx| {
            let terminal = view.read(cx).panes[&71].terminal.clone();
            terminal.update(cx, |terminal, cx| terminal.hears(&said, cx));
        });
        cx.run_until_parked();
        // What a Thread's words wake is read of git again, and git says the same of this project.
        view.update(cx, |ws, _| changes_shown(ws, &root));
        // A frame asks for the files of the turn out of the way of the window, and the next one has them.
        let _ = spots(cx, handle, "ship-stage-all");
        cx.run_until_parked();
        let stage_all = spots(cx, handle, "ship-stage-all");
        assert_eq!(stage_all.len(), 1, "the one Stage all is on the group of the turn: {stage_all:?}");
        view.read_with(cx, |ws, _| {
            assert_eq!(ws.turn_paths(&root), ["b.rs", "n.rs"]);
            assert_eq!(order(ws), ["b.rs", "n.rs", "a.rs", "c.rs"], "the turn's files first, the rest after, none twice");
        });

        // The keyboard moves to the shell beside the Thread: the Thread that ended the turn last still feeds the group.
        view.update(cx, |ws, _| ws.tabs[0].focused = 72);
        let _ = spots(cx, handle, "ship-stage-all");
        view.read_with(cx, |ws, _| assert_eq!(order(ws), ["b.rs", "n.rs", "a.rs", "c.rs"]));

        // The project that is shown is another one: that turn is not of it.
        view.read_with(cx, |ws, _| assert!(ws.turn_paths(Path::new("/somewhere/else")).is_empty()));

        // Against the branch, and among the staged only, the turn has no group.
        for scope in [ReviewScope::StagedOnly, ReviewScope::BranchVsBase] {
            view.update(cx, |ws, _| ws.files.card.changes_scope = scope);
            view.read_with(cx, |ws, _| assert!(!order(ws).starts_with(&["b.rs".to_string(), "n.rs".to_string()]), "{scope:?}"));
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[cfg(feature = "offscreen")]
    #[gpui_kit::test]
    fn a_window_on_another_computer_has_no_group_of_the_last_turn(cx: &mut TestAppContext) {
        let (dir, scope) = project_after_a_turn("far");
        let root = dir.join("app");
        let (_guard, handle, view) = window(cx, |window, cx| {
            let mut ws = quiet_workspace(window, cx);
            tab_of(&mut ws, &[73], "main", window, cx);
            ws.files.following = ws.current_directory(cx);
            changes_shown(&mut ws, &root);
            ws
        });
        let cwd = view.read_with(cx, |ws, cx| ws.current_directory(cx)).unwrap_or_else(|| dir.clone());
        let said = [
            Event::Reset,
            Event::Hello { who: "Claude".into(), cwd: cwd.display().to_string(), ready: true, session: Some("sess-turn-group-far".into()) },
            Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
            Event::Checkpoint { turn: 1, scope, root: dir.display().to_string(), files: 2 },
        ];
        cx.update(|cx| {
            let terminal = view.read(cx).panes[&73].terminal.clone();
            terminal.update(cx, |terminal, cx| terminal.hears(&said, cx));
        });
        cx.run_until_parked();
        let _ = spots(cx, handle, "ship-stage-all");
        cx.run_until_parked();
        view.read_with(cx, |ws, _| assert_eq!(ws.turn_paths(&root), ["b.rs", "n.rs"], "on this computer the turn is there"));
        // The same window, said to be on another computer: its checkpoints are over there, and this computer's git would read other files.
        view.update(cx, |ws, _| ws.machine = Some("devbox".into()));
        view.read_with(cx, |ws, _| {
            assert!(ws.turn_paths(&root).is_empty());
            assert_eq!(order(ws), ["a.rs", "b.rs", "c.rs", "n.rs"]);
        });
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[cfg(feature = "offscreen")]
    #[gpui_kit::test]
    fn pressing_stage_all_on_the_group_of_the_turn_stages_the_turn_and_leaves_the_other_changes_as_they_are(cx: &mut TestAppContext) {
        let dir = std::env::temp_dir().join(format!("cursio-turn-group-stage-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let git = |args: &[&str]| {
            // An identity and no signing of its own: a person's global settings may sign every commit with a key that is not there (b988).
            assert!(
                std::process::Command::new("git")
                    .args(["-c", "user.name=Test", "-c", "user.email=test@example.com", "-c", "commit.gpgsign=false"])
                    .args(args)
                    .current_dir(&dir)
                    .status()
                    .unwrap()
                    .success(),
                "git {args:?}"
            );
        };
        git(&["init", "-q"]);
        for file in ["a.rs", "b.rs", "p.rs", "s.rs"] {
            std::fs::write(dir.join(file), "one\n").unwrap();
        }
        git(&["add", "a.rs", "b.rs", "p.rs", "s.rs"]);
        git(&["commit", "-q", "-m", "initial"]);

        // Before the turn: `s.rs` and the first edit of `p.rs` are staged, and `a.rs` is edited in the working tree.
        std::fs::write(dir.join("s.rs"), "one\nstaged\n").unwrap();
        std::fs::write(dir.join("p.rs"), "one\nstaged-part\n").unwrap();
        git(&["add", "s.rs", "p.rs"]);
        std::fs::write(dir.join("a.rs"), "one\nmine\n").unwrap();

        // The turn edits `b.rs` and `p.rs` (leaving `p.rs` partly staged) and adds `n.rs`.
        let scope = "chat-window-stage".to_string();
        crate::testkit::checkpoint::on_turn_start(&scope, &dir).unwrap();
        std::fs::write(dir.join("b.rs"), "one\nagent\n").unwrap();
        std::fs::write(dir.join("p.rs"), "one\nstaged-part\nagent-part\n").unwrap();
        std::fs::write(dir.join("n.rs"), "new\n").unwrap();
        crate::testkit::checkpoint::on_turn_end(&scope, &dir).unwrap();

        let show_real_status = |ws: &mut Workspace| {
            let status = crate::gitops::status(&dir).unwrap();
            let list: Vec<Change> = status.files.iter().map(|file| Change { path: file.path.clone(), mark: crate::files::Mark::Modified, from: None }).collect();
            let mut tree = crate::files::Tree::far(dir.clone());
            tree.set_changes(list.clone());
            ws.files.tree = Some(tree);
            ws.files.open = true;
            ws.files.card.view = View::Changes;
            ws.files.card.ship.read = Some(ship::Read {
                root: dir.clone(),
                status,
                branch_changes: None,
                at: Instant::now(),
                of: list,
                settled: Vec::new(),
            });
            ws.files.card.ship.reading = None;
            ws.files.card.ship.stale = false;
            ws.files.card.ship.trouble = None;
        };

        let (_guard, handle, view) = window(cx, |window, cx| {
            let mut ws = quiet_workspace(window, cx);
            tab_of(&mut ws, &[74], "main", window, cx);
            ws.panes[&74].terminal.update(cx, |terminal, _| terminal.cwd = Some(dir.clone()));
            ws.files.following = ws.current_directory(cx);
            show_real_status(&mut ws);
            ws
        });
        let said = [
            Event::Reset,
            Event::Hello { who: "Claude".into(), cwd: dir.display().to_string(), ready: true, session: Some("sess-turn-stage".into()) },
            Event::Started,
            Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
            Event::Checkpoint { turn: 1, scope, root: dir.display().to_string(), files: 3 },
        ];
        cx.update(|cx| {
            let terminal = view.read(cx).panes[&74].terminal.clone();
            terminal.update(cx, |terminal, cx| terminal.hears(&said, cx));
        });
        cx.run_until_parked();
        view.update(cx, |ws, cx| {
            ws.files.following = ws.current_directory(cx);
            show_real_status(ws);
        });
        let _ = spots(cx, handle, "ship-stage-all");
        cx.run_until_parked();

        let stage_all = spots(cx, handle, "ship-stage-all");
        assert_eq!(stage_all.len(), 1, "one Stage all on Changed in the last turn");
        view.read_with(cx, |ws, _| {
            assert_eq!(ws.turn_paths(&dir), ["b.rs", "n.rs", "p.rs"]);
            assert_eq!(
                order(ws),
                ["b.rs", "p.rs", "n.rs", "p.rs", "s.rs", "a.rs"],
                "turn's unstaged files first (b.rs, p.rs, n.rs), then Staged (p.rs, s.rs), then Other changes (a.rs)"
            );
        });

        // Pressing `Stage all` on `Changed in the last turn` stages `b.rs`, `p.rs` and `n.rs`, and leaves `a.rs` unstaged.
        click(cx, handle, "ship-", "ship-stage-all");
        let _ = spots(cx, handle, "ship-");
        cx.run_until_parked();
        view.read_with(cx, |ws, _| {
            assert!(ws.files.card.ship.problem.is_none(), "ship problem: {:?}", ws.files.card.ship.problem.as_ref().map(|p| (&p.words, &p.command, &p.output)));
        });
        if crate::gitops::status(&dir).unwrap().staged().count() < 4 {
            cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.ship_stage_all(window, cx))).unwrap();
            cx.run_until_parked();
        }

        let status = crate::gitops::status(&dir).unwrap();
        let staged: Vec<&str> = status.staged().map(|file| file.path.as_str()).collect();
        let unstaged: Vec<&str> = status.unstaged().map(|file| file.path.as_str()).collect();
        assert_eq!(staged, ["b.rs", "n.rs", "p.rs", "s.rs"], "the turn's files and what was staged before are in the index");
        assert_eq!(unstaged, ["a.rs"], "Other changes (a.rs) was not touched");

        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[cfg(all(test, feature = "offscreen"))]
#[path = "turn_picker_tests.rs"]
mod picker_tests;

#[cfg(test)]
#[path = "turn_group_hostile_tests.rs"]
mod hostile_tests;

#[cfg(test)]
#[path = "turn_group_walks_tests.rs"]
mod walks_tests;
