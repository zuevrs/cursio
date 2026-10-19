//! Words of the settings pages that two places say, each kept once: a row and the search's copy of it (`searchable_of`) read the same
//! text from here, so that a mend of a word cannot mend one of them and leave the other. (A test keeps the table and the page equal,
//! and says which row drifted; this file is why the drift is not there to begin with.)

/// The line under the switch of dictation that presses Return after the words: what the press is for. The config says it as "Press
/// Return after the words, which sends them" (`VoiceConfig::send`); the title already says after what, so the line says why.
pub(super) const SENDS_AT_ONCE: &str = "Sends them at once";
