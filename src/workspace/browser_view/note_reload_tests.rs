//! The note of a pick from the page as the draft of its Thread keeps it: the real draft on the disk, read back by a Thread that is made anew. What Select element, Inspect and Area hand to a Thread, with the
//! size of the page's window that was read for it, is in the draft of the Thread that took it, once, and in no other, after the page is loaded again, after a word of a page that was comes late, and after
//! a restart. The windows are those of `annotating_tests` (a live page whose commands come out of a channel, a tab of three panes, a second Thread where the test makes one), with the page's pictures and its
//! answers put in by the test: no page is opened, nothing is heard and no agent runs.
#![cfg(unix)]

use super::annotate_spoken_tests::{keyboard_to, make_a_thread};
use super::annotating_tests::{aim, chat_of, open_page, press, tell, the_button, toggle};
use super::pick_note_tests::{click_an_element, drag_a_part, hand_over, held, watch};
use super::*;
use crate::appearance::Appearance;
use crate::browser::annotate::{self, Annotation, Outline, Rect};
use crate::browser::native::width::viewport_line;
use crate::chat_ui::ChatView;
use crate::scrollsave::ChatDraft;
use crate::theme::Theme;
use crate::workspace::limit_continue_window_tests::no_accounts;
use gpui_kit::{AnyWindowHandle, TestAppContext};

/// The page that the first pictures and answers are of, and the one the browser moves on to.
const PAGE: &str = "http://127.0.0.1:3000/";
const ELSEWHERE: &str = "http://127.0.0.1:3000/other";
/// The window that a page reads for itself at a zoom that is not 1, and the one it reads after the zoom was changed: whole numbers that no width the person chooses is.
const READ_BEFORE: (u32, u32) = (1343, 892);
const READ_AFTER: (u32, u32) = (1021, 683);
/// The bytes of a picture of one colour as the browser's pictures are made (blue, green, red, opaque): a part cut from it is of that colour whole.
const GREEN: [u8; 4] = [0, 255, 0, 255];
const BLUE: [u8; 4] = [255, 0, 0, 255];

/// An element of a pricing page as the browser reads it, in the window that the page had when it was read.
fn the_note(n: u32, window: (u32, u32)) -> Annotation {
    Annotation {
        element: format!("button#buy-{n}.cta"),
        selector: format!("main > button#buy-{n}"),
        html: format!("<button id=\"buy-{n}\">Buy {n}</button>"),
        text: format!("Buy {n}"),
        rect: Rect { x: 24.5, y: 24.25, width: 240.75, height: 180.0 },
        viewport: window,
        url: PAGE.to_string(),
        title: "App".to_string(),
        ..Annotation::default()
    }
}

/// The person presses Select element and clicks the page: the browser is asked for the element, and the answer is still to come.
fn asks_for_an_element(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>) {
    toggle(cx, handle, view);
    press(cx, handle, view, (120.0, 220.0), false);
}

/// The browser answers with the element that was clicked and the window it read it in.
fn answers_with(cx: &mut TestAppContext, view: &Entity<Workspace>, note: Annotation) {
    tell(cx, view, Header::Annotated { annotation: Box::new(note), outline: Outline { node: 7, ..the_button() } });
}

/// The browser says where its page is.
fn the_page_says(cx: &mut TestAppContext, view: &Entity<Workspace>, url: &str, title: &str, loading: bool) {
    tell(cx, view, Header::State { tab: 1, url: url.into(), title: title.into(), loading });
}

/// A picture of one colour of a page's window of this size, as the browser sends one.
fn frame(url: &str, title: &str, colour: [u8; 4], window: (u32, u32), seq: u64) -> Event {
    let image = Arc::new(RenderImage::new(vec![image::Frame::new(image::RgbaImage::from_pixel(90, 60, image::Rgba(colour)))]));
    Event::Frame { picture: Picture { image, seq, w: 90, h: 60, vw: window.0, vh: window.1 }, tab: 1, url: url.into(), title: title.into(), loading: false }
}

/// A picture comes while the browser was last asked for a window of the size `asked`.
fn shows(cx: &mut TestAppContext, view: &Entity<Workspace>, event: Event, asked: (u32, u32)) {
    cx.update(|cx| {
        view.update(cx, |ws, cx| {
            aim(ws);
            ws.browser.asked = asked;
            ws.browser_event(event, cx);
        })
    });
}

/// What the browser tells of the element that a click of Inspect picked on `page`, with its box.
fn inspected(page: &str) -> Header {
    Header::Inspected {
        summary: format!("Inspected element at (120, 120) on {page}:\nElement: <button id=\"buy\">\nSelector: html > body > button#buy\nBounds: (24, 24) 240x180px"),
        rect: Some(stream::InspectBox { tag: "button".into(), selector: "html > body > button#buy".into(), x: 24.0, y: 24.0, width: 240.0, height: 180.0 }),
        name: "button#buy".into(),
        url: page.into(),
    }
}

/// The first pixel of the PNG at `path`, as red, green and blue.
fn first_pixel(path: &str) -> [u8; 3] {
    image::open(path).expect("the kept picture is a PNG").to_rgb8().get_pixel(0, 0).0
}

/// What the disk has of the draft of the Thread of `pane`: what a window that comes up after this one reads.
fn on_disk(cx: &mut TestAppContext, view: &Entity<Workspace>, pane: PaneId, drafts: &std::path::Path) -> Option<ChatDraft> {
    let chat = chat_of(cx, view, pane);
    let keys = cx.update(|cx| chat.read(cx).draft_keys_all(cx));
    crate::scrollsave::read_chat_draft_in(drafts, &keys)
}

/// The window is opened again over the same program: the Thread of `pane` is made anew, and what it holds is what its draft on the disk gave it.
fn made_anew(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>, pane: PaneId) -> Entity<ChatView> {
    let terminal = cx.update(|cx| view.read(cx).panes[&pane].terminal.clone());
    let theme = Theme::new(Appearance::Dark);
    cx.update_window(handle, |_, window, cx| cx.new(|cx| ChatView::new(terminal.clone(), theme, "Menlo".into(), true, window, cx))).expect("the window is open")
}

/// The elements that the files of a draft hold, as their files say them.
fn notes_of(files: &[String]) -> Vec<Annotation> {
    files.iter().filter_map(|path| annotate::read_file(path)).collect()
}

#[gpui_kit::test]
fn a_selected_element_and_the_window_it_was_read_in_stay_once_in_their_thread_through_a_reload_late_answers_and_a_restart(cx: &mut TestAppContext) {
    let _store = no_accounts("note-reload-8300");
    let drafts = crate::testkit::scrollsave::use_test_draft_dir("note-reload-8300");
    let (first, second) = (8300, 8301);
    let (_guard, handle, view, _rx, _peer) = open_page(cx, first, true);
    make_a_thread(cx, &view, first);
    ChatView::forget_told();
    keyboard_to(cx, handle, &view, second);

    // An element is selected at a zoom that makes the page's window a size that no preset is: it is a chip of the Thread that has the keyboard, and the disk has it.
    keyboard_to(cx, handle, &view, second);
    asks_for_an_element(cx, handle, &view);
    answers_with(cx, &view, the_note(1, READ_BEFORE));
    let one = held(cx, &view, second);
    assert_eq!(one.len(), 1, "the element is one chip of the Thread that had the keyboard: {one:?}");
    let original = annotate::read_file(&one[0]).expect("the file under the chip is the element as it was read");
    assert_eq!((original.n, original.viewport, original.url.as_str()), (1, READ_BEFORE, PAGE), "the chip keeps the window that the page read");
    assert!(held(cx, &view, first).is_empty(), "the other Thread was given nothing");
    let saved = on_disk(cx, &view, second, drafts.path()).expect("the draft of the Thread is on the disk as soon as the chip is in it");
    assert_eq!(saved.files, one, "the disk has the chip once");
    assert!(on_disk(cx, &view, first, drafts.path()).is_none_or(|draft| draft.files.is_empty()), "and the draft of the other Thread has none");

    // The page is loaded again at the same address, and an answer of the page before it, which nobody is waiting for, comes late.
    the_page_says(cx, &view, PAGE, "App", true);
    the_page_says(cx, &view, PAGE, "App", false);
    answers_with(cx, &view, the_note(1, READ_BEFORE));
    assert_eq!(held(cx, &view, second), one, "a reload and a late answer leave the one chip as it was");
    assert_eq!(on_disk(cx, &view, second, drafts.path()).map(|draft| draft.files), Some(one.clone()), "and the disk too");

    // A pick is asked, the page moves on, and the answer of the page that was comes after: it is not a pick of the page that is there now.
    keyboard_to(cx, handle, &view, second);
    asks_for_an_element(cx, handle, &view);
    the_page_says(cx, &view, ELSEWHERE, "Other", false);
    answers_with(cx, &view, the_note(2, READ_BEFORE));
    assert_eq!(held(cx, &view, second), one, "the late answer of a page that is gone made no chip");
    assert!(held(cx, &view, first).is_empty(), "and none in the other Thread");

    // The person is back on the page, the zoom is another, and the next element is read in the window the page has now: each chip keeps its own.
    the_page_says(cx, &view, PAGE, "App", false);
    keyboard_to(cx, handle, &view, second);
    asks_for_an_element(cx, handle, &view);
    answers_with(cx, &view, the_note(2, READ_AFTER));
    let two = held(cx, &view, second);
    assert_eq!(two.len(), 2, "{two:?}");
    assert_eq!(two[0], one[0], "the first chip is the file it was, once");
    let notes = notes_of(&two);
    assert_eq!(notes.iter().map(|note| (note.n, note.viewport)).collect::<Vec<_>>(), [(1, READ_BEFORE), (2, READ_AFTER)], "each note has the window it was read in");

    // The window is opened again over the same programs: the Thread that took the elements has both, once and in order, as they were read; the other has none.
    let again = made_anew(cx, handle, &view, second);
    let other = made_anew(cx, handle, &view, first);
    cx.update(|cx| {
        assert_eq!(again.read(cx).attached(), two, "the restart brings both chips back, once");
        assert_eq!(again.read(cx).annotation_numbers(), [1, 2]);
        assert_eq!(notes_of(&again.read(cx).attached()), notes, "with the windows they were read in");
        assert!(other.read(cx).attached().is_empty(), "the other Thread has none after the restart either");
    });
    // The next element goes on from the numbers that the chips have.
    let next = cx.update(|cx| again.update(cx, |chat, cx| chat.add_annotation(&the_note(3, READ_AFTER), cx)));
    assert_eq!(next, Ok(3));
    assert_eq!(cx.update(|cx| again.read(cx).attached()).len(), 3);
    assert!(ChatView::said_so().is_empty(), "nothing was sent");
}

#[gpui_kit::test]
fn the_note_of_a_part_of_the_page_tells_the_window_it_was_cut_at_and_stays_once_in_the_draft_through_a_reload_a_late_picture_and_a_restart(cx: &mut TestAppContext) {
    let _store = no_accounts("note-reload-8310");
    let drafts = crate::testkit::scrollsave::use_test_draft_dir("note-reload-8310");
    let first = 8310;
    let (_guard, handle, view, _rx, _peer) = open_page(cx, first, true);
    make_a_thread(cx, &view, first);
    let mut queue = watch(cx, &view);
    ChatView::forget_told();
    shows(cx, &view, frame(PAGE, "App", GREEN, READ_BEFORE, 1), READ_BEFORE);
    // Pressing Area gives the Browser focus. Keep the delivery order that existed at the drag;
    // switching to another Thread before delivery deliberately cancels that delivery.
    keyboard_to(cx, handle, &view, 8312);
    let second = cx.update(|cx| view.read(cx).browser_deliver_targets(cx)[0].0);
    let first = if second == 8310 { 8311 } else { 8310 };
    drag_a_part(cx, handle, &view);
    cx.run_until_parked();
    let words = hand_over(cx, handle, &view, &mut queue);
    assert!(words.contains(&viewport_line(READ_BEFORE, None)), "the note says the window of the picture that the part was cut from: {words}");
    let chat = chat_of(cx, &view, second);
    let draft = cx.update(|cx| chat.read(cx).draft(cx));
    // Area now gives a Thread a note and a PNG. Only the Terminal and clipboard get a path in plain text.
    let kept = held(cx, &view, second);
    assert!(draft.is_empty());
    assert_eq!(kept.len(), 2);
    let note = kept.iter().find(|f| f.ends_with(".md")).unwrap();
    let shot = kept.iter().find(|f| f.ends_with(".png")).unwrap();
    let content = std::fs::read_to_string(note).unwrap();
    assert_eq!(content.matches(&viewport_line(READ_BEFORE, None)).count(), 1);
    assert_eq!(first_pixel(shot), [0, 255, 0]);
    assert!(held(cx, &view, first).is_empty());
    let bystander = chat_of(cx, &view, first);
    assert_eq!(cx.update(|cx| bystander.read(cx).draft(cx)), "");
    let saved = on_disk(cx, &view, second, drafts.path()).unwrap();
    assert_eq!(saved.text, draft);
    assert_eq!(saved.files, kept);

    // The page is loaded again, and a picture of the window before the one that was asked for comes late: it is not shown, and the window the note tells stays the one that was cut.
    the_page_says(cx, &view, PAGE, "App", true);
    shows(cx, &view, frame(PAGE, "App", GREEN, (900, 600), 2), READ_BEFORE);
    the_page_says(cx, &view, PAGE, "App", false);
    assert_eq!(cx.update(|cx| view.read(cx).browser_viewed().map(|viewed| viewed.size)), Some(READ_BEFORE), "the late picture is not on show");
    assert_eq!(cx.update(|cx| chat.read(cx).draft(cx)), draft, "and the draft is as it was");

    assert_eq!(held(cx, &view, second), kept);
    // Reopen both Threads over the same programs and read the attachments again.
    let again = made_anew(cx, handle, &view, second);
    let other = made_anew(cx, handle, &view, first);
    cx.update(|cx| {
        assert_eq!(again.read(cx).draft(cx), draft, "the restart brings the words back as they were");
        assert_eq!(again.read(cx).attached(), kept);
        assert!(other.read(cx).attached().is_empty());
        assert_eq!(std::fs::read_to_string(note).unwrap(), content);
        assert_eq!(first_pixel(shot), [0, 255, 0]);
        assert_eq!(other.read(cx).draft(cx), "", "the other Thread has nothing after it either");
    });
    assert!(ChatView::said_so().is_empty(), "nothing was sent");
}

#[gpui_kit::test]
fn an_inspected_element_and_its_picture_are_in_the_draft_once_through_a_reload_a_second_answer_and_a_restart(cx: &mut TestAppContext) {
    let _store = no_accounts("note-reload-8320");
    let drafts = crate::testkit::scrollsave::use_test_draft_dir("note-reload-8320");
    let (first, second) = (8320, 8321);
    let (_guard, handle, view, _rx, _peer) = open_page(cx, first, true);
    make_a_thread(cx, &view, first);
    let mut queue = watch(cx, &view);
    ChatView::forget_told();
    keyboard_to(cx, handle, &view, second);
    shows(cx, &view, frame(PAGE, "App", GREEN, (900, 600), 1), (900, 600));
    click_an_element(cx, handle, &view);
    tell(cx, &view, inspected(PAGE));
    cx.run_until_parked();
    keyboard_to(cx, handle, &view, second);
    hand_over(cx, handle, &view, &mut queue);
    let kept = held(cx, &view, second);
    assert_eq!(kept.len(), 2, "the element and its picture, a chip each: {kept:?}");
    let shot = kept.iter().find(|path| path.ends_with(".png")).expect("the picture of the element is a chip beside it");
    assert_eq!(first_pixel(shot), [0, 255, 0], "the picture is cut from the page that is on show, which is the page that answered");
    assert!(held(cx, &view, first).is_empty(), "the other Thread was given nothing");
    assert_eq!(on_disk(cx, &view, second, drafts.path()).map(|saved| saved.files), Some(kept.clone()), "the disk has both, once");

    // The page is loaded again, and the browser says the same of the same element a second time, late: it is the same element, and it is not another chip.
    the_page_says(cx, &view, PAGE, "App", true);
    the_page_says(cx, &view, PAGE, "App", false);
    tell(cx, &view, inspected(PAGE));
    cx.run_until_parked();
    keyboard_to(cx, handle, &view, second);
    hand_over(cx, handle, &view, &mut queue);
    assert_eq!(held(cx, &view, second), kept, "the same element again is the chip it was");
    assert!(held(cx, &view, first).is_empty());

    let again = made_anew(cx, handle, &view, second);
    let other = made_anew(cx, handle, &view, first);
    cx.update(|cx| {
        assert_eq!(again.read(cx).attached(), kept, "the restart brings the element and its picture back, once");
        assert!(other.read(cx).attached().is_empty(), "and the other Thread has none");
    });
    assert!(ChatView::said_so().is_empty(), "nothing was sent");
}

#[gpui_kit::test]
fn the_answer_for_a_page_that_the_browser_has_moved_on_from_is_not_cut_out_of_the_picture_of_the_new_page(cx: &mut TestAppContext) {
    let _store = no_accounts("note-reload-8330");
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("note-reload-8330");
    let (first, second) = (8330, 8331);
    let (_guard, handle, view, _rx, _peer) = open_page(cx, first, true);
    let mut queue = watch(cx, &view);
    ChatView::forget_told();
    keyboard_to(cx, handle, &view, second);
    shows(cx, &view, frame(PAGE, "App", GREEN, (900, 600), 1), (900, 600));
    click_an_element(cx, handle, &view);
    // The page moves on, and the picture of the new page is on show when the answer for the old one comes.
    shows(cx, &view, frame(ELSEWHERE, "Other", BLUE, (900, 600), 2), (900, 600));
    tell(cx, &view, inspected(PAGE));
    cx.run_until_parked();
    keyboard_to(cx, handle, &view, second);
    hand_over(cx, handle, &view, &mut queue);
    let kept = held(cx, &view, second);
    assert_eq!(kept.iter().filter(|path| !path.ends_with(".png")).count(), 1, "the element is a chip: {kept:?}");
    for shot in kept.iter().filter(|path| path.ends_with(".png")) {
        assert_ne!(first_pixel(shot), [0, 0, 255], "the picture of an element of one page is not cut from the picture of another");
    }
}
