//! A comment on an element of a live visual (`visual::comment`). The web view is the system's and a test cannot click in it, so the stand-in of `visual_html_live` keeps what the card asks of the
//! view (the pick script, the picture of a part of the page) and says what a test makes it say; these tests read that the pill points at the page, that an element that the page says was clicked
//! goes to the draft as a chip with the picture of its part of the page in the words where the caret was, that nothing is sent, and that a pick that is stale, strange or doubled adds nothing. The
//! picture is asked for only after the page says that it hid the fields that could hold a secret: a page that says it could not gets none, and a picture that comes before the word is let go of.

use super::super::edit_and_revert::click_named;
use super::super::format_keys::say;
use super::*;
use crate::browser::native::pick as picker;
use crate::inline_media;
use serde_json::json;

// A pick that is cut short while the fields are asked about or the picture is awaited: Escape, a page that goes silent or ends, a pick that is stopped and begun again, a card that is resized or leaves.
mod interrupted;
// A pick whose page is laid out again between the click and the picture: the part that the click found the element in is of something else then, and no picture is made of it.
mod reflowed;

const PNG: [u8; 6] = [0x89, b'P', b'N', b'G', 1, 2];

fn pill_of(id: usize) -> String {
    format!("chat-visual-comment-{id}")
}

/// The word that a pick script was given, read from the script as the page would.
fn nonce_of(script: &str) -> String {
    let after = script.split("\"nonce\":\"").nth(1).unwrap_or_else(|| panic!("a pick script names its session"));
    after.split('"').next().unwrap().to_string()
}

/// What the pick script says when a button is clicked, as `browser::native::pick` says it: the element, its box (10, 20, 200 by 40 in a view of 800 by 200), and what is read of it.
fn click_message(nonce: &str, shift: bool) -> String {
    let button = json!({
        "nodeType": 1, "nodeName": "BUTTON", "localName": "button", "attributes": ["id", "buy", "class", "primary"], "childNodeCount": 1,
        "children": [{"nodeType": 3, "nodeName": "#text", "nodeValue": "Buy now"}]
    });
    json!({
        "k": "pick", "nonce": nonce, "x": 40, "y": 60, "shift": shift, "vw": 800, "vh": 200,
        "node": button, "quad": [10, 20, 210, 20, 210, 60, 10, 60], "role": "button", "name": "Buy now",
        "reading": {"chain": [["body", "", ""], ["html", "", ""]], "editable": false, "selector": "#buy", "radius": 6, "styles": []}
    })
    .to_string()
}

/// What the page says after the mask, as `browser::native::pick::shot_verdict` says it: whether it hid what must not be in the picture.
fn masked_message(nonce: &str, hidden: bool) -> String {
    json!({"k": "masked", "nonce": nonce, "ok": hidden}).to_string()
}

/// The last two scripts that the page's view was given.
fn last_two(stub: &seam::Stub) -> (String, String) {
    let scripts = stub.scripts.borrow();
    let n = scripts.len();
    (scripts[n - 2].1.clone(), scripts[n - 1].1.clone())
}

fn press(cx: &mut TestAppContext, handle: AnyWindowHandle, name: &str) {
    cx.update_window(handle, |_, window, cx| click_named(window, cx, name)).unwrap();
}

/// A window with one live card, its first page frame done, and the field holding `words` with the caret at `caret`.
fn card_and_field(cx: &mut TestAppContext, words: &str, caret: usize) -> (WindowGuard, AnyWindowHandle, Entity<ChatView>, Rc<seam::Stub>, seam::Standing, inline::Key, usize) {
    let (guard, handle, view, stub, standing) = start(cx, 1);
    let boxes = two_frames(cx, handle, &view);
    let id = whole(&boxes, "chat-visual-").expect("the card");
    let key = stub.opened.borrow()[0];
    cx.update_window(handle, |_, window, cx| say(&view, words, caret..caret, window, cx)).unwrap();
    (guard, handle, view, stub, standing, key, id)
}

fn annotations(cx: &mut TestAppContext, view: &Entity<ChatView>) -> Vec<u32> {
    cx.update(|cx| view.read(cx).annotation_numbers())
}

fn pictures_in_words(cx: &mut TestAppContext, view: &Entity<ChatView>) -> usize {
    cx.update(|cx| view.read(cx).placed_chips(cx).len())
}

fn words_of(cx: &mut TestAppContext, view: &Entity<ChatView>) -> String {
    cx.update(|cx| view.read(cx).draft(cx))
}

/// The lines of the Thread that say what did not happen.
fn notes_of(cx: &mut TestAppContext, view: &Entity<ChatView>) -> Vec<String> {
    cx.update(|cx| {
        let items = &view.read(cx).terminal.read(cx).chat().expect("a conversation").items;
        items.iter().filter_map(|item| if let Item::Note { text, .. } = item { Some(text.clone()) } else { None }).collect()
    })
}

#[gpui_kit::test]
fn the_pill_of_a_live_card_points_at_the_page_and_a_second_press_stops_it(cx: &mut TestAppContext) {
    let (_guard, handle, view, stub, _standing, key, id) = card_and_field(cx, "Make it bigger.", 15);
    let boxes = frame(cx, handle, &view);
    assert!(boxes.contains_key(&pill_of(id)), "the head of a live card has the pill: {:?}", named_like(&boxes, "chat-visual"));
    assert!(stub.scripts.borrow().is_empty() && !inline::picking(key));
    press(cx, handle, &pill_of(id));
    {
        let scripts = stub.scripts.borrow();
        assert_eq!(scripts.len(), 1, "the pick script went into the page's view: {scripts:?}");
        assert_eq!(scripts[0].0, key);
        assert!(scripts[0].1.contains("__cursioPickState") && scripts[0].1.contains("cursioPick"), "it is the Browser's pick");
    }
    assert!(inline::picking(key), "the pick is on");
    press(cx, handle, &pill_of(id));
    assert!(!inline::picking(key), "a second press ends it");
    let scripts = stub.scripts.borrow();
    assert_eq!(scripts.len(), 2, "and the page is told to stop pointing");
    assert_eq!(scripts[1].1, crate::browser::native::pick::STOP);
    assert_eq!(words_of(cx, &view), "Make it bigger.", "the words are as they were");
    assert!(said_so().is_empty(), "nothing was sent");
}

#[gpui_kit::test]
fn an_element_that_was_clicked_is_a_chip_and_its_picture_is_asked_for_and_stands_in_the_words_where_the_caret_was(cx: &mut TestAppContext) {
    forget_told();
    let (_guard, handle, view, stub, _standing, key, id) = card_and_field(cx, "Make this bigger. Then the rest.", 17);
    press(cx, handle, &pill_of(id));
    let nonce = nonce_of(&stub.scripts.borrow()[0].1);
    hear(cx, handle, &stub, key, Said::Picked(click_message(&nonce, false)));
    assert_eq!(annotations(cx, &view), [1], "the element is a chip of the draft, as one picked in the Browser is");
    {
        let (mask, verdict) = last_two(&stub);
        assert_eq!(mask, picker::SHOT_MASK, "the fields that could hold a secret are hidden for the picture first");
        assert!(verdict.contains("__cursioShotMask") && verdict.contains(&nonce), "and the page is asked whether it did: {verdict}");
    }
    // Mended to the new order: the picture used to be asked for at the click, together with the mask, and a page that was too big to look through was in it with its secrets. It is asked for
    // now when the page says that it hid its fields, and for no page that cannot say so.
    assert!(stub.shots.borrow().is_empty(), "no picture is asked for until the page says that it did");
    hear(cx, handle, &stub, key, Said::Picked(masked_message(&nonce, true)));
    assert_eq!(*stub.shots.borrow(), [(key, [10.0, 20.0, 200.0, 40.0])], "the picture of the part of the page that the element covers is asked for, once");
    assert_eq!(pictures_in_words(cx, &view), 0, "the picture is not here yet");
    hear(cx, handle, &stub, key, Said::Shot(Some(PNG.to_vec())));
    assert_eq!(pictures_in_words(cx, &view), 1, "the picture stands in the words");
    let words = words_of(cx, &view);
    assert!(words.starts_with(&format!("Make this bigger.{}", inline_media::CHIP_WORDS)), "where the caret was: {words:?}");
    assert!(words.ends_with(" Then the rest."), "and the rest of the words is as it was: {words:?}");
    assert!(!inline::picking(key), "a click without Shift ends the pick");
    let scripts = stub.scripts.borrow();
    assert!(scripts.iter().any(|(_, source)| source.contains("__cursioShotMask") && source.contains("hit[i][0]")), "what was hidden is given back: {scripts:?}");
    drop(scripts);
    assert!(said_so().is_empty(), "nothing was sent: the comment is the person's to write and Return is theirs");
}

#[gpui_kit::test]
fn a_message_of_another_pick_or_when_no_pick_is_on_adds_nothing(cx: &mut TestAppContext) {
    let (_guard, handle, view, stub, _standing, key, id) = card_and_field(cx, "Words.", 6);
    // No pick is on: the page says it was clicked, and nothing happens.
    hear(cx, handle, &stub, key, Said::Picked(click_message("cv-0000", false)));
    assert!(annotations(cx, &view).is_empty() && stub.shots.borrow().is_empty());
    press(cx, handle, &pill_of(id));
    // The word of another session is no message of this one; text that is no message is none; a message that is too big is let go of.
    hear(cx, handle, &stub, key, Said::Picked(click_message("cv-0000", false)));
    hear(cx, handle, &stub, key, Said::Picked("not json".to_string()));
    hear(cx, handle, &stub, key, Said::Picked(format!("{{\"k\":\"pick\",\"pad\":\"{}\"}}", "x".repeat(200 * 1024))));
    assert!(annotations(cx, &view).is_empty() && stub.shots.borrow().is_empty(), "none of them is an element");
    // A page's word that it hid its fields, when no picture was asked for, is nothing, and no picture comes of it.
    let nonce = nonce_of(&stub.scripts.borrow()[0].1);
    hear(cx, handle, &stub, key, Said::Picked(masked_message(&nonce, true)));
    assert!(stub.shots.borrow().is_empty() && annotations(cx, &view).is_empty(), "nothing was waiting for it");
    assert!(inline::picking(key), "and the pick is still on, for the person's own click");
}

#[gpui_kit::test]
fn a_second_click_while_the_picture_is_awaited_is_let_go_of_and_shift_keeps_the_pick_on(cx: &mut TestAppContext) {
    let (_guard, handle, view, stub, _standing, key, id) = card_and_field(cx, "Look.", 5);
    press(cx, handle, &pill_of(id));
    let nonce = nonce_of(&stub.scripts.borrow()[0].1);
    hear(cx, handle, &stub, key, Said::Picked(click_message(&nonce, true)));
    // A click while the page is asked whether it hid its fields is let go of too.
    hear(cx, handle, &stub, key, Said::Picked(click_message(&nonce, true)));
    hear(cx, handle, &stub, key, Said::Picked(masked_message(&nonce, true)));
    hear(cx, handle, &stub, key, Said::Picked(click_message(&nonce, true)));
    assert_eq!(annotations(cx, &view), [1], "one pick is one chip and one picture");
    // Mended to the new order: the one picture is asked for after the page's word, and not at the first click.
    assert_eq!(stub.shots.borrow().len(), 1);
    hear(cx, handle, &stub, key, Said::Shot(Some(PNG.to_vec())));
    assert!(inline::picking(key), "Shift is held: the page is still pointed at");
    assert_eq!(pictures_in_words(cx, &view), 1);
    hear(cx, handle, &stub, key, Said::Picked(click_message(&nonce, false)));
    assert_eq!(annotations(cx, &view), [1, 2], "and the next click is a chip of its own");
    hear(cx, handle, &stub, key, Said::Picked(masked_message(&nonce, true)));
    assert_eq!(stub.shots.borrow().len(), 2);
}

#[gpui_kit::test]
fn a_picture_that_could_not_be_made_leaves_the_chip_and_says_so_and_gives_back_what_was_hidden(cx: &mut TestAppContext) {
    let (_guard, handle, view, stub, _standing, key, id) = card_and_field(cx, "Look.", 5);
    press(cx, handle, &pill_of(id));
    let nonce = nonce_of(&stub.scripts.borrow()[0].1);
    hear(cx, handle, &stub, key, Said::Picked(click_message(&nonce, false)));
    hear(cx, handle, &stub, key, Said::Picked(masked_message(&nonce, true)));
    hear(cx, handle, &stub, key, Said::Shot(None));
    assert_eq!(annotations(cx, &view), [1], "the element is still a chip: it can be commented on without its picture");
    assert_eq!(pictures_in_words(cx, &view), 0);
    assert!(!inline::picking(key));
    assert!(stub.scripts.borrow().iter().any(|(_, source)| source.contains("hit[i][0]")), "the fields are shown again");
    assert_eq!(notes_of(cx, &view).len(), 1, "the Thread says that there is no picture: {:?}", notes_of(cx, &view));
}

#[gpui_kit::test]
fn a_card_that_leaves_the_screen_ends_the_pick_and_a_picture_that_comes_after_is_let_go_of(cx: &mut TestAppContext) {
    let (_guard, handle, view, stub, _standing, key, id) = card_and_field(cx, "Look.", 5);
    press(cx, handle, &pill_of(id));
    let nonce = nonce_of(&stub.scripts.borrow()[0].1);
    hear(cx, handle, &stub, key, Said::Picked(click_message(&nonce, false)));
    // The card shows its source before the picture comes: its page is not on the screen, and the pick is over.
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.show_visual(id, true, cx))).unwrap();
    frame(cx, handle, &view);
    frame(cx, handle, &view);
    assert!(!inline::picking(key), "no page, no pick");
    let (unmask, stop) = last_two(&stub);
    assert_eq!(stop, picker::STOP, "the page is told to stop pointing");
    assert_eq!(unmask, picker::SHOT_UNMASK, "and its fields, hidden for a picture that did not come, are shown again when the card shows it");
    hear(cx, handle, &stub, key, Said::Shot(Some(PNG.to_vec())));
    assert_eq!(pictures_in_words(cx, &view), 0, "a picture of a page that is gone is not kept");
    // The page's word that it hid its fields comes late, and asks for nothing.
    let nonce = nonce_of(&stub.scripts.borrow()[0].1);
    hear(cx, handle, &stub, key, Said::Picked(masked_message(&nonce, true)));
    assert!(stub.shots.borrow().is_empty(), "no picture is asked of a page that is not pointed at any more");
    assert_eq!(annotations(cx, &view), [1], "what was picked while the page was there stays");
}

#[gpui_kit::test]
fn a_page_that_could_not_say_it_hid_its_fields_gets_no_picture_and_has_them_given_back(cx: &mut TestAppContext) {
    let (_guard, handle, view, stub, _standing, key, id) = card_and_field(cx, "Look.", 5);
    press(cx, handle, &pill_of(id));
    let nonce = nonce_of(&stub.scripts.borrow()[0].1);
    hear(cx, handle, &stub, key, Said::Picked(click_message(&nonce, false)));
    hear(cx, handle, &stub, key, Said::Picked(masked_message(&nonce, false)));
    assert!(stub.shots.borrow().is_empty(), "no picture is asked of a page that could not hide what it should");
    let (unmask, stop) = last_two(&stub);
    assert_eq!((unmask.as_str(), stop.as_str()), (picker::SHOT_UNMASK, picker::STOP), "what was hidden is given back, and a click without Shift ends the pick");
    assert!(!inline::picking(key));
    assert_eq!(annotations(cx, &view), [1], "the element is still a chip: it can be commented on without its picture");
    assert_eq!(pictures_in_words(cx, &view), 0);
    assert_eq!(notes_of(cx, &view).len(), 1, "and the Thread says that there is no picture: {:?}", notes_of(cx, &view));
    // A picture that comes anyway is none of a pick that is over.
    hear(cx, handle, &stub, key, Said::Shot(Some(PNG.to_vec())));
    assert_eq!(pictures_in_words(cx, &view), 0, "a picture of a page that could not be made safe is not kept");
}

#[gpui_kit::test]
fn a_no_with_shift_held_gives_the_fields_back_and_leaves_the_page_pointed_at_for_the_next_click(cx: &mut TestAppContext) {
    let (_guard, handle, view, stub, _standing, key, id) = card_and_field(cx, "Look.", 5);
    press(cx, handle, &pill_of(id));
    let nonce = nonce_of(&stub.scripts.borrow()[0].1);
    hear(cx, handle, &stub, key, Said::Picked(click_message(&nonce, true)));
    hear(cx, handle, &stub, key, Said::Picked(masked_message(&nonce, false)));
    assert!(stub.shots.borrow().is_empty());
    assert_eq!(stub.scripts.borrow().last().unwrap().1, picker::SHOT_UNMASK, "what was hidden is given back");
    assert!(inline::picking(key), "Shift is held: the page is still pointed at");
    hear(cx, handle, &stub, key, Said::Picked(click_message(&nonce, true)));
    assert_eq!(annotations(cx, &view), [1, 2], "and the next click is a chip of its own, with the fields hidden again for it");
    assert_eq!(last_two(&stub).0, picker::SHOT_MASK);
    hear(cx, handle, &stub, key, Said::Picked(masked_message(&nonce, true)));
    assert_eq!(stub.shots.borrow().len(), 1, "and its picture is asked for when the page says that it did");
}

#[gpui_kit::test]
fn a_picture_that_comes_before_the_page_said_it_hid_its_fields_is_let_go_of(cx: &mut TestAppContext) {
    let (_guard, handle, view, stub, _standing, key, id) = card_and_field(cx, "Look.", 5);
    press(cx, handle, &pill_of(id));
    let nonce = nonce_of(&stub.scripts.borrow()[0].1);
    hear(cx, handle, &stub, key, Said::Picked(click_message(&nonce, false)));
    hear(cx, handle, &stub, key, Said::Shot(Some(PNG.to_vec())));
    assert_eq!(pictures_in_words(cx, &view), 0, "no picture was asked for yet: one that comes is not of this pick");
    assert!(inline::picking(key), "and the pick waits for the page's word");
    // The word of another pick is not this one's.
    hear(cx, handle, &stub, key, Said::Picked(masked_message("cv-0000", true)));
    assert!(stub.shots.borrow().is_empty(), "another pick's word asks for nothing");
    hear(cx, handle, &stub, key, Said::Picked(masked_message(&nonce, true)));
    assert_eq!(stub.shots.borrow().len(), 1);
    hear(cx, handle, &stub, key, Said::Shot(Some(PNG.to_vec())));
    assert_eq!(pictures_in_words(cx, &view), 1, "the picture that was asked for after the word is kept");
}

#[gpui_kit::test]
fn a_pick_that_is_ended_while_the_fields_are_hidden_gives_them_back(cx: &mut TestAppContext) {
    let (_guard, handle, view, stub, _standing, key, id) = card_and_field(cx, "Look.", 5);
    press(cx, handle, &pill_of(id));
    let nonce = nonce_of(&stub.scripts.borrow()[0].1);
    hear(cx, handle, &stub, key, Said::Picked(click_message(&nonce, true)));
    press(cx, handle, &pill_of(id));
    assert!(!inline::picking(key), "a second press ends the pick, whatever is awaited");
    let (unmask, stop) = last_two(&stub);
    assert_eq!((unmask.as_str(), stop.as_str()), (picker::SHOT_UNMASK, picker::STOP), "the page is given its fields back before it is told to stop pointing");
    hear(cx, handle, &stub, key, Said::Picked(masked_message(&nonce, true)));
    assert!(stub.shots.borrow().is_empty() && pictures_in_words(cx, &view) == 0, "a word that comes after the pick is over asks for nothing");
}

#[gpui_kit::test]
fn a_page_that_stopped_has_no_pick_to_begin_and_its_pill_is_for_an_image(cx: &mut TestAppContext) {
    let (_guard, handle, view, stub, _standing, key, id) = card_and_field(cx, "Look.", 5);
    press(cx, handle, &pill_of(id));
    assert!(inline::picking(key));
    let number = window_number(cx, handle);
    let late = Instant::now() + Duration::from_secs(60);
    cx.update_window(handle, |_, _, cx| inline::tick(number, late, cx)).unwrap();
    assert_eq!(*stub.closed.borrow(), vec![key], "the page stopped answering and its view was let go of");
    assert!(!inline::picking(key), "and the pick went with it");
    frame(cx, handle, &view);
    // The card shows its source now: its pill is there still, and it is for a part of an image, since there is no page to point at.
    let boxes = frame(cx, handle, &view);
    assert!(boxes.contains_key(&pill_of(id)), "the pill is still there: {:?}", named_like(&boxes, "chat-visual"));
    hear(cx, handle, &stub, key, Said::Picked("{}".to_string()));
    assert!(annotations(cx, &view).is_empty(), "and nothing that a stopped page says is read");
}
