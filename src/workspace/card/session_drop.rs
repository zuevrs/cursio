//! A row of an earlier session, carried onto a pane: let go over it, the session goes back there, in the place of the pane, as a press on the row goes
//! back to it in a tab of its own (`session_go`, the same route: the agent's own screen where it has one here, else a Thread). A pane that has
//! something running in it is not ended for a drop (`Terminal::resume_refusal`, the rule that `Resume thread` has): the box over it says `In use` and
//! the drop says in the pane why it did nothing. A session that a pane already holds is brought to the front, as for a press.

use super::session_rows::Go;
use super::*;
use crate::design;

/// A row of the Sessions panel, carried: what a press on it would go back to, and the words on the card that follows the pointer.
#[derive(Clone)]
pub(in crate::workspace) struct DraggedSession {
    seen: Seen,
    label: SharedString,
}

/// The word on the box that a pane shows while a row is carried over it: the pane takes the session, or it has something running.
pub(super) fn drop_word(refusal: Option<&str>) -> &'static str {
    if refusal.is_some() { "In use" } else { "Resume here" }
}

impl Workspace {
    /// Makes a row of an earlier session carry its session (`DraggedSession`); the card that follows the pointer is the one a tab has, and the panes
    /// are told that a row is carried, so that each of them takes the drop (`session_drop_zone`).
    pub(super) fn session_carry(&self, row: Stateful<gpui_kit::Div>, seen: &Seen, label: SharedString, cx: &mut Context<Self>) -> Stateful<gpui_kit::Div> {
        let theme = self.theme;
        let workspace = cx.entity().downgrade();
        row.on_drag(DraggedSession { seen: seen.clone(), label }, move |carried, _, _, cx| {
            workspace
                .update(cx, |this, cx| {
                    this.files.card.carrying_session = true;
                    cx.notify();
                })
                .ok();
            cx.new(|_| TabGhost::new(carried.label.clone(), theme))
        })
    }

    /// While a row is carried: the whole card of the pane takes the drop, and the box over it, which the pane under the pointer shows and the others
    /// do not, says what the drop does (the look of the box that a carried pane has, `drop_preview`). Nothing when no row is carried.
    pub(in crate::workspace) fn session_drop_zone(&self, id: PaneId, cx: &mut Context<Self>) -> Option<gpui_kit::AnyElement> {
        if !self.files.card.carrying_session {
            return None;
        }
        let theme = self.theme;
        let refusal = self.panes.get(&id).and_then(|pane| pane.terminal.read(cx).resume_refusal());
        let group: SharedString = format!("session-drop-{id}").into();
        let word = div()
            .flex_none()
            .h(px(drop_preview::WORD_HEIGHT))
            .px(px(10.0))
            .flex()
            .items_center()
            .rounded(px(design::R_SMALL))
            .text_size(px(12.0))
            .font_weight(gpui_kit::FontWeight::SEMIBOLD)
            // A pane that has something running is not taken: its word is the quiet one, and the box has no ring.
            .when(refusal.is_none(), |word| word.bg(design::drop_fill(&theme)).text_color(theme.on_fill))
            .when(refusal.is_some(), |word| word.bg(design::quiet(&theme).fill).text_color(theme.text_dim))
            .child(drop_word(refusal));
        let inset = 6.0;
        let shown = div()
            .absolute()
            .top(px(inset))
            .left(px(inset))
            .right(px(inset))
            .bottom(px(inset))
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(design::R_PANEL))
            .when(refusal.is_none(), |shown| {
                shown.bg(design::drop_wash(&theme, design::DROP_BOX_WASH)).shadow(vec![design::drop_ring(&theme, 1.0)])
            })
            .when(refusal.is_some(), |shown| shown.bg(design::quiet(&theme).fill.opacity(0.5)))
            .opacity(0.0)
            .group_drag_over::<DraggedSession>(group.clone(), |style| style.opacity(1.0))
            .child(word);
        Some(
            probe::named(
                div()
                    .id(("session-drop", id as usize))
                    .group(group)
                    .absolute()
                    .top_0()
                    .left_0()
                    .size_full()
                    .on_drop(cx.listener(move |this, carried: &DraggedSession, window, cx| {
                        cx.stop_propagation();
                        this.drop_session_on_pane(carried, id, window, cx);
                    }))
                    .child(shown),
                move || format!("session-drop-{id}"),
            )
            .into_any_element(),
        )
    }

    /// A row let go over the pane `id`: the session goes back in its place, by the route a press on the row takes.
    fn drop_session_on_pane(&mut self, carried: &DraggedSession, id: PaneId, window: &mut Window, cx: &mut Context<Self>) {
        self.files.card.carrying_session = false;
        match self.session_default_go(&carried.seen) {
            Go::Past(past) => self.resume_session_at(ResumeAt::Pane(id), &past, false, window, cx),
            Go::Asked(said) => self.resume_asked_at(ResumeAt::Pane(id), &said, window, cx),
        }
        cx.notify();
    }
}
