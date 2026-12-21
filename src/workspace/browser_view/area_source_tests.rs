//! What a part that Area cuts, and the picture that Inspect keeps beside an element, are said to be of while the address of the page is ahead of the picture that is on show. The browser says where a
//! page is as soon as it is navigated to, gone back to or brought to the front, and the first picture of that page comes later: until it does, the picture on show is of the page before. What is cut
//! from it is of that page whatever the address says, the words of the console are told only of the page that they are of, a cut that comes back after the page moved on is still of what was cut,
//! and a page with nothing drawn has nothing to cut. The windows are those of `annotating_tests` (a live page whose commands come out of a channel, a tab of three panes with a Thread), with the page's
//! pictures and its answers put in by the test in the order that it chooses: no page is opened, nothing is heard and no agent runs.
#![cfg(unix)]

use super::annotate_spoken_tests::keyboard_to;
use super::annotating_tests::{aim, open_page, press, tell};
use super::pick_note_tests::{click_an_element, drag_a_part, hand_over, held, watch};
use super::*;
use crate::chat_ui::ChatView;
use crate::workspace::limit_continue_window_tests::no_accounts;
use gpui_kit::TestAppContext;

/// The page that the first picture is of, and the one that the browser moves on to.
const A: &str = "http://127.0.0.1:3000/a";
const B: &str = "http://127.0.0.1:3000/b";
/// The bytes of a picture of one colour as the browser's pictures are made (blue, green, red, opaque): a part cut from it is of that colour whole.
const GREEN: [u8; 4] = [0, 255, 0, 255];
const BLUE: [u8; 4] = [255, 0, 0, 255];

/// A picture of one colour of the page's window of 900 by 600, which the place of the card shows whole, with the address and the title that the browser says with it.
fn frame(url: &str, title: &str, colour: [u8; 4], seq: u64) -> Event {
    let image = Arc::new(RenderImage::new(vec![image::Frame::new(image::RgbaImage::from_pixel(90, 60, image::Rgba(colour)))]));
    Event::Frame { picture: Picture { image, seq, w: 90, h: 60, vw: 900, vh: 600 }, tab: 1, url: url.into(), title: title.into(), loading: false }
}

/// A picture comes while the browser was last asked for the window that the pictures of these tests are of.
fn shows(cx: &mut TestAppContext, view: &Entity<Workspace>, event: Event) {
    cx.update(|cx| {
        view.update(cx, |ws, cx| {
            aim(ws);
            ws.browser_event(event, cx);
        })
    });
}

/// The browser says where its page is: the state of the page, which comes without a picture.
fn the_page_says(cx: &mut TestAppContext, view: &Entity<Workspace>, url: &str, title: &str, loading: bool) {
    tell(cx, view, Header::State { tab: 1, url: url.into(), title: title.into(), loading });
}

/// What the browser tells of the element `id` that a click of Inspect picked on `page`, with its box.
fn inspected(page: &str, id: &str) -> Header {
    Header::Inspected {
        summary: format!("Inspected element at (120, 120) on {page}:\nElement: <button id=\"{id}\">\nSelector: html > body > button#{id}\nBounds: (24, 24) 240x180px"),
        rect: Some(stream::InspectBox { tag: "button".into(), selector: format!("html > body > button#{id}"), x: 24.0, y: 24.0, width: 240.0, height: 180.0 }),
        name: format!("button#{id}"),
        url: page.into(),
    }
}

/// Where the picture of a part is kept, as the words that went to the agent say it.
fn kept_file(words: &str) -> &str {
    let line = words.lines().next().expect("the words have a first line");
    line.split_once("px): ").expect("the first line says where the picture is").1
}

/// The first pixel of the PNG at `path`, as red, green and blue.
fn first_pixel(path: &str) -> [u8; 3] {
    image::open(path).expect("the kept picture is a PNG").to_rgb8().get_pixel(0, 0).0
}

#[gpui_kit::test]
fn a_part_picked_before_the_first_picture_of_the_page_moved_to_comes_is_of_the_page_it_was_cut_from(cx: &mut TestAppContext) {
    let _store = no_accounts("area-source-8500");
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("area-source-8500");
    let (_guard, handle, view, _rx, _peer) = open_page(cx, 8500, true);
    let mut queue = watch(cx, &view);
    ChatView::forget_told();
    shows(cx, &view, frame(A, "Page A", GREEN, 1));
    keyboard_to(cx, handle, &view, 8502);

    // The page moves on to B, which has said a word in its console: its address and its title are held, and its first picture is still to come.
    the_page_says(cx, &view, B, "Page B", true);
    tell(cx, &view, Header::Errors { errors: vec!["Uncaught TypeError: of page B".to_string()] });
    drag_a_part(cx, handle, &view);
    cx.run_until_parked();
    let words = hand_over(cx, handle, &view, &mut queue);
    assert!(words.contains(&format!("Page: \"Page A\" ({A})")), "the part is said to be of the page that its picture was taken of: {words}");
    assert!(!words.contains("Page B") && !words.contains(B), "and not of the page that has no picture yet: {words}");
    assert!(!words.contains("Uncaught TypeError"), "the console that is told is the console of the page that the part is of: {words}");
    assert_eq!(first_pixel(kept_file(&words)), [0, 255, 0], "the pixels are those of A");

    // The first picture of B comes: a part of it is of B, and the console is B's.
    shows(cx, &view, frame(B, "Page B", BLUE, 2));
    drag_a_part(cx, handle, &view);
    cx.run_until_parked();
    let words = hand_over(cx, handle, &view, &mut queue);
    assert!(words.contains(&format!("Page: \"Page B\" ({B})")), "the part is of the page that its picture was taken of: {words}");
    assert!(words.contains("Uncaught TypeError: of page B"), "and the console of that page is told with it: {words}");
    assert_eq!(first_pixel(kept_file(&words)), [0, 0, 255], "the pixels are those of B");
    assert!(ChatView::said_so().is_empty(), "nothing was sent");
}

#[gpui_kit::test]
fn a_part_picked_after_going_back_before_the_picture_of_that_page_comes_is_of_the_page_that_is_on_show(cx: &mut TestAppContext) {
    let _store = no_accounts("area-source-8510");
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("area-source-8510");
    let (_guard, handle, view, _rx, _peer) = open_page(cx, 8510, true);
    let mut queue = watch(cx, &view);
    ChatView::forget_told();
    shows(cx, &view, frame(A, "Page A", GREEN, 1));
    the_page_says(cx, &view, B, "Page B", true);
    shows(cx, &view, frame(B, "Page B", BLUE, 2));
    keyboard_to(cx, handle, &view, 8512);

    // Back: the address is A's again at once, and the picture on show is B's until the picture of A comes.
    the_page_says(cx, &view, A, "Page A", true);
    drag_a_part(cx, handle, &view);
    cx.run_until_parked();
    let words = hand_over(cx, handle, &view, &mut queue);
    assert!(words.contains(&format!("Page: \"Page B\" ({B})")), "the part is said to be of B, which is what is on show: {words}");
    assert!(!words.contains("Page A") && !words.contains(A), "and not of the page that has no picture yet: {words}");
    assert_eq!(first_pixel(kept_file(&words)), [0, 0, 255], "the pixels are those of B");

    // The picture of A comes: a part of it is of A.
    shows(cx, &view, frame(A, "Page A", GREEN, 3));
    drag_a_part(cx, handle, &view);
    cx.run_until_parked();
    let words = hand_over(cx, handle, &view, &mut queue);
    assert!(words.contains(&format!("Page: \"Page A\" ({A})")), "{words}");
    assert_eq!(first_pixel(kept_file(&words)), [0, 255, 0], "the pixels are those of A");
    assert!(ChatView::said_so().is_empty(), "nothing was sent");
}

#[gpui_kit::test]
fn a_cut_that_comes_back_after_the_page_moved_on_is_of_the_page_and_the_pixels_that_were_cut(cx: &mut TestAppContext) {
    let _store = no_accounts("area-source-8520");
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("area-source-8520");
    let (_guard, handle, view, _rx, _peer) = open_page(cx, 8520, true);
    let mut queue = watch(cx, &view);
    ChatView::forget_told();
    shows(cx, &view, frame(A, "Page A", GREEN, 1));
    keyboard_to(cx, handle, &view, 8522);
    tell(cx, &view, Header::Errors { errors: vec!["Uncaught TypeError: of page A".to_string()] });

    // The part is dragged and is being cut out away from the window; the page moves on, and the picture of the new page takes the place of the one that was cut, before the cut is back.
    drag_a_part(cx, handle, &view);
    the_page_says(cx, &view, B, "Page B", true);
    tell(cx, &view, Header::Errors { errors: vec!["Uncaught TypeError: of page B".to_string()] });
    shows(cx, &view, frame(B, "Page B", BLUE, 2));
    cx.run_until_parked();
    let words = hand_over(cx, handle, &view, &mut queue);
    assert!(words.contains(&format!("Page: \"Page A\" ({A})")), "the part is of the page that it was cut from: {words}");
    assert!(!words.contains("Page B") && !words.contains(B), "and the page that came while it was cut has no part in it: {words}");
    assert!(words.contains("Uncaught TypeError: of page A") && !words.contains("of page B"), "the console is the one that the page had when the part was picked: {words}");
    assert_eq!(first_pixel(kept_file(&words)), [0, 255, 0], "the pixels are those of the picture that was cut");
    assert!(ChatView::said_so().is_empty(), "nothing was sent");
}

#[gpui_kit::test]
fn an_element_of_the_page_moved_to_is_not_cut_from_the_picture_of_the_page_before_it_and_is_when_its_own_picture_is_on_show(cx: &mut TestAppContext) {
    let _store = no_accounts("area-source-8530");
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("area-source-8530");
    let (first, second) = (8530, 8531);
    let (_guard, handle, view, _rx, _peer) = open_page(cx, first, true);
    let mut queue = watch(cx, &view);
    ChatView::forget_told();
    keyboard_to(cx, handle, &view, second);
    shows(cx, &view, frame(A, "Page A", GREEN, 1));
    click_an_element(cx, handle, &view);

    // The page is moved to before the answer comes, and the answer is B's: its address is held, and the picture on show is A's. The chip has its words and no picture.
    the_page_says(cx, &view, B, "Page B", true);
    tell(cx, &view, inspected(B, "buy"));
    cx.run_until_parked();
    keyboard_to(cx, handle, &view, second);
    hand_over(cx, handle, &view, &mut queue);
    let kept = held(cx, &view, second);
    assert_eq!(kept.iter().filter(|path| !path.ends_with(".png")).count(), 1, "the element is a chip: {kept:?}");
    assert!(kept.iter().all(|path| !path.ends_with(".png")), "and no part of the picture of A is kept beside an element of B: {kept:?}");

    // The picture of B comes: the next element of B is cut from it.
    shows(cx, &view, frame(B, "Page B", BLUE, 2));
    click_an_element(cx, handle, &view);
    tell(cx, &view, inspected(B, "pay"));
    cx.run_until_parked();
    keyboard_to(cx, handle, &view, second);
    hand_over(cx, handle, &view, &mut queue);
    let kept = held(cx, &view, second);
    let shots: Vec<&String> = kept.iter().filter(|path| path.ends_with(".png")).collect();
    assert_eq!(shots.len(), 1, "the element of B has its picture beside it: {kept:?}");
    assert_eq!(first_pixel(shots[0]), [0, 0, 255], "and it is cut from the picture of B");
    assert!(ChatView::said_so().is_empty(), "nothing was sent");
}

#[gpui_kit::test]
fn a_drag_over_a_page_that_went_blank_cuts_nothing_from_the_picture_of_the_page_before_it(cx: &mut TestAppContext) {
    let _store = no_accounts("area-source-8540");
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("area-source-8540");
    let (_guard, handle, view, _rx, _peer) = open_page(cx, 8540, true);
    let mut queue = watch(cx, &view);
    ChatView::forget_told();
    shows(cx, &view, frame(A, "Page A", GREEN, 1));
    keyboard_to(cx, handle, &view, 8542);

    // Area is pressed on a page, which then goes blank: the picture of the page before it is kept and not drawn, so there is nothing under the rectangle.
    handle.update(cx, |_, window, cx| view.update(cx, |ws, cx| ws.toggle_browser_area(window, cx))).expect("the window is open");
    the_page_says(cx, &view, "about:blank", "", false);
    press(cx, handle, &view, (100.0, 200.0), false);
    cx.update(|cx| {
        view.update(cx, |ws, cx| {
            aim(ws);
            let up = MouseUpEvent { button: MouseButton::Left, position: gpui_kit::point(px(400.0), px(400.0)), modifiers: gpui_kit::Modifiers::none(), click_count: 1 };
            ws.browser_mouse_up(&up, cx);
        })
    });
    cx.run_until_parked();
    assert!(queue.try_recv().is_err(), "nothing was cut from a picture that is not on show, and nothing went to the Thread");
    assert_eq!(cx.update(|cx| view.read(cx).browser.pick), Pick::Off, "the button is let go of, as it is when there is no picture at all");
    assert!(ChatView::said_so().is_empty(), "nothing was sent");
}
