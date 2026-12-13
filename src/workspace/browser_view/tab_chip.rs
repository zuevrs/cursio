//! The chip of one tab in the strip that a Browser pane draws under its head, for the person's own pages and for the tabs of the agent's browser: the app's own tab, a pill that is flat on the
//! pane at rest, lit while the pointer is on it, picked up when it is the one in front, with its close drawn at rest on that one only and coming with the pointer on the others, as the tabs
//! along the top of the window have it (`bar.rs`). It is smaller than the window's chip: `TAB_CHIP` tall in a strip that keeps `design::XS` of the pane's own ground above and below it, the
//! least room a control keeps. Nothing is drawn round it and the strip has no line of its own.

use super::*;
use crate::design::{Form, Lit, Shaped};

/// How tall a chip is, and the strip it stands in: the chip with `XS` above and below it.
pub(super) const TAB_CHIP: f32 = 24.0;
pub(super) const TAB_STRIP: f32 = TAB_CHIP + 2.0 * design::XS;

/// The least width that chips give way to when the strip is full (a name can still be read), and the most one grows to for a long name.
const LEAST: f32 = 72.0;
const MOST: f32 = 200.0;

/// How many letters of a title are laid out. What the chip cannot show is cut by the layout (`truncate`); this bound is only so that the title of a page that sent a book is not shaped whole.
const TITLE_LETTERS: usize = 96;

/// The names a strip's chips are known by to a script: `chip` for the chip (`native-tab`: `native-tab-3`, and its name `native-tab-name-3`) and `close` for its close (`native-tab-close-3`).
#[derive(Clone, Copy)]
pub(super) struct Names {
    pub chip: &'static str,
    pub close: &'static str,
}

/// The words of a chip: the start of the title, whole clusters only.
pub(super) fn title_of(label: &str) -> &str {
    crate::graphemes::head(label, TITLE_LETTERS)
}

/// The chips of a strip, in a row of their own that is as wide as the strip leaves it: the plus and the chip that goes to the agent's browser stand after the row, not in it, so that a pane with
/// more tabs than fit never pushes them out of reach. Where the chips would be narrower than `LEAST` the row scrolls sideways, as the window's own strip does (`bar.rs`), and the chip in front
/// is brought into view when the tab in front changes or a tab is opened or closed; what the person scrolls to stays until then.
#[derive(Default)]
pub(super) struct Row {
    scroll: gpui_kit::ScrollHandle,
    /// The place of the chip in front, and how many chips there were, when the row was last scrolled to the one in front.
    kept: std::cell::Cell<Option<(Option<usize>, usize)>>,
}

impl Row {
    /// The row of `chips`, `front` being the place of the one that the pane shows.
    pub(super) fn of(&self, id: &'static str, front: Option<usize>, chips: Vec<gpui_kit::AnyElement>) -> impl IntoElement {
        if self.kept.get() != Some((front, chips.len())) {
            if let Some(front) = front {
                self.scroll.scroll_to_item(front);
            }
            // The handle learns that the row scrolls in the frame that first draws it, and a request that comes before that is dropped: it is made again until the row has been drawn once.
            if self.scroll.bounds().size.width > px(0.0) {
                self.kept.set(Some((front, chips.len())));
            }
        }
        // The row is as tall as the strip and reaches `XS` past the chips on each side, and the margin takes the same back: what lifts the chip in front off the pane (its shadow) is not clipped by the
        // row, and the chips stand where they stood.
        div()
            .id(id)
            .h(px(TAB_STRIP))
            .min_w_0()
            .px(px(design::XS))
            .mx(px(-design::XS))
            .flex()
            .items_center()
            .gap(px(design::XS))
            .overflow_x_scroll()
            .track_scroll(&self.scroll)
            .children(chips)
    }
}

/// The chip of tab `n`, called `label`, `front` when it is the one that the pane shows. A press on it is `on_select`, a press on its close is `on_close`.
pub(super) fn tab_chip(
    names: Names,
    n: usize,
    label: &str,
    front: bool,
    theme: Theme,
    on_select: impl Fn(&ClickEvent, &mut Window, &mut gpui_kit::App) + 'static,
    on_close: impl Fn(&ClickEvent, &mut Window, &mut gpui_kit::App) + 'static,
) -> gpui_kit::AnyElement {
    let group = SharedString::from(format!("{}-group-{n}", names.chip));
    // The chip is lit when the pointer is on it and the one in front is picked up, so the close is one step further than either (`lifted`).
    let close = controls::tab_close((names.close, n), theme, TAB_CHIP).on(if front { Tone::Floating } else { Tone::Raised }).lifted();
    let close = if super::super::bar::close_at_rest(front, false) { close } else { close.shown_with(group.clone()) };
    let chip = div()
        .id((names.chip, n))
        .group(group)
        .h(px(TAB_CHIP))
        .min_w(px(LEAST))
        .max_w(px(MOST))
        .flex_shrink(1.0)
        .pl(px(controls::MD))
        .pr(px(design::XS))
        .flex()
        .items_center()
        .gap(px(design::XS))
        .shaped(Form::Press)
        .text_size(px(12.0))
        .cursor_pointer()
        .text_color(if front { theme.text } else { theme.text_dim })
        .when(front, |chip| chip.picked_pill(&theme))
        .when(!front, |chip| chip.lit_shaped(&theme, Lit::Tab))
        .on_click(on_select)
        .child(probe::named(div().flex_1().min_w_0().truncate().child(SharedString::from(title_of(label).to_string())), move || format!("{}-name-{n}", names.chip)))
        .child(probe::named(close.on_click(on_close), move || format!("{}-{n}", names.close)));
    probe::named(chip, move || format!("{}-{n}", names.chip)).into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_title_is_cut_between_clusters_and_never_through_one() {
        let family = "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}\u{200D}\u{1F466}";
        let long = format!("{}{family}tail", "a".repeat(TITLE_LETTERS - 3));
        let cut = title_of(&long);
        assert!(cut.chars().count() <= TITLE_LETTERS, "a bound on the letters laid out: {}", cut.chars().count());
        assert!(cut.ends_with('a'), "the family that does not fit is left out whole, not cut into its members: {cut:?}");
        assert_eq!(title_of("Example Domain"), "Example Domain", "a short title is the title");
    }
}
