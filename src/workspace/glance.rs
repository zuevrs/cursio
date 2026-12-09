//! The glances (`sidebar::glance`): a key shows for a few seconds what the window keeps away at rest. There are two, each with a key of its own. They are for the person who keeps the window quiet
//! and wants to see what is there without moving the pointer to find out.
//!
//! THE TOP BAR (tabs that hide, top buttons that come under the pointer).
//!
//! The key asks for each thing that is away at rest, as the pointer would, and holds it with the rule's own `held` for `SPAN`: the list's drawer (`tabs_hide` `auto` or `hidden`, or a list put away by hand), the strip of
//! the tabs along the top or the foot, and the top row of a window whose toolbar is away (`chrome`). When the span is over, what was brought goes the way the pointer's goes
//! (the drawer waits its 400 ms, the strip and the buttons go at once). A press anywhere, and Escape, end the glance, so that it goes as a pointer's drawer goes when a pane is pressed. A
//! second press of the key gives the span afresh. A window that hides nothing has nothing to bring, and the key does nothing in it.
//!
//! THE HEADS of the panes. At rest a pane's head is drawn only for a pane that asks the person for something, and with the pointer on it (`pane_view::AtRest`); a head is also drawn whole while a menu
//! or a card of its pane hangs from it (`head_held_open`), and that is what the key holds for the span, for every pane of the tab in front. The heads stay where they were, the key brings nothing
//! else, and when the span is over each head is as it was at rest. A second press gives the span afresh.
//!
//! The clock is `sidebar::glance::Glance` and lives in `SidebarState`; a timer draws the window again when the span ends, since the frame is where every rule above asks again.

use super::*;
use crate::sidebar::glance::Glance;

/// What the window keeps of its glances: when each ends, and the timer that draws the window again then. In memory, never saved.
#[derive(Default)]
pub(super) struct Glances {
    /// The glance at the top bar.
    pub(super) bar: Glance,
    bar_timer: Option<Task<()>>,
    /// The glance at the heads of the panes.
    pub(super) heads: Glance,
    heads_timer: Option<Task<()>>,
}

impl Workspace {
    /// Whether a glance at the top bar holds what it brought at this moment: the question that each rule of a hiding thing asks of what holds it (`drawer_is_held`, `strip_is_held`, `chrome_is_held`).
    pub(super) fn bar_glance_holds(&self) -> bool {
        self.sidebar.glances.bar.holds(widgets::now())
    }

    /// Whether the top bar has something away that a glance would bring: the list's drawer or the strip of tabs that hides, or the top buttons that come under the pointer, and none of it on show
    /// now. The palette offers `Show the bar for a few seconds` only then; the key does nothing where there is nothing.
    pub(super) fn bar_has_something_away(&self) -> bool {
        (self.drawer_on() && !self.sidebar.hiding.drawer.is_up()) || (self.strip_hides() && !self.strip_is_up()) || self.sidebar.chrome.is_away()
    }

    /// Whether the toolbar is away at this moment: the traffic lights and the window's buttons that come under the pointer, or the strip of tabs that hides, and none of it on show now. The list's
    /// drawer is not part of it. The palette offers `Reveal toolbar` only then.
    pub(super) fn toolbar_is_away(&self) -> bool {
        (self.strip_hides() && !self.strip_is_up()) || self.sidebar.chrome.is_away()
    }

    /// `Reveal toolbar` (the palette): the toolbar comes for a few seconds as the pointer at the top edge would bring it, over the cards and without moving them; the list's drawer stays as it is. Where the
    /// toolbar is set to `Hidden` this is how it comes at all.
    pub(super) fn reveal_the_toolbar(&mut self, cx: &mut Context<Self>) {
        let mut brought = false;
        if self.strip_hides() && !self.strip_is_up() {
            self.sidebar.hiding.strip.drawer.glance();
            brought = true;
        }
        if self.sidebar.chrome.is_away() {
            self.sidebar.chrome.glance();
            brought = true;
        }
        if !brought && !self.bar_glance_holds() {
            return;
        }
        self.sidebar.glances.bar.begin(widgets::now());
        self.arm_the_bar_glance(cx);
        cx.notify();
    }

    /// The key (or the palette): the top bar comes for a few seconds. Each thing that hides and is not on show is asked for as the pointer would ask; what is on show already is left as it is. The key
    /// pressed again while a glance is on gives it the span afresh.
    pub(super) fn glance_at_the_bar(&mut self, cx: &mut Context<Self>) {
        let mut brought = false;
        if self.drawer_on() && !self.sidebar.hiding.drawer.is_up() {
            self.sidebar.hiding.drawer.glance();
            brought = true;
        }
        if self.strip_hides() && !self.strip_is_up() {
            self.sidebar.hiding.strip.drawer.glance();
            brought = true;
        }
        if self.sidebar.chrome.is_away() {
            self.sidebar.chrome.glance();
            brought = true;
        }
        if !brought && !self.bar_glance_holds() {
            return;
        }
        self.sidebar.glances.bar.begin(widgets::now());
        self.arm_the_bar_glance(cx);
        cx.notify();
    }

    /// The bar's glance is over at once: a press went down, or Escape, so what it held goes with the rules' next question, as a drawer that the pointer brought goes when a pane is pressed.
    pub(super) fn end_the_bar_glance(&mut self) {
        self.sidebar.glances.bar.end();
        self.sidebar.glances.bar_timer = None;
    }

    /// The timer that draws the window again when the bar's glance ends: the frame is where the drawer, the strip and the buttons ask their rule again, now that nothing holds them.
    fn arm_the_bar_glance(&mut self, cx: &mut Context<Self>) {
        let glances = &mut self.sidebar.glances;
        let Some(left) = glances.bar.ends_in(widgets::now()) else {
            glances.bar_timer = None;
            return;
        };
        glances.bar_timer = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(left + Duration::from_millis(20)).await;
            let _ = this.update(cx, |this, cx| {
                this.sidebar.glances.bar_timer = None;
                if this.sidebar.glances.bar.settle(widgets::now()) {
                    cx.notify();
                } else {
                    // A second press moved the end: wait for the new one.
                    this.arm_the_bar_glance(cx);
                }
            });
        }));
    }

    pub(super) fn on_glance_at_bar(&mut self, _: &GlanceAtBar, _: &mut Window, cx: &mut Context<Self>) {
        self.glance_at_the_bar(cx);
    }

    /// Whether a glance at the heads holds every pane's head whole at this moment: asked by `head_held_open`, the question that a menu hanging from a head is read by.
    pub(super) fn heads_glance_holds(&self) -> bool {
        self.sidebar.glances.heads.holds(widgets::now())
    }

    /// The key (or the palette): the head of every pane of the tab in front is drawn whole for a few seconds. Pressed again while a glance is on it gives the span afresh. A tab with no pane has no
    /// head to draw.
    pub(super) fn glance_at_the_heads(&mut self, cx: &mut Context<Self>) {
        if self.layout.panes.is_empty() {
            return;
        }
        self.sidebar.glances.heads.begin(widgets::now());
        self.arm_the_heads_glance(cx);
        cx.notify();
    }

    /// The timer that draws the window again when the heads' glance ends: the frame is where each head asks `head_held_open` again, now that nothing holds it.
    fn arm_the_heads_glance(&mut self, cx: &mut Context<Self>) {
        let glances = &mut self.sidebar.glances;
        let Some(left) = glances.heads.ends_in(widgets::now()) else {
            glances.heads_timer = None;
            return;
        };
        glances.heads_timer = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(left + Duration::from_millis(20)).await;
            let _ = this.update(cx, |this, cx| {
                this.sidebar.glances.heads_timer = None;
                if this.sidebar.glances.heads.settle(widgets::now()) {
                    cx.notify();
                } else {
                    // A second press moved the end: wait for the new one.
                    this.arm_the_heads_glance(cx);
                }
            });
        }));
    }

    pub(super) fn on_glance_at_heads(&mut self, _: &GlanceAtHeads, _: &mut Window, cx: &mut Context<Self>) {
        self.glance_at_the_heads(cx);
    }
}
