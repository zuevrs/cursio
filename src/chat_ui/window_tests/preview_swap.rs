//! The old conversation at once, in the window (build89, `s2` and `s3`): a Thread that goes back to a session shows the rows that `cursio acp` read
//! from the agent's own file in place of the card of the load, says in its field who it connects to, keeps what is typed, and offers the way back to
//! the Terminal as a quiet word after a while. When the agent is up its replay takes the place of the rows whole: no row is in the list twice, the end
//! of the list stays where it was, and a reader who had gone up into the rows is at the same message. Each test is told to the window as the program
//! of the pane tells it (no agent runs).

use super::omp_field_stays::{Begins, hello, omp_window};
use super::*;
use crate::chat::{Event, PreviewRow};
use crate::widgets;
use std::cell::Cell;
use std::collections::BTreeMap;
use std::rc::Rc;

type Boxes = BTreeMap<String, (f32, f32, f32, f32)>;

fn asked(n: usize) -> String {
    format!("message {n}")
}

fn answered(n: usize) -> String {
    format!("Answer {n}: what was found in the files, in a few words, so that the row is a line or two tall.")
}

/// What `cursio acp` reads from the file for the exchanges `range`: his message and the answer of each.
fn preview_of(range: std::ops::Range<usize>) -> Event {
    Event::Preview {
        rows: range.flat_map(|n| [PreviewRow { user: true, text: asked(n) }, PreviewRow { user: false, text: answered(n) }]).collect(),
    }
}

/// The same exchanges as the agent replays them.
fn replay_of(range: std::ops::Range<usize>) -> Vec<Event> {
    range
        .flat_map(|n| {
            [Event::User { text: asked(n), queued: false, files: Vec::new() }, Event::Said { text: answered(n), fresh: true }]
        })
        .collect()
}

/// The same, with a thing that the agent ran between what was asked and what it said (the file that was read has none of them).
fn replay_with_tools(range: std::ops::Range<usize>) -> Vec<Event> {
    range
        .flat_map(|n| {
            [
                Event::User { text: asked(n), queued: false, files: Vec::new() },
                Event::ToolBegan {
                    id: format!("call-{n}"),
                    title: format!("Read file {n}"),
                    kind: "read".into(),
                    parent: None,
                    agent: None,
                    args: None,
                },
                Event::ToolEnded { id: format!("call-{n}"), title: format!("Read file {n}"), ok: true, details: Vec::new(), stopped: false },
                Event::Said { text: answered(n), fresh: true },
            ]
        })
        .collect()
}

/// What the agent says when the replay is over and it is up.
fn up() -> Vec<Event> {
    vec![hello(true, Some("s-1")), Event::Resumed { loaded: true, told: 0 }]
}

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

fn boxes(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Boxes {
    cx.update_window(handle, |_, window, cx| frames_of(window, cx)).unwrap()
}

/// The conversation is told by hand, and the view is told with it, as the window does it when the pane changes (the observer of `ChatView::new`).
fn hear(cx: &mut TestAppContext, terminal: &Entity<Terminal>, view: &Entity<ChatView>, events: Vec<Event>) {
    cx.update(|cx| {
        terminal.update(cx, |terminal, cx| terminal.hears(&events, cx));
        view.update(cx, |view, cx| {
            view.sync(cx);
            view.note_preview(cx);
            view.come_back_now(cx);
        });
    });
}

fn wheel_at(window: &mut Window, cx: &mut App, x: f32, y: f32, up: f32) {
    let wheel = gpui_kit::PlatformInput::ScrollWheel(gpui_kit::ScrollWheelEvent {
        position: gpui_kit::point(px(x), px(y)),
        delta: gpui_kit::ScrollDelta::Pixels(gpui_kit::point(px(0.0), px(up))),
        modifiers: gpui_kit::Modifiers::none(),
        touch_phase: gpui_kit::TouchPhase::Moved,
    });
    window.dispatch_event(wheel, cx);
}

/// From what height of the window to what height the row of the item `ix` was drawn.
fn row_of(view: &Entity<ChatView>, ix: usize, cx: &mut TestAppContext) -> Option<(f32, f32)> {
    cx.update(|cx| view.read(cx).spans.borrow().span_of(ix))
}

/// The item that the Thread says it is read at.
fn place_of(view: &Entity<ChatView>, cx: &mut TestAppContext) -> Option<usize> {
    cx.update(|cx| view.read(cx).reading_place(cx))
}

/// What the person or the agent said in the item `ix`.
fn said_in(terminal: &Entity<Terminal>, ix: usize, cx: &mut TestAppContext) -> String {
    cx.update(|cx| match terminal.read(cx).chat().and_then(|log| log.items.get(ix)) {
        Some(Item::User { text, .. }) | Some(Item::Said(text)) => text.clone(),
        other => format!("{other:?}"),
    })
}

fn says(view: &Entity<ChatView>, cx: &mut TestAppContext) -> String {
    cx.update(|cx| view.read(cx).says.clone())
}

fn a_state_is_drawn(seen: &Boxes) -> bool {
    seen.keys().any(|name| name.starts_with("chat-state-"))
}

#[gpui_kit::test]
fn a_thread_that_goes_back_to_a_session_with_no_preview_has_the_card_of_the_load_as_it_had(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, _terminal, view) = omp_window(cx, Begins::Asked("s-1"), vec![Event::Reset, hello(false, Some("s-1"))]);
    size_to(cx, handle, 1000.0, 700.0);
    let seen = boxes(cx, handle);
    assert!(a_state_is_drawn(&seen), "an agent that has no file to read has the card of the load over the room: {seen:?}");
    assert!(!seen.contains_key("chat-back-to-terminal"), "the way back is the card's own, not a button of the field: {seen:?}");
    assert_eq!(says(&view, cx), "Connecting to omp", "the field says who it connects to, with the card or without it");
}

#[gpui_kit::test]
fn the_rows_of_the_old_conversation_stand_in_place_of_the_card_and_the_field_says_who_it_connects_to(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, _terminal, view) = omp_window(cx, Begins::Asked("s-1"), vec![Event::Reset, hello(false, Some("s-1")), preview_of(12..20)]);
    size_to(cx, handle, 1000.0, 700.0);
    let seen = boxes(cx, handle);
    assert!(!a_state_is_drawn(&seen), "no card of the load over rows that are there: {seen:?}");
    assert!(seen.contains_key("chat-transcript"), "the list is drawn: {seen:?}");
    assert!(!seen.contains_key("chat-edge"), "the pill of the start is not said over rows that say who it is: {seen:?}");
    assert_eq!(cx.update(|cx| view.read(cx).rows.len()), 16, "eight exchanges, a row for each thing said");
    assert_eq!(says(&view, cx), "Connecting to omp");
}

#[gpui_kit::test]
fn what_is_typed_while_the_rows_stand_is_kept_and_not_sent_and_the_way_back_comes_after_three_seconds(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, _terminal, view) = omp_window(cx, Begins::Asked("s-1"), vec![Event::Reset, hello(false, Some("s-1")), preview_of(12..20)]);
    size_to(cx, handle, 1000.0, 700.0);
    let back = Rc::new(Cell::new(0));
    let heard = back.clone();
    cx.update(|cx| cx.subscribe(&view, move |_, event: &ChatEvent, _| if matches!(event, ChatEvent::OpenTerminal) { heard.set(heard.get() + 1) }).detach());
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.composer.update(cx, |input, cx| input.set_value("keep me", window, cx));
            view.empty = false;
            view.send(window, cx);
        });
        assert_eq!(view.read(cx).draft(cx), "keep me", "Enter while the agent is not up keeps what was typed, with rows over the room as without");
    })
    .unwrap();
    widgets::advance_clock(Duration::from_millis(2_900));
    cx.update(|cx| view.update(cx, |_, cx| cx.notify()));
    settle(cx, handle);
    assert!(!boxes(cx, handle).contains_key("chat-back-to-terminal"), "a start that is quick shows no way back");
    widgets::advance_clock(Duration::from_millis(200));
    cx.update(|cx| view.update(cx, |_, cx| cx.notify()));
    settle(cx, handle);
    let seen = boxes(cx, handle);
    assert!(seen.contains_key("chat-back-to-terminal"), "after three seconds the way back is a word on the top edge of the field");
    // It stands in the pill of the start, whose middle is on the top edge of the card and which has the card's own tone, so that the edge does not
    // run through the word.
    let (card, pill, word) = (seen["chat-field"], seen["chat-edge"], seen["chat-back-to-terminal"]);
    assert!((pill.1 + pill.3 / 2.0 - card.1).abs() < 0.75, "the pill's middle is on the card's top edge: {pill:?} over {card:?}");
    assert!(word.0 >= pill.0 - 0.5 && word.1 >= pill.1 - 0.5 && word.0 + word.2 <= pill.0 + pill.2 + 0.5 && word.1 + word.3 <= pill.1 + pill.3 + 0.5, "the word is inside the pill: {word:?} in {pill:?}");
    cx.update_window(handle, |_, window, cx| {
        click_named(window, cx, "chat-back-to-terminal");
        assert_eq!(view.read(cx).draft(cx), "keep me", "what was typed is still there");
    })
    .unwrap();
    assert_eq!(back.get(), 1, "the word asks the window for the Terminal, once");
}

#[gpui_kit::test]
fn the_session_takes_the_place_of_the_rows_whole_and_the_end_of_the_list_stays_where_it_was(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = omp_window(cx, Begins::Asked("s-1"), vec![Event::Reset, hello(false, Some("s-1")), preview_of(12..20)]);
    size_to(cx, handle, 1000.0, 560.0);
    let before = row_of(&view, 15, cx).expect("the last row of the preview is drawn");
    // The session is told behind the rows: nothing changes on the screen while it is.
    hear(cx, &terminal, &view, vec![Event::Loading { total: 40 }]);
    hear(cx, &terminal, &view, replay_of(0..20));
    settle(cx, handle);
    assert_eq!(cx.update(|cx| view.read(cx).rows.len()), 16, "the rows of the preview stand while the replay goes on");
    assert_eq!(row_of(&view, 15, cx), Some(before));
    assert!(!a_state_is_drawn(&boxes(cx, handle)));
    // The agent is up: the replay is the list.
    hear(cx, &terminal, &view, up());
    settle(cx, handle);
    let (count, texts) = cx.update(|cx| {
        let log = terminal.read(cx).chat().unwrap();
        (log.items.len(), log.items.iter().map(|item| format!("{item:?}")).collect::<Vec<_>>())
    });
    assert_eq!(count, 40, "the twenty exchanges that the agent told, and not the eight that were read first on top of them");
    let mut once = texts.clone();
    once.sort();
    once.dedup();
    assert_eq!(once.len(), texts.len(), "no row of the Thread is there twice: {texts:?}");
    assert_eq!(cx.update(|cx| view.read(cx).rows.len()), 40, "the list is made of the rows that the agent told");
    let after = row_of(&view, 39, cx).expect("the last row is drawn");
    assert!((after.0 - before.0).abs() < 0.5 && (after.1 - before.1).abs() < 0.5, "the end of the list did not move: {before:?} then {after:?}");
    assert_eq!(says(&view, cx), "Ask anything, @ for files");
    assert!(!a_state_is_drawn(&boxes(cx, handle)));
}

#[gpui_kit::test]
fn what_the_person_said_has_its_time_after_the_swap_as_in_a_thread_that_loaded_the_session(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = omp_window(cx, Begins::Asked("s-1"), vec![Event::Reset, hello(false, Some("s-1")), preview_of(12..20)]);
    size_to(cx, handle, 1000.0, 560.0);
    hear(cx, &terminal, &view, vec![Event::Loading { total: 40 }]);
    hear(cx, &terminal, &view, replay_of(0..20));
    hear(cx, &terminal, &view, up());
    settle(cx, handle);
    let (users, stamped) = cx.update(|cx| {
        let log = terminal.read(cx).chat().unwrap();
        let users: Vec<usize> =
            log.items.iter().enumerate().filter(|(_, item)| matches!(item, Item::User { queued: false, .. })).map(|(at, _)| at).collect();
        let mut stamped: Vec<usize> = view.read(cx).stamps.keys().copied().collect();
        stamped.sort_unstable();
        (users, stamped)
    });
    assert_eq!(users.len(), 20, "the twenty things that the person said came with the replay");
    assert_eq!(stamped, users, "each of them has its time, and nothing else has one (the replay ends no turn): the time shows over a message that is pointed at");
}

#[gpui_kit::test]
fn a_reader_who_went_up_into_the_rows_is_at_the_same_message_when_the_session_takes_their_place(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = omp_window(cx, Begins::Asked("s-1"), vec![Event::Reset, hello(false, Some("s-1")), preview_of(12..20)]);
    size_to(cx, handle, 1000.0, 560.0);
    let list = boxes(cx, handle)["chat-transcript"];
    cx.update_window(handle, |_, window, cx| wheel_at(window, cx, list.0 + list.2 / 2.0, list.1 + list.3 / 2.0, 200.0)).unwrap();
    settle(cx, handle);
    let was = place_of(&view, cx).expect("away from the end the Thread says where it is read");
    let words = said_in(&terminal, was, cx);
    let was_at = row_of(&view, was, cx).expect("the row at the top is drawn");
    hear(cx, &terminal, &view, replay_of(0..20));
    hear(cx, &terminal, &view, up());
    settle(cx, handle);
    settle(cx, handle);
    let now = place_of(&view, cx).expect("the reader is still away from the end");
    assert_eq!(said_in(&terminal, now, cx), words, "the same message is at the top of the list, found by what it says: item {was} is now item {now}");
    assert!(now < 39, "the reader did not go to the end");
    let now_at = row_of(&view, now, cx).expect("the row at the top is drawn");
    assert!((now_at.0 - was_at.0).abs() < 0.5 && (now_at.1 - was_at.1).abs() < 0.5, "and it stands where it stood, not a row to the side: {was_at:?} then {now_at:?}");
}

#[gpui_kit::test]
fn rows_that_the_session_has_between_the_ones_that_were_read_come_in_without_moving_what_the_reader_looks_at(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = omp_window(cx, Begins::Asked("s-1"), vec![Event::Reset, hello(false, Some("s-1")), preview_of(12..20)]);
    size_to(cx, handle, 1000.0, 560.0);
    let list = boxes(cx, handle)["chat-transcript"];
    cx.update_window(handle, |_, window, cx| wheel_at(window, cx, list.0 + list.2 / 2.0, list.1 + list.3 / 2.0, 200.0)).unwrap();
    settle(cx, handle);
    let was = place_of(&view, cx).expect("away from the end the Thread says where it is read");
    let words = said_in(&terminal, was, cx);
    let was_at = row_of(&view, was, cx).expect("the row at the top is drawn");
    hear(cx, &terminal, &view, replay_with_tools(0..20));
    hear(cx, &terminal, &view, up());
    settle(cx, handle);
    settle(cx, handle);
    let now = place_of(&view, cx).expect("the reader is still away from the end");
    assert_eq!(said_in(&terminal, now, cx), words, "the same message is at the top of the list: item {was} is now item {now}");
    let now_at = row_of(&view, now, cx).expect("the row at the top is drawn");
    assert!((now_at.0 - was_at.0).abs() < 0.5, "the things that the agent ran above and between the rows came in without moving it: {was_at:?} then {now_at:?}");
    assert_eq!(cx.update(|cx| view.read(cx).list.read(cx).item_count()), cx.update(|cx| view.read(cx).rows.len()), "the list has a row for each row that is built");
}

#[gpui_kit::test]
fn a_reader_at_the_end_stays_at_the_end_when_the_session_has_things_between_the_rows_that_were_read(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = omp_window(cx, Begins::Asked("s-1"), vec![Event::Reset, hello(false, Some("s-1")), preview_of(12..20)]);
    size_to(cx, handle, 1000.0, 560.0);
    let before = row_of(&view, 15, cx).expect("the last row of the preview is drawn");
    hear(cx, &terminal, &view, replay_with_tools(0..20));
    hear(cx, &terminal, &view, up());
    settle(cx, handle);
    let last = cx.update(|cx| terminal.read(cx).chat().unwrap().items.len()) - 1;
    let after = row_of(&view, last, cx).expect("the last row is drawn");
    assert!((after.1 - before.1).abs() < 0.5, "the end of the list did not move: {before:?} then {after:?}");
    assert!(cx.update(|cx| view.read(cx).list.read(cx).is_following_tail()), "and the list goes on following the end");
}

#[gpui_kit::test]
fn a_session_that_holds_less_than_the_rows_say_ends_the_preview_and_shows_what_the_session_has(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = omp_window(cx, Begins::Asked("s-1"), vec![Event::Reset, hello(false, Some("s-1")), preview_of(12..20)]);
    size_to(cx, handle, 1000.0, 560.0);
    hear(cx, &terminal, &view, vec![Event::Loading { total: 4 }]);
    settle(cx, handle);
    let items = cx.update(|cx| terminal.read(cx).chat().unwrap().items.len());
    assert_eq!(items, 0, "the file was longer than what the agent says it has: the rows are not what it will tell");
    assert!(cx.update(|cx| view.read(cx).states.read(cx).hides_the_list(cx)), "the card of the load is over the room again, and what the list holds is not seen");
}

/// A session of twenty thousand updates takes the place of the rows in a few milliseconds of the window's own work (13 ms of CPU time in this
/// test, which is built without optimisation, and the app's is far less), so what the clock's stage `replay_quiet` to `swap_done` shows (a frame
/// or two, and the pipe) is not this work. The time is the thread's CPU time, so a loaded machine does not count; the bound is ten times what was seen.
#[gpui_kit::test]
fn the_swap_of_a_session_of_twenty_thousand_updates_costs_the_window_a_few_milliseconds(cx: &mut TestAppContext) {
    use crate::testkit::mutate::thread_cpu_time;
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = omp_window(cx, Begins::Asked("s-1"), vec![Event::Reset, hello(false, Some("s-1")), preview_of(9992..10_000)]);
    size_to(cx, handle, 1000.0, 700.0);
    hear(cx, &terminal, &view, vec![Event::Loading { total: 20_000 }]);
    hear(cx, &terminal, &view, replay_of(0..10_000));
    settle(cx, handle);
    let began = thread_cpu_time();
    hear(cx, &terminal, &view, up());
    let swap = thread_cpu_time().saturating_sub(began);
    let began = thread_cpu_time();
    settle(cx, handle);
    let frames = thread_cpu_time().saturating_sub(began);
    assert_eq!(cx.update(|cx| terminal.read(cx).chat().unwrap().items.len()), 20_000, "the agent's twenty thousand updates are the Thread");
    assert!(cx.update(|cx| view.read(cx).list.read(cx).is_following_tail()), "and the list goes on following the end");
    assert!(swap < std::time::Duration::from_millis(150), "the swap took {swap:?} of the window's own time");
    assert!(frames < std::time::Duration::from_millis(150), "the four frames after it took {frames:?}");
}

/// A Thread that was opened at a message that a search found (`show_hit`, find anything) waits for the whole conversation: the rows of a preview
/// are only the last of it, and the count of the messages before the one meant is of all of them. So the message is looked for among the rows of
/// the replay and is lit when they have taken the preview's place. (The first build of the preview looked at once, found nothing among the
/// rows, gave the wish up, and `search_threads_gui.sh` saw the message loaded and not lit: the wait was for the card of the load, and the card is
/// not there while the rows stand.)
#[gpui_kit::test]
fn a_thread_opened_at_a_message_waits_for_the_replay_and_lights_the_message_after_the_swap(cx: &mut TestAppContext) {
    use crate::session_index::Words;
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = omp_window(cx, Begins::Asked("s-1"), vec![Event::Reset, hello(false, Some("s-1")), preview_of(8..12)]);
    size_to(cx, handle, 1000.0, 700.0);
    let seek = |cx: &mut TestAppContext| cx.update(|cx| view.update(cx, |view, cx| view.hit_seek(cx)));
    let lit_somewhere = |cx: &mut TestAppContext| {
        cx.update(|cx| {
            let count = terminal.read(cx).chat().unwrap().items.len();
            (0..count).any(|ix| view.read(cx).hit_light(ix).is_some())
        })
    };
    // The message that was meant is far back, among what only the replay has.
    cx.update(|cx| view.update(cx, |view, cx| view.show_hit(Words::parse("zebrafish").unwrap(), 0, cx)));
    let mut replay = replay_of(0..12);
    replay[5] = Event::Said { text: "The zebrafish layer is dropped, in a few words, so that the row is a line or two tall.".into(), fresh: true };
    hear(cx, &terminal, &view, vec![Event::Loading { total: 24 }]);
    hear(cx, &terminal, &view, replay);
    seek(cx);
    settle(cx, handle);
    assert!(!lit_somewhere(cx), "while the rows stand nothing is lit: the message meant is not among them, and the wish is not given up");
    hear(cx, &terminal, &view, up());
    seek(cx);
    settle(cx, handle);
    let at = cx
        .update(|cx| terminal.read(cx).chat().unwrap().items.iter().position(|item| matches!(item, Item::Said(text) if text.contains("zebrafish"))))
        .expect("the replay has the message");
    assert!(cx.update(|cx| matches!(view.read(cx).hit_light(at), Some(crate::chat_ui::find::Hit::Current))), "the message of the replay is lit");
    let drawn = boxes(cx, handle);
    let (hit, transcript) = (drawn.get(&format!("chat-find-hit-{at}")).copied().expect("the lit message is drawn"), drawn["chat-transcript"]);
    assert!(hit.1 >= transcript.1 - 1.0 && hit.1 + hit.3 <= transcript.1 + transcript.3 + 1.0, "and it is in view: {hit:?} in {transcript:?}");
}
