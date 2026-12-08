//! A pane that is closed lets go of what it made: its views, the terminal under it, for a Thread the field that the words are written in, and the place its head
//! has in the walk of the Tab key. A handle that
//! something still holds keeps its whole entity alive, with everything that entity owns and every timer it started, so each pane that was opened and closed
//! would stay behind. The panes are stand-ins on GPUI's test platform (a closed session, nothing is spawned). What is looked at is whether the handles still
//! lead to something once the window has drawn a few times after the close, which is when anything that waited on a frame or on a short timer has had its turn.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::window;
use super::*;
use crate::chat::{Event, How};
use crate::testkit::steps::{settle, with};
use gpui_kit::{AnyWindowHandle, TestAppContext};

type Scene = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

/// What a pane made, by name, each as a question that says whether it is still alive.
type Made = Vec<(&'static str, Box<dyn Fn() -> bool>)>;

/// A window of two tabs: the first has one pane, `pane`, and the second a stand-in shell, so that closing the first leaves a window. What `told` is what the first pane's
/// program said (a Thread when it said hello), and a Thread has its view as it has once the window has heard the pane say that it holds one.
fn scene(cx: &mut TestAppContext, pane: PaneId, told: Vec<Event>) -> Scene {
    window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[pane], "first", window, cx);
        tab_of(&mut ws, &[pane + 1], "shell", window, cx);
        ws.active = 0;
        if !told.is_empty() {
            ws.panes[&pane].terminal.update(cx, |terminal, cx| terminal.hears(&told, cx));
            ws.chat_changed(pane, window, cx);
        }
        ws
    })
}

fn hello() -> Vec<Event> {
    vec![Event::Reset, Event::Hello { who: "Claude Code".into(), cwd: "/tmp/project".into(), ready: true, session: Some("s-one".into()) }]
}

/// One turn that is over, after the hello.
fn spoken() -> Vec<Event> {
    let turn = [
        Event::User { text: "Fix the build".into(), queued: false, files: Vec::new() },
        Event::Said { text: "The build is green.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "Done".into(), secs: 3 },
    ];
    hello().into_iter().chain(turn).collect()
}

fn watch<T: 'static>(made: &mut Made, name: &'static str, entity: &Entity<T>) {
    let weak = entity.downgrade();
    made.push((name, Box::new(move || weak.upgrade().is_some())));
}

/// What the pane has made, as it stands in the window.
fn made_by(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId) -> Made {
    cx.update(|cx| {
        let pane = &workspace.read(cx).panes[&pane];
        let mut made: Made = Vec::new();
        watch(&mut made, "the view of its screen", &pane.view);
        watch(&mut made, "its terminal", &pane.terminal);
        watch(&mut made, "its document view", &pane.tsp);
        if let Some(chat) = &pane.chat {
            watch(&mut made, "the view of its Thread", chat);
            watch(&mut made, "the field of its Thread", &chat.read(cx).composer);
        }
        made
    })
}

/// The pane is drawn, closed by the key's own way (`request_close_pane`), and the window draws on; the names of what is still alive are told.
fn alive_after_close(cx: &mut TestAppContext, pane: PaneId, told: Vec<Event>, then: impl FnOnce(&mut Workspace, &mut Window, &mut Context<Workspace>)) -> Vec<&'static str> {
    let (_guard, handle, workspace) = scene(cx, pane, told);
    // The pane is drawn, as it is while a person has it in front of them.
    settle(cx, handle);
    settle(cx, handle);
    with(cx, handle, &workspace, then);
    settle(cx, handle);
    let made = made_by(cx, &workspace, pane);
    assert!(!made.is_empty(), "the pane made something");
    with(cx, handle, &workspace, |ws, window, cx| ws.request_close_pane(pane, false, window, cx));
    assert!(cx.update(|cx| !workspace.read(cx).panes.contains_key(&pane)), "the pane is gone from the window");
    for _ in 0..4 {
        settle(cx, handle);
    }
    // The window keeps the input handler of the field that last had the keyboard until another field takes it: one field for the whole window, never one for each pane that was
    // closed. So the keyboard goes to the search of the palette and back before what is left is counted.
    with(cx, handle, &workspace, |ws, window, cx| ws.toggle_palette(window, cx));
    settle(cx, handle);
    settle(cx, handle);
    with(cx, handle, &workspace, |ws, window, cx| ws.toggle_palette(window, cx));
    for _ in 0..2 {
        settle(cx, handle);
    }
    made.into_iter().filter(|(_, alive)| alive()).map(|(name, _)| name).collect()
}

#[gpui_kit::test]
fn a_shell_that_is_closed_lets_go_of_what_it_made(cx: &mut TestAppContext) {
    let alive = alive_after_close(cx, 7101, Vec::new(), |_, _, _| {});
    assert!(alive.is_empty(), "a shell that was closed still holds: {alive:?}");
}

#[gpui_kit::test]
fn a_thread_that_said_nothing_and_is_closed_lets_go_of_what_it_made(cx: &mut TestAppContext) {
    let alive = alive_after_close(cx, 7111, hello(), |_, _, _| {});
    assert!(alive.is_empty(), "a Thread that said nothing and was closed still holds: {alive:?}");
}

#[gpui_kit::test]
fn a_thread_with_words_in_its_field_that_is_closed_lets_go_of_what_it_made(cx: &mut TestAppContext) {
    let alive = alive_after_close(cx, 7121, hello(), |ws, window, cx| {
        let chat = ws.panes[&7121].chat.clone().expect("the Thread has its view");
        chat.update(cx, |chat, cx| chat.add_text("a few words", window, cx));
    });
    assert!(alive.is_empty(), "a Thread with words in its field that was closed still holds: {alive:?}");
}

#[gpui_kit::test]
fn a_thread_with_a_finished_turn_that_is_closed_lets_go_of_what_it_made(cx: &mut TestAppContext) {
    let alive = alive_after_close(cx, 7131, spoken(), |_, _, _| {});
    assert!(alive.is_empty(), "a Thread with a finished turn that was closed still holds: {alive:?}");
}

/// The place that the Tab key stops at in the head of a pane is kept by the name of the pane, and goes with the pane: a window that opens and closes panes for days does not keep
/// one, and the focus it was given, for every pane that it ever had.
#[gpui_kit::test]
fn the_tab_stop_of_the_head_of_a_closed_pane_is_let_go_of(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = scene(cx, 7141, Vec::new());
    settle(cx, handle);
    settle(cx, handle);
    let kept = |cx: &mut TestAppContext| -> Vec<String> {
        cx.update(|cx| workspace.read(cx).files.card.stops.borrow().keys().filter(|name| name.starts_with("pane-head-")).cloned().collect())
    };
    assert!(kept(cx).contains(&"pane-head-7141".to_string()), "the head of a pane that is drawn has its stop");
    with(cx, handle, &workspace, |ws, window, cx| ws.request_close_pane(7141, false, window, cx));
    for _ in 0..2 {
        settle(cx, handle);
    }
    assert!(!kept(cx).contains(&"pane-head-7141".to_string()), "the stop of the head of the pane that was closed is still kept: {:?}", kept(cx));
}

/// A Thread whose field had the keyboard, and then lost it to the tab in front, is closed from behind: the window had kept that field as the one that last had the keyboard, and nothing was drawn
/// that could have taken it back, so the field stayed in the window after its Thread was gone.
#[gpui_kit::test]
fn a_thread_that_had_the_keyboard_and_is_closed_from_behind_lets_go_of_what_it_made(cx: &mut TestAppContext) {
    let alive = alive_after_close(cx, 7151, hello(), |ws, window, cx| {
        ws.active = 1;
        ws.focus_current(window, cx);
    });
    assert!(alive.is_empty(), "a Thread that had the keyboard and was closed from behind still holds: {alive:?}");
}
