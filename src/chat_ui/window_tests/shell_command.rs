//! `/shell LINE` in a Thread (b3392): the line is asked of the agent in words that carry it in a block, the field is emptied as a sent message empties it,
//! and what was typed is what the arrow up brings back. The name alone keeps itself in the field for the line, and a turn that is at work is not put to it.

use super::menus_and_slash::{claude_settings, quiet_notes, slash_window, write_and_send};
use super::*;

#[gpui_kit::test]
fn a_typed_shell_line_asks_the_agent_to_run_it_and_leaves_the_field_as_a_sent_message_does(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = slash_window(cx, vec![claude_settings("default")]);
    forget_told();
    cx.update_window(handle, |_, window, cx| {
        write_and_send(&view, "/shell ls -la", window, cx);
        let told = said_so();
        assert_eq!(told.len(), 1, "one message goes to the agent: {told:?}");
        match &told[0] {
            chat::Input::Say { text, files } => {
                assert!(text.find("```sh").is_some_and(|at| at > 0), "a request stands before the block: {text}");
                assert!(text.ends_with("```sh\nls -la\n```"), "the line is in a block of its own: {text}");
                assert!(files.is_empty());
            }
            other => panic!("the agent is told in words: {other:?}"),
        }
        assert_eq!(view.read(cx).draft(cx), "", "the field is emptied, as a message that was sent empties it");
        assert_eq!(view.read(cx).recall.said, ["/shell ls -la"], "and the arrow up brings back what was typed");
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_name_alone_keeps_itself_in_the_field_for_the_line_and_tells_the_agent_nothing(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = slash_window(cx, vec![claude_settings("default")]);
    forget_told();
    cx.update_window(handle, |_, window, cx| {
        write_and_send(&view, "/shell", window, cx);
        assert!(said_so().is_empty(), "nothing to run, nothing said: {:?}", said_so());
        assert_eq!(view.read(cx).draft(cx), "/shell ", "the field keeps the name with a space after it, ready for the line");
        assert!(quiet_notes(&terminal, cx).is_empty(), "{:?}", quiet_notes(&terminal, cx));
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_shell_line_is_not_put_into_a_turn_that_is_at_work_and_stays_in_the_field(cx: &mut TestAppContext) {
    let at_work = vec![
        claude_settings("default"),
        Event::User { text: "first".into(), queued: false, files: Vec::new() },
        Event::Working { doing: Some("thinking".into()), secs: 0 },
    ];
    let (_guard, handle, terminal, view) = slash_window(cx, at_work);
    forget_told();
    cx.update_window(handle, |_, window, cx| {
        write_and_send(&view, "/shell ls -la", window, cx);
        assert!(said_so().is_empty(), "the turn that is at work is not steered by it: {:?}", said_so());
        assert_eq!(view.read(cx).draft(cx), "/shell ls -la", "the field keeps the line");
        assert_eq!(quiet_notes(&terminal, cx).len(), 1, "the Thread says why nothing was done: {:?}", quiet_notes(&terminal, cx));
    })
    .unwrap();
}
