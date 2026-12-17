//! The PC as the Dictation page asks it, over a PC of stand-ins: what the page reads of the microphone and of the languages, in the words of a PC, and what the test opens. No microphone is opened,
//! no recognizer of the system is made, and nothing reads or changes the settings of the PC that runs them.

use super::*;
use crate::speech::windows::tests::fake::{Fake, tag, wait_until};
use crate::speech::windows::{Event, Mic, Recognizer, Trouble};
use futures::channel::mpsc::{UnboundedReceiver, unbounded};
use std::sync::atomic::Ordering;

fn pc_over(fake: &Arc<Fake>) -> Pc {
    Pc::with(fake.clone())
}

/// The words that a place that cannot hear says, which a page shows in the ink of a failure.
fn why_not(path: Path) -> String {
    match path {
        Path::Unavailable(why) => why,
        other => panic!("nothing can hear them here, and the page says why: {other:?}"),
    }
}

fn told(heard: &mut UnboundedReceiver<Heard>) -> Vec<Heard> {
    let mut all = Vec::new();
    while let Ok(one) = heard.try_recv() {
        all.push(one);
    }
    all
}

#[test]
fn the_microphone_is_what_the_privacy_settings_of_windows_say_and_nobody_is_asked() {
    let fake = Fake::english();
    let mut pc = pc_over(&fake);
    assert_eq!(pc.microphone(), Access::Ready);
    assert_eq!(pc.voice(), Standing::GIVEN);
    *fake.refusal.lock().unwrap() = Some(Trouble::Denied);
    assert_eq!(pc.microphone(), Access::Refused(Trouble::Denied.say()), "in the words that say how to mend it");
    assert_eq!(pc.voice().microphone, Grant::Refused);
    assert_eq!(pc.voice().speech, Grant::Given, "no switch of Windows is a program's to ask for speech");
    assert!(pc.voice().can_ask, "the page has a way to the settings where it is refused");
    let (sink, mut answer) = unbounded();
    pc.ask_voice(sink);
    assert_eq!(told(&mut answer), vec![Heard::Access(Err(Trouble::Denied.say()))], "there is no question to put: the answer is what the settings say");
    assert_eq!(fake.reads.load(Ordering::SeqCst), 0, "the PC is not listed to read the settings of the microphone");
    assert_eq!(pc.input_name(), None, "the input that is listened to is not claimed");
    assert!(pc.banners().is_none());
}

#[test]
fn the_words_of_a_language_that_this_pc_has_are_heard_on_this_pc() {
    let fake = Fake::english();
    let pc = pc_over(&fake);
    assert_eq!(pc.path("en-US", true), Path::OnThisPc);
    assert_eq!(pc.path("", true), Path::OnThisPc, "Windows' own language is English here");
    assert_eq!(pc.path("en-US", false), Path::OnThisPc, "on this PC first, whatever else is allowed");
    assert_eq!(fake.reads.load(Ordering::SeqCst), 1, "the three looks of one moment are one list of what this PC can recognize");
    assert!(fake.opened().is_empty(), "nothing is opened to tell where words would be heard");
}

#[test]
fn russian_on_an_english_pc_is_missing_and_what_to_do_is_told_in_the_words_of_the_pc() {
    let fake = Fake::english();
    let pc = pc_over(&fake);
    // Staying on this PC was asked for, and Windows lists Russian only online: it is the setting that stands in the way, and the page says which.
    let stays = why_not(pc.path("ru-RU", true));
    assert!(stays.contains(&Missing::OnThisPc { language: tag("ru-RU"), online_could: true }.say()), "{stays}");
    assert!(stays.contains("turn off On this PC in Settings, Dictation"), "the way to the one setting that would let it be heard: {stays}");
    // Not staying: what is missing is the yes, which a test is not given, and nothing is heard online.
    let asks = why_not(pc.path("ru-RU", false));
    assert!(asks.contains(&Missing::Consent { language: tag("ru-RU") }.say()), "{asks}");
    assert!(asks.contains("A call with an agent asks for your yes first"), "{asks}");
    assert!(fake.opened().is_empty());
}

#[test]
fn a_language_that_nothing_on_this_pc_or_online_has_says_to_add_it_to_windows() {
    let fake = Fake::english();
    let pc = pc_over(&fake);
    let said = why_not(pc.path("de-DE", true));
    assert!(said.contains("de-DE") && said.contains("Settings, Time & language, Language & region"), "{said}");
    let said = why_not(pc.path("de-DE", false));
    assert!(said.contains("de-DE"), "{said}");
}

#[test]
fn a_pc_with_no_microphone_or_with_the_microphone_refused_says_so_before_any_language_is_looked_at() {
    for (mic, trouble) in [(Mic::NoDevice, Trouble::NoDevice), (Mic::Denied, Trouble::Denied)] {
        let fake = Fake::english();
        fake.facts.lock().unwrap().microphone = mic;
        let pc = pc_over(&fake);
        let said = why_not(pc.path("en-US", true));
        assert!(said.contains(&trouble.say()), "{said}");
    }
}

/// A PC that is slow to list what it can recognize.
struct Slow {
    inner: Arc<Fake>,
    takes: Duration,
}

impl Provider for Slow {
    fn refusal(&self) -> Option<Trouble> {
        self.inner.refusal()
    }

    fn facts(&self) -> Facts {
        std::thread::sleep(self.takes);
        self.inner.facts()
    }

    fn open(&self, capture: u64, way: &Way) -> Result<Box<dyn Recognizer>, Trouble> {
        self.inner.open(capture, way)
    }
}

#[test]
fn a_list_that_windows_is_slow_to_give_is_not_waited_for_and_is_kept_for_the_next_look() {
    let slow = Slow { inner: Fake::english(), takes: Duration::from_millis(250) };
    let pc = Pc::with(Arc::new(slow)).patient_for(Duration::from_millis(20));
    let first = why_not(pc.path("en-US", true));
    assert!(first.contains("not finished listing"), "the page says that it is still looking, and claims nothing of a language: {first}");
    wait_until("what Windows listed is kept", || pc.listed.lock().unwrap().is_some());
    assert_eq!(pc.path("en-US", true), Path::OnThisPc, "the next look has it");
}

#[test]
fn a_test_listens_through_the_port_of_a_conversation_and_says_what_it_hears_to_the_page() {
    let fake = Fake::english();
    let mut pc = pc_over(&fake);
    let (sink, mut heard) = unbounded();
    let ear = pc.listen(&Settings { language: "en-US".into(), on_device: true, keep: None }, sink).expect("the microphone is opened by a thread of its own");
    assert!(speech::listening() >= 1, "while it is open the program counts it, so that no conversation opens a second");
    assert!(pc.mic_busy());
    wait_until("the recognizer is open", || fake.opened().len() == 1);
    assert!(matches!(&fake.opened()[0].1, Way::OnThisPc { .. }), "on this PC");
    fake.tell(Event::Listening);
    fake.phrase("run the tests", 1);
    let mut all = Vec::new();
    // What the capture says comes to the page by the relay of the PC (`hand_on`), as a test of the window gives it.
    wait_until("the words come to the page", || {
        hand_on(&pc.relay);
        all.extend(told(&mut heard));
        all.contains(&Heard::Words("run the tests".into()))
    });
    fake.when_finished(vec![Event::Ended]);
    ear.stop();
    wait_until("the last word comes", || {
        hand_on(&pc.relay);
        all.extend(told(&mut heard));
        all.iter().any(|one| matches!(one, Heard::Said(_)))
    });
    assert_eq!(all.last(), Some(&Heard::Said("run the tests".into())));
    drop(ear);
    wait_until("the recognizer is dropped", || fake.released() == 1);
}

#[test]
fn a_test_that_is_started_for_a_language_that_cannot_be_heard_is_refused_in_the_words_of_the_page_and_opens_nothing() {
    let fake = Fake::english();
    let mut pc = pc_over(&fake);
    let (sink, mut heard) = unbounded();
    let _ear = pc.listen(&Settings { language: "ru-RU".into(), on_device: true, keep: None }, sink).expect("the thread begins");
    let mut all = Vec::new();
    wait_until("the refusal comes", || {
        hand_on(&pc.relay);
        all.extend(told(&mut heard));
        !all.is_empty()
    });
    assert_eq!(all, vec![Heard::Failed(Missing::OnThisPc { language: tag("ru-RU"), online_could: true }.say())]);
    assert!(fake.opened().is_empty(), "no microphone was opened for it");
}

#[test]
fn a_microphone_that_a_conversation_holds_is_busy_for_the_test() {
    let fake = Fake::english();
    let pc = pc_over(&fake);
    let hold = speech::hold_microphone();
    assert!(pc.mic_busy(), "the test opens no second microphone beside a conversation's");
    drop(hold);
}
