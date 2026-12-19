//! What a test of a window needs of the Windows voice over the stand-in: the voice, to be put in the place of the system's, and the test's hold on the engine that it speaks through. A test of a window is not told how the room
//! works, only that what it asked has been handled by the time it looks (`settle`), so every question here is asked after that.

use super::super::engine::Fault;
use super::fake::{Fake, only_english};
use super::{Probe, voice_over};
use crate::voice::turns::Speaker;

/// The test's hold on the stand-in for SAPI that the Windows voice of a window speaks through.
pub(crate) struct WindowsStandIn {
    fake: Fake,
    probe: Probe,
}

impl WindowsStandIn {
    /// The Windows voice of a PC with English of two places and Russian, over a stand-in that says nothing aloud, and the hold on that stand-in.
    pub(crate) fn new() -> (Box<dyn Speaker>, WindowsStandIn) {
        let fake = Fake::default();
        let (voice, probe) = voice_over(&fake);
        (Box::new(voice), WindowsStandIn { fake, probe })
    }

    /// The PC has no voice but the English ones.
    pub(crate) fn has_only_english(&self) {
        self.fake.lists(only_english());
    }

    /// The PC has no output to speak to.
    pub(crate) fn has_no_output(&self) {
        self.fake.cannot_open(Fault::Unavailable);
    }

    /// Windows plays to the output named `place` from now on: the one that the voice was made for is not where the PC plays any more.
    pub(crate) fn plays_to(&self, place: &str) {
        self.fake.plays_to(place);
    }

    /// The room's thread is held where it lists the voices, before the conversation begins: nothing that the window asks of it after that is done, a silence least of all, until `lets_go`. Nothing
    /// that waits for the room (`settle` and what asks it) is to be asked while it is held.
    pub(crate) fn holds_the_room(&self) {
        self.fake.hold_the_list();
    }

    /// The room goes on.
    pub(crate) fn lets_go(&self) {
        self.fake.release();
    }

    /// The text that is being said ends because the engine failed, with `why`.
    pub(crate) fn fails(&self, why: &str) {
        self.settle();
        self.fake.fail(Fault::Failed(why.to_string()));
        self.settle();
    }

    /// Returns when the room has handled all that the window asked of it.
    pub(crate) fn settle(&self) {
        self.probe.settle();
    }

    /// The text that is being said comes to its end, and the room has seen it.
    pub(crate) fn finish(&self) {
        self.settle();
        self.fake.finish();
        self.settle();
    }

    /// The texts that the engine was given, in order.
    pub(crate) fn said(&self) -> Vec<String> {
        self.settle();
        self.fake.said()
    }

    /// The voice that each of them was given with.
    pub(crate) fn voices_said_with(&self) -> Vec<Option<String>> {
        self.settle();
        self.fake.voices_said_with()
    }

    /// The output that each of them was said through, as the outputs were made (from 1).
    pub(crate) fn said_through(&self) -> Vec<usize> {
        self.settle();
        self.fake.said_through()
    }

    /// How many times the engine was told to be silent.
    pub(crate) fn silences(&self) -> usize {
        self.settle();
        self.fake.silences()
    }

    /// How many times an output was opened.
    pub(crate) fn opens(&self) -> usize {
        self.settle();
        self.fake.opens()
    }

    /// Whether the engine is saying something now.
    pub(crate) fn is_saying(&self) -> bool {
        self.settle();
        self.fake.live().is_some()
    }

    /// Whether the engine was asked nothing at all: not for its voices, not for an output, not for a text.
    pub(crate) fn was_asked_nothing(&self) -> bool {
        self.settle();
        self.fake.calls().is_empty()
    }
}
