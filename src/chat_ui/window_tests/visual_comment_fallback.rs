//! The pill `Comment` on the card of a page, in a window that has no web view to point at the page (every window of a test, and every window of a PC where a page cannot be drawn live): it is for a part of
//! an image (`visual::comment_of`, `comment_on_an_image`). What is read here is which picture the pill asks the window to open the sheet of parts on, and that a Thread that can take no picture says so and
//! asks for no sheet. The sheet that picks the part is the window's (`workspace::picture_sheet`, `picture_viewer_sheet`), and where the part goes is read there.

use super::edit_and_revert::click_named;
use super::*;
use crate::chat::How;
use crate::chat_ui::picture_menu::Of;
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

const PAGE: &str = "<h1>Hello</h1>\n<p>A page that the agent drew.</p>";

/// A real picture of 16 by 12 points, a different file for each `n`.
fn picture(dir: &Path, n: usize) -> PathBuf {
    let path = dir.join(format!("sent-{n}.png"));
    image::RgbaImage::from_pixel(16, 12, image::Rgba([(n % 50) as u8 * 5, 120, 200, 255])).save(&path).unwrap();
    path
}

/// A Thread in which the person sent the pictures `sent` one after the other, each with a turn of the agent's, and the agent then drew a page. `takes` is whether the agent takes pictures at all.
fn thread(sent: &[PathBuf], takes: bool) -> Vec<Event> {
    let mut said = vec![Event::Takes { image: takes }];
    for (n, file) in sent.iter().enumerate() {
        said.push(Event::User { text: format!("Look at picture {n}."), queued: false, files: vec![file.to_string_lossy().into_owned()] });
        said.push(Event::Said { text: format!("Seen {n}."), fresh: true });
        said.push(Event::Done { how: How::Fine, words: "done".into(), secs: 1 });
    }
    said.push(Event::User { text: "Draw it.".into(), queued: false, files: Vec::new() });
    said.push(Event::Said { text: format!("Here it is:\n\n```visual\n{PAGE}\n```\n\nThat is all of it."), fresh: true });
    said.push(Event::Done { how: How::Fine, words: "done".into(), secs: 1 });
    said
}

/// One frame of the window with only what that frame draws named (the probes forget first), and the boxes after it.
fn one_frame(window: &mut Window, cx: &mut App, view: &Entity<ChatView>) -> BTreeMap<String, (f32, f32, f32, f32)> {
    crate::probe::forget();
    view.update(cx, |_, cx| cx.notify());
    window.render_frame(cx);
    boxes_drawn()
}

/// The window with the switch `Draw visuals in replies` on, after a few frames that set the rows and measure them: the number of the card of the page.
fn card_of_the_page(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>) -> usize {
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| view.set_draws_visuals(true, cx));
        window.resize(gpui_kit::size(px(860.0), px(900.0)));
        window.bounds_changed(cx);
        let mut boxes = BTreeMap::new();
        for _ in 0..4 {
            boxes = one_frame(window, cx, view);
        }
        boxes
            .keys()
            .find_map(|name| name.strip_prefix("chat-visual-")?.parse().ok())
            .unwrap_or_else(|| panic!("the card of the page is drawn: {:?}", boxes.keys().filter(|name| name.starts_with("chat-")).collect::<Vec<_>>()))
    })
    .unwrap()
}

/// A press on the pill of the card, through the window's real input path.
fn press_the_pill(cx: &mut TestAppContext, handle: AnyWindowHandle, id: usize) {
    cx.update_window(handle, |_, window, cx| click_named(window, cx, &format!("chat-visual-comment-{id}"))).unwrap();
    cx.run_until_parked();
}

/// What the window is asked for: the pictures that the Thread asked it to open the sheet of parts on, in order.
fn asked_to_comment(cx: &mut TestAppContext, view: &Entity<ChatView>) -> (Rc<RefCell<Vec<PathBuf>>>, impl Sized + use<>) {
    let asked = Rc::new(RefCell::new(Vec::new()));
    let kept = asked.clone();
    let listening = cx.update(|cx| {
        cx.subscribe(view, move |_, event: &ChatEvent, _| {
            if let ChatEvent::CommentOn(picture) = event
                && let Of::File(path) = &picture.of
            {
                kept.borrow_mut().push(path.clone());
            }
        })
    });
    (asked, listening)
}

#[gpui_kit::test]
fn the_pill_of_a_page_with_no_web_view_asks_for_a_part_of_the_newest_picture_of_the_thread_and_sends_nothing(cx: &mut TestAppContext) {
    let dir = crate::testkit::scratch::fresh("comment-pill-newest");
    let sent = [picture(&dir, 1), picture(&dir, 2), picture(&dir, 3)];
    forget_told();
    let (_guard, handle, _terminal, view) = chat_window(cx, true, thread(&sent, true));
    let (asked, _listening) = asked_to_comment(cx, &view);
    let id = card_of_the_page(cx, handle, &view);
    assert!(cx.update(|cx| view.read(cx).can_comment_on_a_picture(cx)), "the agent takes pictures");
    press_the_pill(cx, handle, id);
    assert_eq!(*asked.borrow(), [sent[2].clone()], "the sheet is asked for once, on the picture that came last of the Thread and on no other");
    assert!(said_so().is_empty(), "nothing is sent: the pill only asks for the sheet");
}

#[gpui_kit::test]
fn the_pill_in_a_thread_that_takes_no_picture_asks_for_no_sheet_and_the_thread_says_so(cx: &mut TestAppContext) {
    let dir = crate::testkit::scratch::fresh("comment-pill-no-pictures");
    let sent = [picture(&dir, 1)];
    forget_told();
    let (_guard, handle, terminal, view) = chat_window(cx, true, thread(&sent, false));
    let (asked, _listening) = asked_to_comment(cx, &view);
    let id = card_of_the_page(cx, handle, &view);
    assert!(!cx.update(|cx| view.read(cx).can_comment_on_a_picture(cx)), "the agent takes no pictures");
    let before = cx.update(|cx| notes(&terminal, cx));
    press_the_pill(cx, handle, id);
    assert!(asked.borrow().is_empty(), "a part of a picture could not go along, so no sheet is asked for");
    let after = cx.update(|cx| notes(&terminal, cx));
    assert_eq!(after.len(), before.len() + 1, "the press is told in the Thread, and not left without a word: {after:?}");
    assert!(after.last().is_some_and(|words| !words.is_empty()));
    assert!(said_so().is_empty(), "and nothing is sent");
}
