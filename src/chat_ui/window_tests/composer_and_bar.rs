use super::*;
use crate::testkit::chords;

/// A control's name and its box (x, y, width, height), as the foot and card checks read them.
type Placed<'a> = (&'a String, (f32, f32, f32, f32));

#[gpui_kit::test]
fn what_is_written_stays_in_the_field_with_its_files_while_the_link_to_the_session_server_is_down(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, false, Vec::new());
    let file = a_file("down.txt");
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.attach(std::slice::from_ref(&file), cx);
            view.composer.update(cx, |input, cx| input.set_value("fix the build", window, cx));
            view.send(window, cx);
            assert_eq!(view.draft(cx), "fix the build", "the words are where they were written");
            assert_eq!(view.attached(), [file.to_str().unwrap()], "and so are the files");
            assert!(view.recall.said.is_empty(), "what was not sent is not what was sent");
            // Trying again says it once more and not a third and a fourth time.
            view.send(window, cx);
            view.send(window, cx);
            assert_eq!(view.draft(cx), "fix the build");
        });
        assert_eq!(notes(&terminal, cx), [NOT_SENT_RECONNECTING], "the chat says that it did not go, once");
    })
    .unwrap();
}

#[gpui_kit::test]
fn what_is_sent_leaves_the_field_with_its_files(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    let file = a_file("up.txt");
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.attach(std::slice::from_ref(&file), cx);
            view.composer.update(cx, |input, cx| input.set_value("fix the build", window, cx));
            view.send(window, cx);
            assert_eq!(view.draft(cx), "", "the field is empty once the words are sent");
            assert!(view.attached().is_empty());
            // Mended to the new fact (b220): the arrow up keeps the file that went along with the words, not the words alone.
            assert_eq!(view.recall.said, [chat::Message { text: "fix the build".into(), files: vec![file.to_str().unwrap().to_string()] }]);
        });
        assert!(notes(&terminal, cx).is_empty());
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_stop_an_answer_and_a_message_said_again_that_did_not_go_say_so_and_the_picks_are_kept(cx: &mut TestAppContext) {
    let ask = Event::Ask {
        id: 7,
        what: AskKind::Question,
        title: "Which parts?".into(),
        details: vec![],
        offers: vec!["Docs".into(), "Tests".into(), "Lint".into()],
        shape: chat::Shape { multi: true, ..chat::Shape::default() },
    };
    let (_guard, handle, terminal, view) = chat_window(cx, false, vec![Event::Working { doing: Some("thinking".into()), secs: 0 }, ask]);
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.ask_sync(window, cx);
            view.ask_act(ask_card::Act::Row(0), window, cx);
            view.ask_act(ask_card::Act::Row(2), window, cx);
            view.ask_act(ask_card::Act::Send, window, cx);
            assert_eq!(view.ask.draft.picks, [0, 2], "what was picked is still picked");
            assert!(!view.ask.draft.sent, "an answer that did not go is not waited for");
            assert_eq!(view.ask.draft.failed, Some("Not sent: reconnecting"));
            view.say_again("once more".into(), Vec::new(), cx);
            view.stop(cx);
        });
        assert_eq!(notes(&terminal, cx), [NOT_SENT_RECONNECTING]);
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_arrow_of_a_message_keeps_what_is_attached_to_the_draft_and_adds_the_files_of_the_message(cx: &mut TestAppContext) {
    let old = a_file("old.txt");
    let said = vec![Event::User { text: "an older question".into(), queued: false, files: vec![old.to_str().unwrap().into()] }];
    let (_guard, handle, _terminal, view) = chat_window(cx, true, said);
    let draft = a_file("draft.txt");
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.attach(std::slice::from_ref(&draft), cx);
            view.composer.update(cx, |input, cx| input.set_value("my draft", window, cx));
            view.revert_to_here(0, false, window, cx);
            assert_eq!(view.draft(cx), "an older question");
            assert_eq!(view.attached(), [draft.to_str().unwrap(), old.to_str().unwrap()], "the files of the draft stay, those of the message come on top");
        });
    })
    .unwrap();
}

#[gpui_kit::test]
fn what_the_arrow_put_aside_comes_back_with_command_z(cx: &mut TestAppContext) {
    let said = vec![Event::User { text: "an older question".into(), queued: false, files: Vec::new() }];
    let (_guard, handle, _terminal, view) = chat_window(cx, true, said);
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.composer.update(cx, |input, cx| input.set_value("my draft", window, cx));
            view.revert_to_here(0, false, window, cx);
            assert_eq!(view.draft(cx), "an older question");
        });
        window.render_frame(cx);
        window.press(&chords::secondary("z"), cx);
        assert_eq!(view.read(cx).draft(cx), "my draft", "the draft is in the history of the field");
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_buttons_of_what_the_user_said_are_in_the_corner_of_its_box_with_its_time_and_keep_their_names_and_their_size(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        // Said after the window was opened: the window saw it come, so it knows the time of it.
        let said = [
            Event::User { text: "fix the build".into(), queued: false, files: Vec::new() },
            Event::Said { text: "Done.".into(), fresh: true },
            Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
            Event::User { text: "and the tests".into(), queued: false, files: Vec::new() },
            Event::Said { text: "Done too.".into(), fresh: true },
            Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
        ];
        terminal.update(cx, |terminal, cx| terminal.hears(&said, cx));
        view.update(cx, |view, cx| view.sync(cx));
        window.render_frame(cx);
        crate::probe::forget();
        window.render_frame(cx);
        let all = crate::probe::all();
        let boxes = boxes_drawn();
        for ix in [0, 3] {
            for name in ["msg-box", "msg-copy", "msg-revert", "msg-time"] {
                assert!(all.contains(&format!("{name}-{ix}:")), "missing {name}-{ix} in:\n{all}");
            }
            for name in ["msg-edit", "msg-again", "msg-fork", "msg-quote"] {
                assert!(!all.contains(&format!("{name}-{ix}:")), "his message has no {name}-{ix}, and the window drew one:\n{all}");
            }
            let (card, time, copy, arrow) = (boxes[&format!("msg-box-{ix}")], boxes[&format!("msg-time-{ix}")], boxes[&format!("msg-copy-{ix}")], boxes[&format!("msg-revert-{ix}")]);
            // In the box, at the bottom right: the time, then the buttons, the arrow last, none outside the box.
            for (name, one) in [("time", time), ("copy", copy), ("arrow", arrow)] {
                assert!(one.0 >= card.0 - 1.0 && one.0 + one.2 <= card.0 + card.2 + 1.0, "{name} is inside the box, across: {one:?} in {card:?}");
                assert!(one.1 >= card.1 - 1.0 && one.1 + one.3 <= card.1 + card.3 + 1.0, "{name} is inside the box, down: {one:?} in {card:?}");
            }
            assert!(time.0 + time.2 <= copy.0 + 1.0 && copy.0 + copy.2 <= arrow.0 + 1.0, "time, copy, arrow from left to right: {time:?} {copy:?} {arrow:?}");
            let gap_at_right = card.0 + card.2 - (arrow.0 + arrow.2);
            assert!((gap_at_right - CORNER_RIGHT).abs() <= 1.5, "the arrow is {CORNER_RIGHT} points from the right edge of the box, got {gap_at_right}");
            for (name, one) in [("copy", copy), ("arrow", arrow)] {
                assert!((one.2 - STRIP).abs() <= 1.0 && (one.3 - STRIP).abs() <= 1.0, "the {name} button keeps its size, got {one:?}");
            }
            // The box is one line of words and its padding: the corner takes no height of its own, and the room kept for it at the end of
            // the line is no second line.
            let one_line = 2.0 * S2 + PROSE * PROSE_LINE;
            assert!((card.3 - one_line).abs() <= 2.0, "the box of a short message is {one_line} high with its corner, got {card:?}");
        }
        // Mended to the new fact (his A933g): the corner of the message that began the last turn is not shown for good either; that it comes with the pointer on every message
        // is pinned in `user_unframed.rs`.
        // Mended to the new fact (the owner's A959, P2): nothing is written here, so the round button in Send's place is the microphone, of the same box.
        let send = boxes["chat-voice"];
        assert!((send.2 - SEND).abs() <= 1.0 && (send.3 - SEND).abs() <= 1.0, "the box of the round button in Send's place does not move while the button inside it grows, got {send:?}");
        // What was said by the agent has no pill: its buttons are a row of their own, and its time is a line.
        assert!(!all.contains("msg-time-1:") || boxes["msg-time-1"].3 <= STRIP + 2.0, "the time of an answer is a line, not a pill");
    })
    .unwrap();
}

/// A message of `count` lines, none of which says anything that the stand-in agents of the scripts act on.
pub(super) fn a_message_of_lines(count: usize) -> String {
    (1..=count).map(|n| format!("line {n}: tidy the notes for this release")).collect::<Vec<_>>().join("\n")
}

/// The boxes of a window as they are drawn now: two frames, the second after the first has forgotten what it named.
pub(super) fn frames_of(window: &mut Window, cx: &mut App) -> std::collections::BTreeMap<String, (f32, f32, f32, f32)> {
    window.render_frame(cx);
    crate::probe::forget();
    window.render_frame(cx);
    boxes_drawn()
}

#[gpui_kit::test]
fn a_message_of_more_than_three_and_a_half_lines_is_cut_with_its_corner_and_a_press_opens_it_and_a_second_press_cuts_it_again(cx: &mut TestAppContext) {
    let said = vec![
        Event::User { text: a_message_of_lines(40), queued: false, files: Vec::new() },
        Event::Said { text: "Done.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
        Event::User { text: "fix the build".into(), queued: false, files: Vec::new() },
        Event::Said { text: "Done too.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
    ];
    let (_guard, handle, _terminal, view) = chat_window(cx, true, said);
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(900.0)));
        window.bounds_changed(cx);
        let boxes = frames_of(window, cx);
        let cut = 2.0 * S2 + user_box::CUT_HEIGHT;
        let long = boxes["msg-box-0"];
        assert!((long.3 - cut).abs() <= 2.0, "words of 40 lines are cut at three and a half: the box is {cut} high, got {long:?}");
        assert!(boxes.contains_key("msg-fold-0"), "a cut box has a press target");
        assert!(!boxes.contains_key("msg-fold-3"), "a short message has nothing to open: {:?}", boxes.keys().collect::<Vec<_>>());
        assert!((boxes["msg-box-3"].3 - (2.0 * S2 + PROSE * PROSE_LINE)).abs() <= 2.0, "a short message is as high as its line: {:?}", boxes["msg-box-3"]);
        // The corner stays while the box is cut: its buttons are in the box, at the bottom (no time: a window that was opened on a history does not know it).
        for name in ["msg-copy-0", "msg-revert-0"] {
            let one = boxes[name];
            assert!(one.1 >= long.1 - 1.0 && one.1 + one.3 <= long.1 + long.3 + 1.0, "{name} is in the cut box: {one:?} in {long:?}");
            assert!(one.1 > long.1 + long.3 / 2.0, "{name} is at the bottom of the cut box: {one:?} in {long:?}");
        }
        // A press does this while the agent works (an idle chat edits the message instead: see `edit_box`); the box is turned over by its fold.
        view.update(cx, |view, cx| view.toggle(&user_box::key(0), 0, cx));
        assert!(view.read(cx).is_open(&user_box::key(0), false), "a press opens it");
        let opened = frames_of(window, cx);
        // Mended to the new fact (b3259): an open message is as tall as its box, which scrolls the lines past `user_box::OPEN_MOST`, and not as tall as all of its 40 lines.
        let (shown, after) = (opened["msg-box-0"], opened["msg-box-3"]);
        assert!(shown.3 > long.3 + 1.0, "open, the box shows more than it did cut: {shown:?} was {long:?}");
        assert!(after.1 >= shown.1 + shown.3 - 1.0 && after.1 > boxes["msg-box-3"].1 + 1.0, "what follows is pushed down, under the open box: {shown:?} {after:?}");
        let corner_open = opened["msg-revert-0"];
        assert!(corner_open.1 + corner_open.3 <= shown.1 + shown.3 + 1.0 && corner_open.1 > shown.1 + shown.3 - 2.0 * STRIP, "the corner is at the foot of the open box: {corner_open:?}");
        view.update(cx, |view, cx| view.toggle(&user_box::key(0), 0, cx));
        assert!(!view.read(cx).is_open(&user_box::key(0), false), "a second press cuts it again");
        let again = frames_of(window, cx);
        assert!((again["msg-box-0"].3 - cut).abs() <= 2.0, "cut again: {:?}", again["msg-box-0"]);
        // A press on a button of the corner is the button's own: the box does not open under it.
        let arrow = again["msg-copy-0"];
        click_named(window, cx, "msg-copy-0");
        assert!(!view.read(cx).is_open(&user_box::key(0), false), "Copy did not open the box that it is in: {arrow:?}");
        assert!(view.read(cx).editing.is_none(), "nor did it edit the message that it is in: {arrow:?}");
    })
    .unwrap();
}

#[gpui_kit::test]
fn opening_a_box_does_not_move_what_is_on_the_screen_of_a_reader_who_scrolled_up(cx: &mut TestAppContext) {
    let mut said = vec![
        Event::User { text: a_message_of_lines(40), queued: false, files: Vec::new() },
        Event::Said { text: "Done.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
    ];
    for n in 0..16 {
        said.push(Event::User { text: format!("Question {n}"), queued: false, files: Vec::new() });
        said.push(Event::Said { text: format!("Paragraph {n}: {}", "word ".repeat(30)), fresh: true });
        said.push(Event::Done { how: How::Fine, words: "done".into(), secs: 1 });
    }
    let (_guard, handle, _terminal, view) = chat_window(cx, true, said);
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(640.0)));
        window.bounds_changed(cx);
        let _ = frames_of(window, cx);
        // The reader is somewhere in the middle: the user's message 30 is on the screen, and the long one is far above it.
        let row = view.read(cx).list_row_of(30).expect("a row");
        view.update(cx, |view, cx| view.list.update(cx, |list, cx| list.scroll_to_item(row, cx)));
        let before = frames_of(window, cx);
        let still = frames_of(window, cx);
        assert!(view.read(cx).list.read(cx).is_scrolled_up(), "the reader is not at the end");
        let place = before.get("msg-box-30").copied().expect("the message is on the screen");
        assert_eq!(still["msg-box-30"], place, "nothing moves between two frames of a conversation at rest");
        view.update(cx, |view, cx| view.toggle(&user_box::key(0), 0, cx));
        let after = frames_of(window, cx);
        let _ = frames_of(window, cx);
        let after = frames_of(window, cx).get("msg-box-30").copied().unwrap_or(after["chat"]);
        assert!(view.read(cx).list.read(cx).is_scrolled_up(), "opening a box above does not take the reader to the end");
        assert!((after.1 - place.1).abs() <= 1.0, "what is on the screen did not move when a box above it was opened: {place:?} then {after:?}");
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_box_of_his_message_is_as_wide_as_the_column_and_stands_at_both_its_edges(cx: &mut TestAppContext) {
    let said = vec![
        Event::User { text: "fix the build".into(), queued: false, files: Vec::new() },
        Event::Said { text: "Done.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
    ];
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, said);
    for width in [360.0f32, 520.0, 860.0, 1200.0] {
        cx.update_window(handle, |_, window, cx| {
            window.resize(gpui_kit::size(px(width), px(760.0)));
            window.bounds_changed(cx);
            let boxes = frames_of(window, cx);
            let (list, card) = (boxes["chat-transcript"], boxes["msg-box-0"]);
            // The rows are set in by `S4` on each side, and the column is no wider than `COLUMN`, in the middle of what is left.
            let column = COLUMN.min(list.2 - 2.0 * S4);
            // Mended to the new fact: the box has no inset at its left now and fills the column; it was the column less 32.
            assert!((card.2 - column).abs() <= 1.5, "the box is as wide as the column ({column}) at {width}px, got {card:?} in {list:?}");
            let (left, right) = (list.0 + list.2 / 2.0 - column / 2.0, list.0 + list.2 / 2.0 + column / 2.0);
            assert!((card.0 - left).abs() <= 1.5, "the box stands at the left edge of the column at {width}px: {card:?} in {list:?}");
            assert!((card.0 + card.2 - right).abs() <= 1.5, "the box stands at the right edge of the column at {width}px: {card:?} in {list:?}");
        })
        .unwrap();
    }
}

/// The boxes that the window drew, by the name that a script knows them by: x, y, width, height.
pub(super) fn boxes_drawn() -> std::collections::BTreeMap<String, (f32, f32, f32, f32)> {
    crate::probe::all()
        .lines()
        .filter_map(|line| {
            let (name, rest) = line.split_once(": ")?;
            let mut nums = rest.split_whitespace().filter_map(|n| n.parse::<f32>().ok());
            Some((name.to_string(), (nums.next()?, nums.next()?, nums.next()?, nums.next()?)))
        })
        .collect()
}

/// A setting of the session, as an agent sends it: what it is called, which kind it is, what it is now and the words that says.
pub(super) fn setting(id: &str, name: &str, category: &str, current: &str, shown: &str) -> chat::Setting {
    chat::Setting {
        id: id.into(),
        name: name.into(),
        category: category.into(),
        current: current.into(),
        choices: vec![chat::Choose { value: current.into(), name: shown.into(), note: String::new(), group: String::new() }],
        note: String::new(),
    }
}

/// How much two boxes (x, y, width, height) have in common in width and in height: they lie over one another when both are above zero.
pub(super) fn shared(a: (f32, f32, f32, f32), b: (f32, f32, f32, f32)) -> (f32, f32) {
    ((a.0 + a.2).min(b.0 + b.2) - a.0.max(b.0), (a.1 + a.3).min(b.1 + b.3) - a.1.max(b.1))
}

/// How many rows boxes stand in: a top that is further from the one before than half a chip begins another.
pub(super) fn rows_of(boxes: &std::collections::BTreeMap<String, (f32, f32, f32, f32)>, names: &[&String]) -> usize {
    let mut tops: Vec<f32> = names.iter().map(|name| boxes[*name].1).collect();
    tops.sort_by(f32::total_cmp);
    tops.iter().fold((0usize, f32::MIN), |(rows, last), top| if top - last > CHIP / 2.0 { (rows + 1, *top) } else { (rows, last) }).0
}

/// The controls of the bar under the field, by the names a script knows them by.
pub(super) fn bar_names(boxes: &Boxes) -> Vec<&String> {
    boxes
        .keys()
        .filter(|name| {
            matches!(name.as_str(), "chat-attach" | "chat-where" | "chat-place" | "chat-voice" | "chat-send" | "chat-stop" | "chat-usage" | "chat-more" | "chat-omp-settings" | "chat-plan-left")
                || name.starts_with("chat-setting-")
        })
        .collect()
}

/// The controls of the FOOT LINE as a script knows them, in the order that the bar keeps them when the room is short (`slots::Slot::keeping`): the
/// access, the ring, and then the other settings. The card's row (the `+`, the model, the voice and the send) is no part of it: it has its own row and the room
/// of the whole card, so it is never short (the owner's A868 to A874 took the model out of the card's row, and his A910, way C, put it back: the model's chip is in the card).
pub(super) const KEEPING: [&str; 4] = ["chat-setting-mode", "chat-usage", "chat-setting-sandbox", "chat-setting-approval"];

/// The controls that are in the card: the `+`, the model's chip, the voice and the send (the stop is the send's own round button).
pub(super) fn in_the_card(name: &str) -> bool {
    matches!(name, "chat-attach" | "chat-voice" | "chat-send" | "chat-stop" | "chat-setting-model")
}

/// What holds of the controls at any width that has them in one row each: the `+`, the model's chip, the voice and the send in the card's row, and the access, the where chain, the
/// ring and the overflow in the foot line under the card (the owner's A910, way C: the model is in the card's row, and the foot line is ONE quiet line of 24 points,
/// `field::FOOT_ROW`, right under the card, whose chips are 24 high). Every control of the card is as high as the send, and the round ones as wide (the stop is the send's own round
/// button, with a square in it and no word; the model's chip is as wide as its words, and 28 for its mark alone); each stands in the middle of its row, 8 in from the card's sides
/// (the `+` of the one row `field::SIDE` in, where the words of every row begin, and the last control of the one row `field::SEND_INSET` further in at the right, as far from its edge as the `+`
/// is from the left one: his A1037g; the foot line's box ends 8 in whatever the shape, and only its ring is kept `SEND_INSET` further in where the line has the room), 4 from the next at the left
/// and at the right, none over another and none out of the card; the card's
/// row ends with the model, the voice and the send, in that order, and the foot line has the access and the rest of its row at the left, and the ring, which ends it, at the right.
/// Where the card is the ONE ROW (no higher than 40) the `+` stands at its left, the text begins after it, a gap from it, and the model, the voice and the send stand at the right of the
/// text, which has the room between (at least `field::TEXT_FLOOR`) and is on the middle of the row (its line raised by its x-height: `chat-words-line` is the box that is centred).
/// Returns the controls of the card from the left, and then the controls of the foot line from the left.
pub(super) fn assert_the_bar(boxes: &Boxes, when: &str) -> Vec<String> {
    let field = boxes["chat-field"];
    let names = bar_names(boxes);
    let (in_the_card, in_the_foot): (Vec<&String>, Vec<&String>) = names.iter().copied().partition(|name| in_the_card(name));
    assert_eq!(rows_of(boxes, &in_the_card), 1, "the controls of the card are one row {when}: {in_the_card:?}");
    assert_eq!(rows_of(boxes, &in_the_foot), usize::from(!in_the_foot.is_empty()), "the controls of the foot line are one row {when}: {in_the_foot:?}");
    let one_row = field.3 <= field::ONE_ROW + 0.5;
    // How far in from the card's right edge the last control of the card's row ends, and the foot line under it with it (the ring ends where the send does, A933e): `SIDE_CONTROLS` in the stacked card, and
    // `SEND_INSET` more in the one row, where the round button at the right stands as far from its edge as the `+` does from the left one (his A1037g; it was 8 in both).
    let end_in = if one_row { field::SIDE_CONTROLS + field::SEND_INSET } else { field::SIDE_CONTROLS };
    // The axis is read from the boxes as they were laid out: `probe::all`, which `boxes` is made from, prints whole points, and a box that is 26.49 high (the line of the words and twice its
    // lift) cannot be held to a quarter of a point by it (build305, item 7).
    let raw_middle = |name: &str, shown: (f32, f32, f32, f32)| crate::probe::centre(name).map_or(shown.1 + shown.3 / 2.0, |(_, y)| y);
    let (field_top, field_high) = crate::probe::drawn_of("chat-field").map_or((field.1, field.3), |(_, y, _, h, ..)| (y, h));
    let card_middle = if one_row { field_top + field_high / 2.0 } else { field_top + field_high - field::BOTTOM - slots::HEIGHT / 2.0 };
    let foot_middle = field_top + field_high + field::FOOT_ROW / 2.0;
    fn sorted<'a>(boxes: &Boxes, group: &[&'a String]) -> Vec<Placed<'a>> {
        let mut row: Vec<Placed> = group.iter().map(|name| (*name, boxes[*name])).collect();
        row.sort_by(|a, b| a.1.0.total_cmp(&b.1.0));
        row
    }
    let (card, foot) = (sorted(boxes, &in_the_card), sorted(boxes, &in_the_foot));
    let right_of_the_card = |name: &str| matches!(name, "chat-setting-model" | "chat-voice" | "chat-send" | "chat-stop");
    let right_of_the_foot = |name: &str| matches!(name, "chat-usage" | "chat-plan-left");
    for (row, middle, high, right_of) in
        [(&card, card_middle, slots::HEIGHT, &right_of_the_card as &dyn Fn(&str) -> bool), (&foot, foot_middle, field::FOOT_CHIP, &right_of_the_foot as &dyn Fn(&str) -> bool)]
    {
        for (at, (name, b)) in row.iter().enumerate() {
            assert!((b.3 - high).abs() <= 0.5, "{name} is {} high, not {high} {when}: {b:?}", b.3);
            // The round buttons keep their size, whatever the pane: the send and the stop (the one button), the more and the gear of omp are what a hand aims at.
            if matches!(name.as_str(), "chat-attach" | "chat-voice" | "chat-send" | "chat-stop" | "chat-more" | "chat-omp-settings") {
                assert!((b.2 - high).abs() <= 0.5, "{name} is {} wide, not {high} {when}: {b:?}", b.2);
            }
            assert!((raw_middle(name, *b) - middle).abs() <= 0.25, "{name} is not on the axis of its row {when}: {b:?} {field:?} (its middle {}, the axis {middle})", raw_middle(name, *b));
            // The foot line begins `field::FOOT_LEFT` in from the card's edge, so that the first chip's own padding brings its first visible thing to the axis of the `+` (the owner's A933e);
            // the card's row begins `SIDE_CONTROLS` in and ends `end_in` in (his A1037g: 8 in the stacked card, `SEND_INSET` more in the one row). Mended to the new fact (the soft inset of the foot
            // line, `foot_soft_inset`): the foot line's box ends `SIDE_CONTROLS` in in both shapes, as it did before the 4 points were taken from it, and only its ring is kept `SEND_INSET` further in,
            // where the line has the room (the check of the ring's end, below).
            let (left_in, right_in) = if std::ptr::eq(row, &foot) { (field::FOOT_LEFT, field::SIDE_CONTROLS) } else { (field::SIDE_CONTROLS, end_in) };
            assert!(b.0 >= field.0 + left_in - 0.5 && b.0 + b.2 <= field.0 + field.2 - right_in + 0.5, "{name} is not {left_in} in from the left and {right_in} from the right of the card {when}: {b:?} {field:?}");
            if let Some((next, n)) = row.get(at + 1) {
                // The space is read from the bounds as they were laid out: the boxes of `probe::all` are whole points and print a half point to the even number, and the line has
                // halves in it (a chip is as wide as its words), so two boxes that stand exactly `GAP` apart read 5 apart where the first stands at 142.5 and the second at 235.5.
                let laid = |name: &str, at: (f32, f32, f32, f32)| crate::probe::drawn_of(name).map_or((at.0, at.2), |(x, _, w, ..)| (x, w));
                let (first, second) = (laid(name, *b), laid(next, *n));
                let space = second.0 - (first.0 + first.1);
                assert!(space >= slots::GAP - 0.5, "{name} and {next} are {space} apart {when}");
                if right_of(name) == right_of(next) && !matches!(name.as_str(), "chat-attach") {
                    assert!((space - slots::GAP).abs() <= 0.5, "{name} and {next} are {space} apart, not {} {when}: {b:?} {n:?} (their raw middles {:?} {:?})", slots::GAP, crate::probe::centre(name), crate::probe::centre(next));
                }
            }
        }
    }
    // The foot line stands right under the card; what the card's row ends with is the model, the voice and the send.
    if let Some((name, first)) = foot.first().filter(|(name, _)| !right_of_the_foot(name)) {
        assert!((first.0 - (field.0 + field::FOOT_LEFT)).abs() <= 0.5, "{name} begins the foot line {} from the card's edge {when}: {first:?} {field:?}", field::FOOT_LEFT);
    }
    // Mended to the new fact (the soft inset of the foot line): the ring that ends the line ends where the send ends, `end_in` in, where the line has room to spare, and is nearer the box's end by what
    // the chips needed where the line is full (the gap between it and the chips before it is then the line's own `GAP`): never nearer than the box's `SIDE_CONTROLS`.
    if let Some((name, last)) = foot.last().filter(|(name, _)| right_of_the_foot(name)) {
        let ends = field.0 + field.2 - (last.0 + last.2);
        assert!(ends >= field::SIDE_CONTROLS - 0.5 && ends <= end_in + 0.5, "{name} ends the foot line between {} and {end_in} from the card's edge {when}: {last:?} {field:?}", field::SIDE_CONTROLS);
        let laid = |name: &str, at: (f32, f32, f32, f32)| crate::probe::drawn_of(name).map_or((at.0, at.2), |(x, _, w, ..)| (x, w));
        let first_right = foot.iter().position(|(name, _)| right_of_the_foot(name)).unwrap_or(0);
        let spare = first_right.checked_sub(1).map(|before| {
            let (chips, ring) = (laid(foot[before].0, foot[before].1), laid(foot[first_right].0, foot[first_right].1));
            ring.0 - (chips.0 + chips.1) - slots::GAP
        });
        if spare.is_none_or(|spare| spare > 0.5) {
            assert!((ends - end_in).abs() <= 0.5, "{name} ends the foot line {end_in} from the card's edge where the line has room to spare {when}: {last:?} {field:?}");
        }
    }
    let (first, last) = (card.first().unwrap().1, card.last().unwrap().1);
    if !one_row {
        assert!((first.0 - (field.0 + field::SIDE_CONTROLS)).abs() <= 0.5, "the card's row begins 8 from the card's edge {when}: {first:?} {field:?}");
    }
    if one_row {
        // The `+` is the first of the row, `field::SIDE` in from the card's edge, and the text begins after it, a gap from it (the kit's own 4 are inside its
        // box); where a Thread cannot attach the text is the first, 8 in from the card's edge. The model, the voice and the send are after the text.
        let input = *boxes.get("chat-input").unwrap_or_else(|| panic!("the text is in the row {when}: {boxes:?}"));
        let text_at = match boxes.get("chat-attach") {
            Some(plus) => {
                assert!((plus.0 - (field.0 + field::SIDE)).abs() <= 0.5, "the `+` is {} in from the card's edge, not {} {when}: {plus:?} {field:?}", plus.0 - field.0, field::SIDE);
                plus.0 + plus.2 + slots::GAP
            }
            None => field.0 + field::SIDE_CONTROLS,
        };
        assert!((input.0 - text_at).abs() <= 0.5, "the text begins at {text_at}, a gap after the `+`, and not at {} {when}: {input:?} {field:?}", input.0);
        assert!(input.2 >= field::TEXT_FLOOR - 0.5, "the text has {} points of room, and the least is {} {when}: {input:?}", input.2, field::TEXT_FLOOR);
        // The line's box is raised by the lift of its x-height, which puts the middle of its letters on the axis of the row (`chat-words-line` is centred on it).
        let words = *boxes.get("chat-words-line").unwrap_or_else(|| panic!("the words' line is in the row {when}: {boxes:?}"));
        assert!((raw_middle("chat-words-line", words) - card_middle).abs() <= 0.25, "the words' line is on the axis of the row {when}: {words:?} {field:?} (its middle {}, the axis {card_middle})", raw_middle("chat-words-line", words));
        for (name, b) in card.iter().filter(|(name, _)| name.as_str() != "chat-attach") {
            let apart = b.0 - (input.0 + input.2);
            assert!(apart >= slots::GAP - 0.5, "{name} is {apart} from the text, and the least is {} {when}: {b:?} {input:?}", slots::GAP);
        }
    }
    assert!((field.0 + field.2 - end_in - (last.0 + last.2)).abs() <= 0.5, "the card's row ends {end_in} from the card's edge {when}: {last:?} {field:?}");
    // Mended to the new fact (the owner's A959, P2): while nothing is written and dictation is on, the round button that ends the row is the microphone in Send's place.
    let mic_in_place = card.last().unwrap().0.as_str() == "chat-voice" && !card.iter().any(|(name, _)| name.as_str() == "chat-send");
    assert!(mic_in_place || matches!(card.last().unwrap().0.as_str(), "chat-send" | "chat-stop"), "the send, or the microphone in its place, ends the card's row {when}: {card:?}");
    let place = |row: &[Placed], name: &str| row.iter().position(|(known, _)| known.as_str() == name);
    for (row, pair) in [(&card[..], ("chat-setting-model", "chat-voice")), (&card[..], ("chat-voice", "chat-send"))] {
        if let (Some(a), Some(b)) = (place(row, pair.0), place(row, pair.1)) {
            assert!(a < b, "{} stands before {} {when}", pair.0, pair.1);
        }
    }
    card.into_iter().chain(foot).map(|(name, _)| name.clone()).collect()
}

/// `text` written in the field with the keyboard in it, the field's own flag of being empty set as its change would set it, and the boxes of the window once everything has settled.
fn drawn_written(view: &Entity<ChatView>, text: &str, window: &mut Window, cx: &mut App) -> Boxes {
    view.update(cx, |view, cx| {
        view.composer.update(cx, |input, cx| {
            input.set_value(text, window, cx);
            input.focus(window, cx);
        });
        view.empty = text.trim().is_empty();
    });
    super::field_glide::settle(window, cx);
    crate::probe::forget();
    window.render_frame(cx);
    boxes_drawn()
}

/// The send button is the round arrow of `slots::HEIGHT` points with a turn at work and a message written, as it is at rest: a message sent while the agent works goes to the queue card over
/// the field, and the button does not turn into a capsule that says `Queue` or `Steer`. The capsule is out by his word of 2026-11-16. With a turn at work and nothing written the button is
/// the Stop, and that is the same round button.
#[gpui_kit::test]
fn the_send_button_stays_the_round_arrow_of_28_points_with_a_turn_at_work_and_a_message_written(cx: &mut TestAppContext) {
    let said = vec![
        Event::TakesInTurn { can: true },
        Event::Settings { items: vec![setting("model", "Model", "model", "sonnet", "Claude Sonnet")] },
        Event::User { text: "hello".into(), queued: false, files: Vec::new() },
        Event::Said { text: "Done.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
    ];
    let (_guard, handle, terminal, view) = chat_window(cx, true, said);
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(900.0), px(700.0)));
        window.bounds_changed(cx);
        for _ in 0..4 {
            window.render_frame(cx);
        }
        // No turn at work and a message written: the round arrow that it always was.
        let rest = drawn_written(&view, "and then fix it", window, cx);
        let at_rest = rest["chat-send"];
        assert!((at_rest.2 - slots::HEIGHT).abs() <= 0.5 && (at_rest.3 - slots::HEIGHT).abs() <= 0.5, "at rest the send is the round arrow of {} points: {at_rest:?}", slots::HEIGHT);
        // A turn is at work and the message is still written: the same button, as wide as it was.
        terminal.update(cx, |terminal, cx| {
            terminal.hears(&[Event::User { text: "go on".into(), queued: false, files: Vec::new() }, Event::Working { doing: Some("thinking".into()), secs: 0 }], cx)
        });
        let working = drawn_written(&view, "and then fix it", window, cx);
        let send = *working.get("chat-send").unwrap_or_else(|| panic!("the send is drawn with a turn at work and a message written: {working:?}"));
        assert!(
            (send.2 - slots::HEIGHT).abs() <= 0.5 && (send.3 - slots::HEIGHT).abs() <= 0.5,
            "with a turn at work and a message written the send is the round arrow of {} points, not a capsule with a word: {send:?}",
            slots::HEIGHT
        );
        assert!((send.2 - at_rest.2).abs() <= 0.01, "as wide as at rest: {send:?} against {at_rest:?}");
        assert_the_bar(&working, "with a turn at work and a message written");
        // A turn at work and nothing written: the Stop takes the button's place, and it is the same round button.
        let stopped = drawn_written(&view, "", window, cx);
        let stop = *stopped.get("chat-stop").unwrap_or_else(|| panic!("the Stop is drawn with a turn at work and nothing written: {stopped:?}"));
        assert!((stop.2 - slots::HEIGHT).abs() <= 0.5 && (stop.3 - slots::HEIGHT).abs() <= 0.5, "the Stop is the round button of {} points: {stop:?}", slots::HEIGHT);
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_bar_under_the_field_keeps_each_chip_as_wide_as_its_words_and_puts_the_ones_that_do_not_fit_behind_the_overflow(cx: &mut TestAppContext) {
    // Names of the length that the agents give, and not the longest: the test's text is wider than a real one (0.6 of the size for every byte),
    // and a pane of 860 points, whose bar is at most 764, has room for all of the five settings and the ring.
    let items = vec![
        // Mended for build224 (A3): the Thread is Claude's, whose own start is `auto` and is not told by the bar; the id is a mode that a person picked (`balanced`).
        setting("mode", "Mode", "mode", "balanced", "Auto"),
        setting("model", "Model", "model", "opus", "Opus (extended)"),
        setting("effort", "Effort", "thought_level", "high", "High"),
        setting("sandbox", "Sandbox", "other", "ws", "ws"),
        setting("approval", "Approval", "other", "ask", "ask"),
    ];
    // Mended for `build16_form_calm`: the ring stands in the bar from 75 per cent full (`calm::RING_FROM`) and not at 42, and this test is about
    // the order in which the bar keeps all of its controls, the ring among them, so the context is 80 per cent full here.
    let said = vec![Event::Settings { items }, Event::Usage { used: 80_000, size: 100_000, cost: None }];
    let (_guard, handle, _terminal, view) = chat_window(cx, true, said);
    // By appearance and width: which of the controls the bar has.
    let mut standing = std::collections::BTreeMap::new();
    // By appearance and name: how wide the chip was each time it was drawn, and whether it was the one that may be cut (the model, when
    // all that is beside it is the overflow and the send).
    let mut wide: std::collections::BTreeMap<(String, String), Vec<(f32, bool)>> = std::collections::BTreeMap::new();
    for appearance in [Appearance::Dark, Appearance::Light] {
        // 320 is the pane that is too narrow for all of it: the foot line starts 4 points further left since the owner's A933e (it is on the axis of the `+`), which gives the five
        // settings and the ring of this test room at 360.
        for width in [320.0f32, 360.0, 440.0, 520.0, 860.0] {
            cx.update_window(handle, |_, window, cx| {
                window.resize(gpui_kit::size(px(width), px(760.0)));
                window.bounds_changed(cx);
                view.update(cx, |view, cx| {
                    view.set_theme(Theme::new(appearance), cx);
                    cx.notify();
                });
                window.render_frame(cx);
                crate::probe::forget();
                window.render_frame(cx);
                let boxes = boxes_drawn();
                let when = format!("at {width}px, {appearance:?}");
                let bar = assert_the_bar(&boxes, &when);
                // How much the model thinks is in the chip of the model: the effort has no chip of its own.
                assert!(!bar.iter().any(|name| name == "chat-setting-effort"), "the effort has no chip of its own {when}: {bar:?}");
                // What is kept is what comes first in the order of keeping: what is left out is the end of that order, and nothing is
                // left out of the middle of it. The overflow is there when something is left out, and only then.
                let kept: Vec<&str> = KEEPING.iter().copied().filter(|name| boxes.contains_key(*name)).collect();
                assert_eq!(kept, KEEPING[..kept.len()].to_vec(), "what is kept comes first in the order of keeping {when}: {bar:?}");
                // Mended with build305 (the owner's A910, way C): the model's chip is in the card now, and the foot line keeps the access first, so that is what is always there.
                assert!(!kept.is_empty(), "the foot line keeps the access at every width {when}: {bar:?}");
                // (Mended to the new fact, the owner's A959, P2: the round button in Send's place is the microphone while nothing is written, and there is no send.)
                for card in ["chat-attach", "chat-voice"] {
                    assert!(boxes.contains_key(card), "the card's row keeps its controls at every width {when}: {bar:?}");
                }
                assert_eq!(boxes.contains_key("chat-more"), kept.len() < KEEPING.len(), "the overflow stands where something is behind it, and only there {when}: {bar:?}");
                // The chip of the model is in the card's row, so it is not the one that has "all of what is left of the foot row" any more (build305): it says less before the words of the
                // field go (`slots::Form`: the mark with the level, then the mark alone), and that is the one chip of the bar that is not as wide as its words in a narrow pane.
                let cut_allowed = true;
                for name in ["chat-setting-mode", "chat-setting-model", "chat-model-level", "chat-setting-sandbox", "chat-setting-approval"] {
                    if let Some(b) = boxes.get(name) {
                        // The chip of the access is its picture alone where that keeps one more control in the bar (`slots::compact_helps`): it is made so, and is not squeezed.
                        let picture_alone = name == "chat-setting-mode" && !boxes.contains_key("chat-access-words");
                        wide.entry((format!("{appearance:?}"), name.to_string())).or_default().push((b.2, (cut_allowed && name == "chat-setting-model") || picture_alone));
                    }
                }
                // What the chip of the model says of how much it thinks is inside the chip, where it says it at all (the mark alone, in a narrow pane, says nothing of it: build305).
                let model = boxes["chat-setting-model"];
                if let Some(level) = boxes.get("chat-model-level") {
                    assert!(level.0 >= model.0 && level.0 + level.2 <= model.0 + model.2, "the level is inside the chip of the model {when}: {level:?} {model:?}");
                }
                standing.insert((format!("{appearance:?}"), width as u32), kept.len());
            })
            .unwrap();
        }
    }
    for appearance in ["Dark", "Light"] {
        // A chip is as wide as its words every time it is drawn: the one that the widest pane gives it, and no narrower where it is drawn in a
        // narrow pane. The chip of the model is the one that can be cut, where it has all of the row, and then it is the name that gives way.
        for name in ["chat-setting-mode", "chat-setting-model", "chat-model-level", "chat-setting-sandbox", "chat-setting-approval"] {
            let drawn = wide.get(&(appearance.to_string(), name.to_string())).unwrap_or_else(|| panic!("{name} was never drawn: {standing:?} {:?}", wide.keys().collect::<Vec<_>>()));
            let natural = drawn.iter().map(|(width, _)| *width).fold(f32::MIN, f32::max);
            let least = if name == "chat-model-level" { 20.0 } else { 60.0 };
            assert!(natural >= least, "{appearance}: {name} has room for its words in the widest pane: {natural}");
            for (at, (width, may_be_cut)) in drawn.iter().enumerate() {
                assert!((width - natural).abs() <= 1.0 || *may_be_cut, "{appearance}: {name} is squeezed, the {at}th time it is drawn: {width} against {natural}");
            }
        }
        // The narrower the pane, the fewer controls are kept, and never one that a narrower pane kept and this one does not.
        let at = |width: u32| standing[&(appearance.to_string(), width)];
        assert!(at(320) <= at(360) && at(360) <= at(440) && at(440) <= at(520) && at(520) <= at(860), "{appearance}: what is kept grows with the pane: {:?}", [at(320), at(360), at(440), at(520), at(860)]);
        assert!(at(320) < at(860), "{appearance}: a pane of 320 points has less in its bar than one of 860: {:?}", [at(320), at(860)]);
        assert_eq!(at(860), KEEPING.len(), "{appearance}: a wide pane has room for all of it, and nothing is behind the overflow");
    }
}

#[gpui_kit::test]
fn the_overflow_lists_what_the_bar_has_no_room_for_as_the_menus_of_those_controls_in_the_order_of_the_bar(cx: &mut TestAppContext) {
    let items = vec![
        // Mended for build224 (A3): the Thread is Claude's, whose own start is `auto` and is not told by the bar; the id is a mode that a person picked (`balanced`).
        setting("mode", "Mode", "mode", "balanced", "Auto (balanced)"),
        setting("model", "Model", "model", "opus", "Claude 4.5 Opus (extended)"),
        setting("effort", "Effort", "thought_level", "high", "High effort"),
        setting("sandbox", "Sandbox", "other", "ws", "workspace-write"),
        setting("approval", "Approval", "other", "ask", "on-request"),
    ];
    // Mended for `build16_form_calm`: the ring is in the bar only from 75 per cent full, and this test is about what the overflow lists of the
    // controls that did not fit, the ring among them: the context is 80 per cent full.
    let said = vec![Event::Settings { items }, Event::Usage { used: 80_000, size: 100_000, cost: None }];
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, said);
    cx.update_window(handle, |_, window, cx| {
        // Mended with build305 (the owner's A910, way C): the model is in the card, and the foot line is ONE line of 24 whose first two controls are the access and the ring, so a pane of
        // 360 points keeps the sandbox too and only the approval is behind the overflow, and the ring is never behind it: the pane here is the first of these that has the sandbox and
        // the approval behind the overflow (it was 360, with the model's chip in the foot row).
        let (width, shut) = [360.0f32, 340.0, 320.0, 300.0, 280.0, 260.0, 240.0, 220.0, 200.0, 180.0]
            .into_iter()
            .map(|width| (width, drawn_at(window, cx, width)))
            .find(|(_, boxes)| !boxes.contains_key("chat-setting-sandbox") && boxes.contains_key("chat-more"))
            .expect("one of these panes has no room for the sandbox");
        let behind: Vec<&str> = KEEPING.iter().copied().filter(|name| !shut.contains_key(*name)).collect();
        for name in ["chat-setting-sandbox", "chat-setting-approval"] {
            assert!(behind.contains(&name), "{name} has no room in a pane of {width} points: {behind:?}");
        }
        // The `+` and the voice stand in the card's row, which has the room of the whole card: nothing of them is behind the overflow of the foot row.
        for name in ["chat-attach", "chat-voice"] {
            assert!(shut.contains_key(name) && !behind.contains(&name), "{name} stands in the card's row in a pane of {width} points");
        }
        let more = shut["chat-more"];
        // The press on the overflow opens a list over it.
        click_on(window, cx, "chat-more");
        let open = drawn_again(window, cx);
        // What each control that is behind the overflow is in the list: the rows of its own menu, by the names that a script knows them by.
        let rows_of_control = |name: &str| -> Vec<&'static str> {
            match name {
                "chat-attach" => vec!["chat-more-attach"],
                "chat-setting-mode" => vec!["chat-more-mode", "chat-setting-mode-balanced"],
                "chat-setting-sandbox" => vec!["chat-setting-sandbox-ws"],
                "chat-setting-approval" => vec!["chat-setting-approval-ask"],
                "chat-usage" => vec!["chat-usage-used", "chat-usage-window", "chat-usage-full", "chat-usage-compact"],
                "chat-voice" => vec!["chat-more-voice"],
                _ => vec![],
            }
        };
        let mut want = Vec::new();
        // In the order of the bar, not the order of keeping.
        for name in ["chat-attach", "chat-setting-mode", "chat-setting-sandbox", "chat-setting-approval", "chat-usage", "chat-voice"] {
            for row in rows_of_control(name) {
                assert_eq!(open.contains_key(row), behind.contains(&name), "{row} is in the list exactly when {name} is behind the overflow: {:?}", names_with(&open, "chat-"));
                if behind.contains(&name) {
                    want.push(row);
                }
            }
        }
        let mut listed: Vec<(&str, f32)> = want.iter().map(|row| (*row, open[*row].1)).collect();
        listed.sort_by(|a, b| a.1.total_cmp(&b.1));
        assert_eq!(listed.iter().map(|(row, _)| *row).collect::<Vec<_>>(), want, "the list is in the order of the bar, from the top");
        // What is in the bar is not in the list: the model has its own chip and no row here.
        assert!(names_with(&open, "chat-setting-model-").is_empty(), "the model is not behind the overflow: {:?}", names_with(&open, "chat-"));
        // The list opens upward, over the button that opened it: its first row is the top of it, and the rows that are below the fold of
        // a list that scrolls are laid out further down, under the button, so the last of them says nothing.
        let first = open[listed[0].0];
        assert!(first.1 + first.3 <= more.1 + 1.0, "the list opens over the overflow: its first row is at {first:?}, the button is at {more:?}");
        window.press("escape", cx);
    })
    .unwrap();
    // The list is gone after the update that pressed Escape, not in it.
    cx.update_window(handle, |_, window, cx| {
        let shut_again = drawn_again(window, cx);
        assert!(names_with(&shut_again, "chat-more-").is_empty() && !shut_again.contains_key("chat-usage-used"), "the list goes with Escape: {:?}", names_with(&shut_again, "chat-"));
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_overflow_is_there_only_while_something_is_behind_it_and_a_control_that_fits_is_not_listed_twice(cx: &mut TestAppContext) {
    // The three chips that a session of Claude Code has: a pane of 860 points has room for all of them, with the ring.
    // Mended for `build16_form_calm`: a mode that is the agent's usual (`Default`) is not a chip of the bar and the ring is there from 75 per
    // cent full, so for the bar to have the chips this test is about the Thread is in Plan and its context is 80 per cent full.
    let items = vec![
        setting("mode", "Mode", "mode", "plan", "Plan"),
        setting("model", "Model", "model", "sonnet", "Claude Sonnet"),
        setting("effort", "Effort", "thought_level", "default", "Default"),
    ];
    let said = vec![Event::Settings { items }, Event::Usage { used: 80_000, size: 100_000, cost: None }];
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, said);
    cx.update_window(handle, |_, window, cx| {
        let boxes = drawn_at(window, cx, 860.0);
        let bar = assert_the_bar(&boxes, "at 860px");
        // Mended with build305 (the owner's A910, way C): the model's chip is in the card's row, between the `+` and the voice, and the foot line has the access and the ring.
        // (Mended to the new fact, the owner's A959, P2: with nothing written the microphone is in Send's place, and there is no send.)
        assert_eq!(bar, ["chat-attach", "chat-setting-model", "chat-voice", "chat-setting-mode", "chat-usage"], "all of it: the card's row, then the foot line");
        assert!(!boxes.contains_key("chat-more"), "nothing is behind the overflow, so there is none: {bar:?}");
        // The ring is a button with the ring in it, as high as the bar, and ends the foot row under the card. Mended for the ring that is always there: it is in the bar at every
        // fill and says no number (`cursor::usage_ring`; the figure is in its tip), so it is round, as wide as the bar is high.
        let (ring, field) = (boxes["chat-usage"], boxes["chat-field"]);
        // (Mended with build305: the ring is a control of the foot line, which is one line of 24 whose chips are 24 high, `field::FOOT_CHIP`; it was `slots::HEIGHT`, 28.)
        assert!((ring.3 - field::FOOT_CHIP).abs() <= 0.5, "the ring is as high as the foot line's chips: {ring:?}");
        assert!((ring.2 - field::FOOT_CHIP).abs() <= 0.5, "and round, as wide as the ring alone: {ring:?}");
        assert!(ring.1 >= field.1 + field.3 && ring.1 + ring.3 <= field.1 + field.3 + field::FOOT_ROW + 0.5, "the ring is in the foot row under the card, not in the card: {ring:?} {field:?}");
        // A press on it opens the menu of the context, with the one thing to do about it, and the controls that fit do not stand in a list.
        click_on(window, cx, "chat-usage");
        let open = drawn_again(window, cx);
        for row in ["chat-usage-used", "chat-usage-window", "chat-usage-full", "chat-usage-compact"] {
            assert!(open.contains_key(row), "{row} is in the menu of the ring: {:?}", names_with(&open, "chat-"));
        }
        assert!(open["chat-usage-used"].1 + open["chat-usage-used"].3 <= ring.1 + 1.0, "the menu opens over the ring: {:?} {ring:?}", open["chat-usage-used"]);
        window.press("escape", cx);
    })
    .unwrap();
    // Mended with build305 (the owner's A910, way C): a narrow pane used to have the ring behind the overflow, with the rows of its menu in the list, because the model's chip stood in
    // the foot row and was kept before it. The foot line is ONE line of 24 now whose first two controls are the access and the ring (`Slot::keeping`), and the model is in the card, so
    // the ring stands in every pane down to the narrowest of these and nothing is behind the overflow; the list of the overflow keeps the ring's rows for a pane that has no room for
    // it, and `the_overflow_lists_what_the_bar_has_no_room_for_...` holds the order of that list for what IS behind it.
    cx.update_window(handle, |_, window, cx| {
        for width in [360.0f32, 300.0, 260.0, 220.0] {
            let boxes = drawn_at(window, cx, width);
            assert!(boxes.contains_key("chat-usage") && !boxes.contains_key("chat-more"), "the ring stands in {width} points and nothing is behind the overflow: {:?}", bar_names(&boxes));
        }
    })
    .unwrap();
}

/// A button that a plugin puts in the footer, as the window hands it to a chat.
pub(super) fn plugin_button(plugin: &str, action: &str, title: &str) -> ComposerAction {
    ComposerAction {
        plugin: plugin.into(),
        plugin_name: plugin.to_uppercase(),
        action: action.into(),
        title: title.into(),
        icon: crate::assets::ZAP,
        probe: format!("composer-plugin-{plugin}-{action}"),
    }
}

// Mended for `build16_form_calm` (it was `a_button_that_a_plugin_put_in_the_footer_stands_after_the_settings_goes_behind_the_overflow_and_sends_nothing`):
// a button of a plugin is no control of the bar at rest, it is a row of the model's menu below its second hairline, and it is there in a pane of
// any width. It keeps the name that a script knew the button by (`composer-plugin-ID-ACTION`), and it does what the button did and nothing else.
#[gpui_kit::test]
fn a_button_that_a_plugin_put_in_the_footer_is_a_row_of_the_models_menu_not_a_control_of_the_bar_and_sends_nothing(cx: &mut TestAppContext) {
    let items = vec![
        setting("mode", "Mode", "mode", "default", "Default"),
        setting("model", "Model", "model", "sonnet", "Claude Sonnet"),
        setting("effort", "Effort", "thought_level", "default", "Default"),
    ];
    let said = vec![Event::Settings { items }, Event::Usage { used: 42_000, size: 100_000, cost: None }];
    let (_guard, handle, terminal, view) = chat_window(cx, true, said);
    let heard = std::rc::Rc::new(std::cell::RefCell::new(Vec::<(String, String)>::new()));
    let listening = heard.clone();
    cx.update(|cx| {
        cx.subscribe(&view, move |_, event: &ChatEvent, _| {
            if let ChatEvent::PluginAction { plugin, action } = event {
                listening.borrow_mut().push((plugin.clone(), action.clone()));
            }
        })
        .detach()
    });
    let before = cx.update(|cx| terminal.read(cx).chat().unwrap().items.len());
    // A chat that has no plugin's button has the bar at rest: the plus, the model, the chip of the access (it stands whatever the mode is) and the ring
    // (it stands from the first per cent), the voice and the send. Mended for the chip and the ring that are always there: the mode that is the usual and the context that is 42 per cent
    // full used to be left out of the bar.
    // (Mended with build305: the card's row is the `+`, the model, the voice and the send, and the foot line is the access and the ring.)
    // (Mended to the new fact, the owner's A959, P2: with nothing written the microphone stands in Send's place, so the bar has no `chat-send`.)
    let at_rest = ["chat-attach", "chat-setting-model", "chat-voice", "chat-setting-mode", "chat-usage"];
    cx.update_window(handle, |_, window, cx| {
        let plain = drawn_at(window, cx, 860.0);
        assert_eq!(names_with(&plain, "composer-plugin-"), Vec::<String>::new(), "no plugin, no button: {:?}", names_with(&plain, "chat-"));
        assert_eq!(assert_the_bar(&plain, "at 860px"), at_rest);
    })
    .unwrap();
    cx.update(|cx| view.update(cx, |view, cx| view.set_plugin_actions(vec![plugin_button("demo", "review", "Review this")], cx)));
    cx.update_window(handle, |_, window, cx| {
        let boxes = drawn_at(window, cx, 860.0);
        // The bar is as it was: the button is not in it, and there is nothing behind an overflow.
        assert!(names_with(&boxes, "composer-plugin-").is_empty(), "the bar has no button of a plugin: {:?}", names_with(&boxes, "chat-"));
        assert_eq!(assert_the_bar(&boxes, "at 860px with a plugin"), at_rest);
        assert!(!boxes.contains_key("chat-more"), "nothing is behind the overflow: {:?}", bar_names(&boxes));
        // The row is in the menu of the model, under the model's row and the second hairline, with the plugin's words and its name. (Mended for the owner's A933d: the mode is the chip of
        // the foot line and has no row here.)
        click_on(window, cx, "chat-setting-model");
        let open = drawn_again(window, cx);
        let (model, row) = (open["chat-model-row-model"], open["chat-model-row-plugin-demo-review"]);
        assert!(!open.contains_key("chat-model-row-mode"), "the mode is no row of this menu: {:?}", names_with(&open, "chat-model-row-"));
        assert!(row.1 > model.1, "the row of the plugin is under the model's: {model:?} {row:?}");
        assert_eq!(open["composer-plugin-demo-review"], row, "and the name that a script knew the button by is the row's: {:?}", names_with(&open, "chat-"));
        click_on(window, cx, "composer-plugin-demo-review");
    })
    .unwrap();
    cx.run_until_parked();
    assert_eq!(*heard.borrow(), [("demo".to_string(), "review".to_string())], "the press is told to the window, which runs the plugin's command");
    // The press typed nothing and sent nothing for the person.
    cx.update(|cx| {
        let chat = view.read(cx);
        assert_eq!(chat.draft(cx), "", "nothing in the field");
        assert!(chat.recall.said.is_empty(), "nothing was sent");
        assert_eq!(terminal.read(cx).chat().unwrap().items.len(), before, "and the conversation is as it was");
    });
    // In a pane of 360 points the bar has no button of a plugin either, and the row is in the same menu. (Mended for the chip and the ring that are always there: the bar has them now,
    // so the overflow of 360 points may stand for the mic or the ring; a plugin's button was never one of the controls that it holds.)
    cx.update_window(handle, |_, window, cx| {
        let shut = drawn_at(window, cx, 360.0);
        assert!(names_with(&shut, "composer-plugin-").is_empty(), "no button of a plugin is among the controls in 360 points: {:?}", bar_names(&shut));
        click_on(window, cx, "chat-setting-model");
        let open = drawn_again(window, cx);
        assert!(open.contains_key("chat-model-row-plugin-demo-review"), "the menu of the model has it: {:?}", names_with(&open, "chat-"));
        click_on(window, cx, "chat-model-row-plugin-demo-review");
    })
    .unwrap();
    cx.run_until_parked();
    assert_eq!(heard.borrow().len(), 2, "the row does what the button did");
    cx.update_window(handle, |_, window, cx| assert!(!drawn_again(window, cx).contains_key("chat-model-menu"), "and the press is the menu's end")).unwrap();
    assert_eq!(heard.borrow()[1], ("demo".to_string(), "review".to_string()));
    cx.update(|cx| assert!(view.read(cx).recall.said.is_empty(), "and still nothing was sent"));
    // What a plugin puts in the field is added to what is there, on a line of its own, and is not sent.
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.add_text("Review the diff", window, cx);
            assert_eq!(view.draft(cx), "Review the diff", "a field with nothing in it has the words and nothing before them");
            view.add_text("and the tests", window, cx);
            assert_eq!(view.draft(cx), "Review the diff\n\nand the tests", "the next words come after, never in place of what is written");
            assert!(view.recall.said.is_empty(), "and none of it is sent");
        });
    })
    .unwrap();
    // A chat that is told that the plugin is gone has no button and no row.
    cx.update(|cx| view.update(cx, |view, cx| view.set_plugin_actions(Vec::new(), cx)));
    cx.update_window(handle, |_, window, cx| {
        let gone = drawn_at(window, cx, 860.0);
        assert!(names_with(&gone, "composer-plugin-").is_empty(), "{:?}", names_with(&gone, "composer-"));
    })
    .unwrap();
}

// Mended for the foot row (A868 to A874; it was `a_bar_too_narrow_for_the_model_the_overflow_and_the_send_has_a_second_row_for_the_model_alone`) and again for the owner's A910, way C
// (build305; it was `a_foot_row_too_narrow_for_the_model_and_the_overflow_has_a_second_row_for_the_model_alone`): the model's chip is in the card, so a narrow pane has no second row for
// it. A pane of 300 points is the one row, the `+`, the words, the model's chip as its mark, the voice and the send; a pane of 180 is the stacked card, the words over and the four in
// its bottom row; and the foot line under the card is ONE line of 24 in both, with no model in it.
#[gpui_kit::test]
fn a_narrow_pane_keeps_the_model_in_the_card_and_the_foot_line_is_one_line_of_24_with_none(cx: &mut TestAppContext) {
    let items = vec![
        // Mended for build224 (A3): the Thread is Claude's, whose own start is `auto` and is not told by the bar; the id is a mode that a person picked (`balanced`).
        setting("mode", "Mode", "mode", "balanced", "Auto (balanced)"),
        setting("model", "Model", "model", "opus", "Claude 4.5 Opus (extended)"),
        setting("effort", "Effort", "thought_level", "high", "High effort"),
        setting("sandbox", "Sandbox", "other", "ws", "workspace-write"),
    ];
    let said = vec![Event::Settings { items }, Event::Usage { used: 42_000, size: 100_000, cost: None }];
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, said);
    cx.update_window(handle, |_, window, cx| {
        let one = drawn_at(window, cx, 300.0);
        let bar = assert_the_bar(&one, "at 300px");
        // (Mended to the new fact, the owner's A959, P2: the card's row ends with the microphone in Send's place.)
        assert_eq!(bar[..3], ["chat-attach", "chat-setting-model", "chat-voice"], "the card's row keeps its three controls at 300 points: {bar:?}");
        assert!((one["chat-field"].3 - field::ONE_ROW).abs() <= 0.5, "the card at 300 points is the row of {}: {:?}", field::ONE_ROW, one["chat-field"]);
        let two = drawn_at(window, cx, 180.0);
        let (field, plus, model, voice) = (two["chat-field"], two["chat-attach"], two["chat-setting-model"], two["chat-voice"]);
        assert!(field.3 > field::ONE_ROW + 20.0, "a pane of 180 points has the stacked card: {field:?}");
        assert!(plus.0 + plus.2 <= model.0 + 0.5 && model.0 + model.2 <= voice.0 + 0.5, "the three stand in one row, in this order: {plus:?} {model:?} {voice:?}");
        assert!(model.1 >= field.1 && model.1 + model.3 <= field.1 + field.3 + 0.5, "the model is in the card's bottom row and never under the card: {model:?} {field:?}");
        let foot = two["chat-foot-line"];
        assert!((foot.3 - field::FOOT_ROW).abs() <= 0.5 && foot.1 >= field.1 + field.3 - 0.5, "the foot line is one line of 24 under the card: {foot:?} {field:?}");
        assert!(model.1 + model.3 <= foot.1 + 0.5, "no model chip is in the foot line: {model:?} {foot:?}");
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_control_that_goes_behind_the_overflow_is_not_found_where_it_was(cx: &mut TestAppContext) {
    // Mended for `build16_form_calm`: the ring is in the bar from 75 per cent full, and this test needs it in the bar of a wide pane.
    let said = vec![Event::Settings { items: five_settings() }, Event::Usage { used: 80_000, size: 100_000, cost: None }];
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, said);
    cx.update_window(handle, |_, window, cx| {
        let before = drawn_at(window, cx, 860.0);
        // The `+`, the model and the voice stand in the card's row (A868 to A874, A910), whose room is the card's: what leaves is what the foot line under it has no room for.
        // Mended with build305 (the owner's A910, way C): the foot line keeps the access and the ring first, so what a pane of 180 points has behind the overflow is the settings after
        // them; the test asks of every control of the foot line that was drawn at 860 and is not drawn at 180.
        let standing: Vec<&str> = KEEPING.iter().copied().filter(|name| before.contains_key(*name)).collect();
        assert!(standing.contains(&"chat-setting-mode") && standing.contains(&"chat-usage"), "the foot line has the access and the ring in a pane of 860 points: {:?}", bar_names(&before));
        assert!(before.contains_key("chat-opt-mode") && before.contains_key("chat-context-ring"), "and the names that a script knew them by: {:?}", bar_names(&before));
        // The pane narrows. What the bar has no room for now is not drawn, and a script that asks for it is not to be told where it was:
        // what was known of the frame before is kept here, as the app keeps it.
        window.resize(gpui_kit::size(px(180.0), px(820.0)));
        window.bounds_changed(cx);
        window.render_frame(cx);
        window.render_frame(cx);
        let after = boxes_drawn();
        let behind: Vec<&str> = standing.iter().copied().filter(|name| !after.contains_key(*name)).collect();
        assert!(!behind.is_empty() && after.contains_key("chat-more"), "something is behind the overflow at 180 points: {:?}", bar_names(&after));
        for name in behind {
            assert!(!after.contains_key(name), "{name} is not in a pane of 180 points, and is still known at {:?}", after.get(name));
            // The other name of the same control goes with it.
            let other = match name {
                "chat-setting-mode" => Some("chat-opt-mode"),
                "chat-usage" => Some("chat-context-ring"),
                _ => None,
            };
            if let Some(other) = other {
                assert!(!after.contains_key(other), "{other} is not in a pane of 180 points, and is still known at {:?}", after.get(other));
            }
        }
        // (Mended to the new fact, the owner's A959, P2: with nothing written the microphone stands in Send's place.)
        assert!(after.contains_key("chat-more") && after.contains_key("chat-voice") && after.contains_key("chat-setting-model"), "what is kept is known: {:?}", bar_names(&after));
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_strip_names_the_computer_of_a_remote_session_and_a_long_name_neither_widens_the_chip_past_its_limit_nor_leaves_the_strip(
    cx: &mut TestAppContext,
) {
    // Mended for `build16_form_calm`: the ring is in the bar from 75 per cent full, and the pane of 860 points is asked for it.
    let said = vec![Event::Usage { used: 80_000, size: 100_000, cost: None }];
    let (_guard, handle, _terminal, view) = chat_window(cx, true, said);
    let long = "a-very-long-name-of-a-computer-in-the-rack-of-the-office-number-seventeen";
    for width in [360.0f32, 520.0, 860.0] {
        let measure = |cx: &mut TestAppContext, local: bool, machine: Option<&str>| {
            cx.update_window(handle, |_, window, cx| {
                window.resize(gpui_kit::size(px(width), px(760.0)));
                window.bounds_changed(cx);
                view.update(cx, |view, cx| {
                    view.local = local;
                    view.set_machine(machine.map(str::to_string), cx);
                });
                window.render_frame(cx);
                crate::probe::forget();
                window.render_frame(cx);
                let boxes = boxes_drawn();
                (boxes.get("chat-footer-env").copied(), boxes.get("chat-footer-bar").copied(), boxes.get("chat-usage").copied(), boxes["chat-field"])
            })
            .unwrap()
        };
        let (here, ..) = measure(cx, true, None);
        assert!(here.is_none(), "a local session does not draw chat-footer-env at {width}px: {here:?}");
        let (Some(named), Some(strip), ring, field) = measure(cx, false, Some(long)) else {
            panic!("a remote session draws chat-footer-env in a strip at {width}px");
        };
        let (Some(short), ..) = measure(cx, false, Some("devbox")) else {
            panic!("a remote session draws chat-footer-env at {width}px");
        };
        assert!(named.0 >= strip.0 - 1.0 && named.0 + named.2 <= strip.0 + strip.2 + 1.0, "the chip of a long name stays in the strip at {width}px: {named:?} {strip:?}");
        // The ring is not in the strip: where the bar has room for it, it is in the foot row, under the card and over the strip.
        if let Some(ring) = ring {
            assert!(ring.1 >= field.1 + field.3 && ring.1 + ring.3 <= strip.1 + 1.0, "the ring is in the foot row, under the card and over the strip, at {width}px: {ring:?} {field:?} {strip:?}");
        } else {
            assert!(width < 860.0, "a pane of {width}px has room for the ring in its bar");
        }
        assert!(named.2 <= COMPUTER_MAX + 80.0, "a long name is cut: the chip is {} wide at {width}px", named.2);
        assert!(named.2 > short.2 && short.2 > 0.0, "the chip holds the name it was given: {} against {} at {width}px", named.2, short.2);
    }
}

#[gpui_kit::test]
fn the_chips_of_a_session_are_not_squeezed_in_a_narrow_pane_and_no_row_of_work_lies_over_another(cx: &mut TestAppContext) {
    // What the layout lint of the scripts met in a pane of 360 points: the model (with how much it thinks inside its chip) and the mode of
    // an agent, with its voice and send beside them; and tools that are at work, and one that failed, which are the rows that have a bar at
    // their left edge.
    // Mended for `build16_form_calm`: a mode that is the agent's usual is not a chip of the bar, so for the mode to be one of the two chips that
    // this test is about the Thread is in Plan.
    let items = vec![
        setting("mode", "Mode", "mode", "plan", "Plan"),
        setting("model", "Model", "model", "deepseek-official", "deepseek-official"),
        setting("effort", "Effort", "thought_level", "high", "High"),
    ];
    let began = |id: &str, title: &str| Event::ToolBegan { id: id.into(), title: title.into(), kind: "execute".into(), parent: None, agent: None, args: None };
    let said = vec![
        Event::Settings { items },
        Event::User { text: "run the checks".into(), queued: false, files: Vec::new() },
        began("t1", "Run cargo check"),
        Event::ToolEnded { id: "t1".into(), title: "Run cargo check".into(), ok: false, details: vec![Detail::Output("error: boom\n".into())], stopped: false },
        began("t2", "Run cargo test"),
        began("t3", "Run cargo clippy"),
    ];
    let (_guard, handle, _terminal, view) = chat_window(cx, true, said);
    let chips = ["chat-setting-mode", "chat-setting-model", "chat-model-level"];
    let mut natural = std::collections::BTreeMap::new();
    // The widest pane first: what each chip needs for its words is what it is there.
    for width in [900.0f32, 439.0, 400.0, 360.0, 320.0] {
        cx.update_window(handle, |_, window, cx| {
            window.resize(gpui_kit::size(px(width), px(760.0)));
            window.bounds_changed(cx);
            view.update(cx, |view, cx| {
                // The run of work after the message is open, so that its rows are laid out.
                view.folds.insert(1, true);
                cx.notify();
            });
            window.render_frame(cx);
            crate::probe::forget();
            window.render_frame(cx);
            let (all, boxes) = (crate::probe::all(), boxes_drawn());
            let field = boxes["chat-field"];
            // One row at every width, in the card, none over another: what does not fit is behind the overflow, and the widest pane has
            // the attach, the two chips, the voice and the send.
            let bar = assert_the_bar(&boxes, &format!("at {width}px"));
            let kept = bar.iter().filter(|name| name.as_str() != "chat-more").count();
            // (Mended to the new fact, the owner's A959, P2: with nothing written the bar is the attach, two chips and the microphone in Send's place: four.)
            assert_eq!(boxes.contains_key("chat-more"), kept < 4, "the overflow is there where something is behind it, at {width}px: {bar:?}");
            if width >= 900.0 {
                assert_eq!(bar.len(), 4, "the attach, two chips and the voice at {width}px: {bar:?}");
            }
            for name in chips {
                // A chip that is not in the bar is behind the overflow, and the widest pane has them all.
                let Some(&chip) = boxes.get(name) else {
                    assert!(width < 900.0 && name != "chat-setting-model", "{name} is drawn at {width}px: {bar:?}");
                    continue;
                };
                let needed = *natural.entry(name).or_insert(chip.2);
                // The chip of the model is the one that can be wider than the row of a narrow pane: then it is the whole of what is left
                // of the row (the overflow and the send are after it), its name has given way, and its level (a box of its own, as wide as
                // it needs) has not.
                // (Mended with build305, the owner's A910: the model's chip is in the card's row and says less before the words of the field go, so a narrow pane may have it as its mark.)
                let fills_the_row = name == "chat-setting-model" && width < 900.0;
                // The chip of the access is its picture alone where that keeps one more control in the bar (`slots::compact_helps`): it is made so, with no words on
                // it, and is not squeezed. Where it says its words it is as wide as they need.
                let picture_alone = name == "chat-setting-mode" && !boxes.contains_key("chat-access-words");
                assert!(chip.2 + 1.0 >= needed || fills_the_row || picture_alone, "{name} is squeezed at {width}px: {} wide where its words need {needed}", chip.2);
                assert!(chip.0 >= field.0 - 1.0 && chip.0 + chip.2 <= field.0 + field.2 + 1.0, "{name} sticks out of the card at {width}px: {chip:?} {field:?}");
            }
            // The rows of work are boxes of their own: the bar at the left edge of the one that runs or failed is no box that a script knows,
            // so it is not one that lies in the box of its row.
            assert!(!all.contains("chat-tool-bar-"), "the bar of a card is a decoration, with no name:\n{all}");
            let rows: Vec<&String> = boxes
                .keys()
                .filter(|name| name.strip_prefix("chat-tool-").is_some_and(|rest| !rest.is_empty() && rest.chars().all(|ch| ch.is_ascii_digit())))
                .collect();
            assert!(rows.len() >= 3, "the three tools have their rows at {width}px: {rows:?}");
            for (at, name) in rows.iter().enumerate() {
                for other in &rows[at + 1..] {
                    let (dx, dy) = shared(boxes[*name], boxes[*other]);
                    assert!(dx <= 1.0 || dy <= 1.0, "{name} and {other} overlap by {dx}x{dy} at {width}px");
                }
            }
        })
        .unwrap();
    }
    // The chips are one row where the pane is wide and where it is narrow: they do not wrap and are not squeezed. The bar is two rows now, the card's and the foot's (A868 to
    // A874): the voice is in the card's row at every width, and the wide pane has all of it, and no overflow.
    let mut rows = Vec::new();
    for width in [900.0f32, 360.0] {
        cx.update_window(handle, |_, window, cx| {
            window.resize(gpui_kit::size(px(width), px(760.0)));
            window.bounds_changed(cx);
            window.render_frame(cx);
            crate::probe::forget();
            window.render_frame(cx);
            let boxes = boxes_drawn();
            rows.push((rows_of(&boxes, &bar_names(&boxes)), boxes.contains_key("chat-more"), boxes.contains_key("chat-voice")));
        })
        .unwrap();
    }
    assert_eq!(rows.iter().map(|(rows, _, voice)| (*rows, *voice)).collect::<Vec<_>>(), [(2, true), (2, true)], "two rows in a wide pane and in 360 points, the card's and the foot's, and the voice in the card's: {rows:?}");
    assert!(!rows[0].1, "the wide pane has all of it and no overflow: {rows:?}");
}

#[gpui_kit::test]
fn an_answer_has_its_copy_first_and_its_time_right_after_its_buttons_and_a_turn_that_went_well_ends_in_no_row(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        // Said after the window was opened: the window saw it come, so it knows the time of it. 0 the user, 1 the answer, 2 the end.
        let turn = [
            Event::User { text: "fix the build".into(), queued: false, files: Vec::new() },
            Event::Said { text: "Done.".into(), fresh: true },
            Event::Done { how: How::Fine, words: "done".into(), secs: 2 },
        ];
        terminal.update(cx, |terminal, cx| terminal.hears(&turn, cx));
        view.update(cx, |view, cx| view.sync(cx));
        window.render_frame(cx);
        crate::probe::forget();
        window.render_frame(cx);
        let (all, boxes) = (crate::probe::all(), boxes_drawn());
        for name in ["msg-copy-1", "chat-copy-1", "msg-time-1", "chat-footer-2"] {
            assert!(all.contains(&format!("{name}:")), "missing {name} in:\n{all}");
        }
        let (copy, alias, time) = (boxes["msg-copy-1"], boxes["chat-copy-1"], boxes["msg-time-1"]);
        assert_eq!(copy, alias, "the one copy under an answer has both names");
        // Mended to the new fact (R07, b2038): the time is quiet words right after the last button, the strip is ONE cluster at the left. It stood a column away at the other
        // edge, and this line said so (`time.0 > copy.0 + 300.0`); `strip_cluster.rs` pins the new place at every width.
        assert!(time.0 >= copy.0 + copy.2 && time.0 < copy.0 + copy.2 + 120.0, "the time is right after the copy, in one cluster with it: {time:?} {copy:?}");
        assert!(time.3 <= STRIP + 1.0, "the time is a line, and no pill: {time:?}");
        // The end of a turn that went well says nothing of its own: no second copy, no second time, and no height.
        assert!(boxes["chat-footer-2"].3 <= 1.0, "the end of a turn that went well is no row: {:?}", boxes["chat-footer-2"]);
        // One that did not go well keeps its line, with the way to try again.
        let failed = [
            Event::User { text: "again".into(), queued: false, files: Vec::new() },
            Event::Said { text: "Could not.".into(), fresh: true },
            Event::Done { how: How::Failed, words: "failed".into(), secs: 3 },
        ];
        terminal.update(cx, |terminal, cx| terminal.hears(&failed, cx));
        view.update(cx, |view, cx| view.sync(cx));
        window.render_frame(cx);
        crate::probe::forget();
        window.render_frame(cx);
        let (all, boxes) = (crate::probe::all(), boxes_drawn());
        assert!(all.contains("chat-retry:"), "a turn that failed can be said again, in:\n{all}");
        assert!(boxes["chat-footer-5"].3 >= 20.0, "the end of a turn that failed is a line: {:?}", boxes["chat-footer-5"]);
        assert!(boxes["chat-footer-2"].3 <= 1.0, "the first turn still ends in no row: {:?}", boxes["chat-footer-2"]);
    })
    .unwrap();
}

#[gpui_kit::test]
fn three_tries_of_one_question_show_one_question_and_one_line_that_counts_the_failures_with_the_newest_error_in_full(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        // A try, as the program tells it: the question, and how it ended. `Try again` says the same words once more, and the program tells them
        // again as a question of their own.
        let try_once = || {
            [
                Event::User { text: "fix the build".into(), queued: false, files: Vec::new() },
                Event::Done { how: How::Failed, words: "it failed: Connection reset by peer (ECONNRESET)".into(), secs: 1 },
            ]
        };
        let draw = |window: &mut Window, cx: &mut App| {
            view.update(cx, |view, cx| view.sync(cx));
            window.render_frame(cx);
            crate::probe::forget();
            window.render_frame(cx);
            (crate::probe::all(), view.read(cx).errors_describe(cx))
        };
        // The first failure is the newest error, in full, with its button.
        terminal.update(cx, |terminal, cx| terminal.hears(&try_once(), cx));
        let (all, errors) = draw(window, cx);
        assert_eq!(errors, ["error 1: The connection was lost | Try again | more"]);
        assert!(all.contains("chat-error-line-1:") && all.contains("chat-retry:") && !all.contains("chat-error-count-"), "{all}");
        // Tried again, and it failed: the first is one line, `Failed once`, and the question is not there twice.
        terminal.update(cx, |terminal, cx| terminal.hears(&try_once(), cx));
        let (all, errors) = draw(window, cx);
        assert_eq!(errors, ["error 1: Failed once", "error 3: The connection was lost | Try again | more"]);
        assert!(all.contains("chat-error-count-1:") && !all.contains("chat-error-line-1:") && all.contains("chat-error-line-3:"), "{all}");
        // Tried again, and it failed: the two before it are one line, `Failed 2 times`, the newest error is under it, and there is one question.
        terminal.update(cx, |terminal, cx| terminal.hears(&try_once(), cx));
        let (all, errors) = draw(window, cx);
        assert_eq!(
            errors,
            [
                "error 1: folded into the line that counts the failures",
                "error 3: Failed 2 times",
                "error 5: The connection was lost | Try again | more",
            ]
        );
        assert!(all.contains("chat-error-count-3:") && all.contains("chat-error-line-5:"), "{all}");
        assert!(!all.contains("chat-error-line-1:") && !all.contains("chat-error-line-3:") && !all.contains("chat-error-count-1:"), "{all}");
        assert_eq!(all.matches("chat-retry:").count(), 1, "the newest error owns the one button: {all}");
        let boxes = boxes_drawn();
        assert!(boxes["chat-error-count-3"].1 < boxes["chat-error-line-5"].1, "the count stands over the newest error: {boxes:?}");
        // The three questions are in the log, which is what the program counts; only the first has a row.
        let view = view.read(cx);
        let questions: Vec<usize> = (0..view.slots.len()).filter(|&at| matches!(view.terminal.read(cx).chat().unwrap().items[at], Item::User { .. })).collect();
        assert_eq!(questions, [0, 2, 4]);
        let shown: Vec<bool> = questions.iter().map(|&at| view.slots[at].shown != Shown::Hidden).collect();
        assert_eq!(shown, [true, false, false], "one question, said once");
    })
    .unwrap();
}

#[gpui_kit::test]
fn what_a_conversation_that_begins_again_leaves_behind_in_the_window_is_let_go_of(cx: &mut TestAppContext) {
    let said = vec![
        Event::User { text: "one".into(), queued: false, files: Vec::new() },
        Event::Said { text: "two".into(), fresh: true },
        Event::User { text: "three".into(), queued: false, files: Vec::new() },
    ];
    let (_guard, handle, terminal, view) = chat_window(cx, true, said);
    cx.update_window(handle, |_, _, cx| {
        view.update(cx, |view, cx| {
            for ix in 0..3 {
                view.strips.borrow_mut().insert(ix, cx.focus_handle());
            }
            view.copied = Some((2, Instant::now()));
        });
        // The program begins again, with one message.
        let again = [
            Event::Reset,
            Event::Hello { who: "Claude".into(), cwd: "/w".into(), ready: true, session: Some("s2".into()) },
            Event::User { text: "fresh".into(), queued: false, files: Vec::new() },
        ];
        terminal.update(cx, |terminal, cx| terminal.hears(&again, cx));
        view.update(cx, |view, cx| {
            view.sync(cx);
            assert!(view.strips.borrow().is_empty(), "the focus handles of messages that are gone are let go of");
            assert!(view.copied.is_none(), "and a tick of Copied is not left for the message that has that place now");
        });
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_message_too_long_for_the_program_to_take_stays_in_the_field_and_the_chat_says_so(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    // More than half of what the program takes as one command, as words.
    let long = "word ".repeat(40_000);
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.composer.update(cx, |input, cx| input.set_value(long.clone(), window, cx));
            view.send(window, cx);
            assert_eq!(view.draft(cx), long, "what is refused is not taken out of the field");
            assert!(view.recall.said.is_empty());
        });
        let said = notes(&terminal, cx);
        assert!(said.len() == 1 && said[0].starts_with("not sent"), "{said:?}");
        // A message of a size that is taken goes.
        view.update(cx, |view, cx| {
            view.composer.update(cx, |input, cx| input.set_value("word ".repeat(10_000), window, cx));
            view.send(window, cx);
            assert_eq!(view.draft(cx), "");
        });
    })
    .unwrap();
}

#[gpui_kit::test]
fn composer_and_timeline_layout_holds_at_360_520_and_860_in_dark_and_light(cx: &mut TestAppContext) {
    let said = vec![
        Event::Settings { items: five_settings() },
        Event::Usage { used: 42_000, size: 100_000, cost: None },
        Event::User { text: "check the build and update the parser".into(), queued: false, files: Vec::new() },
        Event::Thought { text: "First I should inspect `src/main.rs` and run tests.".into() },
        Event::ToolBegan {
            id: "t1".into(),
            title: "Read src/main.rs".into(),
            kind: "read".into(),
            parent: None,
            agent: None,
            args: None,
        },
        Event::ToolEnded {
            id: "t1".into(),
            title: "Read src/main.rs".into(),
            ok: true,
            details: vec![Detail::File("src/main.rs".into()), Detail::Output("1\tfn main() {}\n".into())],
            stopped: false,
        },
        Event::ToolBegan {
            id: "t2".into(),
            title: "Run cargo check --locked".into(),
            kind: "execute".into(),
            parent: None,
            agent: None,
            args: None,
        },
        Event::ToolEnded {
            id: "t2".into(),
            title: "Run cargo check --locked".into(),
            ok: true,
            details: vec![Detail::Output("Finished release\n".into())],
            stopped: false,
        },
        // A long answer before the plan: the card of the plan is far below the start of the conversation, where this test stands, so the
        // plan is over the field (it stands in for its card only while the card is out of sight) as a chip of the row, beside the queued lines'.
        Event::Said { text: "A line of the answer, which goes on a little.\n\n".repeat(40), fresh: true },
        Event::Plan {
            steps: vec![
                Step { what: "Read src/main.rs".into(), status: StepStatus::Done },
                Step { what: "Verify parser output".into(), status: StepStatus::Doing },
            ],
        },
        Event::Said { text: "Everything compiled cleanly.".into(), fresh: true },
        Event::Working { doing: Some("verifying".into()), secs: 3 },
        Event::User { text: "and then run the unit tests".into(), queued: true, files: Vec::new() },
    ];
    // The line keeps its share for the pill, which is drawn where the line under the last row does not say the work (A933a): while the agent waits for its provider.
    let (_guard, handle, _terminal, view) = chat_window(cx, true, super::pill_goes::with_the_pill(said));
    // By appearance and width: how high the card is.
    let mut field_heights = std::collections::BTreeMap::new();
    for appearance in [Appearance::Dark, Appearance::Light] {
        for width in [360.0f32, 520.0, 860.0] {
            cx.update_window(handle, |_, window, cx| {
                window.resize(gpui_kit::size(px(width), px(760.0)));
                window.bounds_changed(cx);
                view.update(cx, |view, cx| {
                    view.set_theme(Theme::new(appearance), cx);
                    // Open the run of work at index 1 so the timeline items inside it are laid out. While a turn is at work the end of the
                    // list rests above the card with room under it, which takes the start of this short conversation out of sight at the
                    // narrow widths: the test is of what the rows measure, so it stands at the beginning.
                    view.folds.insert(1, true);
                    view.list.update(cx, |list, cx| list.scroll_to_item(0, cx));
                    cx.notify();
                });
                window.render_frame(cx);
                crate::probe::forget();
                window.render_frame(cx);
                let boxes: std::collections::BTreeMap<String, (f32, f32, f32, f32)> = crate::probe::all()
                    .lines()
                    .filter_map(|line| {
                        let (name, rest) = line.split_once(": ")?;
                        let mut nums = rest.split_whitespace().filter_map(|n| n.parse::<f32>().ok());
                        Some((name.to_string(), (nums.next()?, nums.next()?, nums.next()?, nums.next()?)))
                    })
                    .collect();
                let chat_box = boxes.get("chat").expect("chat pane bounds");
                let field_box = boxes.get("chat-field").expect("chat-field bounds");
                let (field_left, field_top, field_w, field_h) = *field_box;
                let field_right = field_left + field_w;
                assert!(field_w <= COLUMN + 1.0, "composer width {field_w} exceeds COLUMN at {width}px");
                if width >= 860.0 {
                    assert!((field_w - COLUMN).abs() <= 2.0, "composer width {field_w} should equal COLUMN at {width}px");
                }
                // What stands over `chat-field` is ONE row of chips (build125: the plan and the queued lines are two of them, and their cards are not
                // drawn while they are shut): the row has the card's left edge and its width, and (fix206, the owner's way A) it is ONE line on the card's
                // top edge, centred on it, with no air of its own. (A queued line's end is read in `edit_and_revert`, where the card of the queue is open.) Mended to the new
                // fact (build326, his A948e of 2026-11-17): the line is ONE strip that stands ON the card's top edge, so its bottom is the card's top.
                let when = format!("at {width}px, {appearance:?}");
                as_wide_as_the_card(&boxes, "chat-foot-row", &when);
                // The line keeps 8 points at each end (12 before A1013c) and 116 of its width for the working line. Mended to the new fact (A1013c): a chip is 8 points and its words at 7.2 a
                // letter and 8 (it was 12 and 6.6 and 12) and the strip has 16 points more for them, so at 360 points the plan AND the queue stand in the row and what follows them
                // is behind `+N` (the queue was behind it there, with the chip after it, and came into the row at 520).
                assert!(boxes.contains_key("chat-foot-chip-plan"), "the plan is in the row {when}: {boxes:?}");
                assert!(boxes.contains_key("chat-foot-chip-queue"), "the queue is in the row {when}: {boxes:?}");
                if width < 520.0 {
                    assert!(boxes.contains_key("chat-foot-chip-more"), "what does not fit is behind `+N` {when}: {boxes:?}");
                }
                for shut in ["plan-strip", "chat-queued-strip", "chat-foot-card"] {
                    assert!(!boxes.contains_key(shut), "{shut} is not drawn while its card is shut {when}");
                }
                let row = boxes["chat-foot-row"];
                assert!((row.1 + row.3 - field_box.1).abs() < 0.5, "the strip stands on the card's top edge, its bottom is the card's top {when}: {boxes:?}");
                // The empty card is a line of text over a row of controls, as `field.rs` counts them: the controls do not wrap in a narrow
                // pane, what does not fit is behind the overflow. What is suggested or attached stands above the text, inside the card; it
                // is whatever room lies between the top and the text.
                // (Mended for the foot row, A868 to A874: the card's row is the `+`, the voice and the send or the stop, and the rest of the bar is a row of its own under the card.)
                // (Mended with build305, the owner's A910, way C: the model's chip is one of the card's controls, between the `+` and the voice.)
                let card_names: Vec<&String> = bar_names(&boxes).into_iter().filter(|name| in_the_card(name.as_str())).collect();
                let bar_rows = rows_of(&boxes, &card_names);
                assert_eq!(bar_rows, 1, "the card's controls are one row at {width}px, {appearance:?}: {card_names:?}");
                let foot_names: Vec<&String> = bar_names(&boxes).into_iter().filter(|name| !card_names.contains(name)).collect();
                assert_eq!(rows_of(&boxes, &foot_names), 1, "and the foot row is one row at {width}px, {appearance:?}: {foot_names:?}");
                // Where the text and the controls fit side by side (the ring and the chip of the access are short, so a pane of 860 points has room for them) the card is the one row
                // of 40 and the text is centred in it, where the stacked card begins it too (8 under the card's top; it was 2 points over where the stacked card began it); otherwise it is the stacked card.
                let one_row = (field_h - field::ONE_ROW).abs() <= 0.5;
                let above_text = boxes["chat-input"].1 - field_top - field::TOP;
                assert!(above_text >= -0.5 || one_row, "the text starts under the top of the card at {width}px: {above_text}");
                let want = if one_row { field::ONE_ROW } else { field::height(field::REST_ROWS, bar_rows, field::LINE) + above_text };
                assert!(
                    (field_h - want).abs() <= 0.5,
                    "the card is {field_h} high with {bar_rows} rows of controls and {above_text} above the text at {width}px, {appearance:?}, and should be {want}"
                );
                field_heights.insert((format!("{appearance:?}"), width as u32), field_h);
                // Composer controls stay horizontally inside `chat-field` and do not overlap each other: with five settings, the ring and
                // the working agent's stop in a pane of 360, the model, the overflow and the stop are what there is room for at least.
                let composer_names: Vec<String> = assert_the_bar(&boxes, &when);
                for must in ["chat-setting-model", "chat-stop"] {
                    assert!(composer_names.iter().any(|name| name == must), "{must} is in the bar at {width}px, {appearance:?}: {composer_names:?}");
                }
                // Mended with build305 (the owner's A910, way C): the model is in the card, so the foot line has four controls to keep (the access, the ring and the two other settings) and a
                // pane of 520 points has room for all of them (the overflow stood there with the model's chip in the row); a pane of 360 still has the approval behind it.
                if width <= 360.0 {
                    assert!(composer_names.iter().any(|name| name == "chat-more"), "the foot line has no room for all four settings at {width}px, {appearance:?}: {composer_names:?}");
                }
                // The foot line keeps the access, the ring and the two other settings; the overflow is there where one is behind it.
                let kept = foot_names.iter().filter(|name| matches!(name.as_str(), "chat-setting-mode" | "chat-usage" | "chat-setting-sandbox" | "chat-setting-approval")).count();
                assert_eq!(composer_names.iter().any(|name| name == "chat-more"), kept < 4, "the overflow is there where something is behind it: {composer_names:?}");
                for (i, name) in composer_names.iter().enumerate() {
                    let b = boxes[name];
                    let (left, right) = (b.0, b.0 + b.2);
                    assert!(
                        left >= field_left - 1.0 && right <= field_right + 1.0,
                        "{name} [{left}..{right}] sticks out of chat-field [{field_left}..{field_right}] at {width}px"
                    );
                    for other in &composer_names[i + 1..] {
                        let o = boxes[other];
                        let dx = (b.0 + b.2).min(o.0 + o.2) - b.0.max(o.0);
                        let dy = (b.1 + b.3).min(o.1 + o.3) - b.1.max(o.1);
                        assert!(dx <= 1.0 || dy <= 1.0, "{name} and {other} overlap by {dx}x{dy} at {width}px");
                    }
                }
                // Timeline items inside the open run stand where the fold row stands, with no indent, and stay inside `chat`.
                // MENDED to the new fact (b2486): they were 16pt in from the fold row, the place of the picture of the kind of each; the rows of a group have no picture and no inset now,
                // so the line of each begins where the line of the fold row does, and the words of both where the words of the prose do.
                let fold_box = boxes.get("chat-fold-1").expect("chat-fold-1 bounds");
                let thought_box = boxes.get("chat-thought-1").expect("chat-thought-1 bounds");
                let tool_box = boxes.get("chat-tool-2").expect("chat-tool-2 bounds");
                assert!(
                    (thought_box.0 - fold_box.0).abs() <= 1.0,
                    "thought inside run stands where the fold row stands, with no indent"
                );
                assert!(
                    (tool_box.0 - fold_box.0).abs() <= 1.0,
                    "tool inside run stands where the fold row stands, with no indent"
                );
                assert!(
                    tool_box.0 + tool_box.2 <= chat_box.0 + chat_box.2 + 1.0,
                    "tool row stays inside chat pane at {width}px"
                );
            })
            .unwrap();
        }
    }
    // The five settings do not make the card taller in a narrow pane than in a wide one by more than a row of controls (they make it no
    // taller at all: what does not fit is behind the overflow, and the card has the one row of controls that it was given, asserted above).
    for appearance in ["Dark", "Light"] {
        let at = |width: u32| field_heights[&(appearance.to_string(), width)];
        // Where the text and the controls fit side by side the card is the one row (860 points has the room for it here), and a narrow pane has the stacked card, which is that row and
        // a row of controls under it: no taller than that, and as high as the wide pane's where the wide pane has the stacked card too.
        let wide_is_the_row = (at(860) - field::ONE_ROW).abs() <= 0.5;
        for width in [360, 520] {
            assert!(at(width) <= at(860) + slots::HEIGHT + field::GAP + 0.5, "{appearance}: the card at {width}px is {} high, and {} at 860", at(width), at(860));
            assert!(wide_is_the_row || (at(width) - at(860)).abs() <= 0.5, "{appearance}: the card is as high at {width}px as at 860: {} and {}", at(width), at(860));
        }
    }
}

/// The five settings of the layout test, as a session lists them: words long enough that a narrow pane has to wrap the chips.
pub(super) fn five_settings() -> Vec<chat::Setting> {
    vec![
        // Mended for build224 (A3): the Thread is Claude's, whose own start is `auto` and is not told by the bar; the id is a mode that a person picked (`balanced`).
        setting("mode", "Mode", "mode", "balanced", "Auto (balanced)"),
        setting("model", "Model", "model", "opus", "Claude 4.5 Opus (extended)"),
        setting("effort", "Effort", "thought_level", "high", "High effort"),
        setting("sandbox", "Sandbox", "other", "ws", "workspace-write"),
        setting("approval", "Approval", "other", "ask", "on-request"),
    ]
}

/// `rows` short lines, each of which is one row of the field.
pub(super) fn written(rows: usize) -> String {
    (1..=rows).map(|n| format!("line {n}")).collect::<Vec<_>>().join("\n")
}

/// The boxes the window draws with `text` in the field. The field takes its height from what is written when the text is laid out, a
/// frame after it was set: the window is drawn twice before the boxes are forgotten, and once after.
pub(super) fn drawn_with(view: &Entity<ChatView>, text: &str, window: &mut Window, cx: &mut App) -> std::collections::BTreeMap<String, (f32, f32, f32, f32)> {
    view.update(cx, |view, cx| {
        view.composer.update(cx, |input, cx| input.set_value(text, window, cx));
        // Mended to the new fact (the owner's A959, P2): the field's own flag of being empty, as its change would set it, decides whether the round button in Send's place is the
        // microphone or the arrow, so a test that writes words says so (`set_value` makes no change that the view hears).
        view.empty = text.trim().is_empty();
    });
    // The card goes from the one row to the stacked card over a glide (`field_row`): the clock goes past it before the boxes are read.
    super::field_glide::settle(window, cx);
    crate::probe::forget();
    window.render_frame(cx);
    boxes_drawn()
}

/// Whether two boxes (x, y, width, height) are the same one, to a hundredth of a point.
pub(super) fn same_box(a: (f32, f32, f32, f32), b: (f32, f32, f32, f32)) -> bool {
    (a.0 - b.0).abs() <= 0.01 && (a.1 - b.1).abs() <= 0.01 && (a.2 - b.2).abs() <= 0.01 && (a.3 - b.3).abs() <= 0.01
}

#[gpui_kit::test]
fn the_field_is_one_line_over_its_controls_when_empty_and_grows_a_line_for_each_row_written_up_to_seventeen(cx: &mut TestAppContext) {
    // The three chips that a session of Claude Code has, with the attach, the voice and the send: one row of controls in a pane of 860.
    let items = vec![
        setting("mode", "Mode", "mode", "default", "Default"),
        setting("model", "Model", "model", "sonnet", "Claude Sonnet"),
        setting("effort", "Effort", "thought_level", "default", "Default"),
    ];
    // Mended with the new room (build10_new_thread): this pin is about the field at the foot of a Thread that has something in it, where it
    // grows upwards. A Thread with nothing in it has the field in the middle, and grows it round the middle (`window_tests/new_room.rs`).
    let said = vec![
        Event::User { text: "hello".into(), queued: false, files: Vec::new() },
        Event::Said { text: "Done.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
        Event::Settings { items },
        Event::Usage { used: 42_000, size: 100_000, cost: None },
    ];
    let (_guard, handle, _terminal, view) = chat_window(cx, true, said);
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        window.bounds_changed(cx);
        let mut seen = Vec::new();
        // Mended to the new fact (the most rows of the field are seventeen in a pane that holds them, `field::most_rows`; they were ten): the rows that were 10 and 14 are 17 and 20, so that
        // the card is read at the last row that grows it and at one that does not.
        for rows in [0usize, 1, 5, 10, 17, 20] {
            let boxes = drawn_with(&view, &written(rows), window, cx);
            let field = boxes["chat-field"];
            // (Mended for the foot row, A868 to A874: the card's controls are the `+`, the voice and the send; the rest of the bar stands under the card.)
            let bar: Vec<&String> = bar_names(&boxes).into_iter().filter(|name| matches!(name.as_str(), "chat-attach" | "chat-voice" | "chat-send" | "chat-stop")).collect();
            let control_rows = rows_of(&boxes, &bar);
            assert_eq!(control_rows, 1, "the card's controls are one row in a pane of 860 points: {bar:?}");
            // Empty and with one line the card is the row of 40 (three chips here, the ring is not there at 42 per cent, and 860 points leave the text its
            // room); from two lines it is the stacked card, a line of text over a row of controls and a line for each row more.
            let want = if rows <= field::REST_ROWS { field::ONE_ROW } else { field::height(rows, control_rows, field::LINE) };
            assert!((field.3 - want).abs() <= 0.5, "{rows} rows are written: the card is {} high and should be {want}", field.3);
            let (input, transcript) = (boxes["chat-input"], boxes["chat-transcript"]);
            let shown = rows.clamp(field::REST_ROWS, field::MAX_ROWS) as f32 * field::LINE;
            assert!((input.3 - shown).abs() <= 0.5, "the text is {} high for {rows} rows of {}: the kit leaves nothing above or under it", input.3, field::LINE);
            seen.push((rows, field, transcript));
        }
        let height_of = |rows: usize| seen.iter().find(|(at, ..)| *at == rows).map(|(_, field, _)| field.3).unwrap();
        // Cursor's own line (the prose's 14 on 1.6, 22.4) and a point to spare: the limits were 76.5 and 154.5 for the line of 19.5 they were
        // written for, and read from the line now so that a new size of the prose moves them (`build14_thread_type`).
        let cursor_line = crate::chat_ui::PROSE * crate::chat_ui::PROSE_LINE;
        let (one, five) = (field::height(field::REST_ROWS, 1, cursor_line) + 1.0, field::height(5, 1, cursor_line) + 1.0);
        assert!(height_of(0) <= one && height_of(1) <= one, "an empty field is a line over its controls, not {} high", height_of(0));
        assert!(height_of(5) <= five, "five rows written make a card of {}", height_of(5));
        assert!((height_of(20) - height_of(17)).abs() <= 0.5, "past seventeen rows the text scrolls and the card stays {}, not {}", height_of(17), height_of(20));
        assert!(height_of(17) > height_of(10) + 0.5, "ten rows are not the most: the card of seventeen is {} and of ten {}", height_of(17), height_of(10));
        // The card stays on the foot of the pane and grows upwards, and the transcript above it gives up what the card takes.
        let (_, base_field, base_transcript) = seen[0];
        for (rows, field, transcript) in &seen {
            assert!(((field.1 + field.3) - (base_field.1 + base_field.3)).abs() <= 0.5, "the foot of the card moved with {rows} rows: {field:?} against {base_field:?}");
            assert!(((transcript.3 + field.3) - (base_transcript.3 + base_field.3)).abs() <= 1.0, "the transcript does not give up what the card takes with {rows} rows: {transcript:?}");
        }
    })
    .unwrap();
}
