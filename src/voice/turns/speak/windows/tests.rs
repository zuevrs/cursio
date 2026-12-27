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
