//! What the view of a session says of each of the ten, cell by cell: after each recorded start and bridge, before the agent has spoken, and which cells nothing shows either way.
//!
//! The tables are the record of what is evidenced and what is not. A cell that a new recording or test proves, or that a program stops saying, makes a row here differ, and the row is mended to the
//! new fact with the evidence that shows it: a table is never loosened to let a change pass.

use super::*;
use crate::vendors::session_actions::Route;

/// What the view says of a session that is up and idle for an agent that has not answered `initialize` yet, by what its card records: the cells that only an answer can say are `?`.
const SILENT: [(VendorId, &str); 10] = [
    (VendorId::Pi, "Y.r ? ? N.r N.r Y.r N.r N.r N.r ? Y.r ? N.o"),
    (VendorId::Cursor, "Y.r ? ? N.r N.r Y.r W.r W.r W.r Y.r Y.r ? N.o"),
    // Mended to the new fact: the questions of OpenCode and Devin are a yes on their card, because a form that each really asked is replayed (`recorded_questions.rs`).
    (VendorId::OpenCode, "Y.r ? ? ? ? Y.r W.r W.r W.r Y.r Y.r ? N.o"),
    (VendorId::Gemini, "Y.r ? ? N.r N.r Y.r W.r W.r W.r Y.r Y.r ? N.o"),
    (VendorId::Grok, "Y.r ? ? N.r N.r Y.r W.r W.r W.r Y.r Y.r ? N.o"),
    (VendorId::Dsh, "Y.r ? ? N.r N.r N.r W.r N.r W.r Y.r Y.r ? N.o"),
    (VendorId::Droid, "Y.r ? ? ? ? Y.r W.r W.r W.r Y.r Y.r ? N.o"),
    (VendorId::Hermes, "Y.r ? ? N.r N.r Y.r W.r ? W.r Y.r Y.r ? N.o"),
    (VendorId::Antigravity, "Y.r ? ? N.r N.r Y.r W.r N.r W.r ? Y.r ? N.o"),
    (VendorId::Devin, "Y.r ? ? ? ? Y.r W.r W.r W.r Y.r Y.r ? N.o"),
];

/// What no recording and no test of a card shows either way, at any of its starts: the cells that say `?` wherever the card is read. A native call is on every row, for nothing that an agent
/// says is one.
const GAPS: [(VendorId, &[Action]); 10] = [
    (VendorId::Pi, &[Action::Questions, Action::NativeCall]),
    (VendorId::Cursor, &[Action::NativeCall]),
    // Mended to the new fact: the questions of OpenCode and Devin are a yes, because a form that each really asked is replayed (`recorded_questions.rs`), so neither lists them as a gap.
    (VendorId::OpenCode, &[Action::NativeCall]),
    (VendorId::Gemini, &[Action::NativeCall]),
    (VendorId::Grok, &[Action::NativeCall]),
    (VendorId::Dsh, &[Action::NativeCall]),
    (VendorId::Droid, &[Action::NativeCall]),
    (VendorId::Hermes, &[Action::AllowAlways, Action::NativeCall]),
    (VendorId::Antigravity, &[Action::Questions, Action::NativeCall]),
    (VendorId::Devin, &[Action::NativeCall]),
];

#[test]
fn the_view_of_each_recorded_start_of_the_ten_is_its_row_of_the_table() {
    for start in &RECORDED {
        let started = begin(&line_of(start.card), &recorded_answer(start.file));
        assert_row(start.label, &started.at_rest(), start.at_rest);
    }
}

#[test]
fn before_the_agent_has_answered_the_view_stands_on_the_card_and_leaves_unknown_what_only_an_answer_can_say() {
    for (card, row) in SILENT {
        let said = Said::starting(1, card.spec().key, Route::Acp);
        let view = SessionActions::of(Target::default(), &said, &Live::idle());
        assert_row(&format!("{card:?} before it speaks"), &view, row);
        // Nothing that the agent says in this run stands under any cell yet.
        for (action, ability) in view.all() {
            assert!(!ability.from_this_run(), "{card:?}: {action:?} is {ability:?} before the agent has said anything");
        }
    }
}

#[test]
fn the_cells_that_nothing_shows_either_way_are_the_ones_that_the_table_lists_as_gaps() {
    for card in others() {
        let mut rows: Vec<SessionActions> = RECORDED.iter().filter(|start| start.card == card).map(|start| begin(&line_of(card), &recorded_answer(start.file)).at_rest()).collect();
        if let Some((bridge, _, _)) = BRIDGED.iter().find(|(own, _, _)| *own == card) {
            let line = if *bridge == VendorId::Pi { pi_rpc_line() } else { dsh_sdk_line() };
            rows.push(begin(&line, &bridge_answer(card)).at_rest());
        }
        assert!(!rows.is_empty(), "{card:?} has a start");
        let unknown: Vec<Action> = COLUMNS.iter().copied().filter(|action| rows.iter().all(|view| view.get(*action) == Ability::Unknown)).collect();
        let (_, listed) = GAPS.iter().find(|(own, _)| *own == card).unwrap_or_else(|| panic!("{card:?} has a line of gaps"));
        assert_eq!(&unknown, listed, "{card:?}: what stays unknown at every one of its starts");
    }
}

#[test]
fn what_an_answer_can_say_is_never_left_unknown_once_the_agent_has_spoken() {
    // A cell that is `?` is `?` because the card records nothing for it. The cells that an answer to `initialize` speaks of (resume, fork, pictures, steering) are never `?` once the agent has spoken.
    for start in &RECORDED {
        let started = begin(&line_of(start.card), &recorded_answer(start.file));
        let view = started.at_rest();
        for action in [Action::Resume, Action::Fork, Action::ForkAtMessage, Action::Steer, Action::SteerFiles, Action::Pictures] {
            assert_ne!(view.get(action), Ability::Unknown, "{}: {action:?} is something that the answer says", start.label);
        }
    }
}
