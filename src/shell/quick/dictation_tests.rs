//! The words that are dictated into the Quick Entry bar, and the send word at their end (`voice.send_words`, b3843): a send word that ends them is not typed in the field of the bar and sends what the bar
//! holds, as Return does; words with none of them are typed and the bar stays up. The shell is GPUI's test platform over a session that is closed, so nothing is started: the agent that a new Thread
//! takes is the config's own program that every machine has, and what the bar did is read from its report.

use super::*;
use crate::config::{AcpAgentConfig, Config, State, VoiceConfig};
use crate::session::Session;
use crate::theme::Appearance;
use gpui_kit::{AnyWindowHandle, TestAppContext};

struct Opened {
    _guard: crate::probe::WindowGuard,
    handle: AnyWindowHandle,
    shell: Entity<Shell>,
}

/// The window's shell for a person whose send word is `send`: with one agent that can be started (`Alpha`) where `with_an_agent` says so, and with none where it does not, so
/// that a send has nowhere to start a Thread and says so on the bar.
fn opened(cx: &mut TestAppContext, with_an_agent: bool) -> Opened {
    let guard = crate::probe::lock_window();
    crate::welcome_ui::stand_in_agents(Vec::new());
    let own_acp = if with_an_agent {
        vec![AcpAgentConfig { name: "Alpha".to_string(), command: crate::testkit::PROGRAM_HERE.to_string(), ..Default::default() }]
    } else {
        Vec::new()
    };
    let config = Config {
        builtin_agents: Some(false),
        own_acp,
        default_chat_agent: with_an_agent.then(|| "Alpha".to_string()),
        voice: VoiceConfig { send_words: vec!["send".to_string()], ..VoiceConfig::default() },
        ..Config::default()
    };
    let (handle, shell) = cx.update(|cx| {
        gpui_kit::init(cx);
        gpui_kit::open_window(gpui_kit::WindowOptions::default(), cx, |window, cx| {
            let session = Session::connect(false).expect("test session");
            session.close();
            let scheme = crate::theme::schemes::default_for(Appearance::Dark);
            cx.new(|cx| Shell::new(scheme, config, session, State::default(), true, window, cx))
        })
        .expect("a window")
    });
    Opened { _guard: guard, handle, shell }
}

/// The bar is brought up, and its microphone button was pressed: what is heard from now on is for its field.
fn up_and_listening(cx: &mut TestAppContext, o: &Opened) {
    o.handle
        .update(cx, |_, window, cx| {
            o.shell.update(cx, |shell, cx| {
                shell.toggle_quick_entry(window, cx);
                shell.quick.capture.dictate();
            })
        })
        .expect("the window is open");
    cx.run_until_parked();
}

/// What the recognizer heard comes to the shell, as `voice_hears` hands it on.
fn hears(cx: &mut TestAppContext, o: &Opened, words: &str) {
    o.handle.update(cx, |_, window, cx| o.shell.update(cx, |shell, cx| shell.type_dictated(words, window, cx))).expect("the window is open");
    cx.run_until_parked();
}

fn report(cx: &mut TestAppContext, o: &Opened) -> String {
    o.shell.read_with(cx, |shell, cx| shell.quick_report(cx))
}

/// The value of a line of the report (`text: ...`).
fn line_of(report: &str, name: &str) -> String {
    report.lines().find_map(|line| line.strip_prefix(&format!("{name}: "))).unwrap_or_else(|| panic!("the report has no `{name}` line: {report}")).to_string()
}

#[gpui_kit::test]
fn a_send_word_that_ends_the_words_dictated_to_the_bar_is_not_typed_in_it_and_sends_what_it_holds(cx: &mut TestAppContext) {
    let o = opened(cx, false);
    up_and_listening(cx, &o);
    assert_eq!(line_of(&report(cx, &o), "bar"), "up", "the bar is up for the dictation");
    hears(cx, &o, "fix the failing test send");
    let after = report(cx, &o);
    assert_eq!(line_of(&after, "text"), "fix the failing test ", "the words are in the field, and the send word is not: {after}");
    assert_ne!(line_of(&after, "note"), "none", "what was in the bar was sent, and there is no agent for it to go to, so the bar says why: {after}");
}

#[gpui_kit::test]
fn a_send_word_that_ends_the_words_dictated_to_the_bar_starts_the_thread_that_return_would_start(cx: &mut TestAppContext) {
    let o = opened(cx, true);
    let front = |cx: &mut TestAppContext| o.shell.read_with(cx, |shell, cx| shell.local().read(cx).active_pane_of_test());
    let before = front(cx);
    up_and_listening(cx, &o);
    hears(cx, &o, "fix the failing test send");
    let after = report(cx, &o);
    assert_eq!(line_of(&after, "bar"), "away", "the bar went away as it does when Return sends: {after}");
    assert_eq!(line_of(&after, "draft"), "", "nothing of what was said is left to be sent twice: {after}");
    assert_ne!(front(cx), before, "a new Thread was opened for the words, in a tab of its own");
}

#[gpui_kit::test]
fn words_dictated_to_the_bar_with_no_send_word_are_typed_and_the_bar_stays_up(cx: &mut TestAppContext) {
    let o = opened(cx, true);
    up_and_listening(cx, &o);
    hears(cx, &o, "fix the failing test");
    hears(cx, &o, "and the next one");
    let after = report(cx, &o);
    assert_eq!(line_of(&after, "bar"), "up", "{after}");
    assert_eq!(line_of(&after, "text"), "fix the failing test and the next one ", "{after}");
    assert_eq!(line_of(&after, "note"), "none", "nothing was sent: {after}");
}

#[gpui_kit::test]
fn a_send_word_alone_sends_what_was_typed_before_and_one_in_an_empty_bar_sends_nothing(cx: &mut TestAppContext) {
    let o = opened(cx, false);
    up_and_listening(cx, &o);
    hears(cx, &o, "send");
    let empty = report(cx, &o);
    assert_eq!(line_of(&empty, "bar"), "up", "there is nothing to send: {empty}");
    assert_eq!(line_of(&empty, "text"), "", "and the send word is not typed: {empty}");
    assert_eq!(line_of(&empty, "note"), "none", "{empty}");
    hears(cx, &o, "fix the failing test");
    hears(cx, &o, "send");
    let sent = report(cx, &o);
    assert_eq!(line_of(&sent, "text"), "fix the failing test ", "what was typed before is what is sent: {sent}");
    assert_ne!(line_of(&sent, "note"), "none", "it was sent, and the bar says why that cannot be: {sent}");
}

#[gpui_kit::test]
fn the_last_words_of_a_dictation_that_the_bar_left_are_kept_in_its_draft_without_the_send_word(cx: &mut TestAppContext) {
    let o = opened(cx, false);
    o.shell.update(cx, |shell, _| {
        // The bar went away while its microphone listened: what is said last is still to come, and is for the draft.
        shell.quick.capture.dictate();
        shell.quick.capture.listening(true);
        assert!(shell.quick.capture.bar_gone(true));
    });
    hears(cx, &o, "remember the milk send");
    let after = report(cx, &o);
    assert_eq!(line_of(&after, "bar"), "away", "{after}");
    assert_eq!(line_of(&after, "draft"), "remember the milk ", "the draft has the words and not the send word: {after}");
}
