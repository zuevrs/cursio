//! What the adapter needs of the system's speech engine, and no more. The adapter (`WindowsVoice`) and its thread (`room`) know nothing of SAPI: they ask an `Engine` for the voices that are
//! installed and for an `Output`, which says one text at a time and tells when each ended. The system's own is `sapi`; the tests have a stand-in that makes no sound and ends what it says only when the
//! test says so.

use super::super::Voice;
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

/// The speech engine of this system.
pub(super) trait Engine: Send + Sync {
    /// The voices that are installed. Called from the thread of the adapter only.
    fn voices(&self) -> Result<Vec<Voice>, Fault>;

    /// An output to say texts through: made, used and let go of by the one thread that asked for it.
    fn open(&self) -> Result<Box<dyn Output>, Fault>;
}

/// The one voice of an engine, saying to the PC's own output.
pub(super) trait Output {
    /// Begins to say `text` as it is, with the voice of that id (none: the engine's own), and returns at once. What is being said is ended by it. A text that looks like markup is words.
    fn say(&mut self, voice: Option<&str>, text: &str) -> Result<Stream, Fault>;

    /// Silences what is being said and what is queued.
    fn silence(&mut self);

    /// How the texts ended since this was last asked, oldest first. The engine may tell of a text that was silenced or replaced: the one who asks takes that for nothing.
    fn ended(&mut self) -> Vec<(Stream, Ended)>;
}
