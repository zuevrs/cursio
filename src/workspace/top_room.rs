//! The room that the window's top row gives back while it is away (`chrome` says `hover` or `hidden`, the owner's «у рекса ... не расходуется лишнее место»).
//!
//! The row at the top of the window holds the traffic lights, the window's buttons and, with the tabs along the top, the strip. While it is concealed at rest it must take no room: the cards, and
//! the list beside them, begin at the window's top edge with the window's own margin (`design::GLASS_GUTTER`), and the row comes OVER them when the pointer reaches the top edge, moving nothing
//! (Rex Beta gives the room back and pushes the content down when its toolbar comes, 0x1000b53c4; a terminal of ours that was pushed down would be resized by every hover that brought the
//! row, so ours lies over the cards, which stand where they stand whether it is there or not: `fullscreen_host.rs`).
//!
//! What stood in that room is the head of the pane: a strip of its own height, empty while the pointer is not on it. With the row concealed the head keeps no room but its place: it is a box laid over the
//! first rows of its card, drawn only while the row is in (or where its pane asks the person for something, `pane_view::AtRest`), and it takes no press while it is not drawn, so a click on the first
//! line of the text is the text's. The window is taken by the thin strip of the gutter above the cards (`host_edge_drag`) while the row is away, and by the row itself while it is in.
//!
//! Which layouts conceal: a Mac's window in one row (the list put away), with the list at the left (the title row of the list and the bar's buttons over the heads: `chrome_pill.rs`), and with the tabs
//! along the top (the strip's own rule, `strip_hide.rs`). A bar along the foot keeps the top as it is: the window's buttons stand in the first head there (`strip_bottom.rs`). A window of Windows
//! keeps its caption's buttons in the bar's row (`caption/rules.rs`), so its cards keep the room that they always had.

use super::*;
use crate::config::PaneHeadShows;
use crate::design;

/// How far the fill of a released head fades out (`pane_view`'s `head_scrim`): a line of the card's text that the head's lower edge crosses is faded and not cut in half.
pub(super) const HEAD_FADE: f32 = 12.0;
/// How far above the head's lower edge the fade begins: the head's words stand on solid ground, and the fade runs from here for `HEAD_FADE` points.
pub(super) const HEAD_FADE_LAP: f32 = 4.0;

/// How far under the top of a card's body its head reaches while the head lies over the body's first rows (`released`): the head's own height and the fade of its fill under it. A head that keeps its
/// room (the body begins under it) or stands in the bar's row (`head` is 0 then) reaches no way into the body. What hangs at the top of a body (the Find bars, the cards that a head opens, the
/// selection's pill) begins under this, so the head's fill is never drawn over it (`pane_view`'s `head_scrim` is the other side of the same two numbers).
pub(super) fn head_band(released: bool, head: f32) -> f32 {
    if released && head > 0.0 { head + HEAD_FADE - HEAD_FADE_LAP } else { 0.0 }
}

/// How tall the room is that the head of a card at the window's top keeps above the card's first line: its own height, or nothing while the top row is concealed (and the strip is not along the foot,
/// Rex's `runsAlongBottom`), unless the heads are drawn all the time (`pane_head = "always"`): a head that is drawn is content and keeps its row.
pub(super) fn head_room(head: f32, concealed: bool, along_foot: bool, heads_drawn: bool) -> f32 {
    if concealed && !along_foot && !heads_drawn { 0.0 } else { head }
}

/// What one frame says of the head of a card at the window's top.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct TopRoom {
    /// The head keeps no room: it is laid over the first rows of its card.
    pub released: bool,
    /// How far in the row is that the head belongs to, 0 to 1 (1 where nothing is concealed): the head is drawn as far as that, and takes no press at 0 unless its pane asks for something.
    pub reveal: f32,
}

impl TopRoom {
    /// A head that keeps its room: the rule did not release it, and it is drawn as it always was.
    pub(super) const KEPT: TopRoom = TopRoom { released: false, reveal: 1.0 };
}

impl Workspace {
    /// Whether the window's top row is concealed at rest in this frame: the pill of a window in one row (`chrome_pill.rs`), the row of a list that is shown at the left, or a bar along the top that hides
    /// (`bar_is_a_host`). A window of Windows is never concealed here: the bar's row holds the caption's three buttons.
    pub(super) fn top_row_concealed(&self) -> bool {
        !crate::caption::windows_window() && (self.sidebar.chrome.applies() || self.bar_is_a_host())
    }

    /// How far in the concealed row is in this frame, 0 to 1: the bar's own fade where it hides, the pill's glide otherwise. 1 where nothing is concealed.
    pub(super) fn top_row_reveal(&self) -> f32 {
        if self.bar_is_a_host() {
            self.strip_out()
        } else if self.sidebar.chrome.applies() {
            self.sidebar.chrome.shown()
        } else {
            1.0
        }
    }

    /// Whether the bar's buttons that stand over the heads (a window with the list at the left) are drawn in this frame: always, except while the top row is concealed and all the way out. A button that is not
    /// drawn takes no press, so a click on the first line of the text under it is the text's.
    pub(super) fn bar_over_the_heads_is_drawn(&self, window_width: f32) -> bool {
        !self.list_head_concealed(window_width) || self.sidebar.chrome.shown() > 0.0
    }

    /// How far in the bar's buttons over the heads are in this frame, 0 to 1: the pill's glide while the row is concealed, 1 otherwise.
    pub(super) fn bar_over_the_heads_out(&self, window_width: f32) -> f32 {
        if self.list_head_concealed(window_width) { self.sidebar.chrome.shown() } else { 1.0 }
    }

    /// The fill of a head that lies over the first rows of its card: the card's colour made solid over the window's ground. The card is a little see-through, which a head with a room of its own
    /// never showed; a head that lies over the text would show the lines under its words.
    pub(super) fn head_over_fill(&self) -> Hsla {
        self.theme.pane_over(Hsla { a: 1.0, ..self.theme.window_ground() })
    }

    /// How far under the top of the pane's card the head reaches over it in this frame: the band of a head that lies over the body, the head's own room where it keeps one, nothing where it stands in
    /// the bar's row. What is laid over the panes of the window (the column of notices) begins under the highest of these.
    pub(super) fn head_reach_of(&self, id: PaneId, rect: Rect) -> f32 {
        let head = self.head_in_card(id, rect);
        if self.top_room_of(id).released { head_band(true, head) } else { head }
    }

    /// How far under the panes' top the heads of the first row of cards reach in this frame (`head_reach_of`): the column of notices at a top place stands under the highest of them. The first row is the row
    /// that begins highest, wherever that is: at the window's top, or under a strip along the top that keeps its row, where the heads keep theirs and a column that did not count them stood over their names.
    pub(super) fn first_row_head_reach(&self) -> f32 {
        let top = self.layout.panes.iter().map(|(_, rect)| rect.y).fold(f32::INFINITY, f32::min);
        self.layout.panes.iter().filter(|(_, rect)| rect.y <= top + 0.5).map(|(id, rect)| self.head_reach_of(*id, *rect)).fold(0.0, f32::max)
    }

    /// What this frame says of the head of the pane `id`: only a card of the layout that begins at the window's top (the first row of cards) gives its room back, and only while the row is concealed
    /// and the head is not one that is drawn all the time. A float, a card that is on its way somewhere and every pane below the first row keep what they had.
    pub(super) fn top_room_of(&self, id: PaneId) -> TopRoom {
        // Keep the card under the Thread header. A released header would need a second fill and a fade over glass.
        if self.theme.glass && self.panes.get(&id).is_some_and(|pane| pane.shows_chat()) {
            return TopRoom::KEPT;
        }
        let at_top = self.layout.panes.iter().any(|(pane, rect)| *pane == id && rect.y <= design::GLASS_GUTTER + 0.5);
        let released = at_top && head_room(1.0, self.top_row_concealed(), self.bar_at_foot(), self.config.pane_head == PaneHeadShows::Always) == 0.0;
        if released { TopRoom { released, reveal: self.top_row_reveal() } } else { TopRoom::KEPT }
    }
}
