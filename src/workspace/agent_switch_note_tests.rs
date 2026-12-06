//! Where the line that says why a choice of agent did not go on stands (`build87_thread_first_next`, t4, S7 of the seams that build80 left): in a Thread
//! it stands over the field, not at the foot where it covered the lower edge of the mic and Stop buttons; the other notes of the window
//! (`Copied`, a follow, a setting taken up) stand at the foot of the column that holds what the window says. The words say what to do, which is to stop the agent first and then choose another.
//! MENDED to the new fact (the notes of the panes stand in the column at the place the person chose, with a Thread's field raising the column while a note about it is up): the old words said
//! that the other notes keep the pane's own corner.

use super::agent_door_tests::{begins_a_thread, window_of};
use super::agent_switch_tests::own_catalogue;
use super::popover_kit::spots;
use super::*;
use crate::testkit::agent_sheet::test_home::TestHome;
use crate::chat::Event as Said;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::TestAppContext;

const THREAD: PaneId = 85;

/// A window with one Thread of Alpha that has said something and is at work on its next turn.
fn at_work(cx: &mut TestAppContext, name: &str) -> (crate::probe::WindowGuard, gpui_kit::AnyWindowHandle, Entity<Workspace>) {
    let home = TestHome::new(name);
    let (guard, handle, ws) = window_of(cx, &home, &[(THREAD, "claude")], false);
    cx.update(|cx| ws.update(cx, |ws, _| own_catalogue(ws)));
    begins_a_thread(&ws, THREAD, "Alpha", &home, cx);
    cx.update(|cx| {
        let terminal = ws.read(cx).panes[&THREAD].terminal.clone();
        terminal.update(cx, |terminal, cx| {
            terminal.hears(
                &[
                    Said::User { text: "Refactor the parser".to_string(), queued: false, files: Vec::new() },
                    Said::Said { text: "Done.".to_string(), fresh: true },
                    Said::Done { how: crate::chat::How::Fine, words: "Done".to_string(), secs: 3 },
                    Said::User { text: "And the lexer too".to_string(), queued: false, files: Vec::new() },
                    Said::Started,
                    Said::Working { doing: Some("Writing".to_string()), secs: 2 },
                ],
                cx,
            );
        });
    });
    cx.run_until_parked();
    // `home` is dropped with the function: the window keeps what it read of it.
    drop(home);
    (guard, handle, ws)
}

fn size_to(cx: &mut TestAppContext, handle: gpui_kit::AnyWindowHandle, width: f32) {
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(gpui_kit::px(width), gpui_kit::px(700.0)));
        window.bounds_changed(cx);
        window.render_frame(cx);
    })
    .unwrap();
    cx.run_until_parked();
}

fn pick_beta(cx: &mut TestAppContext, handle: gpui_kit::AnyWindowHandle, ws: &Entity<Workspace>) {
    cx.update_window(handle, |_, window, cx| ws.update(cx, |ws, cx| ws.pick_agent(THREAD, "beta", false, window, cx))).unwrap();
    cx.run_until_parked();
}

fn note_text(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> Option<String> {
    cx.update(|cx| ws.read(cx).panes[&THREAD].note.as_ref().map(|note| note.text.clone()))
}

/// Whether two boxes (left, top, width, height) share any area.
fn overlap(a: [f32; 4], b: [f32; 4]) -> bool {
    a[0] < b[0] + b[2] && b[0] < a[0] + a[2] && a[1] < b[1] + b[3] && b[1] < a[1] + a[3]
}

#[gpui_kit::test]
fn the_line_that_refuses_a_choice_stands_over_the_field_and_not_over_its_buttons(cx: &mut TestAppContext) {
    let (_guard, handle, ws) = at_work(cx, "switch-note-place");
    for width in [1200.0_f32, 700.0, 410.0] {
        size_to(cx, handle, width);
        pick_beta(cx, handle, &ws);
        assert!(note_text(cx, &ws).is_some(), "at {width} the refusal is said");
        // The note comes in over a short rise: let it come before its box is read.
        cx.executor().advance_clock(std::time::Duration::from_millis(400));
        cx.run_until_parked();
        let drawn = spots(cx, handle, "");
        let note = *drawn.get("pane-note").unwrap_or_else(|| panic!("at {width} the note is drawn: {:?}", drawn.keys().collect::<Vec<_>>()));
        let field = *drawn.get("chat-field").unwrap_or_else(|| panic!("at {width} the Thread's field is drawn: {:?}", drawn.keys().filter(|name| name.starts_with("chat-")).collect::<Vec<_>>()));
        // What the Thread draws at its foot reaches up to the pill that stands on the top edge of the field (the working line), which is over the card.
        let top = drawn.get("chat-edge").map_or(field[1], |edge| edge[1].min(field[1]));
        assert!(note[1] + note[3] <= top + 0.5, "at {width} the note ends over the field and its working line: note {note:?}, field {field:?}, top {top}");
        for name in ["chat-voice", "chat-send", "chat-stop", "chat-edge", "chat-attach", "chat-model-picker"] {
            if let Some(button) = drawn.get(name) {
                assert!(!overlap(note, *button), "at {width} the note is not over {name}: note {note:?}, box {button:?}");
            }
        }
        assert!(drawn.contains_key("chat-stop"), "the turn is at work, so its Stop is drawn: {:?}", drawn.keys().filter(|name| name.starts_with("chat-")).collect::<Vec<_>>());
        assert!(note[0] >= 0.0 && note[0] + note[2] <= width + 0.5, "at {width} the note is inside the window: {note:?}");
        // The next width starts with no note.
        cx.update(|cx| ws.update(cx, |ws, _| ws.panes.get_mut(&THREAD).expect("the pane").note = None));
    }
}

#[gpui_kit::test]
fn the_other_notes_of_the_window_stand_at_the_foot_and_the_refusal_says_what_to_do(cx: &mut TestAppContext) {
    let (_guard, handle, ws) = at_work(cx, "switch-note-words");
    size_to(cx, handle, 700.0);
    pick_beta(cx, handle, &ws);
    assert_eq!(note_text(cx, &ws).as_deref(), Some("Alpha is at work. Stop the agent first, then choose another"), "the words say what to do");
    cx.executor().advance_clock(std::time::Duration::from_millis(400));
    cx.run_until_parked();
    let refusal = *spots(cx, handle, "pane-note").get("pane-note").expect("the refusal is drawn");
    // A note of the window that is not a refusal (what `Copied` is) stands at the foot of the column, so that it is lower than the refusal and
    // reaches down into the lowest rows of the field.
    cx.update_window(handle, |_, _, cx| ws.update(cx, |ws, cx| ws.say(THREAD, "Copied".to_string(), false, cx))).unwrap();
    cx.executor().advance_clock(std::time::Duration::from_millis(400));
    cx.run_until_parked();
    let drawn = spots(cx, handle, "");
    let copied = *drawn.get("pane-note").expect("the other note is drawn");
    let field = drawn["chat-field"];
    assert!(copied[1] > refusal[1] + 20.0, "the foot is lower than the place over the field: {copied:?} against {refusal:?}");
    assert!(copied[1] + copied[3] > field[1] + field[3] - 40.0, "the foot is the foot: {copied:?}, field {field:?}");
}
