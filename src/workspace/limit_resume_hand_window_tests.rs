//! `Resume at 18:40` as the window goes on with it (`limit_go_on/hand.rs`, b2064): the limit line offers it for a Thread that would go on alone, a press makes THAT Thread retry the unanswered message
//! when its limit resets and not before (with the page's switch left off), the line says `Resuming at ...` while it waits and shows the button again when something holds it, `Cancel`
//! takes it back, and nothing is offered where the switch is on already or the agent may do everything without asking. A real window of GPUI's test platform; the Thread is a stand-in
//! pane whose program told what an agent tells (nothing real is started and nothing is posted to the system), and the time is handed to the window's look as its tick hands it.

use super::limit_continue_window_tests::{LIMIT, PANE, Scene, THREE, at_its_limit, controls, no_accounts, settle};
use super::limit_resume::Waits;
use super::popover_kit::click;
use crate::chat::{Event, How, Input, Item};
use crate::config::LimitWait;
use gpui_kit::TestAppContext;

/// The line a Thread of Claude Code is started with, as its pane has it: asks before it acts.
pub(super) const CLAUDE: &str = "\"$CURSIO_BIN\" acp --name \"Claude Code\" -- npx -y @agentclientprotocol/claude-agent-acp";
/// The same, with Cursio's own `--approve all`: every ask of the agent is answered for it.
pub(super) const CLAUDE_ALL: &str = "\"$CURSIO_BIN\" acp --name \"Claude Code\" --approve all -- npx -y @agentclientprotocol/claude-agent-acp";

/// A Thread at its limit (`resets in 2h`, the way on with Codex offered beside the retry), started as `line`. The scene is told its whole past before its window looks at it, and
/// what was there then is not said to have come now (it has no time of its own: the view's stamps are made for what comes after it); so the stop that the line offers a time for comes again while the window looks,
/// as it does when a person watches the agent run into its limit.
pub(super) fn at_the_limit_as(cx: &mut TestAppContext, name: &str, line: &str) -> Scene {
    let scene = at_its_limit(cx, name, "Claude Code", &THREE, false, true);
    let terminal = cx.update(|cx| scene.ws.read(cx).panes[&PANE].terminal.clone());
    cx.update(|cx| terminal.update(cx, |terminal, _| terminal.started_as(line)));
    let again = [Event::User { text: "go on".into(), queued: false, files: Vec::new() }, Event::Done { how: How::Failed, words: LIMIT.into(), secs: 1 }];
    cx.update(|cx| terminal.update(cx, |terminal, cx| terminal.hears(&again, cx)));
    // The Thread is told what came, as its pane tells it in a window that is up, and a list that is given new rows knows their places one frame later: the line of the new failure is drawn at the second.
    let chat = cx.update(|cx| scene.ws.read(cx).panes[&PANE].chat.clone()).expect("the pane shows a Thread");
    cx.update(|cx| chat.update(cx, |chat, cx| chat.sync_for_test(cx)));
    settle(cx, scene.handle);
    settle(cx, scene.handle);
    scene
}

/// The window looks at its Threads at the time `now`, as its tick does.
pub(super) fn look(cx: &mut TestAppContext, scene: &Scene, now: i64) {
    scene.handle.update(cx, |_, window, cx| scene.ws.update(cx, |ws, cx| ws.look_at_limits_at(now, window, cx))).expect("the window is open");
    cx.run_until_parked();
}

/// The Threads that are waited for, and the reset of the one this scene has.
pub(super) fn reset_of_the_wait(cx: &mut TestAppContext, scene: &Scene) -> i64 {
    let waits = cx.update(|cx| scene.ws.read(cx).limit_waits.saved());
    assert_eq!(waits.len(), 1, "the stop is waited for: {waits:?}");
    waits[0].resets_at
}

/// How many messages were sent since the test began.
pub(super) fn continued() -> usize {
    crate::chat_ui::ChatView::said_so().into_iter().filter(|said| matches!(said, Input::Say { .. })).count()
}

/// The quiet notes of the Thread that say it went on by itself.
fn went_on_notes(cx: &mut TestAppContext, scene: &Scene) -> Vec<String> {
    cx.update(|cx| {
        let terminal = scene.ws.read(cx).panes[&PANE].terminal.clone();
        let log = terminal.read(cx).chat().expect("a Thread");
        log.items.iter().filter_map(|item| match item {
            Item::Note { text, bad: false } if text.starts_with("Went on by itself") => Some(text.clone()),
            _ => None,
        })
        .collect()
    })
}

/// The conversation of the scene's Thread.
fn thread_of(cx: &mut TestAppContext, scene: &Scene) -> String {
    cx.update(|cx| scene.ws.read(cx).panes[&PANE].terminal.read(cx).chat().and_then(|log| log.session.clone()).expect("a conversation"))
}

/// Whether the window remembers that this Thread was asked for.
pub(super) fn armed(cx: &mut TestAppContext, scene: &Scene) -> bool {
    let thread = thread_of(cx, scene);
    cx.update(|cx| scene.ws.read(cx).limit_waits.go_on.is_armed(&thread))
}

/// What the limit line says of it, in its own words.
fn words(cx: &mut TestAppContext, scene: &Scene) -> Option<String> {
    let chat = cx.update(|cx| scene.ws.read(cx).panes[&PANE].chat.clone()).expect("the pane shows a Thread");
    cx.update(|cx| chat.read(cx).resume_words(cx))
}

#[gpui_kit::test]
fn a_press_on_resume_at_goes_on_at_the_reset_and_not_before_says_so_and_asks_once(cx: &mut TestAppContext) {
    let _store = no_accounts("resume-hand-goes");
    let _link = crate::terminal::pretend_link_up();
    let scene = at_the_limit_as(cx, "resume-hand-goes", CLAUDE);
    let seen = controls(cx, &scene);
    assert!(seen.contains("chat-limit-resume:"), "the page's switch is off and nothing holds the Thread: the line offers it\n{seen}");
    assert!(seen.contains("chat-limit-continue:"), "beside the way on that it had\n{seen}");
    let offered = words(cx, &scene).unwrap_or_default();
    assert!(offered.starts_with("Resume at "), "{offered:?}");

    click(cx, scene.handle, "chat-limit", "chat-limit-resume");
    let reset = reset_of_the_wait(cx, &scene);
    assert!(armed(cx, &scene), "the window remembers that this Thread was asked for");
    let seen = controls(cx, &scene);
    assert!(seen.contains("chat-limit-resuming:") && seen.contains("chat-limit-resume-cancel:"), "the line says it waits, and can be taken back\n{seen}");
    assert!(!seen.contains("chat-limit-resume:") && !seen.contains("chat-limit-continue:"), "in the place of the buttons\n{seen}");
    assert_eq!(words(cx, &scene), Some(format!("Resuming at {}", super::limit_resume::clock_of(reset))), "the time that the window will go on at");

    look(cx, &scene, reset - 1);
    assert_eq!(continued(), 0, "never before the limit has reset");
    look(cx, &scene, reset);
    assert_eq!(continued(), 1);
    assert!(crate::chat_ui::ChatView::said_so().iter().any(|said| matches!(said, Input::Say { text, files } if text == "go on" && files.is_empty())));
    assert_eq!(went_on_notes(cx, &scene), [super::limit_go_on::went_on_words(reset)], "and says in its own rows that it did");
    assert!(!armed(cx, &scene), "the ask is used up");
    look(cx, &scene, reset + 1);
    look(cx, &scene, reset + 86_400);
    assert_eq!(continued(), 1, "once: not at the next look and not a day later");
}

#[gpui_kit::test]
fn cancel_takes_the_ask_back_and_the_line_has_its_buttons_and_nothing_goes_at_the_reset(cx: &mut TestAppContext) {
    let _store = no_accounts("resume-hand-cancel");
    let _link = crate::terminal::pretend_link_up();
    let scene = at_the_limit_as(cx, "resume-hand-cancel", CLAUDE);
    controls(cx, &scene);
    click(cx, scene.handle, "chat-limit", "chat-limit-resume");
    let reset = reset_of_the_wait(cx, &scene);
    controls(cx, &scene);
    click(cx, scene.handle, "chat-limit", "chat-limit-resume-cancel");
    assert!(!armed(cx, &scene), "taken back");
    let seen = controls(cx, &scene);
    assert!(seen.contains("chat-limit-resume:") && seen.contains("chat-limit-continue:") && !seen.contains("chat-limit-resuming:"), "the buttons are back\n{seen}");
    look(cx, &scene, reset);
    assert_eq!(continued(), 0, "nothing went on by itself");
    assert!(went_on_notes(cx, &scene).is_empty());
}

#[gpui_kit::test]
fn a_stop_pressed_after_the_ask_holds_it_and_the_line_says_so_by_offering_the_button_again(cx: &mut TestAppContext) {
    let _store = no_accounts("resume-hand-stop");
    let _link = crate::terminal::pretend_link_up();
    let scene = at_the_limit_as(cx, "resume-hand-stop", CLAUDE);
    controls(cx, &scene);
    click(cx, scene.handle, "chat-limit", "chat-limit-resume");
    let reset = reset_of_the_wait(cx, &scene);
    assert!(controls(cx, &scene).contains("chat-limit-resuming:"));
    let chat = cx.update(|cx| scene.ws.read(cx).panes[&PANE].chat.clone()).expect("the pane shows a Thread");
    cx.update(|cx| chat.update(cx, |chat, cx| chat.stop_for_test(cx)));
    crate::chat_ui::ChatView::forget_told();
    let seen = controls(cx, &scene);
    assert!(seen.contains("chat-limit-resume:") && !seen.contains("chat-limit-resuming:"), "the person said Stop: it will not go, so the line does not say that it will\n{seen}");
    look(cx, &scene, reset);
    assert_eq!(continued(), 0, "the person said Stop: it does not go on without them");
    assert!(went_on_notes(cx, &scene).is_empty());
}

#[gpui_kit::test]
fn nothing_is_offered_where_the_switch_of_the_page_is_on_or_the_agent_may_do_everything_without_asking(cx: &mut TestAppContext) {
    let _store = no_accounts("resume-hand-none");
    let scene = at_the_limit_as(cx, "resume-hand-none", CLAUDE_ALL);
    let seen = controls(cx, &scene);
    assert!(!seen.contains("chat-limit-resume:"), "an agent that answers every ask for itself is never gone on alone\n{seen}");
    assert!(seen.contains("chat-limit-continue:"), "the line is as it was\n{seen}");

    let terminal = cx.update(|cx| scene.ws.read(cx).panes[&PANE].terminal.clone());
    cx.update(|cx| terminal.update(cx, |terminal, _| terminal.started_as(CLAUDE)));
    assert!(controls(cx, &scene).contains("chat-limit-resume:"), "asking before it acts, it is offered");
    cx.update(|cx| scene.ws.update(cx, |ws, _| ws.config.limit_go_on = true));
    let seen = controls(cx, &scene);
    assert!(!seen.contains("chat-limit-resume:"), "with the page's switch on every Thread goes on by itself already: nothing to ask for\n{seen}");
}

/// The window as it is when Cursio is started again with the Thread at its stop: it took the pane up with the agent there (`Terminal::status_found`), and the layout file kept `waits` (`Waits::load`, as the start reads it).
fn found_with(cx: &mut TestAppContext, scene: &Scene, waits: &[LimitWait], now: i64) {
    cx.update(|cx| {
        scene.ws.update(cx, |ws, cx| {
            ws.limit_waits = Waits::load(waits, now);
            let terminal = ws.panes[&PANE].terminal.clone();
            terminal.update(cx, |terminal, _| terminal.status_found_now());
            cx.notify();
        })
    });
}

/// A wait as the layout file keeps it: the Thread, when it resets, and no row.
fn kept_wait(thread: &str, resets_at: i64) -> LimitWait {
    LimitWait { thread: thread.to_string(), name: "Tests".to_string(), resets_at, row: None }
}

#[gpui_kit::test]
fn a_thread_found_at_its_limit_is_offered_the_reset_that_was_kept_for_it_and_no_time_where_none_was(cx: &mut TestAppContext) {
    let _store = no_accounts("resume-hand-found");
    let _link = crate::terminal::pretend_link_up();
    let scene = at_the_limit_as(cx, "resume-hand-found", CLAUDE);
    assert!(controls(cx, &scene).contains("chat-limit-resume:"), "a stop that came while the window looked is offered as it was");
    let thread = thread_of(cx, &scene);
    let now = crate::limits::now();
    let reset = now + 3_000;
    // The layout kept the wait of this Thread and a nearer one of another: the button says the first, and never the nearer one or a time counted from the moment the Thread was found.
    found_with(cx, &scene, &[kept_wait("another-thread", now + 600), kept_wait(&thread, reset)], now);
    controls(cx, &scene);
    assert_eq!(words(cx, &scene), Some(format!("Resume at {}", super::limit_resume::clock_of(reset))), "the reset that was kept for this Thread");
    // Nothing is kept for it: the line offers no time at all, and the way on that it had stays.
    found_with(cx, &scene, &[kept_wait("another-thread", now + 600)], now);
    let seen = controls(cx, &scene);
    assert!(!seen.contains("chat-limit-resume:"), "no time to offer:\n{seen}");
    assert_eq!(words(cx, &scene), None);
    assert!(seen.contains("chat-limit-continue:"), "the way on stays:\n{seen}");
}
