//! The person's hand on the card of a side, in a window (`build279_side_card_moves_and_resizes`, his A818: "can the Ask on the side window be moved somehow, or
//! made another size?"): the head carries the card by a drag and a drop leaves it where it was put, never past the margins of the pane; the left edge, the bottom
//! edge and the corner size it between its least and the room; a double press on the head puts it back; a pane made smaller holds it back without forgetting where
//! it was put; what the hand made is told to the window and kept for the next card; a sheet has none of it; and the keyboard stays in the card's field through all
//! of it. The drag is the real one: a press, moves with the button down, a release, through the window's own input path. The places as data are in
//! `side/grips_tests.rs`.

use super::*;
use crate::chat_ui::side::SideMemory;
use crate::chat_ui::side::layout::{CARD_LEAST, MARGIN};
use crate::config::SideCardState;
use gpui_kit::{Modifiers, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, PlatformInput};
use std::cell::Cell;

pub(super) type At = (f32, f32);
pub(super) type Box4 = (f32, f32, f32, f32);

/// A side that is open and up in a Thread, in a pane (a window) of `pane` points.
struct Opened {
    _guard: WindowGuard,
    handle: AnyWindowHandle,
    view: Entity<ChatView>,
    standing: Rc<RefCell<Standing>>,
    pane: (f32, f32),
    /// The boxes of the first frame the card was drawn in: the card at rest.
    rest: Boxes,
}

impl Opened {
    /// The window drawn again at the size of the pane, and what it names.
    fn now(&self, cx: &mut TestAppContext) -> Boxes {
        drawn(cx, self.handle, &self.view, self.pane.0, self.pane.1)
    }

    fn made(&self, cx: &mut TestAppContext) -> Option<SideCardState> {
        cx.update(|cx| self.view.read(cx).side_made(cx))
    }

    fn keyboard_is_in_the_card(&self, cx: &mut TestAppContext) -> bool {
        cx.update_window(self.handle, |_, window, cx| {
            let field = self.view.read(cx).side_field(cx).expect("the card has a field");
            gpui_kit::Focusable::focus_handle(&field, cx).is_focused(window)
        })
        .expect("the window is open")
    }
}

fn opened(cx: &mut TestAppContext, width: f32, height: f32) -> Opened {
    opened_with(cx, width, height, None)
}

/// `opened`, in a window whose memory of what the hand made of the card is `memory` from the start (the window gives every Thread the same).
fn opened_with(cx: &mut TestAppContext, width: f32, height: f32, memory: Option<SideMemory>) -> Opened {
    let (guard, handle, _terminal, view, standing) = thread(cx, true);
    if let Some(memory) = memory {
        cx.update(|cx| view.update(cx, |view, _| view.set_side_memory(memory)));
    }
    assert!(open(cx, handle, &view), "the Thread may have a side");
    side_hears(cx, &standing, hello("s2"));
    let rest = drawn(cx, handle, &view, width, height);
    Opened { _guard: guard, handle, view, standing, pane: (width, height), rest }
}

pub(super) fn point(at: At) -> gpui_kit::Point<gpui_kit::Pixels> {
    gpui_kit::point(px(at.0), px(at.1))
}

pub(super) fn middle(at: Box4) -> At {
    (at.0 + at.2 / 2.0, at.1 + at.3 / 2.0)
}

/// Where the head is pressed to carry the card: a little way in from its left end, on the line of its title, never on the close button.
pub(super) fn grab_of(head: Box4) -> At {
    (head.0 + 24.0, head.1 + head.3 / 2.0)
}

pub(super) fn dispatch(cx: &mut TestAppContext, handle: AnyWindowHandle, event: PlatformInput) {
    cx.update_window(handle, |_, window, cx| {
        window.dispatch_event(event, cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
}

pub(super) fn press_at(cx: &mut TestAppContext, handle: AnyWindowHandle, at: At, count: usize) {
    dispatch(cx, handle, PlatformInput::MouseDown(MouseDownEvent { button: MouseButton::Left, position: point(at), modifiers: Modifiers::none(), click_count: count, first_mouse: false }));
}

pub(super) fn move_to(cx: &mut TestAppContext, handle: AnyWindowHandle, at: At) {
    dispatch(cx, handle, PlatformInput::MouseMove(MouseMoveEvent { position: point(at), pressed_button: Some(MouseButton::Left), modifiers: Modifiers::none() }));
}

pub(super) fn let_go(cx: &mut TestAppContext, handle: AnyWindowHandle, at: At, count: usize) {
    dispatch(cx, handle, PlatformInput::MouseUp(MouseUpEvent { button: MouseButton::Left, position: point(at), modifiers: Modifiers::none(), click_count: count }));
}

/// A hand that takes what is at `from` and puts it down at `to`, with the moves between that a hand makes: a few points first, which is what makes a press a
/// drag, then the way to `to` in four steps.
pub(super) fn take(cx: &mut TestAppContext, handle: AnyWindowHandle, from: At, to: At) {
    press_at(cx, handle, from, 1);
    let (along, down) = (to.0 - from.0, to.1 - from.1);
    let long = along.hypot(down).max(1.0);
    move_to(cx, handle, (from.0 + along / long * 4.0, from.1 + down / long * 4.0));
    for step in 1..=4 {
        let part = step as f32 / 4.0;
        move_to(cx, handle, (from.0 + along * part, from.1 + down * part));
    }
    let_go(cx, handle, to, 1);
}

/// Two presses on one place, as a double press is made.
pub(super) fn double_press(cx: &mut TestAppContext, handle: AnyWindowHandle, at: At) {
    press_at(cx, handle, at, 1);
    let_go(cx, handle, at, 1);
    press_at(cx, handle, at, 2);
    let_go(cx, handle, at, 2);
}

pub(super) fn close_to(got: Box4, wanted: Box4, what: &str) {
    let apart = [got.0 - wanted.0, got.1 - wanted.1, got.2 - wanted.2, got.3 - wanted.3];
    assert!(apart.iter().all(|apart| apart.abs() <= 0.6), "{what}: the box is {got:?} and should be {wanted:?}");
}

/// A card that was made wider: its place and its width are what the hand made of them, and its height is what its words need in the new width, which is no more
/// than it was (the dim line under the title may come to one line less).
fn widened(got: Box4, wanted: Box4, what: &str) {
    let apart = [got.0 - wanted.0, got.1 - wanted.1, got.2 - wanted.2];
    assert!(apart.iter().all(|apart| apart.abs() <= 0.6) && got.3 <= wanted.3 + 0.6, "{what}: the box is {got:?} and should be {wanted:?}, or less high");
}

pub(super) fn near(got: f32, wanted: f32, what: &str) {
    assert!((got - wanted).abs() <= 0.6, "{what}: {got} and should be {wanted}");
}

pub(super) fn record(got: Option<SideCardState>, dx: f32, dy: f32, width: Option<f32>, height: Option<f32>, what: &str) {
    let made = got.unwrap_or_else(|| panic!("{what}: the hand made nothing of it"));
    near(made.dx, dx, &format!("{what}: dx"));
    near(made.dy, dy, &format!("{what}: dy"));
    match (made.width, width) {
        (Some(got), Some(wanted)) => near(got, wanted, &format!("{what}: width")),
        (got, wanted) => assert_eq!(got, wanted, "{what}: width"),
    }
    match (made.height, height) {
        (Some(got), Some(wanted)) => near(got, wanted, &format!("{what}: height")),
        (got, wanted) => assert_eq!(got, wanted, "{what}: height"),
    }
}

fn card_of(boxes: &Boxes) -> Box4 {
    boxes["chat-side-card"]
}

#[gpui_kit::test]
fn the_head_carries_the_card_by_the_drag_and_a_drop_leaves_it_where_it_was_put(cx: &mut TestAppContext) {
    let side = opened(cx, 860.0, 700.0);
    let (card, head, field) = (card_of(&side.rest), side.rest["chat-side-head"], side.rest["chat-side-field"]);
    assert_eq!(side.made(cx), None, "nobody has taken it");
    let grab = grab_of(head);
    take(cx, side.handle, grab, (grab.0 - 150.0, grab.1 + 60.0));
    let boxes = side.now(cx);
    close_to(card_of(&boxes), (card.0 - 150.0, card.1 + 60.0, card.2, card.3), "carried by the drag, as big as it was");
    // All that is in it went with it.
    close_to(boxes["chat-side-head"], (head.0 - 150.0, head.1 + 60.0, head.2, head.3), "the head");
    close_to(boxes["chat-side-field"], (field.0 - 150.0, field.1 + 60.0, field.2, field.3), "the field");
    record(side.made(cx), -150.0, 60.0, None, None, "what the hand made");
    // The Thread under the card did not move, and the keyboard is where it was: in the card's field.
    assert_eq!(boxes["chat-field"], side.rest["chat-field"], "the Thread's field stays");
    assert!(side.keyboard_is_in_the_card(cx), "a press on the head does not take the keyboard from the card's field");
    // Another drag goes on from where the card is.
    let grab = grab_of(boxes["chat-side-head"]);
    take(cx, side.handle, grab, (grab.0 + 40.0, grab.1 - 10.0));
    close_to(card_of(&side.now(cx)), (card.0 - 110.0, card.1 + 50.0, card.2, card.3), "carried again");
    record(side.made(cx), -110.0, 50.0, None, None, "after the second drag");
}

#[gpui_kit::test]
fn a_card_is_never_carried_past_the_margins_of_its_pane(cx: &mut TestAppContext) {
    let side = opened(cx, 860.0, 700.0);
    let grab = grab_of(side.rest["chat-side-head"]);
    // Far to the lower left: its left edge is at the left margin and its foot at the margin over the pane's foot.
    take(cx, side.handle, grab, (grab.0 - 5000.0, grab.1 + 5000.0));
    let boxes = side.now(cx);
    let card = card_of(&boxes);
    near(card.0, MARGIN, "the left edge is at the margin");
    near(card.1 + card.3, 700.0 - MARGIN, "the foot is at the margin over the pane's foot");
    near(card.2, card_of(&side.rest).2, "and it is as wide as it was");
    // Far to the upper right: back where it comes, the right margin and the top margin, and there is no further to go that way.
    let grab = grab_of(boxes["chat-side-head"]);
    take(cx, side.handle, grab, (grab.0 + 5000.0, grab.1 - 5000.0));
    let card = card_of(&side.now(cx));
    near(card.0 + card.2, 860.0 - MARGIN, "the right edge is at the right margin");
    near(card.1, MARGIN, "the top is at the top margin");
    assert_eq!(side.made(cx), None, "that is the place it comes at: nothing is kept");
}

#[gpui_kit::test]
fn a_pane_made_smaller_holds_the_card_back_and_a_pane_made_big_again_gives_it_back_where_it_was_put(cx: &mut TestAppContext) {
    let mut side = opened(cx, 860.0, 900.0);
    let grab = grab_of(side.rest["chat-side-head"]);
    take(cx, side.handle, grab, (grab.0 - 5000.0, grab.1 + 5000.0));
    let put = card_of(&side.now(cx));
    let kept = side.made(cx);
    assert!(kept.is_some());
    // The pane is made small: the card is held inside it, all of it, within the margin.
    side.pane = (600.0, 500.0);
    let small = card_of(&side.now(cx));
    assert!(small.0 >= MARGIN - 0.6 && small.1 >= MARGIN - 0.6, "inside at the left and the top: {small:?}");
    assert!(small.0 + small.2 <= 600.0 - MARGIN + 0.6 && small.1 + small.3 <= 500.0 - MARGIN + 0.6, "inside at the right and the foot: {small:?}");
    assert_eq!(side.made(cx), kept, "what the hand made is not written over by the pane that held it back");
    // The pane is made big again: the card is where it was put.
    side.pane = (860.0, 900.0);
    close_to(card_of(&side.now(cx)), put, "back where it was put");
}

#[gpui_kit::test]
fn the_left_edge_makes_the_card_wider_to_the_left_between_its_least_and_the_room(cx: &mut TestAppContext) {
    let side = opened(cx, 860.0, 700.0);
    let (card, grip) = (card_of(&side.rest), side.rest["chat-side-grip-left"]);
    // A strip of six points on the card's left edge.
    near(grip.0, card.0, "the strip begins at the card's left edge");
    near(grip.2, 6.0, "and is six points wide");
    let at = middle(grip);
    take(cx, side.handle, at, (at.0 - 100.0, at.1));
    let boxes = side.now(cx);
    widened(card_of(&boxes), (card.0 - 100.0, card.1, card.2 + 100.0, card.3), "a hundred wider, and the right edge did not move");
    record(side.made(cx), 0.0, 0.0, Some(card.2 + 100.0), None, "what the hand made");
    // The most is the pane less its margin at each side.
    let at = middle(boxes["chat-side-grip-left"]);
    take(cx, side.handle, at, (at.0 - 5000.0, at.1));
    let boxes = side.now(cx);
    widened(card_of(&boxes), (MARGIN, card.1, 860.0 - 2.0 * MARGIN, card.3), "as wide as the room");
    // The least is what a card needs to be read.
    let at = middle(boxes["chat-side-grip-left"]);
    take(cx, side.handle, at, (at.0 + 5000.0, at.1));
    let card = card_of(&side.now(cx));
    near(card.2, CARD_LEAST, "no narrower than the least");
    near(card.0 + card.2, 860.0 - MARGIN, "and still at the right margin");
}

#[gpui_kit::test]
fn an_edge_taken_beside_the_head_sizes_the_card_and_does_not_carry_it(cx: &mut TestAppContext) {
    let side = opened(cx, 860.0, 700.0);
    let (card, head, grip) = (card_of(&side.rest), side.rest["chat-side-head"], side.rest["chat-side-grip-left"]);
    // The head is one box as wide as the card, and the strip of the left edge lies over its first six points: a press there is the edge's, and the head under it
    // does not take it as well (it would hold the card to carry it).
    assert!(grip.1 < head.1 + head.3 && grip.0 >= head.0 - 0.6, "the strip lies beside the head: {grip:?} and {head:?}");
    let at = (grip.0 + grip.2 / 2.0, head.1 + 10.0);
    take(cx, side.handle, at, (at.0 - 60.0, at.1));
    widened(card_of(&side.now(cx)), (card.0 - 60.0, card.1, card.2 + 60.0, card.3), "wider to the left, and not carried");
    record(side.made(cx), 0.0, 0.0, Some(card.2 + 60.0), None, "what the hand made");
}

#[gpui_kit::test]
fn the_bottom_edge_makes_the_card_taller_and_keeps_its_top(cx: &mut TestAppContext) {
    let side = opened(cx, 860.0, 700.0);
    let (card, grip) = (card_of(&side.rest), side.rest["chat-side-grip-bottom"]);
    near(grip.1 + grip.3, card.1 + card.3, "the strip ends at the card's foot");
    near(grip.3, 6.0, "and is six points high");
    let at = middle(grip);
    take(cx, side.handle, at, (at.0 - 30.0, at.1 + 100.0));
    let boxes = side.now(cx);
    close_to(card_of(&boxes), (card.0, card.1, card.2, card.3 + 100.0), "a hundred taller, and the top did not move");
    record(side.made(cx), 0.0, 0.0, None, Some(card.3 + 100.0), "what the hand made");
    // What is under the head still goes to the foot of the card: the field is as far over the foot of the taller card as it was over the foot of the card.
    let (was, field) = (side.rest["chat-side-field"], boxes["chat-side-field"]);
    near(card.1 + card.3 + 100.0 - (field.1 + field.3), card.1 + card.3 - (was.1 + was.3), "the field stays at the foot");
    // The most is the pane less its margin over and under.
    let at = middle(boxes["chat-side-grip-bottom"]);
    take(cx, side.handle, at, (at.0, at.1 + 5000.0));
    let boxes = side.now(cx);
    close_to(card_of(&boxes), (card.0, MARGIN, card.2, 700.0 - 2.0 * MARGIN), "as tall as the room");
    // The least has the head, a row and the field in it.
    let at = middle(boxes["chat-side-grip-bottom"]);
    take(cx, side.handle, at, (at.0, at.1 - 5000.0));
    let card = card_of(&side.now(cx));
    near(card.3, 180.0, "no lower than the least");
}

#[gpui_kit::test]
fn the_corner_makes_the_card_wider_and_taller_at_once(cx: &mut TestAppContext) {
    let side = opened(cx, 860.0, 700.0);
    let (card, grip) = (card_of(&side.rest), side.rest["chat-side-grip-corner"]);
    near(grip.0, card.0, "the corner is at the card's left edge");
    near(grip.1 + grip.3, card.1 + card.3, "and at its foot");
    let at = middle(grip);
    // Mended to the new fact: a card that is not yet answered is its head and its field, 126 high now (the field is 40, it was 44, and the card was 130), and a hand never makes a card lower than `fit::LEAST`,
    // 180: the 50 that this took it down by were 176, which the least takes up to 180. A hand that takes it 60 down makes it 186, over the least, and is held to nothing.
    take(cx, side.handle, at, (at.0 - 80.0, at.1 + 60.0));
    close_to(card_of(&side.now(cx)), (card.0 - 80.0, card.1, card.2 + 80.0, card.3 + 60.0), "wider to the left and taller down");
    record(side.made(cx), 0.0, 0.0, Some(card.2 + 80.0), Some(card.3 + 60.0), "what the hand made");
}

#[gpui_kit::test]
fn a_double_press_on_the_head_puts_the_card_back_to_the_place_and_the_size_it_comes_with(cx: &mut TestAppContext) {
    let side = opened(cx, 860.0, 700.0);
    let card = card_of(&side.rest);
    let grab = grab_of(side.rest["chat-side-head"]);
    take(cx, side.handle, grab, (grab.0 - 120.0, grab.1 + 40.0));
    let boxes = side.now(cx);
    let at = middle(boxes["chat-side-grip-corner"]);
    take(cx, side.handle, at, (at.0 - 60.0, at.1 + 60.0));
    let boxes = side.now(cx);
    assert_ne!(card_of(&boxes), card, "it was carried and made bigger");
    double_press(cx, side.handle, grab_of(boxes["chat-side-head"]));
    close_to(card_of(&side.now(cx)), card, "back at the place and the size it comes with");
    assert_eq!(side.made(cx), None, "and nothing is kept");
    assert!(side.keyboard_is_in_the_card(cx));
}

#[gpui_kit::test]
fn what_the_hand_made_is_told_to_the_window_and_kept_for_the_next_card(cx: &mut TestAppContext) {
    let memory: SideMemory = Rc::new(Cell::new(None));
    let side = opened_with(cx, 860.0, 700.0, Some(memory.clone()));
    let told = Rc::new(Cell::new(0usize));
    let heard = told.clone();
    cx.update(|cx| cx.subscribe(&side.view, move |_, event: &ChatEvent, _| if matches!(event, ChatEvent::SideCard) { heard.set(heard.get() + 1) }).detach());
    let grab = grab_of(side.rest["chat-side-head"]);
    take(cx, side.handle, grab, (grab.0 - 150.0, grab.1 + 60.0));
    let put = card_of(&side.now(cx));
    assert!(told.get() >= 1, "the window was told that the card was carried");
    assert_eq!(memory.get(), side.made(cx), "the window's memory has what the hand made");
    record(memory.get(), -150.0, 60.0, None, None, "the memory");
    // Closed, and asked for again: the next card is where the hand put the last.
    press(cx, side.handle, "escape");
    assert!(!side.now(cx).keys().any(|name| name.starts_with("chat-side")), "Escape closed the card");
    assert!(open(cx, side.handle, &side.view), "asked for again");
    side_hears(cx, &side.standing, hello("s3"));
    close_to(card_of(&side.now(cx)), put, "the next card is where the last was put");
    // Put back, the window is told that too, and the memory is empty.
    let before = told.get();
    let head = side.now(cx)["chat-side-head"];
    double_press(cx, side.handle, grab_of(head));
    assert!(told.get() > before, "the window was told that the card was put back");
    assert_eq!(memory.get(), None);
}

#[gpui_kit::test]
fn a_card_begins_where_the_windows_memory_says_the_hand_left_it(cx: &mut TestAppContext) {
    let remembered = SideCardState { dx: -120.0, dy: 36.0, width: Some(520.0), height: Some(420.0) };
    let memory: SideMemory = Rc::new(Cell::new(Some(remembered)));
    let side = opened_with(cx, 860.0, 700.0, Some(memory.clone()));
    // 520 wide and 420 high, 120 to the left of the right margin and 36 under the top margin.
    close_to(card_of(&side.rest), (860.0 - MARGIN - 120.0 - 520.0, MARGIN + 36.0, 520.0, 420.0), "where it was left");
    assert_eq!(side.made(cx), Some(remembered));
    // A press that does not move it leaves what is kept as it was.
    let head = side.rest["chat-side-head"];
    press_at(cx, side.handle, grab_of(head), 1);
    let_go(cx, side.handle, grab_of(head), 1);
    assert_eq!(memory.get(), Some(remembered));
}

#[gpui_kit::test]
fn a_card_with_rows_that_was_made_taller_is_as_tall_as_it_was_made_and_its_rows_have_the_room(cx: &mut TestAppContext) {
    let side = opened(cx, 860.0, 700.0);
    side_hears(cx, &side.standing, vec![message("which file starts it?"), Event::Started, Event::Said { text: "src/main.rs starts it.".into(), fresh: true }]);
    let rest = side.now(cx);
    let (card, answer, grip) = (card_of(&rest), rest["chat-side-answer"], rest["chat-side-grip-bottom"]);
    assert!(card.3 < 700.0 - 2.0 * MARGIN, "a short answer leaves no void: the card is as tall as its rows come to ({card:?})");
    let at = middle(grip);
    take(cx, side.handle, at, (at.0, at.1 + 120.0));
    let boxes = side.now(cx);
    close_to(card_of(&boxes), (card.0, card.1, card.2, card.3 + 120.0), "exactly as tall as it was made, though the rows come to less");
    near(boxes["chat-side-answer"].3, answer.3 + 120.0, "and the rows have the room that was given");
    record(side.made(cx), 0.0, 0.0, None, Some(card.3 + 120.0), "what the hand made");
}

#[gpui_kit::test]
fn a_sheet_is_not_carried_and_has_no_edges(cx: &mut TestAppContext) {
    let side = opened(cx, 410.0, 700.0);
    assert!(side.rest.contains_key("chat-side-sheet"), "a pane of 410 points has a sheet");
    assert!(side.rest.contains_key("chat-side-head"), "the head is there");
    assert!(!side.rest.keys().any(|name| name.starts_with("chat-side-grip")), "but none of the strips: {:?}", side.rest.keys().filter(|name| name.starts_with("chat-side")).collect::<Vec<_>>());
    // MENDED to the new fact (b4647): the sheet stands on the edges of the Thread's field, and the column gives up the room of the strip (`history_rail::gutter`) from the first frame that has measured the
    // pane, so the first frame of this window is not where the sheet settles: it is read after one more, and the drag is told from there.
    let settled = side.now(cx);
    let card = card_of(&settled);
    let grab = grab_of(settled["chat-side-head"]);
    take(cx, side.handle, grab, (grab.0 - 100.0, grab.1 - 80.0));
    close_to(card_of(&side.now(cx)), card, "a drag of the head leaves the sheet where it stands");
    assert_eq!(side.made(cx), None);
    double_press(cx, side.handle, grab);
    assert_eq!(side.made(cx), None);
}

#[gpui_kit::test]
fn a_press_on_the_close_button_closes_the_card_and_a_drag_from_it_carries_nothing(cx: &mut TestAppContext) {
    let side = opened(cx, 860.0, 700.0);
    let (card, close) = (card_of(&side.rest), side.rest["chat-side-close"]);
    // Taken at the button and let go elsewhere: no click, and the head did not hold the card.
    take(cx, side.handle, middle(close), (middle(close).0 - 150.0, middle(close).1 + 60.0));
    close_to(card_of(&side.now(cx)), card, "the button is no handle");
    assert_eq!(side.made(cx), None);
    // A click on it closes the card.
    press_at(cx, side.handle, middle(close), 1);
    let_go(cx, side.handle, middle(close), 1);
    assert!(!side.now(cx).keys().any(|name| name.starts_with("chat-side")), "the button closed the card");
}

#[gpui_kit::test]
fn a_drag_that_begins_in_the_field_carries_nothing_and_escape_still_closes_a_card_that_was_carried(cx: &mut TestAppContext) {
    let side = opened(cx, 860.0, 700.0);
    let (card, field) = (card_of(&side.rest), side.rest["chat-side-field"]);
    take(cx, side.handle, middle(field), (middle(field).0 - 100.0, middle(field).1 + 30.0));
    close_to(card_of(&side.now(cx)), card, "the field is not a handle");
    assert_eq!(side.made(cx), None);
    // Carried, the card still hears the keys: Escape closes it.
    let grab = grab_of(side.rest["chat-side-head"]);
    take(cx, side.handle, grab, (grab.0 - 100.0, grab.1 + 30.0));
    assert!(side.keyboard_is_in_the_card(cx));
    press(cx, side.handle, "escape");
    assert!(!side.now(cx).keys().any(|name| name.starts_with("chat-side")), "Escape closed the card that was carried");
}
