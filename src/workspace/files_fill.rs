//! The panel of files and changes that fills the window (b3556): Cursor's `enterEditorPanelFullscreen` and `exitEditorPanelFullscreen`, which share Shift-Command-M in Rex Beta and in
//! Cursor. The panes are not laid out again: the panel is drawn over them, after the panes (as the card of a crossing is, `render_files_layers`),
//! so that no program in a pane is told another size and what the panes were is there when the panel is put back. A window in one row (its tab list put away) lends its first card to the
//! window's own buttons, and the panel does not lie over that card: there the key says so.
//!
//! The way in and the way back are the key, the line of the `...` (`panel_menu.rs`) and the button of the head (`files_view::fill_tool`, as a pane has its Zoom); the three say the same words
//! (`fill_words`). A double press on the bare stretch of the head (`head_press.rs`) is the same way, and so is Escape once nothing in the panel has anything left to put away (`escape_from_the_panel`),
//! the way back only. The panel moves between its card and the room it fills (`follow_files_fill`) as it moves when it opens, instead of jumping.

use super::tabs_side::Room;
use super::*;

/// The room that the panel takes when it fills the window: from the first card to the last, as high as the cards are. None where no panel is drawn.
pub(super) fn fill_room(room: &Room) -> Option<Rect> {
    let files = room.files?;
    let (mut left, mut top, mut right, mut bottom) = (f32::INFINITY, f32::INFINITY, f32::NEG_INFINITY, f32::NEG_INFINITY);
    for card in [room.panes, files] {
        left = left.min(card.x);
        top = top.min(card.y);
        right = right.max(card.x + card.w);
        bottom = bottom.max(card.y + card.h);
    }
    Some(Rect::new(left, top, right - left, bottom - top))
}

pub(super) const SHEET_EDGE: f32 = crate::design::LG;
pub(super) const SHEET_WIDE: f32 = 1080.0;
pub(super) const SHEET_TALL: f32 = 720.0;
pub(super) const SHEET_COMPACT: f32 = 560.0;
pub(super) const SHEET_COMPACT_TALL: f32 = 520.0;
pub(super) const SHEET_SPLIT: f32 = 760.0;
const NOTICE_LANE: f32 = notice_card::TOP + notice_card::HEIGHT + notice_card::BETWEEN;

/// Keep the sheet centred and leave the same clearance whether a notice is present or absent.
fn sheet_rect(area: Rect, two_column: bool, reserve_top_lane: bool) -> Rect {
    let lane = if reserve_top_lane { NOTICE_LANE } else { 0.0 };
    let available = (area.w - 2.0 * SHEET_EDGE).max(0.0);
    let (width, height) = if two_column && available >= SHEET_SPLIT {
        (SHEET_WIDE, SHEET_TALL)
    } else {
        (SHEET_COMPACT, SHEET_COMPACT_TALL)
    };
    let w = available.min(width);
    let h = (area.h - 2.0 * (SHEET_EDGE + lane)).clamp(0.0, height);
    Rect::new(area.x + (area.w - w) / 2.0, area.y + (area.h - h) / 2.0, w, h)
}

/// What the panel's way to fill the window says, and what it says once it fills it: the line of the `...` and the tip of the button of the head both read it, so the two are one thing.
pub(super) fn fill_words(filling: bool) -> &'static str {
    if filling { tr!("Put the panel back") } else { tr!("Fill the window") }
}

/// The picture of that way: the window's own full-size sign while the panel is a card, and its smaller sign while it fills the window.
pub(super) fn fill_glyph(filling: bool) -> &'static str {
    if filling { assets::MINIMIZE } else { assets::MAXIMIZE }
}

/// The move of the panel between its card and the room it fills is the one of its own opening (`files_view::eased_dock_box`: `design::motion::SIDEBAR`), so that the panel moves the same way
/// whichever way it goes.
const GLIDE: crate::design::motion::Move = crate::design::motion::SIDEBAR;

/// Where the box of the panel is `elapsed` after it began to go from `from` to the box `to` that it ends in: on `from` as it begins and exactly on `to` once `GLIDE` has gone by.
pub(super) fn fill_box(from: Rect, to: Rect, elapsed: Duration) -> Rect {
    super::glide::lerp_rect(from, to, super::glide::along(GLIDE, elapsed))
}

/// The panel on its way between its card and the room it fills: the box it was drawn at when the move began and when it began.
#[derive(Clone, Copy, Debug)]
pub(super) struct FillGlide {
    pub(super) from: Rect,
    pub(super) since: Instant,
    // Use the destination while moving. The drawn width may still be on the other side of the split.
    wide: bool,
}

/// Start at the last drawn box when a visible panel changes mode (docked or floating,
/// compact or wide). Opening the panel from scratch has its own animation.
pub(super) fn glide_start(before: Option<(bool, Rect)>, now: Option<bool>) -> Option<Rect> {
    match (before, now) {
        (Some((was, at)), Some(now)) if was != now => Some(at),
        _ => None,
    }
}

impl FilesPanel {
    /// What a frame does with the glide: it is given the card where the panel stands and the room it fills when it does (`card`, `fill`: none where it is not drawn), whether motion is wanted and the
    /// time. When the panel began to fill the window since the frame before, or stopped, it glides between the two boxes for as long as its opening takes; where motion is not wanted it is at its end
    /// at once. The box it is drawn at is kept for the next frame, the one the glide has now while one runs, so that a key pressed in the middle of a move turns it back from where it is.
    fn follow_fill(&mut self, card: Option<Rect>, fill: Option<Rect>, moves: bool, now: Instant) {
        let ends = fill.or(card);
        let filling = ends.map(|_| fill.is_some());
        let wide = fill.map(|rect| rect.w >= SHEET_SPLIT);
        let from = glide_start(self.fill_stood, filling).or_else(|| {
            let (true, at) = self.fill_stood? else { return None };
            let was_wide = self.fill_glide.map_or(at.w >= SHEET_SPLIT, |glide| glide.wide);
            glide_start(Some((was_wide, at)), wide)
        });
        if !moves || ends.is_none() {
            self.fill_glide = None;
        } else if let Some(from) = from {
            self.fill_glide = Some(FillGlide { from, since: now, wide: wide.unwrap_or(false) });
        }
        let drawn = ends.map(|rect| self.fill_glide_at(rect, moves, now).unwrap_or(rect));
        self.fill_stood = filling.zip(drawn);
    }

    /// The box of the panel at `now` while it is between its card and the room it fills, `to` being the box it ends in; none when it is not on the move, or where motion is not wanted.
    fn fill_glide_at(&self, to: Rect, moves: bool, now: Instant) -> Option<Rect> {
        let glide = self.fill_glide?;
        let elapsed = now.saturating_duration_since(glide.since);
        (moves && elapsed < GLIDE.time).then(|| fill_box(glide.from, to, elapsed))
    }
}

impl Workspace {
    /// Where the panel is drawn in this frame, when it fills the window: the room of all the cards (`fill_room`) while the person asked for it. What cannot be honoured ends it: a panel put
    /// away or with no room in a window this narrow, and a window in one row, so that it does not come back by itself when the room does.
    pub(super) fn files_fill_rect(&mut self, room: &Room, one_row: bool) -> Option<Rect> {
        if !self.files.open || one_row || room.files.is_none() {
            self.files.fills = false;
        }
        if !self.files.fills { return None }
        let mut area = fill_room(room)?;
        let two_column = if let Some(panel) = &self.files.card.assistant {
            panel.has_siblings()
        } else {
            match self.files.card.view {
                card::View::Files => self.previewing() && self.files.tree.is_some() && self.files_waiting_for().is_none(),
                card::View::Changes => self.card_peeking() && !self.repos_together(),
                _ => false,
            }
        };
        let reserve = self.config.notifications.position.at_top();
        if reserve {
            // The notice stack starts lower when the first row of panes has its own header.
            let extra = (notice_card::top_of(self.first_row_head_reach()) - notice_card::TOP - SHEET_EDGE).max(0.0);
            area.y += extra;
            area.h -= 2.0 * extra;
        }
        Some(sheet_rect(area, two_column, reserve))
    }

    /// Looked at in each frame, after `files_fill_rect`, with the card where the panel stands and the room it fills when it does: the panel glides between the two where motion is wanted
    /// (`design::springs::chrome_moves`: not for reduced motion, and not in a scripted run, where the panel is at its end at once).
    pub(super) fn follow_files_fill(&mut self, card: Option<Rect>, fill: Option<Rect>) {
        self.files.follow_fill(card, fill, crate::design::springs::chrome_moves(), widgets::now());
    }

    /// The box of the panel at this moment while it is between its card and the room it fills, `to` being the box it ends in; none when it is not on the move, or where motion is not wanted.
    pub(super) fn fill_glide_box(&self, to: Rect) -> Option<Rect> {
        self.files.fill_glide_at(to, widgets::moves(), widgets::now())
    }

    /// How much of the head of the panel at `rect` the bar's buttons lie over: where the panel is the card at the window's right edge, what `dock_under_the_group` says, and where it fills the window (or is
    /// on its way there) the buttons are over the right end of its head as they were over the card's, for they are drawn after the panel. Judged by that edge, which the card and the room it fills share.
    pub(super) fn files_under_the_group(&self, rect: Rect) -> f32 {
        let at_the_card = self.dock_under_the_group(rect);
        if at_the_card > 0.0 {
            return at_the_card;
        }
        let frame = self.sidebar.one_row.head_row.borrow();
        match frame.as_ref().filter(|row| row.over).and_then(|row| row.dock).filter(|dock| (dock.right() - rect.right()).abs() < 0.5) {
            Some(_) => super::head_row::taken_by_the_group(rect.x, rect.right(), self.sidebar.one_row.group_left.get(), 0.0),
            None => 0.0,
        }
    }

    /// The panel as it is drawn while it fills the window, or is on its way between its card and the room it fills (`rect` is the box it ends in): over everything that the panes' layer holds, with a
    /// backing that keeps a press and the pointer from the panes under it. On the move it is the box that the glide has now, and the window is drawn again in the next frame until it is at its end
    /// (none is asked for under a clock that a script steps by hand, where time does not go on by itself).
    pub(super) fn render_files_fill(&self, rect: Rect, window: &mut Window, cx: &mut Context<Self>) -> Vec<gpui_kit::AnyElement> {
        let at = match self.fill_glide_box(rect) {
            Some(at) => {
                if !widgets::step_mode() {
                    window.request_animation_frame();
                }
                at
            }
            None => rect,
        };
        let backing = if self.files.fills {
            div().absolute().top_0().left_0().size_full().occlude().bg(assistant_sheet::sheet_scrim())
                .on_mouse_down(MouseButton::Left, cx.listener(|this, _: &MouseDownEvent, window, cx| {
                    window.prevent_default();
                    cx.stop_propagation();
                    this.toggle_files_fill(window, cx);
                }))
        } else {
            div().absolute().left(px(at.x)).top(px(at.y)).w(px(at.w)).h(px(at.h)).occlude()
        };
        let layer = div().absolute().top_0().left_0().size_full().child(self.render_files(at, window, cx));
        vec![backing.into_any_element(), layer.into_any_element()]
    }

    /// Whether the panel fills the window as the next frame will draw it: asked for, open, drawn at this width and not in a window in one row (`files_fill_rect` ends the ask at the frame
    /// that finds otherwise).
    fn fill_stands(&self, window: &Window) -> bool {
        self.files.fills && self.files.open && self.dock_drawn(window) && !self.one_row(f32::from(crate::scale::viewport(window).width))
    }

    /// The keyboard is never in a pane that nobody sees: while the panel fills the window, what would give it to the pane (a palette that goes away, a tab that is opened, a file that is put
    /// away) leaves it with the panel, on the view that the panel shows. True when it did; false where the panel fills nothing now, or has no stop that holds the keyboard (the files of no
    /// folder, a plugin's page, which keeps its own).
    pub(super) fn keep_the_keyboard_in_the_fill(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if !self.files.fills || self.files.fill_keeps {
            return false;
        }
        let view = self.files.card.view;
        if !holds_the_keyboard(view, self.files.tree.is_some()) || !self.fill_stands(window) {
            return false;
        }
        self.files.fill_keeps = true;
        match view {
            card::View::Changes => self.focus_changes_panel(window, cx),
            _ => self.focus_files_panel(window, cx),
        }
        self.files.fill_keeps = false;
        true
    }

    /// Whether the keyboard is in the panel that fills the window, so that an Escape reaches `escape_from_the_panel` (`holds_the_keyboard`): the Fill tool's tip says that Escape puts the panel back
    /// only where it does.
    pub(super) fn escape_puts_the_fill_back(&self) -> bool {
        self.files.fills && holds_the_keyboard(self.files.card.view, self.files.tree.is_some())
    }

    /// The key and the palette's row: the panel fills the window, or is put back where it fills it. With no panel open the key opens it first; a window with no room for it says so, as
    /// the key that opens it does. A window in one row says why it does not fill. The keyboard goes with the panel, for the panes are out of sight, and comes back to the pane when the
    /// panel is put back.
    pub(super) fn toggle_files_fill(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.files.fills && self.files.open {
            self.files.fills = false;
            self.focus_current(window, cx);
            self.touch(cx);
            cx.notify();
            return;
        }
        if self.files.open {
            self.say_if_no_room(window, cx);
        } else {
            self.toggle_files(window, cx);
        }
        if !self.dock_drawn(window) {
            return;
        }
        if self.one_row(f32::from(crate::scale::viewport(window).width)) {
            self.say_here(tr!("The files fill the window only while the tab list is on show: the window's own buttons stand on the first card").to_string(), true, cx);
            return;
        }
        self.files.fills = true;
        // The keyboard goes to the view that the panel shows (the files' tree or the changes' list), and not to the other one.
        if !self.keep_the_keyboard_in_the_fill(window, cx) && self.files.card.view == card::View::Files {
            // An empty window has no tree to receive Escape.
            window.focus(&self.card_stop_handle("files-fill", cx), cx);
        }
        self.touch(cx);
        cx.notify();
    }

    /// The last rung of every Escape that a key of the panel takes. The panel's keys take Escape one thing at a time (the words of a field, what is picked, the file or the change that is read, a menu),
    /// and the Escape that is left over gives the keyboard back to the pane. While the panel fills the window the pane is under it, so there the Escape puts the panel back (`toggle_files_fill`, as the
    /// button and the key do), and the keyboard goes to the pane with it. The keys that ask are those of the panel's own stops, so the keyboard is in the panel: what a program in a pane is sent never
    /// comes here.
    pub(super) fn escape_from_the_panel(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let at = EscapeAt {
            fills: self.fill_stands(window),
            plain: !event.keystroke.modifiers.modified(),
            repeats: event.is_held,
            taken: self.covers_the_window() || self.sidebar.menu.is_some() || self.mark_menu.is_some() || cx.has_active_drag(),
        };
        if at.puts_the_panel_back() {
            self.toggle_files_fill(window, cx);
        } else {
            self.focus_current(window, cx);
        }
    }
}

/// Whether the panel that fills the window has a stop that holds the keyboard on `view`: the Changes list does, and the tree of a folder (`has_tree`); the files of no folder and a plugin's page, which
/// keeps its own keys, have none. Where none holds it the keys never reach `escape_from_the_panel`.
pub(super) fn holds_the_keyboard(view: card::View, has_tree: bool) -> bool {
    match view {
        card::View::Changes => true,
        card::View::Files => has_tree,
        _ => false,
    }
}

/// What stands between an Escape that the panel did not keep for itself and the way out of the fill: it puts the panel back only while the panel fills the window and nothing else has the key.
#[derive(Clone, Copy, Debug)]
pub(super) struct EscapeAt {
    /// The panel fills the window as the next frame draws it (`fill_stands`).
    pub(super) fills: bool,
    /// The key came alone: no Shift, Control, Option or Command is held with it.
    pub(super) plain: bool,
    /// The press is the system's repeat of a key that is held down: a held Escape puts away one thing, never two.
    pub(super) repeats: bool,
    /// A menu, the palette, a sheet or the like is up, or something is being dragged: the Escape is theirs.
    pub(super) taken: bool,
}

impl EscapeAt {
    pub(super) fn puts_the_panel_back(self) -> bool {
        self.fills && self.plain && !self.repeats && !self.taken
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn room(panes: Rect, files: Option<Rect>) -> Room {
        Room { panes, files }
    }

    // Mended to the new fact (his A1089a, rule 8): the Sessions have no panel beside the panes, so the room that the panel fills is the panes' and the card at their edge (it had the Sessions panel's
    // too, at the left of the panes).
    #[test]
    fn the_room_that_the_panel_fills_is_that_of_the_panes_and_the_card_beside_them() {
        let panes = Rect::new(210.0, 8.0, 500.0, 700.0);
        let files_at_the_right = Some(Rect::new(718.0, 8.0, 300.0, 700.0));
        assert_eq!(fill_room(&room(panes, files_at_the_right)), Some(Rect::new(210.0, 8.0, 808.0, 700.0)));
        // With the list at the right the panel stands at the left of the panes.
        let files_at_the_left = Some(Rect::new(210.0, 8.0, 300.0, 700.0));
        let panes_after = Rect::new(518.0, 8.0, 500.0, 700.0);
        assert_eq!(fill_room(&room(panes_after, files_at_the_left)), Some(Rect::new(210.0, 8.0, 808.0, 700.0)));
    }

    #[test]
    fn only_a_detail_with_room_for_both_columns_expands_the_sheet() {
        let area = Rect::new(120.0, 40.0, SHEET_WIDE + 4.0 * SHEET_EDGE, SHEET_TALL + 4.0 * SHEET_EDGE);
        let list = sheet_rect(area, false, false);
        let detail = sheet_rect(area, true, false);
        assert_eq!((list.w, list.h), (SHEET_COMPACT, SHEET_COMPACT_TALL));
        assert_eq!((detail.w, detail.h), (SHEET_WIDE, SHEET_TALL));
        assert_eq!(list.center(), area.center());
        assert_eq!(detail.center(), area.center());
        let limit = Rect { w: SHEET_SPLIT + 2.0 * SHEET_EDGE, ..area };
        assert_eq!(sheet_rect(limit, true, false).w, SHEET_SPLIT);
        let narrow = Rect { w: limit.w - 1.0, ..limit };
        assert_eq!(sheet_rect(narrow, true, false), sheet_rect(narrow, false, false));
    }

    #[test]
    fn the_sheet_keeps_its_edges_and_the_top_notice_lane_even_in_a_short_room() {
        for wide in [false, true] {
            let area = Rect::new(23.0, 41.0, if wide { SHEET_WIDE } else { SHEET_COMPACT }, SHEET_COMPACT_TALL);
            for reserve in [false, true] {
                let rect = sheet_rect(area, wide, reserve);
                let gap = SHEET_EDGE + if reserve { NOTICE_LANE } else { 0.0 };
                assert_eq!((rect.x, rect.right()), (area.x + SHEET_EDGE, area.right() - SHEET_EDGE));
                assert_eq!((rect.y, rect.bottom()), (area.y + gap, area.bottom() - gap));
                let tiny = Rect { w: SHEET_EDGE, h: SHEET_EDGE, ..area };
                let clamped = sheet_rect(tiny, wide, reserve);
                assert_eq!((clamped.w, clamped.h), (0.0, 0.0));
                assert_eq!(clamped.center(), tiny.center());
            }
        }
    }

    #[test]
    fn opening_and_closing_a_detail_glides_once_and_can_reverse_midway() {
        let (mut panel, now) = (FilesPanel::default(), Instant::now());
        let list = sheet_rect(the_room(), false, false);
        let detail = sheet_rect(the_room(), true, false);
        panel.follow_fill(Some(card()), Some(list), true, now);
        panel.follow_fill(Some(card()), Some(detail), true, now);
        assert_eq!(panel.fill_glide_at(detail, true, now), Some(list));
        let next = now + GLIDE.time / 4;
        panel.follow_fill(Some(card()), Some(detail), true, next);
        let at = panel.fill_glide_at(detail, true, next).unwrap();
        assert!(list.w < at.w && at.w < detail.w);
        panel.follow_fill(Some(card()), Some(list), true, next);
        assert_eq!(panel.fill_glide_at(list, true, next), Some(at));
        panel.follow_fill(Some(card()), Some(detail), false, next);
        assert_eq!(panel.fill_stood, Some((true, detail)));
        assert!(panel.fill_glide.is_none());
    }

    #[test]
    fn the_keyboard_is_held_by_the_changes_list_and_the_tree_of_a_folder_and_by_no_other_view() {
        // (what the card shows, whether the files have the tree of a folder, whether a stop of the panel holds the keyboard)
        let table = [
            (card::View::Files, true, true),
            (card::View::Files, false, false),
            (card::View::Changes, true, true),
            (card::View::Changes, false, true),
            (card::View::Plugin, true, false),
            (card::View::Plugin, false, false),
            (card::View::Sessions, true, false),
        ];
        for (view, tree, held) in table {
            assert_eq!(holds_the_keyboard(view, tree), held, "{view:?}, with the tree of a folder: {tree}");
        }
    }

    #[test]
    fn a_panel_that_is_not_drawn_fills_nothing() {
        assert_eq!(fill_room(&room(Rect::new(8.0, 8.0, 500.0, 700.0), None)), None);
    }

    fn card() -> Rect {
        Rect::new(718.0, 8.0, 300.0, 700.0)
    }

    fn the_room() -> Rect {
        Rect::new(210.0, 8.0, 808.0, 700.0)
    }

    #[test]
    fn the_panel_is_on_its_card_as_the_move_begins_and_in_the_room_as_it_ends() {
        assert_eq!(fill_box(card(), the_room(), Duration::ZERO), card());
        assert_eq!(fill_box(card(), the_room(), GLIDE.time), the_room());
        // What is asked for after the end is the end, and the move back is the same move the other way.
        assert_eq!(fill_box(card(), the_room(), GLIDE.time * 3), the_room());
        assert_eq!(fill_box(the_room(), card(), Duration::ZERO), the_room());
        assert_eq!(fill_box(the_room(), card(), GLIDE.time), card());
    }

    #[test]
    fn the_panel_goes_between_the_two_boxes_and_never_outside_them() {
        let steps = 40;
        let mut last = card().w;
        for step in 0..=steps {
            let at = fill_box(card(), the_room(), GLIDE.time * step / steps);
            // The right edge of the card is the window's: it stays, and the left edge goes out to the room's, a little more at each step.
            assert!((at.right() - the_room().right()).abs() < 0.01, "right edge at step {step}: {at:?}");
            assert!(at.w >= last - 0.01 && at.w <= the_room().w + 0.01, "width at step {step}: {at:?}");
            assert!(at.x >= the_room().x - 0.01 && at.x <= card().x + 0.01, "left edge at step {step}: {at:?}");
            assert_eq!((at.y, at.h), (card().y, card().h));
            last = at.w;
        }
    }

    #[test]
    fn a_glide_begins_only_where_the_panel_is_drawn_in_both_frames_and_its_fill_turned() {
        let at = card();
        // It begins to fill, and it stops filling: from the box it was drawn at.
        assert_eq!(glide_start(Some((false, at)), Some(true)), Some(at));
        assert_eq!(glide_start(Some((true, the_room())), Some(false)), Some(the_room()));
        // It stays as it is, opens (nothing was drawn before) or is put away (nothing is drawn now).
        assert_eq!(glide_start(Some((false, at)), Some(false)), None);
        assert_eq!(glide_start(Some((true, the_room())), Some(true)), None);
        assert_eq!(glide_start(None, Some(true)), None);
        assert_eq!(glide_start(None, Some(false)), None);
        assert_eq!(glide_start(Some((true, the_room())), None), None);
    }

    #[test]
    fn the_panel_glides_from_where_it_was_drawn_to_where_it_ends_and_is_there_when_the_time_is_over() {
        let (mut panel, t0) = (FilesPanel::default(), Instant::now());
        // A card that stays a card does not glide, and neither does one that opens: its opening has its own move.
        panel.follow_fill(None, None, true, t0);
        panel.follow_fill(Some(card()), None, true, t0);
        panel.follow_fill(Some(card()), None, true, t0);
        assert_eq!(panel.fill_glide_at(card(), true, t0), None);
        // It begins to fill the window: the first frame is on the card, and the move ends in the room.
        panel.follow_fill(Some(card()), Some(the_room()), true, t0);
        assert_eq!(panel.fill_glide_at(the_room(), true, t0), Some(card()));
        let half = t0 + GLIDE.time / 2;
        let halfway = panel.fill_glide_at(the_room(), true, half).expect("it is on its way");
        assert!(halfway.w > card().w && halfway.w < the_room().w, "{halfway:?}");
        assert_eq!(panel.fill_glide_at(the_room(), true, t0 + GLIDE.time), None, "at the end the panel is in the room, with no glide to draw");
        // Where motion is not wanted it never glides, whichever way it goes.
        let mut still = FilesPanel::default();
        still.follow_fill(Some(card()), None, false, t0);
        still.follow_fill(Some(card()), Some(the_room()), false, t0);
        assert_eq!(still.fill_glide_at(the_room(), false, t0), None);
        assert!(still.fill_glide.is_none());
    }

    #[test]
    fn a_move_that_is_turned_back_in_the_middle_goes_back_from_where_the_panel_is() {
        let (mut panel, t0) = (FilesPanel::default(), Instant::now());
        panel.follow_fill(Some(card()), None, true, t0);
        panel.follow_fill(Some(card()), Some(the_room()), true, t0);
        // A frame in the middle of the move, in which it still fills the window, notes the box it was drawn at.
        let middle = t0 + GLIDE.time / 4;
        panel.follow_fill(Some(card()), Some(the_room()), true, middle);
        let at = panel.fill_glide_at(the_room(), true, middle).expect("it is on its way");
        // The next frame finds it put back: the move begins from that box and ends on the card.
        let turned = middle + Duration::from_millis(16);
        panel.follow_fill(Some(card()), None, true, turned);
        assert_eq!(panel.fill_glide_at(card(), true, turned), Some(at));
        assert_eq!(panel.fill_glide_at(card(), true, turned + GLIDE.time), None);
        // A panel that is put away while it moves has no move left.
        panel.follow_fill(None, None, true, turned + Duration::from_millis(16));
        assert!(panel.fill_glide.is_none() && panel.fill_stood.is_none());
    }

    // The head's button and the line of the `...` are one way: they say the same words and show the same picture in both states, and the two states are told apart.
    #[test]
    fn the_button_and_the_line_of_the_menu_say_the_same() {
        use super::super::panel_menu::{PanelDo, panel_lines};
        for filling in [false, true] {
            let lines = panel_lines(false, false, filling);
            let line = lines.iter().find(|line| line.what == PanelDo::Fill).expect("the fill is a line of the menu");
            assert_eq!(line.label, fill_words(filling));
            assert_eq!(line.icon, fill_glyph(filling));
        }
        assert_ne!(fill_words(false), fill_words(true));
        assert_ne!(fill_glyph(false), fill_glyph(true));
    }

    // The rule of the Escape that is left over once the panel's keys have taken theirs: it puts the panel back only while the panel fills the window, and only when nothing else has the key.
    #[test]
    fn an_escape_that_is_left_over_puts_the_panel_back_only_while_it_fills_the_window_and_nothing_else_has_the_key() {
        let plain = EscapeAt { fills: true, plain: true, repeats: false, taken: false };
        assert!(plain.puts_the_panel_back(), "the panel fills the window and the key came alone");
        let stands_in_the_way = [
            ("the panel is a card beside the panes", EscapeAt { fills: false, ..plain }),
            ("a key is held with it", EscapeAt { plain: false, ..plain }),
            ("it is the repeat of a key held down", EscapeAt { repeats: true, ..plain }),
            ("a menu, a sheet or a drag has it", EscapeAt { taken: true, ..plain }),
            ("a card, and a key held with it, and a repeat of it", EscapeAt { fills: false, plain: false, repeats: true, taken: true }),
        ];
        for (what, at) in stands_in_the_way {
            assert!(!at.puts_the_panel_back(), "{what}");
        }
    }
}
