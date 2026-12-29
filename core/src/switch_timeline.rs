//! The clock of a Thread's start and of a switch between a Thread and a Terminal, in both directions (fix105, `w1`): one record for each
//! start, with the time of every stage on the way from the press to the first thing a person can use, kept in a small file of Cursio's
//! own (the last `KEPT` of them) and shown by `cursio doctor`, so that what makes a start slow is read from numbers and not guessed.
//!
//! A start passes through several programs and each notes the stages it sees: the window (the press, the line it chose, the old pane
//! let go, the first row, the composer), the session server (the shell is up, or was still starting when the wait for it ended, and the line is typed) and `cursio acp` (it began, the
//! adapter was spawned and answered `initialize`, `session/load` was sent, the replay began and went quiet, and since fix209 the Thread said
//! hello and the agent said it is ready, for EVERY Thread: a helper that `agent start` made has no window that puts it on the clock, and its
//! notes are what `agent explain` reads to say the stage it is in and since when, `last_note_in`). The server and `cursio acp`
//! write what they saw into a small file for the pane (`note`), the window reads it when the start ends (`take`) and joins it to its own
//! marks: they are all times of the one clock of this computer. A Computer that is far away has no such file, and its record has the
//! window's stages only.
//!
//! The first words of a Thread are timed the same way but are no part of a start: `cursio acp` notes when its engine took the first message
//! (`UserSaid`), wrote the first prompt to the agent (`PromptSent`, what the engine held the message for) and told the window the first row of the
//! answer (`FirstReply`). They stay in the pane's notes, where whoever times the first words reads them, and never become a mark of a record.
//!
//! No conversation text and no path goes into a record or a note: the names of stages, numbers, and the word of the agent.
//! `CURSIO_TRACE_SWITCH=1` also prints each stage as it is noted, to the standard error of the program that saw it (the server's log
//! for the standalone server).

use crate::{atomic_file, config};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// How many records the file keeps: the newest.
pub const KEPT: usize = 50;
/// How many records the doctor shows.
pub const SHOWN: usize = 5;
/// How long a start may go on before the window writes what it has and stops waiting for its end.
pub const GIVE_UP: Duration = Duration::from_secs(90);
/// The replay of a session is quiet when no update has come for this long.
pub const QUIET_AFTER: Duration = Duration::from_millis(200);
/// How much earlier than the press a note may be stamped (the clocks of two programs of one computer differ by less) and still be of
/// this start.
const SKEW_MS: u64 = 100;
/// How long a note of a pane is kept, when nobody takes it.
const NOTES_KEPT: Duration = Duration::from_secs(3600);
/// The most notes a pane's file holds: a start has under a dozen.
const MOST_NOTES: usize = 64;

/// A stage of a start, declared in the order a start goes through them (so that two marks at the same millisecond are put in it).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Stage {
    /// The press of the switch, of the tab, or of the key that begins it.
    Press,
    /// The window has chosen the line that starts the other form (the session found, the form's command made).
    Decided,
    /// The pane that was there is let go of and the new one takes its place.
    OldEnded,
    /// The field of the Thread takes words (build81_thread_ready_start, `b2`): a message said now waits for the agent and goes the moment it
    /// is ready. It is the first thing a person can use, long before `ComposerReady`, which is the agent's.
    FieldReady,
    /// The shell of the new pane was still starting when the wait for it ended (`pty::ShellWait::Slow`): its startup files take long, and the line that
    /// starts the agent is typed to it anyway, to be read when it has got through them. What the card of the start says (`your shell is slow to start`) is
    /// read from this note. It stands where `ShellUp` would, which a start that has it does not.
    ShellSlow,
    /// The shell of the new pane is up: it has taken the terminal over and can be typed to.
    ShellUp,
    /// The line that starts the agent is typed into the shell.
    LineTyped,
    /// `cursio acp` began.
    AcpStarted,
    /// The rows that were read from the agent's own file are on the screen, before the agent is up (build89, `s2`): what the person
    /// sees first. A Thread of an agent that has no file to read, or that is not asked to go back to a session, never has it.
    PreviewShown,
    /// What `cursio acp` does before the agent's program can start is done: the adapter is on this computer, the person's own program was asked its version, and any wait for
    /// another start's install is over. The time from `AcpStarted` to here is `cursio acp`'s own; from here to `AdapterSpawned` is the spawn.
    AdapterReady,
    /// The adapter's process was spawned.
    AdapterSpawned,
    /// `cursio acp` told the window that the Thread is there and who is in it (`Event::Hello` with `ready: false`, fix209): the line that
    /// says `Starting <agent>...` can name the agent from here. It is noted for every Thread, also one that no window put on the clock.
    Hello,
    /// The adapter answered `initialize`.
    Initialized,
    /// `session/load` (or `session/new`, `session/resume`) was sent.
    LoadSent,
    /// The first update of the replay of the session came.
    FirstUpdate,
    /// The replay went quiet: no update for `QUIET_AFTER`, or the agent answered the load. It is the time of the last update.
    ReplayQuiet,
    /// The agent answered its request for a session and `cursio acp` told the window that the Thread is ready (`Event::Hello` with `ready:
    /// true`, fix209). The time between `LoadSent` and this is the agent's own: what a start that is slow is read by. Noted for every Thread.
    Ready,
    /// The replay of the session took the place of the rows of the preview (or the preview was taken away): the list is the agent's own.
    SwapDone,
    /// The first row of the Thread is drawn.
    FirstRow,
    /// The composer can be used: the agent is ready. The window marks it when it has the Thread ready; `cursio acp` notes it too, at the moment
    /// its engine takes a prompt, for a Thread that no window watches (a helper that `agent start` made: fix209). A start that the window
    /// gave up is not made `done` by that note (`Clock::external`): only what the window saw ends it.
    ComposerReady,
    /// The first screen of the agent in its own form is up (the way to a Terminal).
    TuiFirstScreen,
    /// The engine took the first message of a Thread that is ready (`Event::User` told). Time from `Ready` to here is the person's, or the wait of a message that was held.
    UserSaid,
    /// The first `session/prompt` was written to the agent. From `UserSaid` to here is what the engine held the message for (the snapshot of the folder, `acp/engine/keep.rs`).
    PromptSent,
    /// The first row that the answer makes (words, a thought or a tool) was told to the window. From `PromptSent` to here is the agent's: its request, the model's first token.
    FirstReply,
    /// The rows that the window read from the agent's own record (a session file, or OpenCode's database through `sqlite3`) are on the Thread, before the agent is up
    /// (fix471): what a person did on the agent's own screen, shown at once. A start whose Thread had nothing to read (no record, a shape that was not seen) never has it, and
    /// shows the words the Thread left, if it left any (`PreviewShown` alone). It stands at the end of the list: it is a mark of the window's, put where the rows arrive,
    /// and two marks of one millisecond keep the order of the list.
    TailShown,
}

impl Stage {
    /// Every stage in the order a start goes through them (the tests pin that order and the one word of each; `from_word` reads it).
    pub const ALL: [Stage; 25] = [
        Stage::Press,
        Stage::Decided,
        Stage::OldEnded,
        Stage::FieldReady,
        Stage::ShellSlow,
        Stage::ShellUp,
        Stage::LineTyped,
        Stage::AcpStarted,
        Stage::PreviewShown,
        Stage::AdapterReady,
        Stage::AdapterSpawned,
        Stage::Hello,
        Stage::Initialized,
        Stage::LoadSent,
        Stage::FirstUpdate,
        Stage::ReplayQuiet,
        Stage::Ready,
        Stage::SwapDone,
        Stage::FirstRow,
        Stage::ComposerReady,
        Stage::TuiFirstScreen,
        Stage::UserSaid,
        Stage::PromptSent,
        Stage::FirstReply,
        Stage::TailShown,
    ];

    /// The word of the file and of the trace.
    pub fn word(self) -> &'static str {
        match self {
            Stage::Press => "press",
            Stage::Decided => "decided",
            Stage::OldEnded => "old_ended",
            Stage::FieldReady => "field_ready",
            Stage::ShellSlow => "shell_slow",
            Stage::ShellUp => "shell_up",
            Stage::LineTyped => "line_typed",
            Stage::AcpStarted => "acp_started",
            Stage::PreviewShown => "preview_shown",
            Stage::AdapterReady => "adapter_ready",
            Stage::AdapterSpawned => "adapter_spawned",
            Stage::Hello => "hello",
            Stage::Initialized => "initialized",
            Stage::LoadSent => "load_sent",
            Stage::FirstUpdate => "first_update",
            Stage::ReplayQuiet => "replay_quiet",
            Stage::Ready => "ready",
            Stage::SwapDone => "swap_done",
            Stage::FirstRow => "first_row",
            Stage::ComposerReady => "composer_ready",
            Stage::TuiFirstScreen => "tui_first_screen",
            Stage::UserSaid => "user_said",
            Stage::PromptSent => "prompt_sent",
            Stage::FirstReply => "first_reply",
            Stage::TailShown => "tail_shown",
        }
    }

    /// What the table of the doctor calls it.
    pub fn label(self) -> &'static str {
        match self {
            Stage::Press => "press",
            Stage::Decided => "line chosen",
            Stage::OldEnded => "old pane let go",
            Stage::FieldReady => "field ready",
            Stage::ShellSlow => "shell slow to start",
            Stage::ShellUp => "shell up",
            Stage::LineTyped => "line typed",
            Stage::AcpStarted => "cursio acp began",
            Stage::PreviewShown => "old rows shown",
            Stage::AdapterReady => "adapter ready to start",
            Stage::AdapterSpawned => "adapter spawned",
            Stage::Hello => "Thread said hello",
            Stage::Initialized => "adapter answered initialize",
            Stage::LoadSent => "session request sent",
            Stage::FirstUpdate => "first replayed update",
            Stage::ReplayQuiet => "replay quiet",
            Stage::Ready => "agent ready, session up",
            Stage::SwapDone => "replay took over",
            Stage::FirstRow => "first row drawn",
            Stage::ComposerReady => "composer ready",
            Stage::TuiFirstScreen => "first screen of the agent",
            Stage::UserSaid => "first message taken",
            Stage::PromptSent => "prompt handed to the agent",
            Stage::FirstReply => "first row of the answer",
            Stage::TailShown => "rows of its own record shown",
        }
    }

    /// The stage that the end of the wait for a shell notes: the shell is up, or it was still starting when the wait gave up.
    pub fn of_shell(slow: bool) -> Stage {
        if slow { Stage::ShellSlow } else { Stage::ShellUp }
    }

    /// The stage that has this word in the file of notes, when there is one (`agent explain` reads a pane's last note back by it).
    pub fn from_word(word: &str) -> Option<Stage> {
        Stage::ALL.into_iter().find(|stage| stage.word() == word)
    }

    /// The stage that ends a start in this way: what the person was waiting for.
    pub fn last_for(way: Way) -> Stage {
        match way {
            Way::ToTerminal => Stage::TuiFirstScreen,
            Way::ToThread | Way::NewThread => Stage::ComposerReady,
        }
    }

    /// What a start waits for next when this is the last stage that its pane noted: none once the agent is up (`Ready` and after) and for a stage that only the window marks (the rows of
    /// a preview and the like come while the agent is still starting, and say nothing of what is waited for). Where nothing at all was noted yet the start waits for the shell
    /// (`workspace::switch_timeline::look_at_notes`).
    pub fn awaiting(self) -> Option<Awaiting> {
        match self {
            Stage::Press | Stage::Decided | Stage::OldEnded | Stage::ShellSlow | Stage::ShellUp | Stage::LineTyped => Some(Awaiting::Shell),
            Stage::AcpStarted | Stage::AdapterReady | Stage::AdapterSpawned | Stage::Hello => Some(Awaiting::Agent),
            Stage::Initialized | Stage::LoadSent => Some(Awaiting::Session),
            Stage::FirstUpdate => Some(Awaiting::Replay),
            Stage::FieldReady
            | Stage::PreviewShown
            | Stage::ReplayQuiet
            | Stage::Ready
            | Stage::SwapDone
            | Stage::FirstRow
            | Stage::ComposerReady
            | Stage::TuiFirstScreen
            | Stage::UserSaid
            | Stage::PromptSent
            | Stage::FirstReply
            | Stage::TailShown => None,
        }
    }

    /// Whether the stage is of the first message and not of the start: `cursio acp` notes it for the pane after what a start waits for, and whoever times the
    /// first words reads it from the pane's notes. It is never a mark of a start's own record (`Clock::external`).
    pub fn is_of_the_first_message(self) -> bool {
        matches!(self, Stage::UserSaid | Stage::PromptSent | Stage::FirstReply)
    }
}

/// What began the start.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Way {
    /// A pane that shows an agent's own screen is switched to its Thread.
    ToThread,
    /// A Thread is switched to the agent's own screen.
    ToTerminal,
    /// A new Thread: a tab, a split or a key that starts one with nothing before it.
    NewThread,
}

impl Way {
    pub fn word(self) -> &'static str {
        match self {
            Way::ToThread => "to_thread",
            Way::ToTerminal => "to_terminal",
            Way::NewThread => "new_thread",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Way::ToThread => "to Thread",
            Way::ToTerminal => "to Terminal",
            Way::NewThread => "new Thread",
        }
    }
}

/// Whether a press of the switch carried the earlier messages of the form it left (`Record::carried`): `yes` where they came along, `no` where something was said in that form and did not,
/// and `none` where there was nothing to carry. A start that is no switch (a new Thread) has none of the three: nothing came before it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Carried {
    #[serde(rename = "yes")]
    Yes,
    #[serde(rename = "no")]
    No,
    #[serde(rename = "none")]
    Nothing,
}

impl Carried {
    pub const ALL: [Carried; 3] = [Carried::Yes, Carried::No, Carried::Nothing];

    /// The word of the file.
    pub fn word(self) -> &'static str {
        match self {
            Carried::Yes => "yes",
            Carried::No => "no",
            Carried::Nothing => "none",
        }
    }

    /// The word of the file read back: none for a word that this build does not know (a file of a later build that has more).
    pub fn from_word(word: &str) -> Option<Carried> {
        Carried::ALL.into_iter().find(|carried| carried.word() == word)
    }
}

/// Why a press carried what it did (`Record::why`): a CLOSED list that the code owns (`workspace::switch_carry` says which press finds which) and that a test lists. A cause that a later build adds is
/// read here as `other`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Why {
    /// The earlier messages were found (by the id the form had, by the agent's files, by what the agent said when it was asked) and went along.
    Found,
    /// Nothing was said in the form that was left: there was nothing to carry, and nothing was lost.
    NothingAsked,
    /// The agent was asked which messages the screen had and ended, or did not say before the time ran out.
    NoAnswerInTime,
    /// The agent was asked and answered that it has none for this screen (or cannot list them).
    AgentSaidNone,
    /// Another screen of the agent stands in the same folder with no id named, so what the agent or its files say cannot tell whose messages are whose.
    Rival,
    /// Something was said in the form that was left, and the agent's files (or the other store of Cursor Agent) do not hold it.
    FileMissing,
    /// None of the others: a place that cannot be looked into from here (a computer far away, a pane with no folder), or the copy was refused.
    #[serde(other)]
    Other,
}

impl Why {
    pub const ALL: [Why; 7] = [Why::Found, Why::NothingAsked, Why::NoAnswerInTime, Why::AgentSaidNone, Why::Rival, Why::FileMissing, Why::Other];

    /// The word of the file.
    pub fn word(self) -> &'static str {
        match self {
            Why::Found => "found",
            Why::NothingAsked => "nothing_asked",
            Why::NoAnswerInTime => "no_answer_in_time",
            Why::AgentSaidNone => "agent_said_none",
            Why::Rival => "rival",
            Why::FileMissing => "file_missing",
            Why::Other => "other",
        }
    }

    /// The cause of a word of the file: `other` for one that this build does not know.
    pub fn from_word(word: &str) -> Why {
        Why::ALL.into_iter().find(|why| why.word() == word).unwrap_or(Why::Other)
    }
}

/// Reads `carried` of a line as none for a word that is not one of ours, and not as a line that cannot be read: a row of a later build is still a row.
fn lenient_carried<'de, D: serde::Deserializer<'de>>(de: D) -> Result<Option<Carried>, D::Error> {
    let value = serde_json::Value::deserialize(de)?;
    Ok(value.as_str().and_then(Carried::from_word))
}

/// The same for `why`, where a word that is not ours is `other`.
fn lenient_why<'de, D: serde::Deserializer<'de>>(de: D) -> Result<Option<Why>, D::Error> {
    let value = serde_json::Value::deserialize(de)?;
    Ok(value.as_str().map(Why::from_word))
}

/// Why a start ended without the stage that a person waits for (`Record::stopped`): a CLOSED list that the code owns (`workspace::switch_timeline` says which look finds which) and that a test lists, so that
/// a row that is `done: false` says why it did not finish and not only that it did not. A start that did finish has none. A cause that a later build adds is read here as `other`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Stopped {
    /// The pane was closed, or another one took its place, before the start came to an end.
    PaneClosed,
    /// The program behind the pane was over before the Thread was up (the agent's, or the shell's in the agent's own screen): the card of the pane says how, in words that are the Thread's own and never the file's.
    AgentEnded,
    /// The Thread asked to be signed in first, and the person had not when the window stopped looking: the start waited for him.
    SignIn,
    /// The window stopped looking at a pane of this computer after `GIVE_UP` and no program of the pane (the session server, `cursio acp`) had noted anything: the line that starts the agent was
    /// never run there, or what it noted never came.
    Silent,
    /// The window stopped looking after `GIVE_UP` with the programs of the pane noting what the marks show, and the stage that ends the start never came: it was too slow, or it stood still at the last mark.
    GaveUp,
    /// None of the others: a cause of a later build.
    #[serde(other)]
    Other,
}

impl Stopped {
    pub const ALL: [Stopped; 6] = [Stopped::PaneClosed, Stopped::AgentEnded, Stopped::SignIn, Stopped::Silent, Stopped::GaveUp, Stopped::Other];

    /// The word of the file.
    pub fn word(self) -> &'static str {
        match self {
            Stopped::PaneClosed => "pane_closed",
            Stopped::AgentEnded => "agent_ended",
            Stopped::SignIn => "sign_in",
            Stopped::Silent => "silent",
            Stopped::GaveUp => "gave_up",
            Stopped::Other => "other",
        }
    }

    /// The cause of a word of the file: `other` for one that this build does not know.
    pub fn from_word(word: &str) -> Stopped {
        Stopped::ALL.into_iter().find(|stopped| stopped.word() == word).unwrap_or(Stopped::Other)
    }

    /// What the table of the doctor says after `not finished`.
    pub fn label(self) -> &'static str {
        match self {
            Stopped::PaneClosed => "the pane was closed first",
            Stopped::AgentEnded => "the program behind the pane ended first",
            Stopped::SignIn => "it was waiting for a sign-in",
            Stopped::Silent => "no program of the pane said anything",
            Stopped::GaveUp => "the last stage did not come in time",
            Stopped::Other => "for a cause that this build does not know",
        }
    }
}

/// The same for `stopped`: a word that is not ours is `other`, and a value that is no word is none.
fn lenient_stopped<'de, D: serde::Deserializer<'de>>(de: D) -> Result<Option<Stopped>, D::Error> {
    let value = serde_json::Value::deserialize(de)?;
    Ok(value.as_str().map(Stopped::from_word))
}

/// What a start that has not ended waits for next, read from the last stage that the programs of its pane noted (`Stage::awaiting`): the Thread's line of the start names it once the count has
/// begun (`chat_ui::cards::awaiting_words`), so that `Starting Claude Code… 14s` says what the fourteen seconds are spent on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Awaiting {
    /// The shell has not read the line that starts the agent yet.
    Shell,
    /// `cursio acp` has the adapter running and waits for its answer to `initialize`.
    Agent,
    /// The adapter answered and the agent is asked for a session (a new one, or the one the Thread goes back to), which it has not opened.
    Session,
    /// The agent is replaying the session's earlier messages.
    Replay,
}

/// A stage and how many milliseconds after the press it came.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Mark {
    pub stage: Stage,
    pub ms: u64,
}

/// One start, as it is kept in the file.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Record {
    /// The second of the press (seconds since 1970).
    pub at: u64,
    pub way: Way,
    /// The agent's word (`claude`, `codex`, ...): never a name that a person typed.
    pub agent: String,
    /// How the adapter was started: `direct` (its own program), `npx` (the launcher), `warm` (one that was already waiting) or empty where
    /// that is not known.
    pub how: String,
    /// The stage that ended the start came.
    pub done: bool,
    /// In the order of the time they came.
    pub marks: Vec<Mark>,
    /// Whether the press carried the earlier messages of the form it left: a row of a switch only, and none at all in the row of a new Thread or in one that a build before the key wrote.
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "lenient_carried")]
    pub carried: Option<Carried>,
    /// Why (`Why`): said with `carried`, and never without it.
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "lenient_why")]
    pub why: Option<Why>,
    /// Why the start did not finish (`Stopped`): said by the window when it stops looking, never on a row that is `done`, and none on a row that a build before the key wrote.
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "lenient_stopped")]
    pub stopped: Option<Stopped>,
    /// A start that did not finish: how many milliseconds after the press it went on until it ended. The last mark says how far it got, which is a different thing (a start whose last mark is
    /// `field_ready` at 54 ms may have been waited for a minute). None for a start that finished and for a record of a build before the key.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lived_ms: Option<u64>,
    /// The Thread was started to go back to a session (a line with `--resume`): a start of that kind has the agent's replay in it and is read apart from a new Thread.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub session: bool,
}

impl Record {
    /// What the row says of the earlier messages: both words, or none where it has no word of it (the tests read a row by it).
    #[cfg(any(test, test_support))]
    pub fn carry(&self) -> Option<(Carried, Why)> {
        self.carried.zip(self.why)
    }

    /// How long the start took from the press to its last mark.
    pub fn total(&self) -> u64 {
        self.marks.last().map_or(0, |mark| mark.ms)
    }

    /// Each stage with the milliseconds since the press and the milliseconds the stage took (since the mark before it).
    pub fn steps(&self) -> Vec<(Stage, u64, u64)> {
        let mut before = 0;
        self.marks
            .iter()
            .map(|mark| {
                let took = mark.ms.saturating_sub(before);
                before = mark.ms;
                (mark.stage, mark.ms, took)
            })
            .collect()
    }

    /// The milliseconds of a stage since the press, when it came (the tests read a record by stage).
    #[cfg(any(test, test_support))]
    pub fn ms_of(&self, stage: Stage) -> Option<u64> {
        self.marks.iter().find(|mark| mark.stage == stage).map(|mark| mark.ms)
    }
}

/// The marks of a start that is going on. Time is in milliseconds since the press; the one that reads a clock gives it.
#[derive(Clone, Debug)]
pub struct Clock {
    way: Way,
    agent: String,
    how: String,
    at: u64,
    press_unix_ms: u64,
    marks: Vec<Mark>,
    /// What the press said it carried of the earlier messages, and why (`carried`).
    carry: Option<(Carried, Why)>,
    /// Why the start did not come to its last stage, as the window said it when it stopped looking (`stopped`).
    stopped: Option<Stopped>,
    /// The Thread goes back to a session (`Record::session`).
    session: bool,
    /// How long the start went on, said by the window when it stops looking (`lived`); the record keeps it only if the start did not finish.
    lived: Option<u64>,
}

impl Clock {
    /// The press, at `press_unix_ms` (milliseconds since 1970).
    pub fn press(way: Way, agent: &str, press_unix_ms: u64) -> Clock {
        let mut clock = Clock {
            way,
            agent: agent.to_string(),
            how: String::new(),
            at: press_unix_ms / 1000,
            press_unix_ms,
            marks: Vec::new(),
            carry: None,
            stopped: None,
            session: false,
            lived: None,
        };
        clock.mark(Stage::Press, 0);
        clock
    }

    pub fn way(&self) -> Way {
        self.way
    }

    /// The press as a time of the clock of the computer, for `external` (the tests of the window feed it times of their own).
    #[cfg(any(test, test_support))]
    pub fn press_unix_ms(&self) -> u64 {
        self.press_unix_ms
    }

    /// How the adapter was started (`Record::how`).
    pub fn started_as(&mut self, how: &str) {
        self.how = how.to_string();
    }

    /// What the press carried of the earlier messages, and why (`Record::carried`, `Record::why`). The last word said is the one that stays: the press says what it thought, and the look
    /// that ends after it, where the agent was asked, says what the agent answered.
    pub fn carried(&mut self, carried: Carried, why: Why) {
        self.carry = Some((carried, why));
    }

    /// What was said of what the press carried, when something was.
    pub fn carry(&self) -> Option<(Carried, Why)> {
        self.carry
    }

    /// Says why the start is ending without its last stage (`Record::stopped`). A start that did come to its last stage keeps none of it: `finish` lets it go.
    pub fn stopped_by(&mut self, stopped: Stopped) {
        self.stopped = Some(stopped);
    }

    /// The Thread of this start goes back to a session (`Record::session`).
    pub fn goes_back_to_a_session(&mut self) {
        self.session = true;
    }

    /// The window stops looking at the start `ms` after the press. The record keeps it only where the start did not finish.
    pub fn lived(&mut self, ms: u64) {
        self.lived = Some(ms);
    }

    /// Whether a stage was marked.
    pub fn has(&self, stage: Stage) -> bool {
        self.marks.iter().any(|mark| mark.stage == stage)
    }

    /// Marks `stage` as come `ms` after the press. The first time a stage comes is its time: a second says nothing new.
    pub fn mark(&mut self, stage: Stage, ms: u64) -> bool {
        if self.has(stage) {
            return false;
        }
        let place = self.marks.partition_point(|mark| (mark.ms, mark.stage) <= (ms, stage));
        self.marks.insert(place, Mark { stage, ms });
        trace(self.way, &self.agent, stage, ms);
        true
    }

    /// Marks a stage that another program noted at `at_unix_ms` of the clock of this computer. A note from before the press (less the
    /// skew of two clocks) is of an earlier start of the pane and is let go, and so is a stamp that is too late for the skew to be added to it.
    pub fn external(&mut self, stage: Stage, at_unix_ms: u64) -> bool {
        if at_unix_ms.checked_add(SKEW_MS).is_none_or(|late| late < self.press_unix_ms) {
            return false;
        }
        // What another program noted never ends a start: the stage that does is what the window itself saw (`advance`). `cursio acp` notes
        // `ComposerReady` as well since fix209, for a Thread that no window watches, and a start that the window gave up on is not `done` by it.
        if stage == Stage::last_for(self.way) {
            return false;
        }
        // The first message, its prompt and the first row of the answer come after what the start waits for. A Thread that begins with a message (a task, a start
        // prompt) notes the first of them in the very moment it is ready, before the window's next look takes the notes: the record still ends at the composer, and
        // holds only stages that a start goes through, which a build that does not know the new words can read.
        if stage.is_of_the_first_message() {
            return false;
        }
        self.mark(stage, at_unix_ms.saturating_sub(self.press_unix_ms))
    }

    /// The record of the start. `done` is whether it ended in the stage that a person waits for.
    pub fn finish(self) -> Record {
        let done = self.has(Stage::last_for(self.way));
        // A new Thread has nothing before it to carry: its row has neither word.
        let carry = self.carry.filter(|_| self.way != Way::NewThread);
        Record {
            at: self.at,
            way: self.way,
            agent: self.agent,
            how: self.how,
            done,
            marks: self.marks,
            carried: carry.map(|(carried, _)| carried),
            why: carry.map(|(_, why)| why),
            stopped: self.stopped.filter(|_| !done),
            lived_ms: self.lived.filter(|_| !done),
            session: self.session,
        }
    }
}

/// The time of the clock of this computer, in milliseconds since 1970.
pub fn unix_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |since| since.as_millis() as u64)
}

/// Whether the trace is asked for: `CURSIO_TRACE_SWITCH=1`.
pub fn tracing() -> bool {
    std::env::var_os("CURSIO_TRACE_SWITCH").is_some_and(|value| value == "1")
}

fn trace(way: Way, agent: &str, stage: Stage, ms: u64) {
    if tracing() {
        eprintln!("cursio: switch {} {agent}: {} at {ms} ms", way.word(), stage.word());
    }
}

/// Where the records are kept.
pub fn path() -> PathBuf {
    config::data_dir().join("switch-timeline.jsonl")
}

/// Adds a record to the file, which keeps the newest `KEPT`. A line that cannot be read is let go, and so is a file that does not exist.
pub fn keep(record: &Record) -> std::io::Result<()> {
    keep_in(&path(), record)
}

/// What a file of lines holds, as text, and none for a file that cannot be read. A byte that is no UTF-8 costs the line it is in (as a line that is no record does),
/// and not the whole file: it is read as the replacement character.
fn text_of(file: &Path) -> Option<String> {
    let bytes = std::fs::read(file).ok()?;
    Some(String::from_utf8(bytes).unwrap_or_else(|error| String::from_utf8_lossy(error.as_bytes()).into_owned()))
}

pub fn keep_in(file: &Path, record: &Record) -> std::io::Result<()> {
    let text = text_of(file).unwrap_or_default();
    let mut lines: Vec<&str> = text.lines().filter(|line| serde_json::from_str::<Record>(line).is_ok()).collect();
    let new = serde_json::to_string(record).map_err(std::io::Error::other)?;
    lines.push(&new);
    let from = lines.len().saturating_sub(KEPT);
    let mut out = lines[from..].join("\n");
    out.push('\n');
    atomic_file::write_quick(file, out.as_bytes(), atomic_file::PRIVATE)
}

/// Every record of the file, the oldest first. A line that cannot be read is skipped.
pub fn read_in(file: &Path) -> Vec<Record> {
    text_of(file)
        .unwrap_or_default()
        .lines()
        .filter_map(|line| serde_json::from_str::<Record>(line).ok())
        .collect()
}

/// The last `count` records, the newest first.
pub fn last_in(file: &Path, count: usize) -> Vec<Record> {
    let mut all = read_in(file);
    all.reverse();
    all.truncate(count);
    all
}

/// The table of the doctor for `records` (the newest first): for each start its way, agent and how the adapter began, and then each stage
/// with the milliseconds since the press and the milliseconds the stage took.
pub fn table(records: &[Record]) -> String {
    if records.is_empty() {
        return "no Thread has been started here yet\n".to_string();
    }
    let mut out = String::new();
    for record in records {
        let how = if record.how.is_empty() { String::new() } else { format!(", adapter {}", record.how) };
        let back = if record.session { " (back to a session)" } else { "" };
        // The last mark of a start that did not finish says how far it got; how long it was waited for and why it ended are in the same line where the record has them.
        let end = match (record.done, record.stopped, record.lived_ms) {
            (true, ..) => String::new(),
            (false, Some(stopped), Some(lived)) => format!(", not finished after {}: {}", spoken(lived), stopped.label()),
            (false, Some(stopped), None) => format!(", not finished: {}", stopped.label()),
            (false, None, Some(lived)) => format!(", not finished after {}", spoken(lived)),
            (false, None, None) => ", not finished".to_string(),
        };
        out.push_str(&format!("{}{back}, {}{how}: {} ms{end}\n", record.way.label(), record.agent, record.total()));
        out.push_str(&format!("  {:<28} {:>11} {:>8}\n", "stage", "since press", "took"));
        for (stage, since, took) in record.steps() {
            out.push_str(&format!("  {:<28} {:>8} ms {:>5} ms\n", stage.label(), since, took));
        }
    }
    out
}

/// A time of the table in the words of a person: `540 ms` under a second, else the seconds to a tenth.
fn spoken(ms: u64) -> String {
    if ms < 1000 { format!("{ms} ms") } else { format!("{}.{} s", ms / 1000, ms % 1000 / 100) }
}

/// What the doctor says of the last starts, ready to print.
pub fn doctor_text() -> String {
    format!("Thread starts (the last {SHOWN}, newest first)\n{}", table(&last_in(&path(), SHOWN)))
}

/// Where a pane's notes are kept.
pub fn notes_dir() -> PathBuf {
    config::data_dir().join("switch-marks")
}

/// A line of a pane's file of notes: a stage that came, or how the adapter was started.
#[derive(Serialize, Deserialize)]
#[serde(untagged)]
enum Line {
    Stage {
        stage: Stage,
        /// Milliseconds since 1970.
        at: u64,
    },
    How {
        how: String,
    },
}

/// What a pane's file of notes held.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Taken {
    /// Each stage that was noted, with the time of the clock of this computer in milliseconds since 1970.
    pub stages: Vec<(Stage, u64)>,
    /// How the adapter was started (`Record::how`), when it was said.
    pub how: Option<String>,
}

fn notes_file(dir: &Path, pane: u32) -> PathBuf {
    dir.join(format!("{pane}.jsonl"))
}

/// A program of the pane (the server that types the line, `cursio acp`) says what it saw: `stage` came at `at_unix_ms`. It is not an
/// error that it cannot be written: a start is no worse for a clock that is not kept.
pub fn note(pane: u32, stage: Stage, at_unix_ms: u64) {
    notes(pane, &[(stage, at_unix_ms)]);
}

/// Several notes in one write.
pub fn notes(pane: u32, stages: &[(Stage, u64)]) {
    if tracing() {
        for (stage, at) in stages {
            eprintln!("cursio: switch note of pane {pane}: {} at {at}", stage.word());
        }
    }
    let _ = note_in(&notes_dir(), pane, stages, None);
}

/// How many bytes of notes the programs of the pane have written so far. A note is a line, so it grows as a stage comes, and the window
/// tells a start that moves from one that stands still by it (`workspace/switch_cover.rs`, `Progress`).
pub fn notes_len(pane: u32) -> u64 {
    #[cfg(any(test, test_support))]
    NOTES_ASKED.with(|asked| asked.set(asked.get() + 1));
    std::fs::metadata(notes_file(&notes_dir(), pane)).map_or(0, |meta| meta.len())
}

#[cfg(any(test, test_support))]
thread_local! {
    /// How many times a test's thread asked for the size of a pane's notes: what a window test counts to tell what a round of looks at the starts asks of the disk.
    pub static NOTES_ASKED: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// When the folder of the notes last changed, or none when there is no such folder. A pane's notes are written by putting a new file in the folder in the place of the old one, which changes the time of the
/// folder, so a window that follows two hundred starts asks for this once in a round of looks, and for the size of a pane's notes (`notes_len`) only when this has changed since it asked.
pub fn notes_stamp() -> Option<std::time::SystemTime> {
    std::fs::metadata(notes_dir()).and_then(|meta| meta.modified()).ok()
}

/// Says how the adapter of the pane was started: `direct`, `npx` or `warm`.
pub fn note_how(pane: u32, how: &str) {
    if tracing() {
        eprintln!("cursio: switch note of pane {pane}: adapter {how}");
    }
    let _ = note_in(&notes_dir(), pane, &[], Some(how));
}

pub fn note_in(dir: &Path, pane: u32, stages: &[(Stage, u64)], how: Option<&str>) -> std::io::Result<()> {
    let file = notes_file(dir, pane);
    let old = text_of(&file).unwrap_or_default();
    let mut lines: Vec<String> = old.lines().map(str::to_string).collect();
    for &(stage, at) in stages {
        lines.push(serde_json::to_string(&Line::Stage { stage, at }).map_err(std::io::Error::other)?);
    }
    if let Some(how) = how {
        lines.push(serde_json::to_string(&Line::How { how: how.to_string() }).map_err(std::io::Error::other)?);
    }
    let from = lines.len().saturating_sub(MOST_NOTES);
    let mut out = lines[from..].join("\n");
    out.push('\n');
    atomic_file::write_quick(&file, out.as_bytes(), atomic_file::PRIVATE)?;
    forget_old(dir, NOTES_KEPT);
    Ok(())
}

/// The notes of a pane, and the file is gone: what the window reads when a start ends.
pub fn take(pane: u32) -> Taken {
    take_in(&notes_dir(), pane)
}

/// The last stage that the programs of a pane noted in `dir` and when (milliseconds since 1970), with the file left as it is: what `agent explain`
/// says of a Thread that is on its way up, and of a helper that no window took the notes of (fix209). The last is the one with the latest time,
/// and of two at the same millisecond the one that a start goes through later.
pub fn last_note_in(dir: &Path, pane: u32) -> Option<(Stage, u64)> {
    let text = text_of(&notes_file(dir, pane))?;
    text.lines()
        .filter_map(|line| serde_json::from_str::<Line>(line).ok())
        .filter_map(|line| match line {
            Line::Stage { stage, at } => Some((at, stage)),
            Line::How { .. } => None,
        })
        .max()
        .map(|(at, stage)| (stage, at))
}

/// Whether the shell of a pane was slow to start, as the notes of the pane say it: `Some(true)` once the server noted `ShellSlow`, `Some(false)` once it noted
/// `ShellUp`, and none while it has noted neither (the wait for the shell is not over, or the pane is another computer's). The file is left as it is: the
/// window asks while the start goes on, and takes the notes when it ends (`take`).
pub fn shell_was_slow(pane: u32) -> Option<bool> {
    shell_was_slow_in(&notes_dir(), pane)
}

/// What the start of a pane waits for now, by the last stage that the programs of the pane noted (`Stage::awaiting`): the shell while nothing has been noted yet, and none once the agent is up.
/// The file is left as it is, as `shell_was_slow` leaves it. A pane of another computer has no notes here, and the window does not ask for it.
pub fn awaiting(pane: u32) -> Option<Awaiting> {
    awaiting_in(&notes_dir(), pane)
}

pub fn awaiting_in(dir: &Path, pane: u32) -> Option<Awaiting> {
    match last_note_in(dir, pane) {
        None => Some(Awaiting::Shell),
        Some((stage, _)) => stage.awaiting(),
    }
}

pub fn shell_was_slow_in(dir: &Path, pane: u32) -> Option<bool> {
    let text = text_of(&notes_file(dir, pane))?;
    text.lines().filter_map(|line| serde_json::from_str::<Line>(line).ok()).find_map(|line| match line {
        Line::Stage { stage: Stage::ShellSlow, .. } => Some(true),
        Line::Stage { stage: Stage::ShellUp, .. } => Some(false),
        _ => None,
    })
}

pub fn take_in(dir: &Path, pane: u32) -> Taken {
    let file = notes_file(dir, pane);
    let text = text_of(&file).unwrap_or_default();
    let _ = std::fs::remove_file(&file);
    let mut taken = Taken::default();
    for line in text.lines().filter_map(|line| serde_json::from_str::<Line>(line).ok()) {
        match line {
            Line::Stage { stage, at } => taken.stages.push((stage, at)),
            Line::How { how } => taken.how = Some(how),
        }
    }
    taken
}

/// Takes away the files of notes that nobody took in `kept`: a pane that was closed before its start ended.
fn forget_old(dir: &Path, kept: Duration) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let old = entry.metadata().and_then(|meta| meta.modified()).ok().and_then(|at| at.elapsed().ok()).is_some_and(|age| age > kept);
        if old {
            let _ = std::fs::remove_file(entry.path());
        }
    }
}

#[cfg(test)]
#[path = "switch_timeline_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "switch_timeline_shell_tests.rs"]
mod shell_tests;

#[cfg(test)]
#[path = "switch_timeline_damage_tests.rs"]
mod damage_tests;

#[cfg(test)]
#[path = "switch_timeline_carry_tests.rs"]
mod carry_tests;

#[cfg(test)]
#[path = "switch_timeline_stopped_tests.rs"]
mod stopped_tests;

#[cfg(test)]
#[path = "switch_timeline_lived_tests.rs"]
mod lived_tests;
