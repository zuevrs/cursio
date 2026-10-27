//! The hand: every parked card, large, fanned over the panes, which are dimmed behind. The keyboard is in the hand while it is open:
//! Left and Right pick a card (the newest is picked when it opens), Up or Return deals the picked card into the tab in front, Down or Escape
//! puts the cards away (Tern 0.6.2: "↑ brings the picked card back, ↓ puts them away"). A click on a card deals it, a click on the dimmed panes
//! puts the cards away, and a card can be carried from here by a press and a drag like one from the pile. The cards come to their places from
//! the pile over `HAND_GLIDE` when it opens.

use super::plan::{self, HAND_H, HAND_TILE, HAND_W};
use super::*;
use crate::design;
use crate::layout::Rect;

impl Workspace {
    pub(super) fn render_hand(&mut self, area: Rect, _window: &mut Window, cx: &mut Context<Self>) -> Option<gpui_kit::AnyElement> {
        let hand = self.park.hand.as_ref()?;
        let (focus, picked, pointed, opening) = (hand.focus.clone(), hand.picked, hand.pointed, hand.opening);
        let theme = self.theme;
        let glides = widgets::moves();
        let ids = self.parked_panes.clone();
        let slots = plan::hand_slots(ids.len(), area.w, area.h);
        // The cards come from where the pile has them: the newest six, in the pile's own places, and the older ones from under the newest.
        let pile = plan::pile_in(area);
        let (range, _) = plan::pile_cards(ids.len());
        let pile_slots = plan::pile_slots(range.len());
        let cards = self.cards(&ids, cx);
        let mut children: Vec<gpui_kit::AnyElement> = Vec::new();
        for (n, (card, slot)) in cards.into_iter().zip(slots).enumerate() {
            let from = n
                .checked_sub(range.start)
                .and_then(|place| pile_slots.get(place).copied())
                .or_else(|| pile_slots.first().copied())
                .map(|from| Rect::new(pile.x - area.x + from.x, pile.y - area.y + from.y, from.w, from.h));
            children.push(self.hand_card(card, slot, from, n == picked, pointed, opening, glides, cx));
        }
        Some(
            probe::named(
                div()
                    .id("park-hand")
                    .absolute()
                    .left(px(area.x))
                    .top(px(area.y))
                    .w(px(area.w))
                    .h(px(area.h))
                    .overflow_hidden()
                    .bg(theme.scrim)
                    .key_context("ParkHand")
                    .track_focus(&focus)
                    .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| this.hand_key(event, window, cx)))
                    // A click on the dimmed panes puts the cards away. The element would move the keyboard to itself on the same press, after the
                    // pane has had it back, and leave it in a hand that is gone: `prevent_default` is how GPUI is told not to.
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _: &MouseDownEvent, window, cx| {
                            window.prevent_default();
                            this.close_hand(window, cx);
                        }),
                    )
                    .children(children),
                || "park-hand".to_string(),
            )
            .into_any_element(),
        )
    }

    /// One card of the hand. It is the card of the pile made big: the tile of the agent, the name, a word for how it stands, and what it said.
    /// The card under the pointer rises 8 points and the picked one 16 (`HAND_RISE_*`); the picked one has the ring of where the keyboard is.
    #[allow(clippy::too_many_arguments)]
    fn hand_card(&self, card: Card, slot: Rect, from: Option<Rect>, picked: bool, pointed: Option<PaneId>, opening: u64, glides: bool, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let id = card.id;
        let (fill, ink, line) = card.state.paint(&theme);
        let rise = if picked {
            glide::HAND_RISE_CHOSEN
        } else if pointed == Some(id) {
            glide::HAND_RISE_POINTED
        } else {
            0.0
        };
        let label = SharedString::from(card.name.clone());
        let carried = self.carrying == Some(id);
        let word = card.state.word();
        let body = probe::named(
            div()
                .id(("park-hand-card", id as usize))
                .absolute()
                .left(px(slot.x))
                .top(px(slot.y - rise))
                .w(px(HAND_W))
                .h(px(HAND_H))
                .flex()
                .flex_col()
                .gap(px(10.0))
                .p(px(14.0))
                .overflow_hidden()
                .rounded(px(design::R_CONTROL))
                .bg(fill)
                .border_1()
                .border_color(line)
                .text_color(ink)
                .cursor_pointer()
                .opacity(if carried { glide::LIFT_OPACITY * 0.7 } else { 1.0 })
                .when(picked, |el| el.shadow(design::focus_ring(&theme)))
                .on_hover(cx.listener(move |this, over: &bool, _, cx| {
                    if let Some(hand) = this.park.hand.as_mut() {
                        let now = if *over { Some(id) } else { None };
                        if (*over && hand.pointed != now) || (!*over && hand.pointed == Some(id)) {
                            hand.pointed = now;
                            cx.notify();
                        }
                    }
                }))
                // The press must not reach the dimmed panes behind, which put the cards away.
                .on_mouse_down(MouseButton::Left, cx.listener(|_, _: &MouseDownEvent, _, cx| cx.stop_propagation()))
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                    cx.stop_propagation();
                    this.park.hand = None;
                    this.deal_back(id, window, cx);
                }))
                .on_drag(DraggedPane { id, label: label.clone() }, {
                    let this = cx.entity().downgrade();
                    move |carried, _, _, cx| {
                        let id = carried.id;
                        this.update(cx, |this, cx| {
                            // A card carried out of the hand puts the rest away, so that the panes are there to be dropped on.
                            this.park.hand = None;
                            this.lift_pane(id);
                            cx.notify();
                        })
                        .ok();
                        cx.new(|_| crate::tabs::TabGhost::new(carried.label.clone(), theme))
                    }
                })
                .child(mark::tile(HAND_TILE, card.tint, card.face, card.status, theme, ("park-hand-mark", id as usize)))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(2.0))
                        .child(div().text_size(px(15.0)).font_weight(gpui_kit::FontWeight::SEMIBOLD).line_clamp(2).child(label))
                        .when_some(word, |el, word| el.child(div().text_size(px(11.5)).font_weight(gpui_kit::FontWeight::MEDIUM).opacity(0.85).child(word))),
                )
                .child(div().text_size(px(12.0)).opacity(0.8).line_clamp(9).child(SharedString::from(card.said))),
            move || format!("park-hand-card-{id}"),
        );
        match from.filter(|_| glides) {
            Some(from) => widgets::eased(true, body, ("park-hand-in", opening as usize * 4096 + id as usize), glide::HAND_GLIDE.time, move |body, done| {
                let at = glide::HAND_GLIDE.curve.at(done);
                let here = glide::lerp_rect(from, Rect::new(slot.x, slot.y - rise, HAND_W, HAND_H), at);
                body.left(px(here.x)).top(px(here.y)).w(px(here.w)).h(px(here.h))
            }),
            None => body.into_any_element(),
        }
    }

    /// A key while the hand is open and the keyboard is in it.
    fn hand_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let count = self.parked_panes.len();
        let modifiers = event.keystroke.modifiers;
        if modifiers.control || modifiers.platform || modifiers.alt {
            return;
        }
        let Some(hand) = self.park.hand.as_mut() else {
            return;
        };
        match event.keystroke.key.as_str() {
            "left" => hand.picked = plan::step_pick(hand.picked, count, -1),
            "right" => hand.picked = plan::step_pick(hand.picked, count, 1),
            "home" => hand.picked = 0,
            "end" => hand.picked = count.saturating_sub(1),
            "up" | "enter" => {
                cx.stop_propagation();
                self.deal_picked(window, cx);
                return;
            }
            "down" | "escape" => {
                cx.stop_propagation();
                self.close_hand(window, cx);
                return;
            }
            _ => return,
        }
        cx.stop_propagation();
        cx.notify();
    }
}
