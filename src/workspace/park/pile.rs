//! The row of chips along the foot of the panes that stands for the parked panes, and the slot that a carried pane is dropped in to park it
//! (`design44_park_calm`, his A788: «парк не красиво сделан»). The numbers are `foot.rs`'s and `glide.rs`'s; here they are drawn.
//!
//! Before it a parked pane was a tall narrow card in a pile in the middle of the foot, and the drop was a half disc that rose from the foot with a green pill
//! over it (those numbers are still `plan.rs`'s, which `park_tests.rs` pins). Now a pane that is parked is ONE CHIP, a chip of the bar's height in a row along
//! the foot: the mark of its agent, its name, and a dot of how it stands, in the dot's own colour. The chip rises two points under the pointer and a press
//! deals the pane back; it is carried by a press and a drag, as the head of a pane is. The row has no box but its chips and no pane parked is no row. The
//! drop is a quiet slot along the foot that is there only while a pane is carried: a dashed edge and the word `Park`, filled with the accent at 12 % and the word
//! in the text's ink while the pane is over it. The chips never stand on the slot: while it is there they stand one lane higher.

use super::foot::{self, Below};
use super::*;
use crate::design;
use crate::layout::Rect;
use crate::design::{Form, Shaped, Surface as _};

/// What the row remembers between two frames; it lives in the window's keyed state, so that the workspace has no field for it.
#[derive(Default)]
struct Memory {
    /// The top that the chips were last told to stand at, and the one they were drawn at on the last frame, which a new place sets out from.
    target: Option<f32>,
    top: Option<f32>,
    /// A glide that is on: where it set out from and when.
    aim: Option<(f32, Instant)>,
    /// The arrival of the newest chip that the row was taken along to (the scroll goes to the end for each, so that a pane that was just parked is seen).
    revealed: Option<u64>,
}

impl Memory {
    /// The top of the chips at `now` for a row that is to stand at `target`. A first frame, and a run where motion is not wanted, stand where they are
    /// told; a target that is not the one of the frame before sets out from where the row was drawn and glides to it over `POCKET`. Whether it is still on
    /// its way, which asks for another frame.
    fn top_at(&mut self, target: f32, now: Instant, glides: bool) -> (f32, bool) {
        if self.target.is_none_or(|was| (was - target).abs() > 0.01) {
            self.aim = self.top.filter(|_| glides).map(|from| (from, now));
            self.target = Some(target);
        }
        let top = match self.aim {
            Some((from, since)) => {
                let done = now.saturating_duration_since(since);
                if done >= glide::POCKET.time {
                    self.aim = None;
                    target
                } else {
                    foot::hop_top(from, target, glide::along(glide::POCKET, done))
                }
            }
            None => target,
        };
        self.top = Some(top);
        (top, self.aim.is_some())
    }
}

impl Workspace {
    /// What parked panes add over the panes' area: the slot while a pane that is not parked is carried, and the row of chips, or the hand while it is open.
    pub(in crate::workspace) fn render_park(&mut self, area: Rect, window: &mut Window, cx: &mut Context<Self>) -> Vec<gpui_kit::AnyElement> {
        let mut layers = Vec::new();
        if self.carries_to_park() {
            layers.push(self.render_slot(area, window, cx));
        }
        if self.park.hand.is_some() {
            layers.extend(self.render_hand(area, window, cx));
        } else if !self.parked_panes.is_empty() {
            layers.extend(self.render_pile(area, window, cx));
        }
        layers
    }

    /// A pane that is not parked is carried: what the slot is for. A chip that is carried is parked already, and has no slot to be dropped in.
    pub(in crate::workspace) fn carries_to_park(&self) -> bool {
        self.carrying.is_some_and(|id| !self.is_parked(id))
    }

    /// What stands on the foot under the row: the slot while a pane is carried to it, else the strip of the floats of the tab in front that are put away.
    pub(in crate::workspace) fn row_below(&self) -> Below {
        if self.carries_to_park() {
            Below::Slot
        } else if self.tabs.get(self.active).is_some_and(|tab| self.float.minimized(tab.id).next().is_some()) {
            Below::Strip
        } else {
            Below::Nothing
        }
    }

    /// Whether the row stands clear of what is under it, at full strength: the pointer is on it, a pane is carried (so the person sees the slot and the chips
    /// together), or a chip came a moment ago. Otherwise it is see-through (`PILE_DODGE_OPACITY`) where it lies over the line that is typed on
    /// (Tern 0.6.2 and 0.8.3: also over the composer of omp).
    pub(in crate::workspace) fn pile_is_clear(&self, now: Instant) -> bool {
        self.park.pointed || self.carrying.is_some() || self.park.clear_until.is_some_and(|until| now < until)
    }

    /// After a chip came, the row steps back once its moment is over, without waiting for another frame to be asked.
    pub(super) fn pile_steps_back_later(&mut self, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(CLEAR_FOR + Duration::from_millis(60)).await;
            let _ = this.update(cx, |_, cx| cx.notify());
        })
        .detach();
    }

    /// The row: the chips of the parked panes, oldest first from the left inset, in a box that is as wide as they need and the foot lets (taken along
    /// sideways by the wheel or a swipe when they are longer), standing over the foot and over the slot or the strip of the floats where those are.
    fn render_pile(&self, area: Rect, window: &mut Window, cx: &mut Context<Self>) -> Option<gpui_kit::AnyElement> {
        let now = widgets::now();
        let glides = widgets::moves();
        let tab = self.tabs.get(self.active)?;
        let plan = foot::plan(area, self.parked_panes.len(), self.row_below())?;
        let typing = self.typing_box(tab, cx);
        // Where the chips' top is now: a row that must make way for the slot, or for the strip, glides there (and waits for no other frame to be asked).
        let memory = window.use_keyed_state("park-row-memory", cx, |_, _| Memory::default());
        let target = foot::row_top(area, self.row_below());
        let (top, hopping) = memory.update(cx, |memory, _| memory.top_at(target, now, glides));
        if hopping && !widgets::step_mode() {
            window.request_animation_frame();
        }
        // The chip that came last is where the person looks: a row that is longer than the foot is taken along to it once for each chip that comes.
        let scroll = window.use_keyed_state("park-row-scroll", cx, |_, _| gpui_kit::ScrollHandle::new()).read(cx).clone();
        // The swipe of the tab list is not begun over a row of parked panes that is wider than its band: the fingers are the row's (`sideways`).
        crate::sideways::offer(window, &scroll);
        let newest = self.parked_panes.last().and_then(|id| self.park.arrived.get(id)).map(|(_, serial)| *serial);
        memory.update(cx, |memory, _| {
            if newest.is_some() && memory.revealed != newest {
                memory.revealed = newest;
                if plan.most > 0.0 {
                    scroll.set_offset(gpui_kit::point(px(-plan.most), px(0.0)));
                }
            }
        });
        let band = Rect::new(plan.band.x, top - foot::HEADROOM, plan.band.w, plan.band.h);
        // The row is see-through only where it lies over the line that is typed on, and only while the pointer is not on it (`pile_is_clear`).
        let dodged = foot::steps_back(self.pile_is_clear(now), band, typing);
        let shown = plan.chips.len();
        let ids: Vec<PaneId> = self.parked_panes[self.parked_panes.len() - shown..].to_vec();
        let mut chips: Vec<gpui_kit::AnyElement> = Vec::new();
        if let Some((count, rect)) = plan.more {
            chips.push(self.more_chip(count, rect, cx));
        }
        for (card, rect) in self.cards(&ids, cx).into_iter().zip(plan.chips.iter().copied()) {
            chips.push(self.chip(card, rect, now, glides, cx));
        }
        let content = div().relative().w(px(plan.content)).h(px(plan.band.h)).children(chips);
        let body = probe::named(
            div()
                .id("park-pile")
                .absolute()
                .left(px(band.x))
                .top(px(band.y))
                .w(px(band.w))
                .h(px(band.h))
                .overflow_x_scroll()
                .track_scroll(&scroll)
                .child(content),
            || "park-pile".to_string(),
        );
        // It fades between standing clear and stepping back over `PILE_FADE`; where motion is not wanted it is as it is at once.
        let (from, to) = if dodged { (1.0, glide::PILE_DODGE_OPACITY) } else { (glide::PILE_DODGE_OPACITY, 1.0) };
        Some(if glides {
            widgets::eased(true, body, ("park-pile-fade", usize::from(dodged)), glide::PILE_FADE.time, move |body, done| {
                body.opacity(glide::lerp(from, to, glide::PILE_FADE.curve.at(done)))
            })
        } else {
            body.opacity(to).into_any_element()
        })
    }

    /// One chip of the row at `rect` (in what the row holds): the mark of its agent, its name and the dot of how it stands. It is a quiet raised chip, as the
    /// chips of the floats that are put away are, and rises two points under the pointer; a press deals the pane back and a press and a drag carries it.
    /// The box that takes the pointer is the chip's own and stays where it is as the chip rises, so that the chip is not let go of at its lower edge. A hover
    /// style can paint a thing but not move it (the layout is made before the pointer is asked), so the window keeps which chip is under the pointer
    /// (`Park::hot`) and draws it risen.
    fn chip(&self, card: Card, rect: Rect, now: Instant, glides: bool, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let id = card.id;
        let carried = self.carrying == Some(id);
        let hot = self.park.hot == Some(id) && self.carrying.is_none();
        let arrival = self.park.arrived.get(&id).copied().filter(|(since, _)| glides && now.saturating_duration_since(*since) < glide::DROP_IN.time);
        let name = SharedString::from(crate::graphemes::head(&card.name, foot::NAME_CUT).to_string());
        let fill = super::super::float::frame::float_fill(&theme);
        let hover = Hsla { a: 1.0, ..crate::theme::over(theme.pill_hover, fill) };
        let tip = widgets::tip_with(card.name.clone(), if card.said.is_empty() { tr!("Deal back").to_string() } else { card.said.clone() }, theme);
        let dot = card.status.map(|status| {
            let dot = widgets::dot(status.colour(theme), 6.0);
            probe::named(dot, move || format!("park-dot-{id}"))
        });
        let face = probe::named(
            div()
                .relative()
                .size_full()
                .flex()
                .items_center()
                .gap(px(6.0))
                .pl(px(4.0))
                .pr(px(10.0))
                .shaped(Form::Control)
                .bg(fill)
                .shadow(design::shadow(&theme, design::Tone::Raised))
                .edged(design::edge_on(&theme, fill))
                .when(hot, |face| face.bg(hover).top(px(-foot::RISE)))
                .child(probe::named(
                    div().flex_none().child(mark::tile(foot::H - 8.0, card.tint, card.face, None, theme, ("park-mark", id as usize))),
                    move || format!("park-mark-{id}"),
                ))
                .child(div().min_w_0().flex_1().overflow_hidden().whitespace_nowrap().text_ellipsis().text_size(px(12.0)).text_color(theme.text_dim).child(name.clone()))
                .children(dot),
            move || format!("park-card-{id}"),
        );
        let hit = div()
            .id(("park-chip", id as usize))
            .absolute()
            .left(px(rect.x))
            .top(px(rect.y))
            .w(px(rect.w))
            .h(px(rect.h))
            .cursor_pointer()
            // A chip that is carried is half as clear as it was.
            .when(carried, |hit| hit.opacity(glide::LIFT_OPACITY * 0.7))
            // While a pane is carried no chip blocks the pointer: the zones of the panes under it take the drop. At rest a chip keeps the pointer from the pane under
            // it but not the wheel: the row is taken along sideways with the pointer on a chip as well as between two (`occlude` would stop it at every chip).
            .when(self.carrying.is_none(), |hit| hit.block_mouse_except_scroll())
            .tooltip(tip)
            .on_hover(cx.listener(move |this, over: &bool, _, cx| {
                // From one chip to the next the one that is left may say so after the one that is entered does: it only lets go of what is its own.
                let hot = if *over { Some(id) } else { this.park.hot.filter(|hot| *hot != id) };
                let pointed = hot.is_some();
                if this.park.hot != hot || this.park.pointed != pointed {
                    this.park.hot = hot;
                    this.park.pointed = pointed;
                    cx.notify();
                }
            }))
            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                cx.stop_propagation();
                this.deal_back(id, window, cx);
            }))
            .on_drag(DraggedPane { id, label: name }, {
                let this = cx.entity().downgrade();
                move |carried, _, _, cx| ghost::take_up(&this, carried, theme, cx)
            })
            .child(face);
        match arrival {
            // The chip comes up from a little under its place and clears as it comes.
            Some((_, serial)) => widgets::eased(true, hit, ("park-arrive", serial as usize), glide::DROP_IN.time, move |hit, done| {
                let at = glide::along(glide::DROP_IN, glide::DROP_IN.time.mul_f32(done));
                hit.top(px(rect.y + foot::ARRIVE_FROM * (1.0 - at))).opacity(at)
            }),
            None => hit.into_any_element(),
        }
    }

    /// `+N`: how many more panes are parked than the row draws; it opens the hand, where they all are.
    fn more_chip(&self, count: usize, rect: Rect, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let fill = super::super::float::frame::float_fill(&theme);
        let hover = Hsla { a: 1.0, ..crate::theme::over(theme.pill_hover, fill) };
        probe::named(
            div()
                .id("park-more")
                .absolute()
                .left(px(rect.x))
                .top(px(rect.y))
                .w(px(rect.w))
                .h(px(rect.h))
                .flex()
                .items_center()
                .justify_center()
                .shaped(Form::Control)
                .bg(fill)
                .shadow(design::shadow(&theme, design::Tone::Raised))
                .edged(design::edge_on(&theme, fill))
                .cursor_pointer()
                .map(|more| crate::controls::fade_fill(more, hover))
                .when(self.carrying.is_none(), |more| more.block_mouse_except_scroll())
                .tooltip(widgets::tip_with(tr_f!("{count} more parked", count = count), tr!("Show them all").to_string(), theme))
                .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                    cx.stop_propagation();
                    this.open_hand(window, cx);
                }))
                .text_size(px(12.0))
                .text_color(theme.text_dim)
                .child(SharedString::from(format!("+{count}"))),
            || "park-more".to_string(),
        )
        .into_any_element()
    }

    /// The slot: a quiet strip along the foot of the panes while a pane that is not parked is carried. At rest it is the card's own quiet fill with a
    /// dashed edge (the outline of the field, `Theme::outline_of`) and the word `Park` in the dim ink; with the carried pane over it (`Park::lit`) it fills with
    /// the accent at 12 %, its edge takes the accent and the word takes the text's ink. The drop on it parks the pane. The box that takes the drop reaches
    /// `PULL` over the strip and down to the foot.
    fn render_slot(&mut self, area: Rect, window: &mut Window, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let now = widgets::now();
        let glides = widgets::moves();
        if glides && !widgets::step_mode() && self.park.pocket.is_some_and(|(_, since)| now.saturating_duration_since(since) < glide::POCKET.time) {
            window.request_animation_frame();
        }
        let lit = self.park.lit(now, glides);
        let takes = foot::slot_takes(area);
        let air = takes.bottom() - foot::slot_in(area).bottom();
        let rest = super::super::float::frame::float_fill(&theme);
        let fill = crate::theme::mix(rest, crate::theme::over(design::drop_wash(&theme, design::DROP_PLACE_WASH), rest), lit);
        // The edge at rest is the outline that the field and the cards of a Thread have: the rim of a card is too faint for a line that is dashed.
        let line = theme.outline_of(rest);
        let edge = crate::theme::mix(line, crate::theme::over(design::drop_wash(&theme, design::DROP_PLACE_RING), line), lit);
        let ink = crate::theme::mix(theme.text_dim, theme.text, lit);
        let drop_here = cx.listener(|this, carried: &DraggedPane, window, cx| {
            cx.stop_propagation();
            this.park_pane(carried.id, window, cx);
        });
        let strip = probe::named(
            div()
                .w_full()
                .h(px(foot::H))
                .flex()
                .items_center()
                .justify_center()
                .shaped(Form::Control)
                .bg(fill)
                .border_1()
                .border_dashed()
                .border_color(edge)
                .text_size(px(12.0))
                .font_weight(gpui_kit::FontWeight::MEDIUM)
                .text_color(ink)
                .child(tr!("Park")),
            || "park-pocket".to_string(),
        );
        let slot = div()
            .id("park-slot")
            .absolute()
            .left(px(takes.x))
            .top(px(takes.y))
            .w(px(takes.w))
            .h(px(takes.h))
            .flex()
            .flex_col()
            .justify_end()
            .pb(px(air))
            .on_drop(drop_here)
            .child(strip);
        // It comes in over the time of the pocket where motion is wanted.
        widgets::eased(glides, slot, "park-slot-in", glide::POCKET.time, |slot, done| slot.opacity(done))
    }
}

impl Park {
    /// How lit the slot is at `now`, 0 to 1: 0 at rest and 1 with a carried pane over it, going from one to the other over `POCKET`.
    pub(in crate::workspace) fn lit(&self, now: Instant, glides: bool) -> f32 {
        let Some((over, since)) = self.pocket else { return 0.0 };
        if !glides {
            return if over { 1.0 } else { 0.0 };
        }
        let along = glide::along(glide::POCKET, now.saturating_duration_since(since));
        if over { along } else { 1.0 - along }
    }

    /// The pointer is over the slot or left it: whether that changed anything.
    pub(in crate::workspace) fn over_pocket(&mut self, over: bool, now: Instant) -> bool {
        match self.pocket {
            Some((was, _)) if was == over => false,
            None if !over => false,
            _ => {
                self.pocket = Some((over, now));
                true
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(ms: u64, from: Instant) -> Instant {
        from + Duration::from_millis(ms)
    }

    #[test]
    fn a_row_that_is_first_seen_or_that_does_not_move_stands_where_it_is_told() {
        let (mut memory, start) = (Memory::default(), Instant::now());
        assert_eq!(memory.top_at(600.0, start, true), (600.0, false), "no glide on the first frame, whatever the clock says");
        assert_eq!(memory.top_at(600.0, at(500, start), true), (600.0, false));
    }

    #[test]
    fn a_row_that_must_make_way_glides_from_where_it_was_over_the_pocket_and_ends_there() {
        let (mut memory, start) = (Memory::default(), Instant::now());
        memory.top_at(600.0, start, true);
        assert_eq!(memory.top_at(566.0, at(10, start), true), (600.0, true), "it sets out from where it stood");
        let (top, moving) = memory.top_at(566.0, at(40, start), true);
        assert!(moving && top < 600.0 && top > 566.0, "it is on its way: {top}");
        let (mid, moving) = memory.top_at(566.0, at(110, start), true);
        assert!(moving && mid < top, "and goes on: {mid} after {top}");
        assert_eq!(memory.top_at(566.0, at(10 + glide::POCKET.time.as_millis() as u64, start), true), (566.0, false), "and ends on its target");
    }

    #[test]
    fn a_row_that_is_asked_for_a_new_place_on_its_way_sets_out_from_where_it_is_not_from_where_it_was() {
        let (mut memory, start) = (Memory::default(), Instant::now());
        memory.top_at(600.0, start, true);
        memory.top_at(566.0, at(10, start), true);
        let (here, _) = memory.top_at(566.0, at(60, start), true);
        let (back, moving) = memory.top_at(600.0, at(70, start), true);
        assert!(moving && back <= here + 4.0 && back < 600.0, "it turns from {here} and not from 566: {back}");
    }

    #[test]
    fn where_motion_is_not_wanted_it_is_at_its_end_at_once() {
        let (mut memory, start) = (Memory::default(), Instant::now());
        memory.top_at(600.0, start, false);
        assert_eq!(memory.top_at(566.0, at(1, start), false), (566.0, false));
        assert_eq!(memory.top_at(600.0, at(2, start), false), (600.0, false));
    }

    #[test]
    fn the_slot_is_lit_by_the_pointer_over_it_and_not_before() {
        let (mut park, start) = (Park::default(), Instant::now());
        assert_eq!(park.lit(start, true), 0.0, "a slot that no pane was ever over is at rest");
        assert!(!park.over_pocket(false, start), "leaving what was never entered is no change");
        assert!(park.over_pocket(true, start), "entering it is");
        assert!(!park.over_pocket(true, at(5, start)), "being over it twice is none");
        assert_eq!(park.lit(start, true), 0.0, "it begins to be lit at the pointer's arrival");
        let half = park.lit(at(60, start), true);
        assert!(half > 0.0 && half < 1.0, "{half}");
        assert_eq!(park.lit(at(glide::POCKET.time.as_millis() as u64, start), true), 1.0, "and is whole after the time of the pocket");
        assert_eq!(park.lit(start, false), 1.0, "at once where motion is not wanted");
        assert!(park.over_pocket(false, at(400, start)));
        assert_eq!(park.lit(at(400, start), true), 1.0, "it begins to go out when the pointer leaves");
        assert_eq!(park.lit(at(400 + glide::POCKET.time.as_millis() as u64, start), true), 0.0);
        assert_eq!(park.lit(at(400, start), false), 0.0);
    }
}
