//! The page of an assistant over the Thread (`chat_ui/assistant_space.rs`): where the Thread is an assistant's it shows the page in place of the list, with the field kept at the foot. A tab, a line and the
//! menu of the head are told to the window as asks, and a message that is written leaves the page for the Thread. What the page shows is asked of the window only while the page is drawn. No agent runs: the Thread
//! is told by hand and the window is a stand-in that only listens; the real window's side of the same asks is `workspace::delegate::tests::assistant_page`.

use super::composer_axis::drawn_in;
use super::edit_and_revert::click_named;
use super::*;
use crate::assistant_space::{Go, Need, Note, Space, Stand, Tab, Today, View};
use crate::chat_ui::{Addressee, SpaceAct, SpaceGiven};
use std::cell::{Cell, RefCell};
use std::rc::Rc;

fn hello() -> Vec<Event> {
    vec![Event::Hello { who: "Claude".into(), cwd: "/w".into(), ready: true, session: Some("s1".into()) }]
}

fn ada() -> Addressee {
    Addressee { name: "Ada".into(), role: Some("reviews diffs".into()), project: Some("cursio".into()), avatar: crate::mark::GLYPHS[0].1 }
}

fn line(key: &str, title: &str, stand: Stand) -> crate::assistant_space::Item {
    crate::assistant_space::Item { key: key.into(), title: title.into(), stand, at: 1_800_000_000, go: Go::Task(key.into()) }
}

/// A page of two tasks (one waits for the person, one is done) and a decision that was said yes to.
fn page() -> Rc<Space> {
    Rc::new(Space {
        assistant: "asst-1".into(),
        name: "Ada".into(),
        role: "reviews diffs".into(),
        project: "cursio".into(),
        avatar: crate::mark::GLYPHS[0].1,
        today: Today { line: "One thing needs you.".into(), items: vec![line("t1", "Check the parser", Stand::NeedsYou(Need::Answer))] },
        tasks: vec![line("t1", "Check the parser", Stand::NeedsYou(Need::Answer)), line("t2", "Update the notes", Stand::Done)],
        notes: vec![Note { key: "n1".into(), words: "Never touch the lockfile.".into(), waits: false, required: true, at: 1_800_000_000 }],
        ..Space::default()
    })
}

/// What a window of the page leaves for a test to look at: the asks that the Thread made, and how often the page was asked for (with and without its content wanted).
struct Heard {
    acts: Rc<RefCell<Vec<SpaceAct>>>,
    asked: Rc<Cell<(usize, usize)>>,
}

/// A Thread of Ada's, over a stand-in window that only listens; `saved` is how the person left the page the last time.
fn up(cx: &mut TestAppContext, saved: View) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<ChatView>, Heard) {
    let (guard, handle, _terminal, view) = chat_window(cx, true, hello());
    let heard = Heard { acts: Rc::new(RefCell::new(Vec::new())), asked: Rc::new(Cell::new((0, 0))) };
    let (acts, asked) = (heard.acts.clone(), heard.asked.clone());
    cx.update(|cx| {
        view.update(cx, |chat, _| {
            chat.set_addressee_source(Rc::new(|_| Some(ada())));
            chat.set_space_source(Rc::new(move |_, wanted| {
                let (with, without) = asked.get();
                asked.set(if wanted { (with + 1, without) } else { (with, without + 1) });
                Some(SpaceGiven { space: wanted.then(page), saved })
            }));
        });
        cx.subscribe(&view, move |_, event: &ChatEvent, _| {
            if let ChatEvent::AssistantSpace(act) = event {
                acts.borrow_mut().push(act.clone());
            }
        })
        .detach();
    });
    (guard, handle, view, heard)
}

fn drawn(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Vec<String> {
    cx.update_window(handle, |_, window, cx| drawn_in(window, cx, 900.0).into_keys().collect()).expect("the window is open")
}

fn press(cx: &mut TestAppContext, handle: AnyWindowHandle, name: &str) {
    cx.update_window(handle, |_, window, cx| click_named(window, cx, name)).expect("the window is open");
}

fn view_of(cx: &mut TestAppContext, view: &Entity<ChatView>) -> View {
    cx.update(|cx| view.read(cx).space_view())
}

#[gpui_kit::test]
fn the_page_stands_in_place_of_the_list_and_the_field_stays_at_the_foot(cx: &mut TestAppContext) {
    let (_guard, handle, _view, _heard) = up(cx, View::default());
    let names = drawn(cx, handle);
    for wanted in ["assistant-space", "assistant-space-tab-overview", "assistant-space-tab-tasks", "assistant-space-tab-memory", "assistant-space-tab-history", "chat-addressee", "chat-field"] {
        assert!(names.iter().any(|name| name == wanted), "{wanted} is drawn; what is: {names:?}");
    }
}

#[gpui_kit::test]
fn a_thread_that_has_said_nothing_has_the_page_and_none_of_the_empty_room(cx: &mut TestAppContext) {
    let (_guard, handle, view, _heard) = up(cx, View::default());
    assert!(cx.update(|cx| view.read(cx).states.read(cx).plain_fresh(cx)), "nothing was said in this Thread: it is the plain empty room that offers a start");
    let names = drawn(cx, handle);
    assert!(names.iter().any(|name| name == "assistant-space"), "the page is drawn over the empty room: {names:?}");
    for room in ["chat-new-agent", "chat-new-folder", "chat-new-where"] {
        assert!(!names.iter().any(|name| name == room), "{room} hangs over the field of the empty room and the page has none: {names:?}");
    }
    assert!(names.iter().any(|name| name == "chat-field"), "the field stays: {names:?}");
}

#[gpui_kit::test]
fn a_thread_that_is_no_assistants_has_no_page(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, hello());
    let names = drawn(cx, handle);
    assert!(!names.iter().any(|name| name.starts_with("assistant-space")), "no page where nobody is addressed: {names:?}");
}

#[gpui_kit::test]
fn a_tab_that_is_pressed_shows_the_tasks_that_the_count_says_and_is_told_to_the_window(cx: &mut TestAppContext) {
    let (_guard, handle, view, heard) = up(cx, View::default());
    drawn(cx, handle);
    press(cx, handle, "assistant-space-tab-tasks");
    assert_eq!(view_of(cx, &view), View { tab: Tab::Tasks, away: false });
    assert_eq!(heard.acts.borrow().last(), Some(&SpaceAct::Viewed(View { tab: Tab::Tasks, away: false })), "the window keeps the tab for this assistant");
    let rows = drawn(cx, handle).into_iter().filter(|name| name.starts_with("assistant-space-task-")).count();
    assert_eq!(rows, page().task_count(), "the Tasks tab lists as many tasks as it counts");
}

#[gpui_kit::test]
fn a_line_that_is_pressed_asks_the_window_to_go_where_it_leads_and_the_page_stays_until_it_has(cx: &mut TestAppContext) {
    let (_guard, handle, view, heard) = up(cx, View::default());
    drawn(cx, handle);
    press(cx, handle, "assistant-space-today-0");
    assert_eq!(heard.acts.borrow().last(), Some(&SpaceAct::Open(Go::Task("t1".into()))), "the line names the task, and the window reads the record again at the press");
    press(cx, handle, "assistant-space-memory-all");
    assert_eq!(heard.acts.borrow().last(), Some(&SpaceAct::Open(Go::Decisions)), "all the decisions are the card that already is");
    assert!(!view_of(cx, &view).away, "only the window, once it has gone there, takes the person off the page");
}

#[gpui_kit::test]
fn a_message_that_is_written_leaves_the_page_for_the_thread_and_the_page_is_not_read_while_the_thread_shows(cx: &mut TestAppContext) {
    let (_guard, handle, view, heard) = up(cx, View::default());
    drawn(cx, handle);
    assert!(heard.asked.get().0 > 0, "the page is read while it is drawn");
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| view.type_text("hello", window, cx));
        window.press("enter", cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    assert_eq!(view_of(cx, &view), View { tab: Tab::Overview, away: true }, "the message goes on in this Thread: the page gave way to it");
    assert_eq!(heard.acts.borrow().last(), Some(&SpaceAct::Viewed(View { tab: Tab::Overview, away: true })), "and the window keeps that");
    let names = drawn(cx, handle);
    assert!(!names.iter().any(|name| name == "assistant-space"), "the page is not drawn over the Thread: {names:?}");
    let (with, _) = heard.asked.get();
    drawn(cx, handle);
    drawn(cx, handle);
    assert_eq!(heard.asked.get().0, with, "what the page shows is not asked for while the Thread is shown");
}

#[gpui_kit::test]
fn how_the_person_left_the_page_comes_back_when_the_thread_is_first_drawn(cx: &mut TestAppContext) {
    let (_guard, handle, view, _heard) = up(cx, View { tab: Tab::Memory, away: false });
    let names = drawn(cx, handle);
    assert_eq!(view_of(cx, &view), View { tab: Tab::Memory, away: false }, "the tab that was left");
    assert!(names.iter().any(|name| name == "assistant-space-note-0"), "the decisions are what it shows: {names:?}");
}

#[gpui_kit::test]
fn a_thread_that_was_left_for_the_conversation_comes_back_in_it(cx: &mut TestAppContext) {
    let (_guard, handle, view, _heard) = up(cx, View { tab: Tab::Tasks, away: true });
    let names = drawn(cx, handle);
    assert_eq!(view_of(cx, &view), View { tab: Tab::Tasks, away: true });
    assert!(!names.iter().any(|name| name == "assistant-space"), "the conversation is what shows: {names:?}");
}
