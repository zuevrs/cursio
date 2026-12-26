//! The page of an assistant over the Thread (`chat_ui/assistant_space.rs`): where the Thread is an assistant's it shows the page in place of the list, without the conversation field. A tab, a line and the
//! menu of the head are told to the window as asks, and a message that is written leaves the page for the Thread. What the page shows is asked of the window only while the page is drawn. No agent runs: the Thread
//! is told by hand and the window is a stand-in that only listens; the real window's side of the same asks is `workspace::delegate::tests::assistant_page`.

use super::composer_axis::drawn_in;
use super::edit_and_revert::click_named;
use super::send_recovery::{all_notes, said_count};
use super::*;
use crate::assistant_space::{Go, Need, Note, Space, Stand, Tab, Today, View};
use crate::chat::Input;
use crate::chat_ui::{Addressee, SpaceAct, SpaceGiven};
use crate::scrollsave::{self, ChatDraft};
use std::cell::{Cell, RefCell};
use std::rc::Rc;

fn hello() -> Vec<Event> {
    vec![Event::Hello { who: "Claude".into(), cwd: "/w".into(), ready: true, session: Some("s1".into()) }]
}

fn ada() -> Addressee {
    Addressee { name: "Ada".into(), role: Some("reviews diffs".into()), project: Some("cursio".into()), avatar: crate::mark::GLYPHS[0].1 }
}

fn line(key: &str, title: &str, stand: Stand) -> crate::assistant_space::Item {
    crate::assistant_space::Item { executor: "Codex".into(), caller: None, key: key.into(), title: title.into(), stand, at: 1_800_000_000, go: Go::Task(key.into()) }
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

/// A page of an assistant that has done and kept nothing yet.
fn empty_page() -> Rc<Space> {
    Rc::new(Space {
        assistant: "asst-1".into(),
        name: "Ada".into(),
        role: "reviews diffs".into(),
        project: "cursio".into(),
        avatar: crate::mark::GLYPHS[0].1,
        ..Space::default()
    })
}

/// A Thread of Ada's, over a stand-in window that only listens; `saved` is how the person left the page the last time.
fn up(cx: &mut TestAppContext, saved: View) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<ChatView>, Heard) {
    up_with(cx, saved, page)
}

/// `up`, with the page that `made` gives.
fn up_with(cx: &mut TestAppContext, saved: View, made: fn() -> Rc<Space>) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<ChatView>, Heard) {
    let (guard, handle, _terminal, view) = chat_window(cx, true, hello());
    let heard = Heard { acts: Rc::new(RefCell::new(Vec::new())), asked: Rc::new(Cell::new((0, 0))) };
    let (acts, asked) = (heard.acts.clone(), heard.asked.clone());
    cx.update(|cx| {
        view.update(cx, |chat, _| {
            chat.set_addressee_source(Rc::new(|_| Some(ada())));
            chat.set_space_source(Rc::new(move |_, wanted| {
                let (with, without) = asked.get();
                asked.set(if wanted { (with + 1, without) } else { (with, without + 1) });
                Some(SpaceGiven { target: None, space: wanted.then(made), saved })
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
fn the_page_keeps_the_thread_field_out_of_home(cx: &mut TestAppContext) {
    let (_guard, handle, _view, _heard) = up(cx, View::default());
    let names = drawn(cx, handle);
    // The field only belongs to the conversation, including when a draft is waiting.
    assert!(!names.iter().any(|name| name == "chat-field"));
    // The page carries the name itself. Only the conversation needs the separate addressee.
    assert!(!names.iter().any(|name| name == "chat-addressee"));
    for wanted in ["assistant-space", "assistant-space-tab-overview", "assistant-space-tab-tasks", "assistant-space-tab-memory", "assistant-space-tab-history", "assistant-space-name"] {
        assert!(names.iter().any(|name| name == wanted), "{wanted} is drawn; what is: {names:?}");
    }
}

#[gpui_kit::test]
fn the_assistant_can_return_to_the_thread_from_memory_without_sending(cx: &mut TestAppContext) {
    let (_guard, handle, view, _heard) = up(cx, View::default());
    drawn(cx, handle);
    press(cx, handle, "assistant-space-tab-memory");
    let before = view_of(cx, &view);
    press(cx, handle, "assistant-space-open-thread");
    assert!(!drawn(cx, handle).iter().any(|name| name == "assistant-space"));
    assert_eq!(view_of(cx, &view), View { away: true, ..before });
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
    assert!(!names.iter().any(|name| name == "chat-field"), "home has no field: {names:?}");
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
fn filtering_tasks_keeps_the_original_operation_and_reset_restores_the_list(cx: &mut TestAppContext) {
    let (_guard, handle, _, heard) = up(cx, View::default());
    drawn(cx, handle);
    press(cx, handle, "assistant-space-tab-tasks");
    press(cx, handle, "assistant-tasks-filter-done");
    let names = drawn(cx, handle);
    assert!(!names.iter().any(|name| name == "assistant-space-task-0"));
    press(cx, handle, "assistant-space-task-1");
    assert_eq!(heard.acts.borrow().last(), Some(&SpaceAct::Open(Go::Task("t2".into()))));
    press(cx, handle, "assistant-tasks-filter-needs");
    assert!(!drawn(cx, handle).iter().any(|name| name == "assistant-space-task-1"));
    press(cx, handle, "assistant-tasks-filter-all");
    assert_eq!(drawn(cx, handle).iter().filter(|name| name.starts_with("assistant-space-task-")).count(), 2);
}

#[gpui_kit::test]
fn returning_from_the_caller_twice_keeps_the_filtered_task_ids(cx: &mut TestAppContext) {
    let (_guard, handle, view, heard) = up(cx, View::default());
    drawn(cx, handle);
    press(cx, handle, "assistant-space-tab-tasks");
    press(cx, handle, "assistant-tasks-filter-done");
    let operations = |names: Vec<String>| {
        let mut keys: Vec<_> = names.into_iter().filter(|name| name.starts_with("assistant-space-task-")).collect();
        keys.sort();
        keys
    };
    let filtered = operations(drawn(cx, handle));
    assert!(!filtered.is_empty() && filtered.len() < page().task_count());
    for _ in 0..2 {
        cx.update(|cx| view.update(cx, |chat, cx| chat.leave_for_task(cx)));
        drawn(cx, handle);
        assert!(cx.update(|cx| view.read(cx).task_returns()));
        cx.update(|cx| view.update(cx, |chat, cx| chat.show_space(cx)));
        assert_eq!(operations(drawn(cx, handle)), filtered);
        assert!(!cx.update(|cx| view.read(cx).task_returns()));
        press(cx, handle, &filtered[0]);
        assert!(matches!(heard.acts.borrow().last(), Some(SpaceAct::Open(Go::Task(_)))));
    }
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
fn a_suggestion_can_be_reviewed_from_today_before_any_rule_is_kept(cx: &mut TestAppContext) {
    let (_guard, handle, _view, heard) = up_with(cx, View::default(), || {
        let mut space = empty_page();
        let page = Rc::make_mut(&mut space);
        let mut suggestion = line("n1", "Check the path", Stand::NeedsYou(Need::Yes));
        suggestion.go = Go::Decisions;
        page.notes.push(Note { key: suggestion.key.clone(), words: suggestion.title.clone(), waits: true, required: false, at: suggestion.at });
        page.today.items.push(suggestion);
        space
    });
    let names = drawn(cx, handle);
    assert!(!names.iter().any(|name| name.starts_with("assistant-space-pinned-")));
    press(cx, handle, "assistant-space-today-0");
    assert_eq!(heard.acts.borrow().last(), Some(&SpaceAct::Open(Go::Decisions)));
    press(cx, handle, "assistant-space-tab-memory");
    assert!(drawn(cx, handle).iter().any(|name| name == "assistant-space-memory-add"));
}

#[gpui_kit::test]
fn the_memory_tab_draws_a_way_to_add_where_nothing_is_kept_and_it_asks_for_the_card_of_the_decisions(cx: &mut TestAppContext) {
    let (_guard, handle, view, heard) = up_with(cx, View { tab: Tab::Memory, away: false }, empty_page);
    let names = drawn(cx, handle);
    assert!(!names.iter().any(|name| name.starts_with("assistant-space-note-")), "nothing is kept: {names:?}");
    assert!(names.iter().any(|name| name == "assistant-space-memory-add"), "the way to a first decision is drawn where nothing is kept: {names:?}");
    press(cx, handle, "assistant-space-memory-add");
    assert_eq!(heard.acts.borrow().last(), Some(&SpaceAct::Open(Go::Decisions)), "it is the card of the decisions that already is, and no other");
    assert_eq!(view_of(cx, &view), View { tab: Tab::Memory, away: false }, "the person stays on the tab until the window has gone there");
}

#[gpui_kit::test]
fn the_way_to_add_stands_on_the_memory_tab_beside_the_decisions_and_the_overview_keeps_its_own_control(cx: &mut TestAppContext) {
    let (_guard, handle, _view, _heard) = up(cx, View { tab: Tab::Memory, away: false });
    let names = drawn(cx, handle);
    assert!(names.iter().any(|name| name == "assistant-space-note-0"), "a decision is kept: {names:?}");
    assert!(names.iter().any(|name| name == "assistant-space-memory-add"), "and the way to add the next one stands beside it: {names:?}");
    assert!(!names.iter().any(|name| name == "assistant-space-memory-all"), "View all is the Overview's, where Memory is a few lines of it: {names:?}");
    press(cx, handle, "assistant-space-tab-overview");
    let names = drawn(cx, handle);
    assert!(names.iter().any(|name| name == "assistant-space-memory-all"), "the Overview has its control as it had: {names:?}");
    assert!(!names.iter().any(|name| name == "assistant-space-memory-add"), "and Add is the tab's: {names:?}");
}

#[gpui_kit::test]
fn a_message_that_is_written_leaves_the_page_for_the_thread_and_the_page_is_not_read_while_the_thread_shows(cx: &mut TestAppContext) {
    let (_guard, handle, view, heard) = up(cx, View::default());
    drawn(cx, handle);
    assert!(heard.asked.get().0 > 0, "the page is read while it is drawn");
    press(cx, handle, "assistant-space-open-thread");
    press(cx, handle, "chat-field");
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| view.type_text("hello", window, cx));
        window.press("enter", cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    assert_eq!(view_of(cx, &view), View { tab: Tab::Overview, away: true }, "the message goes on in this Thread: the page gave way to it");
    assert_eq!(heard.acts.borrow().last(), Some(&SpaceAct::Viewed(View { tab: Tab::Overview, away: true })), "and the window keeps that");
    let names = drawn(cx, handle);
    assert!(names.iter().any(|name| name == "chat-addressee"));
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

fn text(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

/// The notes of the Thread that name `file`: what the Thread says of the files in these tests.
fn said_of(terminal: &Entity<Terminal>, file: &str, cx: &App) -> Vec<String> {
    all_notes(terminal, cx).into_iter().filter(|line| line.contains(file)).collect()
}

/// Ada's Thread after a start again: the draft that was kept comes back with its words and a card for each of two files that share the name `name` and are not there, and the page stands in front of the
/// Thread. The files are the paths that the cards have.
fn restarted_with_twins(cx: &mut TestAppContext, drafts: &Path, name: &str) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<ChatView>, Heard, [PathBuf; 2]) {
    let (guard, handle, view, heard) = up(cx, View::default());
    let (first, second) = (crate::testkit::scratch::fresh("space-twin-a"), crate::testkit::scratch::fresh("space-twin-b"));
    let twins = [first.join(name), second.join(name)];
    let keys = cx.update(|cx| view.read(cx).current_draft_keys(cx));
    scrollsave::write_chat_draft_in(drafts, &keys, &ChatDraft { text: "look at both".into(), files: twins.iter().map(|path| text(path)).collect(), ..Default::default() }).unwrap();
    drawn(cx, handle);
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.draft_keys.clear();
            view.draft_restore(window, cx);
        });
    })
    .expect("the window is open");
    (guard, handle, view, heard, twins)
}

/// Return in the field, as it is pressed on the page.
fn send(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>) {
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.send(window, cx))).expect("the window is open");
}

/// The person goes back to the page, and it is drawn.
fn back_to_the_page(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>) {
    cx.update(|cx| view.update(cx, |view, cx| view.show_space(cx)));
    let names = drawn(cx, handle);
    assert!(names.iter().any(|name| name == "assistant-space"), "the page is what shows again: {names:?}");
}

#[gpui_kit::test]
fn a_press_that_two_files_that_are_not_there_refuse_gives_the_page_way_to_one_refusal_and_keeps_the_draft(cx: &mut TestAppContext) {
    let drafts = crate::testkit::scrollsave::use_test_draft_dir("space-refusal-same");
    let (_guard, handle, view, heard, twins) = restarted_with_twins(cx, drafts.path(), "same.png");
    let terminal = cx.update(|cx| view.read(cx).terminal.clone());
    let both = [text(&twins[0]), text(&twins[1])];
    let names = drawn(cx, handle);
    assert!(names.iter().any(|name| name == "assistant-space"), "after the start the page is what shows: {names:?}");
    assert_eq!(cx.update(|cx| view.read(cx).attached()), both, "both cards came back");
    // Return on the page: nothing goes, and the Thread, which holds the refusal, is what shows. It is said once for the two files, which have one name.
    forget_told();
    send(cx, handle, &view);
    assert_eq!(said_count(), 0, "nothing was said to the agent");
    assert_eq!(view_of(cx, &view), View { tab: Tab::Overview, away: true }, "the page gave way to the Thread that holds the refusal");
    assert_eq!(heard.acts.borrow().last(), Some(&SpaceAct::Viewed(View { tab: Tab::Overview, away: true })), "and the window keeps that");
    assert_eq!(cx.update(|cx| said_of(&terminal, "same.png", cx).len()), 1, "the Thread says that the file is not there, once");
    cx.update(|cx| {
        let field = view.read(cx);
        assert_eq!((field.draft(cx).as_str(), field.attached()), ("look at both", both.to_vec()), "the words and both cards stay as they were");
        assert!(both.iter().all(|path| field.is_missing(path)), "and both are still the cards of files that are not there");
    });
    let names = drawn(cx, handle);
    assert!(!names.iter().any(|name| name == "assistant-space"), "the page is not drawn over the Thread: {names:?}");
    assert!(names.iter().any(|name| name.strip_prefix("chat-note-").is_some_and(|rest| rest.bytes().all(|byte| byte.is_ascii_digit()))), "and the refusal is drawn in it: {names:?}");
    // The person goes back to the page and presses again: it is the one refusal still, and the page gives way again.
    back_to_the_page(cx, handle, &view);
    send(cx, handle, &view);
    assert_eq!(said_count(), 0);
    assert!(view_of(cx, &view).away, "the page gave way again");
    assert_eq!(cx.update(|cx| said_of(&terminal, "same.png", cx).len()), 1, "a second press does not say it twice");
    // The first card is taken off: the other has the same name and is not there either, so the refusal stays until the last of them is gone.
    cx.update(|cx| {
        view.update(cx, |view, cx| view.detach(0, cx));
        assert_eq!(said_of(&terminal, "same.png", cx).len(), 1, "the refusal stays while a card of that name is left");
        view.update(cx, |view, cx| view.detach(0, cx));
        assert!(said_of(&terminal, "same.png", cx).is_empty(), "and goes with the last card");
        assert_eq!(view.read(cx).draft(cx), "look at both", "the words stay");
    });
}

#[gpui_kit::test]
fn files_that_are_back_when_the_press_is_made_from_the_page_go_with_the_message_and_take_the_refusal_along(cx: &mut TestAppContext) {
    let drafts = crate::testkit::scrollsave::use_test_draft_dir("space-refusal-back");
    let (_guard, handle, view, _heard, twins) = restarted_with_twins(cx, drafts.path(), "same.txt");
    let terminal = cx.update(|cx| view.read(cx).terminal.clone());
    let both = [text(&twins[0]), text(&twins[1])];
    forget_told();
    send(cx, handle, &view);
    assert_eq!((said_count(), cx.update(|cx| said_of(&terminal, "same.txt", cx).len())), (0, 1), "the first press is refused, and said once");
    // One of the two is back on the disk: the press from the page finds it, the other is still the one refusal, and nothing goes.
    std::fs::write(&twins[0], "one\n").unwrap();
    back_to_the_page(cx, handle, &view);
    send(cx, handle, &view);
    assert_eq!(said_count(), 0, "nothing goes while a file of the field is not there");
    assert!(view_of(cx, &view).away, "and the Thread is what shows");
    assert_eq!(cx.update(|cx| said_of(&terminal, "same.txt", cx).len()), 1, "the refusal is one line still");
    cx.update(|cx| {
        let field = view.read(cx);
        assert_eq!(field.attached(), both, "the cards are where they were, none twice");
        assert!(!field.is_missing(&both[0]) && field.is_missing(&both[1]), "the file that is back is a file, the other is still not there");
    });
    // The other is back too: the press from the page goes with both files, and the refusal is gone from the Thread.
    std::fs::write(&twins[1], "two\n").unwrap();
    back_to_the_page(cx, handle, &view);
    send(cx, handle, &view);
    let said: Vec<Input> = said_so().into_iter().filter(|input| matches!(input, Input::Say { .. })).collect();
    assert_eq!(said, [Input::Say { text: "look at both".into(), files: both.to_vec() }], "the message goes once, with both files");
    assert!(view_of(cx, &view).away, "and the Thread is what shows");
    assert!(cx.update(|cx| said_of(&terminal, "same.txt", cx).is_empty()), "nothing is said of a file that is not there any more");
}

#[gpui_kit::test]
fn history_search_finds_the_callers_thread_without_sending_the_query(cx: &mut TestAppContext) {
    fn talks() -> Rc<Space> {
        let mut space = page();
        let data = Rc::make_mut(&mut space);
        for id in 0..6 {
            data.chats.push(crate::assistant_space::Chat {
                binding: format!("binding-{id}"), title: format!("Review {id}"), project: "app".into(), agent: "Claude".into(), at: None, here: id == 0, retired: id != 0,
            });
        }
        data.tasks[0].caller = Some("binding-5".into());
        space
    }
    let (_guard, handle, view, heard) = up_with(cx, View { tab: Tab::History, away: false }, talks);
    drawn(cx, handle);
    press(cx, handle, "assistant-history-search");
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| view.type_text("PARSER codex", window, cx));
        window.press("enter", cx);
        window.render_frame(cx);
    }).unwrap();
    let names = drawn(cx, handle);
    assert!(names.iter().any(|name| name == "assistant-history-chat-5"), "{names:?}");
    assert!(names.iter().any(|name| name == "assistant-history-task-0"));
    assert!(!names.iter().any(|name| name == "assistant-history-chat-0" || name == "assistant-history-task-1"));
    assert!(!view_of(cx, &view).away);
    press(cx, handle, "assistant-history-task-0");
    assert_eq!(heard.acts.borrow().last(), Some(&SpaceAct::Open(Go::Task("t1".into()))));
    press(cx, handle, "assistant-history-chat-5");
    assert_eq!(heard.acts.borrow().last(), Some(&SpaceAct::Open(Go::Conversation("binding-5".into()))));
    press(cx, handle, "assistant-history-clear");
    assert!(!drawn(cx, handle).iter().any(|name| name.starts_with("assistant-history-chat-")));
}

#[gpui_kit::test]
fn history_folds_only_the_recorded_callers_tasks(cx: &mut TestAppContext) {
    fn talks() -> Rc<Space> {
        let mut space = page();
        let data = Rc::make_mut(&mut space);
        for (task, binding) in data.tasks.iter_mut().zip(["first", "second"]) {
            data.chats.push(crate::assistant_space::Chat {
                binding: binding.into(), title: binding.into(), project: "app".into(), agent: "Claude".into(),
                at: None, here: false, retired: false,
            });
            task.title = "Review".into();
            task.caller = Some(binding.into());
        }
        data.tasks.push(line("orphan", "Review", Stand::Done));
        space
    }
    let (_guard, handle, view, heard) = up_with(cx, View { tab: Tab::History, away: false }, talks);
    drawn(cx, handle);
    let search = |cx: &mut TestAppContext, words: &str| {
        press(cx, handle, "assistant-history-search");
        cx.update_window(handle, |_, window, cx| {
            view.update(cx, |chat, cx| chat.type_text(words, window, cx));
            window.render_frame(cx);
        }).unwrap();
        drawn(cx, handle)
    };
    assert!(search(cx, "Review").contains(&"assistant-history-task-0".to_string()));
    let before = heard.acts.borrow().len();
    press(cx, handle, "assistant-history-toggle-first");
    assert_eq!(heard.acts.borrow().len(), before);
    let names = drawn(cx, handle);
    assert!(!names.iter().any(|name| name == "assistant-history-task-0"));
    assert!(names.iter().any(|name| name == "assistant-history-task-1"));
    assert!(names.iter().any(|name| name == "assistant-history-task-2"));
    press(cx, handle, "assistant-history-task-1");
    assert_eq!(heard.acts.borrow().last(), Some(&SpaceAct::Open(Go::Task("t2".into()))));
    press(cx, handle, "assistant-history-toggle-first");
    press(cx, handle, "assistant-history-task-0");
    assert_eq!(heard.acts.borrow().last(), Some(&SpaceAct::Open(Go::Task("t1".into()))));
    press(cx, handle, "assistant-history-toggle-first");
    press(cx, handle, "assistant-history-clear");
    assert!(search(cx, "Review").iter().any(|name| name == "assistant-history-task-0"));
}

#[gpui_kit::test]
fn starting_a_task_twice_and_requesting_a_new_conversation_preserve_the_unsent_draft(cx: &mut TestAppContext) {
    let (_guard, handle, view, heard) = up_with(cx, View::default(), empty_page);
    drawn(cx, handle);
    let draft = |cx: &mut TestAppContext| cx.update(|cx| view.read(cx).composer.read(cx).value().to_string());
    press(cx, handle, "assistant-space-assign");
    assert!(view_of(cx, &view).away);
    let started = draft(cx);
    assert!(!started.is_empty());
    back_to_the_page(cx, handle, &view);
    press(cx, handle, "assistant-space-assign");
    assert_eq!(draft(cx), started);
    back_to_the_page(cx, handle, &view);
    press(cx, handle, "assistant-space-new");
    assert_eq!(heard.acts.borrow().last(), Some(&SpaceAct::NewConversation));
    assert_eq!(draft(cx), started);
    assert!(!view_of(cx, &view).away);
}
