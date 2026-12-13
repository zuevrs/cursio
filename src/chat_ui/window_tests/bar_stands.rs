//! A bar that comes over the field must not move the text of a Thread (fix153 t4, b488, his way B; mended to the new fact by fix206, his way A of 2026-11-05):
//! the same rule as the line that says what the agent does now (`live_line`, `rest`). Since fix206 the chips of the row stand on the card's top edge in one
//! line with the working line (`foot_chips`), out of the flow, so the box of the list keeps its height when a chip comes and no row moves, in a pane that has
//! room under the end of the answer and in one that has none. Before this the bar took its height from the box of the list in the frame in which it came,
//! and a pane without room rose by the part that was missing, in a glide of `Tempo::LEAVE` (and, before fix153, by the whole height of the bar, and in a tall
//! pane sank back over the next moments: `follow_idle`, #6488, said what it did then).
use super::follow_and_line::{Boxes, hear, thread_at_work};
use super::follow_idle::{a_bar_comes, a_subagent, a_waiting_message, frame, frames, moment, moved, the_goal};
use super::jump_glide::Quiet;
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

/// What a bar does in a pane that is not tall (560 points): nothing moves, in the frame in which it comes or in any of the moments after it. Pinned to the new
/// fact (fix206): the chip stands on the card's top edge, out of the flow, so the box of the list is the one that it was and no row rises (a pane that is not
/// tall lifted every row by the part of the bar's height that the room under the end of the answer could not give, in a glide of some frames). `name` is the box
/// of the bar.
fn no_row_moves(cx: &mut TestAppContext, name: &str, bar: Vec<Event>) {
    let (before, first, later) = a_bar_comes_in_steps(cx, 560.0, thread_writing(), bar, 14);
    assert!(first.contains_key(name), "{name} is drawn in the first frame");
    // The chip is on the card's top edge, half over it, and not over the card as a row of its own.
    let (chip, card) = (later[later.len() - 1][name], later[later.len() - 1]["chat-field"]);
    // Mended to the newest fact (build326, his A948e of 2026-11-17): the chip is in the strip that stands ON the card's top edge, in the middle of it.
    assert!((chip.1 + chip.3 / 2.0 - super::files_strip_docked::strip_middle(card)).abs() <= 1.0, "{name} stands in the strip on the card's top edge: {chip:?} on {card:?}");
    assert_eq!(moved(&before, &first), Vec::<String>::new(), "the rows stand in the frame in which {name} came");
    for (at, boxes) in later.iter().enumerate() {
        assert_eq!(moved(&before, boxes), Vec::<String>::new(), "a row moved {at} frames after {name} came, in a pane that has no room to rest in");
        assert_eq!(boxes["chat-transcript"], before["chat-transcript"], "{name} took room from the list {at} frames after it came");
    }
}

/// What no room can give: the roster was the tallest of the bars, and the last row of this Thread is the message that was sent, one line. A bar that is no part of
/// the flow takes nothing from the list, so it takes nothing from the last row or from the room under it either: no row rises, at once or in a glide.
/// Pinned to the new fact (fix206): the line of chips is no row of the foot and has no height of its own (the row was 34 points at most, a chip and the air under it).
#[gpui_kit::test]
fn the_line_of_chips_takes_nothing_from_the_list_so_no_row_rises_at_once_or_in_a_glide(cx: &mut TestAppContext) {
    let (before, first, later) = a_bar_comes_in_steps(cx, 560.0, thread_at_work(10), vec![a_subagent()], 14);
    assert_eq!(moved(&before, &first), Vec::<String>::new(), "no row rises in the frame in which the line of chips comes");
    for (at, boxes) in later.iter().enumerate() {
        assert_eq!(moved(&before, boxes), Vec::<String>::new(), "a row rose {at} frames after the line of chips came");
        assert_eq!(boxes["chat-transcript"], before["chat-transcript"], "the line took room from the list {at} frames after it came: it has no height");
    }
}

#[gpui_kit::test]
fn a_goal_over_the_field_of_a_pane_that_is_not_tall_moves_no_row(cx: &mut TestAppContext) {
    no_row_moves(cx, "chat-foot-chip-plan", vec![the_goal()]);
}

#[gpui_kit::test]
fn a_roster_over_the_field_of_a_pane_that_is_not_tall_moves_no_row(cx: &mut TestAppContext) {
    no_row_moves(cx, "chat-foot-chip-agents", vec![a_subagent()]);
}

/// The message that waits is an item with no row, and it is the LAST item of the list: it takes nothing from the list either, for the line is out of the flow.
#[gpui_kit::test]
fn a_waiting_message_over_the_field_of_a_pane_that_is_not_tall_moves_no_row(cx: &mut TestAppContext) {
    no_row_moves(cx, "chat-foot-chip-queue", vec![a_waiting_message()]);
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

/// How far each row of the Thread rose from `from` to `to`, in points (less than none for a row that went down): the message boxes, the answers and the footers that both frames drew.
fn rises(from: &Boxes, to: &Boxes) -> Vec<f32> {
    to.iter()
        .filter(|(name, _)| name.starts_with("msg-box-") || name.starts_with("chat-said-") || name.starts_with("chat-footer-"))
        .filter_map(|(name, now)| from.get(name).map(|was| was.1 - now.1))
        .collect()
}

/// The card that asks is the one bar that takes its height from the box of the list, and the Thread no longer rests its end half-way up in a tall pane (`rest.rs` keeps one number
/// under the last row), so the room under the last row, and the last row, cannot give all of it. Mended to the new fact: where a tall pane once moved no row, the rows rise TOGETHER
/// by the part of the card's height that nothing could give, in the frame in which the card comes (`rest::under`, a room is never less than the last row is tall), they stand there in
/// the frame after it, and once a moment has passed the end of the Thread stands clear of the card. Where motion is not wanted this is still so (a test is such a place: `motion::tray_moves`);
/// where it is, the card takes its room by degrees and the rows go up with it (the test after this one).
#[gpui_kit::test]
fn the_card_that_asks_over_the_field_of_a_tall_pane_lifts_the_rows_together_by_what_the_room_could_not_give(cx: &mut TestAppContext) {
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
    let rose = rises(&before, &first);
    assert!(!rose.is_empty(), "rows of the Thread are drawn in both frames");
    assert!(rose.iter().all(|by| (by - rose[0]).abs() <= 0.5), "the rows rise together in the frame in which the card came, none by itself: {rose:?}");
    let card = first["chat-ask-7"].3;
    assert!(rose[0] > 0.5 && rose[0] < card, "they rise by the part of the card's {card} points that the room under the end could not give, not by none and not by all of it: {}", rose[0]);
    assert_eq!(moved(&first, &second), Vec::<String>::new(), "a row moved in the frame after it");
    assert!(rises(&first, &settled).iter().all(|by| *by >= -0.5), "no row goes down once the card has come");
    let last = settled.iter().filter(|(name, _)| name.starts_with("msg-box-")).map(|(_, one)| *one).max_by(|a, b| a.1.total_cmp(&b.1)).expect("a message is in sight");
    assert!(last.1 + last.3 <= settled["chat-ask-7"].1 + 0.5, "the end of the Thread stands clear of the card once a moment has passed: {last:?} over {:?}", settled["chat-ask-7"]);
}

/// Where less motion is asked the card that asks comes at once and the room that the line kept is gone in the same frame, so the rows are where they will stand in the frame in which
/// the card comes and none moves after it: no part of the rise comes late.
#[gpui_kit::test]
fn the_card_that_asks_with_less_motion_puts_the_rows_where_they_stay_in_the_frame_in_which_it_comes(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = chat_window(cx, true, thread_at_work(10));
    effort_card_frames::bring_to_front(cx, handle);
    let _quiet = Quiet::on(cx);
    frames(cx, handle, &view, 900.0);
    moment(cx, 300);
    frames(cx, handle, &view, 900.0);
    moment(cx, 700);
    let before = frames(cx, handle, &view, 900.0);
    let first = the_question_comes(cx, handle, &terminal, &view);
    assert!(first.contains_key("chat-ask-7"), "the card is drawn in the first frame");
    let rose = rises(&before, &first);
    assert!(rose.iter().any(|by| *by > 0.5), "the rows rise in the frame in which the card comes: {rose:?}");
    assert!(rose.iter().all(|by| (by - rose[0]).abs() <= ROUNDED), "the rows rise together, none by itself: {rose:?}");
    for at in 0..10 {
        moment(cx, 25);
        let later = frame(cx, handle, &view);
        assert_eq!(moved(&first, &later), Vec::<String>::new(), "a row moved {at} frames after the card came");
    }
    let last = first.iter().filter(|(name, _)| name.starts_with("msg-box-")).map(|(_, one)| *one).max_by(|a, b| a.1.total_cmp(&b.1)).expect("a message is in sight");
    assert!(last.1 + last.3 <= first["chat-ask-7"].1 + 0.5, "the end of the Thread stands clear of the card in the frame in which it comes: {last:?} over {:?}", first["chat-ask-7"]);
}

/// How far two rows that rose together may be apart in a frame: the probe names whole points, so the rise of each row is rounded twice, and a rise that is a part of a point shows as a point
/// or two between rows that did not move apart.
const ROUNDED: f32 = 2.0;

/// Where motion is wanted the card that asks has no height in the frame in which it comes and takes its room from the list by degrees over the time of the rows' own move
/// (`ask_dock::room_comes`), so the rows of a tall pane go up TOGETHER with it, a part in each frame, and not by all of what the room could not give in the first. What is pinned is how the
/// rows move in the frames, and never how far: no row moves in the first frame, in every frame after it they rise together and never sink, no frame takes the most of the whole rise, and once a
/// moment has passed the end of the Thread stands clear of the card as it does where the room is taken at once. Mended to the new fact: the rise of a frame is a part of a point, where the
/// rise of the test before was one whole number, so "together" is to within the rounding of the boxes (`ROUNDED`), which is still far from a row that moves by itself (tens of points).
#[gpui_kit::test]
fn the_card_that_asks_takes_its_room_by_degrees_and_the_rows_go_up_with_it_together(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let _by_degrees = crate::chat_ui::motion::room_by_degrees_in_test();
    let (_guard, handle, terminal, view) = chat_window(cx, true, thread_at_work(10));
    effort_card_frames::bring_to_front(cx, handle);
    frames(cx, handle, &view, 900.0);
    moment(cx, 300);
    frames(cx, handle, &view, 900.0);
    moment(cx, 700);
    let before = frames(cx, handle, &view, 900.0);
    let first = the_question_comes(cx, handle, &terminal, &view);
    let mut stood = vec![before, first];
    for _ in 0..16 {
        moment(cx, 25);
        stood.push(frame(cx, handle, &view));
    }
    let steps: Vec<Vec<f32>> = stood.windows(2).map(|pair| rises(&pair[0], &pair[1])).collect();
    assert!(steps[0].iter().all(|by| by.abs() <= 0.5), "no row moves in the frame in which the card comes: {:?}", steps[0]);
    for (at, rose) in steps.iter().enumerate() {
        let one = rose.first().copied().unwrap_or(0.0);
        assert!(rose.iter().all(|by| (by - one).abs() <= ROUNDED), "the rows rise together in frame {at}, none by itself: {rose:?}");
        assert!(rose.iter().all(|by| *by >= -0.5), "no row goes down in frame {at}: {rose:?}");
    }
    let total = rises(&stood[0], &stood[stood.len() - 1]).first().copied().unwrap_or(0.0);
    assert!(total > 0.5, "the card took room from the list in the end: {total}");
    for (at, rose) in steps.iter().enumerate() {
        let one = rose.first().copied().unwrap_or(0.0);
        assert!(one <= total * 0.75 + 0.5, "frame {at} lifted {one} of the {total} points that the rows rose in all: the rise is not by degrees");
    }
    let settled = &stood[stood.len() - 1];
    assert!(settled.contains_key("chat-ask-7"), "the card is drawn once it has come");
    let last = settled.iter().filter(|(name, _)| name.starts_with("msg-box-")).map(|(_, one)| *one).max_by(|a, b| a.1.total_cmp(&b.1)).expect("a message is in sight");
    assert!(last.1 + last.3 <= settled["chat-ask-7"].1 + 0.5, "the end of the Thread stands clear of the card once a moment has passed: {last:?} over {:?}", settled["chat-ask-7"]);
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
