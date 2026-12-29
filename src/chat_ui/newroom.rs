//! The empty Thread's room. While a Thread has nothing in it the field stands in the middle of the pane, as in Cursor's new chat: one quiet
//! row over it says where the Thread works (the folder and the branch), where it runs (this Mac or a Computer) and who it is with (the
//! agent, which is the one door in it, the hand-off door of the pane's head), and the starters hang under it as chips. With the first
//! message the field is at the foot, where it is in every Thread: it is laid out there in that one frame, and drawn gliding there from
//! where it stood (`slide`). While the agent is starting the field is already in the middle, so that it does not jump when the agent is
//! up, and one quiet line stands under it. The field of a Thread in which nothing was said stays where it first stood: what the start puts
//! into the log by itself (a quiet note, the notice of an extension of omp) moves nothing, and a Thread that began anew or was asked to go
//! back to a session has its field at the foot from its first frame (`wants_middle`).
//!
//! The field comes down to the foot in one case more: a list of offers (`/`, `@`) is open and, with the field where it is, would reach up
//! over the head of the pane. The list is not made smaller or cut; the field is under it, as in every Thread, and goes back to the middle
//! when the list is gone (`stand`: the one condition, in one place), each way gliding as it does for the first message. A tall window
//! never needs it.
//!
//! A settings sheet that is up over the Thread (omp's, or the one that reads another agent's files) is modal, and its card is narrower than
//! the field (760 and 600 points, the field is the column's 780), so a room painted behind it showed at both sides of the card: the field's
//! edges as a faint `(` and `)`, the row's first glyph, the first starter. The room is laid out and measured as it was and is not painted
//! while a sheet is up, so that nothing moves when the sheet goes (`in_the_middle`).
//!
//! This file is where the field stands and the pieces of the room that are the Thread's own. What hangs under the field is the starters
//! of `chat_states`, and the screen they all sit in is `render.rs`.

use super::*;
use super::render::empty_assistant::Placement;
use gpui_kit::LayoutId;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use crate::design::{Form, Shaped};

/// The glide of the field between its two stands: the move, the element that draws it and the state that it keeps.
pub(super) mod slide;
/// How tall each menu of the footer is, said from its plan, for `menu_place_of` to ask before a menu is open (`build115`, t1).
pub(super) mod menus;

/// Whether the pane's head has a hand-off door for this Thread's agent, asked of the window at each frame (it knows the panes and which
/// agents there are to hand a session to; the Thread does not).
pub(crate) type DoorSource = Rc<dyn Fn(&App) -> bool>;

/// What the window tells a Thread of the plan of its agent, asked by the agent's name at each frame (`at_hand::Here`): whether the tab list says it at its foot, and whether the window knows that
/// the agent asks for a sign-in.
pub(crate) type LimitsSource = Rc<dyn Fn(&str, &App) -> crate::limits::at_hand::Here>;

/// How the window names the way to the agent's own screen in the words of a Thread (`chat_offer::ScreenWay`): the head's button, or its key where the
/// person hid the button.
pub(crate) type ScreenWaySource = Rc<dyn Fn(&App) -> crate::chat_offer::ScreenWay>;

/// How many Threads of the window a restart cut and that are offered `Continue where it stopped` now, asked of the window at each frame (it knows the panes; the Thread knows
/// itself only): two or more make the strip say `Continue all 3` (`continue_where`).
pub(crate) type CountSource = Rc<dyn Fn(&App) -> usize>;

/// Where the field stands in the pane.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Stand {
    /// At the foot, under the conversation: a Thread that has something in it, and one whose list of offers would reach over the head.
    Foot,
    /// In the middle, with the row over it and the starters (or the line of the start) under it: a Thread that has nothing in it yet.
    Middle,
}

/// How tall one line of the small words of the list of offers is (`META`): a line is set at 1.618 of its size and GPUI rounds it to whole
/// points. A window test holds `list_height` to the list that is drawn.
pub(super) const SMALL_LINE: f32 = 18.0;

/// How tall the list of offers (`ChatView::offers_list`) is, in design points, for the rows it shows and the heads over parts of them:
/// the panel's padding round it, a row each and a head each, with one point between all of them (`view_offers::popover_height`, which also says the row of `Manage skills`
/// that the `/` list ends in: `open_list_height` asks for it). Said here, from the rows, because the field has to know before the frame is drawn whether the list will
/// reach over the head: a list that is measured is a frame late, and the head would show it covered for that frame.
#[cfg(test)]
pub(super) fn list_height(rows: usize, heads: usize) -> f32 {
    super::view_offers::popover_height(rows, heads, false)
}

/// The most that a menu of the footer is tall: the `max_h` that the menus of the model, the mode and the other settings are all given
/// (`cards::model_menu`, `mode_menu`, `other_menu`). A menu is not measured in a frame; its height is said from its plan (`menus`), and
/// this is what a menu is taken to be where its plan does not say (the list of agents) and the most that any plan comes to.
pub(super) const MENU_HIGH: f32 = 360.0;

/// How far over its chip a menu of the footer ends.
pub(super) const MENU_OVER_CHIP: f32 = 4.0;

/// How far under its chip a menu of the footer begins where it opens down: the same four points as over it.
pub(super) const MENU_UNDER_CHIP: f32 = MENU_OVER_CHIP;

/// How far from a chip of the card's row its menu is held, so that the menu clears the edge of the CARD that the chip stands in: `MENU_OVER_CHIP` over the card's top where it opens over, or
/// `MENU_UNDER_CHIP` under the card's foot where it opens under. The chip is inside the card (8 points in, `field::model_under_in`), and a menu held 4 points from the chip lay over the
/// card's rim by the rest (`g_model_many`, `g_model_claude`). `card` is how high the card is now, which a stacked card's chip, on its bottom row, follows.
pub(super) fn model_menu_gap(place: MenuPlace, shape: field::Shape, card: f32) -> f32 {
    let under = field::model_under_in(shape, card);
    match place {
        MenuPlace::Below => card - under - slots::HEIGHT + MENU_UNDER_CHIP,
        MenuPlace::Above | MenuPlace::Glide => under + MENU_OVER_CHIP,
    }
}

/// The least room, in points, that a menu of the model is clamped to where it fits neither over its chip nor under it: the field does not move for it (the owner's A910: the model
/// menu opens over its chip and the field stays where it is), and the menu scrolls in the room that is there. Under it (a pane too low to show four rows) the field comes down as it did.
pub(super) const MENU_CLAMP_LEAST: f32 = 168.0;
/// How many points too tall a menu may be for the room and still be clamped to it instead of bringing the field down: about four rows (a pane of 560 points has 250 over the chip, and the model's first menu of five levels is about 311); a menu
/// that is taller than that has no place in the room and comes as it did (`MenuPlace::Glide`).
pub(super) const MENU_CLAMP_SLACK: f32 = 120.0;

/// A menu of the footer `menu` tall, as the list of offers that reaches as far up from the card's top (`covers_head` asks about both the same
/// way): it ends `MENU_OVER_CHIP` over a chip that is `chip_under` under the card's top (for a chip in the card nothing, since its menu clears the card, not the chip:
/// `chip_geometry`), and a list begins `S2` over it.
pub(super) fn menu_list_for(menu: f32, chip_under: f32) -> f32 {
    menu + MENU_OVER_CHIP - chip_under - S2
}

/// Where a menu of a chip in the footer opens, while the field stands in the middle of the pane (`menu_place_of`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum MenuPlace {
    /// Over its chip, as a menu opens in every Thread: it fits between the chip and the head of the pane, and the field does not move.
    Above,
    /// Under its chip, over the starters (which take no room): it does not fit over the chip and it does fit between the chip and the foot of the
    /// pane, and the field does not move. The chips stand under the middle of the pane, so the room under one is always less than the room over
    /// it (`the_room_under_a_chip_is_never_more_than_the_room_over_it`): this is the place of a field that is not in the middle.
    Below,
    /// Neither: the field comes down to the foot, where a menu is over its chip as in every Thread, and goes back when the menu is shut (`stand`).
    Glide,
}

impl MenuPlace {
    /// The corner of the menu that is held at its chip: its foot over the chip, its top under it.
    pub(super) fn anchor(self) -> Anchor {
        if self == MenuPlace::Below { Anchor::TopLeft } else { Anchor::BottomLeft }
    }
}

/// Where a menu `menu` tall opens from a chip that is `chip` points high. `anchor` is how far under the top of the pane the card of the field stands (what
/// `stand` is given too) and `below` how far the foot of the pane is under the top of that card, both in points of the design. The chip is
/// `chip_under` under the card's top (none for a chip of the card, whose menu clears the card: `chip_geometry`); a menu is `MENU_OVER_CHIP` over
/// it or `MENU_UNDER_CHIP` under it, and it stays inside the pane: over its chip where it clears the head, else under its chip where it clears
/// the foot, else neither. The first is the same condition as `covers_head` for a list of `menu_list_for(menu, chip_under)` and no lift.
pub(super) fn menu_place_of(anchor: f32, below: f32, menu: f32, chip_under: f32, chip: f32) -> MenuPlace {
    let over = anchor + chip_under - MENU_OVER_CHIP;
    let under = below - chip_under - chip - MENU_UNDER_CHIP;
    if menu <= over {
        MenuPlace::Above
    } else if menu <= under {
        MenuPlace::Below
    } else {
        MenuPlace::Glide
    }
}

/// Where a menu `menu` tall that `menu_place_of` gave no place (`MenuPlace::Glide`) opens instead, and how tall it is let be there: over its chip or under it, wherever the room is more,
/// as tall as that room, and it scrolls. The owner's A910 («поле не двигается»): the model's menu opens over its chip and the field stays where it is; with the chip in the card's row,
/// near the card's top, the room over it is less than it was with the chip in the line under the card, and design57 brought the field down for a menu a few points too tall. None where the
/// room is under `MENU_CLAMP_LEAST` (a pane too low to show four rows) or the menu is more than `MENU_CLAMP_SLACK` too tall for it: those come as they did (the field comes down).
pub(super) fn menu_clamp(anchor: f32, below: f32, menu: f32, chip_under: f32, chip: f32) -> Option<(MenuPlace, f32)> {
    let over = anchor + chip_under - MENU_OVER_CHIP;
    let beneath = below - chip_under - chip - MENU_UNDER_CHIP;
    let (place, room) = if over >= beneath { (MenuPlace::Above, over) } else { (MenuPlace::Below, beneath) };
    (room >= MENU_CLAMP_LEAST && room + MENU_CLAMP_SLACK >= menu).then_some((place, room))
}

/// A menu of the footer that is open: the chip that opened it (the place of its setting among the others), where it was told to open, how
/// tall it was taken to be, and (for the first menu with its row of tabs) how many rows tall its list was made (`menu_fit`). It keeps its place
/// while it is open, whatever the measures do.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct OpenMenu {
    at: usize,
    way: MenuPlace,
    tall: f32,
    rows: Option<usize>,
    /// The room the menu was clamped to, where it fits neither over its chip nor under it and the field stays (`ChatView::menu_clamped`).
    limit: Option<f32>,
}

/// Whether a list `list` tall reaches up over the head of the pane: it stands 8 points (and the `lift` of the strip that is docked on
/// the card's top edge) over `anchor`, the top of what the field stands on, which is `anchor` points under the top of the pane (the head is
/// over that top, so a list that begins above it is over the head).
pub(super) fn covers_head(anchor: f32, lift: f32, list: f32) -> bool {
    anchor - (S2 + lift) - list < 0.0
}

/// Whether the middle of the pane needs one point of its own under the block, so that the block stands on a whole point. The room over the
/// block and the room under it are equal, and when what is left of the pane is an odd number of points each is a half more than a whole
/// one: the card, its border and every control in it then stand on a half point, and a screen with one pixel to the point draws their
/// edges soft. `content` is how high the room over the block was in the last frame in which the field stood in the middle, and `padded`
/// whether that frame had the point; what was left of the pane then is twice that, and the point. `grown` is how much higher the block is in
/// this frame than it was in that one: a strip that comes puts its lift over the card (`foot_chips::STRIP`) and one that goes takes it away, and what is left of the pane is
/// that much less or more, so that with a lift that is an odd number the parity that the last frame measured is the wrong one for exactly the frame in which the strip changes.
pub(super) fn pad_for(content: Option<f32>, padded: bool, grown: f32) -> bool {
    let Some(content) = content else { return false };
    ((2.0 * content).round() as i64 + i64::from(padded) - grown.round() as i64).rem_euclid(2) == 1
}

/// Where the field stands in this frame. `wants_middle`: the Thread has nothing in it, or its agent is starting. `list`: how tall the list
/// of offers is, when one is open (or the list that a menu of the footer stands for: `menu_list`). `anchor`: how far under the top of the pane the field's list would stand from, as the last frame in
/// which the field stood in the middle measured it (none before there was one: nothing is dropped for a measure that is not there).
/// `dropped` is what the view remembers between frames: once a list has brought the field down it stays down until the list is shut, so
/// that the field does not go up and down while the list gets longer or shorter with what is typed.
pub(super) fn stand(dropped: &mut bool, wants_middle: bool, list: Option<f32>, anchor: Option<f32>, lift: f32) -> Stand {
    let Some(list) = list.filter(|_| wants_middle) else {
        *dropped = false;
        return if wants_middle { Stand::Middle } else { Stand::Foot };
    };
    if !*dropped && anchor.is_some_and(|anchor| covers_head(anchor, lift, list)) {
        *dropped = true;
    }
    if *dropped { Stand::Foot } else { Stand::Middle }
}

/// The folder as the head says it: `~` for the home folder, and `~/` and the rest under it. A folder that is reached through a link of the
/// system's (`/tmp`, `/var` are under `/private`) is named by the place the link goes to, first.
pub(super) fn shown_path(full: &str, home: Option<&str>) -> String {
    let Some(home) = home.map(|home| home.trim_end_matches(crate::os_paths::separators())).filter(|home| !home.is_empty()) else { return full.to_string() };
    let under = |rest: &str| rest.starts_with(crate::os_paths::separators()).then(|| format!("~{}", crate::os_paths::with_slashes(rest)));
    if full == home {
        "~".to_string()
    } else if let Some(shown) = full.strip_prefix(home).and_then(under) {
        shown
    } else if let Some(shown) = full.strip_prefix("/private").and_then(|rest| rest.strip_prefix(home)).and_then(under) {
        shown
    } else {
        full.to_string()
    }
}

/// The name of the folder: the last word of its path (`~` for the home folder, which has none), the two words of a folder that was made for a Thread with no project
/// (`thread_scratch::display_name`: the folder keeps its own name on the disk, and the path says it), and what the folder is for the one that Cursio made for an assistant alone.
pub(super) fn folder_of(path: &str) -> String {
    if let Some(words) = crate::thread_scratch::display_name_of_shown(path) {
        return words;
    }
    // That folder keeps on the disk the name its assistant had when it was made, which is no name of the assistant once it has been renamed, and it is no Project that anyone named: the chip says
    // what it is, in the words that the card of the assistant's decisions says it in, however the Thread came to be there (made, renamed, brought back after a restart).
    if crate::assistants::store::is_home(path) {
        return tr!("Its own folder").to_string();
    }
    // A path of Windows ends in a `\` as often as in a `/` (`C:\Users\me\work\`), which was left as the empty word after it, and the root of a drive has no name above it: it is said as it is.
    let ends: &[char] = if cfg!(windows) { &['/', '\\'] } else { &['/'] };
    let path = if path.len() > 1 { path.trim_end_matches(ends) } else { path };
    if cfg!(windows) && path.len() == 2 && path.ends_with(':') && path.as_bytes()[0].is_ascii_alphabetic() {
        return format!("{path}\\");
    }
    if path == "~" || path == "/" { path.to_string() } else { crate::os_paths::last_part(path).to_string() }
}

/// What the quiet row says of this Thread.
pub(super) struct Facts {
    pub(super) who: String,
    /// The Thread has no agent yet (`ChatLog::agentless`): the row asks for one to be chosen.
    pub(super) agentless: bool,
    /// The name of the folder the Thread works in.
    pub(super) folder: String,
    pub(super) branch: Option<String>,
    /// The name of the Computer the Thread runs on, or none for this Mac.
    pub(super) computer: Option<String>,
    /// What this Mac is called, for the Thread that runs here (`ChatView::set_this_mac`).
    pub(super) this_mac: String,
}

/// How long the button of the model's chip keeps what it found of the list of agents (`menu_tabbed`): the list is a look at the disk and the chip is drawn at every frame.
pub(super) const TABS_KEEP: std::time::Duration = std::time::Duration::from_secs(1);

/// What the view keeps of the room between frames.
#[derive(Default)]
pub(super) struct Placing {
    /// Whether the pane's head has a door for the agent (see `DoorSource`); none until the window has said how to ask.
    door: Option<DoorSource>,
    /// Whether a menu of the pane is open (the list that the agent's name opened is one); none until the window has said how to ask.
    menu_open: Option<DoorSource>,
    /// Where the list of agents comes from, where the window can switch the agent of this Thread (`agent_list`); none until the window has said.
    agents: Option<super::agent_list::AgentsSource>,
    /// Whether the first menu of the model has its row of tabs, as the list of agents said when the button of the chip last asked, and when (`menu_tabbed`). The button writes
    /// it from its own draw, which runs after the Thread's has returned; the Thread's own draw cannot ask the list itself (it reads every Thread of the window, this one too).
    pub(super) tabbed: Rc<Cell<Option<(std::time::Instant, bool)>>>,
    /// The other agents that have a tab in the first menu (the key of the card and the name), as the list of agents said at the same asking as `tabbed`: the plan of the menu is made for the
    /// tallest of their feet (`ChatView::other_feet`), and the Thread's own draw cannot ask the list for them.
    pub(super) others: Rc<RefCell<Vec<(&'static str, String)>>>,
    /// Whether the first menu of the model is to open by itself for this Thread (`agent_tabs::Wish`): the window asks after it switched the Thread with a row of the tabs that
    /// carried no model, and the button of the chip does it when it is drawn.
    pub(super) wish: Rc<Cell<super::agent_tabs::Wish>>,
    /// Where the tiles of the new tab's page come from (`start_page`): the same list in an order that stays, none where the Thread is not to be switched;
    /// none until the window has said, and then there is no page.
    start: Option<super::agent_list::AgentsSource>,
    /// Where the agent a Thread stopped at a limit can go on with comes from (`chat_states::continue_with`); none until the window has said.
    next: Option<crate::chat_states::continue_with::NextSource>,
    /// How the words that send a person to the agent's own screen name the way (`ScreenWaySource`); none until the window has said: the button.
    screen_way: Option<ScreenWaySource>,
    /// Both the shortcut and a click open the picker under the last painted header control.
    pub(super) share_anchor: Rc<Cell<Option<gpui_kit::Point<gpui_kit::Pixels>>>>,
    /// Whether the window has a computer open besides this Mac (see `DoorSource`); none until the window has said: there is none.
    computers: Option<DoorSource>,
    /// Whether the tab list at the side says the plan of the Thread's agent itself in this frame (see `LimitsSource`, `limits_strip`): then the line under the field stands down. None until
    /// the window has said: the list does not, and the line is there.
    pub(super) list_limits: Option<LimitsSource>,
    /// How many Threads stand cut by a restart and offered to go on (see `CountSource`); none until the window has said: the Thread stands alone.
    cut: Option<CountSource>,
    /// Whether `Zoom pane` would do something for this pane now (see `DoorSource`, `give_up`); none until the window has said: it would.
    zoom: Option<DoorSource>,
    /// What the chip that says where the work will run says (`isolation`); none until the window has said: there is no chip.
    pub(super) isolation: Option<super::isolation::Source>,
    /// Which hold a plugin that checks turns has on the end of this Thread's turn (`turn_hold`); none until the window has said: there is none.
    pub(super) hold: Option<super::turn_hold::Source>,
    /// The window was asked once to look at the folder for that chip (`isolation_ask`): a Thread that is not in its room never asks, and one asks once.
    pub(super) isolation_asked: Cell<bool>,
    /// The window was told once that this Thread draws the line of the first Task (`note_was_drawn`): it counts the line as said then, and not when it decides that it is to be said.
    pub(super) note_drawn: Cell<bool>,
    marks: Rc<Marks>,
    /// A list of offers or a menu of the footer has brought the field down to the foot, and is still open (see `stand`).
    dropped: bool,
    /// A menu of the footer (the model, the mode, another setting) is open (`open` says which, and how it was told to open).
    pub(super) menu: bool,
    /// The menu of the footer that is open, while one is: it keeps the place it opened in until it is shut (`menu_way`).
    open: Option<OpenMenu>,
    /// Whether the field stood in the middle of the pane in the last frame: the chips of the footer are built before the stand of this frame is
    /// known, and a menu is placed by the middle only where the field is in it.
    middle: bool,
    /// Where the card was drawn in the last frame and the move that it is on, when it is on one (see `slide`); a window test reads it.
    pub(super) slide: Rc<RefCell<slide::State>>,
    /// The box of the card in the layout of the frame that is being drawn, as the card said it (`slide::seen`).
    card: Rc<Cell<Option<LayoutId>>>,
}

/// What the last frame in which the field stood in the middle said of where things were, in real points from the top of the window; none
/// before such a frame.
#[derive(Default)]
struct Marks {
    /// The top of the pane.
    top: Cell<Option<f32>>,
    /// How high the room over the block is (see `pad_for`).
    height: Cell<Option<f32>>,
    /// Whether that frame had the point of `pad_for` under the block.
    padded: Cell<bool>,
    /// How high the gap over the card was in that frame, in real points (the 8 points and the lift of the strip docked on the card's top edge): what the block grows by when a strip comes
    /// or goes is the change of it (`pad_for`).
    gap: Cell<f32>,
    /// The top of what the list of offers stands on: the card of the field and what is docked over it.
    anchor: Cell<Option<f32>>,
    /// The bottom left of the agent's door: where the hand-off door opens from, for the mouse and for the keyboard alike.
    door: Cell<Option<gpui_kit::Point<gpui_kit::Pixels>>>,
    /// The bottom left of the chip with the folder and of the chip that says where it runs: where their lists open from, as `door` is for the hand-off (`room_picker`).
    folder_at: Cell<Option<gpui_kit::Point<gpui_kit::Pixels>>>,
    place_at: Cell<Option<gpui_kit::Point<gpui_kit::Pixels>>>,
    /// How far from its laid-out place the card of the field is drawn in the frame that is being drawn (`slide`): what is measured in the
    /// card (`anchor`, `door`) says where it is laid out and not where the move has got to, so that the stand of the field is decided by
    /// the place the card is going to, and not by one that it passes.
    slid: Cell<f32>,
    /// Where the top of the composer was drawn in the last frame in which it stood at the foot of the pane (the top of what is docked over the field,
    /// or of the field itself; in the window, in real points), and how high the strip docked on the card's top edge stands over it (`lift`), in points of the design;
    /// none when that frame had the field in the middle (see `ChatView::field_room`). It is the drawn place and not the one the list ends at: the
    /// strip docked on the card's top edge takes some of the room over the card, and what stands there is not the composer's own.
    foot: Cell<Option<(f32, f32)>>,
    /// How high the row over the field is when it is whole, in real points, as the last frame that drew it measured it: from the top of its first line of parts to the foot of its last
    /// (`row_listener`). A pane that is too low squeezes the row's box and the parts are laid out whole all the same, so this is what the row needs, not what it was given. None until a
    /// frame has drawn the row, and kept while it is not drawn: a row that is left out cannot be measured, and what it needs is the same until its words or the pane's width change.
    row_high: Cell<Option<f32>>,
    /// Where the top of the row over the field was drawn in the last frame that drew it, in real points from the top of the window; none while the Thread has no such row (`row_top`).
    row_top: Cell<Option<f32>>,
    /// How high the composer is in real points, as the last frame in which the field stood in the middle measured it (`height_mark`): the card of the field with what is docked over it and what
    /// stands under it. It is never squeezed (`flex_none`), so it is what the block needs of the pane for the card. None until such a frame.
    card_high: Cell<Option<f32>>,
    /// Whether the row was built into the frame that is being drawn (`in_the_middle`): the measures of that frame ask for one more frame when they say that it should not have been (`height_mark`).
    stood: Cell<bool>,
}

/// A mark with nothing to see, at the corner of what it is in and as big as it, that says where that is (see `rest::pane_mark`). The new tab's page uses it for its two chips.
pub(super) fn corner_mark(said: impl FnOnce(gpui_kit::Bounds<gpui_kit::Pixels>) + 'static) -> AnyElement {
    gpui_kit::canvas(move |bounds, _, _| said(bounds), |_, _, _, _| {}).absolute().top_0().left_0().size_full().into_any_element()
}

/// How far the glyph and the words of a part of the row stand from its edge, at each side.
pub(super) const PART_SIDE: f32 = S2;
/// How far the glyph or mark of a part stands from its words, and the caret of a door from the name before it.
pub(super) const PART_GAP: f32 = S1 + 2.0;
/// The most that a part of the row is wide.
const PART_MOST: f32 = 240.0;

/// How the block of the room gives way where the pane is lower than it is (b1893), as the flex factors of what gives. A part of the squeeze goes to each of them in
/// proportion to its factor and its height, so the factors are so far apart that the first takes all of it until it has nothing left, and the next after it: the 8 points
/// under the card first (they are padding), the 8 over the card then, and the row over the field last. The card is whole down to a pane as low as the row and the card are
/// together, and the squeeze is not shared into half points, where every edge of the card would stand soft. None is under 1: a flex container whose unfrozen items have
/// less than 1 of factor between them gives only that part of what it lacks (the rule of the flexbox's spec), so factors of a thousandth left the row and the 8 points
/// over the card standing whole while the card's foot was past the pane's.
const GIVES_FIRST: f32 = 1_000_000.0;
const GIVES_THEN: f32 = 1_000.0;
const GIVES_LAST: f32 = 1.0;

/// How much lower than it needs a pane may be for the row to stand: the sums of the layout are of `f32`, and a pane that is exactly as high as the row, the gap and the card is not to lose
/// its row for the last bit of a point.
const STANDS_WITHIN: f32 = 0.01;

/// Whether the row over the field stands: only where it stands WHOLE, with the gap over the card and the card under that. The block gives way in a pane that is lower than it is
/// (`GIVES_FIRST`, `GIVES_THEN`, `GIVES_LAST`) and the row gives last of all, so a pane that had a few points left for it drew its words with the lower half of every letter behind the
/// card (`fix435`, his A790 again: the lower Threads of three in one tab). A row that has not the room is not drawn at all, and the card of the field stands alone in the middle. `pane` is
/// how high the pane is, `row` and `card` how high those two are when whole and `gap` how high the gap over the card is, all in real points as the last frames measured them (`Marks`);
/// what is not measured yet stands, as the row always did in the first frame, and the frame after it says whether it should have (`height_mark`).
fn row_stands(pane: Option<f32>, row: Option<f32>, card: Option<f32>, gap: f32) -> bool {
    match (pane, row, card) {
        (Some(pane), Some(row), Some(card)) => row + gap + card <= pane + STANDS_WITHIN,
        _ => true,
    }
}

/// `row_stands` for what the last frames measured of this Thread's pane and of its block. `lift` is how high the strip docked on the card's top edge stands over the card (none where
/// there is no strip), which is how much the gap over the card is higher than the `S2` that it always has.
fn row_stands_now(rest: &super::rest::Marks, marks: &Marks, lift: f32) -> bool {
    let pane = rest.pane_bottom().zip(marks.top.get()).map(|(foot, top)| foot - top);
    row_stands(pane, marks.row_high.get(), marks.card_high.get(), crate::scale::lens(S2 + lift))
}

/// How wide some words are in the row, in points of the design: set in the window's own font at the row's size, and rounded up to a whole point as the
/// layout takes a line of text, so that a part that is said to fit by this measure is not cut by the layout (`narrow::one_line`).
pub(super) fn row_words(window: &Window, text: &str) -> f32 {
    let run = window.text_style().to_run(text.len());
    f32::from(window.text_system().shape_line(SharedString::from(text.to_string()), px(ROW), &[run], None).width).ceil() / crate::scale::factor()
}

/// How wide a part of the row is drawn whole: the marks that stand before its words (`lead`, as many points as they take with the gaps after them), the
/// words (`words`, `row_words`) and what stands after them (`tail`, the caret of a door with its gap), with the room at the sides.
pub(super) fn part_width(lead: f32, words: f32, tail: f32) -> f32 {
    (2.0 * PART_SIDE + lead + words + tail).min(PART_MOST)
}

/// The words of the row that are no door: a glyph, words, with nothing to press, no tip and no stop of the Tab key.
pub(super) fn plain_words(name: &'static str, parts: Vec<AnyElement>, ink: gpui_kit::Hsla) -> AnyElement {
    named(
        div()
            .h(px(crate::controls::HIT))
            // A part of the row that is wider than its line shrinks to it and cuts its words (`min_w_0`), so that none of it leaves a narrow pane: the glyphs
            // and the marks keep their size (`flex_none` in themselves), and the words are what gives.
            .flex_shrink_1()
            .min_w_0()
            .max_w(px(PART_MOST))
            .px(px(PART_SIDE))
            .flex()
            .items_center()
            .gap(px(PART_GAP))
            .text_size(px(ROW))
            .text_color(ink)
            .children(parts),
        move || name.to_string(),
    )
    .into_any_element()
}

impl ChatView {
    /// The window tells how to ask whether the head of this pane has a door for the agent. Without it the agent in the row is plain words.
    pub fn set_door_source(&mut self, source: DoorSource) {
        self.placing.door = Some(source);
    }

    /// The window tells how to ask whether a menu of this pane is open. While one is, the agent in the row has no tip: it would stand over the list that
    /// the name opened, as the name in the head has none then.
    pub fn set_menu_source(&mut self, source: DoorSource) {
        self.placing.menu_open = Some(source);
    }

    /// The window tells how to ask whether another computer is open beside this Mac. In a Small pane the row over the field says `This Mac` only where
    /// that tells one place from another (`room_row`).
    pub fn set_computers_source(&mut self, source: DoorSource) {
        self.placing.computers = Some(source);
    }

    /// The window tells how to ask whether the tab list beside the panes says the plan of an agent at its own foot in this frame. The plan is said in one place: where the list says it, the line
    /// under the field is not drawn (`limits_strip::plan`).
    pub fn set_list_limits_source(&mut self, source: LimitsSource) {
        self.placing.list_limits = Some(source);
    }

    /// The window tells how to ask how many Threads stand cut by a restart and offered to go on (see `CountSource`). Without it the Thread stands alone, and its strip has
    /// one button.
    pub fn set_cut_source(&mut self, source: CountSource) {
        self.placing.cut = Some(source);
    }

    /// How many Threads of the window stand cut by a restart and offered `Continue where it stopped` now, this one among them, as the window says; none where it has not said.
    pub(super) fn cut_together(&self, cx: &App) -> usize {
        self.placing.cut.as_ref().map_or(0, |count| count(cx))
    }

    /// The window tells how to ask whether this pane has a zoom to offer (it is not alone in its tab, and not zoomed already): the card of a Thread that
    /// has no room (`give_up`) has the button `Zoom pane` only then.
    pub fn set_zoom_source(&mut self, source: DoorSource) {
        self.placing.zoom = Some(source);
    }

    /// Whether `Zoom pane` would do something now: the window says (a pane that is alone in its tab, or zoomed already, has nothing to zoom to); where it has
    /// not said, the button is there, as the pane's menu has the line.
    pub(super) fn can_zoom(&self, cx: &App) -> bool {
        self.placing.zoom.as_ref().is_none_or(|zoom| zoom(cx))
    }

    /// The window tells where the list of agents of this Thread comes from: with it the first menu of the model's chip has the row `Agent`, and
    /// the agent in the row over the field of the empty Thread is the door to the same list.
    pub fn set_agents_source(&mut self, source: super::agent_list::AgentsSource) {
        self.placing.tabbed.set(None);
        self.placing.others.borrow_mut().clear();
        self.placing.agents = Some(source);
    }

    /// The same, for the menu of the model to be given.
    pub(super) fn agents_source(&self) -> Option<super::agent_list::AgentsSource> {
        self.placing.agents.clone()
    }

    /// Whether the first menu of the model has the row of tabs at its head (`agent_tabs::tabs`: two agents are ready in the window's list), as the button of the chip found when it
    /// was drawn last: the plan of the menu's height uses it, one frame late at the first draw, and the button asks for a new draw when the answer changes.
    pub(super) fn menu_tabbed(&self) -> bool {
        self.placing.tabbed.get().is_some_and(|(_, tabbed)| tabbed)
    }

    /// The window switched this Thread to another agent with a row of the first menu's tabs and carried no model: the first menu opens by itself, once, when the chip is drawn
    /// (and the person has not begun to write), so that the model of the new agent is chosen where the person was.
    pub(crate) fn want_model_menu(&self) {
        self.placing.wish.set(super::agent_tabs::Wish::Asked(std::time::Instant::now()));
    }

    /// What is wished of the first menu, for a test to read.
    #[cfg(test)]
    pub(crate) fn model_menu_wish(&self) -> super::agent_tabs::Wish {
        self.placing.wish.get()
    }

    /// The window tells where the tiles of the new tab's page come from (`start_page`): the agents that are here in an order that does not follow the
    /// choice, so that a tile never moves under the pointer when it is pressed. A Thread with no source can never be a page.
    pub fn set_start_source(&mut self, source: super::agent_list::AgentsSource) {
        self.placing.start = Some(source);
    }

    /// The same, for the page to be given.
    pub(super) fn start_source(&self) -> Option<super::agent_list::AgentsSource> {
        self.placing.start.clone()
    }

    /// Whether a menu of the pane is open: a tip that is on its way is not taken back by GPUI, so what has a tip leaves it off while one is.
    pub(super) fn pane_menu_open(&self, cx: &App) -> bool {
        self.placing.menu_open.as_ref().is_some_and(|open| open(cx))
    }

    /// The window tells where the agent that a Thread stopped at its limit can go on with comes from: the limit line has its button where there is one.
    pub fn set_next_agent_source(&mut self, source: crate::chat_states::continue_with::NextSource) {
        self.placing.next = Some(source);
    }

    /// The window tells how the way to the agent's own screen is named in the words of this Thread (the head's button, or its key where the person hid
    /// the button). Without it the words name the button, as they always did.
    pub fn set_screen_way_source(&mut self, source: ScreenWaySource) {
        self.placing.screen_way = Some(source);
    }

    /// The way that the words of this Thread name for the agent's own screen now.
    pub(super) fn screen_way(&self, cx: &App) -> crate::chat_offer::ScreenWay {
        self.placing.screen_way.as_ref().map_or(crate::chat_offer::ScreenWay::Button, |source| source(cx))
    }

    /// What the window says this Thread could go on with when its own agent cannot go on: none where the window has not said how to ask and where the Thread
    /// is not to be switched from here; otherwise every agent that is ready (`Next::ready`, which may be nobody).
    pub(super) fn next_ways(&self, cx: &App) -> Option<crate::chat_states::continue_with::Next> {
        self.placing.next.as_ref()?(cx)
    }

    /// The agent that this Thread can go on with, when it is stopped at a limit that no account of its own agent gets round: none where the window has
    /// not said how to ask, where the Thread is not to be switched from here, where no other agent is ready, and where the agent that stopped says it has
    /// room again (the limit lifted: the retry is the way on).
    pub(super) fn next_agent(&self, cx: &App) -> Option<crate::chat_states::continue_with::Ready> {
        let next = self.next_ways(cx).filter(|next| !next.lifted)?;
        next.ready.into_iter().next()
    }

    /// What a card that asks to sign in says of going on with another agent (`ask_card::WayOn`), from what the window says is ready: the button for the first
    /// of the agents, which the chevron beside it opens with the rest (`agent_list`), where an agent is ready; one line that says so, where none is; and nothing
    /// where the window cannot switch this Thread or has not said how to ask. Every agent that is here stands in the list, the one that asks to sign in never.
    pub(super) fn sign_in_way_on(&self, cx: &App) -> super::ask_card::WayOn {
        use super::agent_list::{AgentList, AgentRow};
        use super::ask_card::WayOn;
        let Some(next) = self.next_ways(cx) else {
            return WayOn::Unsaid;
        };
        let Some(first) = next.ready.first() else {
            return WayOn::Nobody;
        };
        let label = crate::chat_states::Action::ContinueWith(first.vendor).label().into_owned();
        let rows = next
            .ready
            .iter()
            .map(|ready| AgentRow {
                id: ready.id.clone(),
                name: ready.name.clone(),
                word: String::new(),
                command: String::new(),
                note: String::new(),
                lacks: String::new(),
                in_use: false,
                open: 0,
            })
            .collect();
        WayOn::Agents { label, list: AgentList { rows, ..AgentList::default() } }
    }

    /// The list of offers is `list_height` tall for the rows it shows (the same ones `offers_list` draws), when one is open.
    pub(super) fn open_list_height(&self) -> Option<f32> {
        let offering = self.offering.as_ref()?;
        // A head stands over each part of the list where it has more than one, and over the earlier Threads (see `Section::parted`), as
        // `offers_list` draws them.
        let sections = slash_doors::sections(&offering.rows, &offering.doors);
        let parted = slash_doors::parted(&sections);
        let mut under = None;
        let mut heads = 0;
        let mut shown = 0;
        for section in offering.in_sight().map(|at| &sections[at]) {
            if parted && section.is_some_and(|section| under != Some(section)) {
                heads += 1;
            }
            under = *section;
            shown += 1;
        }
        let manage = offering.word.kind == chat_offer::Kind::Command;
        Some(super::view_offers::popover_height(shown, heads, manage))
    }

    /// Whether the room asks for the field in the middle of the pane in this frame (`chat_states::field_wants_middle`): the empty room that is
    /// the plain one, or the start of a Thread in which nothing was said, as long as no state covers it. Whatever the start puts into the log
    /// by itself (a quiet note, the notice of an extension) is no word said, and a Thread that began anew, or that was asked to go back to a
    /// session and is in it still (`b51`), has the field at the foot from its first frame: the field of a Thread in which nothing was said
    /// stays where it first stood.
    pub(super) fn wants_middle(&self, cx: &App) -> bool {
        self.states.read(cx).start(cx).field_in_middle
    }

    /// Where the field stands in this frame (see `stand`): the last frame's measures say how far under the top of the pane the list of
    /// offers would stand from.
    pub(super) fn field_stands(&mut self, wants_middle: bool, lift: f32) -> Stand {
        let marks = self.placing.marks.clone();
        let anchor = marks.top.get().zip(marks.anchor.get()).map(|(top, anchor)| crate::scale::design(anchor - top));
        let list = self.open_list_height().or_else(|| self.menu_list());
        let stood = stand(&mut self.placing.dropped, wants_middle, list, anchor, lift);
        self.placing.middle = stood == Stand::Middle;
        stood
    }

    /// What a menu of the footer that is open stands for as a list that the field must clear (`stand`): only a menu with no place in the middle
    /// of the pane, over its chip or under it (`menu_place_of`). A menu that has one does not move the field.
    fn menu_list(&self) -> Option<f32> {
        let open = self.placing.open.filter(|open| open.way == MenuPlace::Glide)?;
        Some(menu_list_for(open.tall, self.chip_geometry().0))
    }

    /// How far under the top of the card the thing that the menu of a chip clears begins, and how high it is: every chip stands in the card (in the row or in the bottom row of
    /// the stacked card) and its menu clears the CARD, so the card is the thing (`model_menu_gap` holds the menu that far from the chip).
    fn chip_geometry(&self) -> (f32, f32) {
        (0.0, self.card_now())
    }

    /// How far over the top of a chip of the card's row a list is held where it opens over the chip, so that it clears the card's top edge (`model_menu_gap`).
    pub(super) fn above_card_gap(&self) -> f32 {
        model_menu_gap(MenuPlace::Above, self.row.shape, self.card_now())
    }

    /// How high the card is now, in points of the design: as the last frame drew it, and at rest in its shape before one did.
    pub(super) fn card_now(&self) -> f32 {
        let drawn = crate::scale::design(self.row.card.drawn.get());
        if drawn > 0.0 { drawn } else { field::rest_height(self.row.shape) }
    }

    /// Where the menu of the chip `at`, `menu` tall (`newroom::menus`), opens: the place it was given when it was opened, while it is open (a
    /// menu does not turn over under the pointer), else the place the last frame's measures say. Over the chip where the field is not in the
    /// middle of the pane, as in every Thread, and where no frame has measured the middle yet.
    pub(super) fn menu_way(&self, at: usize, menu: f32) -> MenuPlace {
        if let Some(open) = self.placing.open.filter(|open| open.at == at) {
            return open.way;
        }
        let marks = &self.placing.marks;
        match (self.placing.middle, marks.top.get(), marks.anchor.get(), self.rest.marks.pane_bottom()) {
            (true, Some(top), Some(card), Some(foot)) => {
                let (under, chip) = self.chip_geometry();
                menu_place_of(crate::scale::design(card - top), crate::scale::design(foot - card), menu, under, chip)
            }
            _ => MenuPlace::Above,
        }
    }

    /// Where the first menu with its row of tabs opens and how many rows tall its list is made, for the menu of the chip `at`: the list gives rows up (down to the least that
    /// `rows` allows) before the menu gives up its place over the chip. `tall` says how tall the menu is by its plan for a list of that many rows. A menu that fits over its chip with
    /// the whole list keeps the whole list; one that does not is given the most rows that fit, so that the field of an empty Thread stays where it is (the owner's A869: a menu that
    /// was a row too tall for the room over its chip threw the field down to the foot, and up again when the menu was shut). Only where no number of rows has a place does the
    /// menu go where it went before (`MenuPlace::Glide`, with the whole list). While the menu is open it keeps what it was given.
    pub(super) fn menu_fit(&self, at: usize, rows: std::ops::RangeInclusive<usize>, tall: impl Fn(usize) -> f32) -> (MenuPlace, usize, f32) {
        if let Some(open) = self.placing.open.filter(|open| open.at == at)
            && let Some(kept) = open.rows
        {
            return (open.way, kept, open.tall);
        }
        let (least, most) = (*rows.start(), *rows.end());
        for rows in (least..=most).rev() {
            let way = self.menu_way(at, tall(rows));
            if way != MenuPlace::Glide {
                return (way, rows, tall(rows));
            }
        }
        (self.menu_way(at, tall(most)), most, tall(most))
    }

    /// Where the menu of a chip that fits neither over its chip nor under it opens instead (`menu_clamp`), and how tall it is let be there. A menu that has a place is not touched. The
    /// model's chip has two menus, the first menu (`model_chip`) and, where the agent has nothing else to show, its one list (`setting_chip_as`, held to the room by
    /// `model_menu::chip_list_menu`), and both are asked here (the owner's A984a: the list was left out and brought the field down).
    pub(super) fn menu_clamped(&self, _at: usize, way: MenuPlace, tall: f32) -> (MenuPlace, Option<f32>) {
        if way != MenuPlace::Glide {
            return (way, None);
        }
        let marks = &self.placing.marks;
        let (true, Some(top), Some(card), Some(foot)) = (self.placing.middle, marks.top.get(), marks.anchor.get(), self.rest.marks.pane_bottom()) else { return (way, None) };
        let (under, chip) = self.chip_geometry();
        match menu_clamp(crate::scale::design(card - top), crate::scale::design(foot - card), tall, under, chip) {
            Some((place, room)) => (place, Some(room)),
            None => (way, None),
        }
    }

    /// The room the open menu was clamped to, if it was (`menu_clamped`): what the menu's panel is held to, so that it scrolls.
    pub(super) fn open_limit(&self) -> Option<f32> {
        self.placing.open.and_then(|open| open.limit)
    }

    /// How tall the menu that is open was planned to be (`menu_fit`, `menus::first_tabbed`): the plan is the tallest state of the first menu, which is its own agent's tab with the rows under its head,
    /// and the menu keeps that height under every tab, so that the row of tabs stands where it stood when the menu opened and the body under it is what changes.
    pub(super) fn open_tall(&self) -> Option<f32> {
        self.placing.open.map(|open| open.tall)
    }

    /// A menu of the footer was opened or shut. `at`, `way` and `tall` are what the chip knew when it was drawn (`menu_way`). One that has a
    /// place in the middle of the pane leaves the field where it is; one that has none (`MenuPlace::Glide`) is as much in the way of the head
    /// as a list of offers is, and the field stands by the same rule (`field_stands`).
    #[allow(clippy::too_many_arguments)]
    pub(super) fn menu_changed(&mut self, open: bool, at: usize, way: MenuPlace, tall: f32, rows: Option<usize>, limit: Option<f32>, cx: &mut Context<Self>) {
        let was = (self.placing.menu, self.placing.open);
        if open {
            self.placing.open = Some(OpenMenu { at, way, tall, rows, limit });
        } else if self.placing.open.is_some_and(|open| open.at == at) {
            self.placing.open = None;
        }
        self.placing.menu = self.placing.open.is_some();
        if was != (self.placing.menu, self.placing.open) {
            cx.notify();
        }
    }

    /// Where the menu of the footer that is open was told to open and how tall it was taken to be, for a window test to hold to what is drawn.
    #[cfg(test)]
    pub(super) fn open_menu(&self) -> Option<(MenuPlace, f32)> {
        self.placing.open.map(|open| (open.way, open.tall))
    }

    /// A mark in the top of the pane, for a frame in which the field stands in the middle to say where the pane begins and how high the room
    /// over the block is.
    pub(super) fn top_mark(&self) -> AnyElement {
        let marks = self.placing.marks.clone();
        corner_mark(move |bounds| {
            marks.top.set(Some(f32::from(bounds.top())));
            marks.height.set(Some(f32::from(bounds.size.height)));
        })
    }

    /// What the composer says of itself when its children are laid out: where its top is drawn, and nothing where the field stands in the middle
    /// (see `field_room`). `lift` is how high the strip docked on the card's top edge stands over the composer.
    pub(super) fn foot_listener(&self, middle: bool, lift: f32) -> impl Fn(Vec<gpui_kit::Bounds<gpui_kit::Pixels>>, &mut Window, &mut App) + 'static {
        let marks = self.placing.marks.clone();
        move |bounds, _, _| marks.foot.set(if middle { None } else { bounds.first().map(|bounds| (f32::from(bounds.origin.y), lift)) })
    }

    /// How much room the Thread keeps at the foot of its pane, from the Thread's own foot up to the top of what is drawn there: the field, what is
    /// docked over it and the strip that is docked on its top edge, with what stands under them, in points of the design. None while the
    /// field stands in the middle of the pane (an empty Thread) and before the first frame. The window asks it to put a note over the field and not
    /// over its buttons. Both ends are read where they were drawn, in the window, so that nothing between them has to be known.
    pub fn field_room(&self) -> Option<f32> {
        let (top, lift) = self.placing.marks.foot.get()?;
        let room = self.rest.marks.pane_bottom()? - top;
        (room > 0.0).then(|| crate::scale::design(room) + lift)
    }

    /// How high the room is over the block that stands in the middle of the empty Thread (the field, the row over it and the starters under it), in points of the design, as the last frame that had the field there
    /// measured it, and the same room stands under the block: the veil of a scene is a plate round that block and not a band down the whole card (`scene_veil::plate`). None before such a frame.
    pub(super) fn block_room(&self) -> Option<f32> {
        self.placing.marks.height.get().map(crate::scale::design)
    }

    /// Where the top of the row over the field was drawn in the last frame, in real points from the top of the window: none where the Thread has no such row (the field stands at the foot of
    /// a Thread that has been talked in, or the pane is too low to hold the row). What stands over the field there is controls, and the bar over the words of the field stands over them.
    pub(super) fn row_top(&self) -> Option<f32> {
        self.placing.marks.row_top.get()
    }

    /// What the pane has for the starters that hang under the field, as the last frame measured it (`chat_states::starters`): the room under the block, which is as much as the
    /// room over it (`top_mark` reads that one), and the line that the chips wrap in, the column that the field stands in less what it keeps at each side. None until a frame has
    /// laid the block out and measured the pane.
    pub(super) fn starters_room(&self) -> Option<chat_states::starters::Room> {
        let (over, width) = (self.placing.marks.height.get()?, self.thread_width()?);
        Some(chat_states::starters::Room { under: crate::scale::design(over), line: (width - 2.0 * self.column_margin()).clamp(0.0, column_cap()) })
    }

    /// A mark in what the list of offers stands on, for a frame in which the field stands in the middle to say where that begins: where it is
    /// laid out, which is where it is drawn but for the move of the field that is on its way (`Marks::slid`).
    pub(super) fn anchor_mark(&self) -> AnyElement {
        let marks = self.placing.marks.clone();
        corner_mark(move |bounds| marks.anchor.set(Some(f32::from(bounds.top()) - marks.slid.get())))
    }

    /// `card` (what the list of offers stands on and the field is in) made known to the glide of the field by its box, where motion is wanted.
    pub(super) fn card_known(&self, card: Div) -> AnyElement {
        if widgets::moves() { slide::seen(card, &self.placing) } else { card.into_any_element() }
    }

    /// What the root holds for the field in this frame, where it stands in the middle (`middle`) or at the foot: the block of the room with
    /// its spacer, or the composer alone. Where motion is wanted the field comes drawn from where it was drawn last (`slide`), with the
    /// list of offers or the menu that is open over it kept under the head while it moves; where it is not, the field is where it stands.
    pub(super) fn field_placed(&self, middle: bool, assistant_start: Placement, composer: Div, hang: Option<AnyElement>, lift: f32, screen_over_row: bool, window: &Window, cx: &mut Context<Self>) -> Vec<AnyElement> {
        if !middle {
            self.placing.marks.row_top.set(None);
        }
        let mut placed = if middle { self.in_the_middle(assistant_start, composer, hang, lift, screen_over_row, window, cx) } else { vec![composer.into_any_element()] };
        if !widgets::moves() {
            self.placing.slide.borrow_mut().forget();
            self.placing.marks.slid.set(0.0);
            return placed;
        }
        let keep = self.open_list_height().or_else(|| self.menu_list()).map(|list| crate::scale::lens(S2 + lift + list));
        let field = placed.remove(0);
        placed.insert(0, slide::wrap(field, if middle { Stand::Middle } else { Stand::Foot }, keep, &self.placing));
        placed
    }

    /// What the row says of this Thread.
    pub(super) fn room_facts(&self, cx: &App) -> Facts {
        let terminal = self.terminal.read(cx);
        let agentless = terminal.chat().is_some_and(|log| log.agentless);
        let (said, said_cwd) = terminal.chat().map(|log| (log.who.trim().to_string(), log.cwd.clone())).unwrap_or_default();
        let who = if said.is_empty() { terminal.chat_command().and_then(chat_states::who_of_command).unwrap_or_default() } else { said };
        let home = crate::os_paths::home_var().and_then(|home| home.into_string().ok());
        let full = if said_cwd.is_empty() { self.agent_root(cx).map(|root| root.to_string_lossy().into_owned()).unwrap_or_default() } else { said_cwd };
        let path = shown_path(&full, home.as_deref());
        // The branch is read once for each folder by `surroundings`, which the footer of this frame has asked already, and kept under the folder of the disk.
        let on_disk = self.branch_folder(cx);
        let branch = self.cached_branch.as_ref().and_then(|(cwd, branch)| (self.local && *cwd == on_disk).then(|| branch.clone()).flatten());
        let who = if agentless { tr!("Choose an agent").to_string() } else if who.is_empty() { tr!("The agent").to_string() } else { who };
        Facts { who, agentless, folder: folder_of(&path), branch, computer: self.machine.clone(), this_mac: self.this_mac.clone() }
    }

    /// The row's door for a Thread that has no agent yet (`ChatLog::agentless`): a plain mark of an agent and `Choose an agent`, and where the pane's head has a door, the door itself (a caret, a tip, a
    /// stop of the Tab key with its ring, and a press that asks the window for the same door at this place: `ChatEvent::HandOff`). A Thread that has its agent has no such door in the row: the agent
    /// was chosen, it is named in the tab and the head, and it is changed from the first menu of the model (its row of tabs) or by the head's own door.
    fn agent_door(&self, facts: &Facts, cx: &mut Context<Self>) -> AnyElement {
        let (who, theme) = (facts.who.as_str(), self.theme);
        let ink = dim(theme);
        let mark = glyph(assets::BOT, crate::controls::ICON_SMALL, ink).into_any_element();
        let name = div().min_w_0().truncate().child(SharedString::from(who.to_string())).into_any_element();
        let door = self.has_door(cx);
        if !door {
            return plain_words("chat-new-agent", vec![mark, name], ink);
        }
        let caret = glyph(assets::CHEVRON_DOWN, crate::controls::ICON_SMALL, theme.text_faint).into_any_element();
        let (hover, pressed) = (design::hover(&theme, Tone::Raised), design::pressed(&theme, Tone::Raised));
        let (marks, me) = (self.placing.marks.clone(), cx.entity().downgrade());
        let handle = self.stop_handle("chat-new-agent", cx);
        let element = div()
            .id("chat-new-agent")
            .relative()
            .h(px(crate::controls::HIT))
            // The door shrinks and cuts its name in a pane that is narrower than it: its arrow (a glyph that keeps its size) stays inside the pane.
            .flex_shrink_1()
            .min_w_0()
            .max_w(px(PART_MOST))
            .px(px(PART_SIDE))
            .flex()
            .items_center()
            .gap(px(PART_GAP))
            .shaped(Form::Control)
            .cursor_pointer()
            .text_size(px(ROW))
            .text_color(ink)
            .map(|door| crate::controls::fade_fill_with_press(door, hover))
            .active(move |style| style.bg(pressed))
            .child(mark)
            .child(name)
            .child(caret)
            .child(mark_of_door(marks.clone()))
            .on_click(move |event, _, cx| {
                // The door opens under the control, whether it was pressed with the mouse or with Enter.
                let at = marks.door.get().unwrap_or_else(|| event.position());
                me.update(cx, |_, cx| cx.emit(ChatEvent::HandOff(at))).ok();
            });
        // GPUI does not take back a tip that is on its way when the name is pressed, so the tip is not on the element at all in the frames while a menu of
        // the pane is open (a tip that was due to come stands nowhere then), as it is not on the name in the head.
        let menu_open = self.placing.menu_open.as_ref().is_some_and(|open| open(cx));
        let element = crate::controls::key_stop(element, &handle, "chat-new-agent", &theme)
            .when(!menu_open, |element| element.tooltip(widgets::tip_with(tr!("Switch agent\u{2026}").to_string(), who.to_string(), theme)));
        named(element, || "chat-new-agent".to_string()).into_any_element()
    }

    /// A chip of the row that opens a list of the window's: the folder, or where it runs (`build321_new_tab_pickers_work`, the owner's A931d: «эти кнопки директории и машины они вообще хоть где то
    /// работают? у меня нигде не кликаются»). The words and a caret after them, a hairline round them as the same two chips of the new tab's page have, a stop of the Tab key with its
    /// ring, and a press (or Return, or Space) that asks the window for the list under the chip: `ask` is told the foot of the chip as the last frame laid it out (`at`), so that the list hangs
    /// from it for the keyboard as for the mouse. The window keeps the list inside this pane (`Workspace::open_picker`).
    fn room_picker(
        &self,
        name: &'static str,
        parts: Vec<AnyElement>,
        ask: fn(gpui_kit::Point<gpui_kit::Pixels>) -> ChatEvent,
        at: fn(&Marks) -> &Cell<Option<gpui_kit::Point<gpui_kit::Pixels>>>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = self.theme;
        let fill = design::fill(&theme, Tone::Card);
        let (hover, pressed) = (design::hover(&theme, Tone::Card), design::pressed(&theme, Tone::Card));
        let caret = glyph(assets::CHEVRON_DOWN, crate::controls::ICON_SMALL, theme.text_faint).into_any_element();
        let (marks, me) = (self.placing.marks.clone(), cx.entity().downgrade());
        let drawn = marks.clone();
        let handle = self.stop_handle(name, cx);
        let element = div()
            .id(name)
            .relative()
            .h(px(crate::controls::HIT))
            // The chip shrinks and cuts its words in a pane that is narrower than it (`min_w_0`): its pictures and its caret keep their size and stay inside the pane.
            .flex_shrink_1()
            .min_w_0()
            .max_w(px(PART_MOST))
            .px(px(PART_SIDE))
            .flex()
            .items_center()
            .gap(px(PART_GAP))
            .shaped(Form::Control)
            .bg(fill)
            .edged(design::edge_on(&theme, fill))
            .cursor_pointer()
            .text_size(px(ROW))
            .text_color(dim(theme))
            .map(|chip| crate::controls::fade_fill_with_press(chip, hover))
            .active(move |style| style.bg(pressed))
            .children(parts)
            .child(caret)
            .child(corner_mark(move |bounds| {
                at(&drawn).set(Some(bounds.bottom_left() + gpui_kit::point(gpui_kit::px(0.0), gpui_kit::px(2.0 - drawn.slid.get()))));
            }))
            .on_click(move |event, _, cx| {
                // The list opens under the chip, whether it was pressed with the mouse or with Return or Space.
                let place = at(&marks).get().unwrap_or_else(|| event.position());
                me.update(cx, |_, cx| cx.emit(ask(place))).ok();
            });
        // No tip: one that is on its way when the list under the chip opens is not taken back by GPUI, and the caret says what the chip is.
        named(crate::controls::key_stop(element, &handle, name, &theme), move || name.to_string()).into_any_element()
    }

    /// Whether the pane's head has a door for the agent (`DoorSource`): the agent in the row is a button then, and has a caret after its name.
    fn has_door(&self, cx: &App) -> bool {
        self.placing.door.as_ref().is_some_and(|door| door(cx))
    }

    /// How wide the door of a Thread with no agent is drawn whole: its mark, its words and, where the head has a door for it, the caret after it (`agent_door`).
    fn agent_width(&self, facts: &Facts, window: &Window, cx: &App) -> f32 {
        let caret = if self.has_door(cx) { PART_GAP + crate::controls::ICON_SMALL } else { 0.0 };
        part_width(crate::controls::ICON_SMALL + PART_GAP, row_words(window, &facts.who), caret)
    }

    /// The row over the field: the folder and the branch, where it runs, and the agent. It is a row that wraps (in a pane as narrow as the
    /// phone's the agent is on a second line) and stands left under the edge of the field. The gap under it, 8 points over the field or over the strip that is docked
    /// on the card's top edge (the working line and the chips), where there is one, is the block's own (`in_the_middle`): it gives way where the pane is too low for the block, and
    /// the row itself gives way after it, last of what the block holds (`GIVES_LAST`, b1893). Where the pane is lower than the row, that gap and the card together the block
    /// does not hold the row at all (`row_stands`, fix435): a row is whole or it is not there, and it is never drawn with its lower half behind the card.
    ///
    /// In a Small pane (a pane of 200 to 279 points, a Thread of 174 to 253) it is ONE line, the folder and the agent (the study's Q4, `build160_thread_narrow_rest`):
    /// the branch is left out, and the place is said only where it tells one place from another, that is where the Thread runs on another computer or the
    /// window has another computer open (`This Mac` beside no other is a word that says nothing). The parts that stand in the line are the first of them that fit it
    /// whole, the agent first, then the place, then the folder (b972, `narrow::one_line`): the agent is the one door of the row and is cut by the line only
    /// where it alone is longer than it, and the folder or the place is not there where it does not fit beside it, so that no name is cut to `a…`; and a part
    /// that does not fit takes the parts after it with it, so that a pane that is wider never has fewer of them (b996). The parts
    /// that stand cut their words to the line they are on (`plain_words`, `agent_door`) all the same, as they do in a pane as narrow as the phone's.
    /// The chip of `isolation` is in a Small pane only where a worktree is chosen or being made, and where it does not fit beside the agent the row wraps
    /// and it stands on a line of its own: a person has to see where the work will run before the first message.
    fn room_row(&self, screen_over_row: bool, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let facts = self.room_facts(cx);
        let theme = self.theme;
        let (ink, faint) = (dim(theme), theme.text_faint);
        let small = self.narrow_class() <= narrow::Class::Small;
        let word = |text: String| div().min_w_0().truncate().child(SharedString::from(text)).into_any_element();
        // The Mac's own word is the one the person gave it (`this_mac`, b902), not a literal: main made it a name, build160 made the place a thing that
        // a Small pane may leave out.
        let (place_glyph, place_words) = match &facts.computer {
            Some(name) => (assets::SERVER, name.clone()),
            None => (crate::this_computer::picture(), facts.this_mac.clone()),
        };
        let said = !small || facts.computer.is_some() || self.placing.computers.as_ref().is_some_and(|open| open(cx));
        // The chip that says where the work will run (`isolation`): in a Small pane only where a worktree is chosen, the one thing that is not the usual.
        self.isolation_ask(cx);
        let isolation = self.isolation_now(cx).filter(|isolation| super::isolation::stands(isolation, small));
        let (mut show_place, mut show_folder, mut show_chip) = (said, true, isolation.is_some());
        // A Small pane whose chip does not fit beside the agent still shows it, on a line of its own: where a worktree is chosen a person has to see it.
        let mut wraps = false;
        if small && let Some(wide) = self.thread_width() {
            // In the order that they matter: the door of a Thread with no agent, the chip where a worktree is chosen, the place where it is said, the folder.
            let marks = crate::controls::ICON_SMALL + PART_GAP;
            let mut widths: Vec<f32> = facts.agentless.then(|| self.agent_width(&facts, window, cx)).into_iter().collect();
            let chip_at = isolation.as_ref().map(|isolation| {
                widths.push(self.isolation_width(isolation, window));
                widths.len() - 1
            });
            // The folder and the place are controls now, each with a caret after its words (`room_picker`), as the agent's door is.
            let caret = PART_GAP + crate::controls::ICON_SMALL;
            let place_at = said.then(|| {
                widths.push(part_width(marks, row_words(window, &place_words), caret));
                widths.len() - 1
            });
            widths.push(part_width(marks, row_words(window, &facts.folder), caret));
            let kept = narrow::row_parts(wide, S1, &widths);
            show_folder = kept[kept.len() - 1];
            show_place = place_at.is_some_and(|at| kept[at]);
            wraps = chip_at.is_some_and(|at| !kept[at]);
            show_chip = chip_at.is_some();
        }
        let mut folder = vec![glyph(assets::FOLDER, crate::controls::ICON_SMALL, ink).into_any_element(), word(facts.folder.clone())];
        if let Some(branch) = facts.branch.clone().filter(|_| !small) {
            folder.push(named(div().min_w_0().max_w(px(90.0)).truncate().text_color(faint).child(SharedString::from(branch)), || "chat-new-branch".to_string()).into_any_element());
        }
        let place = show_place.then(|| {
            self.room_picker(
                "chat-new-where",
                vec![glyph(place_glyph, crate::controls::ICON_SMALL, ink).into_any_element(), word(place_words)],
                ChatEvent::PlaceMenu,
                |marks| &marks.place_at,
                cx,
            )
        });
        let folder = show_folder.then(|| self.room_picker("chat-new-folder", folder, ChatEvent::FolderMenu, |marks| &marks.folder_at, cx));
        let chip = isolation.filter(|_| show_chip).map(|isolation| self.isolation_door(&isolation, cx));
        in_column(
            div()
                .flex()
                .when(!small || wraps, |row| row.flex_wrap())
                .items_center()
                .gap(px(S1))
                .children(folder)
                .children(chip)
                .children(place)
                .children(facts.agentless.then(|| self.agent_door(&facts, cx)))
                .on_children_prepainted(self.row_listener()),
        )
        .flex_shrink(GIVES_LAST)
        .min_h_0()
        .px(px(self.column_margin()))
        // While a screen question, audio attachment or conversation stands over the field it is the one owner of this place: the row keeps its room (the card does not move) and is not drawn,
        // so nothing shows through the strip.
        .when(self.room_row_covered(screen_over_row, cx), |row| row.invisible())
        .into_any_element()
    }

    /// Whether a sheet is up over the Thread: the settings of omp, or the picker (omp's sessions and models). Both are modal.
    pub(super) fn a_sheet_is_up(&self) -> bool {
        self.omp_sheet.is_some() || self.picker_sheet.is_some()
    }

    /// The root's children for a field that stands in the middle: the row (where it stands whole: `row_stands`), the card of the field and, hanging from its foot, what is under it
    /// (`hang`: the starters, or the line of the start), all one block in the middle of the pane, and as much room under it as over it (to a
    /// point, which is the one that `pad_for` says). What hangs takes no room of its own, so that the field does not move when the starters
    /// come or go (a list is open, or one was sent).
    pub(super) fn in_the_middle(&self, assistant_start: Placement, composer: Div, hang: Option<AnyElement>, lift: f32, screen_over_row: bool, window: &Window, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let marks = &self.placing.marks;
        let margin = self.column_margin();
        let gap = crate::scale::lens(S2 + lift);
        let pad = pad_for(marks.height.get(), marks.padded.get(), gap - marks.gap.get());
        marks.padded.set(pad);
        marks.gap.set(gap);
        // The gaps of the block are children of their own that give way: in a pane lower than the block the block shrinks, and what it gives is, in this order, the 8 points
        // under the card (they are the composer's padding, which no eye sees), the 8 over the card down to the `lift` of the strip docked on its edge, and then the row over the field
        // (`GIVES_FIRST`, `GIVES_THEN`, `GIVES_LAST`). Where the block fits nothing moves; where it did not, the foot of the card was drawn past the pane's foot, where the
        // card of the Thread clips it (b1893: three Threads of one tab have a body of 103 points, and the row and the card alone are 104).
        let gap_over = div().h(px(S2 + lift)).min_h(px(lift)).flex_shrink(GIVES_THEN);
        let gap_under = div().h(px(S2)).min_h_0().flex_shrink(GIVES_FIRST);
        // The row is built only where it stands whole (`row_stands`): below that the block holds the card alone and the row is not drawn, instead of being squeezed to the few
        // points that are left and clipped through its words (fix435). The frames that measured the pane, the row and the card say it for this one, and a pane that is made
        // lower or higher takes the row away or brings it back in a frame of its own (`height_mark` asks for it); where all three fit nothing moves by a point.
        let stands = row_stands_now(&self.rest.marks, marks, lift);
        marks.stood.set(stands);
        let height_mark = self.height_mark(lift, cx);
        // The row is drawn where the pane has the room for it WHOLE (`stands`: the measure of the frames): it is the one place that says the folder, the branch and where the work runs in an
        // empty Thread, and the place where they are chosen (the line under the card is gone, the owner's A1395).
        // Keep the assistant's return control at the top when an overlay needs this row.
        let draws_row = stands && assistant_start != Placement::AtTop;
        if !draws_row {
            marks.row_top.set(None);
        }
        let block = named(
            div()
                .flex_initial()
                .min_h_0()
                .relative()
                .flex()
                .flex_col()
                .children(if !draws_row {
                    None
                } else if assistant_start == Placement::ByField {
                    self.addressee_head(margin, cx).map(|head| {
                        named(div().on_children_prepainted(self.row_listener()).child(head), || "chat-assistant-start".to_string()).into_any_element()
                    })
                } else {
                    Some(self.room_row(screen_over_row, window, cx))
                })
                .child(gap_over)
                .child(composer.pb(px(0.0)).child(height_mark))
                .child(gap_under)
                .children(hang.map(|hang| div().absolute().top(relative(1.0)).left_0().right_0().px(px(margin)).pt(px(S1)).child(in_column(div().child(hang))))),
            || "chat-state-room".to_string(),
        );
        // With a sheet up the block keeps its room and its place (the marks above and the padding go on as they were) and is not painted:
        // the sheet is modal and narrower than the field, and what stood out at its sides was the room (see the head of this file).
        let block = if self.a_sheet_is_up() { block.invisible() } else { block };
        let mut placed = vec![block.into_any_element(), div().flex_1().min_h_0().into_any_element()];
        if pad {
            placed.push(div().flex_none().h(px(1.0)).into_any_element());
        }
        placed
    }

    pub(super) fn assistant_row_visible(&self, lift: f32, screen_over_row: bool, cx: &Context<Self>) -> bool {
        row_stands_now(&self.rest.marks, &self.placing.marks, lift) && !self.room_row_covered(screen_over_row, cx)
    }

    fn room_row_covered(&self, screen_over_row: bool, cx: &Context<Self>) -> bool {
        screen_over_row || self.screen_hud_card(cx).is_some() || self.dictation_over_the_row() || self.call_over_the_row()
    }

    /// The listener that reads how high the row's parts stand (`Marks::row_high`): from the top of the highest to the foot of the lowest, where they were laid out, which is also what
    /// they need when the row's box is squeezed under them (a flex box that shrinks lays its children out whole and lets them overflow). The row's own box is not what is read.
    fn row_listener(&self) -> impl Fn(Vec<gpui_kit::Bounds<gpui_kit::Pixels>>, &mut Window, &mut App) + 'static {
        let marks = self.placing.marks.clone();
        move |parts, _, _| {
            let top = parts.iter().map(|part| f32::from(part.top())).fold(f32::INFINITY, f32::min);
            let foot = parts.iter().map(|part| f32::from(part.bottom())).fold(f32::NEG_INFINITY, f32::max);
            if foot > top {
                marks.row_high.set(Some(foot - top));
                marks.row_top.set(Some(top));
            }
        }
    }

    /// The mark in the composer that says how high the card of the field is (`Marks::card_high`) and, as the frame is laid out, whether the row should be drawn at all: when what the
    /// frames have measured says something other than what was built into this one (`Marks::stood`), the Thread is asked for one more frame, as `rest::Marks::asked` asks for its own.
    /// Everything it reads is independent of whether the row is there, so the frame after the change says the same again and the two do not take turns.
    fn height_mark(&self, lift: f32, cx: &Context<Self>) -> AnyElement {
        let (marks, rest, view) = (self.placing.marks.clone(), self.rest.marks.clone(), cx.entity().downgrade());
        gpui_kit::canvas(
            move |bounds, _, cx| {
                marks.card_high.set(Some(f32::from(bounds.size.height)));
                if row_stands_now(&rest, &marks, lift) != marks.stood.get() {
                    cx.defer(move |cx| {
                        view.update(cx, |_, cx| cx.notify()).ok();
                    });
                }
            },
            |_, _, _, _| {},
        )
        .absolute()
        .top_0()
        .left_0()
        .size_full()
        .into_any_element()
    }
}

/// The mark in the agent's door that says where its bottom left is, where it is laid out: a door that is pressed while the field glides
/// opens the hand-off where the door is going to be, and the move meets it there (`Marks::slid`).
fn mark_of_door(marks: Rc<Marks>) -> AnyElement {
    corner_mark(move |bounds| {
        let at = bounds.bottom_left() + gpui_kit::point(gpui_kit::px(0.0), gpui_kit::px(2.0 - marks.slid.get()));
        marks.door.set(Some(at));
    })
}

#[cfg(all(test, windows))]
mod windows_tests;
