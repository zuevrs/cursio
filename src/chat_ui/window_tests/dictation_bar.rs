//! The listening strip over a Thread's field (b3286, `dictation_bar.rs`) in a window of GPUI's test context: while dictation is on the Thread that has the keyboard shows a chart of the
//! microphone, the words so far and the three buttons that end the talk; while the last words are awaited it shows the Cancel and `Processing voice input…`; where there was no way to
//! listen it says so; and a press on each button is the command of the window that does what it says. No microphone is opened: the talk is the window's, and here it is pushed by hand.

use super::composer_axis::{drawn_in, his_thread};
use super::menus_and_slash::slash_window;
use super::mentions_and_drafts::click_on;
use super::*;
use crate::dictation::{Bar, Stage};
use crate::summon::Command;

fn listening(words: &str, levels: &[f32]) -> Bar {
    Bar { stage: Stage::Listening, words: words.into(), levels: levels.to_vec() }
}

fn show(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, bar: Option<Bar>) {
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.set_dictation(bar, cx))).unwrap();
}

#[gpui_kit::test]
fn while_dictation_is_on_the_strip_stands_over_the_card_with_the_chart_and_the_three_buttons_and_goes_with_it(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = slash_window(cx, his_thread());
    cx.update_window(handle, |_, window, cx| {
        let rest = drawn_in(window, cx, 900.0);
        assert!(!rest.contains_key("chat-dictation"), "no strip while nobody dictates: {:?}", names_with(&rest, "chat-dictation"));
    })
    .unwrap();
    show(cx, handle, &view, Some(listening("fix the login", &[0.1, 0.8, 0.4])));
    cx.update_window(handle, |_, window, cx| {
        let open = drawn_in(window, cx, 900.0);
        for name in ["chat-dictation", "chat-dictation-cancel", "chat-dictation-chart", "chat-dictation-words", "chat-dictation-stop", "chat-dictation-send"] {
            assert!(open.contains_key(name), "{name} is drawn: {:?}", names_with(&open, "chat-dictation"));
        }
        let (strip, field) = (open["chat-dictation"], open["chat-field"]);
        assert!(strip.1 + strip.3 <= field.1 + 0.5, "the strip stands over the card: {strip:?} {field:?}");
        assert!((strip.0 - field.0).abs() <= 0.5 && (strip.2 - field.2).abs() <= 0.5, "as wide as the card: {strip:?} {field:?}");
        // From the left: Cancel, the chart, the words, then Stop and Send at the right end.
        let at = |name: &str| open[name];
        assert!(at("chat-dictation-cancel").0 < at("chat-dictation-chart").0 && at("chat-dictation-chart").0 < at("chat-dictation-words").0, "{:?}", names_with(&open, "chat-dictation"));
        assert!(at("chat-dictation-words").0 < at("chat-dictation-stop").0 && at("chat-dictation-stop").0 < at("chat-dictation-send").0, "{:?}", names_with(&open, "chat-dictation"));
        // The chart is as wide with three levels as with thirty: the buttons beside it do not move as the talk goes on.
        let wide = at("chat-dictation-chart").2;
        view.update(cx, |view, cx| view.set_dictation(Some(listening("fix the login and", &[0.2; 30])), cx));
        let later = drawn_in(window, cx, 900.0);
        assert!((later["chat-dictation-chart"].2 - wide).abs() < 0.5, "{:?} {wide}", later["chat-dictation-chart"]);
        assert_eq!(later["chat-dictation-send"], open["chat-dictation-send"], "the buttons stand where they stood");
    })
    .unwrap();
    show(cx, handle, &view, None);
    cx.update_window(handle, |_, window, cx| {
        let gone = drawn_in(window, cx, 900.0);
        assert!(!gone.contains_key("chat-dictation") && !gone.contains_key("chat-dictation-send"), "{:?}", names_with(&gone, "chat-dictation"));
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_buttons_of_the_strip_are_the_commands_that_cancel_that_stop_and_that_send(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = slash_window(cx, his_thread());
    let (sender, mut asked) = futures::channel::mpsc::unbounded::<Command>();
    crate::summon::install(sender);
    show(cx, handle, &view, Some(listening("", &[])));
    cx.update_window(handle, |_, window, cx| {
        let open = drawn_in(window, cx, 900.0);
        assert!(open.contains_key("chat-dictation-words"), "the words stand there from the first moment: {:?}", names_with(&open, "chat-dictation"));
        click_on(window, cx, "chat-dictation-cancel");
        click_on(window, cx, "chat-dictation-stop");
        click_on(window, cx, "chat-dictation-send");
    })
    .unwrap();
    let said: Vec<Command> = std::iter::from_fn(|| asked.try_recv().ok()).collect();
    assert_eq!(said, [Command::DictateCancel, Command::Dictate, Command::DictateSend], "Cancel gives it up, Stop is a tap of the key, Send ends it and presses Return after its words");
}

#[gpui_kit::test]
fn while_the_last_words_are_awaited_the_strip_has_the_cancel_and_says_so_and_where_there_was_no_way_to_listen_it_says_why(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = slash_window(cx, his_thread());
    show(cx, handle, &view, Some(Bar { stage: Stage::Processing, words: "run the tests".into(), levels: Vec::new() }));
    cx.update_window(handle, |_, window, cx| {
        let waiting = drawn_in(window, cx, 900.0);
        assert!(waiting.contains_key("chat-dictation-cancel") && waiting.contains_key("chat-dictation-words"), "{:?}", names_with(&waiting, "chat-dictation"));
        for name in ["chat-dictation-chart", "chat-dictation-stop", "chat-dictation-send"] {
            assert!(!waiting.contains_key(name), "{name} is not drawn while the audio is over: {:?}", names_with(&waiting, "chat-dictation"));
        }
    })
    .unwrap();
    show(cx, handle, &view, Some(Bar { stage: Stage::Unavailable, words: "The microphone is off for Cursio".into(), levels: Vec::new() }));
    cx.update_window(handle, |_, window, cx| {
        let none = drawn_in(window, cx, 900.0);
        assert!(none.contains_key("chat-dictation-words") && none.contains_key("chat-dictation-cancel"), "{:?}", names_with(&none, "chat-dictation"));
        for name in ["chat-dictation-chart", "chat-dictation-stop", "chat-dictation-send"] {
            assert!(!none.contains_key(name), "{name} is not drawn where there is nothing to listen to: {:?}", names_with(&none, "chat-dictation"));
        }
    })
    .unwrap();
}
