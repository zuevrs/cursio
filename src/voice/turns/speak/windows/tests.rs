//! The Windows voice, tried on a stand-in for SAPI that makes no sound and touches nothing of the PC that runs the test (`fake::Fake`): it remembers what it was asked, lists the voices that the test gives it,
//! and ends a text only when the test says so. The promises that every voice keeps (`contract_tests`), the order of a reading through it, each way that the system can fail, and the output that the PC
//! plays to changing under the voice (`output_switch`) are tried here with no clock: a test waits for the room's thread to have handled what it was given (`Probe::settle`), and what is checked is what the
//! stand-in saw.
//!
//! What this cannot say is how SAPI itself behaves with a real voice and a real output: that is the one part that is only built here (`sapi`), and the report of the work says so.

mod contract;
mod failures;
mod fake;
#[cfg(feature = "offscreen")]
mod for_a_window;
mod output_switch;
mod reading;
#[path = "../../../../speech/windows/recovery_tests.rs"]
mod recovery;
mod sources;
mod voices;
#[cfg(windows)]
mod windows_only;

/// The Windows voice for the tests of a window that reads aloud with it (`chat_ui::window_tests`).
#[cfg(feature = "offscreen")]
pub(crate) use for_a_window::WindowsStandIn;

use super::{Command, WindowsVoice};
use crate::testkit::slack_for;
use crate::voice::turns::Speaker;
use fake::Fake;
use std::sync::Arc;
use std::sync::mpsc::Sender;
use std::time::Duration;

/// The room's queue, for a test to wait on.
pub(super) struct Probe(Sender<Command>);

impl Probe {
    pub(super) fn of(room: Sender<Command>) -> Probe {
        Probe(room)
    }

    /// Returns when the room has handled everything that was asked of it before this, and has asked the stand-in how its texts ended.
    pub(super) fn settle(&self) {
        let (done, told) = std::sync::mpsc::channel();
        self.0.send(Command::Settle(done)).expect("the room is there");
        told.recv_timeout(slack_for(Duration::from_secs(30))).expect("the room handled what it was asked");
    }
}

/// A voice over the stand-in, whose room is started and whose voices are not yet asked for.
fn voice_over(fake: &Fake) -> (WindowsVoice, Probe) {
    let mut voice = WindowsVoice::new(Arc::new(fake.clone()));
    let probe = voice.probe();
    (voice, probe)
}

/// A voice over the stand-in that has been prepared, so that it knows the voices that are installed.
fn ready_over(fake: &Fake) -> (WindowsVoice, Probe) {
    let (mut voice, probe) = voice_over(fake);
    voice.prepare();
    probe.settle();
    (voice, probe)
}

#[cfg(any(windows, target_os = "macos"))]
#[test]
fn switching_providers_waits_for_purge_and_discards_an_unpolled_end() {
    use crate::voice::turns::{Call, SpeechId, Spoke, speak::service::pc::Pc};
    let mut config = crate::config::VoiceConfig {
        speech_service_enabled: true,
        speech_service_port: 9132,
        speech_service_model: "speech".into(),
        speech_service_voice: "alto".into(),
        ..Default::default()
    };
    let fake = Fake::default();
    fake.lists(fake::usual());
    let (voice, probe) = ready_over(&fake);
    let mut pc = Pc::new(Box::new(voice));
    let old = SpeechId::new(Call::next(), 1);
    let new = SpeechId::new(Call::next(), 1);
    pc.speak(old, "Current findings", "en").unwrap();
    probe.settle();
    assert!(fake.live().is_some());
    fake.hold_the_list();
    pc.hold_for_refresh();
    fake.wait_until_listing();
    pc.call_voice(&config);
    assert!(pc.local_service());
    pc.queue_recording(new, &[14, 53, 26, 19]);
    assert!(pc.poll().is_empty());
    assert!(pc.began().is_empty());
    fake.release();
    probe.settle();
    assert!(pc.poll().is_empty());
    assert_eq!(pc.began()[0].0, new);
    pc.stop(new);
    config.speech_service_enabled = false;
    pc.call_voice(&config);
    assert!(!pc.local_service());
    pc.speak(old, "Recovered output", "en").unwrap();
    probe.settle();
    fake.finish();
    probe.settle();
    pc.speak(new, "New response", "en").unwrap();
    probe.settle();
    assert!(pc.poll().is_empty());
    fake.finish();
    probe.settle();
    assert_eq!(pc.poll(), [(new, Spoke::Finished)]);
}

#[test]
fn first_reply_waits_for_a_newly_installed_language_and_cannot_leak_into_a_retry() {
    use crate::voice::turns::{Call, SpeechId, Spoke};
    let fake = Fake::default();
    fake.lists(fake::only_english());
    let (mut voice, probe) = ready_over(&fake);
    let mut added = fake::usual().pop().unwrap();
    added.id = "new-token".into();
    added.language = "el-GR".into();
    let mut installed = fake::only_english();
    installed.push(added.clone());
    fake.lists(installed);
    fake.hold_the_list();
    voice.prepare();
    fake.wait_until_listing();
    let first = SpeechId::in_reading(Call::next(), 1);
    let queued = voice.speak(first, "Καλό απόγευμα", "en");
    fake.release();
    queued.unwrap();
    probe.settle();
    assert_eq!(fake.voices_said_with(), [Some(added.id)]);
    let through = fake.said_through();
    fake.lists(fake::only_english());
    voice.prepare();
    probe.settle();
    assert!(voice.busy());
    voice.stop(first);
    probe.settle();
    assert!(voice.poll().is_empty());
    let next = SpeechId::in_reading(Call::next(), 1);
    voice.speak(next, "Review the changes", "el").unwrap();
    voice.stop(first);
    probe.settle();
    fake.finish();
    probe.settle();
    assert_eq!(voice.poll(), [(next, Spoke::Finished)]);
    assert_ne!(fake.said_through().last(), through.first());
    assert!(voice.poll().is_empty());
}
