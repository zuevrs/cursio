//! The clause of a cold resume in the tip of a row of the Sessions panel (`b1425`, `chat_states::cold`): a Claude session that has been quiet for an hour or
//! more says, last and dim, that going back to it reads the whole session again; any other row's tip is what it was. The words of the tip are the pure
//! `tip_of_row`; where it stands and that a younger session and another agent's have none is the real input path.

use super::session_archive_tests::{panel, past, settle};
use super::session_hand_tests::rest_on;
use super::*;
use crate::workspace::popover_kit::spots;
use gpui_kit::{AnyWindowHandle, TestAppContext};

const CLAUSE: &str = "Resuming reads the whole session again.";

#[test]
fn a_cold_row_has_the_clause_last_in_every_tip_it_has_and_a_tip_of_its_own_where_it_had_none() {
    // Nothing else to say: the tip is the title and the clause.
    assert_eq!(tip_of_row(false, false, false, "Fix".into(), "", "In ~/web.", true), Some(("Fix".into(), CLAUSE.into())));
    // A title that was cut, with its recap and its folder: the clause stands after both.
    assert_eq!(
        tip_of_row(false, true, false, "Fix the loader".into(), "Recap.", "In ~/web.", true),
        Some(("Fix the loader".into(), format!("Recap. In ~/web. {CLAUSE}")))
    );
    // In the list of every folder the folder stands first, and the clause is still last.
    assert_eq!(
        tip_of_row(false, false, true, "Fix".into(), "Recap.", "In ~/web.", true),
        Some(("Fix".into(), format!("In ~/web. {CLAUSE}")))
    );
    // A row that came back says why, and the clause follows it.
    let (label, hint) = tip_of_row(true, false, false, "Fix".into(), "", "In ~/web.", true).expect("a tip");
    assert!(label == BACK_WORD && hint.ends_with(CLAUSE), "{label}: {hint}");
}

#[test]
fn a_row_that_is_not_cold_has_the_tip_it_had_in_every_case_of_the_table() {
    for back in [false, true] {
        for cut in [false, true] {
            for all in [false, true] {
                assert_eq!(
                    tip_of_row(back, cut, all, "Fix".into(), "Recap.", "In ~/web.", false),
                    row_tip(back, cut, all, "Fix".into(), "Recap.", "In ~/web."),
                    "back {back}, cut {cut}, all {all}"
                );
            }
        }
    }
}

/// What the tip of the only row of a panel says in its place: the box of the tooltip when one comes up where a hand rests on the title.
fn tip_on_the_only_row(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Option<[f32; 4]> {
    let row = spots(cx, handle, "session-earlier-")["session-earlier-0"];
    rest_on(cx, handle, (row[0] + 40.0, row[1] + row[3] / 2.0))
}

#[gpui_kit::test]
fn the_row_of_a_claude_session_quiet_for_an_hour_has_a_tip_where_it_had_none(cx: &mut TestAppContext) {
    let (_guard, handle, _view) = panel(cx, 300.0, vec![past("cold-1", "Fix the loader", 61)]);
    settle(cx, handle);
    assert!(tip_on_the_only_row(cx, handle).is_some(), "an hour and a minute: the tip says what the resume costs");
}

#[gpui_kit::test]
fn the_row_of_a_claude_session_of_half_an_hour_has_no_tip(cx: &mut TestAppContext) {
    let (_guard, handle, _view) = panel(cx, 300.0, vec![past("warm-1", "Fix the loader", 30)]);
    settle(cx, handle);
    assert!(tip_on_the_only_row(cx, handle).is_none(), "half an hour: the cache is held and a title that fits has no tip");
}

#[gpui_kit::test]
fn the_row_of_another_agents_session_has_no_tip_whatever_its_age(cx: &mut TestAppContext) {
    let codex = sessions::Past { product: sessions::Product::Codex, ..past("codex-1", "Fix the loader", 600) };
    let (_guard, handle, _view) = panel(cx, 300.0, vec![codex]);
    settle(cx, handle);
    assert!(tip_on_the_only_row(cx, handle).is_none(), "ten hours old and not Claude's: nothing is said of its resume");
}
