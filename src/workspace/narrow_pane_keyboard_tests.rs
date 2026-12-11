//! A pane under 200 points draws `Needs more room` and no field (`chat_ui::give_up`). The keyboard that is in such a pane is not trapped there: the key that goes to the next pane
//! leaves it, the words that were typed while it was there are in the field when the pane is wide again, and the field has the keyboard back. The window is GPUI's test platform with the
//! app's own keys; the panes are stand-ins that have been told they are Threads.

use super::float_window_tests::{Scene, open, run, settle};
use super::*;
use crate::chat::Event;
use gpui_kit::{AnyWindowHandle, TestAppContext};

const WIDE: PaneId = 11;
const NARROW: PaneId = 12;

/// A window that is drawn for ever is ended here after two minutes of drawing and says so, and does not hold the lock of the windows against every other test for the ten that the
/// general bound gives it.
fn bounded() -> crate::testkit::wall::Moved {
    crate::testkit::wall::move_bound(std::time::Duration::from_secs(120), std::time::Duration::ZERO)
}

/// What the agent says of a session that is ready, with a question and its answer, so that the pane is a Thread with rows and a field.
fn a_thread(pane: PaneId) -> Vec<Event> {
    vec![
        Event::Reset,
        Event::Hello { who: "Claude".into(), cwd: format!("/w/{pane}"), ready: true, session: Some(format!("narrow-keys-{pane}")) },
        Event::User { text: "Which file calls new()?".into(), queued: false, files: Vec::new() },
        Event::Said { text: "src/main.rs calls it twice.".into(), fresh: true },
        Event::Done { how: crate::chat::How::Fine, words: "done".into(), secs: 1 },
    ]
}

/// The tab of two Threads side by side in a window of 1500 by 700, the split put at `share` of the width for the first: the second pane is what is left.
fn two_threads(cx: &mut TestAppContext, share: f32) -> Scene {
    let scene = open(cx, &[&[WIDE, NARROW]]);
    let (handle, workspace) = (scene.1, scene.2.clone());
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(gpui_kit::px(1500.0), gpui_kit::px(700.0)));
        window.bounds_changed(cx);
    })
    .expect("the window is open");
    for pane in [WIDE, NARROW] {
        cx.update(|cx| {
            let terminal = workspace.read(cx).panes[&pane].terminal.clone();
            terminal.update(cx, |terminal, cx| terminal.hears(&a_thread(pane), cx));
        });
    }
    cx.run_until_parked();
    split_at(cx, handle, &workspace, share);
    scene
}

/// The split of the tab is put at `share` for its first pane, and the window draws until the Threads have been told how wide their panes are.
fn split_at(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, share: f32) {
    run(cx, handle, workspace, move |ws, _, cx| {
        if let Node::Split { ratio, .. } = &mut ws.tabs[0].root {
            *ratio = share;
        }
        cx.notify();
    });
    for _ in 0..3 {
        settle(cx, handle);
    }
}

fn focused_pane(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> PaneId {
    cx.update(|cx| {
        let ws = workspace.read(cx);
        ws.tabs[ws.active].focused
    })
}

/// Whether the keyboard is in what that pane takes it with (its Thread's field, or whatever the pane hands the window as its place for it).
fn keyboard_in(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, pane: PaneId) -> bool {
    cx.update_window(handle, |_, window, cx| workspace.read(cx).panes[&pane].holds_keyboard(window, cx)).expect("the window is open")
}

/// Whether the pane draws the card that says it has no room.
fn says_needs_room(cx: &mut TestAppContext, handle: AnyWindowHandle) -> bool {
    !crate::workspace::popover_kit::spots(cx, handle, "chat-give-up").is_empty()
}

#[gpui_kit::test]
fn the_keyboard_leaves_a_pane_that_is_too_narrow_to_draw_its_field_by_the_key_for_the_next_pane(cx: &mut TestAppContext) {
    let _bound = bounded();
    let (_guard, handle, workspace) = two_threads(cx, 0.9);
    run(cx, handle, &workspace, |ws, window, cx| ws.focus_pane(NARROW, window, cx));
    assert!(says_needs_room(cx, handle), "the second pane is under 200 points and draws the card that says so");
    assert_eq!((focused_pane(cx, &workspace), keyboard_in(cx, handle, &workspace, NARROW)), (NARROW, true), "the keyboard is in the narrow pane");
    // Words that were typed into it, and the key that would send them: the pane has no field to send from.
    let chat = cx.update(|cx| workspace.read(cx).panes[&NARROW].chat.clone().expect("the pane shows a Thread"));
    cx.update_window(handle, |_, window, cx| chat.update(cx, |chat, cx| chat.type_text("words typed in the narrow pane", window, cx))).expect("the window is open");
    cx.simulate_keystrokes(handle, "enter");
    settle(cx, handle);
    assert_eq!(focused_pane(cx, &workspace), NARROW, "Return sends nothing and the keyboard stays where it was");
    // The key that goes to the next pane takes the keyboard out of it, and it goes round to the first.
    cx.simulate_keystrokes(handle, "cmd-]");
    settle(cx, handle);
    assert_eq!(focused_pane(cx, &workspace), WIDE, "Next pane leaves the narrow pane");
    assert!(keyboard_in(cx, handle, &workspace, WIDE), "and the keyboard is in the first pane");
    assert!(!keyboard_in(cx, handle, &workspace, NARROW), "and no longer in the narrow one");
    // And back again with the key for the previous pane.
    cx.simulate_keystrokes(handle, "cmd-[");
    settle(cx, handle);
    assert_eq!(focused_pane(cx, &workspace), NARROW, "Previous pane goes back to it");
    cx.simulate_keystrokes(handle, "cmd-[");
    settle(cx, handle);
    assert_eq!(focused_pane(cx, &workspace), WIDE, "and Previous pane leaves it as well");
}

#[gpui_kit::test]
fn the_words_typed_in_a_pane_without_room_are_in_its_field_when_the_pane_is_wide_again(cx: &mut TestAppContext) {
    let _bound = bounded();
    let (_guard, handle, workspace) = two_threads(cx, 0.9);
    run(cx, handle, &workspace, |ws, window, cx| ws.focus_pane(NARROW, window, cx));
    assert!(says_needs_room(cx, handle));
    let chat = cx.update(|cx| workspace.read(cx).panes[&NARROW].chat.clone().expect("the pane shows a Thread"));
    cx.update_window(handle, |_, window, cx| chat.update(cx, |chat, cx| chat.type_text("kept for the field", window, cx))).expect("the window is open");
    split_at(cx, handle, &workspace, 0.5);
    assert!(!says_needs_room(cx, handle), "the pane has room again");
    assert_eq!(cx.update(|cx| chat.read(cx).draft(cx)), "kept for the field", "what was typed while there was no field is in it");
    assert!(keyboard_in(cx, handle, &workspace, NARROW), "and the keyboard is where it was: in the field");
}
