//! The head of the roster over a Manager's field (`build214` t1 and t2): while its list is shut it names the question that was asked last, and two helpers that are done
//! give it `Close done`. A real window of GPUI's test context; the window is told the roster by hand and no agent runs. The press of the word is what the Thread tells the
//! window (`ChatEvent::FamilyCloseDone`): what the window does with it is tested where the window is (`workspace/overview/family_close_done_tests.rs`).

use super::composer_and_bar::frames_of;
use super::foot_height::frames_with_card;
use super::mentions_and_drafts::click_on;
use super::report_row::press;
use super::*;
use crate::family::{Bar, Kin};
use crate::rail::Look;
use std::cell::RefCell;
use std::rc::Rc;

fn kin(pane: u32, name: &str, look: Look, said: Option<&str>) -> Kin {
    Kin { pane, name: name.into(), look, said: said.map(str::to_string), offers: None, how: None, mark: None, held: None }
}

fn tell(view: &Entity<ChatView>, kids: Vec<Kin>, cx: &mut App) {
    let bar = Bar::new(kids, None);
    view.update(cx, |view, cx| {
        view.set_family_source(Rc::new(move |_| bar.clone()));
        cx.notify();
    });
}

fn size_to(window: &mut Window, cx: &mut App, width: f32) {
    window.resize(gpui_kit::size(px(width), px(900.0)));
    window.bounds_changed(cx);
    for _ in 0..3 {
        window.render_frame(cx);
    }
}

/// What the Thread asked of the window, in words, in the order it asked.
fn listen_for_the_head(cx: &mut TestAppContext, view: &Entity<ChatView>) -> (Rc<RefCell<Vec<String>>>, gpui_kit::Subscription) {
    let heard = Rc::new(RefCell::new(Vec::<String>::new()));
    let log = heard.clone();
    let listening = cx.update(|cx| {
        cx.subscribe(view, move |_, event: &ChatEvent, _| match event {
            ChatEvent::FamilyCloseDone(panes) => log.borrow_mut().push(format!("close done {panes:?}")),
            ChatEvent::FamilyOpen(pane) => log.borrow_mut().push(format!("open {pane}")),
            _ => {}
        })
    });
    (heard, listening)
}

fn words_of_the_head(view: &Entity<ChatView>, cx: &mut App) -> String {
    let lines = view.read(cx).family_describe(cx);
    lines.iter().find_map(|line| line.strip_prefix("family bar: ")).unwrap_or_default().to_string()
}

fn two_done_and_one_at_work() -> Vec<Kin> {
    vec![kin(4, "builder", Look::Done, Some("Settings page written")), kin(5, "scout", Look::Done, Some("Found the three call sites")), kin(6, "fixer", Look::Working, Some("Fixing the build"))]
}

#[gpui_kit::test]
fn two_helpers_that_are_done_give_the_head_close_done_and_a_press_names_them_and_leaves_the_list_open(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    let (heard, _listening) = listen_for_the_head(cx, &view);
    cx.update_window(handle, |_, window, cx| {
        size_to(window, cx, 900.0);
        // One that is done: its row has its own Close of the window; the head has nothing to close for it.
        tell(&view, vec![kin(4, "builder", Look::Done, Some("Settings page written")), kin(6, "fixer", Look::Working, None)], cx);
        let boxes = frames_with_card(window, cx, &view, "chat-foot-chip-agents");
        assert!(!boxes.contains_key("chat-family-close-done"), "one done helper has no Close done: {:?}", boxes.keys().filter(|name| name.starts_with("chat-family")).collect::<Vec<_>>());
        // Two that are done, and one that is not: it names the two, in the order the roster has them.
        tell(&view, two_done_and_one_at_work(), cx);
        let boxes = frames_of(window, cx);
        let (pill, close) = (boxes["chat-family-pill"], boxes["chat-family-close-done"]);
        assert!(close.0 > pill.0 + pill.2 / 2.0 && close.0 + close.2 <= pill.0 + pill.2, "Close done is at the right end of the head: {close:?} in {pill:?}");
        assert!(close.1 >= pill.1 - 0.5 && close.1 + close.3 <= pill.1 + pill.3 + 0.5, "and inside the head, which is no taller for it: {close:?} in {pill:?}");
    })
    .unwrap();
    press(cx, handle, "chat-family-close-done");
    assert_eq!(*heard.borrow(), ["close done [4, 5]"], "the press names the panes that are done and nothing else");
    // A press on the word is not a press on the head: the list stays open.
    cx.update_window(handle, |_, window, cx| assert!(frames_of(window, cx).contains_key("chat-family-list"), "the list is still open after the press")).unwrap();
}

#[gpui_kit::test]
fn a_shut_list_names_who_asked_last_and_what_and_the_open_list_says_the_counts(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    cx.update_window(handle, |_, window, cx| {
        size_to(window, cx, 900.0);
        let mut reviewer = kin(4, "reviewer", Look::Waiting, Some("Run the tests before I merge?"));
        reviewer.held = Some(20);
        tell(&view, vec![reviewer, kin(5, "fixer", Look::Error, Some("Build failed")), kin(6, "builder", Look::Working, None)], cx);
        frames_with_card(window, cx, &view, "chat-foot-chip-agents");
        assert_eq!(words_of_the_head(&view, cx), "3 agents started \u{b7} 1 working, 1 needs you, 1 failed");
        // The head is pressed: the list is shut and the head says whose question waits.
        click_on(window, cx, "chat-family-pill");
        frames_of(window, cx);
        assert_eq!(words_of_the_head(&view, cx), "3 agents started \u{b7} reviewer asks: Run the tests before I merge?");
        // The same press opens the list again, and the head is the counts.
        click_on(window, cx, "chat-family-pill");
        frames_of(window, cx);
        assert_eq!(words_of_the_head(&view, cx), "3 agents started \u{b7} 1 working, 1 needs you, 1 failed");
    })
    .unwrap();
}
