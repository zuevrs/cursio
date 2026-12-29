//! A conversation as a window drives it, with stand-ins for the microphone, the voice and the agent: each of the three agents' turns, a key that is
//! let go, speech that goes on, a final that comes twice, an echo, a connection that fails, a question of the agent, and callbacks that come late.

use super::fixtures::*;
use super::super::*;
use crate::chat::Event;
use crate::speech::{Access, Heard};

const REPLY: &str = "The fix is in the parser. Nothing else changed.";
/// A reply in Russian, for a voice that is not installed.
const RUSSIAN: &str = "\u{418}\u{441}\u{43f}\u{440}\u{430}\u{432}\u{438}\u{43b} \u{440}\u{430}\u{437}\u{431}\u{43e}\u{440}.";

/// The person holds the key from 0 to 900 ms and says `words`; returns what is handed to the Thread.
fn talk(rig: &mut Rig, words: &str) -> Submission {
    assert!(rig.turns.key_down(false, false, rig.at(0)).is_none());
    assert!(rig.hear(300, Heard::Words(words.into())).is_none());
    assert!(rig.turns.key_up(rig.at(900)).is_none());
    rig.hear(1000, Heard::Said(words.into())).expect("the final words are handed over")
}

fn spoken(rig: &Rig) -> Vec<String> {
    rig.voice.borrow().said.iter().map(|(_, text, _)| text.clone()).collect()
}

#[test]
fn a_spoken_turn_with_each_agent_is_one_message_and_one_reading_of_the_last_reply() {
    for agent in AGENTS {
        let mut rig = Rig::new(agent, Config::default());
        let submission = talk(&mut rig, "Fix the parser.");
        assert_eq!(submission.text, "Fix the parser.", "{agent:?}");
        assert_eq!(rig.mic.borrow().opened.len(), 1, "{agent:?}");
        assert_eq!(rig.mic.borrow().stopped.len(), 1, "the recognizer is asked once for its last words");
        assert_eq!(rig.snap(1000).phase, Phase::Sending);

        rig.deliver(1100, &submission, &turn_of(agent, "Fix the parser.", REPLY));
        assert_eq!(spoken(&rig), vec![REPLY.to_string()], "{agent:?}: only the last reply, once");
        assert_eq!(rig.snap(2000).phase, Phase::Speaking);
        assert!(rig.turns.wants_ticks());

        rig.voice_done(3000, Spoke::Finished);
        assert_eq!(rig.snap(3000).phase, Phase::Idle);
        assert_eq!(rig.mic.borrow().opened.len(), 1, "{agent:?}: nothing listens by itself in push to talk");
    }
}

#[test]
fn what_the_agent_does_while_the_person_waits_is_not_said() {
    let mut rig = Rig::new(Agent::Claude, Config::default());
    let submission = talk(&mut rig, "Fix the parser.");
    rig.turns.submitted(submission.turn, Submitted::Accepted, rig.at(1100));
    let mut told = claude_turn("Fix the parser.", REPLY);
    // Everything but its end: nothing is said while the agent is at work.
    let end = told.pop().unwrap();
    for event in &told {
        rig.turns.thread_event(7, event, rig.at(1200));
    }
    assert!(spoken(&rig).is_empty());
    assert_eq!(rig.snap(1200).phase, Phase::Waiting);
    rig.turns.thread_event(7, &end, rig.at(1300));
    assert_eq!(spoken(&rig), vec![REPLY.to_string()]);
}

#[test]
fn the_final_words_that_come_twice_are_one_message() {
    let mut rig = Rig::new(Agent::Codex, Config::default());
    let first = talk(&mut rig, "Run the tests.");
    assert!(rig.hear(1010, Heard::Said("Run the tests.".into())).is_none());
    assert!(rig.hear(1020, Heard::Said("Run the tests again.".into())).is_none());
    assert_eq!(rig.turns.ignored(), 2);
    assert_eq!(first.turn.number(), 1);
    assert_eq!(rig.snap(1020).phase, Phase::Sending);
}

#[test]
fn partial_words_that_the_recognizer_never_finished_are_never_sent() {
    let mut rig = Rig::new(Agent::Omp, Config::default());
    rig.turns.key_down(false, false, rig.at(0));
    rig.hear(300, Heard::Words("delete the whole".into()));
    rig.turns.key_up(rig.at(900));
    // MENDED TO THE NEW FACT: five seconds pass (`Timing::finalize`, once three) and the recognizer says nothing more.
    assert!(rig.turns.tick(rig.at(6000)).is_none());
    assert_eq!(rig.snap(6000).notice, Some(Notice::DidNotFinish));
    // A final that comes after the fact is no one's.
    assert!(rig.hear(7000, Heard::Said("Delete the whole disk.".into())).is_none());
    assert_eq!(rig.snap(7000).phase, Phase::Idle);
}

#[test]
fn the_end_of_a_phrase_is_not_sent_while_the_person_goes_on_talking() {
    // Exercise the cancellable countdown with a grace longer than the endpoint.
    let mut rig = Rig::new(Agent::Claude, long_grace_config());
    assert!(rig.turns.listen(rig.at(0)).is_none());
    assert_eq!(rig.mic.borrow().opened.len(), 1);
    rig.hear(500, Heard::Words("open the settings".into()));
    assert!(rig.turns.tick(rig.at(1700)).is_none());
    let shown = rig.snap(1700);
    assert_eq!(shown.phase, Phase::Pending);
    assert!(shown.grace_left.is_some());
    // The person goes on.
    rig.hear(2500, Heard::Words("open the settings and the theme".into()));
    assert_eq!(rig.snap(2500).phase, Phase::Listening);
    assert!(rig.turns.tick(rig.at(3800)).is_none());
    assert!(rig.mic.borrow().stopped.is_empty(), "the first phrase's time ran out and nothing was cut off");
    assert!(rig.turns.tick(rig.at(5800)).is_none());
    assert_eq!(rig.mic.borrow().stopped.len(), 1);
    let sent = rig.hear(5900, Heard::Said("Open the settings and the theme.".into())).expect("it goes now");
    assert_eq!(sent.text, "Open the settings and the theme.");
}

#[test]
fn cancelling_in_the_grace_period_sends_nothing_and_listens_for_nothing() {
    // Exercise the cancellable countdown with a grace longer than the endpoint.
    let mut rig = Rig::new(Agent::Claude, long_grace_config());
    rig.turns.listen(rig.at(0));
    let id = rig.mic.borrow().last();
    rig.hear(500, Heard::Words("delete everything".into()));
    rig.turns.tick(rig.at(1700));
    assert!(rig.turns.cancel(rig.at(2000)).is_none());
    assert_eq!(rig.mic.borrow().cancelled, vec![id]);
    assert!(rig.turns.tick(rig.at(9000)).is_none());
    assert_eq!(rig.mic.borrow().opened.len(), 1);
}

#[test]
fn the_voice_of_a_reply_does_not_begin_the_next_turn() {
    let mut rig = Rig::new(Agent::Claude, Config { hands_free: true, ..Config::default() });
    rig.turns.listen(rig.at(0));
    rig.hear(500, Heard::Words("how did the build go".into()));
    rig.turns.tick(rig.at(1700));
    rig.turns.tick(rig.at(3700));
    let sent = rig.hear(3800, Heard::Said("How did the build go?".into())).expect("it goes");
    rig.deliver(
        4000,
        &sent,
        &claude_turn("How did the build go?", "The build is green. Two tests were slow, so I moved them to the nightly run and left a note."),
    );
    assert_eq!(rig.snap(4100).phase, Phase::Speaking);
    // The microphone is shut for as long as the voice is on.
    for ms in (5000..20_000).step_by(500) {
        assert!(rig.turns.tick(rig.at(ms)).is_none());
    }
    assert_eq!(rig.mic.borrow().opened.len(), 1);
    rig.voice_done(20_000, Spoke::Finished);
    // Outside a live call the echo guard lasts 150 ms after playback.
    assert!(rig.turns.tick(rig.at(20_149)).is_none());
    assert_eq!(rig.mic.borrow().opened.len(), 1, "the room still rings");
    rig.turns.tick(rig.at(20_150));
    assert_eq!(rig.mic.borrow().opened.len(), 2);
    // What it hears first is the voice's own words coming back: it is no turn.
    let capture = rig.mic.borrow().last();
    rig.hear(21_000, Heard::Words("the build is green two tests were slow so I moved them to the nightly run".into()));
    rig.turns.tick(rig.at(22_300));
    rig.turns.tick(rig.at(24_300));
    assert!(rig.mic.borrow().stopped.contains(&capture));
    let echoed = rig.hear(24_400, Heard::Said("The build is green. Two tests were slow, so I moved them to the nightly run.".into()));
    assert!(echoed.is_none(), "{echoed:?}");
    assert_eq!(rig.snap(24_400).notice, Some(Notice::Echo));
}

#[test]
fn the_person_stopping_the_voice_stops_the_voice_and_nothing_else() {
    let mut rig = Rig::new(Agent::Codex, Config::default());
    let sent = talk(&mut rig, "Review the diff.");
    rig.deliver(1100, &sent, &codex_turn("Review the diff.", "The diff has one real problem. The rest is style."));
    let speech = rig.voice.borrow().last();
    assert!(rig.turns.interrupt(rig.at(1500)).is_none());
    assert_eq!(rig.voice.borrow().stopped, vec![speech]);
    assert_eq!(rig.snap(1500).phase, Phase::Idle);
    // The voice reports that it was cut a moment later: that is nothing new.
    rig.voice_done(1600, Spoke::Cut);
    assert_eq!(rig.turns.ignored(), 1);
    // The microphone was not opened by it, and the message is not taken back.
    assert_eq!(rig.mic.borrow().opened.len(), 1);
}

#[test]
fn a_voice_that_is_not_there_leaves_the_reply_on_the_screen_and_says_why() {
    let mut rig = Rig::new(Agent::Claude, Config::default());
    rig.voice.borrow_mut().refuse = Some(NoVoice::Language("ru-RU".into()));
    let sent = talk(&mut rig, "Fix the parser.");
    rig.deliver(1100, &sent, &claude_turn("Fix the parser.", RUSSIAN));
    assert!(spoken(&rig).is_empty());
    let shown = rig.snap(1200);
    assert_eq!(shown.phase, Phase::Idle);
    assert_eq!(shown.notice, Some(Notice::NoVoice(NoVoice::Language("ru-RU".into()))));
}

#[test]
fn the_language_that_the_person_set_is_the_voices_tiebreak() {
    let mut rig = Rig::new(Agent::Claude, Config { language: "ru-RU".into(), ..Config::default() });
    let sent = talk(&mut rig, "Fix the parser.");
    rig.deliver(1100, &sent, &claude_turn("Fix the parser.", REPLY));
    assert_eq!(rig.voice.borrow().said[0].2, "ru-RU");
}

#[test]
fn a_connection_that_fails_before_the_words_go_keeps_them_and_never_sends_them_twice() {
    let mut rig = Rig::new(Agent::Claude, Config::default());
    let sent = talk(&mut rig, "Deploy the site.");
    rig.turns.submitted(sent.turn, Submitted::Uncertain, rig.at(1500));
    let shown = rig.snap(1500);
    assert_eq!(shown.phase, Phase::Paused(Pause::Uncertain));
    assert_eq!(shown.kept, Some(Kept { text: "Deploy the site.".into(), why: KeptWhy::Uncertain }));
    // Time and a connection that comes back do nothing by themselves.
    for ms in (2000..120_000).step_by(5000) {
        assert!(rig.turns.tick(rig.at(ms)).is_none());
    }
    assert!(rig.turns.observe(open_look(Agent::Claude), rig.at(121_000)).is_none());
    assert!(rig.turns.resume(rig.at(122_000)).is_none());
    assert!(rig.turns.key_down(false, false, rig.at(123_000)).is_none());
    assert_eq!(rig.mic.borrow().opened.len(), 1);
    // The person decides, and it goes as a message of its own.
    let again = rig.turns.resend(rig.at(130_000)).expect("sent again, on the person's word");
    assert_eq!(again.text, "Deploy the site.");
    assert_ne!(again.turn, sent.turn);
    assert_eq!(rig.snap(130_000).phase, Phase::Sending);
    assert!(rig.turns.resend(rig.at(131_000)).is_none(), "and only once");
}

#[test]
fn the_person_can_let_go_of_words_that_did_not_go() {
    let mut rig = Rig::new(Agent::Claude, Config::default());
    let sent = talk(&mut rig, "Deploy the site.");
    rig.turns.submitted(sent.turn, Submitted::Refused(Refusal::Declined("Choose a Worktree first".into())), rig.at(1500));
    assert_eq!(rig.snap(1500).kept.map(|kept| kept.text), Some("Deploy the site.".into()));
    assert!(rig.turns.discard(rig.at(1600)).is_none());
    assert_eq!(rig.snap(1600).kept, None);
    assert!(rig.turns.resend(rig.at(1700)).is_none(), "there is nothing to send again");
}

#[test]
fn the_link_failing_while_listening_closes_the_microphone() {
    let mut rig = Rig::new(Agent::Claude, Config::default());
    rig.turns.key_down(false, false, rig.at(0));
    let id = rig.mic.borrow().last();
    rig.hear(300, Heard::Words("run the".into()));
    rig.turns.observe(look_with(Agent::Claude, Facts { link_up: false, ..Facts::open() }), rig.at(500));
    assert_eq!(rig.mic.borrow().cancelled, vec![id]);
    assert_eq!(rig.snap(500).phase, Phase::Paused(Pause::Link));
    // What the recognizer says after that is nobody's.
    assert!(rig.hear(600, Heard::Said("Run the tests.".into())).is_none());
}

#[test]
fn a_question_of_the_agent_is_never_answered_by_voice_and_nothing_listens_for_an_answer() {
    let mut rig = Rig::new(Agent::Claude, Config::default());
    let sent = talk(&mut rig, "Run the tests.");
    rig.turns.submitted(sent.turn, Submitted::Accepted, rig.at(1100));
    for event in [
        Event::User { text: "Run the tests.".into(), queued: false, files: Vec::new() },
        Event::Started,
        ask(5),
    ] {
        rig.turns.thread_event(7, &event, rig.at(1200));
    }
    rig.turns.observe(look_with(Agent::Claude, Facts { ask_waits: true, working: true, ..Facts::open() }), rig.at(1300));
    assert!(rig.snap(1300).ask_waits);
    // The person says yes. Nothing is opened to hear it, and nothing is sent.
    assert!(rig.turns.key_down(false, false, rig.at(2000)).is_none());
    assert_eq!(rig.mic.borrow().opened.len(), 1);
    assert!(rig.turns.key_up(rig.at(2500)).is_none());
    assert!(rig.turns.listen(rig.at(2600)).is_none());
    assert_eq!(rig.mic.borrow().opened.len(), 1);
    // The agent's own reply after the answer on the screen is read, and the question is not.
    rig.turns.thread_event(7, &answered(5), rig.at(3000));
    rig.turns.observe(look_with(Agent::Claude, Facts { working: true, ..Facts::open() }), rig.at(3001));
    for event in [Event::Said { text: "Allowed, and done.".into(), fresh: true }, done(crate::chat::How::Fine)] {
        rig.turns.thread_event(7, &event, rig.at(3100));
    }
    assert_eq!(spoken(&rig), vec!["Allowed, and done.".to_string()]);
}

#[test]
fn words_said_while_a_question_comes_up_are_kept_and_not_sent_as_its_answer() {
    let mut rig = Rig::new(Agent::Claude, Config::default());
    rig.turns.key_down(false, false, rig.at(0));
    rig.hear(300, Heard::Words("yes allow it".into()));
    rig.turns.observe(look_with(Agent::Claude, Facts { ask_waits: true, working: true, ..Facts::open() }), rig.at(400));
    rig.turns.key_up(rig.at(900));
    assert!(rig.hear(1000, Heard::Said("Yes, allow it.".into())).is_none());
    assert_eq!(rig.snap(1000).kept.map(|kept| kept.why), Some(KeptWhy::NotSent(Refusal::AskWaits)));
}

#[test]
fn a_callback_of_a_conversation_that_was_ended_is_let_go_of() {
    let mut rig = Rig::new(Agent::Claude, Config::default());
    let sent = talk(&mut rig, "Fix the parser.");
    let stale = rig.mic.borrow().last();
    rig.turns.end(rig.at(1200));
    assert!(!rig.turns.active());
    // A new conversation, for the same Thread and agent: a retry.
    rig.turns.start(binding(Agent::Claude), Config::default(), open_look(Agent::Claude), rig.at(1300)).unwrap();
    rig.mic.borrow_mut().events.push(MicEvent::Heard(stale, Heard::Said("Delete everything.".into())));
    assert!(rig.turns.tick(rig.at(1400)).is_none());
    assert_eq!(rig.turns.ignored(), 1);
    assert_eq!(rig.snap(1400).phase, Phase::Idle);
    // What became of the old message, and what its agent went on to say, is nothing to the new one.
    assert!(rig.turns.submitted(sent.turn, Submitted::Accepted, rig.at(1500)).is_none());
    assert_eq!(rig.turns.ignored(), 2);
    for event in claude_turn("Fix the parser.", REPLY) {
        rig.turns.thread_event(7, &event, rig.at(1600));
    }
    assert!(spoken(&rig).is_empty());
    assert_eq!(rig.snap(1600).phase, Phase::Idle);
}

#[test]
fn ending_a_conversation_closes_the_microphone_that_was_open() {
    let mut rig = Rig::new(Agent::Claude, Config::default());
    rig.turns.key_down(false, false, rig.at(0));
    let id = rig.mic.borrow().last();
    rig.turns.end(rig.at(100));
    assert_eq!(rig.mic.borrow().cancelled, vec![id]);
}

#[test]
fn a_new_conversation_takes_nothing_from_the_one_before() {
    let mut rig = Rig::new(Agent::Claude, Config::default());
    let sent = talk(&mut rig, "Deploy the site.");
    rig.turns.submitted(sent.turn, Submitted::Uncertain, rig.at(1500));
    let before = rig.turns.call().unwrap();
    // The person begins another conversation, now with Codex: the old words are not carried over.
    rig.turns.start(binding(Agent::Codex), Config::default(), open_look(Agent::Codex), rig.at(2000)).unwrap();
    assert_ne!(rig.turns.call().unwrap(), before);
    let shown = rig.snap(2000);
    assert_eq!(shown.kept, None);
    assert_eq!(shown.binding.agent, Agent::Codex);
    assert!(rig.turns.resend(rig.at(2100)).is_none());
    // The events of the old agent's turn that arrive late are no one's.
    for event in claude_turn("Deploy the site.", "Deployed.") {
        assert!(rig.turns.thread_event(7, &event, rig.at(2200)).is_none());
    }
    assert!(spoken(&rig).is_empty());
}

#[test]
fn a_thread_that_is_another_one_is_no_part_of_the_conversation() {
    let mut rig = Rig::new(Agent::Claude, Config::default());
    let sent = talk(&mut rig, "Fix the parser.");
    rig.turns.submitted(sent.turn, Submitted::Accepted, rig.at(1100));
    // Another Thread's events, with the same words, are not the reply.
    for event in claude_turn("Fix the parser.", "Another Thread's reply.") {
        rig.turns.thread_event(9, &event, rig.at(1200));
    }
    assert!(spoken(&rig).is_empty());
    assert_eq!(rig.snap(1200).phase, Phase::Waiting);
    // This Thread's are.
    for event in claude_turn("Fix the parser.", REPLY) {
        rig.turns.thread_event(7, &event, rig.at(1300));
    }
    assert_eq!(spoken(&rig), vec![REPLY.to_string()]);
}

#[test]
fn the_thread_going_to_another_agent_pauses_the_conversation_and_hears_nothing() {
    let mut rig = Rig::new(Agent::Claude, Config { hands_free: true, ..Config::default() });
    rig.turns.listen(rig.at(0));
    let id = rig.mic.borrow().last();
    rig.hear(500, Heard::Words("fix the parser".into()));
    let switched = Look { binding: Some(Binding { agent: Agent::Codex, generation: 2, ..binding(Agent::Claude) }), facts: Facts::open() };
    rig.turns.observe(switched, rig.at(900));
    assert_eq!(rig.mic.borrow().cancelled, vec![id]);
    assert_eq!(rig.snap(900).phase, Phase::Paused(Pause::Target));
    for ms in (1000..9000).step_by(1000) {
        assert!(rig.turns.tick(rig.at(ms)).is_none());
    }
    assert_eq!(rig.mic.borrow().opened.len(), 1, "it never listens to what was begun with another");
}

#[test]
fn a_conversation_is_only_begun_for_the_thread_that_was_asked_for() {
    let mut rig = Rig::new(Agent::Claude, Config::default());
    rig.turns.end(rig.at(0));
    let other = Look { binding: Some(Binding { thread: 8, ..binding(Agent::Claude) }), facts: Facts::open() };
    assert_eq!(rig.turns.start(binding(Agent::Claude), Config::default(), other, rig.at(1)), Err(Refused::Target));
    let terminal = look_with(Agent::Claude, Facts { takes_text: false, ..Facts::open() });
    assert_eq!(rig.turns.start(binding(Agent::Claude), Config::default(), terminal, rig.at(2)), Err(Refused::NoText));
    assert!(!rig.turns.active());
}

#[test]
fn the_voice_is_set_up_when_a_conversation_begins_and_not_when_one_is_refused() {
    let mut rig = Rig::new(Agent::Claude, Config::default());
    assert_eq!(rig.voice.borrow().prepared, 1, "once, ahead of the first reply");
    let other = Look { binding: Some(Binding { thread: 8, ..binding(Agent::Claude) }), facts: Facts::open() };
    assert_eq!(rig.turns.start(binding(Agent::Claude), Config::default(), other, rig.at(1)), Err(Refused::Target));
    assert_eq!(rig.voice.borrow().prepared, 1, "a conversation that was not begun sets nothing up");
    rig.turns.start(binding(Agent::Claude), Config::default(), open_look(Agent::Claude), rig.at(2)).unwrap();
    assert_eq!(rig.voice.borrow().prepared, 2, "each conversation that is begun");
}

#[test]
fn the_end_lets_go_of_the_microphone_the_voice_and_the_wait() {
    let mut rig = Rig::new(Agent::Claude, Config::default());
    let sent = talk(&mut rig, "Fix the parser.");
    rig.deliver(1100, &sent, &claude_turn("Fix the parser.", REPLY));
    let speech = rig.voice.borrow().last();
    rig.turns.end(rig.at(1500));
    assert_eq!(rig.voice.borrow().stopped, vec![speech]);
    assert!(!rig.turns.active());
    assert!(!rig.turns.wants_ticks());
    assert!(rig.turns.tick(rig.at(1600)).is_none());
    assert!(rig.turns.snapshot(rig.at(1600)).is_none());
}

#[test]
fn dropping_the_conversation_closes_the_microphone() {
    let mut rig = Rig::new(Agent::Claude, Config::default());
    rig.turns.key_down(false, false, rig.at(0));
    let id = rig.mic.borrow().last();
    let Rig { turns, mic, .. } = rig;
    drop(turns);
    assert_eq!(mic.borrow().cancelled, vec![id]);
}

#[test]
fn sleep_and_a_window_that_goes_to_the_back_stop_the_voice_and_the_microphone() {
    let mut rig = Rig::new(Agent::Claude, Config::default());
    let sent = talk(&mut rig, "Fix the parser.");
    rig.deliver(1100, &sent, &claude_turn("Fix the parser.", REPLY));
    let speech = rig.voice.borrow().last();
    rig.turns.sleep(rig.at(2000));
    assert_eq!(rig.voice.borrow().stopped, vec![speech]);
    assert_eq!(rig.snap(2000).phase, Phase::Paused(Pause::Sleep));
    rig.turns.wake(rig.at(3000));
    assert!(rig.turns.tick(rig.at(4000)).is_none());
    assert_eq!(rig.snap(4000).phase, Phase::Paused(Pause::Sleep), "waking is not resuming");

    let mut rig = Rig::new(Agent::Claude, Config::default());
    rig.turns.key_down(false, false, rig.at(0));
    let id = rig.mic.borrow().last();
    rig.turns.focus(false, rig.at(200));
    assert_eq!(rig.mic.borrow().cancelled, vec![id]);
}

#[test]
fn the_microphone_going_away_is_said_and_the_next_press_starts_clean() {
    let mut rig = Rig::new(Agent::Claude, Config::default());
    rig.turns.key_down(false, false, rig.at(0));
    let id = rig.mic.borrow().last();
    rig.turns.mic_lost("The input device was unplugged".into(), rig.at(300));
    assert_eq!(rig.mic.borrow().cancelled, vec![id]);
    assert_eq!(rig.snap(300).notice, Some(Notice::Failed("The input device was unplugged".into())));
    assert!(rig.hear(400, Heard::Said("Late.".into())).is_none());
    let sent = {
        rig.turns.key_down(false, false, rig.at(1000));
        rig.hear(1300, Heard::Words("again".into()));
        rig.turns.key_up(rig.at(1500));
        rig.hear(1600, Heard::Said("Again.".into())).unwrap()
    };
    assert_eq!(sent.text, "Again.");
    assert_eq!(rig.mic.borrow().opened.len(), 2);
}

#[test]
fn ordinary_dictation_having_the_microphone_stops_a_conversation_from_taking_it() {
    let mut rig = Rig::new(Agent::Claude, Config::default());
    rig.turns.mic_taken(true, rig.at(0));
    assert!(rig.turns.key_down(false, false, rig.at(100)).is_none());
    assert!(rig.mic.borrow().opened.is_empty());
    assert_eq!(rig.snap(100).notice, Some(Notice::MicTaken));
    rig.turns.mic_taken(false, rig.at(200));
    rig.turns.key_down(false, false, rig.at(300));
    assert_eq!(rig.mic.borrow().opened.len(), 1);
}

#[test]
fn the_system_asking_for_permission_is_waited_for_and_never_pushed() {
    let mut rig = Rig::new(Agent::Claude, Config::default());
    rig.mic.borrow_mut().access = Access::Undecided;
    rig.turns.key_down(false, false, rig.at(0));
    assert_eq!(rig.mic.borrow().asked, 1);
    assert!(rig.mic.borrow().opened.is_empty());
    assert_eq!(rig.snap(0).notice, Some(Notice::AccessAsked));
    assert_eq!(rig.snap(0).phase, Phase::Idle);
    // The person answers in the system's own dialog.
    rig.mic.borrow_mut().events.push(MicEvent::Access(Ok(())));
    rig.mic.borrow_mut().access = Access::Ready;
    rig.turns.tick(rig.at(2000));
    assert_eq!(rig.snap(2000).notice, Some(Notice::AccessGiven));
    // Nothing opened by itself: the key is pressed again.
    assert!(rig.mic.borrow().opened.is_empty());
    rig.turns.key_down(false, false, rig.at(2500));
    assert_eq!(rig.mic.borrow().opened.len(), 1);
}

#[test]
fn a_refused_permission_says_so_and_opens_nothing() {
    let mut rig = Rig::new(Agent::Claude, Config::default());
    rig.mic.borrow_mut().access = Access::Refused("Speech recognition is turned off in System Settings".into());
    assert!(rig.turns.key_down(false, false, rig.at(0)).is_none());
    assert!(rig.mic.borrow().opened.is_empty());
    assert_eq!(rig.snap(0).notice, Some(Notice::Failed("Speech recognition is turned off in System Settings".into())));
    // MENDED TO THE NEW FACT: a refused permission used to leave the conversation at `Idle`, ready to be held again, so that its head said `Ready` over the refusal. It stands still at
    // `Paused(Permission)` now, which is where the way to the system's settings and the way that goes on are offered, and the stage never says ready where listening cannot be done.
    assert_eq!(rig.snap(0).phase, Phase::Paused(Pause::Permission));
}

#[test]
fn a_recognizer_that_cannot_start_says_why_and_leaves_nothing_open() {
    let mut rig = Rig::new(Agent::Claude, Config::default());
    rig.mic.borrow_mut().fail_open = Some("The recognizer is not available for this language".into());
    assert!(rig.turns.key_down(false, false, rig.at(0)).is_none());
    assert_eq!(rig.snap(0).notice, Some(Notice::Failed("The recognizer is not available for this language".into())));
    assert_eq!(rig.snap(0).phase, Phase::Idle);
    assert!(rig.mic.borrow().opened.is_empty());
}

#[test]
fn no_message_is_handed_over_until_the_words_are_final_whatever_the_devices_say() {
    // A recognizer that says everything it can before its final, and then says an empty one.
    let mut rig = Rig::new(Agent::Omp, Config::default());
    rig.turns.key_down(false, false, rig.at(0));
    for (ms, words) in [(100, "a"), (200, "a b"), (300, "a b c")] {
        assert!(rig.hear(ms, Heard::Words(words.into())).is_none());
        assert!(rig.hear(ms, Heard::Level(0.4)).is_none());
    }
    assert!(rig.turns.key_up(rig.at(900)).is_none());
    assert!(rig.hear(950, Heard::Said(String::new())).is_none());
    assert_eq!(rig.snap(950).notice, Some(Notice::HeardNothing));
    assert_eq!(rig.snap(950).phase, Phase::Idle);
}

#[test]
fn what_the_microphone_hears_is_drawn_from_its_levels() {
    let mut rig = Rig::new(Agent::Omp, Config::default());
    rig.turns.key_down(false, false, rig.at(0));
    rig.hear(100, Heard::Level(0.25));
    rig.hear(200, Heard::Level(7.0));
    assert_eq!(rig.snap(300).levels, vec![0.25, 1.0]);
}

#[test]
fn the_message_for_a_stopped_agent_has_no_reply_and_hands_free_goes_on() {
    let mut rig = Rig::new(Agent::Claude, Config { hands_free: true, ..Config::default() });
    rig.turns.listen(rig.at(0));
    rig.hear(500, Heard::Words("do it".into()));
    rig.turns.tick(rig.at(1700));
    rig.turns.tick(rig.at(3700));
    let sent = rig.hear(3800, Heard::Said("Do it.".into())).unwrap();
    rig.turns.submitted(sent.turn, Submitted::Accepted, rig.at(3900));
    for event in [
        Event::User { text: "Do it.".into(), queued: false, files: Vec::new() },
        Event::Started,
        Event::Said { text: "Half of an answer.".into(), fresh: true },
        done(crate::chat::How::Stopped),
    ] {
        rig.turns.thread_event(7, &event, rig.at(4000));
    }
    assert!(spoken(&rig).is_empty());
    assert_eq!(rig.snap(4000).notice, Some(Notice::NoReply(How::Stopped)));
    rig.turns.tick(rig.at(4000));
    assert_eq!(rig.mic.borrow().opened.len(), 2, "it listens again");
}
