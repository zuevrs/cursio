//! The card of a side says what it is doing (`build245_side_ask_states`, his A720: «не понятно работает ли нет когда отправляешь сообщение»): its field is
//! the Thread's field in small with a round button at its end, the card answers at once when a question goes (the field says it waits, the arrow is the
//! square, the head's mark of the agent is there), the line under the question says what the side does until the answer's first word, the square ends the
//! question, and a second question that is typed meanwhile waits its turn and says so. No agent runs: the side is told by hand.

use super::super::edit_and_revert::click_named;
use super::*;
use std::time::Duration;

pub(super) const QUESTION: &str = "which file starts it?";

pub(super) fn press_named(cx: &mut TestAppContext, handle: AnyWindowHandle, name: &str) {
    cx.update_window(handle, |_, window, cx| click_named(window, cx, name)).expect("the window is open");
}

pub(super) fn names(boxes: &Boxes) -> Vec<&String> {
    boxes.keys().filter(|name| name.starts_with("chat-side") || name.starts_with("side-")).collect()
}

pub(super) fn says(cx: &mut TestAppContext, view: &Entity<ChatView>) -> &'static str {
    cx.update(|cx| view.read(cx).side_says(cx)).expect("the card is open")
}

/// A side that is up and has been drawn at `width` by `height`.
pub(super) fn up(cx: &mut TestAppContext, width: f32, height: f32) -> (WindowGuard, AnyWindowHandle, Entity<ChatView>, Rc<RefCell<Standing>>, Boxes) {
    let (guard, handle, _terminal, view, standing) = thread(cx, true);
    assert!(open(cx, handle, &view));
    side_hears(cx, &standing, hello("s2"));
    let boxes = drawn(cx, handle, &view, width, height);
    (guard, handle, view, standing, boxes)
}

/// What the side's program tells when it takes `question` and works on it.
pub(super) fn works(question: &str) -> Vec<Event> {
    vec![message(question), Event::Started, Event::Working { doing: None, secs: 0 }]
}

/// The question goes by Return, as a person sends it.
pub(super) fn ask(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, words: &str) {
    type_in_the_side(cx, handle, view, words);
    press(cx, handle, "enter");
}

#[gpui_kit::test]
fn the_field_of_the_side_is_the_threads_field_in_small_with_a_round_send_button_at_its_right_end(cx: &mut TestAppContext) {
    let (_guard, _handle, view, _standing, boxes) = up(cx, 860.0, 700.0);
    let field = boxes["chat-side-field"];
    let send = boxes.get("side-send").copied().unwrap_or_else(|| panic!("a send button: {:?}", names(&boxes)));
    assert!(!boxes.contains_key("side-stop") && !boxes.contains_key("chat-side-mark"), "nothing works at rest: {:?}", names(&boxes));
    // Mended to the new fact (the controls of the Thread's field are 24 and its one row 40; they were 28 and 44).
    assert!((send.2 - 24.0).abs() < 0.5 && (send.3 - 24.0).abs() < 0.5, "the button is the Thread's, 24 points round: {send:?}");
    // The box is the Thread's one row (40) with the card's padding under it, and the button stands 8 points from its right edge and its foot.
    assert!((field.3 - (40.0 + 12.0)).abs() < 1.0, "{field:?}");
    let (right, foot) = (field.0 + field.2 - 12.0, field.1 + field.3 - 12.0);
    assert!((right - 8.0 - (send.0 + send.2)).abs() < 1.0, "the button is at the right end: {send:?} in {field:?}");
    assert!((foot - 8.0 - (send.1 + send.3)).abs() < 1.0, "and is 8 points from the foot: {send:?} in {field:?}");
    assert_eq!(says(cx, &view), "Ask on the side", "the words of the field are what they were");
}

#[gpui_kit::test]
fn the_field_grows_with_its_lines_and_the_button_stays_at_its_foot(cx: &mut TestAppContext) {
    let (_guard, handle, view, _standing, one) = up(cx, 860.0, 700.0);
    type_in_the_side(cx, handle, &view, "one\ntwo\nthree");
    let three = drawn(cx, handle, &view, 860.0, 700.0);
    let (a, b) = (one["chat-side-field"], three["chat-side-field"]);
    assert!((b.3 - a.3 - 48.0).abs() < 2.5, "two more lines of 24 points: {a:?} then {b:?}");
    let send = three["side-send"];
    assert!((b.1 + b.3 - 12.0 - 8.0 - (send.1 + send.3)).abs() < 1.0, "the button stays at the foot of the box: {send:?} in {b:?}");
    assert!((send.2 - 24.0).abs() < 0.5, "and is not made smaller: {send:?}");
}

#[gpui_kit::test]
fn the_card_answers_the_moment_a_question_goes_and_says_what_the_side_does_until_the_answers_first_word(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, view, standing, _) = up(cx, 860.0, 700.0);
    forget_told();
    ask(cx, handle, &view, QUESTION);
    assert_eq!(said_so(), [Input::Say { text: QUESTION.into(), files: Vec::new() }], "the question went");
    // Nothing has been told by the program yet, and the card has already answered.
    let boxes = drawn(cx, handle, &view, 860.0, 700.0);
    assert_eq!(phase(cx, &view).map(|(word, _)| word), Some("ready"), "the program has said nothing");
    assert!(boxes.contains_key("side-stop") && !boxes.contains_key("side-send"), "the arrow is the square: {:?}", names(&boxes));
    // (The line that pinned the words of the field here, `Waiting for the answer…`, is deleted with them: b4647 made the line under the question the one place that says
    // what the side does, and the words of the field are those it has at rest. A word is no pin: rule 8.)
    assert_eq!(cx.update(|cx| view.read(cx).side_field(cx).expect("a field").read(cx).value().to_string()), "", "the field is empty");
    assert!(boxes.contains_key("chat-side-mark"), "the head says who works: {:?}", names(&boxes));
    // The program takes the question and works: the line under the question says so, in the Thread's own words, after the Thread's own wait.
    side_hears(cx, &standing, works(QUESTION));
    drawn(cx, handle, &view, 860.0, 700.0);
    crate::widgets::advance_clock(Duration::from_millis(400));
    let boxes = drawn(cx, handle, &view, 860.0, 700.0);
    let line = boxes.get("chat-side-live").copied().unwrap_or_else(|| panic!("the line that says what the side does: {:?}", names(&boxes)));
    // MENDED to the new fact (fix450, his A937c): the side's program has said nothing since the question, so the Thread's own words for that are `Planning next moves` (they were `Working`).
    assert!(boxes.keys().any(|name| name.starts_with("chat-side-live-says-planning-next-moves")), "it says `Planning next moves`: {:?}", names(&boxes));
    let (answer, card, field) = (boxes["chat-side-answer"], boxes["chat-side-card"], boxes["chat-side-field"]);
    assert!(line.1 >= answer.1 + answer.3 - 1.0, "it is under the question's row: {line:?} under {answer:?}");
    assert!(line.1 + line.3 <= field.1 + 0.5, "and over the field: {line:?} over {field:?}");
    assert!(line.0 >= card.0 && line.0 + line.2 <= card.0 + card.2 + 0.5, "and inside the card: {line:?} in {card:?}");
    // The answer's first word takes the line away; the square stays until the turn is over.
    side_hears(cx, &standing, vec![Event::Said { text: "src/main.rs starts it.".into(), fresh: true }]);
    let boxes = drawn(cx, handle, &view, 860.0, 700.0);
    assert!(!boxes.contains_key("chat-side-live"), "the answer is its own sign of life: {:?}", names(&boxes));
    assert!(boxes.contains_key("side-stop") && boxes.contains_key("chat-side-mark"), "and the card still works: {:?}", names(&boxes));
    // The turn is over: the arrow, the words of the field and no mark.
    side_hears(cx, &standing, vec![Event::Done { how: How::Fine, words: String::new(), secs: 3 }]);
    let boxes = drawn(cx, handle, &view, 860.0, 700.0);
    assert!(boxes.contains_key("side-send") && !boxes.contains_key("side-stop") && !boxes.contains_key("chat-side-mark"), "{:?}", names(&boxes));
    assert_eq!(says(cx, &view), "Ask on the side");
}

#[gpui_kit::test]
fn a_turn_that_was_over_between_two_looks_does_not_leave_the_card_waiting_for_an_answer(cx: &mut TestAppContext) {
    let (_guard, handle, view, standing, _) = up(cx, 860.0, 700.0);
    ask(cx, handle, &view, QUESTION);
    // The program asked, answered and ended before the card was told anything: it never saw the side work.
    side_hears(
        cx,
        &standing,
        vec![message(QUESTION), Event::Started, Event::Said { text: "src/main.rs".into(), fresh: true }, Event::Done { how: How::Fine, words: String::new(), secs: 1 }],
    );
    let boxes = drawn(cx, handle, &view, 860.0, 700.0);
    assert!(boxes.contains_key("side-send") && !boxes.contains_key("side-stop"), "{:?}", names(&boxes));
    assert_eq!(says(cx, &view), "Ask on the side");
}

#[gpui_kit::test]
fn the_square_ends_the_question_as_the_threads_does_and_is_quieter_from_the_press(cx: &mut TestAppContext) {
    let (_guard, handle, view, standing, _) = up(cx, 860.0, 700.0);
    ask(cx, handle, &view, QUESTION);
    side_hears(cx, &standing, works(QUESTION));
    let boxes = drawn(cx, handle, &view, 860.0, 700.0);
    assert!(boxes.contains_key("side-stop-mark") && !boxes.contains_key("side-stopping-mark"), "{:?}", names(&boxes));
    forget_told();
    press_named(cx, handle, "side-stop");
    assert_eq!(said_so(), [Input::Cancel], "the square asks the side's program to end the question, once");
    let boxes = drawn(cx, handle, &view, 860.0, 700.0);
    assert!(boxes.contains_key("side-stopping-mark") && !boxes.contains_key("side-stop-mark"), "from the press the square is the quieter one: {:?}", names(&boxes));
    // A second press sends nothing: a hand that presses again does not do what a second Escape does.
    forget_told();
    press_named(cx, handle, "side-stop");
    assert!(said_so().is_empty(), "{:?}", said_so());
    // The turn ends, stopped: the arrow is back, and the next question can be stopped as the first was.
    side_hears(cx, &standing, vec![Event::Done { how: How::Stopped, words: String::new(), secs: 2 }]);
    let boxes = drawn(cx, handle, &view, 860.0, 700.0);
    assert!(boxes.contains_key("side-send") && !boxes.contains_key("side-stop") && !boxes.contains_key("side-stopping-mark"), "{:?}", names(&boxes));
    ask(cx, handle, &view, "and the tests?");
    side_hears(cx, &standing, works("and the tests?"));
    drawn(cx, handle, &view, 860.0, 700.0);
    forget_told();
    press_named(cx, handle, "side-stop");
    assert_eq!(said_so(), [Input::Cancel], "the second question has a square that works");
}

#[gpui_kit::test]
fn control_and_c_ends_the_question_as_the_square_does(cx: &mut TestAppContext) {
    // Where Control and C is the copy the field takes the key before the card hears it, and the card has no other chord: nothing to press there.
    let Some(stop) = chords::stop_of_a_side() else {
        eprintln!("SKIPPED: Control and C is the copy here; the card of a side has no other chord that stops it");
        return;
    };
    let (_guard, handle, view, standing, _) = up(cx, 860.0, 700.0);
    ask(cx, handle, &view, QUESTION);
    side_hears(cx, &standing, works(QUESTION));
    drawn(cx, handle, &view, 860.0, 700.0);
    forget_told();
    // The press is made as the system's (`as_the_system`): where Control and C is the kit's copy the card hears it as the stop through the copy, which it asks of a window that reads its keys as a PC's.
    chords::as_the_system(|| press(cx, handle, stop));
    assert_eq!(said_so(), [Input::Cancel]);
    let boxes = drawn(cx, handle, &view, 860.0, 700.0);
    assert!(boxes.contains_key("side-stopping-mark"), "the key and the square are one door: {:?}", names(&boxes));
}

#[gpui_kit::test]
fn a_second_question_typed_while_one_is_on_its_way_waits_its_turn_and_the_field_says_so(cx: &mut TestAppContext) {
    let (_guard, handle, view, standing, _) = up(cx, 860.0, 700.0);
    ask(cx, handle, &view, QUESTION);
    side_hears(cx, &standing, works(QUESTION));
    type_in_the_side(cx, handle, &view, "and the tests?");
    let boxes = drawn(cx, handle, &view, 860.0, 700.0);
    assert!(boxes.contains_key("side-send") && !boxes.contains_key("side-stop"), "with words in it the field has the arrow, and the question will wait: {:?}", names(&boxes));
    forget_told();
    press(cx, handle, "enter");
    assert_eq!(said_so(), [Input::Say { text: "and the tests?".into(), files: Vec::new() }], "it goes, and the program holds it");
    side_hears(cx, &standing, vec![Event::User { text: "and the tests?".into(), queued: true, files: Vec::new() }]);
    let boxes = drawn(cx, handle, &view, 860.0, 700.0);
    assert_eq!(says(cx, &view), "Next question waits\u{2026}", "the field says that one waits its turn");
    assert!(boxes.contains_key("side-stop"), "and with nothing written the square is the way to end the one that runs: {:?}", names(&boxes));
    // The first turn ends and the waiting question has not begun: the card does not look idle in between.
    side_hears(cx, &standing, vec![Event::Done { how: How::Fine, words: String::new(), secs: 2 }]);
    let boxes = drawn(cx, handle, &view, 860.0, 700.0);
    assert!(boxes.contains_key("side-stop") && !boxes.contains_key("side-send"), "{:?}", names(&boxes));
}

#[gpui_kit::test]
fn the_button_and_the_field_stay_inside_the_card_and_inside_the_sheet(cx: &mut TestAppContext) {
    for (width, height) in [(860.0, 700.0), (400.0, 600.0), (300.0, 500.0)] {
        let (_guard, handle, view, standing, _) = up(cx, width, height);
        ask(cx, handle, &view, QUESTION);
        side_hears(cx, &standing, works(QUESTION));
        let boxes = drawn(cx, handle, &view, width, height);
        let card = boxes.get("chat-side-card").copied().unwrap_or_else(|| panic!("a card at {width}: {:?}", names(&boxes)));
        for name in ["side-stop", "chat-side-field", "chat-side-mark"] {
            let one = boxes.get(name).copied().unwrap_or_else(|| panic!("{name} at {width}: {:?}", names(&boxes)));
            assert!(one.0 >= card.0 - 0.5 && one.0 + one.2 <= card.0 + card.2 + 0.5, "{width}: {name} {one:?} is within the width of the card {card:?}");
            assert!(one.1 >= card.1 - 0.5 && one.1 + one.3 <= card.1 + card.3 + 0.5, "{width}: {name} {one:?} is within the height of the card {card:?}");
        }
        let (stop, close) = (boxes["side-stop"], boxes["chat-side-close"]);
        assert!((stop.2 - 24.0).abs() < 0.5, "{width}: the square keeps its size: {stop:?}");
        assert!(boxes["chat-side-mark"].0 + boxes["chat-side-mark"].2 <= close.0 + 0.5, "{width}: the mark stands beside the close button and not over it");
        // The Thread's own send button is not under the card, nor under the sheet that a pane under 480 points has in place of a card (`layout::SHEET_BELOW`:
        // the sheet used to cover the Thread's field, and its rule is the card's now).
        if let Some(thread) = boxes.get("chat-send").or_else(|| boxes.get("chat-stop")) {
            let over = thread.0 < card.0 + card.2 && thread.0 + thread.2 > card.0 && thread.1 < card.1 + card.3 && thread.1 + thread.3 > card.1;
            assert!(!over, "{width}: the card covers the Thread's own button {thread:?}: {card:?}");
        }
    }
}
#[gpui_kit::test]
fn before_the_first_question_the_head_keeps_its_two_lines_and_the_close_button_and_nothing_else_is_added(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view, _standing) = thread(cx, true);
    assert!(open(cx, handle, &view));
    let boxes = drawn(cx, handle, &view, 860.0, 700.0);
    assert_eq!(phase(cx, &view), Some(("starting", None)));
    let (card, title, uses, close, opening, field) =
        (boxes["chat-side-card"], boxes["chat-side-title"], boxes["chat-side-uses"], boxes["chat-side-close"], boxes["chat-side-starting"], boxes["chat-side-field"]);
    assert!(uses.1 >= title.1 && uses.1 + uses.3 <= title.1 + title.3 + 0.5, "the second line is in the head's own box: {uses:?} in {title:?}");
    assert!(close.0 + close.2 <= card.0 + card.2 + 0.5 && close.1 < title.1 + title.3, "the close button is at the right of the head: {close:?}");
    assert!(opening.1 >= title.1 + title.3 - 0.5 && opening.1 + opening.3 <= field.1 + 0.5, "the one row says that the side opens, between the head and the field: {opening:?}");
    // Nothing else is added: no mark of an agent that works, no hint, no example, no sign of a question.
    for name in ["chat-side-mark", "chat-side-note", "chat-side-live", "chat-side-no-answer", "chat-side-failed", "chat-side-answer", "side-stop"] {
        assert!(!boxes.contains_key(name), "{name} is not in a card that has not been asked anything: {:?}", names(&boxes));
    }
    assert!(!boxes.keys().any(|name| name.starts_with("chat-side-hint") || name.starts_with("chat-side-example")), "{:?}", names(&boxes));
}
#[gpui_kit::test]
fn the_answer_streams_into_its_row_under_its_thought_with_its_copy_button_after_it_and_the_working_line_goes_at_its_first_word(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, view, standing, _) = up(cx, 860.0, 700.0);
    ask(cx, handle, &view, QUESTION);
    side_hears(cx, &standing, works(QUESTION));
    side_hears(cx, &standing, vec![Event::Thought { text: "Looking at the entry point.".into() }]);
    drawn(cx, handle, &view, 860.0, 700.0);
    crate::widgets::advance_clock(Duration::from_millis(400));
    let boxes = drawn(cx, handle, &view, 860.0, 700.0);
    // MENDED to the new fact (b4647): a side that only thinks says it ONCE, in the line, and the row of the thought that is being thought is not drawn while the line stands (`one_statement`).
    assert!(!boxes.contains_key("chat-thought-1"), "the thought that is being thought has no row while the line says it: {:?}", names(&boxes));
    assert!(boxes.contains_key("chat-side-live"), "a side that only thinks has the line: {:?}", names(&boxes));
    // The first piece of the answer: its row, and no line.
    side_hears(cx, &standing, vec![Event::Said { text: "src/main".into(), fresh: true }]);
    let first = drawn(cx, handle, &view, 860.0, 700.0);
    assert!(first.contains_key("chat-said-2") && !first.contains_key("chat-side-live"), "{:?}", names(&first));
    assert!(first["chat-said-2"].1 >= first["chat-thought-1"].1 + first["chat-thought-1"].3 - 0.5, "the answer is under the thought");
    // The rest comes into the same row; there is no second one.
    side_hears(cx, &standing, vec![Event::Said { text: ".rs starts it, and `run` calls it.".into(), fresh: false }]);
    let more = drawn(cx, handle, &view, 860.0, 700.0);
    assert!(more.contains_key("chat-said-2") && !more.contains_key("chat-said-3"), "one row: {:?}", names(&more));
    assert!(more["chat-said-2"].3 >= first["chat-said-2"].3 - 0.5, "and it does not shrink as it is written");
    side_hears(cx, &standing, vec![Event::Done { how: How::Fine, words: String::new(), secs: 4 }]);
    let done = drawn(cx, handle, &view, 860.0, 700.0);
    let (copy, card, field) = (done.get("chat-copy-2").copied().unwrap_or_else(|| panic!("the copy button: {:?}", names(&done))), done["chat-side-card"], done["chat-side-field"]);
    // DELETED (rule 8, a gap of the window): the pin that the copy button stands below the box of the answer's text to the half point; the button begins 5 points inside the last line's box now, in the
    // leading under the glyphs. It is still held that the button is in the card and over the field.
    assert!(copy.1 + copy.3 <= field.1 + 0.5 && copy.0 >= card.0 && copy.0 + copy.2 <= card.0 + card.2 + 0.5, "inside the card, over the field: {copy:?} in {card:?}");
    assert!(!done.contains_key("chat-side-live") && done.contains_key("side-send"), "{:?}", names(&done));
}

#[gpui_kit::test]
fn the_card_with_an_answer_stays_inside_its_pane_from_300_to_1200_points(cx: &mut TestAppContext) {
    for (width, height) in [(300.0, 500.0), (410.0, 600.0), (700.0, 700.0), (1200.0, 800.0)] {
        let (_guard, handle, view, standing, _) = up(cx, width, height);
        ask(cx, handle, &view, QUESTION);
        side_hears(cx, &standing, works(QUESTION));
        side_hears(cx, &standing, vec![Event::Said { text: "src/main.rs starts it, and `run` calls it. ".repeat(12), fresh: true }]);
        let boxes = drawn(cx, handle, &view, width, height);
        let card = boxes.get("chat-side-card").copied().unwrap_or_else(|| panic!("a card at {width}: {:?}", names(&boxes)));
        assert!(card.0 >= -0.5 && card.0 + card.2 <= width + 0.5 && card.1 >= -0.5 && card.1 + card.3 <= height + 0.5, "{width}: the card {card:?} is inside the pane");
        for name in ["chat-side-answer", "chat-side-field", "side-stop"] {
            let one = boxes.get(name).copied().unwrap_or_else(|| panic!("{name} at {width}: {:?}", names(&boxes)));
            assert!(one.0 >= card.0 - 0.5 && one.0 + one.2 <= card.0 + card.2 + 0.5 && one.1 >= card.1 - 0.5 && one.1 + one.3 <= card.1 + card.3 + 0.5, "{width}: {name} {one:?} in {card:?}");
        }
        let (answer, field) = (boxes["chat-side-answer"], boxes["chat-side-field"]);
        assert!(answer.1 + answer.3 <= field.1 + 0.5, "{width}: the rows end where the field begins");
        // The Thread's own field and its send button stay in view under the card, however long the answer is: under the sheet of a narrow pane too, which is
        // held above them as a card is (`layout::sheet_foot`).
        // (The round button in Send's place is the microphone while nothing is written, the owner's A959, P2.)
        let send = boxes.get("chat-send").or_else(|| boxes.get("chat-voice")).or_else(|| boxes.get("chat-stop")).copied().unwrap_or_else(|| panic!("the Thread's send at {width}: {:?}", names(&boxes)));
        assert!(card.1 + card.3 <= send.1 + 0.5, "{width}: the card {card:?} ends above the Thread's own send button {send:?}");
    }
}

