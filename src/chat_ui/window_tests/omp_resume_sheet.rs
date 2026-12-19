//! The window of omp's sessions over the Thread (`chat_ui::omp_sheets`, `build66_omp_overlays` o2): how it opens (typed `/resume`, the row of
//! the `/` menu), what it lists (the sessions of the Thread's folder, then of all projects), what its keys do, and what a choice asks of the
//! window. No agent runs and no folder of the person's own is read: omp's home is a folder of this run's, and the Thread says it is omp.

use super::*;
use crate::testkit::acp::omp_rpc::with_test_omp_agent_dir;
use std::time::Duration;

/// The Thread of omp, in the folder `/w`, with one turn in it.
fn omp_thread(cx: &mut TestAppContext) -> (WindowGuard, AnyWindowHandle, Entity<Terminal>, Entity<ChatView>) {
    omp_thread_in(cx, "live-0001", Vec::new())
}

/// The same Thread, in the session `session`, with `more` told after the turn.
fn omp_thread_in(cx: &mut TestAppContext, session: &str, more: Vec<Event>) -> (WindowGuard, AnyWindowHandle, Entity<Terminal>, Entity<ChatView>) {
    let mut events = vec![Event::Hello { who: "omp".into(), cwd: "/w".into(), ready: true, session: Some(session.into()) }];
    events.extend(one_turn());
    events.extend(more);
    let (guard, handle, terminal, view) = slash_window(cx, events);
    cx.update(|cx| terminal.update(cx, |terminal, _| terminal.cwd = Some(PathBuf::from("/w"))));
    cx.update(crate::app::bind_keys);
    (guard, handle, terminal, view)
}

/// An omp home with three sessions of the folder `/w` and one of `/other`: the file of each is as old as `age` says.
pub(super) fn omp_home(name: &str) -> PathBuf {
    let home = crate::testkit::scratch::fresh(&format!("omp-resume-{name}"));
    // The clock that the window reads for the age of a session (a test that steps the clock holds it at a fixed noon, b671): the files are as old as `age` says by that one.
    let now = crate::sessions::wall_now();
    let sessions: [(&str, &str, &str, &str, &str, u64); 4] = [
        ("--w--", "2026-10-27T09-00-00-000Z_aaaa1111", "aaaa1111", "Fix the flaky build", "/w", 60),
        ("--w--", "2026-10-26T09-00-00-000Z_bbbb2222", "bbbb2222", "Add a retry flag", "/w", 30 * 3600),
        ("--w--", "2026-09-01T09-00-00-000Z_cccc3333", "cccc3333", "Old idea", "/w", 40 * 86_400),
        ("--other--", "2026-10-27T08-00-00-000Z_dddd4444", "dddd4444", "Work on another project", "/other", 7200),
    ];
    for (folder, file, id, title, cwd, age) in sessions {
        let dir = home.join("sessions").join(folder);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join(format!("{file}.jsonl"));
        let lines = [
            format!(r#"{{"type":"title","title":"{title}"}}"#),
            format!(r#"{{"type":"session","id":"{id}","cwd":"{cwd}"}}"#),
            format!(r#"{{"type":"message","message":{{"role":"user","content":"{title}, please"}}}}"#),
            r#"{"type":"message","message":{"role":"assistant","content":[{"type":"text","text":"Done."}]}}"#.to_string(),
        ];
        std::fs::write(&path, lines.join("\n") + "\n").unwrap();
        std::fs::File::options().write(true).open(&path).unwrap().set_modified(now - Duration::from_secs(age)).unwrap();
    }
    home
}

/// What the picker over the Thread says of itself, the frame drawn first so that what was read has come in.
fn report(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>) -> String {
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        view.read(cx).picker_sheet_report(cx).expect("the window is open")
    })
    .unwrap()
}

fn typed(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, home: &Path, text: &str) {
    cx.update_window(handle, |_, window, cx| with_test_omp_agent_dir(home, || write_and_send(view, text, window, cx))).unwrap();
}

fn press(cx: &mut TestAppContext, handle: AnyWindowHandle, keys: &str) {
    cx.update_window(handle, |_, window, cx| {
        window.press(keys, cx);
        window.render_frame(cx);
    })
    .unwrap();
    cx.run_until_parked();
}

/// What a choice asked of the owner: the ids of the sessions that came back as `ResumeOmp`.
fn watch_resumes(view: &Entity<ChatView>, cx: &mut TestAppContext) -> (std::rc::Rc<std::cell::RefCell<Vec<String>>>, impl Sized + use<>) {
    let seen = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let kept = seen.clone();
    let listening = cx.update(|cx| {
        cx.subscribe(view, move |_, event: &ChatEvent, _| {
            if let ChatEvent::ResumeOmp(past) = event {
                kept.borrow_mut().push(past.id.clone());
            }
        })
    });
    (seen, listening)
}

#[gpui_kit::test]
fn typed_resume_opens_the_window_over_the_thread_and_is_not_said_to_the_model(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = omp_thread(cx);
    let home = omp_home("typed");
    forget_told();
    typed(cx, handle, &view, &home, "/resume");
    let said = report(cx, handle, &view);
    assert!(said.starts_with("picker omp-resume: Resume"), "{said}");
    assert!(said_so().is_empty(), "nothing is said to the agent: {:?}", said_so());
    cx.update_window(handle, |_, _, cx| {
        assert_eq!(view.read(cx).draft(cx), "", "the field is emptied, as for any command that was run");
        assert_eq!(view.read(cx).recall.said.last().map(|said| said.text.as_str()), Some("/resume"), "and the arrow up brings it back");
        assert!(quiet_notes(&terminal, cx).is_empty(), "no note says where the command is: the window is the answer");
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_window_lists_the_sessions_of_the_folder_newest_first_and_marks_none_current_that_is_not_this_one(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = omp_thread(cx);
    let home = omp_home("list");
    typed(cx, handle, &view, &home, "/resume");
    let said = report(cx, handle, &view);
    assert!(said.contains("scope folder"), "{said}");
    assert!(said.contains("| 3 sessions |"), "three sessions are in /w: {said}");
    assert!(said.contains("rows [Fix the flaky build | Add a retry flag | Old idea]"), "newest first, the other folder's one left out: {said}");
    assert!(said.contains("lit Fix the flaky build"), "the newest is lit: {said}");
    assert!(said.contains("buttons [Scope, Close, New tab, Resume]"), "{said}");
}

#[gpui_kit::test]
fn tab_gives_the_other_view_of_the_list_and_back(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = omp_thread(cx);
    let home = omp_home("scope");
    typed(cx, handle, &view, &home, "/resume");
    report(cx, handle, &view);
    press(cx, handle, "tab");
    let all = report(cx, handle, &view);
    assert!(all.contains("scope all") && all.contains("| 4 sessions |"), "{all}");
    assert!(
        all.contains("rows [Fix the flaky build | Work on another project | Add a retry flag | Old idea]"),
        "all projects, newest first (the other project's one is two hours old): {all}"
    );
    press(cx, handle, "tab");
    let back = report(cx, handle, &view);
    assert!(back.contains("scope folder") && back.contains("| 3 sessions |"), "{back}");
}

#[gpui_kit::test]
fn typing_narrows_the_list_and_escape_clears_the_words_before_it_closes_the_window(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = omp_thread(cx);
    let home = omp_home("search");
    typed(cx, handle, &view, &home, "/resume");
    report(cx, handle, &view);
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.type_text("retry", window, cx))).unwrap();
    let found = report(cx, handle, &view);
    assert!(found.contains("search \"retry\"") && found.contains("| 1 sessions |") && found.contains("rows [Add a retry flag]"), "{found}");
    press(cx, handle, "escape");
    let cleared = report(cx, handle, &view);
    assert!(cleared.contains("search \"\"") && cleared.contains("| 3 sessions |"), "the first Escape clears the search: {cleared}");
    press(cx, handle, "escape");
    cx.update_window(handle, |_, _, cx| assert!(view.read(cx).picker_sheet_report(cx).is_none(), "the second shuts the window")).unwrap();
}

#[gpui_kit::test]
fn words_after_the_command_are_what_the_window_is_searched_for(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = omp_thread(cx);
    let home = omp_home("words");
    typed(cx, handle, &view, &home, "/resume flaky");
    let said = report(cx, handle, &view);
    assert!(said.contains("search \"flaky\"") && said.contains("rows [Fix the flaky build]"), "{said}");
}

/// The file that the session `id` was written to in `omp_home`.
fn file_of(id: &str) -> &'static str {
    match id {
        "aaaa1111" => "2026-10-27T09-00-00-000Z_aaaa1111.jsonl",
        "bbbb2222" => "2026-10-26T09-00-00-000Z_bbbb2222.jsonl",
        _ => "",
    }
}

/// The sessions that the Thread was asked to open, by the name of the file of each.
fn asked_to_open() -> Vec<String> {
    said_so()
        .into_iter()
        .filter_map(|input| match input {
            chat::Input::OpenSession { session } => Some(Path::new(&session).file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or(session)),
            _ => None,
        })
        .collect()
}

#[gpui_kit::test]
fn the_arrows_move_the_lit_row_and_return_opens_that_session_in_this_thread(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = omp_thread(cx);
    let (resumed, _listening) = watch_resumes(&view, cx);
    let home = omp_home("pick");
    typed(cx, handle, &view, &home, "/resume");
    report(cx, handle, &view);
    press(cx, handle, "down");
    let second = report(cx, handle, &view);
    assert!(second.contains("lit Add a retry flag"), "{second}");
    forget_told();
    press(cx, handle, "enter");
    cx.run_until_parked();
    assert_eq!(asked_to_open(), [file_of("bbbb2222")], "the program is asked for that session, by its file");
    assert!(resumed.borrow().is_empty(), "no tab is opened for it");
    cx.update_window(handle, |_, _, cx| {
        assert!(view.read(cx).picker_sheet_report(cx).is_none(), "and the window is put away");
        assert!(quiet_notes(&terminal, cx).iter().any(|note| note.contains("Opening the session")), "the Thread says that it is on its way");
    })
    .unwrap();
}

#[gpui_kit::test]
fn command_return_opens_the_session_in_a_new_tab_and_asks_the_program_nothing(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = omp_thread(cx);
    let (resumed, _listening) = watch_resumes(&view, cx);
    let home = omp_home("newtab");
    typed(cx, handle, &view, &home, "/resume");
    report(cx, handle, &view);
    press(cx, handle, "down");
    forget_told();
    press(cx, handle, "cmd-enter");
    cx.run_until_parked();
    assert_eq!(*resumed.borrow(), ["bbbb2222"], "the session is given back whole, by its id");
    assert!(said_so().is_empty(), "the Thread is left as it is: {:?}", said_so());
}

#[gpui_kit::test]
fn the_session_that_the_thread_is_in_is_not_opened_again(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = omp_thread_in(cx, "aaaa1111", Vec::new());
    let home = omp_home("same");
    typed(cx, handle, &view, &home, "/resume");
    report(cx, handle, &view);
    forget_told();
    press(cx, handle, "enter");
    cx.run_until_parked();
    assert!(said_so().is_empty(), "the first row is this Thread's own session: {:?}", said_so());
    cx.update_window(handle, |_, _, cx| assert!(quiet_notes(&terminal, cx).iter().any(|note| note.contains("already in that session")))).unwrap();
}

#[gpui_kit::test]
fn a_thread_at_work_is_not_asked_to_open_another_session_and_says_so(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = omp_thread_in(cx, "live-0001", vec![Event::Working { doing: None, secs: 3 }]);
    let home = omp_home("busy");
    typed(cx, handle, &view, &home, "/resume");
    report(cx, handle, &view);
    forget_told();
    press(cx, handle, "enter");
    cx.run_until_parked();
    assert!(said_so().is_empty(), "a Thread that works is not asked: {:?}", said_so());
    cx.update_window(handle, |_, _, cx| assert!(quiet_notes(&terminal, cx).iter().any(|note| note.contains("Stop what the agent is doing")))).unwrap();
}

#[gpui_kit::test]
fn a_folder_with_no_session_says_so_and_a_missing_home_says_why(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = omp_thread(cx);
    let empty = crate::testkit::scratch::fresh("omp-resume-empty");
    std::fs::create_dir_all(empty.join("sessions")).unwrap();
    typed(cx, handle, &view, &empty, "/resume");
    let said = report(cx, handle, &view);
    assert!(said.contains("empty: No sessions in this folder yet"), "{said}");
    press(cx, handle, "enter");
    cx.update_window(handle, |_, _, cx| assert!(view.read(cx).picker_sheet_report(cx).is_some(), "Return on nothing does nothing")).unwrap();
    press(cx, handle, "escape");

    // No folder of omp's is known (a test names it; in a window it is always one): the list says why, and has nothing to choose.
    cx.update_window(handle, |_, window, cx| write_and_send(&view, "/resume", window, cx)).unwrap();
    let failed = report(cx, handle, &view);
    assert!(failed.contains("failed: omp keeps its sessions in a folder that could not be found"), "{failed}");
}

#[gpui_kit::test]
fn a_thread_of_another_agent_has_no_such_window_and_keeps_saying_where_the_command_is(cx: &mut TestAppContext) {
    // Claude's Thread: `/resume` is a screen of its terminal, as it was.
    let (_guard, handle, terminal, view) = slash_window(cx, one_turn());
    forget_told();
    cx.update_window(handle, |_, window, cx| write_and_send(&view, "/resume", window, cx)).unwrap();
    cx.update_window(handle, |_, _, cx| {
        assert!(view.read(cx).picker_sheet_report(cx).is_none());
        assert_eq!(quiet_notes(&terminal, cx).len(), 1, "{:?}", quiet_notes(&terminal, cx));
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_thread_of_omp_on_another_computer_reads_no_files_here_and_says_so(cx: &mut TestAppContext) {
    // A Thread of omp on another computer reads no files here: the window says so, and opens nothing.
    let (_guard, handle, terminal, view) = omp_thread(cx);
    view.update(cx, |view, _| view.local = false);
    typed(cx, handle, &view, &omp_home("far"), "/resume");
    cx.update_window(handle, |_, _, cx| {
        assert!(view.read(cx).picker_sheet_report(cx).is_none());
        assert_eq!(quiet_notes(&terminal, cx).len(), 1, "{:?}", quiet_notes(&terminal, cx));
        assert!(quiet_notes(&terminal, cx)[0].contains("another computer") || quiet_notes(&terminal, cx)[0].contains("this computer"), "{:?}", quiet_notes(&terminal, cx));
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_window_that_the_menu_row_opens_has_the_keyboard_so_the_words_and_escape_are_its(cx: &mut TestAppContext) {
    // The row of the `/` menu is taken, as Return takes it (`offer_accept`), and the keyboard stays in the window's search: Escape clears the
    // words and then puts the window away (a row that took the keyboard back to the field under the window left both to the field).
    let (_guard, handle, _terminal, view) = omp_thread(cx);
    let home = omp_home("menu-row");
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.add_text("/resume", window, cx))).unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        let rows = view.read(cx).offers().expect("the menu is up").0;
        let at = rows.iter().position(|row| row == "/resume").unwrap_or_else(|| panic!("the menu has the row: {rows:?}"));
        with_test_omp_agent_dir(&home, || view.update(cx, |view, cx| view.offer_accept(Some(at), window, cx)));
    })
    .unwrap();
    let said = report(cx, handle, &view);
    assert!(said.starts_with("picker omp-resume:"), "{said}");
    cx.update_window(handle, |_, window, cx| {
        assert!(view.read(cx).picker_sheet_has_keyboard(window, cx), "the keyboard is in the window's search, not left in the field under it");
        view.update(cx, |view, cx| view.type_text("retry", window, cx));
    })
    .unwrap();
    assert!(report(cx, handle, &view).contains("search \"retry\""));
    press(cx, handle, "escape");
    assert!(report(cx, handle, &view).contains("search \"\""), "the first Escape clears the words");
    press(cx, handle, "escape");
    cx.update_window(handle, |_, _, cx| assert!(view.read(cx).picker_sheet_report(cx).is_none(), "the second puts the window away")).unwrap();
}

#[gpui_kit::test]
fn a_session_of_another_folder_picked_with_return_opens_in_a_new_tab_and_the_program_is_asked_nothing(cx: &mut TestAppContext) {
    // `fix198` t1, mended to the NEW fact over the line (rule 8). This test was `a_session_of_another_folder_that_the_program_refuses_here_has_a_new_tab_button_for_that_very_session`
    // (`fix172` t2b): Return on a row of another folder asked the program, omp refused (`omp_rpc::SESSION_OF_ANOTHER_FOLDER`) and the Thread said so in a red note whose `New tab`
    // button opened the session. The window knows before it asks that omp cannot do that (`Past::opening_from`), so Return on such a row IS the new tab: ONE `ResumeOmp` for that very
    // session, nothing told to the program, no `Opening the session` line, no red note, and the Thread is left as it was. The note's button and words are still pinned in
    // `refused_open_note.rs` (for a refusal that comes all the same) and omp's refusal in `acp/tests/omp_resume_missing.rs`.
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = omp_thread(cx);
    let (resumed, _listening) = watch_resumes(&view, cx);
    let home = omp_home("refused");
    typed(cx, handle, &view, &home, "/resume");
    report(cx, handle, &view);
    press(cx, handle, "tab");
    press(cx, handle, "down");
    let lit = report(cx, handle, &view);
    assert!(lit.contains("lit Work on another project"), "{lit}");
    forget_told();
    press(cx, handle, "enter");
    cx.run_until_parked();
    assert_eq!(*resumed.borrow(), ["dddd4444"], "that very session is opened in ONE new tab, whole, by its id");
    assert!(said_so().is_empty(), "the program is told nothing, so it has nothing to refuse: {:?}", said_so());
    cx.update_window(handle, |_, _, cx| {
        assert!(view.read(cx).picker_sheet_report(cx).is_none(), "the window is put away");
        assert!(
            quiet_notes(&terminal, cx).iter().all(|note| !note.contains("Opening the session")),
            "no line says that the Thread is on its way to it: {:?}",
            quiet_notes(&terminal, cx)
        );
        let red = terminal.read(cx).chat().expect("a conversation").items.iter().filter(|item| matches!(item, Item::Note { bad: true, .. })).count();
        assert_eq!(red, 0, "and no red note stands in the Thread");
    })
    .unwrap();
}

mod growth;
mod order;
mod other_folder;
mod pointer;
mod previews;
mod stale;
mod staged;
