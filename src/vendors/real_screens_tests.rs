//! The screens that the agents REALLY draw, as one table (`fix203_real_screens` t1, backlog b891 and b892).
//!
//! Each agent was started for real on 2026-11-05 (checks C102, C103 and C104: Claude Code 2.1.295, Codex
//! 0.166.0, omp 18.16.0, OpenCode 1.19.0, Cursor Agent 2026.11.05) in a scratch folder, typed the words below WITHOUT sending them, and kept the whole
//! screen as text for each state. The folder `real_screens/` is a copy of those captures and is never edited: a newer version of an agent is a NEW
//! capture beside these. Seven more were captured the same way on 2026-12-04, each at both sizes with all seven states (Droid 1.25.0, Grok 1.0.89, Gemini CLI
//! 0.68.0, Devin 3000.14.30821, Antigravity 1.5.14, Hermes Agent 0.23.2 and pi 1.7.0), and their copies differ from the captures in two things, which are said here and nowhere else:
//! the `.raw` of each is cut at the byte of its last state (what the capture tool sent after that, to clear the words it had typed, is left out, so that the last state is the end of
//! the stream), and the 14 screens of Antigravity and their cursor rows are what the app's emulator holds after the same bytes. The tool's own emulator has no alternate screen, so it
//! kept nine rows of the question that Antigravity asks about a new folder (`Do you trust the contents of this project?`, drawn there and left with `\u{1b}[?1049l`) over its screen, and
//! `replay_tests` found the text and the cursor row of every Antigravity file differ from the replay of its stream; the replay is the right one, since it is the screen a window holds.
//! One more file of Antigravity is kept as it was captured: the screen of its question about a command (`KEPT_FOR_A_TEST`), which has no stream and no state of the table.
//! A capture that a frame is read from is taken in the environment that Cursio gives a pane (`TERM=xterm-256color` and `COLORTERM=truecolor`, `pty.rs`), because an agent draws another screen where its terminal
//! has true colour: the captures of Gemini CLI in this table were taken with no `COLORTERM` (its banner says `True color (24-bit) support not detected`), and the three that were taken with it
//! (`KEPT_FOR_A_TEST`, `draft_frame_band_tests`) have a band of half blocks where these have a blank row.
//! One capture is three kinds of file:
//! - `AGENT-VERSION_COLSxROWS_STATE.txt`: the visible screen, one row per line, trailing spaces cut (a `.txt` is read by the readers of the screen);
//! - `AGENT-VERSION_COLSxROWS.raw`: every byte the agent wrote in the whole session, the states one after the other (`replay_tests` feeds them to the
//!   app's own emulator);
//! - `AGENT-VERSION_COLSxROWS_index.json`: for each state how long the stream was at its screen (`raw_bytes`), and where the cursor stood then.
//!
//! The states: `empty` (nothing typed), `typed` (`half typed words here`), `two_rows` (two lines with the agent's own newline; Claude Code, Codex and the seven newer agents, not omp, OpenCode or Cursor Agent),
//! `wrapped` (forty words, longer than the box is wide), `working` (a turn runs), `answered` (the answer is shown, the box is empty) and
//! `typed_after_answer` (`half typed again` under the answer). Cursor Agent keeps four: its message never got an answer in the capture.
//!
//! This module is DATA and the lint of the data, and no reader: the tests that read these screens (`draft_frame_real_tests` for the box, `readers_tests`
//! for the other readers of a screen, `replay_tests` for the raw streams) take their rows from here.

use super::draft_frame::{Cursor, DraftFrame};
use unicode_width::UnicodeWidthStr;

/// The words that were typed (and not sent) in the state `typed`.
pub(crate) const HALF: &str = "half typed words here";
/// The state `two_rows`: two lines, the second begun with the agent's own newline key.
pub(crate) const TWO: &str = "first line of two\nsecond line of two";
/// The state `wrapped`: `alpha bravo ... tango` twice, one line that the agent wrapped to fit its box.
pub(crate) const FORTY: &str = "alpha bravo charlie delta echo foxtrot golf hotel india juliet kilo lima mike november oscar papa quebec romeo sierra tango alpha bravo charlie delta echo foxtrot golf hotel india juliet kilo lima mike november oscar papa quebec romeo sierra tango";
/// The state `wrapped` of Antigravity at 70 columns: the box kept only the first 25 of the forty words, and these are what stood in it.
pub(crate) const CUT_SHORT: &str = "alpha bravo charlie delta echo foxtrot golf hotel india juliet kilo lima mike november oscar papa quebec romeo sierra tango alpha bravo charlie delta echo";
/// The state `typed_after_answer`: typed under the answer of a turn.
pub(crate) const AGAIN: &str = "half typed again";
/// Cursor Agent's `typed_after_answer`: its first message was never sent (no answer came in the capture), so it still stood in the box and the words
/// were typed on a row under it.
pub(crate) const CURSOR_AGAIN: &str = "Reply with the single word PONG and nothing else.\nhalf typed again";

/// One screen of one agent, as it was captured.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Screen {
    /// The agent's key on its card (`vendors::by_key`).
    pub key: &'static str,
    /// The agent's name in the file names.
    pub agent: &'static str,
    pub version: &'static str,
    pub columns: usize,
    pub rows: usize,
    /// `empty`, `typed`, `two_rows`, `wrapped`, `working`, `answered` or `typed_after_answer`.
    pub state: &'static str,
    /// The visible screen: one row per line, trailing spaces cut.
    pub text: &'static str,
    /// What is really in the agent's box, unsent (what was typed, as the person typed it): None where nothing is.
    pub typed: Option<&'static str>,
    /// What a reader of the box MUST find on this screen as the code stands: None where it must find nothing. It is the truth (`typed`) on a screen that
    /// the agent's card reads, and None where the agent has no card (`why` says so).
    pub words: Option<&'static str>,
    /// Why `words` is None where `typed` is not (the exact reason the agent's card does not read it): empty where there is nothing to say.
    pub why: &'static str,
}

impl Screen {
    /// The file this screen is kept in.
    pub fn file(&self) -> String {
        format!("{}-{}_{}x{}_{}.txt", self.agent, self.version, self.columns, self.rows, self.state)
    }

    /// What an assertion names the screen by.
    pub fn label(&self) -> String {
        format!("{} {} {}x{} {}", self.agent, self.version, self.columns, self.rows, self.state)
    }

    /// The card's frame of the agent, where it has one.
    pub fn frame(&self) -> Option<&'static DraftFrame> {
        super::by_key(self.key)?.spec().draft_frame
    }

    /// Where the agent's cursor stood on this screen, as the index of its capture says (the window reads it from the terminal; here the index is the
    /// record of it, and `replay_tests` shows that the app's emulator holds the same).
    pub fn cursor(&self) -> Option<Cursor> {
        let stream = STREAMS.iter().find(|stream| stream.agent == self.agent && stream.columns == self.columns && stream.rows == self.rows)?;
        let index: serde_json::Value = serde_json::from_str(stream.index).ok()?;
        let state = index["states"].get(self.state)?;
        Some(Cursor { column: state["cursor_x"].as_u64()? as usize, row: state["cursor_y"].as_u64()? as usize })
    }
}

/// One whole session's bytes, with the index of where each state ended.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Stream {
    pub key: &'static str,
    pub agent: &'static str,
    pub version: &'static str,
    pub columns: usize,
    pub rows: usize,
    pub raw: &'static [u8],
    /// The text of the index file (JSON): `states` has, for each state, `raw_bytes`, `cursor_x`, `cursor_y` and `cursor_hidden`.
    pub index: &'static str,
}

impl Stream {
    pub fn stem(&self) -> String {
        format!("{}-{}_{}x{}", self.agent, self.version, self.columns, self.rows)
    }
}

macro_rules! screen {
    ($key:literal, $agent:literal, $version:literal, $columns:literal, $rows:literal, $state:literal, $typed:expr, $words:expr, $why:expr) => {
        Screen {
            key: $key,
            agent: $agent,
            version: $version,
            columns: $columns,
            rows: $rows,
            state: $state,
            text: include_str!(concat!("real_screens/", $agent, "-", $version, "_", $columns, "x", $rows, "_", $state, ".txt")),
            typed: $typed,
            words: $words,
            why: $why,
        }
    };
}

macro_rules! stream {
    ($key:literal, $agent:literal, $version:literal, $columns:literal, $rows:literal) => {
        Stream {
            key: $key,
            agent: $agent,
            version: $version,
            columns: $columns,
            rows: $rows,
            raw: include_bytes!(concat!("real_screens/", $agent, "-", $version, "_", $columns, "x", $rows, ".raw")),
            index: include_str!(concat!("real_screens/", $agent, "-", $version, "_", $columns, "x", $rows, "_index.json")),
        }
    };
}

/// Why Cursor Agent 2026.11.05's box is not read (`fix203` t8d). Its mark `\u{2192}` stands at column 2, after a margin that no kind has; under the box
/// stand TWO blank rows and two rows of its own (`Auto`, the folder) that have no word to know them by, so a `\u{2192}` that is a list item in a reply
/// could not be told from the box by what stands under it; and its cursor is hidden and parked at column 0 of a row under the box, so it says
/// nothing (no ghost text was seen).
pub(crate) const CURSOR_WHY: &str = "no kind of frame fits: the mark after a margin of two columns, two blank rows and two rows of its own with no word to know them by under the box, the cursor parked at column 0 below";

/// All the 142 screens. `words` is what a reader must find today: Cursor Agent has no frame on its card, so each row of it that has words in its box says `None` and
/// the reason (`CURSOR_WHY` above); `fix203` t8 gave omp a frame (it is read with the cursor of the index, `Screen::cursor`), and b4734 gave OpenCode one
/// (`Edge::Bar`: its three rows with words in the box are now read, which each said `None` and `OPENCODE_WHY` before).
pub(crate) const SCREENS: &[Screen] = &[
    screen!("claude", "claude-code", "2.1.295", 110, 34, "empty", None, None, ""),
    screen!("claude", "claude-code", "2.1.295", 110, 34, "typed", Some(HALF), Some(HALF), ""),
    screen!("claude", "claude-code", "2.1.295", 110, 34, "two_rows", Some(TWO), Some(TWO), ""),
    screen!("claude", "claude-code", "2.1.295", 110, 34, "wrapped", Some(FORTY), Some(FORTY), ""),
    screen!("claude", "claude-code", "2.1.295", 110, 34, "working", None, None, ""),
    screen!("claude", "claude-code", "2.1.295", 110, 34, "answered", None, None, ""),
    screen!("claude", "claude-code", "2.1.295", 110, 34, "typed_after_answer", Some(AGAIN), Some(AGAIN), ""),
    screen!("claude", "claude-code", "2.1.295", 70, 30, "empty", None, None, ""),
    screen!("claude", "claude-code", "2.1.295", 70, 30, "typed", Some(HALF), Some(HALF), ""),
    screen!("claude", "claude-code", "2.1.295", 70, 30, "two_rows", Some(TWO), Some(TWO), ""),
    screen!("claude", "claude-code", "2.1.295", 70, 30, "wrapped", Some(FORTY), Some(FORTY), ""),
    screen!("claude", "claude-code", "2.1.295", 70, 30, "working", None, None, ""),
    screen!("claude", "claude-code", "2.1.295", 70, 30, "answered", None, None, ""),
    screen!("claude", "claude-code", "2.1.295", 70, 30, "typed_after_answer", Some(AGAIN), Some(AGAIN), ""),
    screen!("codex", "codex", "0.166.0", 110, 34, "empty", None, None, ""),
    screen!("codex", "codex", "0.166.0", 110, 34, "typed", Some(HALF), Some(HALF), ""),
    screen!("codex", "codex", "0.166.0", 110, 34, "two_rows", Some(TWO), Some(TWO), ""),
    screen!("codex", "codex", "0.166.0", 110, 34, "wrapped", Some(FORTY), Some(FORTY), ""),
    screen!("codex", "codex", "0.166.0", 110, 34, "working", None, None, ""),
    screen!("codex", "codex", "0.166.0", 110, 34, "answered", None, None, ""),
    screen!("codex", "codex", "0.166.0", 110, 34, "typed_after_answer", Some(AGAIN), Some(AGAIN), ""),
    screen!("codex", "codex", "0.166.0", 70, 30, "empty", None, None, ""),
    screen!("codex", "codex", "0.166.0", 70, 30, "typed", Some(HALF), Some(HALF), ""),
    screen!("codex", "codex", "0.166.0", 70, 30, "two_rows", Some(TWO), Some(TWO), ""),
    screen!("codex", "codex", "0.166.0", 70, 30, "wrapped", Some(FORTY), Some(FORTY), ""),
    screen!("codex", "codex", "0.166.0", 70, 30, "working", None, None, ""),
    screen!("codex", "codex", "0.166.0", 70, 30, "answered", None, None, ""),
    screen!("codex", "codex", "0.166.0", 70, 30, "typed_after_answer", Some(AGAIN), Some(AGAIN), ""),
    screen!("omp", "omp", "18.16.0", 110, 34, "empty", None, None, ""),
    screen!("omp", "omp", "18.16.0", 110, 34, "typed", Some(HALF), Some(HALF), ""),
    screen!("omp", "omp", "18.16.0", 110, 34, "wrapped", Some(FORTY), Some(FORTY), ""),
    screen!("omp", "omp", "18.16.0", 110, 34, "working", None, None, ""),
    screen!("omp", "omp", "18.16.0", 110, 34, "answered", None, None, ""),
    screen!("omp", "omp", "18.16.0", 110, 34, "typed_after_answer", Some(AGAIN), Some(AGAIN), ""),
    screen!("opencode", "opencode", "1.19.0", 110, 34, "empty", None, None, ""),
    screen!("opencode", "opencode", "1.19.0", 110, 34, "typed", Some(HALF), Some(HALF), ""),
    screen!("opencode", "opencode", "1.19.0", 110, 34, "wrapped", Some(FORTY), Some(FORTY), ""),
    screen!("opencode", "opencode", "1.19.0", 110, 34, "working", None, None, ""),
    screen!("opencode", "opencode", "1.19.0", 110, 34, "answered", None, None, ""),
    screen!("opencode", "opencode", "1.19.0", 110, 34, "typed_after_answer", Some(AGAIN), Some(AGAIN), ""),
    screen!("cursor", "cursor-agent", "2026.11.05", 110, 34, "empty", None, None, ""),
    screen!("cursor", "cursor-agent", "2026.11.05", 110, 34, "typed", Some(HALF), None, CURSOR_WHY),
    screen!("cursor", "cursor-agent", "2026.11.05", 110, 34, "wrapped", Some(FORTY), None, CURSOR_WHY),
    screen!("cursor", "cursor-agent", "2026.11.05", 110, 34, "typed_after_answer", Some(CURSOR_AGAIN), None, CURSOR_WHY),
    screen!("droid", "droid", "1.25.0", 110, 34, "empty", None, None, ""),
    screen!("droid", "droid", "1.25.0", 110, 34, "typed", Some(HALF), Some(HALF), ""),
    screen!("droid", "droid", "1.25.0", 110, 34, "two_rows", Some(TWO), Some(TWO), ""),
    screen!("droid", "droid", "1.25.0", 110, 34, "wrapped", Some(FORTY), Some(FORTY), ""),
    screen!("droid", "droid", "1.25.0", 110, 34, "working", None, None, ""),
    screen!("droid", "droid", "1.25.0", 110, 34, "answered", None, None, ""),
    screen!("droid", "droid", "1.25.0", 110, 34, "typed_after_answer", Some(AGAIN), Some(AGAIN), ""),
    screen!("droid", "droid", "1.25.0", 70, 30, "empty", None, None, ""),
    screen!("droid", "droid", "1.25.0", 70, 30, "typed", Some(HALF), Some(HALF), ""),
    screen!("droid", "droid", "1.25.0", 70, 30, "two_rows", Some(TWO), Some(TWO), ""),
    screen!("droid", "droid", "1.25.0", 70, 30, "wrapped", Some(FORTY), Some(FORTY), ""),
    screen!("droid", "droid", "1.25.0", 70, 30, "working", None, None, ""),
    screen!("droid", "droid", "1.25.0", 70, 30, "answered", None, None, ""),
    screen!("droid", "droid", "1.25.0", 70, 30, "typed_after_answer", Some(AGAIN), Some(AGAIN), ""),
    screen!("grok", "grok", "1.0.89", 110, 34, "empty", None, None, ""),
    screen!("grok", "grok", "1.0.89", 110, 34, "typed", Some(HALF), Some(HALF), ""),
    screen!("grok", "grok", "1.0.89", 110, 34, "two_rows", Some(TWO), Some(TWO), ""),
    screen!("grok", "grok", "1.0.89", 110, 34, "wrapped", Some(FORTY), Some(FORTY), ""),
    screen!("grok", "grok", "1.0.89", 110, 34, "working", None, None, ""),
    screen!("grok", "grok", "1.0.89", 110, 34, "answered", None, None, ""),
    screen!("grok", "grok", "1.0.89", 110, 34, "typed_after_answer", Some(AGAIN), Some(AGAIN), ""),
    screen!("grok", "grok", "1.0.89", 70, 30, "empty", None, None, ""),
    screen!("grok", "grok", "1.0.89", 70, 30, "typed", Some(HALF), Some(HALF), ""),
    screen!("grok", "grok", "1.0.89", 70, 30, "two_rows", Some(TWO), Some(TWO), ""),
    screen!("grok", "grok", "1.0.89", 70, 30, "wrapped", Some(FORTY), Some(FORTY), ""),
    screen!("grok", "grok", "1.0.89", 70, 30, "working", None, None, ""),
    screen!("grok", "grok", "1.0.89", 70, 30, "answered", None, None, ""),
    screen!("grok", "grok", "1.0.89", 70, 30, "typed_after_answer", Some(AGAIN), Some(AGAIN), ""),
    screen!("gemini", "gemini", "0.68.0", 110, 34, "empty", None, None, ""),
    screen!("gemini", "gemini", "0.68.0", 110, 34, "typed", Some(HALF), Some(HALF), ""),
    screen!("gemini", "gemini", "0.68.0", 110, 34, "two_rows", Some(TWO), Some(TWO), ""),
    screen!("gemini", "gemini", "0.68.0", 110, 34, "wrapped", Some(FORTY), Some(FORTY), ""),
    screen!("gemini", "gemini", "0.68.0", 110, 34, "working", None, None, ""),
    screen!("gemini", "gemini", "0.68.0", 110, 34, "answered", None, None, ""),
    screen!("gemini", "gemini", "0.68.0", 110, 34, "typed_after_answer", Some(AGAIN), Some(AGAIN), ""),
    screen!("gemini", "gemini", "0.68.0", 70, 30, "empty", None, None, ""),
    screen!("gemini", "gemini", "0.68.0", 70, 30, "typed", Some(HALF), Some(HALF), ""),
    screen!("gemini", "gemini", "0.68.0", 70, 30, "two_rows", Some(TWO), Some(TWO), ""),
    screen!("gemini", "gemini", "0.68.0", 70, 30, "wrapped", Some(FORTY), Some(FORTY), ""),
    screen!("gemini", "gemini", "0.68.0", 70, 30, "working", None, None, ""),
    screen!("gemini", "gemini", "0.68.0", 70, 30, "answered", None, None, ""),
    screen!("gemini", "gemini", "0.68.0", 70, 30, "typed_after_answer", Some(AGAIN), Some(AGAIN), ""),
    screen!("devin", "devin", "3000.14.30821", 110, 34, "empty", None, None, ""),
    screen!("devin", "devin", "3000.14.30821", 110, 34, "typed", Some(HALF), Some(HALF), ""),
    screen!("devin", "devin", "3000.14.30821", 110, 34, "two_rows", Some(TWO), Some(TWO), ""),
    screen!("devin", "devin", "3000.14.30821", 110, 34, "wrapped", Some(FORTY), Some(FORTY), ""),
    screen!("devin", "devin", "3000.14.30821", 110, 34, "working", None, None, ""),
    screen!("devin", "devin", "3000.14.30821", 110, 34, "answered", None, None, ""),
    screen!("devin", "devin", "3000.14.30821", 110, 34, "typed_after_answer", Some(AGAIN), Some(AGAIN), ""),
    screen!("devin", "devin", "3000.14.30821", 70, 30, "empty", None, None, ""),
    screen!("devin", "devin", "3000.14.30821", 70, 30, "typed", Some(HALF), Some(HALF), ""),
    screen!("devin", "devin", "3000.14.30821", 70, 30, "two_rows", Some(TWO), Some(TWO), ""),
    screen!("devin", "devin", "3000.14.30821", 70, 30, "wrapped", Some(FORTY), Some(FORTY), ""),
    screen!("devin", "devin", "3000.14.30821", 70, 30, "working", None, None, ""),
    screen!("devin", "devin", "3000.14.30821", 70, 30, "answered", None, None, ""),
    screen!("devin", "devin", "3000.14.30821", 70, 30, "typed_after_answer", Some(AGAIN), Some(AGAIN), ""),
    screen!("antigravity", "antigravity", "1.5.14", 110, 34, "empty", None, None, ""),
    screen!("antigravity", "antigravity", "1.5.14", 110, 34, "typed", Some(HALF), Some(HALF), ""),
    screen!("antigravity", "antigravity", "1.5.14", 110, 34, "two_rows", Some(TWO), Some(TWO), ""),
    screen!("antigravity", "antigravity", "1.5.14", 110, 34, "wrapped", Some(FORTY), Some(FORTY), ""),
    screen!("antigravity", "antigravity", "1.5.14", 110, 34, "working", None, None, ""),
    screen!("antigravity", "antigravity", "1.5.14", 110, 34, "answered", None, None, ""),
    screen!("antigravity", "antigravity", "1.5.14", 110, 34, "typed_after_answer", Some(AGAIN), Some(AGAIN), ""),
    screen!("antigravity", "antigravity", "1.5.14", 70, 30, "empty", None, None, ""),
    screen!("antigravity", "antigravity", "1.5.14", 70, 30, "typed", Some(HALF), Some(HALF), ""),
    screen!("antigravity", "antigravity", "1.5.14", 70, 30, "two_rows", Some(TWO), Some(TWO), ""),
    screen!("antigravity", "antigravity", "1.5.14", 70, 30, "wrapped", Some(CUT_SHORT), Some(CUT_SHORT), ""),
    screen!("antigravity", "antigravity", "1.5.14", 70, 30, "working", None, None, ""),
    screen!("antigravity", "antigravity", "1.5.14", 70, 30, "answered", None, None, ""),
    screen!("antigravity", "antigravity", "1.5.14", 70, 30, "typed_after_answer", Some(AGAIN), Some(AGAIN), ""),
    screen!("hermes", "hermes", "0.23.2", 110, 34, "empty", None, None, ""),
    screen!("hermes", "hermes", "0.23.2", 110, 34, "typed", Some(HALF), Some(HALF), ""),
    screen!("hermes", "hermes", "0.23.2", 110, 34, "two_rows", Some(TWO), Some(TWO), ""),
    screen!("hermes", "hermes", "0.23.2", 110, 34, "wrapped", Some(FORTY), Some(FORTY), ""),
    screen!("hermes", "hermes", "0.23.2", 110, 34, "working", None, None, ""),
    screen!("hermes", "hermes", "0.23.2", 110, 34, "answered", None, None, ""),
    screen!("hermes", "hermes", "0.23.2", 110, 34, "typed_after_answer", Some(AGAIN), Some(AGAIN), ""),
    screen!("hermes", "hermes", "0.23.2", 70, 30, "empty", None, None, ""),
    screen!("hermes", "hermes", "0.23.2", 70, 30, "typed", Some(HALF), Some(HALF), ""),
    screen!("hermes", "hermes", "0.23.2", 70, 30, "two_rows", Some(TWO), Some(TWO), ""),
    screen!("hermes", "hermes", "0.23.2", 70, 30, "wrapped", Some(FORTY), Some(FORTY), ""),
    screen!("hermes", "hermes", "0.23.2", 70, 30, "working", None, None, ""),
    screen!("hermes", "hermes", "0.23.2", 70, 30, "answered", None, None, ""),
    screen!("hermes", "hermes", "0.23.2", 70, 30, "typed_after_answer", Some(AGAIN), Some(AGAIN), ""),
    screen!("pi", "pi", "1.7.0", 110, 34, "empty", None, None, ""),
    screen!("pi", "pi", "1.7.0", 110, 34, "typed", Some(HALF), Some(HALF), ""),
    screen!("pi", "pi", "1.7.0", 110, 34, "two_rows", Some(TWO), Some(TWO), ""),
    screen!("pi", "pi", "1.7.0", 110, 34, "wrapped", Some(FORTY), Some(FORTY), ""),
    screen!("pi", "pi", "1.7.0", 110, 34, "working", None, None, ""),
    screen!("pi", "pi", "1.7.0", 110, 34, "answered", None, None, ""),
    screen!("pi", "pi", "1.7.0", 110, 34, "typed_after_answer", Some(AGAIN), Some(AGAIN), ""),
    screen!("pi", "pi", "1.7.0", 70, 30, "empty", None, None, ""),
    screen!("pi", "pi", "1.7.0", 70, 30, "typed", Some(HALF), Some(HALF), ""),
    screen!("pi", "pi", "1.7.0", 70, 30, "two_rows", Some(TWO), Some(TWO), ""),
    screen!("pi", "pi", "1.7.0", 70, 30, "wrapped", Some(FORTY), Some(FORTY), ""),
    screen!("pi", "pi", "1.7.0", 70, 30, "working", None, None, ""),
    screen!("pi", "pi", "1.7.0", 70, 30, "answered", None, None, ""),
    screen!("pi", "pi", "1.7.0", 70, 30, "typed_after_answer", Some(AGAIN), Some(AGAIN), ""),
];

/// The 21 raw streams: each agent's session at each size (the seven of 2026-12-04 are cut at their last state, see the top of this file).
pub(crate) const STREAMS: &[Stream] = &[
    stream!("claude", "claude-code", "2.1.295", 110, 34),
    stream!("claude", "claude-code", "2.1.295", 70, 30),
    stream!("codex", "codex", "0.166.0", 110, 34),
    stream!("codex", "codex", "0.166.0", 70, 30),
    stream!("omp", "omp", "18.16.0", 110, 34),
    stream!("opencode", "opencode", "1.19.0", 110, 34),
    stream!("cursor", "cursor-agent", "2026.11.05", 110, 34),
    stream!("droid", "droid", "1.25.0", 110, 34),
    stream!("droid", "droid", "1.25.0", 70, 30),
    stream!("grok", "grok", "1.0.89", 110, 34),
    stream!("grok", "grok", "1.0.89", 70, 30),
    stream!("gemini", "gemini", "0.68.0", 110, 34),
    stream!("gemini", "gemini", "0.68.0", 70, 30),
    stream!("devin", "devin", "3000.14.30821", 110, 34),
    stream!("devin", "devin", "3000.14.30821", 70, 30),
    stream!("antigravity", "antigravity", "1.5.14", 110, 34),
    stream!("antigravity", "antigravity", "1.5.14", 70, 30),
    stream!("hermes", "hermes", "0.23.2", 110, 34),
    stream!("hermes", "hermes", "0.23.2", 70, 30),
    stream!("pi", "pi", "1.7.0", 110, 34),
    stream!("pi", "pi", "1.7.0", 70, 30),
];

/// Captures that no row of `SCREENS` names, because each is one screen with no stream and no state of the table, kept for a test that reads that screen alone
/// (`draft_frame_newer_tests`): what Antigravity really drew when it asked leave to run a command. The capture tool's own emulator drew it, and it was never replayed. The other three are the box of
/// Gemini CLI 0.68.0 as it is drawn in the environment that Cursio gives a pane (`COLORTERM=truecolor`; the captures of the table were taken with none): empty, with a short text and with forty words
/// wrapped over two rows, 110 columns wide, taken from a real run on 2026-12-05 (`draft_frame_band_tests`). The shell's prompt on their first row is written `user@host`. The last two are the text of one screen each of OpenCode 2.4.5 and pi 1.8.0 with words typed and not
/// sent, 110 columns and 33 rows, taken on 2026-12-09, with no stream and no state of the table: `draft_frame_versions_tests` reads the words from them at the cursor.
/// The last is the screen of Hermes Agent 1.0.0 at the end of 150 seconds of its first start in a data root that is new (taken on 2026-12-11, 110 columns wide; the blank rows at its foot and the place of its cursor were not kept,
/// and the folder of the data root is written `/Users/person/.new_data_dir`): the agent's own setup, with no box and no prompt on it (`hermes_tests/first_start_screen`).
pub(crate) const KEPT_FOR_A_TEST: &[&str] = &[
    "antigravity-1.5.14_110x34_permission1.txt",
    "gemini-0.68.0_110x24_truecolor_empty.txt",
    "gemini-0.68.0_110x24_truecolor_typed.txt",
    "gemini-0.68.0_110x24_truecolor_wrapped.txt",
    "opencode-2.4.5_110x33_typed.txt",
    "pi-1.8.0_110x33_typed.txt",
    "hermes-1.0.0_110_first_start.txt",
];

/// The screens of one agent, by the key of its card.
pub(crate) fn screens_of(key: &'static str) -> impl Iterator<Item = &'static Screen> {
    SCREENS.iter().filter(move |screen| screen.key == key)
}

/// The folder of the captures, as the tests read it from the source tree.
fn folder() -> std::path::PathBuf {
    crate::testkit::tree::root().join("src/vendors/real_screens")
}

fn files_in_folder() -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(folder())
        .expect("the folder of the real screens")
        .map(|entry| entry.expect("an entry").file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

// ---- the lint of the data ---------------------------------------------------------------------------------------------------------------

#[test]
fn every_file_of_the_folder_is_in_a_table_and_every_row_of_a_table_has_its_file() {
    let mut expected: Vec<String> = SCREENS.iter().map(Screen::file).collect();
    for stream in STREAMS {
        expected.push(format!("{}.raw", stream.stem()));
        expected.push(format!("{}_index.json", stream.stem()));
    }
    expected.extend(KEPT_FOR_A_TEST.iter().map(|name| name.to_string()));
    expected.sort();
    let found = files_in_folder();
    let forgotten: Vec<&String> = found.iter().filter(|name| !expected.contains(name)).collect();
    let missing: Vec<&String> = expected.iter().filter(|name| !found.contains(name)).collect();
    assert!(forgotten.is_empty(), "files of the folder that no row of a table names (a new capture must be added to SCREENS or STREAMS): {forgotten:?}");
    assert!(missing.is_empty(), "rows of a table whose file is gone: {missing:?}");
    let mut once = expected.clone();
    once.dedup();
    assert_eq!(once, expected, "a file is named by two rows");
    assert_eq!(SCREENS.len(), 142, "the number of screens that were captured");
    assert_eq!(STREAMS.len(), 21);
}

#[test]
fn what_a_reader_must_find_is_the_truth_where_there_is_a_card_and_says_why_where_there_is_none() {
    for screen in SCREENS {
        let label = screen.label();
        match (screen.typed, screen.words) {
            (None, words) => assert_eq!(words, None, "{label}: nothing is typed, so nothing is to be found"),
            (Some(typed), Some(words)) => assert_eq!(typed, words, "{label}: what is found is what was typed, not a word more"),
            (Some(_), None) => assert!(!screen.why.is_empty(), "{label}: a screen with words in its box that gives none says why"),
        }
        if screen.words.is_some() {
            assert!(screen.why.is_empty(), "{label}: words are found, there is nothing to excuse");
        }
        if screen.frame().is_none() {
            assert_eq!(screen.words, None, "{label}: an agent whose card has no frame is never read");
        }
        // The states say what is typed: only these three have nothing in the box.
        let nothing = matches!(screen.state, "empty" | "working" | "answered");
        assert_eq!(screen.typed.is_none(), nothing, "{label}");
        let known = ["empty", "typed", "two_rows", "wrapped", "working", "answered", "typed_after_answer"];
        assert!(known.contains(&screen.state), "{label}");
    }
}

#[test]
fn a_screen_has_no_more_rows_and_no_wider_rows_than_the_terminal_it_was_drawn_on() {
    for screen in SCREENS {
        let rows: Vec<&str> = screen.text.lines().collect();
        assert!(rows.len() <= screen.rows, "{}: {} rows on a screen of {}", screen.label(), rows.len(), screen.rows);
        for (at, row) in rows.iter().enumerate() {
            assert!(row.width() <= screen.columns, "{}: row {at} is {} wide on a screen of {}", screen.label(), row.width(), screen.columns);
            assert_eq!(*row, row.trim_end(), "{}: row {at} keeps trailing spaces (the files have them cut)", screen.label());
        }
    }
}

#[test]
fn every_agent_has_its_states_at_each_size_it_was_captured_at() {
    for stream in STREAMS {
        let states: Vec<&str> =
            SCREENS.iter().filter(|s| s.agent == stream.agent && s.columns == stream.columns && s.rows == stream.rows).map(|s| s.state).collect();
        let index: serde_json::Value = serde_json::from_str(stream.index).expect("the index is JSON");
        assert_eq!(index["agent"], stream.key, "{}", stream.stem());
        assert_eq!(index["cols"], stream.columns, "{}", stream.stem());
        assert_eq!(index["rows"], stream.rows, "{}", stream.stem());
        let kept: Vec<&str> = index["states"].as_object().expect("states").keys().map(String::as_str).collect();
        // Cursor Agent kept `working` and `answered` in its index and no screen of them: its message was never answered.
        for state in &states {
            assert!(kept.contains(state), "{}: the index has no state {state}", stream.stem());
        }
        for state in &kept {
            if !states.contains(state) {
                assert!(stream.key == "cursor" && matches!(*state, "working" | "answered"), "{}: the index has a state {state} that no row keeps", stream.stem());
            }
        }
        // The stream only grows from one state to the next, and none ends past the bytes that were kept.
        let mut last = 0;
        for state in ["empty", "typed", "two_rows", "wrapped", "working", "answered", "typed_after_answer"] {
            let Some(at) = index["states"][state]["raw_bytes"].as_u64() else { continue };
            assert!(at >= last, "{} {state}: the stream is shorter than at the state before", stream.stem());
            assert!(at as usize <= stream.raw.len(), "{} {state}: past the end of the stream", stream.stem());
            last = at;
        }
        assert_eq!(last as usize, stream.raw.len(), "{}: the last state is the end of the stream", stream.stem());
    }
}

#[test]
fn each_agent_has_the_states_that_the_readme_says_it_kept() {
    // Claude Code and Codex at two sizes with seven states, omp and OpenCode at one with six, Cursor Agent with four, and the seven agents of 2026-12-04 at two sizes with seven.
    for (key, count) in [("claude", 14), ("codex", 14), ("omp", 6), ("opencode", 6), ("cursor", 4)]
        .into_iter()
        .chain(["droid", "grok", "gemini", "devin", "antigravity", "hermes", "pi"].map(|key| (key, 14)))
    {
        assert_eq!(screens_of(key).count(), count, "{key}");
        assert!(super::by_key(key).is_some(), "{key} is the key of a card");
    }
    assert_eq!(SCREENS.len(), 142);
}

#[test]
fn the_table_of_words_is_the_one_the_readme_of_the_captures_names() {
    // The exact words that were typed (the README of the captured screens).
    assert_eq!(HALF, "half typed words here");
    assert_eq!(TWO.lines().collect::<Vec<_>>(), ["first line of two", "second line of two"]);
    let words: Vec<&str> = FORTY.split(' ').collect();
    assert_eq!(words.len(), 40);
    assert_eq!(&words[..20], &words[20..], "twice the same twenty words");
    assert_eq!(&words[..3], ["alpha", "bravo", "charlie"]);
    assert_eq!(words[19], "tango");
    assert_eq!(CUT_SHORT.split(' ').collect::<Vec<_>>(), words[..25], "the first 25 of the forty");
    assert_eq!(AGAIN, "half typed again");
}
