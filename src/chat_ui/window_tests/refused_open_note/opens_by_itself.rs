//! The refusal that still comes (`fix198` t2): a session that omp cannot open in this Thread and that the window asked it for all the same (a session of a folder
//! that the Thread's words did not show to be another, or one that is known by its id only) is opened in a new tab BY THE WINDOW, once for each ask, and the red note is
//! replaced by one quiet line. Where the window cannot open the tab (the folder is gone, the Thread is on another computer), where the refusal is not for the last ask
//! (the person said something else after it, or it is the second for the same ask) and where the window asked nothing, the note stays red with its `New tab` button, as
//! `refused_open_note.rs` has it. No agent runs.
//!
//! Since `fix200` (t2, his b836) the act is ONE line: the line that said the session was on its way and the refusal are taken back together, and where a session could not be
//! opened at all the line that said it was on its way goes and the red failure stays with its own words.

use super::*;

/// The session of another folder, whose folder IS there (a folder of this run's): the window can open it.
fn past_in(folder: &Path) -> Past {
    Past { cwd: folder.to_path_buf(), ..past() }
}

/// A real folder named `other`.
fn other_folder(name: &str) -> PathBuf {
    let folder = crate::testkit::scratch::fresh(name).join("other");
    std::fs::create_dir_all(&folder).unwrap();
    folder
}

/// A Thread that had one turn, in which the window asked for `past` (what `resume_here` does: it remembers the ask and says that it is on its way).
fn asked(cx: &mut TestAppContext, past: &Past) -> (WindowGuard, AnyWindowHandle, Entity<Terminal>, Entity<ChatView>) {
    let (guard, handle, terminal, view) = chat_window(cx, true, one_turn());
    cx.update(|cx| view.update(cx, |view, cx| view.remember_refusal(past, cx)));
    let on_its_way = vec![Event::Note { text: "Opening the session\u{2026}".into(), bad: false }];
    super::super::message_time::tell(cx, handle, &terminal, &view, on_its_way);
    (guard, handle, terminal, view)
}

/// Every note of the Thread, in its order, with its words and whether it is red: what a person counts as the lines that are about the act.
fn notes_of(terminal: &Entity<Terminal>, cx: &mut TestAppContext) -> Vec<(String, bool)> {
    cx.update(|cx| {
        let items = &terminal.read(cx).chat().expect("a conversation").items;
        items.iter().filter_map(|item| if let Item::Note { text, bad } = item { Some((text.clone(), *bad)) } else { None }).collect()
    })
}

fn red_notes(terminal: &Entity<Terminal>, cx: &mut TestAppContext) -> usize {
    cx.update(|cx| terminal.read(cx).chat().expect("a conversation").items.iter().filter(|item| matches!(item, Item::Note { bad: true, .. })).count())
}

#[gpui_kit::test]
fn a_refusal_for_the_last_ask_opens_that_session_in_a_new_tab_by_itself_and_leaves_one_quiet_line(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let past = past_in(&other_folder("opens-itself"));
    let (_guard, handle, terminal, view) = asked(cx, &past);
    let (seen, _listening) = watch_new_tabs(&view, cx);
    super::super::message_time::tell(cx, handle, &terminal, &view, refusal(OTHER_FOLDER));
    assert_eq!(*seen.borrow(), ["tab dddd4444"], "that very session is opened in a new tab, once, without a press");
    assert_eq!(red_notes(&terminal, cx), 0, "the red note is gone");
    cx.update(|cx| {
        // Mended to the new fact (fix200 t2, his b836): the line that said the session was on its way is taken back with the refusal, so ONE quiet line stands.
        assert_eq!(
            quiet_notes(&terminal, cx),
            ["Opened in a new tab: Work on another project (other)"],
            "one quiet line says where it went: the title and the last name of the folder"
        );
    });
    assert_eq!(
        notes_of(&terminal, cx),
        [("Opened in a new tab: Work on another project (other)".to_string(), false)],
        "and no other note of any colour is about the act: one row for one act"
    );
    let boxes = drawn(cx, handle, &view, 860.0, 700.0);
    assert!(!boxes.contains_key("chat-note-refused-tab") && !boxes.contains_key("chat-note-refused"), "no button: {:?}", notes_named(&boxes));
}

#[gpui_kit::test]
fn the_same_refusal_arriving_twice_opens_one_tab_and_the_second_stays_a_note_with_its_button(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let past = past_in(&other_folder("twice"));
    let (_guard, handle, terminal, view) = asked(cx, &past);
    let (seen, _listening) = watch_new_tabs(&view, cx);
    super::super::message_time::tell(cx, handle, &terminal, &view, refusal(OTHER_FOLDER));
    super::super::message_time::tell(cx, handle, &terminal, &view, refusal(OTHER_FOLDER));
    assert_eq!(*seen.borrow(), ["tab dddd4444"], "ONE tab for the ask: the second refusal does not open another");
    assert_eq!(red_notes(&terminal, cx), 1, "the second one is a red note");
    assert_eq!(
        notes_of(&terminal, cx),
        [("Opened in a new tab: Work on another project (other)".to_string(), false), (OTHER_FOLDER.to_string(), true)],
        "the one line of the act stands, and the second refusal is a red note after it: the line that said it was on its way does not come back"
    );
    let boxes = drawn(cx, handle, &view, 860.0, 700.0);
    assert!(boxes.contains_key("chat-note-refused-tab"), "with its button, as before: {:?}", notes_named(&boxes));
}

#[gpui_kit::test]
fn a_new_ask_is_a_new_chance_for_one_tab(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let past = past_in(&other_folder("again"));
    let (_guard, handle, terminal, view) = asked(cx, &past);
    let (seen, _listening) = watch_new_tabs(&view, cx);
    super::super::message_time::tell(cx, handle, &terminal, &view, refusal(OTHER_FOLDER));
    cx.update(|cx| view.update(cx, |view, cx| view.remember_refusal(&past, cx)));
    super::super::message_time::tell(cx, handle, &terminal, &view, refusal(OTHER_FOLDER));
    assert_eq!(*seen.borrow(), ["tab dddd4444", "tab dddd4444"], "the person asked again: the window opens it again, once more");
    assert_eq!(red_notes(&terminal, cx), 0);
}

#[gpui_kit::test]
fn a_refusal_after_the_person_said_something_else_opens_no_tab_and_keeps_its_button(cx: &mut TestAppContext) {
    // The refusal is for an ask that is not the last thing the person did: a turn was spoken after it. The note is as it was before `fix198`.
    let _clock = crate::widgets::step_clock_in_test();
    let past = past_in(&other_folder("said-else"));
    let (_guard, handle, terminal, view) = asked(cx, &past);
    let (seen, _listening) = watch_new_tabs(&view, cx);
    let something_else = vec![
        Event::User { text: "and what about the tests?".into(), queued: false, files: Vec::new() },
        Event::Said { text: "They pass.".into(), fresh: true },
        Event::Done { how: crate::chat::How::Fine, words: "done".into(), secs: 1 },
    ];
    super::super::message_time::tell(cx, handle, &terminal, &view, something_else);
    super::super::message_time::tell(cx, handle, &terminal, &view, refusal(OTHER_FOLDER));
    assert!(seen.borrow().is_empty(), "no tab: {:?}", seen.borrow());
    assert_eq!(red_notes(&terminal, cx), 1);
    let boxes = drawn(cx, handle, &view, 860.0, 700.0);
    assert!(boxes.contains_key("chat-note-refused-tab"), "the button is there: {:?}", notes_named(&boxes));
}

#[gpui_kit::test]
fn a_folder_that_is_not_there_keeps_the_red_note_and_its_button_because_no_tab_can_open(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let past = past_in(Path::new("/fix198/a/folder/that/is/gone"));
    let (_guard, handle, terminal, view) = asked(cx, &past);
    let (seen, _listening) = watch_new_tabs(&view, cx);
    super::super::message_time::tell(cx, handle, &terminal, &view, refusal(OTHER_FOLDER));
    assert!(seen.borrow().is_empty(), "no tab: {:?}", seen.borrow());
    assert_eq!(red_notes(&terminal, cx), 1);
    let boxes = drawn(cx, handle, &view, 860.0, 700.0);
    assert!(boxes.contains_key("chat-note-refused-tab"), "the person can still press it: {:?}", notes_named(&boxes));
}

#[gpui_kit::test]
fn a_thread_on_another_computer_keeps_the_red_note_and_its_button(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let past = past_in(&other_folder("far"));
    let (_guard, handle, terminal, view) = asked(cx, &past);
    view.update(cx, |view, _| view.local = false);
    let (seen, _listening) = watch_new_tabs(&view, cx);
    super::super::message_time::tell(cx, handle, &terminal, &view, refusal(OTHER_FOLDER));
    assert!(seen.borrow().is_empty(), "the window opens no tab for a computer that it cannot look at: {:?}", seen.borrow());
    assert_eq!(red_notes(&terminal, cx), 1);
    let boxes = drawn(cx, handle, &view, 860.0, 700.0);
    assert!(boxes.contains_key("chat-note-refused-tab"), "{:?}", notes_named(&boxes));
}

#[gpui_kit::test]
fn a_refusal_that_the_window_did_not_ask_for_and_one_that_names_no_new_tab_open_no_tab(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    // No ask was made: an ordinary red note, with no button and no tab.
    let (_guard, handle, terminal, view) = chat_window(cx, true, one_turn());
    let (seen, _listening) = watch_new_tabs(&view, cx);
    super::super::message_time::tell(cx, handle, &terminal, &view, refusal(OTHER_FOLDER));
    assert!(seen.borrow().is_empty(), "{:?}", seen.borrow());
    assert_eq!(red_notes(&terminal, cx), 1);
    // An ask was made, and what came is a failure that does not say that a new tab opens it: nothing is guessed.
    cx.update(|cx| view.update(cx, |view, cx| view.remember_refusal(&past_in(&other_folder("no-new-tab")), cx)));
    super::super::message_time::tell(cx, handle, &terminal, &view, refusal(CANCELLED));
    assert!(seen.borrow().is_empty(), "{:?}", seen.borrow());
    assert_eq!(red_notes(&terminal, cx), 2);
}

#[gpui_kit::test]
fn a_failed_open_that_no_tab_can_mend_leaves_no_line_that_it_was_on_its_way_and_the_red_failure_keeps_its_words_and_button(cx: &mut TestAppContext) {
    // fix200 t2: the folder is gone, so no tab can open. `Opening the session` was a line for the wait; the wait is over, and what stands is the failure alone.
    let _clock = crate::widgets::step_clock_in_test();
    let past = past_in(Path::new("/fix200/a/folder/that/is/gone"));
    let (_guard, handle, terminal, view) = asked(cx, &past);
    assert_eq!(notes_of(&terminal, cx), [("Opening the session\u{2026}".to_string(), false)], "the line for the wait is there until the answer comes");
    let (seen, _listening) = watch_new_tabs(&view, cx);
    super::super::message_time::tell(cx, handle, &terminal, &view, refusal(OTHER_FOLDER));
    assert!(seen.borrow().is_empty(), "no tab: {:?}", seen.borrow());
    assert_eq!(notes_of(&terminal, cx), [(OTHER_FOLDER.to_string(), true)], "neither `Opening the session` nor `Opened in a new tab` stands: the failure, with its own words");
    let boxes = drawn(cx, handle, &view, 860.0, 700.0);
    assert!(boxes.contains_key("chat-note-refused-tab"), "the person can still press it, and the button is still at the right row: {:?}", notes_named(&boxes));
}

#[gpui_kit::test]
fn a_failed_open_in_a_thread_on_another_computer_leaves_only_the_red_failure(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let past = past_in(&other_folder("far-one-line"));
    let (_guard, handle, terminal, view) = asked(cx, &past);
    view.update(cx, |view, _| view.local = false);
    let (seen, _listening) = watch_new_tabs(&view, cx);
    super::super::message_time::tell(cx, handle, &terminal, &view, refusal(OTHER_FOLDER));
    assert!(seen.borrow().is_empty(), "{:?}", seen.borrow());
    assert_eq!(notes_of(&terminal, cx), [(OTHER_FOLDER.to_string(), true)], "{:?}", notes_of(&terminal, cx));
}

#[gpui_kit::test]
fn a_failure_that_names_no_new_tab_takes_the_line_that_said_it_was_on_its_way_with_it_and_has_no_button(cx: &mut TestAppContext) {
    // omp cancelled the switch: nothing is opened in any tab (the window guesses nothing), and the failure's words are what they were.
    let _clock = crate::widgets::step_clock_in_test();
    let past = past_in(&other_folder("cancelled-one-line"));
    let (_guard, handle, terminal, view) = asked(cx, &past);
    let (seen, _listening) = watch_new_tabs(&view, cx);
    super::super::message_time::tell(cx, handle, &terminal, &view, refusal(CANCELLED));
    assert!(seen.borrow().is_empty(), "{:?}", seen.borrow());
    assert_eq!(notes_of(&terminal, cx), [(CANCELLED.to_string(), true)], "the failure alone, with the words it came with");
    let boxes = drawn(cx, handle, &view, 860.0, 700.0);
    assert!(!boxes.contains_key("chat-note-refused-tab"), "{:?}", notes_named(&boxes));
}

#[gpui_kit::test]
fn the_failure_is_not_said_twice_when_the_window_looks_again(cx: &mut TestAppContext) {
    // The window looks at the Thread after each frame: what it took back once is not taken back again, and the red note is not said again.
    let _clock = crate::widgets::step_clock_in_test();
    let past = past_in(Path::new("/fix200/a/folder/that/is/gone"));
    let (_guard, handle, terminal, view) = asked(cx, &past);
    super::super::message_time::tell(cx, handle, &terminal, &view, refusal(OTHER_FOLDER));
    for _ in 0..3 {
        drawn(cx, handle, &view, 860.0, 700.0);
    }
    assert_eq!(notes_of(&terminal, cx), [(OTHER_FOLDER.to_string(), true)]);
}

#[gpui_kit::test]
fn a_refusal_after_the_person_said_something_else_takes_back_nothing_of_what_was_said_after_the_ask(cx: &mut TestAppContext) {
    // The ask is not the last thing that was done: what came after it is someone else's act, and no row of it is taken back to make one line of the two.
    let _clock = crate::widgets::step_clock_in_test();
    let past = past_in(&other_folder("said-else-rows"));
    let (_guard, handle, terminal, view) = asked(cx, &past);
    let something_else = vec![
        Event::User { text: "and what about the tests?".into(), queued: false, files: Vec::new() },
        Event::Said { text: "They pass.".into(), fresh: true },
        Event::Done { how: crate::chat::How::Fine, words: "done".into(), secs: 1 },
    ];
    super::super::message_time::tell(cx, handle, &terminal, &view, something_else);
    super::super::message_time::tell(cx, handle, &terminal, &view, refusal(OTHER_FOLDER));
    drawn(cx, handle, &view, 860.0, 700.0);
    let said = cx.update(|cx| {
        let items = &terminal.read(cx).chat().expect("a conversation").items;
        items.iter().any(|item| matches!(item, Item::User { text, .. } if text == "and what about the tests?"))
            && items.iter().any(|item| matches!(item, Item::Said(text) if text == "They pass."))
    });
    assert!(said, "what the person said and what the agent answered are still there");
    assert!(notes_of(&terminal, cx).contains(&(OTHER_FOLDER.to_string(), true)), "{:?}", notes_of(&terminal, cx));
}
