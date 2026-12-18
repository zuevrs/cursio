//! A visual that is drawn live (`visual::inline`): the card draws a place as tall as the page says it is, and the web view is the window's to lay over that place. The web view is
//! the system's, which a test cannot make, so a stand-in takes its place here (`seam::Stub`): it keeps what it was asked and says what a test makes it say, and these tests read
//! that the card asks for the right things, puts the view where it drew the place, grows with what the page says, shows what was refused, and cuts what stops answering.

use super::*;
use crate::chat::How;
use crate::chat_ui::visual::html::{Event as Said, Stop, Why};
use crate::chat_ui::visual::inline::{self, seam};
use std::collections::BTreeMap;
use std::rc::Rc;
use std::time::{Duration, Instant};

// A comment on an element of the page: the pill, the element that is clicked, its picture, and a pick that is stale.
mod comment;

type Boxes = BTreeMap<String, (f32, f32, f32, f32)>;

/// An answer with `pages` pages of HTML in it, each a visual of its own (the sources differ, so each is a visual of its own to the window).
fn thread(pages: usize) -> Vec<Event> {
    let blocks: String = (0..pages).map(|n| format!("Page {n}:\n\n```visual\n<p>Page number {n}</p>\n```\n\n")).collect();
    vec![
        Event::User { text: "draw them".into(), queued: false, files: Vec::new() },
        Event::Said { text: format!("Here they are:\n\n{blocks}That is all of it."), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
    ]
}

/// A window with the switch on and the stand-in in place of the web view, tall enough that a few cards are in it at once.
fn start(cx: &mut TestAppContext, pages: usize) -> (WindowGuard, AnyWindowHandle, Entity<ChatView>, Rc<seam::Stub>, seam::Standing) {
    start_with(cx, pages, None)
}

/// The same, with a stand-in that refuses to make the first view and says `refuse` as its reason: the switch is what makes the cards ask, and the window draws them (and the
/// views are made after those frames) before `start` returns, so the stand-in has to be told before the switch is turned on.
fn start_with(cx: &mut TestAppContext, pages: usize, refuse: Option<&str>) -> (WindowGuard, AnyWindowHandle, Entity<ChatView>, Rc<seam::Stub>, seam::Standing) {
    let stub = Rc::new(seam::Stub::default());
    *stub.refuse_open.borrow_mut() = refuse.map(str::to_string);
    let standing = seam::install(stub.clone());
    let (guard, handle, _terminal, view) = chat_window(cx, true, thread(pages));
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(1400.0)));
        window.bounds_changed(cx);
        view.update(cx, |view, cx| view.set_draws_visuals(true, cx));
    })
    .unwrap();
    (guard, handle, view, stub, standing)
}

/// One frame with only what it draws named, then what the window's last child does at the end of each frame (`inline::settle`), and the boxes. What was asked in the frame
/// (a view to be made) is done when the call ends, as the window does it after a frame.
fn frame(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>) -> Boxes {
    cx.update_window(handle, |_, window, cx| {
        crate::probe::forget();
        view.update(cx, |_, cx| cx.notify());
        window.render_frame(cx);
        inline::settle(window);
        boxes_drawn()
    })
    .unwrap()
}

fn window_number(cx: &mut TestAppContext, handle: AnyWindowHandle) -> u64 {
    cx.update_window(handle, |_, window, _| window.window_handle().window_id().as_u64()).unwrap()
}

/// What the views said is read, as the window does when they wake it.
fn hear(cx: &mut TestAppContext, handle: AnyWindowHandle, stub: &seam::Stub, key: inline::Key, said: Said) {
    stub.said.borrow_mut().push((key, said));
    let number = window_number(cx, handle);
    cx.update_window(handle, |_, _, cx| inline::pump(number, cx)).unwrap();
}

/// The number that a block's probe name ends in (`chat-visual-3`), and not a part of the card (`chat-visual-copy-3`).
fn whole(boxes: &Boxes, prefix: &str) -> Option<usize> {
    boxes.keys().find_map(|name| name.strip_prefix(prefix)?.parse().ok())
}

fn named_like(boxes: &Boxes, prefix: &str) -> Vec<String> {
    boxes.keys().filter(|name| name.starts_with(prefix)).cloned().collect()
}

/// Two frames after the window is made: the first asks for the view (made when it ends), the second puts it.
fn two_frames(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>) -> Boxes {
    frame(cx, handle, view);
    frame(cx, handle, view)
}

#[gpui_kit::test]
fn a_visual_is_given_a_view_after_the_frame_and_it_is_put_where_the_card_drew_its_place(cx: &mut TestAppContext) {
    let (_guard, handle, view, stub, _standing) = start(cx, 1);
    let first = frame(cx, handle, &view);
    let id = whole(&first, "chat-visual-").unwrap_or_else(|| panic!("the block is the card of a visual: {:?}", named_like(&first, "chat-")));
    assert!(first.contains_key(&format!("chat-visual-page-{id}")), "the card draws the place of the page: {:?}", named_like(&first, "chat-visual"));
    assert_eq!(stub.opened.borrow().len(), 1, "one view was asked for, and made after the frame that drew the card's place");
    let second = frame(cx, handle, &view);
    let key = stub.opened.borrow()[0];
    assert_eq!(key.card, id, "the view is the card's");
    let (body, visible) = stub.placed.borrow()[&key];
    let place = second[&format!("chat-visual-page-{id}")];
    let near = |a: f32, b: f32| (a - b).abs() < 1.0;
    assert!(
        near(f32::from(body.origin.x), place.0) && near(f32::from(body.origin.y), place.1) && near(f32::from(body.size.width), place.2) && near(f32::from(body.size.height), place.3),
        "the view is put where the card drew its place: {body:?} against {place:?}"
    );
    assert_eq!(place.3, 200.0, "it is 200 points tall until the page says how tall it is");
    assert!(
        near(f32::from(visible.origin.x), f32::from(body.origin.x))
            && near(f32::from(visible.origin.y), f32::from(body.origin.y))
            && near(f32::from(visible.size.width), f32::from(body.size.width))
            && near(f32::from(visible.size.height), f32::from(body.size.height)),
        "none of it is cut off by the edge of the list: {visible:?} of {body:?}"
    );
    assert_eq!(stub.opened.borrow().len(), 1, "and no second view is made for the same card");
    assert!(stub.settled.get() >= 2, "the window's last child settles the views at the end of each frame");
}

#[gpui_kit::test]
fn the_card_is_as_tall_as_the_page_says_it_is_up_to_the_most_and_not_less_than_the_least(cx: &mut TestAppContext) {
    let (_guard, handle, view, stub, _standing) = start(cx, 1);
    let boxes = two_frames(cx, handle, &view);
    let id = whole(&boxes, "chat-visual-").expect("the card");
    let key = stub.opened.borrow()[0];
    let card_before = boxes[&format!("chat-visual-{id}")].3;
    hear(cx, handle, &stub, key, Said::Beat { height: 300.0, refused: 0, last: None });
    let tall = frame(cx, handle, &view);
    assert_eq!(tall[&format!("chat-visual-page-{id}")].3, 300.0, "the place is as tall as the page said");
    assert!((tall[&format!("chat-visual-{id}")].3 - card_before - 100.0).abs() < 1.0, "and the card, which is measured again, is 100 points taller: {card_before} then {:?}", tall[&format!("chat-visual-{id}")]);
    hear(cx, handle, &stub, key, Said::Beat { height: 9000.0, refused: 0, last: None });
    assert_eq!(frame(cx, handle, &view)[&format!("chat-visual-page-{id}")].3, 640.0, "a page that says it is taller than the most is cut at the most");
    hear(cx, handle, &stub, key, Said::Beat { height: 10.0, refused: 0, last: None });
    assert_eq!(frame(cx, handle, &view)[&format!("chat-visual-page-{id}")].3, 48.0, "and one that says it is shorter than the least has the least");
}

#[gpui_kit::test]
fn what_was_refused_is_said_in_a_line_under_the_page_and_the_first_refusal_makes_the_card_taller_by_it(cx: &mut TestAppContext) {
    let (_guard, handle, view, stub, _standing) = start(cx, 1);
    let boxes = two_frames(cx, handle, &view);
    let id = whole(&boxes, "chat-visual-").expect("the card");
    let key = stub.opened.borrow()[0];
    assert!(!boxes.contains_key(&format!("chat-visual-refused-{id}")), "nothing was refused, so nothing is said: {:?}", named_like(&boxes, "chat-visual"));
    let before = boxes[&format!("chat-visual-{id}")].3;
    hear(cx, handle, &stub, key, Said::Refused(Why::Network));
    let once = frame(cx, handle, &view);
    let line = once.get(&format!("chat-visual-refused-{id}")).copied().unwrap_or_else(|| panic!("the line is under the page: {:?}", named_like(&once, "chat-visual")));
    // The mark of a box is laid inside its borders: the line is 24 points with a rule of one point at its top, which its mark does not count.
    assert!((line.3 - 24.0).abs() <= 1.01, "a line of its own: {line:?}");
    assert!(line.1 >= once[&format!("chat-visual-page-{id}")].1 + 199.0, "under the page and not over it: {line:?}");
    assert!((once[&format!("chat-visual-{id}")].3 - before - 24.0).abs() <= 1.5, "the card is the line taller: {before} then {:?}", once[&format!("chat-visual-{id}")]);
    assert_eq!(inline::peek(key).refused(), 1);
    hear(cx, handle, &stub, key, Said::Refused(Why::Link));
    hear(cx, handle, &stub, key, Said::Beat { height: 200.0, refused: 2, last: Some(Why::Form) });
    let more = frame(cx, handle, &view);
    assert_eq!(inline::peek(key).refused(), 4, "the host's two and the page's two are added");
    assert!((more[&format!("chat-visual-{id}")].3 - once[&format!("chat-visual-{id}")].3).abs() < 1.0, "more refusals change the words of the line and not the card's height");
}

#[gpui_kit::test]
fn a_page_that_stops_answering_is_cut_its_view_is_let_go_of_and_the_card_is_its_source(cx: &mut TestAppContext) {
    let (_guard, handle, view, stub, _standing) = start(cx, 1);
    let boxes = two_frames(cx, handle, &view);
    let id = whole(&boxes, "chat-visual-").expect("the card");
    let key = stub.opened.borrow()[0];
    let number = window_number(cx, handle);
    // Just before the page's time is over it is alive; just after, it is cut.
    let soon = Instant::now() + Duration::from_secs(5);
    assert!(cx.update_window(handle, |_, _, cx| inline::tick(number, soon, cx)).unwrap(), "the watch goes on");
    assert!(stub.closed.borrow().is_empty() && inline::stopped(key).is_none(), "five seconds of silence is not the end of a page that is loading");
    let late = Instant::now() + Duration::from_secs(60);
    assert!(cx.update_window(handle, |_, _, cx| inline::tick(number, late, cx)).unwrap());
    assert_eq!(*stub.closed.borrow(), vec![key], "the view is let go of");
    assert_eq!(inline::stopped(key), Some(Stop::Silent));
    let after = frame(cx, handle, &view);
    assert!(!after.contains_key(&format!("chat-visual-page-{id}")), "no place for a page any more: {:?}", named_like(&after, "chat-visual"));
    assert!(after.contains_key(&format!("chat-visual-{id}")) && after.contains_key(&format!("chat-visual-copy-{id}")), "the card stays, with its source to copy");
    let again = frame(cx, handle, &view);
    assert_eq!(stub.opened.borrow().len(), 1, "a page that was cut is not made again: {:?}", again.keys().collect::<Vec<_>>());
}

#[gpui_kit::test]
fn a_view_that_cannot_be_made_stops_the_visual_and_the_card_is_its_source(cx: &mut TestAppContext) {
    let (_guard, handle, view, stub, _standing) = start_with(cx, 1, Some("no room for it"));
    let asked = frame(cx, handle, &view);
    let id = whole(&asked, "chat-visual-").expect("the card");
    let after = frame(cx, handle, &view);
    let keys = inline::keys();
    assert_eq!(keys.len(), 1, "one visual");
    assert_eq!(inline::stopped(keys[0]), Some(Stop::Failed("no room for it".to_string())), "it is stopped, with the reason that was given");
    assert!(!after.contains_key(&format!("chat-visual-page-{id}")), "and its card has no place for a page: {:?}", named_like(&after, "chat-visual"));
    assert!(stub.opened.borrow().is_empty(), "nothing was made");
    frame(cx, handle, &view);
    assert!(stub.opened.borrow().is_empty(), "and it is not tried again");
}

#[gpui_kit::test]
fn a_card_that_shows_its_source_puts_no_view_and_one_that_shows_the_page_again_puts_it_again(cx: &mut TestAppContext) {
    let (_guard, handle, view, stub, _standing) = start(cx, 1);
    let boxes = two_frames(cx, handle, &view);
    let id = whole(&boxes, "chat-visual-").expect("the card");
    let puts = stub.places.get();
    assert!(puts >= 1, "the view was put in the second frame");
    frame(cx, handle, &view);
    assert!(stub.places.get() > puts, "and again in each frame that draws the card");
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.show_visual(id, true, cx))).unwrap();
    frame(cx, handle, &view);
    let at = stub.places.get();
    let source = frame(cx, handle, &view);
    assert_eq!(stub.places.get(), at, "the source of the card is shown and no view is put");
    assert!(!source.contains_key(&format!("chat-visual-page-{id}")), "no place for a page: {:?}", named_like(&source, "chat-visual"));
    assert_eq!(stub.opened.borrow().len(), 1, "the view that was made is kept, hidden");
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.show_visual(id, false, cx))).unwrap();
    frame(cx, handle, &view);
    let page = frame(cx, handle, &view);
    assert!(page.contains_key(&format!("chat-visual-page-{id}")) && stub.places.get() > at, "the page is shown again and the same view is put");
    assert_eq!(stub.opened.borrow().len(), 1, "without a new one");
}

#[gpui_kit::test]
fn a_window_keeps_at_most_six_views_and_lets_go_of_the_one_that_is_hidden_when_a_visual_waits_for_room(cx: &mut TestAppContext) {
    let (_guard, handle, view, stub, _standing) = start(cx, 8);
    // Every page says it is as short as it may be, so that all eight cards are in the window at once.
    for _ in 0..4 {
        frame(cx, handle, &view);
        // Read first: what is said makes the window draw again, and a card that waited is given its view in that frame.
        let alive = stub.opened.borrow().clone();
        for key in alive {
            hear(cx, handle, &stub, key, Said::Beat { height: 48.0, refused: 0, last: None });
        }
    }
    let boxes = frame(cx, handle, &view);
    assert_eq!(named_like(&boxes, "chat-visual-page-").len(), 8, "all eight cards are drawn: {:?}", named_like(&boxes, "chat-visual-page-"));
    assert_eq!(stub.opened.borrow().len(), 6, "six views are alive and the other two cards wait for room: {:?}", stub.opened.borrow());
    assert!(stub.closed.borrow().is_empty(), "no card is hidden, so none is let go of");
    assert!(inline::keys().iter().all(|key| inline::stopped(*key).is_none()), "and none of the two that wait is stopped");
    // The first card shows its source: it is hidden, and the next frame gives its room to a card that waits.
    let first = stub.opened.borrow()[0];
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.show_visual(first.card, true, cx))).unwrap();
    frame(cx, handle, &view);
    frame(cx, handle, &view);
    assert_eq!(*stub.closed.borrow(), vec![first], "the view of the card that is hidden is let go of");
    assert_eq!(stub.opened.borrow().len(), 7, "and a card that waited has its view now");
}

#[gpui_kit::test]
fn a_page_that_is_out_of_sight_for_long_is_let_go_of_and_made_again_when_its_card_is_shown(cx: &mut TestAppContext) {
    let (_guard, handle, view, stub, _standing) = start(cx, 1);
    let boxes = two_frames(cx, handle, &view);
    let id = whole(&boxes, "chat-visual-").expect("the card");
    let key = stub.opened.borrow()[0];
    let number = window_number(cx, handle);
    // The card shows its source: the page is out of sight, and the watch does not ask it whether it answers.
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.show_visual(id, true, cx))).unwrap();
    frame(cx, handle, &view);
    frame(cx, handle, &view);
    let soon = Instant::now() + crate::chat_ui::visual::html::HIDDEN_FOR - Duration::from_secs(5);
    assert!(cx.update_window(handle, |_, _, cx| inline::tick(number, soon, cx)).unwrap());
    assert!(stub.closed.borrow().is_empty(), "a page that was out of sight for less than that is kept");
    let late = Instant::now() + crate::chat_ui::visual::html::HIDDEN_FOR + Duration::from_secs(5);
    assert!(cx.update_window(handle, |_, _, cx| inline::tick(number, late, cx)).unwrap());
    assert_eq!(*stub.closed.borrow(), vec![key], "one that was out of sight for long is let go of, and the host ends its process with it");
    assert!(inline::stopped(key).is_none(), "it is not stopped: it was not at fault, and the card keeps what the page said of its height");
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.show_visual(id, false, cx))).unwrap();
    frame(cx, handle, &view);
    frame(cx, handle, &view);
    assert_eq!(stub.opened.borrow().len(), 2, "and when the card shows the page again, a new view is made for it");
}
