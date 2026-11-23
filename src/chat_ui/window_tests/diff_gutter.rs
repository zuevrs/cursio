//! The numbers beside the rows of a change that came with an exact patch (b2200): each row of the diff card has the line it is at in the file as it was and in the file as it is,
//! two columns before its sign, and a change that came as text, which has no place in its file, has no gutter and is as it was. This reads where the numbers are drawn, by their
//! names (`chat-hunk-no-old-N`, `chat-hunk-no-new-N`), and never how big or what colour they are. What the numbers are is `chat_ui::gutter` and `chat_tools::hunk_starts_tests`.
//! No agent runs: the Thread is told by hand.

use super::composer_and_bar::boxes_drawn;
use super::*;
use crate::chat::{Detail, How};

const PATH: &str = "src/app.rs";

fn said(details: Vec<Detail>) -> Vec<Event> {
    vec![
        Event::Hello { who: "Claude Code".into(), cwd: "/w".into(), ready: true, session: Some("s-gutter".into()) },
        Event::User { text: "tidy the app".into(), queued: false, files: Vec::new() },
        Event::ToolBegan { id: "t42".into(), title: format!("Edit {PATH}"), kind: "edit".into(), parent: None, agent: None, args: None },
        Event::ToolEnded { id: "t42".into(), title: format!("Edit {PATH}"), ok: true, details, stopped: false },
        Event::Said { text: "Done.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 2 },
    ]
}

/// The boxes of the Thread when the edit has been pressed open, so that its diff card is drawn.
fn drawn_with(cx: &mut TestAppContext, details: Vec<Detail>) -> std::collections::BTreeMap<String, (f32, f32, f32, f32)> {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, said(details));
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        window.bounds_changed(cx);
        view.update(cx, |view, cx| {
            view.folds.insert(1, true);
            // An edit is a line until it is pressed: its hunks are in what it opens to.
            view.toggle("tool-1", 1, cx);
            cx.notify();
        });
        for _ in 0..3 {
            window.render_frame(cx);
        }
        crate::probe::forget();
        window.render_frame(cx);
        boxes_drawn()
    })
    .unwrap()
}

fn cell(boxes: &std::collections::BTreeMap<String, (f32, f32, f32, f32)>, name: &str) -> (f32, f32, f32, f32) {
    *boxes.get(name).unwrap_or_else(|| panic!("{name} is not drawn: {:?}", boxes.keys().filter(|key| key.contains("hunk")).collect::<Vec<_>>()))
}

#[gpui_kit::test]
fn a_change_with_a_place_has_its_old_and_new_line_beside_each_row_in_two_columns_and_a_row_has_only_the_side_it_is_on(cx: &mut TestAppContext) {
    let boxes = drawn_with(
        cx,
        vec![
            Detail::File(PATH.into()),
            Detail::At(41),
            Detail::Same("a41".into()),
            Detail::Same("a42".into()),
            Detail::Removed("old43".into()),
            Detail::Added("new43".into()),
            Detail::Added("extra43".into()),
            Detail::Same("a44".into()),
            Detail::Same("a45".into()),
        ],
    );
    // The rows, top to bottom, with the numbers that each has: a line that stays has both, a line taken away only its old one, a line put in only its new one.
    let rows: [(&str, &str); 7] = [("old-41", "new-41"), ("old-42", "new-42"), ("old-43", ""), ("", "new-43"), ("", "new-44"), ("old-44", "new-45"), ("old-45", "new-46")];
    let probe_of = |side: &str| format!("chat-hunk-no-{side}");
    let mut tops = Vec::new();
    for (old, new) in rows {
        let (old_box, new_box) = (
            (!old.is_empty()).then(|| cell(&boxes, &probe_of(old))),
            (!new.is_empty()).then(|| cell(&boxes, &probe_of(new))),
        );
        if let (Some(old_box), Some(new_box)) = (old_box, new_box) {
            assert!((old_box.1 - new_box.1).abs() <= 0.5, "{old} and {new} are on one row: {old_box:?} {new_box:?}");
            assert!(old_box.0 + old_box.2 <= new_box.0 + 0.5, "the old column is before the new: {old_box:?} {new_box:?}");
        }
        tops.push(old_box.or(new_box).expect("a row has a number").1);
    }
    assert!(tops.windows(2).all(|pair| pair[0] < pair[1]), "the numbers go down the card with its rows: {tops:?}");
    // A row has only the side it is on: no cell of the other column stands on the row of a line that was taken away or put in.
    let on_the_row = |top: f32, prefix: &str| boxes.iter().any(|(name, found)| name.starts_with(prefix) && (found.1 - top).abs() <= 0.5);
    assert!(!on_the_row(tops[2], "chat-hunk-no-new-"), "a line that was taken away has no new number");
    assert!(!on_the_row(tops[3], "chat-hunk-no-old-") && !on_the_row(tops[4], "chat-hunk-no-old-"), "a line that was put in has no old number");
    // Each column is one column: every cell of it begins at one edge, so the words of the rows are at one edge too.
    for side in ["chat-hunk-no-old-", "chat-hunk-no-new-"] {
        let lefts: Vec<f32> = boxes.iter().filter(|(name, _)| name.starts_with(side)).map(|(_, found)| found.0).collect();
        assert!(!lefts.is_empty() && lefts.iter().all(|left| (left - lefts[0]).abs() <= 0.5), "{side}: {lefts:?}");
    }
}

#[gpui_kit::test]
fn a_change_that_came_as_text_has_no_gutter(cx: &mut TestAppContext) {
    // The same change, told as the snippet that the agent edited: there is no place in its file to number from.
    let boxes = drawn_with(
        cx,
        vec![Detail::File(PATH.into()), Detail::Same("a44".into()), Detail::Removed("old43".into()), Detail::Added("new43".into()), Detail::Same("a45".into())],
    );
    assert!(boxes.contains_key("chat-hunk-head-t42-0"), "the card of the change is drawn: {:?}", boxes.keys().filter(|key| key.contains("hunk")).collect::<Vec<_>>());
    assert!(boxes.keys().all(|name| !name.starts_with("chat-hunk-no-")), "no numbers: {:?}", boxes.keys().filter(|key| key.contains("hunk")).collect::<Vec<_>>());
}
