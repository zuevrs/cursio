//! The strips over the field, in a window (`build16_form_calm`): what two of them said twice is said once. How many subagents are at work
//! is the head of the roster's word (`Agents 1 of 2 working`; the roster is the card of the chip `Agents` since build125), and the chip says it for the helpers
//! of an agent that has told no roster as well (the working line used to add it there).
//!
//! No agent runs: the Thread is told by hand.

use super::*;

/// An omp Thread at work with two calls that each began a child agent, with the roster that omp tells for them or without it. Where no roster is told the helpers are known by their
/// calls, which are of the kind that says a call began one (`activity::SUBAGENT`, as in every other test of a helper's card): the list counts those, and a call of another kind that
/// names an agent is no helper of the list.
fn at_work_with_two_children(roster: bool) -> Vec<Event> {
    let mut said: Vec<Event> = super::edit_and_revert::at_work_with_everything_over_the_card()
        .into_iter()
        .filter(|event| roster || !matches!(event, Event::Subagents { .. }))
        .collect();
    let kind = if roster { "other" } else { crate::activity::SUBAGENT };
    for id in ["t1", "t2"] {
        said.push(Event::ToolBegan { id: id.into(), title: format!("Task {id}"), kind: kind.into(), parent: None, agent: Some("explore".into()), args: None });
    }
    said
}

#[gpui_kit::test]
fn the_working_line_does_not_count_the_subagents_again_where_the_roster_over_the_field_does(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, at_work_with_two_children(true));
    for width in [860.0f32, 360.0] {
        cx.update_window(handle, |_, window, cx| {
            // Where the chip of the agents is behind `+N` (a narrow pane), the card of `+N` is opened first and the chip is pressed in it. No pill takes a share of the foot line since
            // A933a, so a pane of 360 points may hold the chips whole: the chip is pressed where it stands, and `+N` is the way only where the line is short of room.
            let row = drawn_at(window, cx, width);
            let boxes = if row.contains_key("chat-foot-chip-more") && !row.contains_key("chat-foot-chip-agents") {
                let _ = drawn_with_card(window, cx, &view, "chat-foot-chip-more", width);
                super::edit_and_revert::click_named(window, cx, "chat-foot-chip-agents");
                frames_of(window, cx)
            } else {
                drawn_with_card(window, cx, &view, "chat-foot-chip-agents", width)
            };
            assert!(boxes.contains_key("chat-subagents-pill"), "the roster says how many are at work at {width}: {:?}", names_with(&boxes, "chat-"));
            assert!(!boxes.contains_key("chat-subagents"), "and the working line does not at {width}: {:?}", names_with(&boxes, "chat-"));
            // The line under the last row says that it works and for how long, so no pill says it beside it (A933a); the roster over the field says how many.
            assert!(!boxes.contains_key("chat-edge") && !boxes.contains_key("chat-edge-time"), "no pill says the work a second time at {width}: {:?}", names_with(&boxes, "chat-"));
        })
        .unwrap();
    }
}

/// MENDED to the new fact (`subagent_list`): the chip of the agents counts the helpers of every agent, with a roster told or not, so the working line does not say the count a second time
/// where the agent has told none (it did, as `2 subagents running`, and the chip was not there).
#[gpui_kit::test]
fn the_chip_says_how_many_subagents_are_at_work_where_the_agent_has_no_roster_and_the_working_line_does_not(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, at_work_with_two_children(false));
    cx.update_window(handle, |_, window, cx| {
        let boxes = drawn_at(window, cx, 860.0);
        assert!(boxes.contains_key("chat-foot-chip-agents"), "the chip is where the count is said: {:?}", names_with(&boxes, "chat-"));
        assert!(!boxes.contains_key("chat-subagents-pill"), "its card is shut: {:?}", names_with(&boxes, "chat-"));
        assert!(!boxes.contains_key("chat-subagents"), "so the working line does not say it a second time: {:?}", names_with(&boxes, "chat-"));
    })
    .unwrap();
}
