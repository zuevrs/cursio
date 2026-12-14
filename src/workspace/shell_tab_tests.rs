//! The shells of a PC as ways to open a new tab (b2507), the palette's side: a row `New Tab: SHELL` for each, and a pick of one opens a Terminal tab that runs the shell as
//! `terminal_command` runs its program, while New Terminal stays what it was. A window on another computer has none. (The lines of the menu of the `+` are `shell_menu_tests.rs`.)
//! The window is GPUI's test platform and the pane a stand-in; the PC's shells are what the test says (`ShellsOnThisPc`), as files in a scratch folder of its own.
use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::window;
use super::shell_tab::ShellsOnThisPc;
use super::*;
use crate::os_shell::list::ListedShell;
use crate::palette::{Choice, Command, PaletteEvent};
use crate::testkit::scratch::Scratch;
use gpui_kit::{AnyWindowHandle, Entity, TestAppContext};

/// The four shells of a PC that has PowerShell 7 and Git, each a file in `root` (a pick looks for the file first).
pub(super) fn four(root: &Path) -> Vec<ListedShell> {
    let make = |name: &str, below: &[&str], file: &str, args: &[&str]| -> ListedShell {
        let mut dir = root.to_path_buf();
        dir.extend(below);
        std::fs::create_dir_all(&dir).expect("a folder for the shell");
        let program = dir.join(file);
        std::fs::write(&program, b"").expect("a file for the shell");
        ListedShell { name: name.to_string(), program, args: args.iter().map(|word| word.to_string()).collect(), default: false, distribution: None }
    };
    vec![
        make("PowerShell", &["PowerShell", "7"], "pwsh.exe", &[]),
        make("Windows PowerShell", &["WindowsPowerShell", "v1.0"], "powershell.exe", &[]),
        make("Command Prompt", &["System32"], "cmd.exe", &[]),
        make("Git Bash", &["Git", "bin"], "bash.exe", &["--login", "-i"]),
    ]
}

const FOUR: [&str; 4] = ["New Tab: PowerShell", "New Tab: Windows PowerShell", "New Tab: Command Prompt", "New Tab: Git Bash"];

/// The titles of the rows of the palette that open a shell, in the order the palette lists them.
fn rows(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> Vec<String> {
    cx.update(|cx| workspace.read(cx).palette_entries(cx))
        .into_iter()
        .filter(|entry| matches!(entry.choice, Choice::Shell(_)))
        .map(|entry| entry.title)
        .collect()
}

/// What the pane in front was asked to run: none for the login shell.
pub(super) fn front(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> Option<Option<Vec<String>>> {
    workspace.read_with(cx, |ws, cx| {
        let id = ws.front_pane_for_test()?;
        Some(ws.panes.get(&id)?.terminal.read(cx).program.clone())
    })
}

pub(super) fn tabs(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> usize {
    workspace.read_with(cx, |ws, _| ws.tabs.len())
}

/// A pick of `shell` in a palette that is open: what Return on its row does (any palette hears it as the window does).
fn pick(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, shell: &ListedShell) {
    handle.update(cx, |_, window, cx| workspace.update(cx, |ws, cx| ws.open_styles(window, cx))).expect("the window is open");
    cx.run_until_parked();
    let palette = workspace.read_with(cx, |ws, _| ws.palette.clone()).expect("a palette is open");
    palette.update(cx, |_, cx| cx.emit(PaletteEvent::Run { choice: Choice::Shell(shell.clone()), alternate: false, other: false }));
    cx.run_until_parked();
}

#[gpui_kit::test]
fn the_palette_has_a_row_new_tab_for_each_shell_of_the_pc_after_the_commands_and_none_where_the_pc_has_none(cx: &mut TestAppContext) {
    let root = Scratch::new("shell-tab-rows");
    root.create();
    let (_guard, _handle, workspace) = window(cx, quiet_workspace);
    assert_eq!(rows(cx, &workspace), Vec::<String>::new(), "a PC that has none lists none");
    let _on = ShellsOnThisPc::new(four(&root));
    assert_eq!(rows(cx, &workspace), FOUR, "one row for each, in the order of the list");
    let all = cx.update(|cx| workspace.read(cx).palette_entries(cx));
    let at = |is: &dyn Fn(&Choice) -> bool| all.iter().position(|entry| is(&entry.choice)).expect("a row");
    assert!(at(&|choice| matches!(choice, Choice::Shell(_))) > at(&|choice| *choice == Choice::Command(Command::NewTerminal)), "the shells stand after the commands, New Terminal among them");
    // A window on another computer starts its panes there: this PC's shells are no rows of its palette.
    workspace.update(cx, |ws, _| ws.machine = Some("far".to_string()));
    assert_eq!(rows(cx, &workspace), Vec::<String>::new());
}

#[gpui_kit::test]
fn a_pick_of_a_row_opens_a_tab_that_runs_the_shell_with_its_words_and_the_palette_goes(cx: &mut TestAppContext) {
    let root = Scratch::new("shell-tab-pick");
    root.create();
    let (_guard, handle, workspace) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[1], "shell-row", window, cx);
        ws
    });
    let shells = four(&root);
    let _on = ShellsOnThisPc::new(shells.clone());
    assert_eq!(front(cx, &workspace), Some(None), "the tab that is there is the login shell");
    for (shell, expected_tabs) in [(&shells[3], 2), (&shells[0], 3)] {
        pick(cx, handle, &workspace, shell);
        assert_eq!(tabs(cx, &workspace), expected_tabs, "a pick opens a tab: {}", shell.name);
        assert_eq!(front(cx, &workspace), Some(Some(shell.words())), "it runs the program and its words, as `terminal_command` does: {}", shell.name);
        assert!(workspace.read_with(cx, |ws, _| ws.palette.is_none()), "and the palette is put away");
    }
    assert_eq!(front(cx, &workspace).flatten().map(|words| words.len()), Some(1), "PowerShell is given no word");
    // A shell that is gone since the list was made is said, and no tab is made of it: never a dead pane.
    std::fs::remove_file(&shells[1].program).expect("the file is there to take away");
    pick(cx, handle, &workspace, &shells[1]);
    assert_eq!(tabs(cx, &workspace), 3, "no tab");
    let said = workspace.read_with(cx, |ws, _| ws.notice_text_for_test()).expect("one line says so");
    assert!(said.starts_with("Windows PowerShell was not found at ") && said.ends_with(", so no tab was opened"), "{said}");
}

#[gpui_kit::test]
fn new_terminal_is_the_login_shell_still_where_a_pc_has_shells_to_list(cx: &mut TestAppContext) {
    let root = Scratch::new("shell-tab-default");
    root.create();
    let (_guard, handle, workspace) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[1], "shell-default", window, cx);
        ws
    });
    let _on = ShellsOnThisPc::new(four(&root));
    handle.update(cx, |_, window, cx| workspace.update(cx, |ws, cx| ws.run_command(Command::NewTerminal, window, cx))).expect("the window is open");
    assert_eq!(tabs(cx, &workspace), 2);
    assert_eq!(front(cx, &workspace), Some(None), "the setting `terminal_command` is what New Terminal runs, and with none it is the login shell: no shell of the list is");
}

#[gpui_kit::test]
fn no_row_says_it_is_the_default_shell_where_terminal_command_names_what_a_new_terminal_runs(cx: &mut TestAppContext) {
    let root = Scratch::new("shell-tab-default-mark");
    root.create();
    let (_guard, _handle, workspace) = window(cx, quiet_workspace);
    let mut shells = four(&root);
    shells[1].default = true;
    let _on = ShellsOnThisPc::new(shells);
    let marked = |cx: &mut TestAppContext| -> Vec<String> { workspace.read_with(cx, |ws, _| ws.shells_here().into_iter().filter(|shell| shell.default).map(|shell| shell.name).collect()) };
    assert_eq!(marked(cx), ["Windows PowerShell"], "with the login shell as it is, the row that the finder marked says so");
    workspace.update(cx, |ws, _| ws.config.terminal_command = "nu --login".to_string());
    assert!(marked(cx).is_empty(), "a new Terminal runs the program that the person named, so no shell of the list is the one that a new tab starts with");
    workspace.update(cx, |ws, _| ws.config.terminal_command = "  ".to_string());
    assert_eq!(marked(cx), ["Windows PowerShell"], "a setting with nothing in it names nothing");
}
