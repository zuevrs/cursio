//! What follows the pointer while a pane is carried by its head, by its chip in the row of the parked, or by its card in the hand: a small card of the pane's
//! mark and name (`design44_park_calm`, his A788: the ghost used to be the bare name of the tab, which for a shell in the home folder is a lone `~`). It is the
//! chip of the row lifted (a tone above the bar, a shadow under it, the chip's corner), so the pane is seen to be the same thing in the hand and in the row. A
//! pane whose mark is not known says its name alone.

use super::*;
use crate::design::{self, Surface as _, Tone};
use gpui_kit::{App, WeakEntity};

/// The mark in the ghost: the tile of the rail, a little smaller than the bar's 20 so that the card is the chip's height with air round it.
const MARK: f32 = 20.0;
/// The most the card is wide: a long name is cut with an ellipsis.
const MOST_W: f32 = 240.0;

/// The mark of a pane as the rail draws it (without the dot of how it stands: a ghost says what is carried, not how it is).
struct GhostMark {
    tint: widgets::Tint,
    face: widgets::Face,
}

/// What follows the pointer while a pane is carried.
pub(in crate::workspace) struct PaneGhost {
    label: SharedString,
    mark: Option<GhostMark>,
    theme: Theme,
}

impl PaneGhost {
    fn new(label: SharedString, mark: Option<GhostMark>, theme: Theme) -> Self {
        PaneGhost { label, mark, theme }
    }
}

impl Render for PaneGhost {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme;
        let tile = self.mark.as_ref().map(|mark| mark::tile(MARK, mark.tint, mark.face.clone(), None, theme, "park-ghost-mark").flex_none());
        probe::named(
            div()
                .relative()
                .top(px(-foot::RISE))
                .h(px(foot::H))
                .max_w(px(MOST_W))
                .pl(px(if tile.is_some() { 4.0 } else { 12.0 }))
                .pr(px(12.0))
                .flex()
                .items_center()
                .gap(px(8.0))
                .rounded(px(design::R_CONTROL))
                .tone(&theme, Tone::Floating)
                .text_size(px(13.0))
                .text_color(theme.text)
                .overflow_hidden()
                .whitespace_nowrap()
                .children(tile)
                .child(div().min_w_0().overflow_hidden().text_ellipsis().child(self.label.clone())),
            || "park-ghost".to_string(),
        )
    }
}

/// A pane is taken up by its head, its chip or its card, whichever it is carried by: it is lifted (the window dims it and its bands take a drop) and the card
/// that follows the pointer is made. `carried` is what the drag holds.
pub(in crate::workspace) fn take_up(this: &WeakEntity<Workspace>, carried: &DraggedPane, theme: Theme, cx: &mut App) -> Entity<PaneGhost> {
    let id = carried.id;
    let mark = this
        .update(cx, |this, cx| {
            this.lift_pane(id);
            cx.notify();
            this.cards(&[id], cx).into_iter().next().map(|card| GhostMark { tint: card.tint, face: card.face })
        })
        .ok()
        .flatten();
    cx.new(|_| PaneGhost::new(carried.label.clone(), mark, theme))
}
