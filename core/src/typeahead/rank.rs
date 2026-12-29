//! The choice: of the commands that begin with what is typed, the one that is most likely to be wanted next, or none.
//!
//! The rules, each with its reason, and each pinned by a test in `tests/rules.rs` (the table of twelve typed beginnings,
//! against what the window offered before, is `tests/twelve.rs`):
//!
//! 1. THE FOLDER FIRST. A command that was run in the folder the prompt is in comes before every other, since where a
//!    command was run is the best sign of where it is wanted: `cargo test` in one project and `docker compose up` in
//!    another, `cd` to the folders that are below this one. (Warp does the same: its changelog says autosuggestions
//!    "prioritize commands from history that were executed in the current directory".)
//! 2. THEN HOW OFTEN AND HOW RECENTLY, in one number. A run counts for 4 when it was in the last week, 2 in the last month,
//!    1 in the last 90 days, and is forgotten after that, so a command that is run every day wins over one that was run
//!    more times last spring. Where the shell's file is all there is (a folder where nothing was run yet), it is the number
//!    of times the shell's file has the line, and the later one of two that were run as often.
//! 3. NEVER A COMMAND THAT FAILED, where that is known: the latest outcome that the pane heard of the line (in this folder,
//!    when it heard of it here) was a failure. A `cargo test` that is red is not what is wanted next; it is what was just
//!    fixed. A command stopped on purpose (Ctrl-C and the like) did not fail, and one whose end was never heard is not
//!    known to have.
//! 4. A ONE-OFF TAIL ONLY WHERE IT WAS RUN LATELY. A line that has an id, a hash, a number, an address or a message in the
//!    part that is not typed yet (`omp --resume 01a164ee-...`, `docker logs 4f3c2b1a9d8e`, `git commit -m "fix the typo in
//!    the readme"`) was made for one run. It is offered only in a folder where that same line was run in the last week.
//! 5. NOT FOR A FEW LETTERS UNLESS IT IS OFTEN TYPED. After one or two letters nearly every command is a candidate and a
//!    guess is a distraction at every key, so a line is offered only if it was run at least `OFTEN` times.
//! 6. NEVER A SECRET: a line that looks like one (`secret`) is never offered, wherever it came from.
//! 7. THE LINE ITSELF IS NOT THE REST: only a command that is longer than what is typed is offered.
//! 8. A COMMAND THAT DELETES OR KILLS IS OFFERED ONLY WHERE IT WAS RUN. `rm -rf target` is right in the project that has a
//!    `target` and a loss anywhere else, and one key takes it and one more runs it. So a line whose command is `rm`,
//!    `rmdir`, `unlink`, `shred`, `dd`, `kill`, `killall` or `pkill` (after `sudo` and `NAME=value` words) is offered
//!    only in a folder where that same line was run in the last 90 days.

use super::{secret, tail, Run};
use std::cmp::Reverse;
use std::collections::HashMap;

/// After this many letters or fewer, a line is offered only if it is `OFTEN` run.
pub const FEW_LETTERS: usize = 2;

/// How many runs make a command "often typed", for what is offered after only a few letters.
pub const OFTEN: u32 = 5;

/// How many days back a run of Cursio's own counts at all.
pub const RECENT_DAYS: u64 = 90;

/// How many days back a run in this folder makes a one-off tail worth offering.
pub const LATELY_DAYS: u64 = 7;

const DAY_MS: u64 = 86_400_000;

/// The statuses of a command that was stopped, not one that failed: hang-up, interrupt (Ctrl-C), quit, terminate, and the
/// shell's own 148 for a job that was suspended (Ctrl-Z).
const STOPPED_ON_PURPOSE: [i32; 5] = [129, 130, 131, 143, 148];

/// What the choice is made from.
pub struct Evidence<'a> {
    /// The commands of the shell's file, the latest first, each once.
    pub shell: &'a [String],
    /// How many times each of them is in the shell's file.
    pub counts: &'a HashMap<String, u32>,
    /// The runs that Cursio has seen, the oldest first.
    pub runs: &'a [Run],
    /// The folder the prompt is in, when it is known.
    pub folder: Option<&'a str>,
    /// Now, in milliseconds since the epoch.
    pub now: u64,
}

/// Where what is offered comes from, as the hint says it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Why {
    /// The line was run in this folder, this many times in the last 90 days.
    Folder { times: u32 },
    /// It is in the shell's history, or was run in another folder.
    History,
}

/// What is offered after what is typed, and why.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hint {
    pub rest: String,
    pub why: Why,
}

/// A command that is a candidate, and what is known of it.
struct Cand<'a> {
    line: &'a str,
    /// Where it is in the shell's file, the latest being 1. A command that only Cursio has seen was run since the file was
    /// written, which makes it newer than all of them: 0.
    place: usize,
    /// How many times the shell's file has it.
    in_file: u32,
    /// How many runs of Cursio's own there are in the last 90 days, anywhere, and here.
    runs: u32,
    here: u32,
    /// The runs here, weighed by how long ago, and the time of the last.
    weight_here: u32,
    last_here: u64,
    /// The latest outcome that was heard, anywhere and here: whether it failed.
    failed: Option<bool>,
    failed_here: Option<bool>,
}

impl<'a> Cand<'a> {
    fn new(line: &'a str) -> Cand<'a> {
        Cand {
            line,
            place: 0,
            in_file: 0,
            runs: 0,
            here: 0,
            weight_here: 0,
            last_here: 0,
            failed: None,
            failed_here: None,
        }
    }

    /// How often it was run, as far as anyone knows: the shell's file and Cursio's runs say the same runs, so the larger of
    /// the two is the count, not the sum.
    fn times(&self) -> u32 {
        self.in_file.max(self.runs)
    }

    /// Greater is better.
    fn score(&self) -> (u32, u64, u32, Reverse<usize>, Reverse<&'a str>) {
        (self.weight_here, self.last_here, self.times(), Reverse(self.place), Reverse(self.line))
    }

    /// Whether the latest outcome that was heard of it was a failure: here, when it was heard here.
    fn has_failed(&self) -> bool {
        self.failed_here.or(self.failed).unwrap_or(false)
    }
}

/// A status that is a failure: not zero, and not a command that was stopped on purpose.
pub fn failed(exit: i32) -> bool {
    exit != 0 && !STOPPED_ON_PURPOSE.contains(&exit)
}

/// The commands that remove or end something, whose line is only right where it was run (rule 8).
const DESTROYS: [&str; 8] = ["rm", "rmdir", "unlink", "shred", "dd", "kill", "killall", "pkill"];

/// The words that may stand before a command and are not it.
const BEFORE_A_COMMAND: [&str; 6] = ["sudo", "doas", "command", "time", "nohup", "env"];

/// Whether the command of a line is one that removes or ends something: its first word that is not `sudo`, a setting such as
/// `NAME=value`, or one of the few words that stand before a command, with the folders of its path taken off (`/bin/rm`).
fn destroys(line: &str) -> bool {
    let command = line
        .split_whitespace()
        .find(|word| !BEFORE_A_COMMAND.contains(word) && !word.contains('='))
        .map(crate::os_paths::last_part);
    command.is_some_and(|command| DESTROYS.contains(&command))
}

/// What a run weighs by how long ago it was.
fn weight(age_days: u64) -> u32 {
    match age_days {
        0..=6 => 4,
        7..=29 => 2,
        _ => 1,
    }
}

/// Whether `line` is a command that is longer than `typed` and begins with it, and is one to be typed out for someone: it
/// has no control character in it.
fn begins(line: &str, typed: &str) -> bool {
    line.len() > typed.len() && line.starts_with(typed) && !line.chars().any(char::is_control)
}

/// Whether two paths say the same folder: a slash at the end and the `/private` that this Mac puts in front of `/tmp`,
/// `/var` and `/etc` are not a difference, and neither is what Windows reads alike (the case of the letters, the slash that leans the
/// other way and the `\\?\` of a real path: `os_fs::same_place`), for two shells do not spell a folder as one.
pub fn same_folder(a: &str, b: &str) -> bool {
    fn plain(path: &str) -> &str {
        let path = path.trim_end_matches(crate::os_paths::separators());
        for root in ["/tmp", "/var", "/etc"] {
            if let Some(rest) = path.strip_prefix("/private")
                && rest.starts_with(root)
            {
                return rest;
            }
        }
        path
    }
    let (a, b) = (plain(a), plain(b));
    a == b || crate::os_fs::same_place(std::path::Path::new(a), std::path::Path::new(b))
}

/// The one command to offer after `typed`, if any is likely enough to be wanted.
pub fn pick(typed: &str, evidence: &Evidence<'_>) -> Option<Hint> {
    if typed.is_empty() {
        return None;
    }
    let few = typed.chars().count() <= FEW_LETTERS;
    let since = evidence.now.saturating_sub(RECENT_DAYS * DAY_MS);
    let lately = evidence.now.saturating_sub(LATELY_DAYS * DAY_MS);

    let mut found: Vec<Cand<'_>> = Vec::new();
    let mut at: HashMap<&str, usize> = HashMap::new();
    for (place, line) in evidence.shell.iter().enumerate() {
        if begins(line, typed) {
            let mut cand = Cand::new(line);
            cand.place = place + 1;
            cand.in_file = evidence.counts.get(line.as_str()).copied().unwrap_or(1);
            at.insert(line.as_str(), found.len());
            found.push(cand);
        }
    }
    for run in evidence.runs {
        if run.at < since || !begins(&run.line, typed) {
            continue;
        }
        let index = *at.entry(run.line.as_str()).or_insert_with(|| {
            found.push(Cand::new(&run.line));
            found.len() - 1
        });
        let cand = &mut found[index];
        cand.runs += 1;
        let here = evidence.folder.is_some_and(|folder| same_folder(folder, &run.folder));
        if here {
            cand.here += 1;
            cand.weight_here += weight(evidence.now.saturating_sub(run.at) / DAY_MS);
            cand.last_here = cand.last_here.max(run.at);
        }
        if let Some(code) = run.exit {
            cand.failed = Some(failed(code));
            if here {
                cand.failed_here = Some(failed(code));
            }
        }
    }

    found.retain(|cand| {
        let too_rare_for_so_short_a_start = few && cand.times() < OFTEN;
        !(cand.has_failed() || too_rare_for_so_short_a_start)
    });
    found.sort_by(|a, b| b.score().cmp(&a.score()));
    // The questions that cost a look at every word of a line are asked of the best first, and of no more than it takes.
    let best = found.iter().find(|cand| {
        let lately_here = cand.here > 0 && cand.last_here >= lately;
        !secret::looks_secret(cand.line)
            && (cand.here > 0 || !destroys(cand.line))
            && (lately_here || !tail::one_off_after(typed, cand.line))
    })?;
    let why = if best.here > 0 { Why::Folder { times: best.here } } else { Why::History };
    Some(Hint { rest: best.line[typed.len()..].to_string(), why })
}
