//! The Browser as a kind of tab, as the Terminal is one (`build294_browser_is_a_tab`; the owner's "the browser can be made a tab like the terminal").
//!
//! WHAT IT IS. A pane of the Browser kind is a pane like every other of its tab: it stands in the split beside a Thread, takes the keyboard, is zoomed, carried to another
//! tab and closed as the others are, and its tab is a row of the lists with the globe for its mark and the page's title for its name. What it shows is the window's one
//! browser (`Browser`, above): the page that an agent drives with `cursio browser`, with its strip of pages (where there is more than one) and the line of what the agent does. Its head is
//! the tile and the address at rest, because the address is what asks for the person, as the name and the waiting dot of a Thread do (fix401); with the pointer on it back, forward
//! and reload come in at the left of the address, which stands to the right of them (`BrowserHead`).
//!
//! WHAT IT IS MADE OF. The pane model has one kind of pane, a program that a session server runs, so a Browser pane keeps a plain shell under it that nobody sees, as the new
//! tab's page keeps a Thread under it (`Pane::page`). The shell is what the pane's number, its tab, its closing and its place in the split are made of; what is drawn in the
//! pane's place is this module's, and what the keyboard is given is the browser's page or its address (`Pane::focus_handle`, `Pane::holds_keyboard`).
//!
//! ONE BROWSER, SEVERAL PLACES. The window has one browser: one page that is looked at, however many panes of the kind there are. A tab that holds more than one (a pane that
//! was carried into the tab of another) draws the page in the one that has the keyboard, or the first, and says in the others where it is (`browser_holder`).
//!
//! WHO MAKES ONE. The person does, with the tile `Browser` of the new tab's page and the palette's `New Browser tab`. A program does too, and the window has no other place to
//! show a page in: a page that an agent opens (its `browser` tool, `cursio browser open`) is shown by the Browser's tab, or by a tab that is made for it behind the one in front
//! and told of (`browser_opened_by_a_program`; not with `browser_panel = manual`); and a link of a Thread (the preview of a local address) opens a pane beside that Thread when
//! its pane has the room for both, and a tab when it has not (`open_browser_beside`).

use super::*;

/// Where the keyboard is when a pane is the Browser: the page, and the field that the address is typed in. Both belong to the window's one browser and are the same in
/// every pane of the kind.
pub(in crate::workspace) struct BrowserSeat {
    /// The page: keys that are not the window's go to the web page from here (`Browser::focus`).
    pub(in crate::workspace) page: FocusHandle,
    /// The address field, while it is typed in (`Browser::field`).
    pub(in crate::workspace) address: FocusHandle,
}

/// What the tab of a Browser pane is called, in the lists and in the tab's own place: the page's title; where it is when it has none; and `Browser` before any page.
pub(in crate::workspace) fn tab_name(title: &str, url: &str) -> String {
    let title = title.trim();
    if !title.is_empty() {
        return title.to_string();
    }
    let address = shown_address(url);
    if address.is_empty() { NAME.to_string() } else { address }
}

/// What the Browser is called where there is no page: the word of the tile, the palette's line and the row's name before a page has a title.
pub(in crate::workspace) const NAME: &str = "Browser";

/// How wide a pane of the Browser must be for its head to hold the buttons that read the page for an agent (Inspect, Area) and the one that opens it outside: below this the
/// address keeps the room.
const TOOLS_WIDE: f32 = 520.0;

/// How wide a pane of the Browser must be for its head to hold the buttons that split it: below this the menu of the head has them.
const SPLITS_WIDE: f32 = 380.0;

/// What the first row of a Browser head has after the tile, each part built by the window (it knows the page and takes the presses) and put in its place by `BrowserHead`.
struct Bar {
    /// Back, forward and reload (stop): drawn only with the pointer on the head, while the address is typed in and while a menu of the head is open.
    arrows: Vec<gpui_kit::AnyElement>,
    /// The address.
    address: gpui_kit::AnyElement,
    /// The plus that opens a tab, where the strip of tabs is not drawn (`strip_wanted`): the first of the right group.
    newtab: Option<gpui_kit::AnyElement>,
    /// The tools that read the page for an agent, where the pane is wide enough for them (`TOOLS_WIDE`).
    tools: Option<gpui_kit::AnyElement>,
}

/// The head of a pane of the Browser as it is drawn (his A1020, A1021a and the form's way B, 2026-11-19). At rest it is the tile and the address and nothing more; the page's tools, the
/// pane's own buttons and the rest of the right group come with the pointer on the head (`pane_view::with_head`), and with the pointer the three arrows come in at the left of the address,
/// which stands to the right of them. The arrows are not clear at rest, they are not drawn: a part that is only clear keeps its room and leaves a hole before the address. They stay while the
/// address is typed in, so that the field does not move under the caret when the pointer goes, and while a menu of the head is open (`keep`). Where the pointer is on the head is what GPUI says
/// of the head's box (`on_hover`), held in a state that lives and ends with the head's own drawing: a head that was put away and drawn again does not come back with the arrows on a
/// pointer that went in between. The change is one jump, in the frame after the pointer came or went.
#[derive(IntoElement)]
struct BrowserHead {
    pane: PaneId,
    /// The head's box with its place, its looks and its presses, and no children yet.
    head: Stateful<gpui_kit::Div>,
    /// What stands before the bar: the room of a window's buttons where the head is the corner of a window in one row, then the tile.
    before: Vec<gpui_kit::AnyElement>,
    bar: Bar,
    /// The arrows are drawn whatever the pointer does.
    keep: bool,
    height: f32,
    /// The pane's own buttons, at the right end.
    controls: gpui_kit::AnyElement,
}

impl gpui_kit::RenderOnce for BrowserHead {
    fn render(self, window: &mut Window, cx: &mut gpui_kit::App) -> impl IntoElement {
        let BrowserHead { pane, head, before, bar, keep, height, controls } = self;
        let pointed = window.use_keyed_state(("browser-head-pointed", pane), cx, |_, _| false);
        let drawn = keep || *pointed.read(cx);
        let Bar { arrows, address, newtab, tools } = bar;
        let row = div()
            .flex_none()
            .h(px(height))
            .flex()
            .items_center()
            .gap(px(crate::design::rhythm::BETWEEN_BUTTONS))
            .children(drawn.then_some(arrows).into_iter().flatten())
            .child(address)
            .children(newtab)
            .children(tools);
        head.on_hover(move |on, _, cx| put_pointed(&pointed, *on, cx))
            .children(before)
            .child(div().flex_1().min_w_0().child(row))
            .child(controls)
    }
}

/// Puts where the pointer is (on the head or not) into the state that `BrowserHead` is drawn by, and wakes the view that draws it where that changed.
fn put_pointed(state: &Entity<bool>, now: bool, cx: &mut gpui_kit::App) {
    if *state.read(cx) != now {
        state.update(cx, |state, cx| {
            *state = now;
            cx.notify();
        });
    }
}

impl Workspace {
    /// Whether the pane `id` is the Browser.
    pub(in crate::workspace) fn is_browser_pane(&self, id: PaneId) -> bool {
        self.panes.get(&id).is_some_and(|pane| pane.browser.is_some())
    }

    /// The pane of the Browser kind that the window has: the one in the tab in front when it has one, else the first of them. None when there is none, which is when the
    /// browser is not shown at all.
    pub(in crate::workspace) fn browser_pane(&self) -> Option<PaneId> {
        let here = self.tabs.get(self.active).and_then(|tab| self.float.panes(tab).into_iter().find(|id| self.is_browser_pane(*id)));
        here.or_else(|| self.panes.iter().filter(|(_, pane)| pane.browser.is_some()).map(|(id, _)| *id).min())
    }

    /// The panes of the Browser kind that the tab in front draws now: its tiles, or the one that is zoomed (a float is never one, `float_hand`).
    fn browser_panes_shown(&self) -> Vec<PaneId> {
        let Some(tab) = self.tabs.get(self.active) else { return Vec::new() };
        let leaves = match layout::keep_zoom(tab.zoomed, &tab.root) {
            Some(zoomed) => vec![zoomed],
            None => tab.root.leaves(),
        };
        leaves.into_iter().filter(|id| self.is_browser_pane(*id)).collect()
    }

    /// The pane that draws the page of the browser now: the one of the tab in front that has the keyboard, else the first of them in the order of the split. The page is drawn
    /// once, and so is its keyboard handle; a pane that is not it says where the page is. None where the tab in front has no pane of the Browser.
    pub(in crate::workspace) fn browser_holder(&self) -> Option<PaneId> {
        let shown = self.browser_panes_shown();
        let focused = self.tabs.get(self.active).map(|tab| tab.focused)?;
        shown.iter().copied().find(|id| *id == focused).or_else(|| shown.first().copied())
    }

    /// Whether the browser is drawn now: in a pane of the Browser kind that the tab in front draws.
    pub(in crate::workspace) fn browser_shown(&self) -> bool {
        self.browser_holder().is_some()
    }

    /// What the tab and the head of the Browser say it is: the page's title (`tab_name`).
    pub(in crate::workspace) fn browser_name(&self) -> String {
        tab_name(&self.browser.at.title, &self.browser.at.url)
    }

    /// The address of the page that is open, as the browser last said it: empty before there is a page.
    pub(in crate::workspace) fn browser_page_url(&self) -> &str {
        &self.browser.at.url
    }

    /// The pane `id` has the keyboard seat of the Browser (`BrowserSeat`): it is the Browser, and nothing else of it is done. Whether it was a pane is the answer.
    fn seat_browser(&mut self, id: PaneId, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let field = self.browser_field(window, cx);
        let address = field.read(cx).focus.clone();
        let page = self.browser.focus.clone();
        let Some(pane) = self.panes.get_mut(&id) else { return false };
        pane.browser = Some(BrowserSeat { page, address });
        pane.page = false;
        true
    }

    /// The pane `id` is the Browser from now on: it keeps its place, its number and its tab, and the shell that it had is hidden under what the browser draws. The browser is
    /// looked for (`browser_follow`) and the keyboard is in the page, as a Terminal's is in its screen.
    pub(in crate::workspace) fn make_browser(&mut self, id: PaneId, window: &mut Window, cx: &mut Context<Self>) {
        if !self.seat_browser(id, window, cx) {
            return;
        }
        self.browser.used = true;
        self.browser_follow(cx);
        self.focus_current(window, cx);
        self.touch(cx);
        cx.notify();
    }

    /// The numbers of the panes that are the Browser, for the layout (`State::browsers`).
    pub(in crate::workspace) fn browsers_saved(&self) -> Vec<u32> {
        let mut saved: Vec<u32> = self.tabs.iter().flat_map(|tab| self.float.panes(tab)).filter(|id| self.is_browser_pane(*id)).collect();
        saved.sort_unstable();
        saved.dedup();
        saved
    }

    /// The panes that a restored layout names as the Browser are the Browser again, as the panes that they are now. `mapped` are the saved numbers of the tab's panes and the
    /// panes that they came back as, and `saved` the numbers of the layout. Nothing else is done: the window is not up yet, and what it follows is followed with its frames.
    pub(in crate::workspace) fn browsers_restored(&mut self, mapped: &[(u32, PaneId)], saved: &[u32], window: &mut Window, cx: &mut Context<Self>) {
        for (old, made) in mapped {
            if saved.contains(old) {
                self.seat_browser(*made, window, cx);
            }
        }
    }

    /// A tab of the Browser kind, in the folder `cwd` (the folder of the shell that is under it): the tile `Browser` of the new tab's page with ⌥ and of the window that has no
    /// tab. The pane that was made is the answer.
    pub(in crate::workspace) fn open_browser_tab(&mut self, cwd: Option<PathBuf>, window: &mut Window, cx: &mut Context<Self>) -> Option<PaneId> {
        self.open_tab_with_program(cwd, None, None, window, cx);
        let pane = self.tabs.get(self.active)?.focused;
        self.make_browser(pane, window, cx);
        Some(pane)
    }

    /// `New Browser tab` (the palette): a tab of the Browser kind. The window has one browser, so where a pane of it stands already this goes to that pane, and a second tab is
    /// not made for the same page.
    pub(in crate::workspace) fn new_browser_tab(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(id) = self.browser_pane() {
            self.reveal(id, window, cx);
            return;
        }
        let cwd = self.current_directory(cx);
        self.open_browser_tab(cwd, window, cx);
    }

    /// Makes sure that the tab in front draws the browser before a page is opened in it: a page that is opened where no pane of the Browser is in front (an address chosen
    /// from a list, a port) goes to the Browser's tab, which is made when the window has none.
    pub(in crate::workspace) fn browser_in_front(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.browser_holder().is_none() {
            self.new_browser_tab(window, cx);
        }
    }

    /// The pane of the Browser kind that the tab at `ix` has, if it has one.
    fn browser_pane_in(&self, ix: usize) -> Option<PaneId> {
        let tab = self.tabs.get(ix)?;
        self.float.panes(tab).into_iter().find(|id| self.is_browser_pane(*id))
    }

    /// A page that a program opened (an agent's `browser` tool, `cursio browser open`) where no pane of the Browser is in front. The person is not moved, and what they type
    /// goes where it was going: the tab that has the Browser is told of (a note over the panes, with a way to it), and where the window has none, a tab of the Browser kind is
    /// made at the end of the tabs and told of the same way. A Browser that is behind a pane that is zoomed is left as it is.
    pub(in crate::workspace) fn browser_opened_by_a_program(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.browser.used = true;
        let ix = match self.browser_pane() {
            Some(pane) => self.tab_of_pane(pane),
            None => self.make_browser_tab_behind(window, cx),
        };
        if let Some(ix) = ix {
            self.arrived(ix, false, window, cx);
        }
    }

    /// A tab of the Browser kind at the end of the tabs, behind the one in front: the keyboard stays where it is, and the browser is looked for when the tab is gone to
    /// (`browser_follow`). The place of the tab is the answer.
    fn make_browser_tab_behind(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Option<usize> {
        let cwd = self.current_directory(cx);
        let pane = self.spawn_pane_with_program(cwd, None, None, window, cx);
        if !self.seat_browser(pane, window, cx) {
            return None;
        }
        let id = self.next_tab;
        self.next_tab += 1;
        self.tabs.push(Tab { id, root: Node::Leaf(pane), focused: pane, name: None, kept_with: None, pinned: false, zoomed: None });
        self.touch(cx);
        cx.notify();
        Some(self.tabs.len() - 1)
    }

    /// Whether the pane `from` has the room for the page beside it: it is a tile of the tab in front, and it is as wide and as high as a pane must be for a file to be read
    /// beside its Thread (`file_beside::has_room`).
    fn browser_fits_beside(&self, from: PaneId, window: &Window) -> bool {
        let Some(tab) = self.tabs.get(self.active) else { return false };
        if self.float.get(tab.id, from).is_some() || !tab.root.leaves().contains(&from) {
            return false;
        }
        let layout = tab.root.layout_zoomed(self.panes_area(window), GAP, tab.zoomed);
        layout.rect_of(from).is_some_and(super::super::file_beside::has_room)
    }

    /// The pane `from` is split in two and the right half is the Browser, which has the keyboard. None when the split made no pane.
    fn split_browser(&mut self, from: PaneId, window: &mut Window, cx: &mut Context<Self>) -> Option<PaneId> {
        self.focus_pane(from, window, cx);
        let cwd = self.current_directory(cx);
        self.split_into(Axis::Columns, cwd, None, window, cx);
        let pane = self.tabs.get(self.active)?.focused;
        if pane == from {
            return None;
        }
        self.make_browser(pane, window, cx);
        Some(pane)
    }

    /// A page is to be opened for the Thread in `from` (a link of its words): the Browser is put where both can be looked at. The tab of the Thread that has a pane of the Browser
    /// already is where the page opens; else the Thread's pane is split in two with the page beside it, when the pane has the room (`browser_fits_beside`); else the page opens in a
    /// tab of the Browser kind (`new_browser_tab`).
    pub(in crate::workspace) fn open_browser_beside(&mut self, from: PaneId, window: &mut Window, cx: &mut Context<Self>) {
        let home = self.tab_of_pane(from);
        if let Some(pane) = home.and_then(|ix| self.browser_pane_in(ix)) {
            self.reveal(pane, window, cx);
        } else if home == Some(self.active) && self.browser_fits_beside(from, window) {
            self.split_browser(from, window, cx);
        } else {
            self.new_browser_tab(window, cx);
        }
    }

    /// `⌘.` in a pane of the Browser (`PageKey::ToTerminal`): the keyboard goes to the pane before it in its tab, the Thread or the terminal that it stands beside. A pane that
    /// is alone in its tab keeps it.
    pub(in crate::workspace) fn browser_hands_back(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.step_pane(-1, window, cx);
    }

    /// The card of a pane that is the Browser, `rect` big at `rect`'s corner (a card at the corner of a box on its way is `rect` at the box's own corner): the head with the
    /// address in it, then what the browser shows (`browser_body`), in the card that every pane has (its edge, its corner, its lift, its drop zones). `holds` is whether it is
    /// the pane that draws the page (`browser_holder`); a pane that is not says where the page is.
    pub(in crate::workspace) fn render_browser_pane(&self, id: PaneId, rect: Rect, focused: bool, window: &Window, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let style = design::pane_head();
        let in_row = self.head_in_row(id, rect);
        let under_group = self.head_under_the_group(id, rect);
        let corner = self.corner_of_pane(id);
        let holds = self.browser_holder() == Some(id);
        let live = holds && (self.native_person() || matches!(self.browser.conn, Conn::Live(_)));
        if holds {
            self.browser.keys.set(self.browser.focus.is_focused(window));
        }
        let globe = mark::browser_tile();
        let name = self.browser_name();
        let height = in_row.map_or(style.height, |row| row.row);
        // What the pane is picked up by, as the name of any pane is: carried to another tab, or against another pane.
        let mark = probe::named(
            probe::named(
                div()
                    .id(("pane-drag", id))
                    .flex_none()
                    .cursor_grab()
                    .tooltip(widgets::tip_of(name.clone(), None, theme))
                    .child(mark::tile(tabs::DISC, globe.tint, globe.face, None, theme, ("pane-head-mark", id)))
                    .on_drag(DraggedPane { id, label: SharedString::from(name.clone()) }, {
                        let this = cx.entity().downgrade();
                        move |carried, _, _, cx| park::ghost::take_up(&this, carried, theme, cx)
                    }),
                move || format!("pane-drag-{id}"),
            ),
            move || format!("pane-head-tile-{id}"),
        );
        // The head is a Thread's head (b2357): what waits for the pointer there waits here, on the head's own band (`pane_view::with_head`). The tile stays drawn, because it is what the
        // pane is picked up by and the address beside it asks the person for what to open; the tools of the page and the pane's own buttons come with the pointer, and stay where a
        // menu of the pane or the card that hangs from the head is open and the pointer is on that (`head_held_open`, as a Thread's head does).
        let head_group = SharedString::from(format!("pane-head-{id}"));
        let held_open = self.head_held_open(id) || self.head_pointed_at(id);
        let buttons = if held_open { SharedString::from(controls::NO_GROUP) } else { head_group.clone() };
        // The first row is the address, and the arrows before it only where `BrowserHead` draws them: with the pointer, while the address is typed in (`editing`) and while a menu of the head is open.
        let editing = holds && self.browser_address_has_keyboard(window, cx);
        let bar = Bar {
            arrows: self.browser_arrows(live, cx),
            address: self.browser_address(editing, cx).into_any_element(),
            // A single tab has no strip under the head (`strip_wanted`): the plus that opens another is the first of the right group, before the tools of the page.
            newtab: (live && !self.browser_strip_drawn()).then(|| {
                if self.native_person() {
                    self.native_newtab(Some(buttons.clone()), cx).into_any_element()
                } else {
                    self.browser_newtab(Some(buttons.clone()), cx).into_any_element()
                }
            }),
            tools: (holds && rect.w >= TOOLS_WIDE).then(|| self.browser_tools(id, buttons.clone(), cx)),
        };
        // The two split buttons are the person's to hide as those of a Thread's and a Terminal's head are (`config.pane_buttons()`, the same two names, and a right press on the
        // button offers `Hide this button`); where they are hidden, or the head is narrow, the menu of the head has the lines.
        let hidden = self.config.pane_buttons();
        let controls = div()
            .flex_none()
            .flex()
            .items_center()
            .gap(px(crate::design::rhythm::BETWEEN_BUTTONS))
            .when(rect.w >= SPLITS_WIDE && !hidden.has("pane-split-right"), |this| {
                this.child(probe::named(
                    controls::icon_button(("pane-split-right", id), assets::SPLIT_RIGHT, theme)
                        .chrome()
                        .shown_with(buttons.clone())
                        .tooltip(widgets::tip("Split right", None, crate::keymap::live::tip_keys("split-right", "\u{2318}D"), theme))
                        .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                            cx.stop_propagation();
                            this.focus_pane(id, window, cx);
                            this.split(Axis::Columns, window, cx);
                        }))
                        .on_mouse_down(MouseButton::Right, self.hide_on_right_press("pane-split-right", cx)),
                    move || format!("pane-split-right-{id}"),
                ))
            })
            .when(rect.w >= SPLITS_WIDE && !hidden.has("pane-split-down"), |this| {
                this.child(probe::named(
                    controls::icon_button(("pane-split-down", id), assets::SPLIT_DOWN, theme)
                        .chrome()
                        .shown_with(buttons.clone())
                        .tooltip(widgets::tip("Split down", None, crate::keymap::live::tip_keys("split-down", "\u{21e7}\u{2318}D"), theme))
                        .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                            cx.stop_propagation();
                            this.focus_pane(id, window, cx);
                            this.split(Axis::Rows, window, cx);
                        }))
                        .on_mouse_down(MouseButton::Right, self.hide_on_right_press("pane-split-down", cx)),
                    move || format!("pane-split-down-{id}"),
                ))
            })
            .child(probe::named(
                controls::icon_button(("pane-move", id), assets::MORE, theme)
                    .chrome()
                    .shown_with(buttons.clone())
                    .opens_list(false)
                    .tooltip(widgets::tip("More", None, None, theme))
                    .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                        cx.stop_propagation();
                        this.open_head_menu(id, event.position(), window, cx);
                    })),
                move || format!("pane-move-{id}"),
            ))
            // The close button is drawn at every width, as every pane's is.
            .child(probe::named(
                controls::icon_button(("pane-close", id), assets::CLOSE, theme)
                    .chrome()
                    .shown_with(buttons.clone())
                    .tip("Close pane", crate::keymap::live::keys_or("close-pane", "\u{2318}W"))
                    .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                        cx.stop_propagation();
                        this.request_close_pane(id, event.click_count() > 1, window, cx);
                    })),
                move || format!("pane-close-{id}"),
            ));
        let header = div()
            .group(head_group.clone())
            .h(px(height))
            // In the bar's row the head is as wide as its card less what the bar's buttons lie over, and the same in its card, inside the card's line on each side.
            .when_some(in_row, |head, row| head.w(px((rect.w - row.taken).max(0.0))))
            .when(under_group > 0.0, |head| head.w(px((rect.w - 2.0 * super::super::one_row::PANE_EDGE - under_group).max(0.0))))
            .flex_none()
            .relative()
            .overflow_hidden()
            .pl(px(corner.map_or(style.left, |corner| corner.pad) + if in_row.is_some() { super::super::one_row::PANE_EDGE } else { 0.0 }))
            .pr(px(style.right))
            .flex()
            .items_center()
            .gap(px(style.gap))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _: &MouseDownEvent, window, cx| {
                    // A press in the address while it is typed in is the text's (the caret goes there): the keyboard stays in it.
                    if !this.browser_address_has_keyboard(window, cx) {
                        this.focus_pane(id, window, cx);
                    }
                }),
            )
            // The head opens the whole menu of the pane, as its `...` does.
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                    cx.stop_propagation();
                    this.open_head_menu(id, event.position, window, cx);
                }),
            );
        let header = probe::named(header.id(("pane-head", id)), move || format!("pane-head-{id}"));
        // The corner of a window in one row: the room of the window's buttons takes the window by, then the way back for the list and Sessions, before the pane's own mark. The tile is drawn
        // at rest, as the name and the dot of a Thread that waits stay drawn (`AtRest`): the address beside it asks the person for what to open.
        let mut before: Vec<gpui_kit::AnyElement> = corner.and_then(|corner| self.corner_drag(corner)).into_iter().collect();
        before.extend(corner.map(|_| self.corner_buttons(cx)).into_iter().flatten());
        before.push(super::super::pane_view::seen(mark));
        let body = if holds {
            self.browser_body(cx)
        } else {
            // The page is drawn in the pane of this tab that has the keyboard: a press here is the way to it.
            div()
                .flex_1()
                .min_h_0()
                .flex()
                .flex_col()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _: &MouseDownEvent, window, cx| {
                        this.focus_pane(id, window, cx);
                    }),
                )
                .child(
                    state_block(Phase::Empty, Room::Page, "The browser is in the other Browser pane", &theme)
                        .hint("Press here to bring it to this one")
                        .named("state-browser-elsewhere"),
                )
                .into_any_element()
        };
        let fade = self.fades.of(id, widgets::now());
        let clear = 1.0 - fade.surface;
        let header = BrowserHead { pane: id, head: header.opacity(clear), before, bar, keep: held_open || editing, height, controls: controls.into_any_element() };
        // The head is the card's first child, or, in the bar's row, a box over the card (`head_row.rs`).
        let (inside, above) = if in_row.is_some() { (None, Some(header)) } else { (Some(header), None) };
        let card = div()
            .flex()
            .flex_col()
            .border_1()
            .rounded(px(CARD_RADIUS))
            .overflow_hidden()
            .bg(theme.card_on_ground().opacity(clear))
            .border_color(self.card_edge(focused).opacity(clear))
            .shadow(super::super::pane_fade::lift(&theme, fade.surface))
            .text_color(theme.text)
            // A key that is not the page's (Escape ends a pick, the window's own keys) comes up to the pane from the page or the address that has the keyboard.
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| this.browser_pane_key(event, window, cx)))
            .children(inside)
            .child(body)
            // While a pane is carried: where it would go if it were dropped against an edge of this one.
            .children(self.drop_zones(id, rect, cx));
        match in_row {
            None => card.id(("pane", id)).absolute().left(px(rect.x)).top(px(rect.y)).w(px(rect.w)).h(px(rect.h)).into_any_element(),
            // The head stands over the card, in the bar's row: the box that holds both is the row taller and begins at the window's top edge.
            Some(row) => div()
                .id(("pane", id))
                .absolute()
                .left(px(rect.x))
                .top(px(rect.y - row.row))
                .w(px(rect.w))
                .h(px(rect.h + row.row))
                .flex()
                .flex_col()
                .children(above)
                .child(card.flex_1().min_h_0())
                .into_any_element(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_browser_tab_is_called_by_its_page_and_by_its_address_before_the_page_has_a_title() {
        assert_eq!(tab_name("Example Domain", "https://example.com/"), "Example Domain");
        assert_eq!(tab_name("  Example Domain  ", "https://example.com/"), "Example Domain", "the title is trimmed");
        assert_eq!(tab_name("", "https://example.com/docs/"), "example.com/docs", "a page with no title is where it is, as a chip of the strip says it");
        assert_eq!(tab_name("   ", "http://localhost:3000"), "localhost:3000");
    }

    #[test]
    fn a_browser_that_has_no_page_is_called_browser() {
        assert_eq!(tab_name("", ""), NAME);
        assert_eq!(tab_name("", "about:blank"), NAME, "a blank page is no page");
        assert_eq!(NAME, "Browser", "the word that the tile, the palette's line and the row share");
    }
}
