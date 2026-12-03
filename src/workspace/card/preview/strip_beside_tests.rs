//! The strip of a Thread's own messages (`chat_ui::history_rail`) where the Thread's left edge is not the window's: a split's second pane, and a Thread that has the panel beside it with
//! a file open in it. It stands at the LEFT of its own pane in both (way A of `design12_message_rail_left`, built by `build13_message_rail_left`), clear of the divider that is at the
//! pane's left in the first; its card comes at its right and stays in the pane, never over the file. The panes are stand-ins (a closed session, nothing is spawned); a pane is a Thread
//! when it has heard a conversation. The strip alone, in a window of its own, is `chat_ui::window_tests::strip_left`.

use super::*;
use crate::chat::{Event, How};
use crate::workspace::door_tests::{quiet_workspace, tab_of};
use crate::workspace::popover_kit::window;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::collections::BTreeMap;

type Opened = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);
type Boxes = BTreeMap<String, (f32, f32, f32, f32)>;

/// The folder that the stand-in tree is of.
const ROOT: &str = "/tmp/strip-beside-tests";

// The numbers of the strip, as `chat_ui::history_rail` has them (private there): a change of one is a change of where the strip stands and
// these tests are the place that says so.
/// How far in from its pane's left edge the strip's frame stands.
const STRIP_INSET: f32 = 8.0;
/// The frame's width.
const STRIP_FRAME: f32 = 28.0;
/// The gap between the frame and the card.
const STRIP_GAP: f32 = 8.0;
/// The card's width.
const STRIP_CARD: f32 = 300.0;

/// What a program that began a conversation of `turns` turns would have told: his message and a long answer in each, so that the Thread is
/// taller than its pane and has a strip.
fn conversation(pane: PaneId, turns: usize) -> Vec<Event> {
    let mut said = vec![
        Event::Reset,
        Event::Hello { who: "Claude".into(), cwd: format!("{ROOT}/{pane}"), ready: true, session: Some(format!("strip-{pane}")) },
    ];
    for n in 0..turns {
        said.push(Event::User { text: format!("message {n}"), queued: false, files: Vec::new() });
        let answer: Vec<String> = (0..5).map(|line| format!("Answer {n}, paragraph {line}: what was found in the files, in a few words.")).collect();
        said.push(Event::Said { text: answer.join("\n\n"), fresh: true });
        said.push(Event::Done { how: How::Fine, words: "done".into(), secs: 1 });
    }
    said
}

/// A window of `size` points with one tab of the panes `ids` side by side (`tab_of`'s row), the pane `thread` showing a Thread of eight turns, and
/// a stand-in tree of `ROOT` for the files. No panel is open.
fn open(cx: &mut TestAppContext, size: (f32, f32), ids: &[PaneId], thread: PaneId) -> Opened {
    let ids: Vec<PaneId> = ids.to_vec();
    let (guard, handle, view) = window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &ids, "one", window, cx);
        ws.active = 0;
        ws.files.tree = Some(crate::files::Tree::far(PathBuf::from(ROOT)));
        ws
    });
    cx.update(|cx| {
        let terminal = view.read(cx).panes[&thread].terminal.clone();
        terminal.update(cx, |terminal, cx| terminal.hears(&conversation(thread, 8), cx));
    });
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(gpui_kit::px(size.0), gpui_kit::px(size.1)));
        window.bounds_changed(cx);
    })
    .unwrap();
    settle(cx, handle);
    (guard, handle, view)
}

/// The window drawn until what the strip measures has settled, and the Thread has laid its rows out again for what it measured.
fn settle(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    for _ in 0..6 {
        cx.update_window(handle, |_, window, cx| window.render_frame(cx)).unwrap();
        cx.run_until_parked();
    }
}

/// The boxes of what is drawn and named now: x, y, width, height.
fn drawn(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Boxes {
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        crate::probe::forget();
        window.render_frame(cx);
        crate::probe::all()
            .lines()
            .filter_map(|line| {
                let (name, rest) = line.split_once(": ")?;
                let mut nums = rest.split_whitespace().filter_map(|n| n.parse::<f32>().ok());
                Some((name.to_string(), (nums.next()?, nums.next()?, nums.next()?, nums.next()?)))
            })
            .collect()
    })
    .unwrap()
}

/// The rectangle of each pane as the tab lays it out.
fn panes(cx: &mut TestAppContext, opened: &Opened) -> Vec<(PaneId, crate::layout::Rect)> {
    opened.2.read_with(cx, |ws, _| ws.layout.panes.to_vec())
}

fn pane_of(all: &[(PaneId, crate::layout::Rect)], id: PaneId) -> crate::layout::Rect {
    all.iter().find(|(pane, _)| *pane == id).unwrap_or_else(|| panic!("pane {id} is not drawn")).1
}

/// The pointer comes onto the middle of the strip's frame and the window settles: the frame, and what is drawn then.
fn point_on_the_strip(cx: &mut TestAppContext, handle: AnyWindowHandle) -> ((f32, f32, f32, f32), Boxes) {
    let frame = *drawn(cx, handle).get("history-rail").expect("the Thread has a strip");
    let (x, y) = (frame.0 + frame.2 / 2.0, frame.1 + frame.3 / 2.0);
    cx.update_window(handle, |_, window, cx| {
        let event = gpui_kit::MouseMoveEvent { position: gpui_kit::point(gpui_kit::px(x), gpui_kit::px(y)), pressed_button: None, modifiers: gpui_kit::Modifiers::none() };
        window.dispatch_event(gpui_kit::PlatformInput::MouseMove(event), cx);
    })
    .unwrap();
    settle(cx, handle);
    (frame, drawn(cx, handle))
}

/// Where the words of the Thread are: from the left of the leftmost to the right of the rightmost of what the agent said and of his own
/// messages' cards, as they are drawn.
fn words(all: &Boxes) -> (f32, f32) {
    let said: Vec<&(f32, f32, f32, f32)> = all.iter().filter(|(name, _)| name.starts_with("chat-said-") || name.starts_with("msg-box-")).map(|(_, b)| b).collect();
    assert!(!said.is_empty(), "some words are in view: {:?}", all.keys().collect::<Vec<_>>());
    (said.iter().map(|b| b.0).fold(f32::MAX, f32::min), said.iter().map(|b| b.0 + b.2).fold(f32::MIN, f32::max))
}

#[gpui_kit::test]
fn the_strip_of_a_split_s_second_pane_stands_at_the_left_of_that_pane_clear_of_the_divider(cx: &mut TestAppContext) {
    // Two panes side by side in a window of 2100: the first is a shell, the second is a Thread, and it is 1000 points or so wide, so the margin beside its column holds the strip (b4725: in a pane
    // whose margin cannot hold it there is none, which is `chat_ui::window_tests::strip_narrow`; it was a window of 1320 with a second pane of 640 and the words gave way).
    let opened = open(cx, (2100.0, 900.0), &[1, 2], 2);
    let (_, handle, _) = &opened;
    let all = panes(cx, &opened);
    let (first, second) = (pane_of(&all, 1), pane_of(&all, 2));
    assert!(second.x >= first.right(), "pane 2 is at the right of pane 1, with the divider between: {first:?} {second:?}");
    assert!(second.w >= 900.0, "a pane whose margin holds the strip: {second:?}");

    let seen = drawn(cx, *handle);
    let room = *seen.get("chat-transcript").expect("the Thread's room is drawn");
    assert!(room.0 >= second.x && room.0 + room.2 <= second.right() + 0.5, "the Thread's room is in the second pane: {room:?} in {second:?}");
    let frame = *seen.get("history-rail").unwrap_or_else(|| panic!("the Thread of the second pane has a strip: {:?}", seen.keys().collect::<Vec<_>>()));
    assert!((frame.0 - (room.0 + STRIP_INSET)).abs() <= 0.5, "the frame stands {STRIP_INSET} points in from the left edge of ITS Thread: {frame:?} in {room:?}");
    assert_eq!(frame.2, STRIP_FRAME, "and it is {STRIP_FRAME} points wide");
    assert!(frame.0 - first.right() >= STRIP_INSET, "so it is at least that far from the divider's gap and the first pane: {frame:?} and {first:?}");
    let (left, right) = words(&seen);
    assert!(left >= frame.0 + frame.2, "the words begin after the strip's frame, in the margin: {left} and {frame:?}");
    assert!(right <= room.0 + room.2 - 16.0 + 0.5, "and leave the scroll bar's track at the right alone: {right} in {room:?}");

    // The card comes at the strip's right and stays in the pane.
    let (frame, open) = point_on_the_strip(cx, *handle);
    let card = *open.get("history-card").unwrap_or_else(|| panic!("a pointer on the strip brings the card: {:?}", open.keys().collect::<Vec<_>>()));
    assert_eq!(card.2, STRIP_CARD);
    assert!((card.0 - (frame.0 + frame.2) - STRIP_GAP).abs() <= 0.5, "{STRIP_GAP} points to the right of the frame: {card:?} {frame:?}");
    assert!(card.0 + card.2 <= room.0 + room.2, "inside its own Thread: {card:?} in {room:?}");
    assert!(card.0 >= first.right(), "and not over the first pane: {card:?} and {first:?}");
}

#[gpui_kit::test]
fn the_card_of_the_strip_of_a_thread_that_has_the_panel_with_a_file_beside_it_stays_in_the_thread_and_never_goes_over_the_file(cx: &mut TestAppContext) {
    // One pane the width of the window, a Thread; a file that it asked for is read in the panel, which takes its half of the room and leaves the Thread the left of its pane: a window of 2400, so
    // that the Thread keeps a margin that holds the strip (b4725).
    let opened = open(cx, (2400.0, 900.0), &[1], 1);
    let (_, handle, view) = &opened;
    cx.update_window(*handle, |_, window, cx| {
        view.update(cx, |ws, cx| {
            ws.tabs[0].focused = 1;
            ws.preview_open(&PathBuf::from(ROOT).join("a.rs"), window, cx);
        });
    })
    .unwrap();
    settle(cx, *handle);
    let beside = drawn(cx, *handle);
    let read = *beside.get("files-read").unwrap_or_else(|| panic!("the file is read in the panel: {:?}", beside.keys().collect::<Vec<_>>()));
    let thread = pane_of(&panes(cx, &opened), 1);
    assert!(thread.right() <= read.0, "the Thread ends before the file does: {thread:?} and the file at {read:?}");
    let frame = *beside.get("history-rail").unwrap_or_else(|| panic!("the strip is there with a file in the panel: {:?}", beside.keys().collect::<Vec<_>>()));
    assert!(frame.0 >= thread.x && frame.0 + frame.2 <= thread.right(), "the strip's frame is in the Thread: {frame:?} in {thread:?}");

    let (_, open) = point_on_the_strip(cx, *handle);
    let card = *open.get("history-card").unwrap_or_else(|| panic!("a pointer on the strip brings the card: {:?}", open.keys().collect::<Vec<_>>()));
    assert!(card.0 + card.2 <= thread.right(), "the card is in the Thread, never over the file: {card:?} in {thread:?}");
}
