//! A Thread that goes on by itself when its agent's limit resets (`limit_go_on.rs`, build137 t3, I03): it says `continue` at the reset and not before,
//! puts a line in the Thread that says it did and when, and does not tell the same reset by a banner as well; it is held back by a Stop, a message
//! of the person's own, a draft, another account, an agent that may do everything without asking (by its start words or by the mode it is in now),
//! the switch turned off, and a window that was closed and opened again; it goes on once for each reset, again at the next one, and at most six
//! times in a day. A real window of GPUI's test platform; the Threads are stand-in panes whose program told what an agent tells (nothing real is
//! started and nothing is posted to the system). The time is handed to the window's look as an argument, as its tick hands it, so no test waits for
//! a clock, and the link to a session server that a word is sent through is pretended up where a test is about what happens once the word went.

use super::door_tests::{quiet_workspace, tab_of};
use super::limit_resume::Waits;
use super::popover_kit;
use super::*;
use crate::chat::{AskKind, Choose, Detail, Event, How, Input, Item, Setting, Shape};
use crate::chat_ui::ChatView;
use crate::config::LimitWait;
use crate::sessions::Product;
use gpui_kit::{AnyWindowHandle, Entity, TestAppContext};
use std::cell::RefCell;
use std::rc::Rc;

type Opened = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

/// A moment, the one at which the window reads a stop, and the one at which what it said resets (two hours after it read it).
const NOW: i64 = 1_790_000_000;
const STOPPED: i64 = NOW + 10;
const RESET: i64 = STOPPED + 7200;
const LIMIT: &str = "it failed: You've hit your usage limit. Try again in 2 hours.";

/// The line a Thread of Claude Code is started with, as its pane has it: asks before it acts.
const CLAUDE: &str = "\"$CURSIO_BIN\" acp --name \"Claude Code\" -- npx -y @agentclientprotocol/claude-agent-acp";
/// The same, with Cursio's own `--approve all`: every ask of the agent is answered for it.
const CLAUDE_ALL: &str = "\"$CURSIO_BIN\" acp --name \"Claude Code\" --approve all -- npx -y @agentclientprotocol/claude-agent-acp";

/// Nobody is in the window while a test runs (a banner is told only then), and the process's flag is given back when the test ends, also when
/// an assertion fails.
struct Away;

impl Away {
    fn new() -> Away {
        crate::notify::pretend_active(Some(false));
        Away
    }
}

impl Drop for Away {
    fn drop(&mut self) {
        crate::notify::pretend_active(None);
    }
}

/// A store of accounts that is the test's own and has no account in it: what the person has on this Mac is never read.
fn store(name: &str) -> (std::path::PathBuf, impl Drop) {
    let dir = crate::testkit::scratch::fresh(name);
    // The guard borrows its argument for as long as it lives; the name of a scratch folder is a few bytes.
    let leaked: &'static std::path::Path = Box::leak(dir.clone().into_boxed_path());
    (dir, crate::testkit::accounts::accounts_dir_for_test(leaked))
}

/// What the program of a Thread tells when it is up and has been asked to run the tests; each pane has a session of its own.
fn told(pane: PaneId) -> Vec<Event> {
    vec![
        Event::Reset,
        Event::Hello { who: "Claude Code".into(), cwd: format!("/w/go-on/{pane}"), ready: true, session: Some(format!("go-on-test-{pane}")) },
        Event::User { text: "run the tests".into(), queued: false, files: Vec::new() },
        Event::Working { doing: Some("thinking".into()), secs: 0 },
    ]
}

fn ends_well() -> Vec<Event> {
    vec![Event::Done { how: How::Fine, words: "done".into(), secs: 5 }]
}

/// The end of a turn that ran into a limit, and what the person had asked it.
fn stops(words: &str) -> Vec<Event> {
    vec![Event::User { text: "go on".into(), queued: false, files: Vec::new() }, Event::Done { how: How::Failed, words: words.into(), secs: 4 }]
}

/// The mode that a Thread says it is in, as an agent's own Settings event says it.
fn in_mode(mode: &str) -> Event {
    let choice = |value: &str| Choose { value: value.into(), name: value.into(), note: String::new(), group: String::new() };
    Event::Settings {
        items: vec![Setting {
            id: "mode".into(),
            name: "Mode".into(),
            category: "mode".into(),
            current: mode.into(),
            choices: ["default", "plan", "acceptEdits", "bypassPermissions"].into_iter().map(choice).collect(),
            note: String::new(),
        }],
    }
}

/// A window of two tabs, a shell in front and the Thread of `pane` behind it that was started as `command` (none: no line of its own, so what it
/// may do is not known), with the switch on. It is told `then` after it is up.
fn window_with_thread(cx: &mut TestAppContext, pane: PaneId, command: Option<&str>, then: Vec<Event>) -> Opened {
    let opened = popover_kit::window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        ws.config.limit_go_on = true;
        tab_of(&mut ws, &[pane - 1], "shell", window, cx);
        tab_of(&mut ws, &[pane], "thread", window, cx);
        ws.active = 0;
        ws
    });
    if let Some(line) = command {
        let terminal = cx.update(|cx| opened.2.read(cx).panes[&pane].terminal.clone());
        cx.update(|cx| terminal.update(cx, |terminal, _| terminal.started_as(line)));
    }
    hear(cx, &opened, pane, told(pane));
    hear(cx, &opened, pane, then);
    ChatView::forget_told();
    opened
}

/// The pane's program tells these, and the pane says that it changed, as it does when output has come in.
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

/// The window looks at its Threads at the time `now`, as its tick does.
fn look(cx: &mut TestAppContext, (_, handle, ws): &Opened, now: i64) {
    handle.update(cx, |_, window, cx| ws.update(cx, |ws, cx| ws.look_at_limits_at(now, window, cx))).expect("the window is open");
    cx.run_until_parked();
}

/// Two looks with nothing new between them: what the Thread holds is read, and then it is known to be at rest.
fn settle(cx: &mut TestAppContext, opened: &Opened) {
    look(cx, opened, NOW);
    look(cx, opened, NOW + 1);
}

/// The Thread of `pane` runs into a limit with these words, and the window reads it at `now`.
fn runs_into(cx: &mut TestAppContext, opened: &Opened, pane: PaneId, words: &str, now: i64) {
    hear(cx, opened, pane, stops(words));
    look(cx, opened, now);
}

/// A window with a Thread of Claude Code at a limit that resets at `RESET`, and the window has read it: planned, and waited for.
fn at_its_limit(cx: &mut TestAppContext, pane: PaneId, command: Option<&str>) -> Opened {
    let opened = window_with_thread(cx, pane, command, ends_well());
    settle(cx, &opened);
    runs_into(cx, &opened, pane, LIMIT, STOPPED);
    assert_eq!(waiting(cx, &opened).len(), 1, "the stop is noted when it is read");
    opened
}

/// The same, with the Thread in the mode `mode` from before its stop is read: what it may do at the stop is the mode's.
fn at_its_limit_in(cx: &mut TestAppContext, pane: PaneId, command: Option<&str>, mode: &str) -> Opened {
    let mut then = vec![in_mode(mode)];
    then.extend(ends_well());
    let opened = window_with_thread(cx, pane, command, then);
    settle(cx, &opened);
    runs_into(cx, &opened, pane, LIMIT, STOPPED);
    assert_eq!(waiting(cx, &opened).len(), 1, "the stop is noted when it is read");
    opened
}

type Told = Rc<RefCell<Vec<(PaneId, String)>>>;

/// What the window told the shell of a limit's reset: the pane and the conversation. A banner is what a Thread that did not go on is left to.
fn listen(cx: &mut TestAppContext, opened: &Opened) -> (Told, gpui_kit::Subscription) {
    let told: Told = Rc::new(RefCell::new(Vec::new()));
    let log = told.clone();
    let subscription = cx.update(|cx| {
        cx.subscribe(&opened.2, move |_, event: &WorkspaceEvent, _| {
            if let WorkspaceEvent::LimitReset { note, thread, .. } = event {
                log.borrow_mut().push((note.pane, thread.clone()));
            }
        })
    });
    (told, subscription)
}

/// The Threads that are waited for.
fn waiting(cx: &mut TestAppContext, opened: &Opened) -> Vec<LimitWait> {
    cx.update(|cx| opened.2.read(cx).limit_waits.saved())
}

/// How many plans the window holds.
fn plans(cx: &mut TestAppContext, opened: &Opened) -> usize {
    cx.update(|cx| opened.2.read(cx).limit_waits.go_on.plans_kept())
}

/// How many times the Thread was told `continue` since the test began.
fn continued() -> usize {
    ChatView::said_so().into_iter().filter(|said| matches!(said, Input::Say { text, .. } if text == "continue")).count()
}

/// The quiet notes of the Thread that say it went on by itself.
fn went_on_notes(cx: &mut TestAppContext, opened: &Opened, pane: PaneId) -> Vec<String> {
    cx.update(|cx| {
        let terminal = opened.2.read(cx).panes[&pane].terminal.clone();
        let log = terminal.read(cx).chat().expect("a Thread");
        log.items
            .iter()
            .filter_map(|item| match item {
                Item::Note { text, bad: false } if text.starts_with("Went on by itself") => Some(text.clone()),
                _ => None,
            })
            .collect()
    })
}

fn chat_of(cx: &mut TestAppContext, opened: &Opened, pane: PaneId) -> Entity<ChatView> {
    cx.update(|cx| opened.2.read(cx).panes[&pane].chat.clone()).expect("the pane shows a Thread")
}

#[gpui_kit::test]
fn a_thread_that_stopped_for_a_limit_goes_on_at_the_reset_and_not_before_and_says_so_and_is_not_told_by_a_banner_too(cx: &mut TestAppContext) {
    let _away = Away::new();
    let (_dir, _store) = store("go-on-at-reset");
    let _link = crate::terminal::pretend_link_up();
    let opened = at_its_limit(cx, 301, Some(CLAUDE));
    let (told, _listening) = listen(cx, &opened);
    assert_eq!(plans(cx, &opened), 1, "what the Thread was like is kept for this stop");

    look(cx, &opened, RESET - 1);
    assert_eq!(continued(), 0, "never before the limit has reset");
    assert!(went_on_notes(cx, &opened, 301).is_empty());

    look(cx, &opened, RESET);
    assert_eq!(continued(), 1, "the Thread was told `continue`, as a Send of the person's says it");
    let notes = went_on_notes(cx, &opened, 301);
    assert_eq!(notes.len(), 1, "and says in its own rows that it did: {notes:?}");
    assert_eq!(notes[0], crate::workspace::limit_go_on::went_on_words(RESET));
    assert!(told.borrow().is_empty(), "a reset that was gone on is not also told by a banner");
    assert!(waiting(cx, &opened).is_empty() && plans(cx, &opened) == 0, "it is not waited for any more");

    // Once: not at the next look, not when the Thread tells something else and stands where it stood, not a day later.
    look(cx, &opened, RESET + 1);
    hear(cx, &opened, 301, vec![Event::Note { text: "a note".into(), bad: false }]);
    look(cx, &opened, RESET + 2);
    look(cx, &opened, RESET + 86_400);
    assert_eq!(continued(), 1);
    assert_eq!(went_on_notes(cx, &opened, 301).len(), 1);
}

#[gpui_kit::test]
fn a_reset_one_second_away_is_gone_on_one_second_later_and_not_at_the_moment_it_was_read(cx: &mut TestAppContext) {
    let _away = Away::new();
    let (_dir, _store) = store("go-on-one-second");
    let _link = crate::terminal::pretend_link_up();
    let opened = window_with_thread(cx, 302, Some(CLAUDE), ends_well());
    settle(cx, &opened);
    runs_into(cx, &opened, 302, "it failed: usage limit reached. Try again in 1 second.", STOPPED);
    assert_eq!(waiting(cx, &opened)[0].resets_at, STOPPED + 1);
    look(cx, &opened, STOPPED);
    assert_eq!(continued(), 0);
    look(cx, &opened, STOPPED + 1);
    assert_eq!(continued(), 1, "a second later");
    assert_eq!(went_on_notes(cx, &opened, 302).len(), 1);
}

#[gpui_kit::test]
fn a_reset_that_is_over_already_is_not_waited_for_and_nothing_is_said_for_it(cx: &mut TestAppContext) {
    let _away = Away::new();
    let (_dir, _store) = store("go-on-in-the-past");
    let _link = crate::terminal::pretend_link_up();
    let opened = window_with_thread(cx, 303, Some(CLAUDE), ends_well());
    settle(cx, &opened);
    // The time the agent gave is the past; and "now" is not the future either.
    for words in ["it failed: usage limit reached|1700000000", "it failed: usage limit reached. Try again in 0 seconds."] {
        runs_into(cx, &opened, 303, words, STOPPED);
        assert!(waiting(cx, &opened).is_empty(), "{words}");
        assert_eq!(plans(cx, &opened), 0);
    }
    look(cx, &opened, STOPPED + 10_000);
    assert_eq!(continued(), 0);
    assert!(went_on_notes(cx, &opened, 303).is_empty());
}

#[gpui_kit::test]
fn a_stop_that_nothing_says_the_end_of_is_never_gone_on_either(cx: &mut TestAppContext) {
    let _away = Away::new();
    let (_dir, _store) = store("go-on-uncertain");
    let _link = crate::terminal::pretend_link_up();
    let opened = window_with_thread(cx, 304, Some(CLAUDE), ends_well());
    settle(cx, &opened);
    // A clock time says no day and no place unless it names its zone: with its zone it is read (`limit_resume::tests`) and the Thread is waited
    // for, so what stays here is a clock with no zone and one with a zone that is none.
    for words in [
        "it failed: usage limit reached",
        "it failed: 5-hour limit reached \u{b7} resets 3pm",
        "it failed: 5-hour limit reached \u{b7} resets 3pm (Nowhere/Land)",
        "it failed: usage limit reached. Try again in about 2 hours",
        "it failed: ECONNRESET. Try again in 2 hours",
    ] {
        runs_into(cx, &opened, 304, words, STOPPED);
        assert!(waiting(cx, &opened).is_empty(), "{words}");
    }
    look(cx, &opened, STOPPED + 100_000);
    assert_eq!(continued(), 0);
}

#[gpui_kit::test]
fn a_message_of_the_persons_own_after_the_stop_cancels_it_and_the_banner_has_nothing_to_tell_either(cx: &mut TestAppContext) {
    let _away = Away::new();
    let (_dir, _store) = store("go-on-message");
    let _link = crate::terminal::pretend_link_up();
    let opened = at_its_limit(cx, 305, Some(CLAUDE));
    let (told, _listening) = listen(cx, &opened);
    hear(cx, &opened, 305, vec![Event::User { text: "never mind, do this".into(), queued: false, files: Vec::new() }, Event::Done { how: How::Fine, words: "done".into(), secs: 5 }]);
    look(cx, &opened, RESET);
    assert_eq!(continued(), 0, "the Thread is not where the limit left it");
    assert!(went_on_notes(cx, &opened, 305).is_empty());
    assert!(told.borrow().is_empty(), "and it is not told of by a banner either");
    assert!(waiting(cx, &opened).is_empty());
}

#[gpui_kit::test]
fn a_stop_asked_in_the_thread_after_the_stop_of_the_limit_cancels_it_and_leaves_the_banner(cx: &mut TestAppContext) {
    let _away = Away::new();
    let (_dir, _store) = store("go-on-stop");
    let _link = crate::terminal::pretend_link_up();
    let opened = at_its_limit(cx, 306, Some(CLAUDE));
    let (told, _listening) = listen(cx, &opened);
    let chat = chat_of(cx, &opened, 306);
    cx.update(|cx| chat.update(cx, |chat, cx| chat.stop_for_test(cx)));
    ChatView::forget_told();
    look(cx, &opened, RESET);
    assert_eq!(continued(), 0, "the person said Stop: it does not go on without them");
    assert!(went_on_notes(cx, &opened, 306).is_empty());
    assert_eq!(told.borrow().len(), 1, "the Thread still stands at its limit, so the person is told as they would have been without the switch");
}

#[gpui_kit::test]
fn a_draft_left_in_the_field_holds_it_back(cx: &mut TestAppContext) {
    let _away = Away::new();
    let (_dir, _store) = store("go-on-draft");
    let _link = crate::terminal::pretend_link_up();
    let opened = at_its_limit(cx, 307, Some(CLAUDE));
    let (told, _listening) = listen(cx, &opened);
    let chat = chat_of(cx, &opened, 307);
    opened.1.update(cx, |_, window, cx| chat.update(cx, |chat, cx| chat.type_text("wait for me", window, cx))).expect("the window is open");
    ChatView::forget_told();
    look(cx, &opened, RESET);
    assert_eq!(continued(), 0, "the person is at work in this Thread");
    assert_eq!(told.borrow().len(), 1, "and is told, as they would have been");
}

#[gpui_kit::test]
fn another_account_of_the_agent_than_the_one_that_ran_into_the_limit_holds_it_back(cx: &mut TestAppContext) {
    let _away = Away::new();
    let (dir, _store) = store("go-on-account");
    let _link = crate::terminal::pretend_link_up();
    let now = crate::limits::now();
    crate::accounts::add_in(&dir, Product::Claude, "alpha", now).unwrap();
    crate::accounts::add_in(&dir, Product::Claude, "beta", now).unwrap();
    crate::accounts::use_profile_in(&dir, Product::Claude, "alpha", now).unwrap();
    let opened = at_its_limit(cx, 308, Some(CLAUDE));
    let (told, _listening) = listen(cx, &opened);
    crate::accounts::use_profile_in(&dir, Product::Claude, "beta", now).unwrap();
    ChatView::forget_told();
    look(cx, &opened, RESET);
    assert_eq!(continued(), 0, "the limit was alpha's, and the Thread would run as beta");
    assert_eq!(told.borrow().len(), 1);
}

#[gpui_kit::test]
fn the_same_account_all_the_while_does_not_hold_it_back(cx: &mut TestAppContext) {
    let _away = Away::new();
    let (dir, _store) = store("go-on-same-account");
    let _link = crate::terminal::pretend_link_up();
    let now = crate::limits::now();
    crate::accounts::add_in(&dir, Product::Claude, "alpha", now).unwrap();
    crate::accounts::use_profile_in(&dir, Product::Claude, "alpha", now).unwrap();
    let opened = at_its_limit(cx, 309, Some(CLAUDE));
    look(cx, &opened, RESET);
    assert_eq!(continued(), 1);
    assert_eq!(went_on_notes(cx, &opened, 309).len(), 1);
}

#[gpui_kit::test]
fn a_wait_that_a_window_that_was_closed_kept_never_goes_on_and_is_told_as_it_always_was(cx: &mut TestAppContext) {
    let _away = Away::new();
    let (_dir, _store) = store("go-on-closed");
    let _link = crate::terminal::pretend_link_up();
    // The Thread holds its stop (as it is told again to a window that is opened later), and the layout kept the wait.
    let opened = window_with_thread(cx, 310, Some(CLAUDE), stops(LIMIT));
    let (told, _listening) = listen(cx, &opened);
    let kept = [LimitWait { thread: "go-on-test-310".into(), name: "Thread".into(), resets_at: NOW + 3000, row: Some(4) }];
    opened.2.update(cx, |ws, _| ws.limit_waits = Waits::load(&kept, NOW));
    look(cx, &opened, NOW);
    look(cx, &opened, NOW + 1);
    assert_eq!(plans(cx, &opened), 0, "a wait of a window that is over has no row of this run, so it has no plan");
    look(cx, &opened, NOW + 3000);
    assert_eq!(continued(), 0, "closing the window cancels it");
    assert!(went_on_notes(cx, &opened, 310).is_empty());
    assert_eq!(told.borrow().len(), 1, "the banner is what the wait was kept for");
}

#[gpui_kit::test]
fn an_agent_that_may_do_everything_without_asking_does_not_go_on_by_itself_by_its_words_or_by_its_mode(cx: &mut TestAppContext) {
    let _away = Away::new();
    let (_dir, _store) = store("go-on-full");
    let _link = crate::terminal::pretend_link_up();
    // Cursio's own `--approve all`.
    let opened = at_its_limit(cx, 311, Some(CLAUDE_ALL));
    let (told, _listening) = listen(cx, &opened);
    look(cx, &opened, RESET);
    assert_eq!(continued(), 0, "every ask of the agent is answered for it");
    assert_eq!(told.borrow().len(), 1, "the person is told, and presses Continue");
    drop(opened);

    // Started plainly, and put in the mode that asks nothing after the stop was read.
    let opened = at_its_limit(cx, 312, Some(CLAUDE));
    let (told, _listening) = listen(cx, &opened);
    hear(cx, &opened, 312, vec![in_mode("bypassPermissions")]);
    look(cx, &opened, RESET);
    assert_eq!(continued(), 0, "what it may do NOW is what counts, not what it was started with");
    assert_eq!(told.borrow().len(), 1);
    drop(opened);

    // The same Thread in the mode that changes files and asks before commands, from before its stop, goes on. (Until build150 it was put in that mode
    // AFTER the stop and went on; a mode that gives more than the Thread had when its stop was read is held now, the test below.)
    let opened = at_its_limit_in(cx, 313, Some(CLAUDE), "acceptEdits");
    look(cx, &opened, RESET);
    assert_eq!(continued(), 1, "files change without asking, commands still ask: it goes on");
}

#[gpui_kit::test]
fn a_mode_that_gives_the_agent_more_power_after_the_stop_holds_it_back_and_one_that_gives_less_does_not(cx: &mut TestAppContext) {
    let _away = Away::new();
    let (_dir, _store) = store("go-on-power-moved");
    let _link = crate::terminal::pretend_link_up();
    // In plan mode when the limit was read, in the mode that changes files at the reset: the Thread may do more than it did, so it is not gone on.
    let opened = at_its_limit_in(cx, 322, Some(CLAUDE), "plan");
    let (told, _listening) = listen(cx, &opened);
    hear(cx, &opened, 322, vec![in_mode("acceptEdits")]);
    look(cx, &opened, RESET);
    assert_eq!(continued(), 0, "never with more power than it had when the stop was read");
    assert!(went_on_notes(cx, &opened, 322).is_empty());
    assert_eq!(told.borrow().len(), 1, "the person is told and presses Continue");
    drop(opened);

    // The mode that changes files at the stop and plan mode at the reset: less, so it goes on.
    let opened = at_its_limit_in(cx, 323, Some(CLAUDE), "acceptEdits");
    hear(cx, &opened, 323, vec![in_mode("plan")]);
    look(cx, &opened, RESET);
    assert_eq!(continued(), 1, "less power than it had is not held");
    assert_eq!(went_on_notes(cx, &opened, 323).len(), 1);
    drop(opened);

    // The same mode at both: it goes on, and the mode changing to another that is the same level does not hold it either.
    let opened = at_its_limit_in(cx, 324, Some(CLAUDE), "plan");
    hear(cx, &opened, 324, vec![in_mode("default")]);
    look(cx, &opened, RESET);
    assert_eq!(continued(), 1, "a mode that asks before everything is the same level as plan mode");
}

#[gpui_kit::test]
fn a_card_that_asks_something_when_the_limit_resets_holds_it_back_and_so_does_a_turn_that_is_at_work(cx: &mut TestAppContext) {
    let _away = Away::new();
    let (_dir, _store) = store("go-on-asking");
    let _link = crate::terminal::pretend_link_up();
    // The agent asks leave for something (a turn of the person's own that ran in between), so the Thread is not where the limit left it.
    let opened = at_its_limit(cx, 325, Some(CLAUDE));
    let (told, _listening) = listen(cx, &opened);
    hear(
        cx,
        &opened,
        325,
        vec![
            Event::ToolBegan { id: "call-1".into(), title: "cargo".into(), kind: "execute".into(), parent: None, agent: None, args: None },
            Event::Ask {
                id: 1,
                what: AskKind::Permission,
                title: "cargo".into(),
                details: vec![Detail::Output("$ cargo test".into())],
                offers: vec!["Allow once".into(), "Allow always".into(), "Reject".into()],
                shape: Shape::default(),
            },
        ],
    );
    look(cx, &opened, RESET);
    assert_eq!(continued(), 0, "a card that asks something waits for the person's answer, and no word is put over it");
    assert!(went_on_notes(cx, &opened, 325).is_empty());
    assert!(told.borrow().is_empty(), "and the Thread is not at its limit any more, so no banner says that it is");
    drop(opened);

    // The agent is at work when the limit resets (the person sent something in a way the window did not see as a message, or it began itself).
    let opened = at_its_limit(cx, 326, Some(CLAUDE));
    hear(cx, &opened, 326, vec![Event::Working { doing: Some("thinking".into()), secs: 0 }]);
    look(cx, &opened, RESET);
    assert_eq!(continued(), 0, "an agent that is already working is not told to continue");
    assert!(went_on_notes(cx, &opened, 326).is_empty());
}

#[gpui_kit::test]
fn an_agent_whose_power_is_not_read_does_not_go_on_by_itself(cx: &mut TestAppContext) {
    let _away = Away::new();
    let (_dir, _store) = store("go-on-unknown");
    let _link = crate::terminal::pretend_link_up();
    // A pane that was not started with a line of its own that names an agent of a card: nothing says what it may do.
    let opened = at_its_limit(cx, 314, None);
    let (told, _listening) = listen(cx, &opened);
    look(cx, &opened, RESET);
    assert_eq!(continued(), 0);
    assert_eq!(told.borrow().len(), 1);
}

#[gpui_kit::test]
fn the_switch_turned_off_before_the_reset_cancels_it_and_turned_on_after_the_stop_still_plans_it(cx: &mut TestAppContext) {
    let _away = Away::new();
    let (_dir, _store) = store("go-on-switch");
    let _link = crate::terminal::pretend_link_up();
    let opened = at_its_limit(cx, 315, Some(CLAUDE));
    let (told, _listening) = listen(cx, &opened);
    opened.2.update(cx, |ws, _| ws.config.limit_go_on = false);
    look(cx, &opened, RESET - 100);
    assert_eq!(plans(cx, &opened), 0, "what was planned under the switch is let go with it");
    look(cx, &opened, RESET);
    assert_eq!(continued(), 0, "the switch was off at the reset");
    assert_eq!(told.borrow().len(), 1, "the banner is what is left");
    drop(opened);

    // Off while the stop is read, on before the reset: the next look plans it.
    let opened = window_with_thread(cx, 316, Some(CLAUDE), ends_well());
    opened.2.update(cx, |ws, _| ws.config.limit_go_on = false);
    settle(cx, &opened);
    runs_into(cx, &opened, 316, LIMIT, STOPPED);
    assert_eq!(plans(cx, &opened), 0);
    opened.2.update(cx, |ws, _| ws.config.limit_go_on = true);
    look(cx, &opened, STOPPED + 5);
    assert_eq!(plans(cx, &opened), 1);
    look(cx, &opened, RESET);
    assert_eq!(continued(), 1);
}

#[gpui_kit::test]
fn it_needs_no_banner_and_the_switch_of_the_banner_does_not_stop_it(cx: &mut TestAppContext) {
    let _away = Away::new();
    let (_dir, _store) = store("go-on-no-banner");
    let _link = crate::terminal::pretend_link_up();
    let opened = window_with_thread(cx, 317, Some(CLAUDE), ends_well());
    opened.2.update(cx, |ws, _| {
        ws.config.notifications.enabled = false;
        ws.config.notifications.limit_reset = false;
    });
    let (told, _listening) = listen(cx, &opened);
    settle(cx, &opened);
    runs_into(cx, &opened, 317, LIMIT, STOPPED);
    assert_eq!(waiting(cx, &opened).len(), 1, "the stop is noted for the going on, banners or none");
    look(cx, &opened, RESET);
    assert_eq!(continued(), 1);
    assert!(told.borrow().is_empty());
}

#[gpui_kit::test]
fn a_word_that_did_not_go_out_is_no_going_on_and_says_nothing_of_it_and_leaves_the_banner(cx: &mut TestAppContext) {
    let _away = Away::new();
    let (_dir, _store) = store("go-on-link-down");
    // No link: the window has no session server to send through, as when a computer is being reached again.
    let opened = at_its_limit(cx, 318, Some(CLAUDE));
    let (told, _listening) = listen(cx, &opened);
    look(cx, &opened, RESET);
    assert_eq!(continued(), 1, "the word was offered to the Thread once");
    assert!(went_on_notes(cx, &opened, 318).is_empty(), "and the Thread does not say that it went on when it did not");
    assert_eq!(told.borrow().len(), 1, "the person is told that it can go on");
    look(cx, &opened, RESET + 5);
    assert_eq!(continued(), 1, "nothing is sent a second time for the same reset");
}

#[gpui_kit::test]
fn the_next_reset_is_gone_on_too_once_each_and_the_seventh_in_a_day_is_not(cx: &mut TestAppContext) {
    let _away = Away::new();
    let (_dir, _store) = store("go-on-again");
    let _link = crate::terminal::pretend_link_up();
    let opened = window_with_thread(cx, 319, Some(CLAUDE), ends_well());
    let (told, _listening) = listen(cx, &opened);
    settle(cx, &opened);
    let mut at = STOPPED;
    for n in 1..=crate::workspace::limit_go_on::MOST_A_DAY {
        runs_into(cx, &opened, 319, LIMIT, at);
        assert_eq!(waiting(cx, &opened).len(), 1, "stop {n}: a new stop is a new wait");
        look(cx, &opened, at + 7199);
        assert_eq!(continued(), n - 1);
        look(cx, &opened, at + 7200);
        assert_eq!(continued(), n, "reset {n} is gone on, once");
        assert_eq!(went_on_notes(cx, &opened, 319).len(), n);
        at += 7201;
    }
    assert!(told.borrow().is_empty());
    // The seventh stop within the day: the person is told and the Thread is left.
    runs_into(cx, &opened, 319, LIMIT, at);
    look(cx, &opened, at + 7200);
    assert_eq!(continued(), crate::workspace::limit_go_on::MOST_A_DAY, "an agent that fails again and again is not kept going all night");
    assert_eq!(told.borrow().len(), 1);
}
