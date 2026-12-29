//! The microphone on the strip over a shared screen, as the window answers it (`strip_voice.rs`): it begins the Thread's own talk for the press and for no other, the strip is lit while that
//! microphone is open and not a moment after, and what is the person's own (a talk, a call, the system's leave, the Thread in front) is never taken, joined or ended by it. The microphone is the
//! stand-in of these tests, so what is shown is the window's decisions and the words' way: that a real device hears is not.

use super::screen::{Installed, named};
use crate::chat_ui::ChatView;
use super::*;
use crate::screen::attended::Authority;
use crate::screen::attended_host::bridge::{Desktop, Ending, Press, Stage, Talks};
use crate::screen::attended_ui as share;
use crate::shell::strip_voice::{self, Ask, Port};
use crate::testkit::screen::attended::{ALONE, Rig as Screen};
use crate::unpoisoned::Locked as _;
use std::sync::Arc;

/// The system has not been asked yet whether the microphone may be used.
fn undecided() -> Access {
    Access::Undecided
}

/// A share of `thread` is going on, as the strip over the screen shows it: the person chose a window and the controller said yes.
fn sharing(thread: &str) {
    crate::testkit::screen::attended_ui::reset();
    share::with(|strip| {
        let recipient = share::Recipient { agent: "Claude".to_string(), computer: None };
        let window = share::Scope::Window { id: 7, app: "Notes".to_string(), title: "Notes".to_string() };
        strip.choose(thread, recipient, window, share::Asked::Person).expect("a window may be chosen");
        strip.intend(share::Intent::Share).expect("the share asks");
        strip.apply(share::Event::Granted { frame: None });
    });
}

/// Whether the strip says that the microphone is open.
fn lit() -> bool {
    share::with(|strip| strip.live().is_some_and(|live| live.listening))
}

/// The press of the person on the strip's microphone, as the bridge makes it for the share of `thread`.
fn pressed(thread: &str) -> Arc<Press> {
    Press::new(thread, Arc::new(Desktop))
}

/// The window answers one thing that the strip's microphone asked.
fn asked(cx: &mut TestAppContext, o: &Opened, what: Ask) {
    ask(cx, o, move |shell, window, cx| shell.strip_voice(what, window, cx));
}

fn listening(cx: &mut TestAppContext, o: &Opened) -> bool {
    o.shell.read_with(cx, |shell, _| shell.voice.listening())
}

/// Whether dictation has the microphone or waits for its last words.
fn busy(cx: &mut TestAppContext, o: &Opened) -> bool {
    o.shell.read_with(cx, |shell, _| shell.voice.has_the_microphone())
}

/// Whether the window holds a talk that a press of the strip began.
fn holds_a_strip_talk(cx: &mut TestAppContext, o: &Opened) -> bool {
    o.shell.read_with(cx, |shell, _| shell.strip_talk.is_some())
}

/// What the pill says now.
fn pill(cx: &mut TestAppContext, o: &Opened) -> Option<String> {
    o.shell.read_with(cx, |shell, _| shell.voice.describe())
}

#[gpui_kit::test]
fn the_strips_microphone_begins_the_threads_own_talk_and_is_lit_only_while_that_microphone_is_open(cx: &mut TestAppContext) {
    let _store = no_accounts("shell-strip-mic-begin");
    let _link = crate::terminal::pretend_link_up();
    ChatView::forget_told();
    let o = scene(cx);
    let thread = named(cx, &o);
    sharing(&thread);
    begin_a_talk(cx, &o, "private draft");
    stop_listening(cx, &o);
    hears(cx, &o, Heard::Said("private draft".into()));
    let press = pressed(&thread);
    let before = sent(cx, &o);
    assert!(!lit(), "nothing is lit before the window has answered");

    asked(cx, &o, Ask::Begin(press.clone()));
    assert!(listening(cx, &o), "the Thread's own microphone is open");
    assert!(lit(), "and the strip says so");
    assert!(holds_a_strip_talk(cx, &o));
    assert_eq!(press.stage(), Stage::Open);
    hears(cx, &o, Heard::Words("fix the login".to_string()));
    assert!(lit(), "words that come keep it lit");

    // The second press of the microphone hands over what was said, as the second tap of the Thread's own microphone does.
    asked(cx, &o, Ask::End(press.clone(), Ending::Finish));
    assert!(!listening(cx, &o) && !lit(), "the microphone is shut and the strip is dark at once");
    assert!(busy(cx, &o), "the last words are still awaited, as for any talk");
    assert_eq!((press.stage(), holds_a_strip_talk(cx, &o)), (Stage::Over, false));
    hears(cx, &o, Heard::Said("fix the login".to_string()));
    // A strip final now submits exactly one instruction without touching an existing draft.
    hears(cx, &o, Heard::Said("duplicate".into()));
    assert_eq!(draft_of(cx, &o, THREAD), "private draft ");
    assert!(matches!(ChatView::said_by_threads().as_slice(),
        [(Some(session), crate::chat::Input::Say { text, files })]
            if session == "dictation-target-1" && text == "fix the login" && files.is_empty()));
    assert_eq!(sent(cx, &o), before, "no bytes were typed into a terminal");
}

#[gpui_kit::test]
fn the_strip_submits_a_final_without_a_second_press(cx: &mut TestAppContext) {
    let _store = no_accounts("strip-auto-final");
    let _link = crate::terminal::pretend_link_up();
    let o = scene(cx);
    let thread = named(cx, &o);
    sharing(&thread);
    ChatView::forget_told();
    asked(cx, &o, Ask::Begin(pressed(&thread)));
    hears(cx, &o, Heard::Words("show".into()));
    assert!(ChatView::said_so().is_empty());
    hears(cx, &o, Heard::Said("show the issue".into()));
    assert!(matches!(ChatView::said_so().as_slice(), [crate::chat::Input::Say { text, files }]
        if text == "show the issue" && files.is_empty()));
    assert_eq!(draft_of(cx, &o, THREAD), "");
}

#[gpui_kit::test]
fn a_failed_or_empty_final_never_sends_the_partial(cx: &mut TestAppContext) {
    let _store = no_accounts("strip-recovered");
    let _link = crate::terminal::pretend_link_up();
    let o = scene(cx);
    let thread = named(cx, &o);
    sharing(&thread);
    ChatView::forget_told();
    for end in [Heard::Failed("offline".into()), Heard::Said(String::new())] {
        asked(cx, &o, Ask::Begin(pressed(&thread)));
        hears(cx, &o, Heard::Words("incomplete send".into()));
        hears(cx, &o, end);
        assert!(ChatView::said_so().is_empty());
        assert_eq!(draft_of(cx, &o, THREAD), "");
    }
    assert_eq!(kept_in(cx, &o, THREAD).as_deref(), Some("incomplete send incomplete send"));
}

#[gpui_kit::test]
fn cancellation_and_a_replaced_share_reject_late_finals(cx: &mut TestAppContext) {
    let _store = no_accounts("strip-cancel-final");
    let _link = crate::terminal::pretend_link_up();
    let o = scene(cx);
    let thread = named(cx, &o);
    sharing(&thread);
    ChatView::forget_told();
    for replace in [false, true] {
        let press = pressed(&thread);
        asked(cx, &o, Ask::Begin(press.clone()));
        hears(cx, &o, Heard::Words("show the issue".into()));
        asked(cx, &o, Ask::End(press, Ending::Finish));
        if replace {
            share::with(|ui| {
                ui.intend(share::Intent::Stop);
                let scope = share::Scope::Window { id: 8, app: "Other".into(), title: "Other".into() };
                let recipient = share::Recipient { agent: "Claude".into(), computer: None };
                ui.choose(&thread, recipient, scope, share::Asked::Person).unwrap();
                ui.intend(share::Intent::Share).unwrap();
                ui.apply(share::Event::Granted { frame: None });
            });
        } else {
            cx.update(|cx| strip_voice::Recording::current(cx).unwrap().cancel(cx));
        }
        hears(cx, &o, Heard::Said("show the issue".into()));
        assert!(ChatView::said_so().is_empty());
        assert_eq!((draft_of(cx, &o, THREAD), kept_in(cx, &o, THREAD)), (String::new(), None));
    }
}

#[gpui_kit::test]
fn a_press_that_was_ended_or_replaced_while_it_waited_opens_no_microphone(cx: &mut TestAppContext) {
    let _store = no_accounts("shell-strip-mic-stale");
    let o = scene(cx);
    let thread = named(cx, &o);
    sharing(&thread);
    let press = pressed(&thread);
    // The person stops the share before the window gets to the press.
    share::with(|strip| strip.apply(share::Event::Ended(share::EndWhy::Person)));
    asked(cx, &o, Ask::Begin(press.clone()));
    assert!(!listening(cx, &o) && !busy(cx, &o), "no microphone was opened for a press whose share is over");
    assert_eq!(press.stage(), Stage::Over);
    assert!(!lit());

    // A press that was answered is answered once: it is not begun again by the same ask.
    sharing(&thread);
    asked(cx, &o, Ask::Begin(press.clone()));
    assert!(!listening(cx, &o) && !lit(), "the share that came after is not the one the press was for");

    // The strip shows another Thread's share: a press for this Thread is not for it, and its strip is not lit by it.
    sharing("another-thread");
    asked(cx, &o, Ask::Begin(pressed(&thread)));
    assert!(!listening(cx, &o) && !busy(cx, &o), "the strip is of another Thread");
    assert!(!lit());
}

#[gpui_kit::test]
fn a_press_for_a_thread_that_is_not_in_front_begins_nothing_says_why_and_the_next_press_in_front_begins(cx: &mut TestAppContext) {
    let _store = no_accounts("shell-strip-mic-away");
    let o = scene(cx);
    let thread = named(cx, &o);
    sharing(&thread);
    let press = pressed(&thread);
    // The person has gone to the shell beside it before the window answers.
    go_to(cx, &o, SHELL);
    asked(cx, &o, Ask::Begin(press.clone()));
    assert!(!listening(cx, &o) && !busy(cx, &o), "the words would not be for this Thread: nothing is heard");
    assert_eq!(pill(cx, &o).as_deref(), Some("notice: Bring this Thread in front to speak to its agent"));
    assert_eq!((press.stage(), lit()), (Stage::Over, false));
    assert_eq!(draft_of(cx, &o, THREAD), "");

    go_to(cx, &o, THREAD);
    asked(cx, &o, Ask::Begin(pressed(&thread)));
    assert!(listening(cx, &o) && lit(), "pressed again where the Thread is in front, it begins");
}

#[gpui_kit::test]
fn a_press_while_voice_is_off_or_a_talk_of_the_person_goes_on_begins_nothing_and_leaves_that_talk_alone(cx: &mut TestAppContext) {
    let _store = no_accounts("shell-strip-mic-refused");
    let o = scene(cx);
    let thread = named(cx, &o);
    sharing(&thread);

    // Voice is off in the settings.
    ask(cx, &o, |shell, _, _| shell.config.voice.enabled = false);
    asked(cx, &o, Ask::Begin(pressed(&thread)));
    assert!(!listening(cx, &o) && !busy(cx, &o) && !lit());
    assert_eq!(pill(cx, &o).as_deref(), Some("notice: Voice is off in Settings"));
    ask(cx, &o, |shell, _, _| shell.config.voice.enabled = true);

    // A talk that the person began from the Thread's own microphone has it: the press is not joined to it, does not end it and does not write over what it shows.
    begin_a_talk(cx, &o, "hold on");
    let shown = pill(cx, &o);
    assert!(shown.as_deref().is_some_and(|text| text.starts_with("listening")), "{shown:?}");
    let late = pressed(&thread);
    asked(cx, &o, Ask::Begin(late.clone()));
    assert_eq!(pill(cx, &o), shown, "the pill still says what the person's own talk is doing");
    assert!(listening(cx, &o), "the person's own talk goes on");
    assert!(!lit() && !holds_a_strip_talk(cx, &o), "and the strip does not claim it");
    assert_eq!(late.stage(), Stage::Over);
    asked(cx, &o, Ask::End(late, Ending::Cancel));
    assert!(listening(cx, &o), "an end that comes for a press that began nothing ends nothing");

    stop_listening(cx, &o);
    hears(cx, &o, Heard::Said("hold on".to_string()));
    assert_eq!(draft_of(cx, &o, THREAD), "hold on ", "the person's talk was theirs to the end");
}

#[gpui_kit::test]
fn a_press_that_the_system_does_not_allow_leaves_the_strip_dark_and_the_answer_does_not_begin_it_later(cx: &mut TestAppContext) {
    let _store = no_accounts("shell-strip-mic-leave");
    let o = scene(cx);
    let thread = named(cx, &o);
    sharing(&thread);

    // The leave was taken away: the pill says so, and nothing is lit or opened.
    ask(cx, &o, |shell, _, _| {
        let config = VoiceConfig { mode: VoiceMode::Toggle, ..VoiceConfig::default() };
        shell.voice = Voice::new(config, Senses { access: refused, ask: no_question, listen: open }, true).0;
    });
    asked(cx, &o, Ask::Begin(pressed(&thread)));
    assert!(!listening(cx, &o) && !busy(cx, &o) && !lit() && !holds_a_strip_talk(cx, &o));
    assert_eq!(pill(cx, &o).as_deref(), Some("failed: The microphone is off"));

    // The leave was never asked: the question is put, and its answer begins nothing; the person presses again.
    ask(cx, &o, |shell, _, _| {
        let config = VoiceConfig { mode: VoiceMode::Toggle, ..VoiceConfig::default() };
        shell.voice = Voice::new(config, Senses { access: undecided, ask: no_question, listen: open }, true).0;
    });
    let waiting = pressed(&thread);
    asked(cx, &o, Ask::Begin(waiting.clone()));
    assert!(!listening(cx, &o) && !lit());
    assert_eq!(waiting.stage(), Stage::Over, "a press that could not begin is over, and the strip is not left waiting");
    hears(cx, &o, Heard::Access(Ok(())));
    assert!(!listening(cx, &o) && !busy(cx, &o), "allowing it opens no microphone by itself");
    assert!(!lit() && !holds_a_strip_talk(cx, &o));
}

#[gpui_kit::test]
fn a_stop_gives_the_talk_up_and_what_the_recognizer_says_late_is_written_nowhere(cx: &mut TestAppContext) {
    let _store = no_accounts("shell-strip-mic-stop");
    let o = scene(cx);
    let thread = named(cx, &o);
    sharing(&thread);
    let press = pressed(&thread);
    let before = sent(cx, &o);
    asked(cx, &o, Ask::Begin(press.clone()));
    hears(cx, &o, Heard::Words("rm everything".to_string()));
    assert!(listening(cx, &o) && lit());

    asked(cx, &o, Ask::End(press.clone(), Ending::Cancel));
    assert!(!listening(cx, &o) && !lit(), "the microphone is closed and the strip is dark");
    assert_eq!((press.stage(), holds_a_strip_talk(cx, &o)), (Stage::Over, false));
    assert!(o.shell.read_with(cx, |shell, _| shell.dictating.is_none()), "the talk has no place any more");
    go_to(cx, &o, SHELL);
    hears(cx, &o, Heard::Said("rm everything send".to_string()));
    assert_eq!(sent(cx, &o), before, "no byte reached any terminal");
    assert_eq!((draft_of(cx, &o, THREAD), kept_in(cx, &o, THREAD)), (String::new(), None));
}

#[gpui_kit::test]
fn a_talk_that_ends_by_itself_darkens_the_strip_and_a_later_end_for_it_does_not_touch_the_next_talk_of_the_person(cx: &mut TestAppContext) {
    let _store = no_accounts("shell-strip-mic-own-end");
    let o = scene(cx);
    let thread = named(cx, &o);
    sharing(&thread);
    let press = pressed(&thread);
    asked(cx, &o, Ask::Begin(press.clone()));
    assert!(listening(cx, &o) && lit());

    // The recognizer failed: the talk is over, and the strip is dark in the same moment.
    hears(cx, &o, Heard::Failed("The recognizer stopped".to_string()));
    assert!(!listening(cx, &o) && !lit(), "the microphone is not open, so the strip is not lit");
    assert_eq!((press.stage(), holds_a_strip_talk(cx, &o)), (Stage::Over, false));

    // The person begins a talk of their own from the Thread's microphone, and the share is stopped: that talk is not the press's to end.
    begin_a_talk(cx, &o, "keep this");
    asked(cx, &o, Ask::End(press, Ending::Cancel));
    assert!(listening(cx, &o), "the person's own talk was not ended by a press that is over");
    stop_listening(cx, &o);
    hears(cx, &o, Heard::Said("keep this".to_string()));
    assert_eq!(draft_of(cx, &o, THREAD), "keep this ");

    // And the strip begins another when it is pressed again.
    asked(cx, &o, Ask::Begin(pressed(&thread)));
    assert!(listening(cx, &o) && lit());
}

/// MENDED TO THE NEW FACT: the agent is at work (`at_work`), as a person who speaks over it finds it: the first words said to an agent at rest hold nothing back from it (`screen.rs` pins that for a talk
/// of every kind), so only a talk over its work holds the window back.
#[gpui_kit::test]
fn speaking_over_work_pauses_the_window_and_keeps_an_undeliverable_instruction_out_of_the_draft(cx: &mut TestAppContext) {
    let _alone = ALONE.locked();
    let _store = no_accounts("shell-strip-mic-words");
    let o = scene(cx);
    at_work(cx, &o);
    let thread = named(cx, &o);
    let screen = Screen::new();
    screen.open(&thread);
    let grant = screen.grant_for(&thread, Authority::Do, 600_000);
    let _installed = Installed::by(&screen);
    sharing(&thread);
    assert_eq!(screen.look(&thread, &grant)["ok"], true);

    let press = pressed(&thread);
    asked(cx, &o, Ask::Begin(press.clone()));
    hears(cx, &o, Heard::Words("wait why did you click that".to_string()));
    assert_eq!(screen.look(&thread, &grant)["code"], "paused", "held back before the sentence was over: nobody is worked over");
    asked(cx, &o, Ask::End(press, Ending::Finish));
    hears(cx, &o, Heard::Said("wait why did you click that".to_string()));
    // A disconnected agent leaves the strip instruction recoverable without editing the draft.
    assert_eq!(draft_of(cx, &o, THREAD), "");
    assert_eq!(kept_in(cx, &o, THREAD).as_deref(), Some("wait why did you click that"));
    assert!(screen.controller.lease_of(&thread).is_some(), "held back, not ended");
}

#[gpui_kit::test]
fn a_stop_word_said_into_a_talk_that_the_strip_began_is_taken_by_the_screen_control_and_not_typed(cx: &mut TestAppContext) {
    let _alone = ALONE.locked();
    let _store = no_accounts("shell-strip-mic-stop-word");
    let o = scene(cx);
    let thread = named(cx, &o);
    let screen = Screen::new();
    screen.open(&thread);
    let grant = screen.grant_for(&thread, Authority::Do, 600_000);
    let _installed = Installed::by(&screen);
    sharing(&thread);
    let before = sent(cx, &o);

    let press = pressed(&thread);
    asked(cx, &o, Ask::Begin(press.clone()));
    hears(cx, &o, Heard::Words("stop".to_string()));
    asked(cx, &o, Ask::End(press, Ending::Finish));
    hears(cx, &o, Heard::Said("stop".to_string()));
    assert_eq!(screen.controller.lease_of(&thread), None, "the word reached the controller, which took the lease back");
    assert_eq!(screen.look(&thread, &grant)["code"], "revoked");
    assert_eq!((draft_of(cx, &o, THREAD), kept_in(cx, &o, THREAD)), (String::new(), None), "the word is not in the field of the Thread, or kept there");
    assert_eq!(sent(cx, &o), before, "no terminal was asked to send a byte: no message went to the agent, and no Return");
}

#[test]
fn what_the_host_asks_reaches_the_window_in_the_order_it_was_asked_and_a_press_with_no_window_to_answer_is_closed() {
    crate::testkit::screen::attended_ui::reset();
    sharing("thread");

    // No window listens yet: the press is closed at once and the strip is not left waiting.
    let alone = pressed("thread");
    Port.begin(alone.clone());
    assert_eq!(alone.stage(), Stage::Over);

    let (to_the_window, mut asks) = futures::channel::mpsc::unbounded::<Ask>();
    strip_voice::listen(to_the_window);
    let (first, second) = (pressed("thread"), pressed("thread"));
    Port.begin(first.clone());
    Port.end(first.clone(), Ending::Cancel);
    Port.begin(second.clone());
    let mut said = Vec::new();
    while let Ok(Some(ask)) = asks.try_next() {
        said.push(ask);
    }
    assert_eq!(said.len(), 3, "each ask arrived, and none was dropped");
    assert!(matches!(&said[0], Ask::Begin(press) if Arc::ptr_eq(press, &first)));
    assert!(matches!(&said[1], Ask::End(press, Ending::Cancel) if Arc::ptr_eq(press, &first)));
    assert!(matches!(&said[2], Ask::Begin(press) if Arc::ptr_eq(press, &second)));
    assert_eq!((first.stage(), second.stage()), (Stage::Asked, Stage::Asked), "the window has not answered: nothing is lit or closed for it");
    assert!(!lit());
}
