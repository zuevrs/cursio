//! The words of a message of his that is open (`user_box::user_fold` says it is long, `Show more` opened it): where they are more than `user_box::OPEN_MOST` tall they are a box that
//! scrolls its own lines inside the card, as Cursor's expanded message is, and not a card as tall as all of them. The wheel over the box is the box's first and the Thread's where the box
//! is at its end (`nested_scroll::Wheel::Own`), and the lines that go on past the box's top or its bottom give way to the card's fill over the last 16 points on that side, so that a
//! line that the edge cuts is seen to go on and not to end there (`edges`). A box that holds all its lines has nothing to scroll and no edge.

use super::*;
use gpui_kit::{HitboxBehavior, Hsla, ScrollHandle};

/// The words, in a box that is as tall as they are and no taller than `user_box::OPEN_MOST`, scrolled by `handle` and listening for the wheel before the Thread does. The box
/// is named `msg-open-N`.
pub(super) fn scrolling(ix: usize, words: AnyElement, handle: ScrollHandle, view: WeakEntity<ChatView>) -> AnyElement {
    let scroller = div().id(("msg-open", ix)).w_full().max_h(px(user_box::OPEN_MOST)).overflow_y_scroll().track_scroll(&handle).child(words);
    nested_scroll::listen_with(scroller.into_any_element(), handle, view, format!("msg-open-{ix}"), nested_scroll::Wheel::Own)
}

/// The soft edges of the box of one open message, painted over its lines from the scroll that moves them: from the card's fill to nothing at the top, from nothing to the fill at the
/// bottom, where the lines go on that way. They are painted after the lines are laid out, in the frame that laid them out (what a view reads of a scroll when it is built is the last
/// frame's, and a box that has just opened would show no edge until something else moved: `code_fade` has the same). `rest` is the card's fill and `lit` the fill as the pointer lights
/// the card (a card that can be edited is lit while the pointer is on it, and the edge must end in the colour that stands under it): the canvas covers the whole card, so that it is
/// asked where the pointer is on the card and not only on the box.
pub(super) fn edges(ix: usize, scroll: ScrollHandle, rest: Hsla, lit: Option<Hsla>) -> AnyElement {
    gpui_kit::canvas(
        |bounds, window, _| window.insert_hitbox(bounds, HitboxBehavior::Normal),
        move |_, hitbox, window, _| {
            let (above, below) = code_fade::edges_of(f32::from(scroll.offset().y), f32::from(scroll.max_offset().y));
            let ground = match lit {
                Some(lit) if hitbox.is_hovered(window) => lit,
                _ => rest,
            };
            let clear = crate::design::fade(ground, 0.0);
            let area = scroll.bounds();
            let band = gpui_kit::size(area.size.width, px(user_box::OPEN_FADE).min(area.size.height / 2.0));
            let fade = |from: Hsla, to: Hsla| gpui_kit::linear_gradient(180.0, gpui_kit::linear_color_stop(from, 0.0), gpui_kit::linear_color_stop(to, 1.0));
            for (at_bottom, drawn) in [(false, above), (true, below)] {
                let name = user_box::open_fade_name(ix, at_bottom);
                if !drawn {
                    crate::probe::forget_exact(&name);
                    continue;
                }
                let origin = if at_bottom { gpui_kit::point(area.origin.x, area.bottom() - band.height) } else { area.origin };
                let place = gpui_kit::Bounds::new(origin, band);
                window.paint_quad(gpui_kit::fill(place, if at_bottom { fade(clear, ground) } else { fade(ground, clear) }));
                crate::probe::note(&name, place);
            }
        },
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
    .into_any_element()
}
