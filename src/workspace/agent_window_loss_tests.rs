//! An agent that was taken out into a window of its own is in no tab of the window it came from, so every count that window makes of what an end would lose missed it: `Quit and End All
//! Panes` and the quit of a window that holds its own panes asked about the tabs alone and ended an agent that worked in its own window with nothing said, the restart for an update did not
//! wait for it, and the review comments written in that window were counted by nothing. The windows that hold an agent (`agent_window_workspaces`) are counted with the first one, and the
//! window of an agent asks before its own way out drops the comments that it holds.

use super::agent_window;
use super::agent_window_move_tests::{give_a_thread, move_it, seat_of};
use super::agent_window_tests::{a_conversation, a_first_window, a_pane_to_carry, draw, give_a_tab, open_for};
use super::*;
use gpui_kit::{AnyWindowHandle, TestAppContext};

/// The words of a Thread of an agent at work.
fn at_work() -> Vec<crate::chat::Event> {
    vec![
        crate::chat::Event::Reset,
        crate::chat::Event::Hello { who: "Claude Code".into(), cwd: "/tmp".into(), ready: true, session: None },
        crate::chat::Event::Started,
    ]
}

/// A Thread told `words` in a tab of the first window, taken out into a window of its own the way a person does it (`move_pane_to_window`, which is also what records it among the agents that
/// are out and so what the first window counts), and the window that it came to.
fn taken_out(cx: &mut TestAppContext, handle: AnyWindowHandle, first: &Entity<Workspace>, id: PaneId, words: Vec<crate::chat::Event>) -> (AnyWindowHandle, Entity<Workspace>) {
    give_a_thread(cx, handle, first, id, words);
    assert!(move_it(cx, handle, first, id), "the agent is taken out into a window of its own");
    seat_of(cx, first, id)
}

#[gpui_kit::test]
fn the_questions_about_ending_count_an_agent_that_works_in_a_window_of_its_own(cx: &mut TestAppContext) {
    let (_guard, handle, first) = a_first_window(cx);
    let before = cx.update(|cx| first.read(cx).at_stake_in_ending(cx));
    assert_eq!((before.sessions, before.working), (0, 0), "the first window holds nothing yet");
    let _agent = taken_out(cx, handle, &first, 7, at_work());
    let after = cx.update(|cx| first.read(cx).at_stake_in_ending(cx));
    assert_eq!((after.sessions, after.working), (1, 1), "the Thread that works in its own window is a session and a turn that the end stops");
    // The command asks about it as it asks about one in a tab: the first press says no, and the press after the time to read the question says yes.
    let asked = first.update(cx, |ws, cx| ws.confirm_quit_and_end(cx));
    assert!(!asked, "the first press asks and the end waits");
    first.update(cx, |ws, _| ws.age_quit_confirm_for_test(Duration::from_secs(1)));
    assert!(first.update(cx, |ws, cx| ws.confirm_quit_and_end(cx)), "the press after the time to read it ends");
}

#[gpui_kit::test]
fn a_window_with_no_agent_out_asks_nothing_where_nothing_runs(cx: &mut TestAppContext) {
    let (_guard, _handle, first) = a_first_window(cx);
    assert!(first.update(cx, |ws, cx| ws.confirm_quit_and_end(cx)), "nothing is alive in any window: the end goes on at once");
}

#[gpui_kit::test]
fn the_comments_written_in_a_window_of_an_agent_are_counted_with_those_of_the_first(cx: &mut TestAppContext) {
    let (_guard, handle, first) = a_first_window(cx);
    first.update(cx, |ws, _| ws.review_for_test(PathBuf::from("/some/project"), 1, 0));
    let (_agent_handle, agent) = taken_out(cx, handle, &first, 7, a_conversation());
    agent.update(cx, |ws, _| ws.review_for_test(PathBuf::from("/some/project"), 2, 3));
    assert_eq!(first.read_with(cx, |ws, _| ws.comments_waiting()), 1, "the first window's own count is its own");
    assert_eq!(cx.update(|cx| first.read(cx).comments_waiting_everywhere(cx)), 3, "the comments of the window of the agent that no prompt has taken are in the count, those that are on one are not");
}

/// The restart of an update asks about text that was changed and not saved with the count of every window that it ends (`update_inside_may_leave`, `update_auto`), so the window of an agent must be in
/// that count, and the yes that lets the text of the first window go must let go of the text held there too.
#[gpui_kit::test]
fn the_text_not_saved_in_a_window_of_an_agent_is_counted_with_that_of_the_first_and_let_go_with_it(cx: &mut TestAppContext) {
    let (_guard, handle, first) = a_first_window(cx);
    let (agent_handle, agent) = taken_out(cx, handle, &first, 7, a_conversation());
    agent_handle.update(cx, |_, window, cx| agent.update(cx, |ws, cx| ws.unsaved_text_for_test(Path::new("notes.txt"), window, cx))).expect("the window is open");
    assert_eq!(first.read_with(cx, |ws, _| ws.unsaved_texts()), 0, "the first window's own count is its own");
    assert_eq!(cx.update(|cx| first.read(cx).unsaved_texts_everywhere(cx)), 1, "the text of the window of the agent is in the count");
    first.update(cx, |ws, cx| ws.texts_given_up(cx));
    assert_eq!(agent.read_with(cx, |ws, _| ws.unsaved_texts()), 0, "the yes lets go of the text held in the window of the agent as of the first window's own");
    assert_eq!(cx.update(|cx| first.read(cx).unsaved_texts_everywhere(cx)), 0);
}

/// What the person confirmed for the restart of an update is compared with what stands right before the app exits, draft by draft and in every window that the quit ends (`restart_drafts`): comments of
/// the window of an agent that stand as they were confirmed are no news, and a comment written over there at the same count, a text that came there after the yes, and a comment more are.
#[gpui_kit::test]
fn a_draft_that_changed_or_came_in_the_window_of_an_agent_after_the_yes_is_news_and_one_that_stands_as_confirmed_is_not(cx: &mut TestAppContext) {
    let (_guard, handle, first) = a_first_window(cx);
    let (agent_handle, agent) = taken_out(cx, handle, &first, 7, a_conversation());
    agent.update(cx, |ws, _| ws.review_for_test(PathBuf::from("/some/project"), 2, 0));
    let confirmed = cx.update(|cx| first.read(cx).restart_drafts(cx));
    assert!(!cx.update(|cx| first.read(cx).restart_drafts(cx).is_new_since(&confirmed)), "the comments of the window of the agent stand as they were confirmed");
    // The words of one of them are written over: there are as many as there were, and one of them says something else.
    agent.update(cx, |ws, _| ws.files.card.review.as_mut().expect("the review is there").comments[0].rewrite("words 0, and more".to_string()));
    assert_eq!(cx.update(|cx| first.read(cx).comments_waiting_everywhere(cx)), 2, "as many comments as were confirmed");
    assert!(cx.update(|cx| first.read(cx).restart_drafts(cx).is_new_since(&confirmed)), "words that were written over in the window of the agent are not covered by the yes");
    // The yes is said again for what stands. A comment comes in the window of the agent, and goes again; then a text comes there.
    let confirmed = cx.update(|cx| first.read(cx).restart_drafts(cx));
    agent.update(cx, |ws, _| {
        let review = ws.files.card.review.as_mut().expect("the review is there");
        let one_more = review.comments[1].clone();
        review.comments.push(one_more);
    });
    assert!(cx.update(|cx| first.read(cx).restart_drafts(cx).is_new_since(&confirmed)), "a comment more in the window of the agent is news");
    agent.update(cx, |ws, _| {
        ws.files.card.review.as_mut().expect("the review is there").comments.pop();
    });
    assert!(!cx.update(|cx| first.read(cx).restart_drafts(cx).is_new_since(&confirmed)), "the comments are as they were confirmed again");
    agent_handle.update(cx, |_, window, cx| agent.update(cx, |ws, cx| ws.unsaved_text_for_test(Path::new("notes.txt"), window, cx))).expect("the window is open");
    let with_the_text = cx.update(|cx| first.read(cx).restart_drafts(cx));
    assert!(with_the_text.is_new_since(&confirmed), "a text that came to the window of the agent after the yes is news");
    // The text is let go and the comments are put on a prompt: less to lose is no news.
    first.update(cx, |ws, cx| ws.texts_given_up(cx));
    agent.update(cx, |ws, _| ws.review_for_test(PathBuf::from("/some/project"), 0, 2));
    assert!(!cx.update(|cx| first.read(cx).restart_drafts(cx).is_new_since(&with_the_text)), "what went away since the yes is no news");
}

#[gpui_kit::test]
fn the_restart_for_an_update_waits_for_an_agent_that_works_in_a_window_of_its_own_and_for_comments_written_there(cx: &mut TestAppContext) {
    let (_guard, handle, first) = a_first_window(cx);
    assert!(!cx.update(|cx| first.read(cx).update_busy(cx).working), "no agent works to start with");
    let (_agent_handle, agent) = taken_out(cx, handle, &first, 7, at_work());
    let held = cx.update(|cx| (first.read(cx).update_busy(cx), first.read(cx).update_agents_busy(cx)));
    assert!(held.0.working && held.1.working, "an agent at work holds the update back in both looks, wherever its window is: {:?} {:?}", held.0.working, held.1.working);
    // Review comments that only the window of the agent holds hold the restart back as well.
    agent.update(cx, |ws, _| ws.review_for_test(PathBuf::from("/some/project"), 2, 0));
    let held = cx.update(|cx| first.read(cx).update_agents_busy(cx));
    assert!(held.unsent, "comments written in the window of the agent hold the update back as those of the first window do");
}

#[gpui_kit::test]
fn the_way_back_of_a_window_of_an_agent_asks_before_it_drops_comments_that_no_prompt_has_taken(cx: &mut TestAppContext) {
    let (_guard, handle, first) = a_first_window(cx);
    give_a_tab(cx, handle, &first, 1);
    let carried = a_pane_to_carry(cx, &first, 7, true);
    let (agent_handle, agent) = open_for(cx, handle, &first, carried);
    draw(cx, agent_handle);
    let open = |cx: &mut TestAppContext| cx.read(|cx| agent_window::open_ones(cx).len());
    assert_eq!(open(cx), 1);
    // Nothing is lost where no comment waits: the window goes back at once.
    let nothing = a_pane_to_carry(cx, &first, 8, true);
    let (_other_handle, other) = open_for(cx, handle, &first, nothing);
    assert_eq!(open(cx), 2);
    other.update(cx, |_, cx| cx.emit(WorkspaceEvent::BackHome));
    cx.run_until_parked();
    assert_eq!(open(cx), 1, "a window with no comment waiting goes back without a question");
    // Comments that wait: the first press says how many go and the window stays; the press after the time to read it goes back.
    agent.update(cx, |ws, _| ws.review_for_test(PathBuf::from("/some/project"), 2, 1));
    agent.update(cx, |_, cx| cx.emit(WorkspaceEvent::BackHome));
    cx.run_until_parked();
    assert_eq!(open(cx), 1, "the window stays while the question stands");
    let said = agent.read_with(cx, |ws, _| ws.notes_for_test());
    assert!(said.len() == 1 && said[0].contains("2 comments"), "the question says how many go: {said:?}");
    agent.update(cx, |ws, _| ws.age_quit_confirm_for_test(Duration::from_secs(1)));
    agent.update(cx, |_, cx| cx.emit(WorkspaceEvent::BackHome));
    cx.run_until_parked();
    assert_eq!(open(cx), 0, "the press after the time to read it goes back");
}

#[gpui_kit::test]
fn a_quit_asked_in_the_window_of_an_agent_brings_the_first_window_forward_where_the_question_stands(cx: &mut TestAppContext) {
    let (_guard, handle, first) = a_first_window(cx);
    let carried = a_pane_to_carry(cx, &first, 7, true);
    let (agent_handle, agent) = open_for(cx, handle, &first, carried);
    // The question of a quit stands in a pane of the first window, which is not where the person is: it comes forward for the quit and for the end, and for nothing that says no question.
    for (name, event, brings) in [
        ("end", WorkspaceEvent::QuitAndEnd, true),
        ("quit", WorkspaceEvent::Quit, true),
        ("word", WorkspaceEvent::Tell("a word".into()), false),
    ] {
        cx.update_window(agent_handle, |_, window, _| window.activate_window()).expect("the window of the agent is open");
        assert_eq!(cx.read(|cx| cx.active_window()), Some(agent_handle), "the person is in the window of the agent");
        agent.update(cx, |_, cx| cx.emit(event.clone()));
        cx.run_until_parked();
        let front = cx.read(|cx| cx.active_window());
        assert_eq!(front == Some(handle), brings, "{name}: the front window is {front:?}");
    }
}
