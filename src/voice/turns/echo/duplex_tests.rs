//! A processed microphone and the real conversation, with a channel in place of hardware.
use super::super::*;
use crate::speech::{Access, Ear, Heard, Settings, Sink};
use crate::voice::Senses;
use std::cell::RefCell;
use std::time::{Duration, Instant};

thread_local! {
    static CHANNEL: RefCell<Option<Sink>> = const { RefCell::new(None) };
}

struct Processed;

impl Ear for Processed {
    fn voice_processing(&self) -> Option<bool> { Some(true) }
    fn stop(&self) {}
    fn cancel(&self) {}
}

fn listen(settings: &Settings, sink: Sink) -> Result<Box<dyn Ear>, String> {
    assert!(settings.on_device && settings.keep.is_none());
    CHANNEL.set(Some(sink));
    Ok(Box::new(Processed))
}

#[test]
fn processed_playback_hands_one_continuing_phrase_to_the_thread() {
    let now = Instant::now();
    let at = |ms| now + Duration::from_millis(ms);
    let binding = Binding { thread: 9, host: String::new(), agent: Agent::Claude, account: String::new(), generation: 1 };
    let cfg = Config {
        hands_free: true,
        interrupt_by_voice: true,
        proven: barge::BUILT_IN_CALL,
        platform: Platform::Mac,
        ..Config::default()
    };
    let mut m = Machine::new(Call::next(), binding.clone(), cfg, now);
    m.conversation(0, "");
    m.step(Input::Look(Look { binding: Some(binding), facts: Facts::open() }), now);
    m.step(Input::Sound(Sound { route: Route::Speakers, processing: Processing::On, watch: true }), now);
    m.step(Input::Listen, now);
    let capture = m.open_capture().unwrap();
    let request = "Describe geometric curves";
    m.step(Input::Heard { capture, heard: Heard::Words(request.into()) }, at(100));
    m.step(Input::Tick, at(550));
    let mut fx = m.step(Input::Heard { capture, heard: Heard::Said(request.into()) }, at(600));
    fx.extend(m.step(Input::Tick, at(4190)));
    let turn = fx.iter().find_map(|e| match e {
        Effect::Submit { turn, .. } => Some(*turn),
        _ => None,
    }).unwrap();
    m.step(Input::Sent { turn, outcome: Submitted::Accepted }, at(4200));
    m.step(Input::Saw(Seen::Took { turn, queued: false }), at(4300));
    m.step(Input::Tick, at(4500));
    let text = "The line meets the outer ring at two points".to_owned();
    let fx = m.step(Input::Saw(Seen::Replied { turn, text }), at(4600));
    let speech = fx.iter().find_map(|e| match e {
        Effect::Speak { id, .. } => Some(*id),
        _ => None,
    }).unwrap();
    let watch = m.watching().unwrap();
    let reply = m.duplex_reply().unwrap().to_owned();
    let senses = Senses { access: || Access::Ready, ask: |_| unreachable!(), listen: |_, _| unreachable!() };
    let mut mic = SenseMic::new(senses).with_processed(listen);
    mic.watch_reply(watch, "", &reply).unwrap();
    m.require_watch_words(watch);
    let sink = CHANNEL.take().unwrap();
    for _ in 0..5 {
        for level in [0.6, 0.2, 0.4, 0.09] {
            sink.unbounded_send(Heard::Level(level)).unwrap();
        }
        sink.unbounded_send(Heard::Words(reply.clone())).unwrap();
    }
    let levels = mic.poll().into_iter().map(|event| match event {
        MicEvent::Heard(id, Heard::Level(level)) if id == watch => level,
        other => panic!("unexpected watch event {other:?}"),
    }).collect();
    m.step(Input::WatchLevels { capture: watch, levels }, at(5900));
    assert_eq!(m.watching(), Some(watch));

    // A cumulative decoder can replay its own prefix before adding
    // the interruption. The adopted final belongs to the person alone.
    let playback = format!("{reply} {reply}");
    sink.unbounded_send(Heard::Words(playback.clone())).unwrap();
    assert!(mic.poll().is_empty());
    let answer = "Измени масштаб";
    sink.unbounded_send(Heard::Words(format!("{playback} {answer}"))).unwrap();
    let offer = mic.poll();
    assert_eq!(offer, vec![MicEvent::Interruption(watch)]);
    let MicEvent::Interruption(source) = offer[0] else { unreachable!() };
    let fx = m.step(Input::Interruption(source), at(5900));
    assert_eq!(fx.iter().filter(|e| **e == Effect::Silence(speech)).count(), 1);
    let id = m.open_capture().unwrap();
    let preroll = fx.iter().find_map(|e| match e {
        Effect::Adopt { watch: old, id: new, preroll } if *old == watch && *new == id => Some(*preroll),
        _ => None,
    }).unwrap();
    mic.adopt(watch, id, preroll, "", true).unwrap();
    assert!(m.step(Input::Spoke { speech, how: Spoke::Finished }, at(5980)).is_empty());
    let last = format!("{answer} графика");
    sink.unbounded_send(Heard::Said(format!("{playback} {last}"))).unwrap();
    let mut effects = Vec::new();
    for event in mic.poll() {
        let MicEvent::Heard(capture, heard) = event else { panic!("unexpected event {event:?}") };
        effects.extend(m.step(Input::Heard { capture, heard }, at(6100)));
    }
    effects.extend(m.step(Input::Tick, at(7100)));
    effects.extend(m.step(Input::Tick, at(8100)));
    let sent: Vec<_> = effects.iter().filter_map(|e| match e {
        Effect::Submit { text, .. } => Some(text),
        _ => None,
    }).collect();
    assert_eq!(sent, vec![&last]);
    assert!(!effects.iter().any(|e| matches!(e, Effect::Speak { .. })));
    assert!(!mic.busy());
    assert_eq!(m.onsets(), 1);
}
