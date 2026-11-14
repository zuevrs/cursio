//! Two commands of the palette (b272): `Open scrollback in editor` (what the Terminal in front shows, with what has scrolled off above it,
//! as a text file opened in the chosen editor at its last line) and `Open the guide` (`guide.rs`). The file and the way to the editor are
//! tested on stand-in panes and a made-up editor (`editor::catching` takes the place of the process that would start); no editor is
//! started and none that the machine has is looked at in a way that changes what a test says.

use super::editor_door::{scrollback_file, scrollback_place, scrollback_place_within};
use super::popover_kit::window;
use super::*;
use crate::editor::{self, Editor, Found};
#[cfg(unix)]
use crate::editor::Which;
use crate::palette::{Choice, Command};
use alacritty_terminal::vte::ansi::{Processor, StdSyncHandler};
use gpui_kit::TestAppContext;
use std::ffi::OsString;
#[cfg(unix)]
use std::os::unix::fs::PermissionsExt as _;

/// Zed as a program that is not run: only what it is asked is looked at.
fn zed() -> [Found; 1] {
    [Found { editor: Editor::Zed, launcher: PathBuf::from("/usr/bin/true") }]
}

#[cfg(unix)]
fn mode(path: &Path) -> u32 {
    std::fs::metadata(path).expect("it is there").permissions().mode() & 0o777
}

#[cfg(unix)]
#[test]
fn the_scrollback_is_written_whole_for_the_person_alone_and_the_editor_is_sent_to_its_last_line() {
    let folder = crate::testkit::scratch::fresh("scrollback-door").join("made-by-the-door");
    let text = "first\nsecond\nthird\n";
    let place = scrollback_place(&folder, 7, text).expect("it is written").expect("there is something to open");
    assert_eq!(place.path, scrollback_file(&folder, 7));
    assert_eq!(place.line, Some(3), "the last line, where the newest output is");
    assert_eq!(place.there, None, "the text and the file are on this Mac, whatever computer the pane is on");
    assert_eq!(std::fs::read_to_string(&place.path).expect("it can be read"), text);
    assert_eq!(mode(&place.path), 0o600, "the file is for the person alone");
    assert_eq!(mode(&folder), 0o700, "so is the folder");
    // The editor is asked for that file at that line, in the form of its own: Zed's is `path:line`.
    let launch = editor::plan(Which::Chosen, Some("zed"), &zed(), &place).expect("the file is there, so there is a plan");
    assert_eq!(launch.args, [OsString::from(format!("{}:3", place.path.display()))]);
    // Again: the same file with the new text, and no other file beside it.
    let again = scrollback_place(&folder, 7, "more\n").expect("it is written").expect("something to open");
    assert_eq!((again.path.as_path(), again.line), (place.path.as_path(), Some(1)));
    assert_eq!(std::fs::read_to_string(&again.path).expect("it can be read"), "more\n");
    assert_eq!(std::fs::read_dir(&folder).expect("the folder is there").count(), 1, "one file");
    // Another pane has a file of its own.
    assert_ne!(scrollback_file(&folder, 8), scrollback_file(&folder, 7));
}

#[test]
fn nothing_is_written_when_there_is_nothing_to_open_and_a_folder_that_cannot_be_made_is_an_error() {
    let root = crate::testkit::scratch::fresh("scrollback-door-none");
    let folder = root.join("not-made");
    assert!(matches!(scrollback_place(&folder, 1, ""), Ok(None)), "no text, no file");
    assert!(!folder.exists(), "and no folder either");
    // A file where the folder is to be.
    let blocker = root.join("blocker");
    std::fs::write(&blocker, "x").expect("a file");
    assert!(scrollback_place(&blocker.join("inside"), 1, "text\n").is_err());
}

#[test]
fn the_files_of_scrollback_among_the_temporary_files_stay_within_a_cap_however_many_are_written() {
    // A Windows does not clear the temporary folder by itself and each run of Cursio writes files of its own name: three hundred come here in a blink, far faster than a week
    // of use brings them, to a folder that may hold ten files of a kilobyte.
    let folder = crate::testkit::scratch::fresh("scrollback-door-cap").join("made-by-the-door");
    let text = format!("{}\n", "x".repeat(999));
    let mut last = PathBuf::new();
    for pane in 0..300 {
        last = scrollback_place_within(&folder, pane, &text, 10_000).expect("it is written").expect("there is something to open").path;
    }
    let sizes: Vec<u64> = std::fs::read_dir(&folder).expect("the folder is there").map(|entry| entry.expect("an entry").metadata().expect("a size").len()).collect();
    assert!(sizes.iter().sum::<u64>() <= 10_000, "{} files of {} bytes are in a folder that may hold 10000", sizes.len(), sizes.iter().sum::<u64>());
    assert!(last.is_file(), "the file that was written last is the one that stays");
}

#[test]
fn the_two_commands_are_in_the_palette_once_in_its_words_with_no_key_and_are_found_by_the_words_people_type() {
    for (command, title, words) in [
        (Command::OpenScrollbackInEditor, "Open scrollback in editor", ["scrollback", "history", "output"]),
        (Command::OpenGuide, "Open the guide", ["guide", "help", "docs"]),
    ] {
        assert_eq!(Command::ALL.iter().filter(|listed| **listed == command).count(), 1, "{command:?}");
        assert_eq!(command.title(), title);
        assert_eq!(command.shortcut(), None, "{title}: no key is taken for it");
        for word in words {
            assert!(command.keywords().split(' ').any(|keyword| keyword == word), "{title} is found by {word:?}: {}", command.keywords());
        }
    }
}

/// What a program that began a conversation would have told: the pane shows a Thread.
fn conversation(pane: PaneId) -> [crate::chat::Event; 2] {
    [
        crate::chat::Event::Reset,
        crate::chat::Event::Hello { who: "Claude".into(), cwd: format!("/w/{pane}"), ready: true, session: Some(format!("scrollback-door-test-{pane}")) },
    ]
}

/// Makes the screen of the pane say these lines, as a program that printed them would have.
fn print(workspace: &Entity<Workspace>, pane: PaneId, bytes: &[u8], cx: &mut TestAppContext) {
    cx.update(|cx| {
        let terminal = workspace.read(cx).panes[&pane].terminal.clone();
        terminal.update(cx, |terminal, _| Processor::<StdSyncHandler>::new().advance(&mut *terminal.term.lock(), bytes));
    });
}

#[gpui_kit::test]
fn the_palette_offers_the_scrollback_of_a_terminal_in_front_and_never_of_a_thread_and_the_guide_always(cx: &mut TestAppContext) {
    // Mended: a named editor that is not installed is Auto's now, and a machine that has none lists no door, so the machine is told to have
    // Zed (it used to be enough to name one, and the row said it was not found).
    let _machine = editor::pretend_has(&[Editor::Zed]);
    let (_guard, handle, workspace) = window(cx, |window, cx| {
        let mut ws = super::door_tests::quiet_workspace(window, cx);
        ws.config.editor = Some("zed".to_string());
        super::door_tests::tab_of(&mut ws, &[41], "shell", window, cx);
        super::door_tests::tab_of(&mut ws, &[42], "thread", window, cx);
        ws.active = 0;
        ws
    });
    cx.update(|cx| {
        let terminal = workspace.read(cx).panes[&42].terminal.clone();
        terminal.update(cx, |terminal, cx| terminal.hears(&conversation(42), cx));
    });
    cx.run_until_parked();
    let listed = |cx: &mut TestAppContext, command: Command| -> bool {
        let entries = cx.update_window(handle, |_, _, cx| workspace.read(cx).palette_entries(cx)).expect("the window is open");
        entries.iter().any(|entry| entry.choice == Choice::Command(command))
    };
    assert!(cx.update(|cx| workspace.read(cx).panes[&42].shows_chat()), "the second tab's pane is a Thread");
    assert!(listed(cx, Command::OpenScrollbackInEditor), "a Terminal in front has a scrollback");
    assert!(listed(cx, Command::OpenGuide));
    cx.update(|cx| workspace.update(cx, |ws, _| ws.active = 1));
    assert!(!listed(cx, Command::OpenScrollbackInEditor), "a Thread in front has none");
    assert!(listed(cx, Command::OpenGuide), "the guide has no condition");
}

#[gpui_kit::test]
fn the_door_writes_what_the_terminal_shows_and_asks_the_editor_for_it_at_its_last_line(cx: &mut TestAppContext) {
    let (_guard, _handle, workspace) = window(cx, |window, cx| {
        let mut ws = super::door_tests::quiet_workspace(window, cx);
        ws.config.editor = Some("zed".to_string());
        super::door_tests::tab_of(&mut ws, &[43], "shell", window, cx);
        ws
    });
    let folder = crate::testkit::scratch::fresh("scrollback-door-window").join("out");
    let run = |cx: &mut TestAppContext| {
        let found = zed();
        editor::catching(|| cx.update(|cx| workspace.update(cx, |ws, cx| ws.open_scrollback_in_editor(&found, &folder, cx)))).1
    };
    // A screen with nothing on it: nothing is written and nothing is started.
    assert!(run(cx).is_empty());
    assert!(!folder.exists(), "no text, no file");
    // Three lines on it.
    print(&workspace, 43, b"alpha\r\nbeta\r\ngamma\r\n", cx);
    let started = run(cx);
    let file = scrollback_file(&folder, 43);
    assert_eq!(std::fs::read_to_string(&file).expect("the scrollback is written"), "alpha\nbeta\ngamma\n");
    assert_eq!(started, vec![(PathBuf::from("/usr/bin/true"), vec![OsString::from(format!("{}:3", file.display()))])], "Zed is asked once, for that file at its last line");
}

#[gpui_kit::test]
fn the_door_of_a_thread_writes_nothing_and_starts_nothing(cx: &mut TestAppContext) {
    let (_guard, _handle, workspace) = window(cx, |window, cx| {
        let mut ws = super::door_tests::quiet_workspace(window, cx);
        ws.config.editor = Some("zed".to_string());
        super::door_tests::tab_of(&mut ws, &[44], "thread", window, cx);
        ws
    });
    cx.update(|cx| {
        let terminal = workspace.read(cx).panes[&44].terminal.clone();
        terminal.update(cx, |terminal, cx| terminal.hears(&conversation(44), cx));
    });
    cx.run_until_parked();
    print(&workspace, 44, b"the screen under the Thread\r\n", cx);
    let folder = crate::testkit::scratch::fresh("scrollback-door-thread").join("out");
    let found = zed();
    let (_, started) = editor::catching(|| cx.update(|cx| workspace.update(cx, |ws, cx| ws.open_scrollback_in_editor(&found, &folder, cx))));
    assert!(started.is_empty(), "no editor is started for a Thread: {started:?}");
    assert!(!folder.exists(), "and nothing is written");
}
