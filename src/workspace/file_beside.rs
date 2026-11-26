//! A file that is read BESIDE the Thread that asked for it, and not over it (the owner's list of 2026-10-20 23:38, "File beside the
//! Thread"; it was the one big idea of way B of `design7_files_changes`, built here for the one pane that asked and not for the whole
//! tab).
//!
//! The viewer (`card/preview.rs`) is a card of the window that covers the panes. When the pane that asked for the file shows a Thread
//! and has the room for both (`split`), the card takes the RIGHT of that pane and the Thread keeps the left: the other panes of the tab
//! are not touched, a second file takes the place of the first, and closing the file (the cross, or Esc) gives the Thread its width
//! back. A pane without the room is covered as it always was, and so is any pane that is not a Thread: below the rule nothing changes.
//!
//! The rule is two least widths and the gap between: the Thread keeps `THREAD_LEAST` (its words wrap in a column that reads, and the
//! foot of its field keeps the model, the thinking level and Send in one row), the file keeps `FILE_LEAST` (the head with its one
//! button, four digits of numbers, and a line of code that is worth reading). The pictures that set the numbers were drawn for
//! `build9_file_beside`. With the Files panel open at the right, a window of 990 points has 714 of panes, which is not
//! enough: the panel is what makes it narrow, so shutting it (`toggle_files`) leaves a file that would then be beside, and puts away
//! one that would not, as it always did.
//!
//! The divider between the two is dragged to give the file more or less of the pane, within the two least widths, and pressed twice to
//! give it its share back. What was made is kept for the window (`State::viewer_width`) as the panels' widths are. There is no setting.

use super::*;

/// The least width the Thread keeps beside a file.
pub(super) const THREAD_LEAST: f32 = 400.0;
/// The least width the file keeps beside its Thread.
pub(super) const FILE_LEAST: f32 = 440.0;
/// The room a pane needs for a file beside its Thread: the two least widths and the gap between them.
pub(super) const BESIDE_LEAST: f32 = THREAD_LEAST + GAP + FILE_LEAST;
/// And the height: the Thread's field and a few of its rows, the file's head and a few of its lines.
pub(super) const BESIDE_LEAST_HEIGHT: f32 = 360.0;
/// The share of the pane that the file has until the person makes it another width.
const FILE_SHARE: f32 = 0.54;
/// How wide the grip of the divider is: the gap and what is needed to reach the least size of a thing that is pressed, taken out of the
/// file's own padding and not out of the Thread's scrollbar.
const GRIP: f32 = controls::HIT;

/// What is carried when the divider is taken (GPUI follows the pointer for it wherever it goes, which a listener that waits for the pointer
/// to be over it would not).
#[derive(Clone, Copy)]
pub(super) struct DraggedEdge;

/// What follows the pointer while the divider is taken: nothing is drawn, the divider itself moves.
struct Unseen;

impl Render for Unseen {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
    }
}

/// Where the Thread that asked for a file and the file stand: `room` is the pane as the tab lays it out, the Thread is its left, the
/// file its right, and the gap is between them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Beside {
    pub(super) asker: PaneId,
    pub(super) room: Rect,
    pub(super) thread: Rect,
    pub(super) file: Rect,
}

/// Whether a pane of this size has the room to read a file beside its Thread.
pub(super) fn has_room(pane: Rect) -> bool {
    pane.w >= BESIDE_LEAST && pane.h >= BESIDE_LEAST_HEIGHT
}

/// How wide the file is in a pane `room` wide: as the person made it, or else its share, and never so narrow that it is under its least
/// nor so wide that the Thread is under its.
pub(super) fn file_width(room: f32, made: Option<f32>) -> f32 {
    let most = (room - pane_gap() - THREAD_LEAST).max(FILE_LEAST);
    made.unwrap_or_else(|| (room * FILE_SHARE).round()).clamp(FILE_LEAST, most)
}

/// How the pane is shared: the Thread's rectangle and the file's, or none when the pane has not the room. The two are as far apart as two panes of the tab are (`pane_gap`): the
/// gutter of the cards, and nothing on a sheet, where the line between them takes no room.
pub(super) fn split(pane: Rect, made: Option<f32>) -> Option<(Rect, Rect)> {
    if !has_room(pane) {
        return None;
    }
    let (file, gap) = (file_width(pane.w, made), pane_gap());
    Some((Rect::new(pane.x, pane.y, pane.w - gap - file, pane.h), Rect::new(pane.right() - file, pane.y, file, pane.h)))
}

/// How wide the file is made when the divider that was taken with the file `taken` wide and the pointer at `from` is now at `to`: it
/// follows the pointer, the pointer moving to the left making the file wider.
pub(super) fn dragged(room: f32, taken: f32, from: f32, to: f32) -> f32 {
    file_width(room, Some(taken + (from - to)))
}

impl Workspace {
    /// Where the Thread that asked for the file that is looked at and the file stand in `layout` (the tab as it is laid out, before
    /// the Thread gives up room), or none when the file covers the panes: no Thread asked, its pane is not in front, or it has not the room.
    pub(super) fn beside_of(&self, layout: &Layout) -> Option<Beside> {
        let asker = self.preview_asker()?;
        let room = layout.rect_of(asker)?;
        let (thread, file) = split(room, self.files.viewer_width)?;
        Some(Beside { asker, room, thread, file })
    }

    /// Whether the file that is looked at would be read beside its Thread in the window as it is now: what shutting the Files panel asks
    /// before it puts the file away with the panel.
    pub(super) fn file_fits_beside(&self, window: &Window) -> bool {
        let Some(tab) = self.tabs.get(self.active) else { return false };
        let layout = tab.root.layout_zoomed(self.panes_area(window), pane_gap(), tab.zoomed);
        self.beside_of(&layout).is_some()
    }

    /// The divider is being dragged and the pointer is at `x`: the file is as wide as the pointer makes it, within the least widths, from
    /// where the pointer was and how wide the file was when the divider was pressed, so that the divider keeps under the pointer
    /// whatever part of the grip was taken. What was made is kept for the window a moment after the last move.
    pub(super) fn drag_viewer(&mut self, x: f32, cx: &mut Context<Self>) {
        let (Some(seen), Some((from, taken))) = (self.files.beside_seen.get(), self.files.viewer_press) else { return };
        self.files.viewer_width = Some(dragged(seen.room.w, taken, from, x));
        self.touch(cx);
        cx.notify();
    }

    /// The divider between the Thread and the file: a hairline in the gap, which thickens when it is pointed at, over a grip of
    /// 24 points (the gap and what the file has of padding at its left). Taken, it follows the pointer; pressed twice, it gives the file
    /// its share back.
    ///
    /// On a sheet there is no gap, and the divider is a line of the sheet on the seam, there all the while and in the colour of a hand on it when it is pointed at, as the seam between
    /// two panes is. The card of the file lies over the lines that the sheet laid under the panes (the line round the whole, the seams that end against the pane), so they are laid
    /// again over the file's box and cut at its edge, the very lines of `sheet_over`.
    pub(super) fn render_viewer_edge(&self, beside: &Beside, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme;
        let group = SharedString::from("viewer-edge");
        let (x, file) = (beside.thread.right(), beside.file.w);
        let line = (beside.thread.h - 2.0 * CARD_RADIUS).max(0.0);
        let sheet = crate::design::sheet::on();
        let again = sheet.then(|| {
            let lines = self.sheet_over(true, cx);
            div()
                .absolute()
                .left(px(beside.file.x))
                .top(px(beside.file.y))
                .w(px(beside.file.w))
                .h(px(beside.file.h))
                .overflow_hidden()
                .child(div().absolute().left(px(-beside.file.x)).top(px(-beside.file.y)).children(lines))
        });
        let hairline = if sheet {
            let seam = crate::layout::Divider { path: Vec::new(), axis: crate::layout::Axis::Columns, rect: Rect::new(x, beside.thread.y, pane_gap(), beside.thread.h), parent: beside.room };
            let at = crate::design::sheet::line_rect(&seam, self.surface.get().panes, self.config.sheet_lines, crate::design::GLASS_GUTTER);
            div()
                .absolute()
                .left(px(at.x - x))
                .top(px(at.y - beside.thread.y))
                .w(px(at.w))
                .h(px(at.h))
                .bg(crate::design::sheet::line_colour(&theme, self.config.sheet_line_tone))
                .group_hover(group.clone(), move |style| style.bg(theme.text_faint))
        } else {
            div().absolute().left(px(GAP / 2.0 - 1.5)).top(px(CARD_RADIUS)).w(px(3.0)).h(px(line)).flex().justify_center().child(
                div().w(px(1.0)).h_full().rounded_full().bg(gpui_kit::transparent_black()).group_hover(group.clone(), move |style| style.w(px(3.0)).bg(theme.text_faint)),
            )
        };
        let edge = probe::named(
            div()
                .id("viewer-edge")
                .group(group)
                .absolute()
                .left(px(x))
                .top(px(beside.thread.y))
                .w(px(GRIP))
                .h(px(beside.thread.h))
                .occlude()
                .cursor_col_resize()
                // Pressed twice, it gives the file its share back; taken, it is a drag that GPUI follows wherever the pointer goes.
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, event: &MouseDownEvent, _, cx| {
                        if event.click_count >= 2 {
                            this.files.viewer_width = None;
                            this.files.viewer_press = None;
                            this.touch(cx);
                        } else {
                            this.files.viewer_press = Some((f32::from(event.position.x), file));
                        }
                        cx.notify();
                    }),
                )
                .on_drag(DraggedEdge, |_, _, _, cx| cx.new(|_| Unseen))
                .on_drag_move::<DraggedEdge>(cx.listener(|this, event: &gpui_kit::DragMoveEvent<DraggedEdge>, _, cx| {
                    this.drag_viewer(f32::from(event.event.position.x), cx)
                }))
                .child(hairline),
            || "viewer-edge".to_string(),
        );
        // A box that has no size and stands at the window's corner, which is where the rest of the window's pieces are placed from.
        div().absolute().top_0().left_0().children(again).child(edge)
    }

    /// How the card of the file that is looked at at `area` is made: round at all four corners, with its line and its lift, as a card of the window is. The one that is read beside
    /// its Thread on a sheet is the right of that pane: it has the corners that the pane would have there on the sheet (round only where they are the sheet's), and neither a line
    /// nor a lift of its own, as a pane of a sheet has none (`render_viewer_edge` lays the lines of the sheet over it).
    pub(super) fn preview_shape(&self, area: Rect) -> sheet_look::Shape {
        match self.files.beside_seen.get() {
            Some(beside) if crate::design::sheet::on() && beside.file == area => {
                sheet_look::Shape { radii: crate::design::sheet::corners(beside.file, self.surface.get().panes, CARD_RADIUS), alone: false }
            }
            _ => sheet_look::Shape::CARD,
        }
    }

    /// What the harness says of where the file is read when it is beside the Thread of a pane: the widths, and whether the person made
    /// the file's. Over the panes it says nothing, as it never did.
    pub(super) fn describe_viewer(&self, out: &mut String) {
        if let Some(seen) = self.files.beside_seen.get() {
            out.push_str(&format!(
                "viewer: beside pane {} | thread {:.0} | file {:.0} | pane {:.0}{}\n",
                seen.asker,
                seen.thread.w,
                seen.file.w,
                seen.room.w,
                if self.files.viewer_width.is_some() { " | made" } else { "" }
            ));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ROOM: f32 = 1004.0;

    fn pane(w: f32) -> Rect {
        Rect::new(12.0, 60.0, w, 700.0)
    }

    #[test]
    fn a_pane_has_the_room_from_the_two_least_widths_and_the_gap_and_not_a_point_less() {
        assert_eq!(BESIDE_LEAST, THREAD_LEAST + GAP + FILE_LEAST);
        assert!(has_room(pane(BESIDE_LEAST)));
        assert!(!has_room(pane(BESIDE_LEAST - 1.0)));
        // A pane that is wide and low has no room either: the Thread's field and the file's head would take it all.
        assert!(!has_room(Rect::new(0.0, 0.0, 1200.0, BESIDE_LEAST_HEIGHT - 1.0)));
        assert!(has_room(Rect::new(0.0, 0.0, 1200.0, BESIDE_LEAST_HEIGHT)));
    }

    // MENDED to the new fact (his A1089a, rule 8): the panel is half of the room beside the list and not 280 points, so a window that read beside with the panel open (1280) covers the panes now,
    // and the Thread and the file are beside each other with the panel open only in a window 1736 wide. The rule itself is the same: 400 and 440 and the gap.
    #[test]
    fn the_rule_is_what_the_owners_windows_say_with_the_panel_open_and_shut() {
        // The panes of a window are its width less the margins and the panel as it is laid out at its half, with its gap.
        let panes = |window: f32, panel: bool| {
            let room = window - 2.0 * INSET;
            let dock = if panel { files_panel::fit_docks(window, Some(files_panel::wanted_width(None, room))) } else { 0.0 };
            room - if dock > 0.0 { dock + GAP } else { 0.0 }
        };
        assert!(!has_room(pane(panes(990.0, true))), "990 with the panel open covers the panes, as it did");
        assert!(has_room(pane(panes(990.0, false))), "990 with the panel shut reads beside");
        assert!(has_room(pane(panes(1280.0, false))));
        assert!(!has_room(pane(panes(1280.0, true))), "1280 with the panel open is half panel and half Thread: 624 is not 848");
        assert!(!has_room(pane(panes(1735.0, true))) && has_room(pane(panes(1736.0, true))), "the panel at its half leaves 848 to the panes from 1736 wide");
    }

    #[test]
    fn the_file_has_its_share_until_it_is_made_and_neither_is_ever_under_its_least() {
        let (thread, file) = split(pane(ROOM), None).expect("room");
        assert_eq!(file.w, (ROOM * FILE_SHARE).round());
        assert_eq!(thread.w + GAP + file.w, ROOM, "the two and the gap are the pane");
        assert_eq!((thread.x, thread.y, thread.h), (12.0, 60.0, 700.0));
        assert_eq!((file.x, file.y, file.h), (12.0 + thread.w + GAP, 60.0, 700.0));
        // Made wide: the Thread keeps its least. Made narrow: the file keeps its.
        let (thread, file) = split(pane(ROOM), Some(5000.0)).expect("room");
        assert_eq!(thread.w, THREAD_LEAST);
        assert_eq!(file.w, ROOM - GAP - THREAD_LEAST);
        let (thread, file) = split(pane(ROOM), Some(10.0)).expect("room");
        assert_eq!(file.w, FILE_LEAST);
        assert_eq!(thread.w, ROOM - GAP - FILE_LEAST);
        // A pane that is just wide enough has one way to be shared.
        let (thread, file) = split(pane(BESIDE_LEAST), Some(900.0)).expect("room");
        assert_eq!((thread.w, file.w), (THREAD_LEAST, FILE_LEAST));
        assert_eq!(split(pane(BESIDE_LEAST - 0.5), None), None);
    }

    #[test]
    fn a_made_width_that_a_smaller_window_cannot_hold_is_held_to_the_least_widths_and_comes_back_when_the_room_does() {
        // The person made the file 700 wide in a wide pane; in a narrower one it is as wide as the Thread's least lets it be.
        assert_eq!(file_width(1400.0, Some(700.0)), 700.0);
        assert_eq!(file_width(900.0, Some(700.0)), 900.0 - GAP - THREAD_LEAST);
        assert_eq!(file_width(1400.0, Some(700.0)), 700.0, "the width asked for was not changed by the narrow pane: it is a clamp, not a write");
    }

    #[test]
    fn dragging_the_divider_to_the_left_makes_the_file_wider_by_as_much_and_the_pointer_is_followed_within_the_least_widths() {
        // Taken with the file 540 wide and the pointer at 500: 40 points to the left is 580; 40 to the right is 500.
        assert_eq!(dragged(ROOM, 540.0, 500.0, 460.0), 580.0);
        assert_eq!(dragged(ROOM, 540.0, 500.0, 540.0), 500.0);
        // Not past the least of either.
        assert_eq!(dragged(ROOM, 540.0, 500.0, 0.0), ROOM - GAP - THREAD_LEAST);
        assert_eq!(dragged(ROOM, 540.0, 500.0, 5000.0), FILE_LEAST);
        // No move is no change.
        assert_eq!(dragged(ROOM, 540.0, 500.0, 500.0), 540.0);
    }

    #[test]
    fn the_grip_is_as_big_as_a_thing_that_is_pressed_and_the_gap_is_inside_it() {
        const { assert!(GRIP >= controls::HIT && GRIP > GAP) };
    }
}
