//! The strip of chips along the foot of a tab (`b681`, after Rex's floating taskbar): one small chip for each float that is put away, standing in ONE
//! quiet row at the bottom edge of the panes, at the left, or at the corner that `put_away_at` says (`put_away.rs`, b4149): the same row at the right, and at
//! a corner at the top under the heads of the panes. A chip says what the pane is called and how it stands (the dot of its tile, the head's own: a pane that
//! asks for the person asks from the strip too); a press on it brings the float back to the box it had, a right press opens its small menu
//! (`Workspace::open_chip_menu`), and a chip that is carried and let go over another quarter of the panes takes the strip to that corner. When the room along the
//! strip is short the row never grows a second line: what does not fit is one `+N` chip, at the end of the row that is far from the corner, whose
//! press lists the panes that are hidden (`Workspace::open_more_chips_menu`).
//!
//! What is arithmetic is at the top and pinned by its own tests (`plan_at`: where the chips stand, which of them are a `+N`); what the window draws is
//! `render_float_strip`, called from `render_floats` and from nowhere else, so that there is one place where the strip is drawn and one place where
//! it is not: with nothing put away it draws nothing at all. A chip is where a float folds to and opens out from as one card (`morph.rs`; it has no move of its own), and the
//! chips over the line that the person types on turn see-through, as a float does (`SEE_THROUGH`).

use super::cast;
use super::frame::{FloatLook, float_fill};
use super::model::{self, Corner, INSET, NARROW, SEE_THROUGH_MS, float_rect};
use super::put_away::{DraggedChip, corner_of};
use super::*;
use crate::design::{self, Form, Shaped, Surface as _};

/// How tall a chip is: 30 points, as high as the capsules of the floating taskbar of Rex Beta (his A1046d; it was 26). It holds words, so it is a rectangle of the ladder of corners.
/// The family steps from a chip's corner to a control's at 28 points and the chip keeps the small corner it had, because that item moved the numbers and nothing else.
pub(in crate::workspace) const CHIP_H: f32 = 30.0;
/// How wide a chip is, and the least it is made when the room is short: 176 and 76 points, as the capsules of the floating taskbar of Rex Beta are made (`FloatingTaskbarLayout`; ours were 148 and 96, b4150).
/// Its height of 30, the gap of 8 and the inset of 12 were the taskbar's already.
pub(in crate::workspace) const CHIP_W: f32 = 176.0;
pub(in crate::workspace) const CHIP_MIN_W: f32 = 76.0;
/// The air between two chips, and between a chip and a float that stands beside it: 8 points, the gap of the same taskbar (his A1046d; it was 6).
pub(in crate::workspace) const CHIP_GAP: f32 = 8.0;
/// How wide the `+N` chip is: a sign and a digit or two.
pub(in crate::workspace) const MORE_W: f32 = 40.0;
/// The tile in a chip: the head's, a little smaller, so that the dot at its corner is the head's dot. In a chip of 30 points, 28 inside its hairline, it has 5 above it and 5 under it,
/// which is what the chip keeps at its left (`CHIP_PAD_L`); in the chip of 26 it had 3 above and under it and 5 at its left.
pub(super) const CHIP_TILE: f32 = 18.0;
/// The size of the name in a chip, which a card on its way takes towards the head's (`HEAD_NAME_SIZE`).
pub(super) const CHIP_NAME_SIZE: f32 = 12.0;
/// What the tile of a chip is called to the window's element state, which the card on its way keeps for its tile (so that the work of a pane does not begin again where the card turns into the chip).
pub(super) const CHIP_MARK: &str = "float-chip-mark";
/// The room that a chip keeps between its hairline and its tile.
pub(super) const CHIP_PAD_L: f32 = 5.0;
/// The room between a chip's tile and its name, and the room after its name: said here for the chip and for the card that carries the same two marks while it folds into a chip or opens out of one (`morph.rs`).
pub(super) const CHIP_MARKS_GAP: f32 = 6.0;
pub(super) const CHIP_PAD_R: f32 = 8.0;

/// What one chip says: the pane it stands for, and how that pane shows itself (`FloatLook`, the head's own).
pub(in crate::workspace) struct Chip {
    pub pane: PaneId,
    pub look: FloatLook,
}

/// Where the strip stands: the row along the foot that holds it, the chips that are drawn in it and the `+N` chip for the rest. The boxes are in the
/// row's own coordinates, so the row is as wide as what stands in it and a press beside it reaches the panes.
#[derive(Clone, Debug, PartialEq)]
pub(in crate::workspace) struct Plan {
    pub row: Rect,
    /// One box for each chip that is drawn, in the order of the chips; the chips after them are the ones that `more` stands for.
    pub chips: Vec<Rect>,
    /// How many chips have no room, and where the chip that says so stands.
    pub more: Option<(usize, Rect)>,
}

/// The band along an edge of `area` that the chips may stand in: as wide as the room between the insets that the floats keep. For a corner at the foot it stands where the
/// foot of a float in a bottom corner stands; for a corner at the top it stands under the heads of the panes (`heads` tall, and the strip covers none of them), the inset below them.
pub(in crate::workspace) fn row_at(area: Rect, corner: Corner, heads: f32) -> Rect {
    let y = if corner.at_top() { area.y + heads + INSET } else { area.bottom() - INSET - CHIP_H };
    Rect::new(area.x + INSET, y, (area.w - 2.0 * INSET).max(0.0), CHIP_H)
}

/// The band at the foot, where the strip stood before it could be moved.
#[cfg(test)]
pub(in crate::workspace) fn row_in(area: Rect) -> Rect {
    row_at(area, Corner::BottomLeft, 0.0)
}

/// What of `band` is free, from left to right as `(left, right)`: the stretches that no box of `avoid` crosses, with a gap of air kept from each box.
fn free_stretches(band: Rect, avoid: &[Rect]) -> Vec<(f32, f32)> {
    let mut blocked: Vec<(f32, f32)> = avoid
        .iter()
        .filter(|rect| rect.w > 0.0 && rect.y < band.bottom() && rect.bottom() > band.y)
        .map(|rect| (rect.x - CHIP_GAP, rect.right() + CHIP_GAP))
        .collect();
    blocked.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut free = Vec::new();
    let mut at = band.x;
    for (from, to) in blocked {
        if from > at {
            free.push((at, from.min(band.right())));
        }
        at = at.max(to);
    }
    if at < band.right() {
        free.push((at, band.right()));
    }
    free.retain(|(left, right)| right > left);
    free
}

/// Where the strip of `count` chips stands in the panes' `area` at `corner`, standing clear of `avoid` (the floats that are drawn); `heads` is how tall the heads of the panes are,
/// which a corner at the top stands under. All of the chips stand in ONE row, from the corner's end of the widest free stretch of the band (of two as wide, the stretch at the corner's
/// own end), each as wide as `CHIP_W` and no less than the room that is left when they share it. The first chip is the one at the corner and the others follow it towards the other
/// end, so that at a corner at the right the row is the one at the left read the other way round. When even the least width of them all does not fit, as many as fit stand in it and
/// the last place, at the end that is far from the corner, is a `+N` chip for the others. Where the floats that are drawn leave no stretch that holds even the `+N` chip (two wide floats side
/// by side, or one in a tab that is not much wider than it), the row stands over their feet: the chip is the only way back to a float that was put away, and a float's own way out, its head, is at
/// its top and is never in a band that is 30 points above its foot. None where there is nothing to put (no chip) or the band itself has no room even for the `+N` chip.
pub(in crate::workspace) fn plan_at(area: Rect, count: usize, avoid: &[Rect], corner: Corner, heads: f32) -> Option<Plan> {
    if count == 0 {
        return None;
    }
    let band = row_at(area, corner, heads);
    let at_left = corner.at_left();
    let widest = free_stretches(band, avoid).into_iter().filter(|(left, right)| right - left >= MORE_W).max_by(|a, b| {
        let by_width = (a.1 - a.0).total_cmp(&(b.1 - b.0));
        by_width.then(if at_left { b.0.total_cmp(&a.0) } else { a.0.total_cmp(&b.0) })
    });
    let (left, right) = widest.unwrap_or((band.x, band.right()));
    let room = right - left;
    let gaps = CHIP_GAP * (count - 1) as f32;
    // The box of the `at`-th chip in the row's own coordinates: the first at the corner's end of a row `row_w` wide, and each next one a chip and a gap further along.
    let chip_at = |row_w: f32, width: f32, at: usize| {
        let along = (width + CHIP_GAP) * at as f32;
        Rect::new(if at_left { along } else { row_w - along - width }, 0.0, width, CHIP_H)
    };
    if count as f32 * CHIP_MIN_W + gaps <= room {
        let width = ((room - gaps) / count as f32).clamp(CHIP_MIN_W, CHIP_W);
        let row_w = count as f32 * width + gaps;
        let chips = (0..count).map(|at| chip_at(row_w, width, at)).collect();
        return Some(Plan { row: Rect::new(if at_left { left } else { right - row_w }, band.y, row_w, CHIP_H), chips, more: None });
    }
    // Not all of them: `fit` chips, a gap and the `+N` chip, as many as the room holds at their least width.
    let fit = (0..count).rev().find(|fit| *fit as f32 * (CHIP_MIN_W + CHIP_GAP) + MORE_W <= room)?;
    let width = if fit == 0 { 0.0 } else { ((room - MORE_W - CHIP_GAP * fit as f32) / fit as f32).clamp(CHIP_MIN_W, CHIP_W) };
    let row_w = (width + CHIP_GAP) * fit as f32 + MORE_W;
    let chips = (0..fit).map(|at| chip_at(row_w, width, at)).collect();
    let more = Rect::new(if at_left { (width + CHIP_GAP) * fit as f32 } else { 0.0 }, 0.0, MORE_W, CHIP_H);
    Some(Plan { row: Rect::new(if at_left { left } else { right - row_w }, band.y, row_w, CHIP_H), chips, more: Some((count - fit, more)) })
}

/// How far a line over the foot of the tile `tile`, at its left, has to be raised so that the strip of chips (`plan`, drawn over the panes) does not cover it: `line_left` is the line's left edge in
/// the coordinates of the panes, `line_bottom` and `line_height` where it stands and how tall it is from the tile's foot. It is raised to stand a gap of air over the row, and not at all where
/// the row is not over it: beside it, under it, over another tile or at a corner at the top.
fn lift_over(plan: &Plan, tile: Rect, line_left: f32, line_bottom: f32, line_height: f32) -> f32 {
    let row = plan.row;
    let (near, far) = (tile.bottom() - row.bottom(), tile.bottom() - row.y);
    let beside = row.right() <= line_left || row.x >= tile.right();
    if beside || near >= line_bottom + line_height || far <= line_bottom { 0.0 } else { far + CHIP_GAP - line_bottom }
}

/// The plan of a strip at the foot at the left, where it stood before it could be moved.
#[cfg(test)]
pub(in crate::workspace) fn plan(area: Rect, count: usize, avoid: &[Rect]) -> Option<Plan> {
    plan_at(area, count, avoid, Corner::BottomLeft, 0.0)
}

/// How clear the chip at `rect` is: see-through while the person types and the chip covers where they type, and clear again `SEE_THROUGH_MS` after the
/// last key (the same rule as a float's, `model::clearness`).
fn clearness_of(rect: Rect, typing: Option<Rect>, since_ms: Option<u64>) -> f32 {
    model::clearness(typing.is_some_and(|typing| model::covers(rect, typing)), since_ms)
}

/// What rings a chip: a pane that asks for the person (it asks, it failed, it stopped at a limit) rings its chip in the colour of its dot, seen from the strip without reading the tile's
/// corner. None for a chip that is quiet.
pub(super) fn chip_ring(status: Option<mark::Status>, theme: Theme) -> Option<Hsla> {
    status.filter(|status| matches!(status, mark::Status::Needs | mark::Status::Failed | mark::Status::Limit)).map(|status| status.colour(theme))
}

/// The two marks that a chip is made of: the pane's tile with its dot, and its name. The chip of the strip and the label that its card wears while it folds or opens (`morph.rs`) both take
/// them from here, so that the card that turns into a chip changes none of what it says. `key` names the tile's element, one for each place that draws it.
pub(super) fn chip_marks(
    tint: widgets::Tint,
    face: widgets::Face,
    status: Option<mark::Status>,
    name: SharedString,
    theme: Theme,
    key: &'static str,
    id: PaneId,
) -> [gpui_kit::AnyElement; 2] {
    [
        div().flex_none().child(mark::tile(CHIP_TILE, tint, face, status, theme, (key, id))).into_any_element(),
        div()
            .min_w(px(0.0))
            .flex_1()
            .overflow_hidden()
            .whitespace_nowrap()
            .text_ellipsis()
            .text_size(px(CHIP_NAME_SIZE))
            .text_color(theme.text_dim)
            .child(name)
            .into_any_element(),
    ]
}

impl Workspace {
    /// The chips of the floats of `tab` that are put away, in the order they popped out.
    pub(in crate::workspace) fn chips(&self, tab: &Tab, cx: &gpui_kit::App) -> Vec<Chip> {
        self.float.minimized(tab.id).map(|float| Chip { pane: float.pane, look: self.float_look(float.pane, cx) }).collect()
    }

    /// What the strip stands clear of: the boxes of the floats that are drawn (a tab too narrow for floats docks them, and has no frame to avoid). The
    /// row of the parked panes does not stand on the strip: it stands one lane over it (`park::foot::row_top`).
    fn strip_avoids(&self, tab: &Tab, area: Rect) -> Vec<Rect> {
        let mut avoid: Vec<Rect> = Vec::new();
        if area.w >= NARROW {
            avoid.extend(self.float.drawn(tab.id).map(|float| float_rect(area, float.corner, float.size)));
        }
        avoid
    }

    /// Where the strip of `tab` stands in `area`: none where nothing is put away or no room is left (`plan_at`). The strip of every tab stands at the one corner (`put_away_at`); under a
    /// corner at the top the heads of the panes are the room that it leaves free: a head's own line and its height. The strip is drawn from this, and so is the box that a card folds to
    /// or opens out from (`morph.rs`).
    pub(super) fn strip_plan(&self, tab: &Tab, area: Rect) -> Option<Plan> {
        let corner = corner_of(self.config.put_away_at);
        let heads = one_row::PANE_EDGE + design::pane_head().height;
        plan_at(area, self.float.minimized(tab.id).count(), &self.strip_avoids(tab, area), corner, heads)
    }

    /// How far a line that stands over the foot of the tile `id`, at its left, has to be raised to stand clear of the strip of chips, which is drawn over the panes (`lift_over`). `line_left`
    /// is the line's left edge from the tile's left, `line_bottom` and `line_height` say where it stands and how tall it is from the tile's foot. None for a pane that is no tile: a float
    /// stands clear of the strip, which the plan keeps away from it. The room of the panes is the one of the frame before this, so that a strip that comes or goes is met one frame late.
    pub(in crate::workspace) fn lift_over_strip(&self, id: PaneId, line_left: f32, line_bottom: f32, line_height: f32) -> f32 {
        let (Some(tile), Some(tab)) = (self.layout.rect_of(id), self.tabs.get(self.active)) else { return 0.0 };
        self.strip_plan(tab, self.pane_room.get()).map_or(0.0, |plan| lift_over(&plan, tile, tile.x + line_left, line_bottom, line_height))
    }

    /// The strip of `tab` over its panes: one chip for each float that is put away, in one row at the corner that the setting names, and nothing at all where none is. It stands
    /// over the frames of the floats, but clear of them, so that a chip is never under one. While a chip is carried the four quarters of the panes stand under it to take it
    /// (`render_put_away_zones`), and they are drawn from here too. `plan` is where the strip stands (`strip_plan`) and `moving` the panes whose card is on its way, which have no chip yet.
    pub(in crate::workspace) fn render_float_strip(&self, tab: &Tab, area: Rect, plan: Option<Plan>, moving: &[PaneId], cx: &mut Context<Self>) -> Vec<gpui_kit::AnyElement> {
        let chips = self.chips(tab, cx);
        let panes: Vec<PaneId> = chips.iter().map(|chip| chip.pane).collect();
        let Some(plan) = plan else { return Vec::new() };
        let now = widgets::now();
        let since = self.float.typed.get().map(|at| now.saturating_duration_since(at).as_millis() as u64);
        let typing = self.typing_box(tab, cx);
        let clear_at = |rect: Rect| clearness_of(Rect::new(plan.row.x + rect.x, plan.row.y + rect.y, rect.w, rect.h), typing, since);
        let hidden: Vec<PaneId> = panes[plan.chips.len()..].to_vec();
        let mut see_through = false;
        let mut strip = div().absolute().left(px(plan.row.x)).top(px(plan.row.y)).w(px(plan.row.w)).h(px(plan.row.h));
        for (chip, rect) in chips.into_iter().zip(plan.chips.iter().copied()) {
            if moving.contains(&chip.pane) {
                continue;
            }
            let clear = clear_at(rect);
            see_through |= clear < 1.0;
            strip = strip.child(self.render_chip(chip, rect, area, clear, cx));
        }
        if let Some((count, rect)) = plan.more {
            let clear = clear_at(rect);
            see_through |= clear < 1.0;
            strip = strip.child(self.render_more(count, hidden, rect, area, clear, cx));
        }
        if see_through {
            self.float_repaint(SEE_THROUGH_MS.saturating_sub(since.unwrap_or(0)), cx);
        }
        let mut layer = self.render_put_away_zones(area, cx);
        layer.push(probe::named(strip, || "float-strip".to_string()).into_any_element());
        layer
    }

    /// One chip at `rect` of the strip: the pane's tile with its dot, and its name. It lies over the panes and takes the press itself. `clear` is how
    /// clear it is. A chip can be carried to another corner of the `area` of the panes (the strip goes there when it is let go), and a chip
    /// that another is let go over takes that drop the same way, because the zones of the panes are under it.
    fn render_chip(&self, chip: Chip, rect: Rect, area: Rect, clear: f32, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let id = chip.pane;
        let FloatLook { name, tint, face, status } = chip.look;
        let ring = chip_ring(status, theme);
        let fill = float_fill(&theme);
        let hover = Hsla { a: 1.0, ..crate::theme::over(theme.pill_hover, fill) };
        let tip = widgets::tip_with(name.clone(), tr!("Show pane").to_string(), theme);
        let label = SharedString::from(name);
        // While a pane is carried no chip blocks the pointer: the zones of the panes under it take the drop, as under the frame of a float.
        let carried = self.carrying.is_some();
        let chip = div()
            .id(("float-chip", id))
            .absolute()
            .left(px(rect.x))
            .top(px(rect.y))
            .w(px(rect.w))
            .h(px(rect.h))
            .flex()
            .items_center()
            .gap(px(CHIP_MARKS_GAP))
            .pl(px(CHIP_PAD_L))
            .pr(px(CHIP_PAD_R))
            .shaped(Form::Chip)
            .bg(fill)
            .shadow(cast::chip_cast(&theme).shadow())
            .edged(ring.unwrap_or_else(|| design::edge_on(&theme, fill)))
            .cursor_pointer()
            .map(|chip| crate::controls::fade_fill(chip, hover))
            .when(!carried, |chip| chip.occlude())
            .when(clear < 1.0, |chip| chip.opacity(clear))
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
            // Carried, a chip takes the whole strip with it: where it is let go over the panes is the corner that the strip goes to (`put_away.rs`). What follows the pointer is the chip of a tab's
            // strip lifted, as high as this one, which draws its frame once for every chip that is carried.
            .on_drag(DraggedChip { label: label.clone() }, move |dragged, _, _, cx| cx.new(|_| crate::tabs::TabGhost::new(dragged.label.clone(), theme).of_chip(CHIP_H)))
            .on_drop(cx.listener(move |this, _: &DraggedChip, window, cx| this.drop_chip(area, window, cx)))
            .children(chip_marks(tint, face, status, label, theme, CHIP_MARK, id));
        probe::named(chip, move || format!("float-chip-{id}")).into_any_element()
    }

    /// The `+N` chip at `rect`: `count` floats that are put away have no room in the row, and a press lists them (`hidden`, in the order of the chips). A chip that is carried and let go
    /// over it is let go over the panes at that point (`area` is theirs).
    fn render_more(&self, count: usize, hidden: Vec<PaneId>, rect: Rect, area: Rect, clear: f32, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let fill = float_fill(&theme);
        let hover = Hsla { a: 1.0, ..crate::theme::over(theme.pill_hover, fill) };
        let title = tr_n!(count, "{n} more floating pane", "{n} more floating panes");
        let carried = self.carrying.is_some();
        let more = div()
            .id("float-strip-more")
            .absolute()
            .left(px(rect.x))
            .top(px(rect.y))
            .w(px(rect.w))
            .h(px(rect.h))
            .flex()
            .items_center()
            .justify_center()
            .shaped(Form::Chip)
            .bg(fill)
            .shadow(cast::chip_cast(&theme).shadow())
            .edged(design::edge_on(&theme, fill))
            .cursor_pointer()
            .map(|more| crate::controls::fade_fill(more, hover))
            .when(!carried, |more| more.occlude())
            .when(clear < 1.0, |more| more.opacity(clear))
            .tooltip(widgets::tip_with(title, tr!("Show one").to_string(), theme))
            .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                cx.stop_propagation();
                this.open_more_chips_menu(hidden.clone(), event.position(), window, cx);
            }))
            .on_drop(cx.listener(move |this, _: &DraggedChip, window, cx| this.drop_chip(area, window, cx)))
            .text_size(px(12.0))
            .text_color(theme.text_dim)
            .child(SharedString::from(format!("+{count}")));
        probe::named(more, || "float-strip-more".to_string()).into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn area() -> Rect {
        Rect::new(0.0, 40.0, 1000.0, 700.0)
    }

    fn bottom_right() -> Rect {
        float_rect(area(), Corner::BottomRight, None)
    }

    fn bottom_left() -> Rect {
        float_rect(area(), Corner::BottomLeft, None)
    }

    /// The boxes of a plan in the area's own coordinates.
    fn placed(plan: &Plan) -> Vec<Rect> {
        plan.chips.iter().chain(plan.more.iter().map(|(_, rect)| rect)).map(|rect| Rect::new(plan.row.x + rect.x, plan.row.y + rect.y, rect.w, rect.h)).collect()
    }

    fn crosses(a: Rect, b: Rect) -> bool {
        a.x < b.right() && b.x < a.right() && a.y < b.bottom() && b.y < a.bottom()
    }

    #[test]
    fn nothing_put_away_is_no_strip() {
        assert_eq!(plan(area(), 0, &[]), None);
    }

    #[test]
    fn the_row_stands_where_the_foot_of_a_float_in_a_bottom_corner_stands() {
        let row = row_in(area());
        assert_eq!((row.x, row.w, row.h), (INSET, 1000.0 - 2.0 * INSET, CHIP_H));
        assert_eq!(row.bottom(), bottom_left().bottom(), "the chips and a float of the bottom corner share one line at the foot");
    }

    #[test]
    fn chips_stand_one_after_the_other_from_the_left_at_their_own_width_in_a_row_that_holds_just_them() {
        let plan = plan(area(), 3, &[]).expect("a strip");
        assert_eq!(plan.more, None);
        assert_eq!(plan.chips.len(), 3);
        assert_eq!((plan.chips[0].x, plan.chips[0].w, plan.chips[0].h), (0.0, CHIP_W, CHIP_H));
        assert_eq!(plan.chips[1].x, CHIP_W + CHIP_GAP);
        assert_eq!(plan.chips[2].x, 2.0 * (CHIP_W + CHIP_GAP));
        assert!(plan.chips.windows(2).all(|pair| pair[0].right() + CHIP_GAP <= pair[1].x + 0.01), "a gap of air between two chips");
        assert_eq!((plan.row.x, plan.row.y), (INSET, row_in(area()).y), "from the left of the foot");
        assert_eq!(plan.row.w, plan.chips[2].right(), "the row is as wide as the chips: a press beside it reaches the panes");
    }

    #[test]
    fn a_narrow_row_shares_its_room_and_no_chip_is_less_than_the_least() {
        // A row that holds 3 chips at the least width with their gaps, and not 3 at the most: it shares what is left, and each chip is still wider than the least and narrower than the most.
        let (least, most) = (3.0 * CHIP_MIN_W + 2.0 * CHIP_GAP, 3.0 * CHIP_W + 2.0 * CHIP_GAP);
        let area = Rect::new(0.0, 0.0, (least + most) / 2.0 + 2.0 * INSET, 400.0);
        let plan = plan(area, 3, &[]).expect("a strip");
        assert_eq!(plan.more, None, "all three fit");
        assert!(plan.chips.iter().all(|chip| chip.w < CHIP_W && chip.w >= CHIP_MIN_W), "{:?}", plan.chips);
        assert!(plan.row.right() <= area.right() - INSET + 0.01, "three chips fit in the row: {plan:?}");
    }

    #[test]
    fn the_strip_stands_clear_of_the_floats_that_are_drawn() {
        // A float in the bottom right: the chips take the stretch of the foot at its left.
        let plan = plan(area(), 3, &[bottom_right()]).expect("a strip");
        assert_eq!(plan.more, None);
        for rect in placed(&plan) {
            assert!(!crosses(rect, bottom_right()), "{rect:?} stands under the float {:?}", bottom_right());
            assert!(bottom_right().x - (rect.x + rect.w) >= CHIP_GAP - 0.01, "air between the last chip and the float");
        }
        // A float in the bottom left: they begin after it.
        let plan = plan_of(3, &[bottom_left()]);
        assert!(plan.row.x >= bottom_left().right() + CHIP_GAP - 0.01, "{plan:?}");
        // A float in a top corner is not on the foot: nothing to keep clear of.
        let top = float_rect(area(), Corner::TopRight, None);
        assert_eq!(super::plan(area(), 3, &[top]), super::plan(area(), 3, &[]));
    }

    fn plan_of(count: usize, avoid: &[Rect]) -> Plan {
        plan(area(), count, avoid).expect("a strip")
    }

    #[test]
    fn two_floats_on_the_foot_leave_the_stretch_between_them_and_what_does_not_fit_is_a_more_chip() {
        let between = plan_of(2, &[bottom_left(), bottom_right()]);
        assert_eq!((between.chips.len(), between.more), (2, None), "two chips fit in the middle");
        assert!(placed(&between).iter().all(|rect| !crosses(*rect, bottom_left()) && !crosses(*rect, bottom_right())));
        // The stretch is 1000 - 24 - 2 * 380 - 2 * 8 = 200 wide: two chips at the least width and their gap fit in it, and three do not, so that one chip with the `+2` chip is what it holds.
        let three = plan_of(3, &[bottom_left(), bottom_right()]);
        assert_eq!(three.chips.len(), 1, "{three:?}");
        assert_eq!(three.more.map(|(count, _)| count), Some(2));
        assert!(placed(&three).iter().all(|rect| !crosses(*rect, bottom_left()) && !crosses(*rect, bottom_right())));
    }

    #[test]
    fn what_does_not_fit_is_one_more_chip_in_the_same_row_and_never_a_second_row() {
        // The room, inside the insets, that `chips` chips need at the least width with their gaps, and that the same number of chips and the `+N` chip need. The widths are the constants' (b4150 moved them).
        let all_least = |chips: usize| chips as f32 * CHIP_MIN_W + chips.saturating_sub(1) as f32 * CHIP_GAP;
        let with_more = |chips: usize| chips as f32 * (CHIP_MIN_W + CHIP_GAP) + MORE_W;
        // One point short of the room that all three need.
        let narrow = Rect::new(0.0, 0.0, all_least(3) - 1.0 + 2.0 * INSET, 600.0);
        let plan = plan(narrow, 3, &[]).expect("a strip");
        let (count, more) = plan.more.expect("three chips do not fit in the room that they need, less a point");
        assert_eq!(count, 3 - plan.chips.len(), "the `+N` is exactly the chips that were left out");
        assert_eq!(more.w, MORE_W);
        assert!(plan.chips.iter().all(|chip| chip.y == more.y && chip.y == 0.0 && chip.h == CHIP_H && chip.w >= CHIP_MIN_W), "one row: {plan:?}");
        assert!(more.x >= plan.chips.last().map_or(0.0, |chip| chip.right() + CHIP_GAP) - 0.01, "the `+N` chip stands after the last chip");
        assert!(plan.row.right() <= narrow.right() - INSET + 0.01 && plan.row.x >= INSET, "inside the insets: {plan:?}");
        // The narrower the room, the fewer chips stand: the number that does is the most the room holds, and the rest is the `+N`. Each room here is just what that number of chips needs.
        let mut fit = Vec::new();
        for room in [with_more(0), with_more(1), with_more(2), all_least(3)] {
            let plan = super::plan(Rect::new(0.0, 0.0, room + 2.0 * INSET, 600.0), 3, &[]).expect("a strip");
            fit.push((plan.chips.len(), plan.more.map(|(count, _)| count)));
        }
        assert_eq!(fit, vec![(0, Some(3)), (1, Some(2)), (2, Some(1)), (3, None)]);
    }

    #[test]
    fn a_row_with_room_for_nothing_is_no_strip() {
        assert_eq!(plan(Rect::new(0.0, 0.0, 60.0, 600.0), 2, &[]), None, "36 points hold not even the `+N` chip");
    }

    #[test]
    fn a_float_over_the_whole_foot_does_not_take_the_strip_with_it() {
        // Mended to the new fact (a float that is put away is never lost): this was the second line of `a_row_with_room_for_nothing_is_no_strip` and said that a float over the whole foot
        // leaves no strip. The chip of a float that was put away is the only way back to it, so the row now stands over the float's foot, as far from its head as the float is tall.
        let over = Rect::new(0.0, 0.0, 1000.0, 740.0);
        let plan = plan(area(), 1, &[over]).expect("the chip is not lost under a float");
        assert_eq!((plan.chips.len(), plan.more), (1, None));
        assert!(plan.row.x >= INSET - 0.01 && plan.row.right() <= area().right() - INSET + 0.01, "inside the insets: {plan:?}");
        // Two floats as wide as a float may be, side by side, leave no stretch either: three chips are all there, as chips or as the `+N` chip.
        let wide = |corner| float_rect(area(), corner, Some(model::Size { w: model::MAX_W_SHARE, h: 0.4 }));
        let both = [wide(Corner::BottomLeft), wide(Corner::BottomRight)];
        let plan = plan_of(3, &both);
        assert_eq!(plan.chips.len() + plan.more.map_or(0, |(count, _)| count), 3, "{plan:?}");
        let heads: Vec<Rect> = both.iter().map(|float| Rect::new(float.x, float.y, float.w, model::HEAD)).collect();
        assert!(placed(&plan).iter().all(|chip| heads.iter().all(|head| !crosses(*chip, *head))), "no chip stands over a head: {plan:?}");
    }

    #[test]
    fn a_box_in_the_middle_of_the_foot_is_kept_clear_of_and_the_wider_side_is_taken() {
        // What stood there was the pile of the parked panes (260 by 140, before `design44_park_calm` put them in a row of their own over the strip): the plan
        // keeps clear of any box it is given.
        let mid = Rect::new(area().x + (area().w - 260.0) / 2.0, area().bottom() - 140.0 - 8.0, 260.0, 140.0);
        let plan = plan_of(3, &[mid]);
        assert!(placed(&plan).iter().all(|rect| !crosses(*rect, mid)), "{plan:?} under {mid:?}");
        // The two sides are as wide as each other: the left one is taken.
        assert_eq!(plan.row.x, INSET);
        // A float in the bottom left makes the right side the wider: they stand there.
        let plan = plan_of(3, &[mid, bottom_left()]);
        assert!(plan.row.x >= mid.right(), "{plan:?}");
    }

    #[test]
    fn a_line_over_the_foot_of_a_tile_is_raised_clear_of_the_strip_where_it_is_over_it_and_left_alone_where_it_is_not() {
        let left_tile = Rect::new(0.0, 40.0, 500.0, 700.0);
        let plan = plan_of(2, &[]);
        let (line_left, line_bottom, line_height) = (24.0, 22.0, 32.0);
        let lift = lift_over(&plan, left_tile, line_left, line_bottom, line_height);
        assert!(lift > 0.0, "the strip is over the foot of the tile at its left, where the line stands");
        let foot = left_tile.bottom() - (line_bottom + lift);
        assert!(foot + CHIP_GAP <= plan.row.y + 0.01, "raised, the line stands over the row with a gap of air: its foot is at {foot}, the row's top at {}", plan.row.y);
        assert!(foot + CHIP_GAP >= plan.row.y - 0.01, "and not higher than that");
        // Where the line already stands over the row it is left where it is.
        assert_eq!(lift_over(&plan, left_tile, line_left, left_tile.bottom() - plan.row.y + CHIP_GAP, line_height), 0.0);
        // A tile at the right, which the row does not reach, and a tile above the row, which it is not under.
        assert_eq!(lift_over(&plan, Rect::new(500.0, 40.0, 500.0, 700.0), 524.0, line_bottom, line_height), 0.0, "the chips end before this tile begins");
        assert_eq!(lift_over(&plan, Rect::new(0.0, 40.0, 500.0, 300.0), line_left, line_bottom, line_height), 0.0, "the row is under this tile, not over its foot");
        // A line that begins after the last chip is not under one.
        assert_eq!(lift_over(&plan, left_tile, plan.row.right() + 1.0, line_bottom, line_height), 0.0);
        // The strip at a corner at the top is not over the foot of anything that is tall.
        let top = plan_at(area(), 2, &[], Corner::TopLeft, 36.0).expect("a strip");
        assert_eq!(lift_over(&top, left_tile, line_left, line_bottom, line_height), 0.0);
    }

    #[test]
    fn a_chip_over_the_line_that_is_typed_on_is_see_through_for_a_while() {
        let chip = Rect::new(12.0, 700.0, CHIP_W, CHIP_H);
        let typing = Rect::new(20.0, 706.0, 8.0, 16.0);
        assert_eq!(clearness_of(chip, Some(typing), Some(100)), model::SEE_THROUGH);
        assert_eq!(clearness_of(chip, Some(typing), Some(SEE_THROUGH_MS)), 1.0, "clear again after the last key");
        assert_eq!(clearness_of(chip, Some(Rect::new(500.0, 300.0, 8.0, 16.0)), Some(100)), 1.0, "a line that it does not cover");
        assert_eq!(clearness_of(chip, None, Some(100)), 1.0, "a float has the keyboard: nothing is typed under the chips");
        assert_eq!(clearness_of(chip, Some(typing), None), 1.0, "nothing was typed yet");
    }
}
