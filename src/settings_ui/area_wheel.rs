//! The wheel over a text area of a page of Settings. The area keeps a wheel for as long as its text has room to move at all, even where the text is at its end, which is the library's own
//! rule (a person who reads to the end of a long text should not find the page moving under him). A page could not be taken on with the pointer over such an area. Here the text has the wheel
//! where it can move the way the wheel turns, and the page has it where the text is at its end, as the page has it over any other box that is at its end (`chat_ui::nested_scroll`).

use gpui_kit::component::input::TextareaState;
use gpui_kit::{AnyElement, Entity, HitboxBehavior, IntoElement as _, ScrollEvent, ScrollHandle, Styled as _, canvas, point, px};

/// Where the page goes for a wheel of `dy` points over a text that `text_moved` or not: nowhere where the text moved, where the wheel goes sideways (`dx`) or does not turn, or where the
/// page is at the end that the wheel turns to. `offset` is the page's offset (0 at its top, down to `-most`).
pub(super) fn page_takes(dy: f32, dx: f32, text_moved: bool, offset: f32, most: f32) -> Option<f32> {
    if dy == 0.0 || dx.abs() > dy.abs() || text_moved || most <= 0.0 {
        return None;
    }
    let now = offset.clamp(-most, 0.0);
    let next = (now + dy).clamp(-most, 0.0);
    (next != now).then_some(next)
}

/// A layer of the size of the area, over it, that gives the wheel to `page` where the text of the area did not move for it. The layer takes nothing: the text has the wheel first, and what it
/// did with it is read when the event is over. It is inert where something in front of the area (a menu, a sheet) hides it, as the boxes of the Thread are.
pub(super) fn ear(text: Entity<TextareaState>, page: ScrollHandle) -> AnyElement {
    canvas(
        |bounds, window, _| window.insert_hitbox(bounds, HitboxBehavior::Normal),
        move |_, hitbox, window, _| {
            let (text, page) = (text.clone(), page.clone());
            window.on_mouse_event(move |event: &ScrollEvent, phase, window, cx| {
                if !phase.capture() || !hitbox.should_handle_scroll(window) {
                    return;
                }
                let delta = event.delta.pixel_delta(window.line_height());
                let (text_was, page_was) = (text.read(cx).scroll_offset(), page.offset());
                let (text, page) = (text.clone(), page.clone());
                // The text is given the event first, and the library does not let it go on while the text has room to move at all: so whether the text moved is read after the event, and the
                // page is moved then if neither the text nor the page did.
                window.defer(cx, move |window, cx| {
                    let moved = text.read(cx).scroll_offset() != text_was || page.offset() != page_was;
                    let most = f32::from(page.max_offset().y);
                    let Some(next) = page_takes(f32::from(delta.y), f32::from(delta.x), moved, f32::from(page_was.y), most) else {
                        return;
                    };
                    page.set_offset(point(page_was.x, px(next)));
                    window.refresh();
                });
            });
        },
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
    .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::page_takes;

    #[test]
    fn the_page_takes_the_wheel_only_where_the_text_did_not_move_and_the_page_can() {
        // Up a page that is down by 100, with the text at its start: the page goes up and not past its top.
        assert_eq!(page_takes(30.0, 0.0, false, -100.0, 300.0), Some(-70.0));
        assert_eq!(page_takes(300.0, 0.0, false, -100.0, 300.0), Some(0.0));
        // Down, with the text at its end.
        assert_eq!(page_takes(-30.0, 0.0, false, -100.0, 300.0), Some(-130.0));
        assert_eq!(page_takes(-300.0, 0.0, false, -100.0, 300.0), Some(-300.0));
        // The text moved, so the wheel was its own.
        assert_eq!(page_takes(30.0, 0.0, true, -100.0, 300.0), None);
        // A page that is at the end that the wheel turns to, or that has nowhere to go, takes nothing.
        assert_eq!(page_takes(30.0, 0.0, false, 0.0, 300.0), None);
        assert_eq!(page_takes(-30.0, 0.0, false, -300.0, 300.0), None);
        assert_eq!(page_takes(-30.0, 0.0, false, 0.0, 0.0), None);
        // A sideways swipe and a wheel that does not turn are not for the page.
        assert_eq!(page_takes(2.0, 40.0, false, -100.0, 300.0), None);
        assert_eq!(page_takes(0.0, 0.0, false, -100.0, 300.0), None);
    }
}
