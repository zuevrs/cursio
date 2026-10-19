//! Words of the settings pages that two places say, each kept once: a row and the search's copy of it (`searchable_of`) read the same
//! text from here, so that a mend of a word cannot mend one of them and leave the other. (A test keeps the table and the page equal,
//! and says which row drifted; this file is why the drift is not there to begin with.)

/// The line under the switch of dictation that presses Return after the words: what the press is for. The config says it as "Press
/// Return after the words, which sends them" (`VoiceConfig::send`); the title already says after what, so the line says why.
pub(super) const SENDS_AT_ONCE: &str = "Sends them at once";

/// The line under the switch for the tools of threads (`mcp_setup::TOOLS_FOR_THREADS`).
pub(super) const TOOLS_FOR_THREADS_ABOUT: &str = "New threads get them; one that is running keeps what it began with";

/// The words that find that switch without its name. "Cockpit" is what the Welcome still calls it ("Cockpit tools"), so a person who
/// read the Welcome and looks for the word in the settings finds the switch.
pub(super) const TOOLS_FOR_THREADS_WORDS: &str = "mcp tools thread threads chat chats acp give agents panes browser screen cockpit";

/// The words over the card that lists the agents and what each has of Cursio's tools: drawn over the card, and what a search lists it as.
pub(super) const AGENTS_WITH_THE_TOOLS: &str = "Which agents have the tools";

/// The words that find that card.
pub(super) const AGENTS_WITH_THE_TOOLS_WORDS: &str = "mcp tools claude codex cursor omp pi opencode give update take away";

/// What the one box of a new computer says while it is empty. It is read whole in the box at the width of a small window (640 points),
/// where the one it had before ("me@mini.local, or a name from your ssh config", with a box for the name beside it) was cut in the middle
/// of a word (`P2-13`); the name is behind `Name it` now, so that the box has the room.
pub(super) const MACHINE_HOST_HINT: &str = "user@host, or a name from your ssh config";
