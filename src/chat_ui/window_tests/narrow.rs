//! A Thread in a narrow pane, part two (`build160_thread_narrow_rest`): the margin of its column by the class of its pane, the row over the field of the
//! empty Thread, and the card of a Thread that has no room to work. The window of these tests is the Thread alone, so the Thread's width is the
//! window's and the pane that holds it is `narrow::AROUND` wider (`narrow_rules`).

use super::composer_and_bar::boxes_drawn;
use super::edit_and_revert::Boxes;
use super::menus_and_slash::slash_window;
use super::*;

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
