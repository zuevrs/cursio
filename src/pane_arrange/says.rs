//! What the window says of the panes that it arranged for a command line, or would not arrange: the words that the command line prints. They are English, as everything else that a command line says is, for a script or an agent
//! reads them and a person sees them in a terminal, never in the window. The window knows the facts (which tab, how much room), so it asks these functions for the sentence and holds none of its own.

use crate::layout::PaneId;
use crate::wire::Edge;

/// Where a pane stands against another, as a sentence says it.
pub fn where_it_stands(edge: Edge) -> &'static str {
    match edge {
        Edge::Left => "left of",
        Edge::Right => "right of",
        Edge::Up => "above",
        Edge::Down => "below",
    }
}

/// Whether a size is a width or a height, for the words of a resize.
pub fn way_of(wide: bool) -> &'static str {
    if wide { "width" } else { "height" }
}

// ---- split -------------------------------------------------------------------------------------------------------------------------

pub fn float_has_no_place_to_split(pane: PaneId) -> String {
    format!("pane {pane} floats over its tab and has no place in it to split: dock it first (Dock pane in its menu)")
}

pub fn no_room_to_split(pane: PaneId, edge: Edge, percent: u32, least: u32) -> String {
    format!("no room to split pane {pane} {}: the new pane would have {percent}% of its room, and each of the two keeps at least {least} points", edge.word())
}

pub fn split_behind_a_zoom(zoomed: PaneId) -> String {
    format!("the tab is zoomed on pane {zoomed}, so the new pane shows when the zoom is put back")
}

// ---- focus and zoom ----------------------------------------------------------------------------------------------------------------

pub fn has_the_keyboard(pane: PaneId) -> String {
    format!("pane {pane} has the keyboard")
}

pub fn in_front_and_the_keyboard_stays(pane: PaneId) -> String {
    format!("pane {pane} is in the tab in front (agents_may_focus is off, so the keyboard stays where it is)")
}

pub fn the_person_was_asked(pane: PaneId) -> String {
    format!("pane {pane}: the person was asked (agents_may_focus is off: the tab stays where it is, and the window shows a note with a Go button)")
}

pub fn float_has_no_zoom(pane: PaneId) -> String {
    format!("pane {pane} floats over its tab: a float has no zoom of its own (zoom the pane it floats over)")
}

pub fn back_among_the_panes(pane: PaneId) -> String {
    format!("pane {pane} is back among the panes of its tab")
}

/// `zoomed` is the pane that the tab has zoomed instead, where there is one.
pub fn not_zoomed(pane: PaneId, zoomed: Option<PaneId>) -> String {
    match zoomed {
        Some(now) => format!("pane {pane} is not zoomed (pane {now} is)"),
        None => format!("pane {pane} is not zoomed"),
    }
}

pub fn zoomed_already(pane: PaneId) -> String {
    format!("pane {pane} is zoomed already")
}

pub fn the_only_pane(pane: PaneId) -> String {
    format!("pane {pane} is the only pane of its tab, so it has all of it already")
}

pub fn zoom_would_hide_the_keyboard(pane: PaneId) -> String {
    format!("zooming pane {pane} would hide the pane that has the keyboard, and agents may not move it (agents_may_focus is off)")
}

pub fn is_zoomed(pane: PaneId) -> String {
    format!("pane {pane} is zoomed")
}

// ---- move and swap -----------------------------------------------------------------------------------------------------------------

pub fn float_cannot_be_moved(pane: PaneId) -> String {
    format!("pane {pane} floats over its tab: dock it first (Dock pane in its menu), and then it can be moved")
}

pub fn alone_in_its_tab_already(pane: PaneId) -> String {
    format!("pane {pane} is alone in its tab already")
}

pub fn in_a_tab_of_its_own(pane: PaneId) -> String {
    format!("pane {pane} is in a tab of its own")
}

pub const CANNOT_GO_BESIDE_ITSELF: &str = "a pane cannot go beside itself";

pub fn other_is_in_no_tab_to_go_beside(other: PaneId, pane: PaneId) -> String {
    format!("pane {other} is in no tab of the window that has pane {pane}, so pane {pane} cannot go beside it")
}

pub fn other_floats(other: PaneId) -> String {
    format!("pane {other} floats over its tab: a pane goes beside a pane that shares the room of its tab")
}

pub fn no_room_beside(other: PaneId, pane: PaneId, least: u32) -> String {
    format!("no room beside pane {other} for pane {pane}: each of the two keeps at least {least} points")
}

pub fn now_stands(pane: PaneId, edge: Edge, other: PaneId) -> String {
    format!("pane {pane} is now {} pane {other}", where_it_stands(edge))
}

pub const CANNOT_CHANGE_PLACES_WITH_ITSELF: &str = "a pane cannot change places with itself";

pub fn other_is_in_no_tab_to_swap_with(other: PaneId, pane: PaneId) -> String {
    format!("pane {other} is in no tab of the window that has pane {pane}, so they cannot change places")
}

pub fn float_cannot_change_places(pane: PaneId) -> String {
    format!("pane {pane} floats over its tab: dock it first (Dock pane in its menu), and then it can change places")
}

pub fn changed_places(pane: PaneId, with: PaneId) -> String {
    format!("pane {pane} and pane {with} changed places")
}

// ---- resize ------------------------------------------------------------------------------------------------------------------------

pub fn float_has_no_divider(pane: PaneId) -> String {
    format!("pane {pane} floats over its tab and has no divider to move")
}

pub fn was_resized(pane: PaneId) -> String {
    format!("pane {pane} was resized")
}

pub fn cannot_go_further(pane: PaneId, now: u32, way: &str, least: u32) -> String {
    format!("pane {pane} cannot go further that way: it is {now}% of the {way} of its tab, and each pane keeps at least {least} points")
}

pub fn not_that_share(pane: PaneId, now: u32, way: &str, percent: u32, least: u32) -> String {
    format!("pane {pane} is {now}% of the {way} of its tab, not {percent}%: the other panes keep at least {least} points each")
}

pub fn share_is(pane: PaneId, now: u32, way: &str) -> String {
    format!("pane {pane} is {now}% of the {way} of its tab")
}

// ---- tab rename --------------------------------------------------------------------------------------------------------------------

pub const THE_PERSON_IS_RENAMING: &str = "the person is renaming that tab right now";

pub const NO_NAME_FOR_A_TAB: &str = "that is no name for a tab: a name has a letter in it (`--clear` gives the tab its own name back)";

pub fn tab_is_called(pane: PaneId, name: &str) -> String {
    format!("the tab of pane {pane} is called {name}")
}

pub fn tab_has_its_own_name(pane: PaneId) -> String {
    format!("the tab of pane {pane} has its own name again")
}

// ---- equalize, park and float ------------------------------------------------------------------------------------------------------

pub fn panes_equalized(pane: PaneId) -> String {
    format!("the panes of the tab of pane {pane} have even shares now")
}

pub fn nothing_to_equalize(pane: PaneId) -> String {
    format!("pane {pane} is the only pane in the split of its tab, so there is nothing to share out")
}

pub fn is_parked(pane: PaneId) -> String {
    format!("pane {pane} is parked: it keeps running, out of its tab")
}

pub fn parked_already(pane: PaneId) -> String {
    format!("pane {pane} is parked already")
}

pub fn the_browser_stays_in_its_tab(pane: PaneId) -> String {
    format!("pane {pane} is the Browser, which stays in its tab: it is neither parked nor floated")
}

pub fn could_not_park(pane: PaneId) -> String {
    format!("pane {pane} could not be parked")
}

pub fn cannot_float(pane: PaneId) -> String {
    format!("pane {pane} cannot float now: a tab keeps at least one pane in its split and at most three floating ones")
}

/// A tab whose panes have less room across than a floating pane needs docks its floats, so the pane stays where it is: what to do is to give the window more width.
pub fn too_narrow_to_float(pane: PaneId) -> String {
    format!("pane {pane} cannot float now: the tab is too narrow for a floating pane, make the window wider")
}

pub fn floats_already(pane: PaneId) -> String {
    format!("pane {pane} floats already")
}

pub fn is_tiled_already(pane: PaneId) -> String {
    format!("pane {pane} is in the split of its tab already")
}

/// `floats` is what was asked: that the pane floats, or that it goes back into the split.
pub fn could_not_float(pane: PaneId, floats: bool) -> String {
    if floats { format!("pane {pane} could not be made to float") } else { format!("pane {pane} could not go back into the split of its tab") }
}

pub fn is_floating(pane: PaneId) -> String {
    format!("pane {pane} floats over its tab")
}

pub fn is_docked(pane: PaneId) -> String {
    format!("pane {pane} is back in the split of its tab")
}

// ---- tab move, pin and reopen ------------------------------------------------------------------------------------------------------

/// Which way along the tabs a tab was asked to go: `back` is toward the start of the list.
fn way_along(back: bool) -> &'static str {
    if back { "toward the start of the tabs" } else { "toward the end of the tabs" }
}

pub fn tab_stays(pane: PaneId, back: bool) -> String {
    format!("the tab of pane {pane} stays: there is no place for it to go {} (a pinned tab stays among the pinned, and one that is not among the rest)", way_along(back))
}

pub fn tab_moved(pane: PaneId, back: bool) -> String {
    format!("the tab of pane {pane} moved a place {}", way_along(back))
}

pub fn pin_is_so_already(pane: PaneId, pinned: bool) -> String {
    if pinned { format!("the tab of pane {pane} is pinned already") } else { format!("the tab of pane {pane} is not pinned") }
}

pub const UNPIN_IS_ASKED_FIRST: &str = "the person asked to be asked before a pin is taken off (Settings, General, Ask first), so the pin stays: unpin the tab in the window";

pub fn pin_is_now(pane: PaneId, pinned: bool) -> String {
    if pinned { format!("the tab of pane {pane} is pinned") } else { format!("the pin of the tab of pane {pane} is off") }
}

pub const THE_CLOSED_TAB_COMES_BACK: &str = "the tab that was closed last is back, and the tab in front stays in front";

pub const THE_CLOSED_TAB_COULD_NOT_COME_BACK: &str = "the tab that was closed last could not come back (the window shows a note that says why)";

// ---- focus toward a pane -----------------------------------------------------------------------------------------------------------

pub fn not_among_the_panes_to_step_to(pane: PaneId) -> String {
    format!("pane {pane} is not among the panes that the keys step through (it is put away, or hidden by a zoom)")
}

pub fn no_other_pane_to_go_to(pane: PaneId) -> String {
    format!("pane {pane} has no other pane in its tab to give the keyboard to")
}

pub fn no_pane_lies_there(pane: PaneId, edge: Edge) -> String {
    format!("no pane lies {} pane {pane}", where_it_stands(edge))
}
