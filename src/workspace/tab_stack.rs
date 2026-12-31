//! The marks of a tab in the strip, in every look (`build147`, t2; m2 of A681 took the look out of the rule): a stack of cards, one for each pane up to the count (`tab_icon_count`: three unless the file says another number, five at the most), the pane that names the
//! tab in front (the one that has the keyboard, unless that is a page beside a Thread: `naming_pane`) and the others behind it, each card `mark::stack::STRIP.peek` further right and smaller than the one before it (Rex Beta's and MonoCode's
//! tab). The geometry and the box are `mark::stack`; the paint of a card is `widgets::stack_card`; this file is what a press on the stack does and the one dot of
//! how the tab stands, which sits at the corner of the front card (the pane that most wants a look, `Status::most_pressing`, as the single tile had it).
//!
//! The pane that has a state that wants the person (waits for an answer, failed, stopped at a limit, ended while nobody looked) is the one in front (`promote`, b3329, his A1065a: Rex
//! Beta's way), so that the one dot sits on the card of the pane it is about and not on whichever card had the keyboard; where no pane has one, the pane that names the tab stays in
//! front. A pane at work is never brought forward: the sign tells it, and a stack that re-ordered itself for every turn would not stand still.
//!
//! When another pane takes the front of the stack the new card fades in where it stands (`swap_in`, b3326, his A1065a: Rex Beta's stack does the same): nothing travels, as A669 asked.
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

/// How long a card that takes the front of a stack fades in over, and how clear it is when it begins: it is never gone, so that a stack that changes its front is not a tab that blinks.
const SWAP_IN: std::time::Duration = std::time::Duration::from_millis(150);
const SWAP_FROM: f32 = 0.3;

/// The order the cards of a stack stand in once the pane that wants a look is brought forward (b3329): `badges` come with the pane that names the tab first, and the one whose
/// state asks most (`Status::most_pressing` of the states that `is_promoted`) is put in front of them, the others keeping their order. With no such pane nothing moves.
pub(super) fn promote(badges: &mut [Badge]) {
    let front = badges.iter().filter_map(|badge| badge.status().filter(|status| status.is_promoted()).map(|status| (status, badge.pane))).min();
    let Some((_, pane)) = front else { return };
    if let Some(at) = badges.iter().position(|badge| badge.pane == pane) {
        badges[..=at].rotate_right(1);
    }
}

/// The card in front of the stack of tab `tab_id`, which is `pane`'s: it is the card as it stands, and when another pane has taken the front (`swaps` is how many times, from
/// `Bounces::front_swaps`: none for the card that the stack was first drawn with, so that a window that comes up or a tab that is opened does not fade) it is a card with an id of its own,
/// which fades in over `SWAP_IN` where it stands (b3326). The card does not travel and the others do not swing past it (`build201_tabs_calm` t3, A669). Where motion is not wanted it is the card as it is.
fn swap_in(tab_id: u64, pane: PaneId, swaps: u32, tile: gpui_kit::Div) -> gpui_kit::AnyElement {
    if swaps == 0 {
        return tile.into_any_element();
    }
    let key = tab_id.wrapping_shl(40) | (u64::from(pane) << 8) | u64::from(swaps & 0xff);
    widgets::eased(widgets::moves(), tile, ("tab-front", key), SWAP_IN, |tile: gpui_kit::Div, done| tile.opacity(SWAP_FROM + (1.0 - SWAP_FROM) * done))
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
    /// the whole stack is up while the tab hops (`tab_bounce`), `number` the key's number that hangs out of the front card's corner while Cmd is held. `ground` is what the cards stand on
    /// where the row is in a capsule (`strip_capsules::disc_ground`): the tiles are mixed from it and not from the card, so each has the same step over its own ground. `asleep` is what a
    /// chip that is only a tile (a pinned tab) says of sleep, since it has no name to quiet and no room after one: the crescent at the corner of the tile, and the tile quiet unless the tab is in front.
    /// `compact` is that chip too: what it says of a conversation that stands still in a Thread out of sight goes to the foot of the tile (`tab_call.rs`).
    #[allow(clippy::too_many_arguments)]
    pub(super) fn strip_stack(
        &self,
        ix: usize,
        tab_id: u64,
        badges: &[Badge],
        people: Option<&crate::assistants::snapshot::Snapshot>,
        status: Option<mark::Status>,
        lift: f32,
        number: Option<u8>,
        press: u64,
        menu_open: bool,
        ground: Option<Hsla>,
        asleep: Option<mark::Sleep>,
        compact: bool,
        cx: &Context<Self>,
    ) -> gpui_kit::AnyElement {
        let theme = self.theme;
        // The look the tiles are drawn in: the same, with the card they are mixed from being what they stand on.
        let tiles = ground.map_or(theme, |ground| Theme { card: ground, ..theme });
        let shape = stack::STRIP;
        // The tile of a chip that sleeps is the quiet one of the strip, unless its tab is the one in front (as the name of an open pill keeps its own ink).
        let quiet_tile = asleep.is_some_and(mark::Sleep::quiets_the_name) && ix != self.active;
        // Each card says whether its colour shows by the rule for its own pane: the one that has the keyboard, which is the card in front unless a page or a float has it (`stack_colours`).
        let colours = self.stack_colours(ix, badges);
        // What the program of each pane says of how far it has got (`progress.rs`): a ring on the card of a pane that says a number, and the working ring on the tab's mark for a program that works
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
                this.tray_cancel();
                this.select_tab_at(ix, window, cx);
                this.focus_pane(pane, window, cx);
            });
            (said, bring, mark_at)
        };
        let panes = badges.len();
        // The tips of the cards keep quiet while the pointer is on the stack of a tab of several panes: its tray is what a rest of the pointer shows (`tab_tray.rs`).
        let quiet = menu_open || (panes > 1 && self.tray_wants(tab_id));
        // The door of the card in front: the card itself.
        let front_door = |place: widgets::Place, badge: &Badge, tile: gpui_kit::AnyElement, moon: Option<gpui_kit::Div>, call: Option<gpui_kit::AnyElement>| {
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
                    .when(!quiet, |this| this.tip_beside(widgets::tip_of(said, Some(tr!("Right click marks it")), theme)))
                    // A click on the card in front is a click on the pane that it stands for.
                    .on_click(bring)
                    .on_mouse_down(MouseButton::Right, mark_at)
                    // Files carried over a card of a stack of several panes go onto the message of that pane's Thread (`tab_draft.rs`).
                    .when(panes > 1, |door| self.files_target(door, tab_draft::Aim::card(tab_id, badge.pane), cx))
                    // The tile that is quiet is dimmed from outside it: the swap that wraps it (`swap_in`) sets the opacity of its own.
                    .child(div().flex_none().when(quiet_tile, |wrap| wrap.opacity(mark::SLEEP_TILE)).child(tile))
                    .children(moon)
                    .children(call),
                move || format!("tab-disc-{ix}-0"),
            )
            .into_any_element()
        };
        // The cards stand in the order they are given (`promote`) on the frame after it changed: they do not swing past each other (`build201_tabs_calm` t3, A669, who did not
        // like what moved when the keyboard went to another pane of the tab). A tab behind that beats (`tab_bounce`) is the one move left, and it is made for another tab.
        // A bot changes only the picture. Keep the stack slots, their hit targets and all the pane actions.
        let portrait = |badge: &Badge, place: widgets::Place| {
            use assistant_identity::BloubState;
            let owner = self.sidebar_bot_owner(badge.pane, people?, cx)?;
            let state = match badge.look {
                rail::Look::Waiting => BloubState::Listen,
                rail::Look::Working => BloubState::Work,
                _ if asleep.is_some() => BloubState::Sleep,
                _ => BloubState::Idle,
            };
            let size = 16.0_f32.min(place.h);
            Some(div().relative().flex_none().w(px(place.w)).h(px(place.h)).flex().items_center().justify_center()
                .child(assistant_identity::live_avatar(&owner, state, size, tiles)))
        };
        let cards = stack::stack(shape, panes, |slot| match badges.get(slot.depth) {
            Some(badge) if slot.depth == 0 => {
                // The strip says a program's number with the ring on the card of the pane that says it (`ring_at`, b3328), so the sign at the corner of the front card stays the sign of the work
                // and is not given the pie (`None`): the pie is the mark of that number in the list and in the head of a tab's card (b3330), where no ring stands on the card.
                let mark = crate::notify::marks::keep_on_tab(status);
                let tile = if let Some(face) = portrait(badge, slot.place) {
                    face.when_some(mark, |face, state| {
                        let out = crate::work_motion::Size::Row.out();
                        face.child(div().absolute().top(px(-out)).right(px(-out))
                            .child(mark::alone_in(state, in_front, theme, ("tab-mark", tab_id))))
                    })
                } else {
                    pane_ring::tile(slot.place, badge.tint, badge.face.clone(), mark, tiles, colours[0], in_front, ("tab-mark", tab_id))
                }
                    .when_some(number, |tile, number| tile.child(tab_numbers::chip(ix, number, press, theme)))
                    .when_some(ring_at(0), |tile, ring| tile.child(ring));
                // The corner is where the dot of what nobody has seen stands: that news keeps it, and the quiet tile is what says the rest.
                let moon = asleep.filter(|_| status.is_none()).map(|sleep| super::tab_rest::corner_moon(sleep, format!("tab-moon-{ix}"), theme));
                // A conversation that stands still in a Thread of the tab out of sight is said at the foot of the tile, where nothing else of the chip stands.
                let call = compact.then(|| self.corner_call(ix, ("tab-call", tab_id), format!("tab-call-{ix}"), cx)).flatten();
                front_door(slot.place, badge, swap_in(tab_id, badge.pane, self.sidebar.bounces.front_swaps(tab_id, badge.pane), tile), moon, call)
            }
            // A card behind is only the picture of its pane: the strip at its right is what is pressed (below).
            Some(badge) => portrait(badge, slot.place).unwrap_or_else(||
                widgets::brand_card_in(slot.place, badge.tint, badge.face.clone(), None, colours[slot.depth], tiles))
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
                    .when(!quiet, |this| this.tip_beside(widgets::tip_of(said, Some(tr!("Right click marks it")), theme)))
                    .on_click(bring)
                    .on_mouse_down(MouseButton::Right, mark_at)
                    .when(panes > 1, |door| self.files_target(door, tab_draft::Aim::card(tab_id, badge.pane), cx)),
                move || format!("tab-disc-{ix}-{depth}"),
            ))
        });
        // The whole stack is up while the tab hops, so that it hops as one thing.
        let stacked = cards.when(lift > 0.0, |cards| cards.top(px(-lift))).children(slivers);
        // One card has nothing to say that its own press does not: only a stack of several panes has a tray.
        if panes < 2 {
            return stacked.into_any_element();
        }
        // The box the pointer rests in is the stack's own, which does not hop with the cards.
        let tray = self.tray_of(ix, tab_id, badges, &colours, shape.h, cx);
        div()
            .id(("tab-stack", tab_id))
            .relative()
            .flex_none()
            .w(px(stack::width(shape, panes)))
            .h(px(shape.h))
            // The pointer rests on the stack whether or not a key was pressed since it moved: the arrows that go among the targets of the tray are no leaving of it (the default of a hover listener).
            .hover_listener_mode(gpui_kit::HoverListenerMode::InputModalityIndependent)
            .on_hover(cx.listener(move |this, on: &bool, _, cx| this.tray_pointer(tab_id, tab_tray::Spot::Stack, *on, cx)))
            // Files carried over the stack are a rest of the pointer too, and the chip that holds it hears them (`bar.rs`): a listener here would answer after the chip's, for the cards only,
            // and take back what the chip said for the name.
            // A press on the stack is the quick way, and the tray that was on its way is not wanted any more.
            .on_mouse_down(MouseButton::Left, cx.listener(|this, _: &MouseDownEvent, _, _| this.tray_cancel()))
            .child(stacked)
            .children(tray)
            .into_any_element()
    }

    /// How wide the compact chip of the pinned tab at `ix` is: its stack of cards and the pin's place.
    pub(super) fn pinned_chip_width(&self, tab: &Tab) -> f32 {
        tabs::pinned_width(stack::width(stack::STRIP, self.float.panes(tab).len()))
    }
}
