//! The Agents page says of each agent that is here whether Cursio has heard a pane of it tell how it stands (`build195_customize_heard_and_read`, h4): one
//! quiet word, at the right of the row where the page has the room for it and at the end of the name's line where it has not. An agent that has no pane the server knows of is `Not heard yet`, never a claim about the past;
//! what the server says is asked when the page is opened (`SetUp::heard`), and a window test asks nothing: it says what the server would.

use super::agent_list::entries_named;
use super::agents_update::the_page;
use super::*;
use crate::vendors::VendorId;
use crate::welcome::stand::Stand;
use std::collections::HashMap;
use std::time::Duration;

/// What the height of an agent's row is, now that the name's line ends with the heard word: the height of a row of one line (within `tolerance`) where
/// the word is on the name's line, or the row has none (an agent that is not one of the first screen's); and where the word has gone under the name for
/// want of room beside it, as the notice of an update does, the row of the name's line and one line more, holding the word, and no more. This is the
/// one place that says it, for the pins of the rows that counted one line (`one_size_rows`, `agents_update`, `agents_calm`: mended to this fact).
pub(super) fn row_is_one_line_or_holds_the_heard_word_under(context: &str, boxes: &Drawn, id: &str, one_line: f32, tolerance: f32) {
    let (row, name) = (boxes.at(&format!("catalogue-row-{id}")), boxes.at(&format!("catalogue-name-{id}")));
    let (heard, newer) = (format!("catalogue-heard-{id}"), format!("catalogue-newer-{id}"));
    // MENDED to the new fact (the closed row of the open card in four groups, `catalogue_page/rows.rs`): the heard word has the right of the row, beside the
    // button, and the room it takes is not the name's line's, so where the name's line has no room for the notice of a newer version (in a test's window and
    // font it never has) the notice stands under the name, at its left edge: the row is the name's line and the notice's line, and no more.
    if boxes.has(&newer) && boxes.at(&newer).y >= name.bottom() - 0.5 {
        let notice = boxes.at(&newer);
        assert!(
            row.h >= one_line - tolerance && row.bottom() >= notice.bottom() - 0.5 && row.h <= one_line + name.h + tolerance,
            "{context}: {id}: the notice of a newer version is under the name, in a row of the name's line and one line more: {row:?} {notice:?}"
        );
        return;
    }
    if !boxes.has(&heard) || boxes.at(&heard).y < name.bottom() - 0.5 {
        assert!((row.h - one_line).abs() <= tolerance, "{context}: {id}: the heard word is on the name's line and gives the row no more height: {row:?}");
    } else {
        let under = boxes.at(&heard);
        assert!(
            row.h >= one_line - tolerance && row.bottom() >= under.bottom() - 0.5 && row.h <= one_line + name.h + tolerance,
            "{context}: {id}: the heard word is under the name, in a row of the name's line and one line more: {row:?} {under:?}"
        );
    }
}

#[gpui_kit::test]
fn an_agent_with_no_pane_says_not_heard_yet_and_one_that_was_heard_says_how_long_ago(cx: &mut TestAppContext) {
    let (_guard, handle, view) = the_page(cx, "agents-heard", &["Claude Code", "Codex"], Vec::new());
    let boxes = drawn(cx, handle);
    let seen = said(cx, &view);
    assert!(seen.contains("  heard claude-code: Not heard yet\n") && seen.contains("  heard codex: Not heard yet\n"), "{seen}");
    // It is drawn on the name's line, after how the agent stands, and a row that has it is as high as a row was. MENDED to the new fact (the open card in
    // four groups, `catalogue_page/rows.rs`): in a window as wide as this one it stands at the right of the row, beside the button, in a smaller type than
    // the name's line, so it is on the line of how the agent stands by the middle of its box and not by its top.
    for id in ["claude-code", "codex"] {
        let (state, heard, row) = (format!("catalogue-state-{id}"), format!("catalogue-heard-{id}"), format!("catalogue-row-{id}"));
        assert!(boxes.has(&heard), "{id}: {:?}", boxes.0.keys().collect::<Vec<_>>());
        assert!(boxes.at(&heard).x >= boxes.at(&state).right() - 0.5, "{id}: after how it stands: {:?} {:?}", boxes.at(&state), boxes.at(&heard));
        assert!(same(boxes.at(&heard).middle(), boxes.at(&state).middle()), "{id}: on the line of how it stands: {:?} {:?}", boxes.at(&state), boxes.at(&heard));
        assert!((boxes.at(&row).h - 44.0).abs() < 0.5, "{id}: the quiet word gives the row no more height: {:?}", boxes.at(&row));
    }

    // The server says that a pane of Claude Code spoke 3 hours ago: its row says so, and Codex, with no pane, has still not been heard.
    cx.update(|cx| {
        view.update(cx, |view, cx| {
            view.heard_stand_in(HashMap::from([(VendorId::Claude, Duration::from_secs(3 * 3600))]));
            cx.notify();
        })
    });
    let seen = said(cx, &view);
    assert!(seen.contains("  heard claude-code: Heard 3h ago\n"), "{seen}");
    assert!(seen.contains("  heard codex: Not heard yet\n"), "{seen}");
}

#[gpui_kit::test]
fn nothing_is_said_of_an_agent_that_is_not_here_or_of_one_of_the_persons_own(cx: &mut TestAppContext) {
    let (_guard, _handle, view) = the_page(cx, "agents-heard-silent", &["Claude Code"], Vec::new());
    let entry = entries_named(&["Claude Code"]).remove(0);
    let word = |cx: &mut TestAppContext, entry: &crate::catalogue::Entry, stand| cx.update(|cx| view.read(cx).agent_heard(entry, stand));
    assert_eq!(word(cx, &entry, Stand::Ready), Some("Not heard yet".to_string()));
    assert_eq!(word(cx, &entry, Stand::NotInstalled), None, "an agent that is not here has no pane to hear");
    // A program of the person's own that goes by the name of an agent is not that agent.
    let own = crate::catalogue::Entry { own: true, ..entry.clone() };
    assert_eq!(word(cx, &own, Stand::Ready), None);
}
