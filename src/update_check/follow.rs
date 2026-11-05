//! What the row of an agent's update says while the update that `Update` typed goes on, and how it ends (build139): the part of
//! `workspace/agent_update.rs` that needs no window. That file watches the tab; this one says what a sight of the tab means and in which words.
//!
//! `Update` types the agent's own update line into a tab of its own and leaves it there, for the person to run (or, with the switch
//! `agent_update_return` on, runs it). Nothing here runs anything. A tab says three plain facts, and every one is read as it is said and
//! never guessed from a clock: which program is in front of its shell, that its shell told a command is over (`OSC 133`, `marks.rs`: a
//! shell that does not say it has the first only), and that the pane's own program ended. A tab that is closed is a fourth, which the window
//! knows by itself. When the line is over the agent's version is read again, the way the first check read it (`agents::read_again`), and
//! `ending` says in one word what that came to.

use std::time::Duration;

/// The longest that a tab is waited in, each time: for the person's Return after the line was typed, and for the line to end once a program
/// of it was seen running. Past it the row stops saying that the update goes on, and sends the person to the tab (a line that waits for an
/// answer, or a program that hangs, must not leave a row that says `Updating` for ever).
pub const BOUND: Duration = Duration::from_secs(10 * 60);

/// What is in front in the tab: its shell at the prompt, or a program that the shell started.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Front {
    Shell,
    Program,
}

impl Front {
    /// What a pane says runs in it, by the name that the tab and the rail use (`procinfo`).
    pub fn of(process: &str) -> Front {
        if crate::procinfo::is_shell(process) { Front::Shell } else { Front::Program }
    }
}

/// What was seen of the tab that the update runs in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Seen {
    /// What is in front now.
    Front(Front),
    /// The shell said that a command it ran is over.
    Command,
    /// The pane's own program, its shell, ended.
    Ended,
}

/// How an update that was followed ended, when it did not go on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Ending {
    /// The line ended and the agent's version is another one: this is the one it is on now.
    Took { now: String },
    /// The line ended and the agent is on the version it was on.
    DidNotTake { still: String },
    /// The line ended and the version could not be read again: why, in the words of `io_words` or of `agents`.
    Unread { why: String },
    /// Ten minutes went by and the line had not ended (`BOUND`).
    NotEnded,
    /// The tab was closed, or its shell ended before the line ran.
    Closed,
}

/// How far the update has got.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Stage {
    /// The line was typed, and only the shell has been seen: it waits for Return, or it has only just been run.
    Typed,
    /// A program of the tab was seen in front of the shell: the line runs.
    Running,
    /// The line is over, and the agent's version is being read again (off the window's thread).
    Reading,
    /// It is over, as `Ending` says.
    Over(Ending),
}

impl Stage {
    /// What a sight of the tab makes of the stage. A shell at its prompt is not an end until a program has been seen (the shell of a new tab is
    /// still starting); after that the shell coming back is one, and so is the shell's own report that its command is over, which is the only
    /// word of a line that failed at once. A tab whose own program ended while a program of it was seen ends the line as well. A line that
    /// ended is read, and a stage that is read or over stays.
    pub fn after(self, seen: Seen) -> Stage {
        match (self, seen) {
            (Stage::Typed, Seen::Front(Front::Program)) => Stage::Running,
            (Stage::Typed, Seen::Ended) => Stage::Over(Ending::Closed),
            (Stage::Typed | Stage::Running, Seen::Command) | (Stage::Running, Seen::Ended | Seen::Front(Front::Shell)) => Stage::Reading,
            (stage, _) => stage,
        }
    }

    /// Whether the update is going on: the line runs or its end is being read, and the row says so.
    pub fn is_going(&self) -> bool {
        matches!(self, Stage::Running | Stage::Reading)
    }

    /// Whether it is over, whichever way.
    pub fn is_over(&self) -> bool {
        matches!(self, Stage::Over(_))
    }

    /// What the row says instead of the versions, in the words of the window; none where the row says what it always did.
    pub fn sentence(&self) -> Option<String> {
        match self {
            Stage::Typed => None,
            Stage::Running | Stage::Reading => Some(UPDATING.to_string()),
            Stage::Over(Ending::Took { now }) => Some(now_on(now)),
            Stage::Over(Ending::DidNotTake { still }) => Some(still_on(still)),
            Stage::Over(Ending::Unread { why }) => Some(could_not_read(why)),
            Stage::Over(Ending::NotEnded) => Some(NOT_ENDED.to_string()),
            Stage::Over(Ending::Closed) => Some(CLOSED.to_string()),
        }
    }

    /// Whether the row has its `Update` button: not while the line runs, which a second press would run again in a tab of its own, and not
    /// while it says that the agent is on a new version (there is nothing left to press until the person has seen that).
    pub fn has_button(&self) -> bool {
        !self.is_going() && !matches!(self, Stage::Over(Ending::Took { .. }))
    }
}

/// What the end of the line came to, from the version the row showed when `Update` was pressed (`before`, none where the record did not
/// know it) and what the second reading of the agent's version said. A version that is another one is `Took`, whichever way it moved; a row
/// that did not know its version never says that the update did not take.
pub fn ending(before: Option<&str>, read: Result<String, String>) -> Ending {
    match read {
        Err(why) => Ending::Unread { why },
        Ok(now) if before == Some(now.as_str()) => Ending::DidNotTake { still: now },
        Ok(now) => Ending::Took { now },
    }
}

/// The row while the line runs. The real ellipsis, as the other words of the window that say something goes on.
pub const UPDATING: &str = "Updating\u{2026}";
/// The row when ten minutes went by (`BOUND`).
pub const NOT_ENDED: &str = "Update did not end: look at the tab";
/// The row when the tab is gone.
pub const CLOSED: &str = "The tab was closed";

/// The row when the agent's version changed.
pub fn now_on(version: &str) -> String {
    format!("Now on {version}")
}

/// The row when it did not.
pub fn still_on(version: &str) -> String {
    format!("Still on {version}: it did not take")
}

/// The row when the version could not be read: `why` is a reason in lower case with no full stop (`io_words::why`, or the words of `agents`).
pub fn could_not_read(why: &str) -> String {
    format!("The version could not be read: {why}")
}

/// Whether a line is only plain words, so that pressing Return after it runs what it says and nothing else: letters and digits, single
/// spaces, and `- _ . / @ : = + , %` after the first word, which is the program and begins with a letter or a digit (so that it is not an
/// assignment, a path out of the folder, a job or a built-in of a shell). Anything that a shell takes for more than a word (a quote, `;`, `&`,
/// `|`, `<`, `>`, `$`, a backtick, a backslash, `( ) { } [ ] * ? ! # ~`, a newline, a tab, a second space, a sign outside ASCII, a word that
/// begins with `=`) makes it no line to run unseen: the line is typed and Return is the person's.
pub fn is_plain(line: &str) -> bool {
    const LONGEST: usize = 200;
    if line.is_empty() || line.len() > LONGEST {
        return false;
    }
    let mut words = line.split(' ');
    let Some(program) = words.next() else { return false };
    if !program.starts_with(|sign: char| sign.is_ascii_alphanumeric()) || !program.chars().all(|sign| sign.is_ascii_alphanumeric() || matches!(sign, '-' | '_' | '.')) {
        return false;
    }
    // A word that begins with `=` is a path to a program in zsh (`=ls`), so it is no plain word either.
    words.all(|word| {
        !word.is_empty() && !word.starts_with('=') && word.chars().all(|sign| sign.is_ascii_alphanumeric() || matches!(sign, '-' | '_' | '.' | '/' | '@' | ':' | '=' | '+' | ',' | '%'))
    })
}
