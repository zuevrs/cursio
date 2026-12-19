//! The strip's scope (`build311_horizontal_project_chip`, his A912a and A912b): the chip at the left of the tabs names ONE project, and the strip shows only the tabs of that
//! project; `All projects`, no scope, is what the strip always showed. The tabs the scope leaves out are not closed: they keep working, and what they ask for is a quiet dot on the
//! chip (and the list's and the rail's own marks). The chip's menu lists the projects that have tabs, with a field that narrows them and opens a folder that was typed, and the
//! two ways to add a project, `Open Folder…` and `Add Computer…`. It has no line for the Sessions (his A1146d): the clock beside the chip is their door, and the list has them as rows of its own.
//!
//! The chip stands where the project's chip stood (it is that chip, now naming the strip's project and not the front tab's): a window with the tabs along the top draws this one
//! and not the old one at the right end; a bar with no strip (the list put away, in its drawer) keeps the old one. A scope is a look and never a place for a tab: the window never
//! moves, closes or hides a tab of its own for it.
//!
//! The list of the vertical tabs has the same chip (`build_vertical_list_project_chip`, his A983a, the answer to a question about the horizontal tabs having a Projects chip and the vertical
//! ones not): the title row of its head holds it, beside the button that puts the list away (his A1283i; it had a second row of its own before), made by the same function (`scope_chip_in`)
//! in the form that the room of the row holds (`chip_form`), reading the same state (`Workspace::strip_scope`), and the list shows only the tabs that the strip would
//! (`sidebar::sections_in`). Its menu is this menu, hung under the chip that was pressed.
//!
//! What this file keeps true is one thing: the tab in front is always in the strip. Whatever puts a tab in front (a notification, the palette, the Board, a hook, ⌘1 to ⌘9 of a tab
//! that is shown) moves the scope to that tab's project in the next frame (`settle_scope`), a tab that closes in front of a scope goes to a tab of the scope while it has one
//! (`keep_to_scope`), and a scope that has no tab left is every project again.

use super::*;
use crate::design::{self, Tone};

/// The layer the chip's menu is drawn in, which is also its probe name (the one place that keeps a menu of the bar: `show_tab_menu`).
pub(super) const LAYER: &str = "strip-scope-menu";
/// How wide the chip is at most, as the project's chip of the bar was.
const CHIP_MOST: f32 = 240.0;
/// A window narrower than this gives the chip no words: the folder and the quiet dot only. It was 480, where the project's chip gave its words up, and 540 is the least width at which
/// the chip with its words and the update chip of five agents (103 points) stand in one bar: at 480 the right group ended 25 points past the window's edge (`bar-more` over it), and
/// the compact chip, 64 points with its gap against about 149, gives back the 85 that a window from 480 to 539 needs. The clock of the Sessions stands before the chip again (a button and
/// its gap, 36 points of the same row), so the width moved by as much, to 576: at 540 the right group ended a point past the edge. The scope is in force all the same, and its name is
/// in the menu (its row is checked) and in the describe.
const COMPACT_UNDER: f32 = 576.0;
/// How wide that chip is: the picture, the dot that an out-of-sight tab may add, and the room round them.
const CHIP_LEAST: f32 = 56.0;
/// What the chip is besides its words: the room round them, the picture, the chevron and the gaps between (`controls::chip`), and the mark or the dot that a project or an
/// out-of-sight tab may add (the bar's chip has `CAPSULE_ROOM` at each end where the list's has `SM`). An estimate, for the buttons at the right to give way before the strip does; the
/// strip itself is laid out by the room it really has.
const CHIP_BESIDES: f32 = 48.0 + 11.0 + 2.0 * (controls::CAPSULE_ROOM - controls::SM);
/// How tall the well of the filter is, as the well of the model menu's search is.
const FIELD: f32 = 28.0;
/// The menu of the bar's chip is at least this wide, and no menu is taller than `MENU_MOST`: more projects than fit scroll. The menu of the list's chip is as wide as the rows under it
/// (`Hang::room`) and never narrower than `MENU_FLOOR`, so that its edges are the rows' own and it does not stand out over the panes.
const MENU_LEAST: f32 = 264.0;
const MENU_FLOOR: f32 = 200.0;
const MENU_MOST: f32 = 424.0;

/// How much of the chip is drawn (`scope_chip_in`): all of it where there is room, less where there is not. The bar's chip is `Words` or `Compact`; the chip of the list's head is `Words`,
/// `Folder` or `Bare` by the room that the head leaves it (`chip_form`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ChipForm {
    /// The folder, the name of the scope, the chevron, and the project's colour and lock.
    Words,
    /// The folder and the chevron: the name is the tooltip's. The head's chip in a column that has no room for the words.
    Folder,
    /// The folder alone, as square as the head's other buttons, with the dot of how the other tabs stand at its corner: the head's chip in the narrowest column.
    Bare,
    /// The folder and the quiet dot, no words, no chevron, no lock and no colour: the bar's chip in a window under `COMPACT_UNDER`.
    Compact,
}

/// The room, in design points, that the chip of the list's head needs for each of its forms: the folder alone is a square like the head's other buttons, the folder and its chevron are
/// 8 + 16 + 4 + 12 + 8 wide, and the words come where the room holds "All projects" (the longest of the two words the chip says before a project is chosen, 66 points) besides what
/// the chip is round them.
pub(super) const BARE_ROOM: f32 = design::rhythm::CONTROL;
pub(super) const FOLDER_ROOM: f32 = 48.0;
pub(super) const WORDS_ROOM: f32 = 116.0;
/// The dot at the corner of the folder in the small forms: its size, and how far it stands from the chip's top and left edge. The folder is as big as the picture of the head's other buttons
/// (`controls::ICON`, 16): in the folder and its chevron it stands 8 from the left, alone in its square it stands in the middle (6), and the dot is on its top right corner in both.
const BADGE: f32 = 6.0;
const BADGE_TOP: f32 = 5.0;
const BADGE_LEFT_FOLDER: f32 = 20.0;
const BADGE_LEFT_BARE: f32 = 18.0;

/// The form of the chip of the list's head in the room `room` that the head leaves it, in design points: the words where the room holds them, else the folder with its chevron, else
/// the folder alone. A room under `BARE_ROOM` holds none: the chip has a row of its own then (`sidebar.rs`).
pub(super) fn chip_form(room: f32) -> ChipForm {
    if room >= WORDS_ROOM {
        ChipForm::Words
    } else if room >= FOLDER_ROOM {
        ChipForm::Folder
    } else {
        ChipForm::Bare
    }
}

/// How the chip is made for the place it stands in (`scope_chip_in`): the bar's, or the list's head.
#[derive(Clone, Copy)]
struct Place {
    form: ChipForm,
    /// The most it is wide, in points.
    widest: f32,
    /// Where its menu hangs from; none is the bar's place (`open_scope_menu`).
    hangs: Option<Hang>,
}

/// Where the list's chip hangs its menu from: `at` is the left edge of the column's rows, in points of the window, two under the head's row, and `room` is the width those rows have
/// between the column's paddings. The menu begins where the rows begin and is at least as wide as they are, so that it covers the rows under it whole: a menu that began at the
/// chip's own edge, or ended inside the column, cut the titles it stood on in the middle of a word.
#[derive(Clone, Copy)]
pub(super) struct Hang {
    pub(super) at: gpui_kit::Point<gpui_kit::Pixels>,
    pub(super) room: f32,
}

// ---- what the menu says, as data ----------------------------------------------------------------------------------------------

/// One project the menu lists, as the window knows it when the menu opens.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Listed {
    pub(super) root: PathBuf,
    pub(super) name: String,
    /// How many tabs are of it, the pinned ones too.
    pub(super) tabs: usize,
    /// The mark of the tab of it that most wants a look, if any does.
    pub(super) status: Option<mark::Status>,
    pub(super) locked: bool,
    /// The colour the person gave the project, drawn as a small mark after its name.
    pub(super) ink: Option<Hsla>,
}

/// What the menu knows of the window: taken once, when it opens (a tab that comes or goes while it is open is seen at the next opening).
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Facts {
    /// The projects that have tabs, in the order of the list (`project_order`: the order of their first tab unless the file says another word).
    pub(super) listed: Vec<Listed>,
    /// How many tabs are of no project: they are `All projects`' alone.
    pub(super) loose: usize,
    pub(super) scope: Option<PathBuf>,
    /// This Mac's window: it has the dialog of a folder and a disk to look in for a folder that was typed. A Computer's window has neither.
    pub(super) local: bool,
    pub(super) home: Option<PathBuf>,
}

impl Facts {
    /// How many tabs the window has.
    pub(super) fn tabs(&self) -> usize {
        self.loose + self.listed.iter().map(|listed| listed.tabs).sum::<usize>()
    }

    /// Whether `All projects` is a row: when there is more than one thing to be all of (several projects, or tabs of no project besides one), and always while a scope is on,
    /// so that the way back out of it is never missing. With one project and nothing else it would only say the project again.
    pub(super) fn shows_all(&self) -> bool {
        self.listed.len() > 1 || self.loose > 0 || self.scope.is_some()
    }
}

/// Where a row leads when it is picked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Target {
    /// `All projects`: no scope.
    All,
    /// The tabs of this project, alone.
    Project(PathBuf),
    /// The folder that was typed, opened as a project as ⌘O does.
    Folder(PathBuf),
    OpenFolder,
    AddComputer,
}

/// One line of the menu under its field, in the order it is drawn.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Line {
    Row(Target),
    /// The hairline between the projects and the doors.
    Rule,
    /// What a field that nothing matches says.
    Nothing,
}

/// The words of a query: lower case, apart at any space. A query of nothing but spaces has none, and every row stays.
pub(super) fn words_of(query: &str) -> Vec<String> {
    query.split_whitespace().map(crate::fold::lower).collect()
}

/// The folder a typed line names when it is written as a path: it begins with `~`, or is an absolute path of this system (`/…`, `C:\…`). A word is none. The disk is not asked
/// here (`typed_folder` asks whether the folder is there), so that what a line means is told without one.
pub(super) fn path_typed(query: &str, home: Option<&Path>) -> Option<PathBuf> {
    let line = query.trim();
    if line.is_empty() {
        return None;
    }
    let path = if line == "~" {
        home?.to_path_buf()
    } else if let Some(rest) = line.strip_prefix("~/").or_else(|| line.strip_prefix("~\\")) {
        home?.join(rest)
    } else {
        PathBuf::from(line)
    };
    path.is_absolute().then_some(path)
}

/// What the menu lists for a query: the folder that was typed (when it is one that is there), `All projects`, the projects whose name has every word, a hairline, and the doors
/// whose words have them. A query narrows every row alike; nothing left says so.
pub(super) fn plan(facts: &Facts, query: &str, typed: Option<PathBuf>) -> Vec<Line> {
    let words = words_of(query);
    let said = |text: &str| {
        let hay = crate::fold::lower(text);
        words.iter().all(|word| hay.contains(word.as_str()))
    };
    let mut lines: Vec<Line> = Vec::new();
    if let Some(path) = typed {
        lines.push(Line::Row(Target::Folder(path)));
    }
    if facts.shows_all() && said(tr!("All projects")) {
        lines.push(Line::Row(Target::All));
    }
    // A project that was given another name is still found by the name of its folder.
    lines.extend(facts.listed.iter().filter(|listed| said(&listed.name) || said(&projects::name_of(&listed.root))).map(|listed| Line::Row(Target::Project(listed.root.clone()))));
    let mut doors: Vec<Target> = Vec::new();
    if facts.local && said(tr!("Open folder\u{2026}")) {
        doors.push(Target::OpenFolder);
    }
    if said(tr!("Add computer\u{2026}")) {
        doors.push(Target::AddComputer);
    }
    if !lines.is_empty() && !doors.is_empty() {
        lines.push(Line::Rule);
    }
    lines.extend(doors.into_iter().map(Line::Row));
    if lines.is_empty() {
        lines.push(Line::Nothing);
    }
    lines
}

/// The scope a window begins with: what the layout kept, for a window whose panes outlive it (its tabs come back with it, so there is a tab of the scope to show) and whose folder is
/// still there. A Computer's folders cannot be looked at from here and are taken as there.
pub(super) fn restored(saved: Option<PathBuf>, persist: bool, this_mac: bool, there: impl Fn(&Path) -> bool) -> Option<PathBuf> {
    saved.filter(|root| persist && (!this_mac || there(root)))
}

/// A row as it is drawn: all its words and marks, taken from the facts when the menu is made, so that the element can be built again at every frame.
#[derive(Clone)]
struct Shown {
    /// The row's probe name.
    name: String,
    icon: &'static str,
    label: String,
    /// What follows the name quietly: the folder, for a project that has the name of another.
    faint: Option<String>,
    count: Option<usize>,
    status: Option<mark::Status>,
    ink: Option<Hsla>,
    locked: bool,
    checked: bool,
    /// The place of the row among the projects, which the dot of its state is told apart by.
    place: u64,
}

impl Shown {
    fn of(pick: &Target, facts: &Facts) -> Shown {
        let plain = |name: &str, icon: &'static str, label: String| Shown {
            name: name.to_string(),
            icon,
            label,
            faint: None,
            count: None,
            status: None,
            ink: None,
            locked: false,
            checked: false,
            place: 0,
        };
        match pick {
            Target::All => Shown { count: Some(facts.tabs()), checked: facts.scope.is_none(), ..plain("strip-scope-all", assets::LIST, tr!("All projects").to_string()) },
            Target::Project(root) => {
                let at = facts.listed.iter().position(|listed| listed.root == *root);
                let listed = at.and_then(|at| facts.listed.get(at));
                let name = listed.map_or_else(|| projects::name_of(root), |listed| listed.name.clone());
                // Two projects of one name are told apart by their folders.
                let twin = facts.listed.iter().filter(|other| other.name == name).count() > 1;
                Shown {
                    faint: twin.then(|| projects::shown(root, facts.home.as_deref())),
                    count: listed.map(|listed| listed.tabs),
                    status: listed.and_then(|listed| listed.status),
                    ink: listed.and_then(|listed| listed.ink),
                    locked: listed.is_some_and(|listed| listed.locked),
                    checked: facts.scope.as_deref() == Some(root.as_path()),
                    place: at.unwrap_or(0) as u64,
                    ..plain(&format!("strip-scope-row-{}", at.unwrap_or(0)), assets::FOLDER, name)
                }
            }
            Target::Folder(path) => {
                let words = tr_f!("Open {folder}", folder = projects::shown(path, facts.home.as_deref()));
                plain("strip-scope-folder", assets::FOLDER_OPEN, words)
            }
            Target::OpenFolder => plain("strip-scope-open-folder", assets::FOLDER_PLUS, tr!("Open folder\u{2026}").to_string()),
            Target::AddComputer => plain("strip-scope-add-computer", assets::SERVER, tr!("Add computer\u{2026}").to_string()),
        }
    }

    /// The row: the picture, the name, and at the right its marks in the order of how much each says (the colour, the lock, how many tabs, how the tabs stand, and the check).
    fn element(&self, theme: Theme) -> gpui_kit::AnyElement {
        let look = controls::MenuLook { icon: Some(self.icon), ..Default::default() };
        let mut line = controls::menu_line(self.label.clone(), look, true, theme);
        if let Some(faint) = &self.faint {
            line = line.child(div().flex_none().max_w(px(120.0)).truncate().text_size(px(11.5)).text_color(theme.text_faint).child(SharedString::from(faint.clone())));
        }
        if let Some(ink) = self.ink {
            line = line.child(widgets::dot(ink, 7.0));
        }
        if self.locked {
            line = line.child(div().flex_none().child(glyph(assets::LOCK, controls::ICON_SMALL, theme.text_faint)));
        }
        if let Some(count) = self.count {
            line = line.child(controls::menu_aside(count.to_string(), &theme));
        }
        if let Some(status) = self.status {
            line = line.child(mark::alone(status, theme, ("strip-scope-row-busy", self.place)));
        }
        if self.checked {
            let name = self.name.clone();
            line = line.child(probe::named(div().flex_none().child(glyph(assets::CHECK, controls::ICON_SMALL, theme.text)), move || format!("{name}-check")));
        }
        let name = self.name.clone();
        probe::named(line, move || name.clone()).into_any_element()
    }
}

/// The row of the field: the magnifier and the words with one hairline under them, as the model menu's search is. It has no box of its own: a box inside the menu's outline was a
/// second outline in a small place. It cannot be chosen and is not lit when it is pointed at.
fn field_item(field: &Entity<Field>, theme: Theme) -> PopupMenuItem {
    let field = field.clone();
    crate::controls::menu_item(move |_, _| {
        let row = div()
            .w_full()
            .h(px(FIELD))
            .mb(px(controls::XS))
            .px(px(controls::SM))
            .flex()
            .items_center()
            .gap(px(controls::SM - 2.0))
            .border_b_1()
            .border_color(design::row_rule(&theme, Tone::Floating))
            .child(glyph(assets::SEARCH, controls::ICON, theme.text_faint))
            .child(div().flex_1().min_w_0().child(field.clone()));
        probe::named(row, || "strip-scope-filter".to_string())
    })
    .disabled(true)
}

/// What a query that nothing matches says: one quiet row that cannot be chosen.
fn nothing_item(theme: Theme) -> PopupMenuItem {
    crate::controls::menu_item(move |_, _| {
        probe::named(
            div().w_full().h(px(controls::MENU_ROW)).flex().items_center().px(px(controls::XS)).text_size(px(12.5)).text_color(theme.text_faint).child(tr!("No project matches")),
            || "strip-scope-nothing".to_string(),
        )
    })
    .disabled(true)
}

/// The folder that a query names as a path, when it is one that is there: a row only where the disk to ask is this Mac's. The menu is made again at every key of the field, so the disk is asked on a thread of its own
/// and waited for a blink (`stuck_disk`, under the folder that holds the typed path): a path on a mount that does not answer is not known to be a folder, and is no row, and no key waits for it.
pub(super) fn typed_folder(query: &str, facts: &Facts) -> Option<PathBuf> {
    path_typed(query, facts.home.as_deref()).filter(|path| facts.local && crate::stuck_disk::is_dir_in("scope", path).unwrap_or(false))
}

/// The menu's rows for `query`, put after what is in `menu` (its field).
fn rows_into(mut menu: PopupMenu, facts: &Facts, query: &str, this: &gpui_kit::WeakEntity<Workspace>, theme: Theme) -> PopupMenu {
    let typed = typed_folder(query, facts);
    for line in plan(facts, query, typed) {
        menu = match line {
            Line::Rule => menu.separator(),
            Line::Nothing => menu.item(nothing_item(theme)),
            Line::Row(pick) => {
                let shown = Shown::of(&pick, facts);
                let this = this.clone();
                menu.item(
                    crate::controls::menu_item(move |_, _| shown.element(theme)).on_click(move |_, window, cx| {
                        let pick = pick.clone();
                        this.update(cx, |this, cx| this.scope_do(pick, window, cx)).ok();
                    }),
                )
            }
        };
    }
    menu
}

/// The arrow down pressed `times` times: the menu cannot be told which row to light, and starts at its first when the arrow is pressed with none lit, which here is the row of
/// the field, that cannot be chosen: the second press goes to the first row (as the model menu's search does).
fn press_down(times: usize, window: &mut Window, cx: &mut gpui_kit::App) {
    for _ in 0..times {
        window.dispatch_action(Box::new(gpui_kit::base::actions::SelectDown), cx);
    }
}

// ---- the window's part --------------------------------------------------------------------------------------------------------

impl Workspace {
    /// Whether the tab at `ix` is left out of the strip by its scope: it is of another project or of none, and is not pinned and not the one in front.
    pub(super) fn out_of_scope(&self, ix: usize) -> bool {
        let Some(tab) = self.tabs.get(ix) else {
            return false;
        };
        tabs::out_of_scope(self.strip_scope.as_deref(), self.tab_group(tab), tab.pinned, ix == self.active)
    }

    /// Whether the tab at `ix` is of the scope's project: any tab is, when there is no scope. A pinned tab of another project is in the strip but is not of the scope.
    fn of_scope(&self, ix: usize) -> bool {
        match self.strip_scope.as_deref() {
            None => true,
            Some(scope) => self.tab_root_at(ix).as_deref() == Some(scope),
        }
    }

    /// What the chip says: the scope's project, or `All projects`.
    pub(super) fn scope_label(&self) -> String {
        match &self.strip_scope {
            Some(root) => self.config.project_label(root),
            None => tr!("All projects").to_string(),
        }
    }

    /// Whether a tab that is in no project is known to be in none: a look at the folders that began after its panes came has ended. A new tab (⌘T opens one in the folder of the pane in
    /// front) is in no project for the moment its folder has not been looked at, and the scope must not be let go of for that moment.
    fn tab_is_loose_for_sure(&self, ix: usize) -> bool {
        let Some(at) = self.projects.at.filter(|_| self.projects.reading.is_none()) else {
            return false;
        };
        self.tabs.get(ix).is_some_and(|tab| self.float.panes(tab).iter().all(|id| self.panes.get(id).is_none_or(|pane| at >= pane.started)))
    }

    /// Keeps the tab in front in the strip, once a frame (called before the strip is laid out): a scope that has no tab left is every project again, and a scope whose project is
    /// not the front tab's follows the front tab, to its project or, for a tab that is in none, to every project. Whatever puts a tab in front reaches here.
    pub(super) fn settle_scope(&mut self, cx: &mut Context<Self>) {
        let Some(scope) = self.strip_scope.clone() else {
            return;
        };
        // A tab that was restored is in no project until the folders of the panes have been looked at, and a scope is not judged by it.
        if self.projects.at.is_none() {
            return;
        }
        // A Computer's folders answer one by one, and the window is waiting while one is out. The tabs of the folders that have answered are known, so the scope goes where the front tab
        // goes, as it does when every folder is known; but a folder that has not answered is not a tab that is in no project, nor a project that has no tab.
        let waiting = self.projects.reading.is_some();
        let front = self.tab_root_at(self.active);
        let next = if !waiting && !(0..self.tabs.len()).any(|ix| self.tab_root_at(ix).as_deref() == Some(scope.as_path())) {
            None
        } else if front.as_deref() == Some(scope.as_path()) || (front.is_none() && !self.tab_is_loose_for_sure(self.active)) {
            // The tab in front is in the scope, or it is in no project for the moment only (its folder has not been looked at yet): the scope stays.
            return;
        } else {
            front
        };
        self.strip_scope = next;
        self.scroll_to_tab(self.active);
        self.touch(cx);
    }

    /// A tab was closed at `closed` (its place before it went): a front tab that is not of the scope is replaced by one that is, while there is one (the one that was in front
    /// there last, else the nearest to the place of the tab that went), so that closing a tab of a scope never shows another project; none left is every project.
    pub(super) fn keep_to_scope(&mut self, closed: usize) {
        let Some(scope) = self.strip_scope.clone() else {
            return;
        };
        if !(0..self.tabs.len()).any(|ix| self.of_scope(ix)) {
            self.strip_scope = None;
            return;
        }
        if self.of_scope(self.active) {
            return;
        }
        let nearest = (0..self.tabs.len()).filter(|ix| self.of_scope(*ix)).min_by_key(|ix| ix.abs_diff(closed));
        if let Some(ix) = self.tab_of_scope(&scope).or(nearest) {
            self.active = ix;
            self.scroll_to_tab(ix);
        }
    }

    /// The tab of the project that the person was in last: the newest of the tabs that were in front (`goto.visited`) that is of it, else its first.
    fn tab_of_scope(&self, scope: &Path) -> Option<usize> {
        let of = |ix: &usize| self.tab_root_at(*ix).as_deref() == Some(scope);
        self.goto
            .visited()
            .iter()
            .filter_map(|id| self.tabs.iter().position(|tab| tab.id == *id))
            .find(of)
            .or_else(|| (0..self.tabs.len()).find(of))
    }

    /// Lets go of a scope whose folder is gone, on this Mac (a Computer's folders cannot be looked at from here): it is every project again.
    /// The folder is asked of the disk on a thread of its own and waited for a blink (`stuck_disk`): one on a mount that does not answer is not known to be gone, so the scope stays for this write.
    pub(super) fn drop_gone_scope(&mut self) {
        if self.machine.is_none() && self.strip_scope.as_deref().is_some_and(|root| crate::stuck_disk::is_dir_in("layout", root) == Some(false)) {
            self.strip_scope = None;
        }
    }

    /// Picks the scope: one project's tabs, or none for every project's. The tab in front goes to the scope's last tab when it is of another project (the keyboard is always in
    /// a tab that is shown), and the strip is put where the front tab is.
    pub(super) fn set_scope(&mut self, scope: Option<PathBuf>, window: &mut Window, cx: &mut Context<Self>) {
        if self.strip_scope == scope {
            return;
        }
        self.strip_scope = scope;
        if let Some(scope) = self.strip_scope.clone()
            && self.tab_root_at(self.active).as_deref() != Some(scope.as_path())
            && let Some(ix) = self.tab_of_scope(&scope)
        {
            self.select_tab_at(ix, window, cx);
        }
        self.scroll_to_tab(self.active);
        self.touch(cx);
        cx.notify();
    }

    /// How the tabs the scope leaves out stand, as ONE mark: the one that most wants a look.
    fn out_of_sight_status(&self, agents: &[rail::Agent], cx: &gpui_kit::App) -> Option<mark::Status> {
        mark::Status::most_pressing(self.tabs.iter().enumerate().filter(|(ix, _)| self.out_of_scope(*ix)).map(|(_, tab)| self.tab_status(tab, agents, cx)))
    }

    /// The mark of the pane of a tab that most wants a look, as its tile in the strip says it.
    fn tab_status(&self, tab: &Tab, agents: &[rail::Agent], cx: &gpui_kit::App) -> Option<mark::Status> {
        let leaves = self.float.panes(tab);
        mark::Status::most_pressing(self.badges_told_by_program(&leaves, agents, cx).iter().map(|badge| badge.status()))
    }

    /// How much of the bar's room the chip takes with the gap after it: its words as wide as they are, up to the most a chip is; in a window under 576 points (`COMPACT_UNDER`) the folder and the dot only.
    pub(super) fn scope_room(&self, window_width: f32) -> f32 {
        if window_width < COMPACT_UNDER {
            return CHIP_LEAST + design::rhythm::BETWEEN_THINGS;
        }
        let words = unicode_width::UnicodeWidthStr::width(self.scope_label().as_str()) as f32;
        (CHIP_BESIDES + words * 6.8).min(CHIP_MOST) + design::rhythm::BETWEEN_THINGS
    }

    /// The chip at the left of the tabs: a folder and the name of the scope (`All projects` for none), a chevron that says it opens a list, the project's colour and lock, and one
    /// quiet dot for how the tabs that are out of the strip stand. A press opens the menu; a right press opens the project's own menu (its lock and its colour), for the scope or,
    /// with none, for the project of the tab in front. In a window under 576 points (`COMPACT_UNDER`) it is the folder and the dot, with no words, no chevron, no lock and no colour.
    pub(super) fn scope_chip(&self, window_width: f32, agents: &[rail::Agent], cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let compact = window_width < COMPACT_UNDER;
        let form = if compact { ChipForm::Compact } else { ChipForm::Words };
        self.scope_chip_in(Place { form, widest: if compact { CHIP_LEAST } else { CHIP_MOST }, hangs: None }, agents, cx)
    }

    /// The same chip in the title row of the list's head (`sidebar.rs`, his A983a, and since his A1283i the one row of the head, beside the button that puts the list away): in the form that
    /// the room `room` that the head leaves it holds (`chip_form`), up to what a chip is at most, and its menu hangs under its own left edge, at `hangs`, where the bar's chip's hangs from the
    /// bar's. A chip that is given a row of its own (the head has no room for the folder beside what the person put in it) is given the width of that row and has its words.
    pub(super) fn scope_chip_in_list(&self, room: f32, hangs: Hang, agents: &[rail::Agent], cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        self.scope_chip_in(Place { form: chip_form(room), widest: room.clamp(BARE_ROOM, CHIP_MOST), hangs: Some(hangs) }, agents, cx)
    }

    /// The one chip, made for the place it stands in: what it says, its press, its right press and its dot are the same wherever it is.
    fn scope_chip_in(&self, place: Place, agents: &[rail::Agent], cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let scope = self.strip_scope.clone();
        let Place { form, widest, hangs } = place;
        let words = form == ChipForm::Words;
        // The head's chip with no room for the words says that a project is chosen by the colour of its folder, and how the other tabs stand by a dot at the folder's corner.
        let small = matches!(form, ChipForm::Folder | ChipForm::Bare);
        let open = self.sidebar.menu.as_ref().is_some_and(|menu| menu.layer == LAYER);
        let locked = words && scope.as_deref().is_some_and(|root| self.is_project_locked(root));
        let colour = if words { self.project_mark(scope.as_deref(), "strip-scope-colour".to_string()) } else { None };
        let folder_ink = if small && scope.is_some() { Some(self.project_ink(scope.as_deref()).unwrap_or(theme.text)) } else { None };
        let (badge, status) = {
            let status = self.out_of_sight_status(agents, cx);
            if small { (status, None) } else { (None, status) }
        };
        // The small forms say in their tip what the words would have said: which project the list is narrowed to.
        let title = if small { widgets::tip_words(&self.scope_label(), 40) } else { tr!("Projects").to_string() };
        let about = scope.clone().or_else(|| self.tab_root_at(self.active));
        // In the bar the chip is a capsule as thick as the capsules of its row (Rex Beta's chip of the project is the thickness of its lights' capsule; the row's one thickness is 30 here, so the chip of a tab is as it was), with the room before its words that a capsule's have (`CAPSULE_ROOM`); the list's head keeps the corner of a control. A strip that hides has the chip in a capsule of its own,
        // which it fills to the rim: it is the whole of the capsule, and lights as it (`strip_capsules::whole_chip`).
        let height = if self.strip_in_capsules() { strip_capsules::whole_chip(self.capsule_height()) } else { self.capsule_height() };
        let shaped = |chip: controls::Chip| {
            if hangs.is_some() { chip.boxed(design::rhythm::CONTROL) } else { chip.capsule(height).px(px(controls::CAPSULE_ROOM)) }
        };
        probe::named(
            shaped(controls::chip("strip-scope-chip", if words { self.scope_label() } else { String::new() }, theme))
                .on(Tone::Ground)
                .icon(assets::FOLDER)
                // With no words the folder is a button's picture, as big as the toggle's and the search's beside it (beside words it is the small one), and it stands in the head's row among
                // them, so it wears their ink: quiet at rest, the quiet ink under the pointer, the text's while the menu is open.
                .when(small, |chip| chip.big_icon().chrome())
                .when(matches!(form, ChipForm::Words | ChipForm::Folder), |chip| chip.chevron())
                .selected(open)
                .bright(scope.is_some())
                .max_w(px(widest))
                // With no words between them the folder and the chevron stand 4 apart (two gaps round the empty words), and the folder alone is as square as the head's other buttons.
                .when(small, |chip| chip.gap(px(if form == ChipForm::Bare { 0.0 } else { 2.0 })))
                // The folder alone is a square of the head's other buttons with its picture in the middle, whatever the picture's size is.
                .when(form == ChipForm::Bare, |chip| chip.w(px(BARE_ROOM)).px(px(0.0)).justify_center())
                .when_some(folder_ink, |chip, ink| chip.tint(ink))
                .children(colour)
                .when(locked, |chip| {
                    chip.child(probe::named(div().flex_none().child(glyph(assets::LOCK, controls::ICON_SMALL, theme.text_faint)), || "strip-scope-lock".to_string()))
                })
                .children(status.map(|status| probe::named(div().flex_none().child(mark::alone(status, theme, ("strip-scope-busy", 0_u64))), || "strip-scope-dot".to_string())))
                // The dot of the small forms stands at the folder's top right corner, over the chip's own face and over no other control.
                .children(badge.map(|status| {
                    probe::named(
                        div().absolute().top(px(BADGE_TOP)).left(px(if form == ChipForm::Bare { BADGE_LEFT_BARE } else { BADGE_LEFT_FOLDER })).child(widgets::dot(status.colour(theme), BADGE)),
                        || "strip-scope-dot".to_string(),
                    )
                }))
                .tooltip(widgets::tip_of(title, Some(tr!("Show the tabs of one project")), theme))
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| this.toggle_scope_menu(hangs, window, cx)))
                .when_some(about, |chip, root| {
                    chip.on_mouse_down(
                        MouseButton::Right,
                        cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                            cx.stop_propagation();
                            this.open_project_menu(root.clone(), event.position, window, cx);
                        }),
                    )
                }),
            || "strip-scope-chip".to_string(),
        )
        .into_any_element()
    }

    /// Opens the menu under the chip that was pressed, or puts it away when it is open. `hangs` is where that chip says its menu hangs from; a chip that says none is the bar's.
    pub(super) fn toggle_scope_menu(&mut self, hangs: Option<Hang>, window: &mut Window, cx: &mut Context<Self>) {
        if self.sidebar.menu.as_ref().is_some_and(|menu| menu.layer == LAYER) {
            self.close_tab_menu(window, cx);
        } else {
            self.open_scope_menu(hangs, window, cx);
        }
    }

    /// The menu, hung from the chip that was pressed: its left edge is where that chip's is and it begins two points under it. The bar's chip is the bar's first thing, after the room
    /// for the window's lights and the clock of the Sessions, when the bar has it (`sessions_clock_room`), and the menu begins under the bar's buttons' row; the list's has its own place to say
    /// (`scope_chip_in_list`), which is not the strip's left edge.
    pub(super) fn open_scope_menu(&mut self, hangs: Option<Hang>, window: &mut Window, cx: &mut Context<Self>) {
        let width = f32::from(crate::scale::viewport(window).width);
        let at = hangs.map(|hang| hang.at).unwrap_or_else(|| {
            // The room before the bar's first piece: the window's buttons' along the top (and their capsule, where the bar has one for them), the foot's own lead at the foot (`bar.rs`, `pad_left`).
            let lead = if self.bar_at_foot() { crate::design::top_row().foot_lead } else { self.bar_lead(window) };
            let left = lead + self.strip_control_room() + self.sessions_clock_room(width);
            gpui_kit::point(gpui_kit::px(left), self.bar_menu_y(window))
        });
        let least = hangs.map_or(MENU_LEAST, |hang| hang.room.max(MENU_FLOOR));
        let (popup, field) = self.scope_popup(least, window, cx);
        self.show_tab_menu(LAYER, None, at, popup, window, cx);
        if let Some(menu) = self.sidebar.menu.as_mut() {
            menu.field = Some(field);
        }
    }

    /// What the menu knows of the window now.
    pub(super) fn scope_facts(&self, cx: &gpui_kit::App) -> Facts {
        let agents = self.agents(cx);
        let mut listed: Vec<Listed> = Vec::new();
        let mut loose = 0;
        for tab in &self.tabs {
            let status = self.tab_status(tab, &agents, cx);
            let Some(root) = self.tab_group(tab) else {
                loose += 1;
                continue;
            };
            match listed.iter_mut().find(|known| known.root == root) {
                Some(known) => {
                    known.tabs += 1;
                    known.status = mark::Status::most_pressing([known.status, status]);
                }
                None => listed.push(Listed {
                    root: root.to_path_buf(),
                    name: self.config.project_label(root),
                    tabs: 1,
                    status,
                    locked: self.is_project_locked(root),
                    ink: self.project_ink(Some(root)),
                }),
            }
        }
        // The projects stand in the menu as the list stands them (`project_order`), held where the list holds them while the pointer is on it.
        if self.config.project_order != crate::config::ProjectOrder::Hand && self.machine.is_none() {
            let roots: Vec<PathBuf> = listed.iter().map(|project| project.root.clone()).collect();
            let refs: Vec<&Path> = roots.iter().map(PathBuf::as_path).collect();
            let ranks: Vec<u8> = self.project_ranks(&refs).into_iter().zip(&refs).map(|(live, root)| self.sidebar.hold.rank(&Self::heading_key(root), live)).collect();
            let mut ranked: Vec<(u8, Listed)> = ranks.into_iter().zip(listed).collect();
            // `sort_by_key` is stable: the projects that rank alike keep the order of their first tab.
            ranked.sort_by_key(|(rank, _)| *rank);
            listed = ranked.into_iter().map(|(_, project)| project).collect();
        }
        Facts { listed, loose, scope: self.strip_scope.clone(), local: self.machine.is_none(), home: crate::procinfo::home() }
    }

    /// The menu: a field that narrows the rows, then the rows (`rows_into`). The field is a row of the menu itself (as the model menu's search is), the keyboard goes to it once the
    /// menu has taken it for its first row, and the first row that is left is the one that is lit when words are typed, so that Return takes it.
    fn scope_popup(&self, least: f32, window: &mut Window, cx: &mut Context<Self>) -> (Entity<PopupMenu>, Entity<Field>) {
        let facts = Rc::new(self.scope_facts(cx));
        let (theme, this) = (self.theme, cx.entity().downgrade());
        // The field is made here, so that the window can hold it while the menu is up: a script's `type` is given to it (`Workspace::type_text`).
        let field = cx.new(|cx| Field::new(tr!("Filter or create\u{2026}"), theme, 12.5, window, cx));
        let held = field.clone();
        let popup = crate::controls::build_menu(window, cx, Some(MENU_MOST), move |menu, window, cx| {
            let menu = menu.min_w(px(least));
            let focus = field.read(cx).focus.clone();
            // The field is given to what makes the rows each time, not kept by it: what the field's listener holds lives as long as the field, and a field that held itself would
            // never be let go of when its menu is shut.
            let build = Rc::new({
                let facts = facts.clone();
                move |menu: PopupMenu, query: &str, field: &Entity<Field>| rows_into(menu.item(field_item(field, theme)), &facts, query, &this, theme)
            });
            {
                let build = build.clone();
                cx.subscribe_in(&field, window, move |menu: &mut PopupMenu, field, _: &FieldEvent, window, cx| {
                    let query = field.read(cx).text().to_string();
                    menu.rebuild(window, cx, |menu, _, _| build(menu, &query, field));
                    let presses = if words_of(&query).is_empty() { 1 } else { 2 };
                    window.defer(cx, move |window, cx| press_down(presses, window, cx));
                })
                .detach();
            }
            // The window gives the keyboard to the first row of a menu when it has put it up, one turn after this: the field takes it after that, so that what is typed is what is
            // searched for, and the first press of the arrow down begins at the first row.
            window.defer(cx, move |window, cx| {
                window.defer(cx, move |window, cx| {
                    focus.focus(window, cx);
                    press_down(1, window, cx);
                });
            });
            build(menu, "", &field)
        });
        (popup, held)
    }

    /// The field of the menu while it is up: what a script types goes to it when it has the keyboard.
    pub(super) fn scope_field(&self) -> Option<Entity<Field>> {
        self.sidebar.menu.as_ref().filter(|menu| menu.layer == LAYER).and_then(|menu| menu.field.clone())
    }

    /// Does what a row of the menu said, and closes the menu.
    pub(super) fn scope_do(&mut self, pick: Target, window: &mut Window, cx: &mut Context<Self>) {
        self.sidebar.menu = None;
        self.focus_current(window, cx);
        match pick {
            Target::All => self.set_scope(None, window, cx),
            Target::Project(root) => self.set_scope(Some(root), window, cx),
            Target::Folder(path) => self.open_folder_chosen(path, window, cx),
            Target::OpenFolder => self.open_folder(window, cx),
            Target::AddComputer => cx.emit(WorkspaceEvent::AddComputer),
        }
        cx.notify();
    }

    /// For a script: the scope and what it leaves out, in a line.
    pub(super) fn scope_report(&self, cx: &gpui_kit::App) -> String {
        let shown = (0..self.tabs.len()).filter(|ix| !self.out_of_scope(*ix)).count();
        let out_of_sight = self.out_of_sight_status(&self.agents(cx), cx).map(|status| format!(", out of sight: {}", format!("{status:?}").to_lowercase())).unwrap_or_default();
        let place = if self.vertical() { "list" } else { "strip" };
        let mut report = format!("strip scope: {} ({shown} of {} tabs in the {place}{out_of_sight})\n", self.scope_label(), self.tabs.len());
        if self.sidebar.menu.as_ref().is_some_and(|menu| menu.layer == LAYER) {
            report.push_str("strip scope menu: open\n");
        }
        report
    }
}
