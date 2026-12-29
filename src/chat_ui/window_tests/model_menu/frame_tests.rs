//! The first menu of the model's chip and the list beside it as step 1 of what floats (`design::POP`; `build166_surfaces_halo_menus`, item s6): the frame of the
//! first menu is `elevated(POP.list())` and no frame of the library's (`popover_style`), the list that the library draws is wrapped as every menu of the library is
//! (`controls::pop_wrapper`), and both come in as a menu does, clear to whole in 100 ms (`controls::mount`, the numbers of `POP_IN`).

use super::*;
use crate::design::{POP, Tone, edge_ring, fill};
use crate::theme::schemes;
use gpui_kit::{AbsoluteLength, DefiniteLength, Fill, StyleRefinement};

/// What a part was told, to read it back.
fn style_of(mut part: gpui_kit::Div) -> StyleRefinement {
    part.style().clone()
}

fn points(value: f32) -> Option<AbsoluteLength> {
    Some(px(value).into())
}

fn room(value: f32) -> Option<DefiniteLength> {
    Some(px(value).into())
}

#[test]
fn the_frame_of_the_first_menu_is_the_pop_step_of_a_list_with_the_one_ring_and_nothing_of_the_librarys_in_every_scheme() {
    for scheme in schemes::all() {
        let theme = Theme::from_scheme(scheme);
        let style = style_of(model_menu::frame(&theme));
        let corner = &style.corner_radii;
        assert_eq!([corner.top_left, corner.top_right, corner.bottom_right, corner.bottom_left], [points(POP.corner().points()); 4], "{}: the corner of a menu, in all four", scheme.name);
        assert_eq!(style.background, Some(Fill::from(fill(&theme, Tone::Floating))), "{}: filled with what floats", scheme.name);
        let mut wanted = POP.shadow.of(&theme);
        wanted.push(edge_ring(POP.edge(&theme, crate::access::increase_contrast())));
        assert_eq!(style.box_shadow, Some(wanted), "{}: the three layers of the step and the one ring after them, and not the library's ring and two layers", scheme.name);
        let padding = &style.padding;
        let pad = POP.list().pad;
        assert_eq!(
            [padding.top, padding.right, padding.bottom, padding.left],
            [room(pad.down), room(pad.across), room(pad.down), room(pad.across)],
            "{}: 4 round the rows, which carry their own room across",
            scheme.name
        );
        let border = &style.border_widths;
        assert!(border.top.is_none() && border.right.is_none() && border.bottom.is_none() && border.left.is_none(), "{}: no border, which would take a point of the room", scheme.name);
    }
}

/// The root of the menu asks the library for no frame: `popover_style` is the library's ring, its two shadows and its corner, and drawn after ours they would be
/// the second frame that a menu of Cursio has had since it began.
#[test]
fn the_first_menu_does_not_ask_the_library_for_a_frame_and_the_list_beside_it_is_wrapped_in_the_step_of_what_pops() {
    let source = crate::testkit::tree::read("src/chat_ui/model_menu.rs");
    assert!(!source.contains("popover_style"), "the first menu's root says its frame with `frame`, not with the library's `popover_style`");
    assert!(source.contains("frame(&theme)"), "the root is the frame of the step");
    assert!(source.contains("controls::pop_wrapper("), "the list that the library draws has the wrapper that every library menu has");
    assert_eq!(source.matches("controls::mount(").count(), 2, "the first menu and the list beside it each come in once");
}

/// How clear the mark `name` was last drawn: the product of the arrivals it is inside. (Its rise is not read: the probe's offset of a mark is the offset of the `anchored` layer
/// that the menu stands in plus the rise, so a rise of 2 points cannot be told from it in a frame; the fade is the number that is read.)
fn clear_of(name: &str) -> f32 {
    let (_, _, _, _, opacity, _, _) = crate::probe::drawn_of(name).unwrap_or_else(|| panic!("{name} is drawn: {}", crate::probe::all()));
    opacity
}

/// Steps the motion clock by `ms` and draws what is on the screen again.
fn after(window: &mut Window, cx: &mut App, ms: u64) {
    crate::widgets::advance_clock(Duration::from_millis(ms));
    drawn_again(window, cx);
}

#[gpui_kit::test]
fn the_first_menu_and_the_list_beside_it_fade_in_over_a_hundred_milliseconds_as_a_menu_does(cx: &mut TestAppContext) {
    let items = with_all_three();
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![]);
    cx.update_window(handle, |_, window, cx| {
        pane(window, cx, 860.0);
        tell(window, cx, &terminal, &view, "Claude", &items);
        // The motion clock is the test's: it moves by what `after` says and by nothing else.
        let _clock = crate::widgets::step_clock_in_test();
        press_chip(window, cx, &items);
        let first = clear_of("chat-model-menu");
        after(window, cx, 25);
        let quarter = clear_of("chat-model-menu");
        after(window, cx, 75);
        let whole = clear_of("chat-model-menu");
        assert!(first < 0.05, "the menu is clear the moment it opens: {first}");
        assert!(quarter > 0.5 && quarter < 0.95, "a quarter of the way in time is most of the way in sight (outQuint): {quarter}");
        assert!(whole > 0.999, "after the hundred milliseconds it is whole: {whole}");

        // The list beside a row comes in the same way, from its own first frame, and the menu does not come in again for it.
        click_on(window, cx, "chat-model-row-model");
        drawn_again(window, cx);
        let list = clear_of("chat-model-side");
        assert!(list < 0.05, "the list is clear the moment it opens: {list}");
        assert!(clear_of("chat-model-menu") > 0.999, "the menu stays whole while the list comes");
        after(window, cx, 25);
        let quarter = clear_of("chat-model-side");
        assert!(quarter > 0.5 && quarter < 0.95, "the list is most of the way in after a quarter of the time: {quarter}");
        after(window, cx, 75);
        assert!(clear_of("chat-model-side") > 0.999, "the list is whole after the hundred milliseconds");
    })
    .unwrap();
}
