//! Exercise the handover at the recognizer channel, without a device.
use super::*;
use crate::speech::Sink;
use super::super::ids::Call;
use super::super::onset::{Onset, Sight, Tuning};
use std::cell::{Cell, RefCell};
use std::rc::Rc;

struct Input(Rc<Cell<Option<bool>>>);

impl Ear for Input {
    fn voice_processing(&self) -> Option<bool> { self.0.get() }
    fn stop(&self) {}
    fn cancel(&self) {}
}

thread_local! {
    static CHANNEL: RefCell<Option<Sink>> = const { RefCell::new(None) };
    static PROCESSING: Rc<Cell<Option<bool>>> = Rc::new(Cell::new(Some(true)));
}

fn listen(settings: &Settings, sink: Sink) -> Result<Box<dyn Ear>, String> {
    assert!(settings.on_device && settings.keep.is_none());
    CHANNEL.set(Some(sink));
    Ok(Box::new(Input(PROCESSING.with(Rc::clone))))
}

fn mic() -> SenseMic {
    let senses = Senses { access: || Access::Ready, ask: |_| unreachable!(), listen: |_, _| unreachable!() };
    SenseMic::new(senses).with_processed(listen)
}

fn channel() -> Sink {
    CHANNEL.with(|channel| channel.borrow().clone().unwrap())
}

#[cfg(test)]
#[test]
fn twenty_bilingual_replies_offer_no_echo_to_the_driver() {
    let mut mic = mic();
    let call = Call::next();
    for turn in 1..=20 {
        let watch = CaptureId::new(call, turn);
        let reply = ["Окно открыто", "The tests have finished", "Задача выполнена"][turn as usize % 3];
        mic.watch_reply(watch, "", reply).unwrap();
        channel().unbounded_send(Heard::Words(reply.into())).unwrap();
        assert!(mic.poll().is_empty());
        mic.unwatch(watch);
        assert!(channel().unbounded_send(Heard::Said(reply.into())).is_err());
    }
}

#[test]
fn processed_playback_and_short_answers_share_a_signal_but_only_the_answer_cuts_in() {
    let mut mic = mic();
    let mut now = Instant::now();
    for (turn, spacing) in [43, 79, 57, 91].into_iter().enumerate() {
        let call = Call::next();
        let watch = CaptureId::new(call, 1);
        let talk = CaptureId::new(call, 2);
        let mut onset = Onset::new(Tuning::default(), now);
        let mut ordinary = Onset::new(Tuning::default(), now);
        let mut detected = false;
        let reply = format!("{} {} {}", turn * 13, turn * 19, turn * 23);
        mic.watch_reply(watch, "", &reply).unwrap();
        onset.require_words();
        let sink = channel();
        let step = Duration::from_millis(spacing);
        let mut levels = vec![0.012; 22];
        levels.extend((0..19).map(|i| 0.18 + ((i * 17 + turn) % 13) as f32 * 0.041));
        for packet in levels.chunks(turn + 1) {
            now += step * packet.len() as u32;
            for &level in packet {
                sink.unbounded_send(Heard::Level(level)).unwrap();
            }
            sink.unbounded_send(Heard::Words(reply.clone())).unwrap();
            let batch: Vec<_> = mic.poll().into_iter().map(|event| match event {
                MicEvent::Heard(id, Heard::Level(level)) if id == watch => level,
                other => panic!("unexpected watch event {other:?}"),
            }).collect();
            assert_eq!(batch, packet);
            detected |= matches!(ordinary.batch(&batch, now), Sight::Person { .. });
            assert_eq!(onset.batch(&batch, now), Sight::Nothing);
            assert!(!onset.starved(now));
        }
        assert!(detected);
        let answer = (turn + 81).to_string();
        sink.unbounded_send(Heard::Words(answer.clone())).unwrap();
        assert_eq!(mic.poll(), vec![MicEvent::Interruption(watch)]);
        assert!(mic.poll().is_empty());
        mic.adopt(watch, talk, Duration::ZERO, "", true).unwrap();
        sink.unbounded_send(Heard::Said(answer.clone())).unwrap();
        assert_eq!(mic.poll(), vec![
            MicEvent::Heard(talk, Heard::Words(answer.clone())),
            MicEvent::Heard(talk, Heard::Said(answer)),
        ]);
        assert!(!mic.busy());
        assert!(sink.unbounded_send(Heard::Level(0.7)).is_err());
    }
}

#[test]
fn a_revised_partial_and_loss_of_processing_revoke_the_offer() {
    let mut mic = mic();
    let call = Call::next();
    for (n, processing) in [Some(true), None, Some(false)].into_iter().enumerate() {
        PROCESSING.with(|state| state.set(Some(true)));
        let watch = CaptureId::new(call, n as u32 * 2 + 1);
        let talk = CaptureId::new(call, watch.number() + 1);
        let reply = "481 29 731";
        mic.watch_reply(watch, "", reply).unwrap();
        let sink = channel();
        sink.unbounded_send(Heard::Words("835".into())).unwrap();
        assert_eq!(mic.poll(), vec![MicEvent::Interruption(watch)]);
        PROCESSING.with(|state| state.set(processing));
        let correction = if processing == Some(true) { reply } else { "724" };
        sink.unbounded_send(Heard::Words(correction.into())).unwrap();
        assert!(!mic.poll().iter().any(|e| matches!(e, MicEvent::Interruption(_))));
        assert!(mic.adopt(watch, talk, Duration::ZERO, "", true).is_err());
        assert!(!mic.busy());
        assert!(mic.poll().is_empty());
    }
    PROCESSING.with(|state| state.set(Some(true)));
}

#[test]
fn an_unverified_input_releases_the_watch_and_a_new_call_can_start() {
    let mut mic = mic();
    let watch = CaptureId::new(Call::next(), 1);
    PROCESSING.with(|state| state.set(Some(false)));
    assert!(mic.watch_reply(watch, "", "644 137").is_err());
    let old = channel();
    assert!(!mic.busy());
    PROCESSING.with(|state| state.set(Some(true)));
    let next = CaptureId::new(Call::next(), 1);
    mic.watch_reply(next, "", "917 260").unwrap();
    assert!(old.unbounded_send(Heard::Said("41".into())).is_err());
    mic.unwatch(watch);
    let sink = channel();
    sink.unbounded_send(Heard::Level(0.52)).unwrap();
    sink.unbounded_send(Heard::Words("53".into())).unwrap();
    sink.unbounded_send(Heard::Failed(String::new())).unwrap();
    assert_eq!(mic.poll(), vec![MicEvent::Heard(next, Heard::Failed(String::new()))]);
    assert!(mic.poll().is_empty());
    assert!(!mic.busy());
}

#[test]
fn a_final_arriving_between_poll_and_adopt_supersedes_the_partial() {
    let mut mic = mic();
    for (final_words, echo) in [("712", true), ("329", false)] {
        let call = Call::next();
        let watch = CaptureId::new(call, 1);
        let talk = CaptureId::new(call, 2);
        let reply = "712 389";
        mic.watch_reply(watch, "", reply).unwrap();
        let sink = channel();
        sink.unbounded_send(Heard::Words("32".into())).unwrap();
        assert_eq!(mic.poll(), vec![MicEvent::Interruption(watch)]);
        sink.unbounded_send(Heard::Level(0.23)).unwrap();
        sink.unbounded_send(Heard::Said(final_words.into())).unwrap();
        let result = mic.adopt(watch, talk, Duration::ZERO, "", true);
        if echo {
            assert!(result.is_err());
            assert!(mic.poll().is_empty());
        } else {
            result.unwrap();
            assert_eq!(mic.poll(), vec![
                MicEvent::Heard(talk, Heard::Level(0.23)),
                MicEvent::Heard(talk, Heard::Said(final_words.into())),
            ]);
        }
        assert!(!mic.busy());
    }
}

#[cfg(test)]
#[test]
fn withdrawal_during_handover_is_quiet_only_on_a_verified_watch() {
    let mut mic = mic();
    for processing in [Some(true), None, Some(false)] {
        let call = Call::next();
        let watch = CaptureId::new(call, 1);
        let talk = CaptureId::new(call, 2);
        PROCESSING.with(|state| state.set(Some(true)));
        let reply = "Плотность воздуха";
        mic.watch_reply(watch, "", reply).unwrap();
        let sink = channel();
        sink.unbounded_send(Heard::Words("Влажность".into())).unwrap();
        assert_eq!(mic.poll(), vec![MicEvent::Interruption(watch)]);
        sink.unbounded_send(Heard::Said(reply.into())).unwrap();
        PROCESSING.with(|state| state.set(processing));
        let why = mic.adopt(watch, talk, Duration::ZERO, "", true).unwrap_err();
        assert_eq!(crate::speech::Trouble::told(&why) == crate::speech::Trouble::NoSpeech, processing == Some(true));
        assert!(mic.poll().is_empty());
        assert!(!mic.busy());
    }
    PROCESSING.with(|state| state.set(Some(true)));
}

#[cfg(test)]
#[test]
fn a_route_change_retires_the_duplex_receiver_before_any_handover() {
    use crate::voice::turns::route::Selection;
    thread_local! {
        static SOURCE: Cell<u32> = const { Cell::new(0) };
    }
    let mut input = Selection::new(|| Some(("array".into(), Some(SOURCE.get()))));
    let mut mic = mic();
    let call = Call::next();
    let watch = CaptureId::new(call, 1);
    let talk = CaptureId::new(call, 2);
    input.select();
    mic.watch_reply(watch, "", "Reply in progress").unwrap();
    let previous = channel();
    previous.unbounded_send(Heard::Level(0.7)).unwrap();
    previous.unbounded_send(Heard::Words("Independent request".into())).unwrap();
    SOURCE.set(9);
    assert!(matches!(poll_selected(&mut input, &mut mic, Some(watch)).as_slice(), [MicEvent::Lost(id, _)] if *id == watch));
    assert!(!mic.busy());
    assert!(mic.adopt(watch, talk, Duration::from_millis(180), "", true).is_err());
    input.select();
    let next = CaptureId::new(Call::next(), 1);
    mic.open_processed(next, "", true).unwrap();
    assert!(previous.unbounded_send(Heard::Said("late".into())).is_err());
    let fresh = Heard::Said("Updated request".into());
    channel().unbounded_send(fresh.clone()).unwrap();
    assert_eq!(poll_selected(&mut input, &mut mic, Some(next)), [MicEvent::Heard(next, fresh)]);
    assert!(!mic.busy());
}

#[test]
fn a_dead_stream_invalidates_a_queued_final_even_when_the_default_has_returned() {
    struct Disconnected;
    impl Ear for Disconnected {
        fn stop(&self) {}
        fn cancel(&self) {}
        fn lost(&self) -> Option<String> { Some(gone()) }
    }

    let mut mic = mic().with_processed(|_, sink| {
        sink.unbounded_send(Heard::Words("partial".into())).unwrap();
        sink.unbounded_send(Heard::Said("complete".into())).unwrap();
        Ok(Box::new(Disconnected))
    });
    let capture = CaptureId::new(Call::next(), 1);
    mic.open_processed(capture, "", true).unwrap();
    assert_eq!(mic.poll(), [MicEvent::Lost(capture, gone())]);
    assert!(!mic.busy());
    assert!(mic.poll().is_empty());
}
