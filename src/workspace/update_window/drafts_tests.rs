//! The last look before the app exits, for the words that only the windows hold (`update_boundary_holds`, `drafts`): what stands is compared with what the person confirmed, in this window and in the
//! window of an agent that was taken out of it. Real windows of GPUI's test platform; nothing is installed and nothing quits.

use super::*;
use crate::workspace::agent_window_move_tests::{give_a_thread, move_it, seat_of};
use crate::workspace::agent_window_tests::{a_conversation, a_first_window};
use crate::workspace::door_tests::tab_of;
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

/// A text that was changed in a file and not saved stands as the person confirmed it only while its words are the ones that were confirmed: words written over at the same count, in this window or in the
/// window of an agent, stop the restart at its last look, and the yes said again for what stands lets it go on. A text that is brought back to what its file holds is no loss and no reason to stop. Each
/// text stands on a file that held other words, as a read leaves it, so that the window itself works out that it is changed (`edit_heard`).
#[gpui_kit::test]
fn the_last_look_stops_for_a_text_whose_words_were_written_over_at_the_same_count_after_the_yes_and_not_for_one_that_stands(cx: &mut TestAppContext) {
    let (_guard, handle, first) = a_first_window(cx);
    give_a_thread(cx, handle, &first, 7, a_conversation());
    assert!(move_it(cx, handle, &first, 7), "the agent is taken out into a window of its own");
    let (agent_handle, agent) = seat_of(cx, &first, 7);
    let notes = std::path::Path::new("notes.txt");
    handle.update(cx, |_, window, cx| first.update(cx, |ws, cx| ws.unsaved_text_on_a_base_for_test(notes, "one\n", "two\n", window, cx))).expect("the window is open");
    agent_handle.update(cx, |_, window, cx| agent.update(cx, |ws, cx| ws.unsaved_text_on_a_base_for_test(notes, "one\n", "two\n", window, cx))).expect("the window is open");
    assert_eq!(cx.update(|cx| first.read(cx).unsaved_texts_everywhere(cx)), 2, "a text in each window is changed from the file it stands on");
    // The person said yes to the question about the texts of both windows.
    first.update(cx, |ws, cx| {
        ws.update.inside = Some(Inside::new("0.2.0", Phase::Ready(Language::Same)));
        ws.update_drafts_confirmed(cx);
    });
    assert!(first.update(cx, |ws, cx| ws.update_boundary_holds(false, cx)), "the texts stand as they were confirmed");
    // The words of the text of this window are written over: there are as many texts as there were, and the words are as long as they were, and say something else.
    handle.update(cx, |_, window, cx| first.update(cx, |ws, cx| ws.type_over_unsaved_text_for_test(notes, "six\n", window, cx))).expect("the window is open");
    assert_eq!(cx.update(|cx| first.read(cx).unsaved_texts_everywhere(cx)), 2, "as many texts as were confirmed");
    assert!(!first.update(cx, |ws, cx| ws.update_boundary_holds(false, cx)), "words written over at the same count are not covered by the yes");
    // The yes is said again for what stands; then the words of the text of the window of the agent are written over in the same way.
    first.update(cx, |ws, cx| ws.update_drafts_confirmed(cx));
    assert!(first.update(cx, |ws, cx| ws.update_boundary_holds(false, cx)), "what stands is what was confirmed");
    agent_handle.update(cx, |_, window, cx| agent.update(cx, |ws, cx| ws.type_over_unsaved_text_for_test(notes, "six\n", window, cx))).expect("the window is open");
    assert_eq!(cx.update(|cx| first.read(cx).unsaved_texts_everywhere(cx)), 2, "as many texts as were confirmed");
    assert!(!first.update(cx, |ws, cx| ws.update_boundary_holds(false, cx)), "words written over in the window of the agent are not covered by the yes either");
    // The yes is said once more, and the words of the text of this window are brought back to what its file holds: it is no longer changed, and less to lose than was confirmed is no reason to stop.
    first.update(cx, |ws, cx| ws.update_drafts_confirmed(cx));
    handle.update(cx, |_, window, cx| first.update(cx, |ws, cx| ws.type_over_unsaved_text_for_test(notes, "one\n", window, cx))).expect("the window is open");
    assert_eq!(cx.update(|cx| first.read(cx).unsaved_texts_everywhere(cx)), 1, "the text that is what its file holds is no loss");
    assert!(first.update(cx, |ws, cx| ws.update_boundary_holds(false, cx)), "a text that went back to its file since the yes is no reason to stop");
}

/// A program that begins in front of a Terminal of the window of an agent after the person said yes is one more thing that a restart which ends the panes would end unasked, so its last look stops
/// it; a restart that keeps the panes leaves the program with the server, where it goes on, so that one is not stopped for it; and a program that is over by the last look is no reason to stop.
#[gpui_kit::test]
fn a_program_that_began_in_a_terminal_of_a_window_of_an_agent_after_the_yes_stops_a_restart_that_ends_the_panes_and_not_one_that_keeps_them(cx: &mut TestAppContext) {
    let (_guard, handle, first) = a_first_window(cx);
    give_a_thread(cx, handle, &first, 7, a_conversation());
    assert!(move_it(cx, handle, &first, 7), "the agent is taken out into a window of its own");
    let (agent_handle, agent) = seat_of(cx, &first, 7);
    agent_handle.update(cx, |_, window, cx| agent.update(cx, |ws, cx| tab_of(ws, &[9], "shell", window, cx))).expect("the window is open");
    // The card said what the restart ends, which is the Thread of the agent and nothing of the Terminal, and the person said yes to it.
    first.update(cx, |ws, cx| {
        let shown = ws.restart_impact(true, cx);
        let mut inside = Inside::new("0.2.0", Phase::Ready(Language::Another { theirs: 9 }));
        inside.shown = Some(shown);
        ws.update.inside = Some(inside);
        ws.update_drafts_confirmed(cx);
    });
    assert!(first.update(cx, |ws, cx| ws.update_boundary_holds(true, cx)), "what ends is what the card said");
    // A program begins in front of the Terminal of that window.
    agent.update(cx, |ws, cx| ws.panes[&9].terminal.clone().update(cx, |terminal, cx| terminal.process_is("sleep", cx)));
    assert!(!first.update(cx, |ws, cx| ws.update_boundary_holds(true, cx)), "the restart that ends the panes would end the program unasked");
    // The same program does not stop a restart that keeps the panes: the server holds it, and it goes on.
    assert!(first.update(cx, |ws, cx| ws.update_boundary_holds(false, cx)), "a program that stays with the server is no reason to stop");
    // The program is over by the next last look: nothing more would end than the card said.
    agent.update(cx, |ws, cx| ws.panes[&9].terminal.clone().update(cx, |terminal, cx| terminal.process_is("zsh", cx)));
    assert!(first.update(cx, |ws, cx| ws.update_boundary_holds(true, cx)), "a shell at its prompt holds nothing");
}
