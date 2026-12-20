//! The head of the list is ONE row at the window's top (his A1283i, 2026-12-06, picture 5: «светофор сложнее вызвать и наслаивается»; his A1234c: «пытаюсь на него навести - постоянно вылезает
//! светофор и он уплывает»), in a window of GPUI's test platform. The lights of the window are the system's, so the rule that keeps them clear is read as what the window asks of them
//! (`chrome.lights()`), and everything the row draws is read as boxes.
//!
//! What is read is relations and never a size, a gap or a colour (rule 8): the toggle that puts the list away, the chip of the projects and the search stand in the one row, each at a place that
//! is the same in every frame, and none is drawn over another or over the rows of the list; the row is the same whether the pointer is at the very top, on the chip or far away, on `hover`
//! and on `always`; the chip and the toggle each take their own press. The arithmetic that gives the chip its place (`sidebar::head_room`) and its form (`strip_scope::chip_form`) is read without
//! a window.

use super::popover_kit::spots;
use super::sidebar::{head_room, HeadHolds};
use super::sidebar_hide_tests::{draw, open_with, pass, point_at, press_at, press_named, settle, Scene};
use super::strip_scope::{chip_form, ChipForm, BARE_ROOM, FOLDER_ROOM, WORDS_ROOM};
use super::*;
use crate::config::{ChromeShows, ListButtons, TabsHide, TabsLayout, TabsSide};
use crate::design::rhythm::{BETWEEN_THINGS, CONTROL};
use crate::sidebar as model;
use gpui_kit::{AnyWindowHandle, TestAppContext};

// ---- the arithmetic, with no window ----------------------------------------------------------------------------------------------------------

/// Where the pieces of a cluster of the row stand when they are laid one after the other from `left` with the row's gap between them: where each begins and ends. The row's two clusters are
/// flex rows with that gap (`side_column`), so this is how the layout puts them, walked by hand.
fn walk(left: f32, widths: &[f32]) -> Vec<(f32, f32)> {
    let mut at = left;
    widths
        .iter()
        .map(|width| {
            let span = (at, at + width);
            at += width + BETWEEN_THINGS;
            span
        })
        .collect()
}

/// The pieces of the head besides the chip, with the widths they have in the row: the button that puts the list away, the capsule of Back and Forward, and the search.
struct Pieces {
    hide: Option<f32>,
    nav: Option<f32>,
    search: Option<f32>,
}

/// Where the chip begins and how far it may reach, by walking the row as the layout does: the near cluster from the row's left padding, the far cluster back from its right padding, and the chip
/// at the end of the near cluster with a gap between it and the first piece of the far one.
fn walked(width: f32, holds: &HeadHolds, pieces: &Pieces) -> (f32, f32) {
    let right = width - holds.head_right;
    let group: Vec<f32> = [pieces.hide, pieces.nav].into_iter().flatten().collect();
    let search: Vec<f32> = pieces.search.into_iter().collect();
    // A turned head has the search and the chip at its inner end and the capsule and the toggle at the outer end, capsule first.
    let (near, far): (Vec<f32>, Vec<f32>) = if holds.turned { (search, group) } else { (group, search) };
    let near = walk(holds.head_left, &near);
    let chip_at = near.last().map_or(holds.head_left, |(_, end)| end + BETWEEN_THINGS);
    let far_width: f32 = far.iter().sum::<f32>() + BETWEEN_THINGS * far.len().saturating_sub(1) as f32;
    let far_at = if far.is_empty() { right + BETWEEN_THINGS } else { right - far_width };
    (chip_at, far_at - BETWEEN_THINGS - chip_at)
}

#[test]
fn the_chip_begins_where_the_buttons_before_it_end_and_reaches_a_gap_short_of_the_buttons_after_it_in_every_head() {
    for turned in [false, true] {
        for (hide, nav, search) in [(false, false, false), (true, false, true), (true, true, true), (false, false, true), (true, false, false), (true, true, false), (false, true, true)] {
            for (head_left, head_right) in [(88.0, 12.0), (16.0, 12.0), (12.0, 12.0), (12.0, 12.0 + 138.0), (88.0, 0.0)] {
                for width in [120.0, 200.0, 240.0, 288.0, 300.5, 360.0, 380.0, 700.0] {
                    let holds = HeadHolds { head_left, head_right, turned, hide, nav, search };
                    let pieces = Pieces {
                        hide: hide.then_some(CONTROL),
                        nav: nav.then_some(super::nav_buttons::room()),
                        search: search.then_some(CONTROL),
                    };
                    let (chip_at, room) = walked(width, &holds, &pieces);
                    let said = head_room(width, holds);
                    let what = format!("width {width}, left {head_left}, right {head_right}, turned {turned}, hide {hide}, nav {nav}, search {search}");
                    assert!((said.chip_at - chip_at).abs() < 0.001, "{what}: the chip begins at {} and the layout puts it at {chip_at}", said.chip_at);
                    assert!((said.room - room).abs() < 0.001, "{what}: the chip has {} and the layout leaves it {room}", said.room);
                }
            }
        }
    }
}

#[test]
fn the_chip_never_begins_before_the_rooms_that_the_row_keeps_clear() {
    for turned in [false, true] {
        for hide in [false, true] {
            for nav in [false, true] {
                for search in [false, true] {
                    let holds = HeadHolds { head_left: BAR_LEFT, head_right: 12.0, turned, hide, nav, search };
                    let at = head_room(300.0, holds).chip_at;
                    assert!(at >= BAR_LEFT, "the window's own buttons are in the first {BAR_LEFT} points and the chip is not drawn over them: {at} (turned {turned}, hide {hide}, nav {nav}, search {search})");
                }
            }
        }
    }
}

#[test]
fn a_chip_has_more_of_itself_the_more_room_it_has_and_never_less() {
    let rank = |form: ChipForm| match form {
        ChipForm::Bare => 0,
        ChipForm::Folder => 1,
        ChipForm::Words => 2,
        ChipForm::Compact => 3,
    };
    const { assert!(BARE_ROOM <= FOLDER_ROOM && FOLDER_ROOM <= WORDS_ROOM, "the forms are in the order of their rooms") };
    let mut last = 0;
    for step in 0..2400 {
        let room = step as f32 * 0.25;
        let now = rank(chip_form(room));
        assert!(now >= last, "at {room} points the chip has less of itself than at {} points", room - 0.25);
        assert!(chip_form(room) != ChipForm::Compact, "the compact chip is the bar's: the head never asks for it");
        last = now;
    }
    assert_eq!(chip_form(FOLDER_ROOM - 0.01), ChipForm::Bare, "a room just short of the folder and its chevron holds the folder alone");
    assert_eq!(chip_form(FOLDER_ROOM), ChipForm::Folder);
    assert_eq!(chip_form(WORDS_ROOM - 0.01), ChipForm::Folder);
    assert_eq!(chip_form(WORDS_ROOM), ChipForm::Words);
    // A hostile room: no room, a negative one, a number that is none, and a room without end.
    assert_eq!(chip_form(0.0), ChipForm::Bare);
    assert_eq!(chip_form(-40.0), ChipForm::Bare);
    assert_eq!(chip_form(f32::NAN), ChipForm::Bare);
    assert_eq!(chip_form(f32::INFINITY), ChipForm::Words);
}

/// The owner's two asks together (his A1283i): the chip of the projects costs the head no row of its own, and it is no row that comes and goes, in the column that a window opens with. A column
/// that a person drags narrower, or the capsule of Back and Forward that a person turns on, may leave the chip no room, and then it has the row under the title row, the same in every frame.
#[test]
fn the_usual_column_holds_the_chip_in_the_title_row_and_one_with_the_capsule_of_back_and_forward_does_not() {
    let usual = |nav: bool, width: f32| head_room(width, HeadHolds { head_left: left_room_for(false, false, 1.0), head_right: 12.0, turned: false, hide: true, nav, search: true });
    assert!(usual(false, model::WIDTH).room >= BARE_ROOM, "the usual column has room for the chip beside the toggle and the search: {:?}", usual(false, model::WIDTH));
    assert!(usual(false, model::LEAST).room >= BARE_ROOM, "so has the narrowest: {:?}", usual(false, model::LEAST));
    assert!(usual(true, model::WIDTH).room < BARE_ROOM, "with the capsule drawn the usual column has none: the chip has the row under: {:?}", usual(true, model::WIDTH));
    assert!(usual(true, model::MOST).room >= BARE_ROOM, "the widest column has room again: {:?}", usual(true, model::MOST));
}

// ---- the head in a window ---------------------------------------------------------------------------------------------------------------------

/// What the head of the list drew in the last frame.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Head {
    hide: [f32; 4],
    chip: [f32; 4],
    search: [f32; 4],
    list: [f32; 4],
}

fn head(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Head {
    let seen = spots(cx, handle, "");
    let get = |name: &str| *seen.get(name).unwrap_or_else(|| panic!("{name} is not drawn; what is: {:?}", seen.keys().collect::<Vec<_>>()));
    Head { hide: get("side-hide"), chip: get("strip-scope-chip"), search: get("side-search"), list: get("side-list") }
}

fn read<T>(cx: &mut TestAppContext, workspace: &Entity<Workspace>, what: impl FnOnce(&Workspace) -> T) -> T {
    cx.update(|cx| what(workspace.read(cx)))
}

/// A change of the window's own state, and the frames after it.
fn edit(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, change: impl FnOnce(&mut Workspace, &mut Context<Workspace>)) {
    cx.update(|cx| workspace.update(cx, change));
    settle(cx);
    draw(cx, handle);
}

/// A window `width` points wide with the list in the layout and a column `column` points wide, the config as `set` leaves it; motion is off.
fn scene(cx: &mut TestAppContext, width: f32, column: f32, set: impl FnOnce(&mut crate::config::Config)) -> Scene {
    let scene = open_with(cx, width, 2, |config| {
        config.tabs = TabsLayout::Vertical;
        config.tabs_hide = TabsHide::Never;
        set(config);
    });
    let side = read(cx, &scene.2, |ws| ws.config.tabs_side);
    edit(cx, scene.1, &scene.2, |ws, cx| {
        ws.sidebar.choose(side, column);
        cx.notify();
    });
    scene
}

fn middle(at: [f32; 4]) -> (f32, f32) {
    (at[0] + at[2] / 2.0, at[1] + at[3] / 2.0)
}

fn same_row(a: [f32; 4], b: [f32; 4]) -> bool {
    (middle(a).1 - middle(b).1).abs() <= 1.0
}

/// Whether `a` ends where `b` begins or before it.
fn before(a: [f32; 4], b: [f32; 4]) -> bool {
    a[0] + a[2] <= b[0] + 0.5
}

/// What a head of the first row must keep, by its order from the left: the first piece, the second, the third. The toggle and the search are in the title row in every head.
fn in_order_in_one_row(head: Head, order: [[f32; 4]; 3], what: &str) {
    assert!(same_row(head.hide, head.search) && same_row(head.hide, head.chip), "{what}: the toggle, the chip and the search are in one row: {head:?}");
    assert!(before(order[0], order[1]) && before(order[1], order[2]), "{what}: none is drawn over another: {head:?}");
    for piece in [head.hide, head.chip, head.search] {
        assert!(piece[1] + piece[3] <= head.list[1], "{what}: the rows of the list begin under the head: {head:?}");
    }
}

/// A place far from the head, on the panes; a place in the very top strip over the window's own buttons; a place on the rows of the list.
const ON_THE_PANES: (f32, f32) = (900.0, 400.0);
const IN_THE_STRIP: (f32, f32) = (40.0, 3.0);
const ON_A_ROW: (f32, f32) = (100.0, 300.0);

#[gpui_kit::test]
fn the_toggle_the_chip_and_the_search_share_the_title_row_and_none_is_over_another_in_every_column(cx: &mut TestAppContext) {
    for column in [model::LEAST, model::WIDTH, 288.0, 360.0, model::MOST] {
        let (_guard, handle, _workspace) = scene(cx, 1100.0, column, |_| {});
        let at = head(cx, handle);
        in_order_in_one_row(at, [at.hide, at.chip, at.search], &format!("a column of {column}"));
        assert!(at.search[0] + at.search[2] <= column && at.hide[0] >= 0.0, "a column of {column}: the head is inside its column: {at:?}");
        assert!(at.list[1] >= bar_row(), "a column of {column}: the rows of the list begin under the title row: {at:?}");
    }
}

#[gpui_kit::test]
fn a_chip_that_has_its_name_has_it_in_the_same_row_in_a_wide_column_and_the_head_costs_no_row_more(cx: &mut TestAppContext) {
    let (_guard, handle, _workspace) = scene(cx, 1100.0, model::MOST, |_| {});
    let wide = head(cx, handle);
    drop(_guard);
    let (_guard, handle, _workspace) = scene(cx, 1100.0, model::WIDTH, |_| {});
    let usual = head(cx, handle);
    assert!(wide.chip[2] > usual.chip[2], "the chip of the wide column has its name and is wider than the usual one: {wide:?} {usual:?}");
    assert_eq!(wide.list[1], usual.list[1], "and the rows of the list begin at the same place in both: the chip takes no row of its own");
    // MENDED to the new fact: the heading of the assistants (the way to make the first, `assistant_strip.rs`) stands between the title row and the rows of the list now, in a window of this Mac that has
    // none; the head's own cost is what is left when it is taken away.
    let heading = super::assistant_strip::height(0, true);
    assert!(usual.list[1] - heading < bar_row() + super::sidebar::CHIP_ROW, "the rows begin under the one title row, with none of the older head's second row between: {usual:?}");
}

/// MENDED to the new fact (`chrome`, rule 8): with `always` the row is drawn all the time and nothing of it moves or goes wherever the pointer is, as before; with `hover` it is concealed at rest (the
/// next test), so it is no longer the same in every frame.
#[gpui_kit::test]
fn with_always_nothing_of_the_row_moves_or_goes_wherever_the_pointer_is(cx: &mut TestAppContext) {
    let way = ChromeShows::Always;
    let (_guard, handle, workspace) = scene(cx, 1100.0, model::WIDTH, |config| config.chrome = Some(way));
    let rest = head(cx, handle);
    for place in [IN_THE_STRIP, middle(rest.chip), ON_THE_PANES, middle(rest.hide), ON_A_ROW, middle(rest.search), (20.0, 20.0)] {
        point_at(cx, handle, place.0, place.1);
        for _ in 0..4 {
            pass(cx, handle, 200);
            assert_eq!(head(cx, handle), rest, "{way:?}: the pointer at {place:?} moved something of the head");
            assert_eq!(read(cx, &workspace, |ws| ws.sidebar.chrome.lights()), 1.0, "{way:?}: the window's own buttons are asked to be clear with the pointer at {place:?}");
            assert!(!read(cx, &workspace, |ws| ws.sidebar.chrome.applies()), "{way:?}: a list that is shown has no pill to hide");
        }
    }
    assert!(!crate::probe::all().contains("chrome-pill"), "{way:?}: no pill is drawn over a shown list");
}

/// With `hover` the title row of a list that is shown is away at rest (it gives its room back, and the window's own buttons are asked away), comes OVER the first rows of the list when the pointer
/// reaches the top of the window, each time to the very same places and with the rows of the list where they were, and goes again when the pointer is far from it.
#[gpui_kit::test]
fn with_hover_the_row_of_the_list_is_away_at_rest_and_comes_to_the_same_places_each_time(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = scene(cx, 1100.0, model::WIDTH, |config| config.chrome = Some(ChromeShows::Hover));
    let away = |cx: &mut TestAppContext| spots(cx, handle, "side-hide").is_empty() && spots(cx, handle, "side-search").is_empty();
    point_at(cx, handle, ON_THE_PANES.0, ON_THE_PANES.1);
    pass(cx, handle, 200);
    assert!(away(cx), "at rest the toggle and the search are not drawn");
    assert_eq!(read(cx, &workspace, |ws| ws.sidebar.chrome.lights()), 0.0, "and the window's own buttons are asked to be away");
    assert!(!crate::probe::all().contains("chrome-pill"), "no pill is drawn over a list that is shown: its row is what comes");
    point_at(cx, handle, IN_THE_STRIP.0, IN_THE_STRIP.1);
    pass(cx, handle, 200);
    let brought = head(cx, handle);
    assert_eq!(read(cx, &workspace, |ws| ws.sidebar.chrome.lights()), 1.0, "the pointer at the top brings the window's own buttons");
    for place in [IN_THE_STRIP, middle(brought.chip), middle(brought.hide), middle(brought.search), (20.0, 20.0)] {
        point_at(cx, handle, place.0, place.1);
        for _ in 0..4 {
            pass(cx, handle, 200);
            assert_eq!(head(cx, handle), brought, "the pointer at {place:?} moved something of the head");
        }
    }
    for place in [ON_THE_PANES, ON_A_ROW] {
        point_at(cx, handle, place.0, place.1);
        pass(cx, handle, 400);
        assert!(away(cx), "the pointer at {place:?} is far from the row, which goes");
        assert_eq!(read(cx, &workspace, |ws| ws.sidebar.chrome.lights()), 0.0, "and so do the window's own buttons");
        point_at(cx, handle, IN_THE_STRIP.0, IN_THE_STRIP.1);
        pass(cx, handle, 200);
        assert_eq!(head(cx, handle), brought, "it comes back to the same places, and the rows of the list are where they were");
    }
}

#[gpui_kit::test]
fn the_chip_and_the_toggle_each_take_their_own_press(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = scene(cx, 1100.0, model::WIDTH, |_| {});
    let at = head(cx, handle);
    press_named(cx, handle, "strip-scope-chip");
    settle(cx);
    assert_eq!(read(cx, &workspace, |ws| ws.sidebar.menu.as_ref().map(|menu| menu.layer)), Some(super::strip_scope::LAYER), "a press on the chip opens its menu");
    assert!(!read(cx, &workspace, |ws| ws.sidebar.away), "and does not put the list away");
    edit(cx, handle, &workspace, |ws, cx| {
        ws.sidebar.menu = None;
        cx.notify();
    });
    // The toggle is in a row that drags the window, which the test platform does not do: its press is the one that the other tests give a place like that.
    let (x, y) = middle(at.hide);
    press_at(cx, handle, x, y, 2);
    settle(cx);
    draw(cx, handle);
    assert!(read(cx, &workspace, |ws| ws.sidebar.away), "a press on the toggle puts the list away");
    assert!(read(cx, &workspace, |ws| ws.sidebar.menu.is_none()), "and opens no menu");
}

#[gpui_kit::test]
fn the_menu_of_the_chip_hangs_just_under_the_row_and_the_row_is_as_it_was(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = scene(cx, 1100.0, model::WIDTH, |_| {});
    let at = head(cx, handle);
    press_named(cx, handle, "strip-scope-chip");
    settle(cx);
    let hangs = read(cx, &workspace, |ws| ws.sidebar.menu.as_ref().map(|menu| menu.at)).expect("the menu is open");
    // DELETED with the change that hung the menu from the rows' own left edge: the line that said it began at the chip's left edge (a pin of a place).
    assert!(hangs.1 >= at.chip[1] + at.chip[3] && hangs.1 <= at.chip[1] + at.chip[3] + 8.0, "and just under the chip: {hangs:?} {at:?}");
    assert_eq!(head(cx, handle), at, "the row is where it was with the menu open");
    let menu = spots(cx, handle, "strip-scope-");
    assert!(menu["strip-scope-filter"][1] >= at.chip[1] + at.chip[3], "the menu's own first line is under the chip, over no button of the row: {:?}", menu["strip-scope-filter"]);
}

#[gpui_kit::test]
fn a_head_with_no_room_for_the_chip_beside_the_capsule_gives_it_the_row_under_and_the_focus_ring_reads_that_row(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = scene(cx, 1100.0, model::WIDTH, |config| config.nav_buttons = true);
    let narrow = head(cx, handle);
    let capsule = spots(cx, handle, "nav-");
    let nav = *capsule.get("nav-back").unwrap_or_else(|| panic!("the capsule is drawn: {:?}", capsule.keys().collect::<Vec<_>>()));
    assert!(narrow.chip[1] >= bar_row(), "the chip has the row under the title row: {narrow:?}");
    assert!(narrow.chip[1] + narrow.chip[3] <= narrow.list[1], "and the rows of the list begin under it: {narrow:?}");
    assert!(before(narrow.hide, nav) && same_row(narrow.hide, nav), "the capsule stands after the toggle in the title row: {nav:?} {narrow:?}");
    assert!(read(cx, &workspace, |ws| ws.list_chip_row(1100.0)) > 0.0, "the focus ring reads the row of the chip");
    drop(_guard);
    // A column that has the room again takes the chip back into the title row, and the ring has no row to read.
    let (_guard, handle, workspace) = scene(cx, 1100.0, model::MOST, |config| config.nav_buttons = true);
    let wide = head(cx, handle);
    let capsule = spots(cx, handle, "nav-");
    let nav = *capsule.get("nav-back").unwrap_or_else(|| panic!("the capsule is drawn: {:?}", capsule.keys().collect::<Vec<_>>()));
    assert!(before(wide.hide, nav) && before(nav, wide.chip) && before(wide.chip, wide.search), "the toggle, the capsule, the chip and the search, from the left, none over another: {wide:?} {nav:?}");
    assert!(same_row(wide.chip, wide.hide) && same_row(nav, wide.chip), "in one row: {wide:?} {nav:?}");
    assert_eq!(read(cx, &workspace, |ws| ws.list_chip_row(1100.0)), 0.0, "and the ring has no second row to read");
}

#[gpui_kit::test]
fn a_list_at_the_right_edge_and_buttons_turned_round_keep_the_one_row_and_the_chip_beside_the_search(cx: &mut TestAppContext) {
    for (side, buttons) in [(TabsSide::Right, ListButtons::Standard), (TabsSide::Left, ListButtons::Reversed), (TabsSide::Right, ListButtons::Reversed)] {
        let (_guard, handle, _workspace) = scene(cx, 1100.0, model::WIDTH, |config| {
            config.tabs_side = side;
            config.list_buttons = buttons;
        });
        let at = head(cx, handle);
        let turned = (side == TabsSide::Right) != buttons.is_reversed();
        let what = format!("{side:?}, {buttons:?}");
        // A head that is turned round has the search and the chip at the column's inner end and the toggle at the outer one.
        let order = if turned { [at.search, at.chip, at.hide] } else { [at.hide, at.chip, at.search] };
        in_order_in_one_row(at, order, &what);
        let (left, right) = if side == TabsSide::Right { (1100.0 - model::WIDTH, 1100.0) } else { (0.0, model::WIDTH) };
        for piece in [at.hide, at.chip, at.search] {
            assert!(piece[0] >= left - 0.5 && piece[0] + piece[2] <= right + 0.5, "{what}: the head is inside its column ({left} to {right}): {at:?}");
        }
    }
}

#[gpui_kit::test]
fn full_screen_and_a_window_of_windows_keep_the_one_row_and_none_is_over_another(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = scene(cx, 1100.0, model::WIDTH, |_| {});
    cx.update_window(handle, |_, window, _| window.toggle_fullscreen()).expect("the window is open");
    edit(cx, handle, &workspace, |_, cx| cx.notify());
    let full = head(cx, handle);
    in_order_in_one_row(full, [full.hide, full.chip, full.search], "full screen");
    assert_eq!(read(cx, &workspace, |ws| ws.sidebar.chrome.lights()), 1.0, "full screen has no pill and nothing is asked of the buttons");
    drop(_guard);
    let _windows = crate::caption::pretend_windows();
    let (_guard, handle, _workspace) = scene(cx, 1100.0, model::WIDTH, |_| {});
    let caption = head(cx, handle);
    in_order_in_one_row(caption, [caption.hide, caption.chip, caption.search], "a window of Windows");
}
