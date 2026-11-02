//! A bar that comes over the field must not move the text of a Thread where the pane has room (fix153 t4, b488, his way B): the same rule as the line that
//! says what the agent does now (`live_line`, `rest`). The bar still takes its height from the box of the list, so the room under the end of the answer
//! gives that height up in the very frame in which the bar comes, and the rows stand where they were; where the room is not enough the rows rise by the
//! part that is missing and no more, over `Tempo::LEAVE`, and not at once. Before this the rows rose by the whole height of the bar in the frame in which
//! it came and, in a tall pane, sank back over the next moments (`follow_idle`, #6488, said what it did then).
use super::follow_and_line::{Boxes, hear, thread_at_work};
use super::follow_idle::{a_bar_comes, a_subagent, a_waiting_message, frame, frames, lifted, moment, moved, the_goal};
use super::*;

/// The three things over the field that the window has for a Thread at work, as the events that raise each, and the name that its box has: since build125
/// each is a chip of the one row over the field (the goal's, the agents', the queue's), where each was a bar of its own and of its own height.
fn bars() -> [(&'static str, Vec<Event>); 3] {
    [("chat-foot-chip-plan", vec![the_goal()]), ("chat-foot-chip-agents", vec![a_subagent()]), ("chat-foot-chip-queue", vec![a_waiting_message()])]
}

/// A Thread at work with an answer under way: its last row is three paragraphs tall, as it is when a bar comes while the agent writes (the Thread of
/// `thread_at_work` ends with the message that was sent, a row that is one line tall).
fn thread_writing() -> Vec<Event> {
    let mut told = thread_at_work(10);
    told.push(Event::Said {
        text: "the first paragraph of the answer that is being written, a line or two long when it is set in this pane\n\nthe second paragraph of it, as long as the first one is\n\nand the third".into(),
        fresh: true,
    });
    told
}

/// `told` at work in a pane `height` points tall at rest at its end, the bar told, and then a frame every 25 ms for `steps` frames: what the rows
/// were before it, in the frame in which it came and in each frame after that.
fn a_bar_comes_in_steps(cx: &mut TestAppContext, height: f32, told: Vec<Event>, bar: Vec<Event>, steps: usize) -> (Boxes, Boxes, Vec<Boxes>) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = chat_window(cx, true, told);
    effort_card_frames::bring_to_front(cx, handle);
    frames(cx, handle, &view, height);
    moment(cx, 300);
    frames(cx, handle, &view, height);
    moment(cx, 700);
    let before = frames(cx, handle, &view, height);
    let first = hear(cx, handle, &terminal, &view, bar);
    let later = (0..steps)
        .map(|_| {
            moment(cx, 25);
            frame(cx, handle, &view)
        })
        .collect();
    (before, first, later)
}

#[gpui_kit::test]
fn a_bar_over_the_field_of_a_tall_pane_moves_no_row_in_the_frame_in_which_it_comes_or_after_it(cx: &mut TestAppContext) {
    for (name, bar) in bars() {
        let [before, first, second, settled] = a_bar_comes(cx, 900.0, bar);
        assert!(first.contains_key(name), "{name} is drawn in the first frame");
        assert!(settled[name].1 < settled["chat-input"].1, "{name} stands over the field");
        assert_eq!(moved(&before, &first), Vec::<String>::new(), "a row moved in the frame in which {name} came, in a pane that has the room for it");
        assert_eq!(moved(&first, &second), Vec::<String>::new(), "a row moved in the frame after it");
        assert_eq!(moved(&before, &settled), Vec::<String>::new(), "a row is not where it was once {name} has come and a moment has passed");
    }
}

/// What a bar does in a pane that is not tall (560 points): the rows stand in the frame in which it comes, and then rise by the height it took from the list,
/// all alike, in a glide of some frames and never down again. `name` is the box of the bar.
fn the_rows_rise_in_a_glide(cx: &mut TestAppContext, name: &str, bar: Vec<Event>) {
    let (before, first, later) = a_bar_comes_in_steps(cx, 560.0, thread_writing(), bar, 14);
    assert!(first.contains_key(name), "{name} is drawn in the first frame");
    eprintln!(
        "fix153 t4 {name}: list {:?} -> {:?}, bar {:?}, field {:?} -> {:?}, moved in the first frame {:?}",
        before["chat-transcript"],
        first["chat-transcript"],
        first.get(name),
        before["chat-input"],
        first["chat-input"],
        moved(&before, &first)
    );
    assert_eq!(moved(&before, &first), Vec::<String>::new(), "the rows stand in the frame in which {name} came: they are lifted over the moments after it");
    let lift: Vec<f32> = later.iter().map(|boxes| lifted(&before, boxes).unwrap_or(0.0)).collect();
    let end = lift[lift.len() - 1];
    assert!(lift.windows(2).all(|two| two[1] >= two[0] - 0.5), "{name}: the rows only rise, never sink and rise again: {lift:?}");
    assert!(lift.iter().filter(|by| **by > 1.0 && **by < end - 1.0).count() >= 2, "{name}: the rise is a glide of some frames, not a step: {lift:?}");
    let height = before["chat-transcript"].3 - later[later.len() - 1]["chat-transcript"].3;
    assert!(height > 20.0, "{name} took room from the list");
    assert!((end - height).abs() <= 1.5, "{name}: in a pane with no room to rest in the rows end {end} points higher and the bar took {height} from the list: {lift:?}");
}

/// What no row can take. A box is never shorter than none, so a bar that took more from the list than the room under the end and the last row together had to
/// give was taken up to there and the rest rose at once: the roster was the tallest of the bars, and the last row here is the message that was sent, one line.
/// Pinned to the new fact (build125): the row of chips is 34 points at most (a chip and the air under it, with the working line at its end) whatever it holds,
/// and a line and the room of the live line give that: no row rises at once in the frame in which it comes, and the whole of it is the glide.
#[gpui_kit::test]
fn the_row_of_chips_is_what_the_last_row_and_the_room_can_give_so_no_row_rises_at_once_and_the_whole_rise_is_a_glide(cx: &mut TestAppContext) {
    let (before, first, later) = a_bar_comes_in_steps(cx, 560.0, thread_at_work(10), vec![a_subagent()], 14);
    let first_lift = lifted(&before, &first).unwrap_or(0.0);
    let lift: Vec<f32> = later.iter().map(|boxes| lifted(&before, boxes).unwrap_or(0.0)).collect();
    let height = before["chat-transcript"].3 - later[later.len() - 1]["chat-transcript"].3;
    assert!(first_lift.abs() <= 0.5, "no row rises in the frame in which the row of chips comes, for what it takes the last row and the room give: {first_lift}, then {lift:?}");
    assert!(lift.windows(2).all(|two| two[1] >= two[0] - 0.5), "the rows only rise, never sink and rise again: {lift:?}");
    assert!((lift[lift.len() - 1] - height).abs() <= 1.5, "the rows end {} points higher and the row took {height} from the list: {lift:?}", lift[lift.len() - 1]);
    assert!(height <= 34.5, "the row of chips takes no more than a chip and its air from the list: {height}");
}

#[gpui_kit::test]
fn a_goal_over_the_field_of_a_pane_that_is_not_tall_lifts_the_rows_in_a_glide_and_not_at_once(cx: &mut TestAppContext) {
    the_rows_rise_in_a_glide(cx, "chat-foot-chip-plan", vec![the_goal()]);
}

#[gpui_kit::test]
fn a_roster_over_the_field_of_a_pane_that_is_not_tall_lifts_the_rows_in_a_glide_and_not_at_once(cx: &mut TestAppContext) {
    the_rows_rise_in_a_glide(cx, "chat-foot-chip-agents", vec![a_subagent()]);
}

/// The message that waits is an item with no row, and it is the LAST item of the list: the room that is less than none goes under the last row that is drawn
/// (`render`), for a box of no height could not take it and the rows would rise at once by the part that it could not.
#[gpui_kit::test]
fn a_waiting_message_over_the_field_of_a_pane_that_is_not_tall_lifts_the_rows_in_a_glide_and_not_at_once(cx: &mut TestAppContext) {
    the_rows_rise_in_a_glide(cx, "chat-foot-chip-queue", vec![a_waiting_message()]);
}

/// The question that waits for an answer: the card over the field that asks it is the biggest of the bars. It has no row in the list (`list_slots::waits`).
fn a_question() -> Event {
    Event::Ask {
        id: 7,
        what: AskKind::Question,
        title: "Which parser?".into(),
        details: vec![],
        offers: vec!["Hand-written".into(), "nom".into()],
        shape: chat::Shape::default(),
    }
}

/// The question told, its card docked as the window docks it (`ask_sync`) and the frame drawn, all in one go.
fn the_question_comes(cx: &mut TestAppContext, handle: AnyWindowHandle, terminal: &Entity<Terminal>, view: &Entity<ChatView>) -> Boxes {
    cx.update_window(handle, |_, window, cx| {
        terminal.update(cx, |terminal, cx| terminal.hears(&[a_question()], cx));
        view.update(cx, |view, cx| {
            view.sync(cx);
            view.ask_sync(window, cx);
        });
        window.render_frame(cx);
        boxes_drawn()
    })
    .expect("the window is open")
}

#[gpui_kit::test]
fn the_card_that_asks_over_the_field_of_a_tall_pane_moves_no_row_in_the_frame_in_which_it_comes_or_after_it(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = chat_window(cx, true, thread_at_work(10));
    effort_card_frames::bring_to_front(cx, handle);
    frames(cx, handle, &view, 900.0);
    moment(cx, 300);
    frames(cx, handle, &view, 900.0);
    moment(cx, 700);
    let before = frames(cx, handle, &view, 900.0);
    let first = the_question_comes(cx, handle, &terminal, &view);
    let second = frame(cx, handle, &view);
    moment(cx, 600);
    let settled = frames(cx, handle, &view, 900.0);
    assert!(first.contains_key("chat-ask-7"), "the card is drawn in the first frame: {:?}", first.keys().filter(|name| name.starts_with("chat-ask")).collect::<Vec<_>>());
    assert_eq!(moved(&before, &first), Vec::<String>::new(), "a row moved in the frame in which the card came, in a pane that has the room for it");
    assert_eq!(moved(&first, &second), Vec::<String>::new(), "a row moved in the frame after it");
    assert_eq!(moved(&before, &settled), Vec::<String>::new(), "a row is not where it was once the card has come and a moment has passed");
}

#[gpui_kit::test]
fn a_bar_that_goes_from_over_the_field_of_a_tall_pane_leaves_the_rows_where_they_are(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = chat_window(cx, true, thread_at_work(10));
    effort_card_frames::bring_to_front(cx, handle);
    frames(cx, handle, &view, 900.0);
    moment(cx, 300);
    frames(cx, handle, &view, 900.0);
    moment(cx, 700);
    frames(cx, handle, &view, 900.0);
    hear(cx, handle, &terminal, &view, vec![the_goal()]);
    moment(cx, 600);
    let standing = frames(cx, handle, &view, 900.0);
    assert!(standing.contains_key("chat-foot-chip-plan"), "the chip is up");
    let gone = hear(cx, handle, &terminal, &view, vec![Event::Goal { goal: None }]);
    assert_eq!(moved(&standing, &gone), Vec::<String>::new(), "a row moved in the frame in which the bar went");
    moment(cx, 600);
    let settled = frames(cx, handle, &view, 900.0);
    assert!(!settled.contains_key("chat-foot-chip-plan"), "the chip is gone");
    assert_eq!(moved(&standing, &settled), Vec::<String>::new(), "a row moved after the bar had gone and a moment had passed");
}
