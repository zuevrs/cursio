//! What the strip at the side of a Thread costs a frame, and what that must not lose. The log keeps the strip's two lists of item numbers (the
//! person's messages, the agent's answers: `ChatLog::listed`) and makes them again only from the first item that can have changed, so a frame
//! at rest reads no item of the Thread and a token that grows an answer reads that answer and no other. The first two tests count what was
//! read (`history_rail::scans`); the rest are the table of every way that the items of a log change, each told to a window and read from the
//! strip after ONE frame: the number of items is the same before and after in several of them, so a list that was kept by the count of items
//! alone would be stale in those, and in the rest the numbers of the later items move.

use super::*;
use crate::chat::{ChatLog, Event, How};
use crate::chat_ui::history_rail::{answers_of, marks_of, reset_scans, scans};

type Lists = (Vec<usize>, Vec<usize>);

fn settle(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    for _ in 0..4 {
        cx.update_window(handle, |_, window, cx| window.render_frame(cx)).unwrap();
        cx.run_until_parked();
    }
}

fn size_to(cx: &mut TestAppContext, handle: AnyWindowHandle, width: f32, height: f32) {
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(width), px(height)));
        window.bounds_changed(cx);
    })
    .unwrap();
    settle(cx, handle);
}

/// `count` frames of the Thread with nothing told to it: it is asked to draw (as a Thread is by what moves in the window) and draws.
fn frames(cx: &mut TestAppContext, view: &Entity<ChatView>, handle: AnyWindowHandle, count: usize) {
    for _ in 0..count {
        view.update(cx, |_, cx| cx.notify());
        cx.update_window(handle, |_, window, cx| window.render_frame(cx)).unwrap();
        cx.run_until_parked();
    }
}

/// The strip's two lists, as it has them.
fn the_strip(cx: &mut TestAppContext, view: &Entity<ChatView>) -> Lists {
    cx.read(|cx| view.read(cx).rail.read(cx).lists())
}

/// How many items the Thread has and what a whole read of them makes of the two lists: the strip is held to it.
fn whole(cx: &mut TestAppContext, terminal: &Entity<Terminal>) -> (usize, Lists) {
    cx.read(|cx| {
        let log = terminal.read(cx).chat().expect("a conversation");
        (log.items.len(), (marks_of(&log.items), answers_of(&log.items)))
    })
}

fn hear(cx: &mut TestAppContext, terminal: &Entity<Terminal>, events: Vec<Event>) {
    terminal.update(cx, |terminal, cx| terminal.hears(&events, cx));
}

fn ask(text: &str) -> Event {
    Event::User { text: text.into(), queued: false, files: Vec::new() }
}

fn waits(text: &str) -> Event {
    Event::User { text: text.into(), queued: true, files: Vec::new() }
}

fn say(text: &str) -> Event {
    Event::Said { text: text.into(), fresh: true }
}

fn more(text: &str) -> Event {
    Event::Said { text: text.into(), fresh: false }
}

fn done(how: How) -> Event {
    Event::Done { how, words: "ended".into(), secs: 1 }
}

fn hello(ready: bool) -> Event {
    Event::Hello { who: "Claude".into(), cwd: "/w".into(), ready, session: Some("s1".into()) }
}

fn note(text: &str) -> Event {
    Event::Note { text: text.into(), bad: false }
}

fn thought() -> Event {
    Event::Thought { text: "thinking".into() }
}

fn tool(id: &str) -> Event {
    Event::ToolBegan { id: id.into(), title: "Read src/a.rs".into(), kind: "read".into(), parent: None, agent: None, args: None }
}

/// A message, an answer, and the end of the turn: three items.
fn turn(n: usize) -> Vec<Event> {
    vec![ask(&format!("question {n}")), say(&format!("answer {n}")), done(How::Fine)]
}

fn turns(count: usize) -> Vec<Event> {
    (0..count).flat_map(turn).collect()
}

fn queued_words(items: &[Item]) -> Vec<String> {
    items.iter().filter_map(|item| match item {
        Item::User { text, queued: true, .. } => Some(text.clone()),
        _ => None,
    }).collect()
}

// ---- what a frame reads ------------------------------------------------------------------------------------------------------------

#[gpui_kit::test]
fn a_frame_at_rest_reads_no_item_of_a_long_thread(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, turns(400));
    size_to(cx, handle, 1280.0, 700.0);
    let (marks, says) = the_strip(cx, &view);
    assert_eq!((marks.len(), says.len()), (400, 400), "the strip has all of the Thread though the list builds only its last items");
    reset_scans();
    frames(cx, &view, handle, 12);
    let read = scans();
    assert!(read.frames >= 12, "the Thread told the strip at every frame: {read:?}");
    assert_eq!((read.lists, read.answers), (0, 0), "twelve frames at rest read nothing: {read:?}");
}

#[gpui_kit::test]
fn a_token_that_grows_the_last_answer_reads_that_answer_and_no_other(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, turns(150));
    size_to(cx, handle, 1280.0, 700.0);
    hear(cx, &terminal, vec![ask("and then?"), say("The")]);
    frames(cx, &view, handle, 2);
    for token in 0..40 {
        hear(cx, &terminal, vec![more(" next")]);
        reset_scans();
        frames(cx, &view, handle, 3);
        let read = scans();
        assert!(read.frames >= 3, "token {token}: three frames were drawn: {read:?}");
        assert!(read.lists <= 1 && read.answers <= 1, "token {token}: one answer is read for it, of 150 and the one that grows: {read:?}");
        let (_, whole_lists) = whole(cx, &terminal);
        assert_eq!(the_strip(cx, &view), whole_lists, "token {token}: and the strip has what a whole read makes");
    }
    assert_eq!(the_strip(cx, &view).1.len(), 151, "the answer that grew is the 151st of the agent's");
}

// ---- every way that the items of a log change --------------------------------------------------------------------------------------

/// What the strip had once the Thread was told as `before` and had drawn, what it had at the very next frame after `change`, how many items
/// there were at those two times and the items after the change.
struct Run {
    was: Lists,
    now: Lists,
    items: (usize, usize),
    after: Vec<Item>,
}

fn run(cx: &mut TestAppContext, before: Vec<Event>, change: impl FnOnce(&mut TestAppContext, &Entity<Terminal>)) -> Run {
    let (_guard, handle, terminal, view) = chat_window(cx, true, before);
    size_to(cx, handle, 1280.0, 700.0);
    frames(cx, &view, handle, 2);
    let (len_was, whole_was) = whole(cx, &terminal);
    let was = the_strip(cx, &view);
    assert_eq!(was, whole_was, "the strip has what a whole read of the Thread makes, once it was set up");
    change(cx, &terminal);
    frames(cx, &view, handle, 1);
    let (len_now, whole_now) = whole(cx, &terminal);
    let now = the_strip(cx, &view);
    assert_eq!(now, whole_now, "the strip has what a whole read of the Thread makes, at the very next frame");
    let after = cx.read(|cx| terminal.read(cx).chat().expect("a conversation").items.clone());
    Run { was, now, items: (len_was, len_now), after }
}

fn told(events: Vec<Event>) -> impl FnOnce(&mut TestAppContext, &Entity<Terminal>) {
    move |cx, terminal| hear(cx, terminal, events)
}

#[gpui_kit::test]
fn a_message_and_its_answer_that_come_are_in_the_strip_at_the_next_frame(cx: &mut TestAppContext) {
    let run = run(cx, turns(3), told(turn(3)));
    assert_eq!(run.was, (vec![0, 3, 6], vec![1, 4, 7]));
    assert_eq!(run.now, (vec![0, 3, 6, 9], vec![1, 4, 7, 10]));
    assert_eq!(run.items, (9, 12));
}

#[gpui_kit::test]
fn the_first_words_of_an_answer_that_had_none_put_it_in_the_strip_though_no_item_was_added(cx: &mut TestAppContext) {
    let before: Vec<Event> = turns(3).into_iter().chain([ask("question 3"), say("  ")]).collect();
    let run = run(cx, before, told(vec![more(" and now it has words")]));
    assert_eq!(run.was, (vec![0, 3, 6, 9], vec![1, 4, 7]), "an answer of blanks is none");
    assert_eq!(run.now, (vec![0, 3, 6, 9], vec![1, 4, 7, 10]));
    assert_eq!(run.items, (11, 11), "the same number of items");
}

#[gpui_kit::test]
fn a_message_that_waits_is_in_the_strip_when_it_takes_its_turn_with_the_same_number_of_items(cx: &mut TestAppContext) {
    let before: Vec<Event> = turns(3).into_iter().chain([waits("later")]).collect();
    let run = run(cx, before, told(vec![Event::Started]));
    assert_eq!(run.was, (vec![0, 3, 6], vec![1, 4, 7]), "what waits is no message yet");
    assert_eq!(run.now, (vec![0, 3, 6, 9], vec![1, 4, 7]));
    assert_eq!(run.items, (10, 10), "the same number of items");
}

#[gpui_kit::test]
fn a_message_taken_back_from_the_queue_leaves_the_lists_as_they_were(cx: &mut TestAppContext) {
    let before: Vec<Event> = turns(3).into_iter().chain([waits("a"), waits("b")]).collect();
    let run = run(cx, before, told(vec![Event::Unqueued { at: 0 }]));
    assert_eq!(run.was, (vec![0, 3, 6], vec![1, 4, 7]));
    assert_eq!(run.now, run.was, "what waited was in neither list");
    assert_eq!(run.items, (11, 10));
    assert_eq!(queued_words(&run.after), ["b"], "the first of those that waited is the one that went");
}

#[gpui_kit::test]
fn two_messages_that_change_places_in_the_queue_leave_the_lists_as_they_were(cx: &mut TestAppContext) {
    let before: Vec<Event> = turns(3).into_iter().chain([waits("a"), waits("b")]).collect();
    let run = run(cx, before, told(vec![Event::QueueMoved { from: 0, to: 1 }]));
    assert_eq!(run.now, run.was);
    assert_eq!(run.items, (11, 11));
    assert_eq!(queued_words(&run.after), ["b", "a"], "they did change places");
}

#[gpui_kit::test]
fn going_back_takes_the_later_messages_and_answers_out_of_the_strip(cx: &mut TestAppContext) {
    let run = run(cx, turns(3), told(vec![Event::Truncated { keep: 6 }]));
    assert_eq!(run.was, (vec![0, 3, 6], vec![1, 4, 7]));
    assert_eq!(run.now, (vec![0, 3], vec![1, 4]));
    assert_eq!(run.items, (9, 6));
}

#[gpui_kit::test]
fn going_back_and_saying_something_else_to_the_same_number_of_items_moves_the_numbers(cx: &mut TestAppContext) {
    let change = vec![Event::Truncated { keep: 3 }, ask("something else"), thought(), tool("t9"), say("so"), done(How::Fine), note("a note")];
    let run = run(cx, turns(3), told(change));
    assert_eq!(run.was, (vec![0, 3, 6], vec![1, 4, 7]));
    assert_eq!(run.now, (vec![0, 3], vec![1, 6]));
    assert_eq!(run.items, (9, 9), "the same number of items");
}

#[gpui_kit::test]
fn a_thread_that_is_told_again_from_its_start_is_what_it_says_now_with_the_same_number_of_items(cx: &mut TestAppContext) {
    let change = vec![
        Event::Reset,
        hello(true),
        ask("a"),
        thought(),
        say("b"),
        done(How::Fine),
        ask("c"),
        thought(),
        tool("t1"),
        say("d"),
        done(How::Fine),
    ];
    let run = run(cx, turns(3), told(change));
    assert_eq!(run.was, (vec![0, 3, 6], vec![1, 4, 7]));
    assert_eq!(run.now, (vec![0, 4], vec![2, 7]));
    assert_eq!(run.items, (9, 9), "the same number of items");
}

#[gpui_kit::test]
fn the_notes_of_the_start_that_go_when_the_agent_is_up_move_the_numbers_after_them(cx: &mut TestAppContext) {
    let before: Vec<Event> = [hello(false), note("Starting the agent")].into_iter().chain(turns(2)).collect();
    let run = run(cx, before, told(vec![hello(true)]));
    assert_eq!(run.was, (vec![1, 4], vec![2, 5]), "the note is the first item");
    assert_eq!(run.now, (vec![0, 3], vec![1, 4]));
    assert_eq!(run.items, (7, 6));
}

#[gpui_kit::test]
fn the_notes_of_the_start_that_go_while_a_message_comes_move_the_numbers_with_the_same_number_of_items(cx: &mut TestAppContext) {
    let before: Vec<Event> = [hello(false), note("Starting the agent")].into_iter().chain(turns(2)).collect();
    let run = run(cx, before, told(vec![hello(true), ask("question 2")]));
    assert_eq!(run.was, (vec![1, 4], vec![2, 5]));
    assert_eq!(run.now, (vec![0, 3, 6], vec![1, 4]));
    assert_eq!(run.items, (7, 7), "the same number of items");
}

#[gpui_kit::test]
fn a_message_that_was_steered_into_the_turn_and_comes_back_to_the_queue_leaves_the_list_with_the_same_number_of_items(cx: &mut TestAppContext) {
    let before: Vec<Event> = turn(0).into_iter().chain([ask("two"), say("starting"), ask("steer me")]).collect();
    // Mended to the NEW fact: the program says that the steer came back by an event of its own, and a `User` that waits is a message of its own.
    let run = run(cx, before, told(vec![Event::SteerGivenBack { text: "steer me".into(), files: Vec::new() }]));
    assert_eq!(run.was, (vec![0, 3, 5], vec![1, 4]));
    assert_eq!(run.now, (vec![0, 3], vec![1, 4]), "it waits again, and what waits is no message yet");
    assert_eq!(run.items, (6, 6), "the same number of items");
    assert_eq!(queued_words(&run.after), ["steer me"]);
}

#[gpui_kit::test]
fn a_message_that_says_a_failed_try_again_is_not_counted_by_a_strip_that_began_after_the_try(cx: &mut TestAppContext) {
    let before = vec![ask("run it"), say("it broke"), done(How::Failed)];
    let run = run(cx, before, told(vec![ask("run it"), say("it works"), done(How::Fine)]));
    assert_eq!(run.was, (vec![0], vec![1]));
    assert_eq!(run.now, (vec![0], vec![1, 4]), "the second try of the same words is one message with the first");
    assert_eq!(run.items, (3, 6));
}

#[gpui_kit::test]
fn a_try_again_that_waited_and_takes_its_turn_is_not_counted_either(cx: &mut TestAppContext) {
    let before = vec![ask("run it"), say("it broke"), done(How::Failed), waits("run it")];
    let run = run(cx, before, told(vec![Event::Started, say("it works"), done(How::Fine)]));
    assert_eq!(run.was, (vec![0], vec![1]));
    assert_eq!(run.now, (vec![0], vec![1, 4]), "the question that took its turn says the one before it again");
    assert_eq!(run.items, (4, 6));
}

#[gpui_kit::test]
fn a_row_of_the_windows_own_comes_after_the_rest_and_a_way_back_that_it_spends_cuts_the_lists(cx: &mut TestAppContext) {
    let put = run(cx, turns(3), |cx, terminal| {
        terminal.update(cx, |terminal, cx| terminal.chat_put(Item::Note { text: "Undid the turn".into(), bad: false }, cx));
    });
    assert_eq!(put.now, put.was, "a note is in neither list");
    assert_eq!(put.items, (9, 10));
}

#[gpui_kit::test]
fn a_rollback_that_the_window_spends_cuts_the_lists_as_going_back_does(cx: &mut TestAppContext) {
    let run = run(cx, turns(3), |cx, terminal| {
        terminal.update(cx, |terminal, cx| terminal.chat_spent(ChatLog::TRUNCATE_TAG + 6, cx));
    });
    assert_eq!(run.now, (vec![0, 3], vec![1, 4]));
    assert_eq!(run.items, (9, 6));
}

#[gpui_kit::test]
fn a_message_that_the_window_takes_back_from_the_queue_before_the_program_says_so_leaves_the_lists(cx: &mut TestAppContext) {
    let before: Vec<Event> = turns(3).into_iter().chain([waits("a"), waits("b")]).collect();
    let run = run(cx, before, |cx, terminal| {
        terminal.update(cx, |terminal, cx| terminal.chat_spent(ChatLog::UNQUEUE_TAG, cx));
    });
    assert_eq!(run.now, run.was);
    assert_eq!(run.items, (11, 10));
    assert_eq!(queued_words(&run.after), ["b"]);
}

#[gpui_kit::test]
fn what_a_tool_a_plan_or_an_ask_does_in_place_leaves_the_lists_with_the_same_number_of_items(cx: &mut TestAppContext) {
    let before: Vec<Event> = turn(0).into_iter().chain([ask("question 1"), tool("t1"), Event::Plan { steps: Vec::new() }]).collect();
    let change = vec![
        Event::ToolEnded { id: "t1".into(), title: "Read src/a.rs".into(), ok: true, details: Vec::new(), stopped: false },
        Event::Plan { steps: Vec::new() },
    ];
    let run = run(cx, before, told(change));
    assert_eq!(run.was, (vec![0, 3], vec![1]));
    assert_eq!(run.now, run.was);
    assert_eq!(run.items, (6, 6), "the same number of items");
}
