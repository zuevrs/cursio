//! A helper's own ask is not left behind a chip (fix177, `foot_after_chips`, t1). A pane that the Thread started and that asks the person something (a
//! Thread's Allow once and Reject, the numbered dialog of a Terminal agent, a question with a field and Send) opens the card of the chip `Agents` in the
//! frame in which the ask comes, with no press: his rule is that what needs the person is never folded where he has to find it, and the dot on the chip
//! is a signal, not the thing itself. What he does with the card is his: shut by a press or by Escape it stays shut for that ask, and a NEW ask (another
//! pane, or the same pane asking again after it was answered) opens it again. One card is open at a time, so a card that he had open gives way to the ask
//! and is not brought back. The Thread's own ask (`ask_dock`) is a card of its own over the field and the row is not drawn then: it wins, and a helper's
//! ask waits for it. The window is told the panes by hand (no agent, no pane).

use super::composer_and_bar::frames_of;
use super::edit_and_revert::{click_named, Boxes};
use super::*;
use crate::chat_ui::foot_row::Dot;
use crate::family::{Bar, Kin, Offers};
use crate::rail::Look;
use std::cell::RefCell;
use std::rc::Rc;

const AGENTS: &str = "chat-foot-chip-agents";
const SHORT: [&str; 3] = ["Allow once", "Always allow", "Reject"];

/// The bar that the window is told, which a test changes between frames as the workspace's panes change.
type Told = Rc<RefCell<Bar>>;

/// A pane that asks `said` and offers `labels` (a Thread's ask), or offers none and so asks in words.
pub(super) fn asking(pane: u32, name: &str, said: &str, labels: &[&str]) -> Kin {
    let offers = if labels.is_empty() { None } else { Offers::new(crate::waiting::choices(labels), true) };
    Kin { pane, name: name.into(), look: Look::Waiting, said: Some(said.into()), offers, how: None, mark: None, held: None }
}

/// A pane that is at work and asks nothing.
pub(super) fn working(pane: u32, name: &str) -> Kin {
    Kin { pane, name: name.into(), look: Look::Working, said: Some("Reading the parser".into()), offers: None, how: None, mark: None, held: None }
}

/// The window is told what `told` holds at every drawing, as the workspace tells it.
pub(super) fn listen(view: &Entity<ChatView>, cx: &mut App) -> Told {
    let told: Told = Rc::new(RefCell::new(Bar::default()));
    let held = told.clone();
    view.update(cx, |view, cx| {
        view.set_family_source(Rc::new(move |_| held.borrow().clone()));
        cx.notify();
    });
    told
}

pub(super) fn say(told: &Told, kids: Vec<Kin>) {
    *told.borrow_mut() = Bar::new(kids, None);
}

/// The window `width` wide, drawn until it settles.
pub(super) fn size_to(window: &mut Window, cx: &mut App, width: f32) {
    window.resize(gpui_kit::size(px(width), px(900.0)));
    window.bounds_changed(cx);
    for _ in 0..3 {
        window.render_frame(cx);
    }
}

/// Ten frames as a window draws them while nobody does anything: nothing is forgotten between them.
fn ten_frames(window: &mut Window, cx: &mut App, view: &Entity<ChatView>) {
    for _ in 0..10 {
        view.update(cx, |_, cx| cx.notify());
        window.render_frame(cx);
    }
}

/// One frame, and the boxes of that frame alone (what the probes held before it is forgotten): the frame in which an ask comes, as a person's eye has it.
fn one_frame(window: &mut Window, cx: &mut App, view: &Entity<ChatView>) -> Boxes {
    crate::probe::forget();
    view.update(cx, |_, cx| cx.notify());
    window.render_frame(cx);
    boxes_drawn()
}

/// Two frames after the view is told to draw, with what the probes held forgotten between them: the boxes of the last, once the first has settled.
fn settled(window: &mut Window, cx: &mut App, view: &Entity<ChatView>) -> Boxes {
    view.update(cx, |_, cx| cx.notify());
    frames_of(window, cx)
}

fn open_card(view: &Entity<ChatView>, cx: &App) -> Option<&'static str> {
    view.read(cx).foot_open()
}

/// The Escape key, with the keyboard in the field, as it is when a person has been writing there.
fn escape(window: &mut Window, cx: &mut App, view: &Entity<ChatView>) {
    let focus = view.read(cx).focus.clone();
    window.focus(&focus, cx);
    window.render_frame(cx);
    window.press("escape", cx);
    window.render_frame(cx);
}

/// A press and a let-go of the left button at a point of the window, through the real input path.
fn press_at(window: &mut Window, cx: &mut App, x: f32, y: f32) {
    let position = gpui_kit::point(px(x), px(y));
    window.dispatch_event(
        gpui_kit::PlatformInput::MouseDown(gpui_kit::MouseDownEvent { button: gpui_kit::MouseButton::Left, position, modifiers: gpui_kit::Modifiers::none(), click_count: 1, first_mouse: false }),
        cx,
    );
    window.dispatch_event(
        gpui_kit::PlatformInput::MouseUp(gpui_kit::MouseUpEvent { button: gpui_kit::MouseButton::Left, position, modifiers: gpui_kit::Modifiers::none(), click_count: 1 }),
        cx,
    );
    window.render_frame(cx);
}

/// What the person has of the ask of `pane` in the card: its question, and either the buttons of its offers or the well for words with its Send.
fn the_ask_is_there(boxes: &Boxes, pane: u32, offers: usize, when: &str) {
    assert!(boxes.contains_key("chat-foot-card"), "{when}: the card is drawn: {:?}", names_with(boxes, "chat-foot"));
    assert!(boxes.contains_key(&format!("chat-family-row-{pane}")), "{when}: the row of the pane that asks is drawn: {:?}", names_with(boxes, "chat-family-"));
    if offers == 0 {
        for name in ["field", "answer"] {
            assert!(boxes.contains_key(&format!("chat-family-{name}-{pane}")), "{when}: the {name} of the answer is drawn: {:?}", names_with(boxes, "chat-family-"));
        }
    } else {
        for at in 0..offers {
            assert!(boxes.contains_key(&format!("chat-family-choose-{pane}-{at}")), "{when}: the button {at} of the offers is drawn: {:?}", names_with(boxes, "chat-family-"));
        }
        assert!(!boxes.contains_key(&format!("chat-family-field-{pane}")), "{when}: an ask that has offers has no well");
    }
    // The card is over the row, and the buttons or the well stand inside it: they are not under the field, where a card that is cut would have them. Mended to the new fact (his A1116): the chip
    // of a card that stands is not drawn, so a row that had no other chip is not drawn either and the card ends on the field's top edge; what is under the card is the row where there is one.
    let card = boxes["chat-foot-card"];
    let under = boxes.get("chat-foot-row").copied().unwrap_or_else(|| boxes["chat-field"]);
    // Half a point of slack and no more, in the frame in which the strip comes as in every other: the middle of an empty Thread does not stand on a half point for that one frame
    // (`newroom::pad_for` is given the change of the lift), so a whole point of slack for it is not needed; `new_room_strip_comes` reads that frame.
    assert!(card.1 + card.3 <= under.1 + 0.5, "{when}: the card stands over the row, or over the field where there is no row: {card:?} over {under:?}");
}

#[gpui_kit::test]
fn a_helper_that_asks_with_buttons_has_its_card_open_by_itself_in_the_frame_the_ask_comes_at_every_width(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    cx.update_window(handle, |_, window, cx| {
        let told = listen(&view, cx);
        for width in [720.0, 410.0, 300.0] {
            size_to(window, cx, width);
            say(&told, Vec::new());
            let _ = settled(window, cx, &view);
            assert_eq!(open_card(&view, cx), None, "{width}: no pane, no card");
            say(&told, vec![asking(4, "reviewer", "Run cargo test?", &SHORT)]);
            let boxes = one_frame(window, cx, &view);
            assert_eq!(open_card(&view, cx), Some(AGENTS), "{width}: the card of the agents is open in the frame in which the ask comes, and no press was made");
            the_ask_is_there(&boxes, 4, 3, &format!("{width} wide"));
        }
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_helper_that_asks_in_words_has_its_well_and_its_send_open_by_itself_at_every_width(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    cx.update_window(handle, |_, window, cx| {
        let told = listen(&view, cx);
        for width in [720.0, 410.0, 300.0] {
            size_to(window, cx, width);
            say(&told, Vec::new());
            let _ = settled(window, cx, &view);
            say(&told, vec![asking(5, "scout", "Which folder?", &[])]);
            let boxes = one_frame(window, cx, &view);
            assert_eq!(open_card(&view, cx), Some(AGENTS), "{width}: the card of the agents is open in the frame in which the ask comes");
            the_ask_is_there(&boxes, 5, 0, &format!("{width} wide"));
        }
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_chip_keeps_its_waiting_dot_whether_its_card_is_open_or_shut_and_has_the_dot_of_work_when_the_pane_stops_asking(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    cx.update_window(handle, |_, window, cx| {
        let told = listen(&view, cx);
        size_to(window, cx, 720.0);
        say(&told, vec![asking(4, "reviewer", "Run cargo test?", &SHORT)]);
        let open = settled(window, cx, &view);
        assert_eq!(open_card(&view, cx), Some(AGENTS));
        let waiting = Some(("Agents 1".to_string(), Some(Dot::Waiting)));
        assert_eq!(view.read(cx).agents_chip(cx), waiting, "the pane that asks is the dot of the chip while its card is open");
        // Mended to the new fact (pack_composer_popups_like_cursor_1127): the pill stays in the row while its tray is up (it was not drawn, A1116), and the head of the tray is what a press shuts it by.
        assert!(open.contains_key(AGENTS), "the pill of the tray that is up stays in the row: {:?}", names_with(&open, "chat-foot"));
        click_named(window, cx, "chat-family-pill");
        let shut = settled(window, cx, &view);
        assert_eq!(open_card(&view, cx), None, "a press on the head of the card shuts the card that the ask opened");
        assert_eq!(view.read(cx).agents_chip(cx), waiting, "and while it is shut");
        say(&told, vec![working(4, "reviewer")]);
        let quiet = settled(window, cx, &view);
        // Mended to the new fact (the card is the open state of the tab `Agents N`): the tab has ONE dot at all times, the state of the helper that most wants a look, so a
        // pane that stops asking changes the dot from waiting to the dot of work and the tab keeps its width. It had no dot at all then, and was `7 + S2` points narrower.
        assert_eq!(view.read(cx).agents_chip(cx), Some(("Agents 1".to_string(), Some(Dot::Working))), "the pane at work is the dot of work");
        // The chip is not drawn while the card is open, so its width with the waiting dot is read from the frame in which the card was shut.
        assert!((shut[AGENTS].2 - quiet[AGENTS].2).abs() < 0.6, "the chip is as wide with the dot of work as with the waiting one: {:?} against {:?}", shut[AGENTS], quiet[AGENTS]);
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_card_shut_by_a_press_stays_shut_for_that_ask_across_ten_frames_and_a_press_opens_it_again(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    cx.update_window(handle, |_, window, cx| {
        let told = listen(&view, cx);
        size_to(window, cx, 720.0);
        say(&told, vec![asking(4, "reviewer", "Run cargo test?", &SHORT)]);
        let _ = settled(window, cx, &view);
        assert_eq!(open_card(&view, cx), Some(AGENTS), "the ask opened the card");
        // Mended to the new fact (his A1116): the chip is not drawn while its card is up, and a press on the head of the card shuts it.
        click_named(window, cx, "chat-family-pill");
        assert_eq!(open_card(&view, cx), None, "a press on the head of the card shuts it");
        ten_frames(window, cx, &view);
        let boxes = settled(window, cx, &view);
        assert_eq!(open_card(&view, cx), None, "it stays shut for the same ask, ten frames on");
        assert!(!boxes.contains_key("chat-foot-card") && !names_with(&boxes, "chat-family-").iter().any(|name| name.starts_with("chat-family-choose-")), "no card and no button of it is drawn: {:?}", names_with(&boxes, "chat-"));
        assert!(boxes.contains_key(AGENTS), "the chip is in the row, with its dot");
        click_named(window, cx, AGENTS);
        assert_eq!(open_card(&view, cx), Some(AGENTS), "a press opens it again, as any card");
        the_ask_is_there(&settled(window, cx, &view), 4, 3, "opened by a press");
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_second_ask_opens_the_card_again_and_so_does_the_same_pane_asking_again_after_it_was_answered(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    cx.update_window(handle, |_, window, cx| {
        let told = listen(&view, cx);
        size_to(window, cx, 720.0);
        say(&told, vec![asking(4, "reviewer", "Run cargo test?", &SHORT)]);
        let _ = settled(window, cx, &view);
        // Mended to the new fact (his A1116): the card that is up is shut by a press on its head, as its chip is not drawn.
        click_named(window, cx, "chat-family-pill");
        ten_frames(window, cx, &view);
        assert_eq!(open_card(&view, cx), None, "shut for the first ask");

        // Another pane asks while the first still does: a new ask.
        say(&told, vec![asking(4, "reviewer", "Run cargo test?", &SHORT), asking(5, "scout", "Which folder?", &[])]);
        let second = one_frame(window, cx, &view);
        assert_eq!(open_card(&view, cx), Some(AGENTS), "a second pane asks: the card opens again, in the frame in which it asks");
        assert!(second.contains_key("chat-family-field-5"), "and the second ask is in it: {:?}", names_with(&second, "chat-family-"));
        click_named(window, cx, "chat-family-pill");
        ten_frames(window, cx, &view);
        assert_eq!(open_card(&view, cx), None, "shut for the second ask as well");

        // The first is answered (it works on), and the second goes on asking: nothing new, the card stays shut.
        say(&told, vec![working(4, "reviewer"), asking(5, "scout", "Which folder?", &[])]);
        ten_frames(window, cx, &view);
        assert_eq!(open_card(&view, cx), None, "an ask that ends opens nothing");

        // The first pane asks again, the same words: it is a new ask.
        say(&told, vec![asking(4, "reviewer", "Run cargo test?", &SHORT), asking(5, "scout", "Which folder?", &[])]);
        let again = one_frame(window, cx, &view);
        assert_eq!(open_card(&view, cx), Some(AGENTS), "the same pane asks again, with the same words: the card opens again");
        assert!(again.contains_key("chat-family-choose-4-0"), "and its buttons are in it: {:?}", names_with(&again, "chat-family-"));
    })
    .unwrap();
}

#[gpui_kit::test]
fn escape_shuts_the_card_that_an_ask_opened_and_it_stays_shut(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    cx.update_window(handle, |_, window, cx| {
        let told = listen(&view, cx);
        size_to(window, cx, 410.0);
        say(&told, vec![asking(4, "reviewer", "Run cargo test?", &SHORT)]);
        let _ = settled(window, cx, &view);
        assert_eq!(open_card(&view, cx), Some(AGENTS));
        escape(window, cx, &view);
        assert_eq!(open_card(&view, cx), None, "Escape shuts the card");
        ten_frames(window, cx, &view);
        let boxes = settled(window, cx, &view);
        assert_eq!(open_card(&view, cx), None, "and it stays shut for that ask");
        assert!(!boxes.contains_key("chat-foot-card") && boxes.contains_key(AGENTS), "the chip is in the row and no card is drawn: {:?}", names_with(&boxes, "chat-foot"));
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_press_away_from_the_card_shuts_it_and_it_stays_shut_for_that_ask(cx: &mut TestAppContext) {
    // A Thread that has a row, so that there is a list to press on.
    let said = vec![Event::User { text: "hello".into(), queued: false, files: Vec::new() }, Event::Said { text: "Hi.".into(), fresh: true }];
    let (_guard, handle, _terminal, view) = chat_window(cx, true, said);
    let boxes = cx
        .update_window(handle, |_, window, cx| {
            let told = listen(&view, cx);
            size_to(window, cx, 720.0);
            say(&told, vec![asking(4, "reviewer", "Run cargo test?", &SHORT)]);
            let boxes = settled(window, cx, &view);
            assert_eq!(open_card(&view, cx), Some(AGENTS));
            boxes
        })
        .unwrap();
    // A press on the Thread's own list, away from the card and from the row. The card is shut after the press has done what it was for, so it is read
    // in the next turn of the window.
    let list = boxes["chat-transcript"];
    cx.update_window(handle, |_, window, cx| press_at(window, cx, list.0 + 20.0, list.1 + 12.0)).unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        assert_eq!(open_card(&view, cx), None, "a press away from the card shuts it");
        ten_frames(window, cx, &view);
        assert_eq!(open_card(&view, cx), None, "and it stays shut for that ask");
    })
    .unwrap();
}

#[gpui_kit::test]
fn an_ask_takes_the_place_of_the_card_that_was_open_and_that_card_is_not_brought_back(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, foot_height::busiest_at_work());
    cx.update_window(handle, |_, window, cx| {
        let told = listen(&view, cx);
        size_to(window, cx, 860.0);
        for chip in ["chat-foot-chip-plan", "chat-foot-chip-queue"] {
            let _ = foot_height::frames_with_card(window, cx, &view, chip);
            assert_eq!(open_card(&view, cx), Some(chip), "{chip} is open before the ask");
            say(&told, vec![asking(4, "reviewer", "Run cargo test?", &SHORT)]);
            let boxes = one_frame(window, cx, &view);
            assert_eq!(open_card(&view, cx), Some(AGENTS), "the ask opens its card in the place of {chip}'s");
            assert!(!boxes.contains_key("plan-strip") && !boxes.contains_key("chat-queued-strip"), "one card at a time: {:?}", names_with(&boxes, "chat-"));
            // Mended to the new fact (his A1116): the card of the agents is shut by a press on its head, and not by its chip, which is not drawn while the card is up.
            click_named(window, cx, "chat-family-pill");
            ten_frames(window, cx, &view);
            assert_eq!(open_card(&view, cx), None, "the person shut the ask's card: the card that gave way is not brought back");
            say(&told, Vec::new());
            let _ = settled(window, cx, &view);
        }
    })
    .unwrap();
}

#[gpui_kit::test]
fn an_ask_opens_its_card_where_the_chip_of_the_agents_is_folded_behind_the_chip_that_says_how_many(cx: &mut TestAppContext) {
    // The pill keeps its share of the foot line while it is drawn, which is while the agent waits for its provider (A933a): that is the state in which 360 points have no room for the chip.
    let (_guard, handle, _terminal, view) = chat_window(cx, true, super::pill_goes::with_the_pill(super::edit_and_revert::at_work_with_everything_over_the_card()));
    cx.update_window(handle, |_, window, cx| {
        let told = listen(&view, cx);
        size_to(window, cx, 360.0);
        let narrow = settled(window, cx, &view);
        assert!(narrow.contains_key("chat-foot-chip-more") && !narrow.contains_key(AGENTS), "the chip of the agents is behind `+N` at 360: {:?}", names_with(&narrow, "chat-foot"));
        say(&told, vec![asking(4, "reviewer", "Run cargo test?", &SHORT)]);
        let boxes = one_frame(window, cx, &view);
        assert_eq!(open_card(&view, cx), Some(AGENTS), "the ask is not left in the card of `+N`");
        the_ask_is_there(&boxes, 4, 3, "360 wide, behind `+N`");
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_threads_own_question_wins_the_row_is_not_drawn_and_a_helpers_ask_opens_its_card_when_the_question_is_answered(cx: &mut TestAppContext) {
    let said = vec![
        Event::User { text: "pick".into(), queued: false, files: Vec::new() },
        Event::Working { doing: Some("thinking".into()), secs: 0 },
        Event::Ask {
            id: 1,
            what: AskKind::Question,
            title: "Which login page should we ship?".into(),
            details: vec![],
            offers: vec!["The first".into(), "The second".into()],
            shape: chat::Shape::default(),
        },
    ];
    let (_guard, handle, terminal, view) = chat_window(cx, true, said);
    cx.update_window(handle, |_, window, cx| {
        let told = listen(&view, cx);
        view.update(cx, |view, cx| {
            // No motion: the card of an answered question folds at once and not after a moment of staying lit.
            view.ask.motion = Some(false);
            window.focus(&view.focus, cx);
            view.ask_sync(window, cx);
        });
        size_to(window, cx, 720.0);
        say(&told, vec![asking(4, "reviewer", "Run cargo test?", &SHORT)]);
        let both = settled(window, cx, &view);
        assert!(both.contains_key("chat-ask-1"), "the Thread's own question is up: {:?}", names_with(&both, "chat-"));
        assert!(!both.contains_key("chat-foot-row") && !both.contains_key(AGENTS) && !both.contains_key("chat-foot-card"), "the row is not drawn while the Thread asks: {:?}", names_with(&both, "chat-foot"));
        assert_eq!(open_card(&view, cx), None, "no card of the row is open");
        ten_frames(window, cx, &view);
        assert_eq!(open_card(&view, cx), None, "and none opens while the Thread asks");

        // The question is answered: the helper's ask, which has waited, is new to the row and opens its card.
        terminal.update(cx, |terminal, cx| terminal.hears(&[Event::Answered { id: 1, label: Some("The first".into()), ok: true }], cx));
        view.update(cx, |view, cx| view.ask_sync(window, cx));
        let after = settled(window, cx, &view);
        assert!(!after.contains_key("chat-ask-1"), "the Thread's question is gone: {:?}", names_with(&after, "chat-ask"));
        assert_eq!(open_card(&view, cx), Some(AGENTS), "the helper's ask opens its card when the Thread's own question is gone");
        the_ask_is_there(&after, 4, 3, "after the Thread's question");
    })
    .unwrap();
}
