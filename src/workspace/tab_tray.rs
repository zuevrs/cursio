//! The tray of a stack in the strip: one full target for each pane of a tab, which opens beside the stack of cards once the pointer has stayed on it.
//!
//! A press on a card of the stack does what it always did, at once (`tab_stack.rs`): the tray is only for a pointer that rests. It opens `OPEN_AFTER` after the pointer came onto the cards
//! of a tab that has more than one pane, hangs from the stack on the side away from the page (under a strip at the top, over a strip at the foot, so it never lies on the tabs beside it) and
//! goes when the pointer has been off the stack and the tray for `LEAVE_GRACE`, on Escape, when a drag begins, when the stack is pressed, when a key is typed to the pane, or when the panes
//! of the tab are not the ones it was opened for. While the pointer is on the stack the card of the chip and the small tips of the cards are not up (`Tray::wanted`): one rest of the pointer
//! shows one thing, and the tray is it.
//!
//! What it does is in `Tray`, which knows nothing of the window (and is what the tests of this file ask); the rest of the file draws it and makes the timers.

use super::*;
use crate::design::{self, Form, Shaped, Tone};
use gpui_kit::{Anchor, Keystroke, anchored, deferred};

/// How long the pointer stays on a stack before its tray opens: longer than a pointer takes to pass over it on its way elsewhere, and shorter than the card of the chip, which comes after half
/// a second, so that when both could come it is the tray that does.
pub(super) const OPEN_AFTER: Duration = Duration::from_millis(300);
/// How long the pointer may be off both the stack and its tray before the tray goes: more than it takes to cross from one to the other, so that no step of the way closes it.
pub(super) const LEAVE_GRACE: Duration = Duration::from_millis(220);

/// The empty strip between the stack and the tray, which is part of the tray's box: the pointer on its way from the stack to a target is on the tray from the first point it leaves the stack.
const BRIDGE: f32 = 6.0;
/// How far left of the stack's own left edge the tray starts, so that the first target stands under the cards and not under their right.
const SIDE: f32 = 8.0;
const TILE: f32 = 20.0;
const TARGET_H: f32 = 28.0;
const TARGET_W: f32 = 118.0;
/// How many targets stand in a line: a tab with more panes than this has a second line.
const PER_LINE: usize = 4;
/// How far apart the ids of the targets of two tabs are.
const DOORS: u64 = 16;

/// What the pointer is on: the cards of the stack, or the tray that opened from them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Spot {
    Stack,
    Tray,
}

/// What a change of where the pointer is asks of the window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Next {
    Nothing,
    /// Only the frame: the tab's card and tips come or go with where the pointer is.
    Draw,
    /// Open the tray if the pointer is still there when the time comes; the number says which rest it is for.
    OpenIn(u64),
    /// Put the tray away if the pointer is still away when the time comes.
    CloseIn(u64),
}

/// A tray that is open: the tab it hangs from, the panes it shows in the order they are drawn (empty until its first frame), and the target that the keys stand on. `drawn` says that the
/// frame that was built last built the stack it hangs from.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Open {
    pub(super) tab: u64,
    pub(super) order: Vec<PaneId>,
    pub(super) pick: Option<PaneId>,
    pub(super) drawn: bool,
}

/// Where the pointer is and what is open because of it. Every change counts a rest (`epoch`), so that a timer that was set for an earlier one finds it over and does nothing.
#[derive(Debug, Default)]
pub(super) struct Tray {
    on_stack: Option<u64>,
    on_tray: Option<u64>,
    open: Option<Open>,
    epoch: u64,
    /// Files carried from a file manager are over the window: a tray may open for them and stay while they are carried.
    files: bool,
    /// The frame that follows the end of such a drag: what the pointer is told to be on in it is the place it was last known at, which a drag that left the window leaves behind, and no
    /// pointer that arrived (`drag_ends`).
    quiet: bool,
}

impl Tray {
    fn pointed(&self) -> Option<u64> {
        self.on_tray.or(self.on_stack)
    }

    /// Whether the pointer is, or has just been, on the stack of `tab`: its chip says nothing of its own meanwhile.
    pub(super) fn wanted(&self, tab: u64) -> bool {
        self.pointed() == Some(tab) || self.open.as_ref().is_some_and(|open| open.tab == tab)
    }

    /// Whether a tray is open, drawn or not yet (`is_live` asks for one the last frame drew).
    #[cfg(test)]
    pub(super) fn is_open(&self) -> bool {
        self.open.is_some()
    }

    /// Whether a tray is open and the last frame drew it: the keys are the tray's only then, so that a tray whose tab went (closed, folded, the strip put away) cannot hold them.
    pub(super) fn is_live(&self) -> bool {
        self.open.as_ref().is_some_and(|open| open.drawn)
    }

    /// A frame is about to be built: whatever is open has to be drawn again in it to stay.
    pub(super) fn frame_begins(&mut self) {
        self.quiet = false;
        if let Some(open) = self.open.as_mut() {
            open.drawn = false;
        }
    }

    /// A frame is built: a tray whose stack it did not build has nothing to hang from and goes.
    pub(super) fn frame_ends(&mut self) {
        if self.open.as_ref().is_some_and(|open| !open.drawn) {
            self.put_away();
        }
    }

    /// The pointer came onto `spot` of the stack of `tab`, or left it. The cards and the tray are two boxes, and the pointer is on the tray while it is on either: which of the two events
    /// of a step from one to the other comes first makes no difference.
    pub(super) fn pointer(&mut self, tab: u64, spot: Spot, on: bool) -> Next {
        if on && self.quiet {
            return Next::Nothing;
        }
        let before = self.pointed();
        if on {
            // The pointer is on one thing: what it was last told to be on for another tab is over, whether or not that box was there to tell it so (a tray that was put away, a tab that went).
            for held in [&mut self.on_stack, &mut self.on_tray] {
                if *held != Some(tab) {
                    *held = None;
                }
            }
        }
        let held = match spot {
            Spot::Stack => &mut self.on_stack,
            Spot::Tray => &mut self.on_tray,
        };
        if on {
            *held = Some(tab);
        } else if *held == Some(tab) {
            *held = None;
        }
        let now = self.pointed();
        if now == before {
            return Next::Nothing;
        }
        self.epoch += 1;
        match now {
            Some(tab) => {
                // The pointer went from one tab's stack to another's: the tray of the first is not the second's.
                if self.open.as_ref().is_some_and(|open| open.tab != tab) {
                    self.open = None;
                }
                if self.open.is_some() { Next::Draw } else { Next::OpenIn(self.epoch) }
            }
            None if self.open.is_some() => Next::CloseIn(self.epoch),
            None => Next::Draw,
        }
    }

    /// The time of a rest came: the tray opens if that rest is still the pointer's, and says whether it did.
    pub(super) fn settle_open(&mut self, epoch: u64) -> bool {
        match self.pointed() {
            Some(tab) if epoch == self.epoch && self.open.is_none() => {
                self.open = Some(Open { tab, ..Open::default() });
                true
            }
            _ => false,
        }
    }

    /// The grace after the pointer left is over: the tray goes if the pointer is still away, and says whether it did.
    pub(super) fn settle_close(&mut self, epoch: u64) -> bool {
        if epoch == self.epoch && self.pointed().is_none() && self.open.is_some() {
            self.open = None;
            return true;
        }
        false
    }

    /// Put the tray away now, whatever the pointer does (Escape, a press, a drag, a key typed to the pane), and let no rest that was set before it open one. The pointer being still on the stack
    /// does not bring it back: a tray comes from a pointer that arrives and stays, not from one that has not moved.
    pub(super) fn close(&mut self) -> bool {
        self.put_away()
    }

    /// Files carried from a file manager are over the stack or its tray: that is no drag that the tray gives way to, it is the thing a tray is for. It opens for them and stays while they are carried.
    pub(super) fn carries_files(&mut self) {
        self.files = true;
    }

    /// Whether files carried from a file manager are what has the pointer.
    pub(super) fn is_carrying_files(&self) -> bool {
        self.files
    }

    /// A frame is about to be built, and `dragging` says whether a drag is under way: files that were carried are not once it is over, and the tray goes with them. What the pointer was last told it
    /// was on is told by the drag of the files and by nothing after it, so it is forgotten too (the next move of the pointer says where it is), and no rest that was counted opens a tray now.
    /// The paint that follows tells the pointer to be on what stands where it was last known, which for a drag that left the window is a place that it is not at: that one word is let by
    /// (`quiet`), and a pointer that is there arrives by moving. It says whether a tray went.
    pub(super) fn drag_ends(&mut self, dragging: bool) -> bool {
        if dragging || !self.files {
            return false;
        }
        self.files = false;
        self.quiet = true;
        self.on_stack = None;
        self.put_away()
    }

    /// Whether the frame that is being built is the one after a drag of files ended: a word of the pointer's from the paint of it is no arrival.
    pub(super) fn is_quiet(&self) -> bool {
        self.quiet
    }

    /// The tray is gone, whatever took it. A box that is not drawn tells nothing when the pointer leaves it, so what the pointer was last on there is forgotten with it.
    fn put_away(&mut self) -> bool {
        self.epoch += 1;
        self.on_tray = None;
        self.open.take().is_some()
    }

    /// The panes `tab` draws now, in order, for the tray of that tab: what it shows, and what the keys stand on if that pane is still there. `None` when no tray of this tab is open, or when
    /// the panes are not the ones it opened for (a pane came or went), which puts it away: what was picked in it is not what is there.
    pub(super) fn shown(&mut self, tab: u64, now: &[PaneId]) -> Option<Option<PaneId>> {
        let open = self.open.as_mut().filter(|open| open.tab == tab)?;
        if !open.order.is_empty() && !same_panes(&open.order, now) {
            self.put_away();
            return None;
        }
        open.order = now.to_vec();
        open.drawn = true;
        open.pick = open.pick.filter(|pane| now.contains(pane));
        Some(open.pick)
    }

    /// A step of the keys among the targets, round the ring of them: the first from nothing going on, the last going back.
    pub(super) fn step(&mut self, forward: bool) {
        if let Some(open) = self.open.as_mut() {
            open.pick = stepped(&open.order, open.pick, forward);
        }
    }

    /// The pointer is on a target: the pointer is the one that points, so what the keys had stands down.
    pub(super) fn unpick(&mut self) -> bool {
        self.open.as_mut().is_some_and(|open| open.pick.take().is_some())
    }

    /// The target that Enter takes: the tab and the pane the keys stand on, if they stand on one.
    pub(super) fn chosen(&self) -> Option<(u64, PaneId)> {
        let open = self.open.as_ref()?;
        Some((open.tab, open.pick?))
    }
}

/// Whether two lists name the same panes, whatever order they stand in: a pane that is brought to the front of a stack changes its order and not what the tray is about.
fn same_panes(a: &[PaneId], b: &[PaneId]) -> bool {
    let (mut a, mut b) = (a.to_vec(), b.to_vec());
    a.sort_unstable();
    b.sort_unstable();
    a == b
}

/// The target after a step of the keys from `from` (none when the keys are not on one yet), going round the ring of `order`.
pub(super) fn stepped(order: &[PaneId], from: Option<PaneId>, forward: bool) -> Option<PaneId> {
    if order.is_empty() {
        return None;
    }
    let at = from.and_then(|pane| order.iter().position(|each| *each == pane));
    let to = match (at, forward) {
        (None, true) => 0,
        (None, false) => order.len() - 1,
        (Some(at), true) => (at + 1) % order.len(),
        (Some(at), false) => (at + order.len() - 1) % order.len(),
    };
    Some(order[to])
}

/// What a target says: the agent's own name, which is what a badge's line says before its state (the state is the dot on the tile).
pub(super) fn name_of(said: &str) -> &str {
    said.split_once(" \u{b7} ").map_or(said, |(name, _)| name)
}

impl Workspace {
    /// The pointer came onto, or left, the cards of a stack or its tray. The tray opens a moment after it arrived (`OPEN_AFTER`) and goes a moment after it left (`LEAVE_GRACE`); a drag that is
    /// being carried opens nothing.
    pub(super) fn tray_pointer(&mut self, tab: u64, spot: Spot, on: bool, cx: &mut Context<Self>) {
        // While files are carried the moves of the drag say where they are (`tray_over_files`); what a hover says then is the end of a rest that was before the drag began, and would take
        // away the place that the drag has just given them.
        if cx.has_active_drag() && (on || self.stack_tray.borrow().is_carrying_files()) {
            return;
        }
        self.tray_step(tab, spot, on, cx);
    }

    /// Files carried from a file manager came onto, or left, the cards of a stack or its tray: the tray opens a moment after they came (`OPEN_AFTER`) and goes a moment after they left, as it does for a pointer at rest.
    pub(super) fn tray_over_files(&mut self, tab: u64, spot: Spot, inside: bool, cx: &mut Context<Self>) {
        if inside {
            self.stack_tray.borrow_mut().carries_files();
        }
        self.tray_step(tab, spot, inside, cx);
    }

    fn tray_step(&mut self, tab: u64, spot: Spot, on: bool, cx: &mut Context<Self>) {
        let next = self.stack_tray.borrow_mut().pointer(tab, spot, on);
        match next {
            Next::Nothing => {}
            Next::Draw => cx.notify(),
            Next::OpenIn(epoch) => {
                cx.spawn(async move |this, cx| {
                    cx.background_executor().timer(OPEN_AFTER).await;
                    let _ = this.update(cx, |this, cx| {
                        let opened = this.stack_tray.borrow_mut().settle_open(epoch);
                        if opened {
                            cx.notify();
                        }
                    });
                })
                .detach();
                cx.notify();
            }
            Next::CloseIn(epoch) => {
                cx.spawn(async move |this, cx| {
                    cx.background_executor().timer(LEAVE_GRACE).await;
                    let _ = this.update(cx, |this, cx| {
                        let closed = this.stack_tray.borrow_mut().settle_close(epoch);
                        if closed {
                            cx.notify();
                        }
                    });
                })
                .detach();
                cx.notify();
            }
        }
    }

    /// A press on the stack: whatever rest of the pointer was on its way to a tray is not any more. It asks no frame: the press is about to make its own.
    pub(super) fn tray_cancel(&self) {
        self.stack_tray.borrow_mut().close();
    }

    /// Whether the card of the chip of `tab` and the tips of its cards are to keep quiet: the pointer is on its stack, or its tray is up.
    pub(super) fn tray_wants(&self, tab: u64) -> bool {
        self.stack_tray.borrow().wanted(tab)
    }

    /// A target was taken, by the pointer or by Enter: its tab comes to the front and its pane gets the keyboard, as a press on the card of that pane does.
    fn tray_take(&mut self, tab: u64, pane: PaneId, window: &mut Window, cx: &mut Context<Self>) {
        self.stack_tray.borrow_mut().close();
        if let Some(ix) = self.tabs.iter().position(|each| each.id == tab) {
            self.select_tab_at(ix, window, cx);
            self.focus_pane(pane, window, cx);
        }
        cx.notify();
    }

    /// The keys while a tray is open, heard before anything else has them (the window's interceptor asks, as the arrows are also the keymap's of a terminal and of the composer): the arrows go among
    /// the targets, Enter takes the one they stand on, Escape puts the tray away. True when the key was taken and is not to go on to the pane.
    /// Any other key is a key for the pane: the tray goes and the key goes on, so that a person who types while the pointer happens to rest on a stack is not read as using the tray.
    pub(super) fn tray_heard(&mut self, keys: &Keystroke, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if !self.stack_tray.borrow().is_live() {
            return false;
        }
        let held = &keys.modifiers;
        let bare = !(held.control || held.alt || held.platform || held.function || held.shift);
        match (keys.key.as_str(), bare) {
            ("left" | "up", true) | ("right" | "down", true) => {
                let forward = matches!(keys.key.as_str(), "right" | "down");
                self.stack_tray.borrow_mut().step(forward);
                cx.notify();
                true
            }
            ("escape", true) => {
                self.stack_tray.borrow_mut().close();
                cx.notify();
                true
            }
            ("enter", true) if self.stack_tray.borrow().chosen().is_some() => {
                let chosen = self.stack_tray.borrow().chosen();
                if let Some((tab, pane)) = chosen {
                    self.tray_take(tab, pane, window, cx);
                }
                true
            }
            _ => {
                self.stack_tray.borrow_mut().close();
                cx.notify();
                false
            }
        }
    }

    /// The tray of the stack of the tab at `ix`, when one is open for it: a zero-size mark that hangs from the stack's foot (or its head, under a strip at the foot), holding the layer that draws it
    /// over the page. `stack_h` is how tall the stack is, `colours` whether each card of `badges` shows its colour (`stack_colours`).
    pub(super) fn tray_of(&self, ix: usize, tab_id: u64, badges: &[Badge], colours: &[bool], stack_h: f32, cx: &Context<Self>) -> Option<gpui_kit::AnyElement> {
        let theme = self.theme;
        let order: Vec<PaneId> = badges.iter().map(|badge| badge.pane).collect();
        let pick = {
            let mut tray = self.stack_tray.borrow_mut();
            // A drag that is being carried is no rest of the pointer: the tray gives way to it, unless what is carried is files, which a tray is the way to put somewhere.
            if cx.has_active_drag() && !tray.is_carrying_files() {
                tray.close();
                return None;
            }
            tray.shown(tab_id, &order)?
        };
        let focused = self.tabs.get(ix).map(|tab| tab.focused);
        let at_foot = self.bar_at_foot();
        let targets = badges.iter().enumerate().map(|(slot, badge)| {
            let pane = badge.pane;
            let here = focused == Some(pane);
            let lit = pick == Some(pane);
            let tile = tab_pulse::tile_at(
                widgets::Place::square(TILE),
                badge.tint,
                badge.face.clone(),
                badge.status(),
                theme,
                ("tab-tray-mark", tab_id * DOORS + slot as u64),
                colours.get(slot).copied().unwrap_or(true),
                false,
                None,
            );
            probe::named(
                div()
                    .id(("tab-tray-target", tab_id * DOORS + slot as u64))
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap(px(design::SM - 1.0))
                    .w(px(TARGET_W))
                    .h(px(TARGET_H))
                    .px(px(design::SM))
                    .shaped(Form::Chip)
                    .cursor_pointer()
                    .text_size(px(12.5))
                    .text_color(if here { theme.text } else { theme.text_dim })
                    .when(here, |target| target.font_weight(crate::theme::medium()))
                    .when(lit, |target| target.bg(design::selected(&theme, Tone::Floating)).shadow(design::focus_ring(&theme)))
                    .hover(|style| style.bg(design::selected(&theme, Tone::Floating)))
                    .on_hover(cx.listener(|this, on: &bool, _, cx| {
                        if *on && this.stack_tray.borrow_mut().unpick() {
                            cx.notify();
                        }
                    }))
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                        cx.stop_propagation();
                        this.tray_take(tab_id, pane, window, cx);
                    }))
                    // Files let go on a target go onto the message of its pane's Thread (`tab_draft.rs`).
                    .map(|target| self.files_target(target, tab_draft::Aim::card(tab_id, pane), cx))
                    .child(div().flex_none().child(tile))
                    .child(div().min_w_0().flex_1().overflow_hidden().whitespace_nowrap().text_ellipsis().child(SharedString::from(name_of(&badge.said).to_string()))),
                move || format!("tab-tray-{ix}-{slot}"),
            )
            .into_any_element()
        });
        let lines = badges.len().div_ceil(PER_LINE).max(1);
        let across = badges.len().min(PER_LINE);
        let card = widgets::card_of(theme, design::POP)
            .p(px(design::XS))
            .flex()
            .flex_row()
            .flex_wrap()
            .w(px(across as f32 * TARGET_W + 2.0 * design::XS))
            .h(px(lines as f32 * TARGET_H + 2.0 * design::XS))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_mouse_down(MouseButton::Right, |_, _, cx| cx.stop_propagation())
            .children(targets);
        // The strip between the stack and the card is the tray's too: the pointer that leaves the stack towards a target is on the tray all the way.
        // The bridge is the box that says where the pointer is, so it is also the one that holds off the page below: a card that did it would take the pointer off the bridge the moment it came onto a target.
        let bridge = div()
            .id(("tab-tray", tab_id))
            .occlude()
            .when(at_foot, |bridge| bridge.pb(px(BRIDGE)))
            .when(!at_foot, |bridge| bridge.pt(px(BRIDGE)))
            // As for the stack: a key pressed while the pointer is on the tray does not take the pointer off it.
            .hover_listener_mode(gpui_kit::HoverListenerMode::InputModalityIndependent)
            .on_hover(cx.listener(move |this, on: &bool, _, cx| this.tray_pointer(tab_id, Spot::Tray, *on, cx)))
            // Files carried over the tray keep it open, as a pointer on it does.
            .on_drag_move::<ExternalPaths>(cx.listener(move |this, event: &gpui_kit::DragMoveEvent<ExternalPaths>, _, cx| {
                this.tray_over_files(tab_id, Spot::Tray, event.bounds.contains(&event.event.position), cx);
            }))
            .child(card);
        let corner = if at_foot { Anchor::BottomLeft } else { Anchor::TopLeft };
        let held = deferred(anchored().anchor(corner).snap_to_window_with_margin(px(design::SM)).child(probe::named(bridge, move || format!("tab-tray-{ix}"))))
            .with_priority(crate::layers::Layer::PopupOver.level());
        Some(div().absolute().left(px(-SIDE)).top(px(if at_foot { 0.0 } else { stack_h })).size_0().child(held).into_any_element())
    }
}
