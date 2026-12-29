use super::*;
use super::super::barge::{Platform, Processing, Route};
use super::super::ids::Agent;

fn listening(now: Instant) -> Machine {
    let binding = Binding { thread: 7, host: String::new(), agent: Agent::Claude, account: String::new(), generation: 1 };
    let cfg = Config {
        hands_free: true,
        interrupt_by_voice: true,
        proven: super::super::barge::BUILT_IN_CALL,
        platform: Platform::Mac,
        ..Config::default()
    };
    let mut m = Machine::new(Call::next(), binding.clone(), cfg, now);
    m.conversation(0, "");
    m.step(Input::Look(Look { binding: Some(binding), facts: Facts::open() }), now);
    m.step(Input::Sound(Sound { route: Route::Speakers, processing: Processing::On, watch: true }), now);
    m.step(Input::Listen, now);
    assert!(m.open_capture().is_some());
    m
}

fn reply(m: &mut Machine, now: Instant) -> SpeechId {
    let mut fx = Vec::new();
    m.take_floor(now, &mut fx);
    m.say("The build finished this morning".into(), Saying::Announce, now, &mut fx);
    m.sync_watch(now, &mut fx);
    m.talk.as_ref().unwrap().id
}

#[test]
fn two_cuts_use_fresh_captures_and_a_late_finish_cannot_resume_a_paused_call() {
    let mut now = Instant::now();
    let mut m = listening(now);
    for _ in 0..2 {
        let speech = reply(&mut m, now);
        let watch = m.watching().unwrap();
        now += Duration::from_millis(100);
        let fx = m.step(Input::Interruption(watch), now);
        assert!(fx.contains(&Effect::Silence(speech)));
        let id = m.open_capture().unwrap();
        assert_ne!(id, watch);
        assert!(m.step(Input::Spoke { speech, how: Spoke::Cut }, now).is_empty());
        assert_eq!(m.open_capture(), Some(id));
        m.step(Input::Heard { capture: id, heard: Heard::Said(String::new()) }, now);
        now += Duration::from_millis(850);
        m.step(Input::Tick, now);
        m.step(Input::Tick, now);
        assert_eq!(m.phase(), Phase::Listening);
        assert_ne!(m.open_capture(), Some(id));
        assert!(m.step(Input::Heard { capture: id, heard: Heard::Said("other words".into()) }, now).is_empty());
    }
    let speech = reply(&mut m, now);
    m.step(Input::Pause, now);
    m.step(Input::Spoke { speech, how: Spoke::Finished }, now);
    assert!(m.step(Input::Tick, now + Duration::from_secs(3)).is_empty());
    assert!(matches!(m.phase(), Phase::Paused(_)));
}

#[test]
fn a_local_completion_reopens_once_and_its_short_echo_never_submits() {
    let now = Instant::now();
    let mut m = listening(now);
    let id = m.open_capture().unwrap();
    m.step(Input::Heard { capture: id, heard: Heard::Said("Can you hear me?".into()) }, now);
    let at = now + Duration::from_millis(850);
    m.step(Input::Tick, at);
    let speech = m.talk.as_ref().unwrap().id;
    let leaked = m.talk.as_ref().unwrap().text.clone();
    m.step(Input::Spoke { speech, how: Spoke::Finished }, at);
    let next = at + m.cfg.timing.after_cut;
    assert!(m.step(Input::Tick, next).iter().any(|e| matches!(e, Effect::Open { .. })));
    let capture = m.open_capture().unwrap();
    // A partial may look like a different, actionable command.
    m.step(Input::Heard { capture, heard: Heard::Words("Click the button".into()) }, next);
    m.step(Input::Heard { capture, heard: Heard::Said(leaked) }, next);
    let fx = m.step(Input::Tick, next + Duration::from_secs(3));
    assert!(!fx.iter().any(|e| matches!(e, Effect::Submit { .. } | Effect::Speak { .. })));
    assert!(m.sent.is_none());
}

#[test]
fn an_empty_adoption_reopens_once_but_a_regular_mic_fault_stops() {
    let now = Instant::now();
    let mut m = listening(now);
    let speech = reply(&mut m, now);
    let watch = m.watching().unwrap();
    m.step(Input::Interruption(watch), now);
    let capture = m.open_capture().unwrap();
    let heard = Heard::Failed(Trouble::NoSpeech.words().unwrap());
    m.step(Input::Heard { capture, heard }, now);
    let at = now + m.cfg.timing.after_cut;
    m.step(Input::Tick, at);
    let next = m.open_capture().unwrap();
    assert_ne!(capture, next);
    m.step(Input::Heard { capture: next, heard: Heard::Failed("device unavailable".into()) }, at);
    m.step(Input::Spoke { speech, how: Spoke::Finished }, at);
    m.step(Input::Tick, at + Duration::from_secs(3));
    assert!(m.open_capture().is_none());
    assert!(!m.armed);
}

#[test]
fn a_new_binding_invalidates_speech_and_capture_callbacks() {
    let now = Instant::now();
    let mut m = listening(now);
    let speech = reply(&mut m, now);
    let watch = m.watching().unwrap();
    let mut binding = m.binding().clone();
    binding.generation += 1;
    m.step(Input::Look(Look { binding: Some(binding), facts: Facts::open() }), now);
    m.step(Input::Interruption(watch), now);
    m.step(Input::Spoke { speech, how: Spoke::Finished }, now);
    let fx = m.step(Input::Tick, now + Duration::from_secs(3));
    assert!(m.open_capture().is_none() && m.watching().is_none());
    assert!(!fx.iter().any(|e| matches!(e, Effect::Speak { .. } | Effect::Open { .. })));
}

#[test]
fn a_persons_pause_blocks_audio_until_resume_even_after_an_interruption() {
    let now = Instant::now();
    let mut m = listening(now);
    let speech = reply(&mut m, now);
    let watch = m.watching().unwrap();
    m.step(Input::Interruption(watch), now);
    let capture = m.open_capture().unwrap();
    m.step(Input::Heard { capture, heard: Heard::Words("unfinished".into()) }, now);
    m.step(Input::Pause, now);
    for input in [
        Input::Sample { text: "preview".into() },
        Input::Heard { capture, heard: Heard::Said("late".into()) },
        Input::Spoke { speech, how: Spoke::Finished },
        Input::Interruption(watch),
        Input::Tick,
    ] {
        let fx = m.step(input, now + Duration::from_secs(30));
        assert!(fx.is_empty(), "{fx:?}");
        assert_eq!(m.phase(), Phase::Paused(Pause::Person));
        assert!(m.open_capture().is_none());
    }
    let at = now + Duration::from_secs(31);
    m.step(Input::Resume, at);
    m.step(Input::Tick, at);
    let next = m.open_capture().unwrap();
    assert_ne!(next, capture);
    assert!(!m.accepts_audio(capture));
    assert!(m.accepts_audio(next));
}

#[test]
fn one_delayed_poll_adopts_once_and_its_replay_cannot_cut_the_next_assistant() {
    let now = Instant::now();
    let mut m = listening(now);
    let speech = reply(&mut m, now);
    let capture = m.watching().unwrap();
    let mut levels = vec![0.02; 16];
    levels.extend([0.40, 0.55, 0.50, 0.15, 0.45, 0.60, 0.20, 0.50, 0.55, 0.12, 0.45, 0.50]);
    levels.extend([0.02; 3]);
    let at = now + Duration::from_millis(2046);
    let batch = Input::WatchLevels { capture, levels };
    let fx = m.step(batch.clone(), at);
    assert!(fx.contains(&Effect::Silence(speech)));
    let adopted = m.open_capture().unwrap();
    assert!(fx.iter().any(|e| matches!(e, Effect::Adopt { watch, id, preroll }
        if *watch == capture && *id == adopted && *preroll >= Duration::from_millis(990))));
    assert!(m.step(batch.clone(), at).is_empty());
    assert_eq!(m.onsets(), 1);
    let mut binding = m.binding().clone();
    binding.thread += 1;
    m.step(Input::Look(Look { binding: Some(binding), facts: Facts::open() }), at);
    m.step(batch, at);
    m.step(Input::Heard { capture: adopted, heard: Heard::Said("old thread".into()) }, at);
    assert!(m.open_capture().is_none());
    assert_eq!(m.onsets(), 1);
    assert!(m.sent.is_none());
}

#[test]
fn changing_inputs_retires_old_levels_without_rebuilding_speakers_mid_reply() {
    let now = Instant::now();
    let mut m = listening(now);
    let voice = reply(&mut m, now);
    let watch = m.watching().unwrap();
    let route = |route| Input::Sound(Sound { route, processing: Processing::On, watch: true });
    assert_eq!(m.step(route(Route::Headphones), now), vec![Effect::Unwatch(watch)]);
    assert!(m.step(route(Route::Speakers), now).is_empty());
    assert!(m.step(Input::Interruption(watch), now).is_empty());
    assert!(m.step(Input::Tick, now).is_empty());
    assert_eq!(m.talk.as_ref().map(|t| t.id), Some(voice));
    assert!(m.watching().is_none());
    assert_eq!(m.cut_in(), super::super::barge::CutIn::Held(Limit::NoWatch));
    m.step(Input::Spoke { speech: voice, how: Spoke::Finished }, now);
    let next = now + m.cfg.timing.after_speech;
    m.step(Input::Tick, next);
    assert!(m.open_capture().is_some());
    reply(&mut m, next);
    let fresh = m.watching().unwrap();
    assert_ne!(fresh, watch);
    assert_eq!(m.step(Input::MicTaken(true), next), vec![Effect::Unwatch(fresh)]);
    assert!(m.step(Input::MicTaken(false), next).is_empty());
    assert!(m.step(Input::Interruption(fresh), next).is_empty());
    assert_eq!(m.phase(), Phase::Speaking);
}

#[test]
fn a_final_reply_after_playback_uses_the_conversation_window_but_a_partial_can_continue() {
    let now = Instant::now();
    let mut m = listening(now);
    let speech = reply(&mut m, now);
    m.step(Input::Spoke { speech, how: Spoke::Finished }, now);
    let at = now + m.cfg.timing.after_speech;
    m.step(Input::Tick, at);
    let capture = m.open_capture().unwrap();
    let words = "−17";
    m.step(Input::Heard { capture, heard: Heard::Words(words.into()) }, at);
    // A natural final now commits on the grace deadline, without
    // opening a continuation recognizer after that deadline.
    let by = at + m.cfg.timing.grace;
    let quiet = by - Duration::from_millis(1);
    assert!(m.step(Input::Tick, quiet).is_empty());
    assert_eq!(m.phase(), Phase::Listening);
    let fx = m.step(Input::Heard { capture, heard: Heard::Said(words.into()) }, by);
    assert!(fx.iter().any(|e| matches!(e, Effect::Submit { text, .. } if text == words)), "{fx:?}");
    assert!(m.step(Input::Tick, by + m.cfg.timing.grace).is_empty());
}

#[test]
fn a_playback_fragment_cannot_become_the_prefix_of_a_continued_instruction() {
    let now = Instant::now();
    let mut m = listening(now);
    reply(&mut m, now);
    let watch = m.watching().unwrap();
    m.step(Input::Interruption(watch), now);
    let capture = m.open_capture().unwrap();
    let fragment = m.spoken.as_ref().unwrap().text.split_whitespace().skip(1).collect::<Vec<_>>().join(" ");
    let at = now + Duration::from_secs(1);
    let fx = m.step(Input::Heard { capture, heard: Heard::Said(fragment) }, at);
    assert!(!fx.iter().any(|e| matches!(e, Effect::Open { .. })));
    let late = at + m.cfg.timing.echo_window + m.cfg.timing.grace;
    let fx = m.step(Input::Tick, late);
    assert!(!fx.iter().any(|e| matches!(e, Effect::Submit { .. } | Effect::Press { .. })));
    assert!(m.sent.is_none());
    m.step(Input::Tick, late);
    assert_ne!(m.open_capture().unwrap(), capture);
}

#[test]
fn a_retracted_offer_allows_one_new_capture_but_cannot_retry_a_failed_input() {
    let now = Instant::now();
    let mut m = listening(now);
    reply(&mut m, now);
    let watch = m.watching().unwrap();
    m.step(Input::Interruption(watch), now);
    let capture = m.open_capture().unwrap();
    let why = Trouble::NoSpeech.words().unwrap();
    m.step(Input::OpenFailed { capture, why: why.clone() }, now);
    let at = now + m.cfg.timing.after_cut;
    m.step(Input::Tick, at);
    let next = m.open_capture().unwrap();
    assert_ne!(next, capture);
    m.step(Input::OpenFailed { capture: next, why }, at);
    m.step(Input::Tick, at + m.cfg.timing.grace);
    assert!(!m.armed);
    assert!(m.open_capture().is_none());
}

#[test]
fn a_local_partial_needs_measured_quiet_and_a_final_before_delivery() {
    for continues in [true, false] {
        let start = Instant::now();
        let mut m = listening(start);
        let speech = reply(&mut m, start);
        m.step(Input::Spoke { speech, how: Spoke::Finished }, start);
        let at = start + m.cfg.timing.after_speech;
        m.step(Input::Tick, at);
        let capture = m.open_capture().unwrap();
        let frame = Duration::from_millis(60);
        let mut now = at;
        let mut levels = |m: &mut Machine, sound: &[f32]| {
            for &level in sound {
                now += frame;
                m.step(Input::Heard { capture, heard: Heard::Level(level) }, now);
            }
            now
        };
        let burst = [0.21, 0.53, 0.32, 0.17, 0.44];
        let last = levels(&mut m, &burst);
        m.step(Input::Heard { capture, heard: Heard::Words("Δx".into()) }, last);
        // Even a short follow-up gets the full thinking pause.
        let pause = levels(&mut m, &[0.012; 18]);
        assert!(m.step(Input::Tick, pause).is_empty());
        assert_eq!(m.phase(), Phase::Listening);
        let by = if continues { levels(&mut m, &burst) } else { levels(&mut m, &[0.014; 11]) };
        let fx = m.step(Input::Tick, by);
        if continues {
            assert!(fx.is_empty());
            assert_eq!(m.phase(), Phase::Listening);
        } else {
            // Measured quiet already consumed the grace interval.
            // Stop on this beat and wait only for the corrected final.
            assert_eq!(m.phase(), Phase::Finalizing);
            assert_eq!(fx, [Effect::Stop(capture)]);
            assert!(m.sent.is_none());
            let corrected = "Δy";
            let fx = m.step(Input::Heard { capture, heard: Heard::Said(corrected.into()) }, by);
            assert!(fx.iter().any(|e| matches!(e, Effect::Submit { text, .. } if text == corrected)));
        }
    }
}
