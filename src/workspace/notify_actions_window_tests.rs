//! What a press on a button of a banner does in the window (`notify_actions.rs`): `Allow` and `Deny` are the Thread's own `Allow` and
//! `Reject` for THAT ask, and `Open` is the click that brings the pane up. A real window of GPUI's test platform, tabs that are a shell and a
//! Thread whose program told what an agent tells (nothing real is started, and no banner of the system is posted). The session of this
//! window is down, as a far computer's is when its link drops, so an answer is tried and says it was not sent: that it goes, once, and
//! that a second one does not, are pinned over a session that is up in `chat_ui/window_tests/banner_answer.rs`; the shell's side, which
//! asks the queue for the ask, is in `shell/banner_buttons_tests.rs`.

use super::door_tests::{quiet_workspace, tab_of};
use super::notify_actions::Declined;
use super::popover_kit;
use super::*;
use crate::chat::{AskKind, Detail, Event, Input, Shape};
use crate::chat_ui::ChatView;
use gpui_kit::{AnyWindowHandle, Entity, TestAppContext};

type Opened = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

/// What the program of a Thread tells when it is up and has been asked to run the tests. What a Thread has written is kept under its session,
/// its pane and its folder (and by the whole test process), so each pane has its own: the tests do not read each other's words.
fn told(pane: PaneId) -> Vec<Event> {
    vec![
        Event::Reset,
        Event::Hello { who: "Claude".into(), cwd: format!("/w/banner/{pane}"), ready: true, session: Some(format!("banner-test-{pane}")) },
        Event::User { text: "run the tests".into(), queued: false, files: Vec::new() },
        Event::Working { doing: Some("thinking".into()), secs: 0 },
    ]
}

/// What the agent tells when it asks leave to run `command`, the call titled by the program's name as agents do: the permission is ask `id`,
/// with the agent's own yes once, yes always and no.
fn runs(id: u64, command: &str) -> Vec<Event> {
    let program = command.split(' ').next().unwrap_or(command);
    vec![
        Event::ToolBegan { id: format!("call-{id}"), title: program.into(), kind: "execute".into(), parent: None, agent: None, args: None },
        Event::Ask {
            id,
            what: AskKind::Permission,
            title: program.into(),
            details: vec![Detail::Output(format!("$ {command}"))],
            offers: vec!["Allow once".into(), "Allow always".into(), "Reject".into()],
            shape: Shape::default(),
        },
    ]
}

/// A window of two tabs: a shell in front, and the Thread of `pane` behind it, which tells `then` after it is up.
fn window_with_thread(cx: &mut TestAppContext, pane: PaneId, then: Vec<Event>) -> Opened {
    let opened = popover_kit::window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[pane - 1], "shell", window, cx);
        tab_of(&mut ws, &[pane], "thread", window, cx);
        ws.active = 0;
        ws
    });
    hear(cx, &opened, pane, told(pane));
    hear(cx, &opened, pane, then);
    ChatView::forget_told();
    opened
}

/// The pane's program tells these, and the pane says that it changed, as it does when output has come in: the Thread's view learns of them.
fn hear(cx: &mut TestAppContext, opened: &Opened, pane: PaneId, events: Vec<Event>) {
    let terminal = cx.update(|cx| opened.2.read(cx).panes[&pane].terminal.clone());
    cx.update(|cx| {
        terminal.update(cx, |terminal, cx| {
            terminal.hears(&events, cx);
            cx.notify();
        })
    });
    cx.run_until_parked();
}

/// What a banner for ask `ask` of the Thread of `pane` would say of what a yes allows, as the window says it now.
fn line_of(cx: &mut TestAppContext, opened: &Opened, pane: PaneId, ask: u64) -> Option<String> {
    cx.update(|cx| opened.2.read(cx).banner_line(pane, ask, cx))
}

/// A press of `Allow` (or of `Deny`) on the banner that said `said`, for ask `ask` of the Thread of `pane`: what the shell asks of the window.
fn press(cx: &mut TestAppContext, (_, handle, workspace): &Opened, pane: PaneId, ask: u64, said: &str, allow: bool) -> Result<(), Declined> {
    handle.update(cx, |_, window, cx| workspace.update(cx, |ws, cx| ws.answer_from_banner(pane, ask, said, allow, window, cx))).expect("the window is open")
}

/// The line at the foot of the window now.
fn notice(cx: &mut TestAppContext, opened: &Opened) -> Option<String> {
    cx.update(|cx| opened.2.read(cx).notices.shown().map(|notice| notice.text.clone()))
}

/// The tab in front.
fn front(cx: &mut TestAppContext, opened: &Opened) -> usize {
    cx.update(|cx| opened.2.read(cx).active)
}

/// What the Thread said to the agent in answer to ask `ask`: the choices, in order, that were picked (`Allow once` is 0, `Reject` is 2).
fn answers(ask: u64) -> Vec<Option<usize>> {
    ChatView::said_so()
        .into_iter()
        .filter_map(|said| match said {
            Input::Answer { ask: of, choice } if of == ask => Some(choice),
            _ => None,
        })
        .collect()
}

const COMMAND: &str = "cargo test --release";

/// What the window says when a yes could not be sent: the Thread's own words, which the card has too.
const NOT_SENT: Declined = Declined::NotSent("Not sent: reconnecting");

#[gpui_kit::test]
fn a_yes_from_a_banner_is_the_card_s_allow_once_and_where_it_cannot_go_the_window_says_why(cx: &mut TestAppContext) {
    let opened = window_with_thread(cx, 61, runs(1, COMMAND));
    let said = line_of(cx, &opened, 61, 1).expect("a banner can say this ask whole");
    assert!(said.contains(COMMAND), "the line says what a yes allows, whole: {said}");
    assert!(crate::notify::fits_a_banner(&said), "and it is a line a banner holds: {said}");
    assert_eq!(press(cx, &opened, 61, 1, &said, true), Err(NOT_SENT));
    assert_eq!(answers(1), vec![Some(0)], "the Thread was told Allow once, and never Allow always");
    assert_eq!(front(cx, &opened), 0, "a yes from a banner brings nothing to the front: the person went on where he was");
    assert_eq!(notice(cx, &opened).as_deref(), Some("Not sent: reconnecting"), "and the window says where the person is why it did not go");
}

#[gpui_kit::test]
fn a_no_from_a_banner_is_the_card_s_reject(cx: &mut TestAppContext) {
    let opened = window_with_thread(cx, 62, runs(1, COMMAND));
    let said = line_of(cx, &opened, 62, 1).expect("a banner can say this ask whole");
    assert_eq!(press(cx, &opened, 62, 1, &said, false), Err(NOT_SENT));
    assert_eq!(answers(1), vec![Some(2)], "the Thread was told Reject, and nothing else");
}

#[gpui_kit::test]
fn a_press_for_an_ask_that_the_next_ask_has_replaced_is_not_given_to_the_next_one(cx: &mut TestAppContext) {
    let opened = window_with_thread(cx, 64, runs(1, COMMAND));
    let said = line_of(cx, &opened, 64, 1).expect("a banner can say this ask whole");
    // The agent was answered in the window, and asks the next thing.
    hear(cx, &opened, 64, vec![Event::Answered { id: 1, label: Some("Allowed".into()), ok: true }]);
    hear(cx, &opened, 64, runs(2, "rm -r build"));
    assert!(line_of(cx, &opened, 64, 2).is_some(), "the next ask is one that a banner can be told for");
    // The banner of the first is pressed late, in the very words it had.
    assert_eq!(press(cx, &opened, 64, 1, &said, true), Err(Declined::Gone));
    assert_eq!(press(cx, &opened, 64, 1, &said, false), Err(Declined::Gone));
    assert!(answers(1).is_empty() && answers(2).is_empty(), "nothing was said to the agent, for the first or for the second");
    assert_eq!(notice(cx, &opened).as_deref(), Some("That is not asked any more"));
}

#[gpui_kit::test]
fn a_press_that_holds_other_words_than_the_ask_has_now_is_not_given(cx: &mut TestAppContext) {
    let opened = window_with_thread(cx, 65, runs(1, COMMAND));
    // The banner said `ls`; what the Thread asks is `cargo test --release`: a yes would be for what the person did not see.
    assert_eq!(press(cx, &opened, 65, 1, "Run `ls`", true), Err(Declined::Changed));
    assert_eq!(press(cx, &opened, 65, 1, "", true), Err(Declined::Changed));
    assert!(answers(1).is_empty(), "nothing was said to the agent");
    assert_eq!(notice(cx, &opened).as_deref(), Some("That ask changed. Open it to see"));
    // The ask is still asked, and what it says whole is still pressable.
    let said = line_of(cx, &opened, 65, 1).expect("the ask still waits");
    assert_eq!(press(cx, &opened, 65, 1, &said, true), Err(NOT_SENT));
    assert_eq!(answers(1), vec![Some(0)], "the one try that was made is the Thread's Allow once");
}

#[gpui_kit::test]
fn an_ask_that_has_more_to_it_than_a_line_has_no_line_and_is_never_answered_from_a_banner(cx: &mut TestAppContext) {
    let long = format!("cargo test --release --features {}", "a".repeat(90));
    let opened = window_with_thread(cx, 66, runs(1, &long));
    assert_eq!(line_of(cx, &opened, 66, 1), None, "a command past the bound is for the Thread's card, which shows it whole");
    assert_eq!(press(cx, &opened, 66, 1, &format!("Run `{long}`"), true), Err(Declined::Changed));
    assert!(answers(1).is_empty());
}

#[gpui_kit::test]
fn a_question_has_no_line_either_it_is_answered_in_the_thread(cx: &mut TestAppContext) {
    // A window holds one Thread at a time here: a test that opens a second takes the lock of the first one's window and waits for itself.
    let opened = window_with_thread(
        cx,
        68,
        vec![Event::Ask {
            id: 1,
            what: AskKind::Question,
            title: "Which database?".into(),
            details: Vec::new(),
            offers: vec!["Postgres".into(), "SQLite".into()],
            shape: Shape::default(),
        }],
    );
    assert_eq!(line_of(cx, &opened, 68, 1), None);
    assert_eq!(press(cx, &opened, 68, 1, "Which database", true), Err(Declined::Changed));
    assert!(answers(1).is_empty(), "no answer was said to the agent");
}

#[gpui_kit::test]
fn a_change_to_read_is_not_a_line_either(cx: &mut TestAppContext) {
    let opened = window_with_thread(
        cx,
        67,
        vec![Event::Ask {
            id: 1,
            what: AskKind::Permission,
            title: "Edit src/main.rs".into(),
            details: vec![
                Detail::File("src/main.rs".into()),
                Detail::Removed("let old = 1;".into()),
                Detail::Added("let new = 2;".into()),
            ],
            offers: vec!["Allow once".into(), "Allow always".into(), "Reject".into()],
            shape: Shape::default(),
        }],
    );
    assert_eq!(line_of(cx, &opened, 67, 1), None, "what the card shows as a change to read, a banner cannot say");
    assert_eq!(press(cx, &opened, 67, 1, "Edit src/main.rs", true), Err(Declined::Changed));
    assert!(answers(1).is_empty());
}

#[gpui_kit::test]
fn open_brings_the_pane_that_the_banner_is_about_to_the_front(cx: &mut TestAppContext) {
    let opened = window_with_thread(cx, 69, runs(1, COMMAND));
    assert_eq!(front(cx, &opened), 0, "the shell is in front, as when the person is away in another tab");
    let shown = opened.1.update(cx, |_, window, cx| opened.2.update(cx, |ws, cx| ws.reveal(69, window, cx))).expect("the window is open");
    assert!(shown, "the pane is in a tab");
    assert_eq!(front(cx, &opened), 1, "the Thread's tab is in front");
    let focused = cx.update(|cx| opened.2.read(cx).tabs[1].focused);
    assert_eq!(focused, 69, "and the pane is the one with the keyboard");
    // A pane that is not in a tab is not brought: the press is dropped.
    let shown = opened.1.update(cx, |_, window, cx| opened.2.update(cx, |ws, cx| ws.reveal(970, window, cx))).expect("the window is open");
    assert!(!shown);
}

#[gpui_kit::test]
fn a_press_for_a_pane_that_is_gone_is_dropped_and_the_window_says_nothing(cx: &mut TestAppContext) {
    let opened = window_with_thread(cx, 71, runs(1, COMMAND));
    let said = line_of(cx, &opened, 71, 1).expect("a banner can say this ask whole");
    // The tab of the Thread is closed while the banner is up.
    opened.1.update(cx, |_, window, cx| opened.2.update(cx, |ws, cx| ws.close_pane_by_id(71, window, cx))).expect("the window is open");
    cx.run_until_parked();
    assert_eq!(press(cx, &opened, 71, 1, &said, true), Err(Declined::Gone));
    assert_eq!(press(cx, &opened, 71, 1, &said, false), Err(Declined::Gone));
    assert!(answers(1).is_empty(), "nothing was said, and there was nobody to say it to");
    assert_eq!(notice(cx, &opened), None, "a pane that is gone has no window to say it in");
    assert_eq!(line_of(cx, &opened, 71, 1), None);
    // A pane that never was is the same.
    assert_eq!(press(cx, &opened, 972, 1, &said, true), Err(Declined::Gone));
}
