//! The chat window over a real pane and a real session, in GPUI's test context: what the field, the files and the picks do when what
//! was said could not be sent, and when a message is taken back into the field. No agent runs: the program of the pane is told by hand.

use super::*;
use crate::chat::Event;
use crate::session::Session;
use crate::wire::PaneInfo;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext, WindowOptions};

/// A file that goes along with a message, in a folder of this run's own.
fn a_file(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("cursio-chat-window-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join(name);
    std::fs::write(&path, name).unwrap();
    path
}

/// A chat window over the pane of an agent that is ready and has said `said` (the conversation is told from its beginning). The
/// session is one of this process; when `up` is false it is let go of at once, so that it is down as a far computer's is when its link
/// drops, and what is said to it goes nowhere.
fn chat_window(cx: &mut TestAppContext, up: bool, said: Vec<Event>) -> (AnyWindowHandle, Entity<Terminal>, Entity<ChatView>) {
    let session = Session::connect(false).expect("a server inside the test");
    if !up {
        session.close();
    }
    let info = PaneInfo {
        id: 3,
        pid: 1,
        cols: 80,
        rows: 24,
        scrollback: 100,
        process: "cursio".into(),
        cwd: None,
        title: None,
        exited: None,
        status: None,
        name: None,
        ports: Vec::new(),
    };
    let theme = Theme::new(Appearance::Dark);
    cx.update(|cx| {
        gpui_kit::init(cx);
        let terminal = cx.new(|cx| Terminal::attach(&session, &info, theme.term, cx));
        let mut events = vec![Event::Reset, Event::Hello { who: "Claude".into(), cwd: "/w".into(), ready: true, session: Some("s1".into()) }];
        events.extend(said);
        terminal.update(cx, |terminal, cx| terminal.hears(&events, cx));
        let (handle, view) = gpui_kit::open_window(WindowOptions::default(), cx, |window, cx| {
            cx.new(|cx| ChatView::new(terminal.clone(), theme, "Menlo".into(), true, window, cx))
        })
        .expect("a window");
        (handle, terminal, view)
    })
}

/// The notes of the window's own that the conversation holds.
fn notes(terminal: &Entity<Terminal>, cx: &App) -> Vec<String> {
    let log = terminal.read(cx).chat().expect("a conversation");
    log.items
        .iter()
        .filter_map(|item| match item {
            Item::Note { text, bad: true } => Some(text.clone()),
            _ => None,
        })
        .collect()
}

#[gpui_kit::test]
fn what_is_written_stays_in_the_field_with_its_files_while_the_link_to_the_session_server_is_down(cx: &mut TestAppContext) {
    let (handle, terminal, view) = chat_window(cx, false, Vec::new());
    let file = a_file("down.txt");
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.attach(std::slice::from_ref(&file), cx);
            view.composer.update(cx, |input, cx| input.set_value("fix the build", window, cx));
            view.send(window, cx);
            assert_eq!(view.draft(cx), "fix the build", "the words are where they were written");
            assert_eq!(view.attached(), [file.to_str().unwrap()], "and so are the files");
            assert!(view.recall.said.is_empty(), "what was not sent is not what was sent");
            assert!(!view.spoke);
            // Trying again says it once more and not a third and a fourth time.
            view.send(window, cx);
            view.send(window, cx);
            assert_eq!(view.draft(cx), "fix the build");
        });
        assert_eq!(notes(&terminal, cx), [NOT_SENT_RECONNECTING], "the chat says that it did not go, once");
    })
    .unwrap();
}

#[gpui_kit::test]
fn what_is_sent_leaves_the_field_with_its_files(cx: &mut TestAppContext) {
    let (handle, terminal, view) = chat_window(cx, true, Vec::new());
    let file = a_file("up.txt");
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.attach(std::slice::from_ref(&file), cx);
            view.composer.update(cx, |input, cx| input.set_value("fix the build", window, cx));
            view.send(window, cx);
            assert_eq!(view.draft(cx), "", "the field is empty once the words are sent");
            assert!(view.attached().is_empty());
            assert_eq!(view.recall.said, ["fix the build"]);
        });
        assert!(notes(&terminal, cx).is_empty());
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_stop_a_pick_and_a_message_said_again_that_did_not_go_say_so_and_the_picks_are_kept(cx: &mut TestAppContext) {
    let (handle, terminal, view) = chat_window(cx, false, vec![Event::Working { doing: Some("thinking".into()), secs: 0 }]);
    cx.update_window(handle, |_, _, cx| {
        view.update(cx, |view, cx| {
            view.picks.insert(7, vec![0, 2]);
            assert!(!view.submit_pick(7, None, cx));
            assert_eq!(view.picks_of(7), [0, 2], "what was picked is still picked");
            view.say_again("once more".into(), Vec::new(), cx);
            assert!(!view.spoke);
            view.stop(cx);
        });
        assert_eq!(notes(&terminal, cx), [NOT_SENT_RECONNECTING]);
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_pencil_of_a_message_keeps_what_is_attached_to_the_draft_and_adds_the_files_of_the_message(cx: &mut TestAppContext) {
    let old = a_file("old.txt");
    let said = vec![Event::User { text: "an older question".into(), queued: false, files: vec![old.to_str().unwrap().into()] }];
    let (handle, _terminal, view) = chat_window(cx, true, said);
    let draft = a_file("draft.txt");
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.attach(std::slice::from_ref(&draft), cx);
            view.composer.update(cx, |input, cx| input.set_value("my draft", window, cx));
            view.edit_message(0, window, cx);
            assert_eq!(view.draft(cx), "an older question");
            assert_eq!(view.attached(), [draft.to_str().unwrap(), old.to_str().unwrap()], "the files of the draft stay, those of the message come on top");
        });
    })
    .unwrap();
}

#[gpui_kit::test]
fn what_the_pencil_put_aside_comes_back_with_command_z(cx: &mut TestAppContext) {
    let said = vec![Event::User { text: "an older question".into(), queued: false, files: Vec::new() }];
    let (handle, _terminal, view) = chat_window(cx, true, said);
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.composer.update(cx, |input, cx| input.set_value("my draft", window, cx));
            view.edit_message(0, window, cx);
            assert_eq!(view.draft(cx), "an older question");
        });
        window.render_frame(cx);
        window.press("cmd-z", cx);
        assert_eq!(view.read(cx).draft(cx), "my draft", "the draft is in the history of the field");
    })
    .unwrap();
}

#[gpui_kit::test]
fn what_a_conversation_that_begins_again_leaves_behind_in_the_window_is_let_go_of(cx: &mut TestAppContext) {
    let said = vec![
        Event::User { text: "one".into(), queued: false, files: Vec::new() },
        Event::Said { text: "two".into(), fresh: true },
        Event::User { text: "three".into(), queued: false, files: Vec::new() },
    ];
    let (handle, terminal, view) = chat_window(cx, true, said);
    cx.update_window(handle, |_, _, cx| {
        view.update(cx, |view, cx| {
            for ix in 0..3 {
                view.strips.borrow_mut().insert(ix, cx.focus_handle());
            }
            view.copied = Some((2, Instant::now()));
        });
        // The program begins again, with one message.
        let again = [
            Event::Reset,
            Event::Hello { who: "Claude".into(), cwd: "/w".into(), ready: true, session: Some("s2".into()) },
            Event::User { text: "fresh".into(), queued: false, files: Vec::new() },
        ];
        terminal.update(cx, |terminal, cx| terminal.hears(&again, cx));
        view.update(cx, |view, cx| {
            view.sync(cx);
            assert!(view.strips.borrow().is_empty(), "the focus handles of messages that are gone are let go of");
            assert!(view.copied.is_none(), "and a tick of Copied is not left for the message that has that place now");
        });
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_message_too_long_for_the_program_to_take_stays_in_the_field_and_the_chat_says_so(cx: &mut TestAppContext) {
    let (handle, terminal, view) = chat_window(cx, true, Vec::new());
    // More than half of what the program takes as one command, as words.
    let long = "word ".repeat(40_000);
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.composer.update(cx, |input, cx| input.set_value(long.clone(), window, cx));
            view.send(window, cx);
            assert_eq!(view.draft(cx), long, "what is refused is not taken out of the field");
            assert!(view.recall.said.is_empty());
        });
        let said = notes(&terminal, cx);
        assert!(said.len() == 1 && said[0].starts_with("not sent"), "{said:?}");
        // A message of a size that is taken goes.
        view.update(cx, |view, cx| {
            view.composer.update(cx, |input, cx| input.set_value("word ".repeat(10_000), window, cx));
            view.send(window, cx);
            assert_eq!(view.draft(cx), "");
        });
    })
    .unwrap();
}
