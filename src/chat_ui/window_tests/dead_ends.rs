//! Window tests for Thread dead ends in `ChatView`: composer placeholder and preserving typed text when the Thread did not open.

use super::*;
use crate::chat::Event;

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
