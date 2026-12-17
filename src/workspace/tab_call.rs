//! The mark of a spoken conversation that stands still in a Thread that is out of sight, and the way back to it.
//!
//! A conversation (`shell/call.rs`) lets go of the microphone when its Thread leaves the front: another tab is shown, another pane is zoomed over it, its float is put away. Its strip stands in
//! that Thread, so nobody can see or press it, and it waits until the person is back and resumes it. The tab of that Thread says so with the sign of the strip's own head after its name, where a
//! tab that sleeps has its crescent (`tab_rest.rs`): in the strip, in a pinned chip (at the corner of its tile), on the chip of a project that is folded and in the list at the side, where a folded
//! project keeps the row of the tab that waits (`sidebar::waits`). A press on the mark takes the person to the tab, the pane and the Thread, and does nothing else: the conversation stays
//! paused and the microphone stays shut until the person asks for it in the strip (`Turns::resume`), which `Turns::focus` never does for them.
//!
//! The window learns of the conversation from the strip it is asked to show (`voice_set_bar`), so one place says that a conversation is on and one draws what it says. Nothing here is saved and
//! nothing has a timer: where the Thread is is asked of the panes at each frame, and the mark follows the pane when it is moved to another tab or another project, and goes with it when it is closed.

use super::*;

/// The conversation of this window that stands still, and the Thread that it is held in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Held {
    pub(crate) pane: PaneId,
    /// The agent, as the strip of the conversation names it.
    pub(crate) agent: String,
}

impl Workspace {
    /// The strip of the conversation is shown as `model` says in the Thread of `pane` (`voice_set_bar`): a conversation that stands still is remembered, so that the tab can say it, and one that
    /// goes on or is over is let go. Drawn again only when the answer changed.
    pub(super) fn hold_call(&mut self, pane: PaneId, model: Option<&crate::call_panel::Model>, cx: &mut Context<Self>) {
        let held = model.filter(|model| model.is_paused()).map(|model| Held { pane, agent: model.agent.clone() });
        if self.call_held != held {
            self.call_held = held;
            cx.notify();
        }
    }

    /// The conversation that stands still in a Thread of the tab at `ix` while that Thread is out of sight, if there is one: the tab is not the one in front, or another pane is zoomed over the
    /// Thread, or its float is put away, or it shows the screen of its agent's sign-in. The same word as the conversation's own (`voice_pane_in_front`), so the mark is there exactly
    /// when the Thread cannot show its strip.
    pub(crate) fn call_away_at(&self, ix: usize) -> Option<&Held> {
        let held = self.call_held.as_ref()?;
        (self.tab_of_pane(held.pane) == Some(ix) && !self.voice_pane_in_front(held.pane)).then_some(held)
    }

    /// The person pressed the mark of a conversation that waits: its tab comes to the front (the project it was folded in is opened), its Thread is the pane that has the keyboard, a pane that
    /// was zoomed over it is let go of and a float that was put away comes back. Whether there was a Thread to go to. The conversation is not touched: it is as paused as it was and the microphone
    /// is as shut, because being in front again is not a request to listen (`Turns::focus`), and what goes on is the person's to ask for in the strip.
    pub(crate) fn voice_return(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(pane) = self.call_held.as_ref().map(|held| held.pane) else { return false };
        let Some(ix) = self.tab_of_pane(pane) else { return false };
        self.select_tab_at(ix, window, cx);
        if !self.restore_float(pane, window, cx) {
            self.focus_pane(pane, window, cx);
        }
        true
    }

    /// The mark after the name of the tab at `ix`, in the strip's pill and the row of the list: the sign of the strip's head at `ICON_SMALL`, in the dimmest ink that still reads as something
    /// that waits for the person (the crescent's own is quieter, since nothing about a tab that sleeps asks for anyone). `id` and `probe_name` are the element's and the script's name for it in the list
    /// that draws it; `tip` is false where a menu is open over the list.
    pub(super) fn tab_call_mark(&self, ix: usize, id: (&'static str, u64), probe_name: String, tip: bool, cx: &Context<Self>) -> Option<gpui_kit::AnyElement> {
        let held = self.call_away_at(ix)?;
        Some(self.call_mark_of(held, div().id(id).flex_none().flex().items_center(), probe_name, tip, cx))
    }

    /// The same at the foot of the tile of a pinned chip, which is a tile and nothing else: in a box of the size where the dot of every other state stands (`widgets::STATUS_BOX`), but at the
    /// corner below and across from it, where neither the dot of how the tab stands, nor the crescent of a tab that sleeps (`tab_rest::corner_moon`), nor the number that hangs out of the
    /// tile while Cmd is held (`tab_numbers::chip`) stands, so that they can all be told at once.
    pub(super) fn corner_call(&self, ix: usize, id: (&'static str, u64), probe_name: String, cx: &Context<Self>) -> Option<gpui_kit::AnyElement> {
        let held = self.call_away_at(ix)?;
        let reach = widgets::STATUS_BOX / 2.0 - 1.0;
        let corner = div()
            .id(id)
            .absolute()
            .bottom(px(-reach))
            .left(px(-reach))
            .size(px(widgets::STATUS_BOX))
            .flex_none()
            .flex()
            .items_center()
            .justify_center();
        Some(self.call_mark_of(held, corner, probe_name, true, cx))
    }

    /// The mark on the chip of a project that is folded, for the first of its tabs whose Thread waits out of sight: the chip stands for those tabs and would hide it. A press on it opens
    /// the project and goes there.
    pub(super) fn folded_call(&self, members: &[usize], id: (&'static str, u64), probe_name: String, cx: &Context<Self>) -> Option<gpui_kit::AnyElement> {
        let ix = members.iter().copied().find(|ix| self.call_away_at(*ix).is_some())?;
        self.tab_call_mark(ix, id, probe_name, true, cx)
    }

    /// The sign, with its tip and its press, in the element that places it.
    fn call_mark_of(&self, held: &Held, place: gpui_kit::Stateful<gpui_kit::Div>, probe_name: String, tip: bool, cx: &Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let said = tr!("Paused. Press to go back to it. The microphone stays off until you resume");
        let agent = held.agent.clone();
        probe::named(
            place
                .cursor_pointer()
                .when(tip, move |this| this.tooltip(widgets::tip_with(tr_f!("Talk with {agent}", agent = agent), said.to_string(), theme)))
                .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                    cx.stop_propagation();
                    this.voice_return(window, cx);
                }))
                .child(glyph(assets::AUDIO_LINES, controls::ICON_SMALL, theme.text_dim)),
            move || probe_name.clone(),
        )
        .into_any_element()
    }
}

#[cfg(all(test, feature = "offscreen"))]
impl Workspace {
    /// A test puts the tabs where the person would, along the top or in the list at the side, all shown.
    pub(crate) fn tabs_in_for_test(&mut self, layout: crate::config::TabsLayout, cx: &mut Context<Self>) {
        self.config.tabs = layout;
        self.config.tabs_hide = crate::config::TabsHide::Never;
        cx.notify();
    }
}
