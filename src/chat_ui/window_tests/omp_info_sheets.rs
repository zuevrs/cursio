//! The small windows of omp that only tell, over the Thread (`chat_ui::omp_sheets::info`, `build72_omp_windows_2` q4): how `/session`, `/usage`, `/jobs`
//! and `/hotkeys` open (the exact word, also where omp advertises it), what each says of what the Thread knows, what its buttons do (copy, ask omp for its
//! own words, close) and that a window follows what the Thread learns while it is open. No agent runs and no folder of the person's own is read: omp's home
//! is a folder of this run's, and the Thread says it is omp.

use super::*;
use crate::testkit::acp::omp_rpc::with_test_omp_agent_dir;
use crate::acp::plan::{AgentStatus, Subagent};

/// The Thread of omp in the folder `/w`, in the session `live-0001`, with two turns in it and the commands that omp advertises.
fn omp_thread(cx: &mut TestAppContext, who: &str, advertised: &[&str]) -> (WindowGuard, AnyWindowHandle, Entity<Terminal>, Entity<ChatView>) {
    let mut events = vec![Event::Hello { who: who.into(), cwd: "/w".into(), ready: true, session: Some("live-0001".into()) }];
    events.push(Event::Commands { items: advertised.iter().map(|name| chat::Command { name: (*name).into(), about: String::new(), hint: None }).collect() });
    for text in ["first", "second"] {
        events.push(Event::User { text: text.into(), queued: false, files: Vec::new() });
        events.push(Event::Said { text: "An answer.".into(), fresh: true });
        events.push(Event::Done { how: How::Fine, words: "done".into(), secs: 1 });
    }
    let (guard, handle, terminal, view) = slash_window(cx, events);
    cx.update(|cx| terminal.update(cx, |terminal, _| terminal.cwd = Some(PathBuf::from("/w"))));
    cx.update(crate::app::bind_keys);
    (guard, handle, terminal, view)
}

/// An omp home with the file of the session `live-0001` (twelve KB), and one of another.
fn omp_home(name: &str) -> PathBuf {
    let home = crate::testkit::scratch::fresh(&format!("omp-info-{name}"));
    let folder = home.join("sessions").join("--w--");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("2026-10-27T09-00-00-000Z_live-0001.jsonl"), vec![b'x'; 12 * 1024]).unwrap();
    std::fs::write(folder.join("2026-10-27T08-00-00-000Z_other-0002.jsonl"), "another").unwrap();
    home
}

fn typed(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, home: &Path, text: &str) {
    cx.update_window(handle, |_, window, cx| with_test_omp_agent_dir(home, || write_and_send(view, text, window, cx))).unwrap();
    cx.run_until_parked();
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
    cx.run_until_parked();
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

fn click(cx: &mut TestAppContext, handle: AnyWindowHandle, name: &str) {
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        click_on(window, cx, name);
    })
    .unwrap();
    cx.run_until_parked();
}

fn clipboard(cx: &mut TestAppContext) -> Option<String> {
    cx.update(|cx| cx.read_from_clipboard().and_then(|item| item.text()))
}

fn said_text(text: &str) -> chat::Input {
    chat::Input::Say { text: text.to_string(), files: Vec::new() }
}

#[gpui_kit::test]
fn typed_session_opens_the_window_of_the_id_the_folder_the_file_and_the_counts(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = omp_thread(cx, "omp", &["compact"]);
    let home = omp_home("session");
    forget_told();
    typed(cx, handle, &view, &home, "/session");
    let said = report(cx, handle, &view);
    assert!(said.starts_with("picker omp-session: Session info | ready"), "{said}");
    assert!(said.contains("buttons [Copy session ID, Copy file path, Ask omp, Close]"), "{said}");
    assert!(said.contains("Session ID: live-0001 | Folder: /w | File: "), "{said}");
    assert!(said.contains("_live-0001.jsonl | Size: 12 KB | Last written: just now | Your messages: 2 | Answers: 2 | Tool calls: 0"), "{said}");
    assert!(!said.contains("other-0002"), "only the file of this session: {said}");
    assert!(said_so().is_empty(), "nothing went to omp: {:?}", said_so());
    cx.update_window(handle, |_, _, cx| assert_eq!(view.read(cx).draft(cx), "", "the command left the field, as a command that was run does")).unwrap();
}

#[gpui_kit::test]
fn the_copy_buttons_put_the_id_and_the_path_on_the_clipboard(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = omp_thread(cx, "omp", &[]);
    let home = omp_home("copy");
    typed(cx, handle, &view, &home, "/session");
    report(cx, handle, &view);
    click(cx, handle, "omp-session-copy-0");
    assert_eq!(clipboard(cx).as_deref(), Some("live-0001"));
    click(cx, handle, "omp-session-copy-1");
    let path = clipboard(cx).expect("the path was copied");
    assert!(path.ends_with("2026-10-27T09-00-00-000Z_live-0001.jsonl") && path.starts_with(home.to_str().unwrap()), "{path}");
}

#[gpui_kit::test]
fn a_session_with_no_file_says_so_where_to_look_and_has_nothing_to_copy_for_it(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = omp_thread(cx, "omp", &[]);
    let home = crate::testkit::scratch::fresh("omp-info-nofile");
    typed(cx, handle, &view, &home, "/session");
    let said = report(cx, handle, &view);
    assert!(said.contains("File: not found") && said.contains("note \"The file of this session was not found on this computer."), "{said}");
    click(cx, handle, "omp-session-copy-0");
    assert_eq!(clipboard(cx).as_deref(), Some("live-0001"));
    // The button of the path is off: a press copies nothing new.
    click(cx, handle, "omp-session-copy-1");
    assert_eq!(clipboard(cx).as_deref(), Some("live-0001"), "an off button leaves the clipboard as it was");
}

#[gpui_kit::test]
fn typed_usage_says_the_context_and_the_cost_and_where_the_limits_are(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = omp_thread(cx, "omp", &[]);
    typed(cx, handle, &view, &crate::testkit::scratch::fresh("omp-info-usage-none"), "/usage");
    let none = report(cx, handle, &view);
    assert!(none.starts_with("picker omp-usage: Usage | empty: omp has not said yet how full its context is"), "{none}");
    // Mended to the new fact (the note was reworded and begins with the limits and the reset times that the window does not show): what is held is that a window that has nothing says where to
    // look, which is the command to ask for it, and not the words that say so.
    assert!(none.contains("note \"") && none.contains("/usage"), "a window that has nothing says where to look: {none}");
    // omp tells how full its context is while the window is open: the window follows.
    cx.update(|cx| {
        terminal.update(cx, |terminal, cx| {
            terminal.hears(&[Event::Usage { used: 42_000, size: 200_000, cost: Some(chat::Cost { amount: 0.31, currency: "USD".into() }) }], cx);
            cx.notify();
        })
    });
    let said = report(cx, handle, &view);
    assert!(said.contains("rows [Context: 21% of 200k | In the context: 42,000 tokens | Window: 200,000 tokens | Left: 158,000 tokens (79%) | Cost so far: $0.31]"), "{said}");
    assert!(said.contains("buttons [Ask omp, Close]"), "{said}");
}

#[gpui_kit::test]
fn ask_omp_closes_the_window_and_says_the_command_to_omp_as_it_was_typed(cx: &mut TestAppContext) {
    for (command, name) in [("/usage", "omp-usage-ask"), ("/jobs", "omp-jobs-ask"), ("/session", "omp-session-ask")] {
        let (_guard, handle, _terminal, view) = omp_thread(cx, "omp", &[command.trim_start_matches('/')]);
        let home = omp_home("ask");
        typed(cx, handle, &view, &home, command);
        report(cx, handle, &view);
        forget_told();
        click(cx, handle, name);
        assert!(is_shut(cx, handle, &view), "{command}: the window goes away");
        assert_eq!(said_so(), [said_text(command)], "{command}: omp is told the word as it was typed, and its note comes as it always did");
    }
}

#[gpui_kit::test]
fn the_exact_word_is_the_window_where_omp_advertises_it_and_words_after_it_are_omps(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = omp_thread(cx, "omp", &["usage", "jobs", "session"]);
    let home = omp_home("advertised");
    forget_told();
    typed(cx, handle, &view, &home, "/usage");
    assert!(report(cx, handle, &view).starts_with("picker omp-usage:"), "the window, though omp has /usage");
    assert!(said_so().is_empty(), "{:?}", said_so());
    press(cx, handle, "escape");
    assert!(is_shut(cx, handle, &view));
    typed(cx, handle, &view, &home, "/usage reset");
    assert!(is_shut(cx, handle, &view), "words after the name are omp's command");
    assert_eq!(said_so(), [said_text("/usage reset")]);
}

#[gpui_kit::test]
fn the_window_of_another_agents_thread_does_not_exist_and_its_command_goes_on_as_it_did(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = omp_thread(cx, "Claude Code", &["usage"]);
    forget_told();
    typed(cx, handle, &view, &crate::testkit::scratch::fresh("omp-info-claude"), "/usage");
    assert!(is_shut(cx, handle, &view));
    assert_eq!(said_so(), [said_text("/usage")]);
}

#[gpui_kit::test]
fn typed_jobs_lists_what_omp_runs_and_follows_it_while_the_window_is_open(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = omp_thread(cx, "omp", &[]);
    let home = crate::testkit::scratch::fresh("omp-info-jobs");
    typed(cx, handle, &view, &home, "/jobs");
    let none = report(cx, handle, &view);
    assert!(none.starts_with("picker omp-jobs: Jobs | empty: No jobs that omp has told this Thread about"), "{none}");
    assert!(none.contains("note \"Only what omp has told this Thread about is listed.") && none.contains("/jobs"), "{none}");
    let job = |status| Subagent { id: "j1".into(), agent: "explore".into(), task: "find the callers".into(), status, detached: true, ..Subagent::default() };
    let tell = |cx: &mut TestAppContext, status| {
        cx.update(|cx| {
            terminal.update(cx, |terminal, cx| {
                terminal.hears(&[Event::Subagents { items: vec![job(status)] }], cx);
                cx.notify();
            })
        });
    };
    tell(cx, AgentStatus::Running);
    assert!(report(cx, handle, &view).contains("rows [find the callers: Running \u{b7} explore, in the background]"));
    tell(cx, AgentStatus::Completed);
    assert!(report(cx, handle, &view).contains("rows [find the callers: Done \u{b7} explore, in the background]"), "the row follows the job");
}

#[gpui_kit::test]
fn typed_hotkeys_says_that_omps_keys_are_omps_own_and_where_they_are_and_only_closes(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = omp_thread(cx, "omp", &[]);
    forget_told();
    typed(cx, handle, &view, &crate::testkit::scratch::fresh("omp-info-keys"), "/hotkeys");
    let said = report(cx, handle, &view);
    assert!(said.starts_with("picker omp-hotkeys: Keys of omp | ready"), "{said}");
    assert!(said.contains("buttons [Close]"), "nothing to ask omp: {said}");
    assert!(said.contains("note \"omp's keys belong to its own composer, which this Thread does not use"), "{said}");
    // Mended to the NEW fact of build137 (t4), and said here on purpose: this Thread was not told how the window names the way to omp's own screen, so
    // it names the button, as every Thread did; where the window says the button is hidden (the calm head), the same line names the key or the palette's
    // line instead (`the_three_windows_say_where_omps_screen_is_by_the_way_the_window_names_it_now`, below).
    assert!(said.contains("To see them: omp's own screen: the Terminal icon at the top of the pane, then /hotkeys"), "{said}");
    assert!(said_so().is_empty(), "{:?}", said_so());
    press(cx, handle, "escape");
    assert!(is_shut(cx, handle, &view), "Escape closes it");
}

#[gpui_kit::test]
fn the_three_windows_say_where_omps_screen_is_by_the_way_the_window_names_it_now(cx: &mut TestAppContext) {
    // `Thread` -> `Terminal` is the Terminal icon at the head while the head draws it; the calm head hides it, and then the key of the switch is the
    // way, and the palette's line where the key is unbound too. A sentence that names an icon that is not there sends a person to look for it.
    for (way, here) in [
        (crate::chat_offer::ScreenWay::Button, "the Terminal icon at the top of the pane"),
        (crate::chat_offer::ScreenWay::Key("\u{2303}\u{2318}T"), "\u{2303}\u{2318}T"),
        (crate::chat_offer::ScreenWay::Palette, "Switch omp to Terminal, in the palette"),
    ] {
        let (_guard, handle, _terminal, view) = omp_thread(cx, "omp", &[]);
        cx.update(|cx| view.update(cx, |view, _| view.set_screen_way_source(std::rc::Rc::new(move |_| way))));
        let home = omp_home("way");
        for command in ["/hotkeys", "/usage", "/jobs"] {
            typed(cx, handle, &view, &home, command);
            let said = report(cx, handle, &view);
            // Mended to the new fact: the note of `/usage` says "its own screen" where the others say "omp's own screen", so what is read is the way that the line names (`here`) and the command after it.
            let told = if command == "/hotkeys" { format!("omp's own screen: {here}, then {command}") } else { format!("own screen ({here}, then {command})") };
            assert!(said.contains(&told), "{way:?} {command}: {said}");
            assert!(way == crate::chat_offer::ScreenWay::Button || !said.contains("icon"), "{way:?} {command}: no icon is named where it is hidden: {said}");
            press(cx, handle, "escape");
            assert!(is_shut(cx, handle, &view), "{command} is shut by Escape");
        }
    }
}

#[gpui_kit::test]
fn escape_closes_a_window_that_tells_and_the_same_command_shuts_one_that_is_open(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = omp_thread(cx, "omp", &[]);
    let home = omp_home("shut");
    typed(cx, handle, &view, &home, "/session");
    assert!(!is_shut(cx, handle, &view));
    press(cx, handle, "escape");
    assert!(is_shut(cx, handle, &view), "Escape closes it, with no search to clear first");
    typed(cx, handle, &view, &home, "/session");
    assert!(!is_shut(cx, handle, &view));
    typed(cx, handle, &view, &home, "/usage");
    assert!(is_shut(cx, handle, &view), "a command typed over an open window puts it away, as the lists do");
}
