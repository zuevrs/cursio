//! A new Terminal pane and the setting `terminal_command` (build104, t5): the doors that open a Terminal pane run the program of the setting with its
//! words; a text that cannot run is the login shell and one line (never a dead pane); a Thread, a split and a tab that another door opens never take
//! it; and what the program is looked for in is this Mac's, so a window on another computer has none. The window is GPUI's test platform; the pane is
//! a stand-in, as in the other window tests of the workspace.
use super::door_tests::quiet_workspace;
use super::popover_kit::window;
use super::*;
use crate::palette::Command;
use gpui_kit::{AnyWindowHandle, TestAppContext};
#[cfg(unix)]
use std::os::unix::fs::PermissionsExt;

/// An executable of the test's own, in a folder that has a space in its name.
#[cfg(unix)]
struct Standin {
    root: PathBuf,
}

#[cfg(unix)]
impl Standin {
    #[cfg(unix)]
    fn new(name: &str) -> Standin {
        let root = std::env::temp_dir().join(format!("cursio-terminal-program-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("My Programs")).unwrap();
        let program = root.join("My Programs/standin");
        std::fs::write(&program, "#!/bin/sh\nexit 0\n").unwrap();
        std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
        Standin { root }
    }

    fn program(&self) -> String {
        self.root.join("My Programs/standin").to_string_lossy().into_owned()
    }
}

#[cfg(unix)]
impl Drop for Standin {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

fn say(cx: &mut TestAppContext, workspace: &Entity<Workspace>, command: &str) {
    workspace.update(cx, |ws, cx| ws.apply_config(&Config { terminal_command: command.to_string(), ..Config::default() }, cx));
}

fn run(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, command: Command) {
    handle.update(cx, |_, window, cx| workspace.update(cx, |ws, cx| ws.run_command(command, window, cx))).expect("the window is open");
}

/// What the pane in front was asked to run: none for the login shell.
fn front(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> Option<Option<Vec<String>>> {
    workspace.read_with(cx, |ws, cx| {
        let id = ws.front_pane_for_test()?;
        Some(ws.panes.get(&id)?.terminal.read(cx).program.clone())
    })
}

fn notice(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> Option<String> {
    workspace.read_with(cx, |ws, _| ws.notice_text_for_test())
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_new_terminal_runs_the_program_of_the_setting_with_its_words_and_a_tilde_is_the_home_folder(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = window(cx, quiet_workspace);
    let standin = Standin::new("runs");
    say(cx, &workspace, &format!("'{}' -l \"two words\" ~/notes", standin.program()));
    run(cx, handle, &workspace, Command::NewTerminal);
    let home = crate::procinfo::home().expect("a home folder").to_string_lossy().into_owned();
    assert_eq!(
        front(cx, &workspace),
        Some(Some(vec![standin.program(), "-l".to_string(), "two words".to_string(), format!("{home}/notes")])),
        "the program and its words, as a shell would split them, with the home folder in place of the tilde"
    );
    assert_eq!(notice(cx, &workspace), None, "a text that runs says nothing");
}

#[gpui_kit::test]
fn with_nothing_or_only_spaces_in_the_setting_a_new_terminal_is_the_login_shell_and_says_nothing(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = window(cx, quiet_workspace);
    for text in ["", "   ", "\t \t"] {
        say(cx, &workspace, text);
        run(cx, handle, &workspace, Command::NewTerminal);
        assert_eq!(front(cx, &workspace), Some(None), "{text:?}");
        assert_eq!(notice(cx, &workspace), None, "{text:?}");
    }
}

#[gpui_kit::test]
fn a_text_that_cannot_run_is_the_login_shell_and_one_line_never_a_dead_pane(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = window(cx, quiet_workspace);
    for (text, said) in [
        ("/nonexistent/folder/prog -l", "Terminal command /nonexistent/folder/prog was not found, so your login shell started"),
        ("nosuchprogramanywhere", "Terminal command nosuchprogramanywhere was not found, so your login shell started"),
        ("/tmp", "Terminal command /tmp is not a program that can run, so your login shell started"),
        ("fish 'never closed", "The terminal command has a quote that is never closed, so your login shell started"),
        ("fish\n-l", "The terminal command has a character that cannot be typed, so your login shell started"),
    ] {
        say(cx, &workspace, text);
        let before = workspace.read_with(cx, |ws, _| ws.tabs.len());
        run(cx, handle, &workspace, Command::NewTerminal);
        assert_eq!(workspace.read_with(cx, |ws, _| ws.tabs.len()), before + 1, "a pane opened all the same: {text:?}");
        assert_eq!(front(cx, &workspace), Some(None), "the login shell: {text:?}");
        assert_eq!(notice(cx, &workspace).as_deref(), Some(said), "{text:?}");
    }
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_path_with_spaces_and_a_text_with_writing_of_every_kind_reach_the_pane_whole(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = window(cx, quiet_workspace);
    let standin = Standin::new("writing");
    let words = "\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467} \u{1f1e8}\u{1f1ed} cafe\u{301} \u{5e9}\u{5dc}\u{5d5}\u{5dd}";
    say(cx, &workspace, &format!("\"{}\" \"{words}\"", standin.program()));
    run(cx, handle, &workspace, Command::NewTerminal);
    assert_eq!(front(cx, &workspace), Some(Some(vec![standin.program(), words.to_string()])));
}

#[cfg(unix)]
#[gpui_kit::test]
fn only_the_doors_of_a_new_terminal_ask_a_split_and_a_plain_tab_are_the_login_shell_as_they_were(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = window(cx, quiet_workspace);
    let standin = Standin::new("only");
    // The path has a space in it, so it is quoted as a person would write it.
    say(cx, &workspace, &format!("'{}'", standin.program()));
    // The Terminal door.
    run(cx, handle, &workspace, Command::NewTerminal);
    assert_eq!(front(cx, &workspace), Some(Some(vec![standin.program()])));
    // A split of that pane is no new Terminal door: the pane it makes is the login shell. (A Thread is never made through this door at all.)
    let before: std::collections::HashSet<PaneId> = workspace.read_with(cx, |ws, _| ws.panes.keys().copied().collect());
    run(cx, handle, &workspace, Command::SplitRight);
    let made: Vec<Option<Vec<String>>> = workspace.read_with(cx, |ws, cx| {
        ws.panes.iter().filter(|(id, _)| !before.contains(id)).map(|(_, pane)| pane.terminal.read(cx).program.clone()).collect()
    });
    assert!(!made.is_empty() && made.iter().all(Option::is_none), "a split: {made:?}");
    // A tab that another door opens (`open_tab`, as a restore does) is the login shell too.
    handle.update(cx, |_, window, cx| workspace.update(cx, |ws, cx| ws.open_tab(None, None, window, cx))).unwrap();
    assert_eq!(front(cx, &workspace), Some(None), "a plain tab");
}

#[cfg(unix)]
#[gpui_kit::test]
fn the_plus_menu_and_new_tab_where_a_new_tab_is_a_terminal_come_to_the_same_door(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = window(cx, quiet_workspace);
    let standin = Standin::new("plus");
    workspace.update(cx, |ws, cx| {
        let text = format!("'{}'", standin.program());
        ws.apply_config(&Config { terminal_command: text, new_tab: Some(crate::config::NewTabOpens::Terminal), ..Config::default() }, cx)
    });
    handle.update(cx, |_, window, cx| workspace.update(cx, |ws, cx| ws.open_new_tab(window, cx))).unwrap();
    assert_eq!(front(cx, &workspace), Some(Some(vec![standin.program()])), "New Tab, which is a Terminal where `new_tab` says so");
}

#[cfg(unix)]
#[gpui_kit::test]
fn the_first_tab_of_a_window_that_opens_on_a_terminal_runs_the_program_too(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = window(cx, quiet_workspace);
    let standin = Standin::new("first");
    workspace.update(cx, |ws, cx| {
        let text = format!("'{}'", standin.program());
        ws.apply_config(&Config { terminal_command: text, new_tab: Some(crate::config::NewTabOpens::Terminal), ..Config::default() }, cx)
    });
    handle.update(cx, |_, window, cx| workspace.update(cx, |ws, cx| ws.open_first_tab(None, window, cx))).unwrap();
    assert_eq!(front(cx, &workspace), Some(Some(vec![standin.program()])), "the shell of `new_tab = terminal` is a new Terminal");
}

/// fix217 (b878): a Thread's agent is started the way the person's own shell starts a program. Its start line is typed into the LOGIN SHELL of its
/// pane (`wire::Spawn::input`), a shell that has read the person's startup files and so has their proxy, whether Cursio was opened from the Finder or a
/// terminal; it is never the program of `terminal_command`, which is given no startup file to read.
#[cfg(unix)]
#[gpui_kit::test]
fn a_thread_is_a_line_for_the_login_shell_and_never_the_program_of_the_setting(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = window(cx, quiet_workspace);
    let standin = Standin::new("thread");
    say(cx, &workspace, &format!("'{}'", standin.program()));
    let line = "cursio acp --name omp -- omp acp";
    let made = handle.update(cx, |_, window, cx| workspace.update(cx, |ws, cx| ws.spawn_pane(None, Some(line.to_string()), window, cx))).unwrap();
    let (program, said) = workspace.read_with(cx, |ws, cx| {
        let terminal = ws.panes.get(&made).expect("the pane that was made").terminal.read(cx);
        (terminal.program.clone(), terminal.chat_command().map(str::to_string))
    });
    assert_eq!(program, None, "a Thread runs in the login shell of its pane");
    assert!(said.as_deref().is_some_and(|said| said.starts_with("cursio acp")), "the line of the Thread is what is typed into that shell: {said:?}");
}
