//! The rows and the choices that people point at most come and go with the pointer: the fill of each comes up over its arrival and ends on the very colour of its kind:
//! the wash of the one language (`design::Lit`) for a place that is lit by it, and the step of the tone it stands on (`controls::fade_hover`) for one that still is not.
//! Each of these is the one constructor that makes the thing in the app, so a place that is made by it is eased and a place that is not made by it is no part of this.
//! The picture of the fade itself is read in `controls/hover_fade_tests.rs`.

use super::calm;
use crate::controls::hover_fade_tests::stage::Screen;
use crate::design::{self, Tone};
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
    eases(cx, |theme| design::hover(theme, Tone::Raised), |theme| calm::list_row(("fade-list-row", 0usize), calm::session_row_height(), theme).into_any_element());
}

/// The row of an earlier session as the list of sessions builds it: its words, and at its end the slot whose buttons lie over the end of the title as one piece (`calm::covering_slot`).
fn row_with_a_cover(theme: Theme) -> AnyElement {
    let group = SharedString::from("fade-cover-row");
    let shown = crate::controls::LitNow::over(design::fill(&theme, Tone::Panel), false);
    calm::list_row_with_cover(("fade-cover-row", 0usize), calm::session_row_height(), theme, &shown)
        .group(group.clone())
        .child(div().flex_1().min_w_0().child("A title"))
        .child(calm::covering_slot(div().into_any_element(), vec![div().w(px(24.0)).h(px(24.0)).into_any_element()], group, 0, false, theme, &shown))
        .into_any_element()
}

#[gpui_kit::test]
fn a_row_with_the_buttons_over_the_end_of_its_title_is_eased_and_its_cover_is_the_colour_of_the_row_at_every_step(cx: &mut TestAppContext) {
    // The window lock first: a window test that holds it may have motion turned off for a while (`probe/motion_lock_order_tests.rs`).
    let _guard = crate::probe::lock_window();
    assert!(crate::widgets::moves(), "the test binary wants motion");
    let theme = Theme::new(Appearance::Dark);
    let mut screen = Screen::open(cx, move || vec![row_with_a_cover(theme)]);
    assert!(screen.frame().is_empty(), "nothing is laid while the pointer is away");
    screen.pointer_to(ON.0, ON.1);
    screen.frame();
    let whole = design::hover(&theme, Tone::Raised);
    let early = screen.frame_after(20);
    assert_eq!(early.len(), 2, "the row's fill and the cover's are both on their way up a little after the pointer came, and not at once: {early:?}");
    let (row, cover) = (early[0].1, early[1].1);
    assert!(row != whole, "the row has not yet come to the colour that it ends on: {row:?} of {whole:?}");
    assert_eq!(cover, row, "and the cover is the very colour that the row has at this step, so that it does not show against the row");
    let end = screen.frame_after(600);
    assert_eq!(end.len(), 2, "{end:?}");
    assert_eq!((end[0].1, end[1].1), (whole, whole), "both end on the colour that the recipe gives for the tone");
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
