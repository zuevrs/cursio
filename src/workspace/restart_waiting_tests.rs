//! The messages that wait in the queue of a Thread when it is started again from an earlier message, by the arrow under the message or by Send in the box that edits it. The queue is the old
//! session's own and the new session knows none of it, and the cut of the list that comes first takes the rows of the queue with it (`ChatEvent::RestartFrom`). A turn that failed holds the
//! messages said behind it, and the agent is then no longer at work, so the Thread can be taken back: what was sent must not be lost with the old pane. It comes back in the field of the Thread
//! that takes its place, in front of what is written, with its files, as it does after a switch of agent (`Workspace::restart_pane_from`, `ChatView::take_back_waiting`), and nothing of it is
//! said to the new agent. The panes are stand-ins and no agent runs: the Thread is told what a session would tell it, and the arrow and the edit are pressed in the Thread's own view.

use super::limit_continue_window_tests::settle;
use super::switch_unwritten_tests::{command_of, folder, homes_in, scene, session_of, with};
use super::*;
use crate::acp::ForkPoint;
use crate::chat::{Event, How, Item};
use crate::chat_restart::fork_at;
use crate::chat_ui::ChatView;
use crate::scrollsave::ChatDraft;
use crate::sessions::Product;
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::path::PathBuf;

const PANE: PaneId = 783;

/// What a test holds from its first line to its last: a window with the Thread of Claude Code in the pane `PANE`, in a project folder of its own, and what a restart needs round it. The drafts are
/// written in a folder of the test's own and the homes of the agents are the test's.
struct Stand {
    handle: AnyWindowHandle,
    workspace: Entity<Workspace>,
    dir: PathBuf,
    drafts: PathBuf,
    session: String,
    _held: Vec<Box<dyn std::any::Any>>,
}

impl Drop for Stand {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn stand(cx: &mut TestAppContext, name: &str) -> Stand {
    // The link of a stand-in takes nothing, so the first words that the window says would wait for it until they were given up.
    let link = crate::terminal::pretend_link_up();
    let dir = folder(name);
    let homes = crate::testkit::sessions::homes_for_test(homes_in(&dir));
    let drafts = crate::testkit::scrollsave::use_test_draft_dir(name);
    let (root, session) = (dir.join("project"), session_of(Product::Claude));
    for file in ["notes.md", "extra.md"] {
        std::fs::write(root.join(file), "words\n").unwrap();
    }
    let (guard, handle, workspace) = scene(cx, PANE, Product::Claude, &session, &root);
    let kept = drafts.path().to_path_buf();
    Stand { handle, workspace, dir, drafts: kept, session, _held: vec![Box::new(guard), Box::new(drafts), Box::new(homes), Box::new(link)] }
}

impl Stand {
    fn file(&self, name: &str) -> String {
        self.dir.join("project").join(name).to_string_lossy().into_owned()
    }

    /// The two messages that wait behind the turn that failed: the first with one file and some Unicode, the second with another.
    fn queue(&self) -> Vec<(String, Vec<String>)> {
        vec![("run them again \u{2014} \u{65e5}\u{672c}\u{8a9e} \u{1f642}".to_string(), vec![self.file("extra.md")]), ("and read the notes".to_string(), vec![self.file("notes.md")])]
    }
}

/// Two answered turns, a third that failed, and the messages that were sent behind it (`queue`), held back. The words of the messages are `first`, `second` and `third`, and the answers `one` and `two`.
fn conversation(forkable: bool, queue: &[(String, Vec<String>)]) -> Vec<Event> {
    let user = |text: &str| Event::User { text: text.into(), queued: false, files: Vec::new() };
    let said = |text: &str| Event::Said { text: text.into(), fresh: true };
    let done = || Event::Done { how: How::Fine, words: "done".into(), secs: 1 };
    let mut told = vec![
        Event::Forkable { can: forkable },
        user("first"),
        Event::Started,
        said("one"),
        done(),
        user("second"),
        Event::Started,
        said("two"),
        done(),
        user("third"),
        Event::Started,
        Event::Done { how: How::Failed, words: "rate_limit_error: the limit was reached".into(), secs: 1 },
    ];
    told.extend(waiting_events(queue));
    told
}

/// What the agent tells of the messages that wait: each is a row of the list that waits.
fn waiting_events(queue: &[(String, Vec<String>)]) -> Vec<Event> {
    queue.iter().map(|(text, files)| Event::User { text: text.clone(), queued: true, files: files.clone() }).collect()
}

fn tell(s: &Stand, cx: &mut TestAppContext, told: &[Event]) {
    with(cx, s.handle, &s.workspace, |ws, _, cx| ws.panes[&PANE].terminal.update(cx, |terminal, cx| terminal.hears(told, cx)));
    settle(cx, s.handle);
}

/// The rows of the Thread of `pane`.
fn rows_of(cx: &mut TestAppContext, s: &Stand, pane: PaneId) -> Vec<Item> {
    cx.update(|cx| s.workspace.read(cx).panes[&pane].terminal.read(cx).chat().expect("a Thread").items.clone())
}

/// The messages that wait among `rows`, in their order.
fn queued(rows: &[Item]) -> Vec<(String, Vec<String>)> {
    rows.iter().filter_map(|row| if let Item::User { text, queued: true, files } = row { Some((text.clone(), files.clone())) } else { None }).collect()
}

/// The row of the message of the person that says `words`.
fn row_of(rows: &[Item], words: &str) -> usize {
    rows.iter().position(|row| matches!(row, Item::User { text, queued: false, .. } if text == words)).unwrap_or_else(|| panic!("`{words}` is a row: {rows:?}"))
}

fn said_rows(rows: &[Item]) -> Vec<&str> {
    rows.iter().filter_map(|row| if let Item::Said(words) = row { Some(words.as_str()) } else { None }).collect()
}

/// The pane that the Thread is in now (the focused pane of the only tab), and how many tabs and panes the window has.
fn thread_pane(cx: &mut TestAppContext, s: &Stand) -> (PaneId, usize, usize) {
    cx.update(|cx| {
        let ws = s.workspace.read(cx);
        (ws.tabs[0].focused, ws.tabs.len(), ws.panes.len())
    })
}

/// What the field of the Thread in `pane` holds: its words, the names of the files that go along with them in their order, and how many messages wait there for an agent that is coming up.
fn field_of(cx: &mut TestAppContext, s: &Stand, pane: PaneId) -> (String, Vec<String>, usize) {
    cx.update(|cx| {
        let chat = s.workspace.read(cx).panes[&pane].chat.clone().expect("the pane shows a Thread");
        let (words, _, files, _, held, _) = chat.read(cx).carry_over(cx);
        (words, files.iter().filter_map(|file| file.file_name()).map(|name| name.to_string_lossy().into_owned()).collect(), held.len())
    })
}

/// Whether the words that the window has for the agent of the Thread in `pane` wait for it to come up.
fn words_wait(cx: &mut TestAppContext, s: &Stand, pane: PaneId) -> bool {
    cx.update(|cx| s.workspace.read(cx).panes[&pane].terminal.read(cx).pointer_waits)
}

/// What the Thread of `pane` kept in its draft on the disk, which is what the next window finds there.
fn draft_on_disk(s: &Stand, pane: PaneId) -> Option<ChatDraft> {
    crate::scrollsave::read_chat_draft_in(&s.drafts, &[format!("chat-pane::{pane}")])
}

fn names(files: &[&str]) -> Vec<String> {
    files.iter().map(|name| name.to_string()).collect()
}

/// The Thread of `pane`, as a press on it is made: from outside the window's own update, where the Thread asks the window what only it knows (the ways back from a message, for one).
fn chat_of(cx: &mut TestAppContext, s: &Stand, pane: PaneId) -> Entity<ChatView> {
    cx.update(|cx| s.workspace.read(cx).panes[&pane].chat.clone().expect("the pane shows a Thread"))
}

/// A press of the Thread of `PANE`, made in its own view, and what the window does of it. The view goes into the press and is not held by the test once it is over: a Thread that the window
/// puts a new one in the place of is let go of at once, and the pause in its typing goes with it (`ChatView::draft_touch`), as in the window. A test that held the view through the
/// moments that `settle` lets pass would keep that pause too, and it would write the draft that the replacement had let go of.
fn press(cx: &mut TestAppContext, s: &Stand, pressed: impl FnOnce(&mut ChatView, &mut Window, &mut Context<ChatView>)) {
    let chat = chat_of(cx, s, PANE);
    s.handle.update(cx, move |_, window, cx| chat.update(cx, |chat, cx| pressed(chat, window, cx))).expect("the window is open");
    settle(cx, s.handle);
}

/// The person has begun a message in the field of the Thread of `PANE`: `words`, and the file `file` along with it (a file of the project), kept as a field keeps what is written.
fn written(cx: &mut TestAppContext, s: &Stand, words: &str, file: Option<&str>) {
    let file = file.map(|name| PathBuf::from(s.file(name)));
    press(cx, s, |chat, window, cx| {
        chat.type_text(words, window, cx);
        if let Some(file) = &file {
            chat.attach(std::slice::from_ref(file), cx);
        }
        chat.draft_save_now(cx);
    });
}

/// The arrow under the message `words` of the Thread of `PANE`, as the person presses it: the Thread cuts its list and the window starts the agent again from there.
fn arrow_under(cx: &mut TestAppContext, s: &Stand, words: &str) {
    let at = row_of(&rows_of(cx, s, PANE), words);
    press(cx, s, |chat, window, cx| chat.revert_to_here(at, false, window, cx));
}

/// Send in the box that edits the message `words` of the Thread of `PANE`: `said` (with `files`) is said again from where the message stood.
fn edit_under(cx: &mut TestAppContext, s: &Stand, words: &str, said: &str, files: Vec<String>) {
    let at = row_of(&rows_of(cx, s, PANE), words);
    press(cx, s, |chat, window, cx| chat.edit_send(at, said.to_string(), files, window, cx));
}

/// A press of the Thread of `PANE` at a moment when no tab holds its pane (the pane is gone from the tab's tree for the window that goes to replace it), the one case where it cannot put a new pane in
/// its place (`Workspace::replace_pane`). The tree is swapped and the press made in one update, and the tree is put back by the last of the effects that the press asks for: the window deals with
/// them in the order they were asked for, the press's own first, and draws a frame only when none is left. A window that drew with the tree swapped would meet a pane that it does not have.
fn press_where_no_tab_holds_the_pane(cx: &mut TestAppContext, s: &Stand, pressed: impl FnOnce(&mut ChatView, &mut Window, &mut Context<ChatView>)) {
    let (chat, workspace) = (chat_of(cx, s, PANE), s.workspace.clone());
    s.handle
        .update(cx, move |_, window, cx| {
            let tree = workspace.update(cx, |ws, _| std::mem::replace(&mut ws.tabs[0].root, Node::Leaf(PANE + 500)));
            chat.update(cx, |chat, cx| pressed(chat, window, cx));
            cx.defer(move |cx| workspace.update(cx, |ws, _| ws.tabs[0].root = tree));
        })
        .expect("the window is open");
    settle(cx, s.handle);
}

fn point_of(words: &str, occurrence: usize) -> String {
    ForkPoint { fingerprint: fork_at::fingerprint(words), occurrence }.flag_word()
}

#[gpui_kit::test]
fn the_arrow_in_a_thread_begun_again_from_a_brief_gives_back_what_waited_in_the_field_of_the_new_one(cx: &mut TestAppContext) {
    let s = stand(cx, "restart-waiting-arrow");
    let queue = s.queue();
    tell(&s, cx, &conversation(false, &queue));
    assert_eq!(queued(&rows_of(cx, &s, PANE)), queue, "two messages wait behind the turn that failed");

    arrow_under(cx, &s, "third");

    let (pane, tabs, panes) = thread_pane(cx, &s);
    assert_ne!(pane, PANE, "the Thread goes on in a pane of its own");
    assert_eq!((tabs, panes), (1, 1), "in the place of the old one, and there is no second Thread");
    let typed = cx.update(|cx| command_of(s.workspace.read(cx), pane, cx));
    assert!(!typed.contains("--fork") && !typed.contains("--resume"), "a new session, begun from a brief: {typed}");
    let (words, files, held) = field_of(cx, &s, pane);
    assert_eq!(words, format!("{}\n\n{}\n\nthird", queue[0].0, queue[1].0), "the messages that waited stand in front, in the order they were sent, and the arrow's words after them");
    assert_eq!(files, names(&["extra.md", "notes.md"]), "each file goes along once, in the order of the messages");
    assert_eq!(held, 0, "nothing is held for the agent that comes up");
    let rows = rows_of(cx, &s, pane);
    assert!(queued(&rows).is_empty(), "the old queue is not shown in the new Thread as if it still waited there: {rows:?}");
    assert!(!rows.iter().any(|row| matches!(row, Item::User { text, .. } if queue.iter().any(|(sent, _)| sent == text))), "and none of it is a message of the new Thread: {rows:?}");
    assert!(!words_wait(cx, &s, pane), "nothing is said to the new agent");
    // The words are kept for a window that is closed now, under the number of the new pane and no other, and nothing is left of the old pane's.
    assert_eq!(draft_on_disk(&s, PANE), None, "the pane that was let go of leaves no draft");
    let saved = draft_on_disk(&s, pane).expect("the field of the new Thread is kept");
    assert_eq!(saved.text, words);
    assert_eq!(saved.files.len(), 2);
}

#[gpui_kit::test]
fn an_edit_in_a_thread_begun_again_from_a_brief_says_the_edit_and_gives_back_what_waited_in_front_of_what_was_written(cx: &mut TestAppContext) {
    let s = stand(cx, "restart-waiting-edit");
    let queue = s.queue();
    tell(&s, cx, &conversation(false, &queue));
    // The person has begun another message, with a file that one of the messages that wait has too.
    written(cx, &s, "half a thought", Some("notes.md"));
    assert_eq!(draft_on_disk(&s, PANE).map(|draft| draft.text).as_deref(), Some("half a thought"));

    edit_under(cx, &s, "third", "third, edited", Vec::new());

    let (pane, tabs, panes) = thread_pane(cx, &s);
    assert_ne!(pane, PANE);
    assert_eq!((tabs, panes), (1, 1));
    let (words, files, held) = field_of(cx, &s, pane);
    assert_eq!(words, format!("{}\n\n{}\n\nhalf a thought", queue[0].0, queue[1].0), "what waited is in front and what was written stays as it was; the edit is not in the field, it is said");
    assert_eq!(files, names(&["notes.md", "extra.md"]), "the file of the field first, then the one of the messages that it did not have: each once");
    assert_eq!(held, 0);
    assert!(words_wait(cx, &s, pane), "the edit's words wait for the new agent to come up, and only they");
    let rows = rows_of(cx, &s, pane);
    assert!(queued(&rows).is_empty(), "{rows:?}");
    assert!(!rows.iter().any(|row| matches!(row, Item::User { text, .. } if text == "third, edited" || queue.iter().any(|(sent, _)| sent == text))), "{rows:?}");
    assert_eq!(draft_on_disk(&s, PANE), None, "the pane that was let go of leaves no draft");
    assert_eq!(draft_on_disk(&s, pane).map(|draft| draft.text), Some(words), "the new pane keeps the field as it is now");
}

#[gpui_kit::test]
fn the_arrow_in_a_thread_that_forks_at_a_message_gives_back_what_waited_once_and_makes_no_second_thread(cx: &mut TestAppContext) {
    let s = stand(cx, "restart-waiting-fork-arrow");
    // The second of the messages that wait is two that were combined into one, with the files of both: the file of the first is the one that the first of the messages has too.
    let mut queue = s.queue();
    queue[1] = ("and read the notes\n\nthen sum them up".to_string(), vec![s.file("notes.md"), s.file("extra.md")]);
    tell(&s, cx, &conversation(true, &queue));
    assert_eq!(queued(&rows_of(cx, &s, PANE)), queue);

    arrow_under(cx, &s, "third");

    let (pane, tabs, panes) = thread_pane(cx, &s);
    assert_ne!(pane, PANE);
    assert_eq!((tabs, panes), (1, 1), "the branch takes the place of the pane: what waited is in no second Thread");
    let typed = cx.update(|cx| command_of(s.workspace.read(cx), pane, cx));
    assert!(typed.contains(&format!(" --fork {} --fork-point {}", s.session, point_of("two", 1))), "the new session is a fork at the second answer: {typed}");
    let (words, files, held) = field_of(cx, &s, pane);
    assert_eq!(words, format!("{}\n\n{}\n\nthird", queue[0].0, queue[1].0), "a message that was combined of two comes back as the one it was, its empty line inside it");
    assert_eq!(files, names(&["extra.md", "notes.md"]), "{files:?}");
    assert_eq!(held, 0);
    let rows = rows_of(cx, &s, pane);
    assert_eq!(said_rows(&rows), ["one", "two"], "the rows before the cut stay: {rows:?}");
    assert!(queued(&rows).is_empty(), "{rows:?}");
    assert!(!rows.iter().any(|row| matches!(row, Item::User { text, .. } if text.contains("run them again") || text.contains("sum them up"))), "{rows:?}");
    assert!(!words_wait(cx, &s, pane), "nothing is said to the branch");
    assert_eq!(draft_on_disk(&s, PANE), None);
}

#[gpui_kit::test]
fn an_edit_in_a_thread_that_forks_at_a_message_gives_back_what_waited_in_front_of_what_was_written(cx: &mut TestAppContext) {
    let s = stand(cx, "restart-waiting-fork-edit");
    let queue = s.queue();
    tell(&s, cx, &conversation(true, &queue));
    written(cx, &s, "half a thought", None);

    edit_under(cx, &s, "third", "third, edited", vec![s.file("extra.md")]);

    let (pane, tabs, panes) = thread_pane(cx, &s);
    assert_ne!(pane, PANE);
    assert_eq!((tabs, panes), (1, 1));
    let typed = cx.update(|cx| command_of(s.workspace.read(cx), pane, cx));
    assert!(typed.contains(&format!(" --fork {} --fork-point {}", s.session, point_of("two", 1))), "{typed}");
    let (words, files, held) = field_of(cx, &s, pane);
    assert_eq!(words, format!("{}\n\n{}\n\nhalf a thought", queue[0].0, queue[1].0), "{words}");
    assert_eq!(files, names(&["extra.md", "notes.md"]), "the files of the messages that waited, once each: the edit's own file goes with its words, not into the field: {files:?}");
    assert_eq!(held, 0);
    assert!(words_wait(cx, &s, pane), "the edit's words wait for the branch to come up");
    let rows = rows_of(cx, &s, pane);
    assert_eq!(said_rows(&rows), ["one", "two"], "{rows:?}");
    assert!(queued(&rows).is_empty(), "{rows:?}");
}

#[gpui_kit::test]
fn a_thread_with_nothing_waiting_is_taken_back_with_its_field_as_the_arrow_left_it(cx: &mut TestAppContext) {
    let s = stand(cx, "restart-waiting-none");
    tell(&s, cx, &conversation(false, &[]));
    written(cx, &s, "half a thought", None);

    arrow_under(cx, &s, "third");

    let (pane, _, panes) = thread_pane(cx, &s);
    assert_ne!(pane, PANE);
    assert_eq!(panes, 1);
    let (words, files, held) = field_of(cx, &s, pane);
    assert_eq!(words, "third", "the arrow's words, and nothing added to them");
    assert!(files.is_empty() && held == 0, "{files:?}");
}

#[gpui_kit::test]
fn an_arrow_while_the_agent_is_at_work_changes_nothing_and_the_queue_stays_where_it_is(cx: &mut TestAppContext) {
    let s = stand(cx, "restart-waiting-busy");
    let queue = s.queue();
    // The agent is at work on the third message, and two more wait behind it.
    let mut told = conversation(false, &[]);
    told.pop();
    told.push(Event::Said { text: "working on it".into(), fresh: true });
    told.extend(waiting_events(&queue));
    tell(&s, cx, &told);
    let before = rows_of(cx, &s, PANE);
    assert_eq!(queued(&before), queue);

    arrow_under(cx, &s, "third");

    assert_eq!(thread_pane(cx, &s), (PANE, 1, 1), "the Thread is where it was");
    let without_notes = |rows: Vec<Item>| rows.into_iter().filter(|row| !matches!(row, Item::Note { .. })).collect::<Vec<_>>();
    assert_eq!(without_notes(rows_of(cx, &s, PANE)), without_notes(before), "its list is whole, and the messages that wait are in it");
    assert_eq!(field_of(cx, &s, PANE), (String::new(), Vec::new(), 0), "and its field is as it was");
}

#[gpui_kit::test]
fn a_thread_that_cannot_be_put_in_a_new_pane_keeps_what_waited_and_a_second_try_carries_it_once(cx: &mut TestAppContext) {
    let s = stand(cx, "restart-waiting-failed-arrow");
    let queue = s.queue();
    tell(&s, cx, &conversation(false, &queue));
    let at = row_of(&rows_of(cx, &s, PANE), "third");

    press_where_no_tab_holds_the_pane(cx, &s, |chat, window, cx| chat.revert_to_here(at, false, window, cx));

    // Nothing was started, and nothing is gone: the messages wait in the list again, in their order, where the agent still holds them, and the arrow's words are in the field.
    assert_eq!(thread_pane(cx, &s), (PANE, 1, 1), "the Thread is in the pane it was in");
    let rows = rows_of(cx, &s, PANE);
    assert_eq!(queued(&rows), queue, "the messages that waited wait again, in the order they were sent: {rows:?}");
    assert_eq!(field_of(cx, &s, PANE), ("third".to_string(), Vec::new(), 0), "and none of them is in the field as well, where a Send would say it a second time");
    assert!(draft_on_disk(&s, PANE).is_none_or(|draft| !draft.text.contains("run them again")), "{:?}", draft_on_disk(&s, PANE));

    // The second try, from an earlier message, finds them to take along, once.
    arrow_under(cx, &s, "second");

    let (pane, tabs, panes) = thread_pane(cx, &s);
    assert_ne!(pane, PANE);
    assert_eq!((tabs, panes), (1, 1));
    let (words, files, held) = field_of(cx, &s, pane);
    assert_eq!(words, format!("{}\n\n{}\n\nsecond", queue[0].0, queue[1].0), "{words}");
    assert_eq!(files, names(&["extra.md", "notes.md"]), "{files:?}");
    assert_eq!(held, 0);
    let rows = rows_of(cx, &s, pane);
    assert!(queued(&rows).is_empty(), "no duplicate waits in the new Thread: {rows:?}");
    assert_eq!(draft_on_disk(&s, PANE), None, "no draft is left under the number of the pane that was let go of");
}

#[gpui_kit::test]
fn the_words_of_an_edit_that_could_not_be_started_again_are_in_the_field_with_their_files(cx: &mut TestAppContext) {
    let s = stand(cx, "restart-waiting-failed-edit");
    let queue = s.queue();
    tell(&s, cx, &conversation(true, &queue));
    written(cx, &s, "half a thought", Some("notes.md"));
    let at = row_of(&rows_of(cx, &s, PANE), "third");
    let extra = s.file("extra.md");

    press_where_no_tab_holds_the_pane(cx, &s, |chat, window, cx| chat.edit_send(at, "third, edited".to_string(), vec![extra], window, cx));

    assert_eq!(thread_pane(cx, &s), (PANE, 1, 1));
    let rows = rows_of(cx, &s, PANE);
    assert_eq!(queued(&rows), queue, "the messages that waited wait again: {rows:?}");
    let (words, files, held) = field_of(cx, &s, PANE);
    assert_eq!(words, "half a thought\n\nthird, edited", "the words of the edit are not lost with the box that held them: they stand after what was written");
    assert_eq!(files, names(&["notes.md", "extra.md"]), "{files:?}");
    assert_eq!(held, 0);
    assert!(!words_wait(cx, &s, PANE), "and nothing is said to an agent that was not started");
}
