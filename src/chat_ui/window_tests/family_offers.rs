//! The offers of the ask of a helper, as buttons in the bar over a Manager's field (`b180`, `build26_family_bar_buttons`), in a real window of
//! GPUI's test context: the window is told the bar by hand (no agent, no pane). A row whose pane asks and has offers shows each of them as a
//! button, in the agent's order, and no well; a row that asks in words keeps its well. The buttons wrap where the pane is narrow, go one under
//! the other where the Board's card would put them so, never make the list taller than the most it may be, and are the same in Dark and in
//! Light. A press says which offer it was. What the window does with the press is `workspace/overview/family_decide_tests.rs`.

use super::composer_and_bar::frames_of;
use super::edit_and_revert::click_named;
use super::*;
use crate::design::card as anatomy;
use crate::family::{Bar, Kin, Offers};
use crate::rail::Look;
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

/// What a drawn control occupies: left, top, width, height.
type Rect = (f32, f32, f32, f32);
type Boxes = BTreeMap<String, Rect>;

const SHORT: [&str; 3] = ["Allow once", "Always allow", "Reject"];
/// What Claude Code's dialog offers: a sentence for the second and the third, which the card cuts and puts one under the other.
const LONG: [&str; 3] = ["Yes", "Yes, and don't ask again for cargo commands", "No, and tell Claude what to do differently (esc)"];

/// A pane that asks `said` and offers `labels` (a Thread's ask), or offers none.
fn asking(pane: u32, name: &str, said: &str, labels: &[&str]) -> Kin {
    Kin { pane, name: name.into(), look: Look::Waiting, said: Some(said.into()), offers: Offers::new(crate::waiting::choices(labels), true), how: None, mark: None, held: None }
}

/// The window is told this bar, as the workspace tells it at every drawing.
fn tell(view: &Entity<ChatView>, bar: Bar, cx: &mut App) {
    view.update(cx, |view, cx| {
        view.set_family_source(Rc::new(move |_| bar.clone()));
        cx.notify();
    });
}

/// A pane `width` wide, drawn three times so that what is laid out has settled.
fn size_to(window: &mut Window, cx: &mut App, width: f32) {
    window.resize(gpui_kit::size(px(width), px(900.0)));
    window.bounds_changed(cx);
    for _ in 0..3 {
        window.render_frame(cx);
    }
}

fn right(b: Rect) -> f32 {
    b.0 + b.2
}

fn bottom(b: Rect) -> f32 {
    b.1 + b.3
}

fn near(a: f32, b: f32) -> bool {
    (a - b).abs() <= 0.5
}

/// The buttons of the offers of `pane`, by the place of the offer in the agent's list.
fn buttons(boxes: &Boxes, pane: u32) -> Vec<(usize, Rect)> {
    let prefix = format!("chat-family-choose-{pane}-");
    let mut found: Vec<_> = boxes.iter().filter_map(|(name, at)| Some((name.strip_prefix(&prefix)?.parse().ok()?, *at))).collect();
    found.sort_by_key(|(at, _)| *at);
    found
}

/// How many rows of buttons there are: the places that they begin at, top to bottom.
fn rows_of_buttons(found: &[(usize, Rect)]) -> usize {
    let mut tops: Vec<f32> = found.iter().map(|(_, at)| at.1).collect();
    tops.sort_by(f32::total_cmp);
    tops.dedup_by(|a, b| near(*a, *b));
    tops.len()
}

/// What every row that offers has, at any width: a button for each offer in the agent's order (reading from left to right and from top to
/// bottom), each as high as a button of a card (28), all inside the row that asks and under its question, and no well and no Send.
fn the_row_offers(boxes: &Boxes, pane: u32, count: usize, what: &str) {
    let found = buttons(boxes, pane);
    assert_eq!(found.iter().map(|(at, _)| *at).collect::<Vec<_>>(), (0..count).collect::<Vec<_>>(), "{what}: one button for each offer: {:?}", boxes.keys().collect::<Vec<_>>());
    let row = boxes[&format!("chat-family-row-{pane}")];
    for (at, button) in &found {
        assert!(near(button.3, 28.0), "{what}: the button {at} is as high as a button of a card: {button:?}");
        assert!(button.0 >= row.0 + 14.0 - 0.5 && right(*button) <= right(row) + 0.5, "{what}: the button {at} is inside the row, past the mark of it: {button:?} in {row:?}");
        assert!(bottom(*button) <= bottom(row) + 0.5 && button.1 > row.1 + anatomy::ROW - 0.5, "{what}: the button {at} is under the line of the row and inside it: {button:?} in {row:?}");
    }
    let mut reading = found.clone();
    reading.sort_by(|a, b| a.1.1.round().total_cmp(&b.1.1.round()).then(a.1.0.total_cmp(&b.1.0)));
    assert_eq!(reading.iter().map(|(at, _)| *at).collect::<Vec<_>>(), (0..count).collect::<Vec<_>>(), "{what}: the agent's order is the reading order: {found:?}");
    assert!(!boxes.contains_key(&format!("chat-family-field-{pane}")) && !boxes.contains_key(&format!("chat-family-answer-{pane}")), "{what}: no well and no Send for an ask that has offers");
}

#[gpui_kit::test]
fn a_pane_that_asks_with_offers_has_a_button_for_each_in_the_agents_order_and_they_wrap_where_the_pane_is_narrow(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    cx.update_window(handle, |_, window, cx| {
        tell(&view, Bar::new(vec![asking(4, "reviewer", "Run cargo test?", &SHORT)], None), cx);
        let mut rows = Vec::new();
        for width in [720.0, 360.0, 300.0, 230.0] {
            size_to(window, cx, width);
            let boxes = frames_with_card(window, cx, &view, "chat-foot-chip-agents");
            the_row_offers(&boxes, 4, 3, &format!("{width} wide"));
            rows.push(rows_of_buttons(&buttons(&boxes, 4)));
        }
        assert_eq!(rows[0], 1, "three short words stand side by side where there is room: {rows:?}");
        assert!(rows.windows(2).all(|pair| pair[0] <= pair[1]), "a narrower pane never has fewer rows: {rows:?}");
        assert!(rows[2] >= 2, "at 300 they do not fit side by side and wrap under each other: {rows:?}");
    })
    .unwrap();
}

#[gpui_kit::test]
fn offers_with_a_long_word_go_one_under_the_other_cut_to_the_row_as_the_boards_card_has_them(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    cx.update_window(handle, |_, window, cx| {
        tell(&view, Bar::new(vec![asking(4, "reviewer", "Run cargo test?", &LONG)], None), cx);
        for width in [720.0, 360.0, 300.0] {
            size_to(window, cx, width);
            let boxes = frames_with_card(window, cx, &view, "chat-foot-chip-agents");
            let what = format!("{width} wide");
            the_row_offers(&boxes, 4, 3, &what);
            let found = buttons(&boxes, 4);
            assert_eq!(rows_of_buttons(&found), 3, "{what}: each on a row of its own: {found:?}");
            assert!(found.windows(2).all(|pair| near(pair[0].1.0, pair[1].1.0)), "{what}: they stand at one left edge: {found:?}");
            // An offer is cut to 26 letters (`family::OFFER_LETTERS`): the longest button is about that wide and never wider than the row.
            let row = boxes["chat-family-row-4"];
            assert!(found.iter().all(|(_, button)| button.2 <= row.2 - 14.0 + 0.5), "{what}: no button is wider than the room the row has: {found:?} in {row:?}");
            assert!(found[2].1.2 < 7.0 * 30.0 + 28.0 && found[2].1.2 > found[0].1.2, "{what}: the third offer is cut to its 26 letters, and is wider than `Yes`: {found:?}");
        }
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_pane_that_asks_in_words_keeps_its_well_beside_a_pane_that_has_offers(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    cx.update_window(handle, |_, window, cx| {
        let in_words = Kin { offers: None, ..asking(5, "scout", "Which folder?", &[]) };
        tell(&view, Bar::new(vec![asking(4, "reviewer", "Run cargo test?", &SHORT), in_words], None), cx);
        size_to(window, cx, 720.0);
        let boxes = frames_with_card(window, cx, &view, "chat-foot-chip-agents");
        the_row_offers(&boxes, 4, 3, "the pane with offers");
        assert!(buttons(&boxes, 5).is_empty(), "no buttons for an ask that offers nothing: {:?}", boxes.keys().collect::<Vec<_>>());
        assert!(boxes.contains_key("chat-family-field-5") && boxes.contains_key("chat-family-answer-5"), "the place to write and Send for the ask in words");
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_buttons_never_make_the_list_taller_than_the_most_it_may_be_at_any_width(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    cx.update_window(handle, |_, window, cx| {
        let said = "Run cargo test --release in the whole workspace, and then the end to end suite on the mini, and after it the golden check?";
        let kids = vec![asking(4, "reviewer", said, &LONG), asking(5, "fixer", said, &LONG), asking(6, "builder", said, &SHORT), asking(7, "scout", said, &LONG)];
        tell(&view, Bar::new(kids, None), cx);
        for width in [720.0, 360.0, 300.0] {
            size_to(window, cx, width);
            let boxes = frames_with_card(window, cx, &view, "chat-foot-chip-agents");
            let (card, pill, list) = (boxes["chat-family-card"], boxes["chat-family-pill"], boxes["chat-family-list"]);
            assert!(list.3 <= super::super::family_bar::MOST_HEIGHT + 0.5, "{width} wide: the list is {} high, the most is {}", list.3, super::super::family_bar::MOST_HEIGHT);
            assert!(near(card.3, pill.3 + list.3), "{width} wide: the card is its head and its list: {card:?} {pill:?} {list:?}");
            assert!(list.3 >= super::super::family_bar::MOST_HEIGHT - 0.5, "{width} wide: four rows that ask fill the list and it scrolls inside itself: {}", list.3);
        }
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_offers_are_the_same_buttons_in_dark_and_in_light(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    for appearance in [Appearance::Dark, Appearance::Light] {
        cx.update_window(handle, |_, window, cx| {
            view.update(cx, |view, cx| view.set_theme(Theme::new(appearance), cx));
            tell(&view, Bar::new(vec![asking(4, "reviewer", "Run cargo test?", &SHORT)], None), cx);
            size_to(window, cx, 720.0);
            let boxes = frames_with_card(window, cx, &view, "chat-foot-chip-agents");
            the_row_offers(&boxes, 4, 3, &format!("{appearance:?}"));
        })
        .unwrap();
    }
}

#[gpui_kit::test]
fn a_press_says_which_offer_it_was_with_its_cost_and_the_words_it_was_drawn_with(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    let heard: Rc<RefCell<Vec<(u32, crate::family::Press)>>> = Rc::default();
    let log = heard.clone();
    cx.update(|cx| {
        cx.subscribe(&view, move |_, event: &ChatEvent, _| {
            if let ChatEvent::FamilyChoose(pane, press) = event {
                log.borrow_mut().push((*pane, press.clone()));
            }
        })
        .detach()
    });
    cx.update_window(handle, |_, window, cx| {
        tell(&view, Bar::new(vec![asking(4, "reviewer", "Run cargo test?", &LONG)], None), cx);
        size_to(window, cx, 720.0);
        // The buttons are in the card of the chip `Agents` (build125): it is opened first.
        let _ = frames_with_card(window, cx, &view, "chat-foot-chip-agents");
        click_named(window, cx, "chat-family-choose-4-1");
        click_named(window, cx, "chat-family-choose-4-2");
    })
    .unwrap();
    let pressed: Vec<(u32, usize, crate::waiting::Risk, String, bool)> = heard.borrow().iter().map(|(pane, press)| (*pane, press.option, press.risk, press.label.clone(), press.thread)).collect();
    // The words are the whole of the offer, not the 26 letters that its button shows. The cost is what the Board's card reads from the same
    // words (`Risk::of`: `No,` with a comma is no refusal there either, so the third is neutral).
    assert_eq!(
        pressed,
        [(4, 1, crate::waiting::Risk::Always, LONG[1].to_string(), true), (4, 2, crate::waiting::Risk::of(LONG[2]), LONG[2].to_string(), true)],
        "each press names the pane, the place of the offer, what it costs to say yes and the whole of its words"
    );
}

#[gpui_kit::test]
fn the_names_of_the_buttons_go_when_the_pane_stops_asking_or_has_fewer_offers(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    cx.update_window(handle, |_, window, cx| {
        size_to(window, cx, 720.0);
        tell(&view, Bar::new(vec![asking(4, "reviewer", "Run cargo test?", &SHORT)], None), cx);
        assert_eq!(buttons(&frames_with_card(window, cx, &view, "chat-foot-chip-agents"), 4).len(), 3);
        // The agent now offers two: the third button is not where it was for a script to find.
        tell(&view, Bar::new(vec![asking(4, "reviewer", "Run cargo test?", &SHORT[..2])], None), cx);
        assert_eq!(buttons(&frames_of(window, cx), 4).len(), 2);
        // It took the answer and is at work: none of them is.
        let working = Kin { look: Look::Working, said: Some("Running the tests".into()), offers: None, ..asking(4, "reviewer", "", &[]) };
        tell(&view, Bar::new(vec![working], None), cx);
        let boxes = frames_of(window, cx);
        assert!(buttons(&boxes, 4).is_empty(), "{:?}", boxes.keys().collect::<Vec<_>>());
        assert!(!boxes.contains_key("chat-family-field-4"), "a pane at work has no place to answer either");
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_dump_of_the_bar_says_the_offers_of_a_row_that_asks_in_the_agents_order(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    cx.update_window(handle, |_, window, cx| {
        let in_words = Kin { offers: None, ..asking(5, "scout", "Which folder?", &[]) };
        tell(&view, Bar::new(vec![asking(4, "reviewer", "Run cargo test?", &SHORT), in_words], None), cx);
        size_to(window, cx, 720.0);
        let dump = view.read(cx).family_describe(cx);
        assert!(dump.iter().any(|line| line == "family bar row: reviewer | Needs you | asks: Run cargo test? | offers: Allow once / Always allow / Reject"), "{dump:?}");
        assert!(dump.iter().any(|line| line == "family bar row: scout | Needs you | asks: Which folder?"), "a row that asks in words says no offers: {dump:?}");
    })
    .unwrap();
}
