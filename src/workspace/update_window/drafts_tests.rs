//! The last look before the app exits, for the words that only the windows hold (`update_boundary_holds`, `drafts`): what stands is compared with what the person confirmed, in this window and in the
//! window of an agent that was taken out of it. Real windows of GPUI's test platform; nothing is installed and nothing quits.

use super::*;
use crate::workspace::agent_window_move_tests::{give_a_thread, move_it, seat_of};
use crate::workspace::agent_window_tests::{a_conversation, a_first_window};
use gpui_kit::TestAppContext;

/// Comments of the window of an agent that stand as the person confirmed them let the restart go on at its last look, and words written over in one of them at the same count, or a text that came
/// there after the yes, stop it: the yes was for what stood when it was said, wherever it was held.
#[gpui_kit::test]
fn the_last_look_stops_for_a_draft_that_changed_or_came_in_the_window_of_an_agent_and_not_for_those_that_stand_as_confirmed(cx: &mut TestAppContext) {
    let (_guard, handle, first) = a_first_window(cx);
    give_a_thread(cx, handle, &first, 7, a_conversation());
    assert!(move_it(cx, handle, &first, 7), "the agent is taken out into a window of its own");
    let (agent_handle, agent) = seat_of(cx, &first, 7);
    agent.update(cx, |ws, _| ws.review_for_test(std::path::PathBuf::from("/some/project"), 2, 0));
    // The person said yes to the question about the comments of both windows.
    first.update(cx, |ws, cx| {
        ws.update.inside = Some(Inside::new("0.2.0", Phase::Ready(Language::Same)));
        ws.update_drafts_confirmed(cx);
    });
    assert!(first.update(cx, |ws, cx| ws.update_boundary_holds(false, cx)), "the comments stand as they were confirmed");
    // The words of one of them are written over: there are as many as there were, and one of them says something else.
    agent.update(cx, |ws, _| ws.files.card.review.as_mut().expect("the review is there").comments[1].rewrite("something else".to_string()));
    assert_eq!(cx.update(|cx| first.read(cx).comments_waiting_everywhere(cx)), 2, "as many comments as were confirmed");
    assert!(!first.update(cx, |ws, cx| ws.update_boundary_holds(false, cx)), "words written over in the window of the agent are not covered by the yes");
    // The yes is said again for what stands, and the last look goes on; then a text comes in the window of the agent, which that yes did not cover.
    first.update(cx, |ws, cx| ws.update_drafts_confirmed(cx));
    assert!(first.update(cx, |ws, cx| ws.update_boundary_holds(false, cx)), "what stands is what was confirmed");
    agent_handle.update(cx, |_, window, cx| agent.update(cx, |ws, cx| ws.unsaved_text_for_test(std::path::Path::new("notes.txt"), window, cx))).expect("the window is open");
    assert!(!first.update(cx, |ws, cx| ws.update_boundary_holds(false, cx)), "a text that came to the window of the agent after the yes stops the restart");
    // The yes is said once more with the text there, and the text is let go after it: less to lose than was confirmed is no reason to stop.
    first.update(cx, |ws, cx| ws.update_drafts_confirmed(cx));
    first.update(cx, |ws, cx| ws.texts_given_up(cx));
    assert!(first.update(cx, |ws, cx| ws.update_boundary_holds(false, cx)), "a draft that went away since the yes is no reason to stop");
}
