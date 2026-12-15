//! What the first message after a return to an agent carries (`say_back_when_up`, `look_at_return`).
//!
//! A Thread that goes back to an agent it had before begins that agent's own session, and the window finds out which brief the agent is to be told (the change since it left, or the
//! whole brief where the session did not open) only when the agent has said which session it is in. A quiet return keeps that brief back for the person's first words. Until the brief
//! is decided, nothing the person says may go to the agent without it, whether the words were said before the agent was up or after, and whichever comes first: the agent saying
//! that it is up, or the window's look at the pane (a look is every 50 ms).
//!
//! Every order is walked with the clock standing still between the look and the event, and then moved on, so that none of it depends on how long a step takes. The window is a real one
//! of GPUI's test platform with a Thread in it; the agent is a stand-in that is told what it would say, and the files are in a folder made for the test. Nothing real is started.

use super::super::door_tests::{quiet_workspace, tab_of};
use super::super::popover_kit::window;
use super::*;
use crate::chat::{Event, Input, Item};
use crate::chat_ui::ChatView;
use crate::testkit::steps::with;
use gpui_kit::{AnyWindowHandle, TestAppContext};

/// The pane of the Thread before the switch back: the agent that is left, with the work it did.
const PANE: PaneId = 6120;

/// The session that the agent that is gone back to had, and a session that it begins in its place where it cannot open that one.
const ASKED: &str = "5c1b2f7e-30d4-4a8e-9b61-0f2e7d3a9c44";
const ANOTHER: &str = "9e3a8d21-77b0-4c2f-8a5e-6d1c0b4f2a97";

const BACK_NOTE: &str = "Back in Claude Code, in the session it had.";
const FRESH_NOTE: &str = "Claude Code began a new session.";

/// What a stand-in agent is begun with: its own words end at the first ` -- `.
fn stand_in(name: &str) -> String {
    let program = if cfg!(windows) { "cmd" } else { "/bin/sh" };
    format!("\"$CURSIO_BIN\" acp --name \"{name}\" -- {program}")
}

/// A folder for one run of one test, which is gone before it is made.
fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("cursio-return-words-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("project")).unwrap();
    dir
}

/// 10 ms go by. The window looks at the pane of a return each 50 ms, so one step never holds two looks: which step something happened in is its order.
fn tick(cx: &mut TestAppContext) {
    let step = Duration::from_millis(10);
    cx.executor().advance_clock(step);
    crate::widgets::advance_clock(step);
    cx.run_until_parked();
}

/// The clock goes on until the next look of the window has been made.
fn until_the_next_look(cx: &mut TestAppContext) {
    for _ in 0..6 {
        tick(cx);
    }
}

/// What the window told the agent, as the words of each message and the files that went with it.
fn said_words() -> Vec<(String, Vec<String>)> {
    ChatView::said_so()
        .into_iter()
        .filter_map(|input| match input {
            Input::Say { text, files } => Some((text, files)),
            _ => None,
        })
        .collect()
}

/// A Thread that went back to an agent, in a window.
struct Back {
    _guard: crate::probe::WindowGuard,
    handle: AnyWindowHandle,
    workspace: Entity<Workspace>,
    /// The pane that the agent that was gone back to is in.
    pane: PaneId,
    dir: PathBuf,
    root: PathBuf,
    /// The file that the agent that was left made: it goes along with the person's first message.
    file: PathBuf,
}

/// The pointer to the brief of what the agent has not seen, and the pointer to the whole brief, as the switch made them.
fn pointers(dir: &Path, root: &Path) -> (String, String) {
    let folder = root.to_string_lossy().into_owned();
    let since_file = dir.join("brief-since.md");
    let since = delta_prompt("Codex", &folder, "what was done since", Some(since_file.as_path()));
    let whole_file = dir.join("brief-whole.md");
    let whole = handoff::first_prompt("Codex", &folder, Where::File(whole_file.as_path()));
    (since, whole)
}

/// What the switch found out, for the pane that goes back: with a brief of what changed since the agent left, or with none where nothing did.
fn trip(dir: &Path, root: &Path, quiet: bool, delta: bool) -> Return {
    let (since, whole) = pointers(dir, root);
    Return {
        key: agent_key("Claude Code"),
        asked: ASKED.to_string(),
        back_note: BACK_NOTE.to_string(),
        fresh_note: FRESH_NOTE.to_string(),
        delta: delta.then(|| (since, "the brief is in the file".to_string())),
        whole: (whole, "the brief is in the file".to_string()),
        quiet,
    }
}

/// A window with the Thread of an agent that made a change, switched back to the agent that was in it before: the pane of that agent is begun in its old session, and the
/// window has made its first look at it (the agent is not up). Nothing is run.
fn come_back(cx: &mut TestAppContext, name: &str, quiet: bool, delta: bool) -> Back {
    let dir = folder(name);
    let root = dir.join("project");
    let file = root.join("B.txt");
    std::fs::write(&file, "what the other agent made").unwrap();
    let (guard, handle, workspace) = {
        let root = root.clone();
        window(cx, move |window, cx| {
            let mut ws = quiet_workspace(window, cx);
            tab_of(&mut ws, &[PANE], "work", window, cx);
            ws.active = 0;
            ws.panes[&PANE].terminal.update(cx, |terminal, cx| {
                terminal.started_as(&stand_in("Codex"));
                terminal.cwd = Some(root.clone());
                let told = [
                    Event::Reset,
                    Event::Hello { who: "Codex".into(), cwd: root.to_string_lossy().into_owned(), ready: true, session: Some("codex-session-1".into()) },
                ];
                terminal.hears(&told, cx);
            });
            ws
        })
    };
    ChatView::forget_told();
    let go = line_back(&stand_in("Claude Code"), "Claude Code", ASKED).expect("a line that goes back to the session");
    let pane = with(cx, handle, &workspace, |ws, window, cx| {
        let kept = vec![
            (Item::User { text: "add the file B.txt".into(), queued: false, files: Vec::new() }, "Codex".to_string()),
            (Item::Said("Done: B.txt is there.".into()), "Codex".to_string()),
        ];
        let pane = ws.replace_chat_in_pane(PANE, &go, Some(root.clone()), "Claude Code".to_string(), &kept, String::new(), None, None, window, cx).expect("the pane is replaced");
        ws.panes[&pane].terminal.update(cx, |terminal, _| terminal.goes_back_to(ASKED));
        ws.say_back_when_up(pane, trip(&dir, &root, quiet, delta), window, cx);
        pane
    });
    // The first look is made when the pane is: the agent is not up.
    cx.run_until_parked();
    Back { _guard: guard, handle, workspace, pane, dir, root, file }
}

impl Back {
    fn file_path(&self) -> String {
        self.file.to_string_lossy().into_owned()
    }

    /// What the agent is told first, put in front of the person's words: the pointer to the brief, with the line that says where the words begin.
    fn prelude(&self, whole: bool) -> String {
        let (since, all) = pointers(&self.dir, &self.root);
        handoff::quiet_prelude(if whole { &all } else { &since })
    }

    fn chat(&self, cx: &mut TestAppContext) -> Entity<ChatView> {
        cx.update(|cx| self.workspace.read(cx).panes[&self.pane].chat.clone().expect("the pane shows a Thread"))
    }

    /// The person writes `words` in the field of the Thread, with the file that the other agent made when `file` is set.
    fn types(&self, cx: &mut TestAppContext, words: &str, file: bool) {
        let (chat, path) = (self.chat(cx), self.file.clone());
        with(cx, self.handle, &self.workspace, |_, window, cx| {
            chat.update(cx, |chat, cx| {
                if file {
                    chat.attach(&[path], cx);
                }
                chat.type_text(words, window, cx);
            });
        });
    }

    /// Return on what is written.
    fn sends(&self, cx: &mut TestAppContext) {
        let chat = self.chat(cx);
        with(cx, self.handle, &self.workspace, |_, window, cx| chat.update(cx, |chat, cx| chat.send_written(window, cx)));
        cx.run_until_parked();
    }

    /// The person writes `words` (with the file) and presses Return.
    fn says(&self, cx: &mut TestAppContext, words: &str, file: bool) {
        self.types(cx, words, file);
        self.sends(cx);
    }

    /// The agent says it is up, in `session`: as a program says it that has loaded a session.
    fn is_up(&self, cx: &mut TestAppContext, session: &str) {
        let (pane, root) = (self.pane, self.root.to_string_lossy().into_owned());
        with(cx, self.handle, &self.workspace, |ws, _, cx| {
            let told = [Event::Reset, Event::Hello { who: "Claude Code".into(), cwd: root, ready: true, session: Some(session.to_string()) }];
            ws.panes[&pane].terminal.update(cx, |terminal, cx| terminal.hears(&told, cx));
        });
        cx.run_until_parked();
    }

    /// Whether what the person says still waits for what the window tells the agent first.
    fn waits(&self, cx: &mut TestAppContext) -> bool {
        cx.update(|cx| self.workspace.read(cx).panes[&self.pane].terminal.read(cx).pointer_waits)
    }

    /// What waits in the strip of the Thread for the agent.
    fn held(&self, cx: &mut TestAppContext) -> Vec<String> {
        let chat = self.chat(cx);
        cx.update(|cx| chat.read(cx).held_words())
    }

    /// The notes that the Thread of the pane says about the start.
    fn notes(&self, cx: &mut TestAppContext) -> Vec<String> {
        cx.update(|cx| {
            let terminal = self.workspace.read(cx).panes[&self.pane].terminal.read(cx);
            let items = terminal.chat().map(|log| log.items.clone()).unwrap_or_default();
            items.iter().filter_map(|item| if let Item::Note { text, .. } = item { Some(text.clone()) } else { None }).collect()
        })
    }

    fn pending_pointer(&self, cx: &mut TestAppContext) -> Option<String> {
        cx.update(|cx| self.workspace.read(cx).panes[&self.pane].terminal.read(cx).pending_pointer().map(str::to_string))
    }

    /// The first message that the person says, as the window should tell it: the brief, then the words, and the file.
    fn first(&self, whole: bool, words: &str) -> (String, Vec<String>) {
        (format!("{}\n\n{words}", self.prelude(whole)), vec![self.file_path()])
    }

    fn done(self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

#[gpui_kit::test]
fn words_said_while_the_agent_starts_go_with_the_change_when_the_agent_is_up_before_the_window_looks(cx: &mut TestAppContext) {
    let _link = crate::terminal::pretend_link_up();
    let back = come_back(cx, "held-first", true, true);
    // The person says `continue` and gives the file that the other agent made, while the agent starts: the words wait.
    back.says(cx, "continue", true);
    assert!(said_words().is_empty(), "the agent is not up: {:?}", said_words());
    assert_eq!(back.held(cx), ["continue"]);
    // The agent says it is up in the session that was asked for, between two looks of the window: the clock has not moved.
    back.is_up(cx, ASKED);
    assert!(said_words().is_empty(), "the window has not looked at which session the agent is in, so what it is told first is not decided: {:?}", said_words());
    assert_eq!(back.held(cx), ["continue"], "and the words still wait");
    // The look: the agent came back, and the first words go with what it has not seen, and with the file, once.
    until_the_next_look(cx);
    assert_eq!(said_words(), [back.first(false, "continue")], "the first message carries the change, and its file");
    assert!(!back.waits(cx) && back.held(cx).is_empty(), "nothing is left waiting");
    assert!(back.notes(cx).contains(&BACK_NOTE.to_string()), "the Thread says that the agent came back: {:?}", back.notes(cx));
    // The next message goes as it is.
    back.says(cx, "and the parser?", false);
    assert_eq!(said_words().last(), Some(&("and the parser?".to_string(), Vec::new())), "the change went once");
    assert_eq!(said_words().len(), 2);
    back.done();
}

#[gpui_kit::test]
fn a_message_pressed_after_the_agent_is_up_and_before_the_window_looks_waits_for_the_look_and_goes_with_the_change(cx: &mut TestAppContext) {
    let _link = crate::terminal::pretend_link_up();
    let back = come_back(cx, "ready-first", true, true);
    back.is_up(cx, ASKED);
    // Return, with the agent up and the look still to come: the choice of brief is not final, so nothing is told.
    back.says(cx, "continue", true);
    assert!(said_words().is_empty(), "the agent is up, but the brief that goes with the first words is not decided: {:?}", said_words());
    assert_eq!(back.held(cx), ["continue"], "the words wait, with their file");
    until_the_next_look(cx);
    assert_eq!(said_words(), [back.first(false, "continue")], "told once, with the change and the file");
    assert!(back.held(cx).is_empty() && !back.waits(cx));
    back.says(cx, "and the parser?", false);
    assert_eq!(said_words().len(), 2, "the change is not told again");
    assert_eq!(said_words()[1], ("and the parser?".to_string(), Vec::new()));
    back.done();
}

#[gpui_kit::test]
fn when_the_look_comes_first_the_return_tells_nothing_by_itself_and_the_next_words_take_the_change(cx: &mut TestAppContext) {
    let _link = crate::terminal::pretend_link_up();
    let back = come_back(cx, "look-first", true, true);
    // The person has begun a message while the agent started, and has not sent it.
    back.types(cx, "continue", true);
    back.is_up(cx, ASKED);
    until_the_next_look(cx);
    assert!(said_words().is_empty(), "a quiet return says nothing alone: {:?}", said_words());
    assert!(!back.waits(cx), "the decision is made");
    assert_eq!(back.held(cx), Vec::<String>::new());
    // What was written stays in the field, and goes with the change once it is sent.
    back.sends(cx);
    assert_eq!(said_words(), [back.first(false, "continue")]);
    back.says(cx, "and the parser?", false);
    assert_eq!(said_words().len(), 2);
    assert_eq!(said_words()[1].0, "and the parser?", "the change goes once");
    back.done();
}

#[gpui_kit::test]
fn an_agent_that_began_a_new_session_gets_the_whole_brief_with_the_first_words_once(cx: &mut TestAppContext) {
    let _link = crate::terminal::pretend_link_up();
    let back = come_back(cx, "fresh", true, true);
    back.says(cx, "continue", true);
    // The agent could not open the session that was asked for and says that it is in another one.
    back.is_up(cx, ANOTHER);
    assert!(said_words().is_empty(), "{:?}", said_words());
    until_the_next_look(cx);
    assert_eq!(said_words(), [back.first(true, "continue")], "the whole brief goes, not the change, and the file with the words");
    assert!(back.notes(cx).contains(&FRESH_NOTE.to_string()), "the Thread says that a new session was begun: {:?}", back.notes(cx));
    assert!(!back.notes(cx).contains(&BACK_NOTE.to_string()));
    back.says(cx, "and the parser?", false);
    assert_eq!(said_words().len(), 2);
    assert_eq!(said_words()[1].0, "and the parser?");
    back.done();
}

#[gpui_kit::test]
fn a_return_with_nothing_changed_since_the_agent_left_lets_the_first_words_go_as_they_are(cx: &mut TestAppContext) {
    let _link = crate::terminal::pretend_link_up();
    let back = come_back(cx, "no-delta", true, false);
    back.says(cx, "continue", true);
    back.is_up(cx, ASKED);
    assert!(said_words().is_empty(), "the decision is not made yet: {:?}", said_words());
    until_the_next_look(cx);
    assert_eq!(said_words(), [("continue".to_string(), vec![back.file_path()])], "there is no brief to put in front: the words go with their file, once");
    assert!(!back.waits(cx) && back.held(cx).is_empty());
    assert_eq!(back.pending_pointer(cx), None, "and no pointer waits for the next words");
    back.says(cx, "and the parser?", false);
    assert_eq!(said_words().len(), 2);
    back.done();
}

#[gpui_kit::test]
fn a_message_the_link_refuses_stays_and_goes_with_the_change_once_when_the_link_is_back(cx: &mut TestAppContext) {
    let link = crate::terminal::pretend_link_up();
    let back = come_back(cx, "link", true, true);
    back.says(cx, "continue", true);
    back.is_up(cx, ASKED);
    // The link goes down just before the look that decides.
    drop(link);
    until_the_next_look(cx);
    assert_eq!(back.held(cx), ["continue"], "it was not sent, so it is still there");
    assert!(!back.waits(cx));
    // The link is back: the next change of the Thread tells it again, with the change that was decided, once.
    let _link = crate::terminal::pretend_link_up();
    ChatView::forget_told();
    let pane = back.pane;
    with(cx, back.handle, &back.workspace, |ws, _, cx| ws.panes[&pane].terminal.update(cx, |_, cx| cx.notify()));
    cx.run_until_parked();
    assert_eq!(said_words(), [back.first(false, "continue")], "told once more, as it was, with its file");
    assert!(back.held(cx).is_empty());
    back.says(cx, "and the parser?", false);
    assert_eq!(said_words()[1].0, "and the parser?", "the change is not told twice");
    back.done();
}

#[gpui_kit::test]
fn an_agent_that_does_not_come_up_in_time_lets_go_of_what_waits_and_tells_nothing_by_itself(cx: &mut TestAppContext) {
    let _link = crate::terminal::pretend_link_up();
    let back = come_back(cx, "timeout", true, true);
    back.says(cx, "continue", true);
    let (pane, dir, root) = (back.pane, back.dir.clone(), back.root.clone());
    // The wait for the agent is over (`UP_WITHIN`): the look gives up, and the words are no longer held back for a brief.
    let look = with(cx, back.handle, &back.workspace, |ws, window, cx| ws.look_at_return(pane, &trip(&dir, &root, true, true), UP_WITHIN, window, cx));
    assert_eq!(look, Look::Over);
    assert!(!back.waits(cx), "nothing stands in the way of the words any more");
    assert!(said_words().is_empty(), "and nothing was told: the agent is not up");
    assert_eq!(back.held(cx), ["continue"], "the words are not lost: they go when the agent is up");
    back.done();
}

#[gpui_kit::test]
fn a_thread_that_ended_before_the_look_lets_go_of_what_waits_and_tells_nothing(cx: &mut TestAppContext) {
    let _link = crate::terminal::pretend_link_up();
    let back = come_back(cx, "ended", true, true);
    back.says(cx, "continue", true);
    // The program of the pane ends before it was up (the first thing that a pane hears is the start of its tale, as a program tells it).
    let pane = back.pane;
    with(cx, back.handle, &back.workspace, |ws, _, cx| ws.panes[&pane].terminal.update(cx, |terminal, cx| terminal.hears(&[Event::Reset, Event::Over], cx)));
    cx.run_until_parked();
    until_the_next_look(cx);
    assert!(!back.waits(cx), "the look found the Thread ended and let go");
    assert!(said_words().is_empty(), "nothing was told to an agent that is gone: {:?}", said_words());
    assert_eq!(back.held(cx), ["continue"], "what waited stays for the way back (`Try again`)");
    back.done();
}

#[gpui_kit::test]
fn a_second_switch_while_the_return_waits_leaves_nothing_of_it_behind(cx: &mut TestAppContext) {
    let _link = crate::terminal::pretend_link_up();
    let back = come_back(cx, "second-switch", true, true);
    let (pane, root) = (back.pane, back.root.clone());
    // Before the agent is up, the person switches to another agent: the pane of the return is gone.
    let second = with(cx, back.handle, &back.workspace, |ws, window, cx| {
        ws.replace_chat_in_pane(pane, &stand_in("Codex"), Some(root), "Codex".to_string(), &[], String::new(), None, None, window, cx).expect("the pane is replaced")
    });
    assert_ne!(second, pane);
    until_the_next_look(cx);
    until_the_next_look(cx);
    let waits = cx.update(|cx| back.workspace.read(cx).panes[&second].terminal.read(cx).pointer_waits);
    assert!(!waits, "the new pane is not held back for a look that was meant for the old one");
    assert!(said_words().is_empty(), "{:?}", said_words());
    back.done();
}

#[gpui_kit::test]
fn a_return_that_says_its_pointer_at_once_holds_the_words_said_before_it_goes_and_they_follow_it(cx: &mut TestAppContext) {
    let _link = crate::terminal::pretend_link_up();
    let back = come_back(cx, "loud-held", false, true);
    back.says(cx, "continue", true);
    back.is_up(cx, ASKED);
    assert!(said_words().is_empty(), "the pointer goes first, and the words after it: {:?}", said_words());
    until_the_next_look(cx);
    // The window said the pointer as the agent's first message, and the words followed it, as they were, with their file.
    assert_eq!(said_words(), [("continue".to_string(), vec![back.file_path()])]);
    assert!(!back.waits(cx) && back.held(cx).is_empty());
    back.done();
}

#[gpui_kit::test]
fn a_message_pressed_after_the_agent_is_up_and_before_a_return_that_says_its_pointer_has_said_it_follows_the_pointer(cx: &mut TestAppContext) {
    let _link = crate::terminal::pretend_link_up();
    let back = come_back(cx, "loud-ready", false, true);
    back.is_up(cx, ASKED);
    back.says(cx, "continue", true);
    assert!(said_words().is_empty(), "the agent reads where the work came from before the words that follow: {:?}", said_words());
    assert_eq!(back.held(cx), ["continue"]);
    until_the_next_look(cx);
    assert_eq!(said_words(), [("continue".to_string(), vec![back.file_path()])]);
    assert!(!back.waits(cx) && back.held(cx).is_empty());
    back.done();
}
