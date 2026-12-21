//! A talk that failed and whose sound is held for a second try, as the window has it (`dictation_retry.rs`): the key, the failure, `Retry`, and the words, with a microphone, a recognizer on this
//! computer and a clock that are stand-ins. The microphone gives a synthetic tone, the recognizer says what the test tells it to, and the clock moves only when the test moves it. Nothing is
//! heard, nothing is asked of the system, no agent runs and no account of the person is read (the store is the test's own). What each test reads is what the Thread holds, keeps and shows, and
//! every byte that a terminal was asked to send.

use super::super::settings_window_tests::{Opened, ask, bring_the_first_window_forward, opened};
use super::*;
use crate::chat::Event;
use crate::config::{VoiceConfig, VoiceMode};
use crate::dictation::Stage;
use crate::dictation::again::Local;
use crate::dictation::keep::Moment;
use crate::layout::PaneId;
use crate::speech::{Access, Ear, Heard, Settings, Sink};
use crate::summon::Command;
use crate::voice::{Senses, Voice};
use gpui_kit::TestAppContext;
use std::cell::Cell;
use std::rc::Rc;
use std::sync::{Arc, Mutex};

/// The Thread that the talks begin in, and a shell in a tab of its own; numbers that no other test gives a pane. `THREAD_2` is a second Thread of the same agent in the same project, in a tab of its own
/// (`a_second_thread`), for the tests that have two.
const THREAD: PaneId = 9971;
const SHELL: PaneId = 9972;
const THREAD_2: PaneId = 9973;
const FAILURE: &str = "The recognizer stopped";

struct Mic;

impl Ear for Mic {
    fn stop(&self) {}
    fn cancel(&self) {}
}

/// A microphone that opens and puts a second of a tone in the place for the sound, where the talk was given one.
fn open(settings: &Settings, _: Sink) -> Result<Box<dyn Ear>, String> {
    if let Some(keep) = &settings.keep {
        let tone: Vec<f32> = (0..16_000).map(|at| (at as f32 * 0.05).sin() * 0.5).collect();
        keep.push(16_000.0, &tone);
    }
    Ok(Box::new(Mic))
}

fn allowed() -> Access {
    Access::Ready
}

fn no_question(_: Sink) {}

/// The recognizer on this computer: what it answers, and how much sound it was given each time it was asked.
struct Engine {
    answer: Mutex<Result<String, String>>,
    asked: Mutex<Vec<usize>>,
}

impl Engine {
    fn saying(words: &str) -> Arc<Engine> {
        Arc::new(Engine { answer: Mutex::new(Ok(words.to_string())), asked: Mutex::new(Vec::new()) })
    }

    fn times_asked(&self) -> Vec<usize> {
        self.asked.lock().unwrap().clone()
    }
}

impl Local for Engine {
    fn verified(&self) -> Result<(), String> {
        Ok(())
    }

    fn hear(&self, samples: &[i16], _: &str) -> Result<String, String> {
        self.asked.lock().unwrap().push(samples.len());
        self.answer.lock().unwrap().clone()
    }

    fn stop(&self) {}
}

/// An empty store of accounts that is the test's own: what the person has on this Mac is never read.
fn no_accounts(name: &str) -> impl Drop {
    let store: &'static std::path::Path = Box::leak(crate::testkit::scratch::fresh(name).into_boxed_path());
    crate::testkit::accounts::accounts_dir_for_test(store)
}

/// The window, with its voice and the stand-ins put in.
struct Room {
    o: Opened,
    engine: Arc<Engine>,
    now: Rc<Cell<Moment>>,
}

/// The window has a Thread in one tab and a shell in another, the keyboard is in the Thread, and the voice is the stand-in with the second try asked for (`keep_failed`) or not.
fn room(cx: &mut TestAppContext, config: VoiceConfig, words: &str) -> Room {
    let o = opened(cx);
    bring_the_first_window_forward(cx, &o);
    let engine = Engine::saying(words);
    let now = Rc::new(Cell::new(Moment::now()));
    let (heard_by, clock) = (engine.clone(), now.clone());
    let hello = Event::Hello { who: "Claude".into(), cwd: "/w/dictation-retry".into(), ready: true, session: Some("dictation-retry-1".into()) };
    ask(cx, &o, move |shell, window, cx| {
        let mut voice = Voice::new(config, Senses { access: allowed, ask: no_question, listen: open }, true).0;
        voice.standing_in(heard_by, Box::new(move || clock.get()));
        shell.voice = voice;
        shell.local().update(cx, |workspace, cx| {
            workspace.thread_for_test(THREAD, &[Event::Reset, hello], window, cx);
            workspace.thread_for_test(SHELL, &[], window, cx);
        });
    });
    go_to(cx, &o, THREAD);
    Room { o, engine, now }
}

/// The second try asked for, and the key taps to listen and tap again to end.
fn kept() -> VoiceConfig {
    VoiceConfig { mode: VoiceMode::Toggle, keep_failed: true, send_words: vec!["send".to_string()], ..VoiceConfig::default() }
}

/// The person takes the keyboard to `pane`, in whichever tab it is.
fn go_to(cx: &mut TestAppContext, o: &Opened, pane: PaneId) {
    ask(cx, o, move |shell, window, cx| {
        shell.local().update(cx, |workspace, cx| {
            workspace.voice_show(pane, window, cx);
        })
    });
}

/// The dictation key is tapped: it listens on.
fn tap(cx: &mut TestAppContext, o: &Opened) {
    ask(cx, o, |shell, window, cx| shell.voice_key(true, window, cx));
    ask(cx, o, |shell, window, cx| shell.voice_key(false, window, cx));
}

/// The recognizer says something.
fn hears(cx: &mut TestAppContext, o: &Opened, heard: Heard) {
    ask(cx, o, move |shell, window, cx| shell.voice_hears(heard, window, cx));
}

/// A talk begins and fails, with nothing heard.
fn a_talk_fails(cx: &mut TestAppContext, o: &Opened) {
    tap(cx, o);
    hears(cx, o, Heard::Failed(FAILURE.to_string()));
}

/// `Retry`, in the strip, and what the recognizer says comes back.
fn retry(cx: &mut TestAppContext, o: &Opened) {
    ask(cx, o, |shell, window, cx| shell.command(Command::DictateRetry, window, cx));
}

/// Time passes for the voice, as the clock that the window starts for it does every fifth of a second.
fn tick(cx: &mut TestAppContext, o: &Opened) {
    ask(cx, o, |shell, window, cx| {
        shell.voice_tick(window, cx);
    });
}

/// Whether the window holds the sound of a failed talk, and the place that its words are for.
fn held(cx: &mut TestAppContext, o: &Opened) -> (bool, bool) {
    o.shell.read_with(cx, |shell, _| (shell.voice.holds_failed(), shell.dictating.is_some()))
}

/// What the strip over the field of `pane` shows: its stage and the words under its title.
fn strip(cx: &mut TestAppContext, o: &Opened, pane: PaneId) -> Option<(Stage, String)> {
    o.shell.read_with(cx, |shell, cx| {
        shell.local().read(cx).voice_chat_to_stop(pane).expect("a Thread").read(cx).dictation().map(|bar| (bar.stage, bar.words.clone()))
    })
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
    sent_by(cx, o, &[THREAD, SHELL])
}

/// The same, for the panes that are named.
fn sent_by(cx: &mut TestAppContext, o: &Opened, panes: &[PaneId]) -> Vec<Vec<Vec<u8>>> {
    o.shell.read_with(cx, |shell, cx| {
        panes.iter().map(|pane| shell.local().read(cx).terminal_of(*pane).expect("the pane is there").read(cx).written_bytes()).collect()
    })
}

/// Whether any terminal of `panes` was asked to send something that has `text` in it.
fn told(cx: &mut TestAppContext, o: &Opened, panes: &[PaneId], text: &str) -> bool {
    sent_by(cx, o, panes).iter().flatten().any(|bytes| String::from_utf8_lossy(bytes).contains(text))
}

/// What the agent of a Thread in the project of the tests tells of itself, under the session called `session`.
fn hello_of(session: &str) -> Event {
    Event::Hello { who: "Claude".into(), cwd: "/w/dictation-retry".into(), ready: true, session: Some(session.into()) }
}

/// What a Thread of the same agent in the same project says when it is told what an agent tells, under the session called `session`.
fn says(session: &str) -> Vec<Event> {
    vec![Event::Reset, hello_of(session)]
}

/// The agent of the Thread of `pane` tells itself again, under the session called `session`: the same one (it was reached for again) or another (a new conversation in the same field).
fn tells(cx: &mut TestAppContext, o: &Opened, pane: PaneId, session: &str) {
    let session = session.to_string();
    ask(cx, o, move |shell, _, cx| {
        let terminal = shell.local().read(cx).terminal_of(pane).expect("the pane is there");
        terminal.update(cx, |terminal, cx| {
            terminal.hears(&[hello_of(&session)], cx);
            cx.notify();
        });
    });
}

/// A second Thread of the same agent in the same project, in a tab of its own (`THREAD_2`). The keyboard is not taken to it.
fn a_second_thread(cx: &mut TestAppContext, o: &Opened) {
    ask(cx, o, |shell, window, cx| {
        shell.local().update(cx, |workspace, cx| workspace.thread_for_test(THREAD_2, &says("dictation-retry-2"), window, cx));
    });
}

/// The number of the try that is begun now, as the window's `Retry` begins one, without the recognizer being asked: the try is under way and its answer is awaited.
fn begin_a_try(cx: &mut TestAppContext, o: &Opened) -> u64 {
    let id = Cell::new(0);
    ask(cx, o, |shell, _, _| id.set(shell.voice.retry().expect("the sound is held and nothing is heard yet").id));
    id.get()
}

/// The answer of the try numbered `id` comes to the window.
fn answers(cx: &mut TestAppContext, o: &Opened, id: u64, words: &str) {
    let words = words.to_string();
    ask(cx, o, move |shell, window, cx| shell.dictation_retried(id, Ok(words), window, cx));
}

/// Which stage the strip over the field of `pane` is in, whatever it says.
fn stage_of(cx: &mut TestAppContext, o: &Opened, pane: PaneId) -> Option<Stage> {
    strip(cx, o, pane).map(|(stage, _)| stage)
}

#[gpui_kit::test]
fn retry_hears_the_sound_again_and_writes_the_words_where_the_talk_began_and_sends_nothing(cx: &mut TestAppContext) {
    let _store = no_accounts("shell-retry-words");
    let r = room(cx, kept(), "fix the login");
    let before = sent(cx, &r.o);
    a_talk_fails(cx, &r.o);
    assert_eq!(held(cx, &r.o), (true, true), "the sound is held, and the place that its words are for stays with it");
    assert_eq!(strip(cx, &r.o, THREAD), Some((Stage::Retry, FAILURE.to_string())), "the strip over the Thread says what failed and offers Retry");
    assert!(r.engine.times_asked().is_empty(), "nothing is heard again until the person presses Retry");
    retry(cx, &r.o);
    assert_eq!(r.engine.times_asked(), [16_000], "the sound that was kept, a second of it, was heard again by the recognizer on this computer");
    assert_eq!(draft_of(cx, &r.o, THREAD), "fix the login ", "written at the caret, with a space for what is said next, as every dictation");
    assert_eq!(kept_in(cx, &r.o, THREAD), None);
    assert_eq!((held(cx, &r.o), strip(cx, &r.o, THREAD)), ((false, false), None), "the sound and its place are let go of, and the strip is gone");
    assert_eq!(sent(cx, &r.o), before, "no terminal was told a byte: nothing was sent");
}

#[gpui_kit::test]
fn a_second_try_never_presses_return_not_for_a_send_word_and_not_for_the_switch_that_sends_every_dictation(cx: &mut TestAppContext) {
    let _store = no_accounts("shell-retry-no-send");
    let config = VoiceConfig { send: true, ..kept() };
    let r = room(cx, config, "fix the login send");
    let before = sent(cx, &r.o);
    a_talk_fails(cx, &r.o);
    retry(cx, &r.o);
    assert_eq!(draft_of(cx, &r.o, THREAD), "fix the login send ", "the send word is a word like the rest, and it stays in what the person reads");
    assert_eq!(sent(cx, &r.o), before, "and nothing was sent: the person sends it themselves");
}

#[gpui_kit::test]
fn words_that_come_after_the_keyboard_left_are_kept_in_the_thread_and_typed_nowhere(cx: &mut TestAppContext) {
    let _store = no_accounts("shell-retry-left");
    let r = room(cx, kept(), "fix the login");
    let before = sent(cx, &r.o);
    a_talk_fails(cx, &r.o);
    go_to(cx, &r.o, SHELL);
    assert_eq!(held(cx, &r.o), (true, true), "the keyboard went to the shell, and the Thread that the talk began in is there still");
    retry(cx, &r.o);
    assert_eq!(draft_of(cx, &r.o, THREAD), "", "the field of the Thread is as it was");
    assert_eq!(kept_in(cx, &r.o, THREAD).as_deref(), Some("fix the login"), "the words are kept over the field of the Thread they were said for");
    assert_eq!(sent(cx, &r.o), before, "and the shell that has the keyboard was not told anything");
    assert_eq!(held(cx, &r.o), (false, false));
}

#[gpui_kit::test]
fn a_second_try_that_hears_nothing_says_so_and_can_be_pressed_again_for_as_long_as_the_time_lasts(cx: &mut TestAppContext) {
    let _store = no_accounts("shell-retry-nothing");
    let r = room(cx, kept(), "   ");
    a_talk_fails(cx, &r.o);
    retry(cx, &r.o);
    assert_eq!(strip(cx, &r.o, THREAD), Some((Stage::Retry, "Nothing was heard".to_string())), "it says so and offers Retry again");
    assert_eq!((draft_of(cx, &r.o, THREAD), held(cx, &r.o)), (String::new(), (true, true)));
    *r.engine.answer.lock().unwrap() = Ok("fix the login".to_string());
    retry(cx, &r.o);
    assert_eq!(r.engine.times_asked().len(), 2);
    assert_eq!(draft_of(cx, &r.o, THREAD), "fix the login ");
}

#[gpui_kit::test]
fn with_the_setting_off_a_failed_talk_leaves_no_sound_no_strip_and_no_place(cx: &mut TestAppContext) {
    let _store = no_accounts("shell-retry-off");
    let r = room(cx, VoiceConfig { keep_failed: false, ..kept() }, "fix the login");
    a_talk_fails(cx, &r.o);
    assert_eq!((held(cx, &r.o), strip(cx, &r.o, THREAD)), ((false, false), None), "as it always was: the pill says what failed, and nothing else is kept");
}

#[gpui_kit::test]
fn the_sound_is_let_go_two_minutes_after_the_first_failure_with_its_strip_and_its_place(cx: &mut TestAppContext) {
    let _store = no_accounts("shell-retry-expiry");
    let r = room(cx, kept(), "fix the login");
    a_talk_fails(cx, &r.o);
    r.now.set(r.now.get().later(Duration::from_secs(119)));
    tick(cx, &r.o);
    assert_eq!(held(cx, &r.o), (true, true), "a second short of the time");
    // The computer slept: only the wall clock went on.
    r.now.set(r.now.get().slept(Duration::from_secs(2)));
    tick(cx, &r.o);
    assert_eq!((held(cx, &r.o), strip(cx, &r.o, THREAD)), ((false, false), None), "the time is up, asleep or awake");
    retry(cx, &r.o);
    assert!(r.engine.times_asked().is_empty(), "nothing is heard for a sound that is gone");
}

#[gpui_kit::test]
fn an_answer_that_is_late_discarded_or_for_a_sound_that_a_new_talk_replaced_writes_nothing_anywhere(cx: &mut TestAppContext) {
    let _store = no_accounts("shell-retry-stale");
    let r = room(cx, kept(), "fix the login");
    let before = sent(cx, &r.o);
    let late = |cx: &mut TestAppContext, o: &Opened| ask(cx, o, |shell, window, cx| shell.dictation_retried(1, Ok("old words".to_string()), window, cx));
    // After the time was up.
    a_talk_fails(cx, &r.o);
    ask(cx, &r.o, |shell, _, _| assert!(shell.voice.retry().is_some(), "the try is under way, and the answer is awaited"));
    r.now.set(r.now.get().later(Duration::from_secs(125)));
    late(cx, &r.o);
    assert_eq!((draft_of(cx, &r.o, THREAD), kept_in(cx, &r.o, THREAD), held(cx, &r.o).0), (String::new(), None, false));
    // After `Discard`.
    r.now.set(Moment::now());
    a_talk_fails(cx, &r.o);
    ask(cx, &r.o, |shell, _, _| assert!(shell.voice.retry().is_some()));
    ask(cx, &r.o, |shell, window, cx| shell.command(Command::DictateCancel, window, cx));
    assert_eq!(held(cx, &r.o), (false, false), "Discard lets go of the sound and its place at once");
    late(cx, &r.o);
    assert_eq!((draft_of(cx, &r.o, THREAD), kept_in(cx, &r.o, THREAD)), (String::new(), None));
    // After a new talk began.
    a_talk_fails(cx, &r.o);
    ask(cx, &r.o, |shell, _, _| assert!(shell.voice.retry().is_some()));
    tap(cx, &r.o);
    assert_eq!(strip(cx, &r.o, THREAD).map(|(stage, _)| stage), Some(Stage::Listening), "the new talk has the strip, and the old sound is gone");
    late(cx, &r.o);
    assert_eq!((draft_of(cx, &r.o, THREAD), kept_in(cx, &r.o, THREAD)), (String::new(), None), "the answer of an earlier talk's sound is nobody's");
    assert_eq!(sent(cx, &r.o), before);
}

#[gpui_kit::test]
fn the_sound_goes_with_the_pane_that_the_talk_began_in_and_a_press_that_comes_too_late_runs_nothing(cx: &mut TestAppContext) {
    let _store = no_accounts("shell-retry-closed");
    let r = room(cx, kept(), "fix the login");
    a_talk_fails(cx, &r.o);
    // The pane is closed, and Retry is pressed in the same breath, before any tick has seen it.
    ask(cx, &r.o, |shell, window, cx| {
        shell.local().update(cx, |workspace, cx| workspace.close_pane_of_test(THREAD, window, cx));
        shell.command(Command::DictateRetry, window, cx);
    });
    assert!(r.engine.times_asked().is_empty(), "nothing was heard for a place that is gone");
    assert_eq!(held(cx, &r.o), (false, false), "and the sound was let go of");
}

#[gpui_kit::test]
fn a_pane_that_is_closed_after_the_failure_lets_go_of_the_sound_at_the_next_tick(cx: &mut TestAppContext) {
    let _store = no_accounts("shell-retry-closed-tick");
    let r = room(cx, kept(), "fix the login");
    a_talk_fails(cx, &r.o);
    ask(cx, &r.o, |shell, window, cx| shell.local().update(cx, |workspace, cx| workspace.close_pane_of_test(THREAD, window, cx)));
    tick(cx, &r.o);
    assert_eq!(held(cx, &r.o), (false, false), "the tab and the Thread are gone, and so is the sound");
}

#[gpui_kit::test]
fn a_talk_that_began_in_a_shell_holds_no_sound_because_a_shell_has_no_strip_to_say_retry_in(cx: &mut TestAppContext) {
    let _store = no_accounts("shell-retry-shell");
    let r = room(cx, kept(), "fix the login");
    go_to(cx, &r.o, SHELL);
    a_talk_fails(cx, &r.o);
    assert_eq!(held(cx, &r.o), (false, false), "no sound is held for a place that cannot offer Retry");
}

#[gpui_kit::test]
fn a_thread_that_went_to_another_account_lets_go_of_the_sound_that_was_held_for_it(cx: &mut TestAppContext) {
    let store = crate::testkit::scratch::fresh("shell-retry-account");
    let _store = crate::testkit::accounts::accounts_dir_for_test(&store);
    let r = room(cx, kept(), "fix the login");
    a_talk_fails(cx, &r.o);
    assert_eq!(held(cx, &r.o), (true, true));
    let now = crate::limits::now();
    crate::accounts::add_in(&store, crate::sessions::Product::Claude, "alpha", now).unwrap();
    crate::accounts::use_profile_in(&store, crate::sessions::Product::Claude, "alpha", now).unwrap();
    tick(cx, &r.o);
    assert_eq!((held(cx, &r.o), strip(cx, &r.o, THREAD)), ((false, false), None), "the tick found another account and the sound went");
    retry(cx, &r.o);
    assert!(r.engine.times_asked().is_empty());
}

#[gpui_kit::test]
fn a_new_talk_lets_go_of_the_sound_of_the_failed_one_and_a_second_failure_holds_its_own(cx: &mut TestAppContext) {
    let _store = no_accounts("shell-retry-replaced");
    let r = room(cx, kept(), "fix the login");
    a_talk_fails(cx, &r.o);
    assert_eq!(held(cx, &r.o), (true, true));
    tap(cx, &r.o);
    assert_eq!(held(cx, &r.o), (false, true), "the old sound is gone, and the new talk has a place of its own");
    hears(cx, &r.o, Heard::Failed(FAILURE.to_string()));
    assert_eq!(held(cx, &r.o), (true, true), "the second failure holds its sound");
    retry(cx, &r.o);
    assert_eq!(r.engine.times_asked(), [16_000], "only the newest talk's sound was heard again, and once");
    assert_eq!(draft_of(cx, &r.o, THREAD), "fix the login ");
}

#[gpui_kit::test]
fn the_late_answer_of_a_talk_in_one_tab_writes_nothing_in_another_tab_of_the_same_project_whose_own_sound_is_heard(cx: &mut TestAppContext) {
    let _store = no_accounts("shell-retry-two-tabs");
    let r = room(cx, kept(), "fix the login");
    a_second_thread(cx, &r.o);
    go_to(cx, &r.o, THREAD);
    let before = sent_by(cx, &r.o, &[THREAD, SHELL, THREAD_2]);
    // A talk fails in the first tab, and its sound is being heard when the person goes to the second tab, of the same agent in the same project, where a talk fails too.
    a_talk_fails(cx, &r.o);
    let early = begin_a_try(cx, &r.o);
    go_to(cx, &r.o, THREAD_2);
    a_talk_fails(cx, &r.o);
    assert_eq!((stage_of(cx, &r.o, THREAD), stage_of(cx, &r.o, THREAD_2)), (None, Some(Stage::Retry)), "the second tab holds the sound now, and the first has none");
    let late = begin_a_try(cx, &r.o);
    assert_ne!(early, late, "a number is never given twice");
    // The answer of the first try comes now.
    answers(cx, &r.o, early, "the words of the first talk");
    for pane in [THREAD, THREAD_2] {
        assert_eq!((draft_of(cx, &r.o, pane), kept_in(cx, &r.o, pane)), (String::new(), None), "nothing of it is written or kept in either tab");
    }
    assert_eq!((held(cx, &r.o), stage_of(cx, &r.o, THREAD_2)), ((true, true), Some(Stage::Retrying)), "the try of the second tab goes on");
    // Its own answer is written in its own tab and nowhere else.
    answers(cx, &r.o, late, "fix the login");
    assert_eq!(draft_of(cx, &r.o, THREAD_2).trim(), "fix the login");
    assert_eq!((draft_of(cx, &r.o, THREAD), kept_in(cx, &r.o, THREAD), kept_in(cx, &r.o, THREAD_2)), (String::new(), None, None));
    assert_eq!((held(cx, &r.o), stage_of(cx, &r.o, THREAD_2)), ((false, false), None));
    assert_eq!(sent_by(cx, &r.o, &[THREAD, SHELL, THREAD_2]), before, "no terminal was told a byte");
}

#[gpui_kit::test]
fn a_try_that_is_under_way_when_its_tab_is_closed_and_a_tab_of_the_same_project_takes_its_place_writes_in_neither(cx: &mut TestAppContext) {
    let _store = no_accounts("shell-retry-tab-replaced");
    let r = room(cx, kept(), "fix the login");
    let before = sent_by(cx, &r.o, &[SHELL]);
    a_talk_fails(cx, &r.o);
    let id = begin_a_try(cx, &r.o);
    // The tab of the Thread is closed, a tab of another Thread of the same agent in the same project opens and has the keyboard, and the answer of the try comes: all before the window's clock has looked.
    ask(cx, &r.o, move |shell, window, cx| {
        shell.local().update(cx, |workspace, cx| {
            workspace.close_pane_of_test(THREAD, window, cx);
            workspace.thread_for_test(THREAD_2, &says("dictation-retry-2"), window, cx);
            workspace.voice_show(THREAD_2, window, cx);
        });
        shell.dictation_retried(id, Ok("fix the login".to_string()), window, cx);
    });
    assert_eq!((draft_of(cx, &r.o, THREAD_2), kept_in(cx, &r.o, THREAD_2)), (String::new(), None), "the words of a talk that began in a tab that is gone are not put in the tab that took its place");
    assert_eq!((held(cx, &r.o), stage_of(cx, &r.o, THREAD_2)), ((false, false), None), "the sound and its place are gone, and the new tab shows no strip");
    assert_eq!(sent_by(cx, &r.o, &[SHELL]), before);
    assert!(!told(cx, &r.o, &[SHELL, THREAD_2], "fix the login"), "no terminal was told the words");
}

#[gpui_kit::test]
fn words_that_come_after_the_keyboard_went_to_another_thread_of_the_same_project_are_kept_where_they_were_said_for(cx: &mut TestAppContext) {
    let _store = no_accounts("shell-retry-other-thread");
    let r = room(cx, kept(), "fix the login");
    a_second_thread(cx, &r.o);
    go_to(cx, &r.o, THREAD);
    let before = sent_by(cx, &r.o, &[THREAD, SHELL, THREAD_2]);
    a_talk_fails(cx, &r.o);
    go_to(cx, &r.o, THREAD_2);
    assert_eq!(held(cx, &r.o), (true, true), "the sound is held for the first Thread, whichever has the keyboard");
    retry(cx, &r.o);
    assert_eq!(draft_of(cx, &r.o, THREAD), "", "the field of the Thread that the talk began in is as it was");
    assert_eq!(kept_in(cx, &r.o, THREAD).as_deref(), Some("fix the login"), "the words are kept over it");
    assert_eq!((draft_of(cx, &r.o, THREAD_2), kept_in(cx, &r.o, THREAD_2)), (String::new(), None), "nothing is typed or kept in the Thread that has the keyboard, though it is the same agent in the same project");
    assert_eq!(held(cx, &r.o), (false, false));
    assert_eq!(sent_by(cx, &r.o, &[THREAD, SHELL, THREAD_2]), before, "no terminal was told a byte");
}

#[gpui_kit::test]
fn when_the_account_changes_the_sound_of_a_talk_under_the_old_one_goes_and_a_talk_in_another_tab_under_the_new_one_is_heard_there_alone(cx: &mut TestAppContext) {
    let store = crate::testkit::scratch::fresh("shell-retry-two-accounts");
    let _store = crate::testkit::accounts::accounts_dir_for_test(&store);
    let (now, claude) = (crate::limits::now(), crate::sessions::Product::Claude);
    crate::accounts::add_in(&store, claude, "alpha", now).unwrap();
    crate::accounts::use_profile_in(&store, claude, "alpha", now).unwrap();
    let r = room(cx, kept(), "fix the login");
    a_second_thread(cx, &r.o);
    go_to(cx, &r.o, THREAD);
    let before = sent_by(cx, &r.o, &[THREAD, SHELL, THREAD_2]);
    // A talk fails in the first tab while the project runs on the first account.
    a_talk_fails(cx, &r.o);
    assert_eq!(held(cx, &r.o), (true, true));
    // The project goes to a second account, which both tabs run on now: the sound of the talk under the first one is not heard for either.
    crate::accounts::add_in(&store, claude, "beta", now).unwrap();
    crate::accounts::use_profile_in(&store, claude, "beta", now).unwrap();
    tick(cx, &r.o);
    assert_eq!((held(cx, &r.o), stage_of(cx, &r.o, THREAD)), ((false, false), None), "the tick found another account and the sound went");
    retry(cx, &r.o);
    assert!(r.engine.times_asked().is_empty(), "nothing is heard for a talk of another account");
    // A talk in the second tab is under the second account: its sound is its own, and its words go there and nowhere else.
    go_to(cx, &r.o, THREAD_2);
    a_talk_fails(cx, &r.o);
    retry(cx, &r.o);
    assert_eq!(r.engine.times_asked(), [16_000], "only the sound of the second tab was heard");
    assert_eq!(draft_of(cx, &r.o, THREAD_2).trim(), "fix the login");
    assert_eq!((draft_of(cx, &r.o, THREAD), kept_in(cx, &r.o, THREAD), kept_in(cx, &r.o, THREAD_2)), (String::new(), None, None));
    assert_eq!(sent_by(cx, &r.o, &[THREAD, SHELL, THREAD_2]), before, "no terminal was told a byte");
}

#[gpui_kit::test]
fn turning_the_setting_off_while_a_try_is_under_way_lets_go_of_the_sound_and_its_place_and_the_answer_that_follows_writes_nothing(cx: &mut TestAppContext) {
    let _store = no_accounts("shell-retry-setting-off");
    let r = room(cx, kept(), "fix the login");
    let before = sent(cx, &r.o);
    a_talk_fails(cx, &r.o);
    let id = begin_a_try(cx, &r.o);
    // The window tells the voice the file's new word (`apply_config`).
    ask(cx, &r.o, |shell, _, _| shell.voice.reconfigure(VoiceConfig { keep_failed: false, ..kept() }));
    tick(cx, &r.o);
    assert_eq!((held(cx, &r.o), stage_of(cx, &r.o, THREAD)), ((false, false), None), "the sound, its place and its strip go with the setting");
    answers(cx, &r.o, id, "fix the login");
    assert_eq!((draft_of(cx, &r.o, THREAD), kept_in(cx, &r.o, THREAD)), (String::new(), None), "the answer that comes after is nobody's");
    // A talk that fails now keeps nothing: the setting is off again, as it is until it is asked for.
    a_talk_fails(cx, &r.o);
    assert_eq!((held(cx, &r.o), stage_of(cx, &r.o, THREAD)), ((false, false), None));
    assert_eq!(sent(cx, &r.o), before);
}

#[gpui_kit::test]
fn a_new_conversation_in_the_same_thread_lets_go_of_the_sound_of_a_talk_said_in_the_old_one_and_the_same_one_told_again_does_not(cx: &mut TestAppContext) {
    let _store = no_accounts("shell-retry-new-conversation");
    let r = room(cx, kept(), "fix the login");
    let before = sent(cx, &r.o);
    a_talk_fails(cx, &r.o);
    // The agent is reached for again and tells the same session: it is the same conversation, and the sound is held for it.
    tells(cx, &r.o, THREAD, "dictation-retry-1");
    tick(cx, &r.o);
    assert_eq!((held(cx, &r.o), stage_of(cx, &r.o, THREAD)), ((true, true), Some(Stage::Retry)));
    // The same field now holds another conversation: a session that the talk was not said in.
    tells(cx, &r.o, THREAD, "dictation-retry-another");
    tick(cx, &r.o);
    assert_eq!((held(cx, &r.o), stage_of(cx, &r.o, THREAD)), ((false, false), None), "the sound, its strip and its place go with the conversation they were for");
    retry(cx, &r.o);
    assert!(r.engine.times_asked().is_empty(), "nothing is heard for a conversation that is over");
    assert_eq!((draft_of(cx, &r.o, THREAD), kept_in(cx, &r.o, THREAD)), (String::new(), None), "and no word of it is written in the new one");
    assert_eq!(sent(cx, &r.o), before);
}

#[gpui_kit::test]
fn a_try_that_fails_offers_retry_again_and_the_two_minutes_still_run_from_the_first_failure(cx: &mut TestAppContext) {
    let _store = no_accounts("shell-retry-second-failure");
    let r = room(cx, kept(), "fix the login");
    *r.engine.answer.lock().unwrap() = Err("the model would not load".to_string());
    a_talk_fails(cx, &r.o);
    r.now.set(r.now.get().later(Duration::from_secs(100)));
    retry(cx, &r.o);
    assert_eq!((stage_of(cx, &r.o, THREAD), held(cx, &r.o)), (Some(Stage::Retry), (true, true)), "the try failed: Retry is offered again, and the sound and its place are held");
    assert_eq!((draft_of(cx, &r.o, THREAD), kept_in(cx, &r.o, THREAD)), (String::new(), None), "and nothing was written");
    r.now.set(r.now.get().later(Duration::from_secs(19)));
    retry(cx, &r.o);
    assert_eq!(r.engine.times_asked().len(), 2, "119 seconds from the first failure: a second try within the time");
    r.now.set(r.now.get().later(Duration::from_secs(2)));
    tick(cx, &r.o);
    assert_eq!((held(cx, &r.o), stage_of(cx, &r.o, THREAD)), ((false, false), None), "121 seconds from the first failure, though the last try failed two seconds ago");
}
