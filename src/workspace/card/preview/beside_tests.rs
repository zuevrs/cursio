//! The file read beside the Thread that asked for it (`workspace::file_beside`), in a window of GPUI's test platform: where the panes of a
//! tab stand while a file is open, whose line `Add to prompt` writes to, what the divider does, and what shutting the Files panel does to
//! a file. The panes are stand-ins (a closed session, nothing is spawned); a pane is a Thread when it has heard a conversation.

use super::*;
use crate::chat::Event;
use crate::workspace::door_tests::{quiet_workspace, tab_of};
use crate::workspace::file_beside::{BESIDE_LEAST, FILE_LEAST, THREAD_LEAST};
use crate::workspace::popover_kit::window;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};

type Opened = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

/// The folder that the stand-in tree is of (the Files panel, once it is open, looks at the folder of the pane instead).
const ROOT: &str = "/tmp/beside-tests";

/// What a program that began a conversation would have told.
fn conversation(pane: PaneId) -> Vec<Event> {
    vec![
        Event::Reset,
        Event::Hello { who: "Claude".into(), cwd: format!("{ROOT}/{pane}"), ready: true, session: Some(format!("beside-{pane}")) },
        Event::User { text: "show me the code".into(), queued: false, files: Vec::new() },
        Event::Started,
        Event::Said { text: "Here it is.".into(), fresh: true },
        Event::Done { how: crate::chat::How::Fine, words: "done".into(), secs: 1 },
    ]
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

/// A window of `size` points with one tab of the panes `ids` one over the other, the ones in `threads` showing a Thread, and a stand-in
/// tree of `ROOT` for the files. No panel is open.
fn open(cx: &mut TestAppContext, size: (f32, f32), ids: &[PaneId], threads: &[PaneId]) -> Opened {
    let ids: Vec<PaneId> = ids.to_vec();
    let (guard, handle, view) = window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &ids, "one", window, cx);
        ws.tabs[0].root = stacked(&ids);
        ws.active = 0;
        ws.files.tree = Some(crate::files::Tree::far(PathBuf::from(ROOT)));
        ws
    });
    cx.update(|cx| {
        for id in threads {
            let terminal = view.read(cx).panes[id].terminal.clone();
            terminal.update(cx, |terminal, cx| terminal.hears(&conversation(*id), cx));
        }
    });
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(gpui_kit::px(size.0), gpui_kit::px(size.1)));
        window.bounds_changed(cx);
        window.render_frame(cx);
        window.render_frame(cx);
    })
    .unwrap();
    (guard, handle, view)
}

/// The window after a step: it is drawn twice, then read.
fn step(cx: &mut TestAppContext, opened: &Opened, what: impl FnOnce(&mut Workspace, &mut Window, &mut Context<Workspace>)) -> Rects {
    let (_, handle, view) = opened;
    let mut out = None;
    cx.update_window(*handle, |_, window, cx| {
        view.update(cx, |ws, cx| what(ws, window, cx));
        window.render_frame(cx);
        window.render_frame(cx);
        let ws = view.read(cx);
        out = Some(Rects {
            of: ws.layout.panes.to_vec(),
            seen: ws.files.beside_seen.get(),
            previewing: ws.previewing(),
        });
    })
    .unwrap();
    out.expect("a step")
}

/// What a frame drew: the rectangle of each pane, and where the file was read, if beside.
struct Rects {
    of: Vec<(PaneId, Rect)>,
    seen: Option<crate::workspace::file_beside::Beside>,
    previewing: bool,
}

impl Rects {
    fn pane(&self, id: PaneId) -> Rect {
        self.of.iter().find(|(pane, _)| *pane == id).unwrap_or_else(|| panic!("pane {id} is not drawn")).1
    }
}

/// `step` for a file of the folder that the tree is of, which the pane in front asks for.
fn ask(cx: &mut TestAppContext, opened: &Opened, from: PaneId, name: &str) -> Rects {
    let name = name.to_string();
    step(cx, opened, move |ws, window, cx| {
        ws.tabs[0].focused = from;
        let root = ws.files.tree.as_ref().map_or_else(|| PathBuf::from(ROOT), |tree| tree.root().to_path_buf());
        ws.preview_open(&root.join(&name), window, cx);
    })
}

fn nothing(_: &mut Workspace, _: &mut Window, _: &mut Context<Workspace>) {}

#[gpui_kit::test]
fn a_file_asked_for_by_a_thread_is_read_beside_it_and_closing_it_gives_the_pane_back(cx: &mut TestAppContext) {
    let opened = open(cx, (1320.0, 900.0), &[1, 2], &[2]);
    let before = step(cx, &opened, nothing);
    assert!(before.seen.is_none() && !before.previewing);
    assert!(opened.2.read_with(cx, |ws, _| ws.panes[&2].shows_chat()), "pane 2 is a Thread");
    let (shell, thread) = (before.pane(1), before.pane(2));
    // The margins are the gutter of 8 at each side of a window of a Mac in either style (design34: Classic's were `INSET`, 12, and this said 1296).
    assert_eq!(thread.w, 1320.0 - 2.0 * crate::design::GLASS_GUTTER, "the Thread is as wide as the window less its margins");

    let beside = ask(cx, &opened, 2, "a.rs");
    let seen = beside.seen.expect("a Thread that has the room reads the file beside it");
    assert_eq!(seen.asker, 2);
    assert_eq!(seen.room, thread, "the room is the pane as the tab lays it out");
    assert_eq!(beside.pane(2), seen.thread, "the Thread keeps the left of its pane");
    assert_eq!(seen.thread.w + GAP + seen.file.w, thread.w, "the Thread, the gap and the file are the pane");
    assert_eq!((seen.file.x, seen.file.y, seen.file.h), (thread.right() - seen.file.w, thread.y, thread.h));
    assert!(seen.thread.w >= THREAD_LEAST && seen.file.w >= FILE_LEAST);
    assert_eq!(beside.pane(1), shell, "no other pane of the tab moves");

    // Closing the file (what the cross and Esc do) gives the Thread its whole pane.
    let closed = step(cx, &opened, |ws, window, cx| ws.preview_close(window, cx));
    assert!(closed.seen.is_none() && !closed.previewing);
    assert_eq!(closed.pane(2), thread);
    assert_eq!(closed.pane(1), shell);
}

#[gpui_kit::test]
fn a_file_asked_for_with_the_keys_in_a_terminal_covers_the_panes_as_it_always_did(cx: &mut TestAppContext) {
    let opened = open(cx, (1320.0, 900.0), &[1, 2], &[2]);
    let before = step(cx, &opened, nothing);
    let covered = ask(cx, &opened, 1, "a.rs");
    assert!(covered.previewing, "the file is open");
    assert!(covered.seen.is_none(), "no Thread asked for it: it is not beside any");
    assert_eq!((covered.pane(1), covered.pane(2)), (before.pane(1), before.pane(2)), "and no pane gave up room");
}

#[gpui_kit::test]
fn the_pane_gives_room_from_the_two_least_widths_and_the_gap_and_not_a_point_less(cx: &mut TestAppContext) {
    // No panel is open: the panes are the window less the margins at each side, the gutter of 8 (design34: Classic's were `INSET`, 12).
    let margins = 2.0 * crate::design::GLASS_GUTTER;
    for (window, beside) in [(BESIDE_LEAST + margins, true), (BESIDE_LEAST + margins - 1.0, false), (640.0, false)] {
        let opened = open(cx, (window, 900.0), &[1, 2], &[2]);
        let shown = ask(cx, &opened, 2, "a.rs");
        assert_eq!(shown.seen.is_some(), beside, "window {window}: panes of {}", window - margins);
        if beside {
            let seen = shown.seen.unwrap();
            assert_eq!((seen.thread.w, seen.file.w), (THREAD_LEAST, FILE_LEAST), "the pane that is just wide enough has one way to be shared");
        }
    }
}

#[gpui_kit::test]
fn a_pane_that_is_too_low_keeps_the_old_form_whatever_its_width(cx: &mut TestAppContext) {
    // Three panes one over the other in a window of 700 points: each is far under the height that a field and a head need.
    let opened = open(cx, (1600.0, 700.0), &[1, 2, 3], &[3]);
    let shown = ask(cx, &opened, 3, "a.rs");
    assert!(shown.previewing && shown.seen.is_none(), "a pane {} high has no room beside", shown.pane(3).h);
}

#[gpui_kit::test]
fn a_second_file_takes_the_place_of_the_first_and_one_asked_for_by_another_thread_goes_to_that_thread(cx: &mut TestAppContext) {
    let opened = open(cx, (1320.0, 1300.0), &[1, 2, 3], &[2, 3]);
    let before = step(cx, &opened, nothing);
    let first = ask(cx, &opened, 2, "a.rs");
    assert_eq!(first.seen.map(|seen| seen.asker), Some(2));
    // The same Thread asks again: the one file is the other, in the same place.
    let second = ask(cx, &opened, 2, "b.rs");
    assert_eq!(second.seen, first.seen, "a second file is beside the same Thread, as wide as the first");
    let said = opened.2.read_with(cx, |ws, _| {
        let mut said = String::new();
        ws.preview_describe(&mut said);
        said
    });
    assert!(said.contains("b.rs") && !said.contains("a.rs"), "the second file replaced the first: {said}");
    // The other Thread asks: the file goes to its side and the first Thread has its pane back.
    let other = ask(cx, &opened, 3, "c.rs");
    assert_eq!(other.seen.map(|seen| seen.asker), Some(3));
    assert_eq!(other.pane(2), before.pane(2), "the Thread that does not read the file has all of its pane");
    assert!(other.pane(3).w < before.pane(3).w, "the one that does has less");
    assert_eq!(other.pane(1), before.pane(1));
}

#[gpui_kit::test]
fn add_to_prompt_writes_to_the_line_of_the_thread_that_asked_and_not_to_the_one_that_has_the_keys(cx: &mut TestAppContext) {
    let opened = open(cx, (1320.0, 1300.0), &[1, 2, 3], &[2, 3]);
    ask(cx, &opened, 2, "a.rs");
    // The person goes into the other Thread while the file is beside the first.
    step(cx, &opened, |ws, _, _| ws.tabs[0].focused = 3);
    let sent = step(cx, &opened, |ws, window, cx| ws.preview_send(window, cx));
    assert!(!sent.previewing, "the words went and the file is put away, as it was");
    let (first, other) = opened.2.read_with(cx, |ws, cx| {
        (ws.panes[&2].chat.as_ref().expect("a Thread").read(cx).draft(cx), ws.panes[&3].chat.as_ref().expect("a Thread").read(cx).draft(cx))
    });
    assert!(first.contains("a.rs"), "the Thread that asked has the file's name on its line: {first:?}");
    assert!(other.is_empty(), "the other Thread has nothing: {other:?}");
}

#[gpui_kit::test]
fn the_divider_gives_the_file_what_the_pointer_makes_it_within_the_least_widths_and_the_width_is_kept_for_the_window(cx: &mut TestAppContext) {
    let opened = open(cx, (1320.0, 900.0), &[1, 2], &[2]);
    let first = ask(cx, &opened, 2, "a.rs").seen.expect("beside");
    let room = first.room;
    // Pressed with the file as wide as it is, and the pointer taken 100 points to the left: the file is 100 wider.
    let at = first.thread.right() + 4.0;
    let made = step(cx, &opened, move |ws, _, cx| {
        ws.files.viewer_press = Some((at, first.file.w));
        ws.drag_viewer(at - 100.0, cx);
    })
    .seen
    .expect("beside");
    assert_eq!(made.file.w, first.file.w + 100.0);
    assert_eq!(made.thread.w + GAP + made.file.w, room.w);
    // Past the least of either: it stops there.
    let far_left = step(cx, &opened, move |ws, _, cx| ws.drag_viewer(-5000.0, cx)).seen.expect("beside");
    assert_eq!((far_left.thread.w, far_left.file.w), (THREAD_LEAST, room.w - GAP - THREAD_LEAST));
    let far_right = step(cx, &opened, move |ws, _, cx| ws.drag_viewer(5000.0, cx)).seen.expect("beside");
    assert_eq!(far_right.file.w, FILE_LEAST);
    // What was made is what the window keeps for next time, and a window that begins with it has it.
    let kept = opened.2.read_with(cx, |ws, cx| ws.state(cx).viewer_width);
    assert_eq!(kept, Some(FILE_LEAST));
    let again = step(cx, &opened, |ws, window, cx| {
        ws.preview_close(window, cx);
        ws.files.viewer_press = None;
    });
    assert!(again.seen.is_none());
    let reopened = ask(cx, &opened, 2, "b.rs").seen.expect("beside");
    assert_eq!(reopened.file.w, FILE_LEAST, "the width that was made is still the file's when another file is read");
    // Given up (what pressing the divider twice does): the file has its share again.
    let share = step(cx, &opened, |ws, _, _| ws.files.viewer_width = None).seen.expect("beside");
    assert_eq!(share.file.w, first.file.w);
    assert_eq!(opened.2.read_with(cx, |ws, cx| ws.state(cx).viewer_width), None, "and there is nothing to keep");
}

#[gpui_kit::test]
fn the_width_that_was_made_is_the_files_in_a_window_that_begins_with_it(cx: &mut TestAppContext) {
    let (_guard, handle, view) = window(cx, |window, cx| {
        let session = Session::connect(false).expect("test session");
        session.close();
        let machines = cx.new(|_| Machines::new("here".into(), Vec::new()));
        let scheme = crate::theme::schemes::default_for(crate::theme::Appearance::Dark);
        let state = crate::config::State { viewer_width: Some(512.0), ..crate::config::State::default() };
        Workspace::new(scheme, Config::default(), session, state, None, machines, window, cx)
    });
    cx.update_window(handle, |_, _, cx| {
        assert_eq!(view.read(cx).files.viewer_width, Some(512.0));
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_files_panel_shut_leaves_a_file_that_is_then_beside_its_thread_and_puts_away_one_that_would_cover_the_panes(cx: &mut TestAppContext) {
    // 990 wide with the panel open: 714 of panes, no room beside, the file covers them. Shut, the panes are 966 and the file is beside.
    let wide = open(cx, (990.0, 900.0), &[1, 2], &[2]);
    step(cx, &wide, |ws, window, cx| ws.toggle_files(window, cx));
    let covering = ask(cx, &wide, 2, "a.rs");
    assert!(covering.previewing && covering.seen.is_none(), "with the panel open the file covers the panes");
    let kept = step(cx, &wide, |ws, window, cx| ws.toggle_files(window, cx));
    assert!(kept.previewing, "shutting the panel leaves the file");
    assert_eq!(kept.seen.map(|seen| seen.asker), Some(2), "and it is beside the Thread now");
    // The panel opened again takes the room: the file covers the panes again, and is still open.
    let reopened = step(cx, &wide, |ws, window, cx| ws.toggle_files(window, cx));
    assert!(reopened.previewing && reopened.seen.is_none());
    // The windows of the tests take turns, and the first lets go of its turn before the next window is opened.
    drop(wide);

    // 800 wide: the panes are 776 shut as well, so the file goes with the panel as it always did.
    let narrow = open(cx, (800.0, 900.0), &[1, 2], &[2]);
    step(cx, &narrow, |ws, window, cx| ws.toggle_files(window, cx));
    ask(cx, &narrow, 2, "a.rs");
    let gone = step(cx, &narrow, |ws, window, cx| ws.toggle_files(window, cx));
    assert!(!gone.previewing, "a file that would cover the panes is put away with the panel");
}

#[gpui_kit::test]
fn the_divider_is_as_big_as_a_thing_that_is_pressed(cx: &mut TestAppContext) {
    let opened = open(cx, (1320.0, 900.0), &[1, 2], &[2]);
    ask(cx, &opened, 2, "a.rs");
    let (_, handle, _) = &opened;
    cx.update_window(*handle, |_, window, cx| {
        window.render_frame(cx);
        crate::probe::forget();
        window.render_frame(cx);
        let all = crate::probe::all();
        assert!(all.lines().any(|line| line.starts_with("viewer-edge")), "the divider is drawn and named:\n{all}");
        let small: Vec<String> = crate::controls::under_hit(&[]).into_iter().filter(|line| line.contains("viewer-edge")).collect();
        assert!(small.is_empty(), "the divider's grip is under {} points: {small:?}", crate::controls::HIT);
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_path_pressed_in_a_tool_row_opens_the_file_beside_the_thread_without_opening_the_files_panel_and_covers_it_when_the_panel_is_open(
    cx: &mut TestAppContext,
) {
    // 990 wide with both docks shut (and even before any panel has built a tree): a path pressed in a tool row (`ChatEvent::OpenFile`)
    // opens the file beside the Thread and leaves the Files panel shut.
    let opened = open(cx, (990.0, 900.0), &[1, 2], &[2]);
    step(cx, &opened, |ws, _, _| ws.files.tree = None);
    assert!(!opened.2.read_with(cx, |ws, _| ws.files.open), "the Files panel starts shut");

    let file = PathBuf::from(ROOT).join("2/src/lib.rs");
    let chat = opened.2.read_with(cx, |ws, _| ws.panes[&2].chat.as_ref().expect("a Thread").clone());
    cx.update(|cx| {
        chat.update(cx, |_, cx| cx.emit(crate::chat_ui::ChatEvent::OpenFile(file.clone())));
    });
    let beside = step(cx, &opened, nothing);
    assert!(!opened.2.read_with(cx, |ws, _| ws.files.open), "a path pressed in a tool row does not open the Files panel");
    assert!(beside.previewing, "the file viewer is open");
    let seen = beside.seen.expect("at 990 wide with the docks shut, the file is read beside the Thread");
    assert_eq!(seen.asker, 2);

    // `Add to prompt` puts the file's path on the Thread's line, closes the file viewer, and the Files panel stays shut.
    let added = step(cx, &opened, |ws, window, cx| ws.preview_send(window, cx));
    assert!(!added.previewing && added.seen.is_none(), "Add to prompt closes the file");
    assert!(!opened.2.read_with(cx, |ws, _| ws.files.open), "the Files panel stays shut");
    let draft = opened.2.read_with(cx, |ws, cx| ws.panes[&2].chat.as_ref().expect("a Thread").read(cx).draft(cx));
    assert!(draft.contains("lib.rs"), "the path is on the Thread's line: {draft:?}");

    // When the right dock is already open at 990 wide, pressing a path in a tool row keeps the dock open and the file covers the Thread.
    step(cx, &opened, |ws, window, cx| {
        ws.files.tree = Some(crate::files::Tree::far(PathBuf::from(ROOT)));
        ws.toggle_files(window, cx);
    });
    assert!(opened.2.read_with(cx, |ws, _| ws.files.open), "the right dock is open");
    // An open panel looks at the folder of the pane in front, and the stand-in tree is gone after its first frame (a stand-in terminal has no
    // folder, so it is the one the test runs in): the path that is pressed is a file of the project that the panel shows.
    let root = opened.2.read_with(cx, |ws, _| ws.files.tree.as_ref().map(|tree| tree.root().to_path_buf())).expect("the open panel has a tree");
    cx.update(|cx| {
        chat.update(cx, |_, cx| cx.emit(crate::chat_ui::ChatEvent::OpenFile(root.join("src/main.rs"))));
    });
    let over = step(cx, &opened, nothing);
    assert!(opened.2.read_with(cx, |ws, _| ws.files.open), "the right dock stays open");
    assert!(
        over.previewing && over.seen.is_none(),
        "with the right dock open at 990 wide, the file covers the Thread (the panel's tree is of {root:?}): previewing {} seen {:?} panes {:?}",
        over.previewing,
        over.seen,
        over.of
    );
}

/// What a test that stands the panes on a sheet holds while it runs: the look is a flag of the thread that draws, and it goes back to cards when the test ends.
struct OnASheet;

impl Drop for OnASheet {
    fn drop(&mut self) {
        crate::design::sheet::set_surface(crate::config::PaneSurface::Cards);
    }
}

/// Which corners of a card are round, clockwise from the top left.
fn round_corners(radii: crate::design::continuous::Radii) -> [bool; 4] {
    [radii.top_left > 0.0, radii.top_right > 0.0, radii.bottom_right > 0.0, radii.bottom_left > 0.0]
}

#[gpui_kit::test]
fn on_a_sheet_the_ring_of_a_pane_and_the_file_beside_its_thread_follow_the_sheet_and_on_cards_they_are_round_at_all_four_with_the_gap_of_cards(cx: &mut TestAppContext) {
    use crate::workspace::sheet_look::Shape;
    for on_a_sheet in [false, true] {
        let opened = open(cx, (1320.0, 900.0), &[1, 2], &[2]);
        let _back = OnASheet;
        if on_a_sheet {
            step(cx, &opened, |ws, _, cx| {
                let mut config = ws.config.clone();
                config.pane_surface = crate::config::PaneSurface::Sheet;
                ws.apply_config(&config, cx);
            });
        }
        let view = opened.2.clone();
        let look = if on_a_sheet { "sheet" } else { "cards" };
        let alone = step(cx, &opened, nothing);
        let (above, below) = (alone.pane(1), alone.pane(2));
        let whole = view.read_with(cx, |ws, _| ws.card_radii(2));
        let mut wrong: Vec<String> = Vec::new();

        // The ring of a pane lies on the edge of its card: round at the corners where the card is round, square where it is square, and never rounder than the card.
        for pane in [1, 2] {
            let (card, ring) = view.read_with(cx, |ws, _| (ws.card_radii(pane), ws.ring_radii(pane)));
            if round_corners(ring) != round_corners(card) {
                wrong.push(format!("{look}: the ring of pane {pane} is round at {:?} and its card at {:?}", round_corners(ring), round_corners(card)));
            }
            if ring.top_left > card.top_left || ring.top_right > card.top_right || ring.bottom_right > card.bottom_right || ring.bottom_left > card.bottom_left {
                wrong.push(format!("{look}: the ring of pane {pane} is rounder than its card: {ring:?} of {card:?}"));
            }
        }

        // The file beside the Thread: the two are as far apart as two panes of the tab are, and together they wear the corners that the pane wore alone.
        let beside = ask(cx, &opened, 2, "a.rs");
        let seen = beside.seen.expect("a Thread that has the room reads the file beside it");
        let (apart, panes_apart) = (seen.file.x - seen.thread.right(), below.y - above.bottom());
        if (apart - panes_apart).abs() > 0.01 {
            wrong.push(format!("{look}: the Thread and the file are {apart} apart and two panes of the tab {panes_apart}"));
        }
        let (thread, file) = view.read_with(cx, |ws, _| (ws.card_radii(2), ws.preview_shape(seen.file)));
        if on_a_sheet {
            if (thread.top_left, thread.bottom_left) != (whole.top_left, whole.bottom_left) || (file.radii.top_right, file.radii.bottom_right) != (whole.top_right, whole.bottom_right) {
                wrong.push(format!("sheet: the Thread keeps the left corners of the pane and the file its right ones: {thread:?} and {:?} of {whole:?}", file.radii));
            }
            if (thread.top_right, thread.bottom_right, file.radii.top_left, file.radii.bottom_left) != (0.0, 0.0, 0.0, 0.0) {
                wrong.push(format!("sheet: a corner is round where the Thread and the file meet: {thread:?} and {:?}", file.radii));
            }
            if file.alone {
                wrong.push("sheet: the file has a line and a lift of its own, which a pane of a sheet has not".to_string());
            }
            // The lines of the sheet that the card of the file lies over are laid again over it: at the places where the sheet's own are (no name of them stands at a second place in a frame),
            // and cut at the edge of the file, so the seam above it runs along the whole of its width and no further.
            crate::probe::start_counting_places();
            step(cx, &opened, nothing);
            let twice: Vec<String> = crate::probe::names_at_two_places().into_iter().filter(|line| line.starts_with("sheet-")).collect();
            if !twice.is_empty() {
                wrong.push(format!("sheet: lines of the sheet stand at two places: {twice:?}"));
            }
            match crate::probe::visible_part("sheet-divider-0") {
                Some([x, _, w, _]) if (x - seen.file.x).abs() < 0.5 && (w - seen.file.w).abs() < 0.5 => {}
                other => wrong.push(format!("sheet: the seam above the file is not laid again over its whole width and no further ({:?}): {other:?}", seen.file)),
            }
        } else if file != Shape::CARD || thread != whole {
            wrong.push(format!("cards: the file is a card of its own, round at all four, as the Thread is: {file:?} and {thread:?}"));
        }
        // A file that covers the panes and is not beside a Thread is a card of the window on a sheet as well.
        let covering = view.read_with(cx, |ws, _| ws.preview_shape(Rect::new(0.0, 0.0, 300.0, 300.0)));
        if covering != Shape::CARD {
            wrong.push(format!("{look}: a file that covers the panes is a card of its own: {covering:?}"));
        }
        assert!(wrong.is_empty(), "{wrong:#?}");
    }
}
