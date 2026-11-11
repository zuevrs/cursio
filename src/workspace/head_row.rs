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
//!
//! The Glass of a Mac does it another way (`design33_glass_like_rex`, as Rex Beta lays its window out): with the list at the left there is NO row over the cards at all. The cards begin
//! the gutter of 8 under the window's top (`one_surface.rs`), every head stays in its card, and the bar's buttons stand at the right end of the head of the card at the window's right
//! edge (`HeadRow::over`), which gives up the room they lie over exactly as a head in the row does: the pane at the top right, or the Files and Changes card when it is open. The
//! list's own top row, with the window's buttons, is the row that is left of the window, its middle on the middle of that head.

use super::*;
use crate::design;
use crate::theme::Appearance;

/// How much room the head at the right end of the row keeps for itself when the bar's buttons are judged: the least at which a head still has its mark, a name and the `...` and the
/// close button (`pane_view::header_fit_with`: the padding, the tile, three gaps, a name of 30 and two buttons come to about 150). The bar's right side keeps what the rest of
/// the row leaves (`bar::bar_draws`), as it does with the tabs along the top.
pub(super) const HEAD_LEAST: f32 = 160.0;

/// The same for the head of the Files and Changes card when the bar's buttons stand over it (the Glass, `HeadRow::over`): what the head holds without the count and the chip of the
/// pull request, which give way first (`card::head_fit_with`): its margins, the switch between the two views and the way to put the card away (`card::HEAD_BARE`), and the line round
/// the card that the head stands inside. Under it the buttons would lie over the way to put the card away, which is never covered.
pub(super) const DOCK_HEAD_LEAST: f32 = card::HEAD_BARE + 2.0 * one_row::PANE_EDGE;

/// What one frame decided about the heads in the bar's row (`Workspace::note_head_row`): written when the window is laid out, read by what draws the heads, the bar and
/// the menus that hang from a head. None while every head is inside its card and no bar's buttons stand over one.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct HeadRow {
    /// The panes whose heads stand in the row, each with the card it stands over. A card that is in a box on its way (a split, a zoom: `render_pane` is given the rect of
    /// the box's corner then) is not this rect, and its head is inside it for the length of the move.
    pub top: Vec<(PaneId, Rect)>,
    /// How tall the row is, which is how far above its card a head begins. Nothing where the buttons stand over the heads (`over`): the heads are in their cards.
    pub row: f32,
    /// The bar's buttons stand over the right end of the head of the card at the window's right edge, and every head stays in its card (the Glass of a Mac: there is no row).
    pub over: bool,
    /// The card of Files and Changes while it is drawn and `over` holds: it may be the card that the buttons stand over, and its head gives up the room they lie over too.
    pub dock: Option<Rect>,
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
    /// ground under everything (`caption.rs`). The Glass of a Mac has no such row (`bar_over_the_heads`): its heads are in their cards.
    pub(super) fn row_joins_card(&self) -> bool {
        self.heads_are_in_the_bar() && !self.bar_over_the_heads() && !crate::caption::windows_window()
    }

    /// Whether the bar's buttons of this frame stand over the heads of the cards and not in a row of their own (`HeadRow::over`).
    pub(super) fn bar_over_the_heads(&self) -> bool {
        self.sidebar.one_row.head_row.borrow().as_ref().is_some_and(|row| row.over)
    }

    /// Whether the buttons of the bar will stand over the heads in a window this wide: the Glass of a Mac with the list at the left and no browser window (`heads_in_the_bar`), which
    /// is the one case where it has no bar row over its cards (`one_surface.rs`). A list that is put away is the window in one row (`one_row.rs`), which draws no bar at all.
    pub(super) fn bar_goes_over_the_heads(&self, window_width: f32) -> bool {
        self.glass_cards() && self.heads_in_the_bar(window_width)
    }

    /// Whether a card has a line round it: every card does, but in a Light look of the Glass of a Mac, where a card is only a fill one step off the ground and the window has no
    /// outline at all (Rex Beta's, measured). A Dark look has the hairline, and so has every look of Classic and of a window of Windows.
    pub(super) fn card_has_outline(&self) -> bool {
        !(self.glass_cards() && self.theme.appearance == Appearance::Light)
    }

    /// The colour a program's screen gives the card of this pane, when it paints the whole edge of it in one colour and the pane is not a Thread; none otherwise.
    pub(super) fn card_ground(&self, id: PaneId, cx: &gpui_kit::App) -> Option<Hsla> {
        let pane = self.panes.get(&id)?;
        pane.view.read(cx).ground.worn(&self.theme.term).filter(|_| !pane.shows_chat())
    }

    /// The line round the card of a pane: the faint one every card has (none in a Light look of the Glass of a Mac: `card_has_outline`), or the pane's focus line where it has the
    /// keyboard among several and the focus line is the pane's own border. The card and its row (`render_row_fills`) take it from here, so that the line down their side is one colour.
    pub(super) fn card_edge(&self, focused: bool) -> Hsla {
        let multiple = self.layout.panes.len() > 1;
        if focused && multiple && focus_border::Look::of(&self.config).is_today() {
            self.theme.pane_focus
        } else if self.card_has_outline() {
            self.theme.card_border
        } else {
            gpui_kit::transparent_black()
        }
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

    /// Written once in each frame, after the panes are laid out: which heads stand in the bar's row, or where the bar's buttons stand over the heads (`over`, the Glass of a Mac).
    /// `top` is where the cards begin, the row's height (nothing in `over`, where the heads stay in their cards); `dock` is the card of Files and Changes where it is drawn.
    pub(super) fn note_head_row(&self, merged: bool, over: bool, panes: &[(PaneId, Rect)], dock: Option<Rect>, top: f32) {
        let row = merged.then(|| HeadRow {
            top: panes.iter().filter(|(_, rect)| rect.y <= top + 0.5).copied().collect(),
            row: if over { 0.0 } else { top },
            over,
            dock: dock.filter(|_| over),
        });
        self.sidebar.one_row.head_row.replace(row);
    }

    /// Whether the heads of this frame are in the bar's row, or the bar's buttons stand over them: the bar then draws only its right side, at the right end, and names no tab.
    pub(super) fn heads_are_in_the_bar(&self) -> bool {
        self.sidebar.one_row.head_row.borrow().is_some()
    }

    /// How much of the row, from the bar's left edge `left`, the heads keep before the bar's buttons are judged: the head that stands farthest to the right begins where its card
    /// does and keeps `HEAD_LEAST` of it (the whole of a card that is narrower; the card of Files and Changes keeps `DOCK_HEAD_LEAST` where the buttons stand over it). The bar's right
    /// side is given what is left of the row, so it drops the project, a new task and the files, in that order, before that head is squeezed (the heads to its left are not under the buttons).
    pub(super) fn heads_take(&self, left: f32) -> f32 {
        let frame = self.sidebar.one_row.head_row.borrow();
        let last = frame.as_ref().and_then(|row| {
            let panes = row.top.iter().map(|(_, rect)| (*rect, HEAD_LEAST));
            panes.chain(row.dock.map(|rect| (rect, DOCK_HEAD_LEAST))).max_by(|a, b| a.0.x.total_cmp(&b.0.x))
        });
        last.map_or(HEAD_LEAST, |(rect, least)| (rect.x - left).max(0.0) + least.min(rect.w))
    }

    /// How much less room the bar's right side has than its own accounting (`bar::keeps_room`) says where its buttons stand over a head: that accounting ends the row at the window's
    /// edge with a rim of `INSET`, and over a head the card's gutter lies beyond the row and the head's own padding and the card's line inside it, so that the last button ends where the
    /// last button of a head would.
    pub(super) fn room_the_card_edge_takes(&self) -> f32 {
        if !self.bar_over_the_heads() {
            return 0.0;
        }
        (self.surface.get().margins.right + design::pane_head().right + one_row::PANE_EDGE - INSET).max(0.0)
    }

    /// How far under the window's top a menu that hangs from one of the bar's buttons begins: two points under the button, whether the bar is a row or its buttons stand over a head.
    pub(super) fn bar_menu_top(&self) -> f32 {
        if self.bar_over_the_heads() { one_surface::head_middle() + design::rhythm::CONTROL / 2.0 + 2.0 } else { bar_row() - 6.0 }
    }

    /// The head of this pane when it stands in the bar's row, drawn over the card at `rect`; none when it is inside its card (and in the Glass of a Mac, where it always is).
    pub(super) fn head_in_row(&self, id: PaneId, rect: Rect) -> Option<InRow> {
        let frame = self.sidebar.one_row.head_row.borrow();
        let row = frame.as_ref().filter(|row| !row.over)?;
        row.top.iter().any(|(pane, at)| *pane == id && *at == rect).then(|| InRow {
            row: row.row,
            taken: taken_by_the_group(rect.x, rect.right(), self.sidebar.one_row.group_left.get(), 0.0),
        })
    }

    /// How much of the head of this pane the bar's buttons lie over where they stand over the heads (`HeadRow::over`): the head stays in its card and is that much narrower; nothing
    /// for a pane that stops short of them, and nothing in any frame that has a row.
    pub(super) fn head_under_the_group(&self, id: PaneId, rect: Rect) -> f32 {
        let frame = self.sidebar.one_row.head_row.borrow();
        let Some(row) = frame.as_ref().filter(|row| row.over) else {
            return 0.0;
        };
        if row.dock.is_some() || !row.top.iter().any(|(pane, at)| *pane == id && *at == rect) {
            // The card of Files and Changes is at the window's right edge when it is drawn, and it is the one the buttons are over.
            return 0.0;
        }
        taken_by_the_group(rect.x, rect.right(), self.sidebar.one_row.group_left.get(), 0.0)
    }

    /// The same for the head of the card of Files and Changes at `rect`: what the buttons lie over where that card is the one at the window's right edge.
    pub(super) fn dock_under_the_group(&self, rect: Rect) -> f32 {
        let frame = self.sidebar.one_row.head_row.borrow();
        match frame.as_ref().and_then(|row| row.dock.filter(|dock| row.over && *dock == rect)) {
            Some(dock) => taken_by_the_group(dock.x, dock.right(), self.sidebar.one_row.group_left.get(), 0.0),
            None => 0.0,
        }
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

    /// The head of the Files card keeps what it cannot do without: its margins, the switch and the way to put the card away, inside the card's line. The card at its own least holds that
    /// with room over, and the room over is where the one menu's button stands; a head kept at less (150 was) had its close button under the buttons at the card's default width.
    #[test]
    fn the_files_head_keeps_its_margins_its_switch_and_its_close_inside_the_cards_line() {
        assert_eq!(DOCK_HEAD_LEAST, card::HEAD_BARE + 2.0 * one_row::PANE_EDGE);
        // The head's real need is above the number it was first laid to.
        const { assert!(DOCK_HEAD_LEAST > 150.0) };
        // A card at its least has room over for the one menu's button.
        const { assert!(files_panel::CHANGES_LEAST > DOCK_HEAD_LEAST + design::rhythm::CONTROL) };
    }
}
