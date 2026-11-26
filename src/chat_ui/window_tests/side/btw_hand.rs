//! The person's hand on the panel of omp's side question (b2428): it takes the same hand as the card of a fork (`hand.rs`, `side/grips.rs`): the head carries it by a drag, the left edge, the
//! bottom edge and the corner size it between its least and the room, a double press on the head puts it back, a press on the close button carries nothing, a sheet has none of it, and what the
//! hand made is the window's one memory, which the next card of either kind begins from. The drag is the real one, through the window's own input path, as in `hand.rs`, whose helpers these use.

use super::hand::{At, close_to, double_press, grab_of, let_go, middle, near, press_at, record, take};
use super::omp_side::omp_thread;
use super::*;
use crate::chat::Input;
use crate::chat::btw::Status;
use crate::chat_ui::side::SideMemory;
use crate::chat_ui::side::layout::{CARD_LEAST, MARGIN};
use crate::config::SideCardState;
use std::cell::Cell;

const QUESTION: &str = "which file starts it?";

/// The panel open over a Thread of omp with a question answered in it, in a pane (a window) of `pane` points.
struct Panel {
    _guard: WindowGuard,
    handle: AnyWindowHandle,
    view: Entity<ChatView>,
    pane: (f32, f32),
    /// What the window remembers of what the hand made: the cell that the Thread was given, which is the only place the hand's work is kept in.
    memory: SideMemory,
    /// The boxes of the first frame the card was drawn in: the card at rest.
    rest: Boxes,
}

impl Panel {
    fn now(&self, cx: &mut TestAppContext) -> Boxes {
        drawn(cx, self.handle, &self.view, self.pane.0, self.pane.1)
    }

    fn made(&self) -> Option<SideCardState> {
        self.memory.get()
    }

    fn card(boxes: &Boxes) -> (f32, f32, f32, f32) {
        boxes["chat-btw-card"]
    }
}

fn panel(cx: &mut TestAppContext, width: f32, height: f32) -> Panel {
    panel_from(cx, width, height, None)
}

/// `panel`, in a window whose memory of what the hand made is `remembered` from the start.
fn panel_from(cx: &mut TestAppContext, width: f32, height: f32, remembered: Option<SideCardState>) -> Panel {
    let memory: SideMemory = Rc::new(Cell::new(remembered));
    let (guard, handle, terminal, view, _standing) = omp_thread(cx);
    cx.update(|cx| view.update(cx, |view, _| view.set_side_memory(memory.clone())));
    assert!(open(cx, handle, &view), "omp has a side question of its own");
    cx.update(|cx| {
        terminal.update(cx, |terminal, cx| {
            let turn = Event::BtwTurn { topic: "t1".into(), turn: 0, question: QUESTION.into(), answer: "It starts in main.rs.".into(), status: Status::Complete, why: None, at: Some(10) };
            terminal.hears(&[turn], cx);
            cx.notify();
        })
    });
    let rest = drawn(cx, handle, &view, width, height);
    Panel { _guard: guard, handle, view, pane: (width, height), memory, rest }
}

fn keyboard_is_in_the_panel(cx: &mut TestAppContext, panel: &Panel) -> bool {
    forget_told();
    cx.update_window(panel.handle, |_, window, cx| panel.view.update(cx, |view, cx| view.type_text("and then?", window, cx))).expect("the window is open");
    press(cx, panel.handle, "enter");
    said_so().iter().any(|input| matches!(input, Input::Btw { question, .. } if question == "and then?"))
}

#[gpui_kit::test]
fn the_head_carries_the_panel_by_the_drag_and_a_drop_leaves_it_where_it_was_put(cx: &mut TestAppContext) {
    let panel = panel(cx, 860.0, 700.0);
    let (card, head, field) = (Panel::card(&panel.rest), panel.rest["chat-btw-head"], panel.rest["chat-btw-field"]);
    assert_eq!(panel.made(), None, "nobody has taken it");
    let grab = grab_of(head);
    take(cx, panel.handle, grab, (grab.0 - 150.0, grab.1 + 60.0));
    let boxes = panel.now(cx);
    close_to(Panel::card(&boxes), (card.0 - 150.0, card.1 + 60.0, card.2, card.3), "carried by the drag, as big as it was");
    close_to(boxes["chat-btw-field"], (field.0 - 150.0, field.1 + 60.0, field.2, field.3), "what is in it went with it");
    record(panel.made(), -150.0, 60.0, None, None, "what the hand made");
    assert_eq!(boxes["chat-field"], panel.rest["chat-field"], "the Thread under the card did not move");
    // Another drag goes on from where the card is.
    let grab = grab_of(boxes["chat-btw-head"]);
    take(cx, panel.handle, grab, (grab.0 + 40.0, grab.1 - 10.0));
    close_to(Panel::card(&panel.now(cx)), (card.0 - 110.0, card.1 + 50.0, card.2, card.3), "carried again");
    record(panel.made(), -110.0, 50.0, None, None, "after the second drag");
    // Asking is the last thing: the question is a row, and the card is as high as its rows come to.
    assert!(keyboard_is_in_the_panel(cx, &panel), "a press on the head does not take the keyboard from the card's field");
}

#[gpui_kit::test]
fn the_edges_and_the_corner_size_the_panel_between_its_least_and_the_room(cx: &mut TestAppContext) {
    let panel = panel(cx, 860.0, 700.0);
    let card = Panel::card(&panel.rest);
    // The left edge: wider to the left, the right edge where it was.
    let at = middle(panel.rest["chat-side-grip-left"]);
    take(cx, panel.handle, at, (at.0 - 100.0, at.1));
    let boxes = panel.now(cx);
    let wide = Panel::card(&boxes);
    near(wide.0, card.0 - 100.0, "the left edge went with the hand");
    near(wide.2, card.2 + 100.0, "a hundred wider");
    near(wide.0 + wide.2, card.0 + card.2, "and the right edge did not move");
    record(panel.made(), 0.0, 0.0, Some(card.2 + 100.0), None, "what the hand made");
    // The most is the pane less its margin at each side, and the least is what a card needs to be read.
    let at = middle(boxes["chat-side-grip-left"]);
    take(cx, panel.handle, at, (at.0 - 5000.0, at.1));
    let boxes = panel.now(cx);
    near(Panel::card(&boxes).2, 860.0 - 2.0 * MARGIN, "as wide as the room");
    let at = middle(boxes["chat-side-grip-left"]);
    take(cx, panel.handle, at, (at.0 + 5000.0, at.1));
    let least = Panel::card(&panel.now(cx));
    near(least.2, CARD_LEAST, "no narrower than the least");
    near(least.0 + least.2, 860.0 - MARGIN, "and still at the right margin");
}

#[gpui_kit::test]
fn the_bottom_edge_and_the_corner_make_the_panel_exactly_as_tall_as_the_hand_made_it(cx: &mut TestAppContext) {
    let panel = panel(cx, 860.0, 700.0);
    let card = Panel::card(&panel.rest);
    assert!(card.3 < 700.0 - 2.0 * MARGIN, "an answered question leaves no void: the card is as tall as its rows come to ({card:?})");
    let at = middle(panel.rest["chat-side-grip-bottom"]);
    take(cx, panel.handle, at, (at.0 - 30.0, at.1 + 100.0));
    let boxes = panel.now(cx);
    close_to(Panel::card(&boxes), (card.0, card.1, card.2, card.3 + 100.0), "a hundred taller, and the top did not move, though the rows come to less");
    record(panel.made(), 0.0, 0.0, None, Some(card.3 + 100.0), "what the hand made");
    // The corner: wider to the left and taller down at once.
    let at = middle(boxes["chat-side-grip-corner"]);
    take(cx, panel.handle, at, (at.0 - 80.0, at.1 + 60.0));
    close_to(Panel::card(&panel.now(cx)), (card.0 - 80.0, card.1, card.2 + 80.0, card.3 + 160.0), "wider to the left and taller down");
}

#[gpui_kit::test]
fn a_double_press_on_the_head_puts_the_panel_back_to_the_place_and_the_size_it_comes_with(cx: &mut TestAppContext) {
    let panel = panel(cx, 860.0, 700.0);
    let card = Panel::card(&panel.rest);
    let grab = grab_of(panel.rest["chat-btw-head"]);
    take(cx, panel.handle, grab, (grab.0 - 120.0, grab.1 + 40.0));
    let boxes = panel.now(cx);
    let at = middle(boxes["chat-side-grip-corner"]);
    take(cx, panel.handle, at, (at.0 - 60.0, at.1 + 60.0));
    let boxes = panel.now(cx);
    assert_ne!(Panel::card(&boxes), card, "it was carried and made bigger");
    double_press(cx, panel.handle, grab_of(boxes["chat-btw-head"]));
    close_to(Panel::card(&panel.now(cx)), card, "back at the place and the size it comes with");
    assert_eq!(panel.made(), None, "and nothing is kept");
    assert!(keyboard_is_in_the_panel(cx, &panel));
}

#[gpui_kit::test]
fn what_the_hand_made_is_told_to_the_window_and_kept_for_the_next_panel(cx: &mut TestAppContext) {
    let panel = panel(cx, 860.0, 700.0);
    let told = Rc::new(Cell::new(0usize));
    let heard = told.clone();
    cx.update(|cx| cx.subscribe(&panel.view, move |_, event: &ChatEvent, _| if matches!(event, ChatEvent::SideCard) { heard.set(heard.get() + 1) }).detach());
    let grab = grab_of(panel.rest["chat-btw-head"]);
    take(cx, panel.handle, grab, (grab.0 - 150.0, grab.1 + 60.0));
    let put = Panel::card(&panel.now(cx));
    assert!(told.get() >= 1, "the window was told that the card was carried");
    record(panel.made(), -150.0, 60.0, None, None, "the memory");
    // Closed, and asked for again: the next card is where the hand put the last.
    press(cx, panel.handle, "escape");
    assert!(!cx.update(|cx| panel.view.read(cx).btw_is_open()), "Escape closed the panel");
    assert!(open(cx, panel.handle, &panel.view), "asked for again");
    // Its rows are another matter (the new card has none yet): the place and the width are what the hand made.
    let again = Panel::card(&panel.now(cx));
    near(again.0, put.0, "the next card begins where the last was put: its left edge");
    near(again.1, put.1, "and its top");
    near(again.2, put.2, "and it is as wide");
    // Put back, the window is told that too, and the memory is empty.
    let before = told.get();
    let head = panel.now(cx)["chat-btw-head"];
    double_press(cx, panel.handle, grab_of(head));
    assert!(told.get() > before, "the window was told that the card was put back");
    assert_eq!(panel.made(), None);
}

#[gpui_kit::test]
fn a_panel_begins_where_the_windows_memory_says_the_hand_left_it_and_a_press_that_moves_nothing_keeps_it(cx: &mut TestAppContext) {
    let remembered = SideCardState { dx: -120.0, dy: 36.0, width: Some(520.0), height: Some(420.0) };
    let panel = panel_from(cx, 860.0, 700.0, Some(remembered));
    close_to(Panel::card(&panel.rest), (860.0 - MARGIN - 120.0 - 520.0, MARGIN + 36.0, 520.0, 420.0), "where it was left, as the card of a fork would stand");
    let head: At = grab_of(panel.rest["chat-btw-head"]);
    press_at(cx, panel.handle, head, 1);
    let_go(cx, panel.handle, head, 1);
    assert_eq!(panel.made(), Some(remembered));
}

#[gpui_kit::test]
fn a_sheet_is_not_carried_and_has_no_edges(cx: &mut TestAppContext) {
    let panel = panel(cx, 410.0, 700.0);
    assert!(panel.rest.contains_key("chat-btw-sheet"), "a pane of 410 points has a sheet");
    assert!(!panel.rest.keys().any(|name| name.starts_with("chat-side-grip")), "and none of the strips");
    let card = Panel::card(&panel.rest);
    let grab = grab_of(panel.rest["chat-btw-head"]);
    take(cx, panel.handle, grab, (grab.0 - 100.0, grab.1 - 80.0));
    close_to(Panel::card(&panel.now(cx)), card, "a drag of the head leaves the sheet where it stands");
    double_press(cx, panel.handle, grab);
    assert_eq!(panel.made(), None);
}

#[gpui_kit::test]
fn a_press_on_the_close_button_closes_the_panel_and_a_drag_from_it_carries_nothing(cx: &mut TestAppContext) {
    let panel = panel(cx, 860.0, 700.0);
    let (card, close) = (Panel::card(&panel.rest), panel.rest["chat-btw-close"]);
    take(cx, panel.handle, middle(close), (middle(close).0 - 150.0, middle(close).1 + 60.0));
    close_to(Panel::card(&panel.now(cx)), card, "the button is no handle");
    assert_eq!(panel.made(), None);
    press_at(cx, panel.handle, middle(close), 1);
    let_go(cx, panel.handle, middle(close), 1);
    assert!(!cx.update(|cx| panel.view.read(cx).btw_is_open()), "the button closed the panel");
}
