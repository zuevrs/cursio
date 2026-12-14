//! The rows and the choices that people point at most come and go with the pointer: the fill of each comes up over its arrival and ends on the very colour of its kind:
//! the wash of the one language (`design::Lit`) for a place that is lit by it, and the step of the tone it stands on (`controls::fade_hover`) for one that still is not.
//! Each of these is the one constructor that makes the thing in the app, so a place that is made by it is eased and a place that is not made by it is no part of this.
//! The picture of the fade itself is read in `controls/hover_fade_tests.rs`.

use super::calm;
use crate::controls::hover_fade_tests::stage::Screen;
use crate::design;
use crate::theme::{Appearance, Theme};
use gpui_kit::{AnyElement, Hsla, InteractiveElement as _, IntoElement as _, ParentElement as _, SharedString, Styled as _, TestAppContext, div, px};

const ON: (f32, f32) = (60.0, 30.0);

/// The thing that `make` makes is lit by a fill that is not there at rest, is on its way a little after the pointer comes, and ends on the colour `ends_on` says for the theme.
fn eases(cx: &mut TestAppContext, ends_on: impl Fn(&Theme) -> Hsla, make: impl Fn(Theme) -> AnyElement + 'static) {
    // The window lock first: a window test that holds it may have motion turned off for a while (`probe/motion_lock_order_tests.rs`).
    let _guard = crate::probe::lock_window();
    assert!(crate::widgets::moves(), "the test binary wants motion");
    let theme = Theme::new(Appearance::Dark);
    let mut screen = Screen::open(cx, move || vec![make(theme)]);
    assert!(screen.frame().is_empty(), "nothing is laid while the pointer is away");
    screen.pointer_to(ON.0, ON.1);
    screen.frame();
    let whole = ends_on(&theme);
    let early = screen.frame_after(20);
    assert_eq!(early.len(), 1, "a fill is on its way up a little after the pointer came: {early:?}");
    assert!(early[0].1.a > 0.0 && early[0].1.a < whole.a, "and it is not yet whole: {:?} of {whole:?}", early[0].1);
    let end = screen.frame_after(600);
    assert_eq!(end.len(), 1, "{end:?}");
    assert_eq!(end[0].1, whole, "it ends on the colour that the recipe of its kind gives");
}

#[gpui_kit::test]
fn a_row_of_the_lists_of_sessions_and_changes_is_eased(cx: &mut TestAppContext) {
    eases(cx, design::wash, |theme| calm::list_row(("fade-list-row", 0usize), calm::session_row_height(), theme).into_any_element());
}

/// The row of an earlier session as the list of sessions builds it: its words, and at its end the slot whose buttons lie over the end of the row with nothing of their own under them
/// (`calm::slot_over_title`). 300 wide, as the stage puts it at (20, 20): the button is drawn at 286 to 310 across and 23 to 47 down.
fn row_with_buttons(theme: Theme) -> AnyElement {
    let group = SharedString::from("fade-session-row");
    let button = crate::controls::own_press(div().id("fade-session-button").w(px(24.0)).h(px(24.0))).into_any_element();
    div()
        .w(px(300.0))
        .child(
            calm::list_row(("fade-session-row", 0usize), calm::session_row_height(), theme)
                .group(group.clone())
                .child(div().flex_1().min_w_0().child("A title"))
                .child(calm::slot_over_title(div().into_any_element(), vec![button], group, 0, false)),
        )
        .into_any_element()
}

#[gpui_kit::test]
fn a_session_row_with_buttons_over_its_end_has_one_fill_which_the_pointer_on_a_button_keeps(cx: &mut TestAppContext) {
    // MENDED to the new fact: the row used to lay a whole-colour plate of its own over the end of its title (the cover), and the test said that the plate was the colour of the row at every step.
    // There is no plate now (the title fades its own letters, `calm::title_gives_way`), so what is held is that the row's wash is the only fill painted, on the row and on its buttons alike.
    let _guard = crate::probe::lock_window();
    assert!(crate::widgets::moves(), "the test binary wants motion");
    let theme = Theme::new(Appearance::Dark);
    let mut screen = Screen::open(cx, move || vec![row_with_buttons(theme)]);
    assert!(screen.frame().is_empty(), "nothing is laid while the pointer is away");
    for at in [ON, (298.0, 35.0)] {
        screen.pointer_to(at.0, at.1);
        screen.frame();
        let early = screen.frame_after(20);
        assert_eq!(early.len(), 1, "one fill is on its way up a little after the pointer came, at {at:?}: {early:?}");
        assert!(early[0].1.a > 0.0 && early[0].1.a < design::wash(&Theme::new(Appearance::Dark)).a, "and it is not yet whole: {:?}", early[0].1);
        let end = screen.frame_after(600);
        assert_eq!(end.len(), 1, "{end:?}");
        assert_eq!(end[0].1, design::wash(&theme), "it ends on the wash of the window, whatever the row stands on, with nothing else laid at its end");
        screen.pointer_to(500.0, 400.0);
        screen.frame_after(600);
    }
}

#[gpui_kit::test]
fn a_row_of_a_popover_is_eased(cx: &mut TestAppContext) {
    eases(cx, design::wash, |theme| crate::workspace::popover_kit::choice(("fade-popover-row", 0usize), false, theme).into_any_element());
}

#[gpui_kit::test]
fn a_choice_that_is_not_chosen_in_a_row_of_choices_is_eased(cx: &mut TestAppContext) {
    eases(cx, design::wash, |theme| crate::controls::segment(("fade-segment", 0usize), "Terminal pane", false, theme).into_any_element());
}

#[gpui_kit::test]
fn a_picture_that_is_not_chosen_is_eased(cx: &mut TestAppContext) {
    eases(cx, design::wash, |theme| {
        crate::controls::picture_choice(("fade-picture", 0usize), "Dark", false, div().w(px(120.0)).h(px(60.0)), &theme).into_any_element()
    });
}
