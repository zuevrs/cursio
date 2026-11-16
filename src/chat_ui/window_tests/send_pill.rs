//! The send button names the action (`build307_send_button_names_action`, his A900c; the study research105c, F35, as MonoCode's `send_morph`).
//!
//! At rest the button is the round arrow of 28 points, and the Stop that a turn at work has while nothing is written is round too. While a turn is at work and a message is written the
//! button grows over about a third of a second into a capsule that says the word of the way the message goes: `Queue`, and `Steer` while Command is held and the agent takes a message into
//! a turn. The capsule is as high as the other controls of the row and its word stands on their axis; the mic and the model's chip move aside for it by themselves and the words of the
//! field keep what they had. A pane that cannot spare the room keeps the button round. Read by the boxes that the window names (no pictures: the golden check draws those on the mini); the
//! word is known by `chat-send-word` and, for the one it says, `chat-send-word-queue` or `chat-send-word-steer`.

use super::composer_and_bar::{assert_the_bar, boxes_drawn};
use super::field_glide::{frames, settle};
use super::*;
use crate::chat_options::fixtures;
use crate::widgets;
use gpui_kit::{Capslock, Modifiers, ModifiersChangedEvent, PlatformInput};
use std::time::Duration;

type Boxes = std::collections::BTreeMap<String, (f32, f32, f32, f32)>;

/// An agent with its model's chip, and a turn that is done: nothing is at work yet. `steers` says whether it takes a message into a turn at work.
fn thread(steers: bool) -> Vec<Event> {
    let mut said = vec![Event::Hello { who: "Claude".into(), cwd: "~".into(), ready: true, session: Some("s1".into()) }, Event::Settings { items: fixtures::learned(&fixtures::claude_code()) }];
    if steers {
        said.push(Event::TakesInTurn { can: true });
    }
    said.extend([
        Event::User { text: "hello".into(), queued: false, files: Vec::new() },
        Event::Said { text: "Done.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
    ]);
    said
}

/// A turn begins and is at work.
fn start_turn(terminal: &Entity<Terminal>, cx: &mut App) {
    terminal.update(cx, |terminal, cx| terminal.hears(&[Event::User { text: "go on".into(), queued: false, files: Vec::new() }, Event::Working { doing: Some("thinking".into()), secs: 0 }], cx));
}

/// The turn ends.
fn end_turn(terminal: &Entity<Terminal>, cx: &mut App) {
    terminal.update(cx, |terminal, cx| terminal.hears(&[Event::Said { text: "Done.".into(), fresh: true }, Event::Done { how: How::Fine, words: "done".into(), secs: 1 }], cx));
}

/// The window `width` wide and 700 high, drawn until it settles (the bar is measured one frame after the card).
fn drawn_in(window: &mut Window, cx: &mut App, width: f32) {
    window.resize(gpui_kit::size(px(width), px(700.0)));
    window.bounds_changed(cx);
    for _ in 0..4 {
        window.render_frame(cx);
    }
    settle(window, cx);
}

/// `text` in the field, the keyboard in it (a message is told by its field, and Command and Return is the field's), and the field's own flag of being empty set as its change would set it.
fn write(view: &Entity<ChatView>, text: &str, window: &mut Window, cx: &mut App) {
    view.update(cx, |view, cx| {
        view.composer.update(cx, |input, cx| {
            input.set_value(text, window, cx);
            input.focus(window, cx);
        });
        view.empty = text.trim().is_empty();
    });
}

/// The boxes of the window once `text` is written and everything has settled.
fn written(view: &Entity<ChatView>, text: &str, window: &mut Window, cx: &mut App) -> Boxes {
    write(view, text, window, cx);
    settled(window, cx)
}

/// The boxes of the window after the clock has gone past anything that was moving.
fn settled(window: &mut Window, cx: &mut App) -> Boxes {
    settle(window, cx);
    crate::probe::forget();
    window.render_frame(cx);
    boxes_drawn()
}

/// The keyboard's modifiers become Command, or nothing, as the system says it.
fn command(held: bool, window: &mut Window, cx: &mut App) {
    let modifiers = if held { Modifiers { platform: true, ..Modifiers::none() } } else { Modifiers::none() };
    window.dispatch_event(PlatformInput::ModifiersChanged(ModifiersChangedEvent { modifiers, capslock: Capslock::default() }), cx);
}

/// The middle of the control `name` as it was laid out (the boxes are whole points, and a quarter of a point cannot be read from them).
fn raw_middle(boxes: &Boxes, name: &str) -> f32 {
    crate::probe::centre(name).map_or_else(|| boxes[name].1 + boxes[name].3 / 2.0, |(_, y)| y)
}

/// Which word the button says, by the box that is drawn for it: none when it is round.
fn word_of(boxes: &Boxes) -> Option<&'static str> {
    ["queue", "steer"].into_iter().find(|word| boxes.contains_key(&format!("chat-send-word-{word}")))
}

/// The control `name` is the round one: as wide as high, `slots::HEIGHT`, and there is no word on the button.
fn assert_round(boxes: &Boxes, name: &str, when: &str) {
    let at = *boxes.get(name).unwrap_or_else(|| panic!("{name} is drawn {when}: {boxes:?}"));
    assert!((at.2 - slots::HEIGHT).abs() <= 0.5 && (at.3 - slots::HEIGHT).abs() <= 0.5, "{name} is the round button of {} {when}: {at:?}", slots::HEIGHT);
    assert!(word_of(boxes).is_none() && !boxes.contains_key("chat-send-word"), "the round button has no word {when}: {:?}", boxes.keys().filter(|key| key.starts_with("chat-send")).collect::<Vec<_>>());
}

#[gpui_kit::test]
fn the_button_is_round_at_rest_and_with_a_turn_at_work_and_nothing_written_and_a_capsule_with_its_word_when_a_message_is_written_to_a_turn_at_work(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, thread(true));
    cx.update_window(handle, |_, window, cx| {
        drawn_in(window, cx, 900.0);
        // No turn at work and a message written: Return sends, and the button is the round arrow it always was.
        assert_round(&written(&view, "and then fix it", window, cx), "chat-send", "with no turn at work and a message written");
        assert_round(&written(&view, "", window, cx), "chat-send", "with no turn at work and nothing written");
        // A turn at work and nothing written: the round Stop.
        start_turn(&terminal, cx);
        let stop = written(&view, "", window, cx);
        assert_round(&stop, "chat-stop", "with a turn at work and nothing written");
        assert!(!stop.contains_key("chat-send"), "the Stop is the one button there: {stop:?}");
        // A turn at work and a message written: the capsule, whose word is what Return does.
        let pill = written(&view, "and then fix it", window, cx);
        let send = *pill.get("chat-send").unwrap_or_else(|| panic!("the send is drawn: {pill:?}"));
        assert!(send.2 >= slots::HEIGHT + 20.0, "the button is a capsule with a word, much wider than the round {}: {send:?}", slots::HEIGHT);
        assert!((send.3 - slots::HEIGHT).abs() <= 0.5, "it is as high as the other controls of the row: {send:?}");
        assert_eq!(word_of(&pill), Some("queue"), "Return queues a message while a turn is at work, and the button says so");
        let word = *pill.get("chat-send-word").unwrap_or_else(|| panic!("the word has its box: {pill:?}"));
        assert!(word.0 >= send.0 - 0.5 && word.0 + word.2 <= send.0 + send.2 + 0.5, "the word is inside the capsule: {word:?} {send:?}");
        assert!(word.2 < send.2, "the capsule has room at both sides of its word: {word:?} {send:?}");
        // The word, the capsule and the `+` stand on ONE axis (build305): to a quarter of a point.
        let axis = raw_middle(&pill, "chat-attach");
        for name in ["chat-send", "chat-send-word", "chat-voice", "chat-setting-model"] {
            assert!((raw_middle(&pill, name) - axis).abs() <= 0.25, "{name} is {} points off the axis of the `+`: {:?}", raw_middle(&pill, name) - axis, pill[name]);
        }
        assert_the_bar(&pill, "with the capsule at 900 points");
        // The mic and the chip are not under the capsule, and the words of the field keep the room they are given.
        let (words, model, voice) = (pill["chat-input"], pill["chat-setting-model"], pill["chat-voice"]);
        assert!(model.0 + model.2 <= voice.0 + 0.5 && voice.0 + voice.2 + slots::GAP - 0.5 <= send.0, "the chip, the mic and the capsule are in a row with a gap: {model:?} {voice:?} {send:?}");
        assert!(words.2 >= field::TEXT_LEAST - 0.5, "the words keep {} points beside the capsule: {words:?}", field::TEXT_LEAST);
        // The turn ends with the message still written: the arrow is the round one again, which sends.
        end_turn(&terminal, cx);
        assert_round(&settled(window, cx), "chat-send", "when the turn ended and the message is still written");
    })
    .unwrap();
}

#[gpui_kit::test]
fn command_held_in_the_field_says_steer_where_the_agent_takes_a_message_into_a_turn_and_letting_go_says_queue(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, thread(true));
    cx.update_window(handle, |_, window, cx| {
        drawn_in(window, cx, 900.0);
        start_turn(&terminal, cx);
        assert_eq!(word_of(&written(&view, "and then fix it", window, cx)), Some("queue"), "Command is not held");
        let queued = boxes_drawn()["chat-send"];
        command(true, window, cx);
        let steered = settled(window, cx);
        assert_eq!(word_of(&steered), Some("steer"), "Command and Return steers here, and the button says so while Command is held");
        assert!((steered["chat-send"].3 - slots::HEIGHT).abs() <= 0.5, "the capsule stays as high as the row: {:?}", steered["chat-send"]);
        let axis = raw_middle(&steered, "chat-attach");
        assert!((raw_middle(&steered, "chat-send-word") - axis).abs() <= 0.25, "the new word is on the axis too: {:?}", steered["chat-send-word"]);
        assert_the_bar(&steered, "with Steer on the capsule");
        command(false, window, cx);
        let again = settled(window, cx);
        assert_eq!(word_of(&again), Some("queue"), "Command was let go of: Return queues, and the button says that again");
        assert!((again["chat-send"].2 - queued.2).abs() <= 0.5, "the capsule is the width it was: {:?} {queued:?}", again["chat-send"]);
        // Command held while the keyboard is not in the field does not steer anything: the button keeps saying what Return does.
        window.blur(cx);
        command(true, window, cx);
        assert_eq!(word_of(&settled(window, cx)), Some("queue"), "a Command that is held outside the field is no Command and Return of the field");
        command(false, window, cx);
        settled(window, cx);
    })
    .unwrap();
}

#[gpui_kit::test]
fn command_held_says_queue_still_where_the_agent_cannot_take_a_message_into_a_turn(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, thread(false));
    cx.update_window(handle, |_, window, cx| {
        drawn_in(window, cx, 900.0);
        start_turn(&terminal, cx);
        assert_eq!(word_of(&written(&view, "and then fix it", window, cx)), Some("queue"));
        command(true, window, cx);
        assert_eq!(word_of(&settled(window, cx)), Some("queue"), "this agent takes it only when its turn ends: Command and Return queues as Return does, and so does the button");
        command(false, window, cx);
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_capsule_is_where_the_row_can_spare_the_room_and_a_narrow_pane_keeps_the_button_round(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, thread(true));
    let mut seen = Vec::new();
    cx.update_window(handle, |_, window, cx| {
        start_turn(&terminal, cx);
        for width in [1200.0f32, 900.0, 640.0, 520.0, 420.0, 360.0, 300.0] {
            drawn_in(window, cx, width);
            let boxes = written(&view, "fix it", window, cx);
            let when = format!("at {width} points");
            let capsule = word_of(&boxes).is_some();
            let send = boxes["chat-send"];
            if capsule {
                assert!(send.2 >= slots::HEIGHT + 20.0, "the capsule is wider than round {when}: {send:?}");
                assert!(boxes["chat-input"].2 >= field::TEXT_LEAST - 0.5, "the words keep their {} points beside the capsule {when}: {:?}", field::TEXT_LEAST, boxes["chat-input"]);
            } else {
                assert_round(&boxes, "chat-send", &when);
            }
            assert_the_bar(&boxes, &when);
            let card = boxes["chat-field"];
            assert!((card.3 - field::ONE_ROW).abs() <= 0.5, "the card is still the row of {} {when}, the capsule or not: {card:?}", field::ONE_ROW);
            seen.push((width, capsule));
        }
    })
    .unwrap();
    println!("the capsule by the width of the pane: {seen:?}");
    assert_eq!(seen.first(), Some(&(1200.0, true)), "a wide pane has the capsule: {seen:?}");
    assert!(seen.iter().any(|&(width, capsule)| width == 640.0 && capsule), "a pane of 640 has the capsule: {seen:?}");
    assert_eq!(seen.last(), Some(&(300.0, false)), "a pane of 300 keeps the button round, as it keeps the chip to its mark: {seen:?}");
    assert!(seen.windows(2).all(|pair| pair[0].1 || !pair[1].1), "a narrower pane never has the capsule where a wider one has not: {seen:?}");
}

#[gpui_kit::test]
fn the_capsule_grows_over_the_glide_without_passing_its_end_and_the_mic_and_the_chip_move_aside_with_it(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = chat_window(cx, true, thread(true));
    cx.update_window(handle, |_, window, cx| {
        drawn_in(window, cx, 900.0);
        start_turn(&terminal, cx);
        assert_round(&written(&view, "", window, cx), "chat-stop", "with a turn at work and nothing written");
        // A message is written: the button goes from the round one to the capsule. Each frame is `ms` of the clock after the one before it.
        write(&view, "and then fix it", window, cx);
        let mut at = 0;
        let mut seen: Vec<(u64, f32, f32, f32)> = Vec::new();
        for time in [0u64, 16, 33, 66, 100, 150, 200, 300, 600, 900] {
            widgets::advance_clock(Duration::from_millis(time - at));
            at = time;
            crate::probe::forget();
            frames(&view, window, cx, 1);
            let boxes = boxes_drawn();
            let (send, voice, model) = (boxes["chat-send"], boxes["chat-voice"], boxes["chat-setting-model"]);
            assert!(model.0 + model.2 <= voice.0 + 0.5 && voice.0 + voice.2 <= send.0 + 0.5, "nothing lies over another at {time} ms: {model:?} {voice:?} {send:?}");
            seen.push((time, send.2, voice.0, model.0));
        }
        println!("the capsule's width, the mic's left and the chip's left by time: {seen:?}");
        let (first, last) = (seen[0], *seen.last().unwrap());
        assert!(first.1 <= slots::HEIGHT + 1.0, "the first frame is the round button, and the growth begins from there: {first:?}");
        assert!(last.1 >= slots::HEIGHT + 20.0, "the capsule is there at the end: {last:?}");
        assert!(seen.windows(2).all(|pair| pair[1].1 >= pair[0].1 - 0.01), "it only grows: {seen:?}");
        assert!(seen.iter().all(|step| step.1 <= last.1 + 0.5), "it never passes its end: {seen:?}");
        let middle = seen.iter().find(|step| step.0 == 100).unwrap();
        assert!(middle.1 > slots::HEIGHT + 2.0 && middle.1 < last.1 - 2.0, "it is on its way at 100 ms: {middle:?} of {last:?}");
        let done = seen.iter().find(|step| step.0 == 300).unwrap();
        assert!(done.1 >= last.1 - 1.0, "it is over within about a third of a second: {done:?} of {last:?}");
        assert!(seen.windows(2).all(|pair| pair[1].2 <= pair[0].2 + 0.01), "the mic moves aside as it grows and never back: {seen:?}");
        // And back: the turn ends and the capsule goes to the round arrow the same way.
        end_turn(&terminal, cx);
        let mut back: Vec<(u64, f32)> = Vec::new();
        let mut at = 0;
        for time in [0u64, 33, 100, 200, 300, 600] {
            widgets::advance_clock(Duration::from_millis(time - at));
            at = time;
            crate::probe::forget();
            frames(&view, window, cx, 1);
            back.push((time, boxes_drawn()["chat-send"].2));
        }
        println!("the capsule's width on the way back: {back:?}");
        assert!(back.windows(2).all(|pair| pair[1].1 <= pair[0].1 + 0.01), "it only shrinks: {back:?}");
        assert!((back.last().unwrap().1 - slots::HEIGHT).abs() <= 0.5, "it is the round arrow again: {back:?}");
    })
    .unwrap();
}

#[gpui_kit::test]
fn sending_the_message_hands_the_capsule_over_to_the_round_stop_without_a_jump_of_the_row(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = chat_window(cx, true, thread(true));
    cx.update_window(handle, |_, window, cx| {
        drawn_in(window, cx, 900.0);
        start_turn(&terminal, cx);
        let pill = written(&view, "and then fix it", window, cx);
        let (send, voice) = (pill["chat-send"], pill["chat-voice"]);
        assert!(word_of(&pill).is_some() && send.2 >= slots::HEIGHT + 20.0, "the capsule stands: {send:?}");
        // The message goes into the strip and the field is empty: the button is the Stop. It closes up over the glide, at the right edge, as the mic and the chip come after it.
        write(&view, "", window, cx);
        crate::probe::forget();
        frames(&view, window, cx, 1);
        let first = boxes_drawn();
        assert!(!first.contains_key("chat-send"), "the Stop has taken the button's place: {first:?}");
        let stop = first["chat-stop"];
        assert!(stop.2 >= slots::HEIGHT - 0.5 && stop.2 <= send.2 + 0.5, "the place it stands in is not wider than the capsule was: {stop:?} {send:?}");
        assert!((stop.0 + stop.2 - (send.0 + send.2)).abs() <= 0.5, "the right edge of the button stays where it was: {stop:?} {send:?}");
        assert!((first["chat-voice"].0 - voice.0).abs() <= slots::HEIGHT + 0.5, "the mic does not jump in the frame the message goes: {:?} {voice:?}", first["chat-voice"]);
        let rest = settled(window, cx);
        assert_round(&rest, "chat-stop", "when the glide is over");
        assert!(rest["chat-voice"].0 > voice.0, "the mic has moved right to close the place of the word: {:?} {voice:?}", rest["chat-voice"]);
        assert_the_bar(&rest, "with the round Stop after the capsule");
    })
    .unwrap();
}
