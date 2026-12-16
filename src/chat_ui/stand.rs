//! What stands over the rows at the top of the Thread while the list scrolls under it: the card of the message that is being answered, the drawer of to-dos, and the card of the windows
//! that the agent looks at, hung from the foot of both.
//!
//! The card is a PLACE, as Cursor's is (a row with `position: sticky` in a box as tall as its turn): it stands where the rows of the SAME frame say, never where the rows of the frame before
//! said, and never because one more frame was asked for. The list lays its rows out and each says where it is, in its own prepaint; this element comes after the list in the tree, so its
//! prepaint reads what the list has just said. It makes the card then (which message it is for is not known before), lays it out, and puts it:
//!
//! * the message that sticks is the last one whose row begins at or above the top of the list, as Cursor's `sticky.ts` has it (`pinned_item`);
//! * its card is on once the card covers all that is left of its row over the list, and stands at the top of the list; the next message pushes it up as it comes, so the card's top is the smaller
//!   of the top of the list and the top of that row less the card's own height and less the room that the list keeps over a row at rest (`pin_of`): a continuous function of where the list is,
//!   with no step in it, and nothing left of the card over a message that was brought to the top, which rests under that room and not at the very top.
//!
//! Nothing here asks the frame before, so nothing here can come, go and come back because that frame was late.

use super::cursor::{Foot, Seen};
use super::*;
use crate::scale::lens;
use gpui_kit::{AvailableSpace, Bounds, ContentMask, Element, ElementId, GlobalElementId, InspectorElementId, LayoutId, Pixels, point, size};

/// How far the top of a row may be under the top of the list and the row still be taken to begin at it: the rounding of the layout, in real points.
const EDGE: f32 = 0.5;

/// A real length, as the window measures: a point of the list, as `Spans` has it.
fn real(points: f32) -> Pixels {
    gpui_kit::px(points)
}

/// The message that sticks, by the rows of this frame: the last message of the person (one that is not queued) at or before the last row that begins at or above the top of the list, which is
/// Cursor's rule (the last candidate whose start is at or above the top of the viewport), read from the log and not from the table: a frame that lays some rows out and replays the rest has
/// holes in its table, and rows that were told where they were painted, so the last message that the TABLE has can be an older one for a frame while the message before the row at the top is the
/// same in the frames on both sides of it. Where no row begins at or above the top it is the last message before the first row that was drawn, which is above the top, and none where no row was
/// drawn (nothing is known of the list yet). `rows` are the item and the heights that its row reaches from and to.
pub(super) fn pinned_item(items: &[Item], rows: &[(usize, f32, f32)], top: f32) -> Option<usize> {
    let reach = rows.iter().filter(|&&(_, row_top, _)| row_top <= top + EDGE).map(|&(ix, ..)| ix).max();
    let before = match reach {
        Some(ix) => ix.saturating_add(1).min(items.len()),
        None => rows.first()?.0.min(items.len()),
    };
    items[..before].iter().rposition(|item| matches!(item, Item::User { queued: false, .. }))
}

/// Where the card stands, and how much of it is over the list.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Pin {
    /// The top of the card with the air over it, in the window's points: the top of the list, and higher while the next message pushes the card away.
    pub(super) top: f32,
    /// How much of the stand is over the list, from the top of the list down: all of the card with its air, and less while the next message pushes it away. The ground of the stand goes on
    /// down to the row of that message while the card is out of the list, so that the rows that the list keeps over a row at rest do not show there.
    pub(super) visible: f32,
}

/// Where the card of a message stands in a frame, from what the rows of that frame say. `top` and `height` are the list's, `row` is the message's own row (its top and its bottom) where it
/// was drawn, `next` is the top of the row of the message after it where that was drawn, `card` is how tall the card is and `air` how much clear ground is over it and under it.
///
/// None while the row can be read where it stands: it begins under the top of the list, or what is left of it over the list is more than the card would cover (the card is the first lines
/// of a long message, and the rest of the row would show beside them), or the message is as tall as the list (Cursor's rule: a row that is not shorter than the viewport never sticks).
/// Else the card is at the top of the list, or, when the next message is coming up, as far above it as that row has come up into the room that the card takes and the room that the list keeps
/// over a row at rest: `next - rest - whole`. Nothing here depends on the frame before the one that drew the rows: for one list, where the card stands is a function of where the list is.
///
/// `rest` is how far under the top of the list a row that is brought to the top comes to rest: the padding that the list keeps over its first row. A message that was sent, or jumped to, is
/// put there and not at the very top. With that room left out, the card of the message before it was pushed only until the air under it touched the row, so while the row rested the foot
/// of that card stayed over the list, a thin rounded strip with nothing in it above the card of the message that stood there. With it, the card is out of the list by the time the row rests,
/// and the ground that it stood on goes on to the row, as it did: what is over the row at rest is as bare as it was with the strip in it.
pub(super) fn pin_of(top: f32, height: f32, row: Option<(f32, f32)>, next: Option<f32>, card: f32, air: f32, rest: f32) -> Option<Pin> {
    let whole = air + card + air;
    if let Some((row_top, row_bottom)) = row {
        if row_top > top + EDGE || row_bottom > top + air + card || row_bottom - row_top >= height {
            return None;
        }
    }
    let at = next.map_or(top, |next| top.min(next - rest - whole));
    let visible = (at + whole + rest - top).clamp(0.0, whole);
    (visible > 0.0).then_some(Pin { top: at, visible })
}

/// What the stand is made of in a frame; it is laid out and put in the prepaint pass, from what the list said in its own.
pub(super) struct Stand {
    pub(super) view: Entity<ChatView>,
    pub(super) seen: Seen,
    pub(super) foot: Foot,
    pub(super) theme: Theme,
    /// How far the column stands from the Thread's edge, in points of the design (`ChatView::column_margin`).
    pub(super) margin: f32,
    /// Whether a message may stick at all (the setting `sticky_prompt`).
    pub(super) sticks: bool,
    pub(super) todos: Option<AnyElement>,
    /// The windows that the agent looks at: a row that hangs from the foot of the stand, or stands at the top of the list where nothing else does.
    pub(super) computer: Option<Div>,
}

/// What was put in the prepaint pass and is painted after it.
#[derive(Default)]
pub(super) struct Placed {
    card: Option<AnyElement>,
    /// The item of the message whose card is on, where there is one: what the record of the card's coming and going (`pin_flips`) tells one card from another by.
    item: Option<usize>,
    /// How tall the card is where there is one.
    high: f32,
    todos: Option<AnyElement>,
    computer: Option<AnyElement>,
    ground: Option<Bounds<Pixels>>,
    mask: Bounds<Pixels>,
}

impl IntoElement for Stand {
    type Element = Stand;

    fn into_element(self) -> Self::Element {
        self
    }
}

impl Element for Stand {
    type RequestLayoutState = AnyElement;
    type PrepaintState = Placed;

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(&mut self, _id: Option<&GlobalElementId>, _inspector_id: Option<&InspectorElementId>, window: &mut Window, cx: &mut App) -> (LayoutId, AnyElement) {
        // A frame with no card has none of its names (the card is made in the prepaint pass below, which puts them back).
        forget_named("chat-sticky-");
        // The box of the list's own width at its top corner, no taller than a hair: where the stand begins, and what its width is measured from.
        let mut holder = div().absolute().top_0().left_0().right_0().h(real(0.0)).into_any_element();
        (holder.request_layout(window, cx), holder)
    }

    fn prepaint(&mut self, _id: Option<&GlobalElementId>, _inspector_id: Option<&InspectorElementId>, bounds: Bounds<Pixels>, holder: &mut AnyElement, window: &mut Window, cx: &mut App) -> Placed {
        holder.prepaint(window, cx);
        let (top, height) = {
            let seen = self.seen.borrow();
            (seen.top(), seen.height())
        };
        let (left, width) = (f32::from(bounds.origin.x), f32::from(bounds.size.width));
        let (air, gap, margin) = (lens(S2), lens(S1), lens(self.margin));
        // The column is as `in_column` makes it: as wide as a line is read at ease, in the middle of what is left of the pane after the margins.
        let room = (width - 2.0 * margin).max(0.0);
        let column = room.min(lens(column_cap()));
        let column_at = left + margin + (room - column) / 2.0;
        let mask = Bounds::new(point(bounds.origin.x, real(top)), size(bounds.size.width, real(height)));
        let at = |x: f32, y: f32| point(real(x), real(y));
        let one_column = size(AvailableSpace::Definite(real(column)), AvailableSpace::MinContent);
        let mut placed = Placed { mask, ..Placed::default() };

        // The message that sticks, by the rows that the list has just said, and its card: made now, for which message it is is not known before.
        let chosen = if self.sticks {
            let rows = self.seen.borrow().standing().to_vec();
            self.view.read(cx).terminal.read(cx).chat().and_then(|log| {
                let item = pinned_item(&log.items, &rows, top)?;
                let Item::User { text, files, .. } = log.items.get(item)? else { return None };
                let words = cursor::prompt_words(text, files.len());
                let next = log.items.iter().enumerate().skip(item + 1).find(|(_, item)| matches!(item, Item::User { queued: false, .. })).map(|(ix, _)| ix);
                let row_of = |ix: usize| rows.iter().find(|(at, ..)| *at == ix).map(|&(_, row_top, row_bottom)| (row_top, row_bottom));
                (!words.is_empty()).then(|| (item, words, row_of(item), next.and_then(row_of).map(|(next_top, _)| next_top)))
            })
        } else {
            None
        };
        let mut card = None;
        if let Some((item, words, row, next)) = chosen {
            let mut made = self.view.update(cx, |this, cx| this.pinned_card(item, &words, crate::scale::design(column), window, cx));
            let high = f32::from(made.layout_as_root(one_column, window, cx).height);
            // Where a message that is brought to the top rests: the list's own padding over its first row, which this frame's list has just set.
            let rest = self.view.read(cx).list.read(cx).top_padding();
            if let Some(pin) = pin_of(top, height, row, next, high, air, rest) {
                card = Some((made, pin, high));
                placed.item = Some(item);
            }
        }
        self.seen.borrow_mut().set_pinned(placed.item);

        // What hangs under the card, or at the top of the list where there is none: the drawer of to-dos goes up with the card while that is pushed away, and stops at the top.
        let mut todos = self.todos.take();
        let todos_high = todos.as_mut().map(|todos| f32::from(todos.layout_as_root(one_column, window, cx).height));
        let todos_top = match &card {
            Some((_, pin, high)) => (pin.top + air + high + gap).max(top + air),
            None => top + air,
        };
        // Where the stand ends. With the card alone it is as far down as the stand is in the list (`Pin::visible`): the card with its air while it is whole, and, while the next message pushes it
        // away, as far as that message's row, so that the rows that the list keeps over a row at rest stay hidden; and none where nothing sticks.
        let foot_at = match (&card, todos_high) {
            (Some((_, pin, high)), Some(drawer)) => todos_top + drawer + air * ((pin.top + air + high - top) / (air + high)).clamp(0.0, 1.0),
            (Some((_, pin, _)), None) => top + pin.visible,
            (None, Some(drawer)) => todos_top + drawer,
            (None, None) => top,
        };

        window.with_content_mask(Some(ContentMask { bounds: mask }), |window| {
            if let Some((made, pin, _)) = card.as_mut() {
                made.prepaint_at(at(column_at, pin.top + air), window, cx);
            }
            if let (Some(drawer), Some(_)) = (todos.as_mut(), todos_high) {
                drawer.prepaint_at(at(column_at, todos_top), window, cx);
            }
            if let Some(row) = self.computer.take() {
                let mut row = in_column(row).into_any_element();
                row.layout_as_root(size(AvailableSpace::Definite(real(room)), AvailableSpace::MinContent), window, cx);
                row.prepaint_at(at(left + margin, foot_at.max(top)), window, cx);
                placed.computer = Some(row);
            }
        });
        placed.high = card.as_ref().map_or(0.0, |(_, _, high)| *high);
        placed.card = card.map(|(made, ..)| made);
        placed.todos = todos;
        if foot_at > top + EDGE {
            let ground = Bounds::new(at(column_at, top), size(real(column), real(foot_at - top)));
            crate::probe::note("chat-sticky-ground", ground);
            if self.theme.pane_is_see_through() {
                // The pane lets the desktop through: a ground would show as a square round the card, so the list is cut at the foot instead (`cursor::shown_rows`).
                self.foot.set(Some(real(foot_at)));
            } else {
                placed.ground = Some(ground);
            }
        }
        placed
    }

    fn paint(&mut self, _id: Option<&GlobalElementId>, _inspector_id: Option<&InspectorElementId>, _bounds: Bounds<Pixels>, holder: &mut AnyElement, placed: &mut Placed, window: &mut Window, cx: &mut App) {
        holder.paint(window, cx);
        // The frame that is painted is the frame that is told to the record of what stands over the Thread (a frame that the list lays out again is not painted, and is no frame of it).
        self.view.read(cx).watch_pin(super::pin_flips::Element::Card, placed.item, placed.high, cx);
        let theme = self.theme;
        window.with_content_mask(Some(ContentMask { bounds: placed.mask }), |window| {
            if let Some(ground) = placed.ground {
                window.paint_quad(gpui_kit::fill(ground, pane(theme)));
            }
            for part in [&mut placed.card, &mut placed.todos, &mut placed.computer].into_iter().flatten() {
                part.paint(window, cx);
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const AIR: f32 = 8.0;

    fn user(queued: bool) -> Item {
        Item::User { text: "a question".into(), queued, files: Vec::new() }
    }

    fn said() -> Item {
        Item::Said("an answer".into())
    }

    #[test]
    fn the_message_that_sticks_is_the_last_one_that_begins_at_or_above_the_top() {
        let items = [user(false), said(), said(), user(false), said(), said()];
        let rows = [(1, -300.0, -240.0), (2, -230.0, -100.0), (3, -90.0, -40.0), (4, -30.0, 100.0), (5, 110.0, 400.0)];
        assert_eq!(pinned_item(&items, &rows, 0.0), Some(3), "the second message began above the top: it is the one, not the first");
        let rows = [(1, -300.0, -240.0), (2, -230.0, -100.0), (3, 20.0, 70.0), (4, 80.0, 200.0)];
        assert_eq!(pinned_item(&items, &rows, 0.0), Some(0), "the second message begins under the top: the first is the one, though its row was not drawn");
        assert_eq!(pinned_item(&items, &[], 0.0), None, "nothing was drawn: nothing is known");
    }

    #[test]
    fn a_message_that_waits_is_no_message_of_this_turn_and_where_there_is_none_nothing_sticks() {
        let items = [user(false), said(), user(true), said()];
        let rows = [(1, -30.0, 40.0), (3, 20.0, 90.0)];
        assert_eq!(pinned_item(&items, &rows, 0.0), Some(0));
        let only_answers = [said(), said()];
        assert_eq!(pinned_item(&only_answers, &[(0, -10.0, 50.0), (1, 60.0, 90.0)], 0.0), None);
    }

    #[test]
    fn a_table_with_a_hole_in_it_does_not_let_an_older_message_stick_for_a_frame() {
        // Messages at 38, 41 and 68; the row at the top is a part of the answer (66). The frames on both sides of the one that is laid out in part say 41.
        let mut items = vec![said(); 75];
        for at in [38, 41, 68] {
            items[at] = user(false);
        }
        let answer = [(66, 12.0, 76.0), (67, 415.0, 415.0), (68, 415.0, 469.0), (69, 469.0, 535.0)];
        let with = |kept: Option<(usize, f32, f32)>| answer.iter().copied().chain(kept).collect::<Vec<_>>();
        assert_eq!(pinned_item(&items, &with(None), 15.0), Some(41), "no row of a message is in the table: the last message before the row at the top");
        assert_eq!(pinned_item(&items, &with(Some((41, -94.0, -20.0))), 15.0), Some(41), "the row of that message is in the table");
        assert_eq!(pinned_item(&items, &with(Some((38, -11.0, 60.0))), 15.0), Some(41), "the row of an older message is in it, and the rows between are not: it is not the one that sticks");
        let mut told_the_other_way = with(Some((38, -11.0, 60.0)));
        told_the_other_way.reverse();
        assert_eq!(pinned_item(&items, &told_the_other_way, 15.0), Some(41), "the order in which the rows were told is no matter");
        items[60] = user(true);
        assert_eq!(pinned_item(&items, &with(None), 15.0), Some(41), "a message that waits is none that sticks");
        assert_eq!(pinned_item(&items, &[(66, 20.0, 90.0), (68, 90.0, 300.0)], 15.0), Some(41), "no row begins at the top: the last message before the first row that was drawn");
    }

    #[test]
    fn the_card_is_where_the_rows_of_the_frame_put_it() {
        let (top, height, card) = (100.0, 500.0, 48.0);
        let whole = AIR + card + AIR;
        // A list that keeps no room over its first row: a row that is brought to the top stands at the very top of it.
        // The row is under the top of the list: it is read where it stands.
        assert_eq!(pin_of(top, height, Some((120.0, 160.0)), None, card, AIR, 0.0), None);
        // The row begins above the top, and what is left of it is more than the card covers.
        assert_eq!(pin_of(top, height, Some((60.0, top + AIR + card + 1.0)), None, card, AIR, 0.0), None, "the rest of a long row would show beside the card");
        // What is left is covered: the card is on, at the top of the list.
        assert_eq!(pin_of(top, height, Some((60.0, top + AIR + card)), None, card, AIR, 0.0), Some(Pin { top, visible: whole }));
        // The row was not drawn at all: it is far above.
        assert_eq!(pin_of(top, height, None, None, card, AIR, 0.0), Some(Pin { top, visible: whole }));
        // The next message comes up under the card: it pushes the card up by as much as it has come into the room that the card takes, and takes none of it before.
        assert_eq!(pin_of(top, height, None, Some(top + whole + 30.0), card, AIR, 0.0), Some(Pin { top, visible: whole }));
        let pushed = pin_of(top, height, None, Some(top + whole - 20.0), card, AIR, 0.0).expect("still over the list");
        assert_eq!(pushed.top, top - 20.0);
        assert_eq!(pushed.visible, whole - 20.0);
        // It is gone once the next message stands at the top.
        assert_eq!(pin_of(top, height, None, Some(top), card, AIR, 0.0), None);
        assert_eq!(pin_of(top, height, None, Some(top - 30.0), card, AIR, 0.0), None);
        // A message that is as tall as the list does not stick.
        assert_eq!(pin_of(top, 40.0, Some((90.0, 140.0)), None, card, AIR, 0.0), None);
    }

    #[test]
    fn the_card_moves_with_the_list_and_makes_no_step_that_the_list_did_not() {
        // The list goes by one point at a time past the end of a turn: the card goes by one point at a time, and is never at two places for one place of the list.
        let (top, height, card) = (0.0, 500.0, 48.0);
        let whole = AIR + card + AIR;
        let mut last: Option<f32> = None;
        for step in 0..=((whole as i32) + 20) {
            let next = top + whole + 10.0 - step as f32;
            let at = pin_of(top, height, None, Some(next), card, AIR, 0.0).map_or(-whole, |pin| pin.top);
            if let Some(before) = last {
                assert!((before - at).abs() <= 1.0 + f32::EPSILON, "the card went from {before} to {at} for one point of the list, at {next}");
            }
            last = Some(at);
        }
    }

    #[test]
    fn the_card_of_one_row_is_on_or_off_by_where_the_row_is_and_by_nothing_else() {
        // One row, walked up past the top of the list a point at a time: the card is off while the row can be read, and on from the point that the card covers what is left of it, never off again.
        let (top, height, card) = (0.0, 500.0, 48.0);
        let mut on_since = None;
        for step in 0..400 {
            let row_top = 120.0 - step as f32;
            let row = Some((row_top, row_top + 200.0));
            let on = pin_of(top, height, row, None, card, AIR, 0.0).is_some();
            match (on, on_since) {
                (true, None) => on_since = Some(step),
                (false, Some(since)) => panic!("the card went off at step {step} after it was on from step {since}"),
                _ => {}
            }
        }
        assert!(on_since.is_some(), "a row that has gone by has a card");
    }

    /// How far under the top of the list a row that is brought to the top rests: in a plain Thread (`S4`, 16 points), with the room of the head of a tray of to-dos added, and with the room of
    /// the tray open added.
    const RESTS: [f32; 3] = [16.0, 48.0, 154.0];

    #[test]
    fn nothing_of_the_card_is_over_the_list_where_the_next_message_rests() {
        // A fault that was seen: a message that was sent is put at the top of the list and rests there, under the room that the list keeps over its first row, and the card of the message
        // before it was pushed only until the air under it touched that row: a strip of its foot stood over the list for as long as the message rested, idle and while the agent worked.
        let (top, height, card) = (100.0, 500.0, 48.0);
        let whole = AIR + card + AIR;
        for rest in RESTS {
            // At rest the card and the air under it are wholly over the top of the list; what stands there is the ground, which goes on to the row as it always did.
            let rested = pin_of(top, height, None, Some(top + rest), card, AIR, rest).expect("the ground goes on to the row");
            assert!(rested.top + whole <= top + 0.001, "the row is at rest, {rest} under the top: the card and its air are over the top of the list, not in it: {rested:?}");
            assert_eq!(rested.visible, rest.min(whole), "and what is of the stand in the list is the room over the row, as far as the stand is high");
            // A row that is a little above its place of rest has less of that, and still no part of the card.
            let above = pin_of(top, height, None, Some(top + rest - 6.0), card, AIR, rest).expect("the ground goes on to the row");
            assert!(above.top + whole <= top + 0.001, "rest {rest}: {above:?}");
            assert_eq!(above.visible, (rest - 6.0).min(whole));
            // Where the row has gone to the top of the list, or above it, nothing of the message before it stands.
            assert_eq!(pin_of(top, height, None, Some(top), card, AIR, rest), None, "rest {rest}");
            assert_eq!(pin_of(top, height, None, Some(top - 30.0), card, AIR, rest), None, "rest {rest}");
            // A row that has not come to rest by a few points leaves the card out of the list while those points are less than the air under it, and that many more of the stand in it.
            let coming = pin_of(top, height, None, Some(top + rest + 3.0), card, AIR, rest).expect("the row has not come to rest");
            assert_eq!(coming.visible, (rest + 3.0).min(whole), "rest {rest}");
            assert_eq!(coming.top, top - whole + 3.0, "rest {rest}");
            assert!(coming.top + AIR + card <= top, "rest {rest}: the card itself is not over the list for the first {AIR} points");
            // A row that is out of the room that the card and its rest take leaves the card whole at the top.
            assert_eq!(pin_of(top, height, None, Some(top + rest + whole), card, AIR, rest), Some(Pin { top, visible: whole }), "rest {rest}");
            assert_eq!(pin_of(top, height, None, Some(top + rest + whole + 80.0), card, AIR, rest), Some(Pin { top, visible: whole }), "rest {rest}");
        }
    }

    #[test]
    fn the_card_is_out_of_the_list_where_the_next_message_rests_whatever_the_card_the_scale_and_the_room_are() {
        // The next message walks past the list in half points, up and down, for the card of one line and of a long prompt, at the scales of the Thread (the air is 8 points at one, and is
        // laid at half points): the stand is in the list as far as the next message is under its top, never as far as that row itself, the card is not over the list at any place where the row
        // is no more than its rest and the air under the card from the top, and what is over the list moves by no more than the list does.
        let (top, height) = (60.0, 700.0);
        for (air, card) in [(8.0, 36.0), (8.0, 108.0), (10.0, 45.0), (12.0, 36.0), (12.0, 132.5), (16.0, 72.0)] {
            let whole = air + card + air;
            for rest in RESTS {
                let walk: Vec<(f32, Option<Pin>)> =
                    (0..=((whole + rest + 40.0) * 2.0) as i32).map(|half| top + rest + whole + 20.0 - half as f32 / 2.0).map(|next| (next, pin_of(top, height, None, Some(next), card, air, rest))).collect();
                let mut before: Option<(f32, Option<f32>, f32)> = None;
                for (next, pin) in &walk {
                    let (at, visible) = (pin.map(|pin| pin.top), pin.map_or(0.0, |pin| pin.visible));
                    let said = format!("air {air} card {card} rest {rest}, the next message at {next}");
                    assert!((visible - (next - top).clamp(0.0, whole)).abs() < 0.001, "{said}: {visible} of the stand is in the list");
                    assert!(visible == 0.0 || top + visible <= next + 0.001, "{said}: the stand reaches {} and the row is at {next}", top + visible);
                    if let Some(at) = at {
                        if *next <= top + rest + air {
                            assert!(at + air + card <= top + 0.001, "{said}: the card is over the list, from {} to {}", at + air, at + air + card);
                        }
                        assert!(at + whole <= next - rest + 0.001 || at == top, "{said}: the card and its air reach {} and the row rests at {}", at + whole, next - rest);
                    }
                    if let Some((was_next, was_at, was)) = before {
                        let by = (was_next - next).abs() + 0.001;
                        assert!((was - visible).abs() <= by, "{said}: the stand went from {was} to {visible} for {by} of the list");
                        if let (Some(was_at), Some(at)) = (was_at, at) {
                            assert!((was_at - at).abs() <= by, "{said}: the card went from {was_at} to {at} for {by} of the list");
                        }
                    }
                    before = Some((*next, at, visible));
                }
                // Up and down are one function of where the list is: the walk the other way gives the same places.
                for (next, pin) in walk.iter().rev() {
                    assert_eq!(*pin, pin_of(top, height, None, Some(*next), card, air, rest), "air {air} card {card} rest {rest}: the place of the card at {next} is not the same on the way back");
                }
            }
        }
    }

    #[test]
    fn the_room_over_a_row_at_rest_changes_where_the_card_goes_away_and_nothing_of_when_it_is_on() {
        // A message whose own row is read where it stands has no card, at rest or not, and the card of one that has gone by is whole at the top while the next message is far.
        let (top, height, card) = (0.0, 500.0, 48.0);
        for rest in RESTS {
            assert_eq!(pin_of(top, height, Some((top + rest, top + rest + 40.0)), Some(top + rest + 200.0), card, AIR, rest), None, "the row of the message at rest is read where it stands");
            let whole = AIR + card + AIR;
            assert_eq!(pin_of(top, height, Some((top - 30.0, top + AIR + card)), Some(top + rest + whole + 10.0), card, AIR, rest), Some(Pin { top, visible: whole }));
        }
    }
}
