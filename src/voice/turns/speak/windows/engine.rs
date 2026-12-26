//! What the adapter needs of the system's speech engine, and no more. The adapter (`WindowsVoice`) and its thread (`room`) know nothing of SAPI: they ask an `Engine` for the voices that are
//! installed and for an `Output`, which says one text at a time and tells when each ended. The system's own is `sapi`; the tests have a stand-in that makes no sound and ends what it says only when the
//! test says so.

use super::super::{Pace, Voice};
use crate::voice::turns::NoVoice;

/// The number that the engine gives each text it is asked to say, which its words about the text come back under.
pub(super) type Stream = u32;

/// Why the engine cannot say what it was asked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Fault {
    /// There is no engine, no voice to ask for or nowhere to play to: this PC cannot say it.
    Unavailable,
    /// The engine failed, in its own words.
    Failed(String),
}

impl From<Fault> for NoVoice {
    fn from(fault: Fault) -> NoVoice {
        match fault {
            Fault::Unavailable => NoVoice::Unavailable,
            Fault::Failed(why) => NoVoice::Failed(why),
        }
    }
}

/// How a text that the engine was saying came to an end.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Ended {
    Finished,
    Failed(Fault),
}

/// Where the PC plays to, as far as Windows can say: the output that it treats as its own, which is the one that an `Output` plays to when it is not told another.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Endpoint {
    /// The output that Windows names, by the id of its endpoint: the same output has the same id for as long as it is there, and another has another.
    At(String),
    /// Windows has no output to play to.
    Nowhere,
    /// Windows could not be asked.
    Unknown,
}

impl Endpoint {
    /// Whether an output that was made when the PC played to `self` plays somewhere else than the PC does now, at `now`: it is another output, or there is none. A question that Windows did not
    /// answer, then or now, is no move: nothing that is being said is cut for what is not known.
    pub(super) fn moved_to(&self, now: &Endpoint) -> bool {
        match (self, now) {
            (Endpoint::Unknown, _) | (_, Endpoint::Unknown) => false,
            (Endpoint::At(was), Endpoint::At(is)) => was != is,
            (Endpoint::Nowhere, Endpoint::Nowhere) => false,
            (Endpoint::At(_), Endpoint::Nowhere) | (Endpoint::Nowhere, Endpoint::At(_)) => true,
        }
    }
}

/// How many steps of the engine's rate (SAPI's go from -10 to 10) a pace is from the PC's own: a step either way, as the Mac's is, so that a person who chose a pace hears it and a person who
/// chose nothing hears what Windows gives.
const STEP: i32 = 2;

/// The rate that a pace is, where `own` is the one that the PC itself uses.
pub(super) fn rate_of(own: i32, pace: Pace) -> i32 {
    let wanted = match pace {
        Pace::Slow => own - STEP,
        Pace::Normal => own,
        Pace::Fast => own + STEP,
    };
    wanted.clamp(-10, 10)
}

/// The speech engine of this system.
pub(super) trait Engine: Send + Sync {
    /// The voices that are installed. Called from the thread of the adapter only.
    fn voices(&self) -> Result<Vec<Voice>, Fault>;

    /// An output to say texts through: made, used and let go of by the one thread that asked for it.
    fn open(&self) -> Result<Box<dyn Output>, Fault>;
}

/// The one voice of an engine, saying to the PC's own output.
pub(super) trait Output {
    /// How fast the texts that are said from now on are read: the engine's own pace for `Pace::Normal`, a step either way for the others. It is asked before each text and changes nothing
    /// that is being said. An engine that cannot say a pace keeps its own.
    fn pace(&mut self, _pace: Pace) {}

    /// Begins to say `text` as it is, with the voice of that id (none: the engine's own), and returns at once. What is being said is ended by it. A text that looks like markup is words.
    fn say(&mut self, voice: Option<&str>, text: &str, wanted: &dyn Fn() -> bool) -> Result<Stream, Fault>;

    /// Silences what is being said and what is queued.
    fn silence(&mut self);

    /// How the texts ended since this was last asked, oldest first. The engine may tell of a text that was silenced or replaced: the one who asks takes that for nothing.
    fn ended(&mut self) -> Vec<(Stream, Ended)>;

    /// Whether the PC plays somewhere else now than where this output was made to play: another output became the one that Windows uses (a headset was plugged in, the headphones were pulled out) or there is
    /// none any more. It is asked of the engine each time, never remembered, and an output that has moved is not trusted again: what it is saying is silenced, it is let go of, and the next text is said through
    /// a new one. An output that cannot tell says no.
    fn moved(&mut self) -> bool {
        false
    }
}
