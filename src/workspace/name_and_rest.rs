//! A name and, quietly after it, where it is (`claude` and `alpha`): ONE line in ONE size.
//!
//! The two were each written with a size of their own (12.5 for the name and 11 for the rest) in a row that was said to be aligned by
//! baseline. A text is no item with a baseline for a flex row: such a row aligns the BOTTOM of the two boxes, and the baseline of a text
//! stands a fixed part of its size above its bottom, so the smaller one stood on a line of its own, off the other by 0.6 points at
//! 12.5 and 11 (the owner's "why is the text crooked in the rows", 2026-10-21, `fix18_row_look`: the Thread's rows had it with a bold
//! word and a small rest, and a card's head still does). One size is one box and one baseline, and the weight and the quiet ink tell the
//! two apart, as they do for the words after a path in the Thread.

use super::*;

/// The line of a name and what is quietly said after it, `size` points high, `gap` points apart. The name keeps its room when there is
/// little (it is cut last, the rest first) and each is cut with an ellipsis. The pieces are named `PREFIX-name-IX` and `PREFIX-rest-IX`
/// (`id` is that pair) for the tests, which read that they have one top and one height. The line takes the room it is given
/// (`flex_1` and the rest is for the caller to say).
pub(crate) fn name_and_rest(
    size: f32,
    gap: f32,
    (name, ink, weight): (SharedString, gpui_kit::Hsla, gpui_kit::FontWeight),
    rest: Option<(SharedString, gpui_kit::Hsla)>,
    id: (&'static str, usize),
) -> gpui_kit::Div {
    let (prefix, ix) = id;
    div()
        .min_w_0()
        .flex()
        .items_center()
        .gap(px(gap))
        .overflow_hidden()
        .whitespace_nowrap()
        .text_size(px(size))
        .child(probe::named(
            div().min_w_0().flex_shrink(1.0).overflow_hidden().text_ellipsis().font_weight(weight).text_color(ink).child(name),
            move || format!("{prefix}-name-{ix}"),
        ))
        .when_some(rest, |this, (words, ink)| {
            this.child(probe::named(
                div().min_w_0().flex_shrink(2.0).overflow_hidden().text_ellipsis().text_color(ink).child(words),
                move || format!("{prefix}-rest-{ix}"),
            ))
        })
}

#[cfg(all(test, feature = "offscreen"))]
mod tests {
    use super::*;
    use crate::theme::{Appearance, Theme};
    use crate::workspace::popover_kit::window;
    use gpui_kit::test::TestWindowExt as _;
    use gpui_kit::{Context, Render, TestAppContext, Window};

    /// A line of the two, as a card's head or a tab's name draws it, in a box of a width.
    struct Line {
        size: f32,
        width: f32,
        theme: Theme,
    }

    impl Render for Line {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl gpui_kit::IntoElement {
            let theme = self.theme;
            div().w(px(self.width)).p(px(8.0)).child(name_and_rest(
                self.size,
                6.0,
                ("claude".into(), theme.text, gpui_kit::FontWeight::MEDIUM),
                Some(("a-folder-with-a-long-name".into(), theme.text_faint)),
                ("line", 3),
            ))
        }
    }

    fn exact(name: &str) -> (f32, f32, f32, f32) {
        let (x, y, w, h, ..) = crate::probe::drawn_of(name).unwrap_or_else(|| panic!("{name} is drawn: {}", crate::probe::all()));
        (x, y, w, h)
    }

    #[gpui_kit::test]
    fn a_name_and_what_is_said_after_it_have_one_top_and_one_height_so_they_stand_on_one_baseline(cx: &mut TestAppContext) {
        for (appearance, size, width) in [(Appearance::Dark, 12.5, 300.0), (Appearance::Light, 13.0, 300.0), (Appearance::Dark, 12.5, 90.0)] {
            let theme = Theme::new(appearance);
            let (_guard, handle, _view) = window(cx, move |_, _| Line { size, width, theme });
            cx.update_window(handle, |_, window, cx| {
                window.render_frame(cx);
                crate::probe::forget();
                window.render_frame(cx);
            })
            .unwrap();
            let (name, rest) = (exact("line-name-3"), exact("line-rest-3"));
            assert!((name.1 - rest.1).abs() < 0.05, "{size} at {width}: the name is at y {} and what follows it at y {}: two baselines", name.1, rest.1);
            assert!((name.3 - rest.3).abs() < 0.05, "{size} at {width}: the name is {} high and what follows it {} high: two sizes", name.3, rest.3);
            assert!(rest.0 >= name.0 + name.2 - 0.05, "{size} at {width}: what follows the name is after it along the line");
            assert!(name.2 > 20.0, "{size} at {width}: the name keeps its room, and is cut last ({} wide)", name.2);
        }
    }
}
