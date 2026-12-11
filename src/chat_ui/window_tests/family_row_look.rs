//! The row of a helper in the card of the agents has ONE look (his A992b), written once in `agent_row`: how the helper stands is a dot and its word in the ink of that
//! state (`mark::Status::word_colour`, never white), where `Row.word` puts it; `Open` and `Stop` are two pictures of 24 points, quiet (`text_dim`) at rest, with the
//! ground of a sunken thing under the one that the pointer is on and the word they stand for when they are rested on, and `Stop` is the colour of what it does (`danger`)
//! only while the pointer is on it; the head's `Stop all` is quiet the same way. A press on a picture does what the word did and asks nothing more. A real window of
//! GPUI's test context; the window is told the panes by hand and no agent runs. What a picture or a word is drawn in is read from what `agent_row` says it drew
//! (`inks_drawn`), for GPUI keeps the ink that it paints to itself; the ground under a button is read from the quads that the window painted.

use super::composer_and_bar::frames_of;
use super::edit_and_revert::click_named;
use super::family_one_box::{alike, near, painted, same};
use super::foot_ask_opens::{asking, listen, say, size_to, working};
use super::foot_height::frames_with_card;
use super::menus_and_slash::point_at;
use super::report_row::press;
use super::*;
use crate::agent_row;
use crate::chat_ui::code_blocks::{dim, legible};
use crate::design::{self, Tone};
use crate::family::Kin;
use crate::mark::Status;
use crate::rail::Look;
use std::cell::RefCell;
use std::rc::Rc;

const AGENTS: &str = "chat-foot-chip-agents";
const SHORT: [&str; 3] = ["Allow once", "Always allow", "Reject"];

/// A worker that is over and well.
fn done(pane: u32, name: &str) -> Kin {
    Kin { pane, name: name.into(), look: Look::Done, said: Some("Settings page written".into()), offers: None, how: None, mark: None, held: None }
}

/// What the Thread asked of the window when a picture of a row was pressed, in words, in the order it asked.
fn listen_for_presses(cx: &mut TestAppContext, view: &Entity<ChatView>) -> (Rc<RefCell<Vec<String>>>, gpui_kit::Subscription) {
    let heard = Rc::new(RefCell::new(Vec::<String>::new()));
    let log = heard.clone();
    let listening = cx.update(|cx| {
        cx.subscribe(view, move |_, event: &ChatEvent, _| match event {
            ChatEvent::FamilyOpen(pane) => log.borrow_mut().push(format!("open {pane}")),
            ChatEvent::FamilyStop(pane) => log.borrow_mut().push(format!("stop {pane}")),
            _ => {}
        })
    });
    (heard, listening)
}

#[gpui_kit::test]
fn open_and_stop_are_two_pictures_of_24_points_at_the_end_of_the_row_and_no_words(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    cx.update_window(handle, |_, window, cx| {
        let told = listen(&view, cx);
        size_to(window, cx, 900.0);
        say(&told, vec![working(4, "builder"), done(5, "scout")]);
        let boxes = frames_with_card(window, cx, &view, AGENTS);
        let (list, row, open, stop) = (boxes["chat-family-list"], boxes["chat-family-row-4"], boxes["chat-family-open-4"], boxes["chat-family-stop-4"]);
        for (what, at) in [("Open", open), ("Stop", stop)] {
            assert!(near(at.2, 24.0) && near(at.3, 24.0), "{what} is a picture of 24 points and not a word: {at:?}");
            assert!(near(at.1 + at.3 / 2.0, row.1 + row.3 / 2.0), "{what} is on the middle of its row: {at:?} in {row:?}");
        }
        assert!(near(stop.0, open.0 + open.2), "Stop stands against Open: {open:?} then {stop:?}");
        assert!(near(stop.0 + stop.2, list.0 + list.2 - design::card::PAD), "the last picture ends at the padding of the card: {stop:?} in {list:?}");
        // A worker that is over has Open alone, at the same place where the last picture of a row ends.
        let (open_5, row_5) = (boxes["chat-family-open-5"], boxes["chat-family-row-5"]);
        assert!(near(open_5.2, 24.0) && near(open_5.3, 24.0) && !boxes.contains_key("chat-family-stop-5"), "a helper that is over has no Stop: {:?}", names_with(&boxes, "chat-family-"));
        assert!(near(open_5.0 + open_5.2, list.0 + list.2 - design::card::PAD), "and its Open ends at the same place: {open_5:?} in {list:?}");
        assert!(near(open_5.1 + open_5.3 / 2.0, row_5.1 + row_5.3 / 2.0), "on the middle of its row: {open_5:?} in {row_5:?}");
        // The two are drawn by the one recipe of the row (`agent_row::action_button`): Open is quiet in every state, Stop takes the ink of what it does only while it is pointed at.
        let (theme, inks) = (view.read(cx).theme, agent_row::inks_drawn());
        assert_eq!(inks.get("chat-family-open-4").copied(), Some((theme.text_dim, None)), "Open is quiet at rest and while it is pointed at");
        assert_eq!(inks.get("chat-family-stop-4").copied(), Some((theme.text_dim, Some(legible(theme.danger, theme)))), "Stop is quiet at rest and danger while it is pointed at");
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_button_that_the_pointer_is_on_has_the_ground_of_a_sunken_thing_and_the_other_has_none(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    // Mended to the new fact: where motion is wanted the ground comes up with the pointer by a fade (`controls::hover_fade`), and the frame right after the pointer arrives draws it at no strength;
    // the plain ground that is read here is the one of a window with motion off, which the fade ends on.
    super::effort_card::without_motion(cx, |cx| {
    cx.update_window(handle, |_, window, cx| {
        let told = listen(&view, cx);
        size_to(window, cx, 900.0);
        say(&told, vec![working(4, "builder")]);
        let boxes = frames_with_card(window, cx, &view, AGENTS);
        let theme = view.read(cx).theme;
        let (open, stop) = (boxes["chat-family-open-4"], boxes["chat-family-stop-4"]);
        let ground = |window: &Window, at: (f32, f32, f32, f32)| painted(window).into_iter().find(|quad| same(quad.at, at) && quad.fill.is_some()).and_then(|quad| quad.fill);
        assert!(ground(window, open).is_none() && ground(window, stop).is_none(), "at rest no button has a ground of its own");
        let sunken = design::hover(&theme, Tone::Sunken).to_rgb();
        point_at(window, cx, "chat-family-open-4");
        window.render_frame(cx);
        assert!(ground(window, open).is_some_and(|fill| alike(fill, sunken)), "the pointer is on Open and it has the ground of a sunken thing: {:?}", ground(window, open));
        assert!(ground(window, stop).is_none(), "Stop has none");
        point_at(window, cx, "chat-family-stop-4");
        window.render_frame(cx);
        assert!(ground(window, stop).is_some_and(|fill| alike(fill, sunken)), "the pointer is on Stop and it has the same ground: {:?}", ground(window, stop));
        assert!(ground(window, open).is_none(), "and Open is bare again");
    })
    .unwrap();
    });
}

#[gpui_kit::test]
fn how_a_helper_stands_is_a_dot_and_its_word_in_the_ink_of_that_state_where_the_word_stands(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    cx.update_window(handle, |_, window, cx| {
        let told = listen(&view, cx);
        size_to(window, cx, 900.0);
        say(&told, vec![working(4, "builder"), done(5, "scout"), asking(6, "reviewer", "Run cargo test?", &SHORT)]);
        let boxes = frames_with_card(window, cx, &view, AGENTS);
        let theme = view.read(cx).theme;
        let inks = agent_row::inks_drawn();
        // Each: the pane, how it stands, and what its mark would say (a helper that is over and seen has none, and says `done` all the same).
        for (pane, status) in [(4u32, Status::Working), (5, Status::Unseen), (6, Status::Needs)] {
            let word = format!("chat-family-word-{pane}");
            let (word_ink, dot_ink) = (inks.get(&word).copied(), inks.get(&format!("{word}-dot")).copied());
            assert_eq!(word_ink, Some((status.word_colour(theme), None)), "the word of the helper {pane} is in the ink of its state, which is read as words and is no dot");
            assert_eq!(dot_ink, Some((status.colour(theme), None)), "the dot of the helper {pane} is the colour of its state");
            assert_ne!(word_ink.map(|(ink, _)| ink), Some(theme.text), "never in the white of the text");
            // The dot is drawn: a round quad of 6 points at the word's left, in the colour of the state, on the line of the word.
            let (word_at, row) = (boxes[&word], boxes[&format!("chat-family-row-{pane}")]);
            let dots: Vec<_> = painted(window)
                .into_iter()
                .filter(|quad| near(quad.at.2, 6.0) && near(quad.at.3, 6.0) && quad.at.0 < word_at.0 && word_at.0 - (quad.at.0 + quad.at.2) < 8.0 && quad.at.1 >= row.1 - 0.5)
                .filter(|quad| quad.fill.is_some_and(|fill| alike(fill, status.colour(theme).to_rgb())))
                .collect();
            assert_eq!(dots.len(), 1, "one dot of the colour of the state stands before the word of the helper {pane}: {:?} before {word_at:?}", dots.iter().map(|dot| dot.at).collect::<Vec<_>>());
        }
        // The word stands where the row puts it, before the buttons, and the dot before the word: nothing else is between the name and the buttons.
        let (word, open) = (boxes["chat-family-word-4"], boxes["chat-family-open-4"]);
        assert!(word.0 + word.2 <= open.0 + 0.5, "the word is before Open: {word:?} then {open:?}");
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_press_on_a_picture_asks_for_the_pane_of_its_row_and_nothing_more(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    let (heard, _listening) = listen_for_presses(cx, &view);
    cx.update_window(handle, |_, window, cx| {
        let told = listen(&view, cx);
        size_to(window, cx, 900.0);
        say(&told, vec![working(4, "builder"), working(6, "fixer")]);
        let boxes = frames_with_card(window, cx, &view, AGENTS);
        assert!(boxes.contains_key("chat-family-stop-6") && boxes.contains_key("chat-family-open-4"), "the pictures are there: {:?}", names_with(&boxes, "chat-family-"));
    })
    .unwrap();
    // Stop of the second row stops the second pane at once, with no question first; Open of each opens its own.
    press(cx, handle, "chat-family-stop-6");
    press(cx, handle, "chat-family-open-4");
    press(cx, handle, "chat-family-open-6");
    assert_eq!(*heard.borrow(), ["stop 6", "open 4", "open 6"], "each press reaches the pane of its own row");
    cx.update_window(handle, |_, window, cx| {
        let boxes = frames_of(window, cx);
        assert!(boxes.contains_key("chat-family-list"), "a press on a picture is not a press on the head: the list stays open");
    })
    .unwrap();
}

#[gpui_kit::test]
fn stop_all_in_the_head_is_quiet_at_rest_and_danger_only_while_pointed_at_and_so_is_its_confirm(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    cx.update_window(handle, |_, window, cx| {
        let told = listen(&view, cx);
        size_to(window, cx, 900.0);
        say(&told, vec![working(4, "builder"), working(6, "fixer")]);
        let boxes = frames_with_card(window, cx, &view, AGENTS);
        assert!(boxes.contains_key("chat-family-stop-all"), "two live helpers have Stop all: {:?}", names_with(&boxes, "chat-family-"));
        let theme = view.read(cx).theme;
        let quiet = (dim(theme), Some(legible(theme.danger, theme)));
        assert_eq!(agent_row::inks_drawn().get("chat-family-stop-all").copied(), Some(quiet), "Stop all is the dim ink at rest and danger while the pointer is on it");
        // The first press asks (`Confirm` in its place) and sends nothing yet; the word is the same quiet one.
        click_named(window, cx, "chat-family-stop-all");
        let after = frames_of(window, cx);
        assert!(after.contains_key("chat-family-stop-confirm") && !after.contains_key("chat-family-stop-all"), "{:?}", names_with(&after, "chat-family-"));
        assert_eq!(agent_row::inks_drawn().get("chat-family-stop-confirm").copied(), Some(quiet), "Confirm is quiet at rest too");
    })
    .unwrap();
}
