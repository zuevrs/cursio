//! The two lists that the chips of a new tab open: the recent folders under the chip with the folder, and This Mac and the Computers under the chip that says where the work
//! runs (`build321_new_tab_pickers_work`, the owner's A931d: «эти кнопки директории и машины они вообще хоть где то работают? у меня нигде не кликаются»). The two chips stand
//! on the page of a new tab (`chat_ui::start_page`), on the page of the window with no tab and in the row over the field of an empty Thread (`chat_ui::newroom`), and each press
//! comes here with the place under the chip.
//!
//! A list is the library's menu (`PopupMenu`) in the slot of the tab's menu (`show_tab_menu`, which also gives the keyboard back to the chip when the list goes), so the keys move
//! over the rows, a press on a row is the choice and puts the list away, and the layer is named for the list (`chat-new-folder-menu`, `chat-new-where-menu`), which is what a script
//! finds it by. What is in a list is DATA first (`folder_lines`, `place_lines`: the folders that were worked in lately with no doubles and the chip's own ticked, This Mac first and
//! the Computers after it), and what a choice does is the window's:
//!
//! * a folder re-aims THIS tab: a Thread that has said nothing goes on in the same pane, in that folder, with the words of its field (`replace_chat_in_pane`, as a worktree takes
//!   a Thread in `isolation`), and under a page it is the Thread that a new Thread takes in that folder, with the page shown over it again. No second tab is made. The window with no
//!   tab makes its first one there;
//! * `Choose folder…` is the chooser of this Mac, and a Computer's window has no such line (its folders are its own, and are listed from what it told);
//! * a Computer, pressed on a PAGE, only AIMS the page (`PageAim`, kept by the page's Thread): the chip says that Computer, the list under the folder chip is the folders its tabs are
//!   in (and no `Choose folder…`), the cells stop saying how an agent stands on this Mac, and the window stays where it is. What is started from the page (a cell, Return, the Terminal)
//!   is what goes there (`page_starts_on_computer`): the window goes to the Computer, the tab is made in its own window and the page's tab goes. Pressed in the row over the
//!   field of an empty Thread (`newroom`), where the Thread has begun already, a Computer is gone to as the palette's `Switch to` goes to it, and the tab that was made for nothing
//!   yet goes, so that no empty tab is left behind; `Add another computer` is the Computers page of Settings.

use super::agent_switch::{agent_for_new_thread, as_asked, said_something};
use super::*;
use crate::catalogue;
use crate::chat_ui::agent_list;
use crate::chat_ui::start_page::PageAim;
use crate::design;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{AnyElement, Pixels, Point, WeakEntity, relative};

/// Which of the two lists a chip opens.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Picker {
    /// The folders that were worked in lately, under the chip with the folder.
    Folder,
    /// This Mac and the Computers, under the chip that says where the work runs.
    Place,
}

/// The most folders a list has: the ones that were worked in lately, the chip's own among them.
pub(super) const FOLDERS_MOST: usize = 8;
/// How wide a list is: as wide as the list of agents, so that a folder's name and where it is stand in one line.
const WIDTH: f32 = 280.0;
/// What the library's menu keeps round what is in a row, its padding on each side and the column of the tick (as `chat_ui::agent_list` counts it).
const AROUND: f32 = 42.0;
/// How near the edge of its pane a list stands at most.
const EDGE: f32 = 8.0;

/// A line of the list of folders.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum FolderLine {
    /// A folder to go on in: its name, where it is (the folder it is in, as a person reads a path; nothing for the home folder) and whether it is the chip's own.
    Folder { dir: PathBuf, name: String, parent: String, ticked: bool },
    /// The hairline before the way to a folder that the list does not have.
    Rule,
    /// `Choose folder…`: the chooser of this Mac.
    Choose,
}

/// The list of folders for a chip whose folder is `current`, from the ones that were worked in lately (`recent`, the latest first): each folder once, the chip's own first and
/// ticked, at most `FOLDERS_MOST`, the home folder as `~`; and, where the folder can be chosen with the chooser of this Mac (`local`), a hairline and `Choose folder…` under them.
/// A Computer's list has the folders of that Computer only and no such line.
pub(super) fn folder_lines(recent: &[PathBuf], current: Option<&Path>, home: Option<&Path>, local: bool) -> Vec<FolderLine> {
    // A path is compared by its parts, so that one with a slash at its end is the same folder as the one with none.
    let mut dirs: Vec<&Path> = Vec::new();
    for dir in current.into_iter().chain(recent.iter().map(PathBuf::as_path)) {
        if !dir.as_os_str().is_empty() && !dirs.contains(&dir) {
            dirs.push(dir);
        }
    }
    dirs.truncate(FOLDERS_MOST);
    let mut lines: Vec<FolderLine> = dirs
        .into_iter()
        .map(|dir| {
            let is_home = home == Some(dir);
            let name = if is_home { "~".to_string() } else { projects::name_of(dir) };
            let parent = if is_home { String::new() } else { dir.parent().map(|parent| projects::shown(parent, home)).unwrap_or_default() };
            FolderLine::Folder { dir: dir.to_path_buf(), name, parent, ticked: current == Some(dir) }
        })
        .collect();
    if local {
        if !lines.is_empty() {
            lines.push(FolderLine::Rule);
        }
        lines.push(FolderLine::Choose);
    }
    lines
}

/// A line of the list of places.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum PlaceLine {
    /// This Mac or a Computer: `name` is what going there is told as (`WorkspaceEvent::OpenMachine`), `words` what the row says, `ticked` whether this is where the work runs.
    Machine { name: String, words: String, ticked: bool, mac: bool },
    /// The hairline before the way to a Computer that the list does not have.
    Rule,
    /// `Add another computer`: the Computers page of Settings.
    Add,
}

/// The list of places: This Mac first (`mac` is its name for `OpenMachine` and the words that say it), each Computer the person has in the order they left them in, a hairline and
/// `Add another computer`. The line of the place the work runs at is ticked: This Mac where `here` is none, else the Computer that is named.
pub(super) fn place_lines(mac: (&str, &str), computers: &[String], here: Option<&str>) -> Vec<PlaceLine> {
    let mut lines = vec![PlaceLine::Machine { name: mac.0.to_string(), words: mac.1.to_string(), ticked: here.is_none(), mac: true }];
    for name in computers {
        lines.push(PlaceLine::Machine { name: name.clone(), words: name.clone(), ticked: here == Some(name.as_str()), mac: false });
    }
    lines.push(PlaceLine::Rule);
    lines.push(PlaceLine::Add);
    lines
}

/// Where a list stands across its pane and how wide it is: `at` is the left edge it was asked for (the foot of the chip), `want` the width it likes, the pane is `left` to `right`.
/// The list is as wide as it likes unless the pane has less room (the pane less an `edge` on each side), and its left edge is moved in until it is inside the pane. Everything is
/// in the points that the layout of the window is in.
pub(super) fn stand_inside(at: f32, want: f32, left: f32, right: f32, edge: f32) -> (f32, f32) {
    let room = (right - left - 2.0 * edge).max(0.0);
    let width = want.min(room);
    let first = left + edge;
    let last = (right - edge - width).max(first);
    (at.clamp(first, last), width)
}

/// A quiet heading's cousin for a list that has nothing in it: a few words in the faint ink, no row to be chosen.
fn nothing_row(words: &'static str, theme: Theme, inner: f32) -> AnyElement {
    div().w(px(inner)).h(px(controls::MENU_ROW)).flex().items_center().text_size(px(12.0)).text_color(theme.text_faint).child(words).into_any_element()
}

/// The column of a row that has a picture in front of its words: as wide as the mark of an agent is in the list of agents, so that the words stand where they stand there.
fn picture(path: &'static str, theme: Theme) -> AnyElement {
    div().flex_none().w(px(20.0)).flex().justify_center().child(glyph(path, controls::ICON_SMALL, theme.text_dim)).into_any_element()
}

/// A folder of the list: its name, and where it is at the right in the faint ink (nothing for the home folder). The tick of the chip's own folder is the menu's.
fn folder_row(ix: usize, name: &str, parent: &str, theme: Theme, inner: f32) -> AnyElement {
    let (name, parent) = (SharedString::from(name.to_string()), SharedString::from(parent.to_string()));
    probe::named(
        div()
            .w(px(inner))
            .h(px(controls::MENU_ROW))
            .flex()
            .items_center()
            .gap(px(design::SM))
            .text_size(px(12.5))
            .text_color(theme.text)
            .child(picture(assets::FOLDER, theme))
            .child(div().flex_1().min_w_0().truncate().child(name))
            .when(!parent.is_empty(), |row| row.child(div().flex_none().max_w(relative(0.5)).truncate().text_size(px(11.0)).text_color(theme.text_faint).child(parent))),
        move || format!("chat-new-folder-row-{ix}"),
    )
    .into_any_element()
}

/// The last line of the list of folders: the chooser of this Mac, in the quiet ink as the list of agents has `Add an agent…`.
fn choose_row(theme: Theme, inner: f32) -> AnyElement {
    probe::named(
        div()
            .w(px(inner))
            .h(px(controls::MENU_ROW))
            .flex()
            .items_center()
            .gap(px(design::SM))
            .text_size(px(12.5))
            .text_color(theme.text_dim)
            .child(picture(assets::FOLDER_OPEN, theme))
            .child(div().flex_1().min_w_0().truncate().child(tr!("Choose folder\u{2026}"))),
        || "chat-new-folder-choose".to_string(),
    )
    .into_any_element()
}

/// A place of the list: its picture (a laptop for This Mac, a server for a Computer) and its name.
fn place_row(ix: usize, words: &str, mac: bool, theme: Theme, inner: f32) -> AnyElement {
    let words = SharedString::from(words.to_string());
    probe::named(
        div()
            .w(px(inner))
            .h(px(controls::MENU_ROW))
            .flex()
            .items_center()
            .gap(px(design::SM))
            .text_size(px(12.5))
            .text_color(theme.text)
            .child(picture(if mac { assets::LAPTOP } else { assets::SERVER }, theme))
            .child(div().flex_1().min_w_0().truncate().child(words)),
        move || format!("chat-new-where-row-{ix}"),
    )
    .into_any_element()
}

/// The last line of the list of places: a plus and `Add another computer`, in the quiet ink.
fn add_row(theme: Theme, inner: f32) -> AnyElement {
    probe::named(
        div()
            .w(px(inner))
            .h(px(controls::MENU_ROW))
            .flex()
            .items_center()
            .gap(px(design::SM))
            .text_size(px(12.5))
            .text_color(theme.text_dim)
            .child(picture(assets::PLUS, theme))
            .child(div().flex_1().min_w_0().truncate().child(tr!("Add another computer"))),
        || "chat-new-where-add".to_string(),
    )
    .into_any_element()
}

/// The list of folders as the items of a menu of the library, `width` wide (fixed, so that a long name is cut and does not widen the list). A row is a choice: it asks the window
/// (`me`) for `pane`'s tab to go on in that folder, and `Choose folder…` asks for the chooser.
fn folder_menu(menu: PopupMenu, lines: &[FolderLine], me: &WeakEntity<Workspace>, pane: Option<PaneId>, theme: Theme, width: f32) -> PopupMenu {
    let inner = width - AROUND;
    let mut menu = menu.min_w(px(width)).max_w(px(width)).scrollable(true);
    if lines.iter().all(|line| !matches!(line, FolderLine::Folder { .. })) && !lines.contains(&FolderLine::Choose) {
        return menu.item(PopupMenuItem::element(move |_, _| nothing_row(tr!("No folder yet"), theme, inner)).disabled(true));
    }
    let mut ix = 0;
    for line in lines {
        match line {
            FolderLine::Folder { dir, name, parent, ticked } => {
                let (at, me, dir, name, parent) = (ix, me.clone(), dir.clone(), name.clone(), parent.clone());
                ix += 1;
                menu = menu.item(
                    PopupMenuItem::element(move |_, _| folder_row(at, &name, &parent, theme, inner)).checked(*ticked).on_click(move |_, window, cx| {
                        me.update(cx, |this, cx| this.picked_folder(pane, dir.clone(), window, cx)).ok();
                    }),
                );
            }
            FolderLine::Rule => menu = menu.separator(),
            FolderLine::Choose => {
                let me = me.clone();
                menu = menu.item(PopupMenuItem::element(move |_, _| choose_row(theme, inner)).on_click(move |_, window, cx| {
                    me.update(cx, |this, cx| this.choose_folder(pane, window, cx)).ok();
                }));
            }
        }
    }
    menu
}

/// The list of places as the items of a menu of the library, `width` wide: a Computer or This Mac is gone to, `Add another computer` opens the page of Settings that adds one.
fn place_menu(menu: PopupMenu, lines: &[PlaceLine], me: &WeakEntity<Workspace>, pane: Option<PaneId>, theme: Theme, width: f32) -> PopupMenu {
    let inner = width - AROUND;
    let mut menu = menu.min_w(px(width)).max_w(px(width)).scrollable(true);
    let mut ix = 0;
    for line in lines {
        match line {
            PlaceLine::Machine { name, words, ticked, mac } => {
                let (at, me, name, words, mac) = (ix, me.clone(), name.clone(), words.clone(), *mac);
                ix += 1;
                menu = menu.item(PopupMenuItem::element(move |_, _| place_row(at, &words, mac, theme, inner)).checked(*ticked).on_click(move |_, window, cx| {
                    me.update(cx, |this, cx| this.picked_place(pane, name.clone(), mac, window, cx)).ok();
                }));
            }
            PlaceLine::Rule => menu = menu.separator(),
            PlaceLine::Add => {
                let me = me.clone();
                menu = menu.item(PopupMenuItem::element(move |_, _| add_row(theme, inner)).on_click(move |_, window, cx| {
                    me.update(cx, |this, cx| this.picked_place_add(window, cx)).ok();
                }));
            }
        }
    }
    menu
}

impl Workspace {
    /// The chip with the folder, or the chip that says where the work runs, was pressed in `pane` (the new tab's page, or the row over the field of an empty Thread; none for the page of
    /// the window with no tab): its list opens under the chip, `at` being the foot of what was pressed in the window's own points, kept inside the pane. The keyboard goes to the list
    /// and comes back to the chip when it is put away.
    pub(super) fn open_picker(&mut self, pane: Option<PaneId>, which: Picker, at: Point<Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        let (left, right) = self.room_of(pane, window);
        let (x, width) = stand_inside(crate::scale::design(f32::from(at.x)), WIDTH, left, right, EDGE);
        let at = gpui_kit::point(gpui_kit::px(x), gpui_kit::px(crate::scale::design(f32::from(at.y))));
        // The list goes with the tab it was opened from: a tab that is gone takes it away (`keep_sidebar_menu`).
        let tab = pane.and_then(|id| self.tab_of_pane(id)).and_then(|ix| self.tabs.get(ix)).map(|tab| tab.id);
        let (theme, me) = (self.theme, cx.entity().downgrade());
        let (layer, popup) = match which {
            Picker::Folder => {
                let lines = self.folder_plan(pane, cx);
                ("chat-new-folder-menu", PopupMenu::build(window, cx, move |menu, _, _| folder_menu(menu, &lines, &me, pane, theme, width)))
            }
            Picker::Place => {
                let lines = self.place_plan(pane, cx);
                ("chat-new-where-menu", PopupMenu::build(window, cx, move |menu, _, _| place_menu(menu, &lines, &me, pane, theme, width)))
            }
        };
        self.show_tab_menu(layer, tab, at, popup, window, cx);
    }

    /// Where `pane` stands across the window, from its left edge to its right: the room that a list under one of its chips has. A pane that is in no tile (a float) has the whole window.
    fn room_of(&self, pane: Option<PaneId>, window: &Window) -> (f32, f32) {
        match pane.and_then(|id| self.layout.panes.iter().find(|(tiled, _)| *tiled == id)) {
            Some((_, rect)) => (rect.x, rect.x + rect.w),
            None => (0.0, f32::from(crate::scale::viewport(window).width)),
        }
    }

    /// The folder that the chip of the pane's Thread says it is in: the folder the Thread said it is in (the agent's own word, which is what `ChatView::room_facts` draws), else the one
    /// the pane's program is in. The words (`~/proj`) are made a folder from the home of the disk they are of, this computer's or the Computer's whose window this is (`ChatLog::folder_in`,
    /// the one way from the words of a Thread to a path: the words as they stand are no path).
    pub(super) fn folder_of_pane(&self, id: PaneId, cx: &gpui_kit::App) -> Option<PathBuf> {
        let terminal = self.panes.get(&id)?.terminal.read(cx);
        let home = if self.machine.is_none() { crate::procinfo::home() } else { self.projects.far_home.clone() };
        terminal.chat().and_then(|log| log.folder_in(home.as_deref())).or_else(|| terminal.cwd.clone())
    }

    /// The lines of the list of folders now: what was worked in lately here (on a Computer, what it told), the folder the pane is in as the chip's own (the folder of the first tab
    /// of a window with no tab).
    pub(super) fn folder_plan(&self, pane: Option<PaneId>, cx: &gpui_kit::App) -> Vec<FolderLine> {
        // A page that is aimed at a Computer lists that Computer's folders: the ones its tabs are in, as it told them to the list of tabs (what this window knows of it), with the one that was
        // chosen ticked, and no chooser (that is this Mac's). A Computer that tells none has none to list, and the list says so.
        if let Some(aim) = self.aim_of(pane, cx) {
            let known: Vec<PathBuf> = self.machines.read(cx).tabs_of(&aim.computer).iter().filter_map(|row| row.project.clone()).collect();
            return folder_lines(&known, aim.folder.as_deref(), None, false);
        }
        let local = self.machine.is_none();
        let home = if local { crate::procinfo::home() } else { self.projects.far_home.clone() };
        // The projects that were taken out of the list (`removed`, Settings, Projects) are not among the folders it offers.
        let recent: Vec<PathBuf> = if local {
            projects::listed(self.projects.recents.list(), &[]).into_iter().filter(|root| !self.config.project_removed(root)).collect()
        } else {
            self.projects.recents.list().to_vec()
        };
        let current = match pane {
            Some(id) => self.folder_of_pane(id, cx),
            None => super::start_directory(),
        };
        // The chip's folder may be written another way than the list's (a link, a slash): it is the one of the list that is the same folder, so that it is ticked and listed once.
        let current = current.map(|dir| if local { recent.iter().find(|known| projects::same_folder(known, &dir)).cloned().unwrap_or(dir) } else { dir });
        folder_lines(&recent, current.as_deref(), home.as_deref(), local)
    }

    /// The lines of the list of places now: This Mac, the Computers the person has (open or not) in the order Settings keeps them in, and the way to add one.
    /// The tick is where the work will run: the Computer that the page of `pane` is aimed at, else the window's own place.
    pub(super) fn place_plan(&self, pane: Option<PaneId>, cx: &gpui_kit::App) -> Vec<PlaceLine> {
        let aimed = self.aim_of(pane, cx).map(|aim| aim.computer);
        let here = aimed.as_deref().or(self.machine.as_deref());
        let machines = self.machines.read(cx);
        let words = self.this_mac_label();
        let own = machines.chips.iter().find(|chip| !chip.is_remote()).map_or_else(|| words.clone(), |chip| chip.name.to_string());
        let mut computers: Vec<String> = machines.chips.iter().filter(|chip| chip.is_remote()).map(|chip| chip.name.to_string()).collect();
        computers.extend(machines.unopened().map(|known| known.name.to_string()));
        let computers = crate::machine_order::sorted(computers, &self.config.machine_order, |name| name.as_str());
        place_lines((&own, &words), &computers, here)
    }

    /// A folder was chosen in the list: the list goes first, and the tab goes on there.
    fn picked_folder(&mut self, pane: Option<PaneId>, dir: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        self.close_tab_menu(window, cx);
        self.aim_at_folder(pane, dir, window, cx);
    }

    /// `Choose folder…`: the list goes, and the chooser of this Mac opens (a script answers it with `answer_paths`); what it answers goes the way a folder of the list does.
    fn choose_folder(&mut self, pane: Option<PaneId>, window: &mut Window, cx: &mut Context<Self>) {
        self.close_tab_menu(window, cx);
        if self.machine.is_some() {
            return;
        }
        let asked = cx.prompt_for_paths(gpui_kit::PathPromptOptions { files: false, directories: true, multiple: false, prompt: Some(tr!("Choose").into()) });
        cx.spawn_in(window, async move |this, cx| {
            if let Ok(Ok(Some(paths))) = asked.await
                && let Some(path) = paths.into_iter().next()
            {
                let _ = this.update_in(cx, |this, window, cx| this.aim_at_folder(pane, path, window, cx));
            }
        })
        .detach();
    }

    /// The tab of `pane` goes on in `dir`: the Thread in it, which has said nothing, is started again there in the same pane with the words of its field (`replace_chat_in_pane`), and no
    /// second tab is made. Under a page the Thread is the one that a new Thread takes in that folder (the agent last used there, else the settings' own, else the first that is ready)
    /// and the page is shown over it again; any other Thread goes on with its own agent. With no pane (the window with no tab) the first tab is made there, as a page. A folder of this Mac
    /// that is gone, or cannot be read, is said in one line and nothing is changed; a folder is remembered as a project as `Open Folder…` remembers it.
    pub(super) fn aim_at_folder(&mut self, pane: Option<PaneId>, dir: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        // The folder of a page that is aimed at a Computer is that Computer's: it is only noted on the page (the Thread under it is this Mac's and is not started again), and the tab that
        // starts there begins in it. The page of the window with no tab is the same: it has no Thread under it, and no first tab is made here for a folder of a Computer.
        if pane.is_none() && self.aim_empty_page_at_folder(dir.clone(), cx) {
            return;
        }
        if let Some(page) = pane
            && let Some(chat) = self.panes.get(&page).filter(|held| held.page).and_then(|held| held.chat.clone())
            && let Some(mut aim) = chat.read(cx).page_aim().cloned()
        {
            aim.folder = Some(dir);
            chat.update(cx, |chat, cx| chat.aim_page(Some(aim), cx));
            return;
        }
        let local = self.machine.is_none();
        let home = if local { crate::procinfo::home() } else { self.projects.far_home.clone() };
        if local && let Some(trouble) = super::project_follow::folder_trouble(&dir) {
            cx.emit(WorkspaceEvent::Tell(format!("{} {trouble}.", projects::shown(&dir, home.as_deref()))));
            return;
        }
        let Some(pane) = pane else {
            self.remember_started_in(&dir, cx);
            self.open_page_tab_in(Some(dir), window, cx);
            return;
        };
        let now = self.folder_of_pane(pane, cx);
        let Some((page, command, said)) = self.panes.get(&pane).map(|held| {
            let terminal = held.terminal.read(cx);
            (held.page, terminal.chat_command().map(str::to_string), terminal.chat().is_some_and(said_something))
        }) else {
            return;
        };
        // A Thread that has said something stays where it is: its chips are not drawn then, and this is a list that was out of date. The folder it is in already is nothing to change.
        if said || now.as_deref().is_some_and(|now| projects::same_folder(now, &dir)) {
            return;
        }
        let who = self.panes.get(&pane).and_then(|held| held.terminal.read(cx).chat().map(|log| log.who.clone())).unwrap_or_default();
        let chosen = if page { self.entry_for_new_thread_in(Some(&dir), cx) } else { None };
        let (line, named) = match (chosen, command) {
            (Some(entry), _) => (entry.start_line_with_starts(&self.config), entry.name),
            (None, Some(command)) => (command, who),
            (None, None) => {
                self.say_why(pane, tr!("There is no agent to start in that folder").to_string(), true, cx);
                return;
            }
        };
        let Some(new) = self.replace_chat_in_pane(pane, &line, Some(dir.clone()), named, &[], String::new(), None, None, window, cx) else { return };
        if local {
            self.remember_started_in(&dir, cx);
            let found = self.find_project(&dir, home.as_deref());
            if let Some(held) = self.panes.get_mut(&new) {
                held.project = found;
            }
        }
        if page {
            self.show_page(new, window, cx);
        }
        self.touch(cx);
        cx.notify();
    }

    /// The agent that a new Thread takes in the folder `dir`: the one last used in its project, else the one the settings of the folder name, else the first that is ready
    /// (`agent_for_new_thread`), the rule that a new tab follows; an agent whose Thread here ended at the card that asks to sign in is passed over (`as_asked`).
    fn entry_for_new_thread_in(&self, dir: Option<&Path>, cx: &gpui_kit::App) -> Option<catalogue::Entry> {
        let merged = catalogue::merged(&self.config);
        let dirs = agents::search_dirs();
        let signed_out = self.signed_out_here(cx);
        let state_of = |entry: &catalogue::Entry| as_asked(entry, catalogue::standing(entry, &dirs, &self.found), &signed_out);
        let root = self.memory_key_of(dir);
        let last = root.as_deref().and_then(|root| self.projects.agents.of(root));
        let named = self.settings_in(dir).default_chat_agent;
        agent_for_new_thread(&merged.entries, named.as_deref(), last, self.projects.agents.latest(), &state_of).cloned()
    }

    /// The page in `pane` and where it is aimed: none for a pane that is no page (or a page of a Computer's own window, which has none), and for a page that is for this Mac.
    fn page_aim(&self, pane: PaneId, cx: &gpui_kit::App) -> Option<PageAim> {
        let held = self.panes.get(&pane).filter(|held| held.page)?;
        held.chat.as_ref()?.read(cx).page_aim().cloned()
    }

    /// Where the page that the chips of `pane` are on is aimed: the page of the pane's Thread, or, for no pane, the page of the window with no tab (`aim_empty_page`).
    fn aim_of(&self, pane: Option<PaneId>, cx: &gpui_kit::App) -> Option<PageAim> {
        match pane {
            Some(id) => self.page_aim(id, cx),
            None => self.empty_aim().cloned(),
        }
    }

    /// A place was chosen in the list of a PAGE: the page is aimed there, or at this Mac again, and nothing else moves (the window stays on the page, no tab opens or goes). The Computer it was
    /// aimed at before keeps the folder that was chosen for it.
    fn aim_page(&mut self, pane: PaneId, name: String, mac: bool, cx: &mut Context<Self>) {
        let Some(chat) = self.panes.get(&pane).and_then(|held| held.chat.clone()) else { return };
        let aim = (!mac).then(|| {
            let kept = chat.read(cx).page_aim().filter(|aim| aim.computer == name).cloned();
            kept.unwrap_or(PageAim { computer: name, folder: None })
        });
        chat.update(cx, |chat, cx| chat.aim_page(aim, cx));
        cx.notify();
    }

    /// A cell of the page of `pane` was chosen while the page is aimed at a Computer: what it names is started THERE. The window is told (`WorkspaceEvent::StartOnComputer`, which the shell
    /// answers by bringing that Computer to the front, opening it first when it is not open, and starting the tab in its own window, in the folder that was chosen, with the words that
    /// were typed), and the page's tab goes as the tab made for nothing goes when a Computer is gone to (`untouched_tab_of`), if another tab stays. With ⌥ the page stays as it was, aimed
    /// as it is. The Browser is this Mac's whatever the page is aimed at, so its cell is not taken here. Whether the choice was taken.
    pub(super) fn page_starts_on_computer(&mut self, pane: PaneId, id: &str, alt: bool, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if id == agent_list::BROWSER {
            return false;
        }
        let Some(aim) = self.page_aim(pane, cx) else { return false };
        let words = self.panes.get(&pane).and_then(|held| held.chat.clone()).map(|chat| chat.update(cx, |chat, _| chat.take_page_words())).unwrap_or_default();
        let made_for_nothing = (!alt && self.tabs.len() > 1).then(|| self.untouched_tab_of(pane, cx)).flatten();
        cx.emit(WorkspaceEvent::StartOnComputer { computer: aim.computer, id: id.to_string(), folder: aim.folder, words });
        if let Some(ix) = made_for_nothing {
            self.close_tab_at(ix, window, cx);
        }
        true
    }

    /// A place was chosen in the list: the list goes first. On a PAGE the place only AIMS it (`aim_page`). In the row over the field of an empty Thread, where the Thread has begun and the choice
    /// moves it: where the work runs already, nothing else is done; else the window goes to that place as the palette's `Switch to` goes to it, and the tab that was made for nothing yet
    /// (a Thread that has said nothing and has no words in its field) goes, if another tab stays: no empty tab is left behind. A Computer's window never closes its tab for this (the last
    /// tab of a Computer's window ends the connection).
    fn picked_place(&mut self, pane: Option<PaneId>, name: String, mac: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.close_tab_menu(window, cx);
        if let Some(page) = pane.filter(|id| self.machine.is_none() && self.panes.get(id).is_some_and(|held| held.page)) {
            self.aim_page(page, name, mac, cx);
            return;
        }
        // The page of the window with no tab, in a window of this Mac, is aimed as the page of a tab is: the window does not go to the Computer, there is no tab to take away.
        if pane.is_none() && self.machine.is_none() {
            self.aim_empty_page(name, mac, cx);
            return;
        }
        let here = self.machine.as_deref();
        if (mac && here.is_none()) || here == Some(name.as_str()) {
            return;
        }
        let made_for_nothing = pane.filter(|_| self.machine.is_none() && self.tabs.len() > 1).and_then(|id| self.untouched_tab_of(id, cx));
        cx.emit(WorkspaceEvent::OpenMachine(name));
        if let Some(ix) = made_for_nothing {
            self.close_tab_at(ix, window, cx);
        }
    }

    /// `Add another computer`: the list goes, and the Computers page of Settings opens.
    fn picked_place_add(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.close_tab_menu(window, cx);
        cx.emit(WorkspaceEvent::AddComputer);
    }

    /// The place in the list of tabs of the tab that holds only the pane `id`, when that pane is what a person made for nothing yet: a page that was not answered, or a Thread that has
    /// said nothing and has nothing written in its field.
    fn untouched_tab_of(&self, id: PaneId, cx: &gpui_kit::App) -> Option<usize> {
        let ix = self.tab_of_pane(id)?;
        let tab = self.tabs.get(ix)?;
        if self.float.panes(tab).as_slice() != [id] {
            return None;
        }
        let held = self.panes.get(&id)?;
        let blank = !said_something(held.terminal.read(cx).chat()?) && !held.chat.as_ref().is_some_and(|chat| chat.read(cx).has_draft(cx));
        blank.then_some(ix)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dirs(names: &[&str]) -> Vec<PathBuf> {
        names.iter().map(PathBuf::from).collect()
    }

    fn folder_of(line: &FolderLine) -> Option<(&Path, &str, bool)> {
        match line {
            FolderLine::Folder { dir, name, ticked, .. } => Some((dir.as_path(), name.as_str(), *ticked)),
            _ => None,
        }
    }

    #[test]
    fn the_folders_are_the_recent_ones_each_once_with_the_chips_own_first_and_ticked() {
        let recent = dirs(&["/w/api", "/w/web", "/w/api", "/w/web/", "/w/docs"]);
        let lines = folder_lines(&recent, Some(Path::new("/w/web")), Some(Path::new("/Users/me")), true);
        let folders: Vec<_> = lines.iter().filter_map(folder_of).collect();
        assert_eq!(folders, [(Path::new("/w/web"), "web", true), (Path::new("/w/api"), "api", false), (Path::new("/w/docs"), "docs", false)], "no folder twice, the chip's own first");
        assert_eq!(&lines[3..], [FolderLine::Rule, FolderLine::Choose], "a hairline and the chooser of this Mac close the list");
    }

    #[test]
    fn a_chips_folder_that_is_not_among_the_recent_ones_is_listed_and_ticked_too() {
        let lines = folder_lines(&dirs(&["/w/api"]), Some(Path::new("/tmp/scratch")), None, true);
        assert_eq!(folder_of(&lines[0]), Some((Path::new("/tmp/scratch"), "scratch", true)));
        assert_eq!(folder_of(&lines[1]), Some((Path::new("/w/api"), "api", false)));
    }

    #[test]
    fn the_list_has_at_most_eight_folders_and_the_chips_own_is_one_of_them() {
        let many: Vec<PathBuf> = (0..20).map(|n| PathBuf::from(format!("/w/p{n}"))).collect();
        let lines = folder_lines(&many, Some(Path::new("/w/p15")), None, true);
        let folders: Vec<_> = lines.iter().filter_map(folder_of).collect();
        assert_eq!(folders.len(), FOLDERS_MOST);
        assert_eq!(folders[0], (Path::new("/w/p15"), "p15", true), "the chip's own is in, though twelve folders were worked in before it was");
        assert!(folders[1..].iter().all(|(_, _, ticked)| !ticked));
    }

    #[test]
    fn the_home_folder_is_said_as_a_tilde_and_a_folder_says_where_it_is() {
        let home = Path::new("/Users/me");
        let lines = folder_lines(&dirs(&["/Users/me/work/api", "/srv/shared"]), Some(home), Some(home), true);
        let [FolderLine::Folder { name: first, parent: first_parent, ticked, .. }, FolderLine::Folder { name: second, parent: second_parent, .. }, FolderLine::Folder { parent: third_parent, .. }, ..] = lines.as_slice() else {
            panic!("three folders first: {lines:?}")
        };
        assert_eq!((first.as_str(), first_parent.as_str(), *ticked), ("~", "", true), "the home folder is `~`, and is nowhere else");
        assert_eq!((second.as_str(), second_parent.as_str()), ("api", "~/work"), "a folder under home says where it is the way a path is read");
        assert_eq!(third_parent, "/srv");
    }

    #[test]
    fn a_computers_folders_have_no_chooser_and_a_list_with_nothing_has_no_hairline() {
        let lines = folder_lines(&dirs(&["/home/dev/api"]), Some(Path::new("/home/dev/api")), Some(Path::new("/home/dev")), false);
        assert_eq!(lines.len(), 1, "the Computer's folder, and no `Choose folder…`: the chooser is this Mac's");
        assert!(folder_lines(&[], None, None, false).is_empty());
        assert_eq!(folder_lines(&[], None, None, true), [FolderLine::Choose], "no folder yet on this Mac: the chooser alone, with no hairline over it");
    }

    #[test]
    fn the_places_are_this_mac_first_then_the_computers_and_the_way_to_add_one_last() {
        let computers = vec!["studio".to_string(), "build".to_string()];
        let lines = place_lines(("MacBook-Pro", "This Mac"), &computers, None);
        assert_eq!(
            lines,
            [
                PlaceLine::Machine { name: "MacBook-Pro".into(), words: "This Mac".into(), ticked: true, mac: true },
                PlaceLine::Machine { name: "studio".into(), words: "studio".into(), ticked: false, mac: false },
                PlaceLine::Machine { name: "build".into(), words: "build".into(), ticked: false, mac: false },
                PlaceLine::Rule,
                PlaceLine::Add,
            ]
        );
        let on_build = place_lines(("MacBook-Pro", "This Mac"), &computers, Some("build"));
        let ticked: Vec<&str> = on_build.iter().filter_map(|line| match line {
            PlaceLine::Machine { words, ticked: true, .. } => Some(words.as_str()),
            _ => None,
        }).collect();
        assert_eq!(ticked, ["build"], "where the work runs is the one that is ticked, and This Mac is not");
        assert_eq!(place_lines(("m", "This Mac"), &[], None).len(), 3, "with no Computer: This Mac, the hairline, the way to add one");
    }

    #[test]
    fn a_list_stands_inside_its_pane_at_every_width_it_has() {
        let edge = EDGE;
        for width in [200.0_f32, 300.0, 410.0, 500.0, 700.0] {
            for at in [0.0_f32, 20.0, width / 2.0, width - 10.0, width + 40.0] {
                let (x, wide) = stand_inside(at, WIDTH, 0.0, width, edge);
                assert!(x >= edge - 0.001 && x + wide <= width - edge + 0.001, "pane {width}, asked at {at}: stands {x}..{}", x + wide);
                assert!((0.0..=WIDTH).contains(&wide));
            }
        }
        assert_eq!(stand_inside(50.0, WIDTH, 0.0, 700.0, edge), (50.0, WIDTH), "where there is room it stands where it was asked for, as wide as it likes");
        assert_eq!(stand_inside(380.0, WIDTH, 0.0, 410.0, edge), (122.0, WIDTH), "at 410 points a list asked for at the right edge is moved in whole");
        assert_eq!(stand_inside(30.0, WIDTH, 100.0, 300.0, edge), (108.0, 184.0), "a pane of 200 points gives its room less an edge on each side, from its own left edge");
    }
}
