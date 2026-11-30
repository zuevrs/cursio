//! The head of the page of an agent and the Tools page put a name and what follows it on ONE size (fix104 g5, b42 way A). A name at 13.5 and the words after it at
//! 12 and 11.5 on `items_baseline()` stood half a point off each other, because a text has no baseline for a flex row to align (`look_rules`
//! `baseline_tests`). Now every piece of a line is of one size, so the boxes of one line have ONE top and ONE height, which is what is read
//! here, at the width of a window and at a narrow one; and the quiet words give a row no more height than it had.

use super::agents_update::{newer, the_page};
use super::tools_calm::tools_window;
use super::welcome_settings::narrow;
use super::*;
use crate::vendors::VendorId;

/// The height of a row of either list, as it was before the words were made one size: the mark is taller than any text, so the row was
/// never the height of its words.
const ROW: f32 = 44.0;

/// The pieces of one line stand at one top and are one height: one baseline, and no piece in a size of its own.
fn one_top_and_height(context: &str, pieces: &[(&str, Spot)]) {
    let (first, spot) = pieces[0];
    for (name, other) in &pieces[1..] {
        assert!(
            (other.y - spot.y).abs() < 0.05 && (other.h - spot.h).abs() < 0.05,
            "{context}: {name} {other:?} is not on the line of {first} {spot:?}: two baselines or two sizes"
        );
    }
}

#[gpui_kit::test]
fn the_name_and_how_it_stands_in_the_head_of_the_page_of_an_agent_are_one_size_on_one_line(cx: &mut TestAppContext) {
    if !crate::testkit::links::allowed() { return; }
    let (_guard, handle, _view) = the_page(cx, "agents-one-size", &["Claude Code", "Codex"], vec![newer(VendorId::Claude, "2.1.2", "2.1.9")]);
    let wide = drawn(cx, handle);
    let (name, word) = (wide.at("agent-page-name"), wide.at("agent-page-word"));
    one_top_and_height("in the window", &[("the name", name), ("how it stands", word)]);
    assert!(word.x >= name.right() - 0.5, "how it stands comes after the name along the line: {name:?} {word:?}");
    // The newer version is told in the page under the head and not in the head.
    let (head, line) = (wide.at("agent-page-head"), wide.at("agent-page-newer"));
    // The pin of the head's height (56) is DELETED, a pin of look (rule 8): the head is as tall as its lines now, so that the sentence of what to do is never cut.
    assert!(line.y >= head.bottom() - 0.5, "{head:?} {line:?}");
    // Narrow, the word keeps the size of the name (the head is as tall as its lines there: it keeps no height of 56, which the account and the button under the words would break). MENDED with the head that keeps the NAME whole (`agent_page_head`, pinned in `agent_page_head.rs`): where
    // the column has not the room for the name and the word on one line, the word stands UNDER the name, at its left and in its 17 points, and not beside it with the name cut to `C…`.
    let boxes = narrow(cx, handle, 360.0, 800.0);
    let (name, word) = (boxes.at("agent-page-name"), boxes.at("agent-page-word"));
    assert!((word.h - name.h).abs() < 0.05, "at 360 points how it stands is not the size of the name: {name:?} {word:?}");
    let beside = (word.y - name.y).abs() < 0.05 && word.x >= name.right() - 0.5;
    let under = (word.x - name.x).abs() < 0.05 && word.y >= name.bottom() - 0.05;
    assert!(beside || under, "at 360 points how it stands is neither after the name on its line nor under it: {name:?} {word:?}");
}

#[gpui_kit::test]
fn the_name_of_a_row_of_the_tools_page_and_where_it_stands_are_one_size_on_one_line(cx: &mut TestAppContext) {
    let (_guard, handle, _view) = tools_window(cx, &Config::default());
    let wide = drawn(cx, handle);
    let narrow_boxes = narrow(cx, handle, 560.0, 900.0);
    for (label, boxes) in [("in the window", &wide), ("at 560 points", &narrow_boxes)] {
        let rows: Vec<(&str, usize)> = std::iter::once(("tools-threads", 0)).chain((0..6).map(|ix| ("tools-agent", ix))).collect();
        assert_eq!(rows.len(), 7, "the Threads and six agents");
        for (prefix, ix) in rows {
            let (name, word) = (format!("{prefix}-name-{ix}"), format!("{prefix}-rest-{ix}"));
            one_top_and_height(&format!("{label}, {prefix} {ix}"), &[(&name, boxes.at(&name)), (&word, boxes.at(&word))]);
            assert!(boxes.at(&word).x >= boxes.at(&name).right() - 0.5, "{label}, {prefix} {ix}: where it stands comes after the name along the line");
            assert!(same(boxes.at(&name).w, wide.at(&name).w), "{label}, {prefix} {ix}: the name keeps its room, what follows it gives way first: {:?}", boxes.at(&name));
        }
        let rows: Vec<(&String, &Spot)> = boxes.0.iter().filter(|(name, _)| name.starts_with("tools-row-")).collect();
        assert_eq!(rows.len(), 7, "{label}: the Threads' row and six agents: {rows:?}");
        for (name, spot) in rows {
            assert!((spot.h - ROW).abs() < 0.5, "{label}: {name} is as high as it was, the word at the size of the name gives it no more: {spot:?}");
        }
    }
}
