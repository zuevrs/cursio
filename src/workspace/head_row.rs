//! The head of a pane in the bar's row (`design22_one_row_chrome`, the owner's way A). With the tabs in a list at the left the window had two rows over a Thread: the
//! bar (44 points, which holds the buttons of the window and little else) and, inside the card, the head of the pane (36). Now the head moves up into the bar's row:
//! the mark, the name, the chips and the buttons of each pane that stands at the top are drawn above its card, from the card's left edge to where the
//! bar's own buttons begin at the right, and the card has no head of its own. The row is the TOP of that card (`render_row_fills`, `fix330`: his words about the Glass, where it
//! was a band of its own, wider than the card, with a seam between): the card's fill and width run up through it to the window's top, the line down its sides is one line from
//! there, and the card has no line across its top and no round corner there; the gap between two cards, the ring at the sides and the list stay the ground.
//! The top of the window is ONE row (44 points, or 38 in the compact look, `design::top_row`)
//! and the Thread begins right under it: 36 points more room (32 in the compact look, which also lowers the bar). The head is the very one `render_pane` draws
//! everywhere else (one implementation, every probe name kept). A pane that is not in the top row (the lower one of two stacked), a list that is put away
//! (`one_row.rs` has its own way), a list at the right edge (`tabs_side`: the bar is the row it always was there), the tabs along the top, a window under 480 points
//! and the browser's window keep the head inside the card as it always was.

use super::*;
use crate::design;

/// How much room the head at the right end of the row keeps for itself when the bar's buttons are judged: the least at which a head still has its mark, a name and the `...` and the
/// close button (`pane_view::header_fit_with`: the padding, the tile, three gaps, a name of 30 and two buttons come to about 150). The bar's right side keeps what the rest of
/// the row leaves (`bar::bar_draws`), as it does with the tabs along the top.
pub(super) const HEAD_LEAST: f32 = 160.0;

/// What one frame decided about the heads in the bar's row (`Workspace::note_head_row`): written when the window is laid out, read by what draws the heads, the bar and
/// the menus that hang from a head. None while every head is inside its card.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct HeadRow {
    /// The panes whose heads stand in the row, each with the card it stands over. A card that is in a box on its way (a split, a zoom: `render_pane` is given the rect of
    /// the box's corner then) is not this rect, and its head is inside it for the length of the move.
    pub top: Vec<(PaneId, Rect)>,
    /// How tall the row is, which is how far above its card a head begins.
    pub row: f32,
}

/// What `render_pane` is told of a head that stands in the row.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct InRow {
    /// The row's height: the head is as tall.
    pub row: f32,
    /// How much of the card's width the bar's buttons take from the head at its right end: nothing for a pane that stops short of them.
    pub taken: f32,
}

/// How much of a head's width the bar's buttons take: the head runs from `x` to `right`, and the buttons begin at `group_left` (the bar's own gap stands before them). A head
/// is never taken to less than `floor` (the buttons would lie over its own).
pub(super) fn taken_by_the_group(x: f32, right: f32, group_left: f32, floor: f32) -> f32 {
    (right - group_left).max(0.0).min((right - x - floor).max(0.0))
}

/// What the bar's buttons need at the right end of the row, in points, for what `draws` keeps of them and `update` for the mark of a newer Cursio: the same slots that
/// `bar::bar_draws` judges them by, which is what the last frame had in hand until the frame that draws them has measured them.
pub(super) fn group_room(draws: &bar::BarDraws, update: f32) -> f32 {
    bar::keeps_room(draws.files, draws.new_task || draws.board, draws.project) + update
}

/// What the row above a card is filled with where the head stands in it: the card's own fill, so that row and card are one surface. A head that could not be read on a program's ground
/// (`ground::head_reads_on`) keeps the card's own tone, as it does inside the card, and a pane with no ground of a program is the card's.
pub(super) fn row_fill(theme: &Theme, ground: Option<Hsla>) -> Hsla {
    match ground {
        Some(colour) if crate::ground::head_reads_on(theme, colour) => colour,
        _ => theme.card,
    }
}

impl Workspace {
    /// Whether the row that the heads stand in is the top of their cards: with the list at the LEFT each card begins at the window's top edge, its fill, its width and the one line down
    /// each of its sides run on up through the row (`render_row_fills`), and the bar has no band of its own behind them. A window of Windows is left as it was: its caption lays its own
    /// ground under everything (`caption.rs`).
    pub(super) fn row_joins_card(&self) -> bool {
        self.heads_are_in_the_bar() && !crate::caption::windows_window()
    }

    /// The colour a program's screen gives the card of this pane, when it paints the whole edge of it in one colour and the pane is not a Thread; none otherwise.
    pub(super) fn card_ground(&self, id: PaneId, cx: &gpui_kit::App) -> Option<Hsla> {
        let pane = self.panes.get(&id)?;
        pane.view.read(cx).ground.worn(&self.theme.term).filter(|_| !pane.shows_chat())
    }

    /// The line round the card of a pane: the faint one every card has, or the pane's focus line where it has the keyboard among several and the focus line is the pane's own border.
    /// The card and its row (`render_row_fills`) take it from here, so that the line down their side is one colour.
    pub(super) fn card_edge(&self, focused: bool) -> Hsla {
        let multiple = self.layout.panes.len() > 1;
        if focused && multiple && focus_border::Look::of(&self.config).is_today() { self.theme.pane_focus } else { self.theme.card_border }
    }

    /// The row of each card whose head stands in the bar's row, as boxes in the layer UNDER the bar (the bar's buttons stand on them): the card's fill from the window's top edge down to
    /// the card, across the card's own width, and the card's line down its left and right side. The card below has no line across its top and no round corner there, so row and card are
    /// one surface with ONE line down each side from the window's top, as one card. The gap between two cards stays the ground, and so do the rim at the sides and the list's own column.
    pub(super) fn render_row_fills(&self, focused: PaneId, cx: &mut Context<Self>) -> Vec<gpui_kit::AnyElement> {
        if !self.row_joins_card() {
            return Vec::new();
        }
        let Some(frame) = self.sidebar.one_row.head_row.borrow().clone() else {
            return Vec::new();
        };
        let theme = self.theme;
        let seen = self.surface.get();
        frame
            .top
            .iter()
            .map(|(id, rect)| {
                let surface = self.fades.of(*id, widgets::now()).surface;
                let clear = 1.0 - surface;
                // The row has the line down its sides that its card has: none at the window's edge or beside a panel that has the one line between them (`one_surface.rs`).
                let sides = seen.pane(*rect, true);
                let row = div().absolute().left(px(rect.x)).top_0().w(px(rect.w)).h(px(frame.row)).bg(row_fill(&theme, self.card_ground(*id, cx)).opacity(clear));
                let row = if sides.left == one_surface::Edge::Line { row.border_l_1() } else { row };
                let row = if sides.right == one_surface::Edge::Line { row.border_r_1() } else { row };
                row.border_color(self.card_edge(*id == focused).opacity(clear))
                    // What the card casts (a point of lift on a paper scheme): under a see-through fill it makes the card a shade darker and gives it a halo down its sides, so the row has
                    // the same, and the tone and the halo are one from the window's top.
                    .shadow(super::pane_fade::lift(&theme, surface))
                    .into_any_element()
            })
            .collect()
    }

    /// Whether the heads of the panes at the top stand in the bar's row: the list of the tabs is at the LEFT (the layout has it there: not put away, not hiding, not a window
    /// under 480 points, and `tabs_side` is `left`) and the browser's window, which has all the room of the panes and a head of its own, is not open. With the list at the
    /// right the heads stay in their cards and the bar is the row it always was there (the owner's to change by a word: the rule where design22 and `tabs_side` meet).
    pub(super) fn heads_in_the_bar(&self, window_width: f32) -> bool {
        self.list_edges(window_width).left > 0.0 && !self.browser.window_open
    }

    /// Written once in each frame, after the panes are laid out: which heads stand in the bar's row. `top` is where the cards begin, the row's height.
    pub(super) fn note_head_row(&self, merged: bool, panes: &[(PaneId, Rect)], top: f32) {
        let row = merged.then(|| HeadRow { top: panes.iter().filter(|(_, rect)| rect.y <= top + 0.5).copied().collect(), row: top });
        self.sidebar.one_row.head_row.replace(row);
    }

    /// Whether the heads of this frame are in the bar's row.
    pub(super) fn heads_are_in_the_bar(&self) -> bool {
        self.sidebar.one_row.head_row.borrow().is_some()
    }

    /// How much of the row, from the bar's left edge `left`, the heads keep before the bar's buttons are judged: the head that stands farthest to the right begins where its card
    /// does and keeps `HEAD_LEAST` of it (the whole of a card that is narrower). The bar's right side is given what is left of the row, so it drops the project, a new task and
    /// the files, in that order, before that head is squeezed (the heads to its left are not under the buttons).
    pub(super) fn heads_take(&self, left: f32) -> f32 {
        let frame = self.sidebar.one_row.head_row.borrow();
        let last = frame.as_ref().and_then(|row| row.top.iter().map(|(_, rect)| *rect).max_by(|a, b| a.x.total_cmp(&b.x)));
        last.map_or(HEAD_LEAST, |rect| (rect.x - left).max(0.0) + HEAD_LEAST.min(rect.w))
    }

    /// The head of this pane when it stands in the bar's row, drawn over the card at `rect`; none when it is inside its card.
    pub(super) fn head_in_row(&self, id: PaneId, rect: Rect) -> Option<InRow> {
        let frame = self.sidebar.one_row.head_row.borrow();
        let row = frame.as_ref()?;
        row.top.iter().any(|(pane, at)| *pane == id && *at == rect).then(|| InRow {
            row: row.row,
            taken: taken_by_the_group(rect.x, rect.right(), self.sidebar.one_row.group_left.get(), 0.0),
        })
    }

    /// How tall the head is inside the card of this pane when it is drawn at `rect`: the style's, and nothing for a head that stands in the bar's row. What hangs from the head
    /// (a menu under it, the card's own room) asks this and not the style.
    pub(super) fn head_in_card(&self, id: PaneId, rect: Rect) -> f32 {
        if self.head_in_row(id, rect).is_some() { 0.0 } else { design::pane_head().height }
    }

    /// Where the bar's own buttons begin at the right of the row, for the frame that lays the heads: what the last frame that painted them measured, or until there is one the
    /// room that the slots of `bar_draws` give them.
    pub(super) fn note_group_left(&self, window_width: f32, draws: &bar::BarDraws, update: f32) {
        let measured = self.sidebar.one_row.measured.get();
        let estimate = window_width - group_room(draws, update);
        self.sidebar.one_row.group_left.set(if measured > 0.0 { measured } else { estimate });
    }

    /// A mark in the bar that takes no room: where the buttons begin, measured when the bar is painted (as the strip measures its spare room), so that the last head of the
    /// row stops short of them. The heads are laid out before the bar is painted, so they read the place that the last frame measured; a frame that finds it moved asks for
    /// another one, and the heads are where they belong in the next.
    pub(super) fn group_marker(&self) -> gpui_kit::AnyElement {
        let seen = self.sidebar.one_row.measured.clone();
        let used = self.sidebar.one_row.group_left.get();
        canvas(
            move |bounds, window, _| {
                let at = crate::scale::design(f32::from(bounds.origin.x));
                seen.set(at);
                if (at - used).abs() > 0.5 {
                    window.refresh();
                }
            },
            |_, _, _, _| {},
        )
        .w(px(0.0))
        .h_full()
        .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_buttons_take_from_a_head_only_what_lies_over_them_and_never_more_than_it_can_spare() {
        // One head, 12 to 700, the buttons from 600: they take 100.
        assert_eq!(taken_by_the_group(12.0, 700.0, 600.0, 160.0), 100.0);
        // A head that ends before them loses nothing.
        assert_eq!(taken_by_the_group(12.0, 500.0, 600.0, 160.0), 0.0);
        // The buttons from 100: the head keeps its least and is not taken to nothing.
        assert_eq!(taken_by_the_group(12.0, 700.0, 100.0, 160.0), 700.0 - 12.0 - 160.0);
        // A head narrower than its least has nothing to give.
        assert_eq!(taken_by_the_group(12.0, 100.0, 50.0, 160.0), 0.0);
    }
}
