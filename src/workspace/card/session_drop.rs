//! A row of an earlier session, carried onto a pane: let go over it, the session goes back there, in the place of the pane, as a press on the row goes
//! back to it in a tab of its own (`session_default_go`, the same route: the Thread where the agent has a chat form for the session, since `fix419`,
//! else the agent's own screen where it has one here). A pane that has
//! something running in it is not ended for a drop (`Terminal::resume_refusal`, the rule that `Resume thread` has): the box over it says `In use` and
//! the drop says in the pane why it did nothing. A session that a pane already holds is brought to the front, as for a press.

use super::session_rows::Go;
use super::*;
use crate::design;
use crate::design::{Form, Shaped};

/// A row of the Sessions panel, carried: what a press on it would go back to, and the words on the card that follows the pointer.
#[derive(Clone)]
pub(in crate::workspace) struct DraggedSession {
    seen: Seen,
    label: SharedString,
}

impl DraggedSession {
    /// What the carried session is kept under in the marks: the group a row is let go over puts this one in it.
    pub(super) fn key(&self) -> String {
        super::session_rows::Item::of(&self.seen).key
    }
}

/// The word on the box that a pane shows while a row is carried over it: the pane takes the session, or it has something running.
pub(super) fn drop_word(refusal: Option<&str>) -> &'static str {
    if refusal.is_some() { tr!("In use") } else { tr!("Resume here") }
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

    /// The pointer is at `position` (the window's own points) with a row carried: which pane it is over now, which shows the box. The window says it
    /// as it does for a carried pane (`carry_over`): a hover style of the kit is not drawn in the frame that a script reads, and a state is.
    pub(in crate::workspace) fn session_over(&mut self, position: gpui_kit::Point<gpui_kit::Pixels>, cx: &mut Context<Self>) {
        if !self.files.card.carrying_session {
            return;
        }
        let (x, y) = (crate::scale::design(f32::from(position.x)), crate::scale::design(f32::from(position.y)));
        let over = self.layout.panes.iter().find(|(_, rect)| x >= rect.x && x <= rect.right() && y >= rect.y && y <= rect.bottom()).map(|(id, _)| *id);
        if self.files.card.session_over != over {
            self.files.card.session_over = over;
            cx.notify();
        }
    }

    /// The same carry, heard by a float that lies over the panes (the card of the strip, the drawer of a list that is put away), from where the row was taken: while the pointer is inside
    /// the float no pane is under it, whichever pane the float lies on, so no pane shows its box (a row let go there goes nowhere, as it did over the panel that stood beside the panes).
    /// It is said after the window has found a pane by their places (`session_over`): the handlers of the capture phase run from the window's down to the float's, and the later word stands.
    pub(in crate::workspace) fn session_over_float(&mut self, event: &gpui_kit::DragMoveEvent<DraggedSession>, cx: &mut Context<Self>) {
        if self.files.card.carrying_session && event.bounds.contains(&event.event.position) && self.files.card.session_over.take().is_some() {
            cx.notify();
        }
    }

    /// While a row is carried: the whole card of the pane takes the drop, and the box over it, which the pane under the pointer shows and the others
    /// do not, says what the drop does (the look of the box that a carried pane has, `drop_preview`). Nothing when no row is carried.
    pub(in crate::workspace) fn session_drop_zone(&self, id: PaneId, cx: &mut Context<Self>) -> Option<gpui_kit::AnyElement> {
        if !self.files.card.carrying_session {
            return None;
        }
        let theme = self.theme;
        let refusal = self.panes.get(&id).and_then(|pane| pane.terminal.read(cx).resume_refusal());
        let word = div()
            .flex_none()
            .h(px(drop_preview::WORD_HEIGHT))
            .px(px(10.0))
            .flex()
            .items_center()
            .shaped(Form::Chip)
            .text_size(px(12.0))
            .font_weight(gpui_kit::FontWeight::SEMIBOLD)
            // A pane that has something running is not taken: its word is the quiet one, and the box has no ring.
            .when(refusal.is_none(), |word| word.bg(design::drop_fill(&theme)).text_color(theme.on_fill))
            .when(refusal.is_some(), |word| word.bg(design::quiet(&theme).fill).text_color(theme.text_dim))
            .child(drop_word(refusal));
        let inset = 6.0;
        let shown = (self.files.card.session_over == Some(id)).then(|| {
            probe::named(
                div()
                    .absolute()
                    .top(px(inset))
                    .left(px(inset))
                    .right(px(inset))
                    .bottom(px(inset))
                    .flex()
                    .items_center()
                    .justify_center()
                    .shaped(Form::Panel)
                    .when(refusal.is_none(), |shown| {
                        shown.bg(design::drop_wash(&theme, design::DROP_BOX_WASH)).shadow(vec![design::drop_ring(&theme, 1.0)])
                    })
                    .when(refusal.is_some(), |shown| shown.bg(design::quiet(&theme).fill.opacity(0.5)))
                    .child(word),
                move || format!("session-drop-box-{id}"),
            )
        });
        Some(
            probe::named(
                div()
                    .id(("session-drop", id as usize))
                    .absolute()
                    .top_0()
                    .left_0()
                    .size_full()
                    .on_drop(cx.listener(move |this, carried: &DraggedSession, window, cx| {
                        cx.stop_propagation();
                        this.drop_session_on_pane(carried, id, window, cx);
                    }))
                    .children(shown),
                move || format!("session-drop-{id}"),
            )
            .into_any_element(),
        )
    }

    /// A row let go over the pane `id`: the session goes back in its place, by the route a press on the row takes.
    fn drop_session_on_pane(&mut self, carried: &DraggedSession, id: PaneId, window: &mut Window, cx: &mut Context<Self>) {
        self.files.card.carrying_session = false;
        self.files.card.session_over = None;
        match self.session_default_go(&carried.seen) {
            Go::Past(past) => self.resume_session_at(ResumeAt::Pane(id), &past, false, window, cx),
            Go::Chat(past) => self.resume_session_at(ResumeAt::Pane(id), &past, true, window, cx),
            Go::Asked(said) => self.resume_asked_at(ResumeAt::Pane(id), &said, window, cx),
        }
        cx.notify();
    }
}
