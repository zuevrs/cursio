//! The window of prompts in a Thread of Claude Code or of Codex: `ctrl+r` in the field opens it over the prompts that were typed in the project's sessions (`sessions::earlier_prompts`),
//! this Thread's own words first, as the agent's own screen searches its history. A row puts its words in the field and sends nothing. The files are in a folder of this run's: no
//! agent runs and no folder of the person's own is read, and the Thread says which agent it is.

use super::*;
use crate::chat_ui::recall_earlier::with_test_homes;
use crate::sessions::Homes;
use crate::testkit::scratch::Scratch;

/// The new Thread of an agent, in the folder `/w`, and the keys bound as the app binds them.
fn thread_of(who: &str, cx: &mut TestAppContext) -> (WindowGuard, AnyWindowHandle, Entity<Terminal>, Entity<ChatView>) {
    let events = vec![Event::Hello { who: who.into(), cwd: "/w".into(), ready: true, session: Some("live-0001".into()) }];
    let (guard, handle, terminal, view) = slash_window(cx, events);
    cx.update(|cx| terminal.update(cx, |terminal, _| terminal.cwd = Some(PathBuf::from("/w"))));
    cx.update(crate::app::bind_keys);
    (guard, handle, terminal, view)
}

fn homes_in(base: &Path) -> Homes {
    Homes { claude: base.join("claude"), codex: base.join("codex"), omp: base.join("omp"), pi: base.join("pi") }
}

/// A session of Claude Code in the folder `/w` that holds these prompts, written two hours ago.
fn session_of_claude(homes: &Homes, prompts: &[&str]) {
    let dir = homes.claude.join("projects").join(crate::vendors::claude::project_folder(Path::new("/w")));
    std::fs::create_dir_all(&dir).unwrap();
    let lines: String = prompts
        .iter()
        .enumerate()
        .map(|(number, text)| {
            let at = format!("2026-12-01T10:0{number}:00.000Z");
            format!("{}\n", serde_json::json!({"type": "user", "cwd": "/w", "timestamp": at, "message": {"role": "user", "content": text}}))
        })
        .collect();
    let file = dir.join("earlier.jsonl");
    std::fs::write(&file, lines).unwrap();
    let old = std::time::SystemTime::now() - std::time::Duration::from_secs(7_200);
    std::fs::File::options().write(true).open(&file).unwrap().set_modified(old).unwrap();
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

fn press(cx: &mut TestAppContext, handle: AnyWindowHandle, keys: &str) {
    cx.update_window(handle, |_, window, cx| {
        window.press(keys, cx);
        window.render_frame(cx);
    })
    .unwrap();
    cx.run_until_parked();
}

/// `ctrl+r` pressed with the keyboard in the field of the Thread, as a person does it, while the agents' folders are `homes`.
fn ctrl_r(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, homes: Homes) {
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| view.composer.update(cx, |input, cx| input.focus(window, cx)));
        with_test_homes(homes, || window.press("ctrl-r", cx));
        window.render_frame(cx);
    })
    .unwrap();
    cx.run_until_parked();
}

#[gpui_kit::test]
fn ctrl_r_in_a_thread_of_claude_code_lists_the_prompts_of_the_project_newest_first_and_none_that_a_machine_wrote(cx: &mut TestAppContext) {
    let scratch = Scratch::new("history-project");
    let homes = homes_in(&crate::os_fs::canonical(scratch.create()).unwrap());
    session_of_claude(&homes, &["fix the build", "add a retry flag", "export API_TOKEN=abc123", "<system-reminder>the files changed</system-reminder>"]);
    let (_guard, handle, _terminal, view) = thread_of("Claude", cx);
    forget_told();
    ctrl_r(cx, handle, &view, homes);
    let said = report(cx, handle, &view);
    assert!(said.starts_with("picker omp-history: History | ready"), "{said}");
    assert!(said.contains("| 2 prompts |") && said.contains("rows [add a retry flag | fix the build]"), "newest first, and the secret and the reminder are left out: {said}");
    assert!(said.contains("buttons [Close, Insert]") && !said.contains("API_TOKEN") && !said.contains("system-reminder"), "{said}");
    assert!(said_so().is_empty(), "nothing is said to the agent: {:?}", said_so());
    press(cx, handle, "escape");
    assert!(is_shut(cx, handle, &view), "Escape puts it away");
}

#[gpui_kit::test]
fn what_the_thread_sent_that_the_files_do_not_hold_yet_comes_first_and_return_puts_a_row_in_the_field_and_sends_nothing(cx: &mut TestAppContext) {
    let scratch = Scratch::new("history-own");
    let homes = homes_in(&crate::os_fs::canonical(scratch.create()).unwrap());
    session_of_claude(&homes, &["fix the build", "add a retry flag"]);
    let (_guard, handle, _terminal, view) = thread_of("Claude", cx);
    cx.update_window(handle, |_, window, cx| write_and_send(&view, "just sent", window, cx)).unwrap();
    ctrl_r(cx, handle, &view, homes);
    let said = report(cx, handle, &view);
    assert!(said.contains("rows [just sent | add a retry flag | fix the build]"), "the words sent a moment ago are the first: {said}");
    press(cx, handle, "down");
    assert!(report(cx, handle, &view).contains("lit add a retry flag"));
    forget_told();
    press(cx, handle, "enter");
    assert!(is_shut(cx, handle, &view), "the window is put away");
    assert!(said_so().is_empty(), "the prompt is not sent: {:?}", said_so());
    cx.update_window(handle, |_, window, cx| {
        assert_eq!(view.read(cx).draft(cx), "add a retry flag", "it is in the field");
        assert!(view.read(cx).focus.contains_focused(window, cx), "and the keyboard is there");
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_project_with_no_session_says_so_and_a_search_that_finds_nothing_says_that(cx: &mut TestAppContext) {
    let scratch = Scratch::new("history-none");
    let homes = homes_in(&crate::os_fs::canonical(scratch.create()).unwrap());
    let (_guard, handle, _terminal, view) = thread_of("Claude", cx);
    ctrl_r(cx, handle, &view, homes.clone());
    assert!(report(cx, handle, &view).contains("empty: No history yet"));
    press(cx, handle, "escape");
    session_of_claude(&homes, &["fix the build"]);
    ctrl_r(cx, handle, &view, homes);
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.type_text("zebra", window, cx))).unwrap();
    assert!(report(cx, handle, &view).contains("empty: No matching history"));
}

#[gpui_kit::test]
fn a_thread_on_another_computer_reads_no_files_here_and_the_key_is_not_the_windows(cx: &mut TestAppContext) {
    let scratch = Scratch::new("history-far");
    let homes = homes_in(&crate::os_fs::canonical(scratch.create()).unwrap());
    session_of_claude(&homes, &["words of this computer"]);
    let (_guard, handle, terminal, view) = thread_of("Claude", cx);
    view.update(cx, |view, _| view.local = false);
    ctrl_r(cx, handle, &view, homes);
    cx.update_window(handle, |_, _, cx| {
        assert!(view.read(cx).picker_sheet_report(cx).is_none(), "no window");
        assert!(quiet_notes(&terminal, cx).is_empty(), "and no note: the key goes on to whatever else has it");
    })
    .unwrap();
}
