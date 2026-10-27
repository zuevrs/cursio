//! The pile of parked cards at the foot of the panes, and the pocket that a carried pane is dropped on to park it. The numbers are `plan.rs`'s
//! and `glide.rs`'s; here they are drawn. Only the six newest cards are drawn however many are parked (`PILE_SHOWN`): before 0.6.3 Tern drew
//! them all and many parked panes buried the screen and kept the GPU busy.

use super::plan::{self, CARD_H, CARD_TILE, CARD_W, PILE_H, PILE_W};
use super::*;
use crate::design;
use crate::layout::Rect;

/// What the pocket is filled with under a carried pane: the accent at 14 % (the drop cue of the frame, `design::drop_wash`).
const POCKET_WASH: f32 = 0.14;

impl Workspace {
    /// What parked panes add over the panes' area: the pocket while a pane is carried, and the pile, or the hand while it is open.
    pub(in crate::workspace) fn render_park(&mut self, area: Rect, window: &mut Window, cx: &mut Context<Self>) -> Vec<gpui_kit::AnyElement> {
        let mut layers = Vec::new();
        if self.carrying.is_some() {
            layers.push(self.render_pocket(area, window, cx));
        }
        if self.park.hand.is_some() {
            layers.extend(self.render_hand(area, window, cx));
        } else if !self.parked_panes.is_empty() {
            layers.push(self.render_pile(area, cx));
        }
        layers
    }

    /// Whether the pile stands clear of what is under it, at full strength: the pointer is on it, a pane is carried (so the person sees the
    /// pocket and the cards together), or a card came a moment ago. Otherwise it is see-through (`PILE_DODGE_OPACITY`), because it lies over
    /// the line that is typed on (Tern 0.6.2 and 0.8.3: also over the composer of omp).
    pub(in crate::workspace) fn pile_is_clear(&self, now: Instant) -> bool {
        self.park.pointed || self.carrying.is_some() || self.park.clear_until.is_some_and(|until| now < until)
    }

    /// After a card came, the pile steps back once its moment is over, without waiting for another frame to be asked.
    pub(super) fn pile_steps_back_later(&mut self, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(CLEAR_FOR + Duration::from_millis(60)).await;
            let _ = this.update(cx, |_, cx| cx.notify());
        })
        .detach();
    }

    fn render_pile(&mut self, area: Rect, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let now = widgets::now();
        let glides = widgets::moves();
        let (range, more) = plan::pile_cards(self.parked_panes.len());
        let shown: Vec<PaneId> = self.parked_panes[range].to_vec();
        let slots = plan::pile_slots(shown.len());
        let pile = plan::pile_in(area);
        let clear = self.pile_is_clear(now);
        let cards = self.cards(&shown, cx);
        let mut children: Vec<gpui_kit::AnyElement> = Vec::new();
        for (card, slot) in cards.into_iter().zip(slots) {
            children.push(self.pile_card(card, slot, now, glides, cx));
        }
        if more > 0 {
            children.push(self.more_chip(more, cx));
        }
        let body = probe::named(
            div()
                .id("park-pile")
                .absolute()
                .left(px(pile.x))
                .top(px(pile.y))
                .w(px(PILE_W))
                .h(px(PILE_H))
                .on_hover(cx.listener(|this, over: &bool, _, cx| {
                    if this.park.pointed != *over {
                        this.park.pointed = *over;
                        cx.notify();
                    }
                }))
                .children(children),
            || "park-pile".to_string(),
        );
        // It fades between standing clear and stepping back over `PILE_FADE`; where motion is not wanted it is as it is at once.
        let (from, to) = if clear { (glide::PILE_DODGE_OPACITY, 1.0) } else { (1.0, glide::PILE_DODGE_OPACITY) };
        if glides {
            widgets::eased(true, body, ("park-pile-fade", usize::from(clear)), glide::PILE_FADE.time, move |body, done| {
                body.opacity(glide::lerp(from, to, glide::PILE_FADE.curve.at(done)))
            })
        } else {
            body.opacity(to).into_any_element()
        }
    }

    /// One card of the pile: the tile of its agent with how it stands, its name, and what it said, on a card that is coloured by how the pane
    /// stands. A click deals it back; it is carried by a press and a drag, as the head of a pane is, and then is as clear as a third.
    fn pile_card(&self, card: Card, slot: Rect, now: Instant, glides: bool, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let id = card.id;
        let (fill, ink, line) = card.state.paint(&theme);
        let idle = card.state == plan::CardState::Idle;
        let label = SharedString::from(card.name.clone());
        let carried = self.carrying == Some(id);
        let arrival = self.park.arrived.get(&id).copied().filter(|(since, _)| glides && now.saturating_duration_since(*since) < glide::CARD_ARRIVE.time);
        let body = probe::named(
            div()
                .id(("park-card", id as usize))
                .absolute()
                .left(px(slot.x))
                .top(px(slot.y))
                .w(px(CARD_W))
                .h(px(CARD_H))
                .flex()
                .flex_col()
                .gap(px(6.0))
                .p(px(8.0))
                .overflow_hidden()
                .rounded(px(design::R_CONTROL))
                .bg(fill)
                .border_1()
                .border_color(line)
                .text_color(ink)
                .cursor_pointer()
                // A card that has nothing to say is dimmed, and is whole under the pointer (Tern's idle overlay of 42 %).
                .opacity(if carried { glide::LIFT_OPACITY * 0.7 } else if idle { 0.78 } else { 1.0 })
                .when(idle, |el| el.hover(|style| style.opacity(1.0)))
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                    cx.stop_propagation();
                    this.deal_back(id, window, cx);
                }))
                .on_drag(DraggedPane { id, label: label.clone() }, {
                    let this = cx.entity().downgrade();
                    move |carried, _, _, cx| {
                        let id = carried.id;
                        this.update(cx, |this, cx| {
                            this.lift_pane(id);
                            cx.notify();
                        })
                        .ok();
                        cx.new(|_| crate::tabs::TabGhost::new(carried.label.clone(), theme))
                    }
                })
                .child(mark::tile(CARD_TILE, card.tint, card.face, card.status, theme, ("park-mark", id as usize)))
                .child(
                    div()
                        .text_size(px(11.0))
                        .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                        .line_clamp(2)
                        .child(label),
                )
                .child(div().text_size(px(10.0)).opacity(0.8).line_clamp(6).child(SharedString::from(card.said))),
            move || format!("park-card-{id}"),
        );
        // A card that came now rises from 70 points below its place as it comes into view (`pkArrive`, .42 s).
        match arrival {
            Some((_, serial)) => widgets::eased(true, body, ("park-arrive", serial as usize), glide::CARD_ARRIVE.time, move |body, done| {
                let at = glide::along(glide::CARD_ARRIVE, glide::CARD_ARRIVE.time.mul_f32(done));
                body.top(px(slot.y + glide::CARD_ARRIVE_FROM * (1.0 - at))).opacity(at)
            }),
            None => body.into_any_element(),
        }
    }

    /// `+N`: how many more cards there are than the pile draws; it opens the hand, where they all are.
    fn more_chip(&self, more: usize, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        probe::named(
            div()
                .id("park-more")
                .absolute()
                .left_0()
                .bottom(px(14.0))
                .h(px(18.0))
                .min_w(px(26.0))
                .px(px(6.0))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(design::R_SMALL))
                .bg(theme.raised)
                .border_1()
                .border_color(theme.card_border)
                .text_color(theme.text_dim)
                .text_size(px(10.5))
                .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                .cursor_pointer()
                .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                    cx.stop_propagation();
                    this.open_hand(window, cx);
                }))
                .child(SharedString::from(format!("+{more}"))),
            || "park-more".to_string(),
        )
        .into_any_element()
    }

    /// The pocket: a half disc that rises at the foot of the panes while a pane is carried, takes the drop, and swells to 1.45 of its size
    /// under the pane. Dropping a pane on it parks it.
    fn render_pocket(&mut self, area: Rect, window: &mut Window, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let now = widgets::now();
        let glides = widgets::moves();
        let over = self.park.pocket.is_some_and(|(over, _)| over);
        if glides && !widgets::step_mode() && self.park.pocket.is_some_and(|(_, since)| now.saturating_duration_since(since) < glide::POCKET.time) {
            window.request_animation_frame();
        }
        let disc = plan::pocket_in(area, self.park.pocket_grown(now, glides));
        let label = plan::pocket_label_in(area, 28.0);
        let drop_here = cx.listener(|this, carried: &DraggedPane, window, cx| {
            cx.stop_propagation();
            this.park_pane(carried.id, window, cx);
        });
        let disc_el = probe::named(
            div()
                .id("park-pocket")
                .absolute()
                .left(px(disc.x))
                .top(px(disc.y))
                .w(px(disc.w))
                .h(px(disc.h))
                // A disc, half of it below the foot: round by nature (the capsule table says so).
                .rounded_full()
                .bg(if over { design::drop_wash(&theme, POCKET_WASH) } else { theme.pill_hover })
                .when(over, |disc| disc.shadow(vec![design::drop_ring(&theme, design::DROP_PLACE_RING)]))
                .on_drop(drop_here),
            || "park-pocket".to_string(),
        );
        let word = div()
            .absolute()
            .left(px(label.x))
            .top(px(label.y))
            .w(px(label.w))
            .h(px(label.h))
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(design::R_SMALL))
            .bg(design::drop_fill(&theme))
            .text_color(theme.on_fill)
            .text_size(px(12.0))
            .font_weight(gpui_kit::FontWeight::MEDIUM)
            .child("Park");
        div().absolute().top_0().left_0().size_full().child(disc_el).child(word).into_any_element()
    }
}

impl Park {
    /// How big the pocket is at `now`: 1 at rest, `POCKET_GROWS_TO` with a carried pane over it, going from one to the other over `POCKET`.
    pub(in crate::workspace) fn pocket_grown(&self, now: Instant, glides: bool) -> f32 {
        let Some((over, since)) = self.pocket else { return 1.0 };
        let (from, to) = if over { (1.0, glide::POCKET_GROWS_TO) } else { (glide::POCKET_GROWS_TO, 1.0) };
        if !glides {
            return to;
        }
        glide::lerp(from, to, glide::along(glide::POCKET, now.saturating_duration_since(since)))
    }

    /// The pointer is over the pocket or left it: whether that changed anything.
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
