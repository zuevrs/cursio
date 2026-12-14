//! What the row of an agent's update says while the update that `Update` typed goes on, and how it ends (build139): the part of
//! `workspace/agent_update.rs` that needs no window. That file watches the tab; this one says what a sight of the tab means and in which words.
//!
//! `Update` types the agent's own update line into a tab of its own and leaves it there, for the person to run (or, with the switch
//! `agent_update_return` on, runs it). Nothing here runs anything. A tab says three plain facts, and every one is read as it is said and
//! never guessed from a clock: which program is in front of its shell, that its shell told a command is over (`OSC 133`, `marks.rs`: a
//! shell that does not say it has the first only), and that the pane's own program ended. A tab that is closed is a fourth, which the window
//! knows by itself. A shell that does not say its commands are over cannot tell a line that ended before the server's look at the front (700 ms)
//! from a line that waits for Return, and for that case alone the tab says a fifth thing, read from what it printed and not from a mark: it printed,
//! went quiet for `QUIET`, and shows the shell's prompt again under the line (`PromptBack`, `prompt_is_back`; b917). When the line is over the
//! agent's version is read again, the way the first check read it (`agents::read_again`), and `ending` says in one word what that came to.
//!
//! No sight of a tab is certain, and when its end is missed nothing else looks, so the row does not rest on the tab alone: for the `BOUND` after
//! `Update` the program is also asked for its own version every `POLL_EVERY`, and a version that is another one ends the update at once, whatever the
//! tab was seen to do (`poll_took`).

use std::time::Duration;

/// The longest that a tab is waited in, each time: for the person's Return after the line was typed, and for the line to end once a program
/// of it was seen running. Past it the row stops saying that the update goes on, and sends the person to the tab (a line that waits for an
/// answer, or a program that hangs, must not leave a row that says `Updating` for ever).
pub const BOUND: Duration = Duration::from_secs(10 * 60);

/// How long a tab that printed must then print nothing before its screen is read for the shell's prompt (`prompt_is_back`): the five seconds that
/// the server waits before it calls a typed line over (`START_GRACE` in `server.rs`), far past its look at the front every 700 ms. A program that
/// runs long enough to be seen in front has been seen by then and the stage is no more `Typed`, so what is quiet with its prompt back is a line that
/// ended between two looks (b917).
pub const QUIET: Duration = Duration::from_secs(5);

/// How often the tab of a line that was typed is looked at for its silence: one cheap reading of how long it printed nothing, and the screen only
/// when it has been quiet for `QUIET` (`is_to_be_read`).
pub const WATCH_EVERY: Duration = Duration::from_secs(1);

/// How often the agent's own version is read while an update is followed (`poll_took`): one reading at a time, and the next one begins this long after the
/// last one ended, so a program is started once in this time and never in a burst. The tab is only as good as what was seen of it (a shell that says nothing
/// of its commands, a prompt that is not known, a tab closed early), and when its end is missed nothing else looks: the program's own word is what the row
/// can always rest on.
pub const POLL_EVERY: Duration = Duration::from_secs(20);

/// How many readings the poll makes: one each `POLL_EVERY` for the `BOUND` after `Update`, and then it stops.
pub const POLLS: u32 = (BOUND.as_secs() / POLL_EVERY.as_secs()) as u32;

/// How many rows of the end of the tab are read for the prompt: the line that was typed, and what the shell said under it.
pub const READ_ROWS: usize = 40;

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
    /// The tab printed, then printed nothing for `QUIET`, and its screen shows the shell's prompt again under the line that was typed
    /// (`prompt_is_back`): the line ran and ended too fast for a look at the front to see it, in a shell that says nothing of its commands
    /// (b917). It is the sight of the tab that has no mark to give, and it is never made of a program that is in front.
    PromptBack,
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
    /// Ten minutes went by with the line only typed: nobody pressed Return in the tab (`BOUND`, b916). It stood in silence and is dropped, and the row
    /// says so once, instead of going back to its versions as though nothing was tried.
    NotRun,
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
    /// word of a line that failed at once. A shell that says nothing of its commands has neither, and a line of it that ends before the look at
    /// the front is told only by the quiet of the tab with its prompt back (`PromptBack`), and only while the line was never seen in front: a
    /// program that is in front and prints nothing is still running. A tab whose own program ended while a program of it was seen ends the line
    /// as well. A line that ended is read, and a stage that is read or over stays.
    pub fn after(self, seen: Seen) -> Stage {
        match (self, seen) {
            (Stage::Typed, Seen::Front(Front::Program)) => Stage::Running,
            (Stage::Typed, Seen::Ended) => Stage::Over(Ending::Closed),
            (Stage::Typed | Stage::Running, Seen::Command) | (Stage::Typed, Seen::PromptBack) | (Stage::Running, Seen::Ended | Seen::Front(Front::Shell)) => {
                Stage::Reading
            }
            (stage, _) => stage,
        }
    }

    /// Whether it is over, whichever way.
    pub fn is_over(&self) -> bool {
        matches!(self, Stage::Over(_))
    }

    /// What the row says instead of the versions, in the words of the window; none where the row says what it always did.
    pub fn sentence(&self) -> Option<String> {
        match self {
            Stage::Typed => None,
            Stage::Running | Stage::Reading => Some(tr!(UPDATING).to_string()),
            Stage::Over(Ending::Took { now }) => Some(now_on(now)),
            Stage::Over(Ending::DidNotTake { still }) => Some(still_on(still)),
            Stage::Over(Ending::Unread { why }) => Some(could_not_read(why)),
            Stage::Over(Ending::NotEnded) => Some(tr!(NOT_ENDED).to_string()),
            Stage::Over(Ending::Closed) => Some(tr!(CLOSED).to_string()),
            Stage::Over(Ending::NotRun) => Some(tr!(NOT_RUN).to_string()),
        }
    }

    /// How the row stands at this stage, for the pages that are told it (`Status`); none while the line only waits for Return, where the row says what it always did.
    pub fn status(&self) -> Option<Status> {
        match self {
            Stage::Typed => None,
            Stage::Running | Stage::Reading => Some(Status::Going),
            Stage::Over(Ending::Took { .. }) => Some(Status::Took),
            // The line ended in the tab and left the agent where it was: that version is not offered again, so the button that stays is the Terminal's, as for a line that ended so in the window.
            Stage::Over(Ending::DidNotTake { .. }) => Some(Status::NeedsYou),
            Stage::Over(Ending::Unread { .. } | Ending::NotEnded | Ending::Closed | Ending::NotRun) => Some(Status::Failed),
        }
    }

    /// Whether the row has its `Update` button: not while the line runs, which a second press would run again in a tab of its own, and not
    /// while it says that the agent is on a new version (there is nothing left to press until the person has seen that). A line that waits for Return says nothing, and the row keeps its button.
    pub fn has_button(&self) -> bool {
        self.status().is_none_or(Status::has_button)
    }
}

/// How the update of an agent stands, as the pages that are told of it have it (`Said`): the one thing that they decide from, the word of the row, whether it has a button and what that button opens.
/// The words of a row are in the language of the window and are only drawn for it; nothing reads them to find out what the row is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    /// The line runs, or its end is being read.
    Going,
    /// `Update all` has another agent at work and this one is next in the line.
    Waits,
    /// It took: the agent is on another version, which the words say.
    Took,
    /// The line left the agent where it was, failed where the window ran it, or needs the person: what the row offers is the Terminal.
    NeedsYou,
    /// What the tab did could not be told to the end (the version could not be read, ten minutes went by, the tab was closed, nobody ran the line): the row keeps the press that runs it again.
    Failed,
}

impl Status {
    /// Whether the row has a button: not while the line runs or waits for its turn, and not while it says that the agent is on a new version.
    pub fn has_button(self) -> bool {
        matches!(self, Status::NeedsYou | Status::Failed)
    }

    /// Whether that button opens the update in a Terminal (`Open in Terminal`), as the row of an update that needs the person has it, and not the update itself (`Update`).
    pub fn opens_a_terminal(self) -> bool {
        self == Status::NeedsYou
    }
}

/// What the row of an agent says of its update, as the Agents page and the Updates page of Settings are told it (b918): the words that the row has in place of the versions and how the update stands
/// (`Status`: the word of the row, and whether it has its `Update` or the Terminal's button, are read from that). The words come from the functions that make the notice's list say them
/// (`Stage::sentence`), so that the pages and the list never say different things.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Said {
    /// The key of the agent's card.
    pub key: &'static str,
    /// What the row says in the language that the window spoke when it made them; they say, and nothing is decided from them.
    pub words: String,
    pub status: Status,
}

impl Said {
    /// What the follow of the agent with this key says at this stage; none while the line only waits for Return, where the row says what it always did.
    pub fn of(key: &'static str, stage: &Stage) -> Option<Said> {
        Some(Said { key, words: stage.sentence()?, status: stage.status()? })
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

/// What one reading of the poll says: the version the agent is on now, when it is another one than the row showed (`Took`, whichever way it moved), and
/// nothing otherwise. A poll never says that an update did not take (the tab's sights and the bound say that), a reading that failed says nothing (an update
/// moves the program for a moment, and the next reading looks again), and a row that did not know its version has nothing to compare with.
pub fn poll_took(before: Option<&str>, read: Result<String, String>) -> Option<String> {
    before?;
    match ending(before, read) {
        Ending::Took { now } => Some(now),
        _ => None,
    }
}

/// Whether the screen of the tab is to be read now: it printed nothing for `quiet` (`QUIET`, or less in a test), and it was not read for this quiet
/// yet. `read` remembers that, and is put back when the tab prints again, so the screen is read once for each quiet and never many times a second.
pub fn is_to_be_read(silent: Duration, quiet: Duration, read: &mut bool) -> bool {
    if silent < quiet {
        *read = false;
        return false;
    }
    !std::mem::replace(read, true)
}

/// Whether the shell's prompt is on the screen again under the line that was typed, from the end of the tab as text (`Terminal::tail_text`: the rows
/// that have something in them, the last at the bottom). The line is looked for on the last row that holds it, and the prompt is back when a row
/// with something in it stands under that row: Return moved the shell to a new row, the line ran, and what it printed and its next prompt came
/// after. A line that waits for Return has nothing under it, whatever else was typed on its row; a line that is not on the screen (the shell is
/// still starting, an edit changed it, a narrow pane split it) is no sight, and neither are rows with nothing in them.
pub fn prompt_is_back(tail: &str, line: &str) -> bool {
    let rows: Vec<&str> = tail.lines().collect();
    let Some(at) = rows.iter().rposition(|row| row.contains(line)) else { return false };
    rows[at + 1..].iter().any(|row| !row.trim().is_empty())
}

/// The row while the line runs. The real ellipsis, as the other words of the window that say something goes on. This and the three rows below are the English
/// keys of their words, which `Stage::sentence` asks for.
pub const UPDATING: &str = tr_const!("Updating\u{2026}");
/// The row of an agent that `Update all` has not come to yet: the word that the list says at its end (`Tail::Waiting`), which the page says in its own place too.
pub const WAITS: &str = tr_const!("Waiting");
/// The row when ten minutes went by (`BOUND`).
pub const NOT_ENDED: &str = tr_const!("Update did not end: look at the tab");
/// The row when the tab is gone.
pub const CLOSED: &str = tr_const!("The tab was closed");
/// The row when the line was typed and nobody ran it in ten minutes (`BOUND`, b916).
pub const NOT_RUN: &str = tr_const!("The update line was not run");

/// The row when the agent's version changed.
pub fn now_on(version: &str) -> String {
    tr_f!("Now on {version}", version = version)
}

/// The row when it did not.
pub fn still_on(version: &str) -> String {
    tr_f!("Still on {version}: it did not take", version = version)
}

/// The row when the version could not be read: `why` is a reason in lower case with no full stop (`io_words::why`, or the words of `agents`).
pub fn could_not_read(why: &str) -> String {
    tr_f!("The version could not be read: {why}", why = why)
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
