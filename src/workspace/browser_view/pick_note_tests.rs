//! A comment that is SAID about what Inspect and Area handed to a Thread, as the window takes it (`pick_note.rs`, `dictation_target.rs`). The pick comes to the Thread by the window's own task a moment
//! after the click (the part of the picture is cut out first), the Thread has the keyboard once it has come, and the person talks before, while or after that. Wherever the words are said they are a
//! comment on what the page gave: written in the draft that holds it, beside the chip or the part of the page, or kept over its field while the pick is not in the draft yet or the keyboard has gone
//! elsewhere, and never typed into a program, sent, or carried to another Thread. The windows are those of `annotating_tests` (a live page whose commands come out of a channel, a tab of three panes),
//! with the page's pictures and its answers put in by the test and the words of a stand-in microphone: no page is opened, nothing is heard and no agent runs.
#![cfg(unix)]

use super::annotate_spoken_tests::{arrive, begin, bytes, draft, keyboard_to, kept, make_a_thread, say};
use super::annotating_tests::{aim, chat_of, open_page, press, tell};
use super::*;
use crate::appearance::Appearance;
use crate::chat_ui::ChatView;
use crate::theme::Theme;
use crate::workspace::dictation_target::Arrival;
use crate::workspace::limit_continue_window_tests::no_accounts;
use gpui_kit::{AnyWindowHandle, TestAppContext};

/// The page that the pictures and the answers are of.
const PAGE: &str = "http://127.0.0.1:3000/";

/// What the browser tells of the element that a click of Inspect picked, as the viewer words it.
const WORDS: &str = "Inspected element at (120, 120) on http://127.0.0.1:3000/:\nElement: <button id=\"buy\">\nSelector: html > body > button#buy\nBounds: (24, 24) 240x180px";

/// What the browser hands over for the window's own task, which has the window.
pub(super) type Queue = futures::channel::mpsc::UnboundedReceiver<(Handed, String)>;

/// The window's own task is stood in for: what the browser hands over is queued where there is no window to put it in (`browser_deliver`), and `hand_over` is the task that has one.
pub(super) fn watch(cx: &mut TestAppContext, view: &Entity<Workspace>) -> Queue {
    let (tx, queue) = futures::channel::mpsc::unbounded::<(Handed, String)>();
    cx.update(|cx| view.update(cx, |ws, _| ws.browser.deliver_tx = Some(tx)));
    queue
}

/// The task of the window takes what the browser handed over and puts it in the Thread, which is given the keyboard. The words of it, as they were queued.
pub(super) fn hand_over(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>, queue: &mut Queue) -> String {
    let Ok((handed, notice)) = queue.try_recv() else {
        let (foot, area) = cx.update(|cx| {
            let ws = view.read(cx);
            (ws.browser.said.as_ref().map(|(words, _)| words.clone()), ws.browser.pick)
        });
        panic!("the browser handed nothing over to the window's task: its foot says {foot:?} and the Area button is {area:?}");
    };
    let words = handed.text();
    handle.update(cx, |_, window, cx| view.update(cx, |ws, cx| ws.browser_deliver(handed, &notice, Some(window), cx))).expect("the window is open");
    cx.run_until_parked();
    words
}

/// Inspect is pressed and an element of the page is clicked: the browser is asked for it, and the answer is still to come.
pub(super) fn click_an_element(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>) {
    handle.update(cx, |_, window, cx| view.update(cx, |ws, cx| ws.toggle_browser_inspect(window, cx))).expect("the window is open");
    press(cx, handle, view, (120.0, 220.0), false);
}

/// The browser answers with the element that was under the click.
fn the_browser_answers(cx: &mut TestAppContext, view: &Entity<Workspace>) {
    tell(cx, view, Header::Inspected { summary: WORDS.to_string(), rect: None, name: "button#buy".to_string(), url: PAGE.to_string() });
}

/// A picture of the page on show, as the browser sends one: a few pixels of the page's window of 900 by 600, which the place of the card shows whole.
fn show_the_page(cx: &mut TestAppContext, view: &Entity<Workspace>) {
    let image = Arc::new(RenderImage::new(vec![image::Frame::new(image::RgbaImage::new(90, 60))]));
    let frame = Event::Frame { picture: Picture { image, seq: 1, w: 90, h: 60, vw: 900, vh: 600 }, tab: 1, url: PAGE.into(), title: "App".into(), loading: false };
    // A draw of the window has asked the browser for the size of its own place since the page was opened: the picture is of the size that was asked for last, as the browser's are.
    cx.update(|cx| {
        view.update(cx, |ws, cx| {
            aim(ws);
            ws.browser_event(frame, cx);
        })
    });
}

/// Area is pressed and a part of the page is dragged over: the part is cut out in the background, and what comes of it is handed over by the window's task a moment after.
pub(super) fn drag_a_part(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>) {
    handle.update(cx, |_, window, cx| view.update(cx, |ws, cx| ws.toggle_browser_area(window, cx))).expect("the window is open");
    press(cx, handle, view, (100.0, 200.0), false);
    cx.update(|cx| {
        view.update(cx, |ws, cx| {
            // The press was drawn, and a draw measures the place anew: the part is read against the place that the drag began in.
            aim(ws);
            let up = MouseUpEvent { button: MouseButton::Left, position: gpui_kit::point(px(400.0), px(400.0)), modifiers: gpui_kit::Modifiers::none(), click_count: 1 };
            ws.browser_mouse_up(&up, cx);
        })
    });
}

/// The pane that has the keyboard, as the window counts it.
fn front(cx: &mut TestAppContext, view: &Entity<Workspace>) -> PaneId {
    cx.update(|cx| {
        let ws = view.read(cx);
        ws.tabs[ws.active].focused
    })
}

/// The files that the Thread of `pane` has attached: the chips of what the page gave it.
pub(super) fn held(cx: &mut TestAppContext, view: &Entity<Workspace>, pane: PaneId) -> Vec<String> {
    let chat = chat_of(cx, view, pane);
    cx.update(|cx| chat.read(cx).attached())
}

/// The kept words of the Thread of `pane` are put in by hand, as the button over its field does.
fn put_in_by_hand(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>, pane: PaneId) {
    let chat = chat_of(cx, view, pane);
    handle.update(cx, |_, window, cx| chat.update(cx, |chat, cx| chat.insert_kept_dictation(window, cx))).expect("the window is open");
}

#[gpui_kit::test]
fn a_comment_said_in_the_thread_after_an_inspected_element_came_is_written_beside_its_chip_and_nothing_is_sent(cx: &mut TestAppContext) {
    let _store = no_accounts("pick-note-8010");
    let (_guard, handle, view, _rx, _peer) = open_page(cx, 8010, true);
    let (shell, thread, browser) = (8010, 8011, 8012);
    let mut queue = watch(cx, &view);
    ChatView::forget_told();
    // The person points at an element of the page, and the page answers: the element comes to the Thread by the window's task, which gives the Thread the keyboard.
    keyboard_to(cx, handle, &view, browser);
    click_an_element(cx, handle, &view);
    the_browser_answers(cx, &view);
    hand_over(cx, handle, &view, &mut queue);
    assert_eq!(front(cx, &view), thread, "the Thread has the keyboard once the element is in it");
    assert_eq!((held(cx, &view, thread).len(), draft(cx, &view, thread)), (1, String::new()), "the element is a chip, and nothing is written beside it");
    let before = bytes(cx, &view, &[shell, thread, browser]);
    // The person talks where the keyboard is: it is the usual dictation into the field, and the chip stays beside the words.
    let seat = begin(cx, handle, &view, 1);
    assert_eq!(arrive(cx, handle, &view, &seat, &say("make this button smaller")), Arrival::Typed);
    assert_eq!(draft(cx, &view, thread), "make this button smaller ", "the comment is in the draft that holds the element");
    assert_eq!((held(cx, &view, thread).len(), kept(cx, &view, thread)), (1, None), "the chip is still beside it, and nothing is left over the field");
    assert_eq!(bytes(cx, &view, &[shell, thread, browser]), before, "no byte reached any program");
    assert!(ChatView::said_so().is_empty(), "nothing was sent: Return is the person's: {:?}", ChatView::said_so());
}

#[gpui_kit::test]
fn a_comment_said_with_the_page_in_front_again_is_written_beside_the_chip_of_an_inspected_element_and_kept_when_the_keyboard_goes_elsewhere(cx: &mut TestAppContext) {
    let _store = no_accounts("pick-note-8020");
    let (_guard, handle, view, _rx, _peer) = open_page(cx, 8020, true);
    let (shell, thread, browser) = (8020, 8021, 8022);
    let mut queue = watch(cx, &view);
    ChatView::forget_told();
    keyboard_to(cx, handle, &view, browser);
    click_an_element(cx, handle, &view);
    the_browser_answers(cx, &view);
    hand_over(cx, handle, &view, &mut queue);
    // The person clicks the page again and talks: the Browser has no field to type in, and the element is what they point at.
    keyboard_to(cx, handle, &view, browser);
    let before = bytes(cx, &view, &[shell, thread, browser]);
    let seat = begin(cx, handle, &view, 1);
    assert_eq!(seat.thread(), None, "a talk begun in the Browser is no command to a screen control");
    assert_eq!(arrive(cx, handle, &view, &seat, &say("make this button smaller")), Arrival::Typed);
    assert_eq!(draft(cx, &view, thread), "make this button smaller ", "the words are written in the draft that holds the element");
    assert_eq!(held(cx, &view, thread).len(), 1, "beside its chip");
    // A second comment, and the keyboard goes to the shell while it is awaited: the words are kept for the Thread, and nothing is typed into the shell.
    keyboard_to(cx, handle, &view, browser);
    let seat = begin(cx, handle, &view, 2);
    keyboard_to(cx, handle, &view, shell);
    assert_eq!(arrive(cx, handle, &view, &seat, &say("and the padding")), Arrival::Kept);
    assert_eq!(kept(cx, &view, thread).as_deref(), Some("and the padding"));
    assert_eq!(draft(cx, &view, thread), "make this button smaller ", "the draft is as it was");
    // The person puts them in by hand, once they are back.
    put_in_by_hand(cx, handle, &view, thread);
    assert_eq!(draft(cx, &view, thread), "make this button smaller and the padding ");
    assert_eq!((held(cx, &view, thread).len(), kept(cx, &view, thread)), (1, None));
    assert_eq!(bytes(cx, &view, &[shell, thread, browser]), before, "no byte reached any program");
    assert!(ChatView::said_so().is_empty(), "nothing was sent: {:?}", ChatView::said_so());
}

#[gpui_kit::test]
fn words_said_after_the_click_and_before_the_element_has_come_are_kept_for_its_thread_and_put_in_beside_the_chip_by_hand(cx: &mut TestAppContext) {
    let _store = no_accounts("pick-note-8030");
    let (_guard, handle, view, _rx, _peer) = open_page(cx, 8030, true);
    let (shell, thread, browser) = (8030, 8031, 8032);
    let mut queue = watch(cx, &view);
    ChatView::forget_told();
    keyboard_to(cx, handle, &view, browser);
    click_an_element(cx, handle, &view);
    assert_eq!((held(cx, &view, thread).len(), draft(cx, &view, thread)), (0, String::new()), "the element has not come to the Thread yet");
    let before = bytes(cx, &view, &[shell, thread, browser]);
    // The person begins to talk at once: the pick is on its way to the Thread, which is where the words are for.
    let seat = begin(cx, handle, &view, 1);
    assert_eq!(seat.thread(), None);
    cx.update(|cx| assert!(view.read(cx).dictation_place_holds(&seat, cx), "the Thread that the element is on its way to is the place of the talk"));
    // The element comes while the talk is awaited, and the Thread has the keyboard.
    the_browser_answers(cx, &view);
    hand_over(cx, handle, &view, &mut queue);
    assert_eq!(front(cx, &view), thread);
    // The words are never written on a guess: the keyboard has moved since the talk began, so they wait over the field of the Thread.
    assert_eq!(arrive(cx, handle, &view, &seat, &say("make this button smaller")), Arrival::Kept);
    assert_eq!(kept(cx, &view, thread).as_deref(), Some("make this button smaller"));
    assert_eq!((held(cx, &view, thread).len(), draft(cx, &view, thread)), (1, String::new()), "the draft is as the pick left it");
    // Put in by hand, they stand beside the chip.
    put_in_by_hand(cx, handle, &view, thread);
    assert_eq!(draft(cx, &view, thread), "make this button smaller ");
    assert_eq!((held(cx, &view, thread).len(), kept(cx, &view, thread)), (1, None));
    assert_eq!(bytes(cx, &view, &[shell, thread, browser]), before, "no byte reached any program");
    assert!(ChatView::said_so().is_empty(), "nothing was sent: {:?}", ChatView::said_so());
}

#[gpui_kit::test]
fn a_talk_given_up_while_the_pick_is_on_its_way_leaves_nothing_and_the_next_one_is_written_beside_the_chip(cx: &mut TestAppContext) {
    let _store = no_accounts("pick-note-8035");
    let (_guard, handle, view, _rx, _peer) = open_page(cx, 8035, true);
    let (shell, thread, browser) = (8035, 8036, 8037);
    let mut queue = watch(cx, &view);
    ChatView::forget_told();
    keyboard_to(cx, handle, &view, browser);
    click_an_element(cx, handle, &view);
    let before = bytes(cx, &view, &[shell, thread, browser]);
    let first = begin(cx, handle, &view, 1);
    cx.update(|cx| view.update(cx, |ws, cx| ws.dictation_ends(&first, cx)));
    the_browser_answers(cx, &view);
    hand_over(cx, handle, &view, &mut queue);
    // A last word of the recognizer that comes after the talk was given up is nobody's.
    assert_eq!(arrive(cx, handle, &view, &first, &say("late words")), Arrival::Gone);
    assert_eq!((draft(cx, &view, thread), kept(cx, &view, thread)), (String::new(), None), "nothing is written and nothing is kept");
    // The person tries again, with the Thread in front: a talk of its own, written as any is.
    let again = begin(cx, handle, &view, 2);
    assert_eq!(arrive(cx, handle, &view, &again, &say("make this button smaller")), Arrival::Typed);
    assert_eq!(draft(cx, &view, thread), "make this button smaller ");
    assert_eq!(held(cx, &view, thread).len(), 1, "the chip is beside it");
    assert_eq!(bytes(cx, &view, &[shell, thread, browser]), before, "no byte reached any program");
    assert!(ChatView::said_so().is_empty());
}

#[gpui_kit::test]
fn words_said_while_inspect_or_area_waits_for_its_click_are_kept_for_the_thread_and_a_picker_put_away_leaves_the_browser_as_it_was(cx: &mut TestAppContext) {
    let _store = no_accounts("pick-note-8040");
    let (_guard, handle, view, _rx, _peer) = open_page(cx, 8040, true);
    let (shell, thread, browser) = (8040, 8041, 8042);
    ChatView::forget_told();
    keyboard_to(cx, handle, &view, browser);
    let before = bytes(cx, &view, &[shell, thread, browser]);
    // Inspect waits for the click: what is said is for the Thread that the element will come to, and nothing of it is in a draft yet, so it is kept over the field and not written.
    handle.update(cx, |_, window, cx| view.update(cx, |ws, cx| ws.toggle_browser_inspect(window, cx))).expect("the window is open");
    let seat = begin(cx, handle, &view, 1);
    assert_eq!(arrive(cx, handle, &view, &seat, &say("make this button smaller")), Arrival::Kept);
    assert_eq!(kept(cx, &view, thread).as_deref(), Some("make this button smaller"));
    assert_eq!((held(cx, &view, thread).len(), draft(cx, &view, thread)), (0, String::new()));
    // The person lets them go.
    let chat = chat_of(cx, &view, thread);
    assert!(cx.update(|cx| chat.update(cx, |chat, cx| chat.dismiss_kept_dictation(cx))), "there were words to let go of");
    assert_eq!(kept(cx, &view, thread), None);
    // Area waits for its drag, and it is the same.
    handle.update(cx, |_, window, cx| view.update(cx, |ws, cx| ws.toggle_browser_area(window, cx))).expect("the window is open");
    let seat = begin(cx, handle, &view, 2);
    assert_eq!(arrive(cx, handle, &view, &seat, &say("make it smaller")), Arrival::Kept);
    assert_eq!(kept(cx, &view, thread).as_deref(), Some("make it smaller"));
    // Area is put away with nothing picked: the Browser is what it was, and a talk has no place there again.
    handle.update(cx, |_, window, cx| view.update(cx, |ws, cx| ws.toggle_browser_area(window, cx))).expect("the window is open");
    let seat = begin(cx, handle, &view, 3);
    assert_eq!(arrive(cx, handle, &view, &seat, &say("make it bigger")), Arrival::Gone);
    assert_eq!(kept(cx, &view, thread).as_deref(), Some("make it smaller"), "what was kept is as it was");
    assert_eq!((held(cx, &view, thread).len(), draft(cx, &view, thread)), (0, String::new()));
    assert_eq!(bytes(cx, &view, &[shell, thread, browser]), before, "no byte reached any program");
    assert!(ChatView::said_so().is_empty());
}

#[gpui_kit::test]
fn a_comment_said_after_an_area_pick_goes_beside_the_two_attachments(cx: &mut TestAppContext) {
    let _store = no_accounts("pick-note-8050");
    let (_guard, handle, view, _rx, _peer) = open_page(cx, 8050, true);
    let (shell, thread, browser) = (8050, 8051, 8052);
    let mut queue = watch(cx, &view);
    ChatView::forget_told();
    show_the_page(cx, &view);
    keyboard_to(cx, handle, &view, browser);
    drag_a_part(cx, handle, &view);
    // The part is cut out away from the window's thread, and what comes of it is handed over by the window's task.
    cx.run_until_parked();
    // Area now gives a Thread the description and image as attachments, leaving room for the comment.
    hand_over(cx, handle, &view, &mut queue);
    let files = held(cx, &view, thread);
    assert_eq!(files.len(), 2);
    assert_eq!(front(cx, &view), thread, "the Thread has the keyboard once the part is in it");
    assert_eq!(draft(cx, &view, thread), String::new(), "the description stays out of the text field");
    let before = bytes(cx, &view, &[shell, thread, browser]);
    let seat = begin(cx, handle, &view, 1);
    assert_eq!(arrive(cx, handle, &view, &seat, &say("make it smaller")), Arrival::Typed);
    assert_eq!(draft(cx, &view, thread), "make it smaller ", "the comment has a line of its own below the part of the page");
    assert_eq!(held(cx, &view, thread), files);
    assert_eq!(bytes(cx, &view, &[shell, thread, browser]), before, "no byte reached any program");
    assert!(ChatView::said_so().is_empty(), "nothing was sent: {:?}", ChatView::said_so());
}

#[gpui_kit::test]
fn a_comment_said_with_the_page_in_front_again_goes_to_the_thread_that_took_the_part_of_the_page_and_to_no_other(cx: &mut TestAppContext) {
    let _store = no_accounts("pick-note-8060");
    let (_guard, handle, view, _rx, _peer) = open_page(cx, 8060, true);
    let (other, thread, browser) = (8060, 8061, 8062);
    make_a_thread(cx, &view, other);
    let mut queue = watch(cx, &view);
    ChatView::forget_told();
    show_the_page(cx, &view);
    keyboard_to(cx, handle, &view, browser);
    // The part goes to the first Thread of the order that the window delivers in, whichever it is.
    let holder = cx.update(|cx| view.read(cx).browser_deliver_targets(cx).first().map(|(pane, _)| *pane)).expect("a Thread to take the part");
    let bystander = if holder == thread { other } else { thread };
    drag_a_part(cx, handle, &view);
    cx.run_until_parked();
    // Area now gives a Thread the description and image as attachments, leaving room for the comment.
    hand_over(cx, handle, &view, &mut queue);
    let files = held(cx, &view, holder);
    assert_eq!(files.len(), 2);
    assert_eq!((draft(cx, &view, holder), draft(cx, &view, bystander)), (String::new(), String::new()));
    // The page has the keyboard again, and the person talks: the words are for the draft that holds the part.
    keyboard_to(cx, handle, &view, browser);
    let before = bytes(cx, &view, &[other, thread, browser]);
    let seat = begin(cx, handle, &view, 1);
    assert_eq!(arrive(cx, handle, &view, &seat, &say("make it smaller")), Arrival::Typed);
    assert_eq!(draft(cx, &view, holder), "make it smaller ");
    assert_eq!((draft(cx, &view, bystander), kept(cx, &view, bystander)), (String::new(), None), "the other Thread was given nothing");
    assert_eq!(bytes(cx, &view, &[other, thread, browser]), before, "no byte reached any program");
    assert!(ChatView::said_so().is_empty());
}

#[gpui_kit::test]
fn words_said_just_after_the_drag_of_area_are_kept_for_the_thread_and_put_in_below_the_part_when_it_has_come(cx: &mut TestAppContext) {
    let _store = no_accounts("pick-note-8070");
    let (_guard, handle, view, _rx, _peer) = open_page(cx, 8070, true);
    let (shell, thread, browser) = (8070, 8071, 8072);
    let mut queue = watch(cx, &view);
    ChatView::forget_told();
    show_the_page(cx, &view);
    keyboard_to(cx, handle, &view, browser);
    // The drag is over, and the part is being cut out: nothing is in the draft of the Thread yet.
    drag_a_part(cx, handle, &view);
    assert_eq!((held(cx, &view, thread).len(), draft(cx, &view, thread)), (0, String::new()));
    let before = bytes(cx, &view, &[shell, thread, browser]);
    let seat = begin(cx, handle, &view, 1);
    cx.run_until_parked();
    // Area now gives a Thread the description and image as attachments, leaving room for the comment.
    hand_over(cx, handle, &view, &mut queue);
    let files = held(cx, &view, thread);
    assert_eq!(files.len(), 2);
    assert_eq!(arrive(cx, handle, &view, &seat, &say("make it smaller")), Arrival::Kept, "the part was not in the draft when the talk began, and the words are not written on a guess");
    assert_eq!(kept(cx, &view, thread).as_deref(), Some("make it smaller"));
    assert_eq!(draft(cx, &view, thread), String::new(), "the draft is as the part left it");
    put_in_by_hand(cx, handle, &view, thread);
    assert_eq!(draft(cx, &view, thread), "make it smaller ", "below the part, on a line of its own");
    assert_eq!(kept(cx, &view, thread), None);
    assert_eq!(bytes(cx, &view, &[shell, thread, browser]), before, "no byte reached any program");
    assert!(ChatView::said_so().is_empty());
}

#[gpui_kit::test]
fn a_thread_that_was_handed_the_page_but_has_nothing_in_its_draft_now_has_no_comment_to_hold(cx: &mut TestAppContext) {
    let _store = no_accounts("pick-note-8080");
    let (_guard, handle, view, _rx, _peer) = open_page(cx, 8080, true);
    let (shell, thread, browser) = (8080, 8081, 8082);
    ChatView::forget_told();
    // The words of the page came to the Thread, and the message went (the draft is empty again): there is nothing left to comment on.
    cx.update(|cx| {
        view.update(cx, |ws, _| {
            let chat = ws.panes[&thread].chat.as_ref().expect("a Thread").entity_id();
            ws.browser.handing.handed(thread, chat);
        })
    });
    keyboard_to(cx, handle, &view, browser);
    let before = bytes(cx, &view, &[shell, thread, browser]);
    let seat = begin(cx, handle, &view, 1);
    assert_eq!(arrive(cx, handle, &view, &seat, &say("make it smaller")), Arrival::Gone, "an empty draft is no place for a comment on the page");
    assert_eq!((draft(cx, &view, thread), kept(cx, &view, thread)), (String::new(), None));
    assert_eq!(bytes(cx, &view, &[shell, thread, browser]), before, "not a byte of it reached a program");
    assert!(ChatView::said_so().is_empty());
}

#[gpui_kit::test]
fn with_no_thread_to_take_the_pick_the_words_have_no_place_whether_the_pick_is_on_its_way_or_was_copied(cx: &mut TestAppContext) {
    let _store = no_accounts("pick-note-8090");
    let (_guard, handle, view, _rx, _peer) = open_page(cx, 8090, false);
    let (first, second, browser) = (8090, 8091, 8092);
    let mut queue = watch(cx, &view);
    ChatView::forget_told();
    keyboard_to(cx, handle, &view, browser);
    click_an_element(cx, handle, &view);
    let before = bytes(cx, &view, &[first, second, browser]);
    // The element is on its way, and there is no Thread in the tab for it to come to.
    let seat = begin(cx, handle, &view, 1);
    assert_eq!(arrive(cx, handle, &view, &seat, &say("make this button smaller")), Arrival::Gone);
    // It was copied to the clipboard, as with no agent open, and the Browser is still what it was.
    the_browser_answers(cx, &view);
    hand_over(cx, handle, &view, &mut queue);
    keyboard_to(cx, handle, &view, browser);
    let seat = begin(cx, handle, &view, 2);
    assert_eq!(arrive(cx, handle, &view, &seat, &say("make this button smaller")), Arrival::Gone);
    assert_eq!(bytes(cx, &view, &[first, second, browser]), before, "no program of the window was typed into");
    assert!(ChatView::said_so().is_empty());
}

#[gpui_kit::test]
fn the_draft_of_an_inspected_element_and_its_comment_is_there_when_the_thread_is_opened_again(cx: &mut TestAppContext) {
    let _store = no_accounts("pick-note-8100");
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("pick-note-8100");
    let (_guard, handle, view, _rx, _peer) = open_page(cx, 8100, true);
    let (thread, browser) = (8101, 8102);
    let mut queue = watch(cx, &view);
    ChatView::forget_told();
    keyboard_to(cx, handle, &view, browser);
    click_an_element(cx, handle, &view);
    the_browser_answers(cx, &view);
    hand_over(cx, handle, &view, &mut queue);
    let seat = begin(cx, handle, &view, 1);
    assert_eq!(arrive(cx, handle, &view, &seat, &say("make this button smaller")), Arrival::Typed);
    // The window is opened again over the same program: the Thread is made anew, and its draft is read back with the chip that stands beside the words.
    let terminal = cx.update(|cx| view.read(cx).panes[&thread].terminal.clone());
    let theme = Theme::new(Appearance::Dark);
    let again = cx.update_window(handle, |_, window, cx| cx.new(|cx| ChatView::new(terminal.clone(), theme, "Menlo".into(), true, window, cx))).expect("the window is open");
    cx.update(|cx| {
        let chat = again.read(cx);
        assert_eq!(chat.draft(cx), "make this button smaller ", "the comment is read back");
        assert_eq!(chat.attached().len(), 1, "and the element is still beside it");
    });
    assert!(ChatView::said_so().is_empty(), "nothing was sent");
}
