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
fn a_kind_with_no_fill_has_nothing_to_press_and_every_other_kind_has_its_fills() {
    for theme in themes() {
        for kind in Lit::ALL {
            let look = kind.look();
            match look.fill {
                LitFill::No => {
                    assert!(!look.press, "{kind:?}: an ink has no fill to press");
                    assert_eq!(kind.fills(&theme), None, "{kind:?}: and none at all");
                }
                LitFill::Wash | LitFill::Step => assert!(kind.fills(&theme).is_some(), "{kind:?}: a kind with a fill has its fills"),
            }
        }
    }
}

#[test]
fn the_fill_of_a_wash_is_the_one_wash_of_the_window_and_its_press_is_a_step_beyond_it_in_the_same_ink() {
    for theme in themes() {
        for kind in Lit::ALL {
            match kind.look().fill {
                LitFill::Wash => {
                    let fills = kind.fills(&theme).expect("a wash has its fills");
                    assert_eq!(fills.hover, design::wash(&theme), "{kind:?}: the one wash");
                    assert!(fills.pressed.a > fills.hover.a, "{kind:?}: the press is a step on from the pointer's fill");
                    assert_eq!((fills.pressed.h, fills.pressed.s, fills.pressed.l), (fills.hover.h, fills.hover.s, fills.hover.l), "{kind:?}: the same ink, only more of it");
                    assert_eq!(fills.fill.a, 0.0, "{kind:?}: a thing that is lit by a wash has no fill at rest");
                }
                LitFill::Step => assert_eq!(kind.fills(&theme), Some(design::quiet(&theme)), "{kind:?}: a kind that steps from a fill of its own takes the steps of the quiet button"),
                LitFill::No => {}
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
fn only_a_list_can_hold_a_pick_and_what_can_is_bare_at_rest_so_that_a_fill_said_before_the_kind_is_a_pick() {
    for theme in themes() {
        for kind in Lit::ALL {
            if kind.has_pick() {
                assert!(matches!(kind, Lit::Row | Lit::Menu), "{kind:?}: a pick lives in a list of rows");
                let fills = kind.fills(&theme).expect("a row is lit by a fill");
                assert_eq!(fills.fill.a, 0.0, "{kind:?}: it is bare at rest, so that a fill it has when `lit` is said is the pick's and not its own");
            }
        }
    }
    assert!(Lit::ALL.into_iter().any(Lit::has_pick), "the rows of a list are the kinds that hold a pick");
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
    use crate::design::{Surface as _, Tone};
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

    /// A thing of `kind` that is picked: the fill of the pick is said before the kind is, as the places say it.
    fn picked(theme: Theme, kind: Lit) -> gpui_kit::AnyElement {
        div().id("lit-picked").w(px(300.0)).h(px(40.0)).cursor_pointer().selected_tone(&theme, Tone::Raised).lit(&theme, kind).into_any_element()
    }

    fn the_pointer_lays_nothing_over_a_pick(cx: &mut TestAppContext, kind: Lit) {
        let _guard = crate::probe::lock_window();
        assert!(crate::widgets::moves(), "the test binary wants motion");
        let theme = Theme::new(Appearance::Dark);
        let mut screen = Screen::open(cx, move || vec![picked(theme, kind)]);
        screen.pointer_to(BESIDE_IT.0, BESIDE_IT.1);
        screen.frame();
        assert!(screen.frame_after(600).is_empty(), "{kind:?}: a pick that is pointed at is the pick and no third fill: the pointer lays nothing over what it is filled with");
    }

    #[gpui_kit::test]
    fn the_pointer_lays_nothing_over_a_row_that_is_picked(cx: &mut TestAppContext) {
        the_pointer_lays_nothing_over_a_pick(cx, Lit::Row);
    }

    #[gpui_kit::test]
    fn the_pointer_lays_nothing_over_a_row_of_a_menu_that_is_picked(cx: &mut TestAppContext) {
        the_pointer_lays_nothing_over_a_pick(cx, Lit::Menu);
    }

    /// One thing of every kind of the table in a column, 200 by 30, with 30 between them: the column of the stage puts the first at (20, 20).
    fn every_kind(theme: Theme) -> Vec<gpui_kit::AnyElement> {
        Lit::ALL.into_iter().enumerate().map(|(ix, kind)| div().id(("lit-kind", ix)).w(px(200.0)).h(px(30.0)).cursor_pointer().lit(&theme, kind).into_any_element()).collect()
    }

    #[gpui_kit::test]
    fn every_kind_is_lit_with_what_the_table_says_of_it_and_is_clear_again_when_the_pointer_goes(cx: &mut TestAppContext) {
        let _guard = crate::probe::lock_window();
        assert!(crate::widgets::moves(), "the test binary wants motion");
        let theme = Theme::new(Appearance::Dark);
        let mut screen = Screen::open(cx, move || every_kind(theme));
        for (ix, kind) in Lit::ALL.into_iter().enumerate() {
            let centre = (120.0, 35.0 + 60.0 * ix as f32);
            screen.pointer_to(centre.0, centre.1);
            screen.frame();
            let lit = screen.frame_after(600);
            match kind.fills(&theme) {
                None => assert!(lit.is_empty(), "{kind:?}: an ink has no fill to lay: {lit:?}"),
                Some(fills) => {
                    assert_eq!(lit.len(), 1, "{kind:?}: one fill, the pointer's: {lit:?}");
                    if kind.look().fill == LitFill::Wash {
                        assert_eq!(lit[0].1, fills.hover, "{kind:?}: the wash of the window, whole at the end of its time");
                    }
                    assert_eq!(lit[0].2, Corners::all(px(kind.look().form.corner().points())), "{kind:?}: and in the corner of its kind");
                }
            }
            screen.pointer_to(1.0, 1.0);
            screen.frame();
            assert!(screen.frame_after(600).is_empty(), "{kind:?}: and nothing is laid when the pointer has gone");
        }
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
