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
        rows: range.flat_map(|n| [PreviewRow { user: true, text: asked(n), at: None }, PreviewRow { user: false, text: answered(n), at: None }]).collect(),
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
    let wheel = gpui_kit::PlatformInput::Scroll(gpui_kit::ScrollEvent {
        position: gpui_kit::point(px(x), px(y)),
        delta: gpui_kit::ScrollDelta::Pixels(gpui_kit::point(px(0.0), px(up))),
        modifiers: gpui_kit::Modifiers::none(),
        touch_phase: gpui_kit::TouchPhase::Moved,
        source: gpui_kit::ScrollSource::Pointer,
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
    // Mended by build81 b2: the field takes words from the first frame and its grey words are the ordinary ones, with the card of the load over the
    // room as without it (it said `Connecting to omp` and took no letter before).
    assert_eq!(says(&view, cx), "Ask anything, @ for files", "the field has its ordinary words, with the card or without it");
    assert!(cx.update(|cx| view.read(cx).takes_words(cx)), "and takes words while the session loads");
}

#[gpui_kit::test]
fn the_rows_of_the_old_conversation_stand_in_place_of_the_card_and_the_field_has_its_ordinary_words(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, _terminal, view) = omp_window(cx, Begins::Asked("s-1"), vec![Event::Reset, hello(false, Some("s-1")), preview_of(12..20)]);
    size_to(cx, handle, 1000.0, 700.0);
    let seen = boxes(cx, handle);
    assert!(!a_state_is_drawn(&seen), "no card of the load over rows that are there: {seen:?}");
    assert!(seen.contains_key("chat-transcript"), "the list is drawn: {seen:?}");
    assert!(!seen.contains_key("chat-edge"), "the pill of the start is not said over rows that say who it is: {seen:?}");
    assert_eq!(cx.update(|cx| view.read(cx).rows.len()), 16, "eight exchanges, a row for each thing said");
    // Mended to the new fact (his A964d): the conversation has messages in it, so the grey words are the follow-up's and no longer what the field is for. What build81 b2
    // said stands: they are the field's own words under the rows and not `Connecting to omp`.
    assert_eq!(says(&view, cx), "Send follow-up", "build81 b2: the grey words are the field's own under the rows (they said `Connecting to omp`)");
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
        // Mended by build81 b2: Enter in a Thread whose agent is on its way holds the message in the strip over the field (it waits and goes when
        // the agent is up), with rows over the room as without; it used to stay in the field. Nothing is told to the agent, and nothing is lost.
        assert_eq!(view.read(cx).held_words(), ["keep me"], "Enter while the agent is not up holds what was typed, with rows over the room as without");
        assert_eq!(view.read(cx).draft(cx), "", "the field is empty: the words are in the strip");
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
    // Mended by build125: the message that waits is the chip `Queue` of the row over the card (it was a strip docked on the card, and the pill stood
    // over that strip), and the pill stands at the left end of that row, with the chip after it. Without a row its middle is on the card's top edge.
    // Mended by fix206 (the owner's way A): the row is no row over the card but the ONE line on its top edge, so the pill stands in it, centred on the edge, as it does
    // without a chip.
    let (row, chip) = (seen.get("chat-foot-row").copied().expect("the row over the card is there"), seen.get("chat-foot-chip-queue").copied().expect("the message that waits is the chip of the queue"));
    // Mended to the newest fact (build326, his A948e of 2026-11-17): the line is ONE strip that stands ON the card's top edge, so its bottom is the card's top.
    // Mended to the new fact (pack_composer_popups_like_cursor_1127): the row stands over the card, not on it.
    assert!(pill.1 >= row.1 - 0.5 && pill.1 + pill.3 <= row.1 + row.3 + 0.5 && row.1 + row.3 <= card.1 + 0.5, "the pill stands in the row over the card: {pill:?} in {row:?} (card {card:?})");
    assert!(pill.0 + pill.2 <= chip.0 + 0.5, "and the chip of the queue is after it: {pill:?} {chip:?}");
    assert!(word.0 >= pill.0 - 0.5 && word.1 >= pill.1 - 0.5 && word.0 + word.2 <= pill.0 + pill.2 + 0.5 && word.1 + word.3 <= pill.1 + pill.3 + 0.5, "the word is inside the pill: {word:?} in {pill:?}");
    cx.update_window(handle, |_, window, cx| {
        click_named(window, cx, "chat-back-to-terminal");
        assert_eq!(view.read(cx).held_words(), ["keep me"], "what was typed is still there, in the queue");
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
    // Mended to the new fact (his A964d): the twenty exchanges are in the Thread, so the empty field says how the next message goes.
    assert_eq!(says(&view, cx), "Send follow-up");
    assert!(!a_state_is_drawn(&boxes(cx, handle)));
}

// This pin said that each message of the replay is stamped with the time of the swap ("as in a Thread that loaded the session"), so that the strip
// under a message of a session that was gone back to said the moment that the window loaded it. That is the fault b570 mends: the replay is the
// session's own history and the moment of the load is no time of its words. A message shows the time that the file gave it, or none
// (`replay_times.rs` pins both); what is pinned here is that the swap makes no stamp of its own.
#[gpui_kit::test]
fn what_the_person_said_is_not_stamped_with_the_moment_of_the_swap_for_it_is_the_sessions_own_history(cx: &mut TestAppContext) {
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
    assert!(stamped.is_empty(), "none of them is stamped with the moment of the swap, and nothing else is (the replay ends no turn): {stamped:?}");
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

/// What the Thread holds as words, in the order it holds them: the messages of the person and the answers of the agent, and no other row.
fn words_of(terminal: &Entity<Terminal>, cx: &mut TestAppContext) -> Vec<String> {
    cx.update(|cx| {
        let Some(log) = terminal.read(cx).chat() else { return Vec::new() };
        log.items
            .iter()
            .filter_map(|item| match item {
                Item::User { text, .. } | Item::Said(text) => Some(text.clone()),
                _ => None,
            })
            .collect()
    })
}

/// The words of the exchanges that `replay_of(0..exchanges)` tells, as a Thread that has the session holds them: each said once, in the order they were said.
fn the_session_of(exchanges: usize) -> Vec<String> {
    (0..exchanges).flat_map(|n| [asked(n), answered(n)]).collect()
}

/// The Thread is read away from the end of the rows of its preview, as a reader who went up by hand into them is.
fn read_away(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    let list = boxes(cx, handle)["chat-transcript"];
    cx.update_window(handle, |_, window, cx| wheel_at(window, cx, list.0 + list.2 / 2.0, list.1 + list.3 / 2.0, 200.0)).unwrap();
    settle(cx, handle);
}

/// What a Thread that has the session shows, once the program has told it: the rows of the session and no others, as the list is made of them, with the field that asks for a follow-up.
fn the_session_is_the_thread(cx: &mut TestAppContext, handle: AnyWindowHandle, terminal: &Entity<Terminal>, view: &Entity<ChatView>) {
    the_session_of_is_the_thread(20, cx, handle, terminal, view);
}

/// The same for a session of `exchanges` exchanges.
fn the_session_of_is_the_thread(exchanges: usize, cx: &mut TestAppContext, handle: AnyWindowHandle, terminal: &Entity<Terminal>, view: &Entity<ChatView>) {
    assert_eq!(words_of(terminal, cx), the_session_of(exchanges), "the session is the Thread: each message and answer once, in the order they were said");
    assert_eq!(cx.update(|cx| view.read(cx).rows.len()), 2 * exchanges, "the list is made of the rows that the agent told");
    assert_eq!(cx.update(|cx| view.read(cx).list.read(cx).item_count()), 2 * exchanges, "with a row of the list for each");
    assert_eq!(says(view, cx), "Send follow-up");
    assert!(!a_state_is_drawn(&boxes(cx, handle)));
}

// The read of the session's file that gave the rows comes back a second time, slowly, when the agent has been up for a while: what it says is the session's own by now, and is not put in
// again, and the reader does not move.
#[gpui_kit::test]
fn a_preview_that_comes_when_the_session_is_the_thread_is_left_out_and_the_reader_stays_where_they_were(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = omp_window(cx, Begins::Asked("s-1"), vec![Event::Reset, hello(false, Some("s-1")), preview_of(12..20)]);
    size_to(cx, handle, 1000.0, 560.0);
    read_away(cx, handle);
    hear(cx, &terminal, &view, vec![Event::Loading { total: 40 }]);
    hear(cx, &terminal, &view, replay_of(0..20));
    hear(cx, &terminal, &view, up());
    settle(cx, handle);
    settle(cx, handle);
    let place = place_of(&view, cx).expect("the reader is still away from the end");
    // Two reads of the file that were slow, the second of an older stretch of it, come after the session.
    hear(cx, &terminal, &view, vec![preview_of(12..20)]);
    hear(cx, &terminal, &view, vec![preview_of(0..8)]);
    settle(cx, handle);
    the_session_is_the_thread(cx, handle, &terminal, &view);
    assert!(!cx.update(|cx| terminal.read(cx).chat().unwrap().previewing()), "no preview stands over the session");
    assert_eq!(place_of(&view, cx), Some(place), "and the reader is where they were");
}

// The session is asked for again while the rows of the first ask stand (the pane goes back to it once more, or a window beside it is told it from its beginning): the new beginning has rows of
// its own, and the session that comes last is the Thread, once and in the order it was said.
#[gpui_kit::test]
fn a_session_asked_for_again_while_its_first_rows_stand_is_the_thread_once_and_in_order(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = omp_window(cx, Begins::Asked("s-1"), vec![Event::Reset, hello(false, Some("s-1")), preview_of(12..20)]);
    size_to(cx, handle, 1000.0, 560.0);
    read_away(cx, handle);
    hear(cx, &terminal, &view, vec![Event::Reset, hello(false, Some("s-1")), preview_of(12..20)]);
    settle(cx, handle);
    assert_eq!(cx.update(|cx| view.read(cx).rows.len()), 16, "the rows of the new beginning stand, and not those of the first ask besides");
    hear(cx, &terminal, &view, vec![Event::Loading { total: 40 }]);
    hear(cx, &terminal, &view, replay_of(0..20));
    hear(cx, &terminal, &view, up());
    settle(cx, handle);
    settle(cx, handle);
    the_session_is_the_thread(cx, handle, &terminal, &view);
}

// The same, told at once: the new beginning, its rows, the session and the agent's coming up are one batch, so the Thread is told of two replacements of its rows in one look.
#[gpui_kit::test]
fn a_session_told_whole_in_one_batch_while_its_rows_stand_is_the_thread_once_and_in_order(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = omp_window(cx, Begins::Asked("s-1"), vec![Event::Reset, hello(false, Some("s-1")), preview_of(12..20)]);
    size_to(cx, handle, 1000.0, 560.0);
    read_away(cx, handle);
    let mut whole = vec![Event::Reset, hello(false, Some("s-1")), preview_of(12..20), Event::Loading { total: 40 }];
    whole.extend(replay_of(0..20));
    whole.extend(up());
    hear(cx, &terminal, &view, whole);
    settle(cx, handle);
    settle(cx, handle);
    the_session_is_the_thread(cx, handle, &terminal, &view);
}

// A new beginning with a read of the file, the session and the agent's coming up are told in one batch to a Thread that stands on the rows of an earlier read: the Thread is told of two replacements of
// its rows before it draws either. A reader who had gone up into the rows that stood is at the message they were at, whether the file is read again as it was or has grown meanwhile.
#[gpui_kit::test]
fn two_replacements_of_the_rows_in_one_look_keep_the_reader_at_their_message_when_the_file_is_read_again_as_it_was(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = omp_window(cx, Begins::Asked("s-1"), vec![Event::Reset, hello(false, Some("s-1")), preview_of(12..20)]);
    size_to(cx, handle, 1000.0, 560.0);
    read_away(cx, handle);
    let was = place_of(&view, cx).expect("away from the end the Thread says where it is read");
    let words = said_in(&terminal, was, cx);
    let mut whole = vec![Event::Reset, hello(false, Some("s-1")), preview_of(12..20), Event::Loading { total: 40 }];
    whole.extend(replay_of(0..20));
    whole.extend(up());
    hear(cx, &terminal, &view, whole);
    settle(cx, handle);
    settle(cx, handle);
    the_session_is_the_thread(cx, handle, &terminal, &view);
    let now = place_of(&view, cx).expect("the reader is still away from the end");
    assert_eq!(said_in(&terminal, now, cx), words, "the same message is at the top of the list: item {was} is now item {now}");
}

#[gpui_kit::test]
fn two_replacements_of_the_rows_in_one_look_keep_the_reader_at_their_message_when_the_file_grew_between_the_reads(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = omp_window(cx, Begins::Asked("s-1"), vec![Event::Reset, hello(false, Some("s-1")), preview_of(12..20)]);
    size_to(cx, handle, 1000.0, 560.0);
    read_away(cx, handle);
    let was = place_of(&view, cx).expect("away from the end the Thread says where it is read");
    let words = said_in(&terminal, was, cx);
    // Two exchanges were said between the two reads, so the last eight that the second read gives are not the last eight that the first gave.
    let mut whole = vec![Event::Reset, hello(false, Some("s-1")), preview_of(14..22), Event::Loading { total: 44 }];
    whole.extend(replay_of(0..22));
    whole.extend(up());
    hear(cx, &terminal, &view, whole);
    settle(cx, handle);
    settle(cx, handle);
    the_session_of_is_the_thread(22, cx, handle, &terminal, &view);
    let now = place_of(&view, cx).expect("the reader is still away from the end");
    assert_eq!(said_in(&terminal, now, cx), words, "the same message is at the top of the list: item {was} is now item {now}");
    // The map of the last replacement alone is of the rows that the second read gave, which are not the rows that the reader had: it would have put them at another message.
    let last_only = cx.update(|cx| terminal.read(cx).chat().and_then(|log| log.after_swap(was)));
    assert_ne!(last_only, Some(now), "the rows of the second read stand two exchanges away from the rows of the first");
}

// The Thread is put beside another to be compared, which gives it half its width, and the session takes the place of the rows while it is there; the width is given back when the comparison ends.
#[gpui_kit::test]
fn a_reader_in_the_rows_of_a_narrowed_thread_is_at_the_same_message_when_the_session_comes_and_the_width_is_given_back(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = omp_window(cx, Begins::Asked("s-1"), vec![Event::Reset, hello(false, Some("s-1")), preview_of(12..20)]);
    size_to(cx, handle, 1000.0, 560.0);
    size_to(cx, handle, 500.0, 560.0);
    read_away(cx, handle);
    let was = place_of(&view, cx).expect("away from the end the Thread says where it is read");
    let words = said_in(&terminal, was, cx);
    hear(cx, &terminal, &view, vec![Event::Loading { total: 40 }]);
    hear(cx, &terminal, &view, replay_of(0..20));
    hear(cx, &terminal, &view, up());
    settle(cx, handle);
    settle(cx, handle);
    let now = place_of(&view, cx).expect("the reader is still away from the end");
    assert_eq!(said_in(&terminal, now, cx), words, "the same message is at the top of the narrow list: item {was} is now item {now}");
    size_to(cx, handle, 1000.0, 560.0);
    the_session_is_the_thread(cx, handle, &terminal, &view);
}

/// The thread's CPU time that `work` took, and what it gave.
fn cpu<T>(work: impl FnOnce() -> T) -> (T, Duration) {
    let began = crate::testkit::mutate::thread_cpu_time();
    let made = work();
    (made, crate::testkit::mutate::thread_cpu_time().saturating_sub(began))
}

/// What a Thread did to come to show a session of twenty thousand updates, from the replay that the program has told until the frames after the
/// agent is up. `spent` is the thread's CPU time; the rest are counts of the work that is dear (a row built, an answer read for its words by the
/// strip of the Thread's messages, a time that the strip made its lists), which a loaded or a swapping machine does not change.
#[derive(Debug)]
struct Showing {
    spent: Duration,
    rows: usize,
    answers: usize,
    lists: usize,
}

/// The window over the pane of a Thread that goes back to a session of twenty thousand updates, shown to the end: the program tells the replay and
/// then that the agent is up. With `preview` the last rows that were read from the agent's file stand meanwhile and the agent's coming up is the
/// swap; with none the Thread has the card of the load and the session is the first thing it shows, which is what the swap is to cost no more than.
fn show_session(cx: &mut TestAppContext, preview: bool) -> Showing {
    let mut first = vec![Event::Reset, hello(false, Some("s-1"))];
    if preview {
        first.push(preview_of(9992..10_000));
    }
    let (_guard, handle, terminal, view) = omp_window(cx, Begins::Asked("s-1"), first);
    size_to(cx, handle, 1000.0, 700.0);
    hear(cx, &terminal, &view, vec![Event::Loading { total: 20_000 }]);
    hear(cx, &terminal, &view, replay_of(0..10_000));
    crate::chat_ui::history_rail::reset_scans();
    let ((), spent) = cpu(|| {
        settle(cx, handle);
        hear(cx, &terminal, &view, up());
        settle(cx, handle);
    });
    assert_eq!(cx.update(|cx| terminal.read(cx).chat().unwrap().items.len()), 20_000, "the agent's twenty thousand updates are the Thread");
    assert!(cx.update(|cx| view.read(cx).list.read(cx).is_following_tail()), "and the list goes on following the end");
    let scans = crate::chat_ui::history_rail::scans();
    Showing { spent, rows: cx.update(|cx| view.read(cx).rows.len()), answers: scans.answers, lists: scans.lists }
}

/// How many times what the session costs a Thread with no preview the swap may cost. A swap and a load do the same work (the same rows, the same
/// answers read for the strip, once), so on one machine at one time the two cost about the same; the room is for what comes between the two
/// runs, and a stall that is worth the name is several times more.
const MULTIPLE: u32 = 4;

/// Whether `swap` is no more than a Thread that loaded the session spends, by the counts first and then by the time: a count is the same on
/// any machine, which is why a swap that builds every row (what a cut of a long Thread, `chat_msgs::first_from`, is for) is told by it and not by
/// the clock, to which it adds a tenth.
fn verdict(swap: &Showing, reference: &Showing) -> Result<(), String> {
    if swap.rows > reference.rows {
        return Err(format!("the swap built {} rows, where a Thread that loaded the session builds {}", swap.rows, reference.rows));
    }
    if swap.answers > reference.answers {
        return Err(format!("the strip read {} answers for the swap, where it reads {} for a Thread that loaded the session", swap.answers, reference.answers));
    }
    if swap.lists > reference.lists {
        return Err(format!("the strip made its lists {} times for the swap, where it makes them {} for a Thread that loaded the session", swap.lists, reference.lists));
    }
    if swap.spent > reference.spent * MULTIPLE {
        return Err(format!(
            "the swap took {:?} of the window's own time, more than {MULTIPLE} times the {:?} that a Thread with no preview takes for the same session",
            swap.spent, reference.spent
        ));
    }
    Ok(())
}

/// How many times the swap and a load are measured, one after the other, before the bound is given up: a stall is there in every try, and a
/// blip of the machine (another build starts, memory is short for a moment) in one. The counts do not change from try to try.
const TRIES: usize = 3;

/// A session of twenty thousand updates takes the place of the rows for no more than a load of the same session costs: the same rows, each answer
/// read once, and in the thread's CPU time within `MULTIPLE` times what a Thread with no preview spends on it, measured on this thread right before.
/// The first form of this test bound the swap at 150 ms (it took 13 ms when it was written; a quiet run now spends 80 to 100 ms in the same
/// stretch, most of it in the frame that is drawn with the swap, where the strip reads the ten thousand answers). That bound failed on a machine
/// that swaps with no change in the code (166 ms in the gate, 322 to 464 ms alone, and on the binary that had passed it): the page faults of a
/// machine that is short of memory count as the thread's CPU time, so a number of milliseconds says what the machine had to give and not what the
/// window did. What the same session costs a Thread that loaded it is taken from the same machine at the same moment, and the rows and the answers
/// are counted, which no machine changes.
#[gpui_kit::test]
fn the_swap_of_a_session_of_twenty_thousand_updates_costs_the_window_a_few_milliseconds(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let mut told = Vec::new();
    for _ in 0..TRIES {
        let reference = show_session(cx, false);
        let swap = show_session(cx, true);
        // What a run saw, for the one who reads a run with `--nocapture` (the ten runs and the one under load of a hunt).
        eprintln!("swap_cost: the swap {swap:?}; a load {reference:?}");
        match verdict(&swap, &reference) {
            Ok(()) => return,
            Err(words) => told.push(format!("{words}: the swap {swap:?}, a load {reference:?}")),
        }
    }
    panic!("in each of {TRIES} tries: {told:#?}");
}

/// The bound is not empty: a swap that is put back to the slow path, which builds every row of the session and not the end of it (the seam
/// `view_swap::build_every_row`, which only a test can turn on), is told by it. By the count, which is the sharp part: the twenty thousand rows
/// add a tenth to the time of the swap, which no bound of the time can tell from a machine that is a tenth slower.
#[gpui_kit::test]
fn the_bound_of_the_swap_tells_a_swap_that_builds_every_row_of_the_session(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let reference = show_session(cx, false);
    let slow = {
        let _slow = crate::chat_ui::view_swap::build_every_row();
        show_session(cx, true)
    };
    assert_eq!(slow.rows, 20_000, "the slow path builds the twenty thousand rows");
    let words = verdict(&slow, &reference).expect_err("the swap that builds every row is more than a load");
    assert!(words.contains("20000 rows"), "{words}");
}

/// The time's part of the bound is a multiple and nothing else: a machine that takes ten times as long at both is judged as it was, and a swap
/// that costs more than `MULTIPLE` times a load is told on any machine.
#[test]
fn the_time_of_the_swap_is_judged_by_what_a_load_of_the_same_session_took_and_not_by_a_number_of_milliseconds() {
    let shown = |millis: u64| Showing { spent: Duration::from_millis(millis), rows: 300, answers: 10_000, lists: 1 };
    for slower in [1, 3, 10, 50] {
        assert!(verdict(&shown(100 * slower), &shown(130 * slower)).is_ok(), "a swap that costs less than a load is within the bound at {slower} times");
        assert!(verdict(&shown(130 * slower * MULTIPLE as u64), &shown(130 * slower)).is_ok(), "and exactly the multiple is the edge");
        let words = verdict(&shown(130 * slower * MULTIPLE as u64 + 1), &shown(130 * slower)).expect_err("more than the multiple is told");
        assert!(words.contains(&format!("more than {MULTIPLE} times")), "{words}");
    }
    let mut more = shown(100);
    more.answers = 20_000;
    assert!(verdict(&more, &shown(130)).unwrap_err().contains("20000 answers"), "an answer that is read twice is told whatever the clock says");
    let mut more = shown(100);
    more.lists = 2;
    assert!(verdict(&more, &shown(130)).unwrap_err().contains("2 times"), "so is a second making of the lists");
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
