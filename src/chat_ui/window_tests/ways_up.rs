//! The same rules for the way up of a Thread that is not a new one (build81_thread_ready_start, `b7`): a Thread that goes back to a session
//! (`session/load`) has the rows of the agent's own file in its first frame (build89), its field takes words under them, and what is said while
//! the session loads waits in the strip and is told once, in the frame in which the agent is up. The other ways have their tests where their rows
//! are: a Thread let go while quiet is `held_messages::a_message_said_while_a_thread_wakes_waits_for_the_agent_that_comes_back`, a Thread after a
//! crash or a `Try again` is `held_messages::the_new_thread_of_a_try_again_sends_what_waited_...` and `what_the_old_view_gives_up_goes_to_...`, and a
//! second Thread of the same agent starts as any new one (`held_messages`, `start_line`): nothing is kept between two starts to make it quicker.

use super::omp_field_stays::{Begins, hello, omp_window};
use super::*;
use crate::chat::{Event, Input, PreviewRow};

/// What the window told the agent, as the words of each message.
fn told_words() -> Vec<String> {
    said_so()
        .into_iter()
        .filter_map(|input| match input {
            Input::Say { text, .. } => Some(text),
            _ => None,
        })
        .collect()
}

/// What `cursio acp` reads from the agent's own file before the agent has started: one exchange.
fn the_file() -> Event {
    Event::Preview {
        rows: vec![
            PreviewRow { user: true, text: "Refactor the parser".into(), at: None },
            PreviewRow { user: false, text: "Done: the parser keeps going after an error.".into(), at: None },
        ],
    }
}

#[gpui_kit::test]
fn a_thread_that_goes_back_to_a_session_has_its_rows_and_a_ready_field_in_the_first_frame_and_tells_what_waited_once_when_the_agent_is_up(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = omp_window(cx, Begins::Asked("s-1"), vec![Event::Reset, hello(false, Some("s-1")), the_file()]);
    forget_told();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(view.read(cx).rows.len(), 2, "the two rows of the agent's own file stand in the list in the first frame");
        assert!(view.read(cx).takes_words(cx), "the field takes words under them");
        view.update(cx, |view, cx| {
            view.composer.update(cx, |input, cx| input.set_value("and now the tests", window, cx));
            view.empty = false;
            view.send(window, cx);
        });
        assert_eq!(view.read(cx).held_words(), ["and now the tests"], "what is said while the session loads waits in the strip");
        assert!(told_words().is_empty(), "and the agent is told nothing before it is up");
    })
    .unwrap();
    cx.update_window(handle, |_, window, cx| {
        terminal.update(cx, |terminal, cx| {
            terminal.hears(&[hello(true, Some("s-1")), Event::Resumed { loaded: true, told: 0 }], cx);
            cx.notify();
        });
        window.render_frame(cx);
        window.render_frame(cx);
    })
    .unwrap();
    assert_eq!(told_words(), ["and now the tests"], "told once, in the frame in which the agent is up, and never a second time");
    assert!(cx.update(|cx| view.read(cx).held_words().is_empty()), "and nothing waits any more");
}
