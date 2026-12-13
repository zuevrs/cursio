//! The first head keeps its own buttons inside its card (the layout hunt's R04). With the list put away the head of the first pane wears the corner of the window: the room of the window's
//! buttons, the way back for the list and Sessions, and only after them its tile, its name and its own `...` and close buttons. Two panes side by side and Files at the right left the first
//! of them a card of 244 points at 800 wide and 204 at 720, narrower than the corner and the buttons together, so its close button stood outside the card and its `...` over the head next to
//! it. The panel beside the panes now leaves the first card what its head needs (`Workspace::panes_least`), and Files is made narrower, and then goes, as it goes for the 320 points of panes
//! (`fit_docks_for`), where the room is not there. Where the head has the room, Files is as wide as it was.
//!
//! A child of the file of the one row's tests: its window, its helpers and its words.

use super::*;

/// Two panes side by side in a window `width` wide with the list put away and Files open at the right, and where the last frame drew everything. Mended to the new fact (his A1405,
/// rule 8): the first head draws the button of the window's menu only while a line of that menu is live, so an update waits in this window; the room of the button is kept either way.
fn two_panes_and_files(cx: &mut TestAppContext, width: f32) -> (Scene, BTreeMap<String, [f32; 4]>) {
    let (guard, handle, workspace) = open(cx, width, TabsLayout::Vertical, None, &[100, 101], |ws| {
        ws.files.open = true;
        ws.update.rows = super::hidden::newer(1);
    });
    run(cx, handle, &workspace, Command::HideTabList);
    let seen = boxes(cx, handle);
    ((guard, handle, workspace), seen)
}

fn right(boxed: [f32; 4]) -> f32 {
    boxed[0] + boxed[2]
}

#[gpui_kit::test]
fn the_buttons_of_the_first_head_are_inside_its_card_and_clear_of_the_next_head_at_every_width(cx: &mut TestAppContext) {
    for width in [700.0, 720.0, 740.0, 760.0, 780.0, 800.0, 820.0, 900.0, 1000.0, 1280.0] {
        let ((_guard, _handle, workspace), seen) = two_panes_and_files(cx, width);
        let card = laid(cx, &workspace).into_iter().find(|(id, _)| *id == 100).expect("the first pane is laid out").1;
        let get = |name: &str| *seen.get(name).unwrap_or_else(|| panic!("{width}: {name} is drawn: {:?}", names(&seen)));
        let (head, tile, menu, close, next) = (get("pane-head-100"), get("pane-head-tile-100"), get("pane-move-100"), get("pane-close-100"), get("pane-head-101"));
        // The first head also has the door to the window's menu (his A949k), which stands before its own buttons and is as much inside the card as they are.
        let door = get("bar-more");
        for (what, button) in [("the window's menu", door), ("the `...`", menu), ("the close button", close)] {
            assert!(button[0] >= card.x - 0.5 && right(button) <= card.x + card.w + 0.5, "{width}: {what} {button:?} is inside the card {card:?}");
            assert!(right(button) <= right(head) + 0.5, "{width}: {what} {button:?} is inside its own head {head:?}");
            assert!(right(button) <= next[0] + 0.5, "{width}: {what} {button:?} is clear of the next head {next:?}");
        }
        assert!(
            right(tile) <= door[0] + 0.5 && right(door) <= menu[0] + 0.5 && right(menu) <= close[0] + 0.5,
            "{width}: the mark, then the window's menu, then the `...`, then the close button: {tile:?} {door:?} {menu:?} {close:?}"
        );
    }
}

#[gpui_kit::test]
fn files_is_made_narrower_and_then_goes_as_the_window_narrows_and_is_as_wide_as_it_was_where_the_head_has_room(cx: &mut TestAppContext) {
    let ((_guard, _handle, workspace), _) = two_panes_and_files(cx, 1000.0);
    let files = |cx: &mut TestAppContext, width: f32| cx.update(|cx| workspace.read(cx).files_dock(width));
    // Mended to the new fact (his A1089a, rule 8): the panel begins as half of the room beside the list and not as 280 points. Two panes need about 578 of the room for the first head, so where the
    // panel at its half leaves that (a window 1280 wide or more) it is as wide as it begins; narrower it gives up width to the head, and then goes (the sweep below).
    let margins = cx.update(|cx| workspace.read(cx).margins(1000.0));
    for width in [1280.0, 1600.0] {
        assert_eq!(files(cx, width), files_panel::wanted_width(None, width - margins.across()), "{width} wide: the head has the room and Files is as wide as it begins");
    }
    // As the window narrows Files is made narrower, never under its least, and then goes: never wider in a narrower window, and not back once it has gone.
    let (mut last, mut gone) = (f32::INFINITY, false);
    // Mended to the new fact (his A949k, rule 8): the first head needs 28 more (the door of the window's menu), so the window in which not even all the room gives the first of the two cards what its
    // head needs (the panels then leave the panes what they always left them, and Files is drawn again, as narrow as it can be) begins 56 wider, a card being half of the room: 616 where it was 560.
    for width in (616..=1000).rev().step_by(2) {
        let drawn = files(cx, width as f32);
        assert!(drawn == 0.0 || drawn >= PANEL_LEAST - 0.01, "{width} wide: Files is {drawn}, which is neither gone nor its least");
        assert!(drawn <= last + 0.01, "{width} wide: Files is {drawn} after {last} in a wider window");
        assert!(!gone || drawn == 0.0, "{width} wide: Files is back after it went");
        (last, gone) = (drawn, gone || drawn == 0.0);
    }
    // Mended to the new fact (his A1089a, rule 8; before it his A949k moved this window from 800 to 856): Files is made narrower and not gone where its half leaves the first head less than it needs and
    // the room beside the head's 578 is still its least: 1000 wide is such a window (398 of the 492 that half of it is). At 700 the first card has no room beside Files at its least, so Files goes.
    let narrowed = files(cx, 1000.0);
    let half = files_panel::wanted_width(None, 1000.0 - margins.across());
    assert!((PANEL_LEAST..half).contains(&narrowed), "1000 wide: Files is made narrower and not gone: {narrowed} of {half}");
    assert_eq!(files(cx, 700.0), 0.0, "700 wide: the head of the first card has no room beside Files, so Files goes");
}

#[test]
fn the_first_card_needs_the_room_of_the_corner_the_least_head_and_its_two_borders() {
    use super::super::one_row::{corner_head_least, corner_padding};
    let head = crate::design::pane_head();
    let pad = corner_padding(false, 1.0, head.left, GUTTER, PANE_EDGE);
    // The corner (the window's buttons beyond the head's own padding, then the way back and Sessions), the tile, the gaps, the `...` and the close button, and a border at each side: the first
    // head's least of 255 inside its borders, as the layout hunt measured it. Mended to the new fact (his A949k, rule 8): the first head has the button of the window's menu too (`bar-more`,
    // 24 points and its gap of 4), so each of these is 28 more than it was (257, 221 and 192). Mended again to the new fact (the capsule-size pack, rule 8): the two buttons of the corner are
    // the discs of a plate, 24 across where they were 28, each with its gap of 8, so the corner takes 8 less (277, and 245 and 212 where the person hid Sessions or the window is full screen).
    assert_eq!(corner_head_least(pad, 2), 277.0, "a window with its buttons at the left");
    // Sessions hidden by the person: one button less in the corner, with its gap.
    assert_eq!(corner_head_least(pad, 1), 277.0 - 32.0);
    // Full screen has no buttons to clear: only the head's own padding before the two buttons.
    assert_eq!(corner_head_least(corner_padding(true, 1.0, head.left, GUTTER, PANE_EDGE), 2), 212.0);
}

#[gpui_kit::test]
fn files_is_drawn_only_where_the_first_card_keeps_what_its_head_needs_and_goes_only_where_it_must(cx: &mut TestAppContext) {
    let ((_guard, _handle, workspace), _) = two_panes_and_files(cx, 1000.0);
    let (need, margins, root) = cx.update(|cx| {
        let ws = workspace.read(cx);
        let pad = ws.sidebar.one_row.frame.borrow().as_ref().expect("the window is in one row").pad;
        (super::super::one_row::corner_head_least(pad, ws.corner_button_count()), ws.margins(1000.0), ws.tabs[ws.active].root.clone())
    });
    // The first card of the front tab in a room `area` wide: the layout makes it, the panels only say how much room there is.
    let first = |area: f32| root.layout(Rect::new(0.0, 0.0, area, 700.0), GAP).panes.into_iter().map(|(_, rect)| rect).min_by(|a, b| a.x.total_cmp(&b.x)).expect("a pane").w;
    // Mended to the new fact (his A949k, rule 8): from 616 where it was 560, as in the sweep above (the head needs 28 more, which the two cards of this window take twice).
    for width in (616..=1000).step_by(3) {
        let width = width as f32;
        let files = cx.update(|cx| workspace.read(cx).files_dock(width));
        let room = width - margins.across();
        if files > 0.0 {
            let panes = room - (files + margins.between);
            assert!(first(panes) >= need - 0.5, "{width} wide: Files is {files} and the first card is {} of the {need} that its head needs", first(panes));
        } else {
            // It goes only where it must: as narrow as its switch lets it be, the first card would still be short.
            let panes = room - (PANEL_LEAST + margins.between);
            assert!(first(panes) < need, "{width} wide: Files went, and the first card would have been {} beside it at its least, of the {need} its head needs", first(panes));
        }
    }
}

#[gpui_kit::test]
fn the_panes_are_left_what_they_always_were_where_no_head_wears_the_corner(cx: &mut TestAppContext) {
    let least_of = |cx: &mut TestAppContext, workspace: &Entity<Workspace>, width: f32| {
        cx.update(|cx| {
            let ws = workspace.read(cx);
            ws.panes_least(width, width - ws.list_edges(width).list(), ws.margins(width))
        })
    };
    // The list is shown: the heads are under the bar's buttons and no head is at the corner of a row.
    let (guard, handle, workspace) = open(cx, 800.0, TabsLayout::Vertical, None, &[100, 101], |ws| ws.files.open = true);
    boxes(cx, handle);
    assert_eq!(least_of(cx, &workspace, 800.0), PANES_LEAST, "the list is shown");
    drop(guard);
    // One row, but one pane: its card is the whole room, which is more than its head needs.
    let (guard, handle, workspace) = open(cx, 800.0, TabsLayout::Vertical, None, &[100], |ws| ws.files.open = true);
    run(cx, handle, &workspace, Command::HideTabList);
    boxes(cx, handle);
    assert_eq!(least_of(cx, &workspace, 800.0), PANES_LEAST, "one pane in one row");
    drop(guard);
    // One row and two panes, and no panel open: there is nothing to take room from.
    let (guard, handle, workspace) = open(cx, 800.0, TabsLayout::Vertical, None, &[100, 101], |_| {});
    run(cx, handle, &workspace, Command::HideTabList);
    boxes(cx, handle);
    assert_eq!(least_of(cx, &workspace, 800.0), PANES_LEAST, "no panel is open");
    drop(guard);
    // The sessions open as well as Files: they are the list's group and take no room beside the panes, so Files gives way as it did (the head's room, as with Files alone).
    // MENDED to the new fact (his A1089a, rule 8): the line that said the panes were left their least beside the sessions' panel, and that the panel stayed while Files went, is gone with the panel.
    let (_guard, handle, workspace) = open(cx, 800.0, TabsLayout::Vertical, None, &[100, 101], |ws| {
        ws.files.open = true;
        ws.files.sessions.open = true;
    });
    run(cx, handle, &workspace, Command::HideTabList);
    boxes(cx, handle);
    assert_eq!(cx.update(|cx| workspace.read(cx).files_dock(800.0)), 0.0, "800 wide: Files goes, as it always did, and the sessions take no room from the panes");
}
