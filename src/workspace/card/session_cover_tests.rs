//! The buttons of a pointed session row lie over the end of its title (build4_left_sidebar): one piece, in the row's tone, at the end of the
//! row; the title keeps the room it has at rest. These read the boxes the window drew, as the scripts name them; the tone and the fade
//! are seen in the pictures (a test context draws no pixels).

use super::session_archive_tests::{key, letters_in, panel, past, point_at, settle};
use super::*;
use crate::workspace::popover_kit::spots;
use gpui_kit::TestAppContext;

/// A title that is long at every width the panel can be.
const LONG: &str = "Refactor the parser so it keeps going after an error in the middle of a file";

#[gpui_kit::test]
fn the_buttons_of_a_pointed_row_lie_over_the_end_of_its_title_and_the_title_keeps_its_room(cx: &mut TestAppContext) {
    let (_guard, handle, _view) = panel(cx, 244.0, vec![past("cover-1", LONG, 60), past("cover-2", "Write the changelog", 120)]);
    settle(cx, handle);
    let rest = spots(cx, handle, "session-")["session-title-0"][2];
    // The room the owner named: 128 points of title at the 244 the panel begins at, as it has today at rest.
    assert!((rest - 128.0).abs() < 0.5, "the title has {rest} at rest, and 128 is the room that stays");

    point_at(cx, handle, "session-earlier-0");
    let at = spots(cx, handle, "session-");
    let (title, row) = (at["session-title-0"], at["session-row-0"]);
    assert!((title[2] - rest).abs() < 0.5, "pointed at, the title has {} and at rest {rest}: the buttons lie over it and do not take room", title[2]);
    let cover = at["session-cover-0"];
    // One piece, as tall as the row, that ends where the row's content ends and is as wide as its three buttons.
    assert!((cover[0] + cover[2] - (row[0] + row[2] - design::SM)).abs() < 0.5, "the piece ends at {} and the row's content at {}", cover[0] + cover[2], row[0] + row[2] - design::SM);
    assert!((cover[2] - session_buttons::width_of(3)).abs() < 0.5, "the piece is {} wide, three buttons are {}", cover[2], session_buttons::width_of(3));
    assert!((cover[3] - row[3]).abs() < 0.5, "the piece is {} tall and the row {}", cover[3], row[3]);
    // It lies over the END of the title: it begins inside the title's box, 28 points further in than the slot at rest, less the gap.
    // Mended to the new fact (b3719): the gap between the title and the slot of a session's row is Cursor's 6 (`calm::ROW_GAP`) and no longer the 8 of `design::SM`.
    let over = title[0] + title[2] - cover[0];
    assert!((over - (session_buttons::width_of(3) - calm::SLOT - calm::ROW_GAP)).abs() < 0.5, "the piece lies over {over} points of the title");
    // The three buttons are in the piece, side by side, none smaller than a hit.
    for name in ["session-archive-0", "session-pin-0", "session-menu-0"] {
        let button = at[name];
        assert!(button[0] >= cover[0] - 0.5 && button[0] + button[2] <= cover[0] + cover[2] + 0.5, "{name} {button:?} is not in the piece {cover:?}");
        assert!(button[2] >= controls::HIT && button[3] >= controls::HIT, "{name} is under 24 points");
    }
}

#[gpui_kit::test]
fn at_the_least_width_the_title_keeps_its_letters_and_the_piece_is_as_wide_as_the_buttons_that_fit(cx: &mut TestAppContext) {
    // 200 points: the title has 84 at rest, 8 to 12 letters of a long one. The pinned row has a pin before its title and room for two
    // buttons (Archive and the dots); the other has three.
    let list = vec![past("least-a", LONG, 60), past("least-b", LONG, 120)];
    let (_guard, handle, view) = panel(cx, 200.0, list.clone());
    cx.update(|cx| view.update(cx, |ws, cx| ws.toggle_session_pin(&key(&list[1]), cx)));
    settle(cx, handle);
    let rest = spots(cx, handle, "session-");
    let pin = controls::ICON_SMALL + design::XS;
    for (row, count, lead) in [(0usize, 2usize, pin), (1, 3, 0.0)] {
        let wanted = calm::title_room(200.0, calm::SLOT, lead);
        let title_at_rest = rest[&format!("session-title-{row}")][2];
        assert!((title_at_rest - wanted).abs() < 0.5, "row {row}: the title has {title_at_rest} at rest, the rule says {wanted}");
        point_at(cx, handle, &format!("session-earlier-{row}"));
        let at = spots(cx, handle, "session-");
        let title = at[&format!("session-title-{row}")];
        assert!((title[2] - title_at_rest).abs() < 0.5, "row {row}: the title has {} pointed at and {title_at_rest} at rest", title[2]);
        let cover = at[&format!("session-cover-{row}")];
        assert!((cover[2] - session_buttons::width_of(count)).abs() < 0.5, "row {row}: the piece is {} wide and {count} buttons are {}", cover[2], session_buttons::width_of(count));
    }
    let letters = letters_in(cx, handle, LONG, rest["session-title-1"][2]);
    assert!((8..=12).contains(&letters), "{letters} letters of a long title are read at rest in {} points at the least width", rest["session-title-1"][2]);
}
