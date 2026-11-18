//! `/btw` and `/side` typed and sent in a Thread of an agent that is not omp (b2425, `research115` p1). They were an ordinary full turn with the agent's tools and a row in its
//! history, or, where the agent's card lists the name for its own screen (Claude Code's `btw`), a line that said where that screen is; now the Thread says where the door of the
//! side is, in one quiet line, and the words stay in the field, since nothing was done with them. The pure rows for each of the nine agents are `chat_offer::side_words_tests`;
//! here the Thread is a window, for Claude Code (a card with a side) and pi (a card with none, which gets the same line).
//! No agent runs: what the window says to its agent is read from `said_so`.

use super::*;

/// The Thread of the agent, as the program of the pane tells it, and one turn in it.
fn thread_of(who: &str, cx: &mut TestAppContext) -> (WindowGuard, AnyWindowHandle, Entity<Terminal>, Entity<ChatView>) {
    let mut events = vec![Event::Hello { who: who.into(), cwd: "/w".into(), ready: true, session: Some("s-side".into()) }];
    events.extend(one_turn());
    slash_window(cx, events)
}

/// The line for a typed word of the side: the same for every agent, with the key that the window binds to `Ask on the side`.
fn the_line(name: &str) -> String {
    format!("/{name} is for Ask on the side. Press {} or choose it in the palette.", crate::keymap::live::shown("ask-on-the-side"))
}

fn notes_of(terminal: &Entity<Terminal>, cx: &mut TestAppContext) -> Vec<String> {
    cx.update(|cx| quiet_notes(terminal, cx))
}

/// Typed and sent: neither word reaches the agent, both stay in the field, and each has the line; the same words sent again over what stayed say nothing twice; and a
/// message with a file in it is held the same way, with the file.
fn the_words_of_the_side_are_held(who: &str, cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = thread_of(who, cx);
    forget_told();
    cx.update_window(handle, |_, window, cx| {
        for name in ["btw", "side"] {
            let text = format!("/{name} what is this");
            write_and_send(&view, &text, window, cx);
            assert!(said_so().is_empty(), "{who}: /{name} does not reach the agent: {:?}", said_so());
            assert_eq!(view.read(cx).draft(cx), text, "{who}: /{name}: the words stay, nothing was done with them");
        }
    })
    .unwrap();
    assert_eq!(notes_of(&terminal, cx), [the_line("btw"), the_line("side")], "{who}: one line for each word");
    // Return again over the words that stayed in the field: the Thread does not fill with the same line.
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| view.send(window, cx));
        view.update(cx, |view, cx| view.send(window, cx));
    })
    .unwrap();
    assert_eq!(notes_of(&terminal, cx), [the_line("btw"), the_line("side")], "{who}: said once for the same words");
    assert!(said_so().is_empty(), "{who}: {:?}", said_so());
    // With a file in the message the words and the file stay (`hold_screen_command`), and still no turn.
    view.update(cx, |view, _| view.files.push(Attached { path: "/w/notes.txt".into(), size: 12, lines: Some(1), pill: None }));
    cx.update_window(handle, |_, window, cx| {
        write_and_send(&view, "/btw what does this say", window, cx);
        assert_eq!(view.read(cx).draft(cx), "/btw what does this say", "{who}: the words stay");
        assert_eq!(view.read(cx).files.len(), 1, "{who}: and so does the file");
    })
    .unwrap();
    assert!(said_so().is_empty(), "{who}: {:?}", said_so());
}

#[gpui_kit::test]
fn a_thread_of_claude_code_holds_btw_and_side_and_says_where_the_door_is(cx: &mut TestAppContext) {
    the_words_of_the_side_are_held("Claude Code", cx);
}

#[gpui_kit::test]
fn a_thread_of_pi_which_has_no_side_gets_the_same_line(cx: &mut TestAppContext) {
    the_words_of_the_side_are_held("pi", cx);
}

#[gpui_kit::test]
fn what_only_looks_like_the_words_of_the_side_is_still_said_to_the_agent(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = thread_of("Claude Code", cx);
    forget_told();
    cx.update_window(handle, |_, window, cx| {
        for text in ["/sidebar what", "/btwo what", "look at /btw please"] {
            forget_told();
            write_and_send(&view, text, window, cx);
            assert!(matches!(said_so().as_slice(), [chat::Input::Say { text: said, .. }] if said == text), "{text:?}: {:?}", said_so());
        }
    })
    .unwrap();
    assert!(notes_of(&terminal, cx).is_empty(), "{:?}", notes_of(&terminal, cx));
}
