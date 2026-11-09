//! Where a session opens when it is picked in omp's window of sessions with the main button (`fix198` t1, his question of 2026-11-04 about `/resume`): a session of
//! THIS folder stays in this Thread, as it always did; a session of another folder opens in a new tab where it was made (omp cannot open it in a Thread that is
//! up), and the Thread that was asked is not touched. A Thread that has said no folder is asked as before. The foot says it before the press: on such a row the main
//! button reads `New tab` and the other one is not drawn. No agent runs, and no folder of the person's own is read.
//!
//! Since `fix200` (t2, his b836) the Thread has ONE line for one act: the tests at the end of the file walk the two ways in (the main button on a row that the window
//! cannot tell to be another folder's, and a row that it can, with the key for the other button) and say how many notes the Thread has after each.

use super::*;

/// The Thread of omp that says it works in `said` (the words of its hello), whose pane is in `folder`, with one turn in it.
fn omp_thread_at(cx: &mut TestAppContext, said: &str, folder: &Path, more: Vec<Event>) -> (WindowGuard, AnyWindowHandle, Entity<Terminal>, Entity<ChatView>) {
    let mut events = vec![Event::Hello { who: "omp".into(), cwd: said.into(), ready: true, session: Some("live-0001".into()) }];
    events.extend(one_turn());
    events.extend(more);
    let (guard, handle, terminal, view) = slash_window(cx, events);
    cx.update(|cx| terminal.update(cx, |terminal, _| terminal.cwd = Some(folder.to_path_buf())));
    cx.update(crate::app::bind_keys);
    (guard, handle, terminal, view)
}

/// An omp home with ONE session of `cwd`, filed where omp files it (a folder named for the one it is of).
fn home_with_a_session_of(name: &str, cwd: &Path) -> PathBuf {
    let home = crate::testkit::scratch::fresh(&format!("omp-resume-{name}"));
    let dir = home.join("sessions").join(crate::vendors::omp::project_folder(cwd));
    std::fs::create_dir_all(&dir).unwrap();
    let lines = [
        r#"{"type":"title","title":"Mend the link"}"#.to_string(),
        // The folder goes into the text of a JSON line through the library, where the `\` of a Windows path would start an escape.
        format!(r#"{{"type":"session","id":"eeee5555","cwd":{}}}"#, serde_json::to_string(&cwd.display().to_string()).unwrap()),
        r#"{"type":"message","message":{"role":"user","content":"Mend the link, please"}}"#.to_string(),
        r#"{"type":"message","message":{"role":"assistant","content":[{"type":"text","text":"Done."}]}}"#.to_string(),
    ];
    std::fs::write(dir.join("2026-10-27T10-00-00-000Z_eeee5555.jsonl"), lines.join("\n") + "\n").unwrap();
    home
}

/// How many notes of the Thread are red.
fn red_notes(terminal: &Entity<Terminal>, cx: &mut TestAppContext) -> usize {
    cx.update(|cx| terminal.read(cx).chat().expect("a conversation").items.iter().filter(|item| matches!(item, Item::Note { bad: true, .. })).count())
}

/// Opens `/resume`, goes to the row `down` presses below the first one (in the view of all projects when `all`), and presses Return.
fn pick(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, home: &Path, all: bool, down: usize) -> String {
    typed(cx, handle, view, home, "/resume");
    report(cx, handle, view);
    if all {
        press(cx, handle, "tab");
    }
    for _ in 0..down {
        press(cx, handle, "down");
    }
    let lit = report(cx, handle, view);
    forget_told();
    press(cx, handle, "enter");
    cx.run_until_parked();
    lit
}

#[gpui_kit::test]
fn a_session_of_this_folder_picked_with_return_stays_in_this_thread_and_opens_no_tab(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = omp_thread(cx);
    let (resumed, _listening) = watch_resumes(&view, cx);
    let lit = pick(cx, handle, &view, &omp_home("same-folder"), false, 1);
    assert!(lit.contains("lit Add a retry flag"), "{lit}");
    assert_eq!(asked_to_open(), [file_of("bbbb2222")], "the program is asked for it, by its file, as before");
    assert!(resumed.borrow().is_empty(), "no tab: {:?}", resumed.borrow());
}

#[gpui_kit::test]
fn a_folder_that_differs_from_the_threads_by_a_trailing_slash_only_is_this_folder(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = omp_thread_at(cx, "/w/", Path::new("/w"), Vec::new());
    let (resumed, _listening) = watch_resumes(&view, cx);
    pick(cx, handle, &view, &omp_home("trailing"), false, 1);
    assert_eq!(asked_to_open(), [file_of("bbbb2222")], "`/w/` and `/w` are one folder: the Thread is asked, as before");
    assert!(resumed.borrow().is_empty(), "no tab: {:?}", resumed.borrow());
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_session_of_a_folder_that_the_thread_reaches_by_a_link_is_opened_in_this_thread(cx: &mut TestAppContext) {
    // The Thread works in `link`, which is a link to `real`, where the session was made: omp names a folder of sessions by the real path (`way_not_to_open`), so it is
    // the folder of this Thread, and the window must not send the person to a tab for it.
    let dir = crate::testkit::scratch::fresh("omp-resume-link");
    let real = dir.join("real");
    std::fs::create_dir_all(&real).unwrap();
    let real = crate::os_fs::canonical(&real).unwrap();
    let link = crate::os_fs::canonical(&dir).unwrap().join("link");
    std::os::unix::fs::symlink(&real, &link).unwrap();
    let home = home_with_a_session_of("link", &real);
    let (_guard, handle, _terminal, view) = omp_thread_at(cx, &link.display().to_string(), &link, Vec::new());
    let (resumed, _listening) = watch_resumes(&view, cx);
    let lit = pick(cx, handle, &view, &home, false, 0);
    assert!(lit.contains("lit Mend the link"), "the session is listed for the folder that is reached by the link: {lit}");
    assert_eq!(asked_to_open(), ["2026-10-27T10-00-00-000Z_eeee5555.jsonl"], "the Thread is asked: {:?}", said_so());
    assert!(resumed.borrow().is_empty(), "no tab: {:?}", resumed.borrow());
}

#[gpui_kit::test]
fn a_thread_that_has_said_no_folder_asks_the_program_for_any_session_as_before(cx: &mut TestAppContext) {
    // Its hello named no folder, so nobody can say that a session is of another one: the program is asked, and a refusal, if it comes, has its note (`refused_open_note.rs`).
    let (_guard, handle, _terminal, view) = omp_thread_at(cx, "", Path::new("/w"), Vec::new());
    let (resumed, _listening) = watch_resumes(&view, cx);
    let lit = pick(cx, handle, &view, &omp_home("no-folder"), true, 1);
    assert!(lit.contains("lit Work on another project"), "{lit}");
    assert_eq!(asked_to_open(), ["2026-10-27T08-00-00-000Z_dddd4444.jsonl"], "the program is asked for it, as before");
    assert!(resumed.borrow().is_empty(), "no tab: {:?}", resumed.borrow());
}

#[gpui_kit::test]
fn a_thread_at_work_still_opens_a_session_of_another_folder_in_a_new_tab_because_it_is_not_touched(cx: &mut TestAppContext) {
    // Opening in this Thread needs it to be at rest (`Stop what the agent is doing, or answer it`); a new tab leaves it as it is, so it is not asked to rest.
    let (_guard, handle, terminal, view) = omp_thread_at(cx, "/w", Path::new("/w"), vec![Event::Working { doing: None, secs: 3 }]);
    let (resumed, _listening) = watch_resumes(&view, cx);
    pick(cx, handle, &view, &omp_home("busy-other"), true, 1);
    assert_eq!(*resumed.borrow(), ["dddd4444"], "the session of another folder opens in a new tab");
    assert!(said_so().is_empty(), "the Thread that works is told nothing: {:?}", said_so());
    assert_eq!(red_notes(&terminal, cx), 0);
    cx.update(|cx| {
        assert!(
            quiet_notes(&terminal, cx).iter().all(|note| !note.contains("Stop what the agent is doing")),
            "it is not asked to stop for a tab: {:?}",
            quiet_notes(&terminal, cx)
        );
    });
}

#[gpui_kit::test]
fn the_foot_names_the_main_button_new_tab_on_a_row_of_another_folder_and_keeps_both_on_a_row_of_this_one(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = omp_thread(cx);
    typed(cx, handle, &view, &omp_home("foot"), "/resume");
    report(cx, handle, &view);
    press(cx, handle, "tab");
    let first = report(cx, handle, &view);
    assert!(first.contains("lit Fix the flaky build") && first.contains("buttons [Scope, Close, New tab, Resume]"), "a session of this folder: Resume and New tab, as before: {first}");
    press(cx, handle, "down");
    let other = report(cx, handle, &view);
    assert!(other.contains("lit Work on another project"), "{other}");
    assert!(other.contains("buttons [Scope, Close, New tab]"), "a session of another folder: the main button is New tab, and there is no second one: {other}");
    assert!(!other.contains("Resume]"), "{other}");
    press(cx, handle, "up");
    let back = report(cx, handle, &view);
    assert!(back.contains("buttons [Scope, Close, New tab, Resume]"), "the foot follows the lit row back: {back}");
}

/// Every note of the Thread, in its order, with its words and whether it is red.
fn notes_of(terminal: &Entity<Terminal>, cx: &mut TestAppContext) -> Vec<(String, bool)> {
    cx.update(|cx| {
        let items = &terminal.read(cx).chat().expect("a conversation").items;
        items.iter().filter_map(|item| if let Item::Note { text, bad } = item { Some((text.clone(), *bad)) } else { None }).collect()
    })
}

/// What omp says when it cannot open a session of another folder in a Thread that is up (`omp_rpc::SESSION_OF_ANOTHER_FOLDER`), as the Thread is told it.
const REFUSAL: &str = "Could not open that session: omp cannot open a session of another folder in this Thread; New tab opens it where it was made";

/// A real folder named `there` of this run, and an omp home with ONE session of it.
fn a_session_of_a_folder_that_is_there(name: &str) -> (PathBuf, PathBuf) {
    let folder = crate::testkit::scratch::fresh(&format!("fix200-{name}")).join("there");
    std::fs::create_dir_all(&folder).unwrap();
    let home = home_with_a_session_of(name, &folder);
    (folder, home)
}

#[gpui_kit::test]
fn a_thread_that_cannot_tell_the_folder_opens_the_tab_by_itself_when_omp_refuses_and_says_it_in_one_line(cx: &mut TestAppContext) {
    // The main button, on a row whose folder the Thread's words do not show to be another: the program is asked (`Opening the session` stands while it answers), omp
    // refuses, the window opens the tab, and the two lines become the one that says where the session went.
    let _clock = crate::widgets::step_clock_in_test();
    let (_folder, home) = a_session_of_a_folder_that_is_there("one-line");
    let (_guard, handle, terminal, view) = omp_thread_at(cx, "", Path::new("/w"), Vec::new());
    let (resumed, _listening) = watch_resumes(&view, cx);
    let lit = pick(cx, handle, &view, &home, true, 0);
    assert!(lit.contains("lit Mend the link"), "{lit}");
    assert_eq!(asked_to_open(), ["2026-10-27T10-00-00-000Z_eeee5555.jsonl"], "the program is asked for it: {:?}", said_so());
    assert_eq!(notes_of(&terminal, cx), [("Opening the session\u{2026}".to_string(), false)], "while it answers, one line says that it is on its way");
    assert!(resumed.borrow().is_empty(), "no tab yet: {:?}", resumed.borrow());
    super::super::message_time::tell(cx, handle, &terminal, &view, vec![Event::Note { text: REFUSAL.into(), bad: true }]);
    assert_eq!(*resumed.borrow(), ["eeee5555"], "the window opens that session in a new tab, once");
    assert_eq!(
        notes_of(&terminal, cx),
        [("Opened in a new tab: Mend the link (there)".to_string(), false)],
        "ONE line stands for the act, the one that says where the session went"
    );
}

#[gpui_kit::test]
fn a_session_that_cannot_open_anywhere_leaves_the_red_failure_alone_after_a_press_of_the_main_button(cx: &mut TestAppContext) {
    // The same press, with the folder gone: the program is asked, omp refuses, and no tab can open. `Opening the session` does not stay beside the failure.
    let _clock = crate::widgets::step_clock_in_test();
    let home = home_with_a_session_of("gone-one-line", Path::new("/fix200/a/folder/that/is/gone"));
    let (_guard, handle, terminal, view) = omp_thread_at(cx, "", Path::new("/w"), Vec::new());
    let (resumed, _listening) = watch_resumes(&view, cx);
    let lit = pick(cx, handle, &view, &home, true, 0);
    assert!(lit.contains("lit Mend the link"), "{lit}");
    assert_eq!(notes_of(&terminal, cx), [("Opening the session\u{2026}".to_string(), false)]);
    super::super::message_time::tell(cx, handle, &terminal, &view, vec![Event::Note { text: REFUSAL.into(), bad: true }]);
    assert!(resumed.borrow().is_empty(), "no tab: {:?}", resumed.borrow());
    assert_eq!(notes_of(&terminal, cx), [(REFUSAL.to_string(), true)], "neither of the two lines of the act stands: the failure, with its own words");
}

#[gpui_kit::test]
fn a_session_of_this_folder_says_what_it_said_before_and_no_more_than_one_line(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = omp_thread(cx);
    let (resumed, _listening) = watch_resumes(&view, cx);
    pick(cx, handle, &view, &omp_home("same-says"), false, 1);
    assert!(resumed.borrow().is_empty(), "no tab: {:?}", resumed.borrow());
    assert_eq!(notes_of(&terminal, cx), [("Opening the session\u{2026}".to_string(), false)], "as before: one line that it is on its way");
}

/// A session of another folder picked with `key` in a Thread that knows its own folder: the tab it opened, what the Thread was told, and what notes it has.
fn picked_with(cx: &mut TestAppContext, key: &str) -> (Vec<String>, Vec<chat::Input>, Vec<(String, bool)>) {
    let (_guard, handle, terminal, view) = omp_thread(cx);
    let (resumed, _listening) = watch_resumes(&view, cx);
    let home = omp_home(&format!("either-key-{key}"));
    typed(cx, handle, &view, &home, "/resume");
    report(cx, handle, &view);
    press(cx, handle, "tab");
    press(cx, handle, "down");
    let lit = report(cx, handle, &view);
    assert!(lit.contains("lit Work on another project"), "{lit}");
    forget_told();
    press(cx, handle, key);
    let tabs = resumed.borrow().clone();
    (tabs, said_so(), notes_of(&terminal, cx))
}

// Where the window knows that the folder is another, it opens the tab before it asks the program anything (`fix198`); the Thread that was asked is left exactly as it
// was, so there is no line about the act in it, and none that says the same thing twice. (`Opened in a new tab` is said where a refusal made the window do it.)
#[gpui_kit::test]
fn a_session_of_another_folder_picked_with_return_opens_the_tab_and_adds_no_line_to_this_thread(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (tabs, told, notes) = picked_with(cx, "enter");
    assert_eq!(tabs, ["dddd4444"], "the session opens in a new tab, once");
    assert!(told.is_empty(), "the Thread is told nothing: {told:?}");
    assert!(notes.is_empty(), "no note says `Opening the session` or `Opened in a new tab`: {notes:?}");
}

#[gpui_kit::test]
fn a_session_of_another_folder_picked_with_the_key_of_the_other_button_opens_the_tab_and_adds_no_line_to_this_thread(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (tabs, told, notes) = picked_with(cx, "cmd-enter");
    assert_eq!(tabs, ["dddd4444"], "the session opens in a new tab, once");
    assert!(told.is_empty(), "the Thread is told nothing: {told:?}");
    assert!(notes.is_empty(), "no note says `Opening the session` or `Opened in a new tab`: {notes:?}");
}
