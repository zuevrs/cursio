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
//! it is not: with nothing put away it draws nothing at all. A chip that comes into the strip moves in over 0.15 s where motion is wanted
//! (`widgets::moves`), and the chips over the line that the person types on turn see-through, as a float does (`SEE_THROUGH`).

use super::frame::{FloatLook, float_fill};
use super::model::{self, Corner, INSET, NARROW, SEE_THROUGH_MS, float_rect};
use super::put_away::{DraggedChip, corner_of};
use super::*;
use crate::design::{self, Tone};

/// How tall a chip is: 30 points, as high as the capsules of the floating taskbar of Rex Beta (his A1046d; it was 26). It holds words, so it is a rectangle of the ladder of corners.
/// The ladder steps from `design::R_SMALL` to `R_CONTROL` at 28 points and the chip keeps the small corner it had, because that item moved the numbers and nothing else.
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
const CHIP_TILE: f32 = 18.0;
/// The room that a chip keeps between its hairline and its tile.
const CHIP_PAD_L: f32 = 5.0;
/// How long a chip takes to come into the strip, and how far under its place it sets out.
const ARRIVE: Duration = Duration::from_millis(150);
const ARRIVE_RISE: f32 = 8.0;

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
/// the last place, at the end that is far from the corner, is a `+N` chip for the others. None where there is nothing to put (no chip) or no room even for the `+N` chip.
pub(in crate::workspace) fn plan_at(area: Rect, count: usize, avoid: &[Rect], corner: Corner, heads: f32) -> Option<Plan> {
    if count == 0 {
        return None;
    }
    let band = row_at(area, corner, heads);
    let at_left = corner.at_left();
    let (left, right) = free_stretches(band, avoid).into_iter().max_by(|a, b| {
        let by_width = (a.1 - a.0).total_cmp(&(b.1 - b.0));
        by_width.then(if at_left { b.0.total_cmp(&a.0) } else { a.0.total_cmp(&b.0) })
    })?;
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

/// A chip that came into the strip lately: its pane, when, and the number of the run (an animation is keyed by it).
#[derive(Clone, Copy, Debug, PartialEq)]
struct Arrival {
    pane: PaneId,
    began: Instant,
    number: u64,
}

/// What the move of a chip keeps between two frames. It lives in the window's keyed state, so that the workspace has no field for it.
#[derive(Default)]
struct Memory {
    /// The tab in front on the last frame, and the panes that had a chip on it.
    seen: Option<(u64, Vec<PaneId>)>,
    runs: Vec<Arrival>,
    count: u64,
}

impl Memory {
    /// Looks at a frame: a chip that was not in the strip of this tab on the frame before begins a run; a run is dropped after `ARRIVE` and when
    /// another tab comes to the front. The first frame, and a tab that was not in front, have nothing to come from: what is there stands still.
    fn look(&mut self, tab: u64, chips: &[PaneId], now: Instant) {
        self.runs.retain(|run| now.saturating_duration_since(run.began) < ARRIVE);
        match self.seen.take() {
            Some((was_tab, was)) if was_tab == tab => {
                for pane in chips.iter().filter(|pane| !was.contains(pane)) {
                    self.count += 1;
                    self.runs.retain(|run| run.pane != *pane);
                    self.runs.push(Arrival { pane: *pane, began: now, number: self.count });
                }
            }
            _ => self.runs.clear(),
        }
        self.seen = Some((tab, chips.to_vec()));
    }

    /// The runs that are on at `now`.
    fn running(&self, now: Instant) -> Vec<Arrival> {
        self.runs.iter().copied().filter(|run| now.saturating_duration_since(run.began) < ARRIVE).collect()
    }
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

    /// The chips that came into the strip a moment ago, and the frame looked at (`Memory::look`). None where motion is not wanted (`widgets::moves`).
    fn chip_arrivals(&self, tab: u64, chips: &[PaneId], window: &mut Window, cx: &mut Context<Self>) -> Vec<Arrival> {
        if !widgets::moves() {
            return Vec::new();
        }
        let memory = window.use_keyed_state("float-strip-memory", cx, |_, _| Memory::default());
        let now = widgets::now();
        memory.update(cx, |memory, _| memory.look(tab, chips, now));
        memory.read(cx).running(now)
    }

    /// The strip of `tab` over its panes: one chip for each float that is put away, in one row at the corner that the setting names, and nothing at all where none is. It stands
    /// over the frames of the floats, but clear of them, so that a chip is never under one. While a chip is carried the four quarters of the panes stand under it to take it
    /// (`render_put_away_zones`), and they are drawn from here too.
    pub(in crate::workspace) fn render_float_strip(&self, tab: &Tab, area: Rect, window: &mut Window, cx: &mut Context<Self>) -> Vec<gpui_kit::AnyElement> {
        let chips = self.chips(tab, cx);
        let panes: Vec<PaneId> = chips.iter().map(|chip| chip.pane).collect();
        // Looked at on every frame, also when there is no chip, so that the first chip that comes is seen to come.
        let arrivals = self.chip_arrivals(tab.id, &panes, window, cx);
        // The strip of every tab stands at the one corner (`put_away_at`). Under a corner at the top the heads of the panes are the room that it leaves free: a head's own line and its height.
        let corner = corner_of(self.config.put_away_at);
        let heads = one_row::PANE_EDGE + design::pane_head().height;
        let Some(plan) = plan_at(area, chips.len(), &self.strip_avoids(tab, area), corner, heads) else { return Vec::new() };
        let now = widgets::now();
        let since = self.float.typed.get().map(|at| now.saturating_duration_since(at).as_millis() as u64);
        let typing = self.typing_box(tab, cx);
        let clear_at = |rect: Rect| clearness_of(Rect::new(plan.row.x + rect.x, plan.row.y + rect.y, rect.w, rect.h), typing, since);
        let hidden: Vec<PaneId> = panes[plan.chips.len()..].to_vec();
        let mut see_through = false;
        let mut strip = div().absolute().left(px(plan.row.x)).top(px(plan.row.y)).w(px(plan.row.w)).h(px(plan.row.h));
        for (chip, rect) in chips.into_iter().zip(plan.chips.iter().copied()) {
            let clear = clear_at(rect);
            see_through |= clear < 1.0;
            let arrival = arrivals.iter().copied().find(|arrival| arrival.pane == chip.pane);
            strip = strip.child(self.render_chip(chip, rect, area, clear, arrival, cx));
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
    /// clear it is, and `arrival` its move when it has just come. A chip can be carried to another corner of the `area` of the panes (the strip goes there when it is let go), and a chip
    /// that another is let go over takes that drop the same way, because the zones of the panes are under it.
    fn render_chip(&self, chip: Chip, rect: Rect, area: Rect, clear: f32, arrival: Option<Arrival>, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let id = chip.pane;
        let FloatLook { name, tint, face, status } = chip.look;
        // What asks for the person (it asks, it failed, it stopped at a limit) rings its chip in the colour of its dot: seen from the strip without
        // reading the tile's corner.
        let ring = status.filter(|status| matches!(status, mark::Status::Needs | mark::Status::Failed | mark::Status::Limit)).map(|status| status.colour(theme));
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
            .gap(px(6.0))
            .pl(px(CHIP_PAD_L))
            .pr(px(8.0))
            .rounded(px(design::R_SMALL))
            .bg(fill)
            .border_1()
            .border_color(ring.unwrap_or_else(|| design::edge_on(&theme, fill)))
            .shadow(design::shadow(&theme, Tone::Raised))
            .cursor_pointer()
            .hover(move |style| style.bg(hover))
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
        let chip = probe::named(chip, move || format!("float-chip-{id}"));
        match arrival {
            // The chip comes up from a little below its place and clears as it comes.
            Some(run) => chip
                .with_animation(("float-chip-arrive", (run.number << 16) | u64::from(id)), Animation::new(ARRIVE), move |chip, done| {
                    let way = widgets::settle(done);
                    chip.top(px(rect.y + (1.0 - way) * ARRIVE_RISE)).opacity(clear * way)
                })
                .into_any_element(),
            None => chip.into_any_element(),
        }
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
            .rounded(px(design::R_SMALL))
            .bg(fill)
            .border_1()
            .border_color(design::edge_on(&theme, fill))
            .shadow(design::shadow(&theme, Tone::Raised))
            .cursor_pointer()
            .hover(move |style| style.bg(hover))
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
    fn a_chip_is_30_high_and_two_chips_stand_8_apart_the_numbers_of_the_taskbar_of_rex_beta() {
        // His A1046d. The numbers are written out here on purpose: the other tests of this file read `CHIP_H` and `CHIP_GAP` and would pass at any value.
        assert_eq!((CHIP_H, CHIP_GAP), (30.0, 8.0));
        let plan = plan(area(), 2, &[]).expect("a strip");
        assert_eq!((plan.row.h, plan.chips[0].h), (30.0, 30.0));
        assert_eq!(plan.chips[1].x - plan.chips[0].right(), 8.0, "two chips are 8 apart");
        assert_eq!(row_in(area()).bottom(), area().bottom() - INSET, "the foot of the row is where it was: only its top moved up by the 4 points");
        assert_eq!(row_in(area()).y, area().bottom() - INSET - 30.0);
    }

    #[test]
    fn the_tile_stands_in_the_chip_with_as_much_room_above_and_under_it_as_at_its_left() {
        // The hairline takes one point on each side: (30 - 2 - 18) / 2 = 5, and the chip keeps 5 at its left. The tile and its dot sit square in the chip.
        assert_eq!((CHIP_H - 2.0 - CHIP_TILE) / 2.0, CHIP_PAD_L);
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
        assert_eq!(plan(area(), 1, &[Rect::new(0.0, 0.0, 1000.0, 740.0)]), None, "a float over the whole foot leaves none");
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
    fn a_chip_over_the_line_that_is_typed_on_is_see_through_for_a_while() {
        let chip = Rect::new(12.0, 700.0, CHIP_W, CHIP_H);
        let typing = Rect::new(20.0, 706.0, 8.0, 16.0);
        assert_eq!(clearness_of(chip, Some(typing), Some(100)), model::SEE_THROUGH);
        assert_eq!(clearness_of(chip, Some(typing), Some(SEE_THROUGH_MS)), 1.0, "clear again after the last key");
        assert_eq!(clearness_of(chip, Some(Rect::new(500.0, 300.0, 8.0, 16.0)), Some(100)), 1.0, "a line that it does not cover");
        assert_eq!(clearness_of(chip, None, Some(100)), 1.0, "a float has the keyboard: nothing is typed under the chips");
        assert_eq!(clearness_of(chip, Some(typing), None), 1.0, "nothing was typed yet");
    }

    #[test]
    fn a_chip_that_comes_has_a_run_of_its_own_and_what_was_there_stands_still() {
        let mut memory = Memory::default();
        let start = Instant::now();
        let after = |millis: u64| start + Duration::from_millis(millis);
        memory.look(1, &[], start);
        assert!(memory.running(start).is_empty(), "the first frame has nothing to come from");
        memory.look(1, &[5], after(10));
        assert_eq!(memory.running(after(10)).iter().map(|run| run.pane).collect::<Vec<_>>(), vec![5], "a chip that was not there comes");
        let number = memory.running(after(10))[0].number;
        // Looking again keeps the run and its number, so that the animation is not begun again.
        memory.look(1, &[5], after(60));
        assert_eq!(memory.running(after(60))[0].number, number);
        // A second chip comes while the first is on its way: each has its own run.
        memory.look(1, &[5, 6], after(80));
        assert_eq!(memory.running(after(80)).len(), 2);
        // The run ends after its time, and a chip that was there stays still.
        let end = ARRIVE.as_millis() as u64;
        memory.look(1, &[5, 6], after(10 + end + 5));
        assert_eq!(memory.running(after(10 + end + 5)).iter().map(|run| run.pane).collect::<Vec<_>>(), vec![6]);
        memory.look(1, &[5, 6], after(80 + end + 5));
        assert!(memory.running(after(80 + end + 5)).is_empty());
    }

    #[test]
    fn another_tab_in_front_has_no_chips_that_come_and_the_chips_of_the_tab_before_are_dropped() {
        let mut memory = Memory::default();
        let start = Instant::now();
        memory.look(1, &[], start);
        memory.look(1, &[5], start + Duration::from_millis(5));
        memory.look(2, &[7], start + Duration::from_millis(10));
        assert!(memory.running(start + Duration::from_millis(10)).is_empty(), "the tab that comes to the front stands as it is");
        memory.look(1, &[5], start + Duration::from_millis(20));
        assert!(memory.running(start + Duration::from_millis(20)).is_empty(), "and so does the one that comes back");
    }
}
