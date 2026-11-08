//! The strip of chips along the foot of a tab (`b681`, after Rex's floating taskbar): one small chip for each float that is put away, standing in a
//! quiet row at the bottom edge of the panes. A chip says what the pane is called and how it stands (the dot of its tile, the head's own: a pane that
//! asks for the person asks from the strip too); a press on it brings the float back to the box it had, and a right press opens its small menu
//! (`Workspace::open_chip_menu`).
//!
//! What is arithmetic is at the top and pinned by its own tests; what the window draws is `render_float_strip`, called from `render_floats` and from
//! nowhere else, so that there is one place where the strip is drawn and one place where it is not.

use super::frame::{FloatLook, float_fill};
use super::model::INSET;
use super::*;
use crate::design::{self, Tone};

/// How tall a chip is. It holds words, so it is a rectangle of the ladder of corners (`design::R_SMALL`, which goes up to 26 points).
pub(in crate::workspace) const CHIP_H: f32 = 26.0;
/// How wide a chip is, and the least it is made when the room is short.
pub(in crate::workspace) const CHIP_W: f32 = 148.0;
pub(in crate::workspace) const CHIP_MIN_W: f32 = 96.0;
/// The air between two chips.
pub(in crate::workspace) const CHIP_GAP: f32 = 6.0;
/// The tile in a chip: the head's, a little smaller, so that the dot at its corner is the head's dot.
const CHIP_TILE: f32 = 18.0;

/// What one chip says: the pane it stands for, and how that pane shows itself (`FloatLook`, the head's own).
pub(in crate::workspace) struct Chip {
    pub pane: PaneId,
    pub look: FloatLook,
}

/// The row along the foot of `area` that the chips stand in: as wide as the room between the insets that the floats keep, and standing where the foot
/// of a float in a bottom corner stands.
pub(in crate::workspace) fn row_in(area: Rect) -> Rect {
    Rect::new(area.x + INSET, area.bottom() - INSET - CHIP_H, (area.w - 2.0 * INSET).max(0.0), CHIP_H)
}

/// The boxes of `count` chips along `row`, from its left, in the row's own coordinates: each as wide as `CHIP_W` and no less than the room that is
/// left when they share it, so that three chips are three chips in a window that is narrow.
pub(in crate::workspace) fn boxes(row: Rect, count: usize) -> Vec<Rect> {
    if count == 0 {
        return Vec::new();
    }
    let gaps = CHIP_GAP * (count - 1) as f32;
    let width = ((row.w - gaps) / count as f32).clamp(CHIP_MIN_W.min(CHIP_W), CHIP_W);
    (0..count).map(|at| Rect::new((width + CHIP_GAP) * at as f32, 0.0, width, CHIP_H)).collect()
}

impl Workspace {
    /// The chips of the floats of `tab` that are put away, in the order they popped out.
    pub(in crate::workspace) fn chips(&self, tab: &Tab, cx: &gpui_kit::App) -> Vec<Chip> {
        self.float.minimized(tab.id).map(|float| Chip { pane: float.pane, look: self.float_look(float.pane, cx) }).collect()
    }

    /// The strip of `tab` over its panes: one chip for each float that is put away, and nothing at all where none is. It stands over the frames of the
    /// floats that are drawn, so that a chip is never under one.
    pub(in crate::workspace) fn render_float_strip(&self, tab: &Tab, area: Rect, _window: &mut Window, cx: &mut Context<Self>) -> Vec<gpui_kit::AnyElement> {
        let chips = self.chips(tab, cx);
        if chips.is_empty() {
            return Vec::new();
        }
        let row = row_in(area);
        let mut strip = div().absolute().left(px(row.x)).top(px(row.y)).w(px(row.w)).h(px(row.h));
        for (chip, rect) in chips.into_iter().zip(boxes(row, self.float.minimized(tab.id).count())) {
            strip = strip.child(self.render_chip(chip, rect, cx));
        }
        vec![probe::named(strip, || "float-strip".to_string()).into_any_element()]
    }

    /// One chip at `rect` of the strip: the pane's tile with its dot, and its name. It lies over the panes and takes the press itself.
    fn render_chip(&self, chip: Chip, rect: Rect, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let id = chip.pane;
        let FloatLook { name, tint, face, status } = chip.look;
        // What asks for the person (it asks, it failed, it stopped at a limit) rings its chip in the colour of its dot: seen from the strip without
        // reading the tile's corner.
        let ring = status.filter(|status| matches!(status, mark::Status::Needs | mark::Status::Failed | mark::Status::Limit)).map(|status| status.colour(theme));
        let fill = float_fill(&theme);
        let hover = Hsla { a: 1.0, ..crate::theme::over(theme.pill_hover, fill) };
        let tip = widgets::tip_with(name.clone(), "Show pane".to_string(), theme);
        let label = SharedString::from(name);
        let chip = div()
            .id(("float-chip", id))
            .absolute()
            .left(px(rect.x))
            .top(px(rect.y))
            .w(px(rect.w))
            .h(px(rect.h))
            .flex()
            .items_center()
            .gap(px(6.0))
            .pl(px(5.0))
            .pr(px(8.0))
            .rounded(px(design::R_SMALL))
            .bg(fill)
            .border_1()
            .border_color(ring.unwrap_or(theme.card_border))
            .shadow(design::shadow(&theme, Tone::Raised))
            .cursor_pointer()
            .hover(move |style| style.bg(hover))
            .occlude()
            .tooltip(tip)
            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                cx.stop_propagation();
                this.restore_float(id, window, cx);
            }))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                    cx.stop_propagation();
                    this.open_chip_menu(id, event.position, window, cx);
                }),
            )
            .child(div().flex_none().child(mark::tile(CHIP_TILE, tint, face, status, theme, ("float-chip-mark", id))))
            .child(
                div()
                    .min_w(px(0.0))
                    .flex_1()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .text_size(px(12.0))
                    .text_color(theme.text_dim)
                    .child(label),
            );
        probe::named(chip, move || format!("float-chip-{id}")).into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn area() -> Rect {
        Rect::new(0.0, 40.0, 1000.0, 700.0)
    }

    #[test]
    fn the_row_stands_where_the_foot_of_a_float_in_a_bottom_corner_stands() {
        let row = row_in(area());
        assert_eq!((row.x, row.w, row.h), (INSET, 1000.0 - 2.0 * INSET, CHIP_H));
        let float = super::super::model::float_rect(area(), super::super::model::Corner::BottomLeft, None);
        assert_eq!(row.bottom(), float.bottom(), "the chips and a float of the bottom corner share one line at the foot");
    }

    #[test]
    fn chips_stand_one_after_the_other_from_the_left_at_their_own_width() {
        let boxes = boxes(row_in(area()), 3);
        assert_eq!(boxes.len(), 3);
        assert_eq!((boxes[0].x, boxes[0].w, boxes[0].h), (0.0, CHIP_W, CHIP_H));
        assert_eq!(boxes[1].x, CHIP_W + CHIP_GAP);
        assert_eq!(boxes[2].x, 2.0 * (CHIP_W + CHIP_GAP));
        assert!(boxes.windows(2).all(|pair| pair[0].right() + CHIP_GAP <= pair[1].x + 0.01), "a gap of air between two chips");
    }

    #[test]
    fn a_narrow_row_shares_its_room_and_no_chip_is_less_than_the_least() {
        let row = Rect::new(0.0, 0.0, 330.0, CHIP_H);
        let boxes = boxes(row, 3);
        assert!(boxes.iter().all(|chip| chip.w < CHIP_W && chip.w >= CHIP_MIN_W), "{boxes:?}");
        assert!(boxes[2].right() <= row.w + 0.01, "three chips fit in {} points: {boxes:?}", row.w);
        assert!(super::boxes(row, 0).is_empty());
    }
}
