//! b4942: what a found row says once the person has gone through its sign-in: it keeps its words and has no step, when the card comes back and when it was showing, and the rows of the agents that were not gone through, and of one that SAID it is signed out, keep theirs.

use super::*;

/// An agent that is here and that nothing says anything of: found.
fn found(agent: Agent) -> Row {
    row(agent, true, None)
}

/// The agent as a test says it is, with no program to ask: a program of an agent is never started by a test.
fn without_program(mut row: Row) -> Row {
    row.program = None;
    row
}

#[gpui_kit::test]
fn a_found_agent_whose_sign_in_was_gone_through_keeps_its_words_and_loses_its_step_when_the_card_comes_back(cx: &mut TestAppContext) {
    let rows = vec![ready(Agent::Claude), signed_out(Agent::Codex), found(Agent::Gemini), found(Agent::Pi)];
    let (_guard, handle, view) = welcome_window(cx, rows.clone(), None, WIDE);
    let said = describe(cx, &view);
    assert!(said.contains("  Gemini CLI: found [Sign in]\n") && said.contains("  line: Gemini CLI is found [Sign in]\n"), "{said}");
    let (heard, _listening) = listen(cx, &view);
    click(cx, handle, &view, "sign-in-gemini-cli");
    assert_eq!(*heard.borrow(), [Heard::SignIn(Agent::Gemini)]);

    // The window takes the card away for the tab and, when the program of the tab ends, opens a new one and gives it what the old one left (`shell::sign_in_back`).
    let left = cx.update(|cx| view.read(cx).leaving());
    drop(view);
    let (handle, back) = open_welcome_window(cx, rows, None, WIDE);
    assert!(describe(cx, &back).contains("  Gemini CLI: found [Sign in]\n"), "a new card does not know what the person did");
    cx.update(|cx| back.update(cx, |back, cx| back.back_from(left, cx)));
    let said = describe(cx, &back);
    // Cursio still cannot see whether Gemini CLI is signed in, and says so as it did: the row keeps its words and has no step, for the same step under the same words would say that the first did nothing.
    assert!(said.contains("  Gemini CLI: found\n") && said.contains("  line: Gemini CLI is found\n"), "{said}");
    // The agent that the person did not go through keeps its step, and so does one that SAID it is signed out: that is a fact, and the step is how it is mended.
    assert!(said.contains("  pi: found [Sign in]\n") && said.contains("  line: pi is found [Sign in]\n"), "{said}");
    assert!(said.contains("  Codex: needs sign-in [Sign in]\n"), "{said}");
    let names = drawn(cx, handle);
    assert!(!names.iter().any(|name| name == "sign-in-gemini-cli"), "its step is not drawn: {names:?}");
    assert!(names.iter().any(|name| name == "sign-in-pi") && names.iter().any(|name| name == "sign-in-codex"), "{names:?}");
}

#[gpui_kit::test]
fn the_card_that_is_showing_when_an_install_ends_keeps_the_step_of_the_agent_and_loses_it_only_for_a_sign_in_that_was_gone_through(cx: &mut TestAppContext) {
    let rows = vec![without_program(ready(Agent::Claude)), without_program(found(Agent::Gemini)), without_program(found(Agent::Pi))];
    let (_guard, handle, view) = welcome_window(cx, rows, None, WIDE);
    // The end of an install asks the card the same as the end of a sign-in does (`shell::sign_in_back`): pi was installed meanwhile and nothing says that it is signed in, so its step is still its way.
    cx.update(|cx| view.update(cx, |view, cx| view.ask_again(Agent::Pi, cx)));
    cx.update(|cx| view.update(cx, |view, cx| view.heard(Found::Done, cx)));
    let said = describe(cx, &view);
    assert!(said.contains("  pi: found [Sign in]\n") && said.contains("  Gemini CLI: found [Sign in]\n"), "{said}");
    // The person goes through the sign-in of Gemini CLI from this card, and the card is asked again when that ends: its row has no step now, and pi's has.
    click(cx, handle, &view, "sign-in-gemini-cli");
    cx.update(|cx| view.update(cx, |view, cx| view.ask_again(Agent::Gemini, cx)));
    cx.update(|cx| view.update(cx, |view, cx| view.heard(Found::Done, cx)));
    let said = describe(cx, &view);
    assert!(said.contains("  Gemini CLI: found\n") && said.contains("  pi: found [Sign in]\n"), "{said}");
    assert!(!is_drawn(cx, handle, "sign-in-gemini-cli") && is_drawn(cx, handle, "sign-in-pi"), "{:?}", drawn(cx, handle));
    // And the agent that now says it is signed in is ready, whatever the person did.
    cx.update(|cx| {
        view.update(cx, |view, cx| {
            view.heard(Found::Probed(Agent::Gemini, Probe::Answered { version: Some("1.0".into()), signed_in: Some(true) }), cx);
        })
    });
    assert!(describe(cx, &view).contains("  Gemini CLI: ready\n"), "{}", describe(cx, &view));
}
