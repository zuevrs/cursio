//! The list of offers of a word on the first line of the field stands where the rule of `field::offers_at` puts it, in a Thread that has begun and in a pane as narrow as the window gets
//! (300 points): inside the window and the pane, and with its left edge at the word's wherever the pane has the room for that. A word on the first line stands in the frame of the card
//! (the card glides, and the list goes with it), so the place that the rule gives in the window's points is turned into a place in that frame, and it was turned with the card's left edge
//! taken to be twelve points before the text's. That is so in the card of two rows; in the card of one row the text stands after the `+`, thirty points further in, and the list was drawn
//! that much to the left of where it was put: a point or two past the window's left edge at the narrowest pane, and at no pane where the word was. No agent runs.

use super::*;

/// What the hand has typed in the field, as it types it: the offers are made for it.
fn typed(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, text: &str) {
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.composer.update(cx, |input, cx| {
                input.set_value("", window, cx);
                input.insert(text.to_string(), window, cx);
            })
        })
    })
    .unwrap();
    cx.run_until_parked();
}

/// The window made `width` points wide and drawn until what the field measures has settled: it draws a word in the frame after it was typed, and the list reads the place from there.
fn drawn_at(cx: &mut TestAppContext, handle: AnyWindowHandle, width: f32) {
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(width), px(900.0)));
        window.bounds_changed(cx);
    })
    .unwrap();
    for _ in 0..6 {
        cx.update_window(handle, |_, window, cx| window.render_frame(cx)).unwrap();
        cx.run_until_parked();
    }
}

/// What the last frame drew, as boxes (x, y, width, height) in the window's points: the list of offers, the card of the field, and the left edge of the first letter of the word that the list is for.
struct Seen {
    list: (f32, f32, f32, f32),
    card: (f32, f32, f32, f32),
    word: f32,
}

impl Seen {
    fn of(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>) -> Seen {
        cx.update_window(handle, |_, window, cx| {
            let boxes = frames_of(window, cx);
            let named = |name: &str| *boxes.get(name).unwrap_or_else(|| panic!("{name} is drawn: {:?}", boxes.keys().collect::<Vec<_>>()));
            let start = view.read(cx).offering.as_ref().expect("a list of offers is open").word.range.start;
            let letter = view.read(cx).composer.read(cx).range_to_bounds(&(start..start + 1)).expect("the field has drawn the word");
            Seen { list: named("chat-offers"), card: named("chat-field"), word: f32::from(letter.origin.x) }
        })
        .unwrap()
    }

    /// Where the list stands, from its left edge to its right edge, and the places that it was to be in.
    fn said(&self) -> String {
        format!("the list is at x {} to {} (box {:?}), the card of the field is {:?}, the left edge of the word is {}", self.list.0, self.list.0 + self.list.2, self.list, self.card, self.word)
    }
}

/// A Thread that has begun: it draws the list of its rows, so the pane is told by that list, as it is in the Thread of a person's day.
fn a_thread_that_has_begun() -> Vec<Event> {
    vec![
        Event::User { text: "Fix the build".into(), queued: false, files: Vec::new() },
        Event::Said { text: "Done.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
    ]
}

#[gpui_kit::test]
fn the_list_of_an_at_on_the_first_line_stays_inside_the_window_at_a_pane_of_three_hundred_and_at_every_pane_wider_than_it(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, a_thread_that_has_begun());
    for text in ["@", "see @"] {
        typed(cx, handle, &view, text);
        for width in [300.0, 310.0, 330.0, 360.0, 410.0, 520.0, 860.0] {
            drawn_at(cx, handle, width);
            let seen = Seen::of(cx, handle, &view);
            assert!(seen.list.0 >= 0.0 && seen.list.0 + seen.list.2 <= width + 0.5, "`{text}` in a window {width} wide: {}", seen.said());
        }
    }
}

#[gpui_kit::test]
fn the_list_of_an_at_on_the_first_line_begins_at_the_at_where_the_pane_has_the_room_for_it(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, a_thread_that_has_begun());
    for text in ["@", "see @"] {
        typed(cx, handle, &view, text);
        for width in [460.0, 520.0, 860.0] {
            drawn_at(cx, handle, width);
            let seen = Seen::of(cx, handle, &view);
            assert!((seen.list.0 - seen.word).abs() <= 1.0, "`{text}` in a window {width} wide: the list begins at the word: {}", seen.said());
        }
    }
}

#[gpui_kit::test]
fn the_list_of_an_at_on_a_later_line_and_the_list_of_a_thread_that_has_not_begun_stay_inside_the_window_too(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, a_thread_that_has_begun());
    typed(cx, handle, &view, "one line\n@");
    for width in [300.0, 360.0, 520.0] {
        drawn_at(cx, handle, width);
        let seen = Seen::of(cx, handle, &view);
        assert!(seen.list.0 >= 0.0 && seen.list.0 + seen.list.2 <= width + 0.5, "a word on the second line in a window {width} wide: {}", seen.said());
    }
}

#[gpui_kit::test]
fn the_list_of_an_at_in_a_thread_that_has_not_begun_stays_inside_the_window(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    typed(cx, handle, &view, "@");
    for width in [300.0, 360.0, 520.0] {
        drawn_at(cx, handle, width);
        let seen = Seen::of(cx, handle, &view);
        assert!(seen.list.0 >= 0.0 && seen.list.0 + seen.list.2 <= width + 0.5, "a Thread that has not begun, in a window {width} wide: {}", seen.said());
    }
}
