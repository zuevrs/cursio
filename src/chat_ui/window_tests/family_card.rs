//! The family card of a Thread in the one anatomy of the cards (`build12_cards_flow`, the owner's way A of `design11_cards`), in a real window of GPUI's
//! test context: the words `Send` and `Stop all` have no box and keep a press area of `HIT` made of room (`Open` and `Stop` of a row are two pictures of `HIT` points
//! each since his A992b, mended to the new fact), no line stands between the head and
//! the list, the head is the size of the name of a card, the rows are the height of every row of a list in a card and the room between them is
//! the anatomy's, and all of it holds for one agent, for three (one of which asks) and in the pane that a window of 560 leaves, in Dark and in
//! Light. The sum at the right end of the head (`family_cost.rs`) stays whole. No agent runs: the window is told the bar by hand. Since build125 the card
//! is the one that the chip `Agents` of the row over the field opens, so each test opens it first (`frames_with_card`).

use super::composer_and_bar::frames_of;
use super::*;
use crate::agent_row;
use crate::design::card as anatomy;
use crate::family::{Bar, Kin};
use crate::rail::Look;
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

type Boxes = BTreeMap<String, (f32, f32, f32, f32)>;

fn kin(pane: u32, name: &str, look: Look, said: Option<&str>) -> Kin {
    Kin { pane, name: name.into(), look, said: said.map(str::to_string), offers: None, how: None, mark: None, held: None }
}

/// The bar of one agent at work.
fn one_agent() -> Bar {
    Bar::new(vec![kin(4, "builder", Look::Working, Some("Writing the settings page"))], None)
}

/// The bar of three agents: one asks (with its question under its row and a place to answer it), one failed and one is at work.
fn three_agents() -> Bar {
    Bar::new(
        vec![
            kin(4, "reviewer", Look::Waiting, Some("Run the tests before I merge?")),
            kin(5, "fixer", Look::Error, Some("Build failed: missing semicolon")),
            kin(6, "builder", Look::Working, Some("Writing the settings page")),
        ],
        None,
    )
}

/// The window is told this bar, as the workspace tells it at every drawing.
fn tell(view: &Entity<ChatView>, bar: Bar, cx: &mut App) {
    view.update(cx, |view, cx| {
        view.set_family_source(Rc::new(move |_| bar.clone()));
        cx.notify();
    });
}

/// A pane `width` wide (a window of 560 beside its docks leaves about 230), drawn three times so that what is laid out has settled.
fn size_to(window: &mut Window, cx: &mut App, width: f32) {
    window.resize(gpui_kit::size(px(width), px(700.0)));
    window.bounds_changed(cx);
    for _ in 0..3 {
        window.render_frame(cx);
    }
}

fn bottom(b: (f32, f32, f32, f32)) -> f32 {
    b.1 + b.3
}

fn right(b: (f32, f32, f32, f32)) -> f32 {
    b.0 + b.2
}

fn near(a: f32, b: f32) -> bool {
    (a - b).abs() <= 0.5
}

/// What every family card has, whatever it lists: the frame's parts are all there under their old names, the head is the height of a card's name
/// with the room of the card over and under it, the list begins where the head ends (no line of a point stands between them) and the card ends
/// where its list does.
fn the_card_is_made_of_the_anatomy(boxes: &Boxes, what: &str) {
    for name in ["chat-family-card", "chat-family-pill", "chat-family-words", "chat-family-list"] {
        assert!(boxes.contains_key(name), "{what}: {name} is drawn: {:?}", boxes.keys().collect::<Vec<_>>());
    }
    let (card, pill, list) = (boxes["chat-family-card"], boxes["chat-family-pill"], boxes["chat-family-list"]);
    assert!(
        near(pill.3, anatomy::GAP + anatomy::HEAD_LINE + anatomy::GAP),
        "{what}: the head is {} high: the line of a card's name with `GAP` over and under it ({})",
        pill.3,
        anatomy::GAP + anatomy::HEAD_LINE + anatomy::GAP
    );
    assert!(near(list.1, bottom(pill)), "{what}: the list begins where the head ends and no line stands between them: head {pill:?}, list {list:?}");
    assert!(near(card.1, pill.1) && near(bottom(card), bottom(list)), "{what}: the card is its head and its list and nothing else: {card:?} over {pill:?} and {list:?}");
}

/// A word with no box: the box that is measured is the word's own, and the press area is the word with `GAP` at each side of it and as high as a
/// row of a card (28, so that it is pressed without aim and never makes a row taller than its sentence), made of room and not of a line.
fn the_word_has_no_box_and_a_press_area_of_a_hit(word: (f32, f32, f32, f32), what: &str) {
    assert!(near(word.3, anatomy::ROW), "{what}: {word:?} is as high as a row of a card ({}), so a row is never taller for its words", anatomy::ROW);
    assert!(word.3 >= crate::controls::HIT && word.2 + 2.0 * anatomy::GAP >= crate::controls::HIT, "{what}: {word:?} with its room at each side is a hit ({}) both ways", crate::controls::HIT);
}

/// A picture at the end of a row (`Open`, `Stop`): the icon button's own box, `HIT` points each way (24), so it is pressed without aim and, being no taller than a row of a
/// card, never makes a row taller. Mended to the new fact (his A992b, the row's own look): the two were words with no box, a row high and the width of their word, with `GAP`
/// of room at each side; they are pictures now, and the picture stands in the middle of its box.
fn the_picture_is_a_button_of_a_hit(button: (f32, f32, f32, f32), what: &str) {
    assert!(near(button.2, crate::controls::HIT) && near(button.3, crate::controls::HIT), "{what}: {button:?} is a button of {} points each way", crate::controls::HIT);
    assert!(button.3 <= anatomy::ROW + 0.5, "{what}: {button:?} is no taller than a row of a card ({}), so a row is never taller for its buttons", anatomy::ROW);
}

#[gpui_kit::test]
fn the_family_card_of_one_agent_is_a_card_of_the_anatomy_with_words_that_have_no_box(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    cx.update_window(handle, |_, window, cx| {
        size_to(window, cx, 900.0);
        tell(&view, one_agent(), cx);
        let boxes = frames_with_card(window, cx, &view, "chat-foot-chip-agents");
        the_card_is_made_of_the_anatomy(&boxes, "one agent");
        let (list, row) = (boxes["chat-family-list"], boxes["chat-family-row-4"]);
        // The rows come straight under the head: the list has no room over its first row, and under its last the room of a card's foot.
        assert!(near(row.1, list.1), "the first row is at the top of the list: {row:?} in {list:?}");
        assert!(row.3 >= anatomy::ROW - 0.5, "a row is as high as every row of a list in a card ({}): {row:?}", anatomy::ROW);
        assert!(near(bottom(list), bottom(row) + anatomy::GAP), "under the last row there is `GAP`: {row:?} in {list:?}");
        // Open and Stop: two pictures of a button each, in the row, Stop right against Open (each button has its own air round its picture, so a gap of the row's between
        // them would make the row too wide for the narrowest pane), both at the right end of the row. Mended to the new fact (his A992b): they were two words.
        let (open, stop) = (boxes["chat-family-open-4"], boxes["chat-family-stop-4"]);
        the_picture_is_a_button_of_a_hit(open, "Open");
        the_picture_is_a_button_of_a_hit(stop, "Stop");
        assert!(near(stop.0, right(open)), "Stop stands against Open, the room of each button round its picture the only air between: {open:?} then {stop:?}");
        assert!(near(right(stop), right(list) - anatomy::PAD), "the last button ends at the padding of the card: {stop:?} in {list:?}");
        assert!(open.1 >= row.1 - 0.5 && bottom(open) <= bottom(row) + 0.5, "Open is inside its row: {open:?} in {row:?}");
        assert!(near(open.1 + open.3 / 2.0, row.1 + row.3 / 2.0), "and on the middle of the row: {open:?} in {row:?}");
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_family_card_of_three_agents_has_rows_of_the_anatomy_and_the_answer_to_the_one_that_asks_under_its_row(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    cx.update_window(handle, |_, window, cx| {
        size_to(window, cx, 900.0);
        tell(&view, three_agents(), cx);
        let boxes = frames_with_card(window, cx, &view, "chat-foot-chip-agents");
        the_card_is_made_of_the_anatomy(&boxes, "three agents");
        let rows: Vec<_> = [4u32, 5, 6].iter().map(|pane| boxes[&format!("chat-family-row-{pane}")]).collect();
        // The rows stand `ROW_GAP` apart, the one that asks being taller than the others (its question and its place to answer are in it).
        for pair in rows.windows(2) {
            assert!(near(pair[1].1 - bottom(pair[0]), anatomy::ROW_GAP), "the rows stand `ROW_GAP` apart: {:?} then {:?}", pair[0], pair[1]);
        }
        assert!(rows[0].3 > rows[1].3 + 20.0, "the row that asks is taller, with its question and its field in it: {rows:?}");
        assert!(rows[1].3 >= anatomy::ROW - 0.5 && rows[2].3 >= anatomy::ROW - 0.5, "the others are a row's height: {rows:?}");
        // Every row has Open; the agent that asks and the one at work have Stop; the one that failed has none.
        for pane in [4u32, 5, 6] {
            the_picture_is_a_button_of_a_hit(boxes[&format!("chat-family-open-{pane}")], &format!("Open of {pane}"));
        }
        assert!(boxes.contains_key("chat-family-stop-4") && boxes.contains_key("chat-family-stop-6"), "the panes that are live have Stop");
        assert!(!boxes.contains_key("chat-family-stop-5"), "the pane that failed has none");
        // The answer: the field and Send under the question, Send a word with no box at its right end.
        let (field, send, ask) = (boxes["chat-family-field-4"], boxes["chat-family-answer-4"], rows[0]);
        the_word_has_no_box_and_a_press_area_of_a_hit(send, "Send");
        assert!(near(right(send) + anatomy::GAP, right(ask)), "the press area of Send ends where the row ends: {send:?} in {ask:?}");
        assert!(right(field) <= send.0 + 0.5, "the field ends where Send begins: {field:?} then {send:?}");
        assert!(send.1 >= ask.1 && bottom(send) <= bottom(ask) + 0.5, "Send is inside the row that asks: {send:?} in {ask:?}");
    })
    .unwrap();
}

#[gpui_kit::test]
fn in_the_pane_that_a_window_of_560_leaves_the_words_keep_their_room_and_the_sum_stays_whole(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    cx.update_window(handle, |_, window, cx| {
        let cost = crate::family::cost_under(&[3], &[(3, None), (4, Some(3)), (5, Some(3))], |pane| {
            let (name, amount) = if pane == 3 { ("lead", 0.45) } else if pane == 4 { ("builder", 0.31) } else { ("fixer", 0.12) };
            Some((name.to_string(), Some(crate::chat::Cost { amount, currency: "USD".into() })))
        });
        tell(&view, three_agents().with_cost(cost), cx);
        size_to(window, cx, 900.0);
        let wide = frames_with_card(window, cx, &view, "chat-foot-chip-agents");
        size_to(window, cx, 230.0);
        let narrow = frames_of(window, cx);
        the_card_is_made_of_the_anatomy(&narrow, "230 wide");
        let (pill, words, cost) = (narrow["chat-family-pill"], narrow["chat-family-words"], narrow["chat-family-cost"]);
        // The head of a card is 14 points and the words of it are cut where they have no room, and the sum is not: it is as wide as it was and
        // the last thing before the chevron, which is 12 points and its gap before the padding.
        assert!(words.2 + 20.0 < wide["chat-family-words"].2, "the words are cut: {} wide at 900, {} at 230", wide["chat-family-words"].2, words.2);
        assert!(near(cost.2, wide["chat-family-cost"].2), "the sum is as wide as it was: {} then {}", wide["chat-family-cost"].2, cost.2);
        assert!(near(right(cost), right(pill) - anatomy::PAD - 12.0 - anatomy::GAP), "the sum is the last thing before the chevron: {cost:?} in {pill:?}");
        assert!(right(words) <= cost.0 + 0.5, "the words end where the sum begins: {words:?} then {cost:?}");
        // The buttons of the rows are as wide as they were: it is the name and what a pane says that give way, and Open and Stop are whole and `HIT`
        // high, inside the card (mended to the new fact, his A992b: they are pictures of a button each, and no press area of room round a word).
        for name in ["chat-family-open-4", "chat-family-open-6", "chat-family-stop-6"] {
            assert!(near(narrow[name].2, wide[name].2), "{name} is as wide as it was: {:?} then {:?}", wide[name], narrow[name]);
            the_picture_is_a_button_of_a_hit(narrow[name], name);
            assert!(
                right(narrow[name]) <= right(narrow["chat-family-card"]) - anatomy::PAD + 0.5,
                "{name} is inside the card's padding: {:?} in {:?}, the rows {:?} and {:?}",
                narrow[name],
                narrow["chat-family-card"],
                narrow["chat-family-row-4"],
                narrow["chat-family-row-6"]
            );
        }
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_family_card_is_the_same_card_in_dark_and_in_light(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    for appearance in [Appearance::Dark, Appearance::Light] {
        cx.update_window(handle, |_, window, cx| {
            view.update(cx, |view, cx| view.set_theme(Theme::new(appearance), cx));
            size_to(window, cx, 900.0);
            tell(&view, three_agents(), cx);
            let boxes = frames_with_card(window, cx, &view, "chat-foot-chip-agents");
            the_card_is_made_of_the_anatomy(&boxes, &format!("{appearance:?}"));
            the_picture_is_a_button_of_a_hit(boxes["chat-family-open-6"], &format!("{appearance:?}: Open"));
            the_picture_is_a_button_of_a_hit(boxes["chat-family-stop-6"], &format!("{appearance:?}: Stop"));
        })
        .unwrap();
    }
}

#[gpui_kit::test]
fn a_row_has_a_tile_and_an_age(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    cx.update_window(handle, |_, window, cx| {
        size_to(window, cx, 900.0);
        // The window knows the tile of two of the panes (the agent's own mark: its two letters on its colour) and for how long they have stood so; the
        // third is known by neither, as a pane that nobody told of.
        let tile = |letters: &str| Some((crate::widgets::Tint::from(0x6b8cae), crate::widgets::Face::Initials(letters.into())));
        let builder = Kin { mark: tile("cl"), held: Some(4 * 60), ..kin(6, "builder", Look::Working, Some("Writing the settings page")) };
        let scout = Kin { mark: tile("co"), held: Some(40), ..kin(7, "scout", Look::Working, Some("Reading the lockfile")) };
        let fixer = kin(8, "fixer", Look::Error, Some("Build failed: missing semicolon"));
        tell(&view, Bar::new(vec![builder, scout, fixer], None), cx);
        let boxes = frames_with_card(window, cx, &view, "chat-foot-chip-agents");
        // The tile stands where the dot did, as large as the mark of every row of an agent's panel: the pane that the window knows nothing of keeps a dot.
        for pane in [6u32, 7] {
            let mark = boxes[&format!("chat-family-mark-{pane}")];
            assert!(near(mark.2, agent_row::MARK) && near(mark.3, agent_row::MARK), "the tile of {pane} is {} points: {mark:?}", agent_row::MARK);
            let row = boxes[&format!("chat-family-row-{pane}")];
            assert!(near(mark.0, row.0), "and it is the first thing in its row: {mark:?} in {row:?}");
        }
        assert!(!boxes.contains_key("chat-family-mark-8"), "no tile for a pane that is told of none: {:?}", boxes.keys().collect::<Vec<_>>());
        // The age is said after the state word, on its line, from a minute (the age of a row that nothing redraws is never wrong by a minute).
        let (word, age) = (boxes["chat-family-word-6"], boxes["chat-family-age-6"]);
        assert!(age.0 >= right(word) && age.0 - right(word) <= 8.0, "the age follows the word: {word:?} then {age:?}");
        assert!(near(age.1 + age.3 / 2.0, word.1 + word.3 / 2.0), "on one line: {word:?} then {age:?}");
        assert!(boxes.contains_key("chat-family-word-7") && boxes.contains_key("chat-family-word-8"), "every row says how its pane stands");
        assert!(!boxes.contains_key("chat-family-age-7"), "under a minute is no news");
        assert!(!boxes.contains_key("chat-family-age-8"), "and a pane with no clock says none");
        // Open and Stop are where they were, at the right end of the row.
        assert!(right(boxes["chat-family-age-6"]) <= boxes["chat-family-open-6"].0 + 0.5, "the age is before Open");
    })
    .unwrap();
}

#[gpui_kit::test]
fn stop_all_asks_once(cx: &mut TestAppContext) {
    use super::edit_and_revert::click_named;
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    let stopped: Rc<RefCell<Vec<u32>>> = Rc::default();
    let log = stopped.clone();
    cx.update(|cx| {
        cx.subscribe(&view, move |_, event: &ChatEvent, _| {
            if let ChatEvent::FamilyStop(pane) = event {
                log.borrow_mut().push(*pane);
            }
        })
        .detach()
    });
    cx.update_window(handle, |_, window, cx| {
        size_to(window, cx, 900.0);
        // One pane is live: its own Stop is the word, and the head has no `Stop all`.
        tell(&view, one_agent(), cx);
        let boxes = frames_with_card(window, cx, &view, "chat-foot-chip-agents");
        assert!(!boxes.contains_key("chat-family-stop-all"), "one live pane has its own Stop: {:?}", boxes.keys().collect::<Vec<_>>());

        // Two are live (the one that asks and the one at work): the head has the word, a row high, on the middle of the head and inside its padding,
        // and the head is no taller for it.
        tell(&view, three_agents(), cx);
        let boxes = frames_of(window, cx);
        the_card_is_made_of_the_anatomy(&boxes, "with Stop all");
        let (pill, word) = (boxes["chat-family-pill"], boxes["chat-family-stop-all"]);
        the_word_has_no_box_and_a_press_area_of_a_hit(word, "Stop all");
        assert!(near(word.1 + word.3 / 2.0, pill.1 + pill.3 / 2.0), "the word is on the middle of the head: {word:?} in {pill:?}");
        assert!(right(word) + anatomy::GAP <= right(pill) - anatomy::PAD + 0.5, "and inside its padding: {word:?} in {pill:?}");

        // The first press asks, and it is no press on the head: the list stays open. The word is `Confirm` from then on.
        click_named(window, cx, "chat-family-stop-all");
        let boxes = frames_of(window, cx);
        assert!(boxes.contains_key("chat-family-stop-confirm") && !boxes.contains_key("chat-family-stop-all"), "{:?}", boxes.keys().collect::<Vec<_>>());
        assert!(boxes.contains_key("chat-family-list"), "a press on the word is not a press on the head, which would shut the list");
    })
    .unwrap();
    // What a press says to the window is heard when the turn of the window ends, so each answer is read between two of them.
    assert!(stopped.borrow().is_empty(), "the first press stops nothing: {:?}", stopped.borrow());

    cx.update_window(handle, |_, window, cx| {
        // A pane began to work since: what was asked about is not what is live, so the press that went before stops none of it and the word asks again.
        let mut four = three_agents().kids;
        four.push(kin(7, "tester", Look::Working, Some("Running the tests")));
        tell(&view, Bar::new(four, None), cx);
        let boxes = frames_of(window, cx);
        assert!(boxes.contains_key("chat-family-stop-all") && !boxes.contains_key("chat-family-stop-confirm"), "it asks again: {:?}", boxes.keys().collect::<Vec<_>>());
        tell(&view, three_agents(), cx);
        let _ = frames_of(window, cx);

        // The second press, on `Confirm`, stops each pane that is live, once, as the Stop of its row does.
        click_named(window, cx, "chat-family-stop-all");
        let _ = frames_of(window, cx);
        click_named(window, cx, "chat-family-stop-confirm");
    })
    .unwrap();
    assert_eq!(*stopped.borrow(), [4, 6], "the panes that ask or work, each once; the one that failed is not stopped");

    cx.update_window(handle, |_, window, cx| {
        // The word is `Stop all` again, and the next press only asks.
        let boxes = frames_of(window, cx);
        assert!(boxes.contains_key("chat-family-stop-all") && !boxes.contains_key("chat-family-stop-confirm"), "{:?}", boxes.keys().collect::<Vec<_>>());
        click_named(window, cx, "chat-family-stop-all");
    })
    .unwrap();
    assert_eq!(*stopped.borrow(), [4, 6], "and the next press only asks");
}
