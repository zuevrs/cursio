//! One row at the top while the list of the tabs is not beside the panes (`build149_one_row_chrome`, the owner's A570: «в рексе если табы вертикальные - есть кнопка скрыть
//! и тогда шапки вообще нет»; and his A1156a, the same wish for a list that hides itself at the edge: «переключился из горизонталки в вертикальные табы - а все равно все в шапке
//! остается»). With the tabs in a list at the side and the list put away by a hand or hiding by the setting (`list_put_away`, the one answer) the window had two rows over the panes: the bar
//! (44 points that held almost nothing) and the heads of the panes. Now the bar is not drawn: the heads are the one row, and the cards begin the gutter of 8 (`design::GLASS_GUTTER`) below the window's top
//! edge, as they keep it at the left, the right and the bottom (the owner's A592, «криво окно лежит внутри приложения»: the gutter and a card's corner (`Form::Card`, 10) make the
//! system window's own corner of 18, so the four outer corners of a card are concentric with it; since design34 this is so in the Classic as in the Glass), and the head of the pane
//! at the top left wears what the bar had first: the room of the window's buttons, the door of the list (`list_door`: the way back for a list that a hand put away, the drawer for one that
//! hides) and Sessions. What else the bar held
//! stays reachable: the search, a new tab and the files have their keys and lines in the menus, the folder and the branch are in the head's words, and the lines of
//! the bar's one menu (Sessions, the automations, the usage and limits, the computers, the settings, and the buttons that the calm set or the person hid) and the list of
//! notices are the menu of a button of its own in that first head, `bar-more` (`Window menu`, before the head's own buttons), and no line of the pane's is in it: the `...` of every
//! head is the pane's menu, the first one too (his A949k: one sign, one menu), and the right button on a head opens the same (design59, his A886, «иначе дикий
//! перегруз»). Tabs along the top, a window under 480 points (which has no list to put away), and a window of Windows (its bar is its caption) keep the
//! bar's row over the cards; a list that is shown has no row of the bar on a Mac (its buttons stand over the heads, `head_row.rs`), so the cards' top does not move when the list goes.
//!
//! The same top is what a window has whose WHOLE bar stands at the foot (`strip_at = "bottom"`, his A1163a, `strip_bottom.rs`): the bar's row is the last row of the window, so the top has no row of the bar,
//! and the head of the first pane wears the room of the window's buttons and nothing else (`OneRow::bare`: no door of the list, no plus, no window menu and no Files door, the bar at the foot holds all of
//! them), as the head of a window that is in one row wears them where they are the pill's (`OneRow::hover`).

use super::bar_menu::{MoreDo, MoreLine, more_lines};
use super::menus::{LineDo, MenuLine, pictured};
use super::pane_view::HeaderMenuDo;
use super::*;
use crate::keymap::live::tip_keys;
use crate::sidebar::reveal::LightsSize;
use crate::{chrome_buttons, design};

/// What one frame decided about a window in one row (`Workspace::note_one_row`): written when the window is laid out, read by what draws the heads and by the menu of
/// the first one. None while the bar is drawn.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct OneRow {
    /// The pane whose head is first in the row, the one at the top left: its `bar-more` is the door to the menu of the bar's lines and of the list of notices.
    pub first: Option<PaneId>,
    /// The panes whose heads stand in the top row: the free part of their line takes the window by, as the free part of the bar did.
    pub top: Vec<PaneId>,
    /// The pane whose head is last in the row, the one at the window's right end: its cross is the Board's while the Board is in front (`board_closes_here`).
    pub last: Option<PaneId>,
    /// How far from the left edge of the first head the first control of the corner stands: clear of the window's buttons, clear of the pill where they come only as a pill
    /// (`hover`), or the head's own padding where there are none (full screen).
    pub pad: f32,
    /// The window's buttons stand at the left of the row (not in full screen), so that the room they take is a place to take the window by. Not while they are the pill's.
    pub lights: bool,
    /// The window's buttons, the way back for the list and Sessions are not drawn in the head at rest: they are the pill's, which comes with the pointer (`chrome_pill.rs`,
    /// `chrome = "hover"`). The head of the first card draws none of them, and still keeps the place where the pill comes empty (`pad`, fix390).
    pub hover: bool,
    /// The bar is not gone but at the window's foot (`bar_at_foot`): the corner is the room of the window's buttons and no more. Its buttons, the window's menu and the door to Files and Changes are the bar's, drawn at
    /// the foot, and the names of the bar's controls are the bar's own (they are not let go of).
    pub bare: bool,
    /// The panel of Files and Changes is open at the left of the panes (the list is at the right, `files_edge`): its head is the first card at the left and wears the corner, and the head of the
    /// first pane does not (`corner_of_files`, `corner_of_pane`). The first pane still carries the window's lines.
    pub files_corner: bool,
    /// The first head draws the button of the window's menu in this frame (`window_door_is_drawn`): not while the list has its edge and nothing in the menu is live.
    pub door: bool,
}

/// What the corner of the row is made of, for the card that wears it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Corner {
    pub pad: f32,
    pub lights: bool,
}

/// What the window keeps of the one row between frames.
pub(super) struct OneRowState {
    pub(super) frame: std::cell::RefCell<Option<OneRow>>,
    /// How far from the window's top edge the middle of the row is that the window's buttons were last centred in, in REAL points (the system does not scale them): the
    /// bar's, until the first time they are moved. It is the place and not the row's height that is remembered, so that a switch between the bar and one row moves them,
    /// and in real points so that a change of the interface scale, which moves the middle with the same design points, moves them too (`put_the_lights`, b1010).
    pub(super) lights: Cell<f32>,
    /// How thick the capsule was that the window's buttons were last centred in, in real points (the pill's `CAPSULE` is taken for real points, as it always was): the pill's until the bar along the top,
    /// which lays its pieces in capsules, gives them the capsule of its own row (`lights_capsule`), which is thicker, so they stand further in. Told with the middle (`put_the_lights`), as both are where they stand.
    pub(super) lights_thick: Cell<f32>,
    /// How big the system draws the window's buttons, read from the window once (`read_the_lights`): none until it has been, and for a window that cannot say.
    pub(super) lights_size: Cell<Option<LightsSize>>,
    /// The heads that stand in the bar's row this frame while the list is at the left (`head_row.rs`): None while every head is inside its card.
    pub(super) head_row: std::cell::RefCell<Option<super::head_row::HeadRow>>,
    /// Where the bar's own buttons began at the right of the row in the last frame that painted them, in design points from the window's left edge: the heads stop short of it.
    /// Shared with the mark in the bar that measures it (`head_row::Workspace::group_marker`).
    pub(super) measured: std::rc::Rc<Cell<f32>>,
    /// The place that the heads of this frame were laid to: the measured one, or until there is one the estimate of the bar's slots.
    pub(super) group_left: Cell<f32>,
    /// The pointer is on the strip of the head that the bar's buttons lie over (`head_row::Workspace::head_sensor`): those buttons come with that head, as the head's own do (his A949f).
    pub(super) head_pointed: Cell<bool>,
    /// How the room of the corner gets to where the list's move leaves it (`RoomEase`).
    pub(super) room: RoomEase,
}

impl OneRowState {
    /// Whether the window's buttons are not known to stand at `real` (real points from the window's top): after `forget_the_lights` that is always so.
    pub(super) fn lights_need_placing(&self, real: f32, thick: f32) -> bool {
        // `near` is named so that a NaN (after `forget_the_lights`) stays "not near": a negated comparison would be the same and clippy refuses it.
        let near = (self.lights.get() - real).abs() < 0.01 && (self.lights_thick.get() - thick).abs() < 0.01;
        !near
    }

    /// The system has laid the buttons out again, so where they stand is not what was last told to it: the next `put_the_lights` tells it once more.
    pub(super) fn forget_the_lights(&self) {
        self.lights.set(f32::NAN);
    }

    /// What the window's buttons measure: the system's own size once it has been read, and until then the usual one that the window's first placing (`app.rs`) was made for.
    pub(super) fn lights_size(&self) -> LightsSize {
        self.lights_size.get().unwrap_or(LightsSize::USUAL)
    }

    /// Asks the window how big the system draws its buttons, once. The first placing was made before the window existed, for the usual size, so when the real one is read the place
    /// they were last given is forgotten and the same frame's `put_the_lights` gives it again for the size they have. A window that cannot say (the test platform, a window of another
    /// system) is asked again at the next frame and keeps the usual size, which costs a failed lookup.
    pub(super) fn read_the_lights(&self, window: &Window) {
        #[cfg(target_os = "macos")]
        if self.lights_size.get().is_none()
            && let Some(size) = crate::macos::lights_size(window)
        {
            self.lights_size.set(Some(size));
            self.forget_the_lights();
        }
        #[cfg(not(target_os = "macos"))]
        let _ = window;
    }
}

impl Default for OneRowState {
    fn default() -> Self {
        // The window's buttons are first where the window put them, in the comfortable bar's row (`app.rs`): a compact look moves them in the first frame. In REAL points
        // (b1010: `lights` is what the system was told, and the system does not scale).
        OneRowState {
            frame: Default::default(),
            lights: Cell::new(crate::scale::lens(BAR_HEIGHT / 2.0)),
            lights_thick: Cell::new(crate::sidebar::reveal::CAPSULE),
            lights_size: Cell::new(None),
            head_row: Default::default(),
            measured: Default::default(),
            group_left: Default::default(),
            head_pointed: Default::default(),
            room: Default::default(),
        }
    }
}

/// How much room the head that can wear the corner keeps at its left: the first pane's.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Room {
    pub pane: f32,
}

impl Room {
    /// Where the room is when `by` of the way from this one to `end` is done.
    fn toward(self, end: Room, by: f32) -> Room {
        Room { pane: self.pane + (end.pane - self.pane) * by }
    }
}

/// The ease that runs: when it began, and the room that the heads wore in the frame before it.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Run {
    since: std::time::Instant,
    from: Room,
}

/// Who wore the corner when it was last worn: the first pane, if the head of that pane was first in the row, or the panel of Files and Changes at the left of the panes (`OneRow::files_corner`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Wearer {
    pub first: Option<PaneId>,
    pub files: bool,
}

/// How the room of the corner gets from what the head had to what it has, when the list goes away or comes back (`fix461`, his A979h: «когда раскрываешь или скрываешь левый сайдбар -
/// постоянно название открытого окна скачет по дурацки и попадает под иконки светофора и сайдбара»).
///
/// The cards are laid out where the move ENDS from its first frame and drawn where they were, sliding to it for `widgets::MOTION` (`sidebar::sway_offset`). The room of the corner was the
/// end's too from that first frame, with the buttons that come after it, so the name was drawn 140 points from where its card was drawn and jumped there; and in the way back the head
/// had no corner at all, so the name stood where a bare head puts it, under the window's buttons, for four frames. The room is now carried over the same time and the same curve
/// (`widgets::list_way`) from the room the head had to the one it has, begun in the frame in which the list came or went (the frame that begins the slide, `follow_sidebar`), and in the way back
/// the head keeps the room of the corner while it eases out (`Workspace::corner_of_pane`) and nothing else of it. While it is on its way no button is drawn: the room they take is in it, and
/// they come when it is whole. Where motion is off none of this runs and the room is what it always was.
#[derive(Default)]
pub(super) struct RoomEase {
    /// Whether the list had a width in the frame before: the same test as the one that begins the slide.
    listed: Cell<Option<bool>>,
    /// Whether the frame before was in one row.
    corner: Cell<bool>,
    /// What the frame before drew of the room: the corner's whole room (its padding and its buttons) or the heads' own.
    drawn: Cell<Room>,
    /// The ease that runs, if one does.
    run: Cell<Option<Run>>,
    /// Who wore the corner in the last frame that had one.
    wearer: Cell<Wearer>,
}

impl RoomEase {
    /// The room of this frame, and whether it is still on its way. `whole` is the corner's whole room (its padding and the buttons after it) as the frame asks it and `own` is what the
    /// heads keep where there is no corner; `listed` is whether the list has a width now, and `one_row` whether the window is in one row.
    pub(super) fn wear(&self, listed: bool, one_row: bool, whole: Room, own: Room, now: std::time::Instant, moves: bool) -> (Room, bool) {
        let went = self.listed.replace(Some(listed)).is_some_and(|before| before != listed);
        let was = self.corner.replace(one_row);
        if !moves {
            self.run.set(None);
        } else if went && was != one_row {
            self.run.set(Some(Run { since: now, from: self.drawn.get() }));
        }
        let end = if one_row { whole } else { own };
        let (room, on_its_way) = match self.run.get() {
            Some(Run { since, from }) => {
                let done = now.saturating_duration_since(since).as_secs_f32() / crate::widgets::MOTION.as_secs_f32();
                if done >= 1.0 {
                    self.run.set(None);
                    (end, false)
                } else {
                    (from.toward(end, crate::widgets::list_way(done)), true)
                }
            }
            None => (end, false),
        };
        self.drawn.set(room);
        (room, on_its_way)
    }

    /// Whether the room is on its way: no button of the corner is drawn then.
    pub(super) fn easing(&self) -> bool {
        self.run.get().is_some()
    }

    /// Who wears the corner while its room eases out after the list came back, and the room they wear: none when there is no ease, or when the window is in one row (the frame has the corner then).
    fn ghost(&self) -> Option<(Wearer, Room)> {
        (!self.corner.get() && self.run.get().is_some()).then(|| (self.wearer.get(), self.drawn.get()))
    }

    /// A frame with no panes to make a row of (a window with nothing in it): nothing that came or went before it is eased after it.
    fn forget(&self) {
        self.listed.set(None);
        self.corner.set(false);
        self.run.set(None);
    }
}
/// The pane's own border (`border_1`, one real point): the head stands inside it, so the first control of the corner is one point further from the window's edge
/// than the card's margin says.
pub(super) const PANE_EDGE: f32 = 1.0;

/// How far from the left edge of its head the first control of the corner stands: clear of the window's buttons, so that it is where the bar's first control stood
/// (the bar's own room, less the `margin` that the card has at the left, which is the gutter of 8 (`one_surface.rs`), and
/// the border `edge` that the head stands inside), or the head's own padding `own` in full screen, where there are none.
pub(super) fn corner_padding(fullscreen: bool, scale: f32, own: f32, margin: f32, edge: f32) -> f32 {
    // One row is a window of a Mac's or a Linux's (`one_row_allowed`), whose buttons are at the left: the room is theirs.
    if fullscreen { own } else { (left_room_for(false, false, scale) - margin - edge / scale).max(own) }
}

/// Whether a window of this system may be drawn in one row. A Windows window may not: its bar is its caption (`caption.rs`, `build199_win_one_row_native`), the three buttons stand
/// at the right end of it, and a window with no bar would have them over the head of the pane at the top right, with nothing to keep that head clear. The list that is put away
/// leaves the bar there, with the way back for the list first in it.
pub(super) fn one_row_allowed(windows: bool) -> bool {
    !windows
}

/// What the corner takes from a head's room for its own words: the room of the window's buttons beyond the head's padding, and each button (a disc of a plate, `rhythm::PLATE_DISC`,
/// where the corner draws them bare as where the pill holds them) with the gap after it.
pub(super) fn corner_room(pad: f32, head_left: f32, buttons: usize, gap: f32) -> f32 {
    (pad - head_left).max(0.0) + buttons as f32 * (design::rhythm::PLATE_DISC + gap)
}

/// What the button of the window's menu takes from the right group of the head that carries it (`pane_view`: `bar-more`): the button and the gap after it.
pub(super) const DOOR_ROOM: f32 = controls::ICON_BUTTON + design::rhythm::BETWEEN_BUTTONS;

/// What the door to Files and Changes takes from the right group of the first head that draws it (`files_door`): the button and the gap after it, as the window's door takes.
pub(super) const FILES_DOOR_ROOM: f32 = DOOR_ROOM;

/// A window control after Close starts a separate group.
pub(super) const END_DOOR_ROOM: f32 = controls::ICON_BUTTON + design::rhythm::BETWEEN_GROUPS;

fn last_top_pane(panes: &[(PaneId, Rect)], top: f32) -> Option<PaneId> {
    panes.iter().filter(|(_, rect)| rect.y <= top + 0.5)
        .max_by(|a, b| a.1.right().total_cmp(&b.1.right())).map(|(id, _)| *id)
}

/// Whether the first head of a window in one row, `room` wide once the corner has taken its own, has room for the door to Files and Changes beside the window's door (`DOOR_ROOM`) and still
/// keeps what a head cannot do without (`head_row::HEAD_LEAST`: its mark, a name, the `...` and the cross). The door is the first sign to give way: a head that is narrower than that
/// has the window's door, its name and its own buttons, and the line `Files and changes` in the window's menu (`one_row_away`) is the door.
pub(super) fn files_door_fits(room: f32) -> bool {
    room - DOOR_ROOM - FILES_DOOR_ROOM >= super::head_row::HEAD_LEAST
}

/// A concealed bar and a Thread header can be revealed independently. Give
/// Files to the rightmost header for the entire fade, including local hover.
fn files_in_overlay_head(row: &super::head_row::HeadRow) -> Option<PaneId> {
    if !row.over || row.dock.is_some() {
        return None;
    }
    let (id, rect) = row.top.iter().max_by(|a, b| a.1.right().total_cmp(&b.1.right()))?;
    (rect.w >= super::head_row::HEAD_LEAST + END_DOOR_ROOM).then_some(*id)
}

/// How wide the card of the first head must be for that head to hold what it cannot do without: the corner's room (`corner_room`), the head's own least
/// (`pane_view::head_least`: the tile, the `...` and the close button), the window's menu's button (`DOOR_ROOM`) and the card's border at each side. A card narrower than this has the
/// close button of its head standing outside it (the layout hunt's R04), so the panels beside the panes leave the first card this much (`files_panel::Least`).
pub(super) fn corner_head_least(pad: f32, buttons: usize) -> f32 {
    let head = design::pane_head();
    corner_room(pad, head.left, buttons, head.gap) + super::pane_view::head_least() + DOOR_ROOM + 2.0 * PANE_EDGE
}

/// Whether the first head of a window in one row draws the button of the window's menu. A list that has its edge (a hand put it away, or it hides) is brought by the pointer, by the corner's door, by
/// `⌥⌘S` and by the palette, and the foot of its drawer holds this same menu; what the menu keeps for such a window (the automations, the usage and limits, the computers, the settings, and a
/// button that a person hid) is held by the palette and the keys too, so a button that is always there for them is a second door to rooms that are not asked for. The button comes back for as long as a
/// line of the menu is live (`Workspace::window_menu_is_live`). A window with no list to bring (Zen) has no foot to hold the menu, so it keeps the button.
pub(super) fn window_door_is_drawn(list_has_an_edge: bool, live: bool) -> bool {
    !list_has_an_edge || live
}

/// The line of the bar's one menu as a line of a pane's menu: the same words, picture and keys. Every line of that menu can be used in any window since fix417 (a new task
/// was the one that was greyed on another computer, and has no line there now).
fn window_line(line: MoreLine) -> MenuLine {
    MenuLine {
        enabled: line.enabled,
        checked: line.checked,
        ..MenuLine::new(line.label, line.key, line.keys.unwrap_or(""), LineDo::Bar(line.what)).with_icon(line.icon)
    }
}

/// The list of notices as a line of the window's menu: the words and the picture that the pane's menu gives it
/// (`pane_view::header_menu_rows`), with the count of the problems that nobody has looked at.
fn notices_line(unseen: usize) -> MenuLine {
    pictured(MenuLine::new(notices_list::menu_words(unseen), "notices", "", LineDo::Head(HeaderMenuDo::Notices)))
}

/// The line of the window's menu that opens the list of what has a newer version, `count` things: the update mark has no bar to stand in a window in one row, so the first head's menu
/// holds it (the head's door wears a quiet dot while one waits, `Workspace::window_door_dot`), and the list stands in the foot of the list's drawer as it does of the list in the layout. The
/// count is in the words as the notices' is.
fn updates_line(count: usize) -> MenuLine {
    let label = if count > 1 { format!("{} ({count})", tr!("Updates available")) } else { tr!("Updates available").to_string() };
    MenuLine::new(label, "update-mark", "", LineDo::Bar(MoreDo::Updates)).with_icon(assets::ARROW_DOWN)
}

/// The window's menu as the groups of a menu of a pane: the lines of the bar's one menu with a hairline where that menu has one, and the list of notices at the end of the group
/// that stands before the settings (what the window has no button for, and what happened in it).
fn window_groups(lines: Vec<MoreLine>, notices: MenuLine) -> Vec<Vec<MenuLine>> {
    let mut groups: Vec<Vec<MenuLine>> = Vec::new();
    for line in lines {
        if line.rule || groups.is_empty() {
            groups.push(Vec::new());
        }
        if let Some(group) = groups.last_mut() {
            group.push(window_line(line));
        }
    }
    match groups.len() {
        0 => groups.push(vec![notices]),
        len => groups[len.saturating_sub(2)].push(notices),
    }
    groups
}

impl Workspace {
    /// Whether the window is drawn in one row now: the tabs are in a list at the side and the list is not in the layout (`list_put_away`: put away by a hand or hiding at the edge; a
    /// window under 480 points and a window of Windows have their own ways; at the right edge as at the left).
    pub(super) fn one_row(&self, window_width: f32) -> bool {
        // Zen mode is drawn in one row whatever the tabs are (`zen.rs`): the bar is not drawn and the head of the pane wears the corner.
        one_row_allowed(crate::caption::windows_window()) && (self.zen_on() || self.list_put_away(window_width))
    }

    /// Where the cards (the panes and the panels beside them) begin from the top: under the bar, or, where the window has no row over its cards (`one_surface.rs`: the heads are the
    /// row in one row, or the bar's buttons stand over the heads, `bar_over_the_heads`), the one gutter of 8 under the window's top edge, as the cards keep it at the other three sides.
    /// That is every window, in either style, with the list at the left, and a Mac's with the list not in the layout (put away by a hand or hiding, `list_put_away`). A window of Windows never has one
    /// row (`one_row_allowed`): with its list put away it keeps its bar's row, which holds the three buttons of its caption, and its cards begin under it. A window whose bar stands at the foot
    /// has none over its cards either (`bar_at_foot`).
    pub(super) fn cards_top(&self, window_width: f32) -> f32 {
        if self.one_row(window_width) || self.bar_goes_over_the_heads(window_width) || self.bar_is_a_host() || self.bar_at_foot() {
            design::GLASS_GUTTER
        } else {
            self.bar_height()
        }
    }

    /// Whether the Board's close stands in the top row of this window: the Board is in front and the heads are the row, so the Board's own line would be a second row with a second cross a few
    /// points off the pane's (b4485). Not while the card of Files and Changes is open: its head stands at the window's right end with a cross of its own, and the Board keeps its line's. Nor
    /// where `pane_head` is `hidden`: a head that asks nothing is not drawn then (`pane_head_shows.rs`), and a cross in it would be no cross at all, so the Board has its line's. Nor where the row is
    /// away at rest (`top_row_concealed`): its heads are not drawn and do not come while the Board covers the window, and the Board lies from the window's top edge (`board_top`) with its line's cross.
    pub(super) fn board_close_in_the_row(&self) -> bool {
        self.overview.is_some()
            && !self.files.open
            && self.config.pane_head != crate::config::PaneHeadShows::Hidden
            && !self.top_row_concealed()
            && self.last_head_of_the_row().is_some()
    }

    /// Whether the cross of the head of this pane is the Board's: the head at the right end of the row, while `board_close_in_the_row`. It is in the place of the pane's own cross, the one
    /// last button of a head, so a window has one cross at its right end and one x in a column.
    pub(super) fn board_closes_here(&self, id: PaneId) -> bool {
        self.board_close_in_the_row() && self.last_head_of_the_row() == Some(id)
    }

    /// The pane whose head is last in the window's top row, the one at its right end: in a window in one row the frame says it (`OneRow::last`), and where the bar's buttons stand over the heads
    /// (`HeadRow::over`, the list at the left) it is the head of the card at the window's right edge. None where the heads are inside their cards under a bar of their own.
    fn last_head_of_the_row(&self) -> Option<PaneId> {
        if let Some(row) = self.sidebar.one_row.frame.borrow().as_ref() {
            return row.last;
        }
        let over = self.sidebar.one_row.head_row.borrow();
        let row = over.as_ref().filter(|row| row.over)?;
        row.top.iter().max_by(|a, b| a.1.right().total_cmp(&b.1.right())).map(|(id, _)| *id)
    }

    /// What the head of this pane wears when it is the one at the top left of a window in one row. Where the buttons come only as a pill (`OneRow::hover`) it wears the room of
    /// the pill and no button.
    pub(super) fn corner_of_pane(&self, id: PaneId) -> Option<Corner> {
        let frame = self.sidebar.one_row.frame.borrow();
        let Some(row) = frame.as_ref() else {
            // The list came back a moment ago: the head that wore the corner keeps its room while that eases out, so that the name goes where the card goes and not under the buttons (`RoomEase`).
            let (wearer, room) = self.sidebar.one_row.room.ghost()?;
            return (wearer.first == Some(id)).then_some(Corner { pad: room.pane, lights: false });
        };
        (row.first == Some(id) && !row.files_corner).then_some(Corner { pad: row.pad, lights: row.lights })
    }

    /// What the head of the panel of Files and Changes wears when the panel is open at the left of the panes in a window in one row: the corner, which the first pane's head wears otherwise.
    pub(super) fn corner_of_files(&self) -> Option<Corner> {
        let frame = self.sidebar.one_row.frame.borrow();
        let Some(row) = frame.as_ref() else {
            // The list came back a moment ago: the panel that wore the corner keeps its room while that eases out, as the head of a pane does (`corner_of_pane`).
            let (wearer, room) = self.sidebar.one_row.room.ghost()?;
            return wearer.files.then_some(Corner { pad: room.pane, lights: false });
        };
        row.files_corner.then_some(Corner { pad: row.pad, lights: row.lights })
    }

    /// How far from the left edge of its head the first control of the first card stands: clear of the window's buttons (`corner_padding`), or, where they come only as a pill
    /// (`hover`), clear of the pill's right edge (`chrome_pill::head_padding`), so that the pill never lies over the words of the head when it comes (fix390, A786).
    pub(super) fn corner_pad(&self, fullscreen: bool, hover: bool, own: f32, margin: f32, edge: f32) -> f32 {
        let scale = crate::scale::factor();
        if hover { chrome_pill::head_padding(self.chrome_shape().right, scale, own, margin, edge) } else { corner_padding(fullscreen, scale, own, margin, edge) }
    }

    /// Whether the head of this pane stands in the top row of a window in one row, or in the bar's row (`head_row.rs`), or at the top of a window whose bar is not there to take it by (`fullscreen_host.rs`: the
    /// bar that hides gives its room to the cards), where its free part takes the window by.
    pub(super) fn heads_the_window(&self, id: PaneId) -> bool {
        self.sidebar.one_row.frame.borrow().as_ref().is_some_and(|row| row.top.contains(&id))
            || self.sidebar.one_row.head_row.borrow().as_ref().is_some_and(|row| row.top.iter().any(|(pane, _)| *pane == id))
            || (self.bar_is_a_host() && self.layout.panes.iter().any(|(pane, rect)| *pane == id && rect.y <= design::GLASS_GUTTER + 0.5))
    }

    /// What the corner takes from the room of the head that wears it (`corner_room`), in this frame: nothing for a head that wears none.
    pub(super) fn corner_taken(&self, corner: Option<Corner>) -> f32 {
        corner.map_or(0.0, |corner| {
            let head = design::pane_head();
            corner_room(corner.pad, head.left, self.corner_button_count(), head.gap)
        })
    }

    /// How many buttons the corner draws: the way back for the list, and the new tab's plus unless the person hid it. None where the corner draws none at rest (`OneRow::hover`): they are
    /// the pill's then, and its room is the corner's padding; and none where the bar stands at the foot (`OneRow::bare`), which holds them.
    pub(super) fn corner_button_count(&self) -> usize {
        if self.sidebar.one_row.frame.borrow().as_ref().is_some_and(|row| row.hover || row.bare) || self.sidebar.one_row.room.easing() { 0 } else { self.pill_button_count() }
    }

    /// The buttons at the left of the corner, as the bar had them first. None where they are the pill's (`OneRow::hover`), and none while the room of the corner is on its way (`RoomEase`):
    /// the room they take is in it, and they come when it is whole.
    pub(super) fn corner_buttons(&self, cx: &mut Context<Self>) -> Vec<gpui_kit::AnyElement> {
        if self.sidebar.one_row.frame.borrow().as_ref().is_some_and(|row| row.hover || row.bare) || self.sidebar.one_row.room.easing() {
            return Vec::new();
        }
        self.pill_buttons(cx)
    }

    /// The door of the list and the new tab's plus (unless the person hid it): what the corner holds, and what the second capsule of the pill holds. The door brings the list back where a
    /// hand put it away and brings the drawer where the list hides itself (`list_door`); both stand in the same place and have the same sign, so the top of the window is one picture. The Sessions
    /// button was the second one until `build311_horizontal_project_chip` (his A914c) and is not any more: the clock is the button of the strip along the top (`build_horizontal_sessions_door`,
    /// his A983c) and a list that is put away keeps its plus and its door as they are, with the older sessions at ⇧⌘S, the palette and a line of the `...` menu.
    pub(super) fn pill_buttons(&self, cx: &mut Context<Self>) -> Vec<gpui_kit::AnyElement> {
        let mut buttons = Vec::new();
        if !self.corner_files_door() {
            buttons.push(self.list_door(true, cx));
        } else if !self.config.bar_buttons().has("files") {
            buttons.push(self.files_button_in(true, true, cx).into_any_element());
        }
        if !self.zen_on() && !self.config.bar_buttons().has("new-tab") {
            buttons.push(self.capsule_new_tab(true, cx));
        }
        buttons
    }

    /// Whether the first button of the corner is the door to Files and Changes and not the list's: the list is at the RIGHT edge, so the panel of Files stands at the left of the panes (`files_edge`),
    /// where the corner is, and the list's own door stands at the right end of the last head (`list_door_in_head`): each button at the edge of the panel it opens, the mirror of a list at the
    /// left. Not in Zen, whose one button is the way out.
    pub(super) fn corner_files_door(&self) -> bool {
        self.list_at_right() && !self.zen_on()
    }

    pub(super) fn thread_files_head(&self) -> Option<PaneId> {
        if !self.top_row_concealed() || self.files.at.get().left() || self.config.bar_buttons().has("files")
            || self.config.pane_head == crate::config::PaneHeadShows::Hidden {
            return None;
        }
        let row = self.sidebar.one_row.head_row.borrow();
        let id = files_in_overlay_head(row.as_ref()?)?;
        self.panes.get(&id).is_some_and(Pane::shows_chat).then_some(id)
    }

    /// Use the same zoomed or docked layout as the pane renderer. A previous frame's
    /// last pane may already have closed or belong to a different tab.
    pub(super) fn list_door_in_head(&self, id: PaneId) -> bool {
        self.corner_files_door() && self.one_row(self.sidebar.window_now) && !self.bar_at_foot()
            && last_top_pane(&self.layout.panes, self.surface.get().panes.y) == Some(id)
    }

    pub(super) fn far_door_room(&self, id: PaneId) -> f32 {
        if self.list_door_in_head(id) { END_DOOR_ROOM } else { 0.0 }
    }

    /// The list's door at the right end of the head at the window's right end (`list_door_in_head`): the same two jobs as the corner's door for a list at the left, by the same names (a list that a
    /// hand put away is brought back into the layout, `side-show`; a list that hides has its drawer brought, `tabs-list`).
    /// The window control stays available independently of the pane's hover group.
    pub(super) fn list_door_in_the_head(&self, id: PaneId, _group: SharedString, menu_open: bool, cx: &mut Context<Self>) -> Option<gpui_kit::AnyElement> {
        if !self.list_door_in_head(id) {
            return None;
        }
        let theme = self.theme;
        let door = controls::icon_button(("pane-list-door", id), self.panel_sign(), theme).chrome()
            .ml(px(design::rhythm::BETWEEN_GROUPS - design::rhythm::BETWEEN_BUTTONS));
        Some(if self.tabs_hide_on() {
            let up = self.sidebar.hiding.drawer.is_up();
            probe::named(
                door.selected(up)
                    .when(!menu_open, |btn| btn.tooltip(widgets::tip(if up { tr!("Hide the tab list") } else { tr!("Show the tab list") }, None, None, theme)))
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                        cx.stop_propagation();
                        this.toggle_the_drawer(cx);
                    })),
                || "tabs-list".to_string(),
            )
            .into_any_element()
        } else {
            probe::named(
                door.when(!menu_open, |btn| btn.tooltip(widgets::tip(tr!("Show the tab list"), None, None, theme))).on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                    cx.stop_propagation();
                    this.bring_back_the_list(cx);
                })),
                || "side-show".to_string(),
            )
            .into_any_element()
        })
    }

    /// The room of the window's buttons is a place to take the window by, as it was in the bar: nothing else is pressed there.
    pub(super) fn corner_drag(&self, corner: Corner) -> Option<gpui_kit::AnyElement> {
        corner.lights.then(|| {
            probe::named(
                crate::caption::drags_the_window(div().absolute().top_0().left_0().w(px((corner.pad - 8.0).max(0.0))).h_full()),
                || "one-row-drag".to_string(),
            )
            .into_any_element()
        })
    }

    /// What the bar's one menu would list for the buttons that are not drawn: the ones that the calm set or the person hid. The filter of the list has no line here: a list that is not shown has no
    /// filter to switch, and the foot of its drawer has the funnel. The Sessions have one only where there is no list to bring (`list_has_an_edge` is false: Zen), for a list that has its edge has its
    /// pointer, its door in the corner, its key and the palette. The Files button is drawn by the first head (`files_door`) while it has the room for it and the person did not
    /// hide it; where it is not, its line is the door.
    fn one_row_away(&self, files_door: bool, list_has_an_edge: bool) -> Vec<&'static str> {
        let hidden = self.config.bar_buttons();
        chrome_buttons::buttons(chrome_buttons::Place::Bar)
            .map(|button| button.id)
            // The Sessions button is in no corner or pill (the clock is the strip's, `build_horizontal_sessions_door`), so its line is here (`chrome_buttons::plan` gives a window whose
            // list is away a line of the one menu) where nothing else brings the list.
            .filter(|id| match *id {
                "side-eye" => false,
                "sessions" => !list_has_an_edge,
                "files" => !files_door,
                // The eye of the strip (b3344) is the strip's door: a window in one row has no strip, so it has no line for it.
                "bar-activity" => false,
                _ => hidden.has(id),
            })
            .collect()
    }

    /// Written once in each frame, after the panes are laid out: what the window decided about its one row. The bar's names are not where they were (it is not drawn),
    /// the lines of its one menu are made, and the window's buttons are put where the row's middle is. `bare` is a window whose bar stands at the foot (`bar_at_foot`): its top is the same row,
    /// with the room of the window's buttons in the head of the first pane and nothing else, and the bar is drawn, so its names stay and it makes its own lines.
    pub(super) fn note_one_row(&self, one_row: bool, bare: bool, panes: &[(PaneId, Rect)], top: f32, window: &Window) {
        let window_width = f32::from(crate::scale::viewport(window).width);
        // What the heads keep at their left where there is no corner, and whether the list has a width: the two ends of the ease of the room (`RoomEase`).
        let own = Room { pane: design::pane_head().left };
        let listed = self.list_edges(window_width).list() > 0.0;
        if !one_row && !bare {
            self.sidebar.one_row.frame.replace(None);
            if panes.is_empty() {
                self.sidebar.one_row.room.forget();
            } else {
                self.sidebar.one_row.room.wear(listed, false, own, own, crate::widgets::now(), crate::design::springs::chrome_moves());
            }
            // A window of a Mac with the list at the left has no bar row, in either style: the window's buttons stand in the list's first row, on the middle of the heads of the
            // cards (`one_surface::head_middle`), where the bar's own middle was.
            let over = self.bar_goes_over_the_heads(window_width);
            let middle = if over { one_surface::head_middle() } else { self.row_of_the_bar() / 2.0 };
            // The bar along the top that lays its pieces in capsules has one behind the buttons too, as thick as its row's (`strip_capsules::lights_capsule`).
            let thick = if over { crate::sidebar::reveal::CAPSULE } else { self.lights_capsule_thick(window) };
            self.put_the_lights(middle, thick, window);
            return;
        }
        // The bar's controls are not drawn: a script that looks for one by its name finds nothing (the corner draws its own `new-tab` after this, and the first head its own `bar-more`).
        // The bar at the foot is drawn, and keeps its names.
        if !bare {
            for name in ["sessions", "palette", "new-tab", "files", "bar-more", "bar-board", "bar-board-badge", "tab-strip", "strip-free"] {
                probe::forget_exact(name);
            }
        }
        let in_top_row: Vec<(PaneId, f32)> = panes.iter().filter(|(_, rect)| rect.y <= top + 0.5).map(|(id, rect)| (*id, rect.x)).collect();
        let first = in_top_row.iter().min_by(|a, b| a.1.total_cmp(&b.1)).map(|(id, _)| *id);
        let last = last_top_pane(panes, top);
        let head = design::pane_head();
        let fullscreen = window.is_fullscreen();
        // The card's own margin at the left: the list is away in a window in one row, so it is the gutter of 8 (`Margins::of`).
        let margin = self.margins(window_width).left;
        // The buttons that come only under the pointer (`chrome_pill.rs` decided it this frame): none is drawn in the head, but the place where the pill comes is kept clear, so that
        // it covers nothing when it comes (fix390, A786).
        let hover = !bare && self.sidebar.chrome.applies();
        let pad = self.corner_pad(fullscreen, hover, head.left, margin, PANE_EDGE);
        // The corner's whole room is its padding and the buttons that stand after it (none where they are the pill's): it is that, and not the padding alone, that is eased, for the
        // buttons are not drawn while it is on its way and the name must not be pushed by them the moment they come. The head spaces its children by a gap of its own.
        let buttons = if hover || bare { 0.0 } else { self.pill_button_count() as f32 * (design::rhythm::PLATE_DISC + head.gap) };
        let whole = Room { pane: pad + buttons };
        // The panel of Files and Changes at the left of the panes, open, is the first card at the left: it wears the corner and the first pane does not (the room of the window's buttons also
        // where the bar stands at the foot and holds the buttons, `bare`).
        let files_corner = self.files_edge(window_width).left() && self.files_dock(window_width) > 0.0;
        self.sidebar.one_row.room.wearer.set(Wearer { first: first.filter(|_| !files_corner), files: files_corner });
        let (room, on_its_way) = self.sidebar.one_row.room.wear(listed, true, whole, own, crate::widgets::now(), crate::design::springs::chrome_moves());
        let frame = OneRow {
            first,
            top: in_top_row.into_iter().map(|(id, _)| id).collect(),
            last,
            pad: if on_its_way { room.pane } else { pad },
            lights: !fullscreen && !hover,
            hover,
            bare,
            files_corner,
            door: window_door_is_drawn(self.list_has_drawer(window_width), self.window_menu_is_live()),
        };
        self.sidebar.one_row.frame.replace(Some(frame));
        if !bare {
            // The first head draws the Files button where it has the room (`doors_taken`, asked of the frame that was just written, as `render_pane` asks it): where it does not, the menu has its line.
            // With the list at the right the button is the corner's (`corner_files_door`), which draws it unless the person hid it.
            let files_door = if self.corner_files_door() {
                !self.config.bar_buttons().has("files")
            } else {
                first.is_some_and(|first| panes.iter().any(|(id, rect)| *id == first && self.doors_taken(*id, rect.w).1))
            };
            self.bar_away.replace(self.one_row_away(files_door, self.list_has_drawer(window_width)));
            // The Files button that the first head had no room for is the one line here that the room took, and the person's hiding is not (`one_row_away`).
            self.bar_took.set(usize::from(!files_door && !self.config.bar_buttons().has("files")));
        }
        // The row begins where the cards do (`top`: the gutter of 8 below the window's edge), so its middle is that far lower than the window first put the buttons.
        self.put_the_lights(top + head.height / 2.0, crate::sidebar::reveal::CAPSULE, window);
    }

    /// The window's buttons are put in the middle of the row they stand in: `middle` is how far that is from the window's top edge, in design points, half the bar's
    /// height when there is a bar, the cards' top and half the head's when the head is the row. Only when that changes IN REAL POINTS (the platform moves the native
    /// buttons, and a scale that changes moves the middle of the same design points: b1010), so a window that never goes to one row and never changes its scale never
    /// asks. The place is what is kept and not the row's height, so that a switch between the bar and one row moves them whatever the two heights are. While the pill that holds them
    /// comes or goes they stand as far above that middle as the pill's capsule does (`Chrome::lift`: eight points at rest, none when it is all in), so they slide with it. `thick` is how thick the capsule behind them is, in real
    /// points (the corner's `CAPSULE`, or the bar's own where it has one for them, as the scale makes it): it says how far in from the capsule's edge the first of them stands.
    fn put_the_lights(&self, middle: f32, thick: f32, window: &Window) {
        // The system's own size of the buttons first: where they go depends on it, and reading it forgets the place that the window's first placing gave them for the usual size.
        self.sidebar.one_row.read_the_lights(window);
        let real = crate::scale::lens(middle + self.sidebar.chrome.lift());
        if !self.sidebar.one_row.lights_need_placing(real, thick) {
            return;
        }
        self.sidebar.one_row.lights.set(real);
        self.sidebar.one_row.lights_thick.set(thick);
        // The same rule as the window's first placing (`app.rs`, `lights_fit`: the buttons are centred on the row's middle, half the size the system draws them above it), in the real
        // points the row has now.
        // The buttons are the macOS window's own (GPUI has this call there only): a window of another system has none to put anywhere.
        #[cfg(target_os = "macos")]
        {
            let (left, top, _) = lights_fit_in(real, self.sidebar.one_row.lights_size(), thick);
            window.set_traffic_light_position(gpui_kit::point(crate::scale::raw(left), crate::scale::raw(top)));
        }
        #[cfg(not(target_os = "macos"))]
        let _ = window;
    }

    /// Whether the head of this pane carries the window's lines, with a button of its own for them (`bar-more`): only the first head of a window in one row, since it has no bar to have them. The bar that stands at
    /// the foot has them (`OneRow::bare`).
    pub(super) fn carries_window_lines(&self, id: PaneId) -> bool {
        self.sidebar.one_row.frame.borrow().as_ref().is_some_and(|row| row.first == Some(id) && !row.bare)
    }

    /// Whether the head of this pane draws the button of the window's menu in this frame: it carries the window's lines, and the frame says that the button is drawn (`window_door_is_drawn`).
    /// The room that the button takes in the head is kept while it is not drawn (`doors_taken`), so the head does not move when it comes back.
    pub(super) fn window_door_drawn(&self, id: PaneId) -> bool {
        self.carries_window_lines(id) && self.sidebar.one_row.frame.borrow().as_ref().is_some_and(|row| row.door)
    }

    /// Whether a line of the window's menu is live, which is to say that something waits for the person: something has a newer version (`Updates available`), a problem that nobody has looked at
    /// is in the list of notices (`Notices (N)`), or a run of an Automation needs the person (the line `Automations` says how many). A run that ended is news that the menu keeps and no wait.
    /// It is the one thing that brings the button of the menu back where the list has its edge (`window_door_is_drawn`).
    pub(super) fn window_menu_is_live(&self) -> bool {
        self.update_mark_count() > 0 || self.notices_unseen() > 0 || self.runs_asking() > 0
    }

    /// What the right group of the head of this pane holds for the window, its card being `card_width` wide: the room that the window's door and the door to Files and Changes take from the
    /// head, and whether the second is drawn (`(0, false)` for a head that carries none of the window's lines). The bar's Files button has no bar to stand in here, so the first head draws it
    /// (`files_door`), unless the person hid it (`bar_buttons_hidden`, or the calm set) or the head has no room for it (`files_door_fits`): the line in the window's menu is the door then.
    pub(super) fn doors_taken(&self, id: PaneId, card_width: f32) -> (f32, bool) {
        // The list's door at the right end of the head at the window's right end (`list_door_in_the_head`), whether that head carries the window's lines or not.
        let far = self.far_door_room(id);
        if !self.carries_window_lines(id) {
            return (far, false);
        }
        // With the list at the right the button of Files and Changes is the corner's, not this head's (`corner_files_door`).
        let files = !self.corner_files_door() && !self.config.bar_buttons().has("files") && files_door_fits(card_width - self.corner_taken(self.corner_of_pane(id)));
        (DOOR_ROOM + if files { FILES_DOOR_ROOM } else { 0.0 } + far, files)
    }

    /// The button of Files and Changes in the first head of a window in one row: the bar's own button (`bar::files_button`: the same picture, tip and key, and the right press that hides it) as a
    /// sign of the head, before the window's door. It comes with the head and is clear at rest as the head's other signs are; while the card is open it is lit and drawn whatever the pointer does
    /// (`reveal_over_the_head`: the bar's button is never clear then either), the way to put the card away where a person found the way to open it. `group` is what the head's signs wait for.
    pub(super) fn files_door(&self, id: PaneId, group: SharedString, menu_open: bool, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let open = self.files.open;
        let at_left = self.files.at.get().left();
        let group = if open { SharedString::from(controls::NO_GROUP) } else { group };
        probe::named(
            controls::icon_button(("pane-files", id), super::bar::files_sign(at_left), theme)
                .chrome()
                .selected(open)
                .shown_with(group)
                .when(!menu_open, |btn| btn.tooltip(widgets::tip(super::bar::files_tip(at_left, open), None, tip_keys("toggle-files", "\u{2318}B"), theme)))
                .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                    cx.stop_propagation();
                    this.toggle_files(window, cx);
                }))
                .on_mouse_down(MouseButton::Right, self.hide_on_right_press("files", cx)),
            || "files".to_string(),
        )
        .into_any_element()
    }

    /// The menu that the `bar-more` of the head of this pane opens where the head carries the window's lines (`carries_window_lines`): the lines of the bar's one menu and the list of
    /// notices, in groups, and not one line of the pane's (the `...` and the right button on the head bring that menu up, `open_head_menu`; the list of notices is a line of both, for
    /// the dot that a `...` wears for a notice). No groups where the head carries nothing of the window: it has no such button (`open_window_menu`).
    pub(super) fn window_groups_of(&self, id: PaneId, cx: &gpui_kit::App) -> Vec<Vec<MenuLine>> {
        if !self.carries_window_lines(id) {
            return Vec::new();
        }
        let mut groups = window_groups(more_lines(&self.more_facts(cx)), notices_line(self.notices_unseen()));
        // What waits for the person comes first: an update that nothing else in the one row can show (the bar that held its mark is not drawn).
        let updates = self.update_mark_count();
        if updates > 0 {
            groups.insert(0, vec![updates_line(updates)]);
        }
        groups
    }

    /// The quiet dot on the window's door of the first head while a line of its menu is live: a run of an Automation needs the person (the colour of a wait), or something has a newer version (the
    /// quiet green of good news), or, with neither, a problem that nobody has looked at (the dot that the `...` of a pane wears for it). It is the way the one row says it, since its bar and the mark
    /// in it are not drawn (the list of what is newer is the first line of the door's menu, and the list's drawer holds the mark in its foot). It is drawn with the door, which is drawn while the dot
    /// is (`window_door_is_drawn`). None where nothing is live or the head draws no door.
    pub(super) fn window_door_dot(&self, id: PaneId, group: &SharedString) -> Option<gpui_kit::AnyElement> {
        if !self.window_door_drawn(id) {
            return None;
        }
        let (asking, updates, unseen) = (self.runs_asking(), self.update_mark_count(), self.notices_unseen());
        if asking == 0 && updates == 0 && unseen == 0 {
            return None;
        }
        // The dot is how the news stands, as the dots of the rail are, and what waits for the person is named before good news: a run that asks is the colour of a wait (`schedules_view::news_fill`),
        // an update's is the quiet green of news that is good (`update_notice::render_update_mark`). The update's name starts as the mark's rows do, so that `forget_names` lets go of it with them
        // when nothing is newer any more. It is drawn exactly when the door under it is: with the head under the pointer, and always where the door waits for no group (a menu or a card of the
        // head is open, the tools rest in sight, or the door is brought back by what is live), so the door is never drawn without the news it carries. A screen reader is told the words that the
        // bar's mark gave it (`update_notice::mark_word`), or what the line `Automations` says of a run that asks (`manager::needs_you_words`).
        let (name, words, fill) = if asking > 0 {
            ("bar-more-runs-dot", crate::manager::needs_you_words(asking), self.theme.waiting)
        } else if updates > 0 {
            ("update-mark-dot", super::update_notice::mark_word(updates), self.theme.done)
        } else {
            ("bar-more-notices-dot", notices_list::menu_words(unseen), self.theme.waiting)
        };
        let dot = div().id(name).role(gpui_kit::Role::Status).aria_label(SharedString::from(words)).absolute().top(px(2.0)).right(px(2.0)).child(widgets::dot(fill, 6.0));
        Some(probe::named(super::pane_view::with_head(dot, group, group.is_empty()), move || name.to_string()).into_any_element())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_corner_stands_clear_of_the_windows_buttons_and_in_full_screen_it_keeps_the_heads_own_padding() {
        // The bar's first control stood at 88 from the window's edge; the card has 12 of margin already and a pane has a border of one point that its head stands inside.
        assert_eq!(corner_padding(false, 1.0, 14.0, INSET, PANE_EDGE), BAR_LEFT - INSET - 1.0);
        assert_eq!(corner_padding(false, 1.0, 8.0, INSET, 0.0), BAR_LEFT - INSET, "a card that has no border of its own");
        // At 80 percent the buttons still need 78 real points: the room is worked out in design points (`left_room`), the border is one real point.
        assert!((corner_padding(false, 0.8, 14.0, INSET, PANE_EDGE) + INSET) * 0.8 + 1.0 >= 78.0 - 0.01);
        // Full screen has no buttons: the padding is the head's.
        assert_eq!(corner_padding(true, 1.0, 14.0, INSET, PANE_EDGE), 14.0);
        assert_eq!(corner_padding(true, 1.0, 10.0, INSET, PANE_EDGE), 10.0);
        assert_eq!(corner_padding(true, 1.0, 8.0, INSET, 0.0), 8.0);
    }

    #[test]
    fn in_the_glass_the_card_stands_the_gutter_of_8_in_so_the_corner_takes_that_from_the_buttons_room() {
        // With the list put away the card begins the gutter of 8 from the left edge of the window, which is all the margin that the buttons' room has to count (a ground has 12).
        let gutter = crate::design::GLASS_GUTTER;
        assert_eq!(corner_padding(false, 1.0, 14.0, gutter, PANE_EDGE), BAR_LEFT - gutter - 1.0);
        assert_eq!(corner_padding(false, 1.0, 8.0, gutter, 0.0), BAR_LEFT - gutter);
    }

    #[test]
    fn a_line_of_the_bars_menu_is_a_line_of_a_pane_menu_and_none_of_them_is_greyed() {
        use crate::workspace::bar_menu::MoreFacts;
        // Mended to the new fact (fix417, his A852, rule 8): a new task was the one line that was greyed on another computer, with the reason beside it; it has no line now, so the lines
        // of the bar's menu are all in use and none has a reason to give.
        let facts = MoreFacts { away: vec!["bar-board", "files"], ..Default::default() };
        let lines: Vec<MenuLine> = more_lines(&facts).into_iter().map(window_line).collect();
        let keys: Vec<&str> = lines.iter().map(|line| line.key.as_str()).collect();
        assert_eq!(keys[..2], ["bar-board", "files"], "the buttons that are not drawn come first, as they do in the bar's own menu");
        assert!(lines.iter().all(|line| line.enabled && line.why_not.is_none()), "no line of the bar's menu is greyed");
        assert_eq!(keys.last().copied(), Some("settings"), "Settings stays the last of the bar's lines");
    }

    #[test]
    fn the_windows_menu_is_the_bars_groups_with_the_list_of_notices_at_the_end_of_the_one_before_the_settings() {
        use crate::workspace::bar_menu::MoreFacts;
        let keys = |facts: &MoreFacts, unseen: usize| -> Vec<Vec<String>> {
            window_groups(more_lines(facts), notices_line(unseen)).iter().map(|group| group.iter().map(|line| line.key.clone()).collect()).collect()
        };
        let group = |keys: &[&str]| keys.iter().map(|key| key.to_string()).collect::<Vec<_>>();
        // A bar that has a button for all it draws: what it has none for, and the settings alone at the foot. Mended to the new fact of main (rule 8): `Browser` is no line of the
        // bar's menu any more (`build294_browser_is_a_tab`: the browser is a tab).
        assert_eq!(keys(&MoreFacts::default(), 0), [group(&["bar-schedules", "bar-subscriptions", "notices"]), group(&["settings"])]);
        // The buttons that are not drawn are a group of their own at the top, and the computers' line is not the last of its group: what happened in the window is.
        let away = MoreFacts { away: vec!["side-eye", "bar-board"], computers: true, ..Default::default() };
        assert_eq!(
            keys(&away, 0),
            [group(&["side-eye", "bar-board"]), group(&["bar-schedules", "bar-subscriptions", "bar-computers", "notices"]), group(&["settings"])]
        );
        // No line of the pane's menu is among them, and the words of the notices' line say how many problems nobody has looked at.
        let all: Vec<String> = keys(&away, 2).into_iter().flatten().collect();
        assert!(["paste", "split-right", "zoom", "move", "close", "copy-session-id", "manager-make"].iter().all(|key| !all.iter().any(|line| line == key)), "{all:?}");
        assert_eq!(notices_line(0).label, "Notices");
        assert_eq!(notices_line(2).label, "Notices (2)");
        assert!(notices_line(0).icon.is_some() && notices_line(0).enabled, "the list of notices has its picture and can always be opened");
    }

    #[test]
    fn list_door_follows_the_current_last_pane() {
        let card = |x, y| Rect::new(x, y, 300.0, 300.0);
        let mut panes = vec![(3, card(600.0, 8.0)), (4, card(600.0, 316.0)), (1, card(0.0, 8.0)), (2, card(300.0, 8.0))];
        assert_eq!(last_top_pane(&panes, 8.0), Some(3));
        panes.retain(|(id, _)| *id != 3 && *id != 4);
        assert_eq!(last_top_pane(&panes, 8.0), Some(2));
        panes.retain(|(id, _)| *id != 2);
        assert_eq!(last_top_pane(&panes, 8.0), Some(1));
        assert_eq!(last_top_pane(&[(9, card(0.0, 8.0))], 8.0), Some(9));
        assert_eq!(last_top_pane(&[], 8.0), None);
    }

    #[test]
    fn only_the_last_thread_head_can_take_files_from_a_concealed_overlay() {
        let card = |x| Rect::new(x, 0.0, 400.0, 400.0);
        let mut row = super::super::head_row::HeadRow {
            top: vec![(3, card(400.0)), (1, card(0.0))], row: 0.0, over: true, dock: None,
        };
        assert_eq!(files_in_overlay_head(&row), Some(3));
        row.top.reverse();
        assert_eq!(files_in_overlay_head(&row), Some(3));
        row.dock = Some(card(800.0));
        assert_eq!(files_in_overlay_head(&row), None);
        row.dock = None;
        row.over = false;
        assert_eq!(files_in_overlay_head(&row), None);
        row.over = true;
        row.top.clear();
        assert_eq!(files_in_overlay_head(&row), None);
    }

    #[test]
    fn a_windows_window_keeps_its_bar_for_the_caption_and_has_no_one_row() {
        assert!(!one_row_allowed(true), "the buttons stand at the right end of the bar: with no bar they would be over the head of the pane at the top right");
        assert!(one_row_allowed(false), "a Mac's and a Linux's window have the one row, as they had");
    }

    #[test]
    fn the_corner_takes_what_it_wears_from_the_heads_room() {
        // Mended to the new fact (the capsule-size pack, rule 8): a button of the corner is a disc of a plate and not a control, so what it takes is the disc and the gap after it.
        // 62 beyond the padding, and a button with a gap of 8 after each.
        let button = design::rhythm::PLATE_DISC + 8.0;
        assert_eq!(corner_room(76.0, 14.0, 2, 8.0), 62.0 + 2.0 * button);
        assert_eq!(corner_room(76.0, 14.0, 1, 8.0), 62.0 + button);
        // Where there are no buttons of the window (full screen) only the two of the corner count.
        assert_eq!(corner_room(14.0, 14.0, 2, 8.0), 2.0 * button);
    }

    /// His A1027i: the first head of a window in one row draws the door to Files and Changes, and it is the first sign to give way: where the head's room beyond both doors is under what a head cannot
    /// do without (`HEAD_LEAST`) the door is not drawn, and wherever it is drawn the head keeps its name, whatever the length of the name, and the `...` and the cross it always draws.
    #[test]
    fn the_files_door_gives_way_before_the_head_loses_its_name_and_the_dots() {
        use crate::workspace::pane_view::{ChipFit, HeaderChips, header_fit_with};
        let least = super::super::head_row::HEAD_LEAST + DOOR_ROOM + FILES_DOOR_ROOM;
        assert!(files_door_fits(least) && !files_door_fits(least - 0.5), "the door needs the head's least beyond the two doors");
        assert_eq!(FILES_DOOR_ROOM, DOOR_ROOM, "the two doors are signs of the head's size, a gap apart");
        for heading_chars in [1, 3, 8, 40] {
            let thread = HeaderChips { heading_chars, find: true, ..Default::default() };
            for room in 0..1600 {
                let room = room as f32;
                if !files_door_fits(room) {
                    continue;
                }
                // The head is left the room beyond both doors (`render_pane`): its mark and its name are drawn, with the sign of Find or without it.
                let fit = header_fit_with(room - DOOR_ROOM - FILES_DOOR_ROOM, thread, 0);
                assert_ne!(fit.name, ChipFit::Hidden, "{heading_chars} letters, {room} points: the door is drawn and the name is not");
            }
        }
    }
}
