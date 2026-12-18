//! The filter over a long list of changed files. A person who reviews what an agent did types a few letters of a path to keep the files that have them (each word narrows the list further and no
//! capital matters), and the funnel beside the box leaves out the deleted files, the files that were viewed and the test files, or keeps the files of the owners that the CODEOWNERS file of the
//! project names. The line over the files says how many were left out, with the button that puts them all back. The same rows are what the arrow keys walk, what `Mark all as viewed` marks and what `Stage all` of a group puts in the next commit, so none of them can disagree with what is drawn.
//! What was asked belongs to the project it was asked of: another project's list starts whole, and the first is as it was left when the person comes back to it.
//!
//! `Changed in this Thread` keeps the files that the Thread in front wrote (`thread_files`); no other file is taken for the Thread's, since git cannot say who changed a file.
//!
//! The box stands over the list and not in it: the list keeps the typed letters for its own walk (`changes_list_key`). What the head of the list counts (the files, the lines, how many are
//! viewed) is still of every file, because it is what the agent changed; only the rows under it are cut.

use super::session_rows::{SessionMenu, filter_line, funnel_caption};
use super::thread_files::Attributed;
use super::viewed::Face;
use super::*;
use crate::design::Form;
use crate::gitops::owners::Owners;
use crate::workspace::ship::{self, Group, Row};
use std::cell::{Cell, RefCell};
use std::collections::{BTreeSet, HashMap};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// From this many files the box is drawn over the list; over a shorter one only while something is asked of it (or while the keyboard is in the box), so that it can be taken back.
const LONG_LIST: usize = 8;

/// How long what was read of the CODEOWNERS file is believed: a list is drawn many times a second, and the file is read again from the disk after this.
const OWNERS_BELIEVED: Duration = Duration::from_secs(20);

/// The most owners that the funnel's menu lists, the ones with the most files first.
const MOST_OWNERS: usize = 12;

/// A kind of file that the funnel can leave out of the list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Hideable {
    Deleted,
    Viewed,
    Tests,
}

impl Hideable {
    const ALL: [Hideable; 3] = [Hideable::Deleted, Hideable::Viewed, Hideable::Tests];

    /// The line of the funnel's menu that switches it.
    fn word(self) -> &'static str {
        match self {
            Hideable::Deleted => tr!("Deleted files"),
            Hideable::Viewed => tr!("Viewed files"),
            Hideable::Tests => tr!("Test files"),
        }
    }

    /// The name that a script knows the line by.
    fn key(self) -> &'static str {
        match self {
            Hideable::Deleted => "deleted",
            Hideable::Viewed => "viewed",
            Hideable::Tests => "tests",
        }
    }
}

/// What a person asked to leave out of the list of the changes, and what the last frame made of it.
#[derive(Default)]
pub(in crate::workspace) struct ChangesFilter {
    /// Where the words are typed, made the first time the panel is open (`changes_filter_keep`).
    field: Option<Entity<Field>>,
    /// The words of the box as they were when it last changed: each narrows the files to those whose path has it (a renamed file's old path too), whatever the capitals.
    words: Vec<String>,
    hide_deleted: bool,
    hide_viewed: bool,
    hide_tests: bool,
    /// The owners whose files are kept (any of them): none chosen keeps every owner's and the files that have none.
    owners: BTreeSet<String>,
    /// Only the files that the Thread in front wrote are kept (`thread_files`).
    pub(in crate::workspace) only_thread: bool,
    /// What the Thread in front wrote in this project, as the last frame (or the opening of the menu) found it: none where there is no Thread to say (`Workspace::thread_files_follow`).
    pub(in crate::workspace) thread: Option<Arc<Attributed>>,
    /// The project that the words and the switches were asked of (`changes_filter_keep`).
    for_root: Option<PathBuf>,
    /// What was asked of the projects that are not in front: another project's list starts whole, and this one is as it was left when the person comes back to it (as the message of a commit is).
    away: HashMap<PathBuf, Asked>,
    /// The CODEOWNERS file of the project as it was last read.
    known: RefCell<Option<Known>>,
    /// How many files the filter left out of the list that was drawn last, and how many that list had before it. The box is drawn from this because the list is made first (it says
    /// what its rows came to), and `(0, 0)` where the list drew no rows at all.
    drawn: Cell<(usize, usize)>,
}

/// What was read of a project's CODEOWNERS file, and when (none where the project has no such file).
struct Known {
    root: PathBuf,
    at: Instant,
    owners: Option<Rc<Owners>>,
}

/// What a person asked of one project's list: the words as they were typed, the kinds of file left out and the owners kept.
#[derive(Clone, Default)]
struct Asked {
    text: String,
    hide_deleted: bool,
    hide_viewed: bool,
    hide_tests: bool,
    owners: BTreeSet<String>,
    only_thread: bool,
}

impl ChangesFilter {
    /// What stands asked now, with the words as they stand in the box.
    fn asked(&self, text: String) -> Asked {
        Asked { text, hide_deleted: self.hide_deleted, hide_viewed: self.hide_viewed, hide_tests: self.hide_tests, owners: self.owners.clone(), only_thread: self.only_thread }
    }

    /// Asks again what was asked of a project that was in front before.
    fn ask_again(&mut self, back: Asked) {
        self.words = words_of(&back.text);
        self.hide_deleted = back.hide_deleted;
        self.hide_viewed = back.hide_viewed;
        self.hide_tests = back.hide_tests;
        self.owners = back.owners;
        self.only_thread = back.only_thread;
    }

    fn hides(&self, kind: Hideable) -> bool {
        match kind {
            Hideable::Deleted => self.hide_deleted,
            Hideable::Viewed => self.hide_viewed,
            Hideable::Tests => self.hide_tests,
        }
    }

    fn flip(&mut self, kind: Hideable) {
        let slot = match kind {
            Hideable::Deleted => &mut self.hide_deleted,
            Hideable::Viewed => &mut self.hide_viewed,
            Hideable::Tests => &mut self.hide_tests,
        };
        *slot = !*slot;
    }

    /// Whether the funnel leaves anything out: a kind of file, the files of owners that were not chosen, or the files that the Thread did not write.
    fn switched(&self) -> bool {
        !self.owners.is_empty() || self.only_thread || Hideable::ALL.into_iter().any(|kind| self.hides(kind))
    }

    /// Whether a row stays while only the Thread's files are kept: it is a file that the Thread in front wrote (a renamed one under either name). With no Thread to say, no file is, and the list
    /// is empty; a file is never taken for a Thread's because nobody else is known to have changed it.
    fn is_the_threads(&self, row: &Row) -> bool {
        !self.only_thread
            || self.thread.as_ref().is_some_and(|wrote| wrote.has(&row.file.path) || row.file.from.as_deref().is_some_and(|from| wrote.has(from)))
    }

    /// Whether anything is asked of the list: words in the box, or a kind of file left out.
    pub(in crate::workspace) fn on(&self) -> bool {
        !self.words.is_empty() || self.switched()
    }

    /// Whether a row stays in the list. `viewed` is whether its file has the tick of Viewed and `owned` whether it is a chosen owner's (both are asked only while they matter).
    fn keeps(&self, row: &Row, viewed: bool, owned: bool) -> bool {
        if !owned {
            return false;
        }
        if self.hide_deleted && row.kind() == Some(gitops::Kind::Deleted) {
            return false;
        }
        if self.hide_viewed && viewed {
            return false;
        }
        if self.hide_tests && is_test_path(&row.file.path) {
            return false;
        }
        if self.words.is_empty() {
            return true;
        }
        let mut said = crate::fold::lower(&row.file.path);
        if let Some(from) = &row.file.from {
            said.push(' ');
            said.push_str(&crate::fold::lower(from));
        }
        self.words.iter().all(|word| said.contains(word.as_str()))
    }

    /// Everything is listed again and the box is empty; the box itself is emptied by whoever calls (`changes_filter_reset`).
    pub(in crate::workspace) fn put_back(&mut self) {
        self.words.clear();
        self.owners.clear();
        self.only_thread = false;
        self.hide_deleted = false;
        self.hide_viewed = false;
        self.hide_tests = false;
    }
}

/// What `Stage all` puts in the next commit when the list was cut: the changed and the new files of the rows that are listed (the section of the last turn, where the list has one), and none that
/// is in conflict or already staged.
fn stage_listed(rows: &[Row], turn: &[String]) -> Vec<String> {
    super::turn_group::stage_paths(rows, turn)
        .unwrap_or_else(|| rows.iter().filter(|row| matches!(row.group, Group::Changes | Group::Untracked)).flat_map(|row| row.file.here()).collect())
}

/// What `Unstage all` takes out of the next commit when the list was cut: the staged files of the rows that are listed, a renamed one under both of its names.
fn unstage_listed(rows: &[Row]) -> Vec<String> {
    rows.iter().filter(|row| row.group == Group::Staged).flat_map(|row| row.file.paths()).collect()
}

/// The words of a box as the filter keeps them: apart at the blanks, in lower case and in the one form of the letters (`fold::lower`, as the paths are held up against them in `keeps`): a name
/// that a person pasted with `й` as `и` and a breve is the file that git says with the one character.
fn words_of(text: &str) -> Vec<String> {
    text.split_whitespace().map(crate::fold::lower).collect()
}

/// Whether a path is a test file as a person names one: it stands in a folder of tests (`tests`, `test`, `__tests__`, `specs`, `spec`), or its name says so (`parser.test.ts`, `parser_test.go`,
/// `parser.spec.js`, `test_parser.py`).
pub(in crate::workspace) fn is_test_path(path: &str) -> bool {
    let mut parts = path.rsplit('/');
    let name = parts.next().unwrap_or(path);
    let in_folder = parts.any(|folder| matches!(folder, "tests" | "test" | "__tests__" | "specs" | "spec"));
    let by_name = [".test.", "_test.", ".spec.", "_spec."].iter().any(|mark| name.contains(mark)) || (name.starts_with("test_") && name.ends_with(".py"));
    in_folder || by_name
}

impl Workspace {
    /// Makes the box the words are typed in, the first time the Changes panel is open: a window is needed for it, which a click does not always have (called with every frame, `ship_keep`).
    pub(in crate::workspace) fn changes_filter_keep(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // Words that narrowed one project's files mean nothing to another's: its list starts whole, and the project that was left is put away with what was asked of it and comes back with it.
        // Only a tree that is there is asked, so a tree that is read again keeps what was asked.
        if let Some(root) = self.files.tree.as_ref().map(|tree| tree.root().to_path_buf()) {
            let was = self.files.card.changes_filter.for_root.replace(root.clone());
            if let Some(was) = was.filter(|was| *was != root) {
                let text = self.files.card.changes_filter.field.as_ref().map(|field| field.read(cx).text().to_string()).unwrap_or_default();
                let filter = &mut self.files.card.changes_filter;
                let left = filter.asked(text);
                if filter.on() {
                    filter.away.insert(was, left);
                } else {
                    filter.away.remove(&was);
                }
                let back = filter.away.remove(&root).unwrap_or_default();
                let text = back.text.clone();
                filter.ask_again(back);
                self.files.card.change_pick = 0;
                if let Some(field) = self.files.card.changes_filter.field.clone() {
                    field.update(cx, |field, cx| field.preset(&text, window, cx));
                }
            }
        }
        if self.files.card.changes_filter.only_thread {
            self.thread_files_follow(cx);
        }
        if !self.files.open || self.files.card.view != super::View::Changes || self.files.card.changes_filter.field.is_some() {
            return;
        }
        let theme = self.theme;
        let field = cx.new(|cx| Field::new(tr!("Filter files"), theme, 12.5, window, cx));
        cx.subscribe_in(&field, window, |this, field, _: &FieldEvent, _, cx| {
            let words = words_of(field.read(cx).text());
            if this.files.card.changes_filter.words != words {
                this.files.card.changes_filter.words = words;
                this.files.card.change_pick = 0;
            }
            cx.notify();
        })
        .detach();
        // The ends and the pages of the files that are left are the keys of the list under the line, which the line has no use for (`Field::list_keys`); the arrow down is `changes_filter_key`'s.
        let this = cx.weak_entity();
        field.update(cx, |field, _| field.list_keys(move |key, window, cx| this.update(cx, |this, cx| this.changes_key_from_filter(key, window, cx)).unwrap_or(false)));
        self.files.card.changes_filter.field = Some(field);
    }

    /// The rows that the filter lets through, in their order, and how many it left out. Nothing is left out while nothing is asked.
    pub(in crate::workspace) fn changes_filtered(&self, rows: Vec<Row>, review_scope: ReviewScope) -> (Vec<Row>, usize) {
        let filter = &self.files.card.changes_filter;
        if !filter.on() {
            return (rows, 0);
        }
        let before = rows.len();
        // The owners are read only while one is chosen; where the file cannot be read there is no one to take files away from.
        let owners = if filter.owners.is_empty() { None } else { self.changes_owners() };
        let kept: Vec<Row> = rows
            .into_iter()
            .filter(|row| {
                let viewed = filter.hide_viewed && {
                    let scope = if review_scope == ReviewScope::BranchVsBase && row.group != Group::Untracked { Some(gitops::Scope::BranchBase) } else { ship::scope_of(row.group) };
                    self.viewed_face(&row.file.path, scope) == Face::Viewed
                };
                let owned = owners.as_ref().is_none_or(|owners| owners.of(&row.file.path).iter().any(|owner| filter.owners.contains(owner)));
                filter.keeps(row, viewed, owned) && filter.is_the_threads(row)
            })
            .collect();
        let hidden = before - kept.len();
        (kept, hidden)
    }

    /// Whether the list that was drawn last has files left out of it by the box or the funnel.
    pub(in crate::workspace) fn changes_filter_cuts(&self) -> bool {
        self.files.card.changes_filter.drawn.get().0 > 0
    }

    /// The rows that a button of a group's head (`Stage all`, `Unstage all`) is to act on while the box or the funnel leave files out of the list that is drawn: the rows that are listed. None where
    /// nothing is left out, and the buttons act on every file as they always did. A file that cannot be seen is never put in a commit by a button that sits over the files that can.
    fn changes_listed_rows(&self) -> Option<Vec<Row>> {
        if !self.files.open || self.files.card.view != super::View::Changes || !self.changes_filter_cuts() {
            return None;
        }
        let scope = self.files.card.changes_scope;
        let rows = match scope {
            ReviewScope::Uncommitted => self.files.card.ship.rows(),
            ReviewScope::StagedOnly => self.files.card.ship.rows().into_iter().filter(|row| row.group == Group::Staged).collect(),
            ReviewScope::BranchVsBase => return None,
        };
        let (rows, hidden) = self.changes_filtered(rows, scope);
        (hidden > 0).then_some(rows)
    }

    /// `Stage all` of a group's head: the files that are listed go in the next commit, and the ones that the box or the funnel left out stay as they are.
    pub(in crate::workspace) fn changes_stage_listed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(rows) = self.changes_listed_rows() else {
            self.ship_stage_all(window, cx);
            return;
        };
        let turn = self.files.tree.as_ref().map_or(&[][..], |tree| self.turn_paths(tree.root()));
        let paths = stage_listed(&rows, turn);
        if !paths.is_empty() {
            self.ship_run(ship::Do::Stage(paths), window, cx);
        }
    }

    /// `Unstage all` of the head of what is staged: the files that are listed come out of the next commit, and the ones that the box or the funnel left out stay in it.
    pub(in crate::workspace) fn changes_unstage_listed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(rows) = self.changes_listed_rows() else {
            self.ship_unstage_all(window, cx);
            return;
        };
        let paths = unstage_listed(&rows);
        if !paths.is_empty() {
            self.ship_run(ship::Do::Unstage(paths), window, cx);
        }
    }

    /// The CODEOWNERS file of the project in front, as it was read a moment ago or is read now; none for a project that has none, and for the files of another computer, which are not here to read.
    fn changes_owners(&self) -> Option<Rc<Owners>> {
        let tree = self.files.tree.as_ref()?;
        if self.machine.is_some() {
            return None;
        }
        let mut known = self.files.card.changes_filter.known.borrow_mut();
        if let Some(read) = known.as_ref().filter(|read| read.root == tree.root() && read.at.elapsed() < OWNERS_BELIEVED) {
            return read.owners.clone();
        }
        let owners = Owners::read(tree.root()).map(Rc::new);
        *known = Some(Known { root: tree.root().to_path_buf(), at: Instant::now(), owners: owners.clone() });
        owners
    }

    /// The rows of the scope that is picked, as git said them and before the filter: what the funnel counts the owners of.
    fn changes_scope_rows(&self) -> Vec<Row> {
        let ship = &self.files.card.ship;
        match self.files.card.changes_scope {
            ReviewScope::Uncommitted => ship.rows(),
            ReviewScope::StagedOnly => ship.rows().into_iter().filter(|row| row.group == Group::Staged).collect(),
            ReviewScope::BranchVsBase => ship.branch_rows(),
        }
    }

    /// What the list drew this frame, for the box over it: how many files it left out and how many it had.
    pub(in crate::workspace) fn changes_filter_drawn(&self, hidden: usize, total: usize) {
        self.files.card.changes_filter.drawn.set((hidden, total));
    }

    /// What a script is told of the box: the words, the kinds of file that are left out, how many of the files that the list drew are out, and the owners whose files are kept. Said only while a list was drawn or something is asked.
    pub(in crate::workspace) fn changes_filter_describe(&self, out: &mut String) {
        let filter = &self.files.card.changes_filter;
        let (hidden, total) = filter.drawn.get();
        if total == 0 && !filter.on() {
            return;
        }
        let left: Vec<&str> = Hideable::ALL.into_iter().filter(|kind| filter.hides(*kind)).map(Hideable::key).collect();
        let owners: Vec<&str> = filter.owners.iter().map(String::as_str).collect();
        let wrote = filter.thread.as_ref().map_or(0, |wrote| wrote.len());
        out.push_str(&format!(
            "changes filter: words {:?}, left out [{}], {hidden} of {total} files hidden, owners [{}], only the Thread's files {}, {wrote} written by the Thread\n",
            filter.words.join(" "),
            left.join(", "),
            owners.join(", "),
            filter.only_thread
        ));
    }

    /// Whether the box is over the list this frame (`changes_filter_bar` draws it, and a script asks).
    fn changes_filter_shown(&self, focused: bool) -> bool {
        let filter = &self.files.card.changes_filter;
        let (_, total) = filter.drawn.get();
        filter.field.is_some() && total > 0 && (total >= LONG_LIST || filter.on() || focused)
    }

    /// The box and the funnel beside it, over the list.
    pub(in crate::workspace) fn changes_filter_bar(&self, window: &Window, cx: &mut Context<Self>) -> Option<gpui_kit::AnyElement> {
        let theme = self.theme;
        let filter = &self.files.card.changes_filter;
        let field = filter.field.clone()?;
        let focused = field.read(cx).focus.is_focused(window);
        if !self.changes_filter_shown(focused) {
            return None;
        }
        let typed = !field.read(cx).text().is_empty();
        let well = probe::named(
            controls::field_well(&theme, if focused { controls::FieldState::Focused } else { controls::FieldState::Rest })
                .id("changes-filter")
                .flex_1()
                .min_w_0()
                .cursor_text()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _: &MouseDownEvent, window, cx| {
                        this.changes_filter_focus(window, cx);
                        cx.stop_propagation();
                    }),
                )
                .child(glyph(assets::SEARCH, controls::ICON, theme.text_faint))
                .child(div().flex_1().min_w_0().on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| this.changes_filter_key(event, window, cx))).child(field))
                .when(typed, |row| {
                    row.child(probe::named(
                        controls::small_button("changes-filter-clear", assets::CLOSE, theme)
                            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.changes_filter_clear(window, cx))),
                        || "changes-filter-clear".to_string(),
                    ))
                }),
            || "changes-filter".to_string(),
        );
        let menu_open = self.files.card.has_menu();
        let tip = tr!("Choose which files to list");
        let funnel = self.card_stop(
            "changes-filter-funnel",
            probe::named(
                controls::icon_button("changes-filter-funnel", assets::FILTER, theme)
                    .selected(filter.switched())
                    .opens_list(menu_open)
                    .when(!menu_open, |button| button.tooltip(widgets::tip_for_icon(tip, None, theme)))
                    .on_click(cx.listener(|this, event: &ClickEvent, window, cx| this.open_changes_filter_menu(event.position(), window, cx))),
                || "changes-filter-funnel".to_string(),
            ),
            Form::Chip.corner(),
            window,
            cx,
            |this, window, cx| this.open_changes_filter_menu(window.mouse_position(), window, cx),
        );
        Some(div().flex_none().w_full().px(px(design::SM)).pt(px(design::XS)).pb(px(design::XS)).flex().items_center().gap(px(design::XS)).child(well).child(funnel).into_any_element())
    }

    /// How many files the box and the funnel left out, and the button that lists them all again. It stands in the line over the files (where their count is) and not in a line of its own under
    /// the box: a line that came and went with the first letter would move the tabs and the list each time a word was begun or taken back.
    pub(in crate::workspace) fn changes_filter_note(&self, hidden: usize, window: &Window, cx: &mut Context<Self>) -> Option<gpui_kit::AnyElement> {
        if hidden == 0 {
            return None;
        }
        let theme = self.theme;
        Some(
            probe::named(
                div()
                    .flex_shrink(1.0)
                    .min_w_0()
                    .flex()
                    .items_center()
                    .gap(px(design::XS))
                    .text_size(px(11.5))
                    .text_color(theme.text_dim)
                    .child(div().min_w_0().truncate().child(SharedString::from(tr_n!(hidden, "{n} file hidden", "{n} files hidden"))))
                    .child(self.card_stop(
                        "changes-filter-reset",
                        probe::named(
                            small_button("changes-filter-reset", tr!("Reset"), false, theme).on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.changes_filter_reset(window, cx))),
                            || "changes-filter-reset".to_string(),
                        ),
                        Form::Chip.corner(),
                        window,
                        cx,
                        |this, window, cx| this.changes_filter_reset(window, cx),
                    )),
                || "changes-filter-banner".to_string(),
            )
            .into_any_element(),
        )
    }

    /// Types as the input method would into the box, when the keyboard is there (what a script's `type` does, `Workspace::type_text`); false where it is not, and the words go on to the next place.
    pub(in crate::workspace) fn changes_filter_type(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(field) = self.files.card.changes_filter.field.clone().filter(|field| field.read(cx).focus.is_focused(window)) else { return false };
        field.update(cx, |field, cx| field.type_text(text, window, cx));
        true
    }

    /// The keyboard goes to the box.
    pub(in crate::workspace) fn changes_filter_focus(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(field) = self.files.card.changes_filter.field.clone() {
            let focus = field.read(cx).focus.clone();
            window.focus(&focus, cx);
        }
        cx.notify();
    }

    /// The words are taken out of the box and the keyboard stays in it.
    fn changes_filter_clear(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(field) = self.files.card.changes_filter.field.clone() {
            field.update(cx, |field, cx| field.clear(window, cx));
        }
        self.changes_filter_focus(window, cx);
    }

    /// Everything is listed again: the words are taken out of the box and every kind of file is shown.
    pub(in crate::workspace) fn changes_filter_reset(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.files.card.changes_filter.put_back();
        if let Some(field) = self.files.card.changes_filter.field.clone() {
            field.update(cx, |field, cx| field.clear(window, cx));
        }
        self.files.card.change_pick = 0;
        cx.notify();
    }

    /// A kind of file is left out of the list, or listed again.
    fn changes_filter_flip(&mut self, kind: Hideable, cx: &mut Context<Self>) {
        self.files.card.changes_filter.flip(kind);
        self.files.card.change_pick = 0;
        cx.notify();
    }

    /// Only the files that the Thread in front wrote are kept, or every file is listed again.
    pub(in crate::workspace) fn changes_filter_flip_thread(&mut self, cx: &mut Context<Self>) {
        let filter = &mut self.files.card.changes_filter;
        filter.only_thread = !filter.only_thread;
        self.files.card.change_pick = 0;
        self.thread_files_follow(cx);
        cx.notify();
    }

    /// An owner's files are kept, or every owner's are again.
    fn changes_filter_flip_owner(&mut self, owner: String, cx: &mut Context<Self>) {
        let owners = &mut self.files.card.changes_filter.owners;
        if !owners.remove(&owner) {
            owners.insert(owner);
        }
        self.files.card.change_pick = 0;
        cx.notify();
    }

    /// A key in the box that is not for the text: Escape takes the words out and, with none, gives the keyboard back to the pane (or puts the panel back where it fills the window); Return and the
    /// arrow down go on to the files that are left.
    fn changes_filter_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        match event.keystroke.key.as_str() {
            "escape" => {
                cx.stop_propagation();
                let typed = self.files.card.changes_filter.field.as_ref().is_some_and(|field| !field.read(cx).text().is_empty());
                if typed {
                    self.changes_filter_clear(window, cx);
                } else {
                    self.escape_from_the_panel(event, window, cx);
                }
            }
            "enter" | "down" => {
                cx.stop_propagation();
                self.focus_changes_panel(window, cx);
            }
            _ => {}
        }
    }

    /// The menu behind the funnel: the kinds of file that the list shows, each ticked while it is shown (all of them, as it begins).
    fn open_changes_filter_menu(&mut self, at: gpui_kit::Point<gpui_kit::Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        let (theme, this) = (self.theme, cx.entity().downgrade());
        let shown = Hideable::ALL.map(|kind| !self.files.card.changes_filter.hides(kind));
        // The owners that the files of the list have, where the project names any (a CODEOWNERS file): the ones whose files are kept are ticked, and none ticked keeps every owner's.
        let chosen = self.files.card.changes_filter.owners.clone();
        // The line of the Thread's files is there while there is a Thread whose files can be told, and while it is asked, so that it can be taken back.
        self.thread_files_follow(cx);
        let only_thread = self.files.card.changes_filter.only_thread;
        let wrote = self.files.card.changes_filter.thread.clone();
        let thread_line = (wrote.is_some() || only_thread).then(|| {
            let now = wrote.as_ref().map_or(0, |wrote| self.changes_scope_rows().iter().filter(|row| wrote.has(&row.file.path)).count());
            (only_thread, now)
        });
        let mut owners = self.changes_owners().map(|owners| owners.counted(self.changes_scope_rows().iter().map(|row| row.file.path.as_str()))).unwrap_or_default();
        owners.truncate(MOST_OWNERS);
        let popup = crate::controls::build_menu(window, cx, None, move |mut menu, _, _| {
            menu = menu.min_w(px(176.0));
            menu = menu.item(crate::controls::menu_item(move |_, _| probe::named(funnel_caption(tr!("Show"), theme), || "changes-filter-show".to_string())).disabled(true));
            for (ix, kind) in Hideable::ALL.into_iter().enumerate() {
                let (this, on) = (this.clone(), shown[ix]);
                menu = menu.item(
                    crate::controls::menu_item(move |_, _| probe::named(filter_line(kind.word(), 0, on, theme), move || format!("changes-filter-{}", kind.key()))).on_click(
                        move |_, window, cx| {
                            this.update(cx, |this, cx| {
                                this.files.card.menu = None;
                                this.focus_current(window, cx);
                                this.changes_filter_flip(kind, cx);
                            })
                            .ok();
                        },
                    ),
                );
            }
            if let Some((on, count)) = thread_line {
                let this = this.clone();
                menu = menu.separator();
                menu = menu.item(crate::controls::menu_item(move |_, _| probe::named(funnel_caption(tr!("Only files"), theme), || "changes-filter-thread-caption".to_string())).disabled(true));
                menu = menu.item(
                    crate::controls::menu_item(move |_, _| probe::named(filter_line(tr!("Changed in this Thread"), count, on, theme), || "changes-filter-thread".to_string())).on_click(move |_, window, cx| {
                        this.update(cx, |this, cx| {
                            this.files.card.menu = None;
                            this.focus_current(window, cx);
                            this.changes_filter_flip_thread(cx);
                        })
                        .ok();
                    }),
                );
            }
            if !owners.is_empty() {
                menu = menu.separator();
                menu = menu.item(crate::controls::menu_item(move |_, _| probe::named(funnel_caption(tr!("Only files owned by"), theme), || "changes-filter-owner-caption".to_string())).disabled(true));
            }
            for (ix, (owner, count)) in owners.into_iter().enumerate() {
                let (this, on) = (this.clone(), chosen.contains(&owner));
                let named = owner.clone();
                menu = menu.item(
                    crate::controls::menu_item(move |_, _| probe::named(filter_line(&owner, count, on, theme), move || format!("changes-filter-owner-{ix}"))).on_click(move |_, window, cx| {
                        let named = named.clone();
                        this.update(cx, |this, cx| {
                            this.files.card.menu = None;
                            this.focus_current(window, cx);
                            this.changes_filter_flip_owner(named, cx);
                        })
                        .ok();
                    }),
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gitops::File;

    fn row(path: &str, kind: gitops::Kind) -> Row {
        Row { group: Group::Changes, file: File { path: path.to_string(), from: None, index: None, worktree: Some(kind), conflict: None, untracked: false }, settled: false }
    }

    fn asked(words: &str) -> ChangesFilter {
        ChangesFilter { words: words_of(words), ..ChangesFilter::default() }
    }

    #[test]
    fn nothing_is_left_out_while_nothing_is_asked() {
        let filter = ChangesFilter::default();
        assert!(!filter.on());
        assert!(filter.keeps(&row("src/app.rs", gitops::Kind::Modified), false, true));
        assert!(filter.keeps(&row("tests/app.rs", gitops::Kind::Deleted), true, true));
    }

    #[test]
    fn every_word_narrows_the_files_and_no_capital_matters() {
        let filter = asked("  Chat  VIEW ");
        assert!(filter.on());
        assert!(filter.keeps(&row("src/chat_ui/view_edit.rs", gitops::Kind::Modified), false, true));
        assert!(!filter.keeps(&row("src/chat_ui/rows.rs", gitops::Kind::Modified), false, true), "a path with only one of the words is out");
        assert!(!filter.keeps(&row("src/view.rs", gitops::Kind::Modified), false, true));
        assert!(filter.keeps(&row("Docs/CHAT/Viewer.md", gitops::Kind::Modified), false, true), "the words may be anywhere in the path, in any capitals");
    }

    #[test]
    fn a_renamed_file_is_found_by_the_name_it_had_too() {
        let mut moved = row("src/new_name.rs", gitops::Kind::Renamed);
        moved.file.from = Some("src/old_name.rs".to_string());
        assert!(asked("old_name").keeps(&moved, false, true));
        assert!(asked("new_name").keeps(&moved, false, true));
        assert!(!asked("third").keeps(&moved, false, true));
    }

    #[test]
    fn the_switches_leave_out_deleted_viewed_and_test_files_each_on_its_own() {
        let (gone, kept, test) = (row("src/gone.rs", gitops::Kind::Deleted), row("src/kept.rs", gitops::Kind::Modified), row("tests/kept.rs", gitops::Kind::Modified));
        let mut filter = ChangesFilter::default();
        filter.flip(Hideable::Deleted);
        assert!(filter.on() && filter.switched());
        assert!(!filter.keeps(&gone, false, true) && filter.keeps(&kept, false, true) && filter.keeps(&test, false, true));
        filter.flip(Hideable::Deleted);
        filter.flip(Hideable::Viewed);
        assert!(!filter.keeps(&kept, true, true), "a viewed file is out while viewed files are left out");
        assert!(filter.keeps(&kept, false, true) && filter.keeps(&gone, false, true));
        filter.flip(Hideable::Viewed);
        filter.flip(Hideable::Tests);
        assert!(!filter.keeps(&test, false, true) && filter.keeps(&kept, false, true));
        filter.flip(Hideable::Tests);
        assert!(!filter.on(), "flipped twice is as it began");
    }

    #[test]
    fn a_file_that_is_not_a_chosen_owners_is_out_and_put_back_takes_the_choice_away() {
        let mut filter = ChangesFilter::default();
        filter.owners.insert("@qa".to_string());
        assert!(filter.on() && filter.switched(), "a chosen owner is something asked");
        assert!(!filter.keeps(&row("src/app.rs", gitops::Kind::Modified), false, false));
        assert!(filter.keeps(&row("tests/app.rs", gitops::Kind::Modified), false, true));
        filter.put_back();
        assert!(!filter.on());
    }

    #[test]
    fn put_back_lists_everything_again() {
        let mut filter = asked("zzz");
        filter.flip(Hideable::Deleted);
        filter.flip(Hideable::Tests);
        filter.put_back();
        assert!(!filter.on());
        assert!(filter.keeps(&row("tests/a.rs", gitops::Kind::Deleted), false, true));
    }

    #[test]
    fn a_test_file_is_known_by_its_folder_or_by_its_name() {
        for path in [
            "tests/app.rs",
            "src/tests/app.rs",
            "src/test/app.go",
            "web/__tests__/list.js",
            "spec/models/user_spec.rb",
            "src/parser.test.ts",
            "src/parser.spec.js",
            "pkg/parser_test.go",
            "lib/user_spec.rb",
            "scripts/test_parser.py",
        ] {
            assert!(is_test_path(path), "{path} is a test file");
        }
        for path in ["src/app.rs", "src/testing.rs", "src/contest/app.rs", "docs/tests.md", "latest.rs", "src/test_data.json", "src/attest.rs", "specs.md"] {
            assert!(!is_test_path(path), "{path} is not");
        }
    }

    #[test]
    fn the_words_of_a_box_are_apart_at_any_blank_and_in_lower_case() {
        assert_eq!(words_of("  Src/Chat \t view\n"), vec!["src/chat".to_string(), "view".to_string()]);
        assert!(words_of("   ").is_empty());
    }

    /// A name that was pasted with its letters apart (`и` and a breve, which is what a file that came out of a zip has) is the file that git says with the one character, and the other way round.
    #[test]
    fn a_word_finds_the_file_whichever_way_the_letter_and_its_mark_are_written() {
        // The path as git says it, the name in it written whole, and the same name written in parts.
        const NAMES: [(&str, &str, &str); 3] = [
            ("src/\u{439}\u{43e}\u{433}\u{430}.rs", "\u{439}\u{43e}\u{433}\u{430}", "\u{438}\u{306}\u{43e}\u{433}\u{430}"),
            ("docs/\u{451}\u{436}.md", "\u{451}\u{436}", "\u{435}\u{308}\u{436}"),
            ("caf\u{e9}/menu.txt", "caf\u{e9}", "cafe\u{301}"),
        ];
        for (path, whole, parts) in NAMES {
            let apart = path.replace(whole, parts);
            assert_ne!(apart, path, "the pair is two spellings");
            for (said, typed) in [(path, whole), (path, parts), (apart.as_str(), whole), (apart.as_str(), parts)] {
                assert!(asked(typed).keeps(&row(said, gitops::Kind::Modified), false, true), "{typed:?} is typed, and git says {said:?}");
            }
            let mut moved = row("elsewhere.rs", gitops::Kind::Renamed);
            moved.file.from = Some(path.to_string());
            assert!(asked(parts).keeps(&moved, false, true), "{path:?} is what the file was called");
        }
        let first = NAMES[0];
        assert!(!asked("\u{438}\u{43e}\u{433}\u{430}").keeps(&row(first.0, gitops::Kind::Modified), false, true), "a letter without its mark is another letter");
    }

    /// The two spellings of a letter that every place that looks for a person's words is held against (`testkit::text_folding_pairs::SPELLINGS`): a word finds a file whose name has the letter in
    /// either of them, and a mark typed alone is no letter that is found.
    #[test]
    fn the_filter_takes_the_two_spellings_of_a_letter_for_one() {
        use crate::testkit::text_folding_pairs::{self as pairs, Outcome};
        pairs::spellings("changes filter", |pair| {
            let path = format!("docs/{}", pair.text);
            if asked(pair.query).keeps(&row(&path, gitops::Kind::Modified), false, true) { Outcome::found(Vec::new()) } else { Outcome::not_found() }
        });
    }

    fn row_in(group: Group, path: &str) -> Row {
        Row { group, ..row(path, gitops::Kind::Modified) }
    }

    #[test]
    fn stage_all_of_a_cut_list_takes_the_changed_and_the_new_files_that_are_listed_and_no_other() {
        let rows = [row_in(Group::Conflicts, "a.rs"), row_in(Group::Staged, "b.rs"), row_in(Group::Changes, "c.rs"), row_in(Group::Untracked, "d.rs")];
        assert_eq!(stage_listed(&rows, &[]), vec!["c.rs".to_string(), "d.rs".to_string()], "not the file in conflict and not the one that is staged already");
        assert!(stage_listed(&rows[..2], &[]).is_empty(), "no file that can be staged is listed, so there is nothing to ask of git");
    }

    #[test]
    fn stage_all_of_a_cut_list_takes_the_files_of_the_last_turn_where_the_list_has_that_section() {
        let rows = [row_in(Group::Changes, "c.rs"), row_in(Group::Changes, "e.rs"), row_in(Group::Untracked, "f.rs")];
        assert_eq!(stage_listed(&rows, &["e.rs".to_string()]), vec!["e.rs".to_string()], "the button is on the section of the turn and puts that section's files in");
        assert_eq!(stage_listed(&rows, &["x.rs".to_string()]), vec!["c.rs".to_string(), "e.rs".to_string(), "f.rs".to_string()], "a turn none of whose files is listed has no section, and the button is on the changes");
    }

    #[test]
    fn unstage_all_of_a_cut_list_takes_the_staged_files_that_are_listed_a_renamed_one_under_both_names() {
        let mut moved = row_in(Group::Staged, "new.rs");
        moved.file.from = Some("old.rs".to_string());
        let rows = [row_in(Group::Changes, "c.rs"), row_in(Group::Staged, "b.rs"), moved];
        assert_eq!(unstage_listed(&rows), vec!["b.rs".to_string(), "new.rs".to_string(), "old.rs".to_string()]);
        assert!(unstage_listed(&rows[..1]).is_empty());
    }
}

#[cfg(all(test, feature = "offscreen"))]
#[path = "changes_filter_tests.rs"]
mod changes_filter_tests;
