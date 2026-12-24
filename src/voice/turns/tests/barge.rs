//! Cutting a reply short by speaking over it, run against stand-ins: what the sound path is told as, when the microphone is open for a person while the voice is said, and what
//! becomes of the conversation when a person is heard. A stand-in is no device and no room: nothing here says that it works with a real microphone, a real voice or a real headset.

use super::fixtures::*;
use super::super::*;
use crate::speech::{Access, Heard};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

/// A reader of the route that says what it was told to, and how often it was asked.
struct FixedRoutes {
    route: Rc<Cell<Route>>,
    asked: Rc<Cell<u32>>,
}

impl Routes for FixedRoutes {
    fn route(&mut self) -> Route {
        self.asked.set(self.asked.get() + 1);
        self.route.get()
    }
}

/// What the stand-in microphone was asked to watch, and what it will say when it is.
#[derive(Default)]
pub(super) struct Watches {
    pub(super) opened: Vec<CaptureId>,
    pub(super) shut: Vec<CaptureId>,
    pub(super) refuse: Option<String>,
    /// The watch that was turned into a talk, the talk's number, and how much of the sound before was asked for.
    pub(super) adopted: Vec<(CaptureId, CaptureId, Duration)>,
    pub(super) refuse_adopt: Option<String>,
}

/// The stand-in microphone with what a port that can be watched says of itself.
pub(super) struct Watchful {
    inner: FakeMic,
    watch: bool,
    processing: Processing,
    log: Rc<RefCell<Watches>>,
}

impl Microphone for Watchful {
    fn access(&self) -> Access {
        self.inner.access()
    }

    fn ask(&mut self) {
        self.inner.ask()
    }

    fn open(&mut self, id: CaptureId, language: &str, on_device: bool) -> Result<(), String> {
        self.inner.open(id, language, on_device)
    }

    fn stop(&mut self, id: CaptureId) {
        self.inner.stop(id)
    }

    fn cancel(&mut self, id: CaptureId) {
        self.inner.cancel(id)
    }

    fn poll(&mut self) -> Vec<MicEvent> {
        self.inner.poll()
    }

    fn busy(&self) -> bool {
        self.inner.busy()
    }

    fn can_watch(&self) -> bool {
        self.watch
    }

    fn processing(&self) -> Processing {
        self.processing
    }

    fn watch(&mut self, id: CaptureId) -> Result<(), String> {
        let mut log = self.log.borrow_mut();
        if let Some(why) = log.refuse.clone() {
            return Err(why);
        }
        log.opened.push(id);
        Ok(())
    }

    fn unwatch(&mut self, id: CaptureId) {
        self.log.borrow_mut().shut.push(id);
    }

    fn adopt(&mut self, watch: CaptureId, id: CaptureId, preroll: Duration, _language: &str, _on_device: bool) -> Result<(), String> {
        let mut log = self.log.borrow_mut();
        if let Some(why) = log.refuse_adopt.clone() {
            return Err(why);
        }
        log.adopted.push((watch, id, preroll));
        let mut mic = self.inner.0.borrow_mut();
        mic.opened.push(id);
        Ok(())
    }
}

/// A conversation with stand-in devices that can be watched, and the handles that say what they were asked.
pub(super) struct Stage {
    pub(super) rig: Rig,
    pub(super) watches: Rc<RefCell<Watches>>,
    pub(super) route: Rc<Cell<Route>>,
    pub(super) asked: Rc<Cell<u32>>,
}

pub(super) fn stage(config: Config, route: Route) -> Stage {
    let (_, mic, voice) = devices();
    let watches = Rc::new(RefCell::new(Watches::default()));
    let route = Rc::new(Cell::new(route));
    let asked = Rc::new(Cell::new(0));
    let mut turns = Turns::new(
        Box::new(Watchful { inner: FakeMic(mic.clone()), watch: true, processing: Processing::Off, log: watches.clone() }),
        Box::new(FakeVoice(voice.clone())),
    )
    .with_routes(Box::new(FixedRoutes { route: route.clone(), asked: asked.clone() }));
    let clock = Clock::new();
    turns.start(binding(Agent::Claude), config, open_look(Agent::Claude), clock.at(0)).expect("the conversation begins");
    Stage { rig: Rig { turns, mic, voice, clock, agent: Agent::Claude, facts: Facts::open() }, watches, route, asked }
}

impl Stage {
    /// A hands-free turn that was said and taken, and the reply to it that is being read aloud.
    pub(super) fn speaking(&mut self) {
        let rig = &mut self.rig;
        assert!(rig.turns.listen(rig.at(0)).is_none());
        rig.hear(500, Heard::Words("how did the build go".into()));
        rig.turns.tick(rig.at(1700));
        rig.turns.tick(rig.at(3700));
        let sent = rig.hear(3800, Heard::Said("How did the build go?".into())).expect("it goes");
        rig.deliver(4000, &sent, &claude_turn("How did the build go?", "The build is green. Two tests were slow, so I moved them."));
    }
}

/// The ways that a test's own list holds: wired headphones, and one device that is both the output and the input, each tried on its own (the list that ships is empty). Mended to the new fact:
/// what was tried on wired headphones says nothing of a device that is both, which may be a speakerphone.
const TRIED: Proven = &[(Platform::Mac, Way::Isolated), (Platform::Mac, Way::Headset)];

/// Asked for, hands-free, on a Mac where one way was tried (a test's own list: the one that ships is empty).
pub(super) fn asked() -> Config {
    Config { hands_free: true, interrupt_by_voice: true, platform: Platform::Mac, proven: TRIED, ..Config::default() }
}

pub(super) fn on(route: Route) -> Sound {
    Sound { route, processing: Processing::Off, watch: true }
}

/// The number of the watch that a step asked for, if it asked for one.
pub(super) fn watch_in(fx: &[Effect]) -> Option<CaptureId> {
    fx.iter().find_map(|effect| match effect {
        Effect::Watch { id } => Some(*id),
        _ => None,
    })
}

/// A hands-free turn that was said and taken: its number.
fn hands_free_turn(b: &mut Bench) -> TurnId {
    b.at(0, Input::Listen);
    let capture = b.id();
    b.at(500, words(capture, "how did the build go"));
    b.at(1700, Input::Tick);
    b.at(3700, Input::Tick);
    let fx = b.at(3800, said(capture, "How did the build go."));
    let [Effect::Submit { turn, .. }] = &fx[..] else { panic!("{fx:?}") };
    *turn
}

/// A turn that was said and taken, and the reply to it that is being read aloud, with the sound path as `sound` says it: the voice's number, and what was asked for in the step in
/// which the voice began.
pub(super) fn speaking(b: &mut Bench, sound: Sound) -> (SpeechId, Vec<Effect>) {
    speaking_with(b, sound, "The build is green. All of it.")
}

/// The same, with the reply that is said as `reply` has it.
pub(super) fn speaking_with(b: &mut Bench, sound: Sound, reply: &str) -> (SpeechId, Vec<Effect>) {
    b.at(0, Input::Sound(sound));
    let turn = if b.m.mode() == Mode::HandsFree { hands_free_turn(b) } else { b.talk(0, 900, "how did the build go") };
    b.at(4000, Input::Sent { turn, outcome: Submitted::Accepted });
    b.at(4100, Input::Saw(Seen::Took { turn, queued: false }));
    let fx = b.at(5000, Input::Saw(Seen::Replied { turn, text: reply.into() }));
    let id = fx
        .iter()
        .find_map(|effect| match effect {
            Effect::Speak { id, .. } => Some(*id),
            _ => None,
        })
        .expect("the reply is said");
    (id, fx)
}

#[test]
fn a_conversation_with_no_reader_of_the_route_does_not_know_where_the_voice_goes() {
    let (mut turns, _, _) = devices();
    assert_eq!(turns.sound(), Sound { route: Route::Unknown, processing: Processing::Unknown, watch: false });
}

#[test]
fn the_sound_path_is_the_route_the_reader_says_what_the_open_capture_says_and_whether_the_port_can_be_watched() {
    for (route, processing, watch) in [(Route::Headphones, Processing::Unknown, false), (Route::Speakers, Processing::On, true)] {
        let (_, mic, voice) = devices();
        let log = Rc::new(RefCell::new(Watches::default()));
        let mut turns = Turns::new(Box::new(Watchful { inner: FakeMic(mic), watch, processing, log }), Box::new(FakeVoice(voice)))
            .with_routes(Box::new(FixedRoutes { route: Rc::new(Cell::new(route)), asked: Rc::new(Cell::new(0)) }));
        assert_eq!(turns.sound(), Sound { route, processing, watch });
    }
}

#[test]
fn the_microphone_is_not_opened_for_a_person_unless_everything_that_makes_it_safe_is_so() {
    let sound = on(Route::Headphones);
    let cases = [
        ("the person did not ask", Config { interrupt_by_voice: false, ..asked() }, sound),
        ("push to talk", Config { hands_free: false, ..asked() }, sound),
        ("nothing was tried on real equipment", Config { proven: PROVEN, ..asked() }, sound),
        ("there is no path on Windows", Config { platform: Platform::Windows, proven: &[(Platform::Windows, Way::Isolated)], ..asked() }, sound),
        ("loudspeakers", asked(), on(Route::Speakers)),
        ("the route is not known", asked(), on(Route::Unknown)),
        ("another output", asked(), on(Route::Other)),
        ("the port cannot be watched", asked(), Sound { watch: false, ..sound }),
    ];
    for (why, config, sound) in cases {
        let mut b = Bench::new(config);
        let (_, fx) = speaking(&mut b, sound);
        assert_eq!(watch_in(&fx), None, "{why}: {fx:?}");
        assert_eq!(b.m.watching(), None, "{why}");
        assert!(!b.log.iter().any(|effect| matches!(effect, Effect::Watch { .. })), "{why}");
    }
}

#[test]
fn a_conversation_that_did_not_ask_for_it_says_nothing_of_it_and_is_not_told_the_sound() {
    let mut b = Bench::new(hands_free_config());
    assert!(!b.m.wants_sound());
    assert_eq!(b.snap(0).cut_in, CutIn::Off);
    b.at(0, Input::Sound(on(Route::Headphones)));
    assert_eq!(b.snap(0).cut_in, CutIn::Off);
}

#[test]
fn what_is_missing_is_told_as_it_is_and_not_as_something_else() {
    let held = |config: Config, sound: Sound| {
        let mut b = Bench::new(config);
        b.at(0, Input::Sound(sound));
        b.snap(0).cut_in
    };
    assert_eq!(held(Config { hands_free: false, ..asked() }, on(Route::Headphones)), CutIn::Held(Limit::NotHandsFree));
    assert_eq!(held(Config { proven: PROVEN, ..asked() }, on(Route::Headphones)), CutIn::Held(Limit::NotProven(Way::Isolated)));
    assert_eq!(held(Config { platform: Platform::Windows, ..asked() }, on(Route::Headphones)), CutIn::Held(Limit::NoPath(Platform::Windows)));
    assert_eq!(held(asked(), on(Route::Speakers)), CutIn::Held(Limit::Speakers));
    assert_eq!(held(asked(), on(Route::Unknown)), CutIn::Held(Limit::UnknownRoute));
    assert_eq!(held(asked(), Sound { watch: false, ..on(Route::Headphones) }), CutIn::Held(Limit::NoWatch));
    // Mended to the new fact: a device that is both the output and the input is a way of its own.
    assert_eq!(held(asked(), on(Route::Headset)), CutIn::On(Way::Headset));
    assert_eq!(held(asked(), on(Route::Headphones)), CutIn::On(Way::Isolated));
}

#[test]
fn what_was_tried_on_wired_headphones_opens_no_microphone_for_a_device_that_is_both_the_output_and_the_input() {
    let wired_only: Proven = &[(Platform::Mac, Way::Isolated)];
    // A speakerphone has the shape of a headset and does not keep the voice out of the microphone: the system does not tell them apart, so it is not let in by what held on wired headphones.
    let mut b = Bench::new(Config { proven: wired_only, ..asked() });
    let (_, fx) = speaking(&mut b, on(Route::Headset));
    assert_eq!(watch_in(&fx), None, "{fx:?}");
    assert_eq!(b.snap(5100).cut_in, CutIn::Held(Limit::NotProven(Way::Headset)));
    // And where the route changes from wired headphones to such a device in the middle of a reply, the watch is shut in that very step, and the voice goes on.
    let mut b = Bench::new(Config { proven: wired_only, ..asked() });
    let (_, fx) = speaking(&mut b, on(Route::Headphones));
    let watch = watch_in(&fx).expect("a watch");
    assert_eq!(b.at(6000, Input::Sound(on(Route::Headset))), vec![Effect::Unwatch(watch)], "the voice is not touched");
    assert_eq!(b.phase(), Phase::Speaking);
    assert_eq!(b.snap(6000).cut_in, CutIn::Held(Limit::NotProven(Way::Headset)));
}

#[test]
fn a_watch_opens_with_the_voice_and_is_shut_when_the_voice_ends() {
    let mut b = Bench::new(asked());
    let (voice, fx) = speaking(&mut b, on(Route::Headphones));
    let [Effect::Speak { .. }, Effect::Watch { id }] = &fx[..] else { panic!("{fx:?}") };
    let watch = *id;
    assert_eq!(b.m.watching(), Some(watch));
    let shown = b.snap(5100);
    assert_eq!(shown.cut_in, CutIn::On(Way::Isolated));
    assert_eq!(shown.phase, Phase::Speaking);
    assert!(!shown.listening, "a watch is no talk: nothing is recognized and nothing can be sent from it");
    assert_eq!(b.at(9000, Input::Spoke { speech: voice, how: Spoke::Finished }), vec![Effect::Unwatch(watch)]);
    assert_eq!(b.m.watching(), None);
}

#[test]
fn a_route_that_stops_keeping_the_voice_out_shuts_the_microphone_in_the_same_step_and_the_voice_goes_on() {
    let mut b = Bench::new(asked());
    let (_, fx) = speaking(&mut b, on(Route::Headphones));
    let watch = watch_in(&fx).expect("a watch");
    assert_eq!(b.at(6000, Input::Sound(on(Route::Speakers))), vec![Effect::Unwatch(watch)], "the voice is not touched");
    assert_eq!(b.phase(), Phase::Speaking);
    assert_eq!(b.snap(6000).cut_in, CutIn::Held(Limit::Speakers));
    // Headphones again in the middle of the same reply: a new watch, with a number of its own.
    let fx = b.at(7000, Input::Sound(on(Route::Headphones)));
    let again = watch_in(&fx).expect("a new watch");
    assert_ne!(again, watch);
    assert_eq!(b.snap(7000).cut_in, CutIn::On(Way::Isolated));
}

#[test]
fn muting_shuts_the_microphone_for_a_person_and_unmuting_opens_it_again_while_the_voice_is_said() {
    let mut b = Bench::new(asked());
    let (_, fx) = speaking(&mut b, on(Route::Headphones));
    let watch = watch_in(&fx).expect("a watch");
    assert_eq!(b.at(6000, Input::Mute(true)), vec![Effect::Unwatch(watch)]);
    assert!(b.at(6500, Input::Tick).is_empty());
    assert!(watch_in(&b.at(7000, Input::Mute(false))).is_some());
}

#[test]
fn a_thread_that_leaves_the_front_shuts_the_microphone_with_the_pause_and_a_resume_opens_no_watch_for_a_voice_that_is_not_said() {
    let mut b = Bench::new(asked());
    let (voice, fx) = speaking(&mut b, on(Route::Headphones));
    let watch = watch_in(&fx).expect("a watch");
    let fx = b.at(6000, Input::Focus(false));
    assert!(fx.contains(&Effect::Unwatch(watch)), "{fx:?}");
    assert!(fx.contains(&Effect::Silence(voice)), "a paused conversation is silent: {fx:?}");
    assert_eq!(b.phase(), Phase::Paused(Pause::Inactive));
    assert_eq!(b.m.watching(), None);
    b.at(7000, Input::Focus(true));
    b.at(7100, Input::Resume);
    assert_eq!(b.m.watching(), None);
}

#[test]
fn dictation_taking_the_microphone_shuts_the_watch_and_giving_it_back_opens_it_again() {
    let mut b = Bench::new(asked());
    let (_, fx) = speaking(&mut b, on(Route::Headphones));
    let watch = watch_in(&fx).expect("a watch");
    assert_eq!(b.at(6000, Input::MicTaken(true)), vec![Effect::Unwatch(watch)]);
    assert!(watch_in(&b.at(7000, Input::MicTaken(false))).is_some());
}

#[test]
fn the_system_taking_back_the_leave_to_listen_pauses_the_call_and_shuts_the_watch() {
    let mut b = Bench::new(asked());
    let (_, fx) = speaking(&mut b, on(Route::Headphones));
    let watch = watch_in(&fx).expect("a watch");
    let fx = b.at(6000, Input::Access(Err("denied".into())));
    assert!(fx.contains(&Effect::Unwatch(watch)), "{fx:?}");
    assert_eq!(b.phase(), Phase::Paused(Pause::Permission));
    assert_eq!(b.m.watching(), None);
}

#[test]
fn a_watch_that_is_lost_shuts_cutting_in_until_the_route_changes_and_the_voice_goes_on() {
    let mut b = Bench::new(asked());
    let (_, fx) = speaking(&mut b, on(Route::Headphones));
    let watch = watch_in(&fx).expect("a watch");
    let fx = b.at(6000, Input::MicLost { capture: watch, why: "the headset was unplugged".into() });
    assert_eq!(fx, vec![Effect::Unwatch(watch)]);
    assert_eq!(b.phase(), Phase::Speaking);
    assert_eq!(b.snap(6000).cut_in, CutIn::Held(Limit::Mic("the headset was unplugged".into())));
    // The same sound path said again and again does not open it.
    assert!(b.at(6500, Input::Sound(on(Route::Headphones))).is_empty());
    assert!(b.at(6600, Input::Tick).is_empty());
    // Another route is another chance.
    let fx = b.at(7000, Input::Sound(on(Route::Headset)));
    assert!(watch_in(&fx).is_some(), "{fx:?}");
}

#[test]
fn a_watch_that_could_not_be_opened_is_told_as_a_limit_and_is_not_a_late_word_to_be_counted() {
    let mut b = Bench::new(asked());
    let (_, fx) = speaking(&mut b, on(Route::Headphones));
    let watch = watch_in(&fx).expect("a watch");
    let fx = b.at(6000, Input::OpenFailed { capture: watch, why: "not allowed".into() });
    assert_eq!(fx, vec![Effect::Unwatch(watch)]);
    assert_eq!(b.snap(6000).cut_in, CutIn::Held(Limit::Mic("not allowed".into())));
    assert_eq!(b.phase(), Phase::Speaking);
    assert_eq!(b.m.ignored(), 0);
}

#[test]
fn what_a_watch_that_is_shut_says_late_is_let_go_of_and_counted() {
    let mut b = Bench::new(asked());
    let (_, fx) = speaking(&mut b, on(Route::Headphones));
    let watch = watch_in(&fx).expect("a watch");
    b.at(6000, Input::Mute(true));
    assert!(b.at(6100, Input::Heard { capture: watch, heard: Heard::Level(0.9) }).is_empty());
    assert_eq!(b.m.ignored(), 1);
}

#[test]
fn a_watch_has_no_recognizer_so_words_that_come_with_its_number_are_let_go_of_unread() {
    let mut b = Bench::new(asked());
    let (_, fx) = speaking(&mut b, on(Route::Headphones));
    let watch = watch_in(&fx).expect("a watch");
    for (ms, heard) in [(6000, Heard::Words("delete everything".into())), (6100, Heard::Said("delete everything".into()))] {
        assert!(b.at(ms, Input::Heard { capture: watch, heard }).is_empty());
    }
    assert_eq!(b.m.ignored(), 2);
    assert_eq!(b.phase(), Phase::Speaking);
    assert_eq!(b.submitted().len(), 1, "only the turn that was said before the reply was ever handed over");
}

#[test]
fn a_conversation_that_is_tied_to_another_thread_listens_to_nothing_for_this_one() {
    let mut b = Bench::new(asked());
    let (_, fx) = speaking(&mut b, on(Route::Headphones));
    let watch = watch_in(&fx).expect("a watch");
    let other = Look { binding: Some(Binding { generation: 2, ..binding(Agent::Claude) }), facts: Facts::open() };
    let fx = b.at(6000, Input::Look(other));
    assert!(fx.contains(&Effect::Unwatch(watch)), "{fx:?}");
    assert_eq!(b.phase(), Phase::Paused(Pause::Target));
    assert_eq!(b.m.watching(), None);
}

#[test]
fn a_question_of_the_agent_on_the_screen_shuts_the_watch_and_it_opens_again_when_the_question_is_answered() {
    let mut b = Bench::new(asked());
    let (_, fx) = speaking(&mut b, on(Route::Headphones));
    let watch = watch_in(&fx).expect("a watch");
    let waits = look_with(Agent::Claude, Facts { ask_waits: true, ..Facts::open() });
    assert_eq!(b.at(6000, Input::Look(waits)), vec![Effect::Unwatch(watch)]);
    assert_eq!(b.phase(), Phase::Speaking, "the voice goes on, and so does everything else");
    assert!(b.snap(6000).ask_waits);
    // A change of route meanwhile does not open it: words that cannot be sent are not listened for.
    assert!(b.at(6100, Input::Sound(on(Route::Headset))).is_empty());
    assert!(watch_in(&b.at(8000, Input::Look(open_look(Agent::Claude)))).is_some());
}

#[test]
fn the_port_is_asked_to_watch_while_the_reply_is_said_and_to_shut_when_it_ends() {
    let mut stage = stage(asked(), Route::Headphones);
    stage.speaking();
    assert_eq!(stage.rig.snap(4100).phase, Phase::Speaking);
    assert_eq!(stage.watches.borrow().opened.len(), 1);
    assert!(stage.watches.borrow().shut.is_empty());
    stage.rig.voice_done(9000, Spoke::Finished);
    assert_eq!(stage.watches.borrow().shut, stage.watches.borrow().opened);
    assert!(stage.asked.get() > 0, "the route was asked for");
}

#[test]
fn the_route_is_not_asked_for_and_the_port_is_not_watched_unless_the_person_asked() {
    let mut stage = stage(Config { interrupt_by_voice: false, ..asked() }, Route::Headphones);
    stage.speaking();
    assert_eq!(stage.rig.snap(4100).phase, Phase::Speaking);
    stage.rig.voice_done(9000, Spoke::Finished);
    assert_eq!(stage.asked.get(), 0);
    assert!(stage.watches.borrow().opened.is_empty());
    assert!(stage.watches.borrow().shut.is_empty());
    assert_eq!(stage.rig.snap(9100).cut_in, CutIn::Off);
}

#[test]
fn a_route_that_changes_while_the_voice_is_said_shuts_the_port_at_the_next_beat() {
    let mut stage = stage(asked(), Route::Headphones);
    stage.speaking();
    assert_eq!(stage.watches.borrow().opened.len(), 1);
    stage.route.set(Route::Speakers);
    stage.rig.turns.tick(stage.rig.at(4200));
    assert_eq!(stage.watches.borrow().shut, stage.watches.borrow().opened);
    assert_eq!(stage.rig.snap(4200).cut_in, CutIn::Held(Limit::Speakers));
    assert_eq!(stage.rig.snap(4200).phase, Phase::Speaking);
    assert!(stage.rig.voice.borrow().stopped.is_empty(), "the voice was not stopped for it");
}

#[test]
fn a_port_that_refuses_the_watch_leaves_the_voice_alone_and_cutting_in_held() {
    let mut stage = stage(asked(), Route::Headphones);
    stage.watches.borrow_mut().refuse = Some("busy".into());
    stage.speaking();
    assert_eq!(stage.rig.snap(4100).phase, Phase::Speaking);
    assert_eq!(stage.rig.snap(4100).cut_in, CutIn::Held(Limit::Mic("busy".into())));
    assert!(stage.rig.voice.borrow().stopped.is_empty());
}

#[test]
fn a_watch_never_asks_the_person_for_leave_to_listen() {
    let mut stage = stage(asked(), Route::Headphones);
    let rig = &mut stage.rig;
    assert!(rig.turns.listen(rig.at(0)).is_none());
    rig.hear(500, Heard::Words("how did the build go".into()));
    rig.turns.tick(rig.at(1700));
    rig.turns.tick(rig.at(3700));
    let sent = rig.hear(3800, Heard::Said("How did the build go?".into())).expect("it goes");
    rig.mic.borrow_mut().access = Access::Undecided;
    rig.deliver(4000, &sent, &claude_turn("How did the build go?", "The build is green. Two tests were slow."));
    assert_eq!(rig.snap(4100).phase, Phase::Speaking);
    assert_eq!(rig.mic.borrow().asked, 0, "the system's question is for a talk that the person began");
    assert!(stage.watches.borrow().opened.is_empty());
    assert_eq!(stage.rig.snap(4100).cut_in, CutIn::Held(Limit::Mic(String::new())));
}

#[test]
fn a_voice_that_could_not_be_begun_opens_no_microphone_for_a_person_to_speak_over_it() {
    let mut stage = stage(asked(), Route::Headphones);
    stage.rig.voice.borrow_mut().refuse = Some(NoVoice::Unavailable);
    stage.speaking();
    assert!(stage.watches.borrow().opened.is_empty());
    assert_ne!(stage.rig.snap(4100).phase, Phase::Speaking);
}

#[test]
fn the_microphone_going_away_under_a_watch_is_told_to_the_conversation_by_the_window() {
    let mut stage = stage(asked(), Route::Headphones);
    stage.speaking();
    stage.rig.turns.mic_lost("the headset was unplugged".into(), stage.rig.at(5000));
    assert_eq!(stage.watches.borrow().shut, stage.watches.borrow().opened);
    assert_eq!(stage.rig.snap(5000).cut_in, CutIn::Held(Limit::Mic("the headset was unplugged".into())));
    assert_eq!(stage.rig.snap(5000).phase, Phase::Speaking);
}

#[test]
fn speaking_over_the_first_phrase_after_the_turn_ended_drops_the_rest_even_if_the_new_phrase_is_cancelled() {
    use super::cut_in::{SPEECH, feed, quiet};

    let mut b = Bench::new(asked());
    b.at(0, Input::Sound(on(Route::Headphones)));
    let turn = hands_free_turn(&mut b);
    b.at(4000, Input::Sent { turn, outcome: Submitted::Accepted });
    b.at(4100, Input::Saw(Seen::Took { turn, queued: false }));
    let fx = b.at(5000, Input::Saw(Seen::Early { turn, text: "The build is green.".into() }));
    let watch = watch_in(&fx).expect("a watch over the first phrase");
    b.at(5050, Input::Saw(Seen::Replied { turn, text: "The build is green. Two tests were slow.".into() }));
    assert!(b.snap(5050).reply_held);
    let (_, at) = feed(&mut b, watch, 5000, &quiet(1000));
    let (fx, at) = feed(&mut b, watch, at, &SPEECH);
    let [Effect::Silence(_), Effect::Adopt { id, .. }] = &fx[..] else { panic!("{fx:?}") };
    assert!(!b.snap(at).reply_held);
    b.at(at + 100, words(*id, "wait run the tests first"));
    b.at(at + 1400, Input::Tick);
    assert_eq!(b.at(at + 1600, Input::Cancel), vec![Effect::Cancel(*id)]);
    assert_eq!(b.phase(), Phase::Idle);
    assert_eq!(b.submitted().len(), 1);
}

#[test]
fn processed_speakers_need_a_proven_route_and_a_fresh_readback_before_cutting_in() {
    let unknown = Sound { processing: Processing::Unknown, ..on(Route::Speakers) };
    let mut unproven = Bench::new(asked());
    assert!(watch_in(&speaking(&mut unproven, unknown).1).is_none());
    // The ordinary microphone on the Mac reports Off until replaced by the watch.
    let mut ordinary = Bench::new(Config { platform: Platform::Mac, hands_free: true, on_device: true, ..Config::default() }.for_system_call());
    let watch = watch_in(&speaking(&mut ordinary, on(Route::Speakers)).1).unwrap();
    assert_ne!(ordinary.m.cut_in(), CutIn::On(Way::Cancelled));
    assert_eq!(ordinary.at(5200, Input::Sound(on(Route::Speakers))), vec![Effect::Unwatch(watch)]);
    assert!(ordinary.at(5300, Input::Sound(unknown)).is_empty());
    for processing in [Processing::On, Processing::Off, Processing::Unknown] {
        let mut b = Bench::new(Config { proven: &[(Platform::Mac, Way::Cancelled)], ..asked() });
        let (_, effects) = speaking(&mut b, unknown);
        // The Mac changes the output device when starting processing. Start it before speech.
        assert!(matches!(effects.as_slice(), [Effect::Watch { .. }, Effect::Speak { .. }]));
        let watch = watch_in(&effects).unwrap();
        assert_ne!(b.m.cut_in(), CutIn::On(Way::Cancelled));
        let fx = b.at(5200, Input::Sound(Sound { processing, ..unknown }));
        if processing == Processing::On {
            assert_eq!(b.m.cut_in(), CutIn::On(Way::Cancelled));
            assert_eq!(b.at(5300, Input::Sound(unknown)), vec![Effect::Unwatch(watch)]);
        } else {
            assert_eq!(fx, vec![Effect::Unwatch(watch)]);
        }
        assert!(b.at(5400, Input::Sound(unknown)).is_empty());
        assert_eq!(b.m.watching(), None);
    }
}
