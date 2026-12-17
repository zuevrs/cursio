//! The files that a Thread's answer names, as chips, when the pane of the Thread closes. A Thread writes down the folder that it looks in for them under its own number in the app
//! (`file_chip::keep_root`), draws each as a box that holds a press on the file and the menu of the right button, and opens that menu over itself where one is pressed. None of it may
//! outlive the Thread, and a press that the window still holds for a chip of the frame it drew before the close must find no Thread and leave none held. The Thread that stands beside it
//! and names the same file keeps its own. A window that closes with its Threads and the menu of a chip open lets go of all of it the same way, and leaves the other window of the app as it was.
//! The panes are stand-ins on GPUI's test platform, as in `closed_pane_lets_go_tests` (nothing is spawned and no window of the system opens); the folders
//! and the files are of this run's own, and they are not held open afterwards: a system that refuses to take away what is open (Windows) would refuse the folder of a Thread that was closed.

use super::closed_pane_lets_go_tests::{Made, made_by, the_keyboard_goes_to_the_palette_and_back, watch};
use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::{arrived, drawn, spots, window};
use super::*;
use crate::chat::{Event, How};
use crate::testkit::steps::{clipboard, settle, settle_clock, with};
use gpui_kit::{AnyWindowHandle, AppContext as _, MouseButton, TestAppContext, WeakEntity};
use std::cell::RefCell;
use std::path::{Path, PathBuf};

type Scene = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

/// The Threads of these tests, and the stand-in shell that stays in a tab of its own, so that closing the tab of a Thread is closing a tab and not the window's last.
const FIRST: PaneId = 7461;
const SECOND: PaneId = 7462;
const SHELL: PaneId = 7469;

/// The Thread, and the stand-in shell beside it, of a second window that stays open while the first one closes.
const BESIDE: PaneId = 7463;
const BESIDE_SHELL: PaneId = 7479;

/// What an agent says that names two files of the folder in code, and one that is not there.
const NAMES_FILES: &str = "It is in `src/lib.rs:1-2`, next to `README.md`, and `missing.rs` is not there.";

/// What an agent says that names no file: a field and a command are code, and no chip.
const NAMES_NONE: &str = "`self.value` is a field, and `cargo build` makes it.";

/// The chips that `NAMES_FILES` makes in a folder that has the two files, as the window names them.
const CHIPS: [&str; 2] = ["chat-file-chip-README.md", "chat-file-chip-lib.rs"];

/// A folder of this run's own with the two files in it that an answer can name.
fn project(name: &str) -> PathBuf {
    let folder = crate::testkit::scratch::fresh_project(name);
    std::fs::create_dir_all(folder.join("src")).unwrap();
    std::fs::write(folder.join("src").join("lib.rs"), "pub fn offer_me() {\n}\n").unwrap();
    std::fs::write(folder.join("README.md"), "hello").unwrap();
    folder
}

/// Takes the folder away as a person's file manager does, with its files: a system that refuses to take away what is open (Windows) says so, and a program of the system that looks at a file that was
/// just written (a scanner) holds it for a moment, so the folder is asked for a few times in ten seconds (more on a machine that is slow: `testkit::slack`) before it is said that something holds it.
fn taken_away(folder: &Path) -> std::io::Result<()> {
    let mut last = Ok(());
    for _ in 0..100 * crate::testkit::slack() as usize {
        match std::fs::remove_dir_all(folder) {
            Ok(()) => return Ok(()),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
            Err(error) => last = Err(error),
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    last
}

/// What the program in a pane tells: a Thread that stands in `folder`, was asked a question and answered it with `said`.
fn told_in(folder: &Path, pane: PaneId, said: &str) -> Vec<Event> {
    vec![
        Event::Reset,
        Event::Hello { who: "Claude Code".into(), cwd: folder.to_string_lossy().into_owned(), ready: true, session: Some(format!("chips-{pane}")) },
        Event::User { text: "Where is the code".into(), queued: false, files: Vec::new() },
        Event::Said { text: said.into(), fresh: true },
        Event::Done { how: How::Fine, words: "Done".into(), secs: 2 },
    ]
}

/// The program of `pane` tells its Thread and the window takes it up: the pane stands in `folder`, as the pane of a Thread does.
fn tell_thread(ws: &mut Workspace, pane: PaneId, folder: &Path, said: &str, window: &mut Window, cx: &mut Context<Workspace>) {
    ws.panes[&pane].terminal.update(cx, |terminal, cx| {
        terminal.cwd = Some(folder.to_path_buf());
        terminal.hears(&told_in(folder, pane, said), cx);
    });
    ws.chat_changed(pane, window, cx);
}

/// The window draws a few frames: the first lay the Thread out and bring its rows into their places.
fn look(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    for _ in 0..3 {
        settle(cx, handle);
    }
}

/// A window with a tab of the Threads `threads` side by side, each in `folder` and each with `said`, and a tab of a shell after it; drawn.
fn open_saying(cx: &mut TestAppContext, threads: &[PaneId], folder: &Path, said: &'static str) -> Scene {
    let (threads, folder) = (threads.to_vec(), folder.to_path_buf());
    let (guard, handle, workspace) = window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &threads, "threads", window, cx);
        tab_of(&mut ws, &[SHELL], "shell", window, cx);
        ws.active = 0;
        for pane in &threads {
            tell_thread(&mut ws, *pane, &folder, said, window, cx);
        }
        ws
    });
    look(cx, handle);
    (guard, handle, workspace)
}

/// `open_saying` where the Threads name two files of the folder.
fn open(cx: &mut TestAppContext, threads: &[PaneId], folder: &Path) -> Scene {
    open_saying(cx, threads, folder, NAMES_FILES)
}

/// The names of the chips of files that the window draws.
fn chips(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Vec<String> {
    drawn(cx, handle, "chat-file-chip-")
}

/// Where the chip `name` stands once what rises into its place has risen: its left edge, its top, its width and its height.
fn chip_at(cx: &mut TestAppContext, handle: AnyWindowHandle, name: &str) -> [f32; 4] {
    arrived(cx, handle, "chat-file-chip-");
    spots(cx, handle, "chat-file-chip-").get(name).copied().unwrap_or_else(|| panic!("{name} is not drawn"))
}

/// A press of `button` on the middle of the box `at`, as a hand makes it: the pointer comes there, goes down and comes up. No frame is drawn after it, so what it did is not shown yet.
fn press(cx: &mut TestAppContext, handle: AnyWindowHandle, at: [f32; 4], button: MouseButton) {
    let [x, y, width, height] = at;
    let position = gpui_kit::point(gpui_kit::px(x + width / 2.0), gpui_kit::px(y + height / 2.0));
    cx.update_window(handle, |_, window, cx| {
        let moved = gpui_kit::MouseMoveEvent { position, pressed_button: None, modifiers: gpui_kit::Modifiers::none() };
        window.dispatch_event(gpui_kit::PlatformInput::MouseMove(moved), cx);
        let down = gpui_kit::MouseDownEvent { button, position, modifiers: gpui_kit::Modifiers::none(), click_count: 1, first_mouse: false };
        window.dispatch_event(gpui_kit::PlatformInput::MouseDown(down), cx);
        let up = gpui_kit::MouseUpEvent { button, position, modifiers: gpui_kit::Modifiers::none(), click_count: 1 };
        window.dispatch_event(gpui_kit::PlatformInput::MouseUp(up), cx);
    })
    .expect("the window is open");
}

/// The right button on the chip `name`, and the frames that show the menu it opens.
fn open_the_menu_of(cx: &mut TestAppContext, handle: AnyWindowHandle, name: &str) {
    let at = chip_at(cx, handle, name);
    press(cx, handle, at, MouseButton::Right);
    settle(cx, handle);
    arrived(cx, handle, "chat-file-menu");
}

/// The names of the lines of the menu of a chip that the window draws.
fn menu_lines(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Vec<String> {
    drawn(cx, handle, "chat-file-menu-")
}

/// The names of what `made` lists that is still alive.
fn left_alive(made: Made) -> Vec<&'static str> {
    made.into_iter().filter(|(_, alive)| alive()).map(|(name, _)| name).collect()
}

/// The frames that follow a close: what waited on a frame or on a short timer has had its turn, and the keyboard has gone to the palette and back (the window keeps the field that last had it).
fn after_the_close(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>) {
    for _ in 0..4 {
        settle(cx, handle);
    }
    the_keyboard_goes_to_the_palette_and_back(cx, handle, workspace);
}

/// The menus of the component library that are made from now on, each as a weak handle: the menu of a chip is one that the Thread opens over itself (`ChatView::open_small_menu`) and keeps to itself, so
/// the window is asked to say it when it is made.
fn menus_made(cx: &mut TestAppContext) -> Rc<RefCell<Vec<WeakEntity<PopupMenu>>>> {
    let made = Rc::new(RefCell::new(Vec::new()));
    let seen = made.clone();
    cx.update(|cx| {
        cx.observe_new(move |_: &mut PopupMenu, _: Option<&mut Window>, cx: &mut Context<PopupMenu>| seen.borrow_mut().push(cx.weak_entity())).detach();
    });
    made
}

/// The menus that `menus_made` has seen, added to what `made` lists.
fn watch_menus(made: &mut Made, menus: &RefCell<Vec<WeakEntity<PopupMenu>>>) {
    assert!(!menus.borrow().is_empty(), "the window made the menu of the chip");
    for menu in menus.borrow().iter().cloned() {
        made.push(("the menu that was open", Box::new(move || menu.upgrade().is_some())));
    }
}

/// The window is closed as the red button of its title bar closes it, the handle that the test kept on the window's model is let go of, and the clock goes on for a while.
///
/// GPUI keeps what an entity owns until the app next flushes its effects after the last handle to the entity went. The window's own handle goes with the window; the one that the test keeps is the last,
/// and it goes outside every update of the app. A window that is closed has nothing left that would update the app (no timer, no frame), so no flush comes by itself: the model of the window reads as
/// gone and each pane in it as still held. So each tick of the clock is followed by an update, which is that flush, as it is where `closed_pane_lets_go_tests` closes a window. An open menu has no part
/// in it (`a_window_that_closes_with_two_threads_and_no_menu_open_lets_go_of_them_and_their_folders`).
fn the_window_closes(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: Entity<Workspace>) {
    cx.update_window(handle, |_, window, _| window.remove_window()).expect("the window is open");
    drop(workspace);
    for _ in 0..8 {
        settle_clock(cx);
        cx.update(|_| ());
    }
}

/// A Thread whose answer names files has its chips, and its menu opens over the one that is pressed with the right button. The pane closes with that menu open: the Thread, its field, the menu
/// that it opened and the folder it wrote down are all let go of, and the frame that follows draws no chip and no menu.
#[gpui_kit::test]
fn a_thread_with_file_chips_and_the_menu_of_one_open_that_is_closed_lets_go_of_what_it_made(cx: &mut TestAppContext) {
    let folder = project("chips-menu");
    let (_guard, handle, workspace) = open(cx, &[FIRST], &folder);
    assert_eq!(chips(cx, handle), CHIPS, "the two files that are there are chips, and the one that is not is code");
    assert_eq!(crate::chat_ui::file_folders_kept(), 1, "the frame of the Thread wrote down its folder");
    open_the_menu_of(cx, handle, "chat-file-chip-lib.rs");
    assert_eq!(menu_lines(cx, handle), ["chat-file-menu-add", "chat-file-menu-copy", "chat-file-menu-open"], "the right button on a chip opens the menu of its file");
    let made = made_by(cx, &workspace, FIRST);
    with(cx, handle, &workspace, |ws, window, cx| ws.request_close_pane(FIRST, false, window, cx));
    after_the_close(cx, handle, &workspace);
    let alive = left_alive(made);
    assert!(alive.is_empty(), "a Thread with chips and an open menu that was closed still holds: {alive:?}");
    assert_eq!(crate::chat_ui::file_folders_kept(), 0, "the folder of the Thread that was closed is not kept");
    assert!(drawn(cx, handle, "chat-file-").is_empty(), "no chip and no menu of the closed Thread is drawn: {:?}", drawn(cx, handle, "chat-file-"));
}

/// The pane closes and the window has not drawn since: the frame that is on its screen still has the chip and the presses of it. A press on it finds no Thread (what the chip holds of the Thread is
/// a weak handle), opens no menu and keeps nothing of the Thread alive.
#[gpui_kit::test]
fn a_press_that_reaches_a_chip_of_the_frame_before_the_close_finds_no_thread_and_holds_none(cx: &mut TestAppContext) {
    let folder = project("chips-stale");
    let (_guard, handle, workspace) = open(cx, &[FIRST], &folder);
    let lib = chip_at(cx, handle, "chat-file-chip-lib.rs");
    let made = made_by(cx, &workspace, FIRST);
    with(cx, handle, &workspace, |ws, window, cx| ws.request_close_pane(FIRST, false, window, cx));
    // Both buttons, with no frame between the close and the presses.
    press(cx, handle, lib, MouseButton::Right);
    press(cx, handle, lib, MouseButton::Left);
    after_the_close(cx, handle, &workspace);
    let alive = left_alive(made);
    assert!(alive.is_empty(), "a Thread that a press found closed still holds: {alive:?}");
    assert_eq!(crate::chat_ui::file_folders_kept(), 0, "and its folder is not kept");
    assert!(drawn(cx, handle, "chat-file-").is_empty(), "a press on the chip of a Thread that is gone opens no menu: {:?}", drawn(cx, handle, "chat-file-"));
}

/// Two Threads in one folder name the same file. The one that is closed lets go of what it wrote down and nothing of the other's: that Thread still draws its chips and the menu of one of them
/// still does what it says on the file that both named, and when it is closed too the file and the folder are free to be taken away (the chips read the disk and keep no file open).
#[gpui_kit::test]
fn two_panes_that_name_the_same_file_each_have_their_chip_and_the_one_that_stays_keeps_its_own(cx: &mut TestAppContext) {
    let folder = project("chips-shared");
    let file = folder.join("src").join("lib.rs");
    let (_guard, handle, workspace) = open(cx, &[FIRST, SECOND], &folder);
    assert_eq!(chips(cx, handle), CHIPS, "both Threads draw the two files that they name");
    let views = cx.update(|cx| {
        let ws = workspace.read(cx);
        [FIRST, SECOND].map(|pane| ws.panes[&pane].chat.as_ref().expect("the pane is a Thread").entity_id())
    });
    assert_eq!(crate::chat_ui::file_folders_kept(), 2, "each Thread wrote down its own");
    assert_eq!(views.map(crate::chat_ui::file_folder_kept), [Some(folder.clone()), Some(folder.clone())], "the same folder, under two numbers");
    let made = made_by(cx, &workspace, FIRST);
    with(cx, handle, &workspace, |ws, window, cx| ws.request_close_pane(FIRST, false, window, cx));
    after_the_close(cx, handle, &workspace);
    let alive = left_alive(made);
    assert!(alive.is_empty(), "the Thread that was closed still holds: {alive:?}");
    assert_eq!(crate::chat_ui::file_folders_kept(), 1, "one folder is kept: the Thread that stays has its own");
    assert_eq!(views.map(crate::chat_ui::file_folder_kept), [None, Some(folder.clone())], "the one of the closed Thread is gone and the other's is whole");
    assert_eq!(chips(cx, handle), CHIPS, "the Thread that stays draws its chips as before");
    // The menu of its chip works on the file that both named.
    open_the_menu_of(cx, handle, "chat-file-chip-lib.rs");
    let copy = spots(cx, handle, "chat-file-menu-")["chat-file-menu-copy"];
    press(cx, handle, copy, MouseButton::Left);
    settle(cx, handle);
    let copied = clipboard(cx).expect("the path of the file is on the clipboard");
    // The same file whichever way the system writes the path down (its separators, a prefix that makes it absolute, a folder that is a link of another).
    let (copied, there) = (std::fs::canonicalize(copied), std::fs::canonicalize(&file));
    assert_eq!(copied.expect("the copied path leads to a file that is there"), there.expect("the file is there"), "Copy path gives the file that the closed Thread named too");
    assert!(menu_lines(cx, handle).is_empty(), "a line puts the menu away");
    // Closed too, the Thread that stayed leaves nothing, and the folder and the file are not held.
    let made = made_by(cx, &workspace, SECOND);
    with(cx, handle, &workspace, |ws, window, cx| ws.close_tab_for_good(0, window, cx));
    after_the_close(cx, handle, &workspace);
    let alive = left_alive(made);
    assert!(alive.is_empty(), "the Thread that stayed still holds, once closed: {alive:?}");
    assert_eq!(crate::chat_ui::file_folders_kept(), 0, "no folder is kept");
    taken_away(&folder).expect("the folder of the Threads is taken away: nothing of them holds it or its files open");
    assert!(!file.exists());
}

/// A window that closes with two Threads in it and the menu of a chip open lets go of them, of the menu and of the folders they wrote down.
#[gpui_kit::test]
fn a_window_that_closes_with_two_threads_and_a_chip_menu_open_lets_go_of_them_and_their_folders(cx: &mut TestAppContext) {
    let folder = project("chips-window");
    let (_guard, handle, workspace) = open(cx, &[FIRST, SECOND], &folder);
    let menus = menus_made(cx);
    open_the_menu_of(cx, handle, "chat-file-chip-lib.rs");
    assert!(!menu_lines(cx, handle).is_empty(), "a menu is open");
    assert_eq!(crate::chat_ui::file_folders_kept(), 2);
    let mut made = made_by(cx, &workspace, FIRST);
    made.extend(made_by(cx, &workspace, SECOND));
    watch_menus(&mut made, &menus);
    watch(&mut made, "the model of the window", &workspace);
    the_window_closes(cx, handle, workspace);
    let alive = left_alive(made);
    assert!(alive.is_empty(), "a window that was closed with two Threads and a menu open still holds: {alive:?}");
    assert_eq!(crate::chat_ui::file_folders_kept(), 0, "and no folder of its Threads is kept");
}

/// The same window with no menu open: it lets go of its Threads and their folders in the same way, so the menu is not what the one above is about.
#[gpui_kit::test]
fn a_window_that_closes_with_two_threads_and_no_menu_open_lets_go_of_them_and_their_folders(cx: &mut TestAppContext) {
    let folder = project("chips-window-plain");
    let (_guard, handle, workspace) = open(cx, &[FIRST, SECOND], &folder);
    assert_eq!(chips(cx, handle), CHIPS, "both Threads draw their chips");
    assert!(menu_lines(cx, handle).is_empty(), "no menu is open");
    assert_eq!(crate::chat_ui::file_folders_kept(), 2);
    let mut made = made_by(cx, &workspace, FIRST);
    made.extend(made_by(cx, &workspace, SECOND));
    watch(&mut made, "the model of the window", &workspace);
    the_window_closes(cx, handle, workspace);
    let alive = left_alive(made);
    assert!(alive.is_empty(), "a window that was closed with two Threads and no menu open still holds: {alive:?}");
    assert_eq!(crate::chat_ui::file_folders_kept(), 0, "and no folder of its Threads is kept");
}

/// A window that closes with the menu of a chip open leaves the other window of the app as it was: its Thread, its stand-in shell and its folder are held, its chips are drawn, and the menu of one of
/// them opens as before. The window that stays lets go of all of it when it is closed in its turn.
#[gpui_kit::test]
fn a_window_that_closes_with_a_chip_menu_open_leaves_the_window_that_stays_as_it_was(cx: &mut TestAppContext) {
    let folder = project("chips-survivor");
    let (_guard, closing, workspace) = open(cx, &[FIRST], &folder);
    // The second window is opened under the lock that the first holds: a `window` of its own would wait for the first.
    let (staying, stays) = cx.update(|cx| {
        gpui_kit::open_window(gpui_kit::WindowOptions::default(), cx, |window, cx| {
            cx.new(|cx| {
                let mut ws = quiet_workspace(window, cx);
                tab_of(&mut ws, &[BESIDE], "threads", window, cx);
                tab_of(&mut ws, &[BESIDE_SHELL], "shell", window, cx);
                ws.active = 0;
                tell_thread(&mut ws, BESIDE, &folder, NAMES_FILES, window, cx);
                ws
            })
        })
        .expect("a window")
    });
    look(cx, staying);
    let view = cx.update(|cx| stays.read(cx).panes[&BESIDE].chat.as_ref().expect("the pane is a Thread").entity_id());
    assert_eq!(crate::chat_ui::file_folders_kept(), 2, "each window's Thread wrote down its folder");
    let menus = menus_made(cx);
    open_the_menu_of(cx, closing, "chat-file-chip-lib.rs");
    assert!(!menu_lines(cx, closing).is_empty(), "the menu of the window that closes is open");
    let mut closed = made_by(cx, &workspace, FIRST);
    watch_menus(&mut closed, &menus);
    watch(&mut closed, "the model of the window", &workspace);
    let mut kept = made_by(cx, &stays, BESIDE);
    kept.extend(made_by(cx, &stays, BESIDE_SHELL));
    let all: Vec<&'static str> = kept.iter().map(|(name, _)| *name).collect();
    the_window_closes(cx, closing, workspace);
    let alive = left_alive(closed);
    assert!(alive.is_empty(), "the window that was closed with a menu open still holds: {alive:?}");
    assert_eq!(left_alive(kept), all, "the window that stays still holds its Thread, its shell and their views, all of them");
    assert_eq!(crate::chat_ui::file_folders_kept(), 1, "only the folder of the Thread that stays is kept");
    assert_eq!(crate::chat_ui::file_folder_kept(view), Some(folder.clone()), "and it is its own");
    assert_eq!(chips(cx, staying), CHIPS, "the window that stays draws its chips");
    open_the_menu_of(cx, staying, "chat-file-chip-lib.rs");
    assert_eq!(menu_lines(cx, staying), ["chat-file-menu-add", "chat-file-menu-copy", "chat-file-menu-open"], "and the menu of a chip opens in it");
    let mut stayed = made_by(cx, &stays, BESIDE);
    stayed.extend(made_by(cx, &stays, BESIDE_SHELL));
    watch(&mut stayed, "the model of the window", &stays);
    cx.update_window(staying, |_, window, _| window.remove_window()).expect("the window is open");
    drop(stays);
    for _ in 0..8 {
        settle_clock(cx);
        cx.update(|_| ());
    }
    let alive = left_alive(stayed);
    assert!(alive.is_empty(), "the window that stayed still holds, once closed: {alive:?}");
    assert_eq!(crate::chat_ui::file_folders_kept(), 0, "no folder is kept at the end");
}

/// A window that opens a Thread, shows it, closes it and opens another keeps a folder for the Threads that are open and for no other: the one that stays all along keeps its own, whichever
/// way the others close (the key's own, or the close that ends the program with the tab).
#[gpui_kit::test]
fn a_window_that_opens_and_closes_a_thread_again_and_again_keeps_a_folder_for_the_open_ones_only(cx: &mut TestAppContext) {
    let folder = project("chips-again");
    let (_guard, handle, workspace) = open(cx, &[FIRST], &folder);
    let stays = cx.update(|cx| workspace.read(cx).panes[&FIRST].chat.as_ref().expect("the pane is a Thread").entity_id());
    for round in 0..4 {
        let pane: PaneId = SECOND + round;
        with(cx, handle, &workspace, |ws, window, cx| {
            tab_of(ws, &[pane], "again", window, cx);
            tell_thread(ws, pane, &folder, NAMES_FILES, window, cx);
            ws.active = ws.tabs.len() - 1;
        });
        look(cx, handle);
        assert_eq!(chips(cx, handle), CHIPS, "round {round}: the Thread in front draws its chips");
        assert_eq!(crate::chat_ui::file_folders_kept(), 2, "round {round}: the Thread that stays and the one that is open");
        let made = made_by(cx, &workspace, pane);
        if round % 2 == 0 {
            with(cx, handle, &workspace, |ws, window, cx| ws.request_close_pane(pane, false, window, cx));
        } else {
            with(cx, handle, &workspace, |ws, window, cx| {
                let at = ws.tabs.iter().position(|tab| tab.root.leaves().contains(&pane)).expect("the Thread has its tab");
                ws.close_tab_for_good(at, window, cx);
            });
        }
        after_the_close(cx, handle, &workspace);
        let alive = left_alive(made);
        assert!(alive.is_empty(), "round {round}: the Thread that was closed still holds: {alive:?}");
        assert_eq!(crate::chat_ui::file_folders_kept(), 1, "round {round}: only the folder of the Thread that stays is kept");
        assert_eq!(crate::chat_ui::file_folder_kept(stays), Some(folder.clone()), "round {round}: and it is its own");
    }
}

/// A tab with a Thread in it is closed (its program is kept a while, so the pane is the same one when the tab is brought back, and the server tells the window its Thread again) and brought
/// back, three times. The window holds the folder of the Thread that is open and none of those that were closed, and what each closing let go of stays gone.
#[gpui_kit::test]
fn a_tab_with_a_thread_that_is_closed_and_brought_back_again_and_again_holds_one_folder_at_a_time(cx: &mut TestAppContext) {
    let folder = project("chips-reopen");
    let (_guard, handle, workspace) = open(cx, &[FIRST], &folder);
    for round in 0..3 {
        assert_eq!(chips(cx, handle), CHIPS, "round {round}: the Thread draws its chips");
        assert_eq!(crate::chat_ui::file_folders_kept(), 1, "round {round}: one folder for the one Thread");
        let made = made_by(cx, &workspace, FIRST);
        with(cx, handle, &workspace, |ws, window, cx| ws.close_tab_at(0, window, cx));
        after_the_close(cx, handle, &workspace);
        let alive = left_alive(made);
        assert!(alive.is_empty(), "round {round}: the tab that was closed still holds: {alive:?}");
        assert_eq!(crate::chat_ui::file_folders_kept(), 0, "round {round}: no folder is kept while the tab is closed");
        with(cx, handle, &workspace, |ws, window, cx| {
            ws.reopen_closed_tab(0, window, cx);
            assert!(ws.panes.contains_key(&FIRST), "the tab is back with its pane");
            tell_thread(ws, FIRST, &folder, NAMES_FILES, window, cx);
        });
        look(cx, handle);
    }
    let made = made_by(cx, &workspace, FIRST);
    with(cx, handle, &workspace, |ws, window, cx| {
        let at = ws.tabs.iter().position(|tab| tab.root.leaves().contains(&FIRST)).expect("the tab is open");
        ws.close_tab_for_good(at, window, cx);
    });
    after_the_close(cx, handle, &workspace);
    let alive = left_alive(made);
    assert!(alive.is_empty(), "the tab that was closed for good still holds: {alive:?}");
    assert_eq!(crate::chat_ui::file_folders_kept(), 0, "nothing is kept at the end");
}

/// A pane that is closed again (the key held down repeats, a program that ended is told of after the pane went) changes nothing: the Thread beside it keeps its folder, its chips and its menu.
#[gpui_kit::test]
fn closing_a_pane_again_after_it_is_gone_changes_nothing_and_the_thread_beside_it_stays_whole(cx: &mut TestAppContext) {
    let folder = project("chips-twice");
    let (_guard, handle, workspace) = open(cx, &[FIRST, SECOND], &folder);
    let made = made_by(cx, &workspace, FIRST);
    for repeated in [false, true, true] {
        with(cx, handle, &workspace, move |ws, window, cx| ws.request_close_pane(FIRST, repeated, window, cx));
        settle(cx, handle);
    }
    with(cx, handle, &workspace, |ws, window, cx| ws.close_pane_by_id(FIRST, window, cx));
    after_the_close(cx, handle, &workspace);
    let alive = left_alive(made);
    assert!(alive.is_empty(), "the pane that was closed over again still holds: {alive:?}");
    assert_eq!(cx.update(|cx| workspace.read(cx).tabs[0].root.leaves()), [SECOND], "only the Thread beside it is left in the tab");
    assert_eq!(crate::chat_ui::file_folders_kept(), 1, "its folder is the one that is kept");
    assert_eq!(chips(cx, handle), CHIPS, "and it draws its chips");
    open_the_menu_of(cx, handle, "chat-file-chip-README.md");
    assert_eq!(menu_lines(cx, handle), ["chat-file-menu-add", "chat-file-menu-copy", "chat-file-menu-open"], "its menu opens");
}

/// An answer that names no file makes no chip, and its Thread, which still writes down its folder, lets go of it when it is closed as any other does.
#[gpui_kit::test]
fn a_thread_that_names_no_file_has_no_chip_and_lets_go_of_its_folder_when_it_is_closed(cx: &mut TestAppContext) {
    let folder = project("chips-none");
    let (_guard, handle, workspace) = open_saying(cx, &[FIRST], &folder, NAMES_NONE);
    assert!(chips(cx, handle).is_empty(), "a field and a command are code: {:?}", chips(cx, handle));
    assert_eq!(crate::chat_ui::file_folders_kept(), 1, "the Thread writes down its folder whether or not an answer names a file");
    let made = made_by(cx, &workspace, FIRST);
    with(cx, handle, &workspace, |ws, window, cx| ws.request_close_pane(FIRST, false, window, cx));
    after_the_close(cx, handle, &workspace);
    let alive = left_alive(made);
    assert!(alive.is_empty(), "a Thread that named no file and was closed still holds: {alive:?}");
    assert_eq!(crate::chat_ui::file_folders_kept(), 0, "and its folder is not kept");
}
