//! A path in a pane's output is a link to its file while ⌘ is held (`links::file_at`, `build100_g3` t6), drawn in a window of GPUI's test platform:
//! the pointer moves onto it with ⌘ down and the view has the link, with the file and the line it names; ⌘-click asks the window to open the file at
//! that line (`TerminalViewEvent::OpenFile`) and sends nothing to the program, also to one that takes the mouse; and where there is no file (a path
//! that is not there, a folder, one that leaves the project, a file that is gone since the pointer came), where the program is the way to another
//! computer, or where ⌘ is not down, there is no link and no event.
use super::*;
use crate::session::Session;
use crate::testkit::scratch::Scratch;
use crate::theme::Appearance;
use crate::testkit::wire::pane_info_for_test;
use alacritty_terminal::vte::ansi::{Processor, StdSyncHandler};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, Entity, InputEvent as _, Modifiers, TestAppContext, point, px};
use std::cell::RefCell;
use std::path::Path;
use std::rc::Rc;

/// A window of one pane, the view being all of it, and what the view said to the window.
pub(super) struct Pane {
    pub(super) handle: AnyWindowHandle,
    pub(super) terminal: Entity<Terminal>,
    pub(super) view: Entity<TerminalView>,
    seen: Rc<RefCell<Vec<String>>>,
}

impl Pane {
    pub(super) fn open(cx: &mut TestAppContext, id: u32) -> Pane {
        let session = Session::connect(false).expect("a server inside the test");
        session.close();
        let theme = Theme::new(Appearance::Dark);
        let terminal = cx.update(|cx| cx.new(|cx| Terminal::attach(&session, &pane_info_for_test(id), theme.term, cx)));
        session.unregister(id);
        let (handle, view) = cx.update(|cx| {
            gpui_kit::init(cx);
            gpui_kit::open_window(gpui_kit::WindowOptions::default(), cx, |window, cx| {
                cx.new(|cx| TerminalView::new(terminal.clone(), theme, px(13.0), window, cx))
            })
            .expect("a window")
        });
        let seen = Rc::new(RefCell::new(Vec::new()));
        let told = seen.clone();
        cx.update(|cx| {
            cx.subscribe(&view, move |_, event: &TerminalViewEvent, _| {
                // What the window is asked to do, and a key that went to the program; the pane taking the keys is not either.
                let said = match event {
                    TerminalViewEvent::OpenFile { path, line } => Some(format!("open {}:{}", path.display(), line.unwrap_or(0))),
                    TerminalViewEvent::Typed => Some("typed".to_string()),
                    _ => None,
                };
                if let Some(said) = said {
                    told.borrow_mut().push(said);
                }
            })
            .detach();
        });
        Pane { handle, terminal, view, seen }
    }

    /// The pane's program is in this folder, and is the program with this name.
    pub(super) fn runs(&self, cx: &mut TestAppContext, folder: &Path, program: Option<&str>) {
        cx.update(|cx| {
            self.terminal.update(cx, |terminal, _| {
                terminal.cwd = Some(folder.to_path_buf());
                terminal.process = program.map(str::to_string);
            })
        });
    }

    /// What a program prints, as the screen takes it, on a screen that was cleared first.
    pub(super) fn show(&self, cx: &mut TestAppContext, text: &str) {
        self.feed(cx, b"\x1b[2J\x1b[H");
        self.feed(cx, text.as_bytes());
        self.draw(cx);
    }

    pub(super) fn feed(&self, cx: &mut TestAppContext, bytes: &[u8]) {
        cx.update(|cx| {
            self.terminal.update(cx, |terminal, _| Processor::<StdSyncHandler>::new().advance(&mut *terminal.term.lock(), bytes));
        });
    }

    /// Two frames are drawn, so that what the first one laid out is where the second finds it.
    pub(super) fn draw(&self, cx: &mut TestAppContext) {
        cx.update_window(self.handle, |_, window, cx| {
            window.render_frame(cx);
            window.render_frame(cx);
        })
        .expect("the window is open");
    }

    /// The middle of a cell of the screen, in points of the window.
    pub(super) fn centre(&self, cx: &mut TestAppContext, row: usize, column: usize) -> gpui_kit::Point<gpui_kit::Pixels> {
        cx.update(|cx| {
            let geometry = &self.view.read(cx).geometry;
            point(geometry.bounds.origin.x + geometry.cell.width * (column as f32 + 0.5), geometry.bounds.origin.y + geometry.cell.height * (row as f32 + 0.5))
        })
    }

    /// The pointer moves there, with ⌘ down or not.
    fn hover(&self, cx: &mut TestAppContext, at: gpui_kit::Point<gpui_kit::Pixels>, command: bool) {
        let modifiers = Modifiers { platform: command, ..Modifiers::none() };
        cx.update_window(self.handle, |_, window, cx| {
            window.dispatch_event(gpui_kit::MouseMoveEvent { position: at, pressed_button: None, modifiers }.to_platform_input(), cx);
            window.render_frame(cx);
        })
        .expect("the window is open");
    }

    /// A press and its release there, as a mouse makes them.
    fn press(&self, cx: &mut TestAppContext, at: gpui_kit::Point<gpui_kit::Pixels>, command: bool) {
        let modifiers = Modifiers { platform: command, ..Modifiers::none() };
        cx.update_window(self.handle, |_, window, cx| {
            window.dispatch_event(
                gpui_kit::MouseDownEvent { button: gpui_kit::MouseButton::Left, position: at, modifiers, click_count: 1, first_mouse: false }.to_platform_input(),
                cx,
            );
            window.dispatch_event(
                gpui_kit::MouseUpEvent { button: gpui_kit::MouseButton::Left, position: at, modifiers, click_count: 1 }.to_platform_input(),
                cx,
            );
            window.render_frame(cx);
        })
        .expect("the window is open");
    }

    fn link(&self, cx: &mut TestAppContext) -> Option<Link> {
        cx.update(|cx| self.view.read(cx).hover_link.clone())
    }

    pub(super) fn seen(&self) -> Vec<String> {
        self.seen.borrow().clone()
    }
}

/// A project (it has a `.git`) with a file, a folder inside it and a file outside it that a path can climb to.
struct Project {
    _scratch: Scratch,
    root: PathBuf,
}

fn project(name: &str) -> Project {
    let scratch = Scratch::new(name);
    let root = crate::os_fs::canonical(scratch.create()).unwrap().join("proj");
    std::fs::create_dir_all(root.join(".git")).unwrap();
    std::fs::create_dir_all(root.join("src/deep")).unwrap();
    std::fs::write(root.join("src/main.rs"), "fn main() {}\n").unwrap();
    std::fs::write(root.parent().unwrap().join("outside.rs"), "x\n").unwrap();
    Project { _scratch: scratch, root }
}

/// Row 0: a file that is there with its line and column. Row 1: a file that is not, a folder, and a path that climbs out of the project.
const SCREEN: &str = "error: src/main.rs:12:5 oops\r\nsee nope/gone.rs:3 and src/deep and ../outside.rs:1\r\n";

#[gpui_kit::test]
fn a_path_of_a_file_that_is_there_is_a_link_while_command_is_held_and_nothing_else_is(cx: &mut TestAppContext) {
    let _window = crate::probe::lock_window();
    let _clock = crate::widgets::step_clock_in_test();
    let project = project("pathlink-hover");
    let pane = Pane::open(cx, 7201);
    pane.runs(cx, &project.root.join("src"), None);
    pane.show(cx, SCREEN);

    // ⌘ down and the pointer on the path: the link is the file, and the line and the column that were written.
    let on_path = pane.centre(cx, 0, 12);
    pane.hover(cx, on_path, true);
    let link = pane.link(cx).expect("a link under the pointer");
    let file = link.file.clone().expect("it is a file");
    assert_eq!((file.path, file.line, file.column), (project.root.join("src/main.rs"), Some(12), Some(5)));
    assert_eq!(link.uri, format!("{}:12", project.root.join("src").join("main.rs").display()), "where it goes is what the pointer's chip says");
    // The same cell with ⌘ up is text; with ⌘ pressed after the pointer came, it is the link again, as an address is.
    pane.hover(cx, on_path, false);
    assert!(pane.link(cx).is_none(), "plain pointing is not offered");
    cx.update(|cx| pane.view.update(cx, |view, cx| view.update_link(true, cx)));
    assert!(pane.link(cx).is_some(), "⌘ pressed with the pointer at rest");
    cx.update(|cx| pane.view.update(cx, |view, cx| view.update_link(false, cx)));
    assert!(pane.link(cx).is_none(), "and let go");

    // The words round it, a path with no file, a folder, a path that climbs out of the project, and the empty cells are no links.
    for (row, column, why) in [(0, 2, "words"), (0, 26, "words after it"), (1, 8, "a file that is not there"), (1, 26, "a folder"), (1, 40, "a path out of the project"), (1, 60, "empty cells")] {
        let at = pane.centre(cx, row, column);
        pane.hover(cx, at, true);
        assert!(pane.link(cx).is_none(), "{why}: {:?}", pane.link(cx));
    }
    assert!(pane.seen().is_empty(), "pointing says nothing to the window: {:?}", pane.seen());
}

#[gpui_kit::test]
fn command_click_on_a_path_asks_the_window_to_open_the_file_at_its_line_and_sends_nothing_even_to_a_program_that_takes_the_mouse(cx: &mut TestAppContext) {
    let _window = crate::probe::lock_window();
    let _clock = crate::widgets::step_clock_in_test();
    let project = project("pathlink-click");
    let pane = Pane::open(cx, 7202);
    pane.runs(cx, &project.root, None);
    // A program that takes the mouse (what an editor or a pager does): its clicks are its own, and ⌘-click is the window's.
    pane.feed(cx, b"\x1b[?1000h\x1b[?1006h");
    pane.show(cx, SCREEN);
    let on_path = pane.centre(cx, 0, 12);

    pane.press(cx, on_path, true);
    assert_eq!(pane.seen(), [format!("open {}:12", project.root.join("src").join("main.rs").display())], "the file, at its line, and no key");
    cx.update(|cx| {
        let view = pane.view.read(cx);
        assert!(view.reported_button.is_none(), "the press was not reported to the program");
        assert!(!view.selecting, "and began no selection under it");
    });

    // Without ⌘ it is the program's click, as it always was: nothing is opened.
    pane.press(cx, on_path, false);
    assert_eq!(pane.seen().len(), 1, "{:?}", pane.seen());

    // A file that is gone since the pointer came is not opened by the click that follows: the disk is asked at the click.
    pane.hover(cx, on_path, true);
    assert!(pane.link(cx).is_some());
    std::fs::remove_file(project.root.join("src/main.rs")).unwrap();
    pane.press(cx, on_path, true);
    assert_eq!(pane.seen().len(), 1, "nothing is opened for a file that is not there: {:?}", pane.seen());
    // Nor is a path with no file, a folder, or one that climbs out of the project.
    for (row, column) in [(1, 8), (1, 26), (1, 40)] {
        let at = pane.centre(cx, row, column);
        pane.press(cx, at, true);
    }
    assert_eq!(pane.seen().len(), 1, "{:?}", pane.seen());
}

#[gpui_kit::test]
fn a_pane_whose_program_is_the_way_to_another_computer_or_has_no_folder_has_no_path_links_and_an_address_is_still_an_address(cx: &mut TestAppContext) {
    let _window = crate::probe::lock_window();
    let _clock = crate::widgets::step_clock_in_test();
    let project = project("pathlink-ssh");
    let pane = Pane::open(cx, 7203);
    pane.runs(cx, &project.root, Some("ssh"));
    pane.show(cx, SCREEN);
    let on_path = pane.centre(cx, 0, 12);
    pane.hover(cx, on_path, true);
    assert!(pane.link(cx).is_none(), "the paths on the screen of ssh are another computer's");
    pane.press(cx, on_path, true);
    assert!(pane.seen().is_empty(), "{:?}", pane.seen());

    // The same screen under a program of this Mac has the link; the pane that does not know its folder has none, whatever the path is.
    pane.runs(cx, &project.root, Some("cargo"));
    pane.hover(cx, on_path, true);
    assert!(pane.link(cx).is_some_and(|link| link.file.is_some()));
    cx.update(|cx| pane.terminal.update(cx, |terminal, _| terminal.cwd = None));
    pane.hover(cx, on_path, true);
    assert!(pane.link(cx).is_none(), "a pane that does not know its folder has nowhere to look for a relative path");

    // An address stays an address: it is not a file and is never given to the window's viewer.
    pane.runs(cx, &project.root, None);
    pane.show(cx, "see https://example.com/src/main.rs:12 now\r\n");
    let on_address = pane.centre(cx, 0, 30);
    pane.hover(cx, on_address, true);
    let link = pane.link(cx).expect("an address is a link");
    assert!(link.file.is_none() && link.uri == "https://example.com/src/main.rs:12", "{link:?}");
}
