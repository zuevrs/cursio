//! A file is read in the panel (his A1089a, way B of the sessions study): `render_preview` fills the slot `files-read` of the Files tab, at the right of the tree. Which way in opens the file,
//! on which tab, in windows 900, 1280 and 1600 points wide (a file that has changed is read like any other when it is picked in the tree: what changed in it is the Changes tab's); that the Thread keeps the room it has whether a file is open or not, so a file never covers it; what the tab shows where the panel
//! is too narrow for the tree and the file side by side; what a file that is gone says; what a second file, Esc, the cross and shutting the panel do; where `Add to prompt` writes; Back and
//! Forward; and the state that once kept a width for the viewer. GPUI's test platform with the app's keys; the panes are stand-ins (a closed session, nothing is spawned) and a pane is a Thread
//! when it has heard a conversation. The files are those of a folder made for the test. The sums of the two columns come first, with no window.

use super::at_revision_tests::{described, said, settle, with};
use super::*;
use crate::chat::{Event, How};
use crate::testkit::scratch::Scratch;
use crate::workspace::card::View;
use crate::workspace::door_tests::{quiet_workspace, tab_of};
use crate::workspace::files_panel::{Columns, ReadSeen, files_columns, tree_width};
use crate::workspace::popover_kit::window;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};

type Opened = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

mod thread_line;

#[test]
fn the_files_tab_shows_the_tree_and_the_file_side_by_side_from_400_and_one_of_them_under_it() {
    // (the panel, the width the tree was made, a file is open, what the tab draws)
    let table: [(f32, Option<f32>, bool, Columns); 12] = [
        // A panel of its least (324), the one that a window of 900 with the list gives: the tree while no file is open, the file when one is.
        (324.0, None, false, Columns::Tree),
        (324.0, None, true, Columns::File),
        (399.0, None, false, Columns::Tree),
        (399.0, None, true, Columns::File),
        // From 400 (the tree's 220 and a file's least of 180) both, the tree as wide as it was made lets it be.
        (400.0, None, false, Columns::Both(220.0)),
        (400.0, None, true, Columns::Both(220.0)),
        (516.0, None, true, Columns::Both(220.0)),
        (516.0, Some(300.0), true, Columns::Both(300.0)),
        // A tree taken wider than the panel can spare leaves the file its least, and one taken narrower than its least is its least.
        (516.0, Some(460.0), true, Columns::Both(336.0)),
        (900.0, Some(100.0), true, Columns::Both(180.0)),
        (900.0, Some(460.0), true, Columns::Both(460.0)),
        (1600.0, Some(f32::MAX), true, Columns::Both(460.0)),
    ];
    for (panel, made, file, columns) in table {
        assert_eq!(files_columns(panel, made, file), columns, "a panel {panel} wide, the tree made {made:?}, a file open: {file}");
    }
}

/// What a program that began a conversation in `folder` would have told: pane `pane` is a Thread once it has heard it.
fn conversation(pane: PaneId, folder: &Path) -> Vec<Event> {
    vec![
        Event::Reset,
        Event::Hello { who: "Claude".into(), cwd: folder.display().to_string(), ready: true, session: Some(format!("in-panel-{pane}")) },
        Event::User { text: "show me the code".into(), queued: false, files: Vec::new() },
        Event::Started,
        Event::Said { text: "Here it is.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
    ]
}

/// A folder with the files that the tests ask for: three of sixty lines (one deep down in folders that are shut), a note of Markdown and a picture.
struct Project {
    _scratch: Scratch,
    root: PathBuf,
}

fn project(name: &str) -> Project {
    let scratch = Scratch::new(name);
    let root = scratch.create().to_path_buf();
    std::fs::create_dir_all(root.join("src/deep")).unwrap();
    let lines: String = (1..=60).map(|number| format!("line {number} of the file\n")).collect();
    for file in ["a.rs", "b.rs", "c.rs", "src/deep/inner.rs"] {
        std::fs::write(root.join(file), &lines).unwrap();
    }
    std::fs::write(root.join("notes.md"), "# Title\n\nA paragraph.\n").unwrap();
    std::fs::write(root.join("pic.png"), [137u8, 80, 78, 71]).unwrap();
    Project { _scratch: scratch, root }
}

/// The panes of a tab one over the other, as wide as the window.
fn stacked(ids: &[PaneId]) -> Node {
    match ids {
        [only] => Node::Leaf(*only),
        [first, rest @ ..] => Node::Split {
            axis: Axis::Rows,
            ratio: 1.0 / ids.len() as f32,
            placed: false,
            first: Box::new(Node::Leaf(*first)),
            second: Box::new(stacked(rest)),
        },
        [] => unreachable!("a tab has a pane"),
    }
}

/// A window `width` wide with one tab of the panes `ids` one over the other, the ones in `threads` showing a Thread, each pane in the folder of the project and the tree of that folder. No panel is open.
fn open(cx: &mut TestAppContext, root: &Path, width: f32, ids: &[PaneId], threads: &[PaneId]) -> Opened {
    let (ids, folder) = (ids.to_vec(), root.to_path_buf());
    let (guard, handle, view) = window(cx, move |window, cx| {
        crate::app::bind_keys(cx);
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &ids, "one", window, cx);
        ws.tabs[0].root = stacked(&ids);
        ws.active = 0;
        for id in &ids {
            if let Some(pane) = ws.panes.get(id) {
                pane.terminal.update(cx, |terminal, _| terminal.cwd = Some(folder.clone()));
            }
        }
        ws.files.tree = Some(crate::files::Tree::new(folder));
        ws
    });
    let folder = root.to_path_buf();
    cx.update(|cx| {
        for id in threads {
            let terminal = view.read(cx).panes[id].terminal.clone();
            terminal.update(cx, |terminal, cx| terminal.hears(&conversation(*id, &folder), cx));
        }
    });
    cx.run_until_parked();
    resize(cx, handle, width);
    (guard, handle, view)
}

/// The window made `width` wide and told that it was, as the platform does, and drawn.
fn resize(cx: &mut TestAppContext, handle: AnyWindowHandle, width: f32) {
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(gpui_kit::px(width), gpui_kit::px(900.0)));
        window.bounds_changed(cx);
        window.render_frame(cx);
        window.render_frame(cx);
    })
    .unwrap();
    settle(cx, handle);
}

/// What the window was in the last frame: where the panes stand, the panel (open or not, its tab, how wide it was drawn) and what the file was drawn as.
#[derive(Debug)]
struct Seen {
    panes: Vec<(PaneId, Rect)>,
    open: bool,
    view: View,
    panel: f32,
    read: Option<ReadSeen>,
    file: Option<PathBuf>,
}

impl Seen {
    fn pane(&self, id: PaneId) -> Rect {
        self.panes.iter().find(|(pane, _)| *pane == id).unwrap_or_else(|| panic!("pane {id} is not drawn")).1
    }
}

fn seen(cx: &mut TestAppContext, opened: &Opened) -> Seen {
    opened.2.read_with(cx, |ws, _| Seen {
        panes: ws.layout.panes.to_vec(),
        open: ws.files.open,
        view: ws.files.card.view,
        panel: ws.files.drawn.get(),
        read: ws.files.read_seen.get(),
        file: ws.preview_subject().map(|(path, _)| path),
    })
}

/// The window after a step: it is done, time goes by, two frames are drawn, and then it is read.
fn step(cx: &mut TestAppContext, opened: &Opened, what: impl FnOnce(&mut Workspace, &mut Window, &mut Context<Workspace>)) -> Seen {
    with(cx, opened, what);
    cx.update_window(opened.1, |_, window, cx| window.render_frame(cx)).unwrap();
    seen(cx, opened)
}

/// A file of the project that pane `from` asks for.
fn ask(cx: &mut TestAppContext, opened: &Opened, from: PaneId, path: &Path) -> Seen {
    let path = path.to_path_buf();
    step(cx, opened, move |ws, window, cx| {
        ws.tabs[0].focused = from;
        ws.preview_open(&path, window, cx);
    })
}

/// A way in: what opens a file in a window.
type Way = fn(&mut TestAppContext, &Opened, &Path);

fn ways() -> [(&'static str, Way); 6] {
    [
        ("a file picked in the tree", |cx, opened, path| with(cx, opened, |ws, window, cx| ws.file_clicked(path, false, window, cx))),
        ("a file picked among the found ones", |cx, opened, path| with(cx, opened, |ws, window, cx| ws.found_clicked(path, window, cx))),
        ("a path pressed in the output of a pane", |cx, opened, path| with(cx, opened, |ws, window, cx| ws.preview_open_at_line(path, Some(3), window, cx))),
        ("a line of text that the one search found", |cx, opened, path| with(cx, opened, |ws, window, cx| ws.preview_open_found_line(path, 2, window, cx))),
        ("a path on a row of a tool in a Thread", |cx, opened, path| {
            let chat = opened.2.read_with(cx, |ws, _| ws.panes[&1].chat.as_ref().expect("pane 1 is a Thread").clone());
            cx.update(|cx| chat.update(cx, |_, cx| cx.emit(crate::chat_ui::ChatEvent::OpenFile(path.to_path_buf()))));
            settle(cx, opened.1);
        }),
        ("a file asked for from outside the window", |cx, opened, path| {
            with(cx, opened, |ws, window, cx| {
                ws.open_from_outside(path, window, cx);
            })
        }),
    ]
}

/// How the panel stands when a way in finds it.
#[derive(Clone, Copy, Debug)]
enum Found {
    Shut,
    OnTheChanges,
    OnTheFiles,
}

#[gpui_kit::test]
fn every_way_in_opens_the_file_in_the_panel_on_its_files_tab_at_900_1280_and_1600_and_shuts_nothing_else(cx: &mut TestAppContext) {
    let project = project("in-panel-ways");
    let file = project.root.join("a.rs");
    for (way_name, way) in ways() {
        // One window for each way, made as wide as each row says and put back to nothing open before the next.
        let opened = open(cx, &project.root, 1280.0, &[1], &[1]);
        for width in [900.0, 1280.0, 1600.0] {
            for found in [Found::Shut, Found::OnTheChanges, Found::OnTheFiles] {
                let at = format!("{way_name}, a window {width} wide, the panel found {found:?}");
                resize(cx, opened.1, width);
                step(cx, &opened, |ws, window, cx| {
                    ws.preview_close(window, cx);
                    if ws.files.open {
                        ws.toggle_files(window, cx);
                    }
                });
                match found {
                    Found::Shut => {}
                    Found::OnTheChanges => drop(step(cx, &opened, |ws, window, cx| ws.card_open(View::Changes, window, cx))),
                    Found::OnTheFiles => drop(step(cx, &opened, |ws, window, cx| ws.toggle_files(window, cx))),
                }
                way(cx, &opened, &file);
                let now = seen(cx, &opened);
                assert!(now.open && now.view == View::Files, "{at}: the panel is open on the Files: {now:?}");
                assert_eq!(now.file.as_deref(), Some(file.as_path()), "{at}: the file is the one that was asked for");
                assert!(now.panel > 0.0, "{at}: the panel is drawn: {now:?}");
                let read = now.read.unwrap_or_else(|| panic!("{at}: the file is drawn in the panel: {now:?}"));
                assert_eq!(read.panel, now.panel, "{at}: and it is the panel's own width that it is drawn in");
                // The Thread stands beside the panel, with at least the room the panes are left, and the file is no card over it.
                let thread = now.pane(1);
                assert!(thread.right() <= width - now.panel, "{at}: the Thread ends where the panel begins: {thread:?} and a panel {} wide", now.panel);
                assert!(thread.w >= PANES_LEAST - 0.01, "{at}: the Thread keeps the panes' least: {thread:?}");
                // The file took no room from the Thread, and gives none back when it goes.
                let closed = step(cx, &opened, |ws, window, cx| ws.preview_close(window, cx));
                assert_eq!(closed.panes, now.panes, "{at}: the Thread has the same room without the file");
                assert!(closed.open && closed.view == View::Files && closed.panel == now.panel, "{at}: and the panel stays as it was: {closed:?}");
            }
        }
    }
}

#[gpui_kit::test]
fn a_file_that_has_changed_is_read_in_the_panel_when_it_is_picked_in_the_tree_and_no_diff_comes_over_the_panes(cx: &mut TestAppContext) {
    let project = project("in-panel-changed");
    let file = project.root.join("a.rs");
    let opened = open(cx, &project.root, 1280.0, &[1], &[1]);
    // The tree has been told what git said: a.rs has changed.
    step(cx, &opened, |ws, window, cx| {
        ws.files.tree.as_mut().expect("the window has a tree").set_changes(vec![crate::disk::Change { path: "a.rs".into(), mark: crate::files::Mark::Modified, from: None }]);
        ws.toggle_files(window, cx);
    });
    let marked = opened.2.read_with(cx, |ws, _| ws.files.tree.as_ref().is_some_and(|tree| tree.mark_of(&file).is_some()));
    assert!(marked, "the tree knows that the file has changed, so the pick below is of a changed file");
    let now = step(cx, &opened, |ws, window, cx| ws.file_clicked(&file, false, window, cx));
    assert!(now.open && now.view == View::Files, "the panel is open on the Files: {now:?}");
    assert_eq!(now.file.as_deref(), Some(file.as_path()), "the text of the file is what is read in the panel");
    assert!(now.read.is_some(), "and it is drawn there: {now:?}");
    let diff = opened.2.read_with(cx, |ws, _| ws.files.card.peek.is_some());
    assert!(!diff, "no diff is opened: what changed in a file is the Changes tab's to show");
}

#[gpui_kit::test]
fn a_window_with_no_room_for_the_panel_keeps_the_file_waiting_says_so_and_draws_it_when_the_window_is_wider(cx: &mut TestAppContext) {
    let project = project("in-panel-no-room");
    let file = project.root.join("a.rs");
    let opened = open(cx, &project.root, 600.0, &[1], &[1]);
    let before = seen(cx, &opened);
    let asked = ask(cx, &opened, 1, &file);
    assert!(asked.open && asked.file.as_deref() == Some(file.as_path()), "the panel is open and the file is asked for: {asked:?}");
    assert_eq!(asked.panel, 0.0, "the panel has no room at 600");
    assert_eq!(asked.read, None, "so nothing of the file is drawn");
    assert_eq!(asked.panes, before.panes, "and the Thread has all of its room: nothing covers it");
    let said = opened.2.read_with(cx, |ws, _| ws.describe_panels());
    assert!(said.contains("files no room"), "the window says that the panel has no room: {said}");
    // The window made wider: the panel is drawn, and the file that waited is in it.
    resize(cx, opened.1, 1280.0);
    let wide = seen(cx, &opened);
    assert!(wide.panel > 0.0, "the panel is back: {wide:?}");
    assert_eq!(wide.file.as_deref(), Some(file.as_path()), "with the file that was asked for");
    assert!(wide.read.is_some_and(|read| read.panel == wide.panel), "drawn in it: {wide:?}");
}

#[gpui_kit::test]
fn the_tab_shows_the_tree_and_the_file_side_by_side_in_a_wide_panel_and_the_file_alone_in_one_under_400(cx: &mut TestAppContext) {
    let project = project("in-panel-columns");
    let file = project.root.join("a.rs");
    // The panel is half of the room: at 1280 it is 400 and more, at 760 less than that and more than its least.
    for (width, alone) in [(1280.0, false), (760.0, true)] {
        let opened = open(cx, &project.root, width, &[1], &[1]);
        let shown = ask(cx, &opened, 1, &file);
        let panel = shown.panel;
        assert!(panel >= PANEL_LEAST && (panel < COLUMNS_LEAST) == alone, "{width}: a panel {panel} wide");
        let read = shown.read.unwrap_or_else(|| panic!("{width}: the file is drawn in the panel: {shown:?}"));
        match files_columns(panel, None, true) {
            Columns::Both(tree) => assert_eq!(read, ReadSeen { panel, tree, file: panel - tree }, "{width}: the tree and the file side by side"),
            Columns::File => assert_eq!(read, ReadSeen { panel, tree: 0.0, file: panel }, "{width}: the file in all the width of the tab"),
            Columns::Tree => panic!("{width}: a file is open"),
        }
        assert_eq!(matches!(files_columns(panel, None, true), Columns::File), alone, "{width}");
        // The file put away, the tab is the tree's again whatever its width.
        let closed = step(cx, &opened, |ws, window, cx| ws.preview_close(window, cx));
        assert_eq!(closed.read, None, "{width}: the file is away");
        assert_eq!(files_columns(closed.panel, None, false), if alone { Columns::Tree } else { Columns::Both(tree_width(None, closed.panel)) }, "{width}: what the tab shows without a file");
    }
}

#[gpui_kit::test]
fn the_tree_is_taken_to_the_file_down_its_folders_and_a_file_of_another_project_leaves_the_tree_as_it_is(cx: &mut TestAppContext) {
    let project = project("in-panel-reveal");
    let inner = project.root.join("src/deep/inner.rs");
    let opened = open(cx, &project.root, 1280.0, &[1], &[]);
    let listed = |cx: &mut TestAppContext, opened: &Opened, path: &Path| opened.2.read_with(cx, |ws, _| ws.files.tree.as_ref().and_then(|tree| tree.line_of(path)));
    assert_eq!(listed(cx, &opened, &inner), None, "the folders down to the file are shut: it has no row");
    ask(cx, &opened, 1, &inner);
    settle(cx, opened.1);
    assert!(listed(cx, &opened, &inner).is_some(), "the file asked for has its row: the folders down to it were opened");
    assert!(opened.2.read_with(cx, |ws, _| ws.files.revealing.is_none()), "and the tree is not taken again");
    // Another file of the project is a row too, and the first file's folders stay open.
    ask(cx, &opened, 1, &project.root.join("b.rs"));
    settle(cx, opened.1);
    assert!(listed(cx, &opened, &inner).is_some() && listed(cx, &opened, &project.root.join("b.rs")).is_some());
}

#[gpui_kit::test]
fn a_second_file_takes_the_place_of_the_first_in_the_same_panel_and_the_panes_stay_where_they_were(cx: &mut TestAppContext) {
    let project = project("in-panel-second");
    let (a, b) = (project.root.join("a.rs"), project.root.join("b.rs"));
    let opened = open(cx, &project.root, 1280.0, &[1], &[1]);
    let first = ask(cx, &opened, 1, &a);
    let second = ask(cx, &opened, 1, &b);
    assert_eq!(second.file.as_deref(), Some(b.as_path()), "the second file is the one that is open");
    assert_eq!((second.read, second.panel), (first.read, first.panel), "in the same place, as wide as the first");
    assert_eq!(second.panes, first.panes, "and the Thread did not move");
    let text = described(cx, &opened);
    assert!(text.contains("preview: b.rs") && !text.contains("preview: a.rs"), "the second file replaced the first: {text}");
}

#[gpui_kit::test]
fn a_file_that_is_gone_says_so_in_the_panel_with_its_head_where_the_file_would_be(cx: &mut TestAppContext) {
    let project = project("in-panel-gone");
    let gone = project.root.join("gone.rs");
    let opened = open(cx, &project.root, 1280.0, &[1], &[1]);
    let shown = ask(cx, &opened, 1, &gone);
    assert!(shown.open && shown.view == View::Files, "the panel is open on the Files: {shown:?}");
    assert!(shown.read.is_some_and(|read| read.panel == shown.panel), "what is said is drawn in the panel: {shown:?}");
    let words = said(cx, &opened);
    assert!(words.starts_with("said: "), "the file is not read, and the panel says why: {words}");
    let text = described(cx, &opened);
    assert!(text.contains("preview: gone.rs") && text.contains("not shown"), "{text}");
    assert!(text.contains("viewer: in the panel"), "{text}");
}

#[gpui_kit::test]
fn the_file_is_the_panels_so_shutting_the_panel_puts_it_away_and_the_panel_opens_again_on_the_tree(cx: &mut TestAppContext) {
    let project = project("in-panel-shut");
    let opened = open(cx, &project.root, 1280.0, &[1], &[1]);
    let alone = seen(cx, &opened);
    let shown = ask(cx, &opened, 1, &project.root.join("a.rs"));
    assert!(shown.file.is_some() && shown.panel > 0.0);
    let shut = step(cx, &opened, |ws, window, cx| ws.toggle_files(window, cx));
    assert!(!shut.open && shut.file.is_none() && shut.read.is_none(), "shut, with nothing open that nothing draws: {shut:?}");
    assert_eq!(shut.panes, alone.panes, "the Thread has all of its room");
    let again = step(cx, &opened, |ws, window, cx| ws.toggle_files(window, cx));
    assert!(again.open && again.view == View::Files && again.file.is_none() && again.read.is_none(), "opened again, it is the tree: {again:?}");
    assert_eq!(again.panes, shown.panes);
}

#[gpui_kit::test]
fn escape_puts_the_file_away_and_leaves_the_panel_and_the_keyboard_goes_back_to_the_pane(cx: &mut TestAppContext) {
    let project = project("in-panel-escape");
    let opened = open(cx, &project.root, 1280.0, &[1], &[1]);
    let shown = ask(cx, &opened, 1, &project.root.join("a.rs"));
    assert!(shown.read.is_some(), "the file is in the panel: {shown:?}");
    let (handle, view) = (opened.1, &opened.2);
    let held = cx.update_window(handle, |_, window, cx| view.read(cx).peek_focus.contains_focused(window, cx)).unwrap();
    assert!(held, "the file that was asked for has the keyboard");
    cx.simulate_keystrokes(handle, "escape");
    settle(cx, handle);
    let gone = seen(cx, &opened);
    assert!(gone.open && gone.view == View::Files && gone.panel == shown.panel, "the panel stays as it was: {gone:?}");
    assert!(gone.file.is_none() && gone.read.is_none(), "and the file is away: {gone:?}");
    let held = cx.update_window(handle, |_, window, cx| view.read(cx).peek_focus.contains_focused(window, cx)).unwrap();
    assert!(!held, "the keyboard is not in a file that is not there");
}

#[gpui_kit::test]
fn back_and_forward_go_to_the_files_that_were_read_in_the_panel_and_a_place_with_no_file_puts_the_file_away(cx: &mut TestAppContext) {
    let project = project("in-panel-back");
    let (a, b) = (project.root.join("a.rs"), project.root.join("b.rs"));
    let opened = open(cx, &project.root, 1280.0, &[1], &[1]);
    ask(cx, &opened, 1, &a);
    ask(cx, &opened, 1, &b);
    let back = step(cx, &opened, |ws, window, cx| ws.nav_go(false, window, cx));
    assert_eq!(back.file.as_deref(), Some(a.as_path()), "Back is the first file, read in the panel again: {back:?}");
    assert!(back.open && back.view == View::Files && back.read.is_some());
    let forward = step(cx, &opened, |ws, window, cx| ws.nav_go(true, window, cx));
    assert_eq!(forward.file.as_deref(), Some(b.as_path()), "and Forward is the second");
    // A place that had no file: the file is put away and the panel stays.
    let shut = step(cx, &opened, |ws, window, cx| ws.preview_close(window, cx));
    assert!(shut.file.is_none() && shut.open);
    let mut file_gone = None;
    for _ in 0..3 {
        let now = step(cx, &opened, |ws, window, cx| ws.nav_go(false, window, cx));
        if now.file.is_none() {
            file_gone = Some(now);
            break;
        }
    }
    let file_gone = file_gone.expect("Back reaches a place that had no file");
    assert!(file_gone.open && file_gone.view == View::Files, "the panel is as it was: {file_gone:?}");
}

#[gpui_kit::test]
fn add_to_prompt_writes_to_the_line_of_the_thread_that_asked_and_not_to_the_one_that_has_the_keys(cx: &mut TestAppContext) {
    let project = project("in-panel-add");
    let a = project.root.join("a.rs");
    let opened = open(cx, &project.root, 1320.0, &[1, 2, 3], &[2, 3]);
    ask(cx, &opened, 2, &a);
    // The person goes into the other Thread while the file is in the panel.
    step(cx, &opened, |ws, _, _| ws.tabs[0].focused = 3);
    let sent = step(cx, &opened, |ws, window, cx| ws.preview_send(window, cx));
    assert!(sent.file.is_none(), "the words went and the file is put away: {sent:?}");
    let (first, other) = opened.2.read_with(cx, |ws, cx| {
        (ws.panes[&2].chat.as_ref().expect("a Thread").read(cx).draft(cx), ws.panes[&3].chat.as_ref().expect("a Thread").read(cx).draft(cx))
    });
    assert!(first.contains("a.rs"), "the Thread that asked has the file's name on its line: {first:?}");
    assert!(other.is_empty(), "the other Thread has nothing: {other:?}");
}

#[gpui_kit::test]
fn a_file_asked_for_from_a_terminal_and_one_asked_for_from_a_thread_are_read_in_the_same_place(cx: &mut TestAppContext) {
    let project = project("in-panel-terminal");
    let a = project.root.join("a.rs");
    // Pane 1 is a terminal, pane 2 a Thread: neither covers the other, and the file is in the panel whoever asked.
    let opened = open(cx, &project.root, 1320.0, &[1, 2], &[2]);
    step(cx, &opened, |ws, window, cx| ws.toggle_files(window, cx));
    let alone = seen(cx, &opened);
    for from in [1, 2] {
        let shown = ask(cx, &opened, from, &a);
        assert!(shown.read.is_some_and(|read| read.panel == shown.panel), "asked for from pane {from}: in the panel: {shown:?}");
        assert_eq!(shown.panes, alone.panes, "asked for from pane {from}: no pane gave up room");
    }
}

// MENDED to the new fact (the diff pack, his A1089a): the width that a file once had beside its Thread is no field of the layout any more, so the state is read from the text of a layout that has the key, and
// the window neither keeps it nor writes it back.
#[gpui_kit::test]
fn a_state_that_kept_a_width_for_the_viewer_still_loads_and_the_window_lets_the_width_go_and_lies_as_it_does_without_one(cx: &mut TestAppContext) {
    let project = project("in-panel-state");
    let a = project.root.join("a.rs");
    {
        let state: crate::config::State = serde_json::from_str(r#"{"files":true,"files_width":380.0,"viewer_width":512.0}"#).expect("a layout with the old key is read");
        assert!(state.files && state.files_width == Some(380.0), "the rest of the layout is read: {state:?}");
        let (_guard, _handle, view) = window(cx, move |window, cx| {
            let session = Session::connect(false).expect("test session");
            session.close();
            let machines = cx.new(|_| Machines::new("here".into(), Vec::new()));
            let scheme = crate::theme::schemes::default_for(crate::theme::Appearance::Dark);
            Workspace::new(scheme, crate::config::Config::default(), session, state, None, machines, window, cx)
        });
        view.read_with(cx, |ws, cx| {
            let written = serde_json::to_string(&ws.state(cx)).expect("a layout is written");
            assert!(!written.contains("viewer_width"), "the width is let go and not written back: {written}");
        });
    }
    // The window has no part for it: a file lies in the panel as it does with any other layout.
    let opened = open(cx, &project.root, 1280.0, &[1], &[1]);
    let shown = ask(cx, &opened, 1, &a);
    assert!(shown.read.is_some_and(|read| read.panel == shown.panel), "the file is in the panel: {shown:?}");
}
