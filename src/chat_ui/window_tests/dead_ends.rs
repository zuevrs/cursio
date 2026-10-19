//! Window tests for Thread dead ends in `ChatView`: composer placeholder and preserving typed text when the Thread did not open.

use super::*;
use crate::chat::Event;
use gpui_kit::InputEvent as _;

#[gpui_kit::test]
fn the_box_of_a_thread_that_did_not_open_keeps_what_was_typed(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());

    // Tell the terminal that the session did not open (`ready: false`, error note, `Over`).
    cx.update(|cx| {
        terminal.update(cx, |terminal, cx| {
            terminal.hears(
                &[
                    Event::Reset,
                    Event::Hello { who: "omp".into(), cwd: "/w".into(), ready: false, session: Some("sess-9".into()) },
                    Event::Note { text: "no session: Internal error (the session is gone)".into(), bad: true },
                    Event::Over,
                ],
                cx,
            );
        });
    });

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            view.read(cx).says,
            "Open the thread first",
            "placeholder says the thread is not open"
        );

        // Even if text was placed in the box (or "/settings" in an omp thread) and `send` (Enter / Send button) is triggered,
        // the text is kept intact and nothing is cleared or sent.
        for draft in ["please carry on", "/settings"] {
            view.update(cx, |view, cx| {
                view.composer.update(cx, |input, cx| input.set_value(draft, window, cx));
                view.empty = false;
                view.send(window, cx);
            });
            assert_eq!(
                view.read(cx).draft(cx),
                draft,
                "pressing Enter while the thread is not open keeps {draft:?}"
            );
            assert!(
                view.read(cx).omp_sheet.is_none(),
                "no omp settings sheet opens while the thread is not open"
            );
        }

        // Once the thread opens (`ready: true`), the placeholder returns to the normal prompt hint.
        terminal.update(cx, |terminal, cx| {
            terminal.hears(
                &[
                    Event::Reset,
                    Event::Hello { who: "omp".into(), cwd: "/w".into(), ready: true, session: Some("sess-9".into()) },
                ],
                cx,
            );
        });
        window.render_frame(cx);
        assert_eq!(
            view.read(cx).says,
            "Ask anything, @ for files",
            "placeholder returns to normal once the thread is open"
        );
    })
    .unwrap();
}

#[gpui_kit::test]
fn an_ended_agent_is_said_once(cx: &mut TestAppContext) {
    let mut events = vec![claude_settings("default")];
    events.extend(one_turn());
    events.extend([
        Event::Note { text: "the agent ended (exit code 3)".into(), bad: true },
        Event::Note { text: "boom: out of memory\nat run (agent.js:42:9)".into(), bad: false },
        Event::Over,
    ]);
    let (_guard, handle, terminal, view) = chat_window(cx, true, events);

    let boxes = cx.update_window(handle, |_, window, cx| drawn_boxes(window, cx)).unwrap();
    // The bottom band says `Claude stopped (exit code 3)` and offers `Details`, while the transcript list has no row for the
    // end-of-agent note or its technical lines.
    assert!(boxes.contains_key("chat-ended") && boxes.contains_key("chat-ended-line"), "{boxes:?}");
    assert!(boxes.contains_key("chat-ended-details"), "Details toggle is on the band when the agent printed last words: {boxes:?}");
    assert!(!boxes.contains_key("chat-ended-detail-lines"), "Details are collapsed until clicked: {boxes:?}");

    cx.update(|cx| {
        let log = terminal.read(cx).chat().expect("chat log stays");
        assert_eq!(
            crate::chat_states::ended_details_in(log),
            vec!["boom: out of memory".to_string(), "at run (agent.js:42:9)".to_string()]
        );
        let view = view.read(cx);
        for entry in &view.rows {
            assert!(
                !crate::chat_states::is_ended_item(&log.items, entry.ix),
                "the list must have no row for the ended note or its last words (found row for item {:?})",
                log.items[entry.ix]
            );
        }
        assert_eq!(
            view.rows.len(),
            3,
            "only the turn's items (User, Said, Footer) have rows in the list; the ended notes (items 3 and 4) do not: {:?}",
            view.rows
        );
        assert_eq!(log.items.len(), 5, "the ChatLog keeps all 5 items (3 from the turn + 2 ended notes)");
    });

    let (x, y) = crate::probe::centre("chat-ended-details").expect("chat-ended-details is drawn");
    let position = gpui_kit::point(gpui_kit::px(x), gpui_kit::px(y));
    cx.update_window(handle, |_, window, cx| {
        window.dispatch_event(
            gpui_kit::MouseDownEvent {
                button: gpui_kit::MouseButton::Left,
                position,
                modifiers: Default::default(),
                click_count: 1,
                first_mouse: false,
            }
            .to_platform_input(),
            cx,
        );
        window.dispatch_event(
            gpui_kit::MouseUpEvent {
                button: gpui_kit::MouseButton::Left,
                position,
                modifiers: Default::default(),
                click_count: 1,
            }
            .to_platform_input(),
            cx,
        );
        window.render_frame(cx);
    })
    .unwrap();
    let open = cx.update_window(handle, |_, window, cx| drawn_boxes(window, cx)).unwrap();
    assert!(open.contains_key("chat-ended-detail-lines"), "clicking Details reveals the program's last words on the band: {open:?}");
}
