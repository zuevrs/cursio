//! The words `Settings, Agents` of the first screen are a press (`WelcomeEvent::Agents`): in the line that says that no agent was found, in the line of an agent that has to sign in and in the
//! line under the switch. A press on them asks the window for that page and does nothing else, and the card stays for Continue.

use super::*;

/// The three lines that the words stand in, each with a state of the screen that draws it.
fn lines() -> Vec<(&'static str, Vec<Row>)> {
    vec![
        ("no agent found", none_found()),
        ("one that has to sign in, alone", vec![signed_out(Agent::Claude), away(Agent::Codex)]),
        ("the line under the switch", vec![ready(Agent::Claude), ready(Agent::Codex)]),
    ]
}

#[gpui_kit::test]
fn the_words_settings_agents_are_a_press_that_asks_for_that_page_and_nothing_else_in_every_line_they_stand_in(cx: &mut TestAppContext) {
    for (state, rows) in lines() {
        let (_guard, handle, view) = welcome_window(cx, rows, None, WIDE);
        let (heard, _listening) = listen(cx, &view);
        assert!(is_drawn(cx, handle, "welcome-agents-link"), "{state}: {:?}", drawn(cx, handle));
        let before = describe(cx, &view);
        click(cx, handle, &view, "welcome-agents-link");
        assert_eq!(*heard.borrow(), [Heard::Agents], "{state}: one press asks once, and for nothing else (the switch is not flipped by a press on the words under it)");
        assert_eq!(describe(cx, &view), before, "{state}: the card is as it was, nothing was set up");
        assert!(is_drawn(cx, handle, "welcome-next"), "{state}: the card stays for Continue");
    }
}

#[gpui_kit::test]
fn the_words_settings_agents_are_pressed_by_enter_where_the_keyboard_is_on_them(cx: &mut TestAppContext) {
    let (_guard, handle, view) = welcome_window(cx, none_found(), None, WIDE);
    let (heard, _listening) = listen(cx, &view);
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| window.focus(&view.agents_focus, cx));
        window.render_frame(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    let at = cx.update_window(handle, |_, window, _| controls::stop_here(window)).expect("the window is open");
    assert_eq!(at.as_deref(), Some("welcome-agents-link"), "the words are a stop of the keyboard, with the name that a script reads");
    assert!(heard.borrow().is_empty());
    tap(cx, handle, "enter");
    assert_eq!(*heard.borrow(), [Heard::Agents], "Enter on the words is a press of them");
}

/// The words are one press of the page whatever the language: the Russian window has the same press in its own sentence.
#[gpui_kit::test]
fn with_russian_the_words_of_the_page_are_a_press_too(cx: &mut TestAppContext) {
    let _speaking = crate::testkit::i18n::forced::speak(crate::i18n::Lang::Ru);
    for (state, rows) in lines() {
        let (_guard, handle, view) = welcome_window(cx, rows, None, WIDE);
        let (heard, _listening) = listen(cx, &view);
        click(cx, handle, &view, "welcome-agents-link");
        assert_eq!(*heard.borrow(), [Heard::Agents], "{state}");
    }
}
