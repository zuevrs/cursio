//! The Browser as a kind of tab, as the Terminal is one (`build294_browser_is_a_tab`; the owner's "the browser can be made a tab like the terminal").
//!
//! WHAT IT IS. A pane of the Browser kind is a pane like every other of its tab: it stands in the split beside a Thread, takes the keyboard, is zoomed, carried to another
//! tab and closed as the others are, and its tab is a row of the lists with the globe for its mark and the page's title for its name. What it shows is the window's one
//! browser (`Browser`, above): the page that an agent drives with `cursio browser`, with its strip of pages (where there is more than one) and the line of what the agent does. Its head is
//! the tile and the address at rest, because the address is what asks for the person, as the name and the waiting dot of a Thread do (fix401); with the pointer on it back, forward
//! and reload come in at the left of the address, which stays where it is (`BrowserHead`: the address is fixed in the middle of the head and the arrows fade in beside it).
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
use crate::design::{Form, Shaped};

/// Where the keyboard is when a pane is the Browser: the page, and the field that the address is typed in. Both belong to the window's one browser and are the same in
/// every pane of the kind.
pub(in crate::workspace) struct BrowserSeat {
    /// The page: keys that are not the window's go to the web page from here (`Browser::focus`).
    pub(in crate::workspace) page: FocusHandle,
    /// The address field, while it is typed in (`Browser::field`).
    pub(in crate::workspace) address: FocusHandle,
}

/// The least width the Thread keeps beside a page of the Browser (its words wrap in a column that reads, and the foot of its field keeps the model, the thinking level and Send in one row), and
/// the least width the page keeps (a head and a line worth reading).
const BESIDE_THREAD_LEAST: f32 = 400.0;
const BESIDE_PAGE_LEAST: f32 = 440.0;
/// And the height: the Thread's field and a few of its rows, the page's head and a few of its lines.
const BESIDE_LEAST_HEIGHT: f32 = 360.0;

/// Whether a pane of this size has the room for a page of the Browser to be split in beside its Thread: the two least widths and the gap between them, and the least height. A file or a change
/// that is looked at asks nothing of the pane: it is read in the work panel, so this is the Browser's own rule and no file's.
pub(in crate::workspace) fn page_fits_beside(pane: Rect) -> bool {
    pane.w >= BESIDE_THREAD_LEAST + GAP + BESIDE_PAGE_LEAST && pane.h >= BESIDE_LEAST_HEIGHT
}

/// What the tab of a Browser pane is called, in the lists and in the tab's own place: the page's title; where it is when it has none; and `Browser` before any page.
pub(in crate::workspace) fn tab_name(title: &str, url: &str) -> String {
    let title = title.trim();
    if !title.is_empty() {
        return title.to_string();
    }
    let address = shown_address(url);
    if address.is_empty() { tr!(NAME).to_string() } else { address }
}

/// What the Browser is called where there is no page: the word of the tile, the palette's line and the row's name before a page has a title.
pub(in crate::workspace) const NAME: &str = tr_const!("Browser");

/// The room of `count` buttons side by side, in points.
fn run_of(count: usize) -> f32 {
    if count == 0 { 0.0 } else { count as f32 * controls::ICON_BUTTON + (count - 1) as f32 * APART }
}

/// The gap between two buttons of a head.
const APART: f32 = crate::design::rhythm::BETWEEN_BUTTONS;

/// What the three arrows take with the gap that stands between the last of them and the address: the room the address used to be pushed by when the pointer came on the head.
const ARROWS_ROOM: f32 = 3.0 * controls::ICON_BUTTON + 3.0 * APART;

/// How many tools of the page the head holds where it is wide enough for them: Select an element, Inspect, Area and the way out to the person's own browser. The room of all four
/// is kept whether a page has them or not, so that the address does not move when one comes or goes.
const TOOLS_COUNT: usize = 4;

/// The least width of the address where it stands in the middle of the head, and the most. A head that cannot give the least, even with its tools and its two splits in the menu, keeps
/// the address where it is NOT in the middle and as wide as what is left (still fixed: it depends on the head's width and nothing else).
const ADDRESS_LEAST: f32 = 200.0;
const ADDRESS_MOST: f32 = 560.0;
const ADDRESS_NARROWEST: f32 = 48.0;

/// Where the address of a Browser head stands, and what the head holds beside it. It depends on the head's width and on what the head always holds, and on nothing that changes when the
/// pointer comes: the address does not move.
#[derive(Clone, Copy, Debug, PartialEq)]
struct HeadPlan {
    /// The tools of the page are drawn in the head (else they are lines of its `...`).
    tools: bool,
    /// The two buttons that split the pane are drawn in the head (else they are lines of its `...`; the person may have hidden them too).
    splits: bool,
    /// The address's left edge from the head's left edge, and how wide it is.
    left: f32,
    width: f32,
    /// The arrows come in at the left of the address; where there is no room for them there, they lie over its left end.
    beside: bool,
}

/// The plan of a head `head` wide whose left part (what stands before the address: the head's padding, the window's buttons where it wears them, the tile and the gap after it)
/// takes `before`, with `hidden_splits` of its two split buttons hidden by the person. `right` and `gap` are the head's own padding at the right and gap between its parts.
///
/// The address is in the middle of the head, as wide as the room allows on the side that has less of it, and never more than `ADDRESS_MOST`. Three steps of a narrowing head, each taken
/// only when the one before leaves the address less than `ADDRESS_LEAST`: the tools go into the `...`; then the two splits go; then the address gives up the middle.
fn head_plan(head: f32, before: f32, right: f32, gap: f32, hidden_splits: usize) -> HeadPlan {
    let splits_at_most = 2 - hidden_splits.min(2);
    let steps = [(true, splits_at_most), (false, splits_at_most), (false, 0)];
    let beside = |left: f32| left - before >= ARROWS_ROOM;
    let mut last = (before, 0.0);
    for (tools, splits) in steps {
        // The plus that opens a tab is kept in room too, whether the head has it now or not: a second tab takes it away.
        let room = right + run_of(2 + splits) + gap + controls::ICON_BUTTON + if tools { APART + run_of(TOOLS_COUNT) } else { 0.0 };
        let width = (head - 2.0 * before.max(room)).min(ADDRESS_MOST);
        last = (before, room);
        if width >= ADDRESS_LEAST {
            let left = (head - width) / 2.0;
            return HeadPlan { tools, splits: splits > 0, left, width, beside: beside(left) };
        }
    }
    let width = (head - last.0 - last.1).max(ADDRESS_NARROWEST);
    HeadPlan { tools: false, splits: false, left: last.0, width, beside: beside(last.0) }
}

/// What the first row of a Browser head has after the tile, each part built by the window (it knows the page and takes the presses) and put in its place by `BrowserHead`.
struct Bar {
    /// Back, forward and reload (stop): drawn only with the pointer on the head, while the address is typed in and while a menu of the head is open.
    arrows: Vec<gpui_kit::AnyElement>,
    /// The address.
    address: gpui_kit::AnyElement,
    /// The plus that opens a tab, where the strip of tabs is not drawn (`strip_wanted`): the first of the right group.
    newtab: Option<gpui_kit::AnyElement>,
    /// The tools that read the page for an agent, where the head is wide enough for them (`HeadPlan::tools`); below that they are lines of the head's `...`.
    tools: Option<gpui_kit::AnyElement>,
}

/// The head of a pane of the Browser as it is drawn (his A1020, A1021a, the form's way B of 2026-11-19 and his A1039b, 2026-11-21: «адрес не должен прыгать»). At rest it is the tile and the
/// address and nothing more; the page's tools, the pane's own buttons and the rest of the right group come with the pointer on the head (`pane_view::with_head`), and with the pointer the
/// three arrows come in at the LEFT of the address. THE ADDRESS DOES NOT MOVE: it is fixed in the middle of the head at a place and a width that the head's own width decides (`HeadPlan`) and
/// nothing the pointer does, so it stands at one x at rest and under the pointer. The arrows are laid beside it and fade in over 120 ms as the pointer comes and out over 120 ms as it leaves
/// (`ArrowsFade`: the table's ease-out, and a fade that is turned round on its way goes on from the clearness it had; the first draft pushed the address 84 points to the right); where the
/// head is too narrow for them beside it they lie over its left end. They are drawn while they are wanted and while they fade out, and at rest they are not drawn: a part that is only clear is a hole. They stay while the address is typed
/// in and while a menu of the head is open (`keep`). Where the pointer is on the head is what GPUI says of the head's box (`on_hover`), held in a state that lives and ends with the head's own
/// drawing: a head that was put away and drawn again does not come back with the arrows on a pointer that went in between.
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
    /// Where the address stands and what the head holds beside it.
    plan: HeadPlan,
    /// The fill under arrows that lie over the address (`arrows_backing`): solid, so that the words under the arrows do not show.
    backing: Hsla,
    /// The window, which is told where the pointer was moved onto the head (`HeadsStill::onto`).
    window: gpui_kit::WeakEntity<Workspace>,
}

/// The fill under arrows that lie over the left end of the address. It is solid in every look: the head has no fill of its own, and the pane's card is see-through on the Glass (a dark Glass of
/// macOS 26 paints it with no alpha at all), so with the card's fill the address's words showed through the arrows and the two were drawn into one another (seen in a window 600 points wide).
/// What floats above a pane is `Theme::overlay`, which nothing shows through, as a menu's fill.
fn arrows_backing(theme: &Theme) -> Hsla {
    theme.overlay
}

/// How the arrows come and go: the table's 120 ms ease-out, in and out alike (a part of a pane's head that comes with the pointer does the same in Rex, from the opacity it is shown at).
const ARROWS_MOVE: widgets::Tempo = widgets::Tempo::FOLLOW_LONG;

/// How clear the arrows of a head are, and the move that brings them to what the head wants of them. A move begins from the clearness that is shown in the frame it begins in, so one that is
/// turned round on its way (the pointer comes back before the arrows are gone, or goes before they are whole) goes on from there and does not jump to whole or to gone first. Only the
/// arrows' clearness moves: the address and the tools stand where they stand.
#[derive(Clone, Copy, Debug, PartialEq)]
struct ArrowsFade {
    from: f32,
    to: f32,
    since: std::time::Instant,
}

impl ArrowsFade {
    /// Arrows that are gone: where a head begins, for a head begins with the pointer somewhere else.
    fn gone(now: std::time::Instant) -> Self {
        Self { from: 0.0, to: 0.0, since: now }
    }

    /// How far the move has gone, from 0 to 1.
    fn done(self, now: std::time::Instant) -> f32 {
        (now.saturating_duration_since(self.since).as_secs_f32() / ARROWS_MOVE.time.as_secs_f32()).min(1.0)
    }

    /// How clear the arrows are at `now`: exactly the end once the time of the move is gone, and the end at once where motion is not wanted.
    fn shown(self, now: std::time::Instant, moves: bool) -> f32 {
        let done = self.done(now);
        if !moves || done >= 1.0 {
            return self.to;
        }
        self.from + (self.to - self.from) * ARROWS_MOVE.curve.at(done)
    }

    /// What the head wants of the arrows at `now`: drawn or not. A want that is new begins a move from the clearness shown now, and the same want again changes nothing. Where motion is
    /// not wanted the arrows are at the end of the move in this frame, and stay there when motion comes back.
    fn aim(&mut self, wanted: bool, now: std::time::Instant, moves: bool) {
        let to = if wanted { 1.0 } else { 0.0 };
        if !moves {
            *self = Self { from: to, to, since: now };
        } else if to != self.to {
            *self = Self { from: self.shown(now, moves), to, since: now };
        }
    }

    /// Whether a move is on its way: the next frame is asked for while it is, and never at rest.
    fn going(self, now: std::time::Instant, moves: bool) -> bool {
        moves && self.from != self.to && self.done(now) < 1.0
    }
}

/// How clear the arrows of the head of `pane` are in this frame, and whether the frame after it is wanted (a move is on its way). The library keeps the move from one frame to the next for as
/// long as the head is drawn in each frame, so it is the head's own, and a head that was not drawn for a frame begins again with its arrows gone. A run that steps the clock by hand asks for no
/// frame (it draws the next one itself), as every move of the window does (`widgets::Eased`).
fn arrows_fade_of(pane: PaneId, wanted: bool, window: &mut Window) -> (f32, bool) {
    let (now, moves) = (widgets::now(), widgets::moves());
    window.with_global_id(("browser-arrows-fade", pane).into(), |id, window| {
        window.with_element_state(id, |state: Option<ArrowsFade>, _| {
            let mut fade = state.unwrap_or_else(|| ArrowsFade::gone(now));
            fade.aim(wanted, now, moves);
            ((fade.shown(now, moves), fade.going(now, moves) && !widgets::step_mode()), fade)
        })
    })
}

impl gpui_kit::RenderOnce for BrowserHead {
    fn render(self, window: &mut Window, cx: &mut gpui_kit::App) -> impl IntoElement {
        let BrowserHead { pane, head, before, bar, keep, height, controls, plan, backing, window: workspace } = self;
        let pointed = window.use_keyed_state(("browser-head-pointed", pane), cx, |_, _| false);
        let wanted = keep || *pointed.read(cx);
        let Bar { arrows, address, newtab, tools } = bar;
        let has_right = newtab.is_some() || tools.is_some();
        // How clear the arrows are in this frame: they fade in as the pointer comes onto the head and out as it leaves, and the next frame is asked for while they are on their way.
        let (shown, going) = arrows_fade_of(pane, wanted && !arrows.is_empty(), window);
        if going {
            window.request_animation_frame();
        }
        // The address is laid at its own place, over the head's whole height, and the head's other parts are laid round it: nothing that comes and goes moves it.
        let address = div().absolute().top_0().left(px(plan.left)).w(px(plan.width)).h(px(height)).flex().items_center().child(address);
        let arrows = (!arrows.is_empty() && (wanted || shown > 0.0)).then(|| {
            let beside = plan.beside;
            let row = div()
                .absolute()
                .top_0()
                .left(px(if beside { plan.left - ARROWS_ROOM } else { plan.left }))
                .h(px(height))
                .flex()
                .items_center()
                .gap(px(APART))
                // Over the address's left end the arrows have a fill of their own, so the words under them do not show through. It is as high as the address's well and in its corners, so that it
                // lies in the well's left end and does not hang out of it above and below (it was the head's whole height, seen in a pane 440 points wide).
                .when(!beside, |row| {
                    row.top(px((height - controls::CONTROL) / 2.0)).h(px(controls::CONTROL)).pr(px(APART)).shaped(Form::of_height(controls::CONTROL)).bg(backing)
                })
                .children(arrows);
            // Only their clearness moves. The window's probe is told how clear they are, since it does not see an opacity that is set plain.
            crate::probe::with_opacity(shown, (0.0, 0.0), row.when(shown < 1.0, |row| row.opacity(shown)))
        });
        head.on_hover(move |on, _, cx| {
            put_pointed(&pointed, *on, cx);
            let _ = workspace.update(cx, |this, _| this.heads_still.onto(pane, *on));
        })
        .children(before)
            .child(div().flex_1().min_w_0())
            .when(has_right, |head| head.child(div().flex_none().flex().items_center().gap(px(APART)).children(newtab).children(tools)))
            .child(controls)
            .child(address)
            .children(arrows)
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

    /// The numbers of the panes that are the Browser, for the layout (`State::browsers`): the one that is out in a window of its own is saved as the tab it was (`tabs_with_moved`)
    /// and so as the Browser it is.
    pub(in crate::workspace) fn browsers_saved(&self) -> Vec<u32> {
        let mut saved: Vec<u32> = self.tabs.iter().flat_map(|tab| self.float.panes(tab)).filter(|id| self.is_browser_pane(*id)).collect();
        saved.extend(self.moved.iter().filter(|seat| seat.browser).map(|seat| seat.pane));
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

    /// Whether the pane `from` has the room for the page beside it: it is a tile of the tab in front, and it is as wide and as high as a pane must be for a page to stand beside its
    /// Thread (`page_fits_beside`).
    fn browser_fits_beside(&self, from: PaneId, window: &Window) -> bool {
        let Some(tab) = self.tabs.get(self.active) else { return false };
        if self.float.get(tab.id, from).is_some() || !tab.root.leaves().contains(&from) {
            return false;
        }
        let layout = tab.root.layout_zoomed(self.panes_area(window), pane_gap(), tab.zoomed);
        layout.rect_of(from).is_some_and(page_fits_beside)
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
        // The tab's tile, so that the head says what the row of the tab says: the globe, or what the person chose for the pane.
        let globe = mark::browser_tile_of(self.panes.get(&id).map(|pane| pane.mark).unwrap_or_default());
        let name = self.browser_name();
        let height = in_row.map_or(style.height, |row| row.row);
        // Where the address stands and what the head can hold beside it: from the head's width, the room that its left part takes (the padding, the corner's buttons, the tile) and
        // what its right group keeps, none of which the pointer changes (`head_plan`).
        let hidden = self.config.pane_buttons();
        let head_w = match in_row {
            Some(row) => rect.w - row.taken,
            None if under_group > 0.0 => rect.w - 2.0 * super::super::one_row::PANE_EDGE - under_group,
            // Inside the card's line at each side.
            None => rect.w - 2.0,
        }
        .max(0.0);
        let pad = corner.map_or(style.left, |corner| corner.pad) + if in_row.is_some() { super::super::one_row::PANE_EDGE } else { 0.0 };
        let corner_buttons = corner.map_or(0.0, |_| self.corner_button_count() as f32 * (crate::design::rhythm::CONTROL + style.gap));
        let plan = head_plan(
            head_w,
            pad + corner_buttons + tabs::DISC + style.gap,
            style.right + self.far_door_room(id),
            style.gap,
            usize::from(hidden.has("pane-split-right")) + usize::from(hidden.has("pane-split-down")),
        );
        // The head is a Thread's head (b2357): what waits for the pointer there waits here, on the head's own band (`pane_view::with_head`). The tools of the page and the pane's own buttons come
        // with the pointer, and stay where a menu of the pane or the card that hangs from the head is open and the pointer is on that (`head_held_open`, as a Thread's head does).
        let head_group = SharedString::from(format!("pane-head-{id}"));
        let held_open = self.head_held_open(id) || self.head_pointed_at(id);
        let buttons = if held_open {
            SharedString::from(controls::NO_GROUP)
        } else if self.heads_still.lights(id) {
            head_group.clone()
        } else {
            SharedString::from(controls::HELD)
        };
        // What the pane is picked up by, as the name of any pane is: carried to another tab, or against another pane. At rest the head of the Browser says what the heads of a Thread and a
        // terminal say, which is nothing: its resting head is its address (a field, b4646) and the tile waits for the pointer on the head, in every window (the head at rest, `pack_heads_cards_and_overlays_1201`
        // row 7: it was drawn at rest wherever the list or the strip named the tabs, which is where the tab's own icon already is). It stays clear and not gone, so it is still what the pane is picked up
        // by and the address does not move (`head_plan` keeps its room). It is whole where the head is held whole: a menu of the head is open, or the address is typed in (`editing`).
        let editing = holds && self.browser_address_has_keyboard(window, cx);
        let tile_kept = held_open || editing;
        let mark = probe::named(
            probe::named(
                super::super::pane_view::with_head(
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
                    &head_group,
                    tile_kept,
                ),
                move || format!("pane-drag-{id}"),
            ),
            move || format!("pane-head-tile-{id}"),
        );
        // The first row is the address, and the arrows before it only where `BrowserHead` draws them: with the pointer, while the address is typed in (`editing`) and while a menu of the head is open.
        let bar = Bar {
            arrows: self.browser_arrows(live, cx),
            address: self.browser_address(editing, live && self.browser.at.loading, cx).into_any_element(),
            // A single tab has no strip under the head (`strip_wanted`): the plus that opens another is the first of the right group, before the tools of the page.
            newtab: (live && !self.browser_strip_drawn()).then(|| {
                if self.native_person() {
                    self.native_newtab(Some(buttons.clone()), cx).into_any_element()
                } else {
                    self.browser_newtab(Some(buttons.clone()), cx).into_any_element()
                }
            }),
            tools: (holds && plan.tools).then(|| self.browser_tools(id, buttons.clone(), cx)),
        };
        // The two split buttons are the person's to hide as those of a Thread's and a Terminal's head are (`config.pane_buttons()`, the same two names, and a right press on the
        // button offers `Hide this button`); where they are hidden, or the head is narrow, the menu of the head has the lines.
        let controls = div()
            .flex_none()
            .flex()
            .items_center()
            .gap(px(crate::design::rhythm::BETWEEN_BUTTONS))
            .when(plan.splits && !hidden.has("pane-split-right"), |this| {
                this.child(probe::named(
                    controls::icon_button(("pane-split-right", id), assets::SPLIT_RIGHT, theme)
                        .chrome()
                        .shown_with(buttons.clone())
                        .tooltip(widgets::tip(tr!("Split right"), None, crate::keymap::live::tip_keys("split-right", "\u{2318}D"), theme))
                        .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                            cx.stop_propagation();
                            this.focus_pane(id, window, cx);
                            this.split(Axis::Columns, window, cx);
                        }))
                        .on_mouse_down(MouseButton::Right, self.hide_on_right_press("pane-split-right", cx)),
                    move || format!("pane-split-right-{id}"),
                ))
            })
            .when(plan.splits && !hidden.has("pane-split-down"), |this| {
                this.child(probe::named(
                    controls::icon_button(("pane-split-down", id), assets::SPLIT_DOWN, theme)
                        .chrome()
                        .shown_with(buttons.clone())
                        .tooltip(widgets::tip(tr!("Split down"), None, crate::keymap::live::tip_keys("split-down", "\u{21e7}\u{2318}D"), theme))
                        .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                            cx.stop_propagation();
                            this.focus_pane(id, window, cx);
                            this.split(Axis::Rows, window, cx);
                        }))
                        .on_mouse_down(MouseButton::Right, self.hide_on_right_press("pane-split-down", cx)),
                    move || format!("pane-split-down-{id}"),
                ))
            })
            // The head's ONE `...` (his A1039a): the page's lines first, a rule, then the pane's own (`menus::browser_menu_lines`). The pane that draws the page calls it `browser-menu`.
            .child(probe::named(
                controls::icon_button(("pane-move", id), assets::MORE, theme)
                    .chrome()
                    .shown_with(buttons.clone())
                    .opens_list(false)
                    .tooltip(widgets::tip(tr!("More options"), None, None, theme))
                    .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                        cx.stop_propagation();
                        // Under the button and clear of it, as every menu of a head's own button is (`opens_from.rs`), and not at the pointer, which is on the button.
                        let at = this.head_menu_at(id, event.position());
                        this.open_head_menu(id, at, window, cx);
                    })),
                move || if holds { "browser-menu".to_string() } else { format!("browser-menu-{id}") },
            ))
            // The close button is drawn at every width, as every pane's is; the Board's, in its place, where this is the head at the right end of the row while the Board is in front.
            .child(if self.board_closes_here(id) {
                self.board_close(cx)
            } else {
                probe::named(
                    controls::icon_button(("pane-close", id), assets::CLOSE, theme)
                        .chrome()
                        .shown_with(buttons.clone())
                        .tip(tr!("Close pane"), crate::keymap::live::keys_or("close-pane", "\u{2318}W"))
                        .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                            cx.stop_propagation();
                            this.request_close_pane(id, event.click_count() > 1, window, cx);
                        })),
                    move || format!("pane-close-{id}"),
                )
                .into_any_element()
            });
        let header = div()
            // A pointer that did not move does not light the head (`heads_still.rs`, b4681): no group is none lit. Where the pointer was moved onto the head is told by `BrowserHead`, which hears the hover.
            .when(self.heads_still.lights(id), |head| head.group(head_group.clone()))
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
        // The corner of a window in one row: the room of the window's buttons takes the window by, then the way back for the list and Sessions, before the pane's own mark. The tile keeps its room
        // whether it is drawn at rest or waits for the pointer (`tile_kept`), so the address stands where `head_plan` put it either way.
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
                    state_block(Phase::Empty, Room::Page, tr!("The browser is in the other Browser pane"), &theme)
                        .hint(tr!("Press here to bring it to this one"))
                        .named("state-browser-elsewhere"),
                )
                .into_any_element()
        };
        let fade = self.fades.of(id, widgets::now());
        let clear = 1.0 - fade.surface;
        let header = BrowserHead {
            pane: id,
            head: header.opacity(clear),
            before,
            bar,
            keep: held_open || editing,
            height,
            // A list at the right edge that is out of the layout has its door at the right end of the head at the window's right end (`list_door_in_the_head`).
            controls: controls.children(self.list_door_in_the_head(id, buttons.clone(), false, cx)).into_any_element(),
            plan,
            backing: arrows_backing(&theme),
            window: cx.weak_entity(),
        };
        // The head is the card's first child, or, in the bar's row, a box over the card (`head_row.rs`).
        let (inside, above) = if in_row.is_some() { (None, Some(header)) } else { (Some(header), None) };
        // As the card of a Thread or a terminal: the box keeps the room and the lift, what it holds is clipped by the box inside its point of border (`held`: the clip must not be the card's own, which
        // a renderer that clips at the padding edge would take the line away with, his A1085g), and its fill (first) and its line (last) are skins with continuous corners (`design::skin`).
        // On a sheet (`sheet_look`) the card has the corners that are the sheet's and neither a line nor a lift of its own.
        let shape = self.card_shape(id);
        let skin = shape.skin().over_the_border(gpui_kit::px(1.0));
        let held = super::super::sheet_look::rounded_by(div().flex().flex_col().flex_1().min_h_0().overflow_hidden(), super::super::sheet_look::inside_the_border(shape.radii))
            .children(inside)
            .child(body)
            // While a pane is carried: where it would go if it were dropped against an edge of this one.
            .children(self.drop_zones(id, rect, cx));
        let card = super::super::sheet_look::rounded_by(div().flex().flex_col().border_1(), shape.radii)
            .shadow(super::super::pane_fade::lift(&theme, fade.surface))
            .when(!shape.alone, |card| card.shadow(Vec::new()))
            .text_color(theme.text)
            // A key that is not the page's (Escape ends a pick, the window's own keys) comes up to the pane from the page or the address that has the keyboard.
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| this.browser_pane_key(event, window, cx)))
            .child(skin.fill(theme.card_on_ground().opacity(clear)).element())
            .child(held)
            .when(shape.alone, |card| card.child(skin.ring(self.card_edge(focused).opacity(clear), gpui_kit::px(1.0)).element()));
        // The page and the address bar are both inside the box that has the key context `Browser`, in the bar's row as well (the head is over the card there), so that the keys of the Browser's
        // own (`hard-reload`) are heard from either and from nowhere else.
        match in_row {
            None => card
                .key_context(crate::keymap::table::BROWSER_CONTEXT)
                .id(("pane", id))
                .absolute()
                .left(px(rect.x))
                .top(px(rect.y))
                .w(px(rect.w))
                .h(px(rect.h))
                .into_any_element(),
            // The head stands over the card, in the bar's row: the box that holds both is the row taller and begins at the window's top edge.
            Some(row) => div()
                .key_context(crate::keymap::table::BROWSER_CONTEXT)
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
    fn a_pane_has_the_room_for_a_page_beside_its_thread_from_the_two_least_widths_and_the_gap_and_not_a_point_less() {
        let pane = |w: f32, h: f32| Rect::new(12.0, 60.0, w, h);
        let least = BESIDE_THREAD_LEAST + GAP + BESIDE_PAGE_LEAST;
        assert!(page_fits_beside(pane(least, 700.0)));
        assert!(!page_fits_beside(pane(least - 1.0, 700.0)));
        // A pane that is wide and low has no room either: the Thread's field and the page's head would take it all.
        assert!(!page_fits_beside(pane(1200.0, BESIDE_LEAST_HEIGHT - 1.0)));
        assert!(page_fits_beside(pane(1200.0, BESIDE_LEAST_HEIGHT)));
    }

    /// The head as the first frame of the Comfortable look has it: 14 of padding before the tile, 8 after the last button, 8 between parts.
    fn plan_at(head: f32) -> HeadPlan {
        head_plan(head, 14.0 + crate::tabs::DISC + 8.0, 8.0, 8.0, 0)
    }

    #[test]
    fn the_address_stands_in_the_middle_of_a_wide_head_and_the_arrows_have_room_beside_it() {
        for head in [1180.0, 900.0, 760.0] {
            let plan = plan_at(head);
            assert!(plan.tools && plan.splits, "{head}: a wide head holds its tools and its splits: {plan:?}");
            assert!((plan.left + plan.width / 2.0 - head / 2.0).abs() < 0.01, "{head}: the address is centred on the head: {plan:?}");
            assert!(plan.width >= ADDRESS_LEAST && plan.width <= ADDRESS_MOST, "{head}: {plan:?}");
            assert!(plan.beside, "{head}: the arrows have the room beside the address: {plan:?}");
        }
        assert_eq!(plan_at(1180.0).width, ADDRESS_MOST, "a head wider than the address needs does not stretch it");
    }

    #[test]
    fn a_narrowing_head_gives_up_its_tools_then_its_splits_then_the_place_of_the_arrows_and_the_address_stays_in_the_middle_as_long_as_it_can() {
        let plan = plan_at(600.0);
        assert!(!plan.tools && plan.splits, "step one: the tools are lines of the `...` and the splits stay: {plan:?}");
        assert!((plan.left + plan.width / 2.0 - 300.0).abs() < 0.01 && plan.beside, "{plan:?}");
        let plan = plan_at(400.0);
        assert!(!plan.tools && !plan.splits, "the splits go too: {plan:?}");
        assert!((plan.left + plan.width / 2.0 - 200.0).abs() < 0.01, "and the address is still in the middle: {plan:?}");
        assert!(!plan.beside, "step two: the arrows lie over the left end of the address: {plan:?}");
        let plan = plan_at(300.0);
        let least_right = 8.0 + run_of(2) + 8.0 + controls::ICON_BUTTON;
        assert_eq!(plan.left, 14.0 + crate::tabs::DISC + 8.0, "too narrow for the middle: the address begins where the tile ends");
        assert_eq!(plan.width, 300.0 - plan.left - least_right, "and takes what is left of the head: {plan:?}");
    }

    #[test]
    fn the_address_never_lies_over_the_tile_or_the_buttons_at_any_width_and_the_plan_is_all_the_head_asks() {
        let before = 14.0 + crate::tabs::DISC + 8.0;
        let least_right = 8.0 + run_of(2) + 8.0 + controls::ICON_BUTTON;
        let mut head = 220.0;
        while head <= 2400.0 {
            let plan = plan_at(head);
            assert_eq!(plan, plan_at(head), "{head}: the same head gives the same plan, whatever the pointer does");
            assert!(plan.left >= before - 0.01, "{head}: clear of the tile: {plan:?}");
            assert!(plan.left + plan.width <= head - least_right + 0.01, "{head}: clear of the buttons at the right: {plan:?}");
            head += 10.0;
        }
    }

    /// The instant `ms` milliseconds after `start`.
    fn after(start: std::time::Instant, ms: u64) -> std::time::Instant {
        start + std::time::Duration::from_millis(ms)
    }

    #[test]
    fn the_arrows_fade_in_over_120_ms_and_out_over_120_ms_on_the_tables_ease_out_and_a_head_at_rest_asks_for_nothing() {
        let t0 = std::time::Instant::now();
        let mut fade = ArrowsFade::gone(t0);
        fade.aim(false, after(t0, 500), true);
        assert_eq!((fade.shown(after(t0, 500), true), fade.going(after(t0, 500), true)), (0.0, false), "gone, and nothing asked for");
        fade.aim(true, after(t0, 1000), true);
        assert_eq!(fade.shown(after(t0, 1000), true), 0.0, "clear in the frame that the pointer came in");
        let half = fade.shown(after(t0, 1060), true);
        assert!((half - ARROWS_MOVE.curve.at(0.5)).abs() < 1e-4 && half > 0.5 && half < 1.0, "an ease-out is past the middle of its way at half its time: {half}");
        assert!(fade.going(after(t0, 1060), true), "and the next frame is asked for");
        assert_eq!((fade.shown(after(t0, 1120), true), fade.going(after(t0, 1120), true)), (1.0, false), "whole at 120 ms, and nothing more is asked for");
        assert_eq!(fade.shown(after(t0, 5000), true), 1.0, "and whole after it");
        fade.aim(false, after(t0, 2000), true);
        assert_eq!(fade.shown(after(t0, 2000), true), 1.0, "whole in the frame that the pointer left");
        let half = fade.shown(after(t0, 2060), true);
        assert!((half - (1.0 - ARROWS_MOVE.curve.at(0.5))).abs() < 1e-4 && half > 0.0 && half < 0.5, "out is the same move the other way: {half}");
        assert!(fade.going(after(t0, 2060), true));
        assert_eq!((fade.shown(after(t0, 2120), true), fade.going(after(t0, 2120), true)), (0.0, false), "gone at 120 ms");
    }

    #[test]
    fn a_fade_that_is_turned_round_on_its_way_goes_on_from_the_clearness_that_was_shown_and_does_not_jump() {
        let t0 = std::time::Instant::now();
        // On its way in at 60 ms the pointer leaves.
        let mut fade = ArrowsFade::gone(t0);
        fade.aim(true, t0, true);
        let shown = fade.shown(after(t0, 60), true);
        assert!(shown > 0.5 && shown < 1.0, "on its way in: {shown}");
        fade.aim(false, after(t0, 60), true);
        assert_eq!(fade.shown(after(t0, 60), true), shown, "turned round, they are as clear as they were, not whole and not gone");
        let next = fade.shown(after(t0, 70), true);
        assert!(next < shown && next > 0.0, "and they go out from there: {shown} then {next}");
        // On its way out at 60 ms the pointer comes back.
        let mut fade = ArrowsFade { from: 1.0, to: 0.0, since: t0 };
        let shown = fade.shown(after(t0, 60), true);
        assert!(shown > 0.0 && shown < 0.5, "on its way out: {shown}");
        fade.aim(true, after(t0, 60), true);
        assert_eq!(fade.shown(after(t0, 60), true), shown, "turned round, they are as clear as they were, not gone and not whole");
        let next = fade.shown(after(t0, 70), true);
        assert!(next > shown && next < 1.0, "and they come in from there: {shown} then {next}");
    }

    #[test]
    fn the_same_want_again_changes_nothing_and_where_motion_is_not_wanted_the_arrows_are_at_the_end_at_once_and_stay() {
        let t0 = std::time::Instant::now();
        let mut fade = ArrowsFade::gone(t0);
        fade.aim(true, t0, true);
        let begun = fade;
        fade.aim(true, after(t0, 40), true);
        assert_eq!(fade, begun, "the pointer still being on the head does not begin the move again");
        // No motion: whole in the frame that they are wanted, gone in the frame that they are not, and nothing is asked for.
        let mut fade = ArrowsFade::gone(t0);
        fade.aim(true, t0, false);
        assert_eq!((fade.shown(t0, false), fade.going(t0, false)), (1.0, false));
        // When motion comes back they are where they were put and do not begin to come.
        assert_eq!((fade.shown(after(t0, 10), true), fade.going(after(t0, 10), true)), (1.0, false));
        fade.aim(false, after(t0, 20), false);
        assert_eq!((fade.shown(after(t0, 20), false), fade.going(after(t0, 20), false)), (0.0, false));
        assert_eq!((fade.shown(after(t0, 30), true), fade.going(after(t0, 30), true)), (0.0, false), "and they stay gone");
    }

    #[test]
    fn a_browser_that_has_no_page_is_called_browser() {
        assert_eq!(tab_name("", ""), NAME);
        assert_eq!(tab_name("", "about:blank"), NAME, "a blank page is no page");
        assert_eq!(NAME, "Browser", "the word that the tile, the palette's line and the row share");
    }
}
