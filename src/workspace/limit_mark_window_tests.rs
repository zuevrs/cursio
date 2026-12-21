//! A Thread that stopped at a limit of its plan is amber and not red (`fix186` t1, b767; the grill's F6, his answer A544a to its Q2): the dot of its tab
//! and of its row in the list, the ring round its pane and the words of its row say that it waits (`Limit · back in 2h`), where a failure that is broken
//! keeps the red and its `Failed`. Both are `Error` to every count and order; only how it is drawn differs (`limit_mark`).
//!
//! GPUI's test window; the Thread is told what a session would tell it, and the pane is told by the server what the agent said when it stopped. Nothing
//! is started and no agent is asked.

use super::limit_continue_window_tests::{LIMIT, PANE, Scene, THREE, at_its_limit, no_accounts, settle};
use crate::mark::Status;
use crate::wire::{AgentState, PaneStatus};
use gpui_kit::TestAppContext;

/// The server's word on the pane: the agent stopped with an error and said `said`, and nobody has looked at it yet.
fn stopped_with(cx: &mut TestAppContext, scene: &Scene, said: &str) {
    cx.update(|cx| {
        scene.ws.update(cx, |ws, cx| {
            let status = PaneStatus {
                state: AgentState::Error,
                message: Some(said.to_string()),
                serial: 1,
                task: Some("Write the tests".to_string()),
                activity: None,
                agent: Some("Claude Code".to_string()),
                subagents: Vec::new(),
                session: Some("limit-mark-thread".to_string()),
                doing: None,
            };
            let pane = ws.panes.get_mut(&PANE).expect("the pane of the Thread");
            pane.terminal.update(cx, |terminal, _| terminal.status = Some(status));
            pane.attention = true;
            cx.notify();
        });
    });
    settle(cx, scene.handle);
}

/// What the tab of the Thread, its row in the list and its ring say of it: the badge's mark, the row's look, mark and words, and the ring's mark.
struct Marks {
    badge: Option<Status>,
    limit: bool,
    row_look: crate::rail::Look,
    row_status: Option<Status>,
    row_words: String,
    ring: Option<Status>,
}

fn marks(cx: &mut TestAppContext, scene: &Scene) -> Marks {
    cx.update(|cx| {
        scene.ws.update(cx, |ws, cx| {
            let agents = ws.agents(cx);
            let badge = ws.badges(&[PANE], &agents).into_iter().next().expect("the pane has a badge");
            let row = ws.sidebar_rows(cx).into_iter().next().expect("the tab has a row");
            Marks {
                badge: badge.status(),
                limit: badge.limit,
                row_look: row.look,
                row_status: crate::sidebar::status_of(&row),
                row_words: row.second.clone(),
                ring: ws.ring_wants(cx).into_iter().find(|(id, _)| *id == PANE).map(|(_, status)| status),
            }
        })
    })
}

#[gpui_kit::test]
fn a_thread_that_stopped_at_its_limit_has_the_amber_dot_and_ring_and_says_when_it_is_back(cx: &mut TestAppContext) {
    let _store = no_accounts("limit-mark-amber");
    let scene = at_its_limit(cx, "limit-mark-amber", "Claude Code", &THREE, false, true);
    stopped_with(cx, &scene, LIMIT);
    let seen = marks(cx, &scene);
    assert!(seen.limit, "what the agent said is worded as a limit");
    assert_eq!(seen.badge, Some(Status::Limit), "the dot of its tab is the amber one");
    assert_eq!(seen.row_status, Some(Status::Limit), "and the dot of its row in the list");
    assert_eq!(seen.ring, Some(Status::Limit), "and the ring round the pane, which nobody has looked at");
    // It is still a failure to everything that counts: the look is `Error`, so the order, the counts and the notices are what they were.
    assert_eq!(seen.row_look, crate::rail::Look::Error);
    assert_eq!(seen.row_words, "Limit \u{b7} back in 2h", "the words of the row say what it is and when it is over");
}

#[gpui_kit::test]
fn a_failure_that_is_not_a_limit_stays_red_and_says_what_failed(cx: &mut TestAppContext) {
    let _store = no_accounts("limit-mark-red");
    let scene = at_its_limit(cx, "limit-mark-red", "Claude Code", &THREE, false, true);
    stopped_with(cx, &scene, "Connection refused");
    let seen = marks(cx, &scene);
    assert!(!seen.limit);
    assert_eq!(seen.badge, Some(Status::Failed));
    assert_eq!(seen.row_status, Some(Status::Failed));
    assert_eq!(seen.ring, Some(Status::Failed));
    assert!(seen.row_words.starts_with("Failed"), "{:?}", seen.row_words);
}

#[gpui_kit::test]
fn a_limit_that_was_looked_at_has_no_ring_and_no_dot_and_a_limit_that_says_no_time_is_the_bare_word(cx: &mut TestAppContext) {
    let _store = no_accounts("limit-mark-seen");
    let scene = at_its_limit(cx, "limit-mark-seen", "Claude Code", &THREE, false, true);
    stopped_with(cx, &scene, "Rate limit reached");
    let bare = marks(cx, &scene);
    assert_eq!((bare.badge, bare.row_words.as_str()), (Some(Status::Limit), "Limit"));
    cx.update(|cx| {
        scene.ws.update(cx, |ws, cx| {
            ws.panes.get_mut(&PANE).expect("the pane").attention = false;
            cx.notify();
        })
    });
    settle(cx, scene.handle);
    let seen = marks(cx, &scene);
    assert_eq!((seen.badge, seen.ring), (None, None), "a failure that was seen is over, as far as a tab goes, as it was");
}

#[test]
fn the_head_says_limit_for_a_failure_worded_as_a_limit_and_failed_for_the_rest() {
    use super::pane_view::{Stand, StateChip, limit_chip, limit_word, state_chip};
    assert_eq!(limit_word(Some("failed"), Some(LIMIT)), Some("limit"));
    assert_eq!(limit_word(Some("failed"), Some("Connection refused")), Some("failed"));
    assert_eq!(limit_word(Some("failed"), None), Some("failed"));
    // What is not a failure is never a limit, whatever it said.
    for word in ["working", "waiting", "done", "stopped"] {
        assert_eq!(limit_word(Some(word), Some(LIMIT)), Some(word));
    }
    assert_eq!(limit_word(None, Some(LIMIT)), None);
    assert_eq!(limit_chip(Some("limit"), Some(LIMIT), "Failed".into(), 0, None), "Limit \u{b7} back in 2h");
    assert_eq!(limit_chip(Some("limit"), Some("Rate limit reached"), "Failed".into(), 0, None), "Limit");
    assert_eq!(limit_chip(Some("failed"), Some(LIMIT), "Failed".into(), 0, None), "Failed", "only the head's word `limit` has the words of a limit");
    // A Thread left at its stop counts down to the reset from the stop: an hour on, one hour of the two is left, and when the two are by the chip promises nothing.
    assert_eq!(limit_chip(Some("limit"), Some(LIMIT), "Failed".into(), 3_600, None), "Limit \u{b7} back in 1h");
    assert_eq!(limit_chip(Some("limit"), Some(LIMIT), "Failed".into(), 2 * 3_600, None), "Limit");
    // A pane that the window found at its stop when Cursio was started again has stood there for a time that nothing here knows: its age is the window's own, so the chip counts nothing from it. It says the
    // time that was kept for its Thread, and `Limit` where none was kept or the kept one is by.
    let _clock = crate::testkit::limits::clock_in_test(1_800_000_000);
    let found = |resets_at| Some(crate::rail::LimitFound { resets_at });
    assert_eq!(limit_chip(Some("limit"), Some(LIMIT), "Failed".into(), 0, found(Some(1_800_000_000 + 1_800))), "Limit \u{b7} back in 30m");
    assert_eq!(limit_chip(Some("limit"), Some(LIMIT), "Failed".into(), 0, found(None)), "Limit", "not the two hours of its words, counted from the start");
    assert_eq!(limit_chip(Some("limit"), Some(LIMIT), "Failed".into(), 0, found(Some(1_800_000_000 - 1))), "Limit");
    assert_eq!(limit_chip(Some("failed"), Some(LIMIT), "Failed".into(), 0, found(Some(1_800_000_000 + 1_800))), "Failed", "and only the word `limit` has the words of a limit");
    assert_eq!(
        state_chip(Some("limit"), "Limit \u{b7} back in 2h", false),
        Some(StateChip { stand: Some(Stand::Limit), text: Some("Limit \u{b7} back in 2h".into()) })
    );
    assert_eq!(state_chip(Some("limit"), "Limit", true), None, "a pane that has ended says no state");
}
