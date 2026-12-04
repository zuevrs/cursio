//! `tab_title` (build116 t7): what a pane and its tab are called while a program sets a title of its own. `shell` (the usual) is the title that the
//! program set, as it has always been; `generated` is the running program and its folder, and the title is not looked at. What the title is, once it is
//! looked at, is `term_hostile_title_tests`: the same cleaning and the same cut by graphemes, before the setting is asked.

use super::*;
use crate::config::TabTitle;
use crate::theme::{Appearance, Theme};
use crate::wire::PaneInfo;
use crate::testkit::wire::pane_info_for_test;
use gpui_kit::{AppContext as _, Entity, TestAppContext};

fn attached_pane(id: u32, cx: &mut TestAppContext) -> (Session, Entity<Terminal>) {
    let session = Session::connect(false).expect("a server inside the test");
    session.close();
    let info = PaneInfo { scrollback: 100, ..pane_info_for_test(id) };
    let palette = Theme::new(Appearance::Dark).term;
    let terminal = cx.update(|cx| cx.new(|cx| Terminal::attach(&session, &info, palette, cx)));
    session.unregister(id);
    (session, terminal)
}

/// The pane is told that its program set this title, and what is running in it and where, and says what it would be called under `how`.
fn called(terminal: &Entity<Terminal>, title: Option<&str>, program: &str, how: TabTitle, cx: &mut TestAppContext) -> String {
    cx.update(|cx| {
        terminal.update(cx, |t, cx| {
            let event = match title {
                Some(title) => PtyEvent::Title(title.to_string()),
                None => PtyEvent::ResetTitle,
            };
            t.handle_events(vec![Incoming::Pty(event)], cx);
            t.process = Some(program.to_string());
            t.cwd = Some(std::path::PathBuf::from("/tmp/billing-service"));
            t.tab_title = how;
        });
        terminal.read(cx).heading()
    })
}

#[gpui_kit::test]
fn a_pane_goes_by_the_title_its_program_set_unless_the_generated_name_is_asked_for(cx: &mut TestAppContext) {
    let (_session, terminal) = attached_pane(61, cx);
    assert_eq!(cx.update(|cx| terminal.read(cx).tab_title), TabTitle::Shell, "a pane is made going by the program's title, as it always was");
    let title = Some("\u{2733} Fix the login form");
    assert_eq!(called(&terminal, title, "claude", TabTitle::Shell, cx), "\u{2733} Fix the login form");
    assert_eq!(called(&terminal, title, "claude", TabTitle::Generated, cx), "claude", "the running program, and the title is not looked at");
    assert_eq!(called(&terminal, title, "zsh", TabTitle::Generated, cx), "billing-service", "a shell is called by the folder it is in");
    assert_eq!(called(&terminal, title, "zsh", TabTitle::Shell, cx), "\u{2733} Fix the login form", "and back, with no restart");
}

#[gpui_kit::test]
fn with_no_title_set_the_two_choices_call_a_pane_the_same_and_a_title_taken_away_is_the_generated_name(cx: &mut TestAppContext) {
    let (_session, terminal) = attached_pane(62, cx);
    let shell = called(&terminal, None, "ssh", TabTitle::Shell, cx);
    let generated = called(&terminal, None, "ssh", TabTitle::Generated, cx);
    assert_eq!((shell.as_str(), generated.as_str()), ("ssh", "ssh"));
    // A title that is set and then taken away (`OSC 0` with nothing, or a reset) leaves the generated name under both.
    called(&terminal, Some("remote: web-3"), "ssh", TabTitle::Shell, cx);
    assert_eq!(called(&terminal, None, "ssh", TabTitle::Shell, cx), "ssh");
}

#[gpui_kit::test]
fn a_hostile_title_is_cleaned_and_cut_whole_under_shell_and_never_shown_under_generated(cx: &mut TestAppContext) {
    let (_session, terminal) = attached_pane(63, cx);
    let family = "\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}";
    let cases: Vec<String> = vec![
        "build\nrm -rf /".into(),
        "\u{202e}gpj.txt".into(),
        "a\u{2028}b".into(),
        "\u{5e9}\u{5dc}\u{5d5}\u{5dd}".into(),
        format!("{}{family}", "a".repeat(crate::tabs::MAX_TITLE - 1)),
        "x".repeat(1 << 20),
    ];
    for title in &cases {
        let shown = called(&terminal, Some(title), "vim", TabTitle::Shell, cx);
        assert!(!shown.chars().any(char::is_control), "{title:.20?}: {shown:?}");
        assert!(shown.chars().count() <= crate::tabs::MAX_TITLE, "{title:.20?}: {} letters", shown.chars().count());
        assert!(!shown.chars().any(|ch| matches!(ch, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')), "{title:.20?}: {shown:?}");
        // A family of three is cut whole or left out, never in the middle.
        assert!(!shown.ends_with('\u{200d}'), "{title:.20?}: the cut is in the middle of a family: {shown:?}");
        let generated = called(&terminal, Some(title), "vim", TabTitle::Generated, cx);
        assert_eq!(generated, "vim", "{title:.20?}: the title is not looked at");
    }
}

#[gpui_kit::test]
fn the_path_of_the_shell_that_a_windows_console_says_as_its_title_is_no_title_and_the_pane_goes_by_its_folder(cx: &mut TestAppContext) {
    let (_session, terminal) = attached_pane(64, cx);
    // What the console of a pane on Windows says before its program says a title of its own: the program's path, as the tab and the head of the pane
    // were called by it (`C:\windows\System32\Win...`), where a Mac's zsh says nothing and the pane goes by its folder.
    // Mended in r235 to the new fact (`l4`, `9a498c1a`): Windows keeps the path and calls the pane by the name that people know its program by (`os_shell::profile`,
    // which the test below tries), and by its folder where they know it by none; the other systems drop the title and go by the folder.
    for (path, known_by) in [
        (r"C:\windows\System32\WindowsPowerShell\v1.0\powershell.exe", "Windows PowerShell"),
        (r"C:\Program Files\PowerShell\7\pwsh.exe", "PowerShell"),
        (r"C:\WINDOWS\system32\CMD.EXE", "Command Prompt"),
        (r"c:/windows/system32/cmd.exe", "Command Prompt"),
        (r"\\server\share\tools\sh.exe", "billing-service"),
    ] {
        let called_by = if cfg!(windows) { known_by } else { "billing-service" };
        assert_eq!(called(&terminal, Some(path), "zsh", TabTitle::Shell, cx), called_by, "{path} is the shell itself, not what the pane is called");
    }
    // A title that says more than a program's path, a folder, a name of a program and a path of a file are titles, as they were.
    for title in [
        r"C:\windows\system32\cmd.exe - npm run dev",
        r"C:\work\billing-service",
        "powershell.exe",
        r"C:\work\notes.txt",
        r"C:\work\.exe",
        "/usr/bin/vim.exe",
    ] {
        assert_eq!(called(&terminal, Some(title), "zsh", TabTitle::Shell, cx), title, "{title} is a title");
    }
    // And a program's own title that comes after the path is the pane's name.
    called(&terminal, Some(r"C:\windows\System32\WindowsPowerShell\v1.0\powershell.exe"), "zsh", TabTitle::Shell, cx);
    assert_eq!(called(&terminal, Some("billing-service: tests"), "zsh", TabTitle::Shell, cx), "billing-service: tests");
}
/// On Windows the console says the path of a program for its title until the program says a word of its own: a pane that has only that is called
/// by the name that people know the program by (`os_shell::profile`), which is what the tab, the head, the title of the window and `describe` read.
#[cfg(windows)]
#[gpui_kit::test]
fn a_pane_that_has_only_the_path_of_its_program_for_a_title_is_called_by_the_name_people_know_it_by(cx: &mut TestAppContext) {
    let (_session, terminal) = attached_pane(64, cx);
    let powershell = r"C:\windows\System32\WindowsPowerShell\v1.0\powershell.exe";
    assert_eq!(called(&terminal, Some(powershell), "powershell", TabTitle::Shell, cx), "Windows PowerShell");
    assert_eq!(called(&terminal, Some(r"C:\Windows\System32\cmd.exe"), "cmd", TabTitle::Shell, cx), "Command Prompt");
    assert_eq!(called(&terminal, Some(r"C:\Program Files\Git\bin\bash.exe"), "bash", TabTitle::Shell, cx), "Git Bash");
    // The path is what resting on the name shows, for as long as it is the title and the name is the program's.
    assert_eq!(cx.update(|cx| terminal.read(cx).program_path().map(str::to_string)).as_deref(), Some(r"C:\Program Files\Git\bin\bash.exe"));
    // What runs in the shell is what the pane is called by; what a program set is what it goes by.
    assert_eq!(called(&terminal, Some(powershell), "node", TabTitle::Shell, cx), "node");
    assert_eq!(called(&terminal, Some("vim README.md"), "powershell", TabTitle::Shell, cx), "vim README.md");
    assert_eq!(cx.update(|cx| terminal.read(cx).program_path().map(str::to_string)), None, "words are no path");
    // A program that has no name of its own for people is called by its folder, as on any system, and under `generated` no title is looked at.
    assert_eq!(called(&terminal, Some(r"C:\tools\mytool.exe"), "powershell", TabTitle::Shell, cx), "billing-service");
    assert_eq!(called(&terminal, Some(powershell), "powershell", TabTitle::Generated, cx), "billing-service");
    assert_eq!(cx.update(|cx| terminal.read(cx).program_path().map(str::to_string)), None, "the title is not looked at under generated");
}