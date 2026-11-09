//! The Agents page and the Tools page put a name and what follows it on ONE size (fix104 g5, b42 way A). A name at 13.5 and the words after it at
//! 12 and 11.5 on `items_baseline()` stood half a point off each other, because a text has no baseline for a flex row to align (`look_rules`
//! `baseline_tests`). Now every piece of a line is of one size, so the boxes of one line have ONE top and ONE height, which is what is read
//! here, at the width of a window and at a narrow one; and the quiet words, larger than they were, give a row no more height than it had.

use super::agents_heard_row::row_is_one_line_or_holds_the_heard_word_under;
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
fn the_name_how_it_stands_and_the_newer_version_of_an_agent_are_one_size_on_one_line(cx: &mut TestAppContext) {
    if !crate::testkit::links::allowed() { return; }
    let (_guard, handle, _view) = the_page(cx, "agents-one-size", &["Claude Code", "Codex"], vec![newer(VendorId::Claude, "2.1.2", "2.1.9")]);
    let wide = drawn(cx, handle);
    for id in ["claude-code", "codex"] {
        let (name, word) = (format!("catalogue-name-{id}"), format!("catalogue-state-{id}"));
        one_top_and_height(id, &[(&name, wide.at(&name)), (&word, wide.at(&word))]);
        assert!(wide.at(&word).x >= wide.at(&name).right() - 0.5, "{id}: how it stands comes after the name along the line");
        // MENDED to the new fact (build195, h4): the name's line now ends with the heard word (`Not heard yet`), which gives a row no more height where
        // it is on the line (Codex), and goes under the name where the notice of a newer version has the room beside it (Claude Code): two lines.
        row_is_one_line_or_holds_the_heard_word_under("in the window", &wide, id, ROW, 0.5);
    }
    // The agent that has a newer version has it in the same size. MENDED to the new fact (the closed row of the open card in four groups): the heard word
    // has the right of the row, so in this test's window and font the notice has no room beside the name and stands on a line of its own under it, at the
    // name's left edge. (A real window of 872 points and more has the room: the notice stays beside the name there, as `golden_update_agents_page` draws it.)
    let (name, word, line) = (wide.at("catalogue-name-claude-code"), wide.at("catalogue-state-claude-code"), wide.at("catalogue-newer-claude-code"));
    one_top_and_height("with room, the name and how it stands", &[("the name", name), ("how it stands", word)]);
    assert!((line.h - name.h).abs() < 0.05, "the newer version is of the size of the name: {name:?} {line:?}");
    assert!(line.y >= name.bottom() - 0.5 && same(line.x, name.x), "the newer version is under the name, at its left edge: {name:?} {line:?}");

    // Narrow, the name never gives way, so what does not fit beside it goes to a line of its own: the sentence is under both. In the test's
    // font how it stands may go down too, now that it is 3 points wider than it was at 12; in a real window at 384 points it stays beside
    // the name. Every piece is still ONE size, and the row has room for the lines it holds.
    let boxes = narrow(cx, handle, 360.0, 800.0);
    let (name, word, line) = (boxes.at("catalogue-name-claude-code"), boxes.at("catalogue-state-claude-code"), boxes.at("catalogue-newer-claude-code"));
    let row = boxes.at("catalogue-row-claude-code");
    assert!(same(name.w, wide.at("catalogue-name-claude-code").w), "at 360 points the name keeps its width: {name:?}");
    // The sentence may wrap in its room: its box is then whole lines, each as high as the name's.
    let lines = line.h / name.h;
    assert!((word.h - name.h).abs() < 0.05 && lines >= 1.0 && (lines - lines.round()).abs() < 0.01, "at 360 points every piece is of the size of the name: {name:?} {word:?} {line:?}");
    assert!(line.y >= name.bottom() - 0.5 && line.y >= word.bottom() - 0.5, "at 360 points the sentence is on a line under both: {name:?} {word:?} {line:?}");
    assert!(row.bottom() >= line.bottom() - 0.5, "and the row has room for it: {row:?} {line:?}");
    // MENDED to the new fact (build195, h4): a row with nothing newer is as high at 360 points as it is wide, unless the heard word has no room beside the
    // name there: then it is under it, and the row holds that line too.
    row_is_one_line_or_holds_the_heard_word_under("at 360 points", &boxes, "codex", ROW, 2.0);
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
