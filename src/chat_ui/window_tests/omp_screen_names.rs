//! The commands that only omp's own screen has, typed and sent in a Thread of omp (the names on omp's card, `VendorSpec::screen_only`; the study
//! `research18_tern_omp_surfaces`, backlog b288): 28 names that omp's RPC mode does not answer and that were said to the model as words.
//! Now none is: the Thread says where the command is, in one quiet line, and the words stay in the field, since nothing was done with
//! them. No agent runs: what the window says to its agent is read from `said_so`.

use super::*;

/// The Thread of omp, as the program of the pane tells it, and one turn in it.
fn omp_thread(cx: &mut TestAppContext) -> (WindowGuard, AnyWindowHandle, Entity<Terminal>, Entity<ChatView>) {
    let mut events = vec![Event::Hello { who: "omp".into(), cwd: "/w".into(), ready: true, session: Some("s-omp".into()) }];
    events.extend(one_turn());
    slash_window(cx, events)
}

/// The words that say where a command of omp's screen is (`chat_offer::away_words_by`): what to type, the row to pick (omp's is called for the
/// Terminal that it opens, b298) and the way to the screen (b2393).
fn where_it_is(name: &str) -> String {
    format!("/{name} is a screen of omp's terminal: type /{name} and pick Open omp's Terminal, or use Show Terminal.")
}

/// What a typed `/btw` is told in a Thread of every agent since b2425: where the door of the side is, and not where omp's screen is. Mended to the new fact in the three
/// tests below that were read from `/btw`; the words are read from the table's own key, as the line reads it (`window_tests/side_words.rs` has the line for other agents).
fn where_btw_is() -> String {
    format!("/btw is for Ask on the side. Press {} or choose it in the palette.", crate::keymap::live::shown("ask-on-the-side"))
}

#[gpui_kit::test]
fn a_typed_command_of_omps_screen_is_never_said_to_the_model_and_the_words_stay_in_the_field(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = omp_thread(cx);
    let (seen, _listening) = watch_events(&view, cx);
    forget_told();
    cx.update_window(handle, |_, window, cx| {
        for name in ["btw", "queue", "copy", "plan-review", "collab", "exit"] {
            let text = format!("/{name} what is this");
            write_and_send(&view, &text, window, cx);
            assert!(said_so().is_empty(), "/{name} does not reach the model: {:?}", said_so());
            assert_eq!(view.read(cx).draft(cx), text, "/{name}: the words stay, nothing was done with them");
            let told = if name == "btw" { where_btw_is() } else { where_it_is(name) };
            assert_eq!(quiet_notes(&terminal, cx).last().map(String::as_str), Some(told.as_str()), "/{name}");
        }
    })
    .unwrap();
    assert_eq!(quiet_notes_of(&terminal, cx).len(), 6, "one line for each");
    assert!(seen.borrow().is_empty(), "a typed command is not a choice in the list: the terminal is not opened behind the person's back");
}

/// What was said as a quiet note, all of it.
fn quiet_notes_of(terminal: &Entity<Terminal>, cx: &mut TestAppContext) -> Vec<String> {
    cx.update(|cx| quiet_notes(terminal, cx))
}

#[gpui_kit::test]
fn the_same_command_sent_again_over_the_words_that_stayed_is_said_once(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = omp_thread(cx);
    forget_told();
    cx.update_window(handle, |_, window, cx| {
        write_and_send(&view, "/btw one more thing", window, cx);
        view.update(cx, |view, cx| view.send(window, cx));
        view.update(cx, |view, cx| view.send(window, cx));
    })
    .unwrap();
    assert_eq!(quiet_notes_of(&terminal, cx), [where_btw_is()], "Return over the same words does not fill the Thread");
    // Another command is another line.
    cx.update_window(handle, |_, window, cx| write_and_send(&view, "/loop 5m check the build", window, cx)).unwrap();
    assert_eq!(quiet_notes_of(&terminal, cx), [where_btw_is(), where_it_is("loop")]);
    assert!(said_so().is_empty(), "{:?}", said_so());
}

#[gpui_kit::test]
fn a_command_of_omps_screen_with_a_file_in_the_message_is_no_more_said_to_the_model(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = omp_thread(cx);
    forget_told();
    view.update(cx, |view, _| view.files.push(Attached { path: "/w/notes.txt".into(), size: 12, lines: Some(1), pill: None }));
    cx.update_window(handle, |_, window, cx| {
        write_and_send(&view, "/btw what does this say", window, cx);
        assert_eq!(view.read(cx).draft(cx), "/btw what does this say", "the words stay");
        assert_eq!(view.read(cx).files.len(), 1, "and so does the file");
    })
    .unwrap();
    assert!(said_so().is_empty(), "{:?}", said_so());
    assert_eq!(quiet_notes_of(&terminal, cx), [where_btw_is()]);
}

#[gpui_kit::test]
fn what_is_not_a_command_of_omps_screen_is_said_to_the_agent_as_it_was_typed(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = omp_thread(cx);
    forget_told();
    cx.update_window(handle, |_, window, cx| {
        // A word that begins like one of them but is another, a path, and the same name in the middle of words are for the agent.
        for text in ["/btwo what", "/usr/bin/env x", "look at /btw please"] {
            forget_told();
            write_and_send(&view, text, window, cx);
            assert!(matches!(said_so().as_slice(), [chat::Input::Say { text: said, .. }] if said == text), "{text:?}: {:?}", said_so());
        }
    })
    .unwrap();
    assert!(quiet_notes_of(&terminal, cx).is_empty(), "{:?}", quiet_notes_of(&terminal, cx));
}

#[gpui_kit::test]
fn a_thread_of_another_agent_keeps_saying_these_names_to_its_agent(cx: &mut TestAppContext) {
    // `/copy` and `/open` are the words of Claude Code's own commands, and its card lists `/copy` (`chat_offer::screen_lists_tests`): its window says where that is. What only
    // omp's screen has, `/queue` for one, is no command of Claude Code's, and is for the agent.
    let (_guard, handle, terminal, view) = slash_window(cx, one_turn());
    forget_told();
    cx.update_window(handle, |_, window, cx| write_and_send(&view, "/queue three", window, cx)).unwrap();
    assert!(matches!(said_so().as_slice(), [chat::Input::Say { text, .. }] if text == "/queue three"), "{:?}", said_so());
    assert!(quiet_notes_of(&terminal, cx).is_empty());
}
