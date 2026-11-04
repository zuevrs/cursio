//! The refusal that still comes (`fix198` t2): a session that omp cannot open in this Thread and that the window asked it for all the same (a session of a folder
//! that the Thread's words did not show to be another, or one that is known by its id only) is opened in a new tab BY THE WINDOW, once for each ask, and the red note is
//! replaced by one quiet line. Where the window cannot open the tab (the folder is gone, the Thread is on another computer), where the refusal is not for the last ask
//! (the person said something else after it, or it is the second for the same ask) and where the window asked nothing, the note stays red with its `New tab` button, as
//! `refused_open_note.rs` has it. No agent runs.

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
        assert_eq!(
            quiet_notes(&terminal, cx),
            ["Opening the session\u{2026}", "Opened in a new tab: Work on another project (other)"],
            "one quiet line says where it went: the title and the last name of the folder"
        );
    });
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
