//! Whether a branch would merge into its base, asked BEFORE anyone merges (`cursio git probe`). Since git 2.38 `git merge-tree
//! --write-tree` makes the merge in memory and says which files clash; it never touches the folder, the index or a ref. The one thing it
//! writes is the objects of its result (the merged files and the trees), and for a merge of 20,000 files changed on each side that is
//! 22,100 loose objects, 86 MB, left in the repository. So the call is made into a QUARANTINE: an object folder of its own in the
//! temporary folder, with the repository's own objects beside it as an alternate to read from, and the folder is deleted when the
//! answer has been read (the study `research10_branch_card`, Part 3).
//!
//! The answer is `Clean`, `Conflicts` (which files, how many hunks, and which commit of the base touched each file last) or `Unknown`: a
//! git older than 2.38 (its `merge-tree` is another command with another output, which is not read, so nothing else is asked of it), a
//! call that did not end in `DEADLINE`, or a merge that git could not make (histories with nothing in common). The hunks are counted in
//! the files of the result tree, where git wrote its markers, with the markers' own style so that a person's `merge.conflictStyle` does
//! not change the count.

use super::graph::is_oid;
use super::*;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

/// How long the whole question has, whatever the number of calls to git: a merge of thousands of changed files takes seconds in a cold
/// object folder, and a card does not wait for that. A machine where one call of git takes long (0.45 s on a Windows laptop, a few milliseconds
/// on a Mac) is given more for the calls that are still to be made, by what its first call took (`Asking::allow_for`).
pub const DEADLINE: Duration = Duration::from_secs(2);

/// The most that one call counts for when the time of a question is scaled by the first one: a git that takes longer is stuck and not slow, and a question given what it makes of
/// that would wait for it.
const MOST_ONE_CALL: Duration = Duration::from_secs(1);

/// The most that a question is ever given, however slow its calls: a card does not wait longer than that for an answer, and says `cannot tell` instead.
const CEILING: Duration = Duration::from_secs(10);

/// The calls after the one for the version that a probe makes when the merge goes through: the branches of the base's name, the commits, the merge.
const USUAL_CALLS: u32 = 3;

/// What a call that is still to be made is given, in times what the first took: the merge is more work than a version, and none of them is as quick as the first was every time.
const MARGIN: u32 = 2;

/// How many conflicted files are read, for their hunks and for who touched them last. A merge with more files than that is `many`.
pub const MOST_CLASHES: usize = 20;

/// What the probe found against one base.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum Probe {
    /// The merge goes through with nothing to settle.
    Clean { base: String },
    /// It does not.
    Conflicts {
        base: String,
        /// The files that clash, in the order of their paths, at most `MOST_CLASHES`.
        files: Vec<Clash>,
        /// The places that clash, in all the files that were read.
        hunks: usize,
        /// There are more files than were read: `hunks` is not all of them.
        #[serde(default, skip_serializing_if = "is_false")]
        many: bool,
    },
    /// It could not be told: git is too old, or did not answer in time, or could not make the merge.
    Unknown { base: String },
}

/// A file that clashes.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Clash {
    pub path: String,
    /// How many places in it clash. A file that is not text, or that one side deleted, or that a rename made two of, counts one.
    pub hunks: usize,
    /// The commit of the base that changed this file last, which is the one that made the clash. None when the log of the base did not
    /// name the file, or did not say in time.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by: Option<Commit>,
    /// The first places that clash in it, with what each side wrote there (at most `MOST_SIDES`, each side a few lines cut short): what a card
    /// says when its count of conflicts is rested on. Empty for a file that is not text, that one side deleted, or that was not read.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sides: Vec<Sides>,
}

/// How many places of one file are told with their two sides.
pub const MOST_SIDES: usize = 3;
/// How many lines of each side, and how many characters of each line: a card has room for a few words, and the answer of a probe goes
/// through the command line (and over ssh), so it is kept small.
const SIDE_LINES: usize = 2;
const SIDE_CHARS: usize = 120;

/// One place of a file that clashes, and what each side wrote there.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Sides {
    /// The line of the place in the file as git wrote it, with its markers: the line of the first marker.
    pub line: usize,
    /// What the branch the folder is on has there.
    pub branch: String,
    /// What the base has there.
    pub base: String,
}

impl Probe {
    /// What a card says of it in a line: `3 conflicts with main`, and `many conflicts with main` when there were more files than were read.
    pub fn line(&self) -> String {
        match self {
            Probe::Clean { base } => format!("merges cleanly with {base}"),
            Probe::Conflicts { base, many: true, .. } => format!("many conflicts with {base}"),
            Probe::Conflicts { base, hunks: 1, .. } => format!("1 conflict with {base}"),
            Probe::Conflicts { base, hunks, .. } => format!("{} conflicts with {base}", crate::diff::thousands_en(*hunks)),
            Probe::Unknown { base } => format!("cannot tell whether it conflicts with {base}"),
        }
    }
}

/// Whether the branch the folder is on would merge into `base`, as far as can be told in `DEADLINE`. It is a question about commits: the
/// last commit of the branch and the one of the base, and not the changes in the folder that are not committed. An error is for a
/// question that was wrong (not a repository, no commit of that name), `Unknown` for one that cannot be answered.
pub fn probe(root: &Path, base: &str) -> Result<Probe, Error> {
    if !root.is_dir() {
        return Err(Error::NotARepo);
    }
    let program = disk::git().ok_or(Error::NoGit)?;
    // A test can ask for more than a call is given: a machine that is busy is not what ends it.
    #[cfg(any(test, test_support))]
    let patience = DEADLINE.max(super::tests::patience());
    #[cfg(not(any(test, test_support)))]
    let patience = DEADLINE;
    probe_with(&program, root, base, patience)
}

/// The same with a git of its own and a time of its own, which is how a test gives it a git that is old or slow.
fn probe_with(program: &Path, root: &Path, base: &str, patience: Duration) -> Result<Probe, Error> {
    if !branch_name(base) {
        return Err(Error::BadName { name: crate::graphemes::head(base, 200).to_string() });
    }
    match ask(program, root, base, patience) {
        Ok(found) => Ok(found),
        Err(Stop::Unknown) => Ok(Probe::Unknown { base: base.to_string() }),
        Err(Stop::Wrong(error)) => Err(error),
    }
}

/// Why there is no answer.
enum Stop {
    /// It cannot be told.
    Unknown,
    /// The question was wrong.
    Wrong(Error),
}

/// The calls of one question to one git, and the time that is left for them.
struct Asking<'a> {
    program: &'a Path,
    root: &'a Path,
    /// When the question began.
    began: Instant,
    until: Instant,
    patience: Duration,
}

impl Asking<'_> {
    /// Gives the `calls` that are still to be made, from now, what one call has been seen to take (`unit`, `MARGIN` times over), where that is more than the question has left. A
    /// machine where every call of git is slow is not one where the branch cannot be told: on a Windows laptop (0.45 s a call, with an anti-virus) the 2 s that four calls were given
    /// were gone in one run of three, and the card said `cannot tell whether it conflicts with main` of a branch with nothing wrong. A machine where a call takes a few milliseconds is
    /// given what it was. A call that took longer than `MOST_ONE_CALL` counts for that much, and the whole question is never given more than `CEILING` (nor less than it had).
    fn allow_for(&mut self, unit: Duration, calls: u32) {
        let wanted = (Instant::now() + unit.min(MOST_ONE_CALL) * (calls * MARGIN)).min(self.began + CEILING.max(self.patience));
        self.until = self.until.max(wanted);
    }

    /// One call, in what is left of the time (a call that is not done by then is ended, and nothing is known). Nothing of it asks for a
    /// lock, starts a daemon or reads the person's own way of writing a conflict.
    fn git(&self, args: &[&str], envs: &[(&str, &str)]) -> Result<Ran, Stop> {
        let left = self.until.saturating_duration_since(Instant::now());
        if left < Duration::from_millis(20) {
            return Err(Stop::Unknown);
        }
        let mut all = vec!["--no-optional-locks", "-c", "core.fsmonitor=false", "-c", "core.quotepath=off", "-c", "merge.conflictStyle=merge"];
        all.extend_from_slice(args);
        let mut envs = envs.to_vec();
        // No lock, and no fetch from a remote for an object that a partial clone does not have (git 2.44 and newer read the second; an
        // older git has no such fetch): a probe that does not know says so in its time, and does not wait for a network.
        envs.extend([("GIT_OPTIONAL_LOCKS", "0"), ("GIT_NO_LAZY_FETCH", "1")]);
        run(self.program, self.root, &all, &envs, None, left).map_err(|problem| match problem {
            Trouble::Timeout => Stop::Unknown,
            other => Stop::Wrong(trouble(other, self.patience, Error::NoGit)),
        })
    }
}

/// Whether `git --version` says 2.38 or newer, the first release with `merge-tree --write-tree`: `git version 2.39.5 (Apple Git-154)`.
fn has_write_tree(said: &str) -> bool {
    let Some(version) = said.trim().strip_prefix("git version ") else { return false };
    let mut numbers = version.split(|letter: char| !letter.is_ascii_digit()).map(|number| number.parse::<u32>());
    matches!((numbers.next(), numbers.next()), (Some(Ok(major)), Some(Ok(minor))) if (major, minor) >= (2, 38))
}

/// An object folder that is the probe's own, in the temporary folder, and is gone with the value.
struct Quarantine(PathBuf);

/// What makes one name differ from the next one of this process.
static MADE: AtomicU64 = AtomicU64::new(0);

impl Quarantine {
    fn make() -> Option<Quarantine> {
        let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |since| since.subsec_nanos());
        for _ in 0..8 {
            let name = format!("cursio-probe-{}-{}-{nanos}", std::process::id(), MADE.fetch_add(1, Ordering::Relaxed));
            let path = std::env::temp_dir().join(name);
            let mut folder = std::fs::DirBuilder::new();
            crate::os_fs::DirBuilderExt::mode(&mut folder, 0o700);
            match folder.create(&path) {
                Ok(()) => return Some(Quarantine(path)),
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(_) => return None,
            }
        }
        None
    }
}

impl Drop for Quarantine {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// How long a quarantine is left alone before it is taken for one that a killed probe left: a probe has `DEADLINE`, so a folder that nothing has
/// changed for a day belongs to no probe that is at work.
const STALE_AFTER: Duration = Duration::from_secs(24 * 60 * 60);

/// The pid in the name of a quarantine, when the WHOLE name is one: `cursio-probe-PID-N-NANOS`, three numbers of the sizes that `Quarantine::make`
/// writes, and nothing else. A name that only begins alike (`cursio-probe-notes`, `cursio-probe-1-2-3-more`) is somebody's own.
fn quarantine_pid(name: &str) -> Option<u32> {
    let mut parts = name.strip_prefix("cursio-probe-")?.split('-');
    let (pid, made, nanos) = (parts.next()?, parts.next()?, parts.next()?);
    // `parse` takes a `+` and a number of another script's digits, which a name that `make` wrote never has.
    let digits = |part: &str| !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit());
    if parts.next().is_some() || !(digits(pid) && digits(made) && digits(nanos)) {
        return None;
    }
    made.parse::<u64>().ok()?;
    nanos.parse::<u32>().ok()?;
    pid.parse().ok()
}

/// Removes from `temp` the quarantines that a probe left when it was killed hard (a power cut, `kill -9`: the `Drop` above never ran): a FOLDER
/// whose whole name is the shape `make` gives, that nothing has changed for `STALE_AFTER` and whose process `alive` does not know. A link, a file,
/// a name that only begins alike, a fresh folder and the folder of a live process stay: the rule that `minitidy` has for its scratch folders.
/// What cannot be read or removed is left for the next probe to try. How many were removed.
fn sweep(temp: &Path, now: std::time::SystemTime, alive: &dyn Fn(u32) -> bool) -> usize {
    let Ok(entries) = std::fs::read_dir(temp) else { return 0 };
    let mut removed = 0;
    for entry in entries.flatten() {
        let Some(pid) = entry.file_name().to_str().and_then(quarantine_pid) else { continue };
        // The type and the times of an entry are its own, never of what a link leads to: a link of this name is no folder and is left.
        if !entry.file_type().is_ok_and(|kind| kind.is_dir()) {
            continue;
        }
        let idle = entry.metadata().and_then(|found| found.modified()).ok().and_then(|changed| now.duration_since(changed).ok());
        if idle.is_some_and(|idle| idle >= STALE_AFTER) && !alive(pid) && std::fs::remove_dir_all(entry.path()).is_ok() {
            removed += 1;
        }
    }
    removed
}

/// How often a process reads the temp folder for what a killed probe left: a window asks for a probe for each branch that it shows, and the temp folder of a machine
/// that is never cleaned holds many thousands of entries (about 1.4 seconds to read a hundred thousand).
const SWEEP_EVERY: Duration = Duration::from_secs(60);

/// Whether the temp folder is to be read now: the first probe of a process reads it, and then no probe within `SWEEP_EVERY` of the last time it was read. `last` is when that
/// was, and is set to `now` when the answer is yes.
fn sweep_is_due(last: &mut Option<Instant>, now: Instant) -> bool {
    if last.is_some_and(|last| now.saturating_duration_since(last) < SWEEP_EVERY) {
        return false;
    }
    *last = Some(now);
    true
}

/// Whether this probe is to read the temp folder: one memory of the last time for the whole process, as the probes of a window are asked for from several threads.
#[cfg(not(any(test, test_support)))]
fn sweep_due() -> bool {
    static LAST_SWEEP: std::sync::Mutex<Option<Instant>> = std::sync::Mutex::new(None);
    sweep_is_due(&mut LAST_SWEEP.lock().unwrap_or_else(std::sync::PoisonError::into_inner), Instant::now())
}

/// In a test the memory is the thread's own: the tests of a run are threads of one process (or all of them one thread, with one test at a time), and a test that wants the
/// folder read is not to find that another, a moment before, has read it. `as_a_new_process` is a test that stands for a process that has not probed yet.
#[cfg(any(test, test_support))]
fn sweep_due() -> bool {
    LAST_SWEEP.with(|last| sweep_is_due(&mut last.borrow_mut(), Instant::now()))
}

#[cfg(any(test, test_support))]
thread_local! {
    static LAST_SWEEP: std::cell::RefCell<Option<Instant>> = const { std::cell::RefCell::new(None) };
}

// Only the tests that run a script of `sh` ask for it, and only a Unix runs those.
#[cfg(all(any(test, test_support), unix))]
fn as_a_new_process() {
    LAST_SWEEP.with(|last| *last.borrow_mut() = None);
}

/// A folder as an entry of `GIT_ALTERNATE_OBJECT_DIRECTORIES`, which is a list with a colon between the entries: a folder with a colon
/// (or a quote, a backslash or a line break) in its name is written in double quotes, as git reads one.
fn alternate(folder: &str) -> String {
    if !folder.contains([':', '"', '\\', '\n']) {
        return folder.to_string();
    }
    let mut quoted = String::from('"');
    for letter in folder.chars() {
        match letter {
            '"' => quoted.push_str("\\\""),
            '\\' => quoted.push_str("\\\\"),
            '\n' => quoted.push_str("\\n"),
            other => quoted.push(other),
        }
    }
    quoted.push('"');
    quoted
}

/// What `merge-tree --write-tree --name-only -z` said when it had conflicts: the tree of the result, then each path that clashes, each
/// ended by a NUL.
fn tree_and_paths(said: &[u8]) -> Option<(String, Vec<String>)> {
    let mut parts = said.split(|&byte| byte == 0);
    let tree = String::from_utf8_lossy(parts.next()?).trim().to_string();
    if !is_oid(&tree) {
        return None;
    }
    Some((tree, parts.filter(|part| !part.is_empty()).map(|part| String::from_utf8_lossy(part).into_owned()).collect()))
}

/// How many places clash in a file that git wrote its markers in: each `<<<<<<<` with its `=======` and `>>>>>>>`. A marker line is the
/// seven letters, and a space and a name after the first and last. What is cut before the end (a file bigger than what is read) still
/// counts the place it was in. A project that asks for longer markers (`conflict-marker-size` in its `.gitattributes`) has none counted
/// here, and a file of it counts one place, as a file that is not text does.
fn count_hunks(text: &[u8]) -> usize {
    enum In {
        Outside,
        Ours,
        Theirs,
    }
    let (mut place, mut hunks) = (In::Outside, 0);
    for line in text.split(|&byte| byte == b'\n') {
        let line = line.strip_suffix(b"\r").unwrap_or(line);
        match place {
            In::Outside if line == b"<<<<<<<" || line.starts_with(b"<<<<<<< ") => place = In::Ours,
            In::Ours if line == b"=======" => place = In::Theirs,
            In::Theirs if line == b">>>>>>>" || line.starts_with(b">>>>>>> ") => {
                hunks += 1;
                place = In::Outside;
            }
            _ => {}
        }
    }
    hunks + usize::from(!matches!(place, In::Outside))
}

/// What one side wrote in a place: its first lines, each cut, and with nothing in it that a card could not show (a control character of a
/// file is never carried to a card).
fn side_words(lines: &[&[u8]]) -> String {
    lines
        .iter()
        .take(SIDE_LINES)
        .map(|line| {
            // One letter past the count is read: that is all that `head` needs to cut where a whole cluster ends.
            let shown: String = String::from_utf8_lossy(line)
                .chars()
                .map(|letter| if letter == '\t' { ' ' } else { letter })
                .filter(|letter| !letter.is_control())
                .take(SIDE_CHARS + 1)
                .collect();
            crate::graphemes::head(&shown, SIDE_CHARS).to_string()
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// The first places that clash in a file that git wrote its markers in, with what each side wrote: the lines from `<<<<<<<` to `=======` are
/// the branch's (it is the first side of the merge) and the lines from there to `>>>>>>>` are the base's. Read as `count_hunks` reads, so
/// the places are the same ones; a place that is cut before its end is told with what there is of it.
fn read_sides(text: &[u8]) -> Vec<Sides> {
    enum Part {
        Outside,
        Branch,
        Base,
    }
    let (mut part, mut found) = (Part::Outside, Vec::new());
    let (mut line_of, mut branch, mut base): (usize, Vec<&[u8]>, Vec<&[u8]>) = (0, Vec::new(), Vec::new());
    let done = |line_of: usize, branch: &[&[u8]], base: &[&[u8]], found: &mut Vec<Sides>| {
        if found.len() < MOST_SIDES {
            found.push(Sides { line: line_of, branch: side_words(branch), base: side_words(base) });
        }
    };
    for (at, line) in text.split(|&byte| byte == b'\n').enumerate() {
        let line = line.strip_suffix(b"\r").unwrap_or(line);
        match part {
            Part::Outside if line == b"<<<<<<<" || line.starts_with(b"<<<<<<< ") => {
                part = Part::Branch;
                line_of = at + 1;
                branch.clear();
                base.clear();
            }
            Part::Branch if line == b"=======" => part = Part::Base,
            Part::Base if line == b">>>>>>>" || line.starts_with(b">>>>>>> ") => {
                done(line_of, &branch, &base, &mut found);
                part = Part::Outside;
            }
            Part::Branch => branch.push(line),
            Part::Base => base.push(line),
            Part::Outside => {}
        }
    }
    if !matches!(part, Part::Outside) {
        done(line_of, &branch, &base, &mut found);
    }
    found
}

/// What `git log -z --name-only --format=%x1e...` said, as the commit that changed each of `wanted` last (the first to name a file is the
/// newest). A commit is `RS hash US short US author < time US subject NUL`, then a line break and its paths, each ended by a NUL. The author is followed by a
/// `<` and not by a US: a person may have put a US in a name, and git's name never has a `<` (it ends where the address begins).
fn last_touched(said: &[u8], wanted: &[String]) -> HashMap<String, Commit> {
    let mut found = HashMap::new();
    // The names are read as text, a mark in the place of what is not (as each of them was read before the whole was).
    let said = String::from_utf8_lossy(said);
    // A record begins with the mark, after the NUL that ends the paths of the one before (the first, at the start of the text): a subject has no NUL, so a
    // mark in one begins nothing.
    for record in said.split("\0\x1e") {
        let record = record.strip_prefix('\x1e').unwrap_or(record);
        let Some((header, paths)) = record.split_once('\0') else { continue };
        let mut fields = header.splitn(3, '\x1f');
        let (Some(oid), Some(short), Some(rest)) = (fields.next(), fields.next(), fields.next()) else { continue };
        let Some((author, rest)) = rest.split_once('<') else { continue };
        let Some((time, subject)) = rest.split_once('\x1f') else { continue };
        if !is_oid(oid) {
            continue;
        }
        let commit = Commit { oid: oid.to_string(), short: short.to_string(), subject: subject.to_string(), author: author.to_string(), time: time.parse().unwrap_or(0) };
        for path in paths.split('\0') {
            let path = path.strip_prefix('\n').unwrap_or(path).to_string();
            if wanted.contains(&path) {
                found.entry(path).or_insert_with(|| commit.clone());
            }
        }
    }
    found
}

fn ask(program: &Path, root: &Path, base: &str, patience: Duration) -> Result<Probe, Stop> {
    // The first thing of a probe, before its clock starts: what an earlier one left when it was killed is cleared away. The folder is read by the first probe of the process
    // and then once in a minute, and not by each (`sweep_due`): a window asks for one for each branch that it shows.
    if sweep_due() {
        sweep(&std::env::temp_dir(), std::time::SystemTime::now(), &crate::outside::is_alive);
    }
    let began = Instant::now();
    let mut asking = Asking { program, root, began, until: began + patience, patience };
    // Whether this git can do it at all comes first, and with an older one that is all that is asked of it. How long it takes is how long the calls after it are given.
    let version = asking.git(&["--version"], &[])?;
    let unit = began.elapsed();
    if !version.ok() || !has_write_tree(&version.out()) {
        return Err(Stop::Unknown);
    }
    asking.allow_for(unit, USUAL_CALLS);
    // The base is a branch, so git is given the branch's whole name: a tag of the same name would be read first for a short one (`base_ref`).
    let whole = base_ref::Branches::find(&[base], |args| asking.git(args, &[]).ok().filter(Ran::ok).map(|ran| ran.out())).full(base);
    // Where the repository keeps its objects (the shared folder, for a linked worktree), the top of the project, and the two commits as
    // they are now: the merge and the log after it are of these and not of two names that a commit could move in between. The top is
    // there because `merge-tree` says a path that clashes from the folder it is run in (`a.txt` for `sub/a.txt`, run in `sub`), so what
    // is asked after this is asked from the top, where a path is the project's own.
    let base_commit = format!("{whole}^{{commit}}");
    let ran = asking.git(&["rev-parse", "--path-format=absolute", "--git-path", "objects", "--show-toplevel", "HEAD^{commit}", &base_commit], &[])?;
    if !ran.ok() {
        // The first line of what git complained of: `fatal: ambiguous argument 'nosuch^{commit}': unknown revision`, not what it printed before.
        let said = String::from_utf8_lossy(&ran.stderr);
        let first = said.lines().find(|line| !line.trim().is_empty()).unwrap_or_default().trim();
        return Err(Stop::Wrong(known(first, ran.code).unwrap_or_else(|| Error::Failed { code: ran.code, output: first.to_string() })));
    }
    let said = ran.out();
    let mut lines = said.lines();
    let (Some(objects), Some(top), Some(head), Some(tip)) = (lines.next(), lines.next(), lines.next(), lines.next()) else {
        return Err(Stop::Unknown);
    };
    if !is_oid(head) || !is_oid(tip) {
        return Err(Stop::Unknown);
    }
    let top = crate::os_fs::git_path(top);
    let mut asking = Asking { root: &top, ..asking };
    let quarantine = Quarantine::make().ok_or(Stop::Unknown)?;
    let folder = quarantine.0.to_str().ok_or(Stop::Unknown)?;
    let alternates = alternate(objects);
    let quarantined = [("GIT_OBJECT_DIRECTORY", folder), ("GIT_ALTERNATE_OBJECT_DIRECTORIES", alternates.as_str())];
    let ran = asking.git(&["merge-tree", "--write-tree", "--name-only", "--no-messages", "-z", head, tip], &quarantined)?;
    let base = base.to_string();
    match ran.code {
        Some(0) => return Ok(Probe::Clean { base }),
        // Exit 1 is conflicts. Git says 1 for a name that it cannot merge as well, and then it has no tree to tell.
        Some(1) => {}
        _ => return Err(Stop::Unknown),
    }
    let Some((tree, paths)) = tree_and_paths(&ran.stdout) else { return Err(Stop::Unknown) };
    if paths.is_empty() {
        return Err(Stop::Unknown);
    }
    let many = paths.len() > MOST_CLASHES;
    let read = &paths[..paths.len().min(MOST_CLASHES)];
    // The hunks are what the count is made of: a card that said two when there are three would be wrong, and so a call that does not
    // end in time is an `Unknown` and not a smaller number. Each file is a call of its own, and the log after them is one more.
    asking.allow_for(unit, read.len() as u32 + 1);
    let mut files = Vec::new();
    for path in read {
        let ran = asking.git(&["cat-file", "blob", &format!("{tree}:{path}")], &quarantined)?;
        // Not a blob (a folder where there was a file) is one place, as a file that is not text or that was deleted on one side is.
        let hunks = if ran.ok() { count_hunks(&ran.stdout).max(1) } else { 1 };
        let sides = if ran.ok() { read_sides(&ran.stdout) } else { Vec::new() };
        files.push(Clash { path: path.clone(), hunks, by: None, sides });
    }
    // Who touched the files is a word beside the count, so when the log is slow or fails the count stands without it.
    let range = format!("{head}..{tip}");
    let specs: Vec<String> = read.iter().map(|path| format!(":(top,literal){path}")).collect();
    let mut args = vec![
        "log", "-z", "--name-only", "--no-renames", "--no-merges", "--no-color", "--no-show-signature", "--encoding=UTF-8",
        "--format=%x1e%H%x1f%h%x1f%an%x3c%at%x1f%s", &range, "--",
    ];
    args.extend(specs.iter().map(String::as_str));
    if let Ok(ran) = asking.git(&args, &[])
        && ran.ok()
    {
        let touched = last_touched(&ran.stdout, read);
        for file in &mut files {
            file.by = touched.get(&file.path).cloned();
        }
    }
    let hunks = files.iter().map(|file| file.hunks).sum();
    Ok(Probe::Conflicts { base, files, hunks, many })
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod sides_tests;
#[cfg(test)]
mod sweep_tests;
#[cfg(test)]
mod hostile_tests;
#[cfg(test)]
mod slow_calls_tests;
#[cfg(test)]
mod sweep_gate_tests;
