//! The sidebar of vertical tabs: every tab of the window as one list on its left, grouped by machine and project, with how
//! its agent is. The model (`crate::sidebar`) says what is in it and in what order; this draws it, and does what its
//! clicks, drags and menu ask.

mod change_scope;
pub(super) use change_scope::git_status;
mod conversation_rows;

use super::*;
use crate::chrome_buttons;
use crate::design::{self, Lit, Surface, Tone};
use crate::keymap::live::{keys_or, tip_keys};
use crate::sidebar as model;
use model::Row;
use model::morph::{Detail, Parts, Shape};
use model::fan;
use model::plate::{Plate, Spot};
use crate::design::{Form, Shaped};

/// The toolbar overlays both scroll areas. Fade content in place without
/// tinting the desktop twice or moving the targets during a reveal.
#[derive(Clone, Copy, Default)]
pub(super) struct Cover {
    band: f32,
    shown: f32,
}

impl Cover {
    pub(super) fn opacity(self, middle: f32) -> f32 {
        let t = ((middle - self.band) / super::chrome_scrim::FADE).clamp(0.0, 1.0);
        1.0 - self.shown * (1.0 - t * t * (3.0 - 2.0 * t))
    }
}

struct RowFade {
    edges: fade::Fade,
    cover: Cover,
    origin: f32,
}

impl RowFade {
    fn clearness(&self, top: f32, height: f32) -> f32 {
        self.edges.clearness(top, height) * self.cover.opacity(self.origin + top + height / 2.0)
    }

    fn wrap(&self, top: f32, height: f32, row: gpui_kit::AnyElement) -> gpui_kit::AnyElement {
        let opacity = self.cover.opacity(self.origin + top + height / 2.0);
        if opacity >= 1.0 { return self.edges.wrap(top, height, row) }
        div().w_full().flex_none().flex().flex_col().opacity(self.clearness(top, height)).child(row).into_any_element()
    }
}

fn glass_veil(theme: Theme, band: f32) -> gpui_kit::Div {
    use gpui_kit::{linear_gradient, linear_color_stop};
    let (colour, peak) = match theme.appearance {
        crate::theme::Appearance::Dark => (gpui_kit::black(), 0.22),
        crate::theme::Appearance::Light => (gpui_kit::white(), 0.40),
    };
    let height = band + super::chrome_scrim::FADE;
    let stops = [1.0, 0.94, 0.70, 0.36, 0.10, 0.0];
    let tint = |amount: f32| Hsla { a: peak * amount, ..colour };
    let mut veil = div().absolute().left_0().top_0().w_full().h(px(height));
    for (i, pair) in stops.windows(2).enumerate() {
        let edge = |n: usize| (height * n as f32 / 5.0).round();
        veil = veil.child(div().absolute().left_0().w_full().top(px(edge(i))).h(px(edge(i + 1) - edge(i)))
            .bg(linear_gradient(180.0, linear_color_stop(tint(pair[0]), 0.0), linear_color_stop(tint(pair[1]), 1.0))));
    }
    veil.child(div().absolute().left_0().top_0().w_full().h(px(band)).occlude())
}

/// The folder before a project's name in its heading, and the room between it and the name.
const HEAD_ICON: f32 = fan::MARK;
const HEAD_ICON_GAP: f32 = fan::GAP;

/// Centre the entire hover target on the pane title, including the Bots heading.
pub(super) const HEADING: f32 = design::PANE_HEAD_COMFORTABLE.height;
pub(super) const HEADING_TOP: f32 = 0.0;
pub(super) const HEAD_BUTTON: f32 = fan::MARK;

/// Both headers use the same pointer target, corner and animated wash.
pub(super) fn header_action(id: impl Into<gpui_kit::ElementId>, icon: &'static str, theme: Theme) -> controls::IconButton {
    controls::icon_button(id, icon, theme).chrome().boxed(controls::ICON_BUTTON).lifted()
}

/// Keep the smaller sidebar glyph on the row grid without shrinking its hit target.
pub(super) fn head_button(id: impl Into<gpui_kit::ElementId>, icon: &'static str, theme: Theme) -> controls::IconButton {
    let button = header_action(id, icon, theme).icon_size(controls::ICON_SMALL).role(gpui_kit::Role::Button);
    controls::own_press(button.m(px((HEAD_BUTTON - controls::ICON_BUTTON) / 2.0)))
}

const MACHINE: f32 = HEADING;
/// The most that the words a computer's heading says of how it stands may take (`says.rs`, 11 points): the longest of them, `Other build there`, is about 90, so the name keeps the rest of the line and
/// is the part that gives way when it is long.
const WORDS_MOST: f32 = 104.0;
/// How far under the point that was pressed the popover of a computer's sign or words opens: a press is on the middle of the 18-point button in the heading's 25, so this puts the popover's top just under
/// the heading, which stays in view above it with the words that the popover explains. Where the window has no room for it there it opens over the heading instead (`computer_menu::rises`).
pub(in crate::workspace) const WHY_BELOW: f32 = 16.0;
/// The words of a heading are 11 points and the name 13, and each is centred in the line, so the words ride a point above the name's baseline; this much top padding lowers them onto it.
const WORDS_DOWN: f32 = 2.0;
/// The most characters of a computer's name that are cut at the END like any other line of the list; a longer name is cut in the middle, where `build-eu-west-1` and `build-eu-west-2` still differ. A short name
/// cut in the middle (`sta...x`) reads as a fault, so it keeps its start.
const LONG_NAME: usize = 14;
/// The same margin surrounds bot rows, project rows and the footer.
pub(super) const SIDE: f32 = design::SM;
/// How many real points the plate under the row in front is put past the sum of the rows above it (see `side_plate`): far less than a device pixel at any screen.
const PLATE_TIE: f32 = 0.001;

/// How wide the box of the close is at the end of a row's title line: the 32 points that its slot has always been.
const END_CLOSE: f32 = 32.0;

#[inline(never)]
fn side_annotation(words: SharedString, size: f32, ink: gpui_kit::Hsla) -> gpui_kit::Div {
    div().flex_none().text_size(px(size)).line_height(px(model::morph::LINE)).text_color(ink).child(words)
}

/// What stands at the end of a row's title line comes by a fade where it stands (A1572): its place is kept from the first frame of the row, so nothing moves, and where motion is not wanted
/// (`widgets::moves`) it is there at once.
pub(super) fn fading_in(child: impl IntoElement, key: (&'static str, u64)) -> gpui_kit::AnyElement {
    fading_in_inner(child.into_any_element(), key)
}

#[inline(never)]
fn fading_in_inner(child: gpui_kit::AnyElement, key: (&'static str, u64)) -> gpui_kit::AnyElement {
    let holder = div().flex_none().child(child);
    if widgets::moves() {
        holder.with_animation(key, Animation::new(widgets::FADE), |holder, done| holder.opacity(widgets::settle(done))).into_any_element()
    } else {
        holder.into_any_element()
    }
}

/// The end of the title's line of a row that is no Manager's (A1572): a box as wide as what can stand there, the chevron of a stack and the close, and with no height of its own, so that the second
/// line under it keeps its right edge. It is drawn from the row's first frame and for as long as the row is drawn, empty at rest: the name has the same room, and nothing of the row is cut,
/// moved or wrapped when the pointer comes or goes. What stands in it is at its right edge, each where it will stand when both are there.
pub(super) fn end_slot(panes: usize, chevron: Option<gpui_kit::AnyElement>, trailing: Option<gpui_kit::AnyElement>) -> gpui_kit::Div {
    let room = END_CLOSE + if panes >= model::EACH_LEAST { controls::ICON + controls::XS } else { 0.0 };
    div()
        .relative()
        .flex_none()
        .w(px(room))
        .h(px(0.0))
        .child(div().absolute().inset_0().flex().items_center().justify_end().gap(px(controls::XS)).children(chevron).children(trailing))
}

/// A transparent disc with a narrow cutout outside its bounds, so overlapping glyphs keep their full size.
pub(super) fn cutout_ring(side: f32, theme: Theme) -> gpui_kit::Div {
    const RIM: f32 = 1.5;
    div().absolute().left(px(-RIM)).top(px(-RIM)).size(px(side + 2.0 * RIM))
        .shaped(Form::Round).border(px(RIM)).border_color(theme.ground)
}

/// How wide the edge is that is taken to make the column wider or narrower.
const EDGE: f32 = 6.0;
/// The toolbar, its padding and the separator. Quota rings reserve their own row when present.
const FOOT_PAD: f32 = 6.0;
pub(super) const FOOT: f32 = 1.0 + 2.0 * FOOT_PAD + controls::CONTROL;
/// What the foot keeps clear at each side of its row.
pub(super) const FOOT_SIDE: f32 = SIDE;
/// How far the Board's count stands from the funnel in the foot (his A858, R6), and how wide its button is at the least: a number of one or two digits is a button of that width, and
/// `99+` is a little wider.
pub(super) const FUNNEL_COUNT_GAP: f32 = design::XS;
pub(super) const FUNNEL_COUNT_LEAST: f32 = 20.0;
/// Reserve the widest count, its urgent dot and the gap beside the funnel.
pub(super) const FUNNEL_COUNT_ROOM: f32 = FUNNEL_COUNT_GAP + 32.0 + design::XS + 6.0;
/// The menu sits two points above the controls, including the margin below them.
pub(super) const FOOT_MENU_RISE: f32 = FOOT_PAD + controls::CONTROL + 2.0;
pub(super) const LIST_END: f32 = 20.0;
/// What the list lets for the one block that it says when no tab is listed (the eye is on and nothing is going on). The block is 32 points of
/// its sentence with nothing under it, and 52 with `NO_AGENT_FILLS` under it on one line (68 on two: the words have the column's width less 64
/// points, which is 176 at the usual 240 and 136 at the narrowest, 200), so the 64 is what the rows after it are counted from, to within 12.
pub(super) const NO_ROWS: f32 = 64.0;
/// What fills the list that has nothing in it (`build134_rex_small_words`, row 14 of Rex's 40 small things): the line under the block's sentence,
/// as the Files panel says what shows up in an empty folder (`A file you make shows up here`). It is no longer than 29 letters so that it is one
/// line of the usual column, and what is listed in this mode is what the agents are doing.
pub(super) const NO_AGENT_FILLS: &str = tr_const!("Agents you start show up here");
/// What the head of the list keeps clear at its right: its last button is not at the very edge of the column.
const HEAD_RIGHT: f32 = 12.0;
/// How far the first row of a list that has no heading stands under the head's buttons: a heading has its own room over its word (`HEADING_TOP`), a row has none, and the plate of the first
/// would touch the buttons of the row over it. It is made of the list's own length (the list's box does not move), so it scrolls away with the rows.
pub(super) const HEAD_GAP: f32 = 6.0;
/// How tall the row is that the chip of the projects has under the title row where the title row has no room for it (`build_vertical_list_project_chip`, his A983a; since his A1283i that is the
/// one case, the Back and Forward capsule drawn in a column too narrow to hold it and the chip together): the strip's chip, 28 high with four points above and below it. The list of the tabs
/// begins this much lower then.
pub(super) const CHIP_ROW: f32 = 36.0;
/// How far the chip of that row stands from the column's edge, on each side: what the head keeps clear at its right (`HEAD_RIGHT`). In the narrowest column, 200 points, the chip has
/// 176 of them at the most.
pub(super) const CHIP_SIDE: f32 = 12.0;

/// What the title row of the list holds besides the chip of the projects, and how it is padded (`head_room`).
#[derive(Clone, Copy, Debug)]
pub(super) struct HeadHolds {
    /// The room the row keeps clear at its left (the window's own buttons, or the head's padding) and at its right, in design points.
    pub(super) head_left: f32,
    pub(super) head_right: f32,
    /// The row is turned round (`turned_head`): the chip and the search stand at its left end, the capsule and the button that puts the list away at its right.
    pub(super) turned: bool,
    /// The button that puts the list away (or the drawer's pin), the capsule of Back and Forward, and the search are drawn in the row.
    pub(super) hide: bool,
    pub(super) nav: bool,
    pub(super) search: bool,
}

/// Where the chip of the projects stands in the title row and how much room it has there, for a column `width` design points wide.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct HeadRoom {
    /// How far from the column's left edge the chip begins: the tests of the row read it, and the menu of the chip hangs from the rows' own left edge (`strip_scope::Hang`) and does not need it.
    #[cfg(test)]
    pub(super) chip_at: f32,
    /// How wide it may be: what is left of the row between the buttons on either side of it, a gap from each. Under `strip_scope::BARE_ROOM` the row has no room for even the folder.
    pub(super) room: f32,
}

/// The one row of the head: the window's own buttons (their room is `head_left`), the button that puts the list away, the capsule of Back and Forward where it is drawn, the chip of the projects, and
/// the search at the far end; turned round, the search and the chip first and the capsule and the button last (his A1283i). Everything stands at a place that is the same in every frame: the chip
/// begins where the buttons before it end and has what is left of the row before the buttons after it, so that nothing is drawn over anything else and nothing moves for the pointer.
pub(super) fn head_room(width: f32, holds: HeadHolds) -> HeadRoom {
    let gap = design::rhythm::BETWEEN_THINGS;
    let control = design::rhythm::CONTROL;
    let hide = if holds.hide { control } else { 0.0 };
    let nav = if holds.nav { super::nav_buttons::room() } else { 0.0 };
    let search = if holds.search { control } else { 0.0 };
    let group = hide + nav + if holds.hide && holds.nav { gap } else { 0.0 };
    let (before, after) = if holds.turned { (search, group) } else { (group, search) };
    let before = if before > 0.0 { before + gap } else { 0.0 };
    let after = if after > 0.0 { after + gap } else { 0.0 };
    HeadRoom {
        #[cfg(test)]
        chip_at: holds.head_left + before,
        room: width - holds.head_left - holds.head_right - before - after,
    }
}

/// The paddings of the head of a column at the right edge, as `(left, right)`: the usual `HEAD_RIGHT` at each side, and the room of the window's own buttons (`caption`, none where the window
/// draws them at the left or not at all) besides at the right. `buttons` is what the head's own buttons take side by side. A column too narrow for them beside the window's buttons gives up
/// the left padding first and then the right one, so that the last button of the head never stands under the window's own; one narrower still keeps no padding.
fn head_paddings(width: f32, caption: f32, buttons: f32) -> (f32, f32) {
    let spare = (width - caption - buttons).max(0.0);
    let left = HEAD_RIGHT.min(spare);
    (left, caption + HEAD_RIGHT.min(spare - left))
}

/// How often the ages are painted again while the window is in front.
const AGES_EVERY: Duration = Duration::from_secs(60);
/// How much of the list above and below the visible window is still built as rows: two rows each way, so a wheel step shows
/// a row at once.
const SIDE_OVERSCAN: f32 = 72.0;

/// Whether an item `height` tall at `top` from the start of `#side-list` overlaps the visible window `[view_top, view_top + view_height]`
/// with `SIDE_OVERSCAN` of room on each side.
pub(super) fn row_in_view(top: f32, height: f32, view_top: f32, view_height: f32) -> bool {
    top + height >= view_top - SIDE_OVERSCAN && top <= view_top + view_height + SIDE_OVERSCAN
}

/// Where the popover of a computer in trouble opens for a press at `at` on its heading: under the heading (`WHY_BELOW`), whether the press was on its sign, its words or its name with the right button, so
/// that the popover never stands over the words that it explains.
fn under_heading(at: gpui_kit::Point<gpui_kit::Pixels>) -> gpui_kit::Point<gpui_kit::Pixels> {
    gpui_kit::point(at.x, at.y + px(WHY_BELOW))
}

/// What says of a project, by its root, that the list draws it folded (`Some(true)`), whole (`Some(false)`) or as the press of its heading left it (`None`): the `force` of
/// `Workspace::sections_counted_with`, which the move of a fold draws its two ends from (`list_motion.rs`).
pub(super) type FoldSaid<'a> = &'a dyn Fn(&Path) -> Option<bool>;

/// The ink of the second line of a tab. What asks for the person or failed says so in its own colour; the rest is quiet. The line is WORDS (11.5 points,
/// read at 4.5 to 1), so it takes the colour of the state's words (`Status::word_colour`) and not the colour of its dot, which is made to be seen at 3 to 1.
pub(super) fn second_line_ink(status: Option<mark::Status>, theme: Theme) -> gpui_kit::Hsla {
    match status {
        Some(status @ (mark::Status::Needs | mark::Status::Failed | mark::Status::Limit)) => status.word_colour(theme),
        _ => theme.text_dim,
    }
}

/// `second_line_ink` for a row: the line of a tab that sleeps is as quiet as its name, unless the tab is asked for or failed (nothing that sleeps is, but a pane of it may be).
pub(super) fn row_line_ink(row: &Row, status: Option<mark::Status>, theme: Theme) -> gpui_kit::Hsla {
    match status {
        Some(mark::Status::Needs | mark::Status::Failed | mark::Status::Limit) => second_line_ink(status, theme),
        _ if row.sleep.is_some_and(mark::Sleep::quiets_the_name) => theme.text_faint,
        _ => second_line_ink(status, theme),
    }
}

/// The menu of a tab, open where it was asked for; or, with no tab, the list of the tabs that were closed lately (a right click on
/// a `+`), which is no tab's and so does not go when a tab does.
pub(super) struct TabMenu {
    /// The tab the menu is of, which the menu goes with.
    pub(super) tab: Option<u64>,
    /// What the layer it is drawn in is called: the menu of a tab, the list of the closed ones, the bar's own menu.
    pub(super) layer: &'static str,
    /// Where, across the window and down it.
    pub(super) at: (f32, f32),
    /// The corner of the menu that stands at `at`: none for a menu that hangs from it (its upper left corner), and a lower one for a menu that rises from a button at the window's
    /// foot (the one menu's button in the foot of the list, `open_foot_menu`, and every menu asked for in the row of a bar at the foot, `menu_stands`).
    pub(super) rises: Option<gpui_kit::Anchor>,
    popup: Entity<PopupMenu>,
    /// The field that the menu has in its first row, for the menu that has one (the strip's project menu): a script's `type` is given to it while it has the keyboard.
    pub(super) field: Option<Entity<Field>>,
    _let_go: Subscription,
}

/// What the menu of a tab does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum TabDo {
    Rename,
    Mark,
    /// Pin it to the start of the row, or let go of that.
    Pin,
    Unpin,
    Close,
    /// Let go of the project a tab was kept with. The menu only takes that link away from a tab that has one (his A949c: its line that set the link was not understood and is gone);
    /// the palette's `Keep tab with project` and carrying a tab among another project's tabs (`drop_tab_on`) are the ways that set it.
    LetGo,
    CloseOthers,
    CloseAfter,
    /// Fold the tabs of its project into one chip (the strip's; a sidebar groups by itself).
    Fold,
    /// Add the tab's agent under a Manager: the list of the Managers opens (the way of the keyboard to what a drop on a Manager's row does).
    Hook,
    /// Mute the tab, or let it speak again: its banners, sounds and Dock number stop, its dot stays (`tab_mute.rs`, build129).
    Mute,
    Unmute,
    /// Bring the helper of a helper's tab beside its Manager, in the Manager's tab (`Show beside claude`, `bring_beside`): a line only a helper's tab has,
    /// and with a label of its own that `open_tab_menu` writes.
    Beside,
    /// Move the tab one place back: left along the strip, up in the list at the side (the palette's `Move tab left` and `Move tab up`, for the tab the menu was asked on).
    MoveBack,
    /// The same the other way: right along the strip, down in the list.
    MoveForward,
    /// Make the folder that was made for the tab's Thread a project (`scratch_threads`): a line only a tab with such a folder has.
    TurnIntoProject,
    /// Put the whole tab into the tab in front (`tab_merge.rs`, b3319): a line every tab has but the one in front.
    MergeIntoFront,
    /// Take the agent of the tab out into a window of its own (`agent_window.rs`): a line only a tab whose pane in front is an agent that runs here has.
    MoveToWindow,
    /// Close the helpers of the Manager in the tab that are done, as the roster's `Close done` does (`close_done_helpers`): a line only a tab that has a Manager with one done has.
    CloseDone,
    /// Mark the pane that has the keyboard in the tab as unread, so that the tab rings for it (`unread_marks.rs`, b4146): a line of every tab whose pane can be marked.
    MarkUnread,
    /// Put out the ring of every pane of the tab (`unread_marks.rs`): the line of a tab while one of its panes rings.
    MarkRead,
    /// Move the tab to another project of the window, picked from the page that the palette's `Move tab to project...` opens (`tab_to_project.rs`, b4266): the way of the keyboard and of the menu to what a
    /// drop on a heading does. A line of a tab while the window has a project that the tab is not in already.
    MoveToProject,
    /// Go on with the Thread of the tab in a project that exists, in the folder of that project and with what was said in it, picked from the page that opens (`thread_attach.rs`): a line only a
    /// Thread that has no project and has been spoken in has. `Move to project...` only puts the tab among the tabs of a project; this line is the one that moves the agent's work.
    ContinueInProject,
    /// Write one reply for the Threads of the chosen tabs and send it to each of them as a message of its own (`reply_sheet.rs`): a line only the menu of several chosen tabs has, where two or more hold a Thread.
    Reply,
    /// Show a pane of another tab beside the pane that names the tab, for a while, picked from the page that the palette's `Compare with...` opens (`compare_panes.rs`): a line of every tab while the window has
    /// another one.
    CompareWith,
}

/// What the window keeps of the sidebar.
pub(super) struct SidebarState {
    /// How wide it was made at the LEFT, once its edge was taken. The width for the side the list stands on is `chosen`.
    pub(super) width: Option<f32>,
    /// How wide it was made at the RIGHT (`tabs_side = "right"`, build187): each side keeps its own, so a list put back finds the width it had there.
    pub(super) width_right: Option<f32>,
    /// Only the tabs with an agent in them are listed, two lines each.
    pub(super) activity: bool,
    /// The past sessions of the project in front are rows of the list, after the live ones of that project (his A1089a): the one switch for them, the line
    /// `Past sessions` of the funnel's menu. On unless the window kept it off (`State::list_past_off`).
    pub(super) past: bool,
    /// The projects whose `More (N)` was pressed: the list lists all of their past sessions under their tabs and not the first three (`list_rest_shown`). Each project by itself, in memory, never saved.
    pub(super) past_open: HashSet<PathBuf>,
    /// Its edge is being dragged.
    resizing: bool,
    /// The menu of a tab, while it is open.
    pub(super) menu: Option<TabMenu>,
    /// Where the keyboard was put while the menu was open, to be taken out of it if the menu goes without being closed.
    pub(super) menu_focus: Option<FocusHandle>,
    /// The scroll area of the list: the tabs and the past sessions among them are laid in it, and the rows of those (`card::past_rows`) read how far it is scrolled.
    pub(super) scroll: ScrollHandle,
    /// The tab that was in front when the list last showed its row, to know when another comes to the front: the list is scrolled to
    /// the open row then, and not at the frames between (a person who scrolled it away keeps it where it was left).
    shown_front: Cell<Option<u64>>,
    /// Whether the last column drew the chip of the projects in a row of its own under the title row, because the title row had no room for even the folder beside what the person has put in it
    /// (`side_column`): the rows of the tabs begin `CHIP_ROW` lower then, which the ring of a focus area reads (`list_chip_row`). Every other column has the chip in its title row.
    chip_apart: Cell<bool>,
    /// Whether the last column drew the chip of the projects with its words, or in a row of its own that has them (`side_column`): the chip names the project that the list is narrowed to then,
    /// and the one group that is left needs no heading for it. With no room for the words the heading says it (`sections_in_mode`).
    chip_says_scope: Cell<bool>,
    /// Paints the ages again every little while, as long as the window is in front.
    ages: Option<Task<()>>,
    /// The last time it came or went: how the panes got from where they stood to where they are. It is kept after its
    /// moment is over, so that the animations of it are not made again, and goes with the next one.
    sway: Option<Sway>,
    /// How wide it was laid out in the frame before, which tells that it came or went.
    laid: Option<f32>,
    /// Where the left edge of the panes ends in the frame before: what the move of a list that comes or goes begins from (`Sway::edge_from`).
    laid_edge: f32,
    /// How wide the window is in this frame, which `Workspace::render` says before it asks `follow_sidebar`, and how wide it was in the frame before: a list that comes or goes in a frame in which
    /// the window changed size does not give the panes the move of their width (`Sway::glides`).
    pub(super) window_now: f32,
    laid_window: f32,
    /// The programs in the panes are told no size while a move of the panes' left edge is on, and are told the one it ends at, once, after it (`hold_program_sizes`).
    sizes_held: bool,
    /// How many times it came or went, to tell the animations of one from those of the one before.
    swayed: u64,
    /// Asks for the last frame of a sway, which no animation would ask for once it is over.
    end: Option<Task<()>>,
    /// A door to the sessions (a key, the palette, the clock of the strip) was used and asked for the past rows to be seen: the list is scrolled once to the first of them
    /// (`reveal_past`). A press of the pointer never asks, and the list stays where it was left. In memory, never saved.
    pub(super) reveal_past: Cell<bool>,
    /// The tab that is carried over the list, and where the pointer rests on it (`tab_hook`): only while a tab is carried.
    pub(super) carry: Option<tab_hook::Carry>,
    /// What the wheel over the list has counted of the gesture under way (`tabs_wheel`, `sidebar_wheel.rs`). In memory, never saved.
    pub(super) wheel: crate::sidebar::wheel::Wheel,
    /// The add that the list of the tabs asked the server for and waits to hear of (`tab_hook::Asked`).
    pub(super) asked: Option<tab_hook::Asked>,
    /// What the list knows of a carry for the timer that scrolls it near its top and its foot (`sidebar_pull.rs`). In memory, never saved.
    pub(super) pull: super::sidebar_pull::ListPull,
    /// What the pill that follows the carried tab says under its name: written when the list is drawn, read when the pill is.
    pub(super) says: tab_hook::Said,
    /// The project whose heading a carried project would take the place of: lit while a project is carried over it (`project_move.rs`).
    pub(super) project_over: Option<PathBuf>,
    /// The list was put away by a swipe (`sidebar_swipe`, `sidebar_swipe.rs`): the tabs are in the strip until a swipe, the layout button, the View menu or
    /// the palette brings it back. The window's own memory: the file's `tabs` key is not changed, and a restart has the list back.
    pub(super) away: bool,
    /// The two-finger swipe that puts the list away and brings it back, while the fingers are on the trackpad.
    pub(super) swipe: model::swipe::Swipe,
    /// How many times the end of a hold drew the window again: what a test reads of the timer that `tab_hook` starts for it.
    #[cfg(test)]
    pub(super) hold_ends: u32,
    /// The programs that the list of what goes on keeps a tab for, while `activity_idle` is on (`idle_tabs.rs`): in memory, never saved.
    pub(super) idle: super::idle_tabs::IdleTabs,
    /// Cmd held for the numbers of the tabs, in the strip and in the list alike, while `tab_numbers` is on (`tab_numbers.rs`): in memory, never saved.
    pub(super) numbers: super::tab_numbers::Numbers,
    /// The icons that hop (`tab_bounce`, `tab_bounce.rs`): in memory, never saved.
    pub(super) bounces: super::tab_bounce::Bounces,
    /// What the window keeps of the drawer while the list hides itself (`tabs_hide = "auto"`, `sidebar_hide.rs`): the one rule that says whether
    /// it is up, the clock that ends it, and the cards of tabs that hold it.
    pub(super) hiding: super::sidebar_hide::Hiding,
    /// What the last frame decided about the one row that a list put away leaves (`one_row.rs`): in memory, never saved.
    pub(super) one_row: super::one_row::OneRowState,
    /// What the window keeps of the pill that shows the top buttons under the pointer while the list is away (`chrome`, `chrome_pill.rs`): the rule, its clock
    /// and its glide. In memory, never saved.
    pub(super) chrome: super::chrome_pill::Chrome,
    /// The plate under the row in front, as the frame before left it (`model::plate`, `side_plate`). In memory, never saved.
    plate: PlateMemory,
    /// What the list remembers of its rows between two frames, to light a row once when its agent comes to ask or is done (`tab_flash.rs`). In memory, never saved.
    pub(super) flashes: super::tab_flash::Flashes,
    /// The glides of the rows between their forms, as the frame before left them (`model::morph`, `row_morph.rs`). In memory, never saved.
    pub(super) morph: super::row_morph::MorphMemory,
    /// What the list keeps of the order of its rows while the pointer is on it, by the computer's place and the number of each tab (`hold_still`, b2855): in memory, never saved.
    pub(super) hold: super::hold_still::Hold<(usize, u64)>,
    /// The tabs whose panes are unfurled under their rows, a line for each pane (`each_rows.rs`): in memory, never saved.
    pub(super) unfurled: std::collections::BTreeSet<u64>,
    /// The headings that were pressed lately, whose quiet rows are still on their way away or back (`list_motion.rs`): in memory, never saved.
    pub(super) folds: Vec<list_motion::FoldMove>,
    /// How many times the funnel turned the list to the other view: the rows of the new view come in over `list_motion::SWAP`, one move for each (in memory, never saved).
    pub(super) swaps: u64,
    /// The field of the foot's filter pill, made at the first frame the list is drawn, and how wide the pill is (`foot_filter.rs`): in memory, never saved.
    pub(super) foot: Option<Entity<Field>>,
    pub(super) foot_pill: foot_filter::Pill,
    /// How wide the open field of the foot would be, written when the foot is drawn, and whether the word `Filter` is in it (`foot_filter::field_room`): in memory, never saved.
    pub(super) foot_room: std::cell::Cell<f32>,
    /// How wide the column of the marks is for every row of the list in this frame (`tab_fan::common_column`): the widest pile that any row draws, which the titles of all of them stand after. Written when
    /// the list is drawn, read by each row. In memory, never saved.
    pub(super) column: std::cell::Cell<f32>,
    pub(super) foot_word: bool,
    /// The glances that a key asks for: when each ends, and the timer that draws the window again then (`glance.rs`). In memory, never saved.
    pub(super) glances: super::glance::Glances,
    /// The hole that the list opens for the tabs that are carried, and where it stands and goes (`list_gap.rs`): written when the list is drawn. In memory, never saved.
    pub(super) list_gap: std::cell::RefCell<Option<super::list_gap::ListGap>>,
    /// The tabs that were let go of last (a drop put them down, or a carry that was given up sent them home), and which let-go it was: their rows settle into their places
    /// by a short fade that begins again for each let-go (`list_gap.rs`). In memory, never saved.
    pub(super) settled: std::cell::RefCell<super::list_gap::Settled>,
    /// The rows that came into the list, one change at a time: every row of a change fades in on the one start of it (`glide::Arrivals`, b4260). Told of the tabs in `follow_sidebar`. In memory, never saved.
    pub(super) arrivals: super::glide::Arrivals,
    /// The card of the eye of the tabs along the top (b3344): where it stands, how a hand holds it, where the eye is and the keyboard it takes while it hangs from the bar
    /// (`sidebar_activity.rs`). In memory, never saved.
    pub(super) popup: activity_card::Popup,
    /// The card of the row that the pointer rests on, which stands beside the list (`beside_card.rs`). In memory, never saved.
    pub(super) beside: super::beside_card::Beside,
    /// Whether the section `Disconnected` at the foot of the list is open (`computers::Disconnected`, b4147). Shut at first; in memory, never saved.
    pub(super) disconnected_open: bool,
}

/// What the list keeps of its plate from one frame to the next. The list is drawn through `&self`, so it is kept in cells. The strip of tabs keeps one the same way (`strip_moves.rs`).
#[derive(Default)]
pub(super) struct PlateMemory {
    /// The plate as the last frame that drew the list left it.
    plate: Cell<Option<Plate>>,
    /// The pass of the window (`passes`) that frame was.
    drawn_in: Cell<u64>,
    /// How many times the window has been drawn (`follow_sidebar`, once for each). A plate that the pass before this one did not leave is the plate of a list that was
    /// not on show since (the strip had the tabs, the drawer was away, the overview was open), and the plate that was there is not the one to glide from.
    passes: Cell<u64>,
    /// Whether the plate is still on its way, with motion wanted: the row it is going to has not got it yet.
    flying: Cell<bool>,
}

impl PlateMemory {
    /// The window is drawn once more.
    pub(super) fn pass(&self) {
        self.passes.set(self.passes.get() + 1);
    }

    /// The plate of this frame of the list: told where the row in front stands, it follows (`Plate::follow`) and is kept for the frame after.
    pub(super) fn step(&self, chosen: Option<(u64, Spot)>, now: Instant) -> Option<Plate> {
        let before = self.plate.get().filter(|_| self.drawn_in.get() + 1 >= self.passes.get());
        let plate = Plate::follow(before, chosen, now);
        self.plate.set(plate);
        self.drawn_in.set(self.passes.get());
        self.flying.set(widgets::moves() && plate.is_some_and(|plate| !plate.settled(now)));
        plate
    }

    /// Whether the plate of this frame has some way to go: the row in front keeps the look of a row pointed at until it has come.
    pub(super) fn flying(&self) -> bool {
        self.flying.get()
    }
}

/// A sidebar that came or went: the width it had and has now (none is 0), where the panes began and begin, and which time it was.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Sway {
    from: f32,
    to: f32,
    /// Where the left edge of the panes was DRAWN in the frame before (where it was laid, and as far on as a move that was still on its way had taken it) and where it ends: the edge goes
    /// from the one to the other (`folding_area`), so the first card is where it was in the first frame of the move. The list's width is not that difference: the panes begin the gutter of 8
    /// from the window's edge where no list is and at the list's edge where it is, and with the panel of the Sessions open they begin after the panel in one of the two states.
    edge_from: f32,
    edge_to: f32,
    /// Whether the panes follow that edge frame by frame (`folding_area`) or are laid at the room where it ends from the first frame and drawn shifted by the way it has left (`slide_layer`).
    /// They follow it when the list is the only thing that changes the room: the window is as wide in the frame it comes or goes as in the frame before, and the switch that makes the window follow
    /// the list is off. Where the window changes size in that frame, or is made to change by the list, the room the panes have goes with the window and is a width that they had neither before nor
    /// after (a Thread read half way up would lose its place in it), so those moves keep the route that asks nothing of their width.
    glides: bool,
    /// How much of the list's column was in the window in the frame before the move began: all of it (1) where the list was in the layout, none (0) where it was away, and between the two where a
    /// move that this one cuts short had taken it. The column goes from there to all of it (a list that comes) or to none of it (one that goes) on the panes' edge's own curve and time (`column_at`).
    column_from: f32,
    serial: u64,
    since: Instant,
}

impl Sway {
    /// How far on its time the move is `now`, from 0 to 1.
    fn done_at(&self, now: Instant) -> f32 {
        (now.saturating_duration_since(self.since).as_secs_f32() / widgets::MOTION.as_secs_f32()).min(1.0)
    }

    /// How much of the list's column is in the window `now`: the share of its width that is on this side of the window's edge, 1 where all of it is. It goes from `column_from` to all of it
    /// (a list that comes) or to none of it (one that goes) by `sway_offset`, as the left edge of the panes goes from `edge_from` to `edge_to` (`folding_area`), and counts the time from the
    /// same moment (`since`), so that in every frame the column's right edge and that edge are at the same share of their ways: the rows are never past the ground that the list has.
    fn column_at(&self, now: Instant) -> f32 {
        let end = if self.to > 0.0 { 1.0 } else { 0.0 };
        end + sway_offset(self.column_from, end, self.done_at(now))
    }
}

/// How far the contents of a list at the right slide as it comes or goes (`sidebar_look`).
const SLIDE: f32 = 12.0;

/// How long after the move of the panes' edge the programs are still held back from a size: the grid of a pane takes a new width at most once in 140 ms while the edge is on its way, and the last
/// width a little after it has stood still (`view::resize_glide`), so a program told at the end of the move itself would be told the width before the last, and then the last.
const SIZES_SETTLE: Duration = Duration::from_millis(90);

/// How far to the right of where the move ends the left edge of the panes stands, when a sidebar has come or gone and `done` of its time is done: the whole of the difference of the two
/// places at the start, none at the end, on the list's one curve (`widgets::list_way`: the drawer and the corner room of the first head move on it too). The room that the panes are laid in
/// has that edge and the right one that stays, so each card is as wide in a frame as the room it has then (`folding_area`).
pub(super) fn sway_offset(from: f32, to: f32, done: f32) -> f32 {
    (from - to) * (1.0 - widgets::list_way(done))
}

/// How clear the contents of the sidebar are, and how far outside their place, when `done` of its time is done: they fade and slide a little, in as it comes and out as it goes, the fade and the
/// slide on the list's one curve. Only a list at the RIGHT has this: it moves none of the panes' edges, so no ground goes with its rows. A list at the left slides its whole column with the
/// panes' left edge instead (`Sway::column_at`), so that its rows and the ground that they lie on are one thing (his A1163g).
pub(super) fn sidebar_look(coming: bool, done: f32) -> (f32, f32) {
    let way = widgets::list_way(if coming { done } else { 1.0 - done });
    // Natural's way goes a hair past the end: the contents slide by it, but they are never clearer than clear.
    (way.min(1.0), -SLIDE * (1.0 - way))
}

impl SidebarState {
    pub(super) fn new(width: Option<f32>, activity: bool) -> Self {
        SidebarState {
            width,
            width_right: None,
            activity,
            past: true,
            past_open: HashSet::new(),
            resizing: false,
            menu: None,
            menu_focus: None,
            scroll: ScrollHandle::new(),
            shown_front: Cell::new(None),
            chip_apart: Cell::new(false),
            chip_says_scope: Cell::new(true),
            ages: None,
            sway: None,
            laid: None,
            laid_edge: 0.0,
            window_now: 0.0,
            laid_window: 0.0,
            sizes_held: false,
            swayed: 0,
            end: None,
            reveal_past: Cell::new(false),
            carry: None,
            asked: None,
            pull: Default::default(),
            wheel: Default::default(),
            says: Default::default(),
            project_over: None,
            away: false,
            swipe: Default::default(),
            #[cfg(test)]
            hold_ends: 0,
            idle: Default::default(),
            numbers: Default::default(),
            bounces: Default::default(),
            hiding: super::sidebar_hide::Hiding::new(),
            one_row: Default::default(),
            chrome: super::chrome_pill::Chrome::new(),
            plate: PlateMemory::default(),
            flashes: Default::default(),
            morph: Default::default(),
            hold: Default::default(),
            unfurled: Default::default(),
            folds: Vec::new(),
            swaps: 0,
            foot: None,
            foot_pill: Default::default(),
            foot_room: std::cell::Cell::new(0.0),
            column: std::cell::Cell::new(0.0),
            foot_word: false,
            glances: Default::default(),
            list_gap: std::cell::RefCell::new(None),
            settled: Default::default(),
            arrivals: Default::default(),
            popup: Default::default(),
            beside: Default::default(),
            disconnected_open: false,
        }
    }

    /// With the width the list was given at the right, as the layout kept it.
    pub(super) fn with_right_width(mut self, width: Option<f32>) -> Self {
        self.width_right = width;
        self
    }

    /// With the switch of the past sessions as the layout kept it (`State::list_past_off`: not said, they are listed).
    pub(super) fn with_past(mut self, past: bool) -> Self {
        self.past = past;
        self
    }

    /// The width that its edge was taken to on `side`: none where it never was.
    pub(super) fn chosen(&self, side: TabsSide) -> Option<f32> {
        match side {
            TabsSide::Left => self.width,
            TabsSide::Right => self.width_right,
        }
    }

    /// The edge of the list on `side` was taken to `width`: the other side keeps what it had.
    pub(super) fn choose(&mut self, side: TabsSide, width: f32) {
        match side {
            TabsSide::Left => self.width = Some(width),
            TabsSide::Right => self.width_right = Some(width),
        }
    }

    /// The list changed its side: what belonged to the old edge is let go (the drawer that came with the pointer there, a swipe under way, the menu
    /// of a tab, the card beside the list, the drag of the edge, the slide that was under way), so that nothing of the old side is drawn or heard at the new one.
    pub(super) fn side_changed(&mut self) {
        self.hiding.forget();
        self.swipe.forget();
        self.beside.dismiss();
        self.menu = None;
        self.resizing = false;
        self.sway = None;
    }
}

/// What the menu of a tab has, in the order it is shown: the label, the name the probes know it by, and what it does.
/// The picture before a line of the menu of a tab.
fn tab_menu_icon(what: TabDo) -> &'static str {
    match what {
        TabDo::Rename => assets::PENCIL,
        TabDo::Mark => assets::BOT,
        TabDo::Pin | TabDo::Unpin => assets::PIN,
        TabDo::LetGo | TabDo::Fold | TabDo::TurnIntoProject | TabDo::MoveToProject | TabDo::ContinueInProject => assets::FOLDER,
        TabDo::Close | TabDo::CloseOthers | TabDo::CloseAfter | TabDo::CloseDone => assets::CLOSE,
        TabDo::Hook => assets::CROWN,
        TabDo::Mute | TabDo::Unmute => assets::BELL_OFF,
        TabDo::Beside | TabDo::MergeIntoFront | TabDo::CompareWith => assets::SPLIT_RIGHT,
        TabDo::MoveBack => assets::ARROW_LEFT,
        TabDo::MoveForward => assets::ARROW_RIGHT,
        TabDo::MoveToWindow => super::menus::picture::TO_WINDOW,
        TabDo::MarkUnread => assets::BELL_DOT,
        TabDo::MarkRead => assets::BELL,
        TabDo::Reply => assets::SQUARE_PEN,
    }
}

/// The keys that do the same as a line of the menu of a tab, for the three lines that have a key of their own: the one that closes this tab,
/// the one that renames it and the one that marks it as unread. A PC says the keys that the window binds there (`keymap::live::keys_or`), which are not the Mac's.
fn tab_menu_keys(what: TabDo) -> Option<&'static str> {
    match what {
        TabDo::Close => keys_or("close-tab", "\u{2325}\u{2318}W"),
        TabDo::Rename => keys_or("rename-tab", "\u{21e7}\u{2318}R"),
        TabDo::MarkUnread => keys_or("mark-as-unread", "\u{2325}\u{2318}U"),
        _ => None,
    }
}

/// How a line of the menu of a tab looks: its picture, and for a line that has a key the keys that do the same. No line
/// is in the red of what throws something away: closing a tab is what this menu is for, and a closed tab can be brought back
/// from the list of the closed ones, so the three lines of closing read as the rest of the menu does.
pub(super) fn tab_menu_look(what: TabDo) -> controls::MenuLook {
    controls::MenuLook { icon: Some(tab_menu_icon(what)), keys: tab_menu_keys(what).map(Into::into), ..Default::default() }
}

/// The swatch of the row of colours: the dot, and the box about it (the ring of the chosen one stands in the box, and so does the wash of the one pointed at).
/// Nine of them and the label fit the 236 points of the menu.
const SWATCH: f32 = 12.0;
const SWATCH_BOX: f32 = 18.0;

/// The row of Color in the menu of a tab: the eight colours of the mark menu and none. `tint` is the colour that the tab's agent has now (an
/// index into `mark::TINTS`), the chosen one wears a ring; a swatch answers a click by writing the colour to the mark of the tab's pane and
/// closing the menu, and the colour that is clicked again is the agent's own. The row takes no click of its own (it is a disabled line of the
/// menu, so the keyboard walks past it): Mark agent is the way to a colour from the keys.
fn tab_color_row(tint: Option<usize>, tab: u64, this: gpui_kit::WeakEntity<Workspace>, theme: Theme) -> gpui_kit::AnyElement {
    let swatch = |ix: Option<usize>, this: gpui_kit::WeakEntity<Workspace>| {
        let chosen = tint == ix;
        let (name, fill) = match ix {
            Some(ix) => (mark::TINTS[ix].0, Some(Hsla::from(gpui_kit::rgb(mark::TINTS[ix].1)))),
            None => ("none", None),
        };
        probe::named(
            div()
                .id(("tab-menu-color", ix.map_or(0, |ix| ix + 1)))
                .size(px(SWATCH_BOX))
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .shaped(Form::Round)
                .cursor_pointer()
                .border_1()
                .border_color(if chosen { theme.text } else { gpui_kit::transparent_black() })
                .when(!chosen, |swatch| controls::fade_fill(swatch, controls::hover_fill(&theme)))
                .child(match fill {
                    Some(colour) => div().size(px(SWATCH)).shaped(Form::Press).bg(colour),
                    // None is an empty ring: the colour is the agent's own.
                    None => div().size(px(SWATCH)).shaped(Form::Press).border_1().border_color(theme.text_faint),
                })
                .on_click(move |_, window, cx| {
                    cx.stop_propagation();
                    this.update(cx, |this, cx| this.set_tab_color(tab, ix, window, cx)).ok();
                }),
            move || format!("tab-menu-color-{name}"),
        )
    };
    // The word is a caption of the swatches and not a line that is pressed, so it stands in the dim ink where the lines of the menu stand in the full one (his A949e: a block says what
    // can be done in the ink of words, and keeps the rest quiet); the swatches are the colours themselves.
    div()
        .w_full()
        .h(px(controls::MENU_ROW))
        .flex()
        .items_center()
        .justify_between()
        .text_size(px(12.5))
        .text_color(theme.text_dim)
        .child(tr!("Color"))
        .child(
            div()
                .flex()
                .items_center()
                .children((0..mark::TINTS.len()).map(|ix| swatch(Some(ix), this.clone())))
                .child(swatch(None, this)),
        )
        .into_any_element()
}

/// The lines of the menu of a tab. `pinned` is a tab pinned to the start of the row; `kept` one that is kept with a
/// project (which it can be let go of even when its shell is in none); `in_project` one that has a project, which the strip can fold into one chip;
/// `vertical` says which way "after" goes. No line sets the link to a project: a tab that is not kept has none about it (his A949c).
pub(super) fn tab_menu_items(pinned: bool, kept: bool, in_project: bool, vertical: bool) -> Vec<(&'static str, &'static str, TabDo)> {
    let mut items = vec![(tr!("Rename tab"), "rename", TabDo::Rename), (tr!("Mark agent\u{2026}"), "mark", TabDo::Mark)];
    items.push(if pinned { (tr!("Unpin tab"), "unpin", TabDo::Unpin) } else { (tr!("Pin tab"), "pin", TabDo::Pin) });
    if kept {
        items.push((tr!("Let go of project"), "let-go", TabDo::LetGo));
    }
    // The strip folds the tabs of a project into one chip; the pill on every tab's label that did it is gone, and it is here and in the palette.
    if in_project && !vertical {
        items.push((tr!("Fold project\u{2019}s tabs"), "fold", TabDo::Fold));
    }
    items.push((if pinned { tr!("Close pinned tab\u{2026}") } else { tr!(crate::row_verbs::CLOSE_TAB) }, "close", TabDo::Close));
    items.push((tr!("Close other tabs"), "close-others", TabDo::CloseOthers));
    let after = if vertical { tr!("Close tabs below") } else { tr!("Close tabs to the right") };
    items.push((after, "close-after", TabDo::CloseAfter));
    items
}

/// The line of the menu of a tab that adds its agent under a Manager, when there is one to add it to (`can`): after "Mark agent", where the
/// lines about the agent are. It opens the list "Add to which manager?", as the same line of the menu of a pane does.
pub(super) fn with_hook_line(mut items: Vec<(&'static str, &'static str, TabDo)>, can: bool) -> Vec<(&'static str, &'static str, TabDo)> {
    if can && let Some(at) = items.iter().position(|(_, _, what)| *what == TabDo::Mark) {
        items.insert(at + 1, ("Add to manager\u{2026}", "adopt", TabDo::Hook));
    }
    items
}

/// The line of the menu of a tab whose Thread works in a folder that was made for it (`scratch_threads`; `can`): it makes that folder a project. It stands before the line that pins the
/// tab, after the lines about its agent.
pub(super) fn with_scratch_line(mut items: Vec<(&'static str, &'static str, TabDo)>, can: bool) -> Vec<(&'static str, &'static str, TabDo)> {
    if can && let Some(at) = items.iter().position(|(_, _, what)| matches!(what, TabDo::Pin | TabDo::Unpin)) {
        items.insert(at, (tr!("Turn into project"), "turn-into-project", TabDo::TurnIntoProject));
    }
    items
}

/// The line of the menu of a tab that mutes it, or lets it speak again (`muted` is how it stands now): after the line that pins it, with the lines
/// that say how the tab is kept (`tab_mute.rs`). Its words are the palette's command's own, in the language of the window (b4152): the title while the tab speaks, `title_while_on` while it is muted.
pub(super) fn with_mute_line(mut items: Vec<(&'static str, &'static str, TabDo)>, muted: bool) -> Vec<(&'static str, &'static str, TabDo)> {
    let at = items.iter().position(|(_, _, what)| matches!(what, TabDo::Pin | TabDo::Unpin)).map_or(items.len(), |at| at + 1);
    items.insert(
        at,
        if muted {
            (Command::MuteTab.title_while_on().unwrap_or_default(), "unmute", TabDo::Unmute)
        } else {
            (Command::MuteTab.label(), "mute", TabDo::Mute)
        },
    );
    items
}

/// What the menu of a tab says of moving it: `Move tab left` and `Move tab right`, and `Move tab up` and `Move tab down` where the tabs are in the list at the side (`by_list`). The words are the
/// palette's commands' own, in the language of the window; `back` and `forward` say whether the tab has a place to go that way, and a line of a tab that has none is not pressed.
pub(super) fn move_lines(by_list: bool, back: bool, forward: bool) -> [(&'static str, &'static str, TabDo, bool); 2] {
    if by_list {
        [(Command::MoveTabUp.label(), "move-up", TabDo::MoveBack, back), (Command::MoveTabDown.label(), "move-down", TabDo::MoveForward, forward)]
    } else {
        [(Command::MoveTabLeft.label(), "move-left", TabDo::MoveBack, back), (Command::MoveTabRight.label(), "move-right", TabDo::MoveForward, forward)]
    }
}

/// The group of the menu of a tab that a line stands in: the helper's own line first of all, then what is done with the tab's agent (its name, its mark and Manager, with the row of
/// colours), how the tab is kept (pinned, muted, read, made into a project), where it stands (moved, merged, taken out into a window), what it has to do with a project, the sections of
/// the list (`SECTIONS`), and last, apart, the lines that close (`controls::grouped` draws the one line between two groups).
pub(super) fn tab_menu_group(what: TabDo) -> u8 {
    match what {
        TabDo::Beside => 0,
        TabDo::Rename | TabDo::Mark | TabDo::Hook => 1,
        TabDo::Pin | TabDo::Unpin | TabDo::Mute | TabDo::Unmute | TabDo::MarkUnread | TabDo::MarkRead | TabDo::TurnIntoProject | TabDo::Reply => 2,
        TabDo::MoveBack | TabDo::MoveForward | TabDo::MergeIntoFront | TabDo::MoveToWindow | TabDo::CompareWith => 3,
        TabDo::ContinueInProject | TabDo::MoveToProject | TabDo::LetGo | TabDo::Fold => 4,
        TabDo::Close | TabDo::CloseOthers | TabDo::CloseAfter | TabDo::CloseDone => TAB_MENU_CLOSE,
    }
}

/// The group of the menu of a tab that holds the sections of the list (a caption, a line for each section and `New section`), the group of the lines that add-ons put there while a plugin's list stands
/// (`plugin_list_slots.rs`), and the group that closes, which stands after them.
const TAB_MENU_SECTIONS: u8 = 5;
const TAB_MENU_ADD_ONS: u8 = 6;
const TAB_MENU_CLOSE: u8 = 7;

/// The menu of a tab as it is shown: the lines of `items`, each with whether it can be pressed, and after the line that mutes the tab (or lets it speak again), where its being kept ends, the two
/// that move it (`move_lines`).
pub(super) fn tab_menu_lines(
    items: Vec<(&'static str, &'static str, TabDo)>,
    by_list: bool,
    back: bool,
    forward: bool,
) -> Vec<(&'static str, &'static str, TabDo, bool)> {
    let at = items.iter().position(|(_, _, what)| matches!(what, TabDo::Mute | TabDo::Unmute)).map_or(items.len(), |at| at + 1);
    let mut lines: Vec<(&'static str, &'static str, TabDo, bool)> = items.into_iter().map(|(label, key, what)| (label, key, what, true)).collect();
    lines.splice(at..at, move_lines(by_list, back, forward));
    lines
}

/// Whether the two lines of the menu of a tab that close other tabs would close any: `Close other tabs` and the line that closes the tabs after this one, for the tab `keep` among the tabs as they
/// stand in `order` (`tabs::to_close`, which `close_tabs_but` asks the same). A window of one tab has no other, the last tab has none after it, and the pinned tabs are left by both.
pub(super) fn closes_some(order: &[usize], pinned: &[bool], keep: usize) -> (bool, bool) {
    (!tabs::to_close(order, pinned, keep, false).is_empty(), !tabs::to_close(order, pinned, keep, true).is_empty())
}

/// The two lines that close other tabs stay in the menu where they would close none, and are not pressed, as the lines that move the tab are not where it has no place to go (`move_lines`):
/// a line that looked alive and answered `No tab to close` (`close_tabs_but`) made a person press it to learn that.
pub(super) fn with_close_lines_set(
    mut lines: Vec<(&'static str, &'static str, TabDo, bool)>,
    others: bool,
    after: bool,
) -> Vec<(&'static str, &'static str, TabDo, bool)> {
    for line in &mut lines {
        match line.2 {
            TabDo::CloseOthers => line.3 = others,
            TabDo::CloseAfter => line.3 = after,
            _ => {}
        }
    }
    lines
}

/// The line of the menu of a tab that puts the whole tab into the tab in front (`can`: it is another tab than the one in front): after the two lines that move it, where the lines that say
/// where the tab stands end. It is Rex Beta's `Move into Current Tab`; the offer over the panes while a tab is carried does the same (`tab_merge.rs`).
pub(super) fn with_merge_line(mut lines: Vec<(&'static str, &'static str, TabDo, bool)>, can: bool) -> Vec<(&'static str, &'static str, TabDo, bool)> {
    if can {
        let at = lines.iter().position(|(_, _, what, _)| *what == TabDo::MoveForward).map_or(lines.len(), |at| at + 1);
        lines.insert(at, (tr!("Move into current tab"), "into-front", TabDo::MergeIntoFront, true));
    }
    lines
}

/// The line of the menu of a tab that takes its agent out into a window of its own (`can`: the pane in front of the tab is an agent that runs in this window): after the lines that say where the
/// tab stands, with the line that puts it into the tab in front, and before the lines that close it (`agent_window.rs`).
pub(super) fn with_window_line(mut lines: Vec<(&'static str, &'static str, TabDo, bool)>, can: bool) -> Vec<(&'static str, &'static str, TabDo, bool)> {
    if can {
        let at = lines.iter().position(|(_, _, what, _)| *what == TabDo::MergeIntoFront).or_else(|| lines.iter().position(|(_, _, what, _)| *what == TabDo::MoveForward)).map_or(lines.len(), |at| at + 1);
        lines.insert(at, (tr!("Move to window"), "move-to-window", TabDo::MoveToWindow, true));
    }
    lines
}

/// The line of the menu of a tab that shows a pane of another tab beside the pane that names it (`can`: the window has another tab; `compare_panes.rs`): with the lines that say where the tab stands, after the
/// one that takes it out into a window where it has that. It opens the page that the palette's `Compare with...` opens.
pub(super) fn with_compare_line(mut lines: Vec<(&'static str, &'static str, TabDo, bool)>, can: bool) -> Vec<(&'static str, &'static str, TabDo, bool)> {
    if can {
        let at = [TabDo::MoveToWindow, TabDo::MergeIntoFront, TabDo::MoveForward]
            .iter()
            .find_map(|after| lines.iter().position(|(_, _, what, _)| what == after))
            .map_or(lines.len(), |at| at + 1);
        lines.insert(at, (tr!("Compare with\u{2026}"), "compare-with", TabDo::CompareWith, true));
    }
    lines
}

/// The line of the menu of a tab that moves it to another project of the window (`can`: the window has one that the tab, and the tabs chosen with it, are not in already; b4266): with the lines that say where
/// the tab stands, before `Let go of project` where the tab has it and before the lines that close. It opens the page that the palette's `Move tab to project...` opens, which is the one way to
/// pick a project by words.
pub(super) fn with_move_to_project_line(mut lines: Vec<(&'static str, &'static str, TabDo, bool)>, can: bool) -> Vec<(&'static str, &'static str, TabDo, bool)> {
    if can {
        let at = lines.iter().position(|(_, _, what, _)| matches!(what, TabDo::LetGo | TabDo::Fold | TabDo::Close)).unwrap_or(lines.len());
        lines.insert(at, (tr!("Move to project\u{2026}"), "move-to-project", TabDo::MoveToProject, true));
    }
    lines
}

/// The line of the menu of a Thread that has no project and has been spoken in (`can`) that goes on with it in a project that exists (`thread_attach.rs`): the first of the lines about a project, before
/// `Move to project...`, which only groups the tab. It opens the page of the projects.
pub(super) fn with_continue_line(mut lines: Vec<(&'static str, &'static str, TabDo, bool)>, can: bool) -> Vec<(&'static str, &'static str, TabDo, bool)> {
    if can {
        let at = lines.iter().position(|(_, _, what, _)| matches!(what, TabDo::MoveToProject | TabDo::LetGo | TabDo::Fold | TabDo::Close)).unwrap_or(lines.len());
        lines.insert(at, (tr!("Continue in project\u{2026}"), "continue-in-project", TabDo::ContinueInProject, true));
    }
    lines
}

/// The line of the menu of a tab that closes the helpers of its Manager that are done (`done`: how many there are in the tab's Managers' families now): the last of the lines that close,
/// for a tab that has no Manager with one done has none. The Board keeps each helper closed that way with Bring back, so the line asks nothing, as the roster's `Close done` asks nothing.
pub(super) fn with_done_line(mut lines: Vec<(&'static str, &'static str, TabDo, bool)>, done: usize) -> Vec<(&'static str, &'static str, TabDo, bool)> {
    if done > 0 {
        let at = lines.iter().position(|(_, _, what, _)| *what == TabDo::CloseAfter).map_or(lines.len(), |at| at + 1);
        lines.insert(at, (tr!("Close done workers"), "close-done", TabDo::CloseDone, true));
    }
    lines
}

/// The Board's line at the top of the funnel's menu (his A858, the study `research95`, R6): the door to the Board that the funnel carries beside its count, there whether anything waits
/// or not (the count is only there while something does). The name scripts know it by, and its words; its picture and its keys are the Board button's own.
pub(super) const EYE_BOARD: (&str, &str) = ("eye-menu-board", tr_const!("Board"));

/// One line of the menu of the eye: the name scripts know it by, its words, the order it picks, and whether it is the one in force.
#[derive(Clone, Copy)]
pub(super) struct EyeLine {
    pub(super) key: &'static str,
    pub(super) label: &'static str,
    pub(super) group: crate::config::EyeGroup,
    pub(super) ticked: bool,
}

/// The two lines under `Group by` in the menu of the eye (`eye_group`, `build129` t4), in the order they stand, the one in force ticked.
pub(super) fn eye_menu_lines(now: crate::config::EyeGroup) -> [EyeLine; 2] {
    use crate::config::EyeGroup;
    [
        EyeLine { key: "eye-menu-session", label: tr!("Session"), group: EyeGroup::Session, ticked: now == EyeGroup::Session },
        EyeLine { key: "eye-menu-needs-you", label: tr!("Needs you first"), group: EyeGroup::NeedsYou, ticked: now == EyeGroup::NeedsYou },
    ]
}

/// One line of `Sort by` in the menu of the eye: the name scripts know it by, its words, the sort it picks, and whether it is the one in force.
#[derive(Clone, Copy)]
pub(super) struct SortLine {
    pub(super) key: &'static str,
    pub(super) label: &'static str,
    pub(super) sort: crate::config::ListSort,
    pub(super) ticked: bool,
}

/// The four lines under `Sort by` in the menu of the eye (`list_sort`), in the order they stand, the one in force ticked: the order the tabs were put in, then the three sorts.
pub(super) fn sort_menu_lines(now: crate::config::ListSort) -> [SortLine; 4] {
    use crate::config::ListSort;
    [
        SortLine { key: "eye-menu-sort-tabs", label: tr!("Manual"), sort: ListSort::Tabs, ticked: now == ListSort::Tabs },
        SortLine { key: "eye-menu-sort-updated", label: tr!("Updated"), sort: ListSort::Updated, ticked: now == ListSort::Updated },
        SortLine { key: "eye-menu-sort-created", label: tr!("Created"), sort: ListSort::Created, ticked: now == ListSort::Created },
        SortLine { key: "eye-menu-sort-title", label: tr!("Title"), sort: ListSort::Title, ticked: now == ListSort::Title },
    ]
}

/// Which of the two filters of the list of what goes on a line of `Keep in the list` is.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Keep {
    /// `activity_idle`: the tab of a program that ended unseen or runs stays in the list (`idle_tabs.rs`).
    Idle,
    /// `activity_each_process`: a tab with more than one busy pane has a line for each of them (`each_rows.rs`).
    Each,
    /// The window's own switch `Past sessions` (his A1089a): the sessions that are over are rows of the project's group, after its live ones. No key of the settings file.
    Past,
    /// The switch `Show archived`, which the funnel of the old group `Earlier` had: the sessions that were put away are listed among the past rows, dimmed. It is the card's own flag
    /// (`Card::show_archived`), and the notice that follows an archive says where it is. The line is there where some are put away, and where it is on so that it can be turned off.
    Archived,
}

/// One line of the block `Keep in the list` of the menu of the eye: the name scripts know it by, its words, the filter it flips, and whether the filter is on.
#[derive(Clone, Copy)]
pub(super) struct KeepLine {
    pub(super) key: &'static str,
    pub(super) label: &'static str,
    pub(super) keep: Keep,
    pub(super) ticked: bool,
    /// What the line does, as a faint line under its words (his A1248g: nothing said where the past sessions go or where the archived ones are): only the two lines of the sessions have one.
    pub(super) about: Option<&'static str>,
}

/// The lines of `Keep in the list` (`build131_tab_list_computers_and_eye`, t2, b755), above `Group by`: the two filters that the list of what goes on had only as
/// commands and as keys of the file, each ticked where it is on, and the switch of the past sessions (his A1089a). A press flips the key by the setter its command has; no new key and
/// no new command for the first two, and the switch is the window's own (`SidebarState::past`).
pub(super) fn keep_lines(idle: bool, each: bool, past: bool, archived: Option<bool>) -> Vec<KeepLine> {
    let mut lines = vec![
        KeepLine { key: "eye-menu-idle", label: tr!("Programs in list"), keep: Keep::Idle, ticked: idle, about: None },
        KeepLine { key: "eye-menu-each", label: tr!("Busy pane lines"), keep: Keep::Each, ticked: each, about: None },
        KeepLine { key: "eye-menu-past", label: tr!("Past sessions"), keep: Keep::Past, ticked: past, about: Some(tr!("Under their project")) },
    ];
    // `archived` is `Some(on)` where the line is wanted: with the past rows on, and some sessions put away or the switch already on.
    if let Some(on) = archived {
        lines.push(KeepLine { key: "eye-menu-archived", label: tr!("Show archived"), keep: Keep::Archived, ticked: on, about: Some(tr!("Dimmed in the list")) });
    }
    lines
}

/// A line of `Keep in the list` as the menu draws it: the tick and its words, and where the line has an `about`, a faint line under the words that says what it does (a row of two lines, as
/// the list of the closed tabs has: `closed_line`).
fn keep_row(line: KeepLine, theme: Theme) -> gpui_kit::Div {
    let look = controls::MenuLook { icon: Some(if line.ticked { assets::CHECK } else { assets::BLANK }), ..Default::default() };
    let Some(about) = line.about else {
        return controls::menu_line(line.label, look, true, theme);
    };
    div()
        .w_full()
        .min_h(px(controls::MENU_ROW))
        .py(px(3.0))
        .flex()
        .items_center()
        .gap(px(controls::SM))
        .children(look.icon.map(|icon| glyph(icon, controls::ICON, theme.text_dim)))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .child(div().truncate().text_size(px(12.5)).text_color(theme.text).child(line.label))
                .child(div().truncate().text_size(px(11.0)).text_color(theme.text_faint).child(about)),
        )
}

/// What a press on the filter's funnel (`side-eye`, at the left of the foot) does, as its tip and the line of the bar's one menu say it: where the list goes. The menu has no line for it
/// in a window (a list that is not shown has no filter to switch); the words are the funnel's and a line made for it would keep them.
pub(super) fn eye_words(on: bool) -> &'static str {
    if on { tr!("Every tab") } else { tr!("Only what the agents do") }
}

/// What the tip of the eye says under its name: the menu that a right press opens. Its name already says what a press does.
pub(super) fn eye_tip_hint() -> &'static str {
    tr!("Right-click: what the list keeps")
}

/// The key that the tip of the eye names beside its words: the one that turns the filter over, as the window binds it now.
pub(super) fn eye_tip_key() -> Option<String> {
    crate::keymap::live::tip_keys("toggle-activity", "\u{2325}\u{2318}I")
}

/// What the list of the closed tabs says when there is none to bring back.
const NONE_CLOSED: &str = tr_const!("No tab was closed lately");

/// A line of the list of the closed tabs: what the tab was called, and under it where it goes back to and how (`tabs::closed_line`). The list of places of Back and Forward draws its rows the same way (`nav_buttons.rs`).
pub(super) fn closed_line(title: &str, detail: &str, theme: Theme) -> gpui_kit::Div {
    div()
        .w_full()
        .min_h(px(controls::MENU_ROW))
        .py(px(3.0))
        .flex()
        .flex_col()
        .justify_center()
        .child(div().truncate().text_size(px(12.5)).text_color(theme.text).child(SharedString::from(title.to_string())))
        .child(div().truncate().text_size(px(11.0)).text_color(theme.text_faint).child(SharedString::from(detail.to_string())))
}

/// A length of the list as the layout lays it: held to the half point of the interface's scale and then to the device pixel of the screen (`scale::laid`). The plate under the row in front is placed by
/// the sum of what is above its row, so each length is counted as the screen holds it, and the sum is the row's top at every scale of the interface and on every screen, down a long list.
fn laid(points: f32) -> f32 {
    crate::scale::laid(points)
}

/// How much the heading of a computer takes in the list: its own height and the gap over it, each as the screen holds it.
fn machine_step(first: bool) -> f32 {
    laid(MACHINE) + laid(if first { 2.0 } else { 14.0 })
}

/// Keep space for optional activity, model and facts lines.
pub(super) fn row_height(two: bool, with_facts: bool) -> f32 {
    match (two, with_facts) {
        (true, _) => crate::scale::row_height(crate::scale::Row::Agent),
        (false, true) => crate::scale::row_height(crate::scale::Row::Two),
        (false, false) => if crate::scale::density() == crate::config::Density::Compact { controls::CONTROL } else { controls::ROW },
    }
}

/// Whether a row of the list may have its card now. Never while a name is typed in the row, nor while a menu of the tabs is open (the menu and the card are never up together), nor while
/// anything is carried (`carrying`: a drag is on): the card opens where the pointer rests and the carry begins on that same row, so the card would stay over the list under the ghost of the
/// tab. A row that has no card for a frame lets the one that is up go (GPUI's tooltip when its builder is gone, `beside_card.rs` when its row is not drawn with one), and the card may come
/// back once the carry ends, when the pointer rests on a row again.
pub(super) fn card_may_show(renaming: bool, menu_open: bool, carrying: bool) -> bool {
    !renaming && !menu_open && !carrying
}

/// The size of the quiet notes of the list that are no row (the line that says how many computers were left out, the line of a computer with nothing to list): 11 points. The state under
/// the name of a row is two points under the name, whatever size that is (`list_text`).
const STATE_SIZE: f32 = 11.0;

/// The ink of the name of a row. The tab in front, and the ones chosen with it (`lit`), are read in `text`; of the others an agent's name is `text_dim` and
/// a plain Terminal's `text_faint`, so that the list tells the two kinds by their ink and the status stays what the tile's dot says.
pub(super) fn title_ink(row: &Row, lit: bool, theme: Theme) -> gpui_kit::Hsla {
    if lit {
        theme.text
    } else if row.sleep.is_some_and(mark::Sleep::quiets_the_name) {
        // A tab that sleeps is the quietest name of the list, an agent's included, so that what is up is what the eye lands on first (`mark::Sleep`).
        theme.text_faint
    } else if row.agents > 0 {
        theme.text_dim
    } else {
        theme.text_faint
    }
}

/// How much of its height the picture of a tab that was closed a moment ago still has: the room it takes in the list while the rows under it glide up
/// into it (`side_leaving` draws it with the same look, `glide::going`), none once it is gone.
fn ghost_height(ghost: &tab_ops::Leaving) -> f32 {
    ghost.height * super::glide::going(ghost.age()).map_or(0.0, |going| going.room)
}

/// The edge of the plate under the tab in front: the hairline of a divider laid inside it, and a shade of two points under it that is a fortieth of black.
fn plate_edge(theme: &Theme) -> Vec<gpui_kit::BoxShadow> {
    use gpui_kit::{BoxShadow, black, point};
    vec![
        BoxShadow { color: design::line(theme, Tone::Ground), offset: point(px(0.0), px(0.0)), blur_radius: px(0.0), spread_radius: px(1.0), inset: true },
        BoxShadow { color: black().opacity(0.06), offset: point(px(0.0), px(2.0)), blur_radius: px(3.0), spread_radius: px(0.0), inset: false },
    ]
}

impl Workspace {
    /// How big the text of the rows is now: the title of a tab or of a session, and the line under it (`sidebar_text_size`, `crate::sidebar_text`). The rows keep their height whatever it is.
    pub(super) fn list_text(&self) -> (f32, f32) {
        let title = crate::sidebar_text::title(self.config.sidebar_text_size, crate::sidebar_text::system());
        (title, crate::sidebar_text::line(title))
    }

    /// How high the row of this tab is in the list now, in the form it has: the height that the model counts, which the row is drawn at when it is at rest (a row on its way
    /// from one form to another is as tall as `side_row_shape` and the list's memory of the frames before have it).
    pub(super) fn side_row_height(&self, row: &Row, cx: &gpui_kit::App) -> f32 {
        self.side_row_shape(row, cx).row
    }

    /// The form the row of this tab is in now (`model::morph`): how high its box is, what stands under its name, and how high the lines of its busy panes are.
    pub(super) fn side_row_shape(&self, row: &Row, cx: &gpui_kit::App) -> Shape {
        // A tab that lists its busy panes is its name on one line, and the lines are under it (`side_each_height`).
        let each = self.side_each_height(row);
        if each > 0.0 {
            return Shape { row: row_height(false, false), detail: Detail::None, each };
        }
        let room = super::tab_facts::room_for(self.list_chosen().map_or(model::WIDTH, model::clamp_width));
        let with_facts = !crate::facts::line(&row.facts, self.config.list_facts(), room).is_empty();
        // A Thread's row that says its model under the title is as tall as the eye's row, and only with `list_rows = "with_model"` (`side_model_line`
        // answers none at once for the default choice, so that no pane is read for it).
        let with_model = self.side_model_line(row, cx).is_some();
        let detail = if self.sidebar.activity {
            Detail::State
        } else if with_facts {
            Detail::Facts
        } else if with_model {
            Detail::Model
        } else {
            Detail::None
        };
        Shape { row: row_height(self.sidebar.activity || with_model, with_facts), detail, each }
    }

    /// The plate under the row in front (`model::plate`): the one flat step of the ground that the tab in front stands on, as a piece of its own that lies under the rows
    /// and glides to the row picked. It is the first of the list, so every row is drawn over it; it is as wide as a row (`SIDE` in from each edge of the list) and
    /// `spot.top` points from the top of what the list holds, which a scroll carries as it carries the rows. It takes no press: the row over it does. It is as clear as
    /// `clear` says, the share that the row over it keeps at an edge of the list (`sidebar_fade.rs`), so that a plate does not stand bright under a row that has faded.
    fn side_plate(&self, spot: Spot, clear: f32) -> gpui_kit::AnyElement {
        let theme = self.theme;
        probe::named(
            div()
                .absolute()
                // Where the rows above it end, counted as the screen holds each of them (`laid`): the sum is already real, and held to the half point again it would be a hair off its row.
                // `PLATE_TIE` is for a sum that lies on the half of a device pixel: the layout takes the edges of the rows up there, and a sum of lengths can come out a hair under it.
                .top(crate::scale::raw(spot.top * crate::scale::factor() + PLATE_TIE))
                .left(px(SIDE))
                .right(px(SIDE))
                .h(px(spot.height))
                .rounded_by(design::row_corner(spot.height))
                .bg(design::picked_tab(&theme))
                // The tab in front is a plate with a line round it and a little shade under it, as the column that was chosen has it.
                .shadow(plate_edge(&theme))
                .when(clear < 1.0, |plate| plate.opacity(clear)),
            || "side-plate".to_string(),
        )
        .into_any_element()
    }

    /// The picture of a tab that was closed a moment ago, as its row was: it stays where the row stood and fades (`glide::ROW_OUT`) while the room it took goes to nothing in height, and the rows
    /// under it glide up into that room (`glide::ROW_GLIDE`). The list lays it before them, so they are drawn over it until it is let go of. It takes no click.
    pub(super) fn side_leaving(&self, ghost: &tab_ops::Leaving) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let (title_size, line_size) = self.list_text();
        let (height, serial, row) = (ghost.height, ghost.serial, &ghost.row);
        // The row is its full height inside a box that shortens, so that the rows under it come up as it is cut away.
        let inside = div()
            .mx(px(SIDE))
            .px(px(design::SM))
            .h(px(height))
            .flex_none()
            .flex()
            .items_center()
            .gap(px(super::card::calm::ROW_GAP))
            .rounded_by(design::row_corner(height))
            // No fill of its own: the fill of the tab in front is the plate's (`side_plate`), which goes to the tab that takes its place.
            .child(self.side_face_small(row))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .justify_center()
                    .child(
                        div()
                            .truncate()
                            .text_size(px(title_size))
                            .font_weight(if row.front { crate::theme::medium() } else { gpui_kit::FontWeight::NORMAL })
                            .text_color(title_ink(row, row.front, theme))
                            .child(SharedString::from(row.title.clone())),
                    )
                    .when(self.sidebar.activity && model::each_of(row).is_empty(), |this| {
                        this.child(
                            div()
                                .truncate()
                                .text_size(px(line_size))
                                .line_height(px(15.0))
                                .text_color(theme.text_dim)
                                .child(SharedString::from(row.second.clone())),
                        )
                    }),
            );
        let inside = probe::named(inside, move || format!("side-leaving-{serial}"));
        let outside = div().h(px(height)).flex_none().overflow_hidden().child(inside);
        widgets::eased(true, outside, ("side-leaves", serial), super::glide::LEAVING, move |outside: gpui_kit::Div, done| {
            // The room and the picture each go by their own move, read off the time that has gone: the picture is let go of when the later of the two is over, not before its fade ends.
            let (room, clear) = super::glide::going(super::glide::LEAVING.mul_f32(done)).map_or((0.0, 0.0), |going| (going.room, going.clear));
            outside.h(px(height * room)).opacity(clear)
        })
    }

    /// Whether the list of the sidebar has the tab in front: it has, unless the eye is on and nothing is going on in that
    /// tab. Only then are the rows looked at, which is what the sidebar does each frame anyway.
    pub(super) fn front_is_listed(&self, cx: &gpui_kit::App) -> bool {
        !self.sidebar.activity
            || self.sidebar_rows(cx).iter().find(|row| row.front).is_none_or(|row| model::is_listed(row, true))
    }

    /// Whether the tabs are asked to be in the sidebar.
    pub(super) fn vertical(&self) -> bool {
        self.config.tabs == crate::config::TabsLayout::Vertical
    }

    /// How wide the sidebar is in a window this wide: nothing where there is none, which is when the tabs are along the top.
    /// A panel never takes the column's room, in a narrow window either: the panel at the right is made narrower or put away
    /// instead (`docks`), and says so when it is asked for (`say_if_no_room`).
    pub(super) fn side_width(&self, window_width: f32) -> f32 {
        // A list that a swipe put away has no width: the strip has the tabs, as it has in a window too narrow for the list, and the width that was
        // dragged is still in `sidebar.width` (or `width_right`) for when it comes back.
        if self.sidebar.away || self.zen_on() {
            return 0.0;
        }
        // A list that hides itself is not in the layout either: the panes have its room and its drawer lies over them (`sidebar_hide.rs`).
        if self.list_hides(window_width) {
            return 0.0;
        }
        model::width(window_width, self.vertical(), self.list_chosen())
    }

    /// The places of the tabs as the sidebar lists them, top to bottom, while it is what the window shows of its tabs; none
    /// when they are along the top. The keys that go to the next tab, or to the
    /// third, count along this and not along the tabs, which the list has regrouped by project.
    pub(super) fn listed_tabs(&self, window: &Window, cx: &gpui_kit::App) -> Option<Vec<usize>> {
        let width = f32::from(crate::scale::viewport(window).width);
        // A list that hides is still what orders the tabs for the keys: it is only not on the screen.
        if self.side_width(width) == 0.0 && !self.list_hides(width) {
            return None;
        }
        // The list that a plugin gives is what orders the tabs for the keys while it stands (`plugin_list.rs`): they walk what it shows, in its order.
        if let Some(order) = self.plugin_list_order(cx) {
            return Some(order);
        }
        let rows = self.sidebar_rows(cx);
        // The list is narrowed by the strip's scope (it has the chip that says so), in the layout and as the drawer of a list that hides: the keys walk what the list shows.
        Some(model::top_to_bottom(&rows, &self.sidebar_sections(&rows, self.list_has_chip(width), cx)))
    }

    /// `listed_tabs` for what has no window to ask (the lines of the palette, which are offered or not): the tabs as the list at the side stands in the order of the
    /// projects, narrowed as the last frame laid it; none when the tabs are along the top.
    pub(super) fn listed_tabs_now(&self, cx: &gpui_kit::App) -> Option<Vec<usize>> {
        if !self.vertical() {
            return None;
        }
        if let Some(order) = self.plugin_list_order(cx) {
            return Some(order);
        }
        let rows = self.sidebar_rows(cx);
        Some(model::top_to_bottom(&rows, &self.sidebar_sections(&rows, self.list_narrowed_now(), cx)))
    }

    /// Whether `Close other tabs` and `Close tabs to the right` of the palette would close any tab of the window, with the tab in front kept: the question that the lines
    /// of a tab's menu ask (`closes_some`), in the order that `close_tabs_but` closes by, so that a line is offered only where it does something.
    pub(super) fn closes_some_now(&self, cx: &gpui_kit::App) -> (bool, bool) {
        let order = self.listed_tabs_now(cx).unwrap_or_else(|| (0..self.tabs.len()).collect());
        let pinned: Vec<bool> = self.tabs.iter().map(|tab| tab.pinned).collect();
        closes_some(&order, &pinned, self.active)
    }

    /// Whether the column of the list has the head's second row in a window this wide, with the strip's chip of the projects, and is narrowed by what the chip says (`side_column`): the
    /// column in the layout, and its drawer where the list hides or a hand put it away (his A1018: the drawer is the same column, so it has the chip and shows what the chip says). The
    /// strip has none: its chip is the strip's own.
    pub(super) fn list_has_chip(&self, window_width: f32) -> bool {
        self.side_width(window_width) > 0.0 || self.list_has_drawer(window_width)
    }

    /// The same for what has no window to ask (a script's description, the ghost of a tab that closes): what the last frame laid (`follow_sidebar`), the list in the layout or its drawer.
    pub(super) fn list_narrowed_now(&self) -> bool {
        self.sidebar.laid.is_some_and(|width| width > 0.0) || self.drawer_is_drawn()
    }

    /// How tall the row is that the chip of the projects has under the title row in a window this wide: `CHIP_ROW` where the last column drew it apart (`chip_apart`), else nothing. The list of
    /// the tabs begins this much under the bar's row.
    pub(super) fn list_chip_row(&self, window_width: f32) -> f32 {
        if self.list_has_chip(window_width) && self.sidebar.chip_apart.get() && !self.list_head_concealed(window_width) { CHIP_ROW } else { 0.0 }
    }

    /// What the heading of this Mac says when a computer stands beside it: the name that the settings give it (`this_mac_name`), or `This Mac`
    /// (`model::this_mac_label`). A computer that was added is called what it was named, and a list of one computer has no heading to name.
    pub(super) fn this_mac_label(&self) -> String {
        model::this_mac_label(&self.config.this_mac_name)
    }

    /// The sections of the list as it is drawn, for the rows `rows`: the tabs by project as `model::sections` makes them, and, while the eye is on
    /// and `eye_group` says `needs_you`, what needs the person first (`model::by_need`, `build129` t4). What is drawn, what the keys step along and
    /// what a script reads of the list are this one; moving a tab or a project works on the order of the tabs and asks `model::sections`. `narrowed` says that the list stands in
    /// the layout, or as its drawer, with its chip of the projects (`list_narrowed_now`), so that the strip's scope narrows it: a list with no chip has no way to say why a tab is not
    /// there, and shows every tab.
    pub(super) fn sidebar_sections(&self, rows: &[Row], narrowed: bool, cx: &gpui_kit::App) -> Vec<model::Section> {
        self.sidebar_sections_counted(rows, narrowed, cx).0
    }

    /// The sections with the projects of this computer in the order that the settings ask for (`project_order`): `hand` is the order the list has always had, and the other two stand the headings by a rank
    /// (`project_ranks`). A heading holds its place under the pointer as a row does (`hold_still`): its rank is what it was when the pointer came onto the list, for as long as it is on it. A window of another computer's has no rank to give.
    pub(super) fn order_projects(&self, rows: &[Row], sections: Vec<model::Section>) -> Vec<model::Section> {
        if self.config.project_order == crate::config::ProjectOrder::Hand || self.machine.is_some() {
            return sections;
        }
        let roots = Self::roots_of_rows(rows);
        let refs: Vec<&Path> = roots.iter().map(PathBuf::as_path).collect();
        let live: HashMap<&Path, u8> = refs.iter().copied().zip(self.project_ranks(&refs)).collect();
        model::project_order(sections, |root| self.sidebar.hold.rank(&Self::heading_key(root), live.get(root).copied().unwrap_or(u8::MAX)))
    }

    /// The folders of the projects that the rows of this computer are in, once each in the order they come: what `project_order` ranks. The pinned rows are in the pinned group and are no project's.
    pub(super) fn roots_of_rows(rows: &[Row]) -> Vec<PathBuf> {
        let mut roots: Vec<PathBuf> = Vec::new();
        for root in rows.iter().filter(|row| row.machine.is_none() && !row.pinned).filter_map(|row| row.project.as_ref()) {
            if !roots.contains(root) {
                roots.push(root.clone());
            }
        }
        roots
    }

    /// The same, and how many rows the fold of this computer's heading put away (`computers.rs`): none unless more than one computer is open and
    /// this one's heading is folded.
    pub(super) fn sidebar_sections_counted(&self, rows: &[Row], narrowed: bool, cx: &gpui_kit::App) -> (Vec<model::Section>, usize) {
        self.sections_counted_with(rows, narrowed, cx, None)
    }

    /// The same, with the folds of some projects said by `force` instead of by the press that made them (`Some(true)` is a project drawn folded, `Some(false)` one drawn whole, `None`
    /// the press's own): what the move of a fold is drawn from (`list_motion.rs`).
    pub(super) fn sections_counted_with(
        &self,
        rows: &[Row],
        narrowed: bool,
        cx: &gpui_kit::App,
        force: Option<FoldSaid<'_>>,
    ) -> (Vec<model::Section>, usize) {
        self.sections_in_mode(self.sidebar.activity, rows, narrowed, cx, force)
    }

    /// The same for a list that is in the eye's mode (`activity`: only what the agents do, each with its lines) or is not, whatever mode the window's own list is in: the card of the eye of the
    /// tabs along the top draws the rows of the eye's mode while the list itself is not drawn at all (`sidebar_activity.rs`, b3344).
    pub(super) fn sidebar_sections_with(&self, activity: bool, rows: &[Row], narrowed: bool, cx: &gpui_kit::App) -> (Vec<model::Section>, usize) {
        self.sections_in_mode(activity, rows, narrowed, cx, None)
    }

    fn sections_in_mode(&self, activity: bool, rows: &[Row], narrowed: bool, cx: &gpui_kit::App, force: Option<FoldSaid<'_>>) -> (Vec<model::Section>, usize) {
        // With the strip's scope on, the list that has its chip shows the tabs of that project only (`model::sections_in`): `narrowed` says this list has it.
        let scope = self.strip_scope.as_deref().filter(|_| narrowed);
        let mut sections = model::sections_named(scope, rows, activity, &[], &|root| self.config.project_label(root));
        // Two projects that are called alike say where each is, so that no two headings are the same words.
        model::told_apart(&mut sections, self.home_here().as_deref());
        // One group needs no name when the chip says which project it is. A chip with no room for its words does not (its tip does), so the one group that is left keeps its heading.
        if scope.is_some() && !self.sidebar.chip_says_scope.get() {
            for section in sections.iter_mut().filter(|section| section.machine.is_none()) {
                if let [group] = section.groups.as_mut_slice() {
                    group.headed = true;
                }
            }
        }
        // The projects in the order that the settings ask for (`project_order`), before the order of the eye: what stands alike there keeps this order.
        let sections = self.order_projects(rows, sections);
        let sort = self.list_sort_now();
        let sections = if sort != crate::config::ListSort::Tabs {
            // The places are what the rows had when the pointer came onto the list while it is on it (`hold_still`), and what they have now otherwise.
            let places = model::places_by(rows, sort);
            let front = self.machines.read(cx).active;
            model::sorted(sections, sort, |at| u32::from(self.sidebar.hold.rank(&(front, rows[at].tab), model::place_rank(places[at]))))
        } else if activity && self.config.eye_group == crate::config::EyeGroup::NeedsYou {
            // The ranks are what the rows said when the pointer came onto the list while it is on it (`hold_still`), and what they say now otherwise.
            let front = self.machines.read(cx).active;
            model::by_need_ranked(rows, sections, |row| self.sidebar.hold.rank(&(front, row.tab), model::urgency(row)))
        } else {
            sections
        };
        // The sections of the person stand after the pinned group in the order that they gave; the list of what goes on has only the ones that have a tab in it (`list_sections.rs`).
        let sections = model::in_section_order(sections, self.list.names(), !activity);
        // The words typed in the filter of the foot (`foot_filter.rs`) keep only the rows that have every one of them, before any fold counts what it puts away.
        // The filter is the list at the side's: a window with the tabs along the top has no such field to type in, and the card of the eye is not narrowed by what a field that is not drawn still holds.
        let typed = if self.vertical() { self.foot_text(cx) } else { String::new() };
        let filtering = !typed.is_empty();
        let sections = if filtering { foot_narrow::narrowed_by(rows, sections, &typed, &self.foot_computer(cx)) } else { sections };
        // A project whose heading was pressed (`Workspace.folded`, the strip's own memory of it) keeps in the list only the tab in front and what waits. While words are typed
        // no fold puts a row away: a tab that the words ask for is never behind a heading.
        let sections = if filtering || (force.is_none() && self.folded.is_empty()) {
            sections
        } else {
            model::folded(rows, sections, |root| force.and_then(|force| force(root)).unwrap_or_else(|| self.folded.contains(root)))
        };
        // The heading of this computer, pressed: what is quiet goes from under it too, the project headings with it.
        let (sections, away) = if self.computer_folded(cx) && !filtering { model::put_away(rows, sections) } else { (sections, 0) };
        // The helpers of a Manager stand under its row, once every fold has said what is listed (a Manager's count is of all its helpers in the group, drawn or not).
        // The fold of a line of helpers is the Sessions panel's own (`family_open`).
        (crate::sidebar_nest::nested(rows, sections, |key| self.files.card.family_open.get(key).copied()), away)
    }

    /// A press on the chevron of a Manager's row: the helpers under it open when `folded_now` (there is nothing listed to put away) and fold when they were open. It is the Sessions panel's own memory of the
    /// same helpers (`family_open`, by the pane that began the first of them), so the panel shows what the list does, and what the person chose stays whatever the helpers do after.
    pub(super) fn toggle_family(&mut self, key: crate::sidebar_nest::Key, folded_now: bool, cx: &mut Context<Self>) {
        self.files.card.family_open.insert(key, folded_now);
        self.touch(cx);
        cx.notify();
    }

    /// A press on a project's heading: its tabs are put away but the one in front and the ones that wait (`model::folded`), or, pressed again, are all
    /// listed. It is the strip's own fold (`Workspace.folded`, kept in the layout), but it moves no tab: the one in front stays where it is, listed.
    pub(super) fn toggle_list_fold(&mut self, root: &Path, cx: &mut Context<Self>) {
        let was_folded = self.folded.contains(root);
        if !self.folded.remove(root) {
            self.folded.insert(root.to_path_buf());
        }
        // The press is made at once; the rows that it puts away or brings back go and come over `list_motion::FOLD`.
        self.begin_fold_move(root, was_folded);
        self.touch(cx);
        cx.notify();
    }

    /// What the config says of the tabs was changed.
    pub(super) fn tabs_layout_changed(&mut self, _now: crate::config::TabsLayout) {
        self.sidebar.menu = None;
        // A list that a swipe put away belongs to the layout that is gone: the new one starts with its tabs where it puts them.
        self.sidebar.away = false;
        self.sidebar.swipe.forget();
        // The drawer belongs to the layout that is gone as well.
        self.sidebar.hiding.forget();
        // The strip comes back where it was left: what room it has is looked at again.
        self.strip_seen = (0.0, 0, false);
        self.strip_settling = true;
    }

    /// Looked at in each frame before the panes are laid out, with the width the sidebar has in it: whether it came or went since the frame before. If it did, the left edge of the panes
    /// goes for a moment from where it was to where it ends, on the list's one curve, with the right edge where it is (`folding_area`: the cards are as wide in each frame as the room they
    /// have, and the program in each is told the size they end at, once, `hold_program_sizes`). Only a sidebar that comes or goes moves things: the width of one that is dragged, or of a window
    /// that is made another size, goes with the pointer. `panes_left` is where the panes begin when the move is over: the edge goes from where it was drawn to there, which is what keeps the
    /// first card where it was in the first frame of a move (`Sway::edge_from`). A move in a frame in which the window changed size, or with the switch that makes the window follow the list on,
    /// does not give the panes the move of their width (`Sway::glides`): they are laid at the room where it ends and the layer is drawn shifted, as it always was.
    pub(super) fn follow_sidebar(&mut self, width: f32, panes_left: f32, cx: &mut Context<Self>) {
        // The plate of the list is told that the window is drawn once more (`PlateMemory::passes`), and so are the glides of its rows (`MorphMemory::pass`).
        self.sidebar.plate.pass();
        self.sidebar.morph.pass();
        // The tabs that came since the pass before are one change, and their rows fade in together (`glide::Arrivals`).
        let tabs: Vec<u64> = self.tabs.iter().map(|tab| tab.id).collect();
        self.sidebar.arrivals.pass(&tabs, widgets::now(), widgets::moves());
        // A tab that has no panes to list any more has no well open for the next time it has.
        self.forget_gone_wells();
        // The folds that have come to their end are let go: the frame after them is the list that the presses made.
        self.forget_fold_moves();
        self.strip_moves.pass();
        let edge_before = std::mem::replace(&mut self.sidebar.laid_edge, panes_left);
        let window_before = std::mem::replace(&mut self.sidebar.laid_window, self.sidebar.window_now);
        // The move that held the programs' sizes is over and the grids have taken its last width (or the list is at the other side, or motion was turned off): each program is told the size its pane has now, in this frame.
        if self.sidebar.sizes_held && self.size_hold_is_over() {
            self.hold_program_sizes(false, cx);
        }
        let Some(before) = self.sidebar.laid.replace(width) else {
            return;
        };
        if (before > 0.0) == (width > 0.0) || !crate::design::springs::chrome_moves() {
            return;
        }
        let now = widgets::now();
        // A slide of the list that is still on its way has the panes somewhere between its two places: the one that begins here goes on from there, so that no frame draws a card where the
        // frame before did not.
        let on_its_way = self.sidebar.sway.map_or(0.0, |sway| {
            sway_offset(sway.edge_from, sway.edge_to, (now.saturating_duration_since(sway.since).as_secs_f32() / widgets::MOTION.as_secs_f32()).min(1.0))
        });
        // The same for the list's own column: how much of it the frame before drew (a move that is cut short has taken it as far as its own curve says now). A move that is over, or one of the
        // other kind (the glide was off when the list last came or went), says nothing: the column was where the list was, all of it in the layout and none of it away.
        let column_from = self.sidebar.sway.filter(|sway| (sway.to > 0.0) == (before > 0.0)).map_or(if before > 0.0 { 1.0 } else { 0.0 }, |sway| sway.column_at(now));
        self.sidebar.swayed += 1;
        let glides = !self.config.window_follows_list && (self.sidebar.window_now - window_before).abs() < 0.5;
        self.sidebar.sway = Some(Sway { from: before, to: width, edge_from: edge_before + on_its_way, edge_to: panes_left, glides, column_from, serial: self.sidebar.swayed, since: now });
        if self.panes_glide() {
            self.hold_program_sizes(true, cx);
        }
        self.sidebar.end = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(widgets::MOTION + Duration::from_millis(40)).await;
            let _ = this.update(cx, |_, cx| cx.notify());
            // The frame that lets go of the programs' sizes comes after the grids have taken the last width (`SIZES_SETTLE`).
            cx.background_executor().timer(SIZES_SETTLE).await;
            let _ = this.update(cx, |_, cx| cx.notify());
        }));
    }

    /// Whether the hold of the programs' sizes is over: the move of the panes' left edge is, and the grids have had `SIZES_SETTLE` to take its last width; or there is no such move (motion was turned
    /// off, the list is at the right, where the panes' left edge stays, or the panes were laid at the room where the move ends, `Sway::glides`).
    fn size_hold_is_over(&self) -> bool {
        let Some(sway) = self.sidebar.sway.filter(|sway| sway.glides && widgets::moves() && !self.list_at_right()) else {
            return true;
        };
        widgets::now().saturating_duration_since(sway.since) >= widgets::MOTION + SIZES_SETTLE
    }

    /// The room the panes are laid in for this frame: `area`, which is what `tabs_side::room` leaves them when the move of a list that came or went is over, with its left edge where the move has it
    /// now (`sway_offset` from the end) and the right edge where it is. A card is as wide in each frame as the room it has then, so what stands at the right end of the first head, the panel at
    /// the right and the text of a pane are where the list's one curve puts them in every frame, and nothing is laid at the width of the end and drawn shifted (his A1118). It is `area` itself where no move
    /// is on, and where the move is one that the panes do not glide for (`Sway::glides`: the layer is drawn shifted then, `slide_layer`).
    pub(super) fn folding_area(&self, area: Rect) -> Rect {
        let Some(sway) = self.sidebar.sway.filter(|_| self.panes_glide()) else {
            return area;
        };
        let done = (widgets::now().saturating_duration_since(sway.since).as_secs_f32() / widgets::MOTION.as_secs_f32()).min(1.0);
        let left = area.x + sway_offset(sway.edge_from, sway.edge_to, done);
        Rect::new(left, area.y, (area.x + area.w - left).max(1.0), area.h)
    }

    /// Holds back from the programs in the panes the sizes that the panes pass while a list comes or goes (`held`: `Terminal::hold_size`, whatever `terminal.smooth_resize` says), or lets
    /// them go: the size the pane has is told in the next frame then, once, when the move is over. The text that a pane shows follows its width in every frame either way, so a program is never
    /// asked to draw itself again at a width that is on its way to another.
    fn hold_program_sizes(&mut self, held: bool, cx: &mut Context<Self>) {
        self.sidebar.sizes_held = held;
        for pane in self.panes.values() {
            pane.terminal.update(cx, |terminal, _| terminal.hold_size(held));
            if !held {
                pane.view.update(cx, |_, cx| cx.notify());
            }
        }
    }

    /// How wide the sidebar was, while it is going: it is drawn for the moment it takes, over where it was.
    pub(super) fn sidebar_leaving(&self) -> Option<f32> {
        let sway = self.sidebar.sway.filter(|_| widgets::moves())?;
        (sway.to == 0.0 && widgets::now().saturating_duration_since(sway.since) < widgets::MOTION).then_some(sway.from)
    }

    /// Whether the panes are on the slide that a list that came or went gives them: until its time is over each card is drawn somewhere between two places, by the move of their width
    /// (`panes_glide`) or by the shift of the layer (`slide_layer`). A list at the right moves none of the panes' edges, so it gives them no slide.
    pub(super) fn panes_are_sliding(&self) -> bool {
        self.sidebar.sway.filter(|_| widgets::moves()).is_some_and(|sway| !self.list_at_right() && widgets::now().saturating_duration_since(sway.since) < widgets::MOTION)
    }

    /// Whether the panes are on the slide by the move of their width: each card laid at the room it has in each frame (`folding_area`) and the programs held back from the sizes on the way. It is
    /// the slide of a list that is the only thing that changes the room (`Sway::glides`); the others keep the layer that is shifted.
    pub(super) fn panes_glide(&self) -> bool {
        self.panes_are_sliding() && self.sidebar.sway.is_some_and(|sway| sway.glides)
    }

    /// The bar, the files and the panes as one layer once a list has come or gone (see `follow_sidebar`); otherwise they are the window's own children, with nothing round them. Where the panes glide
    /// (`folding_area`) the layer itself is not moved, and only asks for the frames of the move (`widgets::eased`); where they do not (the window changed size in that frame, or follows the list), the
    /// panes are laid at the room where the move ends and the layer is drawn from where it was to there.
    pub(super) fn slide_layer(&self, root: gpui_kit::Div, layer: Vec<gpui_kit::AnyElement>, viewport: (f32, f32)) -> gpui_kit::Div {
        self.slide_layer_as(root, layer, viewport, "sidebar-slides")
    }

    /// `slide_layer` for a second layer that must go along with the panes' (the floats, drawn in the window's own layer where the pages are the system's views): `name` keeps its
    /// slide apart from the first's, as two elements of one name in one frame would share what each keeps of itself.
    pub(super) fn slide_layer_as(&self, root: gpui_kit::Div, layer: Vec<gpui_kit::AnyElement>, viewport: (f32, f32), name: &'static str) -> gpui_kit::Div {
        let Some(sway) = self.sidebar.sway.filter(|_| widgets::moves()) else {
            return root.children(layer);
        };
        let whole = div().absolute().top_0().left_0().w(px(viewport.0)).h(px(viewport.1)).children(layer);
        // The panes slide into the room a list at the LEFT leaves or takes: their left edge is what it moves. A list at the right moves nothing of theirs
        // (their left edge stays), so there is no slide: the list comes and goes with its own fade (`render_sidebar`).
        let shifts = !sway.glides && !self.list_at_right();
        root.child(widgets::eased(true, whole, (name, sway.serial), widgets::MOTION, move |whole, done| {
            if shifts { whole.left(px(sway_offset(sway.edge_from, sway.edge_to, done))) } else { whole }
        }))
    }

    /// The filter's funnel was clicked: only what the agents do, or every tab.
    pub(super) fn toggle_activity(&mut self, cx: &mut Context<Self>) {
        self.sidebar.activity = !self.sidebar.activity;
        // The rows of the other view come in over `list_motion::SWAP` (one move for each press, told apart by the number).
        if widgets::moves() {
            self.sidebar.swaps += 1;
        }
        self.touch(cx);
        cx.notify();
    }

    /// The line `Past sessions` of the funnel's menu was picked: the sessions that are over are listed after the live rows of their project, or are left out of the list (his A1089a). The
    /// card of the strip is not the list's and has them whatever the switch says.
    pub(super) fn toggle_past_sessions(&mut self, cx: &mut Context<Self>) {
        self.sidebar.past = !self.sidebar.past;
        self.touch(cx);
        cx.notify();
    }

    /// Whether an edge is being dragged now: the sidebar's, the panel's at the right, or the divider between panes. The window's root hears the
    /// pointer for all of them, so nothing that occludes may stand in its way while one is.
    pub(super) fn edge_is_dragged(&self) -> bool {
        self.sidebar.resizing
            || self.files.resizing
            || self.drag.is_some()
    }

    /// The edge of the sidebar is being taken along: it is as wide as the pointer is from the edge of the window that the list stands at (the left, or the
    /// right with `tabs_side`; `window_width` is the window's, in design points).
    pub(super) fn drag_sidebar(&mut self, event: &MouseMoveEvent, window_width: f32, cx: &mut Context<Self>) {
        if !self.sidebar.resizing {
            return;
        }
        if event.pressed_button != Some(MouseButton::Left) {
            self.sidebar.resizing = false;
            self.touch(cx);
            cx.notify();
            return;
        }
        let side = self.tabs_side();
        let from_edge = model::from_edge(side, window_width, crate::scale::design(f32::from(event.position.x)));
        self.sidebar.choose(side, model::clamp_width(from_edge));
        cx.notify();
    }

    /// The button went up: the edge is let go.
    pub(super) fn let_go_of_sidebar_edge(&mut self, cx: &mut Context<Self>) {
        if std::mem::take(&mut self.sidebar.resizing) {
            self.touch(cx);
            cx.notify();
        }
    }

    /// While the window is in front and the tabs are in the sidebar, the ages in it are painted again once a minute. A
    /// window that is away has no timer at all (it paints when it is brought back, and that sets the timer going again),
    /// and a strip has no ages.
    pub(super) fn keep_ages(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.vertical() || !window.is_window_active() {
            self.sidebar.ages = None;
            return;
        }
        if self.sidebar.ages.is_some() {
            return;
        }
        self.sidebar.ages = Some(cx.spawn_in(window, async move |this, cx| {
            loop {
                cx.background_executor().timer(AGES_EVERY).await;
                let Ok(go_on) = this.update_in(cx, |this, window, cx| {
                    if !this.vertical() || !window.is_window_active() {
                        this.sidebar.ages = None;
                        return false;
                    }
                    cx.notify();
                    true
                }) else {
                    return;
                };
                if !go_on {
                    return;
                }
            }
        }));
    }

    /// The percent that a program of the tab says it has got (`OSC 9;4`): the pane that speaks for the tab first, then the others. None where
    /// no program of it says a number.
    fn tab_percent(&self, leaves: &[PaneId], lead: Option<PaneId>, cx: &gpui_kit::App) -> Option<u8> {
        self.tab_progress(leaves, lead, cx).and_then(|shown| shown.number())
    }

    /// The tabs as the rows of the sidebar: what each says, as the strip knows it.
    pub(super) fn sidebar_rows(&self, cx: &gpui_kit::App) -> Vec<Row> {
        let agents = self.agents(cx);
        self.tabs
            .iter()
            .enumerate()
            .map(|(ix, tab)| {
                let leaves = self.float.panes(tab);
                let badges = self.badges_told_by_program(&leaves, &agents, cx);
                let agent_of = |id: PaneId| agents.iter().find(|agent| agent.key == (self.machine.clone(), id));
                let wants = |id: &PaneId| {
                    self.panes.get(id).is_some_and(|pane| pane.attention || pane.seen == Some(Seen::Asking))
                };
                // The pane that speaks for the tab: what asks, then what failed, then what is done, then what works; of two
                // alike an agent's, then the one in front. A helper that only finished does not speak while the pane of the tab that began it works (`lead_pane.rs`).
                let lead = self.lead_badge(&badges, tab.focused, |id| agent_of(id).is_some());
                // The card in front of a pile is the pane that the title names (`naming_pane`: the pane in front, or the first that is no page where a page is in front, b1373),
                // and the dot at its corner stays the pane that speaks for the tab (`lead`): a person who is asked is told by the dot, and the picture and the name of the row are of
                // one agent (b991). The tile of a lone program is the pane that speaks for the tab, as it was.
                // Counted as the strip counts them, a card for each pane (`badges`): the shell at its prompt is a quiet card behind, as it is there (`build201_tabs_calm` t1).
                let panes = badges.len();
                let front = if model::is_pile(panes) { badges.iter().find(|badge| badge.pane == self.naming_pane(tab)).or(lead) } else { lead };
                let agent = lead.and_then(|badge| agent_of(badge.pane));
                let look = lead.map_or(rail::Look::Idle, |badge| badge.look);
                let limit = lead.is_some_and(|badge| badge.limit);
                let (title, folder) = self.tab_label_held(ix, cx);
                let agent_count = leaves.iter().filter(|id| agent_of(**id).is_some()).count();
                // What a tab with no agent in it has going on, for the list of what goes on (`activity_idle`, `idle_tabs.rs`): nothing unless the
                // switch and the eye are both on.
                let (idle, idle_held) = if agent_count == 0 { self.tab_idle(&leaves) } else { Default::default() };
                // One line for each busy pane under the name, where the switch asks for them and more than one is busy, and one for each pane of a tab that was unfurled
                // (`each_rows.rs`).
                let each = self.tab_each(tab.focused, self.sidebar.unfurled.contains(&tab.id), &leaves, &badges, &agents, cx);
                // Why the pane that speaks for the tab waits for the person, where the window knows: the bare `Needs you` says it (`reason.rs`).
                let reason = lead.and_then(|badge| self.reason_of_pane(badge.pane)).filter(|_| look == rail::Look::Waiting);
                let second = match agent {
                    // A failure that is a limit says so and when it is over, where the others say what failed (`limit_mark`), counted from the stop: a Thread left open says how long is left, and not the whole wait at every frame.
                    // One that the window found at its stop when Cursio was started again says the time that was kept for its own Thread (`limit_found`).
                    Some(agent) if limit && agent.message.is_some() => super::limit_mark::words_for(agent, crate::limits::now()).unwrap_or_else(|| look.word().to_string()),
                    Some(agent) => {
                        let line = agent.say_with(look, agent.message.as_deref(), |view| view.line());
                        // A Manager that waits for a helper's question names the helper, where the line would hold the helper's note cut in half (`nest_rows::manager_second`).
                        let line = super::nest_rows::manager_second(line, look, agent.message.as_deref());
                        crate::reason::told_waiting(&model::second_line(look, &line, agent.task.as_deref()), reason, 160)
                    }
                    // A shell has its folder where an agent has its words, unless a program of it waits for a password: that is what it says.
                    None if reason == Some(crate::reason::Reason::Password) => crate::reason::told(look.word(), reason, 160),
                    // A program that runs in it, or ended in it unseen, is what the list was asked to keep it for: the row says so.
                    None if idle.words().is_some() => idle.words().unwrap_or_default(),
                    None => tabs::first_non_empty([folder.as_deref()], &title),
                };
                // A program that says how far it has got has the number before the words: it is what the row is looked at for.
                let second = match self.tab_percent(&leaves, lead.map(|badge| badge.pane), cx) {
                    Some(percent) => format!("{percent}% \u{b7} {second}"),
                    None => second,
                };
                // A tab that sleeps says so where it said how its agent stood when it was let go of: a Thread that finished and then slept read `Done`, so that twenty tabs with five asleep read as twenty
                // that are done. What asks for the person or failed keeps its words, and so does a result that is still unseen: the green dot of the row and the crescent said two things of one tab, and the
                // dot is the one the person has to act on (`Sleep::unless_unseen`).
                let unread = leaves.iter().any(wants);
                let sleep = mark::Sleep::unless_unseen(self.tab_sleep(tab, cx), crate::notify::marks::keep_on_tab(mark::Status::of_stop(look, unread, limit)));
                let second = match sleep {
                    Some(sleep) if matches!(look, rail::Look::Done | rail::Look::Idle) => sleep.word().to_string(),
                    _ => second,
                };
                let held = agent.map(|agent| agent.for_secs).or(idle_held);
                // The other panes that are going on, besides the one that speaks for the tab: the `+2` at the end of the second line.
                let others = lead.map_or(0, |lead| badges.iter().filter(|badge| badge.pane != lead.pane && model::is_going(badge.look)).count());
                // A card for each pane, for the fan of the row (`fan.rs`): the pane that the title names in front and the others in the order the tab has them, each with the colour rule
                // and the words of its own pane.
                let marks: Vec<model::PaneMark> = {
                    let mut ordered: Vec<&Badge> = badges.iter().collect();
                    if let Some(at) = front.and_then(|front| ordered.iter().position(|badge| badge.pane == front.pane)) {
                        ordered[..=at].rotate_right(1);
                    }
                    ordered
                        .into_iter()
                        .map(|badge| model::PaneMark {
                            pane: badge.pane,
                            face: badge.face.clone(),
                            tint: badge.tint,
                            status: badge.status(),
                            said: badge.said.clone(),
                            focused: badge.pane == tab.focused,
                            lead: lead.is_some_and(|lead| lead.pane == badge.pane),
                            colour: self.tab_in_colour(ix, badge.pane == tab.focused),
                        })
                        .collect()
                };
                Row {
                    tab: tab.id,
                    place: ix,
                    second,
                    folder: folder.filter(|_| agent.is_none()),
                    face: front.map_or(widgets::Face::Glyph(assets::PROMPT), |badge| badge.face.clone()),
                    tint: front.map_or(SHELL_GREY.into(), |badge| badge.tint),
                    look,
                    limit,
                    agents: agent_count,
                    held,
                    unread,
                    machine: self.machine.clone(),
                    project: self.tab_group(tab).map(Path::to_path_buf),
                    front: ix == self.active && self.focused_room(cx).is_none(),
                    facts: self.tab_facts(ix, cx),
                    pinned: tab.pinned,
                    started_by: self.tab_started_by(ix, cx),
                    parent: self.tab_parent_of(ix),
                    panes,
                    marks,
                    others,
                    idle,
                    each,
                    // The icon is the pane's that speaks for the tab (that the title names, for a pile): it shows its colour as the rule of `tab_icon_colour` says for that pane.
                    colour: self.tab_in_colour(ix, front.is_none_or(|badge| badge.pane == tab.focused)),
                    wash: self.tab_wash(tab),
                    // Told only for the rows of another window's list (`far_tabs`): this window's own are asked at the draw (`side_model_line`).
                    model: None,
                    kept: self.row_kept(tab.id, &leaves, look == rail::Look::Working, held, cx),
                    sleep,
                    called: self.call_away_at(ix).is_some(),
                    title,
                }
            })
            .collect()
    }

    /// What each row of the sidebar says after its title when another row has that title: its folder or project (`tabs::place_after`),
    /// and when two rows of one title are in the same place (or have no place and run an agent), `· 2`, `· 3`… so the second row is
    /// told from the first.
    /// `name` is what a project is called where it is drawn (`Config::project_label`); a list of another computer says its folders' own names.
    fn sidebar_after_words(rows: &[Row], name: &dyn Fn(&Path) -> String) -> Vec<Option<String>> {
        let titles: Vec<&str> = rows.iter().map(|row| row.title.as_str()).collect();
        let twins = tabs::shared_names(&titles);
        let places: Vec<Option<String>> = rows
            .iter()
            .enumerate()
            .map(|(ix, row)| {
                if !twins[ix] {
                    return None;
                }
                let project = row.project.as_deref().map(name);
                tabs::place_after(&row.title, row.folder.as_deref(), project.as_deref())
            })
            .collect();
        let mut seen: Vec<(&str, Option<&str>, usize)> = Vec::new();
        rows.iter()
            .enumerate()
            .map(|(ix, row)| {
                if !twins[ix] {
                    return None;
                }
                let place = places[ix].as_deref();
                if place.is_none() && row.agents == 0 {
                    return None;
                }
                let nth = match seen.iter_mut().find(|(t, p, _)| *t == row.title.as_str() && *p == place) {
                    Some((_, _, count)) => {
                        *count += 1;
                        *count
                    }
                    None => {
                        seen.push((row.title.as_str(), place, 1));
                        1
                    }
                };
                match (place, nth) {
                    (Some(place), 1) => Some(place.to_string()),
                    (Some(place), n) => Some(format!("{place} \u{b7} {n}")),
                    (None, 1) => None,
                    (None, n) => Some(format!("\u{b7} {n}")),
                }
            })
            .collect()
    }

    /// `sidebar_after_words` for this window's own list, where a project is called what the window calls it (`Config::project_label`): the list, the card of the eye and the description
    /// of the window all say the words of a row through this one, so that a row has one name for its project wherever it is drawn.
    pub(super) fn sidebar_afters(&self, rows: &[Row]) -> Vec<Option<String>> {
        Self::sidebar_after_words(rows, &|root| self.config.project_label(root))
    }

    /// One tab, as a row of the one list is (`build130_tab_list_one_list`): ONE line at rest whatever the tab is (an agent with a Thread's title, an agent
    /// with none, a plain Terminal): its tile, its name at 13 points and nothing at the right. The tab in front and a tab chosen with others are one flat
    /// step of the ground (`design::selected`): the tab in front's is the plate that lies under the rows and glides to the row picked (`side_plate`), a chosen
    /// tab's is its own fill. A row pointed at is the lighter step (`lit_on`), and nothing else lights a row: no pill, no shadow. Under the
    /// pointer the close comes at the right, and only then is its box laid out, so the name has its whole width at rest. How the agent stands, and for how
    /// long, is the second line of the eye's row (`Detail::State`, 46 points); what the tab knows of itself is in the card that opens when the row is rested on, and
    /// under the name only for a person who named `tab_facts` (`Config::list_facts`). All the rest a tab can do is in its menu (a right click) and in
    /// the palette. `after` is what the row says after its title when another tab shares that title. `nest` says whether the row is a Manager's, with its
    /// helpers listed under it, or a helper's under its Manager (`sidebar_nest`, drawn by `nest_rows`). `parts` is what the list's memory says of the row in this frame: how
    /// tall it is, and which line stands under its name, how tall that line's box is and how clear, while the row goes from one form to another (`model::morph`). `beside` says the row
    /// is a row of the list itself, whose card stands beside the list (`beside_card.rs`); a row of the card of the eye (`sidebar_activity.rs`) has no list to stand beside and its card stays at the pointer.
    #[allow(clippy::too_many_arguments)]
    fn side_row(
        &self,
        row: &Row,
        parts: Parts,
        after: Option<&str>,
        look: tab_hook::RowLook,
        number: Option<u8>,
        nest: &crate::sidebar_nest::Nest,
        beside: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> gpui_kit::AnyElement {
        let theme = self.theme;
        // The surface the row stands on: the ground of the list, or the card that floats over the panes (the eye along the top). The connector and every band of the row are made of it.
        let surface = if beside { Tone::Ground } else { Tone::Floating };
        let (title_size, line_size) = self.list_text();
        let (id, ix, picked) = (row.tab, row.place, row.front);
        // A helper that stands under its Manager's row (`sidebar_nest`) is 16 points in and has no branch sign: it hangs from its Manager.
        let nested = matches!(nest, crate::sidebar_nest::Nest::Kid { .. });
        // A row that was chosen with others wears the fill of the one in front (`tab_select.rs`).
        let selected = self.is_chosen(id);
        let field = self.renaming.as_ref().filter(|renaming| renaming.tab == id).map(|renaming| renaming.field.clone());
        let renaming = field.is_some();
        // Whether the pointer is on the row: the close is built for as long as it is, and not before.
        let pointed = window.use_keyed_state(("side-pointed", id), cx, |_, _| false);
        let under_pointer = *pointed.read(cx);
        // The marks of the row, as a fan that opens under the pointer or when the keys have the row (`tab_fan.rs`); the title gives way in ink while it is open.
        let menu_open = self.sidebar.menu.is_some() || self.mark_menu.is_some();
        let fan = self.fan_state(row, menu_open || renaming, window, cx);
        // What the tab says of itself goes under what the row says, as a quiet line, only for a person who asked the list for it.
        // The dot of a branch with changes is a fact and not a call for the person, so here it has the quiet colour: the one
        // coloured mark of a row is its status (a failing check keeps its colour).
        let facts_pieces = if renaming || !model::each_of(row).is_empty() {
            Vec::new()
        } else {
            let room = super::tab_facts::room_for(self.list_chosen().map_or(model::WIDTH, model::clamp_width));
            // The words of the preview are the latest of the tab's panes (`tab_facts_of`), told by the pane that said them where the tab is a stack (`dsh · Done`), and what was said more
            // than a day ago is no preview, nor what a screen share must not show (`tab_facts::preview_of`).
            let preview = super::tab_facts::preview_of(&row.facts, crate::asked::unix_now(), self.config.hide_private);
            crate::facts::line_by(&preview, self.config.list_facts(), room, model::is_pile(row.panes))
                .into_iter()
                .map(|piece| match piece.tone {
                    crate::facts::Tone::Dirty => crate::facts::Piece { tone: crate::facts::Tone::Calm, ..piece },
                    _ => piece,
                })
                .collect::<Vec<_>>()
        };
        let with_facts = !facts_pieces.is_empty();
        // The agent and the model of the Thread that speaks for the tab, as one quiet line under the title, for `list_rows = "with_model"` (`model_rows.rs`).
        // The row keeps its height while the name is typed, as the list counted it.
        let model_line = self.side_model_line(row, cx);
        let carried = DraggedTab { id, from: ix, label: self.carried_label(id, &row.title) };
        let says = self.sidebar.says.clone();
        // A program that ended unseen has the quiet dot of what finished while nobody looked, where the agent has none to give.
        let status = model::status_of(row).or_else(|| row.idle.status());
        let tone = row_line_ink(row, status, theme);
        // While files are carried over the cards of the row the fan is open and the name has what it leaves: what is said quietly after the name waits until the fan is shut, so that the name is not cut to a
        // letter. The pointer and the keys do not open the fan (A1572), so nothing of a row gives way for them.
        let crowded = fan.is_fan() && fan.open > 0.5;
        let title = match field {
            Some(field) => div()
                .flex_1()
                .min_w_0()
                .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| match event.keystroke.key.as_str() {
                    "enter" => {
                        cx.stop_propagation();
                        this.finish_rename(true, true, window, cx);
                    }
                    "escape" => {
                        cx.stop_propagation();
                        this.finish_rename(false, true, window, cx);
                    }
                    _ => {}
                }))
                .child(field)
                .into_any_element(),
            // The name and, only where another tab has the same name, which of them this is: one line in one size (`name_and_rest`),
            // the place was 11.5 points beside a name of 13 and stood half a point off it. Not the name over again: a shell is named
            // after its folder, and the project of that folder is the same word.
            // A Thread's name changes in front of the eye when its agent names the session: the new words come in and the old go out together (`tab_title::crossing`).
            None => {
                let ink = super::nest_rows::helper_ink(nest, row, title_ink(row, picked || selected, theme), picked || selected, theme);
                let weight = if picked { crate::theme::medium() } else { gpui_kit::FontWeight::NORMAL };
                super::tab_title::crossing("side-title", (row.agents > 0).then_some(id), &SharedString::from(row.title.clone()), ix, |words, with_rest| {
                    super::name_and_rest::name_and_rest(
                        title_size,
                        controls::SM,
                        (words, ink, weight),
                        after.filter(|_| with_rest && !crowded).map(|place| (SharedString::from(place.to_string()), theme.text_faint)),
                        ("side-title", ix),
                    )
                })
            }
        };
        // The pin, where it can be seen without resting on the row.
        let pin = row.pinned.then(|| {
            probe::named(div().flex_none().child(glyph(assets::PIN, crate::controls::ICON_SMALL, theme.text_faint)), move || format!("side-pin-{ix}"))
        });
        // A tab that another pane began (an agent started it) says whose it is when its mark is rested on (`Started by`, below). It has no sign of a git
        // branch before its title: a helper is no branch, and the mark that begins the row already says which agent it is.
        let began = row.started_by.clone().filter(|_| !renaming);
        // A tab that is muted says so with a crossed bell after its title, as a pinned one does with its pin (`tab_mute.rs`).
        let mute = self.muted.is(id).then(|| {
            probe::named(
                div()
                    .id(("side-bell", id))
                    .flex_none()
                    .when(!menu_open, |this| this.tooltip(widgets::tip_of(tr!(super::tab_mute::MUTED_TIP).to_string(), None, theme)))
                    .child(glyph(assets::BELL_OFF, crate::controls::ICON_SMALL, theme.text_faint)),
                move || format!("side-mute-{ix}"),
            )
        });
        // A tab that sleeps says so with a crescent after its title, the one mark every list that shows tabs has for it (`tab_rest.rs`).
        let moon = row.sleep.filter(|_| under_pointer && !renaming).map(|sleep| super::tab_rest::moon_mark(sleep, ("side-moon", id), format!("side-moon-{ix}"), !menu_open, theme));
        // A conversation that stands still in a Thread of the tab that is out of sight says so beside it, and a press on the mark goes back to the Thread (`tab_call.rs`).
        let call = (row.called && !renaming).then(|| self.tab_call_mark(ix, ("side-call", id), format!("side-call-{ix}"), !menu_open, cx)).flatten();
        // The eye's second line is the one that `parts` says stands under the name: in the frames after the eye is turned off, or after the lines of the busy panes have taken the
        // tab's room, it is still drawn, going.
        let state_line = parts.detail == Detail::State && !renaming;
        // While the row is on its way from one form to another the line under its name has a box of its own, as tall as the row has opened it and as clear as it has come, cut where it
        // ends and held to the top of it so that the words come out from under the name. At rest it has none: the row is what it always was.
        let opening = |line: gpui_kit::Div| -> gpui_kit::Div {
            if parts.moving { line.h(px(parts.detail_height)).items_start().overflow_hidden().opacity(parts.detail_clear) } else { line }
        };
        // The age is the end of the eye's second line, always: how long the agent has been as it is (`model::age`). It is not drawn at the end of a row
        // that a carried tab would go under, where the crown is.
        let age = row.held.filter(|_| state_line && look.crown == tab_hook::Crown::None).map(model::age);
        // The chevron before the close, for a tab of several panes: it unfurls them under the row (`each_rows.rs`). One that is closed comes by a fade, in the place that is kept for it (`end_slot`).
        let unfurl = if renaming { None } else { self.side_unfurl(row, under_pointer, cx) };
        let unfurl = unfurl.map(|chevron| if self.sidebar.unfurled.contains(&id) { chevron } else { fading_in(chevron, ("side-unfurl-in", id)) });
        // The close, built only under the pointer (and never while the name is being typed): the one thing at the right of a row. Its place is kept at the end of the title's line for as long as the
        // row is drawn (`end_slot`), so that the name has the same room whether the pointer is on the row or not, and the close comes by a fade where it stands.
        // It stands in a box with no height of its own (the button is centred on the line and never makes it taller), so the second line under it keeps its right edge, where the time of every row ends.
        // A row of one line has the close as high as the row; one with a second line has it on the first, and a box as tall as that row would stand over the row above.
        let one_line = !state_line && !(with_facts && parts.detail == Detail::Facts) && model_line.is_none() && !parts.moving;
        let close = (under_pointer && !renaming).then(|| {
            let button = probe::named(
                controls::tab_close(("side-close", id), theme, if one_line { parts.row } else { 0.0 }).tip_said(tr!(crate::row_verbs::CLOSE_TAB), self.cross_tip(&self.agents(cx), ix, row.agents, cx)).on(surface).lifted().on_click(cx.listener(
                    move |this, _: &ClickEvent, window, cx| {
                        cx.stop_propagation();
                        this.close_by_x(ix, window, cx);
                    },
                )),
                move || format!("side-close-{ix}"),
            );
            fading_in(button, ("side-close-in", id))
        });
        // How many panes a stack holds, as a quiet number at the end of the title's line (`pi · 2`, A1572): the cards of the pile show up to three and `tab_icon_count` may show fewer, so the number
        // is what says how many there are, and the `+N` for the rest (the strip's `mark::stack::more_words`) is no longer said here. It keeps its name for the scripts that read it.
        // A tab of one pane is no stack and says nothing.
        let more = model::count_words(row.panes).map(|words| probe::named(super::tab_stack::more_label(words, theme), move || format!("side-more-{ix}")));
        // The pull request of the branch the tab's Thread works on, as its number and what its checks come to (`#42 ✓`), quiet at the end of the title's line:
        // it is how a row says that the work has gone to review, and whether it is green, without the card being opened (`tab_facts::pane_pr`).
        let pr = row.facts.pr.as_ref().filter(|_| !renaming).map(|pr| {
            probe::named(
                div().flex_none().child(super::tab_facts::facts_line(crate::facts::pr_pieces(pr), theme, 11.0)),
                move || format!("side-pr-{ix}"),
            )
        });
        // A Manager's row ends with how many helpers it has and how many of them ask, and under the pointer the chevron that folds them with the close in the same place (`family_end`).
        // A row that is no Manager's keeps the place of the chevron and the close from its first frame (`end_slot`).
        let (family, end, unfurl) = match nest {
            crate::sidebar_nest::Nest::Head(family) if !renaming => {
                let close = close.map(|button| div().relative().flex_none().w(px(END_CLOSE)).h(px(0.0)).child(div().absolute().inset_0().flex().items_center().justify_end().child(button)));
                (Some(self.family_end(row, family, under_pointer, close, cx)), None, unfurl)
            }
            _ => (None, (!renaming).then(|| end_slot(row.panes, unfurl, close)), None),
        };
        // What stands at the end of the title's line (the panes' chevron, the helpers, the close) stands in the line, so the second line under it is as wide as the row is and its
        // time ends where the time of every row ends, with the pointer on the row or not.
        let words = div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .justify_center()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(controls::XS))
                    .child(div().flex_1().min_w_0().child(title))
                    .children(pin)
                    .children(mute)
                    .children(moon)
                    .children(call)
                    .children(more)
                    .children(pr)
                    .children(unfurl)
                    .children(family)
                    .children(end),
            )
            .when(state_line, |this| {
                // The words give way to the next ones by a slide and a fade (`tab_title::exchanging`), and end with `+2` for the other panes of the tab that are going on (`model::others_words`),
                // which keeps its room when the words are cut.
                let words = super::tab_title::exchanging(
                    "side-second",
                    id,
                    &SharedString::from(row.second.clone()),
                    ix,
                    model::morph::LINE,
                    move |words| div().min_w_0().truncate().text_size(px(line_size)).line_height(px(model::morph::LINE)).text_color(tone).child(words),
                );
                let others = model::others_words(row).map(|more| {
                    probe::named(
                        // In the ink of the words it ends, a little softer, so it reads as the end of that line and not as a second count beside the panes' `+1`.
                        side_annotation(SharedString::from(more), line_size, tone.opacity(0.85)),
                        move || format!("side-others-{ix}"),
                    )
                });
                this.child(probe::named(
                    opening(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(controls::SM))
                            .child(div().flex_1().min_w_0().flex().items_center().gap(px(controls::XS)).child(words).children(others))
                            .children(age.map(|age| {
                                probe::named(
                                    side_annotation(SharedString::from(age), line_size, theme.text_faint),
                                    move || format!("side-age-{ix}"),
                                )
                            })),
                    ),
                    move || format!("side-second-{ix}"),
                ))
            })
            // The second line of a row of a person who asked the list for facts. Where the list is the eye's, what the tab knows of itself is in the card
            // that opens when the row is rested on (`facts_card`).
            .when(with_facts && parts.detail == Detail::Facts, |this| {
                let line = super::tab_facts::facts_line(facts_pieces, theme, 11.0);
                // Keep the same room for the name while the previous branch is shown, while the pointer rests here and when the answer arrives.
                let line = if self.far.is_some() && row.facts.branch.is_some() && self.config.list_facts().branch {
                    let refreshing = self.branch_refreshing(ix, cx);
                    let mark = div().flex_none().size(px(controls::ICON_SMALL)).when(refreshing, |slot| {
                        slot.child(probe::named(div().child(glyph(assets::RELOAD, controls::ICON_SMALL, theme.text_faint)), move || format!("side-branch-refresh-{ix}")))
                    });
                    div().flex().items_center().min_w_0().gap(px(controls::XS)).child(line.flex_1()).child(mark)
                } else {
                    line
                };
                this.child(probe::named(opening(line), move || format!("side-second-{ix}")))
            })
            // The second line of a Thread's row for `list_rows = "with_model"`: the agent's word and the model, in the ink of the eye's second line.
            .when(!renaming, |this| {
                this.when_some(model_line.clone(), |this, line| {
                    this.child(probe::named(
                        probe::named(
                            opening(div().min_w_0().truncate().text_size(px(line_size)).line_height(px(model::morph::LINE)).text_color(tone).child(SharedString::from(line))),
                            move || format!("side-second-{ix}"),
                        ),
                        move || format!("side-model-{ix}"),
                    ))
                })
            });
        // A tab that knows something about itself has a card for that when it is rested on, which has all of it (never while a menu of the
        // tabs is open: the menu and the card are never up together; nor while a tab is carried, `card_may_show`).
        // While the list hides, an open card counts as the drawer's own: the pointer goes onto it, over the panes, and the drawer stays.
        let card = card_may_show(renaming, menu_open || fan.wanted, cx.has_active_drag())
            .then(|| self.facts_card(ix, row.title.clone(), Some(row.second.clone()), cx))
            .flatten()
            .map(|build| self.counted_card(build));
        let (card, listed) = if beside { (None, card.map(|build| Rc::new(build) as beside_card::Build)) } else { (card, None) };
        // The mark of the row. A helper, wherever its row stands, says who began it when its mark is rested on.
        let shown = self.tabs.get(ix).and_then(|tab| self.tab_progress(&self.float.panes(tab), Some(self.naming_pane(tab)), cx));
        let mark = self.side_fan(
            row,
            &fan,
            status,
            number.map(|number| tab_numbers::chip(ix, number, self.sidebar.numbers.press(), theme)),
            self.tab_lift(id),
            self.line_up_in_front(ix, cx),
            shown,
            picked,
            menu_open,
            cx,
        );
        let mark = match began {
            Some(who) => probe::named(
                div()
                    .id(("side-kid", id))
                    .flex_none()
                    .when(!menu_open, |this| this.tooltip(widgets::tip_of(tr_f!("Started by {who}", who = who), None, theme)))
                    .child(mark),
                move || format!("side-kid-{ix}"),
            )
            .into_any_element(),
            None => mark,
        };
        // The row is as high as the list has made it in this frame, and every row is as high as the form it is in (`parts`); a helper stands `NEST_IN` points in, and the hairline that
        // the helpers of a Manager hang from is drawn in the rows.
        let height = parts.row;
        // A row that is lit has no piece of the connector: the line goes behind the band (`nest_rows`).
        // The card of the eye keeps its rows `ROW_GAP` apart so that no two bands touch, and the stem runs on over that room (`Lane::apart`).
        let lane = if beside { super::nest_rows::Lane::list() } else { super::nest_rows::Lane::list().apart(crate::design::card::ROW_GAP) };
        let guide = super::nest_rows::connector(super::nest_rows::Part::of(nest), lane, surface, picked || selected || under_pointer || look.lit, theme);
        let body = div()
            .id(("side-tab", id))
            .relative()
            .w_full()
            .pl(px(design::SM + if nested { super::nest_rows::NEST_IN } else { 0.0 }))
            .pr(px(design::SM))
            .h(px(height))
            .flex_none()
            .flex()
            .items_center()
            .gap(px(fan::GAP))
            .rounded_by(design::row_corner(height))
            .cursor_pointer()
            // The rows chosen with the one in front: one flat step of the ground. The row in front has none of its own: its fill is the plate under the rows
            // (`side_plate`), which glides to it when another tab has come to the front.
            .when(selected && !picked, |this| this.bg(design::picked_tab(&theme)))
            // The colour the person gave the tab lies over the whole row, under what is in it (`tab_wash`): the first child.
            .when_some(row.wash, |this, rgb| this.child(super::tab_wash::wash(rgb, design::row_corner(height))))
            // A row whose agent has just come to ask, or to be done, is lit once and lets the light go (`tab_flash.rs`): only a row of the list itself, and only while it is drawn.
            .children(super::tab_flash::layer(id, beside.then(|| self.sidebar.flashes.ask(id, status, widgets::now())).flatten(), design::row_corner(height), &theme));
        // What is pointed at is lit, and fades where motion is wanted: the one fill of the frame (it comes before the children, which it is under). The row in front is not
        // lit for it, except while the plate is still on its way to it: the pointer that picked the row is on it, and it keeps the look it had until the plate has come.
        let still = selected || (picked && !self.sidebar.plate.flying());
        let body = controls::lit_on(body, ElementId::from(("side-tab", id)), still, design::row_corner(height), surface, &theme, window, cx);
        let body = body
            // The tab that the question of a close is about stands back while the card is up (`close_ask`, b3322).
            .when(self.close_ask_dims() == Some(id), |this| this.opacity(super::close_ask::DIM))
            // The row that a drop would add the tab under is lit, with its crown full.
            .when(look.lit, |this| this.bg(design::picked_tab(&theme)))
            .when_some(look.line, |this, after| this.child(Self::hook_line(ix, after, theme)))
            .when(look.crown != tab_hook::Crown::None, |this| this.child(Self::hook_crown(ix, look.crown, theme)))
            .when(!renaming, |this| {
                this.on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                    this.click_tab(ix, event.modifiers(), event.click_count() >= 2, window, cx);
                }))
                .on_drag(carried, {
                    let (list, tears) = (self.sidebar.scroll.clone(), self.tear_flag.clone());
                    move |carried, grab, _, cx| {
                        tears.set(false);
                        cx.new(|_| {
                            tab_hook::HookGhost::new(carried.label.clone(), theme, (f32::from(grab.x), f32::from(grab.y)), says.clone()).held_in(&list).tearing(tears.clone())
                        })
                    }
                })
                .on_mouse_down(
                    MouseButton::Right,
                    cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                        cx.stop_propagation();
                        this.open_tab_menu(id, event.position, window, cx);
                    }),
                )
                // A press of the wheel closes the tab, as it does in a browser.
                .on_mouse_up(
                    MouseButton::Middle,
                    cx.listener(move |this, event: &gpui_kit::MouseUpEvent, window, cx| {
                        cx.stop_propagation();
                        this.request_close_tab_with(ix, event.click_count > 1, window, cx);
                    }),
                )
            })
            // Where a carried tab would go: a line between two rows where it would stand, or this row lit where it would go under the
            // Manager that is in it. Every row hears the pointer move; the one it is in says where in it the pointer rests.
            .on_drag_move::<DraggedTab>(cx.listener(move |this, event: &gpui_kit::DragMoveEvent<DraggedTab>, _, cx| {
                let inside = event.bounds.contains(&event.event.position);
                let rel = ((event.event.position.y - event.bounds.origin.y) / event.bounds.size.height).clamp(0.0, 1.0);
                let carried = event.drag(cx).id;
                this.hook_over(carried, id, ix, inside, rel, cx);
            }))
            .on_drop(cx.listener(move |this, carried: &DraggedTab, _, cx| {
                cx.stop_propagation();
                this.hook_drop(carried, ix, cx);
            }))
            // A pane carried here goes into this tab, beside the one that has the keyboard there. The row is lit only if that would do something.
            .drag_over::<DraggedPane>({
                let joins = self.pane_would_join(ix);
                move |style, _, _, _| if joins { tab_drop::lit_for_carried(style, &theme) } else { style }
            })
            .on_drop(cx.listener(move |this, carried: &DraggedPane, window, cx| {
                cx.stop_propagation();
                this.drop_pane_on_tab(carried.id, ix, window, cx);
            }))
            // Files carried from a file manager go onto the message of this tab's Thread when the tab holds one pane (`tab_draft.rs`); in a fan the cards are the targets, and files that are over
            // any part of the row open the fan, so that the choice is shown before a drop on the row has to refuse.
            .map(|this| self.files_target(this, tab_draft::Aim::tab(id), cx))
            .when(fan.is_fan(), |this| {
                let files = fan.files.clone();
                this.on_drag_move::<ExternalPaths>(cx.listener(move |this, event: &gpui_kit::DragMoveEvent<ExternalPaths>, _, cx| {
                    let inside = event.bounds.contains(&event.event.position);
                    if inside {
                        // So that the frame after the drag is told apart from a pointer that arrives (`Tray::drag_ends`).
                        this.stack_tray.borrow_mut().carries_files();
                    }
                    files.update(cx, |files, cx| {
                        if *files != inside {
                            *files = inside;
                            cx.notify();
                        }
                    });
                }))
            })
            // A pane held on the row opens its tab after a short rest, and the row blinks twice first (`spring_load.rs`). Every row hears every move of the drag.
            .on_drag_move::<DraggedPane>(cx.listener(move |this, event: &gpui_kit::DragMoveEvent<DraggedPane>, window, cx| {
                this.spring_over(id, event.bounds.contains(&event.event.position), window, cx);
            }))
            .children(self.spring_layer(id, format!("side-spring-{ix}"), design::row_corner(height)))
            .when(layout::keep_zoom(self.tabs[ix].zoomed, &self.tabs[ix].root).is_some(), |this| this.child(self.zoom_dot(ix)))
            // What a script reads of the choice: a mark with no size, in the row of each chosen tab.
            .when(selected, |this| this.child(probe::named(div().absolute().size(px(0.0)), move || format!("tab-select-{ix}"))))
            // The thin edge at its left in the colour of its project, when the person gave it one (`project_colour.rs`).
            .when_some(self.project_edge(&self.tabs[ix], format!("side-colour-{ix}")), |this, edge| this.child(edge))
            .when_some(card, |this, card| this.hoverable_tooltip(card))
            .children(guide)
            .children(self.stack_guide(row, surface, theme))
            .child(mark)
            .child(words);
        let body = probe::named(body, move || format!("side-tab-{ix}"));
        // The row of the tab in front is the one stop of the Tab key that the list has, and the arrow keys are heard at it (`focus_areas.rs`).
        let body = if picked && !renaming {
            let focus = self.card_stop_handle(&format!("side-tab-{ix}"), cx);
            self.rail_stop(body, &focus, ix, cx)
        } else {
            body
        };
        // The row that the keyboard has picked has the ring: the tab in front when the list has just got the keyboard, another after an arrow key.
        let body = body.when(!renaming && self.rail_ring_on(id, window, cx), |this| {
            this.child(probe::named(
                div().absolute().top_0().left_0().size_full().rounded_by(design::row_corner(height)).shadow(design::focus_ring(&theme)),
                move || format!("side-ring-{ix}"),
            ))
        });
        let body = probe::named(body, move || format!("drop-tab-{ix}"));
        // A row that was just let go of (dropped, or sent home) comes into its place by a short fade, which begins again for every let-go (`list_gap.rs`).
        let settling = widgets::moves().then(|| self.sidebar.settled.borrow().serial_of(id, widgets::now())).flatten();
        // A row that came into the list fades in on the start of the change that brought it, with every other row of that change (`glide::Arrivals`, b4260): the clock is the window's motion
        // clock, so the share of the fade a frame draws is the same for the rows of one change whatever order they are built in.
        let arriving = widgets::moves().then(|| self.sidebar.arrivals.clear_of(id, widgets::now())).flatten();
        let body = if let Some(clear) = arriving {
            probe::with_opacity(clear, (0.0, 0.0), body.opacity(clear))
        } else if let Some(serial) = settling {
            body.with_animation(("side-settles", id + (serial << 40)), Animation::new(widgets::FADE), |row, done| {
                row.opacity(super::list_gap::SETTLE_FROM + (1.0 - super::list_gap::SETTLE_FROM) * widgets::settle(done))
            })
                .into_any_element()
        } else {
            body.into_any_element()
        };
        // The pointer is told by the box that holds the row, which is the row's own: `lit_on` has the only `on_hover` that the row itself may have. The same box tells the window where the
        // pointer rests, for the card that stands beside the list (`beside_card.rs`).
        self.beside_box(div().id(("side-pointer", id)).mx(px(SIDE)).flex_none(), beside_card::Key::Row(id), pointed, listed, cx).child(body).into_any_element()
    }

    /// The name of a computer, with its icon: the heading over its rows (`computers.rs`: the rows of every computer stand under its own heading).
    /// A press goes to the computer when it is not in front, as it always did, and folds the heading when it is; the chevron at the end, drawn for as
    /// long as the pointer is on the heading and not before, folds it for any computer that has rows (one that is being reached, or could not be, has none, and no chevron to fold nothing with), and a folded one says how many of its rows it put away
    /// (`away`). The plus after the chevron, drawn with it, is a new tab on that computer (`machine_new_tab_button`). A computer that cannot be reached has the alert sign where its icon stands (`machines::lead_of`), and then no dot at the far end,
    /// which would say it twice. What the computer is doing is said in words at the end of the name, in the ink of how bad it is, and why where it is in trouble: a press on the sign or on the words opens the popover
    /// with the reason (`says.rs`, `computer_menu.rs`).
    fn side_machine(&self, ix: usize, first: bool, away: usize, window: &mut Window, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        use crate::machines::{Lead, Status};
        let theme = self.theme;
        let (chip, front, folded, asking, quiet, told) = {
            let machines = self.machines.read(cx);
            let chip = machines.chips[ix].clone();
            let folded = machines.is_folded(chip.name.as_ref());
            let asking = machines.is_asking(chip.name.as_ref());
            let quiet = machines.is_quiet(chip.name.as_ref());
            let told = machines.told_of(chip.name.as_ref());
            (chip, machines.active == ix, folded, asking, quiet, told)
        };
        let says = says::says(chip.is_remote(), chip.status, quiet, told.as_deref());
        let explains = says.as_ref().is_some_and(|says| says.explains);
        // A computer that is being reached, or could not be, has no window and no rows (`sidebar_computers.rs`, `reached`): its heading has nothing to fold.
        let has_rows = matches!(chip.status, Status::Ready | Status::Reconnecting(_) | Status::Stuck(_));
        let pointed = window.use_keyed_state(("side-machine-pointed", ix), cx, |_, _| false);
        let under_pointer = *pointed.read(cx);
        let name = if chip.is_remote() { chip.name.to_string() } else { self.this_mac_label() };
        let long_name = chip.is_remote() && name.chars().count() > LONG_NAME;
        let new_tab_tip = name.clone();
        let lead = crate::machines::lead_of(chip.status, chip.is_remote());
        // What ssh asks of a person while the computer is reached is what the computer waits for: the dot of a thing that needs the person, whatever else the heading says.
        let marker = match (lead, chip.status, chip.attention > 0 && !front) {
            _ if asking => Some(theme.waiting),
            (Lead::Alert(_), ..) => None,
            (Lead::Own, Status::Connecting, _) => Some(theme.working()),
            (Lead::Own, Status::Ready, true) => Some(theme.waiting),
            _ => None,
        };
        let lead = match lead {
            Lead::Alert(severity) => {
                let sign = div().flex_none().size(px(controls::ICON)).child(glyph(assets::ALERT, controls::ICON, severity.ink(&theme))).into_any_element();
                self.why_button(ix, "side-machine-sign", format!("side-machine-sign-{ix}"), sign, cx).into_any_element()
            }
            Lead::Own => glyph(self.heading_picture(chip.name.as_ref(), chip.is_remote()), controls::ICON, theme.text_dim).into_any_element(),
        };
        // The words of how it stands, at the end of the name where the eye is (`says.rs`): a computer in trouble has them pressable, as the sign is, and one that is only being reached has them plain.
        let words = says.as_ref().map(|says| {
            let text = div()
                .flex_none()
                .max_w(px(WORDS_MOST))
                .pt(px(WORDS_DOWN))
                .truncate()
                .text_size(px(11.0))
                .text_color(says.ink.of(&theme))
                .child(SharedString::from(says.words.clone()))
                .into_any_element();
            if explains {
                self.why_button(ix, "side-machine-why", format!("side-machine-words-{ix}"), text, cx).into_any_element()
            } else {
                probe::named(div().flex_none().child(text), move || format!("side-machine-words-{ix}")).into_any_element()
            }
        });
        // Asked for in every frame, with the pointer on the heading or not, so that a fold is seen when it is made (`fold_turn`).
        let chevron = super::fold_turn::chevron(("side-machine-turn", ix), folded, theme.text_faint, window, cx);
        probe::named(
            div()
                .id(("side-machine", ix))
                .mx(px(SIDE))
                .mt(px(if first { 2.0 } else { 14.0 }))
                .px(px(design::SM))
                .h(px(MACHINE))
                .flex_none()
                .flex()
                .items_center()
                .gap(px(9.0))
                .cursor_pointer()
                .lit(&theme, Lit::Row)
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.machine_heading_pressed(ix, cx)))
                // A right press on the name of a computer that is not this Mac opens its menu (`computer_menu.rs`, b3339).
                .when(chip.is_remote(), |this| {
                    this.on_mouse_down(
                        MouseButton::Right,
                        cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                            cx.stop_propagation();
                            // Where there is a reason on top of the menu it opens under the heading, as the press on the sign does, and not over the words that it explains.
                            let at = if explains { under_heading(event.position) } else { event.position };
                            this.open_computer_menu(ix, at, window, cx);
                        }),
                    )
                })
                .on_hover(move |now, _, cx| {
                    pointed.update(cx, |pointed, cx| {
                        if *pointed != *now {
                            *pointed = *now;
                            cx.notify();
                        }
                    });
                })
                .child(lead)
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        // A computer's name is a host name, and what tells `build-eu-west-1` from `build-eu-west-2` is its end: a long one is cut in the middle, so that the words at its end do not take that;
                        // a short one keeps its start like any other line (`LONG_NAME`).
                        .when(long_name, |this| this.text_ellipsis_middle())
                        .text_size(px(13.0))
                        .font_weight(crate::theme::medium())
                        .text_color(if front { theme.text } else { theme.text_dim })
                        .child(SharedString::from(name)),
                )
                .children(words)
                // What a fold says, at the end of the line as a project's does: how many rows it put away, and, under the pointer, the chevron.
                .when(folded && away > 0, |this| {
                    this.child(probe::named(
                        div().flex_none().text_size(px(11.0)).text_color(theme.text_faint).child(SharedString::from(away.to_string())),
                        move || format!("side-machine-away-{ix}"),
                    ))
                })
                .when(under_pointer && has_rows, |this| {
                    this.child(probe::named(
                        div()
                            .id(("side-machine-fold", ix))
                            .flex_none()
                            .child(chevron)
                            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                                cx.stop_propagation();
                                this.toggle_computer_fold(ix, cx);
                            })),
                        move || format!("side-machine-chevron-{ix}"),
                    ))
                })
                .when(under_pointer, |this| this.children(self.machine_new_tab_button(ix, &new_tab_tip, cx)))
                .children(marker.map(|colour| {
                    // A computer that is being reached breathes as its chip in the bar does (no turning wheel: the words say what it is doing); the dot of a question that waits stays still.
                    let dot = widgets::dot(colour, 7.0);
                    let dot = if chip.status == Status::Connecting && !asking { widgets::breathing(dot, ("side-machine-connecting", ix)) } else { dot.into_any_element() };
                    probe::named(div().flex_none().child(dot), move || format!("side-machine-dot-{ix}"))
                })),
            move || format!("side-machine-{ix}"),
        )
        .into_any_element()
    }

    /// The name of a project over its tabs, small and quiet. A locked project has a small padlock after its name (`project_lock.rs`), and a
    /// right click on the name of a project opens its menu, the one row that locks or unlocks its tabs; the heading of the pinned tabs, and of
    /// the tabs that are in no project, has none.
    fn side_heading(&self, group: &model::Group, at: usize, machine: &Option<String>, window: &mut Window, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        // A section of the person's own is not a project: its heading has its own name, menu and drops (`list_sections.rs`).
        if group.section.is_some() {
            return self.section_heading(group, at, cx);
        }
        let theme = self.theme;
        let root = group.project.clone();
        // The tabs that are in no project (a Terminal in the home folder, a folder that was never opened): their heading says in a tip of one line what the group is.
        let outside = root.is_none() && !group.pinned;
        // A project's heading folds on a press; the pinned tabs and the tabs of no project have no folder to fold by. The chevron that says so is drawn
        // for as long as the pointer is on the heading and not before, and a folded project says how many of its tabs are put away.
        let foldable = root.is_some() && !group.pinned;
        let pointed = window.use_keyed_state(("side-heading-pointed", at), cx, |_, _| false);
        let under_pointer = *pointed.read(cx);
        // What waits on the heading (`quiet::WAITING`) comes with the pointer anywhere on the heading and goes with it, over the time of the list's own head; the keyboard on a tab of the project
        // brings it as the pointer does, so that a person with no pointer sees what is there.
        let brought = foldable && super::quiet::brought(under_pointer, self.pick_is_in(root.as_deref(), window, cx), false);
        let shown = super::quiet::reveal(("side-heading-shown", at), brought, window, cx);
        let chevron_in = if super::quiet::waits("side-fold-chevron") { shown } else { 1.0 };
        let plus_in = if super::quiet::waits("side-project-new") { shown } else { 1.0 };
        // Asked for in every frame, with the pointer on the heading or not, so that a fold is seen when it is made (`fold_turn`).
        let chevron = foldable.then(|| super::fold_turn::chevron(("side-fold-turn", at), group.folded, theme.text_faint, window, cx));
        let locked = root.as_deref().is_some_and(|root| self.is_project_locked(root));
        // A project's heading is taken and let go on the heading of another project, which it then takes the place of (`project_move.rs`); the
        // heading of the pinned tabs and of the tabs in no project is neither taken nor a place.
        let carried = root.clone().filter(|_| !group.pinned).map(|root| project_move::DraggedProject {
            root,
            machine: machine.clone(),
            label: SharedString::from(group.name.clone()),
        });
        let lit = !group.pinned && root.as_deref().is_some_and(|root| self.sidebar.project_over.as_deref() == Some(root));
        // The colour the person gave the project is a small mark after its name (`project_colour.rs`).
        let colour = self.project_mark(root.as_deref(), format!("side-colour-heading-{at}"));
        let heading = div()
                .id(("side-heading", at))
                .relative()
                .mx(px(SIDE))
                // The name starts where the marks of the rows do.
                .px(px(design::SM))
                .h(px(HEADING))
                .pt(px(HEADING_TOP))
                .flex_none()
                .flex()
                .items_center()
                .gap(px(HEAD_ICON_GAP))
                .text_size(px(12.0))
                .font_weight(crate::theme::medium())
                .text_color(theme.text_dim)
                // A project has a folder before its name, quiet, as the column that was chosen draws it.
                .when(root.is_some() && !group.pinned, |heading| {
                    heading.child(probe::named(
                        div().flex_none().size(px(HEAD_ICON)).flex().items_center().justify_center()
                            .child(glyph(assets::FOLDER, controls::ICON_SMALL, theme.text_faint)),
                        move || format!("side-heading-folder-{at}"),
                    ))
                })
                .child(div().min_w_0().truncate().child(SharedString::from(group.name.clone())))
                .children(colour)
                .when(locked, |heading| {
                    heading.child(probe::named(
                        div().flex_none().child(glyph(assets::LOCK, controls::ICON_SMALL, theme.text_faint)),
                        move || format!("side-lock-{at}"),
                    ))
                })
                // Keep the heading spacer and its probe transparent.
                .child(probe::named(div().flex_1().min_w(px(design::SM)).h(px(1.0)), move || format!("side-heading-line-{at}")))
                // What a fold says, at the end of the line: under the pointer, the chevron that a press turns. A heading carries no count (the one rule of the list's headings).
                .when(foldable, |heading| {
                    heading
                        .cursor_pointer()
                        // The heading has no box to fill: a press on it, which folds, is answered by its name stepping up a strength while the button is down.
                        .active(move |style| style.text_color(theme.text))
                        .when(chevron_in > 0.0, |heading| {
                            heading.children(chevron.map(|chevron| probe::named(div().flex_none().opacity(chevron_in).child(chevron), move || format!("side-fold-chevron-{at}"))))
                        })
                        // The way to a new tab in this project, brought as the chevron is (his A858, the study `research95`, R7). Only for the project of the computer
                        // this window runs on: the folder of another computer's project is not one that this window can open a tab in.
                        .when_some(root.clone().filter(|_| plus_in > 0.0 && *machine == self.machine), |heading, root| {
                            heading.child(self.project_new_tab_button(root, at, &group.name, plus_in, cx))
                        })
                        .on_hover(move |now, _, cx| {
                            pointed.update(cx, |pointed, cx| {
                                if *pointed != *now {
                                    *pointed = *now;
                                    cx.notify();
                                }
                            });
                        })
                })
                // The heading that the carried project would take the place of is lit; a script reads it as `side-project-lit-N`.
                .when(lit, |heading| {
                    heading
                        .shaped(Form::Control)
                        .bg(design::selected(&theme, Tone::Ground))
                        .child(probe::named(div().absolute().size(px(0.0)), move || format!("side-project-lit-{at}")))
                })
                .when_some(root.clone(), |heading, root| {
                    let folds = root.clone();
                    heading
                        .when(foldable, |heading| {
                            heading.on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                                this.toggle_list_fold(&folds, cx);
                            }))
                        })
                        .on_mouse_down(
                            MouseButton::Right,
                            cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                                cx.stop_propagation();
                                this.open_project_menu(root.clone(), event.position, window, cx);
                            }),
                        )
                });
        let heading = match carried {
            Some(carried) => {
                let root = carried.root.clone();
                let target = root.clone();
                let list = self.sidebar.scroll.clone();
                heading
                    .on_drag(carried, move |carried, grab, _, cx| {
                        let (label, grab) = (carried.label.clone(), (f32::from(grab.x), f32::from(grab.y)));
                        cx.new(|_| tab_hook::HookGhost::new(label, theme, grab, Default::default()).held_in(&list))
                    })
                    // Every heading hears every move of the drag; the one that has the pointer is lit and the one that had it is not.
                    .on_drag_move::<project_move::DraggedProject>(cx.listener(move |this, event: &gpui_kit::DragMoveEvent<project_move::DraggedProject>, _, cx| {
                        let inside = event.bounds.contains(&event.event.position);
                        let taken = event.drag(cx).root.clone();
                        this.project_over_moved(&root, &taken, inside, cx);
                    }))
                    .on_drop(cx.listener(move |this, carried: &project_move::DraggedProject, _, cx| {
                        cx.stop_propagation();
                        this.project_drop(carried, &target, cx);
                    }))
            }
            None => heading,
        };
        // A tab, or the tabs carried with it, let go on the heading of a project of this computer joins that project after its last tab (`heading_tab_drop`, b4266). The heading is lit, as it is for
        // a carried project, while the pointer is on it and a drop there would change something; the pinned tabs and the tabs of no project have no heading to join.
        let heading = match root.filter(|_| !group.pinned && *machine == self.machine) {
            Some(root) => {
                let target = root.clone();
                heading
                    .on_drag_move::<DraggedTab>(cx.listener(move |this, event: &gpui_kit::DragMoveEvent<DraggedTab>, _, cx| {
                        let inside = event.bounds.contains(&event.event.position);
                        let carried = event.drag(cx).id;
                        this.heading_over_tab(&root, carried, inside, cx);
                    }))
                    .on_drop(cx.listener(move |this, carried: &DraggedTab, _, cx| {
                        cx.stop_propagation();
                        this.heading_tab_drop(carried, &target, cx);
                    }))
            }
            None => heading,
        };
        let heading = if outside { heading.tooltip(widgets::tip(tr!("These tabs are in a folder that is not a project"), None, None, theme)) } else { heading };
        probe::named(heading, move || format!("side-heading-{at}")).into_any_element()
    }

    /// The `+` at the end of a project's heading, drawn while the heading is brought (`quiet`; his A858, the study `research95`, R7): a new tab in that project's folder (`open_new_tab_in`).
    /// A press on it is not a press on the heading, which folds. `name` is the project's, for the tip, and `shown` is how far in it is. It is lit under the pointer and pressed as the
    /// window's icon buttons are (`Lit::IconButton`), so a press on it is answered.
    fn project_new_tab_button(&self, root: PathBuf, at: usize, name: &str, shown: f32, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let theme = self.theme;
        probe::named(
            head_button(("side-project-new", at), assets::PLUS, theme)
                .opacity(shown)
                .tooltip(widgets::tip_of(tr_f!("New tab in {}", widgets::tip_words(name, 40)), None, theme))
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                    // The heading under it folds on a press: this one is not that.
                    cx.stop_propagation();
                    this.open_new_tab_in(root.clone(), window, cx);
                })),
            move || format!("side-project-new-{at}"),
        )
    }

    /// What opens the popover of a computer that is in trouble: its sign and its words, which say `Show why` when rested on, as Rex's attention button does. The popover is the computer's menu with the
    /// reason on top of its rows (`computer_menu.rs`), and opens just under the heading (`WHY_BELOW`). A press on it is not a press on the heading, which goes to the computer or folds it. The tip is
    /// left off while a menu is open: the pointer is still on the button, and the tip would stand over the title of the popover that the press has put there.
    fn why_button(&self, ix: usize, id: &'static str, name: String, child: gpui_kit::AnyElement, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let theme = self.theme;
        let resting = self.sidebar.menu.is_none();
        probe::named(
            div()
                .id((id, ix))
                .flex_none()
                .flex()
                .items_center()
                .cursor_pointer()
                .when(resting, |this| this.tooltip(widgets::tip(tr!("Show why"), None, None, theme)))
                .child(child)
                .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                    cx.stop_propagation();
                    this.open_computer_menu(ix, under_heading(event.position()), window, cx);
                })),
            move || name,
        )
    }

    /// The `+` at the end of a computer's heading, drawn while the pointer is on the heading and where the computer can take a tab (`Lead::Own`): a new tab on that computer
    /// (`new_tab_on_computer`). A press on it is not a press on the heading, which goes to the computer or folds it. `name` is the computer's, for the tip.
    fn machine_new_tab_button(&self, ix: usize, name: &str, cx: &mut Context<Self>) -> Option<impl IntoElement + use<>> {
        let theme = self.theme;
        let chip = self.machines.read(cx).chips.get(ix)?.clone();
        if matches!(crate::machines::lead_of(chip.status, chip.is_remote()), crate::machines::Lead::Alert(_)) {
            return None;
        }
        Some(probe::named(
            head_button(("side-machine-new", ix), assets::PLUS, theme)
                .tooltip(widgets::tip_of(tr_f!("New tab on {name}", name = widgets::tip_words(name, 40)), None, theme))
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    // The heading under it goes to the computer or folds on a press: this one is not that.
                    cx.stop_propagation();
                    this.new_tab_on_computer(ix, cx);
                })),
            move || format!("side-machine-new-{ix}"),
        ))
    }

    /// A new tab in the project whose folder is `root`: what the plus of the foot opens (`open_new_tab`: the page of tiles that a Thread begins with, or a Terminal where `new_tab`
    /// says so), in the project's folder and not in that of the pane in front. The tab stands with the project's own tabs.
    pub(super) fn open_new_tab_in(&mut self, root: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        match self.config.new_tab() {
            crate::config::NewTabOpens::Thread => {
                self.beginning_a_thread(|this| this.open_page_tab_in(Some(root), window, cx));
            }
            crate::config::NewTabOpens::Terminal => {
                let program = self.terminal_program(Some(&root), cx);
                self.open_tab_with_program(Some(root), None, program, window, cx);
            }
        }
    }

    /// Scrolls the list so that the row of the tab in front is whole in it and clear of the fade at the edge it came in at (`fade::scroll_to_show`), once for each time another tab comes to the front (a
    /// click, a number, the palette, a tab opened or brought back): the places that change the tab in front are many, and the list
    /// is where all of them are seen. A list that a person scrolled away from the open row stays as it was left until the open tab
    /// changes. `front_at` is where its row stands from the top of the list and how high it is, `view` how high the window of the
    /// list is, in the sizes the sidebar is laid out in; with no such row (the eye leaves it out) nothing is moved or noted, so
    /// that it comes into view when it is listed.
    fn reveal_front_row(&self, rows: &[Row], front_at: Option<(f32, f32)>, view: f32) {
        let Some((top, height)) = front_at else { return };
        let front = rows.iter().find(|row| row.front).map(|row| row.tab);
        if self.sidebar.shown_front.replace(front) == front {
            return;
        }
        let offset = self.sidebar.scroll.offset();
        let current = crate::scale::design(f32::from(offset.y));
        if let Some(to) = fade::scroll_to_show(top + current, height, view, current) {
            self.sidebar.scroll.set_offset(point(offset.x, crate::scale::px(to)));
        }
    }

    /// Scrolls the list to the row that an arrow key picked, clear of the fade at the edge it came in at, once for each pick (a person who scrolled the list keeps it where it was left):
    /// `at` is where the row stands from the top of the list and how tall it is, `view` is how tall the list is.
    fn reveal_pick_row(&self, at: Option<(f32, f32)>, view: f32) {
        let pick = self.areas.picked_key();
        if self.areas.shown_pick.replace(pick) == pick {
            return;
        }
        let Some((top, height)) = at else { return };
        let offset = self.sidebar.scroll.offset();
        let current = crate::scale::design(f32::from(offset.y));
        if let Some(to) = fade::scroll_to_show(top + current, height, view, current) {
            self.sidebar.scroll.set_offset(point(offset.x, crate::scale::px(to)));
        }
    }

    /// Scrolls the list once so that the first past sessions are in view, when a door to the sessions (a key, the palette, the clock of the strip) asked for it
    /// (`SidebarState::reveal_past`; a press of the pointer never asks, and the list keeps its scroll). The flag is taken in every frame, so a request that no rows answered (a project
    /// with none, the switch off) is not kept for a later one. `at` is where the rows begin from the top of the list and how tall the part to show is.
    fn reveal_past(&self, at: Option<(f32, f32)>, view: f32) {
        if !self.sidebar.reveal_past.replace(false) {
            return;
        }
        let Some((top, height)) = at else { return };
        let offset = self.sidebar.scroll.offset();
        let current = crate::scale::design(f32::from(offset.y));
        if let Some(to) = fade::scroll_to_show(top + current, height, view, current) {
            self.sidebar.scroll.set_offset(point(offset.x, crate::scale::px(to)));
        }
    }

    /// The sidebar: the head over a list of the machines and their tabs, and under it the foot with the filter's funnel and the way to a new tab. It takes the
    /// left of the window from top to bottom, so that the traffic lights are on it.
    ///
    /// While a list at the left comes or goes, its column slides into or out of the window with the panes' left edge: its right edge is at the same share of its way as that edge is of its own in
    /// every frame (`Sway::column_at`: the one curve of `sway_offset`, counted from the one moment `Sway::since`). So the ground that the list has, which is what lies at the left of the first card, and
    /// its rows are one thing: no row is outside the ground, and the ground is not gone while a row shows (his A1163g). The contents used to fade on the curve turned round and slide twelve points
    /// while the column stayed whole over the panes, so the card's edge went past them. A list at the right moves none of the panes' edges, so it has no ground to go with and keeps that fade.
    pub(super) fn render_sidebar(&self, width: f32, window: &mut Window, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let bar = self.side_column(width, false, window, cx);
        // A list is in the layout in this frame or only drawn for the moment that it takes to go. The move that tells where its column is is the one of that kind: an older one of the other kind
        // (the glide was off when the list last came or went) has long been over, and the list stands where it is.
        let in_layout = self.sidebar.laid.is_some_and(|laid| laid > 0.0);
        let now = widgets::now();
        match self.sidebar.sway.filter(|sway| widgets::moves() && (sway.to > 0.0) == in_layout) {
            Some(sway) => {
                let right = self.list_at_right();
                widgets::eased(true, bar, ("sidebar-fades", sway.serial), widgets::MOTION, move |bar, done| {
                    if right {
                        // The shift is how far outside its own edge the contents are, to the right of the right edge.
                        let (clear, shift) = sidebar_look(sway.to > 0.0, done);
                        bar.opacity(clear).right(px(shift))
                    } else {
                        // The part of the column that is not in the window is to the left of the window's edge, so its right edge is where the share that is in the window puts it.
                        bar.left(px((sway.column_at(now) - 1.0) * width))
                    }
                })
            }
            None => bar.into_any_element(),
        }
    }

    /// The column of the list at `width`: the first row, the rows of the tabs with the past sessions of the project at the end of its group, the foot (the filter and the plus) and the edge
    /// that makes it wider. The list in the layout is this (`render_sidebar`, which eases it in and out); the drawer of a list that hides or was put away is the SAME column laid
    /// over the panes (`in_drawer`, his A1018): the same doors in the same places, and the same rows, the past sessions too (his A1089a). Its first button's place is the list's own hide button's:
    /// the pin that holds the drawer out where the list hides itself (`tabs_control`, his A1179a, since his A1212c a hold and no longer a write of `never`), and nothing where a hand put it away. The head has no Sessions clock: that is the strip's.
    pub(super) fn side_column(&self, width: f32, in_drawer: bool, window: &mut Window, cx: &mut Context<Self>) -> gpui_kit::Div {
        // The list is counted by what this screen holds each length to (`laid`).
        crate::scale::note_device(window.scale_factor());
        let theme = self.theme;
        let overview_open = self.overview.is_some();
        let draw_rows = bar::sidebar_rows_drawn(true, overview_open, self.gallery);
        let activity = self.sidebar.activity;
        let viewport = crate::scale::viewport(window);
        // What the list has to show of the projects' past sessions: plain rows at the end of each project's group (`card::past_rows`), as the switch `Past sessions` of the funnel's menu says,
        // is made once the groups are known (`past_blocks`). The drawer has them too (his A1089a: the sessions have no panel beside the panes in any layout): a drawer that a hand brought for them
        // stays until Escape or a press in a pane, and one that the pointer brought stays while the filter has the keyboard (`drawer_is_held`).
        // Where the search and the one menu stand in this frame (`chrome_buttons::plan`, his A858, the study `research95`: the list is ONE column, as Rex's): in this column's head and
        // foot while the list is in the layout, in the bar everywhere else. The drawer is this column laid over the panes (his A1018: «она же должна быть в футтере»), so it holds
        // them as the list does, and the bar, which lies whole beneath it, draws none of them while the drawer is drawn (`drawn_column`).
        let door_column = if in_drawer { chrome_buttons::Column::Shown } else { self.door_column(f32::from(viewport.width)) };
        // What waits for the person, counted as the Board counts it: only a column that is shown (the list in the layout, or its drawer) can carry the number by its funnel, so the other frames do not read it.
        let alerts = if door_column == chrome_buttons::Column::Shown { self.board_alerts(&self.agents(cx), cx) } else { super::overview::Alerts::default() };
        let doors = chrome_buttons::plan(chrome_buttons::Facts {
            column: door_column,
            hidden: &self.config.bar_buttons(),
            update: self.update_mark_count() > 0,
            waits: alerts.total() > 0,
        });
        // The title row of the head holds the strip's own chip of the projects where the plan puts it in this column (`Home::Chip`, his A983a; his A1283i put it in the one row, beside the button that
        // puts the list away), and the list is narrowed by what the chip says. The frames in which the list fades out keep the chip (the plan has already moved it to the bar then), so that the rows do
        // not jump while the column goes.
        let with_chip = doors.projects == chrome_buttons::Home::Chip || self.sidebar_leaving().is_some();
        // A list at the right edge is the same head seen in a mirror: the lights stay with the bar at the left, so there is no room kept for them here, and the buttons are at the right end with the
        // one that puts the list away at the window's edge. Sessions is not in it (its panel opens at the left, and its button stays in the bar), and its drawer has no first button either: the bar's
        // own, at the left, is not covered. The foot is not mirrored.
        let at_right = self.list_at_right();
        // The order of the buttons in the head and in the foot (`list_buttons`): `reversed` turns both rows round, on a list at either edge (the head of a list at the right is turned round already,
        // so for it the turn is the head as a list at the left has it).
        let turned_head = at_right != self.config.list_buttons.is_reversed();
        let head_hide = self.tabs_control_kind(in_drawer).is_some();
        let head_search = doors.search == chrome_buttons::Home::Head;
        // The three buttons of a Windows window stand over the right end of the top row (`caption.rs`): the head of a list at the right edge keeps clear of them, and a column too narrow for its
        // buttons beside them gives up its paddings before a button of its head stands under them (`head_paddings`).
        let (head_left, head_right) = if at_right {
            let buttons = design::rhythm::CONTROL * (usize::from(head_hide) + usize::from(head_search)) as f32;
            head_paddings(width, crate::caption::room(window), buttons)
        } else {
            (left_room(window.is_fullscreen(), crate::scale::factor()), HEAD_RIGHT)
        };
        // What the title row holds, and so how much room the chip of the projects has in it (`head_room`). A column that has no room for even the folder beside it (the capsule of Back and Forward
        // drawn in the usual column) gives the chip a row of its own under the title row, as every column did before his A1283i.
        let head = head_room(
            width,
            HeadHolds {
                head_left,
                head_right,
                turned: turned_head,
                hide: head_hide,
                nav: !in_drawer && !at_right && self.nav_buttons_shown(),
                search: head_search,
            },
        );
        let apart = with_chip && head.room < strip_scope::BARE_ROOM;
        self.sidebar.chip_apart.set(apart);
        // The chip says which project the list is narrowed to when it has its words, in the title row or in the row of its own: with none, the heading does (`sections_in_mode`).
        self.sidebar.chip_says_scope.set(apart || strip_scope::chip_form(head.room) == strip_scope::ChipForm::Words);
        // The Thread defers to this strip for every reported plan, including zero usage.
        let limit_lines = self.list_limit_lines();
        let limit_rows = self.list_limit_rows(&limit_lines, width, window);
        // The standing agents stand over the limits, a line `Talk to NAME` for each (`standing_strip.rs`), and take no room where the person has none.
        let standing_lines = self.standing_lines();
        // The assistants stand once, above the rows of the tabs: a heading with a plus and a row for each (`assistant_strip.rs`); where the person has none it is the heading alone, the way to make the first.
        let assistant_lines = self.assistant_lines(cx);
        // Where the window conceals the list's title row until the pointer reaches the top (`chrome` is `hover` or `hidden`, `top_room.rs`), the stack of the list begins at the window's top, with the row
        // away AND with it in: the row comes over the stack and nothing under it moves (his A1234c: a stack that went down with the row took the project's chip away from the pointer that came for it).
        // The drawer's head and a list at the right edge are not that row.
        // The rule is the window's (`chrome.applies`) and not the list's own place, so that a list that is going (drawn in the frames of its fold, when the window is already one row) keeps the stack that it had.
        let head_shown = (!in_drawer && !at_right && self.sidebar.chrome.applies() && !crate::caption::windows_window()).then(|| self.sidebar.chrome.shown());
        // The tree supplies its own top inset. Reserve only the rest, even as the title controls fade in.
        let head_h = head_shown.map_or(bar_row(), |_| {
            (super::one_surface::head_middle() - HEADING / 2.0 - list_limits::TOP).max(0.0)
        });
        let column = (f32::from(viewport.height) - head_h - FOOT - list_limits::height(limit_rows.len()) - standing_strip::height(standing_lines.len()) - if apart && head_shown.is_none() { CHIP_ROW } else { 0.0 }).max(0.0);
        self.reserve_branches(column);
        let whole = bar_row() + if apart { CHIP_ROW } else { 0.0 };
        let band = whole.max(self.chrome_zone().height) + design::XS;
        let cover = Cover { band: band - head_h, shown: if theme.glass { head_shown.unwrap_or_default() } else { 0.0 } };
        self.assistants.branches.cover.set(cover);
        self.assistants.branches.width.set(width);
        // What a carried tab would do where the pointer rests: the pill says it, and the rows show it.
        let hook = self.hook_now(cx);
        let mut says = tab_hook::Says::of(hook.as_ref());
        // A heading that is lit under a carried tab takes the drop and no row is under the pointer, so the pill says where the tab goes, as it says `Move here` over a row (b4266).
        if says.words.is_none()
            && self.sidebar.carry.is_some()
            && let Some(root) = self.sidebar.project_over.as_deref()
        {
            says.words = Some(tr_f!("Move to {name}", name = self.config.project_label(root)).into());
        }
        *self.sidebar.says.borrow_mut() = says;
        let mut looks = self.hook_looks(hook.as_ref(), cx);
        // A pane carried over the list would have a tab of its own: the list holds a gap open before the row that the tab would stand before (`pane_place.rs`).
        self.forget_pane_place();
        let gap_at = self.pane_place.list_gap();

        // The list that a plugin gives stands in the place of the rows below, where one is chosen and has answered; the window's own rows are then not built, and are all there the frame that the plugin
        // fails in (`plugin_list.rs`).
        let own_list = if draw_rows { self.plugin_list_rows(column, window, cx) } else { None };
        let own = own_list.is_some();
        let mut assistants = None;
        if !draw_rows || own {
            assistants = self.assistant_strip_with(&assistant_lines, &self.bot_tabs(&assistant_lines, cx), Some(self.bot_strip_heading(window, cx)), cx, &mut |_, _, _| None);
        }
        let list = if draw_rows && !own {
            let rows = self.sidebar_rows(cx);
            let bot_tabs = self.bot_tabs(&assistant_lines, cx);
            self.sidebar.column.set(fan::MARK);
            // With the pointer on the list the order it had when the pointer came is kept, and it is let go in the first frame after the pointer left (`hold_still`, b2855): the rows of
            // the computer in front and of every other one under its heading, each by its computer's place and its tab.
            self.sidebar.hold.follow(|| {
                let machines = self.machines.read(cx);
                // A list that is put in order by a sort holds the places that the sort gives (`list_sort`); the list of what goes on holds what each row asks.
                let sort = self.list_sort_now();
                let places = model::places_by(&rows, sort);
                let mut ranks: Vec<((usize, u64), u8)> = rows
                    .iter()
                    .enumerate()
                    .map(|(at, row)| ((machines.active, row.tab), if sort == crate::config::ListSort::Tabs { model::urgency(row) } else { model::place_rank(places[at]) }))
                    .collect();
                for (ix, chip) in machines.chips.iter().enumerate().filter(|(ix, _)| *ix != machines.active) {
                    // The rows of another computer are put in order by the same sort, each computer by the places of its own rows (`far_of`).
                    let far = machines.tabs_of(chip.name.as_ref());
                    let far_places = model::places_by(&far, sort);
                    ranks.extend(far.iter().enumerate().map(|(at, row)| {
                        ((ix, row.tab), if sort == crate::config::ListSort::Tabs { model::urgency(row) } else { model::place_rank(far_places[at]) })
                    }));
                }
                // The headings of the projects too, when the settings put the projects in an order (`project_order`): a project does not move under the pointer either.
                if self.config.project_order != crate::config::ProjectOrder::Hand && self.machine.is_none() {
                    let roots = Self::roots_of_rows(&rows);
                    let refs: Vec<&Path> = roots.iter().map(PathBuf::as_path).collect();
                    ranks.extend(refs.iter().map(|root| Self::heading_key(root)).zip(self.project_ranks(&refs)));
                }
                ranks
            });
            // Which tabs have a name that another has: those say where they are.
            let afters = self.sidebar_afters(&rows);
            let (count, front) = {
                let machines = self.machines.read(cx);
                (machines.chips.len(), machines.active)
            };
            let (mut sections, front_away, shares) = self.sidebar_sections_drawn(&rows, with_chip, cx);
            // What the list draws for each computer that is not in front: its own rows under its heading (`computers.rs`).
            let fars: Vec<Option<computers::Far>> = (0..count).map(|ix| (count > 1 && ix != front).then(|| self.far_of(ix, cx))).collect();
            // While Cmd is held the rows that a key goes to wear its number: the keys count down the list as it stands (`listed_tabs`), and with another
            // computer open every computer's rows, in the order of the headings (`listed_stops`, b900).
            let numbers: HashMap<model::Stop, u8> = if count > 1 {
                self.stop_numbers_for(
                    || {
                        let far: Vec<Vec<u64>> = fars.iter().map(|far| far.as_ref().map_or_else(Vec::new, computers::Far::drawn_tabs)).collect();
                        model::drawn_order(front, &model::top_to_bottom(&rows, &sections), &far)
                    },
                    window,
                )
            } else {
                self.tab_numbers_for(|| model::top_to_bottom(&rows, &sections), window).into_iter().map(|(place, number)| (model::Stop::Own(place), number)).collect()
            };
            // Claim verified conversations without drawing another Thread row.
            // Move complete helper families when their Project controls are not needed.
            let mut moved = std::collections::HashSet::new();
            let mut snapshot = None;
            assistants = self.assistant_strip_with(&assistant_lines, &bot_tabs, Some(self.bot_strip_heading(window, cx)), cx, &mut |claim, branch, cx| {
                let (pane, assistant, project, binding) = match claim {
                    assistant_strip::Claim::Conversation { pane, assistant, project, binding } => (pane, assistant, project, binding),
                    assistant_strip::Claim::Worker(pane) => {
                        let at = rows.iter().position(|row| row.panes == 1 && self.tabs[row.place].focused == pane)?;
                        let row = &rows[at];
                        let tab = &self.tabs[row.place];
                        if !tab.pinned && row.parent.is_none() && self.float.panes(tab) == [pane]
                            && !self.sidebar.unfurled.contains(&tab.id)
                            && !rows.iter().any(|other| other.parent.as_ref().is_some_and(|p| p.tab == row.tab))
                        {
                            moved.insert(at);
                        }
                        return Some(());
                    }
                };
                let at = rows.iter().position(|row| row.panes == 1 && self.tabs[row.place].focused == pane)?;
                let row = &rows[at];
                let tab = &self.tabs[row.place];
                if moved.contains(&at) || tab.pinned || row.parent.is_some() || row.started_by.is_some()
                    || self.panes.get(&pane)?.chat.is_none() || self.sidebar.unfurled.contains(&tab.id)
                {
                    return None;
                }
                let seen = snapshot.get_or_insert_with(|| self.assistants_seen().snapshot);
                let owner = self.tie_of_pane(pane, seen, cx)?;
                if owner.assistant != assistant || owner.project != project
                    || !conversation_rows::replaces_tab(&self.float.panes(tab), pane, owner.binding.as_ref().map(|id| id.as_str()), binding.as_deref())
                {
                    return None;
                }
                let family = sections.iter().flat_map(|section| &section.groups)
                    .find_map(|g| conversation_rows::family_at(&g.rows, &g.nest, at));
                let mut helpers: Vec<_> = family.into_iter().flatten().skip(1).map(|(i, _)| i).collect();
                // Project folds can hide finished helpers or leave them in No project.
                // Recover the full family from parent tabs, never from matching titles.
                if rows.iter().any(|other| other.parent.is_some_and(|p| p.tab == row.tab)) {
                    let places: HashMap<_, _> = rows.iter().enumerate().map(|(i, row)| (row.tab, i)).collect();
                    let parents: Vec<_> = rows.iter().map(|child| {
                        child.parent.and_then(|parent| places.get(&parent.tab).copied())
                            .filter(|&i| rows[i].machine == child.machine)
                    }).collect();
                    let family = crate::family::groups(&parents).into_iter().find(|group| group.head == at)?;
                    for kid in family.kids {
                        if !helpers.contains(&kid.at) { helpers.push(kid.at); }
                    }
                }
                // A pinned, split or expanded helper needs its full project controls.
                for &i in &helpers {
                    let child = rows.get(i)?;
                    let tab = self.tabs.get(child.place)?;
                    if moved.contains(&i) || tab.pinned || child.panes != 1 || self.float.panes(tab).len() != 1
                        || self.sidebar.unfurled.contains(&tab.id) { return None }
                }
                branch.activity(row.held);
                moved.insert(at);
                let mut running = Vec::new();
                for i in helpers {
                    let child = &rows[i];
                    let pane = self.tabs[child.place].focused;
                    if branch.tasks.contains(&pane) {
                        moved.insert(i);
                    } else if child.look == rail::Look::Done {
                        branch.completed(child.held);
                        moved.insert(i);
                    } else if model::is_going(child.look) {
                        moved.insert(i);
                        running.push(i);
                    }
                }
                for (offset, &i) in running.iter().enumerate() {
                    let child = &rows[i];
                    let nest = crate::sidebar_nest::Nest::Kid { last: offset + 1 == running.len() };
                    let parts = Parts::resting(self.side_row_shape(child, cx));
                    let number = numbers.get(&model::Stop::Own(child.place)).copied();
                    let body = self.side_row(child, parts, afters[i].as_deref(), looks.get(child.place).copied().unwrap_or_default(),
                        number, &nest, true, window, cx);
                    let key = format!("assistant-helper-{}", child.tab);
                    let handle = self.assistants.stop_of(&key, cx);
                    let place = child.place;
                    let parent = assistant.clone();
                    let row = div().id(("assistant-helper-row", child.tab)).w_full().flex_none().h(px(parts.row))
                        .when(child.front, |el| el.bg(design::picked_tab(&theme))).child(body)
                        .on_key_down(cx.listener(move |this, event: &KeyDownEvent, window, cx| {
                            if event.keystroke.key == "left" {
                                cx.stop_propagation();
                                let handle = this.assistants.stop_of(parent.as_str(), cx);
                                window.focus(&handle, cx);
                            }
                        }))
                        .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                            if matches!(event, ClickEvent::Keyboard(_)) {
                                this.select_tab_at(place, window, cx);
                            }
                        }));
                    let row = controls::key_stop(row, &handle, key.clone(), &theme);
                    branch.worker(child.look == rail::Look::Waiting, child.front, key, parts.row, row.into_any_element());
                }
                Some(())
            });
            // The same ownership that supplies split counts also hides tabs of folded bots.
            moved.extend(rows.iter().enumerate().filter_map(|(at, row)| bot_tabs.owned.contains(&row.tab).then_some(at)));
            if !moved.is_empty() {
                for section in &mut sections {
                    for group in &mut section.groups {
                        // A failed helper keeps its Project row and recovery actions.
                        let mut detached = false;
                        for (&i, nest) in group.rows.iter().zip(&mut group.nest) {
                            match nest {
                                crate::sidebar_nest::Nest::Head(_) => detached = moved.contains(&i),
                                crate::sidebar_nest::Nest::Kid { .. } if detached => *nest = crate::sidebar_nest::Nest::Alone,
                                _ => {}
                            }
                        }
                        conversation_rows::retain_project_rows(&mut group.rows, &mut group.nest, &moved);
                    }
                    section.groups.retain(|group| !group.rows.is_empty() || group.hidden > 0 || group.section.is_some());
                }
            }
            // The past sessions of each project the list has them for, and where each stands: at the end of the group of its own tabs, or after the last group of the computer when it has none
            // (`model::past_place`; only the project in front can have none). A project whose heading is folded has none drawn (`past_blocks`).
            let pasts = if draw_rows { self.past_blocks(&sections, cx) } else { Vec::new() };
            let past_places: Vec<Option<(usize, usize)>> = pasts.iter().map(|past| model::past_place(&sections, &past.root)).collect();
            if !pasts.iter().any(|past| past.front) {
                self.files.card.sessions_rows_drawn.set(0);
            }
            // Words are typed in the foot: what the list says when no tab has them is its own (`foot_filter.rs`).
            let filtering = !self.foot_text(cx).is_empty();
            // The tabs that are carried are not in the list: a hole stands where a drop would put them, and the line of a move is not drawn where the hole shows the place (`list_gap.rs`).
            let in_list = self.sidebar.scroll.bounds().contains(&window.mouse_position());
            let holes = self.list_holes(&rows, &sections, hook.as_ref(), in_list, cx);
            if let Some(holes) = &holes {
                // A clock that a script steps by hand moves only when the script ticks it, so no frame is asked for it (as in `Spring::wants_frame`).
                if holes.sliding && !widgets::step_mode() {
                    window.request_animation_frame();
                }
                if holes.covers {
                    looks.iter_mut().for_each(|look| look.line = None);
                }
            }
            // A beat that is in the air asks for the next frame, and one that waits for the next asks for a timer (`tab_bounce`).
            self.keep_beating(window, cx);
            self.keep_springing(window);
            self.keep_titles(window);

            // The moment of this frame, for the plate and for the glides of the rows (`MorphMemory::step`).
            let now = widgets::now();
            // The funnel's press fades the list in and glides no row (`MorphMemory::view_turned`).
            self.sidebar.morph.view_turned(self.sidebar.swaps);
            // What the glide of each row says of it in this frame, by its place in `rows`: the pass below that counts the list makes it and the pass that draws the rows reads it.
            let mut parts_of: Vec<Option<Parts>> = vec![None; rows.len()];
            // A list of one computer whose first group has no heading begins with a row, which keeps `HEAD_GAP` clear of the head's buttons.
            let top_gap = if count == 1 && sections.first().and_then(|section| section.groups.first()).is_some_and(|group| !group.headed) { laid(HEAD_GAP) } else { 0.0 };
            // How high the list would be if it showed every row: what the scroll is counted along.
            let mut want = LIST_END + top_gap;
            // Where the row of the tab in front stands, from the top of the list, and how high it is.
            let mut front_at: Option<(f32, f32)> = None;
            // The same for the plate under that row: the tab, and the row alone (the lines of its busy panes under it are not under the plate).
            let mut front_row: Option<(u64, Spot)> = None;
            // The same for the row that an arrow key picked (`focus_areas.rs`).
            let mut pick_at: Option<(f32, f32)> = None;
            // Where the past sessions begin, from the top of the list, and how tall the part of them that a door to the sessions brings into view is (`reveal_past`).
            let mut past_at: Option<(f32, f32)> = None;
            let picked_tab = self.areas.pick();
            let far_picked = self.areas.far_pick();
            // How many rows of this computer the count has passed: the gap that a carried pane holds open comes before the one it is at.
            let mut counted_rows = 0;
            for (machine, far) in fars.iter().enumerate() {
                // A computer that the switch `Only online` leaves out has no heading and no rows (`computers::is_left_out`).
                if count > 1 && !computers::left_out(far) {
                    want += machine_step(machine == 0);
                }
                if machine != front {
                    // The rows of a computer that is not in front stand under its heading too, and the list is as long as all of them.
                    match far {
                        // The row of this computer that an arrow key picked is one to scroll to (b900).
                        Some(far) if far_picked.is_some_and(|(computer, _)| computer == machine) => {
                            for item in far.items() {
                                let height = laid(far.height_of(&item));
                                if let (computers::FarItem::Row(at), Some((_, tab))) = (&item, far_picked)
                                    && far.tab_at(*at) == tab
                                {
                                    pick_at = Some((want - LIST_END, height));
                                }
                                want += height;
                            }
                        }
                        _ => want += far.as_ref().map_or(0.0, computers::Far::height),
                    }
                    continue;
                }
                if sections.is_empty() && front_away == 0 {
                    want += laid(NO_ROWS);
                }
                for (section_at, section) in sections.iter().enumerate() {
                    for (group_at, group) in section.groups.iter().enumerate() {
                        if group.headed {
                            want += laid(HEADING);
                        }
                        let here = group.key();
                        let narrowing = |above: Option<u64>| -> f32 {
                            let here = &here;
                            self.leaving
                                .iter()
                                .filter(move |ghost| ghost.group == *here && ghost.above == above)
                                .map(|ghost| laid(ghost_height(ghost)))
                                .sum()
                        };
                        want += narrowing(None);
                        for at in &group.rows {
                            if gap_at == Some(counted_rows) {
                                want += laid(pane_place::GAP);
                            }
                            // The hole of the tabs that are carried stands over this row, and these rows are not in the list while they are carried (`list_gap.rs`).
                            if let Some(holes) = &holes {
                                let h = laid(holes.height_at(&list_gap::HoleAt::Before(rows[*at].tab)));
                                if h > 0.0 {
                                    if holes.is_live(&list_gap::HoleAt::Before(rows[*at].tab))
                                        && let Some((tab, own)) = holes.front
                                    {
                                        front_at = Some((want - LIST_END, h));
                                        front_row = Some((tab, Spot::new(want - LIST_END, own)));
                                    }
                                    want += h;
                                }
                                if holes.is_carried(rows[*at].tab) {
                                    continue;
                                }
                            }
                            counted_rows += 1;
                            // The row and the lines of its busy panes under it are one thing to scroll to. Each is as tall as the glide of the row's form has made it in this frame (a row
                            // that is at rest is as tall as its form, `side_row_shape`).
                            let parts = self.sidebar.morph.step(rows[*at].tab, self.side_row_shape(&rows[*at], cx), model::each_of(&rows[*at]), now);
                            parts_of[*at] = Some(parts);
                            let own = parts.row;
                            let height = own + parts.each_height;
                            if rows[*at].front {
                                front_at = Some((want - LIST_END, height));
                                front_row = Some((rows[*at].tab, Spot::new(want - LIST_END, own)));
                            }
                            if Some(rows[*at].tab) == picked_tab {
                                pick_at = Some((want - LIST_END, height));
                            }
                            // A row that a fold is putting away or bringing back is as tall as the share of it that is listed now.
                            want += match shares.get(at) {
                                Some(share) => laid(height * share),
                                None => laid(own) + laid(parts.each_height),
                            };
                            want += narrowing(Some(rows[*at].tab));
                        }
                        // The hole at the end of the group.
                        if let Some(holes) = &holes {
                            let slot = list_gap::HoleAt::EndOf(here.clone());
                            let h = laid(holes.height_at(&slot));
                            if h > 0.0 {
                                if holes.is_live(&slot)
                                    && let Some((tab, own)) = holes.front
                                {
                                    front_at = Some((want - LIST_END, h));
                                    front_row = Some((tab, Spot::new(want - LIST_END, own)));
                                }
                                want += h;
                            }
                        }
                        // The past sessions of the project stand at the end of its group, as tall as their rows and the `More (N)` row make them (`PastBlock::laid_height`).
                        if let Some(at) = past_places.iter().position(|place| *place == Some((section_at, group_at))) {
                            let past = &pasts[at];
                            if past.front && past.share >= 1.0 {
                                past_at = Some((want - LIST_END, past.first_look()));
                            }
                            want += past.laid_height();
                        }
                    }
                }
                if gap_at == Some(counted_rows) {
                    want += laid(pane_place::GAP);
                }
                // A project with no group of its own in the list (all its tabs pinned or in a section of the person's) has its past sessions after the last group.
                for past in pasts.iter().zip(&past_places).filter(|(_, place)| place.is_none()).map(|(past, _)| past) {
                    past_at = Some((want - LIST_END, past.first_look()));
                    want += past.laid_height();
                }
            }

            // The one quiet line that says how many computers were left out, after the last of them.
            let left_out = computers::left_out_count(&fars);
            if left_out > 0 {
                want += laid(computers::QUIET);
            }
            // The section `Disconnected` after it: the computers that were disconnected, under their heading, at the foot of the list.
            let disconnected = self.disconnected_section(cx);
            want += laid(disconnected.height());

            // The list alone has all that the first row and the foot leave.
            let view_height = (column - self.assistants.branches.drawn.get()).max(0.0);
            self.reveal_front_row(&rows, front_at, view_height);
            self.reveal_pick_row(pick_at, view_height);
            self.reveal_past(past_at, view_height);
            let max_scroll = (want - view_height).max(0.0);
            let view_top = (-crate::scale::design(f32::from(self.sidebar.scroll.offset().y))).clamp(0.0, max_scroll);
            // The rows near an edge that more rows continue past fade (`sidebar_fade.rs`). How far the list can be scrolled is what the last frame laid out, not `max_scroll`.
            let fade = RowFade {
                edges: fade::Fade::of_scroll(&self.sidebar.scroll, view_height),
                cover, origin: self.assistants.branches.drawn.get() - view_top,
            };

            // The plate under the row in front (`model::plate`): where it is in this frame (it glides when another tab has come to the front, and goes with its row when only
            // the layout moved it), and a frame of its own for as long as it has some way to go. It lies inside what the rows fill, so that it never makes the list longer.
            let plate = self.sidebar.plate.step(front_row, now);
            if plate.is_some_and(|plate| plate.wants_frame(now)) {
                window.request_animation_frame();
            }
            // The rows that are on their way in need the frames of their fade (`glide::Arrivals`), but not on a clock that a script steps by hand.
            if widgets::moves() && !widgets::step_mode() && self.sidebar.arrivals.running(now) {
                window.request_animation_frame();
            }
            // The rows that this frame did not draw are forgotten by the glides, and the list asks for the frame after this one for as long as something in it is on its way: the rows that a fold
            // puts away or brings back are drawn at the share they have now (`shares`, `list_motion.rs`), and a row that goes from one form to another at the height its glide has now (`row_morph.rs`).
            // One ask for both, since the two are one move of the list: a row's height in a frame is what its glide says, cut to the share of its fold.
            self.sidebar.morph.sweep();
            if !widgets::step_mode() && (!shares.is_empty() || self.sidebar.morph.wants_frame()) {
                window.request_animation_frame();
            }
            let plate_at = plate.map(|plate| model::plate::within(plate.drawn(now), want - LIST_END));

            let mut list: Vec<gpui_kit::AnyElement> = Vec::new();
            // The plate is the first of the list, so that every row is drawn over it.
            list.extend(plate_at.map(|spot| self.side_plate(spot, fade.clearness(spot.top, spot.height))));
            let mut heading = 0;
            let mut y = top_gap;
            let mut spacer = top_gap;
            // Where the rows of this computer stand along the list, and the stretch of the list that is this computer's: what the pointer of a carried pane is told from (`pane_place.rs`).
            let (mut listed_rows, mut spans, mut block) = (0, Vec::new(), (0.0_f32, 0.0_f32));
            let flush_spacer = |list: &mut Vec<gpui_kit::AnyElement>, spacer: &mut f32| {
                if *spacer > 0.0 {
                    list.push(div().w_full().h(px(std::mem::take(spacer))).flex_none().into_any_element());
                }
            };
            for (machine, far) in fars.iter().enumerate() {
                // The computers are told apart only when there is more than one: with this Mac alone its name would say nothing. One that is left out is not drawn at all.
                if count > 1 && !computers::left_out(far) {
                    flush_spacer(&mut list, &mut spacer);
                    let away = if machine == front { front_away } else { far.as_ref().map_or(0, computers::Far::away) };
                    list.push(fade.wrap(y, MACHINE, self.side_machine(machine, machine == 0, away, window, cx)));
                    y += machine_step(machine == 0);
                }
                if machine != front {
                    if let Some(far) = far {
                        for item in far.items() {
                            let h = laid(far.height_of(&item));
                            if row_in_view(y, h, view_top, view_height) {
                                flush_spacer(&mut list, &mut spacer);
                                list.push(fade.wrap(y, h, self.side_far_item(machine, far, &item, &numbers, window, cx)));
                            } else {
                                spacer += h;
                            }
                            y += h;
                        }
                    }
                    continue;
                }
                if sections.is_empty() && front_away == 0 {
                    flush_spacer(&mut list, &mut spacer);
                    // Words typed in the foot that no tab has say so, and what to do (`foot_filter.rs`); with none typed it is the block of the list of what goes on.
                    let block = if filtering {
                        controls::state_block(controls::Phase::Empty, controls::Room::Panel, tr!("No tab matches"), &theme).icon(assets::SEARCH).hint(tr!("Try fewer words"))
                    } else {
                        controls::state_block(controls::Phase::Empty, controls::Room::Panel, tr!("No agent is running here"), &theme).icon(assets::BOT).hint(tr!(NO_AGENT_FILLS))
                    };
                    list.push(div().mx(px(SIDE)).child(block.named("side-empty")).into_any_element());
                    y += laid(NO_ROWS);
                }
                block.0 = y;
                for (section_at, section) in sections.iter().enumerate() {
                    for (group_at, group) in section.groups.iter().enumerate() {
                        if group.headed {
                            let h = laid(HEADING);
                            if row_in_view(y, h, view_top, view_height) {
                                flush_spacer(&mut list, &mut spacer);
                                list.push(fade.wrap(y, h, self.side_heading(group, heading, &section.machine, window, cx)));
                            } else {
                                spacer += h;
                            }
                            heading += 1;
                            y += h;
                        }
                        // A picture of a tab that was just closed stands where its row was: under the row that was above it.
                        let here = group.key();
                        let ghosts = |above: Option<u64>| {
                            let here = &here;
                            self.leaving.iter().filter(move |ghost| ghost.group == *here && ghost.above == above)
                        };
                        for ghost in ghosts(None) {
                            let h = laid(ghost_height(ghost));
                            if row_in_view(y, h, view_top, view_height) {
                                flush_spacer(&mut list, &mut spacer);
                                list.push(fade.wrap(y, h, self.side_leaving(ghost)));
                            } else {
                                spacer += h;
                            }
                            y += h;
                        }
                        for (n, at) in group.rows.iter().enumerate() {
                            // The gap that a carried pane holds open comes before the row that its tab would stand before.
                            if gap_at == Some(listed_rows) {
                                flush_spacer(&mut list, &mut spacer);
                                list.push(Self::place_gap(&theme));
                                y += laid(pane_place::GAP);
                            }
                            // The hole of the tabs that are carried stands over this row, and these rows are not in the list while they are carried (`list_gap.rs`).
                            if let Some(holes) = &holes {
                                let slot = list_gap::HoleAt::Before(rows[*at].tab);
                                let h = laid(holes.height_at(&slot));
                                if h > 0.0 {
                                    if row_in_view(y, h, view_top, view_height) {
                                        flush_spacer(&mut list, &mut spacer);
                                        list.push(self.side_hole(h, holes.is_live(&slot), cx));
                                    } else {
                                        spacer += h;
                                    }
                                    y += h;
                                }
                                if holes.is_carried(rows[*at].tab) {
                                    continue;
                                }
                            }
                            listed_rows += 1;
                            let top = y;
                            // As tall as the pass that counted the list made it in this frame (it reached every row that is listed).
                            let parts = parts_of[*at].unwrap_or_else(|| Parts::resting(self.side_row_shape(&rows[*at], cx)));
                            let height = parts.row;
                            let renaming = self.renaming.as_ref().is_some_and(|r| r.tab == rows[*at].tab);
                            if let Some(share) = shares.get(at).copied() {
                                // A row that a fold is putting away or bringing back: the row and the lines of its panes under it, whole, in a box that is `share` of their height
                                // (`list_motion.rs`), so that the rows under it come up as it is cut and go down as it grows. `whole` is as tall as the glide of the row has made it in this
                                // frame (`parts`): a row that is on its way to another form when its heading folds is cut from the height it has, so the two moves are one.
                                let under = parts.each_height;
                                let (whole, shown) = (height + under, laid((height + under) * share));
                                if row_in_view(y, shown, view_top, view_height) {
                                    flush_spacer(&mut list, &mut spacer);
                                    let look = looks.get(rows[*at].place).copied().unwrap_or_default();
                                    let number = numbers.get(&model::Stop::Own(rows[*at].place)).copied();
                                    let row = self.side_row(&rows[*at], parts, afters[*at].as_deref(), look, number, crate::sidebar_nest::nest_of(group, n), true, window, cx);
                                    let lines = (under > 0.0).then(|| self.side_each(&rows[*at], &parts, true, window, cx));
                                    // A row in motion fades at an edge as the rows at rest do, by the box that it has now.
                                    let folding = Self::side_folding(row, lines, whole, share);
                                    list.push(if renaming { folding } else { fade.wrap(top, shown, folding) });
                                } else {
                                    spacer += shown;
                                }
                                y += shown;
                            } else {
                                if renaming || row_in_view(y, height, view_top, view_height) {
                                    flush_spacer(&mut list, &mut spacer);
                                    let look = looks.get(rows[*at].place).copied().unwrap_or_default();
                                    let number = numbers.get(&model::Stop::Own(rows[*at].place)).copied();
                                    let row = self.side_row(&rows[*at], parts, afters[*at].as_deref(), look, number, crate::sidebar_nest::nest_of(group, n), true, window, cx);
                                    // The name that is being typed stays clear at an edge too: it is the one thing in the list that a person is reading.
                                    list.push(if renaming { row } else { fade.wrap(top, height, row) });
                                } else {
                                    spacer += laid(height);
                                }
                                y += laid(height);
                                // The lines of its busy panes, as one group under it.
                                let under = parts.each_height;
                                if under > 0.0 {
                                    if row_in_view(y, under, view_top, view_height) {
                                        flush_spacer(&mut list, &mut spacer);
                                        list.push(fade.wrap(y, under, self.side_each(&rows[*at], &parts, true, window, cx)));
                                    } else {
                                        spacer += laid(under);
                                    }
                                    y += laid(under);
                                }
                            }
                            spans.push((rows[*at].place, top, y));
                            for ghost in ghosts(Some(rows[*at].tab)) {
                                let h = laid(ghost_height(ghost));
                                if row_in_view(y, h, view_top, view_height) {
                                    flush_spacer(&mut list, &mut spacer);
                                    list.push(fade.wrap(y, h, self.side_leaving(ghost)));
                                } else {
                                    spacer += h;
                                }
                                y += h;
                            }
                        }
                        // The hole at the end of the group.
                        if let Some(holes) = &holes {
                            let slot = list_gap::HoleAt::EndOf(here.clone());
                            let h = laid(holes.height_at(&slot));
                            if h > 0.0 {
                                if row_in_view(y, h, view_top, view_height) {
                                    flush_spacer(&mut list, &mut spacer);
                                    list.push(self.side_hole(h, holes.is_live(&slot), cx));
                                } else {
                                    spacer += h;
                                }
                                y += h;
                            }
                        }
                        // The past sessions of the project: plain rows at the end of its group, the rows in view built and the rest a space (`side_past`). While the heading of the group folds or
                        // unfolds they are cut to the share of it that the move has now, as its tabs are (`side_folding`).
                        if let Some(at) = past_places.iter().position(|place| *place == Some((section_at, group_at))) {
                            let past = &pasts[at];
                            let shown = past.laid_height();
                            if row_in_view(y, shown, view_top, view_height) {
                                flush_spacer(&mut list, &mut spacer);
                                let block = self.side_past(past, width, y, view_height, fade.edges, window, cx);
                                list.push(if past.share < 1.0 { Self::side_folding(block, None, past.height, past.share) } else { block });
                            } else {
                                spacer += shown;
                            }
                            y += shown;
                        }
                    }
                }
                // The end of the rows: the gap that a carried pane holds open after the last of them, and where this computer's stretch of the list ends (the last computer's goes on to the foot).
                if gap_at == Some(listed_rows) {
                    flush_spacer(&mut list, &mut spacer);
                    list.push(Self::place_gap(&theme));
                    y += laid(pane_place::GAP);
                }
                // A project with no group of its own in the list has its past sessions after the last group, as the count above has them.
                for past in pasts.iter().zip(&past_places).filter(|(_, place)| place.is_none()).map(|(past, _)| past) {
                    let shown = past.laid_height();
                    if row_in_view(y, shown, view_top, view_height) {
                        flush_spacer(&mut list, &mut spacer);
                        list.push(self.side_past(past, width, y, view_height, fade.edges, window, cx));
                    } else {
                        spacer += shown;
                    }
                    y += shown;
                }
                block.1 = if machine + 1 == fars.len() { f32::INFINITY } else { y };
            }
            self.pane_place.note_rows(pane_place::Rows { rows: spans, block });
            if left_out > 0 {
                if row_in_view(y, computers::QUIET, view_top, view_height) {
                    flush_spacer(&mut list, &mut spacer);
                    list.push(self.side_left_out_note(left_out));
                } else {
                    spacer += laid(computers::QUIET);
                }
            }
            // The section `Disconnected` is a few lines at the foot: it is always drawn, after the spacer that stands for what the lines above it left out of view.
            if disconnected.height() > 0.0 {
                flush_spacer(&mut list, &mut spacer);
                list.extend(self.side_disconnected(&disconnected, cx));
            }
            flush_spacer(&mut list, &mut spacer);
            list
        } else {
            // A list that is not drawn has no pointer on it, and no hole in it.
            self.sidebar.hold.away();
            *self.sidebar.list_gap.borrow_mut() = None;
            self.pane_place.note_rows(pane_place::Rows::default());
            own_list.unwrap_or_default()
        };

        // The layout button is gone from the head (fix417, his A852; its doors are the palette, the View menu and the `tabs` setting). The filter is no choice (design36,
        // his A735 and A762): its funnel is the first button of the foot, drawn whenever the list is (the drawer of a list that hides itself has the same foot), and a
        // list that is not shown has no filter to switch, so the bar's one menu has no line for it. There is no news dot on it: the rows carry the news.
        // The funnel of the filter (`side-eye`), as Rex has it at the left of the foot row: a compact control, lit with the neutral fill
        // of the list while the list is only what the agents do (the accent is for the press, not for a state). A left press turns the filter, a right press opens the
        // menu of the order and of what the list keeps.
        let funnel = probe::named(
            header_action("side-eye", assets::FILTER, theme).on(Tone::Ground)
                .selected(activity)
                // No tip over the menu of the eye while it is open.
                .when(self.sidebar.menu.is_none(), |btn| {
                    btn.tooltip(widgets::tip(eye_words(activity), Some(eye_tip_hint()), eye_tip_key(), theme))
                })
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.toggle_activity(cx)))
                // The order of the list: `Group by` (`eye_group`). A left press is what it always was.
                .on_mouse_down(
                    MouseButton::Right,
                    cx.listener(|this, event: &MouseDownEvent, window, cx| {
                        cx.stop_propagation();
                        this.open_eye_menu(event.position, window, cx);
                    }),
                ),
            || "side-eye".to_string(),
        );
        // The order of the buttons in the head and in the foot (`list_buttons`): `reversed` turns both rows round, on a list at either edge (`turned_head`, above).
        let reversed = self.config.list_buttons.is_reversed();
        let board_count = doors.board == Some(chrome_buttons::Home::Funnel);
        // The head's buttons (`build130_tab_list_one_list`, his A1212c): the first is the ONE control of the tabs (`tabs_control`, `strip_hide.rs`), the same in the bar along the top or the foot: where the list
        // stands in the layout it puts the whole list away; where the list HIDES itself (the drawer) it is the pin that holds the drawer out and lets it go (his A1179a); and where a hand put the list away the
        // drawer has none, for the drawer is a list that is away already.
        let hide_button = self.tabs_control(in_drawer, cx);
        // The drawer's head has no panel sign (his A1085h, 2026-11-24, «зачем там показывать иконку сайдбара»; it was asked for by his A1018): the search is the one button in it but for that pin, which is no
        // sign of the panel and is there for the one list that goes again by itself. A drawer is no second sidebar and has no sign of a menu of its own either (the three-line list `tabs-list` is the bar's
        // button for a drawer that is down, and the bar keeps it). The list that a hand put away comes back by the bar's own `side-show` once the pointer has left the drawer, the palette's `Show the tab
        // list`, the View menu's `Show or Hide Tab List` or a swipe (`bring_back_the_list`). The head has no clock of the Sessions, in the list or in the drawer (his A1234d, 2026-12-03, «часы не нужны в
        // вертикальном списке»; it stood second there from his A1212a): the strip's bar keeps it, and the list's past rows are folded with their heading, opened in place by `More`, or shown by ⌥⌘S, the
        // palette and the menus. The place at the far end of the head is the search's.
        let search = (doors.search == chrome_buttons::Home::Head).then(|| self.search_button("side-search", cx).into_any_element());
        // The capsule of Back and Forward (`nav_buttons.rs`, b4145) stands in this head, after the button that puts the list away, while the list is in the layout at the left; the bar has it
        // everywhere else (a drawer is no head of its own, and a list at the right edge leaves the bar's left to the lights and the capsule).
        let nav = (!in_drawer && !at_right).then(|| self.nav_capsule(cx)).flatten();
        // The list's first row is the window's top row, the bar's: as tall as the bar in the look now (`design::top_row`). In the Glass of a Mac, where the cards have no row over them
        // (`head_row.rs`), it is the one row that the window has left, and its buttons stand on the middle of the heads of the cards: the gutter and half a head below the window's
        // top. The padding above them is what puts the middle of a row `bar_row()` tall there (the middle of a row of height `h` with `p` of padding on top is `(h + p) / 2`). A column that is going
        // keeps its padding: the heads have given up the bar's row in the first frame of the move (`bar_over_the_heads` is false then), and its buttons stood on the middle of the heads a moment ago.
        // The drawer is a list that is away, so its window is in one row and the heads ARE the row, with the window's buttons on their middle: the buttons of the drawer's head stand on that line too, the
        // line of the window's buttons and of the panes' own, and not six points above it (his A1212c: the same button in the same place whatever the choice of the row).
        let on_the_heads = self.bar_over_the_heads() || (!at_right && self.sidebar_leaving().is_some()) || (in_drawer && self.one_row(f32::from(viewport.width)));
        let top_pad = if on_the_heads { (2.0 * super::one_surface::head_middle() - bar_row()).max(0.0) } else { 0.0 };
        // The chip of the projects (his A983a, his A1283i): in the title row, in the form that the room it has holds (`strip_scope::chip_form`), its menu hung under its own left edge two points below
        // the row's buttons. Where the row has no room for even the folder (`apart`) it has a row of its own under the title row, as wide as the column leaves it.
        let chip = with_chip.then(|| {
            // The column's left edge is the window's, or `width` from the window's right edge for a list at the right.
            let left = if at_right { f32::from(viewport.width) - width } else { 0.0 };
            let control = design::rhythm::CONTROL;
            if apart {
                let hangs = strip_scope::Hang { at: gpui_kit::point(px(left + CHIP_SIDE), px(bar_row() + (CHIP_ROW + control) / 2.0 + 2.0)), room: width - 2.0 * CHIP_SIDE };
                self.scope_chip_in_list(width - 2.0 * CHIP_SIDE, hangs, &self.agents(cx), cx)
            } else {
                // The buttons stand on the middle of the row's content: `top_pad` is what puts the middle of a row `bar_row()` tall there.
                // The menu hangs from the rows' own left edge and not from the chip's: it covers the rows under it whole.
                let hangs = strip_scope::Hang { at: gpui_kit::point(px(left + CHIP_SIDE), px((bar_row() + top_pad) / 2.0 + control / 2.0 + 2.0)), room: width - 2.0 * CHIP_SIDE };
                self.scope_chip_in_list(head.room, hangs, &self.agents(cx), cx)
            }
        });
        let (chip_in_row, chip_row) = if apart {
            (None, chip.map(|chip| div().flex_none().h(px(CHIP_ROW)).px(px(CHIP_SIDE)).flex().items_center().child(chip)))
        } else {
            (chip, None)
        };
        // What stands at each end of the row, in the order it stands in from the left: Rex's first row has the button that puts the list away at the left (the drawer, which is a list that is away
        // already, has the pin of a list that hides itself there instead), the capsule of Back and Forward after it where it is drawn, the chip of the projects after that, and the search at the far end,
        // away from the button that puts the list away. A head that is turned round (`turned_head`: a list at the right edge, or the buttons in the other order) has the search and the chip at the
        // column's inner edge and the capsule and the button that puts the list away at its outer one.
        let (near, far): (Vec<gpui_kit::AnyElement>, Vec<gpui_kit::AnyElement>) = if turned_head {
            (search.into_iter().chain(chip_in_row).collect(), nav.into_iter().chain(hide_button).collect())
        } else {
            (hide_button.into_iter().chain(nav).chain(chip_in_row).collect(), search.into_iter().collect())
        };
        let cluster = |items: Vec<gpui_kit::AnyElement>| div().flex().items_center().gap(px(crate::design::rhythm::BETWEEN_THINGS)).children(items);
        let top = div()
            .relative()
            .h(px(bar_row()))
            .flex_none()
            .pt(px(top_pad))
            .pl(px(head_left))
            .pr(px(head_right))
            .flex()
            .items_center()
            .justify_between()
            // The window has no title bar of its own to drag it by: the empty part of this row does the job (under the buttons on a Mac, between them on Windows).
            .children(crate::caption::drag_under_row())
            .child(cluster(near))
            .children(crate::caption::drag_between())
            .child(cluster(far));
        // The way to a new tab, at the right of the foot row (it stood at the left until the funnel took that place, design36: Rex has its two new-tab buttons at the right).
        // A new tab that the person hid has no plus in the foot, as the strip and the capsule have none (`chrome_buttons::offered` lists it for the list too): its key and the palette's line stay.
        let plus = (!self.config.bar_buttons().has("new-tab")).then(|| probe::named(
            header_action("new-tab", assets::PLUS, theme).on(Tone::Ground)
                .when(self.sidebar.menu.is_none() && self.mark_menu.is_none(), |btn| {
                    btn.tooltip(widgets::tip(tr!("New tab"), Some(tr!("Right click: closed tabs")), tip_keys("new-tab", "\u{2318}T"), theme))
                })
                // A Thread, or a plain shell where `new_tab` says so (`agent_switch.rs`): what the key of New Tab does.
                .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.open_new_tab(window, cx)))
                // The way back for a tab that was closed, with the mouse: the list of them, to pick one from.
                .on_mouse_down(
                    MouseButton::Right,
                    cx.listener(|this, event: &MouseDownEvent, window, cx| {
                        cx.stop_propagation();
                        this.open_closed_menu(event.position, window, cx);
                    }),
                )
                // Dropped here, a tab goes to the end; the plus is lit only for a tab that is not the last already.
                .drag_over::<DraggedTab>({
                    let count = self.tabs.len();
                    move |style, carried, _, _| if carried.from + 1 < count { tab_drop::lit_for_carried(style, &theme) } else { style }
                })
                .on_drop(cx.listener(|this, carried: &DraggedTab, _, cx| {
                    let last = this.tabs.len().saturating_sub(1);
                    this.move_tab(carried.id, last, cx);
                }))
                // A pane carried here has a tab of its own, unless it is alone in its own: then nothing would happen and nothing lights. The tab stands after the last (`pane_place.rs`).
                .drag_over::<DraggedPane>({
                    let lights = self.pane_would_break_out();
                    move |style, _, _, _| if lights { tab_drop::lit_for_carried(style, &theme) } else { style }
                })
                .on_drop(cx.listener(|this, carried: &DraggedPane, window, cx| {
                    this.drop_pane_on_plus(carried.id, window, cx);
                }))
                // Folders carried from Finder open a tab for each.
                .drag_over::<ExternalPaths>(move |style, dropped, _, _| tab_drop::style_strip_drop(style, dropped, &theme))
                .on_drop(cx.listener(|this, dropped: &ExternalPaths, window, cx| {
                    cx.stop_propagation();
                    this.drop_paths_on_strip(dropped.paths(), window, cx);
                })),
            || "new-tab".to_string(),
        ));
        // The foot is one row of the list's own ground: the filter's funnel at the left and the plus at the right, in the same controls as the head.
        // The one menu stands between the funnel and the plus while the list is in the layout (`chrome_buttons::plan`, his A858: Rex's foot has its menu there); the funnel is at
        // the left end of the row and the group at the right.
        let more = (doors.more == chrome_buttons::Home::Foot).then(|| self.more_button("side-more", cx));
        // All updates share one footer button and one popover.
        let update_shown = update_notice::footer_form(self.update_rows(), width, board_count);
        let update = if doors.update == Some(chrome_buttons::Home::Foot) { self.render_update_mark(update_shown, false, window, cx) } else { None };
        // The number of what waits for the person stands by the funnel while the bar has no Board button for it to come back as (his A858, R6): the Board's door at the foot.
        let count = if board_count { self.funnel_count(alerts, window, cx) } else { None };
        let limits = self.list_limits_strip(&limit_lines, &limit_rows, width, window, cx);
        let standing = self.standing_strip(&standing_lines, cx);

        // Why the list that a plugin gives is not there, where the window's own is drawn for want of it: a strip under the rows with what to do (`plugin_list_view.rs`).
        let plugin_note = self.plugin_list_strip(cx);
        // What the buttons at the right of the foot take, with the gaps between them: what is left of the row is the room of the open field, and where that is too little for the word it says none.
        let right_widths: Vec<f32> = [
            update.as_ref().map(|_| update_notice::chip_width(self.update_mark_count(), update_shown)),
            more.as_ref().map(|_| controls::CONTROL),
            plus.as_ref().map(|_| controls::ICON_BUTTON),
        ]
        .into_iter()
        .flatten()
        .collect();
        let buttons = right_widths.iter().sum::<f32>() + crate::design::rhythm::BETWEEN_BUTTONS * right_widths.len().saturating_sub(1) as f32;
        let room = foot_filter::field_room(width, buttons, board_count);
        // In a list so narrow that the buttons would leave the open field no room for the words typed in it, they step aside while it is open (`foot_filter::takes_the_row`), and the field has
        // the room that they took.
        let steps_aside = foot_filter::takes_the_row(self.foot_wanted(window, cx), room);
        self.sidebar.foot_room.set(if steps_aside { foot_filter::field_room(width, 0.0, board_count) } else { room });
        let toolbar = div()
            .flex_none()
            .h(px(controls::CONTROL))
            .px(px(FOOT_SIDE))
            .flex()
            // `reversed` (`list_buttons`): the row is turned round and so are the two groups in it, the plus first and the funnel last.
            .when(reversed, |this| this.flex_row_reverse())
            .items_center()
            .justify_between()
            .gap(px(crate::design::rhythm::BETWEEN_BUTTONS))
            // The funnel and the number are the left end of the filter pill (`foot_filter.rs`), a pill 30 high that takes the room the buttons at the right leave while it is used.
            .child(self.foot_pill(funnel, count, window, cx))
            .when(!steps_aside, |foot| {
                foot.child(div().flex().flex_none().when(reversed, |this| this.flex_row_reverse()).items_center().gap(px(crate::design::rhythm::BETWEEN_BUTTONS)).children(update).children(more).children(plus))
            });
        let foot = div().flex_none().flex().flex_col().py(px(FOOT_PAD))
            .border_t_1().border_color(theme.card_border.opacity(0.35))
            .children(limits)
            .child(toolbar);
        let scrolling = probe::named(
            div()
                .id("side-list")
                .min_h_0()
                .flex()
                .flex_col()
                .overflow_y_scroll()
                .track_scroll(if own { &self.plugin_state.lists.scroll } else { &self.sidebar.scroll })
                .pb(px(LIST_END))
                .hover(|style| style)
                // The rows hold their places while the pointer is on the list (`hold_still`): the frame that follows takes or lets go of what is held.
                .on_hover(cx.listener(|this, on: &bool, _, cx| {
                    if this.sidebar.hold.pointer(*on) {
                        cx.notify();
                    }
                }))
                // A tab carried near the top or the foot of a list that goes on scrolls it (`sidebar_pull.rs`).
                .on_drag_move::<DraggedTab>(cx.listener(|this, event: &gpui_kit::DragMoveEvent<DraggedTab>, window, cx| this.list_pointer(event.event.position, window, cx)))
                .drag_over::<ExternalPaths>(move |style, dropped, _, _| tab_drop::style_strip_drop(style, dropped, &theme))
                .on_drop(cx.listener(|this, dropped: &ExternalPaths, window, cx| {
                    cx.stop_propagation();
                    this.drop_paths_on_strip(dropped.paths(), window, cx);
                }))
                // A pane let go off the rows (on a heading, in the room under them; the rows take it into their tabs) has a tab of its own where the gap is held open (`pane_place.rs`).
                .on_drop(cx.listener(|this, carried: &DraggedPane, window, cx| this.drop_pane_between(carried.id, window, cx)))
                // It has all that the first row and the foot leave.
                .flex_1()
                // The rows are one thing that comes in when the funnel turns the list to the other view (`list_motion.rs`).
                .child(self.side_swapped(list)),
            || "side-list".to_string(),
        );
        let edge_group = SharedString::from("side-edge");
        let edge = probe::named(
            div()
                .id("side-edge")
                .group(edge_group.clone())
                .absolute()
                .top_0()
                .bottom_0()
                // The edge that is taken is the one beside the panes: the column's right edge at the left, its left edge at the right.
                .when(at_right, |this| this.left_0())
                .when(!at_right, |this| this.right_0())
                .w(px(EDGE))
                .flex()
                .justify_center()
                .cursor_col_resize()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _: &MouseDownEvent, _, cx| {
                        this.sidebar.resizing = true;
                        cx.notify();
                    }),
                )
                .child(
                    div()
                        .w(px(2.0))
                        .h_full()
                        .shaped(Form::Round)
                        .bg(gpui_kit::transparent_black())
                        .group_hover(edge_group, |style| style.bg(design::selected(&theme, Tone::Ground))),
                ),
            || "side-edge".to_string(),
        );
        // Where the row is concealed at rest the column's first child only holds the stack's place (`head_h` tall, the same whether the row is in or not) and the row itself, with the chip of the projects
        // under it where it has a row of its own, is laid over the stack, last, over the window's top, on the window's ground so that the rows under it do not show through its buttons: it fades and
        // comes down as the window's own buttons do (`reveal::lift`), and nothing under it moves. At rest there is no row to draw and what is at the window's top is the stack.
        let (first, chip_row, over) = match head_shown {
            None => (top, chip_row, None),
            Some(shown) => {
                let over = (shown > 0.0).then(|| {
                    let mask = if theme.glass {
                        glass_veil(theme, band).opacity(shown)
                    } else {
                        let ground = Hsla { a: 1.0, ..design::fill(&theme, Tone::Ground) };
                        super::fullscreen_host::scrim(ground, band, super::chrome_scrim::FADE, false)
                            .opacity((shown * 3.0).min(1.0))
                    };
                    let row = div()
                        .absolute()
                        .top(px(crate::sidebar::reveal::lift(shown)))
                        .left_0()
                        .w_full()
                        .h(px(whole))
                        .flex()
                        .flex_col()
                        .opacity(shown)
                        .child(top)
                        .children(chip_row);
                    div().absolute().top_0().left_0().w(px(width)).h(px(whole))
                        .child(mask)
                        .child(probe::named(row, || "side-head".to_string()))
                });
                (div().flex_none().h(px(head_h)), None, over)
            }
        };
        probe::named(
            div()
                .absolute()
                .top_0()
                .when(at_right, |this| this.right_0())
                .when(!at_right, |this| this.left_0())
                .w(px(width))
                .h_full()
                .flex()
                .flex_col()
                // The list paints no fill and no line of its own, on the Glass as in Classic: it is the window's ground. On the Glass that ground is the
                // sidebar's fill, laid once under the whole window (`Workspace::render`), so the rim round the cards and the gaps between them are the
                // list's colour and there is no band of the raw glass, nor a second hairline, between the list and the first card.
                .child(first)
                .children(chip_row)
                .children(assistants)
                .child(scrolling)
                .children(plugin_note)
                .children(standing)
                .child(foot)
                .child(edge)
                .children(over),
            || "sidebar".to_string(),
        )
    }

    /// The tab in front as the bar says it, at its left, where the strip would have been: its mark, its name, and where it
    /// is; and, where the sidebar was put away for a panel, a way to the other tabs.
    pub(super) fn render_front_tab(&self, with_list: bool, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let rows = self.sidebar_rows(cx);
        let Some(row) = rows.iter().find(|row| row.front) else {
            return div().into_any_element();
        };
        let count = rows.len();
        div()
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .items_center()
            .gap(px(6.0))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    // Empty parts of the bar drag the window; so does the name of the tab.
                    .map(crate::caption::drags_the_window)
                    .child(self.side_face_small(row))
                    // The name and its folder are one line in one size (`name_and_rest`): the folder was 11.5 points beside a name of 12.5.
                    .child(super::name_and_rest::name_and_rest(
                        12.5,
                        8.0,
                        (SharedString::from(row.title.clone()), theme.text, crate::theme::medium()),
                        row.folder.clone().map(|folder| (SharedString::from(folder), theme.text_faint)),
                        ("side-front", 0),
                    )),
            )
            .when(with_list, |this| {
                this.child(probe::named(
                    controls::chip("tabs-all", count.to_string(), theme)
                        .on(Tone::Ground)
                        .chevron()
                        .tooltip(widgets::tip(tr!("All tabs"), None, None, theme))
                        .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.open_tabs(window, cx))),
                    || "tabs-all".to_string(),
                ))
            })
            .into_any_element()
    }

    /// The tile of a tab as the strip draws it, without a mark: the picture of a tab that is going.
    pub(super) fn side_face_small(&self, row: &Row) -> gpui_kit::Div {
        let theme = self.theme;
        // The card in front is the strip's (24 x 20), so the title of the picture stands where the tab's own title stood. It has no mark, so nothing is drawn at its corner.
        let place = mark::stack::front(mark::stack::STRIP);
        div().flex_none().child(mark::tile_at(place, row.tint, row.face.clone(), None, theme, row.colour, |_| div().into_any_element()))
    }

    // ---- the menu of a tab -------------------------------------------------

    /// Opens the menu of a tab where it was asked for. The keyboard goes to it, to be given back when it is closed.
    #[inline(never)]
    pub(super) fn open_tab_menu(
        &mut self,
        tab: u64,
        at: gpui_kit::Point<gpui_kit::Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(ix) = self.tabs.iter().position(|candidate| candidate.id == tab) else {
            return;
        };
        // A tab that is chosen with others has the menu of them all (`tab_group.rs`): its lines are for the group, and the ones that are for one tab are not there.
        if !self.chosen_group(tab).is_empty() {
            self.open_chosen_menu(tab, at, window, cx);
            return;
        }
        let tab_now = &self.tabs[ix];
        let items = with_mute_line(
            with_scratch_line(
                with_hook_line(
                    tab_menu_items(tab_now.pinned, tab_now.kept_with.is_some(), self.tab_group(tab_now).is_some(), self.vertical()),
                    self.hook_line_ok(tab_now.focused, cx),
                ),
                self.scratch_folder_of_tab(tab_now, cx).is_some(),
            ),
            self.muted.is(tab),
        );
        // The lines that move the tab are up and down where the tabs are in the list, left and right along the strip; a tab with no place to go that way has the line, and it is not pressed.
        let listed = self.listed_tabs(window, cx);
        let by_list = listed.is_some();
        let (back, forward) = self.tab_can_move(ix, by_list, cx);
        let unread = self.tab_unread_line(ix, cx);
        // The lines that close other tabs are not pressed where they would close none (`closes_some`), in the order that the person sees the tabs in.
        let order = listed.unwrap_or_else(|| (0..self.tabs.len()).collect());
        let pinned: Vec<bool> = self.tabs.iter().map(|tab| tab.pinned).collect();
        let (others, after) = closes_some(&order, &pinned, ix);
        let items = with_merge_line(
            unread_marks::with_unread_line(with_close_lines_set(tab_menu_lines(items, by_list, back, forward), others, after), unread),
            self.can_merge_into_front(ix),
        );
        let items = with_window_line(items, self.can_move_to_window(self.tabs[ix].focused, cx));
        let items = with_compare_line(items, self.can_compare(ix));
        let items = with_continue_line(items, self.block_of(tab).len() <= 1 && self.can_continue_in_a_project(tab, cx));
        let items = with_move_to_project_line(items, self.can_move_to_a_project(tab));
        let items = with_done_line(items, self.done_helpers_of_tab(ix, cx).iter().map(|(_, done)| done.len()).sum());
        // The colour of the tab is the mark of the pane in front of it: what is chosen now, and the line that the row of colours follows.
        let tint = self.panes.get(&tab_now.focused).and_then(|pane| pane.mark.tint);
        let colour_after = if items.iter().any(|(_, _, what, _)| *what == TabDo::Hook) { TabDo::Hook } else { TabDo::Mark };
        // The tab of a helper has the line that brings the helper beside its Manager, first of all: it is what the helper's tab is for (`bring_beside`).
        let beside = self.beside_line(tab, cx);
        // The sections of the list that the person made, for the tabs that the list shows and that are not pinned (a pinned tab stays in the pinned group): a line for each, with the one the tab is in ticked.
        let sections: Option<Vec<(String, bool)>> = (by_list && !tab_now.pinned).then(|| {
            let kept = self.list.section_of(tab);
            self.list.names().iter().map(|name| (name.clone(), kept == Some(name.as_str()))).collect()
        });
        // What pressing `Close tab` does to what runs in this tab, in a word or two at the end of its line (`close_words.rs`): nothing where nothing runs.
        let close_note = self.close_note_of_tab(ix, cx);
        // The lines that add-ons put in the menu of a row of a plugin's list, which only that list has: none where the window's own list is drawn.
        let add_ons = self.plugin_list_slots(cx).menu_lines();
        let actions = self.assistant_tab_actions(tab_now.focused, cx);
        let (theme, this) = (self.theme, cx.entity().downgrade());
        let popup = crate::controls::build_menu(window, cx, None, move |mut menu, _, _| {
            menu = menu.min_w(px(236.0));
            let mut lines: Vec<(u8, gpui_kit::component::menu::PopupMenuItem)> = Vec::new();
            if let Some(label) = beside.clone() {
                let line_this = this.clone();
                lines.push((
                    tab_menu_group(TabDo::Beside),
                    crate::controls::menu_item(move |_, _| {
                        probe::named(controls::menu_line(label.clone(), tab_menu_look(TabDo::Beside), true, theme), || "tab-menu-beside".to_string())
                    })
                    .on_click(move |_, window, cx| {
                        line_this.update(cx, |this, cx| this.tab_menu_do(TabDo::Beside, tab, window, cx)).ok();
                    }),
                ));
            }
            if let Some(item) = actions {
                lines.push((tab_menu_group(TabDo::Rename), item));
            }
            for (label, key, what, enabled) in items {
                let line_this = this.clone();
                // The list's two lines of moving have the pictures of up and down where the strip's have left and right.
                let look = match (what, by_list) {
                    (TabDo::MoveBack, true) => controls::MenuLook { icon: Some(assets::CHEVRON_UP), ..tab_menu_look(what) },
                    (TabDo::MoveForward, true) => controls::MenuLook { icon: Some(assets::CHEVRON_DOWN), ..tab_menu_look(what) },
                    (TabDo::Close, _) => controls::MenuLook { note: close_note.map(Into::into), ..tab_menu_look(what) },
                    _ => tab_menu_look(what),
                };
                lines.push((
                    tab_menu_group(what),
                    crate::controls::menu_item(move |_, _| {
                        probe::named(controls::menu_line(label, look.clone(), enabled, theme), move || format!("tab-menu-{key}"))
                    })
                    .on_click(move |_, window, cx| {
                        line_this.update(cx, |this, cx| this.tab_menu_do(what, tab, window, cx)).ok();
                    })
                    .disabled(!enabled),
                ));
                if what == colour_after {
                    let this = this.clone();
                    lines.push((tab_menu_group(what), crate::controls::menu_item(move |_, _| tab_color_row(tint, tab, this.clone(), theme)).disabled(true)));
                }
            }
            if let Some(sections) = &sections {
                lines.extend(super::list_sections::section_lines(sections, tab, this.clone(), theme).into_iter().map(|line| (TAB_MENU_SECTIONS, line)));
            }
            for add_on in add_ons {
                let line_this = this.clone();
                let key = format!("tab-menu-add-on-{}", add_on.plugin);
                let look = controls::MenuLook { icon: Some(add_on.icon), ..Default::default() };
                lines.push((
                    TAB_MENU_ADD_ONS,
                    crate::controls::menu_item(move |_, _| {
                        let key = key.clone();
                        probe::named(controls::menu_line(SharedString::from(add_on.words.clone()), look.clone(), true, theme), move || key.clone())
                    })
                    .on_click(move |_, window, cx| {
                        line_this.update(cx, |this, cx| this.tab_menu_add_on(&add_on.plugin, &add_on.command, tab, window, cx)).ok();
                    }),
                ));
            }
            controls::grouped(menu, lines)
        });
        self.show_tab_menu("tab-menu", Some(tab), at, popup, window, cx);
    }

    /// Opens the list of the tabs that were closed lately where it was asked for (a right click on a `+`, in the strip or in the
    /// sidebar): the same list the palette shows for "Reopen Closed Tab...", the latest first, and a click on a line brings that tab
    /// back. With none it says so, in a line that does nothing: a menu that does not open would look like a click that was lost.
    #[inline(never)]
    pub(super) fn open_closed_menu(&mut self, at: gpui_kit::Point<gpui_kit::Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        let home = crate::procinfo::home();
        let lines: Vec<(String, String)> = self.closed.iter().map(|closed| tabs::closed_line(closed, home.as_deref())).collect();
        let (theme, this) = (self.theme, cx.entity().downgrade());
        // The kind of tab that the plus does NOT open stands at the foot, under a hairline: the Terminal where a new tab is a Thread, and
        // the Thread where `new_tab` says `terminal` (the closed tabs stay first, so that Return still brings the latest back).
        let thread_first = self.config.new_tab() == crate::config::NewTabOpens::Thread;
        let (other, other_icon, other_keys, other_name): (SharedString, _, _, _) = if thread_first {
            (tr!("New Terminal").into(), assets::TERMINAL, keys_or("new-terminal", "\u{2325}\u{2318}T"), "closed-menu-terminal")
        } else {
            // The line says which agent the Thread starts with, the one that the rule takes (`new_thread_agent`), as the palette's row does.
            let line = match self.new_thread_agent(cx) {
                Some(agent) => tr_f!("New Thread with {agent}", agent = agent),
                None => tr!("New Thread").to_string(),
            };
            (line.into(), assets::CHAT, keys_or("new-thread", "\u{2325}\u{2318}N"), "closed-menu-thread")
        };
        // The profiles of the config (`[[profile]]`) stand under the closed tabs: a press starts a Thread of that agent with its model, effort and mode.
        let profiles = self.profile_lines();
        // The shells of this PC stand under the profiles (`shell_tab.rs`, b2507): a press opens a new tab that runs that shell. Each carries the place of its program, looked at once.
        let shells: Vec<(crate::os_shell::list::ListedShell, String)> = self
            .shells_here()
            .into_iter()
            .map(|shell| {
                let place = shell.detail();
                (shell, place)
            })
            .collect();
        let joinable = self.machine.is_none();
        let popup = crate::controls::build_menu(window, cx, Some(340.0), move |mut menu, _, _| {
            menu = menu.min_w(px(236.0));
            if lines.is_empty() {
                let none = crate::controls::menu_item(move |_, _| {
                    probe::named(controls::menu_line(tr!(NONE_CLOSED), controls::MenuLook::default(), false, theme), || "closed-menu-none".to_string())
                });
                menu = menu.item(none.disabled(true));
            }
            for (index, (title, detail)) in lines.iter().cloned().enumerate() {
                let this = this.clone();
                menu = menu.item(
                    crate::controls::menu_item(move |_, _| probe::named(closed_line(&title, &detail, theme), move || format!("closed-menu-{index}")))
                        .on_click(move |_, window, cx| {
                            this.update(cx, |this, cx| this.closed_menu_do(index, window, cx)).ok();
                        }),
                );
            }
            if !profiles.is_empty() {
                menu = menu.separator();
            }
            for (index, line) in profiles.iter().cloned().enumerate() {
                let this = this.clone();
                let (name, grey) = (line.name.clone(), line.grey);
                let item = crate::controls::menu_item(move |_, _| probe::named(closed_line(&line.name, &line.detail, theme), move || format!("closed-menu-profile-{index}")))
                    .on_click(move |_, window, cx| {
                        this.update(cx, |this, cx| this.closed_menu_profile(&name, window, cx)).ok();
                    });
                menu = menu.item(item.disabled(grey));
            }
            if !shells.is_empty() {
                menu = menu.separator();
            }
            for (index, (shell, place)) in shells.iter().cloned().enumerate() {
                let this = this.clone();
                let name = shell.name.clone();
                menu = menu.item(
                    crate::controls::menu_item(move |_, _| probe::named(closed_line(&name, &place, theme), move || format!("closed-menu-shell-{index}")))
                        .on_click(move |_, window, cx| {
                            this.update(cx, |this, cx| this.closed_menu_shell(&shell, window, cx)).ok();
                        }),
                );
            }
            let (this, view_this, join_this, assistant_this) = (this.clone(), this.clone(), this.clone(), this.clone());
            menu = menu.separator().item(
                crate::controls::menu_item(move |_, _| {
                    let look = controls::MenuLook { icon: Some(other_icon), keys: other_keys.map(Into::into), ..Default::default() };
                    probe::named(controls::menu_line(other.clone(), look, true, theme), move || other_name.to_string())
                })
                .on_click(move |_, window, cx| {
                    this.update(cx, |this, cx| this.closed_menu_other(window, cx)).ok();
                }),
            );
            // Where an assistant is made (`assistant_sheet.rs`): a named helper with a Thread of its own, for the Projects the person allows. The assistants are this Mac's, so a window of another computer has no line.
            if joinable {
                menu = menu.item(
                    crate::controls::menu_item(move |_, _| {
                        let look = controls::MenuLook { icon: Some(assets::BOT), ..Default::default() };
                        probe::named(controls::menu_line(tr!("New assistant\u{2026}"), look, true, theme), || "closed-menu-assistant".to_string())
                    })
                    .on_click(move |_, window, cx| {
                        assistant_this
                            .update(cx, |this, cx| {
                                this.close_tab_menu(window, cx);
                                // The sheet stands over the plus that was pressed (`Sheet::anchor`), not at the top of a window whose plus is at the foot.
                                this.open_assistant_sheet_at(None, Some(at), window, cx);
                            })
                            .ok();
                    }),
                );
            }
            // The sessions that run on this computer, to open the agent's own screen on one of them (`card/join.rs`, build273): a window of another computer has none to list.
            if joinable {
                menu = menu.item(
                    crate::controls::menu_item(move |_, _| {
                        let look = controls::MenuLook { icon: Some(assets::PLUG), ..Default::default() };
                        probe::named(controls::menu_line(tr!("Join a session\u{2026}"), look, true, theme), || "closed-menu-join".to_string())
                    })
                    .on_click(move |_, window, cx| {
                        join_this.update(cx, |this, cx| this.closed_menu_join(window, cx)).ok();
                    }),
                );
            }
            // The foot of every menu that opens from the strip or the list is Customize view, as the menu of a tab ends with it (`build129`, t1).
            menu.separator().item(
                crate::controls::menu_item(move |_, _| {
                    let look = controls::MenuLook { icon: Some(assets::EYE), ..Default::default() };
                    probe::named(controls::menu_line(tr!("Customize view\u{2026}"), look, true, theme), || "closed-menu-customize".to_string())
                })
                .on_click(move |_, window, cx| {
                    view_this.update(cx, |this, cx| this.closed_menu_customize(window, cx)).ok();
                }),
            )
        });
        self.show_tab_menu("closed-menu", None, at, popup, window, cx);
    }

    /// The line `Customize view` at the foot of the menu of the plus was picked: the menu goes, and Customize view opens where the menu was.
    fn closed_menu_customize(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (x, y) = self.sidebar.menu.as_ref().map(|menu| menu.at).unwrap_or_default();
        self.sidebar.menu = None;
        self.focus_current(window, cx);
        self.open_customize_view(gpui_kit::point(px(x), px(y)), window, cx);
        cx.notify();
    }

    /// Opens the menu of the eye where it was asked for (a right press on it): `Keep in the list` over the two filters of the list of what goes on
    /// (`build131_tab_list_computers_and_eye`, t2), and under them `Group by` over the two ways the list can be put in order, the one in force of
    /// each ticked (`eye_group`, `build129` t4). A line writes its key and the menu goes; the `Group by` line in force writes nothing.
    #[inline(never)]
    pub(super) fn open_eye_menu(&mut self, at: gpui_kit::Point<gpui_kit::Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        let (theme, this, now) = (self.theme, cx.entity().downgrade(), self.config.eye_group);
        let (idle, each, past) = (self.config.activity_idle, self.config.activity_each_process, self.sidebar.past);
        let shows_archived = self.files.card.show_archived;
        let archived = (past && (shows_archived || self.archived_in_list(cx) > 0)).then_some(shows_archived);
        let sort_now = self.config.list_sort;
        let board_keys = crate::keymap::live::hint("show-all-tabs");
        // The block `Computers` is there once a computer over ssh is open: This Mac alone has nothing to filter.
        let computers = computers::computer_lines(&self.remote_computer_names(cx), &self.config.computers_shown, self.config.computers_only_online);
        let popup = crate::controls::build_menu(window, cx, None, move |mut menu, _, _| {
            menu = menu.min_w(px(200.0));
            // The Board first, with its picture and its keys: the funnel carries its count while something waits, and the way to it is a line here at all times.
            menu = menu.item({
                let this = this.clone();
                crate::controls::menu_item(move |_, _| {
                    let look = controls::MenuLook { icon: Some(assets::KANBAN), keys: board_keys.map(Into::into), ..Default::default() };
                    probe::named(controls::menu_line(tr!(EYE_BOARD.1), look, true, theme), || EYE_BOARD.0.to_string())
                })
                .on_click(move |_, window, cx| {
                    this.update(cx, |this, cx| this.eye_menu_board(window, cx)).ok();
                })
            });
            menu = menu.separator();
            menu = menu.item(
                crate::controls::menu_item(move |_, _| probe::named(super::popover_kit::caption(tr!("Keep in the list"), theme), || "eye-menu-keep-heading".to_string())).disabled(true),
            );
            for line in keep_lines(idle, each, past, archived) {
                let this = this.clone();
                menu = menu.item(
                    crate::controls::menu_item(move |_, _| probe::named(keep_row(line, theme), move || line.key.to_string())).on_click(move |_, window, cx| {
                        this.update(cx, |this, cx| this.eye_menu_keep(line.keep, window, cx)).ok();
                    }),
                );
            }
            menu = menu.separator();
            menu = menu.item(
                crate::controls::menu_item(move |_, _| probe::named(super::popover_kit::caption(tr!("Group by"), theme), || "eye-menu-heading".to_string())).disabled(true),
            );
            for line in eye_menu_lines(now) {
                let this = this.clone();
                menu = menu.item(
                    crate::controls::menu_item(move |_, _| {
                        let look = controls::MenuLook { icon: Some(if line.ticked { assets::CHECK } else { assets::BLANK }), ..Default::default() };
                        probe::named(controls::menu_line(line.label, look, true, theme), move || line.key.to_string())
                    })
                    .on_click(move |_, window, cx| {
                        this.update(cx, |this, cx| this.eye_menu_do(line.group, window, cx)).ok();
                    }),
                );
            }
            menu = menu.separator();
            menu = menu.item(
                crate::controls::menu_item(move |_, _| probe::named(super::popover_kit::caption(tr!("Sort by"), theme), || "eye-menu-sort-heading".to_string())).disabled(true),
            );
            for line in sort_menu_lines(sort_now) {
                let this = this.clone();
                menu = menu.item(
                    crate::controls::menu_item(move |_, _| {
                        let look = controls::MenuLook { icon: Some(if line.ticked { assets::CHECK } else { assets::BLANK }), ..Default::default() };
                        probe::named(controls::menu_line(line.label, look, true, theme), move || line.key.to_string())
                    })
                    .on_click(move |_, window, cx| {
                        this.update(cx, |this, cx| this.eye_menu_sort(line.sort, window, cx)).ok();
                    }),
                );
            }
            // Which computers the list names (`computers_shown`, `computers_only_online`): all of them, the ones that are online, and the ones that are ticked.
            if !computers.is_empty() {
                menu = menu.separator();
                menu = menu.item(
                    crate::controls::menu_item(move |_, _| probe::named(super::popover_kit::caption(tr!("Computers"), theme), || "eye-menu-computers-heading".to_string())).disabled(true),
                );
                for line in computers.iter().cloned() {
                    let this = this.clone();
                    let (key, label, ticked, press) = (line.key, SharedString::from(line.label), line.ticked, line.press);
                    menu = menu.item(
                        crate::controls::menu_item(move |_, _| {
                            let look = controls::MenuLook { icon: Some(if ticked { assets::CHECK } else { assets::BLANK }), ..Default::default() };
                            let key = key.clone();
                            probe::named(controls::menu_line(label.clone(), look, true, theme), move || key)
                        })
                        .on_click(move |_, window, cx| {
                            let press = press.clone();
                            this.update(cx, |this, cx| this.eye_menu_computer(press, window, cx)).ok();
                        }),
                    );
                }
            }
            menu
        });
        self.show_tab_menu("eye-menu", None, at, popup, window, cx);
    }

    /// A line of the block `Computers` of the menu of the eye was picked: the menu goes, and what the line writes is asked of the shell (`computers::computer_picks`): the list of
    /// the ticked computers, the switch `Only online`, or both put back by `All computers`.
    fn eye_menu_computer(&mut self, press: computers::ComputerPress, window: &mut Window, cx: &mut Context<Self>) {
        self.sidebar.menu = None;
        self.focus_current(window, cx);
        let names = self.remote_computer_names(cx);
        for pick in computers::computer_picks(&press, &names, &self.config.computers_shown, self.config.computers_only_online) {
            cx.emit(WorkspaceEvent::Setting(pick));
        }
        cx.notify();
    }

    /// The Board's line of the funnel's menu was picked: the menu goes and the Board opens (or goes, when it was open: the same press as the bar's button and the key).
    fn eye_menu_board(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.sidebar.menu = None;
        self.focus_current(window, cx);
        self.toggle_overview(window, cx);
        cx.notify();
    }

    /// A line of `Keep in the list` was picked: the menu goes, and the filter is flipped by the setter that its command has (`toggle_activity_idle`,
    /// `toggle_each_process`), which asks the shell to write the key.
    fn eye_menu_keep(&mut self, keep: Keep, window: &mut Window, cx: &mut Context<Self>) {
        self.sidebar.menu = None;
        self.focus_current(window, cx);
        match keep {
            Keep::Idle => self.toggle_activity_idle(cx),
            Keep::Each => self.toggle_each_process(cx),
            Keep::Past => self.toggle_past_sessions(cx),
            Keep::Archived => self.toggle_show_archived(cx),
        }
        cx.notify();
    }

    /// A line of the menu of the eye was picked: the menu goes, and the key is written unless the line is the one in force already.
    fn eye_menu_do(&mut self, group: crate::config::EyeGroup, window: &mut Window, cx: &mut Context<Self>) {
        self.sidebar.menu = None;
        self.focus_current(window, cx);
        self.group_activity(group, cx);
        cx.notify();
    }

    /// The list of what goes on is put in this order (`eye_group`), by a line of the menu of the eye or a row of the palette: the key is written unless the order is the one in force already.
    pub(super) fn group_activity(&mut self, group: crate::config::EyeGroup, cx: &mut Context<Self>) {
        if group != self.config.eye_group {
            cx.emit(WorkspaceEvent::Setting(Pick::EyeGroup(group)));
        }
    }

    /// A line of `Sort by` in the menu of the eye was picked: the menu goes, and the key is written unless the line is the one in force already. The order that a held list kept is let go,
    /// so that the list is in the new order as soon as the key is read (`hold_still`).
    fn eye_menu_sort(&mut self, sort: crate::config::ListSort, window: &mut Window, cx: &mut Context<Self>) {
        self.sidebar.menu = None;
        self.focus_current(window, cx);
        if sort != self.config.list_sort {
            self.sidebar.hold.away();
            cx.emit(WorkspaceEvent::Setting(Pick::ListSort(sort)));
        }
        cx.notify();
    }

    /// A profile of the menu of the plus was picked: the menu goes, and a Thread of its agent opens with its model, effort and mode.
    fn closed_menu_profile(&mut self, name: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.sidebar.menu = None;
        self.focus_current(window, cx);
        self.open_profile_tab(name, window, cx);
        cx.notify();
    }

    /// A shell of the menu of the plus was picked: the menu goes, and a new tab opens that runs it (`shell_tab.rs`).
    fn closed_menu_shell(&mut self, shell: &crate::os_shell::list::ListedShell, window: &mut Window, cx: &mut Context<Self>) {
        self.sidebar.menu = None;
        self.focus_current(window, cx);
        self.open_shell_tab(shell, window, cx);
        cx.notify();
    }

    /// The line `Join a session` of the menu of the plus was picked: the menu goes, and the list of the sessions that run opens (`card/join.rs`).
    fn closed_menu_join(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.sidebar.menu = None;
        self.focus_current(window, cx);
        self.open_join(window, cx);
        cx.notify();
    }

    /// The line at the foot of the menu of the plus was picked: the menu goes, and the kind of tab that the plus does not open opens.
    fn closed_menu_other(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.sidebar.menu = None;
        self.focus_current(window, cx);
        match self.config.new_tab() {
            crate::config::NewTabOpens::Thread => self.new_terminal_tab(window, cx),
            crate::config::NewTabOpens::Terminal => self.new_chat(window, cx),
        }
        cx.notify();
    }

    /// Puts a menu that was made in the place of the menu of a tab: the keyboard goes to it, to be given back when it is closed, and
    /// no other menu of the window stays open beside it.
    pub(super) fn show_tab_menu(
        &mut self,
        layer: &'static str,
        tab: Option<u64>,
        at: gpui_kit::Point<gpui_kit::Pixels>,
        popup: Entity<PopupMenu>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.remember_menu_return_focus(window, cx);
        let let_go = cx.subscribe_in(&popup, window, |this, _, _: &DismissEvent, window, cx| this.close_tab_menu(window, cx));
        let focus = popup.focus_handle(cx);
        Self::focus_popup_menu_first_item(&focus, window, cx);
        self.sidebar.menu_focus = Some(focus);
        // A menu asked for in the row of a bar that stands at the foot rises from there (`menu_stands`).
        let (at, rises) = self.menu_stands(at, window);
        self.sidebar.menu = Some(TabMenu { tab, layer, at: (f32::from(at.x), f32::from(at.y)), rises, popup, field: None, _let_go: let_go });
        self.pane_menu = None;
        self.files_menu = None;
        self.mark_menu = None;
        cx.notify();
    }

    /// A line of the list of the closed tabs was picked: the menu goes, and the tab comes back.
    fn closed_menu_do(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.sidebar.menu = None;
        self.focus_current(window, cx);
        self.reopen_closed_tab(index, window, cx);
        cx.notify();
    }

    pub(super) fn close_tab_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.sidebar.menu.take().is_some() {
            self.restore_menu_return_focus(window, cx);
            cx.notify();
        }
    }

    /// A colour was picked in the menu of a tab (`None` is the swatch of none): the pane that names the tab (`naming_pane`, whose mark its row wears: the pane in front
    /// unless that is a page beside a Thread or a Terminal) is marked with it, as the mark menu does, and the menu closes. The colour that is picked again is the agent's own.
    pub(super) fn set_tab_color(&mut self, tab: u64, tint: Option<usize>, window: &mut Window, cx: &mut Context<Self>) {
        self.sidebar.menu = None;
        self.focus_current(window, cx);
        let Some(pane) = self.tabs.iter().find(|candidate| candidate.id == tab).map(|tab| self.naming_pane(tab)) else {
            return;
        };
        let now = self.panes.get(&pane).map(|pane| pane.mark).unwrap_or_default();
        let tint = if tint.is_some() && now.tint == tint { None } else { tint };
        self.set_mark(pane, now.with_tint(tint), cx);
        cx.notify();
    }

    /// Does what was picked in the menu of a tab, and closes the menu.
    fn tab_menu_do(&mut self, what: TabDo, tab: u64, window: &mut Window, cx: &mut Context<Self>) {
        let asked = self.sidebar.menu.as_ref().map(|menu| menu.at);
        let asked_at = asked.map(|at| at.0);
        self.sidebar.menu = None;
        self.focus_current(window, cx);
        let Some(ix) = self.tabs.iter().position(|candidate| candidate.id == tab) else {
            return;
        };
        match what {
            TabDo::Rename => self.start_rename(ix, window, cx),
            TabDo::Mark => {
                let pane = self.tabs[ix].focused;
                // Beside the list in the sidebar; where the menu itself was asked for in the strip.
                let window_width = f32::from(crate::scale::viewport(window).width);
                let at = match asked_at {
                    Some(x) if !self.vertical() => crate::scale::design(x),
                    // Beside a list at the right (`tabs_side`) it stands to the LEFT of the list: the menu's left is 24 short of `at`, and 8 points clear of it.
                    _ if self.list_at_right() => window_width - self.list_width(window_width) - rail_menus::MARK_MENU_WIDTH + 16.0,
                    // The drawer of a hidden list is the list there (`list_width`: the column's width, or the drawer's).
                    _ => self.list_width(window_width) + 24.0,
                };
                self.open_mark_menu(pane, at, window, cx);
            }
            TabDo::Pin => self.set_pinned(tab, true, cx),
            TabDo::Unpin => self.set_pinned(tab, false, cx),
            TabDo::Mute => self.set_tab_muted(tab, true, cx),
            TabDo::Unmute => self.set_tab_muted(tab, false, cx),
            TabDo::LetGo => self.set_kept_with(tab, None, cx),
            TabDo::Fold => {
                if let Some(root) = self.tab_root_at(ix) {
                    self.fold_project(&root, window, cx);
                }
            }
            TabDo::Hook => {
                let pane = self.tabs[ix].focused;
                self.hook_pick(pane, window, cx);
            }
            TabDo::Close => self.request_close_tab(ix, window, cx),
            TabDo::CloseOthers => self.close_tabs_but(tab, false, window, cx),
            TabDo::CloseAfter => self.close_tabs_but(tab, true, window, cx),
            TabDo::Beside => {
                if let Some((helper, _)) = self.helper_of_tab(ix) {
                    self.bring_beside(helper, window, cx);
                }
            }
            TabDo::MoveBack => self.move_tab_by(ix, -1, window, cx),
            TabDo::MoveForward => self.move_tab_by(ix, 1, window, cx),
            TabDo::TurnIntoProject => self.turn_into_project(tab, cx),
            TabDo::MergeIntoFront => self.merge_tab_into_front(tab, window, cx),
            TabDo::MoveToWindow => {
                let pane = self.tabs[ix].focused;
                self.move_pane_to_window(pane, window, cx);
            }
            TabDo::CloseDone => {
                for (manager, done) in self.done_helpers_of_tab(ix, cx) {
                    self.close_done_helpers(manager, &done, window, cx);
                }
            }
            TabDo::MarkUnread => self.mark_tab_unread(ix, cx),
            TabDo::MarkRead => self.mark_tab_read(ix, cx),
            TabDo::MoveToProject => self.open_move_to_project(tab, window, cx),
            TabDo::ContinueInProject => self.begin_continue_in_project(tab, window, cx),
            // A line of the menu of several chosen tabs only (`tab_group.rs`): the menu of one tab never offers it.
            TabDo::Reply => {}
            TabDo::CompareWith => self.open_compare_for_tab(tab, window, cx),
        }
        cx.notify();
    }

    /// Whether the tab at `ix` has a place to go back (left, or up) and forward (right, or down): inside its group of the list when the tabs are in the list (`by_list`), where the row beside
    /// it is the one it changes places with, and along the strip otherwise, where a pinned tab stays among the pinned and one that is not among the rest.
    pub(super) fn tab_can_move(&self, ix: usize, by_list: bool, cx: &gpui_kit::App) -> (bool, bool) {
        if by_list && (self.list_sort_now() != crate::config::ListSort::Tabs || self.plugin_list_stands(cx)) {
            // A list that a sort puts in order, or that a plugin does, has no place of a tab to move to: the order is where each stands.
            (false, false)
        } else if by_list {
            (self.row_beside(ix, -1, cx).is_some(), self.row_beside(ix, 1, cx).is_some())
        } else {
            let pinned: Vec<bool> = self.tabs.iter().map(|tab| tab.pinned).collect();
            (tabs::can_step(&pinned, ix, -1), tabs::can_step(&pinned, ix, 1))
        }
    }

    /// The tab at `ix` goes a place back (`step` -1: left, or up) or forward (1) where the menu's line was pressed, as the keys of `Move tab left` and `Move tab up` move the tab in front: a row of the
    /// list changes places with the row beside it (`swap_tabs`), a chip of the strip with the chip beside it (`move_tab`). The tab that was in front stays in front, and where there is no place
    /// to go nothing moves (the line is not pressed there).
    pub(super) fn move_tab_by(&mut self, ix: usize, step: isize, window: &Window, cx: &mut Context<Self>) {
        if self.listed_tabs(window, cx).is_some() {
            if let Some(with) = self.row_beside(ix, step, cx) {
                self.swap_tabs(ix, with, cx);
            }
        } else if let (Some(to), Some(id)) = (ix.checked_add_signed(step), self.tabs.get(ix).map(|tab| tab.id)) {
            self.move_tab(id, to, cx);
        }
    }

    /// The menu of a tab, open where it was asked for.
    #[inline(never)]
    pub(super) fn render_tab_menu(&self, menu: &TabMenu, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let this = cx.entity();
        let away: widgets::MenuDismiss = Rc::new(move |window, cx| {
            this.update(cx, |this, cx| this.close_tab_menu(window, cx));
        });
        controls::popup_layer_from(menu.layer, &menu.popup, menu.at, menu.rises.unwrap_or(gpui_kit::Anchor::TopLeft), away)
    }

    /// Takes the keyboard out of the menu when it is not there any more, and drops what the tabs that are gone had.
    pub(super) fn keep_sidebar_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        probe::forget_named("tab-card");
        probe::forget_exact("tab-hover-thumb");
        probe::forget_named("tooltip");
        // A tab that was carried is let go of when the drag is over, whichever way it ended.
        if self.sidebar.carry.as_ref().is_some_and(|carry| carry.dragging) && !cx.has_active_drag() {
            self.sidebar.carry = None;
        }
        // The same for a project that was carried by its heading: no heading stays lit.
        if self.sidebar.project_over.is_some() && !cx.has_active_drag() {
            self.sidebar.project_over = None;
        }
        // The line of the menu of a tab that opened the list of the Managers, and the list was closed with none picked.
        if self.pick.is_none() && self.sidebar.asked.is_some_and(|asked| asked.manager.is_none()) {
            self.sidebar.asked = None;
        }
        if self.sidebar.menu.as_ref().is_some_and(|menu| menu.tab.is_some_and(|id| !self.tabs.iter().any(|tab| tab.id == id))) {
            self.sidebar.menu = None;
        }
        if self.sidebar.menu.is_none() && self.sidebar.menu_focus.as_ref().is_some_and(|focus| focus.is_focused(window)) {
            self.focus_current(window, cx);
        }
    }

    // ---- for a scripted run --------------------------------------------------

    /// What the sidebar says, as text: how it is, and each machine with its groups and rows.
    pub(super) fn describe_sidebar(&self, cx: &gpui_kit::App) -> String {
        // A window with the tabs along the top says nothing of it, but of what its strip says for tabs of one name, and where the strip stands when that is not the top in the bar's row or when it hides (`strip_bottom.rs`).
        if !self.vertical() {
            return self.describe_strip() + &self.describe_strip_words(cx);
        }
        let rows = self.sidebar_rows(cx);
        let mut out = format!(
            "sidebar: {:.0} wide{}{}, {} unread\n",
            self.list_chosen().unwrap_or(model::WIDTH),
            // Said only for the right, so that a list at the left reads as it always did.
            if self.tabs_side() == TabsSide::Right { " at the right" } else { "" },
            if self.sidebar.activity { ", activity" } else { "" },
            model::unread(&rows)
        );
        // A list that a sort puts in order says which, for a script that reads the order (`list_sort`); the list in the order of the tabs says nothing.
        if self.list_sort_now() != crate::config::ListSort::Tabs {
            out.push_str(&format!("  sort: {}\n", self.list_sort_now().word()));
        }
        // A list that hides itself, or that a hand put away, says whether its drawer is up and what brought it, for a script that waits for it (`sidebar_hide.rs`).
        if self.drawer_on() {
            out.push_str(&format!("  {}\n", self.describe_hiding()));
        }
        // The top buttons that show only under the pointer say whether the window hides them now and whether the pill is up (`chrome_pill.rs`); nothing is said for `always`.
        if let Some(line) = self.describe_chrome() {
            out.push_str(&format!("  {line}\n"));
        }
        // How far the list is scrolled and how far it can be, as the last frame left it: whether the open row was brought into view.
        out.push_str(&format!(
            "  list: scrolled {:.0} of {:.0}\n",
            // From zero, so that a list at its top says 0 and not the -0 of a negated zero.
            0.0 - crate::scale::design(f32::from(self.sidebar.scroll.offset().y)),
            crate::scale::design(f32::from(self.sidebar.scroll.max_offset().y)),
        ));
        // Which edges of the list fade (`sidebar_fade.rs`): nothing is said of a list that fades nowhere.
        if let Some(edges) = self.describe_fade() {
            out.push_str(&format!("  list fades: {edges}\n"));
        }
        // The past sessions of the list: how many rows stand in it and whether the switch of the funnel's menu has them.
        out.push_str(&self.describe_past(cx));
        let afters = self.sidebar_afters(&rows);
        let machines = self.machines.read(cx);
        let (sections, front_away) = self.sidebar_sections_counted(&rows, self.list_narrowed_now(), cx);
        for (ix, chip) in machines.chips.iter().enumerate() {
            let front = ix == machines.active;
            let name = if chip.is_remote() { chip.name.to_string() } else { self.this_mac_label() };
            // A heading that is folded says how many rows it put away, and a computer whose link dropped says its rows are veiled; with one computer
            // there is no heading to fold and neither is ever said.
            let far = (!front).then(|| self.far_of(ix, cx));
            let folded = match &far {
                Some(far) => far.folded().then(|| far.away()),
                None => (machines.chips.len() > 1 && machines.is_folded(chip.name.as_ref())).then_some(front_away),
            };
            out.push_str(&format!(
                "  machine {name}{}{}{}\n",
                if front { " (front)" } else { "" },
                folded.map(|away| if away > 0 { format!(" [folded, {away} away]") } else { " [folded]".to_string() }).unwrap_or_default(),
                if far.as_ref().is_some_and(|far| far.veiled()) { " [veiled]" } else { "" },
            ));
            // Only a picture that was chosen is said, in a line of its own under the computer's (a line that ends in a newline is no text of the window): a computer with none is as it was.
            if chip.is_remote() && crate::computer_looks::icon_of(&self.config.computer_icons, chip.name.as_ref()).is_some() {
                out.push_str(&format!("    picture {}\n", self.heading_picture(chip.name.as_ref(), true)));
            }
            if let Some(far) = &far {
                out.push_str(&far.describe());
            }
            // What the heading says of how the computer stands, in a line of its own after the computer's rows (a line that ends in a newline is no text of the window): nothing for a computer that is well.
            // It stands last so that the lines that other pins read straight after the computer's own (`quiet:`, `left out`, its first row) are where they were.
            if let Some(says) = says::says(chip.is_remote(), chip.status, machines.is_quiet(chip.name.as_ref()), machines.told_of(chip.name.as_ref()).as_deref()) {
                out.push_str(&if says.explains {
                    format!("    says {} [{:?}, shows why]\n", says.words, says.ink)
                } else {
                    format!("    says {} [{:?}]\n", says.words, says.ink)
                });
            }
            if !front {
                continue;
            }
            for section in &sections {
                for group in &section.groups {
                    if group.headed {
                        let locked = group.project.as_deref().is_some_and(|root| self.is_project_locked(root));
                        // A folded project says how many of its tabs are put away; the rows under it are the ones that stayed.
                        let folded = match (group.folded, group.hidden) {
                            (false, _) => String::new(),
                            (true, 0) => " [folded]".to_string(),
                            (true, away) => format!(" [folded, {away} away]"),
                        };
                        // A section of the person's own says so with its first word, where a project says `heading`.
                        let word = if group.section.is_some() { "section" } else { "heading" };
                        out.push_str(&format!("    {word} {}{}{}\n", group.name, if locked { " [locked]" } else { "" }, folded));
                    }
                    for (n, at) in group.rows.iter().enumerate() {
                        let row = &rows[*at];
                        // What a row says after its title when another has that title.
                        let after = afters[*at].as_deref().map(|place| format!(" | after: {place}")).unwrap_or_default();
                        out.push_str(&format!(
                            "      row {} tab {}: {} | {} | {}{}{}{}{}{}\n",
                            row.place,
                            row.tab,
                            row.title,
                            row.second,
                            row.look.word(),
                            row.held.map(|secs| format!(" | {}", crate::elapsed::span(secs))).unwrap_or_default(),
                            if row.unread { " | unread" } else { "" },
                            if row.front { " | picked" } else { "" },
                            after,
                            super::nest_rows::nest_words(crate::sidebar_nest::nest_of(group, n)),
                        ));
                    }
                }
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_menu_of_a_tab_offers_the_pin_and_the_project_line_that_fit() {
        let keys = |pinned, kept, in_project| -> Vec<&'static str> {
            tab_menu_items(pinned, kept, in_project, false).into_iter().map(|(_, key, _)| key).collect()
        };
        // Mended to the new fact (fix417, his A852, rule 8): the menu ends with the three lines of closing; the line `Customize view...` that build127 put under a hairline
        // after them is gone (the View menu and the palette open it).
        let tail = ["close", "close-others", "close-after"];
        let with = |head: &[&'static str]| -> Vec<&'static str> { head.iter().chain(tail.iter()).copied().collect() };
        // A tab can be pinned. Mended to the new fact (his A949c, rule 8): the line `Keep with project` is gone from the menu, so a tab of a project has the pin and the fold.
        assert_eq!(keys(false, false, true), with(&["rename", "mark", "pin", "fold"]));
        // Pinned, it can be unpinned; kept with a project, let go of it, even when its shell is in none.
        assert_eq!(keys(true, true, true), with(&["rename", "mark", "unpin", "let-go", "fold"]));
        assert_eq!(keys(false, true, false), with(&["rename", "mark", "pin", "let-go"]));
        // No project, nothing to keep it with; the pin is there all the same.
        assert_eq!(keys(false, false, false), with(&["rename", "mark", "pin"]));
        // The words say which way "after" goes, and that closing a pinned tab asks.
        let words = |pinned, vertical| -> Vec<&'static str> {
            tab_menu_items(pinned, false, false, vertical).into_iter().map(|(label, _, _)| label).collect()
        };
        assert_eq!(words(false, true).last(), Some(&"Close tabs below"));
        assert_eq!(words(false, false).last(), Some(&"Close tabs to the right"), "no Customize view line at the foot");
        assert!(!words(false, false).iter().any(|label| label.starts_with("Customize")));
        assert!(words(true, false).contains(&"Close pinned tab\u{2026}"));
        assert!(words(false, false).contains(&"Close tab"));
    }

    /// His A949c («не понял что за кнопка keep with project»): a tab of a project has no line in its menu that sets the link to the project, whichever way the list stands and
    /// whether the tab is pinned; a tab that is already kept keeps the line that lets it go.
    #[test]
    fn a_tab_of_a_project_has_no_line_that_sets_the_link_and_a_kept_one_can_be_let_go() {
        for (pinned, vertical) in [(false, false), (false, true), (true, false), (true, true)] {
            let lines = tab_menu_items(pinned, false, true, vertical);
            assert!(lines.iter().all(|(label, key, _)| *key != "keep" && !label.starts_with("Keep")), "{lines:?}");
            let kept = tab_menu_items(pinned, true, true, vertical);
            assert!(kept.iter().any(|(label, key, what)| (*label, *key, *what) == ("Let go of project", "let-go", TabDo::LetGo)), "{kept:?}");
        }
    }

    #[test]
    fn no_line_of_the_menu_of_a_tab_is_in_the_red_of_what_throws_something_away() {
        let mut seen = Vec::new();
        for (pinned, kept, in_project, vertical) in (0..16).map(|bits| (bits & 1 != 0, bits & 2 != 0, bits & 4 != 0, bits & 8 != 0)) {
            for (label, key, what) in tab_menu_items(pinned, kept, in_project, vertical) {
                let look = tab_menu_look(what);
                assert!(!look.destructive, "{label} is in red");
                assert_eq!(look.icon, Some(tab_menu_icon(what)), "{label}");
                // Only the line that closes this tab and the one that renames it say the keys that do the same (t4: Rename tab has Shift-Cmd-R since).
                // Mended to the new fact (b3822): Close tab's key is Option-Command-W, and Shift-Command-W is Close window's.
                let keys = match what {
                    TabDo::Close => Some("\u{2325}\u{2318}W"),
                    TabDo::Rename => Some("\u{21e7}\u{2318}R"),
                    _ => None,
                };
                assert_eq!(look.keys.as_deref(), keys, "{label}");
                if !seen.contains(&key) {
                    seen.push(key);
                }
            }
        }
        // The three lines of closing are among what was looked at, in the same colours as the others.
        for closing in ["close", "close-others", "close-after"] {
            assert!(seen.contains(&closing), "{closing}");
        }
    }

    #[test]
    fn panes_slide_from_where_they_stood_to_where_they_are_laid_out() {
        // A sidebar of 240 comes: the panes were 240 to the left of where they end, and the slide ends with no offset.
        assert_eq!(sway_offset(0.0, 240.0, 0.0), -240.0);
        assert_eq!(sway_offset(0.0, 240.0, 1.0), 0.0);
        // One that goes: the panes were 240 to the right of where they end.
        assert_eq!(sway_offset(240.0, 0.0, 0.0), 240.0);
        assert_eq!(sway_offset(240.0, 0.0, 1.0), 0.0);
        // It never goes back, either way. Mended to the new fact (his A1044a-b, rule 8): it was at the middle of its way at the middle of the time (slow at both ends); it is on the list's one
        // curve now (`design::motion::SIDEBAR`), quick at first, so most of its way is done by the middle of the time.
        let half = crate::design::motion::SIDEBAR.curve.at(0.5);
        assert!(half > 0.85, "{half}");
        for (from, to) in [(0.0, 240.0), (240.0, 0.0)] {
            let mut last = f32::MAX;
            for step in 0..=40 {
                let off = sway_offset(from, to, step as f32 / 40.0).abs();
                assert!(off <= last, "{from} to {to} at {step}");
                last = off;
            }
            assert!((sway_offset(from, to, 0.5).abs() - 240.0 * (1.0 - half)).abs() < 1e-3);
        }
    }

    /// The column of a list at the left and the panes' left edge are at the same share of their ways at every step (his A1163g): the one curve, counted from the one moment, for a list that comes
    /// or goes from rest and for one that cuts a move short, whatever the places at the two ends are (the panes begin the gutter from the window's edge where no list is, and after the panel of
    /// the Sessions where one is open). The rows of the column are never past the ground that the list has because of this, which the window test reads.
    #[test]
    fn the_column_and_the_panes_edge_are_at_the_same_share_of_their_ways_at_every_step() {
        // (the width the list goes to, how much of the column was in the window, where the panes' edge was and where it ends)
        for (to, column_from, edge_from, edge_to) in [(0.0, 1.0, 260.0, 8.0), (260.0, 0.0, 8.0, 260.0), (0.0, 0.4, 150.0, 8.0), (260.0, 0.7, 120.0, 260.0), (0.0, 1.0, 560.0, 300.0)] {
            let since = Instant::now();
            let sway = Sway { from: 260.0 - to, to, edge_from, edge_to, glides: true, column_from, serial: 1, since };
            let end = if to > 0.0 { 1.0 } else { 0.0 };
            assert_eq!(sway.column_at(since), column_from, "the column begins where the frame before drew it");
            assert_eq!(sway.column_at(since + widgets::MOTION), end, "and ends where the list is");
            for step in 0..=20 {
                let done = step as f32 / 20.0;
                let now = since + Duration::from_secs_f32(widgets::MOTION.as_secs_f32() * done);
                let column = (sway.column_at(now) - column_from) / (end - column_from);
                let edge = 1.0 - sway_offset(edge_from, edge_to, done) / (edge_from - edge_to);
                assert!((column - edge).abs() < 1e-3, "{edge_from} to {edge_to} at {done}: the column has done {column} of its way and the panes' edge {edge}");
            }
        }
    }

}

// Every computer's tabs under its own heading (`build131_tab_list_computers_and_eye`, b754).
#[path = "sidebar_computers.rs"]
mod computers;

// What a computer's heading says of how it stands, in words, and what its popover says under them (`b5232`).
#[path = "sidebar_computer_says.rs"]
pub(in crate::workspace) mod says;

// The rows near an edge that more rows continue past fade out (b3349); `past_rows.rs` and `session_rows.rs` read the same fade for the past rows.
#[path = "sidebar_fade.rs"]
pub(in crate::workspace) mod fade;

#[cfg(all(test, feature = "offscreen"))]
#[path = "sidebar_computers_tests.rs"]
pub(in crate::workspace) mod computers_tests;

#[cfg(test)]
#[path = "sidebar_ink_tests.rs"]
mod ink_tests;

#[cfg(all(test, feature = "offscreen"))]
#[path = "sidebar_machine_tests.rs"]
mod machine_tests;

// What a computer's heading says and what a press on its words opens, and the New tab of an empty computer's line (`b5232`, `b5213`).
#[cfg(all(test, feature = "offscreen"))]
#[path = "sidebar_computer_says_tests.rs"]
mod says_tests;

#[cfg(test)]
#[path = "sidebar_perf_tests.rs"]
mod perf_tests;

// How the paddings of the head of a column at the right edge give way to the buttons of a Windows window (`head_paddings`).
#[cfg(test)]
#[path = "sidebar_head_paddings_tests.rs"]
mod head_paddings_tests;

// The line under the empty list of the activity mode, and the room that the list counts for it (`build134_rex_small_words`, row 14).
#[cfg(test)]
#[path = "sidebar_empty_words_tests.rs"]
mod empty_words_tests;

// The plate that glides under the rows to the tab in front: where it stands, that a pick sends it to the new row and a change of layout does not (`build289_vertical_list_glide`).
#[cfg(all(test, feature = "offscreen"))]
#[path = "sidebar_plate_tests.rs"]
mod plate_tests;

// Where the marks of the list stand: the plate under the tab in front and the rings of the keyboard are on their row, and nothing lies on the edge of the column.
#[cfg(all(test, feature = "offscreen"))]
#[path = "sidebar_marks_tests.rs"]
mod marks_tests;

// The fade at the edges of the list of tabs (b3349): which edges fade, how clear a row is, and what a window draws of it.
#[cfg(all(test, feature = "offscreen"))]
#[path = "sidebar_fade_tests.rs"]
mod fade_tests;

// What `sidebar_text_size` does to the rows (b3485): a title is as big as the file says, the system's where it says none, and a row keeps its height.
#[cfg(all(test, feature = "offscreen"))]
#[path = "sidebar_text_tests.rs"]
mod text_tests;

// The card of what the agents do, that the eye of the tabs along the top opens (b3344): its place, its pull off the bar, and the rows it draws.
#[path = "sidebar_activity.rs"]
mod activity_card;

#[cfg(all(test, feature = "offscreen"))]
#[path = "sidebar_activity_tests.rs"]
mod activity_tests;

// When a row's card may show: not while a tab is carried (b4494).
#[cfg(test)]
#[path = "sidebar_card_drag_tests.rs"]
mod card_drag_tests;
