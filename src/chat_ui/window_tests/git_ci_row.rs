//! The line of how the checks of a pull request ended (`b2073`, N18; `chat_ui/git_turn_card.rs`), drawn in the Thread's own window, under the card of what the turn did in
//! git: a pass is ONE quiet line with the number, how many checks and the short hash, and the time at its right; a failure is the same line in the warm word of a state with
//! `Fix`; the setting that hides the lines takes them out of sight and gives them back. What the window makes of a press, and when the line is made, is in
//! `workspace/ship/git_ci_window_tests.rs`; this is what is drawn.

use super::edit_and_revert::{Boxes, drawn_at};
use super::*;
use crate::chat::{CiLine, GitCard, GitRow, How, Item};
use crate::gitops::turn::{Made, Turn};

/// One turn that is over and said something.
fn a_turn_that_is_over() -> Vec<Event> {
    vec![
        Event::User { text: "commit it".into(), queued: false, files: Vec::new() },
        Event::Said { text: "Committed, and pushed.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 3 },
    ]
}

/// What the turn made in git: one commit.
fn the_card() -> GitCard {
    let made = Made { oid: "3f9a2c1".repeat(6), short: "3f9a2c1".to_string(), subject: "Fix the parser".to_string(), files: 2, added: 4, removed: 1 };
    GitCard {
        root: "/w".into(),
        branch: Some("alpha".into()),
        turn: Turn { branch: Some("alpha".into()), commits: vec![made], more: 0, files: 2, added: 4, removed: 1 },
        pull: None,
        pushing: false,
        rejected: None,
    }
}

/// How the checks of pull request 37 ended: `total` of them, `failed` of those failed.
fn ended(total: usize, failed: usize) -> CiLine {
    CiLine { root: "/w".into(), number: 37, sha: "8d5f74b".into(), total, failed, at: 1_700_000_000_000, hidden: false }
}

/// The places among the Thread's rows where the card of git and the lines of checks stand now.
fn places(cx: &mut TestAppContext, terminal: &Entity<Terminal>) -> (Vec<usize>, Vec<usize>) {
    cx.update(|cx| {
        let items = &terminal.read(cx).chat().expect("a conversation").items;
        let find = |want: fn(&GitRow) -> bool| items.iter().enumerate().filter(|(_, item)| matches!(item, Item::Git(row) if want(row))).map(|(at, _)| at).collect::<Vec<_>>();
        (find(|row| matches!(row, GitRow::Turn(_))), find(|row| matches!(row, GitRow::Ci(_))))
    })
}

/// What a window that was drawn says of the Thread when a name is not in it: the names of the Thread, with where each stands, and how many rows its list has.
fn what_is_drawn(cx: &mut TestAppContext, view: &Entity<ChatView>, boxes: &Boxes) -> String {
    let rows = cx.update(|cx| {
        let view = view.read(cx);
        (view.list.read(cx).item_count(), view.rows.len(), view.list.read(cx).is_following_tail())
    });
    let named: Vec<String> = boxes.iter().filter(|(name, _)| name.starts_with("chat-turn") || name.starts_with("chat-undrawn") || name.starts_with("chat-footer")).map(|(name, at)| format!("{name} {at:?}")).collect();
    format!("(list rows, built rows, follows its end) {rows:?}; the names of the card and of the end of the turn: {named:?}; all {} names", boxes.len())
}

#[gpui_kit::test]
fn the_line_of_checks_is_drawn_under_the_card_of_git_and_a_failure_has_fix_and_the_setting_hides_it(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = chat_window(cx, true, a_turn_that_is_over());
    let footer = cx.update(|cx| terminal.read(cx).chat().expect("a conversation").items.iter().position(|item| matches!(item, Item::Footer { .. })).expect("the turn has its end"));
    cx.update(|cx| terminal.update(cx, |terminal, cx| assert!(terminal.chat_put_under_turn(footer, GitRow::Turn(the_card()), cx), "the card is put")));

    // A pass: ONE line under the card, quiet, with its time at the right and no Fix.
    cx.update(|cx| terminal.update(cx, |terminal, cx| terminal.chat_put_ci(ended(14, 0), cx)));
    let (cards, lines) = places(cx, &terminal);
    assert_eq!((cards.len(), lines.len()), (1, 1), "a card and a line: {cards:?} {lines:?}");
    let (card, line) = (cards[0], lines[0]);
    assert!(line > card, "the line is under the card");
    let boxes = handle.update(cx, |_, window, cx| drawn_at(window, cx, 700.0)).unwrap();
    let said = what_is_drawn(cx, &view, &boxes);
    for name in [format!("chat-turn-git-card-{card}"), format!("chat-turn-git-ci-{line}"), format!("chat-turn-git-ci-head-{line}"), format!("chat-turn-git-ci-time-{line}")] {
        assert!(boxes.contains_key(&name), "{name} is drawn: {said}");
    }
    assert!(!boxes.keys().any(|name| name.starts_with("chat-turn-git-ci-fix-")), "a pass has no Fix: {said}");
    let (above, under) = (boxes[&format!("chat-turn-git-card-{card}")], boxes[&format!("chat-turn-git-ci-{line}")]);
    assert!(under.1 >= above.1 + above.3 - 0.5, "the line stands under the card: {above:?} {under:?}");
    assert!((under.0 - above.0).abs() < 0.5 && (under.2 - above.2).abs() < 0.5, "and in its column: {above:?} {under:?}");
    let (head, time) = (boxes[&format!("chat-turn-git-ci-head-{line}")], boxes[&format!("chat-turn-git-ci-time-{line}")]);
    assert!(time.0 > head.0 + head.2 * 0.5, "the time is at the right of the line: {head:?} {time:?}");

    // A failure after it is another line, with Fix.
    cx.update(|cx| terminal.update(cx, |terminal, cx| terminal.chat_put_ci(ended(14, 2), cx)));
    let (_, lines) = places(cx, &terminal);
    assert_eq!(lines.len(), 2, "a failure is another line: {lines:?}");
    let failing = lines[1];
    let boxes = handle.update(cx, |_, window, cx| drawn_at(window, cx, 700.0)).unwrap();
    let said = what_is_drawn(cx, &view, &boxes);
    assert!(boxes.contains_key(&format!("chat-turn-git-ci-fix-{failing}")), "the failure has Fix: {said}");
    assert!(!boxes.contains_key(&format!("chat-turn-git-ci-fix-{line}")), "the pass still has none: {said}");

    // The setting that hides the lines: no name of them is drawn, and they are drawn again when it is back.
    cx.update(|cx| terminal.update(cx, |terminal, cx| terminal.chat_hide_ci(true, cx)));
    let boxes = handle.update(cx, |_, window, cx| drawn_at(window, cx, 700.0)).unwrap();
    assert!(!boxes.keys().any(|name| name.starts_with("chat-turn-git-ci-")), "hidden: {:?}", boxes.keys().filter(|name| name.starts_with("chat-turn-git-ci-")).collect::<Vec<_>>());
    assert!(boxes.contains_key(&format!("chat-turn-git-card-{card}")), "the card stays");
    cx.update(|cx| terminal.update(cx, |terminal, cx| terminal.chat_hide_ci(false, cx)));
    let boxes = handle.update(cx, |_, window, cx| drawn_at(window, cx, 700.0)).unwrap();
    assert!(boxes.contains_key(&format!("chat-turn-git-ci-head-{line}")) && boxes.contains_key(&format!("chat-turn-git-ci-fix-{failing}")), "drawn again: {}", what_is_drawn(cx, &view, &boxes));
}
