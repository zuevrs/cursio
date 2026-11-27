//! The width of the work panel as the window lays it out (his A1089a, way B of the sessions study): a share of the room beside the list, half to begin with, never less than its least,
//! giving way to the panes' least and then going; the tree's own column in the Files tab; what a layout keeps of both. Pure sums and state, no window: the windows that read them are
//! `panel_memory_tests` and `panel_width_window_tests`.

use super::files_panel::{self, Made, dragged_width_with, fit_docks_with, share_of, tree_width, wanted_width};
use super::one_surface::{GROUND, Margins};
use super::tabs_side::FilesAt;
use super::*;
use crate::sidebar::Edges;

/// What stands open in the window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Open {
    Shut,
    Files,
    Changes,
    Full,
}

/// What a window lays out for the panes and the panel.
#[derive(Debug, PartialEq)]
struct Laid {
    /// The width of the panes (the Thread) beside the panel, or the whole room where the panel is shut or put away.
    panes: f32,
    /// The width of the panel as it is drawn: 0 where it is shut or has no room.
    panel: f32,
    /// The Files tab shows the tree: false on the other tabs and where there is no panel.
    tree: bool,
    /// The panel is open and has no room, so it hides itself.
    hides: bool,
    /// The panes are under the panel, which fills the window and leaves the list: the width of what it fills.
    fills: Option<f32>,
}

/// A window `window` wide laid as every window is (the gutter of 8 at a side with no list and between the cards, none at the list's side), with the list of the tabs 240 wide at the left or the tabs
/// along the top, and the panel as `open` says, with its share as it begins.
fn laid(window: f32, list: bool, open: Open) -> Laid {
    let edges = Edges { left: if list { crate::sidebar::WIDTH } else { 0.0 }, right: 0.0 };
    let (avail, margins) = (window - edges.list(), Margins::of(true, edges));
    let room = (avail - margins.across()).max(0.0);
    let wanted = (open != Open::Shut).then(|| wanted_width(None, room));
    let panel = fit_docks_with(avail, margins, wanted);
    let panes = room - if panel > 0.0 { panel + margins.between } else { 0.0 };
    let cards = tabs_side::room((window, 700.0), edges, 8.0, panel, margins, FilesAt::Right);
    Laid {
        panes,
        panel,
        tree: panel > 0.0 && open == Open::Files,
        hides: wanted.is_some() && panel == 0.0,
        fills: files_fill_of(open, &cards),
    }
}

fn files_fill_of(open: Open, cards: &tabs_side::Room) -> Option<f32> {
    (open == Open::Full).then(|| super::files_fill::fill_room(cards)).flatten().map(|rect| rect.w)
}

/// The windows of the study's pictures (900, 1280 and 1600 wide) and the two that a panel hides in (899, one point short, and 700), each with the list at the left and with the tabs along the
/// top, and the panel shut, open on the Files, open on the Changes and filling the window. The numbers are the sums by hand: the room is the window less the list (240) and the gutter
/// (8 at the list's side, 8 and 8 along the top), the panel is half of it rounded to a point, and the Thread keeps 320 at the least, which the panel gives up width for down to its own least (324).
#[test]
fn the_panes_and_the_panel_in_five_windows_with_the_list_and_with_the_strip_shut_on_files_on_changes_and_full_width() {
    // (window, list, the room, the panel as it is drawn, the panes beside it). The tree's own width in the Files tab was a column of this table (220 in every window with a panel):
    // it is gone with that size, rule 8, because the tab of the panel at its least (324) is the tree's whole, a file taking the tab instead (`files_columns`); that the Files tab has the tree is kept.
    let table: [(f32, bool, f32, f32, f32); 8] = [
        (900.0, true, 652.0, 324.0, 320.0),
        (900.0, false, 884.0, 442.0, 434.0),
        (1280.0, true, 1032.0, 516.0, 508.0),
        (1280.0, false, 1264.0, 632.0, 624.0),
        (1600.0, true, 1352.0, 676.0, 668.0),
        (1600.0, false, 1584.0, 792.0, 784.0),
        // One point short of the least Thread beside the least panel with the list: the panel hides, and the list stays.
        (899.0, true, 651.0, 0.0, 651.0),
        (700.0, true, 452.0, 0.0, 452.0),
    ];
    for (window, list, room, panel, panes) in table {
        let at = format!("{window} wide with {}", if list { "the list" } else { "the strip" });
        assert_eq!(laid(window, list, Open::Shut), Laid { panes: room, panel: 0.0, tree: false, hides: false, fills: None }, "{at}, shut: the Thread has the room");
        let hides = panel == 0.0;
        let files = Laid { panes, panel, tree: !hides, hides, fills: None };
        assert_eq!(laid(window, list, Open::Files), files, "{at}, on the Files");
        assert_eq!(laid(window, list, Open::Changes), Laid { tree: false, ..files }, "{at}, on the Changes: the same panel, with no tree column");
        // Full width: the panel and the room beside it are one, and the list stays where it is (the room is the window less the list, whatever the panel was).
        assert_eq!(laid(window, list, Open::Full).fills, (!hides).then_some(room), "{at}, full width");
    }
}

#[test]
fn the_panel_is_half_of_the_room_until_its_edge_is_taken_and_then_the_share_it_was_taken_to() {
    assert_eq!(wanted_width(None, 1000.0), 500.0);
    assert_eq!(wanted_width(Some(Made::Share(0.4)), 1000.0), 400.0);
    // A share is of the room: a window twice as wide takes the panel twice as wide.
    assert_eq!(wanted_width(Some(Made::Share(0.4)), 2000.0), 800.0);
    // No most: nine tenths is nine tenths (what limits it is the panes' least, `fit_docks_for`).
    assert_eq!(wanted_width(Some(Made::Share(0.9)), 1000.0), 900.0);
    // Never less than its least, whatever was made and whatever the room.
    assert_eq!(wanted_width(Some(Made::Share(0.1)), 1000.0), PANEL_LEAST);
    assert_eq!(wanted_width(None, 400.0), PANEL_LEAST);
    // A point is a whole one, as Cursor's `Math.round`: half of 1001 is 501.
    assert_eq!(wanted_width(None, 1001.0), 501.0);
    // A width from a layout of the days of points is the width until a frame has made it a share (under the least, the least).
    assert_eq!(wanted_width(Some(Made::Points(400.0)), 1000.0), 400.0);
    assert_eq!(wanted_width(Some(Made::Points(300.0)), 1000.0), PANEL_LEAST);
}

#[test]
fn a_share_is_of_the_room_and_a_room_that_is_nothing_has_none() {
    assert_eq!(share_of(500.0, 1000.0), Some(0.5));
    assert_eq!(share_of(2000.0, 1000.0), Some(1.0));
    assert_eq!(share_of(500.0, 0.0), None);
    assert_eq!(share_of(500.0, 0.5), None);
}

#[test]
fn the_panel_gives_up_width_for_the_least_panes_and_goes_under_its_own_least_and_the_list_never_gives_way() {
    let wanted = |avail: f32, margins: Margins| wanted_width(None, (avail - margins.across()).max(0.0));
    // With the list, in windows from 899 up to 1000: the panel keeps its share while the Thread has 320, gives up width for it down to 324, and is away one point under.
    let edges = Edges { left: crate::sidebar::WIDTH, right: 0.0 };
    let margins = Margins::of(true, edges);
    for window in 880..1000 {
        let avail = window as f32 - edges.list();
        let panel = fit_docks_with(avail, margins, Some(wanted(avail, margins)));
        let panes = avail - margins.across() - if panel > 0.0 { panel + margins.between } else { 0.0 };
        if window >= 900 {
            assert!(panel >= PANEL_LEAST - 0.01 && panes >= PANES_LEAST - 0.01, "{window} wide: the panel {panel} and the panes {panes} keep their least");
        } else {
            assert_eq!(panel, 0.0, "{window} wide: no room for the least beside the least, the panel hides itself");
        }
    }
    // The list is the window's own column and is not asked: the room the sums are made in is what is left of it, so a window narrow enough to hide the panel has the whole of its list.
    assert_eq!(laid(899.0, true, Open::Files).panes, 899.0 - crate::sidebar::WIDTH - margins.across());
}

#[test]
fn an_edge_taken_far_leaves_the_panes_their_least_and_the_panel_has_no_half_window_cap() {
    let avail = 1320.0;
    // Below its least it is its least, and nothing is made narrower.
    assert_eq!(dragged_width_with(5.0, avail, GROUND, PANES_LEAST), PANEL_LEAST);
    // Where the pointer is, and beyond half of the window, which it could not be before.
    assert_eq!(dragged_width_with(700.0, avail, GROUND, PANES_LEAST), 700.0);
    // As far as the panes allow, and not a point more.
    assert_eq!(dragged_width_with(5000.0, avail, GROUND, PANES_LEAST), avail - GROUND.across() - PANES_LEAST - GROUND.between);
    // A first head at the window's corner that needs more of the panes asks the panel for it.
    assert_eq!(dragged_width_with(5000.0, avail, GROUND, PANES_LEAST + 200.0), avail - GROUND.across() - PANES_LEAST - 200.0 - GROUND.between);
    // A window that has no room for it: its least, and never a panic.
    assert_eq!(dragged_width_with(900.0, 300.0, GROUND, PANES_LEAST), PANEL_LEAST);
}

#[test]
fn what_a_layout_says_of_the_width_is_read_with_the_share_first_and_written_as_the_share_with_half_left_out() {
    assert_eq!(Made::of_saved(Some(0.4), None), Some(Made::Share(0.4)));
    assert_eq!(Made::of_saved(None, Some(300.0)), Some(Made::Points(300.0)));
    assert_eq!(Made::of_saved(Some(0.4), Some(300.0)), Some(Made::Share(0.4)), "the share is the newer word");
    assert_eq!(Made::of_saved(None, None), None);
    // Not a share (a number that is no part of the room), and the width of the older key is what is left to read.
    for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, 0.0, -0.3, 1.5] {
        assert_eq!(Made::of_saved(Some(bad), None), None, "{bad}");
        assert_eq!(Made::of_saved(Some(bad), Some(300.0)), Some(Made::Points(300.0)), "{bad}");
    }
    // Not a width either.
    for bad in [f32::NAN, f32::INFINITY, 0.0, -5.0] {
        assert_eq!(Made::of_saved(None, Some(bad)), None, "{bad}");
    }
    // What is written: half is what the panel begins with, a share that is not is kept, and a width in points that no frame has made a share yet stays as it was read.
    assert_eq!(Made::saved(None), (None, None));
    assert_eq!(Made::saved(Some(Made::Share(0.5))), (None, None));
    assert_eq!(Made::saved(Some(Made::Share(0.5004))), (None, None));
    assert_eq!(Made::saved(Some(Made::Share(0.4))), (Some(0.4), None));
    assert_eq!(Made::saved(Some(Made::Points(300.0))), (None, Some(300.0)));
}

#[test]
fn a_layout_with_the_old_width_in_points_is_read_as_the_width_the_panel_begins_at() {
    let dock = |state: &State| files_panel::docks_saved(state).1;
    let old = dock(&State { files: true, files_width: Some(333.0), ..State::default() });
    assert_eq!((old.open, old.width, old.tree_width), (true, Some(Made::Points(333.0)), None));
    let new = dock(&State { files: true, files_width: Some(333.0), files_ratio: Some(0.4), files_tree_width: Some(260.0), ..State::default() });
    assert_eq!((new.width, new.tree_width), (Some(Made::Share(0.4)), Some(260.0)));
    // A tree width that is no width is none, and a layout with no word of either begins as the panel does.
    assert_eq!(dock(&State { files: true, files_tree_width: Some(f32::NAN), ..State::default() }).tree_width, None);
    let plain = dock(&State { files: true, ..State::default() });
    assert_eq!((plain.width, plain.tree_width), (None, None));
}

#[test]
fn the_tree_is_220_until_its_edge_is_taken_and_stays_in_its_range_and_leaves_the_rest_its_room() {
    assert_eq!(tree_width(None, 516.0), TREE_WIDTH);
    assert_eq!(tree_width(Some(100.0), 516.0), TREE_LEAST);
    assert_eq!(tree_width(Some(300.0), 516.0), 300.0);
    assert_eq!(tree_width(Some(900.0), 1000.0), TREE_MOST);
    // The panel as narrow as the two stand side by side in (`COLUMNS_LEAST`) keeps TREE_BESIDE_LEAST at the right of the tree, and the tree as it begins is still 220 there.
    assert_eq!(tree_width(Some(400.0), COLUMNS_LEAST), COLUMNS_LEAST - TREE_BESIDE_LEAST);
    assert_eq!(tree_width(None, COLUMNS_LEAST), TREE_WIDTH);
    // Under it the two do not stand side by side (`files_columns`: one of them has the tab), and the sum leaves the tree its least.
    assert_eq!(tree_width(Some(400.0), PANEL_LEAST), TREE_LEAST);
    assert_eq!(tree_width(None, PANEL_LEAST), TREE_LEAST);
    // A panel too narrow for the least of both has the tree at its least.
    assert_eq!(tree_width(Some(400.0), 200.0), TREE_LEAST);
}
