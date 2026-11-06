//! The marks of a tab in the strip when the look is the raised tile (`build147`, t2): a stack of cards, one for each pane up to three, the pane that has the
//! keyboard in front and the others behind it, each card `mark::stack::STRIP.peek` further right and smaller than the one before it (Rex Beta's and MonoCode's
//! tab). The geometry and the box are `mark::stack`; the paint of a card is `widgets::tile_look`; this file is what a press on the stack does and the one dot of
//! how the tab stands, which sits at the corner of the front card (the pane that most wants a look, `Status::most_pressing`, as the single tile had it).
//!
//! A card in front is pressed where it is (`tab-disc-IX-0`: it brings that pane to the keyboard, a right press marks it). A card behind shows a strip of `peek`
//! points at the right of the card before it, and that strip is its press (`tab-disc-IX-N`, N the card's place from the front): it takes only the part of the
//! card that is seen, so that no two presses lie over each other and no tooltip has to be chosen between.

use super::*;
use crate::mark::stack;
use crate::widgets::TipBeside as _;

/// The `+N` after a stack of cards, for the panes that the cards do not stand for (`mark::stack::more_words`): quiet, in the faintest ink and never the accent. It is one
/// look in the strip, the vertical list and the overview alike (b992); the caller gives it its probe name.
pub(super) fn more_label(words: String, theme: Theme) -> gpui_kit::Div {
    div().flex_none().text_size(px(10.5)).font_weight(gpui_kit::FontWeight::SEMIBOLD).text_color(theme.text_faint).child(SharedString::from(words))
}

impl Workspace {
    /// The stack of cards for the tab at `ix` (`badges`, the pane in front first; at least one). `status` is the one mark of how the tab stands, `lift` how far
    /// the whole stack is up while the tab hops (`tab_bounce`), `number` the key's number that hangs out of the front card's corner while Cmd is held.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn strip_stack(
        &self,
        ix: usize,
        tab_id: u64,
        badges: &[Badge],
        status: Option<mark::Status>,
        lift: f32,
        number: Option<u8>,
        press: u64,
        menu_open: bool,
        cx: &Context<Self>,
    ) -> gpui_kit::Div {
        let theme = self.theme;
        let shape = stack::STRIP;
        // The front card says whether the colour shows by the rule of the pane in front, the cards behind by the rule of a pane that has not the keyboard.
        let (colour_front, colour_behind) = (self.tab_in_colour(ix, true), self.tab_in_colour(ix, false));
        // The doors of a card take the pane and its words by value and borrow the context from here: a closure that is given a reference to hand back a listener
        // made from it cannot say how long the listener lives.
        let focus_on = |pane: PaneId, said: String| {
            let mark_at = cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                cx.stop_propagation();
                this.open_mark_menu(pane, crate::scale::design(f32::from(event.position.x)), window, cx);
            });
            let bring = cx.listener(move |this, _: &ClickEvent, window, cx| {
                cx.stop_propagation();
                this.select_tab_at(ix, window, cx);
                this.focus_pane(pane, window, cx);
            });
            (said, bring, mark_at)
        };
        let panes = badges.len();
        // The door of the card in front: the card itself at rest, and a clear box where the card will be while the cards swing (the swing draws the picture).
        let front_door = |place: widgets::Place, badge: &Badge, tile: gpui_kit::AnyElement| {
            let (said, bring, mark_at) = focus_on(badge.pane, badge.said.clone());
            probe::named(
                div()
                    .id(("tab-disc", tab_id * 4))
                    .relative()
                    .flex_none()
                    .flex()
                    .w(px(place.w))
                    .h(px(place.h))
                    .cursor_pointer()
                    .when(!menu_open, |this| this.tip_beside(widgets::tip_of(said, Some("Right click marks it"), theme)))
                    // A click on the card in front is a click on the pane that it stands for.
                    .on_click(bring)
                    .on_mouse_down(MouseButton::Right, mark_at)
                    .child(tile),
                move || format!("tab-disc-{ix}-0"),
            )
            .into_any_element()
        };
        let cards = match self.shuffle_of(tab_id, badges) {
            Some((from, to, part)) => {
                let cards = self.shuffling_stack(shape, badges, &from, &to, part, status, colour_front, colour_behind);
                match stack::slots(shape, panes).into_iter().find(|slot| slot.depth == 0).zip(badges.first()) {
                    Some((slot, badge)) => {
                        cards.child(div().absolute().left(px(slot.x)).top(px(slot.y)).child(front_door(slot.place, badge, div().into_any_element())))
                    }
                    None => cards,
                }
            }
            None => stack::stack(shape, panes, |slot| match badges.get(slot.depth) {
                Some(badge) if slot.depth == 0 => {
                    let tile = tab_pulse::tile_at(slot.place, badge.tint, badge.face.clone(), status, theme, ("tab-mark", tab_id), ix, colour_front)
                        .when_some(number, |tile, number| tile.child(tab_numbers::chip(ix, number, press, theme)));
                    front_door(slot.place, badge, tile.into_any_element())
                }
                // A card behind is only the picture of its pane: the strip at its right is what is pressed (below).
                Some(badge) => widgets::brand_card_in(slot.place, badge.tint, badge.face.clone(), None, colour_behind, theme).into_any_element(),
                None => div().into_any_element(),
            }),
        };
        let slivers = stack::slots(shape, panes).into_iter().filter_map(|slot| {
            let (x, y, w, h) = slot.sliver(shape)?;
            let badge = badges.get(slot.depth)?;
            let depth = slot.depth;
            let (said, bring, mark_at) = focus_on(badge.pane, badge.said.clone());
            Some(probe::named(
                div()
                    .id(("tab-disc", tab_id * 4 + depth as u64))
                    .absolute()
                    .left(px(x))
                    .top(px(y))
                    .w(px(w))
                    .h(px(h))
                    .cursor_pointer()
                    .when(!menu_open, |this| this.tip_beside(widgets::tip_of(said, Some("Right click marks it"), theme)))
                    .on_click(bring)
                    .on_mouse_down(MouseButton::Right, mark_at),
                move || format!("tab-disc-{ix}-{depth}"),
            ))
        });
        // The whole stack is up while the tab hops, so that it hops as one thing.
        cards.when(lift > 0.0, |cards| cards.top(px(-lift))).children(slivers)
    }

    /// How wide the compact chip of the pinned tab at `ix` is: its stack of cards (the look's own, one tile in the other looks) and the pin's place.
    pub(super) fn pinned_chip_width(&self, tab: &Tab) -> f32 {
        tabs::pinned_width(if mark::stacked() { stack::width(stack::STRIP, self.float.panes(tab).len()) } else { tabs::DISC })
    }
}
