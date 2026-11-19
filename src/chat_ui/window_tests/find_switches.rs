//! The Thread's find bar has the three switches of the kit it shares with the Terminal's (b2692): `Aa`, `ab` and `.*`, turned by a press and by Option with C, W
//! and R while the field has the keyboard, and the button that empties the field. Every width has them (b2675): beside the field where the bar has the room,
//! in a row of their own under it where it has not, so that no Thread keeps a find without them. What each switch makes of a text is pinned in
//! `find_kit::matcher_tests`, and what the Thread's find makes of its items in `chat_ui::find`.

use super::edit_and_revert::{Boxes, click_named, drawn_at};
use super::*;

/// A question with `parse` inside a longer word, and an answer with it as a word of its own, in capitals at its head.
fn parsers_and_parse() -> Vec<Event> {
    vec![
        Event::User { text: "parsers only".into(), queued: false, files: Vec::new() },
        Event::Said { text: "to Parse it".into(), fresh: true },
        Event::Done { how: crate::chat::How::Fine, words: "done".into(), secs: 1 },
    ]
}

/// How many items the find says, and what the bar says of them.
fn counted(view: &Entity<ChatView>, cx: &App) -> (usize, String) {
    let view = view.read(cx);
    (view.find.count(), view.find.label())
}

/// A key, and the frame that follows.
fn key(window: &mut Window, cx: &mut App, keys: &str) {
    window.press(keys, cx);
    window.render_frame(cx);
}

/// `text` typed into the field, and what the field then says taken up at once: the field tells the bar after the update that typed in it is over, which is after the
/// frame that this test draws in.
fn type_find(view: &Entity<ChatView>, window: &mut Window, cx: &mut App, text: &str) {
    view.update(cx, |view, cx| {
        view.find_type(text, window, cx);
        view.find_changed(cx);
    });
}

/// The field is emptied and `text` is typed: what is looked for is that and nothing else.
fn ask(view: &Entity<ChatView>, window: &mut Window, cx: &mut App, text: &str) {
    view.update(cx, |view, cx| view.find_field.update(cx, |field, cx| field.clear(window, cx)));
    type_find(view, window, cx, text);
}

fn at(boxes: &Boxes, name: &str) -> (f32, f32, f32, f32) {
    *boxes.get(name).unwrap_or_else(|| panic!("{name} is drawn: {:?}", boxes.keys().filter(|name| name.starts_with("chat-find")).collect::<Vec<_>>()))
}

/// Whether the box `inner` lies inside `outer`, to a point.
fn inside(inner: (f32, f32, f32, f32), outer: (f32, f32, f32, f32)) -> bool {
    inner.0 >= outer.0 - 1.0 && inner.1 >= outer.1 - 1.0 && inner.0 + inner.2 <= outer.0 + outer.2 + 1.0 && inner.1 + inner.3 <= outer.1 + outer.3 + 1.0
}

#[gpui_kit::test]
fn a_press_on_a_switch_or_option_with_its_letter_changes_what_the_find_counts_and_the_switches_stay_when_the_bar_is_shut(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, parsers_and_parse());
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| view.open_find(window, cx));
        type_find(&view, window, cx, "parse");
        window.render_frame(cx);
        assert_eq!(counted(&view, cx).0, 2, "as before the switches: the inside of a word counts, and a capital is a small letter");
        // A press on `ab`: only the answer has `parse` as a word of its own.
        click_named(window, cx, "chat-find-word");
        assert_eq!((counted(&view, cx).0, view.read(cx).find.item()), (1, Some(1)), "only the answer: {:?}", counted(&view, cx));
        // Option with C: capitals count as well, and `Parse` is not `parse`: nothing says it.
        key(window, cx, "alt-c");
        assert_eq!(counted(&view, cx), (0, "No matches".to_string()));
        // The same keys turn them off, one by one.
        key(window, cx, "alt-w");
        assert_eq!(counted(&view, cx).0, 1, "capitals count and the inside of a word does too: `parsers` has `parse`");
        key(window, cx, "alt-c");
        assert_eq!(counted(&view, cx).0, 2, "none is on: as it was");
        // The switches stay as they were set when the bar is shut and opened again, as the words do.
        key(window, cx, "alt-w");
        view.update(cx, |view, cx| view.close_find(window, cx));
        view.update(cx, |view, cx| view.open_find(window, cx));
        window.render_frame(cx);
        assert_eq!(counted(&view, cx).0, 1, "the bar that opens again looks for the words as the switches read them: {:?}", counted(&view, cx));
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_pattern_switch_reads_the_words_as_a_pattern_and_one_that_does_not_parse_says_so_where_the_count_stands(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, parsers_and_parse());
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| view.open_find(window, cx));
        ask(&view, window, cx, "pars.rs");
        assert_eq!(counted(&view, cx), (0, "No matches".to_string()), "as letters, `pars.rs` is nowhere");
        click_named(window, cx, "chat-find-regex");
        assert_eq!(counted(&view, cx), (1, "1 of 1".to_string()), "as a pattern it is `parsers`");
        ask(&view, window, cx, "(");
        let (count, said) = counted(&view, cx);
        assert_eq!((count, said.as_str()), (0, "Invalid pattern"), "a pattern that does not parse says so where the count stood");
        assert!(view.read(cx).find.nothing_found(), "and the count is drawn as one that found nothing");
        click_named(window, cx, "chat-find-regex");
        assert_eq!(counted(&view, cx), (0, "No matches".to_string()), "as a letter it is only a text that is not there");
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_empty_button_is_there_while_the_field_has_words_and_a_press_on_it_empties_the_field_and_leaves_the_keyboard_in_it(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, parsers_and_parse());
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| view.open_find(window, cx));
        let empty = drawn_at(window, cx, 900.0);
        assert!(!empty.contains_key("chat-find-empty"), "an empty field has nothing to empty: {:?}", empty.keys().filter(|name| name.starts_with("chat-find")).collect::<Vec<_>>());
        type_find(&view, window, cx, "parse");
        let typed = drawn_at(window, cx, 900.0);
        let (input, button, count) = (at(&typed, "chat-find-input"), at(&typed, "chat-find-empty"), at(&typed, "chat-find-count"));
        assert!(input.0 + input.2 <= button.0 + 0.5 && button.0 + button.2 <= count.0 + 0.5, "at the end of the field, before the count: {input:?} {button:?} {count:?}");
        click_named(window, cx, "chat-find-empty");
        assert_eq!(view.read(cx).find.query(), "", "a press on it empties the field");
        assert_eq!(view.read(cx).find_field.read(cx).text(), "");
        assert!(view.read(cx).find_field.read(cx).focus.is_focused(window), "the keyboard is in the field, to type on");
        assert!(!drawn_at(window, cx, 900.0).contains_key("chat-find-empty"), "and the button goes with the words");
        type_find(&view, window, cx, "only");
        assert_eq!(counted(&view, cx).0, 1, "what is typed next is the new words");
    })
    .unwrap();
}

#[gpui_kit::test]
fn every_width_has_the_three_switches_beside_the_field_where_the_bar_has_room_and_in_a_row_under_it_where_it_has_not(cx: &mut TestAppContext) {
    // b2675: the kit that was written first drew the Thread's switches only in a Wide pane, and a narrow Thread kept the find without them. The room that a bar
    // needs for the sign, the field, the count (the longest word it says is `Invalid pattern`), the three switches, the two arrows and the close is that of a Thread of
    // 480 points; under that the switches are a row under the field, and the bar is a row taller.
    const BESIDE_FROM: f32 = 480.0;
    let (_guard, handle, _terminal, view) = chat_window(cx, true, parsers_and_parse());
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| view.open_find(window, cx));
        type_find(&view, window, cx, "parse");
        for width in [226.0f32, 253.0, 300.0, 394.0, 479.0, 480.0, 520.0, 900.0] {
            let boxes = drawn_at(window, cx, width);
            let (bar, input) = (at(&boxes, "chat-find-bar"), at(&boxes, "chat-find-input"));
            let names = ["chat-find-case", "chat-find-word", "chat-find-regex"];
            let ones: Vec<_> = names.iter().map(|name| at(&boxes, name)).collect();
            for (name, one) in names.iter().zip(&ones) {
                assert!(inside(*one, bar), "{width}: {name} stands inside the bar: {one:?} {bar:?}");
            }
            assert!(ones[0].0 + ones[0].2 <= ones[1].0 + 0.5 && ones[1].0 + ones[1].2 <= ones[2].0 + 0.5, "{width}: in the order Aa, ab, .*: {ones:?}");
            assert!((ones[0].1 - ones[1].1).abs() <= 0.5 && (ones[1].1 - ones[2].1).abs() <= 0.5, "{width}: on one line: {ones:?}");
            assert!(input.2 >= 48.0, "{width}: the field has room to type in: {input:?}");
            // The button that empties the field is in the bar: at the end of the field where the bar is one row, and at the end of the row of the switches where it is two,
            // so that the field of a narrow bar keeps the room it had without it.
            let empty = at(&boxes, "chat-find-empty");
            assert!(inside(empty, bar), "{width}: the button that empties the field stands inside the bar: {empty:?} {bar:?}");
            if width >= BESIDE_FROM {
                assert!(input.0 + input.2 <= empty.0 + 0.5 && (empty.1 - input.1).abs() <= 8.0, "{width}: beside the field, after it: {empty:?} {input:?}");
            } else {
                assert!(empty.1 >= input.1 + input.3 - 0.5 && empty.0 >= ones[2].0 + ones[2].2 - 0.5, "{width}: in the row of the switches, after them: {empty:?} {ones:?}");
            }
            if width >= BESIDE_FROM {
                assert_eq!(bar.3 + 2.0, FIND_BAR, "{width}: the bar is the one row it was: {bar:?}");
                let middle = ones[0].1 + ones[0].3 / 2.0;
                assert!(middle >= input.1 && middle <= input.1 + input.3, "{width}: beside the field: {ones:?} {input:?}");
                assert!(input.0 + input.2 <= ones[0].0 + 0.5, "{width}: after the field: {ones:?} {input:?}");
            } else {
                assert!(ones[0].1 >= input.1 + input.3 - 0.5, "{width}: under the field: {ones:?} {input:?}");
                assert!(bar.3 + 2.0 > FIND_BAR, "{width}: a row taller than the one that had no switches: {bar:?}");
            }
            // The keys turn them whatever the width.
            key(window, cx, "alt-w");
            assert_eq!(counted(&view, cx).0, 1, "{width}: Option with W turns the whole word switch on: {:?}", counted(&view, cx));
            key(window, cx, "alt-w");
            assert_eq!(counted(&view, cx).0, 2, "{width}: and off");
        }
    })
    .unwrap();
}
