//! The card of a pane's programs in the one anatomy of the cards (the calm way of `design11_cards`), in a window of GPUI's test platform: its
//! head is the title row over the dim line of the anatomy (a line of `SUB_LINE`, which puts the rows 2 points lower than the 14 of the line
//! that was there), the rows follow it, and the padding is the 4 points that the rows (each with the rest of the 12 of its own) do not carry.
//! The words of its buttons are in `proc_card::calm_tests`; what the rows are made of is `proc_rows_tests`.

use super::popover_kit::spots;
use super::proc_card_window_tests::a_pane_with;
use super::proc_rows_tests::thread_with_a_server;
use super::*;
use crate::design::{self, card as anatomy};
use gpui_kit::TestAppContext;

/// The exact box of a control that the last frame drew: its left and top edge, its width and its height (the table `spots` reads is whole points).
fn exact(name: &str) -> [f32; 4] {
    let (x, y, w, h, ..) = crate::probe::drawn_of(name).unwrap_or_else(|| panic!("{name} was not drawn"));
    [x, y, w, h]
}

#[gpui_kit::test]
fn the_head_of_the_card_is_a_title_row_over_the_dim_line_of_the_anatomy_and_the_rows_follow_it(cx: &mut TestAppContext) {
    let (_guard, handle, workspace, pane) = a_pane_with(cx, thread_with_a_server());
    cx.update(|cx| workspace.update(cx, |ws, cx| ws.toggle_pane_proc_popover(pane, cx)));
    let boxes = spots(cx, handle, "pane-proc-");
    let (card_name, head_name) = (format!("pane-proc-popover-{pane}"), format!("pane-proc-head-{pane}"));
    assert!(boxes.contains_key(&card_name) && boxes.contains_key(&head_name), "the card has a head: {:?}", boxes.keys().collect::<Vec<_>>());
    let (card, head) = (exact(&card_name), exact(&head_name));

    // A title row a hand finds (`HIT`), then the dim line in lines of the anatomy's `SUB_LINE` (one, or two where a narrow card wraps it: the
    // test platform's text is wider than the app's, so it wraps here), and the room under them that the card's padding leaves to the rows.
    let lines = (head[3] - controls::HIT - design::XS) / anatomy::SUB_LINE;
    assert!(lines >= 1.0 && (lines - lines.round()).abs() < 0.01, "the head is {} points high: a title row, whole lines of {} and {} under them: {head:?}", head[3], anatomy::SUB_LINE, design::XS);

    // The padding of the card is on every side of what it holds: the head at the top, the rows right after it, and the last one at the foot.
    assert!((head[1] - card[1] - design::XS).abs() < 0.05 && (head[0] - card[0] - design::XS).abs() < 0.05, "{head:?} in {card:?}");
    assert!((head[2] + 2.0 * design::XS - card[2]).abs() < 0.05, "the head is as wide as the card less its padding: {head:?} in {card:?}");
    let rows: Vec<[f32; 4]> =
        boxes.keys().filter(|name| name.starts_with(&format!("pane-proc-row-{pane}-"))).map(|name| exact(name)).collect();
    assert_eq!(rows.len(), 2, "the agent and the server: {rows:?}");
    let (top, bottom) = rows.iter().fold((f32::MAX, 0.0_f32), |(top, bottom), at| (top.min(at[1]), bottom.max(at[1] + at[3])));
    assert!((top - (head[1] + head[3])).abs() < 0.05, "the first row is at {top}, under a head that ends at {}", head[1] + head[3]);
    assert!((card[1] + card[3] - bottom - design::XS).abs() < 0.05, "the last row ends at {bottom}, and the card at {}", card[1] + card[3]);
}
