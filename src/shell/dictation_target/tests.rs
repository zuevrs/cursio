//! The path of a dictation as the window has it, from the key to the words (`dictation_target.rs`), with a microphone that is a stand-in: the test says what the recognizer hears and when it says its
//! last words, which comes late, as it does. Nothing is heard, nothing is asked of the system, no agent runs and no account of the person is read (the store is the test's own); the panes are
//! stand-ins whose programs tell what an agent tells. What each test reads is what the Thread holds and keeps, and every byte that a terminal was asked to send.

use super::super::settings_window_tests::{Opened, ask, bring_the_first_window_forward, opened};
use super::*;
use crate::chat::Event;
use crate::config::{VoiceConfig, VoiceMode};
use crate::layout::PaneId;
use crate::speech::{Access, Ear, Heard, Settings, Sink};
use crate::summon::Command;
use crate::voice::{Senses, Voice};
use gpui_kit::TestAppContext;

mod leave;
mod reshare;
mod screen;
mod strip;
mod terms;

/// The Thread that the talks begin in, and a shell in a tab of its own; numbers that no other test gives a pane.
const THREAD: PaneId = 9981;
const SHELL: PaneId = 9982;

/// A microphone that hears nothing by itself: the test hands over what the recognizer says.
struct Mic;

impl Ear for Mic {
    fn stop(&self) {}
    fn cancel(&self) {}
}

fn open(_: &Settings, _: Sink) -> Result<Box<dyn Ear>, String> {
    Ok(Box::new(Mic))
}

fn allowed() -> Access {
    Access::Ready
}

fn no_question(_: Sink) {}

/// The system's leave is taken away (or was never given).
fn refused() -> Access {
    Access::Refused("The microphone is off".to_string())
}

/// The window's voice with the stand-in microphone: the key that is pressed again ends the talk, and `send` is a word that sends.
fn the_voice() -> Voice {
    let config = VoiceConfig { mode: VoiceMode::Toggle, send_words: vec!["send".to_string()], ..VoiceConfig::default() };
    Voice::new(config, Senses { access: allowed, ask: no_question, listen: open }, true).0
}

/// An empty store of accounts that is the test's own: what the person has on this Mac is never read.
fn no_accounts(name: &str) -> impl Drop {
    let store: &'static std::path::Path = Box::leak(crate::testkit::scratch::fresh(name).into_boxed_path());
    crate::testkit::accounts::accounts_dir_for_test(store)
}

/// The window has a Thread in one tab and a shell in another, the keyboard is in the Thread, and the voice is the stand-in.
fn scene(cx: &mut TestAppContext) -> Opened {
    let o = opened(cx);
    bring_the_first_window_forward(cx, &o);
    let hello = Event::Hello { who: "Claude".into(), cwd: "/w/dictation-target".into(), ready: true, session: Some("dictation-target-1".into()) };
    ask(cx, &o, move |shell, window, cx| {
        shell.voice = the_voice();
        shell.local().update(cx, |workspace, cx| {
            workspace.thread_for_test(THREAD, &[Event::Reset, hello], window, cx);
            workspace.thread_for_test(SHELL, &[], window, cx);
        });
    });
    go_to(cx, &o, THREAD);
    o
}

/// The person takes the keyboard to `pane`, in whichever tab it is.
fn go_to(cx: &mut TestAppContext, o: &Opened, pane: PaneId) {
    ask(cx, o, move |shell, window, cx| {
        shell.local().update(cx, |workspace, cx| {
            workspace.voice_show(pane, window, cx);
        })
    });
}

/// The agent of the Thread was given an order and is at work on it: a person who speaks now speaks over its work.
fn at_work(cx: &mut TestAppContext, o: &Opened) {
    ask(cx, o, |shell, _, cx| {
        let terminal = shell.local().read(cx).terminal_of(THREAD).expect("the pane is there");
        let told = [
            Event::User { text: "run the tests".into(), queued: false, files: Vec::new() },
            Event::Started,
            Event::Working { doing: Some("thinking".into()), secs: 0 },
        ];
        terminal.update(cx, |terminal, cx| {
            terminal.hears(&told, cx);
            cx.notify();
        });
    });
}

/// The dictation key goes down or comes up.
fn key(cx: &mut TestAppContext, o: &Opened, down: bool) {
    ask(cx, o, move |shell, window, cx| shell.voice_key(down, window, cx));
}

/// The recognizer says something.
fn hears(cx: &mut TestAppContext, o: &Opened, heard: Heard) {
    ask(cx, o, move |shell, window, cx| shell.voice_hears(heard, window, cx));
}

/// A talk: the key is tapped (it listens on) and the recognizer has heard `words` so far.
fn begin_a_talk(cx: &mut TestAppContext, o: &Opened, words: &str) {
    key(cx, o, true);
    key(cx, o, false);
    hears(cx, o, Heard::Words(words.to_string()));
}

/// The key again: the audio is over, and the last words are awaited.
fn stop_listening(cx: &mut TestAppContext, o: &Opened) {
    key(cx, o, true);
    key(cx, o, false);
}

/// What the Thread of `pane` has in its field.
fn draft_of(cx: &mut TestAppContext, o: &Opened, pane: PaneId) -> String {
    o.shell.read_with(cx, |shell, cx| shell.local().read(cx).voice_chat_to_stop(pane).expect("a Thread").read(cx).draft(cx))
}

/// What the Thread of `pane` keeps over its field.
fn kept_in(cx: &mut TestAppContext, o: &Opened, pane: PaneId) -> Option<String> {
    o.shell.read_with(cx, |shell, cx| shell.local().read(cx).voice_chat_to_stop(pane).expect("a Thread").read(cx).kept_dictation_for_test())
}

/// Every byte that the terminals of the window were asked to send, in each pane's own order.
fn sent(cx: &mut TestAppContext, o: &Opened) -> Vec<Vec<Vec<u8>>> {
    o.shell.read_with(cx, |shell, cx| {
        [THREAD, SHELL].iter().map(|pane| shell.local().read(cx).terminal_of(*pane).expect("the pane is there").read(cx).written_bytes()).collect()
    })
}

fn text_after(before: &[Vec<u8>], now: &[Vec<u8>]) -> String {
    now[before.len()..].iter().map(|bytes| String::from_utf8_lossy(bytes).into_owned()).collect()
}

#[gpui_kit::test]
fn the_last_words_of_a_talk_that_began_in_the_thread_are_kept_there_when_they_come_after_the_keyboard_went_to_the_shell(cx: &mut TestAppContext) {
    let _store = no_accounts("shell-dictation-late");
    let o = scene(cx);
    let before = sent(cx, &o);
    begin_a_talk(cx, &o, "fix the login");
    stop_listening(cx, &o);
    // The recognizer is still working on the last words, and the person goes to the shell beside it.
    go_to(cx, &o, SHELL);
    hears(cx, &o, Heard::Said("fix the login send".to_string()));
    assert_eq!(sent(cx, &o), before, "no terminal was asked to send a byte: the words were not typed in the shell, and Return was not pressed in it");
    assert_eq!(draft_of(cx, &o, THREAD), "", "the field of the Thread is as it was");
    assert_eq!(kept_in(cx, &o, THREAD).as_deref(), Some("fix the login send"), "the words are kept in the Thread they were said in");
    assert!(o.shell.read_with(cx, |shell, _| shell.dictating.is_none()), "the talk is over, and its place with it");
}

#[gpui_kit::test]
fn the_same_late_words_of_a_talk_with_no_known_beginning_went_to_the_shell_with_return_which_is_what_the_place_of_a_talk_prevents(cx: &mut TestAppContext) {
    // The recorded fault: the destination was decided when the words came, so the shell that had the keyboard by then got them, and the send word pressed Return in it. A talk whose beginning
    // the window does not know still goes where the keyboard is when the words come: this is that way, and the test before it is the same script with the place of the talk kept.
    let _store = no_accounts("shell-dictation-old-way");
    let o = scene(cx);
    begin_a_talk(cx, &o, "fix the login");
    stop_listening(cx, &o);
    go_to(cx, &o, SHELL);
    ask(cx, &o, |shell, _, _| shell.dictating = None);
    let before = sent(cx, &o);
    hears(cx, &o, Heard::Said("fix the login send".to_string()));
    let after = sent(cx, &o);
    let typed = text_after(&before[1], &after[1]);
    assert!(typed.contains("fix the login") && typed.ends_with('\r'), "the shell got the words and a Return: {typed:?}");
}

#[gpui_kit::test]
fn a_talk_that_nothing_interrupted_is_written_in_the_field_of_the_thread_and_no_terminal_is_told(cx: &mut TestAppContext) {
    let _store = no_accounts("shell-dictation-quiet");
    let o = scene(cx);
    let before = sent(cx, &o);
    begin_a_talk(cx, &o, "fix the login");
    stop_listening(cx, &o);
    hears(cx, &o, Heard::Said("fix the login".to_string()));
    assert_eq!(draft_of(cx, &o, THREAD), "fix the login ", "written at the caret with a space for what is said next");
    assert_eq!(kept_in(cx, &o, THREAD), None);
    assert_eq!(sent(cx, &o), before);
}

#[gpui_kit::test]
fn a_talk_that_began_in_the_shell_types_there_and_returns_for_a_send_word_and_types_nowhere_when_the_keyboard_has_left(cx: &mut TestAppContext) {
    let _store = no_accounts("shell-dictation-shell");
    let o = scene(cx);
    go_to(cx, &o, SHELL);
    // Nothing moves: the words are typed in the shell, with Return after them.
    let before = sent(cx, &o);
    begin_a_talk(cx, &o, "run the tests");
    stop_listening(cx, &o);
    hears(cx, &o, Heard::Said("run the tests send".to_string()));
    let after = sent(cx, &o);
    let typed = text_after(&before[1], &after[1]);
    assert!(typed.contains("run the tests") && typed.ends_with('\r'), "typed in the shell that the talk began in, and Return as asked: {typed:?}");
    assert_eq!(after[0], before[0], "the terminal under the Thread was not told anything");
    // The keyboard leaves while the talk goes on: nothing is typed anywhere, and the Thread that has the keyboard now is not the place of these words. They are kept with the shell that they were
    // said in, without the send word, for the person to put in (`screen_words.rs`; they used to be let go of, and this line says the new fact).
    let before = sent(cx, &o);
    begin_a_talk(cx, &o, "rm everything");
    stop_listening(cx, &o);
    go_to(cx, &o, THREAD);
    hears(cx, &o, Heard::Said("rm everything send".to_string()));
    assert_eq!(sent(cx, &o), before, "no byte went to the shell, and none to the Thread's terminal");
    assert_eq!((draft_of(cx, &o, THREAD), kept_in(cx, &o, THREAD)), (String::new(), None));
    let held = o.shell.read_with(cx, |shell, cx| shell.local().read(cx).screen_words_for_test(SHELL));
    assert_eq!(held.as_deref(), Some("rm everything"), "the shell keeps them, and Return was not pressed for them");
}

#[gpui_kit::test]
fn a_talk_that_is_cancelled_leaves_no_place_behind_and_its_late_words_are_not_typed_anywhere(cx: &mut TestAppContext) {
    let _store = no_accounts("shell-dictation-cancel");
    let o = scene(cx);
    let before = sent(cx, &o);
    begin_a_talk(cx, &o, "fix the login");
    assert!(o.shell.read_with(cx, |shell, _| shell.dictating.is_some()), "the talk has a place while it goes on");
    ask(cx, &o, |shell, window, cx| shell.command(Command::DictateCancel, window, cx));
    assert!(o.shell.read_with(cx, |shell, _| shell.dictating.is_none()), "cancelled: the place is let go of");
    go_to(cx, &o, SHELL);
    hears(cx, &o, Heard::Said("fix the login send".to_string()));
    assert_eq!(sent(cx, &o), before, "the recognizer's late words are for no one");
    assert_eq!((draft_of(cx, &o, THREAD), kept_in(cx, &o, THREAD)), (String::new(), None));
}

#[gpui_kit::test]
fn a_talk_that_fails_with_no_words_lets_go_of_its_place_and_the_next_talk_has_one_of_its_own(cx: &mut TestAppContext) {
    let _store = no_accounts("shell-dictation-failed");
    let o = scene(cx);
    begin_a_talk(cx, &o, "");
    hears(cx, &o, Heard::Failed("The recognizer stopped".to_string()));
    assert!(o.shell.read_with(cx, |shell, _| shell.dictating.is_none()), "nothing was said, so nothing is waited for");
    // The next talk begins in the shell, and its words are the shell's.
    go_to(cx, &o, SHELL);
    let before = sent(cx, &o);
    begin_a_talk(cx, &o, "ls");
    hears(cx, &o, Heard::Said("ls".to_string()));
    let after = sent(cx, &o);
    assert!(text_after(&before[1], &after[1]).contains("ls"), "typed in the shell that this talk began in");
    assert_eq!((draft_of(cx, &o, THREAD), kept_in(cx, &o, THREAD)), (String::new(), None), "and nothing of the first talk came back");
}

#[gpui_kit::test]
fn another_computer_that_was_brought_forward_and_back_is_a_computer_the_words_are_not_written_in(cx: &mut TestAppContext) {
    let _store = no_accounts("shell-dictation-computer");
    let o = scene(cx);
    let before = sent(cx, &o);
    begin_a_talk(cx, &o, "fix the login");
    stop_listening(cx, &o);
    // The window goes to another computer and comes back to this one while the last words are awaited.
    ask(cx, &o, |shell, window, cx| {
        shell.machines.update(cx, |machines, cx| {
            machines.push(Chip { name: "far".into(), host: Some("far.example.org".into()), status: Status::Connecting, attention: 0 }, cx);
        });
        shell.list.push(Machine { name: "far".to_string(), spec: None, slot: Slot::Connecting { _task: Task::ready(()) } });
        shell.select(1, window, cx);
        shell.select(0, window, cx);
    });
    hears(cx, &o, Heard::Said("fix the login send".to_string()));
    assert_eq!(sent(cx, &o), before, "nothing was typed: the window was not where the talk began for a while");
    assert_eq!(kept_in(cx, &o, THREAD).as_deref(), Some("fix the login send"), "the Thread keeps them, as it does for a keyboard that left");
}

#[gpui_kit::test]
fn a_press_that_the_system_does_not_allow_begins_no_talk_and_words_of_an_earlier_one_that_come_now_are_nobodys(cx: &mut TestAppContext) {
    let _store = no_accounts("shell-dictation-refused");
    let o = scene(cx);
    let before = sent(cx, &o);
    ask(cx, &o, |shell, _, _| {
        let config = VoiceConfig { mode: VoiceMode::Toggle, send_words: vec!["send".to_string()], ..VoiceConfig::default() };
        shell.voice = Voice::new(config, Senses { access: refused, ask: no_question, listen: open }, true).0;
    });
    key(cx, &o, true);
    key(cx, &o, false);
    assert!(o.shell.read_with(cx, |shell, _| shell.dictating.is_none()), "no microphone was opened, so no talk began and no place was kept");
    // The final of a recognizer that was running before the leave was taken away comes now, with the keyboard in the shell.
    go_to(cx, &o, SHELL);
    hears(cx, &o, Heard::Said("fix the login send".to_string()));
    assert_eq!(sent(cx, &o), before, "no byte reached any terminal");
    assert_eq!((draft_of(cx, &o, THREAD), kept_in(cx, &o, THREAD)), (String::new(), None));
}

/// The corrected words that the person keeps are these words of the settings file.
fn kept_words(cx: &mut TestAppContext, o: &Opened, file: &str) {
    let config = crate::config::Config::parse(file).expect("a file that reads");
    ask(cx, o, move |shell, _, cx| shell.local().update(cx, |workspace, cx| workspace.apply_config(&config, cx)));
}

#[gpui_kit::test]
fn spoken_russian_and_english_are_written_with_the_kept_words_put_in_and_the_screen_of_a_program_is_typed_what_was_said(cx: &mut TestAppContext) {
    let _store = no_accounts("shell-dictation-terms");
    let o = scene(cx);
    kept_words(cx, &o, "[[voice_term]]\nheard = \"курсио\"\ntext = \"Cursio\"\n\n[[voice_term]]\nheard = \"open ai\"\ntext = \"OpenAI\"\n");
    let before = sent(cx, &o);
    // Russian, then English, into the same field: the words are what the person's entries say, and no terminal is told anything.
    begin_a_talk(cx, &o, "открой курсио");
    stop_listening(cx, &o);
    hears(cx, &o, Heard::Said("открой курсио".to_string()));
    assert_eq!(draft_of(cx, &o, THREAD), "открой Cursio ");
    begin_a_talk(cx, &o, "ask open ai");
    stop_listening(cx, &o);
    hears(cx, &o, Heard::Said("ask open ai".to_string()));
    assert_eq!(draft_of(cx, &o, THREAD), "открой Cursio ask OpenAI ");
    assert_eq!((kept_in(cx, &o, THREAD), sent(cx, &o)), (None, before), "a word that is put in is written in the field and tells no terminal");
    // What a program reads is what was said, with the word that sends still pressing Return.
    go_to(cx, &o, SHELL);
    let before = sent(cx, &o);
    begin_a_talk(cx, &o, "ask open ai about курсио");
    stop_listening(cx, &o);
    hears(cx, &o, Heard::Said("ask open ai about курсио send".to_string()));
    let typed = text_after(&before[1], &sent(cx, &o)[1]);
    assert!(typed.contains("ask open ai about курсио") && !typed.contains("OpenAI") && !typed.contains("Cursio") && typed.ends_with('\r'), "{typed:?}");
}
