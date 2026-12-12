//! What is under the pointer, in one language (`design::Lit`, `controls::lit`): the table of the kinds as data, and what a window draws of a row that is lit and holds a control at its end. Nothing
//! here is a size, a colour or a gap: the tests say how the kinds stand to each other and to the recipes of the window, so that a change of a number in the table breaks none of them and a
//! kind that lost its meaning breaks one.

use crate::design::{self, Form, Lit, LitFill};
use crate::theme::{Appearance, Theme};

fn themes() -> [Theme; 2] {
    [Theme::new(Appearance::Dark), Theme::new(Appearance::Light)]
}

#[test]
fn the_table_is_at_most_eight_kinds_and_each_is_in_it_once() {
    assert!(Lit::ALL.len() <= 8, "one language is a short list: {}", Lit::ALL.len());
    let mut seen: Vec<Lit> = Vec::new();
    for kind in Lit::ALL {
        assert!(!seen.contains(&kind), "{kind:?} is listed twice");
        seen.push(kind);
    }
}

#[test]
fn a_kind_with_a_fill_comes_and_goes_on_the_spring_and_one_with_no_fill_has_nothing_to_ease() {
    for kind in Lit::ALL {
        let look = kind.look();
        match look.fill {
            LitFill::No => assert!(!look.eased && !look.press, "{kind:?}: an ink has no fill to ease and none to press"),
            LitFill::Wash | LitFill::Step => assert!(look.eased, "{kind:?}: a fill comes and goes, it does not jump"),
        }
    }
}

#[test]
fn the_fill_of_a_wash_is_the_one_wash_of_the_window_and_its_press_is_a_step_beyond_it_in_the_same_ink() {
    for theme in themes() {
        for kind in Lit::ALL {
            let look = kind.look();
            match look.fill {
                LitFill::Wash => {
                    let hover = kind.hover_fill(&theme).expect("a wash has a fill");
                    assert_eq!(hover, design::wash(&theme), "{kind:?}: the one wash");
                    if look.press {
                        let press = kind.press_fill(&theme).expect("a kind with a press has its fill");
                        assert!(press.a > hover.a, "{kind:?}: the press is a step on from the pointer's fill");
                        assert_eq!((press.h, press.s, press.l), (hover.h, hover.s, hover.l), "{kind:?}: the same ink, only more of it");
                    } else {
                        assert_eq!(kind.press_fill(&theme), None, "{kind:?}: no press of its own");
                    }
                }
                LitFill::Step | LitFill::No => {
                    assert_eq!((kind.hover_fill(&theme), kind.press_fill(&theme)), (None, None), "{kind:?}: its fill comes from the thing's own, or it has none");
                }
            }
        }
    }
}

#[test]
fn only_a_row_leaves_room_and_the_room_is_less_than_the_padding_it_comes_off() {
    assert!(Lit::Row.room() > 0.0 && Lit::Row.room() < design::MD, "the room comes off the side padding of a row, which is `MD`");
    for kind in Lit::ALL.into_iter().filter(|kind| *kind != Lit::Row) {
        assert_eq!(kind.room(), 0.0, "{kind:?}: the others fill what they are");
    }
}

#[test]
fn the_corner_of_a_row_runs_concentric_with_the_card_it_stands_in_and_a_menu_rows_with_the_popup() {
    let row = Lit::Row.look().form;
    assert_eq!(row.corner(), row.within(Form::Panel.corner().points(), Lit::Row.room()), "a row `room` points in from a card");
    let menu = Lit::Menu.look().form;
    assert_eq!(menu.corner(), menu.within(Form::Popup.corner().points(), design::HALF), "a row of a menu, in the padding of a popup");
}

#[cfg(feature = "offscreen")]
mod window {
    use super::super::hover_fade_tests::stage::Screen;
    use super::*;
    use crate::controls::own_press;
    use crate::design::Surface as _;
    use gpui_kit::{Corners, InteractiveElement as _, IntoElement as _, ParentElement as _, Styled as _, TestAppContext, div, point, px};

    /// A row 300 by 40 with a control 60 by 24 at its end, 12 from the edge, as the column of the stage puts it at (20, 20): the control is drawn at 248 to 308 across and 28 to 52 down.
    fn row(theme: Theme) -> gpui_kit::AnyElement {
        div()
            .id("lit-row")
            .w(px(300.0))
            .h(px(40.0))
            .flex()
            .items_center()
            .justify_end()
            .pr(px(12.0))
            .cursor_pointer()
            .lit(&theme, Lit::Row)
            .child(own_press(div().id("lit-control").w(px(60.0)).h(px(24.0))))
            .into_any_element()
    }

    /// On the control at the end of the row, and on the row where its control is not.
    const ON_THE_CONTROL: (f32, f32) = (278.0, 40.0);
    const BESIDE_IT: (f32, f32) = (80.0, 40.0);

    #[gpui_kit::test]
    fn the_fill_of_a_row_lies_under_the_control_at_its_end_and_it_is_one_fill_with_the_corner_of_its_kind(cx: &mut TestAppContext) {
        let _guard = crate::probe::lock_window();
        assert!(crate::widgets::moves(), "the test binary wants motion");
        let theme = Theme::new(Appearance::Dark);
        let mut screen = Screen::open(cx, move || vec![row(theme)]);
        screen.pointer_to(ON_THE_CONTROL.0, ON_THE_CONTROL.1);
        screen.frame();
        let lit = screen.frame_after(600);
        assert_eq!(lit.len(), 1, "one fill for the row, which the pointer on its control keeps: {lit:?}");
        let bounds = lit[0].0;
        for inside in [(248.5, 28.5), (307.5, 51.5)] {
            assert!(bounds.contains(&point(px(inside.0), px(inside.1))), "the fill lies under the control: {bounds:?}");
        }
        assert_eq!(lit[0].2, Corners::all(px(Lit::Row.look().form.corner().points())), "the corner is the kind's, and the place said none");
    }

    #[gpui_kit::test]
    fn a_press_on_the_control_at_the_end_is_its_own_and_the_row_is_not_shown_pressed_and_a_press_beside_it_is_the_rows(cx: &mut TestAppContext) {
        let _guard = crate::probe::lock_window();
        let theme = Theme::new(Appearance::Dark);
        let mut screen = Screen::open(cx, move || vec![row(theme)]);
        screen.pointer_to(ON_THE_CONTROL.0, ON_THE_CONTROL.1);
        screen.frame();
        assert_eq!(screen.frame_after(600).len(), 1, "lit");
        screen.button(ON_THE_CONTROL.0, ON_THE_CONTROL.1, true);
        screen.frame();
        assert_eq!(screen.frame_after(5).len(), 1, "the press is the control's: the row is still lit and shows no press of its own");
        screen.button(ON_THE_CONTROL.0, ON_THE_CONTROL.1, false);
        screen.pointer_to(BESIDE_IT.0, BESIDE_IT.1);
        screen.frame();
        assert_eq!(screen.frame_after(600).len(), 1, "lit again, now by the row itself");
        screen.button(BESIDE_IT.0, BESIDE_IT.1, true);
        screen.frame();
        assert!(screen.frame_after(5).is_empty(), "a press on the row is the row's: its press fill is drawn and the wash gives way to it");
        screen.button(BESIDE_IT.0, BESIDE_IT.1, false);
    }

    #[gpui_kit::test]
    fn where_motion_is_not_wanted_a_lit_row_lays_no_fill_and_has_the_plain_hover_style(cx: &mut TestAppContext) {
        let _guard = crate::probe::lock_window();
        let theme = Theme::new(Appearance::Dark);
        let mut screen = Screen::open(cx, move || vec![row(theme)]);
        screen.pointer_to(ON_THE_CONTROL.0, ON_THE_CONTROL.1);
        crate::widgets::still(|| {
            screen.frame();
            assert!(screen.frame_after(600).is_empty(), "no child draws a fill: the plain hover of the element is what is seen");
        });
    }
}
