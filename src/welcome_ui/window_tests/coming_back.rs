//! The card that comes back from a sign-in in a tab: it asks the agent again and then says how the agent stands now (signed in, or still
//! signed out and never ready), and the switch is as the person left it. Which program ended, and when, is the window's
//! (`shell::sign_in_back`); this is what the card does when it is told.

use super::*;

/// The agent as a test says it is, with no program to ask: a program of an agent is never started by a test, and with none to ask the
/// card's own asking only says that it is done.
fn without_program(mut row: Row) -> Row {
    row.program = None;
    row
}

fn answered(agent: Agent, signed_in: Option<bool>) -> Found {
    Found::Probed(agent, Probe::Answered { version: Some("1.0".into()), signed_in })
}

#[gpui_kit::test]
fn asking_again_says_nothing_of_the_agent_until_it_answers_and_then_the_dot_is_what_it_found(cx: &mut TestAppContext) {
    let rows = vec![without_program(signed_out(Agent::Codex)), without_program(ready(Agent::Claude))];
    let (_guard, handle, view) = welcome_window(cx, rows, None, WIDE);
    assert!(describe(cx, &view).contains("  Codex: needs sign-in [Sign in]\n"), "{}", describe(cx, &view));

    // The sign-in in the tab is over: the card asks, and until the programs have answered it says nothing of how any agent stands (it
    // does not say "ready" for an agent that has not been asked since it signed in, and does not say "needs sign-in" for it either).
    cx.update(|cx| view.update(cx, |view, cx| view.ask_again(Agent::Codex, cx)));
    let said = describe(cx, &view);
    assert!(said.contains("  Codex: looking\n") && said.contains("  Claude Code: looking\n"), "{said}");
    assert!(said.contains("  line: Looking for your agents\n") && !said.contains("[Sign in]"), "{said}");
    assert!(!is_drawn(cx, handle, "sign-in-codex") && !is_drawn(cx, handle, "welcome-switch"), "{:?}", drawn(cx, handle));

    // It signed in: the dot turns, the line that asked for the sign-in is gone and the agent is among the ones that Continue is for.
    cx.update(|cx| {
        view.update(cx, |view, cx| {
            view.heard(answered(Agent::Codex, Some(true)), cx);
            view.heard(Found::Done, cx);
        })
    });
    let said = describe(cx, &view);
    assert!(said.contains("  Codex: ready\n") && !said.contains("[Sign in]"), "{said}");
    assert!(said.contains("  line: Codex and Claude Code are ready\n"), "{said}");
    assert!(is_drawn(cx, handle, "welcome-switch") && !is_drawn(cx, handle, "sign-in-codex"), "{:?}", drawn(cx, handle));
}

#[gpui_kit::test]
fn an_agent_that_is_still_signed_out_after_the_sign_in_is_shown_so_and_never_as_ready(cx: &mut TestAppContext) {
    let rows = vec![without_program(signed_out(Agent::Codex)), without_program(ready(Agent::Claude))];
    let (_guard, handle, view) = welcome_window(cx, rows, None, WIDE);
    cx.update(|cx| view.update(cx, |view, cx| view.ask_again(Agent::Codex, cx)));
    // The program ended and the agent says it is not signed in: a login that was not finished, or was cancelled.
    cx.update(|cx| {
        view.update(cx, |view, cx| {
            view.heard(answered(Agent::Codex, Some(false)), cx);
            view.heard(Found::Done, cx);
        })
    });
    let said = describe(cx, &view);
    assert!(said.contains("  Codex: needs sign-in [Sign in]\n") && !said.contains("  Codex: ready"), "{said}");
    assert!(said.contains("  line: Claude Code is ready\n") && said.contains("  line: Codex needs sign-in [Sign in]\n"), "{said}");
    // The way to try again is there.
    assert!(is_drawn(cx, handle, "sign-in-codex"), "{:?}", drawn(cx, handle));
    let (heard, _listening) = listen(cx, &view);
    click(cx, handle, &view, "sign-in-codex");
    assert_eq!(*heard.borrow(), [Heard::SignIn(Agent::Codex)]);
}

#[gpui_kit::test]
fn the_switch_that_was_turned_off_is_off_when_the_card_comes_back(cx: &mut TestAppContext) {
    let rows = vec![without_program(signed_out(Agent::Codex)), without_program(ready(Agent::Claude))];
    let (_guard, _handle, view) = welcome_window(cx, rows.clone(), None, WIDE);
    cx.update(|cx| view.update(cx, |view, cx| view.turn(false, cx)));
    let left = cx.update(|cx| view.read(cx).leaving());
    drop(view);

    // The card that comes back is a new one: Continue would write into the agent's folder for the one that is ready, which the person had
    // said it was not to.
    let (_handle, back) = open_welcome_window(cx, rows, None, WIDE);
    assert!(describe(cx, &back).contains("  switch: on"), "a new card starts with the switch on: {}", describe(cx, &back));
    cx.update(|cx| back.update(cx, |back, cx| back.back_from(left, cx)));
    assert!(describe(cx, &back).contains("  switch: off"), "{}", describe(cx, &back));

    // A switch that was on stays on.
    let on = cx.update(|cx| back.update(cx, |back, cx| {
        back.turn(true, cx);
        back.leaving()
    }));
    cx.update(|cx| back.update(cx, |back, cx| back.back_from(on, cx)));
    assert!(describe(cx, &back).contains("  switch: on"), "{}", describe(cx, &back));
}
