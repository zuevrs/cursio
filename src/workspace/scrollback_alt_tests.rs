//! The scrollback file of a pane that a program has the whole screen of (b323). The text of a pane is read from the grid that is up, and
//! the alternate screen of an editor or of an agent's own interface has no history: the file holds that screen and not the shell's lines
//! behind it. Taking those from the screen behind is not offered by the terminal library (it keeps them private), so the door says it
//! once the editor is asked, and says nothing where the pane is on its main screen, as before.

use super::editor_door::{OWN_SCREEN_NOTE, scrollback_file};
use super::popover_kit::window;
use super::*;
use crate::editor::{self, Editor, Found};
use alacritty_terminal::vte::ansi::{Processor, StdSyncHandler};
use gpui_kit::TestAppContext;
use std::cell::RefCell;
use std::rc::Rc;

/// What the window said to nobody in particular (`Tell`) while a test ran.
type Told = Rc<RefCell<Vec<String>>>;

/// Zed as a program that is not run: only what it is asked is looked at.
fn zed() -> [Found; 1] {
    [Found { editor: Editor::Zed, launcher: PathBuf::from("/usr/bin/true") }]
}

/// Makes the pane's screen take these bytes, as a program that printed them would have.
fn print(workspace: &Entity<Workspace>, pane: PaneId, bytes: &[u8], cx: &mut TestAppContext) {
    cx.update(|cx| {
        let terminal = workspace.read(cx).panes[&pane].terminal.clone();
        terminal.update(cx, |terminal, _| Processor::<StdSyncHandler>::new().advance(&mut *terminal.term.lock(), bytes));
    });
}

/// A window with one Terminal in front, a made-up editor and the note collector.
fn scene(cx: &mut TestAppContext, pane: PaneId) -> (crate::probe::WindowGuard, Entity<Workspace>, Told) {
    let (guard, _handle, workspace) = window(cx, move |window, cx| {
        let mut ws = super::door_tests::quiet_workspace(window, cx);
        ws.config.editor = Some("zed".to_string());
        super::door_tests::tab_of(&mut ws, &[pane], "shell", window, cx);
        ws
    });
    let told: Told = Rc::default();
    let log = told.clone();
    cx.update(|cx| {
        cx.subscribe(&workspace, move |_, event: &WorkspaceEvent, _| {
            if let WorkspaceEvent::Tell(words) = event {
                log.borrow_mut().push(words.clone());
            }
        })
        .detach();
    });
    (guard, workspace, told)
}

/// The door is pressed once: the folder it writes into, the file it wrote and what the editor was started with.
fn press(cx: &mut TestAppContext, workspace: &Entity<Workspace>, folder: &Path) -> usize {
    let found = zed();
    editor::catching(|| cx.update(|cx| workspace.update(cx, |ws, cx| ws.open_scrollback_in_editor(&found, folder, cx)))).1.len()
}

#[gpui_kit::test]
fn a_pane_on_a_program_s_own_screen_has_a_file_of_that_screen_and_says_so_once_the_editor_is_asked(cx: &mut TestAppContext) {
    let (_guard, workspace, told) = scene(cx, 61);
    let folder = crate::testkit::scratch::fresh("scrollback-alt").join("out");
    let file = scrollback_file(&folder, 61);

    // On its main screen the pane has its history, and the door is as it was: the editor is asked and nothing is said.
    print(&workspace, 61, b"one\r\ntwo\r\n", cx);
    assert_eq!(press(cx, &workspace, &folder), 1, "the editor is asked");
    assert_eq!(std::fs::read_to_string(&file).expect("the scrollback is written"), "one\ntwo\n");
    assert!(told.borrow().is_empty(), "nothing to say on the main screen: {:?}", told.borrow());

    // A program takes the whole screen (1049 is the alternate one, as vim and the agents' own interfaces ask for it).
    print(&workspace, 61, b"\x1b[?1049h\x1b[2J\x1b[Hinside the program\r\n", cx);
    assert_eq!(press(cx, &workspace, &folder), 1, "the editor is asked again");
    let text = std::fs::read_to_string(&file).expect("the file is written again");
    assert!(text.contains("inside the program"), "the file has the screen: {text:?}");
    assert!(!text.contains("one") && !text.contains("two"), "and not the shell's lines that are behind it: {text:?}");
    assert_eq!(told.borrow().as_slice(), [OWN_SCREEN_NOTE.to_string()], "the person is told that the file is that screen and no more");

    // The program ends and the main screen is back with its lines: the file has them again, and nothing more is said.
    print(&workspace, 61, b"\x1b[?1049l", cx);
    assert_eq!(press(cx, &workspace, &folder), 1);
    let text = std::fs::read_to_string(&file).expect("the file is written a third time");
    assert!(text.contains("one") && text.contains("two") && !text.contains("inside the program"), "{text:?}");
    assert_eq!(told.borrow().len(), 1, "the note was said once, for the one press on the program's screen: {:?}", told.borrow());
}

#[gpui_kit::test]
fn the_note_is_not_said_where_the_editor_itself_could_not_be_asked(cx: &mut TestAppContext) {
    let (_guard, workspace, told) = scene(cx, 62);
    let folder = crate::testkit::scratch::fresh("scrollback-alt-none").join("out");
    print(&workspace, 62, b"\x1b[?1049h\x1b[2J\x1b[Hscreen\r\n", cx);
    // No editor is found: what `editor::go` says stands alone, and the note about the screen is not put after it.
    let none: [Found; 0] = [];
    let (_, started) = editor::catching(|| cx.update(|cx| workspace.update(cx, |ws, cx| ws.open_scrollback_in_editor(&none, &folder, cx))));
    assert!(started.is_empty(), "nothing is started: {started:?}");
    let told = told.borrow();
    assert_eq!(told.len(), 1, "one line is said: {told:?}");
    assert_ne!(told[0], OWN_SCREEN_NOTE, "and it is the editor's: {told:?}");
}

#[test]
fn the_note_is_short_enough_for_the_one_line_of_the_window() {
    // The window's line is one line cut at its end (640 points of 12-point words at most), and a first wording of 124 characters lost its
    // last words in a picture at 1000 points: a note that is told there is read whole only when it is short.
    let length = OWN_SCREEN_NOTE.chars().count();
    assert!(length <= 90, "{length} characters: {OWN_SCREEN_NOTE:?}");
}
