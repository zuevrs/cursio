//! The forms of the Thread on the one card (`build315`, his A914a and A914b): the card at the end of a turn that changed files, the queue and a message that was taken into the turn, drawn
//! in a window of GPUI's test context and read by the names that a script knows them by. The measures themselves are pinned in `tests/thread_cards.rs`; here it is that the cards
//! stand on them, one under the other, in the places the head, the rows and the foot are. No agent runs: the program of the pane is told by hand.

use super::*;
use crate::chat::{Detail, How};
use crate::chat_ui::thread_card as card;

/// A turn that changed `count` files, each by a line out and two in.
fn files(count: usize) -> Vec<Event> {
    let mut said = vec![Event::User { text: "touch them".into(), queued: false, files: Vec::new() }];
    for file in 0..count {
        let path = format!("src/part{file}.rs");
        let details = vec![Detail::File(path.clone()), Detail::Removed("old".into()), Detail::Added("new".into()), Detail::Added("newer".into())];
        said.extend([
            Event::ToolBegan { id: format!("t{file}"), title: format!("Editing {path}"), kind: "edit".into(), parent: None, agent: None, args: None },
            Event::ToolEnded { id: format!("t{file}"), title: format!("Edited {path}"), ok: true, details, stopped: false },
        ]);
    }
    said.extend([Event::Said { text: "Done.".into(), fresh: true }, Event::Done { how: How::Fine, words: "done".into(), secs: 2 }]);
    said
}

/// The window at this size, drawn until it settles, and the boxes of what is named in it.
fn drawn(window: &mut Window, cx: &mut App, width: f32, height: f32) -> Boxes {
    window.resize(gpui_kit::size(px(width), px(height)));
    window.bounds_changed(cx);
    for _ in 0..3 {
        window.render_frame(cx);
    }
    crate::probe::forget();
    window.render_frame(cx);
    boxes_drawn()
}

fn near(a: f32, b: f32) -> bool {
    (a - b).abs() < 0.6
}

/// The place that the card of the turn is named by, and the card's box.
fn the_card(boxes: &Boxes) -> (String, (f32, f32, f32, f32)) {
    let at = boxes.keys().find_map(|name| name.strip_prefix("chat-turn-edits-")).expect("the card of the turn").to_string();
    let card = boxes[&format!("chat-turn-edits-{at}")];
    (at, card)
}

/// MENDED to the new fact (`pack_thread_blocks_like_cursor_1129`): the card at the end of a turn is Cursor's, a head with the title at the left and `Undo all`, `Keep all` and `Review` at the right, on one
/// line over the first row, then the rows, the last of them the one that opens the rest, and no foot. The sizes of the rows are the seat's (`thread_card::Seat::Turn`, pinned in `tests/thread_cards.rs`);
/// what is read here is how the parts hang together, one under the other and inside the card. The old test pinned a row of 26 points, the figures' column, a foot and the glide of the foot.
#[gpui_kit::test]
fn twelve_files_are_one_card_of_a_head_four_rows_and_a_row_that_opens_the_rest_where_it_is(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, files(12));
    cx.update_window(handle, |_, window, cx| {
        let boxes = drawn(window, cx, 860.0, 1500.0);
        let (at, frame) = the_card(&boxes);
        let ix: usize = at.parse().expect("the card is named by the place of its end of turn");
        let get = |name: &str| *boxes.get(&format!("{name}-{at}")).unwrap_or_else(|| panic!("{name}-{at} is drawn: {:?}", boxes.keys().collect::<Vec<_>>()));
        // The head: the title at the left, the card's three quiet words at the right in the order that they are read, all on one line over the first row.
        let (lead, undo, keep, review) = (get("turn-changes"), get("turn-revert"), get("turn-keep-all"), get("chat-review"));
        let row = |k: usize| *boxes.get(&format!("chat-edit-{at}-{k}")).unwrap_or_else(|| panic!("file {k} has a row"));
        assert!(lead.0 + lead.2 <= undo.0 + 1.0 && undo.0 + undo.2 <= keep.0 + 1.0 && keep.0 + keep.2 <= review.0 + 1.0, "the title, then Undo all, Keep all and Review along the head: {lead:?} {undo:?} {keep:?} {review:?}");
        for (name, button) in [("Undo all", undo), ("Keep all", keep), ("Review", review)] {
            assert!(near(button.1 + button.3 / 2.0, lead.1 + lead.3 / 2.0), "{name} is on the title's line: {button:?} {lead:?}");
            assert!(button.1 + button.3 <= row(0).1 + 0.5, "{name} is in the head, over the first row: {button:?} {:?}", row(0));
        }
        assert!(lead.1 + lead.3 <= row(0).1 + 0.5 && lead.1 >= frame.1, "the head is in the card, over the first row: {lead:?} {:?}", row(0));
        // Four rows, each as high as the card's row is, one pitch under the one before it, inside the card, and not a fifth.
        assert!(near(row(0).3, card::Seat::Turn.measures().row), "a file's row has the height that the seat of the card says: {:?}", row(0));
        let pitch = row(1).1 - row(0).1;
        for k in 0..4 {
            assert!(near(row(k).3, row(0).3), "file {k} is as high as the first: {:?}", row(k));
            assert!(row(k).0 >= frame.0 && row(k).0 + row(k).2 <= frame.0 + frame.2 + 0.5, "and is inside the card: {:?} {frame:?}", row(k));
            if k > 0 {
                assert!(near(row(k).1 - row(k - 1).1, pitch), "and stands one pitch under the one before it: {:?} {:?}", row(k - 1), row(k));
            }
        }
        assert!(!boxes.contains_key(&format!("chat-edit-{at}-4")), "the fifth place is the row that shows more, not a file");
        // The row that shows more is the last of the rows: as high as they are, beginning where theirs begin, one pitch under the fourth, and in the card.
        let more = get("chat-edits-more");
        assert!(near(more.3, row(0).3) && near(more.0, row(3).0) && near(more.1 - row(3).1, pitch), "Show 8 more is a row like the files': {more:?} {:?}", row(3));
        assert!(more.1 + more.3 <= frame.1 + frame.3 + 0.5, "and it is in the card: {more:?} {frame:?}");
        let before: Vec<_> = (0..4).map(row).collect();

        // Pressed, the rest is listed where it is: the four rows stay where they stood, the other eight come under them, and the row is gone. They come in with the glide of the drawer
        // (`card::EASE`) where motion is wanted, and the card is as it ends once the move has run (the clock of a test stands still until it is told).
        view.update(cx, |view, cx| view.toggle(&format!("edits-more-{ix}"), ix, cx));
        drawn(window, cx, 860.0, 1500.0);
        crate::widgets::advance_clock(std::time::Duration::from_millis(600));
        let boxes = drawn(window, cx, 860.0, 1500.0);
        for k in 0..12 {
            assert!(boxes.contains_key(&format!("chat-edit-{at}-{k}")), "file {k} has a row once the rest is listed");
        }
        assert!(!boxes.contains_key(&format!("chat-edits-more-{at}")), "and the row that listed them is gone");
        for (k, was) in before.iter().enumerate() {
            assert_eq!(boxes[&format!("chat-edit-{at}-{k}")], *was, "row {k} did not move when the rest came");
        }
        assert!(near(boxes[&format!("chat-edit-{at}-11")].1 - boxes[&format!("chat-edit-{at}-10")].1, pitch), "the new rows are as the first are");
        // The words of the head stay where they were: the card grows under them.
        assert_eq!([boxes[&format!("turn-revert-{at}")], boxes[&format!("turn-keep-all-{at}")], boxes[&format!("chat-review-{at}")]], [undo, keep, review], "the head did not move when the rest came");
    })
    .unwrap();
}

#[gpui_kit::test]
fn three_files_are_listed_whole_with_no_row_that_shows_more_and_the_quiet_words_are_in_the_head(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, files(3));
    cx.update_window(handle, |_, window, cx| {
        for width in [700.0f32, 400.0] {
            let boxes = drawn(window, cx, width, 900.0);
            let (at, frame) = the_card(&boxes);
            for k in 0..3 {
                assert!(boxes.contains_key(&format!("chat-edit-{at}-{k}")), "file {k} has a row at {width}px");
            }
            assert!(!boxes.contains_key(&format!("chat-edits-more-{at}")), "three files have no row that shows more at {width}px");
            // MENDED (pack_thread_blocks_like_cursor_1129): there is no foot; Undo all and Keep all are in the head over the first row, inside the card, from the left to the right.
            let (first, undo, keep) = (boxes[&format!("chat-edit-{at}-0")], boxes[&format!("turn-revert-{at}")], boxes[&format!("turn-keep-all-{at}")]);
            assert!(undo.1 + undo.3 <= first.1 + 0.5 && keep.1 + keep.3 <= first.1 + 0.5, "Undo all and Keep all are in the head, over the first row at {width}px: {undo:?} {keep:?} {first:?}");
            assert!(undo.0 + undo.2 <= keep.0 + 1.0, "Undo all and then Keep all at {width}px: {undo:?} {keep:?}");
            assert!(keep.0 + keep.2 <= frame.0 + frame.2 && undo.0 >= frame.0, "and their words are inside the card at {width}px: {undo:?} {keep:?} {frame:?}");
        }
    })
    .unwrap();
}

/// A card that changed more files than it will list (`MOST_EDITED`) ends, once it is opened, in words that say where the others are (`and 5 more in Review`): a row of words keeps the
/// room that a row's mark has, so that its words stand in the column where the names of the files stand and not at the card's edge (b3795). A relation of the left edges, no number.
#[gpui_kit::test]
fn the_words_that_say_where_the_files_past_the_cap_are_stand_where_the_names_of_the_files_do(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, files(105));
    cx.update_window(handle, |_, window, cx| {
        let boxes = drawn(window, cx, 860.0, 4200.0);
        let (at, _) = the_card(&boxes);
        let ix: usize = at.parse().expect("the card is named by the place of its end of turn");
        view.update(cx, |view, cx| view.toggle(&format!("edits-more-{ix}"), ix, cx));
        drawn(window, cx, 860.0, 4200.0);
        crate::widgets::advance_clock(std::time::Duration::from_millis(600));
        let boxes = drawn(window, cx, 860.0, 4200.0);
        let (name, words) = (boxes.get(&format!("chat-changed-name-{at}-0")), boxes.get(&format!("chat-edits-more-left-{at}")));
        let (name, words) = (name.expect("the name of the first file is drawn"), words.expect("the words that say where the other files are are drawn"));
        assert!(near(words.0, name.0), "the words of the last line of the card begin where the names of its files begin: {words:?} {name:?}");
    })
    .unwrap();
}

fn waiting(text: &str, files: &[&str]) -> Event {
    Event::User { text: text.into(), queued: true, files: files.iter().map(|file| file.to_string()).collect() }
}

fn at_work(and: Vec<Event>) -> Vec<Event> {
    let mut said = vec![Event::User { text: "Running turn".into(), queued: false, files: Vec::new() }, Event::Started, Event::Working { doing: Some("Inspecting".into()), secs: 3 }];
    said.extend(and);
    said
}

#[gpui_kit::test]
fn the_queue_is_the_same_card_a_head_and_a_row_for_each_line_with_steer_at_its_right(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, at_work(vec![waiting("First queued", &[]), waiting("Second queued", &["/tmp/a.png"])]));
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        let boxes = frames_with_card(window, cx, &view, "chat-foot-chip-queue");
        let get = |name: &str| *boxes.get(name).unwrap_or_else(|| panic!("{name} is drawn: {:?}", boxes.keys().collect::<Vec<_>>()));
        let (strip, head) = (get("chat-queued-strip"), get("chat-queued-head"));
        assert!(near(head.3, card::ROW), "the head has the card's row height: {head:?}");
        assert!(head.1 >= strip.1 && near(head.0, strip.0 + card::ROOM), "and is in the card, inside its padding: {head:?} {strip:?}");
        for n in 0..2 {
            let row = get(&format!("chat-queued-row-{n}"));
            assert!(near(row.3, card::ROW), "line {n} has the card's row height: {row:?}");
            assert!(near(row.1, head.1 + head.3 + n as f32 * card::ROW), "and stands one row under the one before it, the first under the head: {row:?} {head:?}");
            // The menu, the cross and Steer are on the line, from the left to the right in that order, inside the row: Steer is last, at the edge where the quiet words of the card end.
            let (steer, more, back) = (get(&format!("queue-send-now-{n}")), get(&format!("queue-more-{n}")), get(&format!("queue-take-back-{n}")));
            assert!(more.0 + more.2 <= back.0 + 1.0 && back.0 + back.2 <= steer.0 + 1.0, "the menu, the cross, Steer in that order: {more:?} {back:?} {steer:?}");
            assert!(more.0 >= row.0 + row.2 / 2.0 && steer.0 + steer.2 <= row.0 + row.2 + 0.5, "at the right of line {n}: {more:?} {steer:?} {row:?}");
            // Steer is a quiet word, and it ends where the quiet words of the other cards end (the head's `Review`, the foot's `Keep all`): `ROOM + SIDE` in from the card's edge.
            assert!(near(steer.0 + steer.2, strip.0 + strip.2 - card::ROOM - card::SIDE), "Steer ends S3 in from the card's edge, where the quiet words of the other cards end: {steer:?} {strip:?}");
            for (name, way) in [("Steer", steer), ("the menu", more), ("the cross", back)] {
                assert!(way.1 >= row.1 - 0.5 && way.1 + way.3 <= row.1 + row.3 + 0.5, "{name} is on line {n}: {way:?} {row:?}");
            }
        }
        assert!(get("chat-queued-row-1").1 + card::ROW <= strip.1 + strip.3, "both lines are in the card: {strip:?}");
        assert_eq!(boxes.keys().filter(|name| name.starts_with("chat-queued-row-")).count(), 2, "one row for each message that waits");
        as_wide_as_the_card(&boxes, "chat-queued-strip", "when the queue is open");
    })
    .unwrap();
}

/// Where the message with these words stands among the items of the Thread.
fn item_of(terminal: &Entity<Terminal>, words: &str, cx: &App) -> usize {
    let log = terminal.read(cx).chat().expect("a Thread");
    log.items.iter().position(|item| matches!(item, crate::chat::Item::User { text, .. } if text == words)).expect("the message is among the items")
}

#[gpui_kit::test]
fn a_message_taken_into_the_turn_is_the_persons_row_with_a_quiet_mark(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, at_work(vec![waiting("Take this now", &[])]));
    cx.update_window(handle, |_, window, cx| {
        let boxes = drawn(window, cx, 860.0, 760.0);
        assert!(!boxes.keys().any(|name| name.starts_with("msg-steered-")), "a message that waits has no mark: {:?}", boxes.keys().collect::<Vec<_>>());
        // The agent takes it INTO the turn: it is begun while the turn goes on. Its row is the person's own row and says so, once.
        terminal.update(cx, |terminal, cx| terminal.hears(&[Event::Started], cx));
        view.update(cx, |view, cx| view.sync(cx));
        let ix = item_of(&terminal, "Take this now", cx);
        let boxes = drawn(window, cx, 860.0, 760.0);
        let (copy, mark) = (
            *boxes.get(&format!("msg-copy-{ix}")).unwrap_or_else(|| panic!("the message has its row among the items: {:?}", boxes.keys().collect::<Vec<_>>())),
            *boxes.get(&format!("msg-steered-{ix}")).unwrap_or_else(|| panic!("the row says Steered: {:?}", boxes.keys().collect::<Vec<_>>())),
        );
        assert!(mark.3 <= card::LINE, "the mark is quiet, one line high: {mark:?}");
        assert!(mark.1 + mark.3 <= copy.1 + copy.3 + 40.0, "and it is by the row: {mark:?} {copy:?}");
        assert_eq!(boxes.keys().filter(|name| name.starts_with("msg-steered-")).count(), 1, "the mark is on that row only");
        assert!(!boxes.contains_key("chat-queued-strip"), "and nothing waits any more");
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_message_that_is_begun_when_the_turn_is_over_is_the_next_turn_and_has_no_mark(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, at_work(vec![waiting("Next turn", &[])]));
    cx.update_window(handle, |_, window, cx| {
        terminal.update(cx, |terminal, cx| terminal.hears(&[Event::Done { how: How::Fine, words: "done".into(), secs: 3 }, Event::Started], cx));
        view.update(cx, |view, cx| view.sync(cx));
        let ix = item_of(&terminal, "Next turn", cx);
        let boxes = drawn(window, cx, 860.0, 760.0);
        assert!(boxes.contains_key(&format!("msg-copy-{ix}")), "the message was taken as the next turn: {:?}", boxes.keys().collect::<Vec<_>>());
        assert!(!boxes.keys().any(|name| name.starts_with("msg-steered-")), "and it has no mark: {:?}", boxes.keys().collect::<Vec<_>>());
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_steer_that_came_back_says_so_in_the_card_of_the_queue_in_the_words_of_the_note(cx: &mut TestAppContext) {
    let note = format!("{}\nClaude Code did not take it while it works", chat::STEER_BACK);
    let (_guard, handle, terminal, view) = chat_window(cx, true, at_work(vec![waiting("Take this now", &[])]));
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        let boxes = frames_with_card(window, cx, &view, "chat-foot-chip-queue");
        assert!(!boxes.contains_key("chat-queue-steer-back"), "nothing came back yet");
        terminal.update(cx, |terminal, cx| terminal.hears(&[Event::Note { text: note.clone(), bad: true }], cx));
        view.update(cx, |view, cx| view.sync(cx));
        let boxes = frames_with_card(window, cx, &view, "chat-foot-chip-queue");
        let (strip, said) = (boxes["chat-queued-strip"], *boxes.get("chat-queue-steer-back").unwrap_or_else(|| panic!("the card says that the steer came back: {:?}", boxes.keys().collect::<Vec<_>>())));
        assert!(said.1 >= strip.1 && said.1 + said.3 <= strip.1 + strip.3 + 0.5, "and it says it inside the card: {said:?} {strip:?}");
        let log = terminal.read(cx).chat().unwrap();
        assert_eq!(log.steer_back_for("Take this now"), Some(note.as_str()), "in the words of the Thread's own note");
        assert_eq!(log.steer_back_for("another message"), None, "for that message only");
    })
    .unwrap();
}
