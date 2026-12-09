//! Quick Look of the links on the screen, in a window of GPUI's test platform (b3544): Command-Y reads the screen of the Terminal in front and hands the files that are there to the
//! panel, a screen with no file shows nothing and says so in the pane's corner, and a pane whose program is the way to another computer has no files here. The panel itself is the
//! system's: a test's `show` keeps what it was given and starts no program.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::window;
use super::*;
use crate::quicklook;
use crate::testkit::scratch::Scratch;
use alacritty_terminal::vte::ansi::{Processor, StdSyncHandler};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, Entity, InputEvent as _, Modifiers, TestAppContext};

fn scene(cx: &mut TestAppContext) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>) {
    let (guard, handle, workspace) = window(cx, |window, cx| {
        crate::app::bind_keys(cx);
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[1], "main", window, cx);
        ws.active = 0;
        ws.focus_current(window, cx);
        ws
    });
    cx.update_window(handle, |_, window, cx| {
        window.activate_window();
        window.render_frame(cx);
    })
    .expect("the window is open");
    (guard, handle, workspace)
}

/// A folder with a few files in it.
fn folder(name: &str) -> (Scratch, std::path::PathBuf) {
    let scratch = Scratch::new(name);
    let root = crate::os_fs::canonical(scratch.create()).unwrap();
    std::fs::create_dir_all(root.join("out")).unwrap();
    std::fs::write(root.join("out/a.png"), "x").unwrap();
    std::fs::write(root.join("notes.md"), "x").unwrap();
    (scratch, root)
}

/// The pane in front runs in this folder (and is this program), and its screen shows this text.
fn screen(cx: &mut TestAppContext, workspace: &Entity<Workspace>, folder: &std::path::Path, program: Option<&str>, text: &str) {
    cx.update(|cx| {
        let terminal = workspace.read(cx).panes.get(&1).expect("the pane").terminal.clone();
        terminal.update(cx, |terminal, _| {
            terminal.cwd = Some(folder.to_path_buf());
            terminal.process = program.map(str::to_string);
            Processor::<StdSyncHandler>::new().advance(&mut *terminal.term.lock(), text.as_bytes());
        });
    });
}

fn press(cx: &mut TestAppContext, handle: AnyWindowHandle, key: &str) {
    cx.update_window(handle, |_, window, cx| window.press(key, cx)).expect("the window is open");
}

fn note(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> Option<(String, bool)> {
    cx.update(|cx| workspace.read(cx).panes.get(&1).and_then(|pane| pane.note.as_ref().map(|note| (note.text.clone(), note.bad))))
}

#[gpui_kit::test]
fn command_y_hands_the_files_that_the_screen_names_to_the_panel(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = scene(cx);
    let (_scratch, root) = folder("quicklook-key");
    screen(cx, &workspace, &root, None, "built out/a.png\r\nsee https://example.com/x.png and notes.md:3\r\nout/a.png again\r\n");
    quicklook::shown_in_test();

    press(cx, handle, "cmd-y");

    assert_eq!(quicklook::shown_in_test(), vec![vec![root.join("out/a.png"), root.join("notes.md")]], "the two files, in the order of the screen, each once");
    assert_eq!(note(cx, &workspace), None, "a panel is the answer, and the pane's corner says nothing");
}

#[gpui_kit::test]
fn a_screen_with_no_file_shows_nothing_and_says_so_in_the_corner_of_the_pane(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = scene(cx);
    let (_scratch, root) = folder("quicklook-none");
    quicklook::shown_in_test();

    screen(cx, &workspace, &root, None, "nothing here but words\r\nand out/gone.png that is not there\r\n");
    press(cx, handle, "cmd-y");
    assert!(quicklook::shown_in_test().is_empty(), "no file, no panel");
    let said = note(cx, &workspace).expect("the corner says why");
    assert!(!said.1, "it is no fault: {said:?}");

    // A screen that has only web addresses on it is told apart: they are the click's, and the line says that.
    cx.update(|cx| workspace.update(cx, |ws, _| ws.panes.get_mut(&1).expect("the pane").note = None));
    screen(cx, &workspace, &root, None, "\x1b[2J\x1b[Hsee https://example.com/pic.png\r\n");
    press(cx, handle, "cmd-y");
    assert!(quicklook::shown_in_test().is_empty(), "an address is not fetched for a look");
    let web = note(cx, &workspace).expect("the corner says why");
    assert_ne!(web.0, said.0, "the line for a screen of addresses is not the line for a screen of nothing");
}

#[gpui_kit::test]
fn a_pane_whose_program_is_the_way_to_another_computer_has_no_files_here(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = scene(cx);
    let (_scratch, root) = folder("quicklook-far");
    screen(cx, &workspace, &root, Some("ssh"), "out/a.png and notes.md\r\n");
    quicklook::shown_in_test();

    press(cx, handle, "cmd-y");

    assert!(quicklook::shown_in_test().is_empty(), "the paths on the screen are that computer's: a file of the same name here is not the one they mean");
    assert!(note(cx, &workspace).is_some(), "and the corner says so");
}

/// The middle of a cell of the pane's screen, in points of the window.
fn centre(cx: &mut TestAppContext, workspace: &Entity<Workspace>, row: usize, column: usize) -> gpui_kit::Point<gpui_kit::Pixels> {
    cx.update(|cx| {
        let geometry = workspace.read(cx).panes[&1].view.read(cx).geometry;
        gpui_kit::point(geometry.bounds.origin.x + geometry.cell.width * (column as f32 + 0.5), geometry.bounds.origin.y + geometry.cell.height * (row as f32 + 0.5))
    })
}

/// The pointer moves to a point of the window, as a mouse does.
fn point_at(cx: &mut TestAppContext, handle: AnyWindowHandle, at: gpui_kit::Point<gpui_kit::Pixels>) {
    cx.update_window(handle, |_, window, cx| {
        window.dispatch_event(gpui_kit::MouseMoveEvent { position: at, pressed_button: None, modifiers: Modifiers::none() }.to_platform_input(), cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
}

#[gpui_kit::test]
fn the_file_that_the_pointer_is_on_stands_first_among_the_files_of_the_screen(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = scene(cx);
    let (_scratch, root) = folder("quicklook-pointed");
    screen(cx, &workspace, &root, None, "built out/a.png\r\nsee notes.md ok\r\n");
    crate::testkit::steps::settle(cx, handle);
    quicklook::shown_in_test();

    // `see ` is four cells and `notes.md` the eight after it, so the sixth cell of the second row is inside the name and the fifteenth is `k` of `ok`.
    let at = centre(cx, &workspace, 1, 6);
    point_at(cx, handle, at);
    press(cx, handle, "cmd-y");
    assert_eq!(quicklook::shown_in_test(), vec![vec![root.join("notes.md"), root.join("out/a.png")]], "the file under the pointer first, then the others in the order of the screen");

    let at = centre(cx, &workspace, 1, 14);
    point_at(cx, handle, at);
    press(cx, handle, "cmd-y");
    assert_eq!(quicklook::shown_in_test(), vec![vec![root.join("out/a.png"), root.join("notes.md")]], "over plain text the key is as it was: the files in the order of the screen");
}

/// How the note of the pane stands (its mark), after the page of an address came as `got`, or did not.
fn level_after(cx: &mut TestAppContext, workspace: &Entity<Workspace>, got: crate::quicklook::fetch::Fetched) -> Option<plugins::Level> {
    cx.update(|cx| workspace.update(cx, |ws, cx| ws.quick_looked(got, 1, 0, cx)));
    cx.update(|cx| workspace.read(cx).panes.get(&1).and_then(|pane| pane.note.as_ref().map(PaneNote::level)))
}

#[gpui_kit::test]
fn a_page_that_did_not_come_is_a_fault_and_a_stop_that_was_asked_for_and_a_screen_with_nothing_to_see_are_only_told(cx: &mut TestAppContext) {
    use crate::quicklook::fetch::Fetched;
    let (_guard, handle, workspace) = scene(cx);
    for got in [Fetched::Refused(404), Fetched::TooBig, Fetched::TooSlow, Fetched::Failed] {
        assert_eq!(level_after(cx, &workspace, got), Some(plugins::Level::Warn), "a page that did not come is told as what could not be done, not as a success");
    }
    assert_eq!(level_after(cx, &workspace, Fetched::Stopped), Some(plugins::Level::Info), "the person stopped it: it is neither a success nor a fault, and a tick would say it worked");

    let (_scratch, root) = folder("quicklook-plain");
    quicklook::shown_in_test();
    cx.update(|cx| workspace.update(cx, |ws, _| ws.panes.get_mut(&1).expect("the pane").note = None));
    screen(cx, &workspace, &root, None, "nothing here but words\r\n");
    press(cx, handle, "cmd-y");
    let said = cx.update(|cx| workspace.read(cx).panes.get(&1).and_then(|pane| pane.note.as_ref().map(PaneNote::level)));
    assert_eq!(said, Some(plugins::Level::Info), "nothing to look at is told, with no tick");
}
