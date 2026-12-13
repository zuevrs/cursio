//! The composer's numbers: the card's one row, the model's chip, the round buttons, the room over the first line, how far the field grows and the controls of its row.
//! Each is read by the boxes the window names, as the last frame laid them out (`probe::drawn_of` keeps the hundredths that `probe::all` rounds away), and the sums that stand behind them by the
//! constants themselves. The numbers are the reference window's: the one row 40 with controls of 24, the editor's 8 over and under, a field that grows to three quarters of its pane and no more than
//! 420, and chips at 13 in the card's row (mended to the new fact, the owner's A1395: the line of 20 under the field is gone). The relations of the owner's earlier words stand with them and are read at the new heights: the words and the `+` on one
//! axis (A933e), the `+` and the round buttons of one size (A964e, A1028), the two round buttons of the one row as far from the card's edges as each other (A1037g), one kind of chip in the card's row
//! (A959). No agent runs: the Thread is told by hand.

use super::composer_and_bar::{boxes_drawn, drawn_with};
use super::composer_axis::{drawn_in, his_thread};
use super::field_glide::settle;
use super::*;

type Boxes = std::collections::BTreeMap<String, (f32, f32, f32, f32)>;
type Box4 = (f32, f32, f32, f32);

/// The window `width` by `height`, drawn until it settles (the pane is measured one frame after the card), and the boxes of what is named in it.
fn drawn_at(window: &mut Window, cx: &mut App, width: f32, height: f32) -> Boxes {
    window.resize(gpui_kit::size(px(width), px(height)));
    window.bounds_changed(cx);
    for _ in 0..4 {
        window.render_frame(cx);
    }
    settle(window, cx);
    crate::probe::forget();
    window.render_frame(cx);
    boxes_drawn()
}

// ==== item 1: the one row ====

// ==== item 2: the model's chip ====

// ==== item 3: the discs ====

// ==== item 4: the room over the first line ====

// ==== item 5: how far the field grows ====

/// The field grows to three quarters of its pane, and to 420 at most, before its text scrolls: a tall pane shows 17 rows of 24, and a short or a narrow one never gets a field taller than three
/// quarters of it (and never less than one row). Mended to the new fact (`field::most_rows`): a short pane also keeps three lines of the Thread over the card, so its rows are the fewer of the two.
#[gpui_kit::test]
fn the_field_grows_to_three_quarters_of_its_pane_and_to_420_at_most_and_a_short_pane_never_gets_a_taller_one(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, his_thread());
    let long = (1..=40).map(|n| format!("line {n}")).collect::<Vec<_>>().join("\n");
    let mut seen = Vec::new();
    cx.update_window(handle, |_, window, cx| {
        for (width, height) in [(860.0f32, 300.0f32), (300.0, 400.0), (860.0, 480.0), (300.0, 560.0), (860.0, 700.0), (860.0, 900.0)] {
            drawn_at(window, cx, width, height);
            let boxes = drawn_with(&view, &long, window, cx);
            let (pane, field) = (boxes["chat"], boxes["chat-field"]);
            let allowed = (0.75 * pane.3).min(420.0).min(pane.3 - field::CARD_ROOM - field::THREAD_KEPT);
            let rows = ((field.3 - field::TOP - field::GAP - field::CONTROLS - field::BOTTOM) / field::LINE).round();
            let most = (allowed / field::LINE).floor().max(1.0);
            seen.push((width, height, pane.3, field.3, rows));
            assert!(rows >= 1.0, "a field has one row at least: {pane:?} {field:?}");
            assert!(rows * field::LINE <= allowed + 0.5, "the field shows {rows} rows of {} in a pane {} high at {width} points, and three quarters of it, held to 420 and to what leaves three lines of the Thread, is {allowed}: {field:?}", field::LINE, pane.3);
            assert!((rows - most).abs() < 0.01, "the field shows {rows} rows in a pane {} high at {width} points, and it grows to {most}: {field:?}", pane.3);
        }
    })
    .unwrap();
    println!("width, window, pane, card, rows: {seen:?}");
    let tall = seen.last().expect("a window was drawn");
    assert_eq!(tall.3, 456.0, "a tall pane shows 17 rows: 8 over, 17 of 24, 8, the controls' 24 and 8 under: {tall:?}");
}

/// A long draft in a short pane leaves the bar of the find over the card, and three lines of the Thread between them: the card took three quarters of the pane and stood over the bar and
/// over all of the Thread. The room of the bar is what `ChatView::find_room` says, at a width that has the switches beside the field and at one that has them under it.
#[gpui_kit::test]
fn a_long_draft_in_a_short_pane_does_not_cover_the_bar_of_the_find_and_leaves_the_thread_three_lines(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, his_thread());
    let long = (1..=40).map(|n| format!("line {n}")).collect::<Vec<_>>().join("\n");
    cx.update_window(handle, |_, window, cx| {
        for (width, height) in [(860.0f32, 300.0f32), (860.0, 360.0), (860.0, 420.0), (860.0, 560.0), (420.0, 400.0)] {
            drawn_at(window, cx, width, height);
            view.update(cx, |view, cx| view.open_find(window, cx));
            let boxes = drawn_with(&view, &long, window, cx);
            let (bar, field) = (boxes["chat-find-bar"], boxes["chat-field"]);
            // The box of the bar that is named is the one inside its 1-point border: the bar itself is one point out under it (`find_strip`).
            let bar_ends = bar.1 + bar.3 + 1.0;
            assert!(bar_ends <= field.1 + 0.5, "at {width} by {height} the card stands under the bar of the find: {bar:?} {field:?}");
            assert!(field.1 - bar_ends >= field::THREAD_KEPT - 1.0, "at {width} by {height} the room between the bar and the card is {}, and three lines of the Thread are {}: {bar:?} {field:?}", field.1 - bar_ends, field::THREAD_KEPT);
            view.update(cx, |view, cx| view.close_find(window, cx));
        }
    })
    .unwrap();
}

// ==== item 6: the controls of the card's row ====

/// The words of the chips are 13, so the chips are wider than they were at 11 and a narrow pane holds less of them. Whatever the pane, no control of the card's row is taller than the row's
/// controls, none stands out of the card at either side, and no two stand over each other; what a chip does for room is to say less, to be cut or to be left out (`slots`), never to
/// overlap. The names and widths that stand at each width are printed (run with `--nocapture`). (Mended to the new fact, the owner's A1395: the access and the ring are controls of the
/// card's row, and the line under the card, which this test was about, is gone.)
#[gpui_kit::test]
fn the_controls_of_the_cards_row_never_stand_over_each_other_nor_out_of_the_card_in_a_narrow_pane(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, his_thread());
    let mut report = Vec::new();
    cx.update_window(handle, |_, window, cx| {
        for width in [1100.0f32, 900.0, 640.0, 480.0, 420.0, 360.0] {
            drawn_in(window, cx, width);
            let boxes = drawn_with(&view, "", window, cx);
            let when = format!("at {width} points");
            let card = boxes["chat-field"];
            let mut chips: Vec<(&str, Box4)> = ["chat-attach", "chat-setting-mode", "chat-setting-model", "chat-usage", "chat-voice"].into_iter().filter_map(|name| boxes.get(name).map(|chip| (name, *chip))).collect();
            chips.sort_by(|a, b| a.1.0.total_cmp(&b.1.0));
            assert!(chips.len() >= 3, "the row has its controls {when}: {:?}", names_with(&boxes, "chat-"));
            for (name, chip) in &chips {
                assert!(chip.3 <= field::CONTROLS + 0.5, "{name} is {} high {when}: its words do not wrap onto a second line: {chip:?} in {card:?}", chip.3);
                assert!(chip.0 >= card.0 - 0.5 && chip.0 + chip.2 <= card.0 + card.2 + 0.5, "{name} stands out of the card {when}: {chip:?} in {card:?}");
            }
            for pair in chips.windows(2) {
                assert!(pair[1].1.0 >= pair[0].1.0 + pair[0].1.2 - 0.5, "{} and {} stand over each other {when}: {:?} and {:?}", pair[0].0, pair[1].0, pair[0].1, pair[1].1);
            }
            report.push((width, card.2, chips.iter().map(|(name, chip)| (name.trim_start_matches("chat-"), chip.2.round())).collect::<Vec<_>>()));
        }
    })
    .unwrap();
    println!("width, the card's width, the controls (name, width): {report:?}");
}
