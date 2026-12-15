//! A command of the window's own that is typed whole and that the Thread cannot run now is the first row of the `/` menu and the pick, and Return on it says why in the Thread as the same line
//! sent says it, and runs no other row: `/fork` on the page where the first message is written never starts a show of fireworks, and `/ask` in an agent that has no ask mode never takes a command
//! of the agent's that only has the word among its words. A command that goes with what was typed by scattered letters alone is a guess: Return that moved the pick nowhere writes its name in the
//! field, and the Return after it, or a press on its row, runs it. No agent runs: what the window says to its agent is read from `said_so`.

use super::*;

/// What the Thread says for the line `typed`, which it cannot run: the words that sending the same line says (`chat_offer::said`).
fn why(view: &Entity<ChatView>, typed: &str, cx: &mut TestAppContext) -> String {
    let talk = view.read_with(cx, |view, cx| view.talk(cx)).expect("a Thread that is ready");
    match chat_offer::said(&talk, &[], typed) {
        chat_offer::Said::Cannot(why) => why,
        other => panic!("{typed} is not a command that cannot be run here: {other:?}"),
    }
}

/// What the first row of the menu says for the name `typed`, which this Thread cannot run, where sending the line says nothing of it because the word is the agent's (`/ask` where there is no ask
/// mode): the words of the row (`chat_offer::Offer::Cannot`).
fn row_why(view: &Entity<ChatView>, typed: &str, cx: &mut TestAppContext) -> String {
    let talk = view.read_with(cx, |view, cx| view.talk(cx)).expect("a Thread that is ready");
    match chat_offer::offers(&talk, &[], typed.trim_start_matches('/'), 40).into_iter().next() {
        Some(chat_offer::Offer::Cannot(refusal)) => refusal.why,
        other => panic!("{typed} has no row that says why it cannot be run here: {other:?}"),
    }
}

/// A Thread of Claude Code that is up, with what it told of its settings, and `turns` finished turns in it.
fn claude(cx: &mut TestAppContext, turns: usize) -> (WindowGuard, AnyWindowHandle, Entity<Terminal>, Entity<ChatView>) {
    let mut events = vec![Event::Hello { who: "Claude Code".into(), cwd: "/w".into(), ready: true, session: Some("s-1".into()) }, claude_settings("default")];
    if turns > 0 {
        events.extend(one_turn());
    }
    slash_window(cx, events)
}

#[gpui_kit::test]
fn fork_typed_where_no_message_is_written_yet_says_so_when_return_takes_its_row_and_runs_no_other_row(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = claude(cx, 0);
    let (seen, _listening) = watch_events(&view, cx);
    let reason = why(&view, "/fork", cx);
    forget_told();
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.add_text("/fork", window, cx))).unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        let (rows, at) = view.read(cx).offers().expect("what was typed has a row, though it cannot be run");
        assert_eq!((rows.first().map(String::as_str), at), (Some("/fork"), 0), "the command that was typed stands first, and is the pick: {rows:?}");
        // Return, as the key does it: the row that is picked is taken, and it is not the show that has the letters in its name.
        view.update(cx, |view, cx| view.offer_accept(None, window, cx));
        assert_eq!(quiet_notes(&terminal, cx), std::slice::from_ref(&reason), "the Thread says why, once, and no show was started");
        // Mended to the new fact: a command that cannot run did nothing with the words, so they stay in the field (the words of a model that names none stay, and so do those of a side that
        // cannot be asked), where they were taken for a line that was sent and left it.
        assert_eq!(view.read(cx).draft(cx), "/fork", "the words stay in the field: nothing was done with them");
        assert!(view.read(cx).offers().is_none());
        assert!(said_so().is_empty(), "nothing was said to the agent: {:?}", said_so());
        // Mended to the new fact: Return over the words that stayed is the sent line, and a press that does nothing says why each time it is made, so the reason stands in the Thread again.
        view.update(cx, |view, cx| view.send(window, cx));
        assert_eq!(quiet_notes(&terminal, cx), [reason.clone(), reason.clone()], "the same press says the same reason again");
        assert_eq!(view.read(cx).draft(cx), "/fork");
        assert!(said_so().is_empty(), "nothing was said to the agent: {:?}", said_so());
    })
    .unwrap();
    assert!(seen.borrow().is_empty(), "nothing was started, branched or opened: {:?}", seen.borrow());
}

#[gpui_kit::test]
fn a_command_that_cannot_run_typed_with_a_file_in_the_message_says_why_and_is_no_words_for_the_agent(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = claude(cx, 0);
    let reason = why(&view, "/fork", cx);
    forget_told();
    view.update(cx, |view, _| view.files.push(Attached { path: "/w/notes.txt".into(), size: 12, lines: Some(1), pill: None }));
    cx.update_window(handle, |_, window, cx| {
        write_and_send(&view, "/fork", window, cx);
        assert_eq!(quiet_notes(&terminal, cx), std::slice::from_ref(&reason), "the Thread says why");
        assert_eq!(view.read(cx).draft(cx), "/fork", "the words stay");
        assert_eq!(view.read(cx).files.len(), 1, "and so does the file");
        // Return again over the words and the file that stayed is the same press: the Thread says why again.
        view.update(cx, |view, cx| view.send(window, cx));
        assert_eq!(quiet_notes(&terminal, cx), [reason.clone(), reason.clone()], "the same press says the same reason again, with a file as without one");
        assert_eq!(view.read(cx).files.len(), 1, "the file is still there");
    })
    .unwrap();
    assert!(said_so().is_empty(), "the line is no words for the agent: {:?}", said_so());
}

#[gpui_kit::test]
fn return_pressed_again_over_a_command_that_cannot_run_says_why_each_time_and_does_nothing_else(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = claude(cx, 0);
    let (seen, _listening) = watch_events(&view, cx);
    let reason = why(&view, "/fork", cx);
    forget_told();
    cx.update_window(handle, |_, window, cx| {
        write_and_send(&view, "/fork", window, cx);
        assert_eq!(quiet_notes(&terminal, cx), std::slice::from_ref(&reason), "the first Return says why");
        view.update(cx, |view, cx| view.send(window, cx));
        assert_eq!(quiet_notes(&terminal, cx), [reason.clone(), reason.clone()], "the second says it again: a press that does nothing says why each time");
        view.update(cx, |view, cx| view.send(window, cx));
        assert_eq!(quiet_notes(&terminal, cx), [reason.clone(), reason.clone(), reason.clone()], "and the third");
        assert_eq!(view.read(cx).draft(cx), "/fork", "the words stay in the field through all of them");
    })
    .unwrap();
    assert!(said_so().is_empty(), "nothing was said to the agent: {:?}", said_so());
    assert!(seen.borrow().is_empty(), "nothing was started, branched or opened: {:?}", seen.borrow());
}

#[gpui_kit::test]
fn ask_typed_where_the_agent_has_no_ask_mode_says_so_and_takes_no_command_that_has_the_word_in_its_words(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = claude(cx, 1);
    let (seen, _listening) = watch_events(&view, cx);
    // Mended to the new fact (`/ask` is the window's own only for an agent whose mode is named Ask): sending the line leaves the word to the agent, and the row that stands for it says why it is no
    // switch here, in the words of the Thread's own.
    let talk = view.read_with(cx, |view, cx| view.talk(cx)).expect("a Thread that is ready");
    assert!(matches!(chat_offer::said(&talk, &[], "/ask"), chat_offer::Said::Agent), "{:?}", chat_offer::said(&talk, &[], "/ask"));
    let reason = row_why(&view, "/ask", cx);
    forget_told();
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.add_text("/ask", window, cx))).unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        let (rows, at) = view.read(cx).offers().expect("what was typed has a row, though it cannot be run");
        assert_eq!((rows.first().map(String::as_str), at), (Some("/ask"), 0), "{rows:?}");
        view.update(cx, |view, cx| view.offer_accept(None, window, cx));
        assert_eq!(quiet_notes(&terminal, cx), std::slice::from_ref(&reason));
        // Mended to the new fact (see the test of `/fork`): the words stay in the field.
        assert_eq!(view.read(cx).draft(cx), "/ask");
        assert!(said_so().is_empty(), "{:?}", said_so());
    })
    .unwrap();
    assert!(seen.borrow().is_empty(), "{:?}", seen.borrow());
}

#[gpui_kit::test]
fn a_command_that_goes_with_the_letters_apart_is_written_by_return_and_run_by_the_next_one(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = claude(cx, 1);
    let (seen, _listening) = watch_events(&view, cx);
    forget_told();
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.add_text("/frk", window, cx))).unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        let (rows, at) = view.read(cx).offers().expect("the letters of `frk` stand in `fork` and `fireworks`");
        assert_eq!((rows.first().map(String::as_str), at), (Some("/fork"), 0), "{rows:?}");
        // Return, with the pick where it began: the name is written, to be seen, and nothing is run.
        view.update(cx, |view, cx| view.offer_accept(None, window, cx));
        assert_eq!(view.read(cx).draft(cx), "/fork ");
    })
    .unwrap();
    assert!(seen.borrow().is_empty(), "a guess is not run: {:?}", seen.borrow());
    // The Return after it sends the word that is written, which is the command.
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.send(window, cx))).unwrap();
    assert_eq!(seen.borrow().len(), 1, "{:?}", seen.borrow());
    assert!(seen.borrow()[0].starts_with("fork"), "{:?}", seen.borrow());
}

#[gpui_kit::test]
fn a_press_on_a_row_of_letters_apart_runs_it_as_a_pick_that_moved_onto_it_does(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = claude(cx, 1);
    let (seen, _listening) = watch_events(&view, cx);
    forget_told();
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.add_text("/frk", window, cx))).unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| view.offer_accept(Some(0), window, cx));
        assert_eq!(view.read(cx).draft(cx), "", "the command was run, and left the field as a command that was run does");
    })
    .unwrap();
    assert_eq!(seen.borrow().len(), 1, "{:?}", seen.borrow());
    assert!(seen.borrow()[0].starts_with("fork"), "{:?}", seen.borrow());
}
