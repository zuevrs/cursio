//! The head of a pane in the bar's row (`design22_one_row_chrome`, the owner's way A), and the bar's buttons over the heads of the cards (`design33_glass_like_rex`).
//!
//! A window of a Mac, in EITHER interface style, has no row over its cards where the list of the tabs stands at the left (as Rex Beta lays its window out; the Glass had it from
//! `design33`, Classic from `design34_classic_the_same_rounds`, his words of 2026-11-11 about the picture of Classic: «видно проблемы что были в глассе с раундами»), and since build324
//! (his A937a, 2026-11-16: «и на виндоус наверное тоже») a window of Windows has none either. The cards begin the gutter of 8 under the window's top (`one_surface.rs`), every head stays
//! in its card, and the bar's buttons stand at the right end of the head of the card at the window's right edge (`HeadRow::over`), which gives up the room they lie over: the pane at
//! the top right, or the Files and Changes card when it is open. The list's own top row is the row that is left of the window, its middle on the middle of that head: with the
//! window's buttons at its left on a Mac (the lights), with its own buttons only on Windows, whose three buttons stand at the RIGHT end (`caption.rs`).
//!
//! On Windows those three buttons (138 points, as tall as the bar) stand over the top right corner of the window, over a strip that moves the window, and over the card at the window's right
//! edge. The bar keeps clear of them (`bar::bar_caption_room`: its right end is the caption's room short of where a Mac's is) and the head of that card gives up the room of both, so
//! that no control of a head and no button of the bar is under a button of the caption. A narrow window drops the bar's buttons first (they are lines of the one menu, `bar_draws`) and keeps
//! the head's least (`HEAD_LEAST`) as long as there is room for both; the last test of `head_row_tests` reads the head and the bar in windows of 1180, 700 and 560 points, the least a window has.
//!
//! design22, the head of a pane in the bar's row, is what a window of Windows had until build324: with the tabs in a list at the left the window had two rows over a Thread, the bar (44
//! points) and, inside the card, the head of the pane (36); the head moved up into the bar's row, from the card's left edge to where the bar's own buttons begin at the right, and the card had no
//! head of its own (`HeadRow::row`, `head_in_row`, `InRow`). No window is laid that way now (`Workspace::rex_geometry` is true for every window); the code stays for the day it says no again.
//! A pane that is not in the top row (the lower one of two stacked), a list at the right edge (`tabs_side`: the bar is the row it always was there), the tabs along the top and a window under
//! 480 points keep the head inside the card, as they always did.

use super::*;
use crate::design;
use crate::theme::Appearance;

/// How much room the head at the right end of the row keeps for itself when the bar's buttons are judged: the least at which a head still has its mark, a name and the `...` and the
/// close button (`pane_view::header_fit_with`: the padding, the tile, three gaps, a name of 30 and two buttons come to about 150). The bar's right side keeps what the rest of
/// the row leaves (`bar::bar_draws`), as it does with the tabs along the top.
pub(super) const HEAD_LEAST: f32 = 160.0;

pub(super) const THREAD_BUTTON: f32 = 28.0;

/// The fit calculation and the rendered track must give both targets their full width.
pub(super) const FORM_WIDTH: f32 = 2.0 * (controls::SEGMENT_TRACK + controls::SEGMENT_INSET);

impl Workspace {
    /// Each choice names an explicit destination. The existing switch handles a second
    /// press during startup, including returning to the form the pane came from.
    pub(super) fn form_switch(
        &self,
        id: PaneId,
        shows_chat: bool,
        still_opening: bool,
        no_way_back: bool,
        menu_open: bool,
        cx: &mut Context<Self>,
    ) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let keys = Some(crate::keymap::live::shown("switch-form")).filter(|keys| !keys.is_empty());
        let choices = [(false, tr!("Thread")), (true, tr!("Terminal"))].map(|(terminal, label)| {
            let button = forms::switch_button(terminal);
            let active = shows_chat != terminal;
            let name = button.probe;
            let to = button.to;
            let hint = if still_opening { tr!(forms::STILL_OPENING_TIP) } else { label };
            let choice = controls::segment((name, id), "", active, theme)
                .px_0()
                .w(px(controls::SEGMENT_TRACK))
                .justify_center()
                .child(glyph(button.picture, controls::ICON_SMALL, if active { theme.text } else { theme.text_dim }))
                .when(!menu_open, |choice| choice.tooltip(widgets::tip(tr!("Switch Thread and Terminal"), Some(hint), keys.map(str::to_string), theme)))
                .when(no_way_back && !active, |choice| choice.opacity(0.5))
                .on_mouse_down(MouseButton::Right, self.hide_on_right_press("pane-switch", cx))
                .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                    cx.stop_propagation();
                    if !active && !no_way_back {
                        this.switch_form_with(id, Some(to), event.click_count() > 1, window, cx);
                    }
                }));
            probe::named(controls::announce_choice(choice, label, active), move || format!("{name}-{id}"))
        });
        controls::segmented(theme).w(px(FORM_WIDTH)).children(choices).into_any_element()
    }
}

/// Give the live controls priority in a split. Expand them only after the
/// title, the pane menu and each available action have a place.
pub(super) fn thread_tools(width: f32, call: Option<bool>, share: Option<bool>, bot: bool) -> ([f32; 3], f32) {
    let mut room = (width - HEAD_LEAST).max(0.0);
    let initial = room;
    let states = [call, share, bot.then_some(false)];
    let mut sizes = [0.0; 3];
    for live in [true, false] {
        for (index, state) in states.iter().enumerate() {
            let slot = THREAD_BUTTON + design::rhythm::BETWEEN_BUTTONS;
            if *state == Some(live) && room >= slot {
                sizes[index] = THREAD_BUTTON;
                room -= slot;
            }
        }
    }
    // Give the shared target its name before spending the rest on the call's waveform.
    for (index, width) in [(1, 180.0), (1, 120.0), (0, 224.0), (0, 84.0)] {
        let extra = width - THREAD_BUTTON;
        if states[index] == Some(true) && sizes[index] == THREAD_BUTTON && room >= extra {
            sizes[index] = width;
            room -= extra;
        }
    }
    (sizes, initial - room)
}

/// The same for the head of the Files and Changes card when the bar's buttons stand over it (`HeadRow::over`): what the head holds without the count and the chip of the
/// pull request, which give way first (`card::head_fit_with`): its margins, the switch between the two views and the way to put the card away (`card::HEAD_BARE`), and the line round
/// the card that the head stands inside. Under it the buttons would lie over the way to put the card away, which is never covered.
pub(super) const DOCK_HEAD_LEAST: f32 = card::HEAD_BARE + 2.0 * one_row::PANE_EDGE;

/// Whether the head of the card of Files and Changes, `card_width` wide with the bar's buttons lying over `under_group` of it, has room for the way to put the card away beside the
/// switch (`extra` wider than Files and Changes alone: the tabs of plugins that stand in it). Where it has not, the way is not drawn (fix390, A791): a button under another cannot be
/// pressed, and one that is half covered shows what is not true. The bar gives way first (the mark is its first mark alone, then the menu's button is all that is left, `bar_draws`), so this
/// holds in every card that has its least; it is the net under a card that has less than that.
pub(super) fn dock_close_fits(card_width: f32, under_group: f32, extra: f32) -> bool {
    card_width - under_group >= card::HEAD_BARE + extra + 2.0 * one_row::PANE_EDGE
}

/// Whether the head of the card of Files and Changes draws a cross of its own to put the card away. Where the bar's buttons lie over the right end of the head (`under_group` is more than nothing: the
/// window with the list at the left) the bar's Files button stands right there and puts the card away too, so a cross beside it would be a second way to do one thing (his A899e, shot05): the head has none. Where no
/// button of the bar is over the head (a window in one row with the list put away, a list at the right, the tabs along the top) the cross is the one way and stays, and so it does where the bar's
/// button is not drawn (`files_away`: a person hid it, or the room took it), so that the card is never left with no way to put it away in sight. Either way it is drawn only where it fits (`dock_close_fits`).
pub(super) fn dock_close_drawn(card_width: f32, under_group: f32, extra: f32, files_away: bool) -> bool {
    (under_group == 0.0 || files_away) && dock_close_fits(card_width, under_group, extra)
}

/// A group that no element carries. A bar button that lies over a head is `shown_with` it while the pointer is not on that head: nothing holds the group, so the button's picture is
/// clear (`controls::IconButton::shown_with`: a group that nothing carries is never hovered), and while the pointer is on the head the button is given no group at all and is drawn (his A949f).
pub(super) const CLEAR: &str = "bar-over-head-clear";

/// What one frame decided about the heads in the bar's row (`Workspace::note_head_row`): written when the window is laid out, read by what draws the heads, the bar and
/// the menus that hang from a head. None while every head is inside its card and no bar's buttons stand over one.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct HeadRow {
    /// The panes whose heads stand in the row, each with the card it stands over. A card that is in a box on its way (a split, a zoom: `render_pane` is given the rect of
    /// the box's corner then) is not this rect, and its head is inside it for the length of the move.
    pub top: Vec<(PaneId, Rect)>,
    /// How tall the row is, which is how far above its card a head begins. Nothing where the buttons stand over the heads (`over`): the heads are in their cards.
    pub row: f32,
    /// The bar's buttons stand over the right end of the head of the card at the window's right edge, and every head stays in its card (there is no row: a window with the list at the left, a Mac's or a Windows').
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
    bar::keeps_room(draws.carried, draws.files, draws.board, draws.project) + update
}

impl Workspace {
    /// Whether the bar's buttons of this frame stand over the heads of the cards and not in a row of their own (`HeadRow::over`).
    pub(super) fn bar_over_the_heads(&self) -> bool {
        self.sidebar.one_row.head_row.borrow().as_ref().is_some_and(|row| row.over)
    }

    /// Whether the buttons of the bar will stand over the heads in a window this wide: every window, in either style, with the list at the left (`heads_in_the_bar`), which is
    /// the one case where it has no bar row over its cards (`one_surface.rs`). A list that is put away is the window in one row (`one_row.rs`), which draws no bar at all.
    pub(super) fn bar_goes_over_the_heads(&self, window_width: f32) -> bool {
        self.rex_geometry() && self.heads_in_the_bar(window_width)
    }

    /// Whether a card has a line round it: every card does, but in a Light look of the Glass (a Mac's or a Windows'), where a card is only a fill one step off the ground and the window has no
    /// outline at all (Rex Beta's, measured). A Dark look has the hairline, and so has every look of Classic: the line is the material of the card, and
    /// Classic's cards, which lie where the Glass's do, keep theirs.
    pub(super) fn card_has_outline(&self) -> bool {
        !(self.glass_cards() && self.theme.appearance == Appearance::Light)
    }

    /// The colour a program's screen gives the card of this pane, when it paints the whole edge of it in one colour and the pane is not a Thread; none otherwise.
    pub(super) fn card_ground(&self, id: PaneId, cx: &gpui_kit::App) -> Option<Hsla> {
        let pane = self.panes.get(&id)?;
        pane.view.read(cx).ground.worn(&self.theme.term).filter(|_| !pane.shows_chat())
    }

    /// The line round the card of a pane: the one line every card has (`design::card_line`; none in a Light look of the Glass: `card_has_outline`), or the pane's focus line where it has the
    /// keyboard among several and the focus line is the pane's own border. The focus line is quieter in a window that is not in front (`pane_fade::AWAY_LINE`).
    pub(super) fn card_edge(&self, focused: bool) -> Hsla {
        let multiple = self.layout.panes.len() > 1;
        if focused && multiple && focus_border::Look::of(&self.config).is_today() {
            self.theme.pane_focus.opacity(self.fades.line_strength())
        } else if self.card_has_outline() {
            crate::design::card_line(&self.theme)
        } else {
            gpui_kit::transparent_black()
        }
    }

    /// Whether the heads of the panes at the top stand in the bar's row: the list of the tabs is at the LEFT (the layout has it there: not put away, not hiding, not a window
    /// under 480 points, and `tabs_side` is `left`). With the list at the right the heads stay in their cards and the bar is the row it always was there (the owner's to change
    /// by a word: the rule where design22 and `tabs_side` meet). The head of a pane of the Browser is a head like the others, so it stands in the row with them.
    pub(super) fn heads_in_the_bar(&self, window_width: f32) -> bool {
        self.list_edges(window_width).left > 0.0
    }

    /// Written once in each frame, after the panes are laid out: which heads stand in the bar's row, or where the bar's buttons stand over the heads (`over`: the list at the left).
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

    /// The head of this pane when it stands in the bar's row, drawn over the card at `rect`; none when it is inside its card (and in every window now, where it always is: `rex_geometry`).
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

    /// The pane whose head the bar's buttons lie over, with the strip of that head in design points: the card's width, from the card's top line down to the foot of the head, which is
    /// the head and the room beside it that the buttons lie over. None where no head has them over it: the buttons lie over the head of the card of Files and Changes while that is
    /// drawn (a head that no pane's is), and in any frame that has a row.
    pub(super) fn head_under_the_buttons(&self) -> Option<(PaneId, Rect)> {
        let frame = self.sidebar.one_row.head_row.borrow();
        let row = frame.as_ref().filter(|row| row.over && row.dock.is_none())?;
        let group_left = self.sidebar.one_row.group_left.get();
        let (id, card) = row.top.iter().find(|(_, card)| taken_by_the_group(card.x, card.right(), group_left, 0.0) > 0.0)?;
        Some((*id, Rect::new(card.x, card.y, card.w, one_row::PANE_EDGE + design::pane_head().height)))
    }

    /// Whether the pointer is on the strip of this pane's head (`head_sensor`): the head's own band, or the room beside it that the bar's buttons lie over. Then the whole of the head is drawn,
    /// its own parts and those buttons, as one thing (his A949f): the pointer that goes from the head's `...` to the Files button does not pass a place where the one goes and the other stays.
    pub(super) fn head_pointed_at(&self, id: PaneId) -> bool {
        self.sidebar.one_row.head_pointed.get() && self.head_under_the_buttons().is_some_and(|(pane, _)| pane == id)
    }

    /// What a bar button that lies over a head is `shown_with` (his A949f): the head's own buttons come with the pointer on the head (`render_pane`), and so do these, because they stand at
    /// the right end of that head and are part of it to the eye. A group that nothing carries (`CLEAR`) keeps the picture clear; none draws it. The picture is drawn while the pointer is on the
    /// strip of the head (`head_sensor`), while a menu or a card hangs from that head or from one of these buttons (the pointer is on that), and while the card of Files and Changes is open: the
    /// button is the one way to put it away there (his A899e), so it is never clear then.
    pub(super) fn reveal_over_the_head(&self) -> Option<&'static str> {
        let (id, _) = self.head_under_the_buttons()?;
        // The one menu that hangs from these buttons is the line `Hide this button` that a right press brings up (`customize_view`); the bar's own menu is the foot's while they lie over a head.
        let own_menu = self.sidebar.menu.as_ref().is_some_and(|menu| menu.layer == "customize-menu");
        let shown = self.files.open || self.head_pointed_at(id) || own_menu || self.head_held_open(id);
        (!shown).then_some(CLEAR)
    }

    /// A box over the strip of the head that the bar's buttons lie over, clear and under the buttons, which says whether the pointer is on that strip (`head_pointed`): `row_left` and
    /// `row_top` are where the bar's row begins in design points, and the box is laid in the row's own measures. The strip is the head and the room beside it that the buttons take, so
    /// that the buttons come with the head and stay while the pointer is on one of them. None where no head has the buttons over it, which also puts the answer back to "not on it": a
    /// box that comes again after the card of Files was drawn is asked afresh, and a pointer that left meanwhile would otherwise leave the buttons drawn.
    pub(super) fn head_sensor(&self, row_left: f32, row_top: f32, cx: &mut Context<Self>) -> Option<gpui_kit::AnyElement> {
        let Some((_, strip)) = self.head_under_the_buttons() else {
            self.sidebar.one_row.head_pointed.set(false);
            return None;
        };
        Some(
            div()
                .id("bar-head-sensor")
                .absolute()
                .left(px(strip.x - row_left))
                .top(px(strip.y - row_top))
                .w(px(strip.w))
                .h(px(strip.h))
                .on_hover(cx.listener(|this, pointed: &bool, _, cx| {
                    if this.sidebar.one_row.head_pointed.replace(*pointed) != *pointed {
                        cx.notify();
                    }
                }))
                .into_any_element(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn single_and_split_threads_share_one_files_toggle_and_only_bots_take_an_inspector_slot() {
        for bots in [&[false][..], &[true], &[false, false], &[false, true], &[true, false], &[true, true]] {
            let bar = bar::bar_draws_with(true, 1000.0, &crate::chrome_buttons::Hidden::default(), false, false);
            let mut files = usize::from(bar.files);
            let mut settings = 0;
            for &bot in bots {
                let ([_, _, inspector], used) = thread_tools(500.0, None, None, bot);
                if inspector > 0.0 {
                    if bot { settings += 1 } else { files += 1 }
                }
                assert_eq!(used > 0.0, bot);
            }
            assert_eq!(files, 1);
            assert_eq!(settings, bots.iter().filter(|&&bot| bot).count());
        }
    }

    #[test]
    fn in_a_split_a_live_share_keeps_a_way_back_before_an_idle_call() {
        let one = HEAD_LEAST + THREAD_BUTTON + design::rhythm::BETWEEN_BUTTONS;
        let ([call, share, _], used) = thread_tools(one, Some(false), Some(true), true);
        assert!(share > 0.0 && call == 0.0 && used <= one - HEAD_LEAST);
        for width in 0..800 {
            let width = width as f32;
            let (_, used) = thread_tools(width, Some(true), Some(true), true);
            assert!(used <= (width - HEAD_LEAST).max(0.0));
        }
    }

    #[test]
    fn expanding_a_call_does_not_take_the_name_away_from_a_live_share() {
        let mut previous = 0.0;
        for width in 0..800 {
            let width = width as f32;
            let ([_, share, _], _) = thread_tools(width, Some(true), Some(true), true);
            let ([_, idle_call, _], _) = thread_tools(width, Some(false), Some(true), true);
            assert!(share >= previous);
            // A lone icon goes to the active call. Once the name fits, starting a call must keep it.
            if idle_call > THREAD_BUTTON {
                assert_eq!(share, idle_call);
            }
            previous = share;
        }
        assert!(previous > THREAD_BUTTON);
    }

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

    /// fix390, A791: the way to put the card of Files away is drawn only where the head has room for it beside the switch once the bar's buttons are taken off its width.
    #[test]
    fn the_close_of_the_files_head_is_drawn_only_where_the_head_has_room_for_it_beside_the_switch() {
        // The card at its least with the menu's button over it (the bar's last button and its rim) keeps the way, and so does the card with nothing over it.
        assert!(dock_close_fits(crate::workspace::PANEL_LEAST, 0.0, 0.0));
        assert!(dock_close_fits(crate::workspace::PANEL_LEAST, design::rhythm::CONTROL + design::rhythm::BETWEEN_BUTTONS, 0.0));
        // The least of the head is the width at which it just does, and a point under it does not.
        assert!(dock_close_fits(DOCK_HEAD_LEAST, 0.0, 0.0) && !dock_close_fits(DOCK_HEAD_LEAST - 1.0, 0.0, 0.0));
        // What the buttons lie over is taken off, and the tabs of plugins that stand in the switch keep their room first.
        assert!(!dock_close_fits(DOCK_HEAD_LEAST + 10.0, 30.0, 0.0));
        assert!(!dock_close_fits(DOCK_HEAD_LEAST, 0.0, 20.0) && dock_close_fits(DOCK_HEAD_LEAST + 20.0, 0.0, 20.0));
    }

    /// His A899e: the cross of the Files head is the one way where no button of the bar is over the head, and the bar's Files button is the way where one is.
    #[test]
    fn the_files_head_has_a_cross_of_its_own_only_where_the_bars_files_button_is_not_over_it() {
        let wide = crate::workspace::PANEL_LEAST + 100.0;
        // Nothing of the bar over the head: the cross is the way.
        assert!(dock_close_drawn(wide, 0.0, 0.0, false));
        // The bar's buttons are over the head and its Files button is drawn: the head has no cross of its own.
        assert!(!dock_close_drawn(wide, 40.0, 0.0, false));
        // They are over the head but the Files button is not drawn (hidden, or no room for it): the cross is the way, where it fits.
        assert!(dock_close_drawn(wide, 40.0, 0.0, true));
        assert!(!dock_close_drawn(DOCK_HEAD_LEAST + 10.0, 30.0, 0.0, true), "where it does not fit it is not drawn, as it was not");
        assert!(!dock_close_drawn(DOCK_HEAD_LEAST - 1.0, 0.0, 0.0, false));
    }

    /// The head of the Files card keeps what it cannot do without: its margins, the switch and the way to put the card away, inside the card's line. The card at its own least holds that
    /// with room over, and the room over is where the one menu's button stands; a head kept at less (150 was) had its close button under the buttons at the card's default width.
    #[test]
    fn the_files_head_keeps_its_margins_its_switch_and_its_close_inside_the_cards_line() {
        assert_eq!(DOCK_HEAD_LEAST, card::HEAD_BARE + 2.0 * one_row::PANE_EDGE);
        // The head's real need is above the number it was first laid to.
        const { assert!(DOCK_HEAD_LEAST > 150.0) };
        // A card at its least has room over for the one menu's button.
        const { assert!(crate::workspace::PANEL_LEAST > DOCK_HEAD_LEAST + design::rhythm::CONTROL) };
    }
}
