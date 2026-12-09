//! The way out of a turn that failed is a card over the field (his A942, as Cursor and T3 Code have it): for the newest failed turn the card holds the buttons and says the failure
//! (its sentence, how long it ran, `more`), and the line of the turn has none of it while the card stands (b3988: the failure is said once), as the line of an older failure has no
//! button. The cross puts the card away until the next failure, and the line says the failure again; a message sent, and a press on the way out itself, take the card away too; what
//! the program said is three lines of it and `more`.

use super::*;
use crate::chat::{Event, How};

const BAD: &str = "it failed: Connection reset by peer [request_id: req_019abcdef01]";

type Boxes = std::collections::BTreeMap<String, (f32, f32, f32, f32)>;

fn failed(words: &str) -> Vec<Event> {
    vec![
        Event::User { text: "deploy to staging".into(), queued: false, files: Vec::new() },
        Event::Started,
        Event::Done { how: How::Failed, words: words.into(), secs: 192 },
    ]
}

/// The window at a width, drawn until it settles.
fn drawn(window: &mut Window, cx: &mut App, width: f32) -> Boxes {
    window.resize(gpui_kit::size(px(width), px(900.0)));
    window.bounds_changed(cx);
    frames_of(window, cx)
}

/// Whether the box `inner` lies within the box `outer`.
fn within(inner: (f32, f32, f32, f32), outer: (f32, f32, f32, f32)) -> bool {
    inner.0 >= outer.0 - 0.5 && inner.1 >= outer.1 - 0.5 && inner.0 + inner.2 <= outer.0 + outer.2 + 0.5 && inner.1 + inner.3 <= outer.1 + outer.3 + 0.5
}

/// The row of the failed turn's end, from the line that it keeps.
fn row_of(boxes: &Boxes) -> String {
    boxes.keys().find(|name| name.starts_with("chat-error-line-")).expect("the turn that failed keeps its line").trim_start_matches("chat-error-line-").to_string()
}

#[gpui_kit::test]
fn the_way_out_of_the_failed_last_turn_is_a_card_over_the_field_and_its_line_has_no_button(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, failed(BAD));
    cx.update_window(handle, |_, window, cx| {
        let wide = drawn(window, cx, 860.0);
        let at = row_of(&wide);
        let (card, line, field) = (wide["chat-error-card"], wide[&format!("chat-error-line-{at}")], wide["chat-field"]);
        for name in ["chat-retry", "chat-error-copy-request-id", "chat-error-card-dismiss"] {
            let one = *wide.get(name).unwrap_or_else(|| panic!("{name} is drawn: {:?}", wide.keys().collect::<Vec<_>>()));
            assert!(within(one, card), "{name} is in the card: {one:?} {card:?}");
            assert!(!within(one, line), "{name} is not on the line of the turn: {one:?} {line:?}");
        }
        // Mended to the new fact (b3988): the card says the failure, so the line keeps its place and says none of it (its sentence, how long the turn ran, `more`).
        for name in [format!("chat-error-says-{at}"), format!("chat-error-after-{at}"), format!("chat-error-more-{at}")] {
            assert!(!wide.contains_key(&name), "{name} is the card's while the card stands, not the line's: {:?}", wide.keys().filter(|name| name.starts_with("chat-error")).collect::<Vec<_>>());
        }
        assert!(card.1 + card.3 <= field.1 + 0.5, "the card stands over the field: {card:?} {field:?}");
        // `Copy request ID` is the quiet word at the left of the foot, the way out is at its right; the cross is at the right of the head and is a whole hit area.
        let (copy, retry, cross) = (wide["chat-error-copy-request-id"], wide["chat-retry"], wide["chat-error-card-dismiss"]);
        assert!(copy.0 < retry.0 && (copy.1 - retry.1).abs() < 12.0, "the id is at the left of the way out, in its row: {copy:?} {retry:?}");
        assert!(cross.0 > card.0 + card.2 / 2.0 && cross.1 < card.1 + 40.0, "the cross is at the right of the head: {cross:?} {card:?}");
        assert!(cross.2 >= 23.5 && cross.3 >= 23.5, "the cross is a hit area: {cross:?}");
        // The card follows the width of the pane, as the card of the queue does.
        let narrow = drawn(window, cx, 560.0);
        assert!(narrow["chat-error-card"].2 < card.2 - 50.0, "the card follows the pane: {:?} {card:?}", narrow["chat-error-card"]);
    })
    .unwrap();
}

/// How many places draw the sentence of the failure: the line of the turn (`chat-error-says-N`) and the card over the field, whose head is that sentence.
fn places_that_say_it(boxes: &Boxes) -> usize {
    boxes.keys().filter(|name| name.starts_with("chat-error-says-")).count() + usize::from(boxes.contains_key("chat-error-card"))
}

#[gpui_kit::test]
fn a_failed_turn_draws_its_sentence_once_in_the_card_while_it_stands_and_on_its_line_when_it_is_away(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, failed(BAD));
    cx.update_window(handle, |_, window, cx| {
        let up = drawn(window, cx, 860.0);
        assert_eq!(places_that_say_it(&up), 1, "the card says what the turn failed with and the line does not say it again: {:?}", up.keys().filter(|name| name.starts_with("chat-error")).collect::<Vec<_>>());
        assert!(up.contains_key("chat-error-card"), "it is the card that says it, as it has the way out");
        // The card is put away and the line takes the sentence back: it is the record of the turn that failed.
        click_on(window, cx, "chat-error-card-dismiss");
        let away = frames_of(window, cx);
        assert_eq!(places_that_say_it(&away), 1, "the card is away and the line says it: {:?}", away.keys().filter(|name| name.starts_with("chat-error")).collect::<Vec<_>>());
        assert!(!away.contains_key("chat-error-card"));
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_cross_puts_the_card_away_until_the_next_failure_and_a_message_takes_it_away(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, failed(BAD));
    cx.update_window(handle, |_, window, cx| {
        let first = drawn(window, cx, 860.0);
        assert!(first.contains_key("chat-error-card") && first.contains_key("chat-retry"), "the card is up: {:?}", first.keys().collect::<Vec<_>>());
        click_on(window, cx, "chat-error-card-dismiss");
        let away = frames_of(window, cx);
        assert!(!away.contains_key("chat-error-card") && !away.contains_key("chat-retry"), "the card is put away: {:?}", away.keys().collect::<Vec<_>>());
        assert!(away.keys().any(|name| name.starts_with("chat-error-line-")), "the line of the turn stays: {:?}", away.keys().collect::<Vec<_>>());
        // The next failure brings it back.
        let next = [
            Event::User { text: "try it the other way".into(), queued: false, files: Vec::new() },
            Event::Started,
            Event::Done { how: How::Failed, words: BAD.into(), secs: 5 },
        ];
        terminal.update(cx, |terminal, cx| terminal.hears(&next, cx));
        view.update(cx, |view, cx| view.sync(cx));
        let back = frames_of(window, cx);
        assert!(back.contains_key("chat-error-card") && within(back["chat-retry"], back["chat-error-card"]), "the next failure has its card: {:?}", back.keys().collect::<Vec<_>>());
        // A message sent takes it away.
        let sent = [Event::User { text: "never mind".into(), queued: false, files: Vec::new() }, Event::Started];
        terminal.update(cx, |terminal, cx| terminal.hears(&sent, cx));
        view.update(cx, |view, cx| view.sync(cx));
        let gone = frames_of(window, cx);
        assert!(!gone.contains_key("chat-error-card") && !gone.contains_key("chat-retry"), "the card goes with the message: {:?}", gone.keys().collect::<Vec<_>>());
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_press_on_the_way_out_says_the_question_once_and_takes_the_card_away(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, failed(BAD));
    cx.update_window(handle, |_, window, cx| {
        drawn(window, cx, 860.0);
        forget_told();
        click_on(window, cx, "chat-retry");
        let after = frames_of(window, cx);
        assert!(!after.contains_key("chat-error-card"), "the card goes with its press: {:?}", after.keys().collect::<Vec<_>>());
    })
    .unwrap();
    let says: Vec<chat::Input> = said_so().into_iter().filter(|input| matches!(input, chat::Input::Say { .. })).collect();
    assert!(matches!(says.as_slice(), [chat::Input::Say { text, files }] if text == "deploy to staging" && files.is_empty()), "Try again said the message once more: {says:?}");
}

#[gpui_kit::test]
fn what_the_program_said_is_three_lines_in_the_card_and_more_opens_the_rest(cx: &mut TestAppContext) {
    let long = format!("{BAD} {}", "detail ".repeat(60));
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, failed(&long));
    cx.update_window(handle, |_, window, cx| {
        let shut = drawn(window, cx, 860.0);
        let more = format!("chat-error-card-more-{}", row_of(&shut));
        assert!(shut.contains_key(&more), "a text that runs on has its more: {:?}", shut.keys().collect::<Vec<_>>());
        let card = shut["chat-error-card"];
        click_on(window, cx, &more);
        let open = frames_of(window, cx);
        assert!(open["chat-error-card"].3 > card.3 + 20.0, "more opens the rest of what the program said: {:?} {card:?}", open["chat-error-card"]);
        assert!(!open.keys().any(|name| name.starts_with("chat-error-details-")), "the line does not say it a second time while the card does");
        click_on(window, cx, &more);
        let again = frames_of(window, cx);
        assert!((again["chat-error-card"].3 - card.3).abs() < 0.5, "less shuts it again: {:?} {card:?}", again["chat-error-card"]);
    })
    .unwrap();
}

/// Three programs that the agent left running, oldest first.
fn three_left_running() -> Event {
    use crate::running::{Left, StopState};
    Event::Running { items: (1..=3).map(|at| Left { pid: 4100 + at, name: format!("sleep {}", 600 + at), folder: None, since: 1_700_000_000 + at as u64, tail: Vec::new(), stop: StopState::Running }).collect() }
}

#[gpui_kit::test]
fn the_card_of_programs_left_running_stays_while_the_card_of_a_failed_turn_stands_over_it(cx: &mut TestAppContext) {
    let mut said = failed(BAD);
    said.push(three_left_running());
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, said);
    cx.update_window(handle, |_, window, cx| {
        drawn(window, cx, 860.0);
        let wide = drawn(window, cx, 860.0);
        let (card, tray, row, field) = (wide["chat-error-card"], wide["chat-tray"], wide["chat-foot-row"], wide["chat-field"]);
        // The programs keep their card, with the row of each and its Stop, over the row of pills and under the card of the failure, which does not lie over any of it.
        assert!(wide.contains_key("chat-tray-row-0") && wide.contains_key("chat-tray-stop-0"), "the programs are still listed: {:?}", wide.keys().filter(|name| name.starts_with("chat-tray")).collect::<Vec<_>>());
        assert!(tray.1 + tray.3 <= row.1 + 0.5 && row.1 + row.3 <= field.1 + 0.5, "the programs stand over the row of pills: {tray:?} {row:?} {field:?}");
        assert!(card.1 + card.3 <= tray.1 - 4.0, "the way out stands over the programs and clear of them: {card:?} {tray:?}");
        // The same at a narrow pane, where the card of the failure is taller.
        let narrow = drawn(window, cx, 560.0);
        let (card, tray) = (narrow["chat-error-card"], narrow["chat-tray"]);
        assert!(card.1 + card.3 <= tray.1 - 4.0, "and at a narrow pane: {card:?} {tray:?}");
        // The cross puts the card away until the next failure and the programs stay where they were.
        click_on(window, cx, "chat-error-card-dismiss");
        let after = frames_of(window, cx);
        assert!(!after.contains_key("chat-error-card"), "the card is put away");
        assert!((after["chat-tray"].1 - tray.1).abs() < 0.5, "the programs do not move: {:?} {tray:?}", after["chat-tray"]);
    })
    .unwrap();
}

#[test]
fn what_the_program_said_has_its_more_only_where_it_runs_over_three_lines() {
    // One line, and three short lines, fit; a fourth does not.
    assert!(!details_need_more("one line", 300.0));
    assert!(!details_need_more("a\nb\nc", 300.0));
    assert!(details_need_more("a\nb\nc\nd", 300.0));
    // A line that is longer than the room wraps: ten rooms of letters are more than three lines, and half of one is not.
    assert!(details_need_more(&"x".repeat(2000), 300.0));
    assert!(!details_need_more(&"x".repeat(10), 300.0));
    // A card with no room at all still counts (a line is at least one letter wide) and never fails.
    assert!(details_need_more("abcd", 0.0));
    assert!(!details_need_more("", -5.0));
}
