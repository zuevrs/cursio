//! A Thread in a narrow pane, part two (`build160_thread_narrow_rest`): the margin of its column by the class of its pane, the row over the field of the
//! empty Thread, and the card of a Thread that has no room to work. The window of these tests is the Thread alone, so the Thread's width is the
//! window's and the pane that holds it is `narrow::AROUND` wider (`narrow_rules`).

use super::composer_and_bar::boxes_drawn;
use super::edit_and_revert::{click_named, Boxes};
use super::menus_and_slash::slash_window;
use super::*;
use std::cell::RefCell;
use std::rc::Rc;

/// The window at `width` by `height`, drawn until it settles, and the boxes of what is named in it.
fn drawn(window: &mut Window, cx: &mut App, width: f32, height: f32) -> Boxes {
    window.resize(gpui_kit::size(px(width), px(height)));
    window.bounds_changed(cx);
    for _ in 0..4 {
        window.render_frame(cx);
    }
    crate::probe::forget();
    window.render_frame(cx);
    boxes_drawn()
}

fn at(boxes: &Boxes, name: &str) -> (f32, f32, f32, f32) {
    *boxes.get(name).unwrap_or_else(|| panic!("{name} is drawn: {:?}", boxes.keys().filter(|name| name.starts_with("chat-")).collect::<Vec<_>>()))
}

#[gpui_kit::test]
fn the_column_stands_in_by_the_margin_of_the_class_of_its_pane(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, _view) = slash_window(cx, Vec::new());
    cx.update_window(handle, |_, window, cx| {
        // (the Thread's width, the margin at each side of its field): a Thread of 174 points is in a pane of 200, the narrowest that is Small, 253 the widest,
        // and 254 (a pane of 280) the narrowest that is Medium. The field is the column less the margin, so its edges say what the margin is.
        for (width, margin) in [(174.0f32, 8.0f32), (226.0, 8.0), (253.0, 8.0), (254.0, 16.0), (320.0, 16.0), (394.0, 16.0), (520.0, 16.0)] {
            let (left, _, wide, _) = at(&drawn(window, cx, width, 600.0), "chat-field");
            let (before, after) = (left, width - (left + wide));
            assert!(
                (before - margin).abs() <= 0.5 && (after - margin).abs() <= 0.5,
                "a Thread of {width} points: the field stands {before} from the left and {after} from the right, the margin of its class is {margin}"
            );
        }
        // And the way back: a pane that was dragged wide again has the wide margin, none is left over from the narrow one.
        let (left, ..) = at(&drawn(window, cx, 520.0, 600.0), "chat-field");
        assert!((left - 16.0).abs() <= 0.5, "wide again: the field stands {left} from the left");
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_thread_under_200_shows_the_card_and_zoom_works(cx: &mut TestAppContext) {
    // The study's Q3 (build160 item 7): a pane under 200 points has no room for a Thread to work in, so the pane keeps its head and says `Needs more room`,
    // with `Zoom pane`; the Thread and its draft live on behind the card, and are back as the pane is widened.
    let (_guard, handle, _terminal, view) = slash_window(cx, Vec::new());
    let zooms: Rc<RefCell<u32>> = Rc::default();
    cx.update(|cx| {
        let zooms = zooms.clone();
        cx.subscribe(&view, move |_, event: &ChatEvent, _| {
            if matches!(event, ChatEvent::ZoomPane) {
                *zooms.borrow_mut() += 1;
            }
        })
        .detach();
    });
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| view.add_text("fix the build", window, cx));
        // A Thread of 174 points is in a pane of 200, the narrowest that works: the field is there, and no card.
        let works = drawn(window, cx, 174.0, 600.0);
        assert!(works.contains_key("chat-field") && !works.contains_key("chat-give-up"), "a pane of 200 works: {:?}", works.keys().filter(|name| name.starts_with("chat-")).collect::<Vec<_>>());
        // One of 173 (a pane of 199) gives up, and so does the narrowest pane that the layout makes (a Thread of 116 in a pane of 142).
        for width in [173.0f32, 140.0, 116.0] {
            let boxes = drawn(window, cx, width, 600.0);
            let names: Vec<&String> = boxes.keys().filter(|name| name.starts_with("chat-")).collect();
            let (card, button) = (at(&boxes, "chat-give-up"), at(&boxes, "chat-zoom-pane"));
            assert!(!boxes.contains_key("chat-field") && !boxes.contains_key("chat-transcript"), "{width}: the card is all that the Thread draws: {names:?}");
            assert!(card.0 >= -0.5 && card.0 + card.2 <= width + 0.5, "{width}: the card stands inside the pane: {card:?}");
            assert!(button.0 >= card.0 - 0.5 && button.0 + button.2 <= card.0 + card.2 + 0.5, "{width}: the button stands in the card: {button:?} {card:?}");
            // The boxes are rounded to whole points one by one, so the foot of the button may stand a point under the card's.
            assert!(button.1 >= card.1 && button.1 + button.3 <= card.1 + card.3 + 1.0, "{width}: and under its words, inside it: {button:?} {card:?}");
        }
        // The draft lives on behind the card, and the pane that is widened has the field again, with it.
        assert_eq!(view.read(cx).draft(cx), "fix the build", "what was written is where it was");
        let back = drawn(window, cx, 174.0, 600.0);
        assert!(back.contains_key("chat-field") && !back.contains_key("chat-give-up"), "wide enough again: {:?}", back.keys().filter(|name| name.starts_with("chat-")).collect::<Vec<_>>());
        assert_eq!(view.read(cx).draft(cx), "fix the build");
        // `Zoom pane` asks the window for the zoom, once for a press.
        let _ = drawn(window, cx, 140.0, 600.0);
        click_named(window, cx, "chat-zoom-pane");
    })
    .unwrap();
    // What a view says is told to those who listen when the update that it was said in ends, which is here.
    assert_eq!(*zooms.borrow(), 1, "the press asks the window to zoom the pane");
    // Where the window says that the pane cannot be zoomed (it is alone in its tab, or already zoomed), the card says what it says and has no button.
    view.update(cx, |view, _| view.set_zoom_source(Rc::new(|_| false)));
    cx.update_window(handle, |_, window, cx| {
        let alone = drawn(window, cx, 140.0, 600.0);
        assert!(alone.contains_key("chat-give-up") && !alone.contains_key("chat-zoom-pane"), "nothing to zoom: no button: {:?}", alone.keys().filter(|name| name.starts_with("chat-")).collect::<Vec<_>>());
    })
    .unwrap();
}
