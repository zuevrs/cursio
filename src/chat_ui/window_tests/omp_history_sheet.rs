//! The window of the prompts that were typed in omp's sessions, over the Thread (`chat_ui::omp_sheets::history`, `build72_omp_windows_2` q2): how it
//! opens (typed `/history`, `ctrl+r` in the field), what it lists (every folder's prompts, newest first, none that a machine wrote or that looks like
//! a secret), what its keys do, and what Insert does to the field. No agent runs and no folder of the person's own is read: omp's home is a folder
//! of this run's, and the Thread says it is omp.

use super::*;
use crate::testkit::acp::omp_rpc::with_test_omp_agent_dir;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// The Thread of omp, in the folder `/w`, with one turn in it.
fn omp_thread(cx: &mut TestAppContext) -> (WindowGuard, AnyWindowHandle, Entity<Terminal>, Entity<ChatView>) {
    let mut events = vec![Event::Hello { who: "omp".into(), cwd: "/w".into(), ready: true, session: Some("live-0001".into()) }];
    events.extend(one_turn());
    let (guard, handle, terminal, view) = slash_window(cx, events);
    cx.update(|cx| terminal.update(cx, |terminal, _| terminal.cwd = Some(PathBuf::from("/w"))));
    cx.update(crate::app::bind_keys);
    (guard, handle, terminal, view)
}

/// One session file to write: the name of its folder, of its file, the folder it was in, and its prompts (the words and how many seconds ago).
type SessionFile = (&'static str, &'static str, &'static str, &'static [(&'static str, u64)]);

/// An omp home with the prompts of two folders: what was typed, and how long ago. Two of the prompts are not the person's words and one is a secret.
fn history_home(name: &str) -> PathBuf {
    let home = crate::testkit::scratch::fresh(&format!("omp-history-{name}"));
    let now = SystemTime::now();
    let millis = |age: u64| (now - Duration::from_secs(age)).duration_since(UNIX_EPOCH).unwrap().as_millis() as u64;
    let files: [SessionFile; 2] = [
        (
            "--w--",
            "2026-10-27T09-00-00-000Z_aaaa1111",
            "/w",
            &[
                ("write the docs", 40 * 86_400),
                ("add a retry flag", 30 * 3600),
                ("fix the flaky build", 60),
                ("export API_TOKEN=abc123", 30),
                ("<system-reminder>the files changed</system-reminder>", 20),
            ],
        ),
        ("--other--", "2026-10-27T08-00-00-000Z_dddd4444", "/other", &[("work on another project", 7200)]),
    ];
    for (folder, file, cwd, prompts) in files {
        let dir = home.join("sessions").join(folder);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join(format!("{file}.jsonl"));
        let mut lines = vec![format!(r#"{{"type":"title","title":"{file}"}}"#), format!(r#"{{"type":"session","id":"{file}","cwd":"{cwd}"}}"#)];
        for (at, (text, age)) in prompts.iter().enumerate() {
            lines.push(format!(
                r#"{{"type":"message","id":"u{at}","parentId":null,"message":{{"role":"user","content":[{{"type":"text","text":"{text}"}}],"timestamp":{}}}}}"#,
                millis(*age)
            ));
            lines.push(r#"{"type":"message","message":{"role":"assistant","content":[{"type":"text","text":"Done."}]}}"#.to_string());
        }
        std::fs::write(&path, lines.join("\n") + "\n").unwrap();
        let newest = prompts.iter().map(|(_, age)| *age).min().unwrap();
        std::fs::File::options().write(true).open(&path).unwrap().set_modified(now - Duration::from_secs(newest)).unwrap();
    }
    home
}

fn report(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>) -> String {
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        view.read(cx).picker_sheet_report(cx).expect("the window is open")
    })
    .unwrap()
}

fn is_shut(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>) -> bool {
    cx.update_window(handle, |_, _, cx| view.read(cx).picker_sheet_report(cx).is_none()).unwrap()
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

/// `ctrl+r` pressed with the keyboard in the field of the Thread, as a person does it.
fn ctrl_r(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, home: &Path) {
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| view.composer.update(cx, |input, cx| input.focus(window, cx)));
        with_test_omp_agent_dir(home, || window.press("ctrl-r", cx));
        window.render_frame(cx);
    })
    .unwrap();
    cx.run_until_parked();
}

#[gpui_kit::test]
fn typed_history_opens_the_window_with_the_prompts_of_every_folder_newest_first_and_says_nothing_to_the_model(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = omp_thread(cx);
    let home = history_home("typed");
    forget_told();
    typed(cx, handle, &view, &home, "/history");
    let said = report(cx, handle, &view);
    assert!(said.starts_with("picker omp-history: History | ready"), "{said}");
    assert!(said.contains("| 4 prompts |"), "four are the person's words: the secret and the reminder are left out: {said}");
    assert!(
        said.contains("rows [fix the flaky build | work on another project | add a retry flag | write the docs]"),
        "newest first, whatever the folder: {said}"
    );
    assert!(said.contains("lit fix the flaky build") && said.contains("buttons [Close, Insert]"), "{said}");
    assert!(!said.contains("API_TOKEN") && !said.contains("system-reminder"), "{said}");
    assert!(said_so().is_empty(), "nothing is said to the agent: {:?}", said_so());
    cx.update_window(handle, |_, _, cx| {
        assert_eq!(view.read(cx).draft(cx), "", "the field is emptied, as for any command that was run");
        assert!(quiet_notes(&terminal, cx).is_empty(), "no note says where the command is: the window is the answer");
    })
    .unwrap();
}

#[gpui_kit::test]
fn typing_narrows_the_list_and_escape_clears_the_words_before_it_closes_the_window(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = omp_thread(cx);
    let home = history_home("search");
    typed(cx, handle, &view, &home, "/history");
    report(cx, handle, &view);
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.type_text("retry", window, cx))).unwrap();
    let found = report(cx, handle, &view);
    assert!(found.contains("search \"retry\"") && found.contains("| 1 prompts |") && found.contains("rows [add a retry flag]"), "{found}");
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.type_text("zebra", window, cx))).unwrap();
    let none = report(cx, handle, &view);
    assert!(none.contains("empty: No matching history"), "words that find nothing say so: {none}");
    press(cx, handle, "escape");
    let cleared = report(cx, handle, &view);
    assert!(cleared.contains("search \"\"") && cleared.contains("| 4 prompts |"), "the first Escape clears the search: {cleared}");
    press(cx, handle, "escape");
    assert!(is_shut(cx, handle, &view), "the second shuts the window");
}

#[gpui_kit::test]
fn words_after_the_command_are_what_the_window_is_searched_for(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = omp_thread(cx);
    let home = history_home("words");
    typed(cx, handle, &view, &home, "/history flaky");
    let said = report(cx, handle, &view);
    assert!(said.contains("search \"flaky\"") && said.contains("rows [fix the flaky build]"), "{said}");
}

#[gpui_kit::test]
fn return_puts_the_prompt_in_the_field_and_sends_nothing(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = omp_thread(cx);
    let home = history_home("insert");
    typed(cx, handle, &view, &home, "/history");
    report(cx, handle, &view);
    press(cx, handle, "down");
    assert!(report(cx, handle, &view).contains("lit work on another project"));
    forget_told();
    press(cx, handle, "enter");
    assert!(is_shut(cx, handle, &view), "the window is put away");
    assert!(said_so().is_empty(), "the prompt is not sent: {:?}", said_so());
    cx.update_window(handle, |_, window, cx| {
        assert_eq!(view.read(cx).draft(cx), "work on another project", "it is in the field");
        assert!(view.read(cx).focus.contains_focused(window, cx), "and the keyboard is there, at its end");
        assert!(!view.read(cx).empty, "so the field is not taken for empty");
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_draft_stays_while_the_window_is_open_and_is_replaced_by_insert_and_kept_for_the_arrow_up(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = omp_thread(cx);
    let home = history_home("draft");
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.composer.update(cx, |input, cx| input.set_value("half written", window, cx)))).unwrap();
    ctrl_r(cx, handle, &view, &home);
    let open = report(cx, handle, &view);
    assert!(open.starts_with("picker omp-history:"), "ctrl+r opened it: {open}");
    cx.update_window(handle, |_, _, cx| assert_eq!(view.read(cx).draft(cx), "half written", "the draft is kept while the window is open")).unwrap();
    // Closing it with Escape leaves the draft as it was.
    press(cx, handle, "escape");
    assert!(is_shut(cx, handle, &view));
    cx.update_window(handle, |_, _, cx| assert_eq!(view.read(cx).draft(cx), "half written", "and so does closing it")).unwrap();
    // Insert replaces it, and what was written is what the arrow up brings back once the field is emptied.
    ctrl_r(cx, handle, &view, &home);
    report(cx, handle, &view);
    press(cx, handle, "enter");
    cx.update_window(handle, |_, _, cx| {
        assert_eq!(view.read(cx).draft(cx), "fix the flaky build");
        assert_eq!(view.read(cx).recall.said.last().map(|said| said.text.as_str()), Some("half written"));
    })
    .unwrap();
}

#[gpui_kit::test]
fn ctrl_r_in_the_field_of_a_thread_of_omp_opens_it(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = omp_thread(cx);
    let home = history_home("key");
    ctrl_r(cx, handle, &view, &home);
    assert!(report(cx, handle, &view).starts_with("picker omp-history: History"));
    press(cx, handle, "escape");
    assert!(is_shut(cx, handle, &view));
}

#[gpui_kit::test]
fn ctrl_r_does_nothing_in_the_field_of_the_thread_of_an_agent_whose_prompts_are_not_read(cx: &mut TestAppContext) {
    // Claude Code, Codex and Gemini CLI have the window too (`history_project_sheet`); the Thread of an agent whose files are not read has none: the key opens nothing and
    // the field is left alone. Mended to the NEW fact: this Thread was Gemini CLI's, whose chats are read now (`gemini_sessions::typed_in`); Droid keeps its own where nothing reads them.
    let mut events = vec![Event::Hello { who: "Droid".into(), cwd: "/w".into(), ready: true, session: Some("live-0001".into()) }];
    events.extend(one_turn());
    let (_guard, handle, _terminal, view) = slash_window(cx, events);
    cx.update(crate::app::bind_keys);
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.composer.update(cx, |input, cx| input.set_value("mine", window, cx)))).unwrap();
    ctrl_r(cx, handle, &view, &history_home("key-claude"));
    cx.update_window(handle, |_, _, cx| {
        assert!(view.read(cx).picker_sheet_report(cx).is_none(), "no window");
        assert_eq!(view.read(cx).draft(cx), "mine", "the field is as it was");
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_home_with_no_prompt_says_so_and_a_missing_home_says_why(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = omp_thread(cx);
    let empty = crate::testkit::scratch::fresh("omp-history-empty");
    std::fs::create_dir_all(empty.join("sessions")).unwrap();
    typed(cx, handle, &view, &empty, "/history");
    let said = report(cx, handle, &view);
    assert!(said.contains("empty: No history yet"), "{said}");
    press(cx, handle, "enter");
    assert!(!is_shut(cx, handle, &view), "Return on nothing does nothing");
    press(cx, handle, "escape");
    assert!(is_shut(cx, handle, &view));

    // No folder of omp's is known (a test names it; in a window it is always one): the list says why, and has nothing to choose.
    cx.update_window(handle, |_, window, cx| write_and_send(&view, "/history", window, cx)).unwrap();
    let failed = report(cx, handle, &view);
    assert!(failed.contains("failed: omp keeps its sessions in a folder that could not be found"), "{failed}");
}

#[gpui_kit::test]
fn the_command_in_the_thread_of_another_agent_goes_to_the_agent_as_it_always_did(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = slash_window(cx, one_turn());
    forget_told();
    cx.update_window(handle, |_, window, cx| write_and_send(&view, "/history", window, cx)).unwrap();
    cx.update_window(handle, |_, _, cx| {
        assert!(view.read(cx).picker_sheet_report(cx).is_none());
        assert!(quiet_notes(&terminal, cx).is_empty(), "{:?}", quiet_notes(&terminal, cx));
    })
    .unwrap();
    assert!(said_so().iter().any(|input| matches!(input, chat::Input::Say { text, .. } if text == "/history")), "{:?}", said_so());
}

#[gpui_kit::test]
fn a_thread_of_omp_on_another_computer_reads_no_files_here_and_says_so(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = omp_thread(cx);
    view.update(cx, |view, _| view.local = false);
    typed(cx, handle, &view, &history_home("far"), "/history");
    cx.update_window(handle, |_, _, cx| {
        assert!(view.read(cx).picker_sheet_report(cx).is_none());
        let notes = quiet_notes(&terminal, cx);
        assert!(notes.len() == 1 && notes[0].contains("this computer"), "{notes:?}");
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_menu_has_a_row_for_the_window_once_something_is_typed(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = omp_thread(cx);
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.add_text("/hist", window, cx))).unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, _, cx| {
        let rows = view.read(cx).offers().expect("the menu is up").0;
        assert!(rows.iter().any(|row| row == "/history"), "{rows:?}");
    })
    .unwrap();
}
