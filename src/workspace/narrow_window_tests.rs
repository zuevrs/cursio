//! A window that is made narrow and wide again across its width rules keeps what is in its panes (`fix150`, b450). bb lost a pane's state
//! when its window crossed a width rule (#6291) and remounted views that were hidden (#6490, #6606). A pane here is a set of entities that the
//! window holds by the pane's number, so a layout that is drawn again at another width should not make new ones: this pins that the words in
//! the field of a Thread, the place it is read at, a menu that is open and the Thread of a tab that is not in front are the same things
//! after 1280 -> 860 -> 600 -> 420 -> 1280 points as they were before, with the list of tabs at the left and both panels open (the three rules of
//! width that move things: the list of tabs goes under 480, the panels give way for 320 points of panes, and a pane's head gives up its chips).
//! The list is ONE list since `build130_tab_list_one_list`, and since `build297_sessions_in_the_list` (his A857) the Sessions are its last group, opened in place: while the column is
//! on the screen no panel of theirs stands beside it and none gives way (the files give way at 600, and the Sessions are still in the list), and under 480 points, where the list is
//! gone, they are the panel again and have no room.
//!
//! GPUI's test window holds a workspace whose panes are stand-ins (a closed session, nothing is spawned): the agent is told by the test.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::{spots, window};
use super::*;
use crate::chat::{Event, How};
use crate::config::TabsLayout;
use crate::sessions::Product;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, EntityId, TestAppContext};

type Scene = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

/// The Thread in front, the shell beside it, and the Thread of the tab that is not in front.
const FRONT: PaneId = 41;
const SHELL: PaneId = 42;
const HIDDEN: PaneId = 43;

/// What the person wrote in the field of each Thread.
const WORDS: &str = "look at this before you begin";
const OTHER_WORDS: &str = "and this one when you are back";

/// The widths that the window is taken through, and the one it comes back to. MENDED to the new fact (`b868`: the files' panel began at 244 and
/// begins at 280): at 1200 the column and both panels left the two panes of the scene 396 points between them, 196 each, and a Thread under 200
/// gives up (`narrow::SMALL_FROM`), so there was no list to read back; 1280 leaves each 236, and 860, 600 and 420 are where they were. The room that the Sessions panel took beside the
/// column is the panes' since `build297_sessions_in_the_list` (his A857), so the files give way at 600 now and not at 860.
const WIDTHS: [f32; 5] = [1280.0, 860.0, 600.0, 420.0, 1280.0];

/// A stand-in for a Thread's agent: a program that is there, and never run.
const ROOT: &str = "/tmp/narrow-window-tests";

fn stand_in() -> String {
    format!("\"$CURSIO_BIN\" acp --name \"{}\" -- /bin/sh", Product::Claude.name())
}

/// `count` turns as the window hears them: a message of the person, a short answer and the end of the turn.
fn turns(count: usize) -> Vec<Event> {
    let mut said = Vec::new();
    for n in 0..count {
        said.push(Event::User { text: format!("message {n}"), queued: false, files: Vec::new() });
        said.push(Event::Said { text: format!("Answer {n}: what was found in the files, in a few words."), fresh: true });
        said.push(Event::Done { how: How::Fine, words: "done".into(), secs: 1 });
    }
    said
}

/// A window of two tabs: the Thread and a shell side by side, and a Thread of its own in the second. The list of tabs is at the left and both
/// panels beside the panes are open, so that each width rule has something to take away.
fn open(cx: &mut TestAppContext) -> Scene {
    window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        ws.config.agents.push(crate::config::AgentConfig { name: Product::Claude.name().to_string(), command: stand_in() });
        tab_of(&mut ws, &[FRONT, SHELL], "work", window, cx);
        tab_of(&mut ws, &[HIDDEN], "other", window, cx);
        ws.active = 0;
        ws.config.tabs = TabsLayout::Vertical;
        ws.files.open = true;
        ws.files.sessions.open = true;
        for (pane, count) in [(FRONT, 8), (HIDDEN, 3)] {
            ws.panes[&pane].terminal.update(cx, |terminal, cx| {
                terminal.started_as(&stand_in());
                terminal.cwd = Some(PathBuf::from(ROOT));
                let mut told = vec![
                    Event::Reset,
                    Event::Hello { who: Product::Claude.name().into(), cwd: ROOT.into(), ready: true, session: Some(format!("narrow-{pane}")) },
                ];
                told.extend(turns(count));
                terminal.hears(&told, cx);
            });
        }
        ws
    })
}

/// The window made this wide and drawn, with the time that things take to ease in let go by.
fn draw_at(cx: &mut TestAppContext, handle: AnyWindowHandle, width: f32) {
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(gpui_kit::px(width), gpui_kit::px(800.0)));
        window.bounds_changed(cx);
        window.render_frame(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    let time = Duration::from_millis(600);
    cx.executor().advance_clock(time);
    crate::widgets::advance_clock(time);
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
}

/// What the person put in the field of the Thread in `pane`.
fn writes(cx: &mut TestAppContext, handle: AnyWindowHandle, ws: &Entity<Workspace>, pane: PaneId, words: &str) {
    cx.update_window(handle, |_, window, cx| {
        ws.update(cx, |ws, cx| {
            let chat = ws.panes[&pane].chat.clone().expect("the pane shows a Thread");
            chat.update(cx, |chat, cx| chat.type_text(words, window, cx));
        })
    })
    .expect("the window is open");
}

/// A turn of the wheel over the list of the Thread, towards its start: the reader is no longer at its end.
fn read_back(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    for _ in 0..6 {
        spots(cx, handle, "chat-transcript");
        if crate::probe::centre("chat-transcript").is_some() {
            break;
        }
    }
    let (x, y) = crate::probe::centre("chat-transcript").expect("the Thread draws its list");
    cx.update_window(handle, |_, window, cx| {
        let wheel = gpui_kit::PlatformInput::Scroll(gpui_kit::ScrollEvent {
            position: gpui_kit::point(gpui_kit::px(x), gpui_kit::px(y)),
            delta: gpui_kit::ScrollDelta::Pixels(gpui_kit::point(gpui_kit::px(0.0), gpui_kit::px(260.0))),
            modifiers: gpui_kit::Modifiers::none(),
            touch_phase: gpui_kit::TouchPhase::Moved,
            source: gpui_kit::ScrollSource::Pointer,
        });
        window.dispatch_event(wheel, cx);
    })
    .expect("the window is open");
    draw_at(cx, handle, WIDTHS[0]);
}

/// What a pane is made of, by the numbers of its entities: a new one anywhere is a pane that was made again.
#[derive(Debug, PartialEq, Eq)]
struct Made {
    view: EntityId,
    terminal: EntityId,
    chat: Option<EntityId>,
}

fn made(ws: &Entity<Workspace>, pane: PaneId, cx: &gpui_kit::App) -> Made {
    let pane = &ws.read(cx).panes[&pane];
    Made { view: pane.view.entity_id(), terminal: pane.terminal.entity_id(), chat: pane.chat.as_ref().map(|chat| chat.entity_id()) }
}

/// Everything that the window must keep over a change of width, as it reads now.
#[derive(Debug, PartialEq, Eq)]
struct Kept {
    panes: [Made; 3],
    draft: String,
    hidden_draft: String,
    place: Option<usize>,
    menu_open: bool,
}

fn kept(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> Kept {
    cx.update(|cx| {
        let draft = |pane: PaneId| ws.read(cx).panes[&pane].chat.as_ref().map(|chat| chat.read(cx).draft(cx)).unwrap_or_default();
        Kept {
            panes: [made(ws, FRONT, cx), made(ws, SHELL, cx), made(ws, HIDDEN, cx)],
            draft: draft(FRONT),
            hidden_draft: draft(HIDDEN),
            place: ws.read(cx).panes[&FRONT].chat.as_ref().and_then(|chat| chat.read(cx).reading_place(cx)),
            menu_open: ws.read(cx).pane_menu_is_open(SHELL),
        }
    })
}

/// What the window says it drew of the two panels in the last frame, the first line of `describe_panels`.
fn drawn_panels(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> String {
    cx.update(|cx| ws.read(cx).describe_panels().lines().next().unwrap_or_default().to_string())
}

#[gpui_kit::test]
fn a_window_made_narrow_and_wide_again_keeps_the_panes_their_drafts_their_places_and_their_open_menu(cx: &mut TestAppContext) {
    let (_guard, handle, ws) = open(cx);
    draw_at(cx, handle, WIDTHS[0]);
    writes(cx, handle, &ws, FRONT, WORDS);
    writes(cx, handle, &ws, HIDDEN, OTHER_WORDS);
    read_back(cx, handle);
    cx.update_window(handle, |_, window, cx| {
        ws.update(cx, |ws, cx| ws.open_pane_menu(SHELL, gpui_kit::point(gpui_kit::px(300.0), gpui_kit::px(200.0)), window, cx))
    })
    .expect("the window is open");
    draw_at(cx, handle, WIDTHS[0]);

    let before = kept(cx, &ws);
    assert_eq!((before.draft.as_str(), before.hidden_draft.as_str()), (WORDS, OTHER_WORDS), "what was written is in the fields");
    assert!(before.place.is_some(), "the reader of the Thread is away from its end, at an item of it: {before:?}");
    assert!(before.menu_open, "the menu of the shell is open: {before:?}");

    let mut panels = Vec::new();
    for width in WIDTHS {
        draw_at(cx, handle, width);
        let now = kept(cx, &ws);
        // Mended to the new fact (his A1089a, rule 8): the work panel is half of the room beside the list and the Thread is as wide as it leaves it, so the Thread is a width at each of these that it
        // never was before, and the item at the top of the reader (a number that the rows' heights decide) is the one of 1280 within one item and not always the same one: 9 at 1280 and 10 at 860.
        // The panes, the words, the menu and the reader's being away from the end are what the window keeps, and are compared as they were.
        assert_eq!((&now.panes, &now.draft, &now.hidden_draft, now.menu_open), (&before.panes, &before.draft, &before.hidden_draft, before.menu_open), "at {width} points the panes are the same panes and keep what was in them");
        assert!(
            now.place.zip(before.place).is_some_and(|(at, was)| at.abs_diff(was) <= 1),
            "at {width} points the reader of the Thread is still away from its end, at the item it was at or beside it: {now:?} {before:?}"
        );
        panels.push(drawn_panels(cx, &ws));
    }
    // The rules did act on the way, or the run above proves nothing: the window said what it drew at each width.
    // Mended to the new fact (`build297_sessions_in_the_list`, his A857, rule 8): the Sessions panel was beside the column and gave way at 600; the Sessions are the list's last group now
    // (`in the list`), which is not a panel and has no room to want, so only the files give way while the column is on the screen, the one at the right first, and the column is
    // told by its own width. Under 480 points there is no column and the Sessions are a card that a hand has to ask for (his A1089a): the flag is kept for the list that comes back.
    let column = |cx: &mut TestAppContext, width: f32| cx.update(|cx| ws.read(cx).side_width(width));
    assert!(!panels[0].contains("no room") && column(cx, WIDTHS[0]) > 0.0, "1280: the column and both panels are drawn: {panels:?}");
    assert!(panels[0].contains("sessions in the list"), "1280: the Sessions are in the list, no panel beside the panes: {panels:?}");
    // Mended to the new fact (his A1089a, rule 8): the panel is half of the room and is never under 324 beside panes of 320, which with the column is a window of 900, so at 860 it has no room.
    assert!(panels[1].contains("sessions in the list") && panels[1].contains("files no room") && column(cx, WIDTHS[1]) > 0.0, "860: the files have no room beside the column, the Sessions are still in the list: {panels:?}");
    assert!(panels[2].contains("sessions in the list") && panels[2].contains("files no room") && column(cx, WIDTHS[2]) > 0.0, "600: the files gave way, the Sessions are still in the list and the column stays: {panels:?}");
    assert!(panels[3].contains("sessions closed") && panels[3].contains("files no room") && column(cx, WIDTHS[3]) == 0.0, "420: the column and the files are gone and no card was asked for: {panels:?}");
    assert_eq!(panels[4], panels[0], "1280 again: all that was put away is back");
}
