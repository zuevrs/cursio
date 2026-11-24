//! A line that begins with `/`, typed in a Thread whose agent is gone, is not sent and not held: the field keeps it (`resume_by_message.rs`, b2957). It used to say nothing, and a person who pressed
//! Return saw nothing happen. The foot line says, in one sentence, why it was not sent and what to do. No agent runs: the Thread is told what the program of the pane tells.

use super::*;
use crate::chat_ui::resume_by_message::NOT_SENT_COMMAND;

/// A line of commands typed under the band of an ended Thread, and under the band of one whose start was given up on: it stays in the field, nothing is held, the window is not asked to resume,
/// and the Thread says the one sentence once (a second press says the same thing, and the same thing said again is one note).
#[gpui_kit::test]
fn a_command_typed_where_the_agent_is_gone_stays_in_the_field_and_the_foot_line_says_why_and_what_to_do(cx: &mut TestAppContext) {
    for (name, events) in [("an agent that ended", ended("Claude Code")), ("a start that was given up on", gave_up())] {
        let (_guard, handle, terminal, view) = chat_window(cx, true, events);
        let asked = listen(cx, &view);
        redrawn(cx, handle, &view);
        forget_told();
        let before = cx.update(|cx| notes(&terminal, cx));
        types_and_sends(cx, handle, &view, "/new");
        assert!(asked.borrow().is_empty() && cx.update(|cx| view.read(cx).held_words().is_empty()), "{name}: nothing was asked and nothing is held: {:?}", asked.borrow());
        assert_eq!(field_value(cx, &view), "/new", "{name}: the line stays where it was typed");
        assert!(said_so().is_empty(), "{name}: and nothing is told to an agent that is not there: {:?}", said_so());
        let after = cx.update(|cx| notes(&terminal, cx));
        let new: Vec<&str> = after[before.len()..].iter().map(String::as_str).collect();
        assert_eq!(new, [NOT_SENT_COMMAND], "{name}: the foot line says why it was not sent and what to do, in one sentence");
        assert!(!NOT_SENT_COMMAND.contains('\n'), "{name}: and it is one line");
        types_and_sends(cx, handle, &view, "/new");
        assert_eq!(cx.update(|cx| notes(&terminal, cx)).len(), after.len(), "{name}: pressed again it is the same note and not another");
    }
}
