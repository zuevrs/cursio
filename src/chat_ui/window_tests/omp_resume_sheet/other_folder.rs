//! Where a session opens when it is picked in omp's window of sessions with the main button (`fix198` t1, his question of 2026-11-04 about `/resume`): a session of
//! THIS folder stays in this Thread, as it always did; a session of another folder opens in a new tab where it was made (omp cannot open it in a Thread that is
//! up), and the Thread that was asked is not touched. A Thread that has said no folder is asked as before. The foot says it before the press: on such a row the main
//! button reads `New tab` and the other one is not drawn. No agent runs, and no folder of the person's own is read.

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
        format!(r#"{{"type":"session","id":"eeee5555","cwd":"{}"}}"#, cwd.display()),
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

#[gpui_kit::test]
fn a_session_of_a_folder_that_the_thread_reaches_by_a_link_is_opened_in_this_thread(cx: &mut TestAppContext) {
    // The Thread works in `link`, which is a link to `real`, where the session was made: omp names a folder of sessions by the real path (`way_not_to_open`), so it is
    // the folder of this Thread, and the window must not send the person to a tab for it.
    let dir = crate::testkit::scratch::fresh("omp-resume-link");
    let real = dir.join("real");
    std::fs::create_dir_all(&real).unwrap();
    let real = real.canonicalize().unwrap();
    let link = dir.canonicalize().unwrap().join("link");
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
