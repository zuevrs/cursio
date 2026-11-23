//! The marks of a tab in the strip, in every look (`build147`, t2; m2 of A681 took the look out of the rule): a stack of cards, one for each pane up to the count (`tab_icon_count`: three unless the file says another number, five at the most), the pane that names the
//! tab in front (the one that has the keyboard, unless that is a page beside a Thread: `naming_pane`) and the others behind it, each card `mark::stack::STRIP.peek` further right and smaller than the one before it (Rex Beta's and MonoCode's
//! tab). The geometry and the box are `mark::stack`; the paint of a card is `widgets::stack_card`; this file is what a press on the stack does and the one dot of
//! how the tab stands, which sits at the corner of the front card (the pane that most wants a look, `Status::most_pressing`, as the single tile had it).
//!
//! A card in front is pressed where it is (`tab-disc-IX-0`: it brings that pane to the keyboard, a right press marks it). A card behind shows a strip of `peek`
//! points at the right of the card before it, and that strip is its press (`tab-disc-IX-N`, N the card's place from the front): it takes only the part of the
//! card that is seen, so that no two presses lie over each other and no tooltip has to be chosen between.

use super::*;
use crate::mark::stack;
use crate::widgets::TipBeside as _;

/// How far apart the ids of the doors of two tabs are: a stack has room for `stack::WIDEST` cards (b3483), and a door of the one tab is never the door of the next.
const DOORS: u64 = 8;
const _: () = assert!(DOORS >= stack::WIDEST as u64);

/// The `+N` after a stack of cards, for the panes that the cards do not stand for (`mark::stack::more_words`): quiet, in the faintest ink and never the accent. It is one
/// look in the strip, the vertical list and the overview alike (b992); the caller gives it its probe name.
pub(super) fn more_label(words: String, theme: Theme) -> gpui_kit::Div {
    div().flex_none().text_size(px(10.5)).font_weight(gpui_kit::FontWeight::SEMIBOLD).text_color(theme.text_faint).child(SharedString::from(words))
}

impl Workspace {
    /// Whether each card of the stack of the tab at `ix` shows its colour, in the order of `badges`: the rule of `tab_in_colour`, asked of each card by its own pane (whether it is the one
    /// that has the keyboard in its tab) and not by its place in the stack. The card in front is the pane that names the tab (`naming_pane`), which is not the pane with the keyboard where
    /// a page beside a Thread has it, or a float: so the vertical list asks it of its one card by the pane (`badge.pane == tab.focused`), and the strip and the Board's card ask it here (b1457).
    pub(super) fn stack_colours(&self, ix: usize, badges: &[Badge]) -> Vec<bool> {
        let focused = self.tabs.get(ix).map(|tab| tab.focused);
        badges.iter().map(|badge| self.tab_in_colour(ix, Some(badge.pane) == focused)).collect()
    }

    /// What the program of each pane of a stack says of how far it has got (`progress.rs`), in the order of `badges`: none for a pane whose program says nothing. The working mark of the
    /// notification grid is the switch of this whole family, the ring and the dots alike: both stand for work that nothing else on the tab tells, so a person who turned that mark off has neither.
    fn stack_progress(&self, badges: &[Badge], cx: &gpui_kit::App) -> Vec<Option<crate::progress::Shown>> {
        let drawn = crate::notify::marks::shows(mark::Status::Working);
        badges
            .iter()
            .map(|badge| {
                let view = self.panes.get(&badge.pane).filter(|_| drawn)?;
                view.terminal.read(cx).progress().map(|(shown, _)| shown)
            })
            .collect()
    }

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
        // Each card says whether its colour shows by the rule for its own pane: the one that has the keyboard, which is the card in front unless a page or a float has it (`stack_colours`).
        let colours = self.stack_colours(ix, badges);
        // What the program of each pane says of how far it has got (`progress.rs`): a ring on the card of a pane that says a number, and the working dots on the tab's mark for a program that works
        // and cannot say how far, where nothing else tells that it works (Rex Beta's mark of a pane in a tab).
        let progress = self.stack_progress(badges, cx);
        let going = status.is_none() && progress.iter().flatten().any(|shown| shown.state == crate::progress::State::Indeterminate);
        let status = if going { Some(mark::Status::Working) } else { status };
        // The tab in front whose Thread has its live line up tells its work by that line, so the loader on its card stands still (A829); a program that only reports its progress has no such line.
        let in_front = self.line_up_in_front(ix, cx) && !going;
        let ring_at = |depth: usize| crate::progress_ring::ring(progress.get(depth).copied().flatten()?, badges.get(depth)?.pane, &theme);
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
        // The door of the card in front: the card itself.
        let front_door = |place: widgets::Place, badge: &Badge, tile: gpui_kit::AnyElement| {
            let (said, bring, mark_at) = focus_on(badge.pane, badge.said.clone());
            probe::named(
                div()
                    .id(("tab-disc", tab_id * DOORS))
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
        // The cards stand in the order the keyboard gives them on the frame after it moved: they do not swing past each other (`build201_tabs_calm` t3, A669, who did not
        // like what moved when the keyboard went to another pane of the tab). A tab behind that hops (`tab_bounce`) is the one move left, and it is made for another tab.
        let cards = stack::stack(shape, panes, |slot| match badges.get(slot.depth) {
            Some(badge) if slot.depth == 0 => {
                let tile = tab_pulse::tile_at(slot.place, badge.tint, badge.face.clone(), status, theme, ("tab-mark", tab_id), ix, colours[0], in_front)
                    .when_some(number, |tile, number| tile.child(tab_numbers::chip(ix, number, press, theme)))
                    .when_some(ring_at(0), |tile, ring| tile.child(ring));
                front_door(slot.place, badge, tile.into_any_element())
            }
            // A card behind is only the picture of its pane: the strip at its right is what is pressed (below).
            Some(badge) => widgets::brand_card_in(slot.place, badge.tint, badge.face.clone(), None, colours[slot.depth], theme)
                .when_some(ring_at(slot.depth), |card, ring| card.child(ring))
                .into_any_element(),
            None => div().into_any_element(),
        });
        let slivers = stack::slots(shape, panes).into_iter().filter_map(|slot| {
            let (x, y, w, h) = slot.sliver(shape)?;
            let badge = badges.get(slot.depth)?;
            let depth = slot.depth;
            let (said, bring, mark_at) = focus_on(badge.pane, badge.said.clone());
            Some(probe::named(
                div()
                    .id(("tab-disc", tab_id * DOORS + depth as u64))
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

    /// How wide the compact chip of the pinned tab at `ix` is: its stack of cards and the pin's place.
    pub(super) fn pinned_chip_width(&self, tab: &Tab) -> f32 {
        tabs::pinned_width(stack::width(stack::STRIP, self.float.panes(tab).len()))
    }
}
