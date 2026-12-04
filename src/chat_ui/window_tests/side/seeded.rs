//! The side of an agent that cannot fork its session (`SideWay::seeded`: the unified Cursor Agent). The window opens it as a session of its own, held to the same mode as a fork's, and the first question
//! it is asked goes with a brief of the Thread, once; the questions after it go as they are. The brief comes from the Thread's rows as they stand when the side opens. No agent runs.

use super::*;

/// The line that a Thread of the unified Cursor Agent is started with.
const CURSOR_LINE: &str = "\"$CURSIO_BIN\" acp --name \"Cursor Agent\" -- cursor-agent acp";

fn says(sent: &[Input]) -> Vec<String> {
    sent.iter().filter_map(|input| if let Input::Say { text, .. } = input { Some(text.clone()) } else { None }).collect()
}

#[gpui_kit::test]
fn the_side_of_an_agent_that_cannot_fork_is_a_session_of_its_own_and_its_first_question_carries_a_brief_once(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view, standing) = thread_as(cx, false, &work_folder(), "Cursor Agent", CURSOR_LINE);
    assert!(open(cx, handle, &view), "the agent said that it cannot fork, and a side is opened all the same");
    let line = standing.borrow().lines[0].clone();
    assert!(!line.contains("--fork"), "nothing is forked: {line}");
    assert!(line.contains(" --side mode=ask -- ") && line.contains(" --approve ask --tools none "), "it is held to reading as a fork's side is: {line}");
    side_hears(cx, &standing, hello("s2"));
    drawn(cx, handle, &view, 860.0, 700.0);
    forget_told();
    type_in_the_side(cx, handle, &view, "which file starts it?");
    press(cx, handle, "enter");
    let first = says(&said_so());
    assert_eq!(first.len(), 1, "{first:?}");
    assert!(first[0].ends_with("which file starts it?"), "the question is the last of what goes: {:?}", first[0]);
    assert!(first[0].contains("what does main do?"), "the brief of the Thread is in front of it: {:?}", first[0]);
    assert!(first[0].contains("Change nothing and run nothing"), "and it says what the side is for: {:?}", first[0]);
    assert_eq!(crate::chat_restart::displayed_user_text(&first[0]), "which file starts it?", "the card shows the question alone");
    // The side's session has the brief now: the next question goes as it is.
    side_hears(cx, &standing, vec![message(&first[0]), Event::Started, Event::Said { text: "src/main.rs.".into(), fresh: true }, Event::Done { how: How::Fine, words: String::new(), secs: 1 }]);
    forget_told();
    type_in_the_side(cx, handle, &view, "and the tests?");
    press(cx, handle, "enter");
    assert_eq!(says(&said_so()), ["and the tests?"], "the brief goes once");
}

#[gpui_kit::test]
fn a_side_that_forks_has_no_brief_in_its_question_and_the_head_says_the_context_is_the_threads(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view, standing) = thread(cx, true);
    assert!(open(cx, handle, &view));
    assert!(standing.borrow().lines[0].contains(" --fork s1 "), "{}", standing.borrow().lines[0]);
    side_hears(cx, &standing, hello("s2"));
    drawn(cx, handle, &view, 860.0, 700.0);
    forget_told();
    type_in_the_side(cx, handle, &view, "which file starts it?");
    press(cx, handle, "enter");
    assert_eq!(says(&said_so()), ["which file starts it?"], "the fork has the Thread's own session: nothing is put in front");
}

#[gpui_kit::test]
fn a_question_that_waits_for_the_side_to_open_goes_with_the_brief_when_it_is_up(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view, standing) = thread_as(cx, false, &work_folder(), "Cursor Agent", CURSOR_LINE);
    assert!(open(cx, handle, &view));
    forget_told();
    type_in_the_side(cx, handle, &view, "early");
    press(cx, handle, "enter");
    assert!(said_so().is_empty(), "the side is still opening, so nothing went and the brief has not either: {:?}", said_so());
    side_hears(cx, &standing, hello("s2"));
    drawn(cx, handle, &view, 860.0, 700.0);
    let sent = says(&said_so());
    assert_eq!(sent.len(), 1, "{sent:?}");
    assert!(sent[0].ends_with("early") && sent[0].contains("what does main do?"), "{:?}", sent[0]);
}
