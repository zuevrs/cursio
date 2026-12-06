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
