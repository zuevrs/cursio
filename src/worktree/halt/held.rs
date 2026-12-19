//! What a making that is held keeps on the disk, so that it is still there when the window that held it is gone.
//!
//! A making that stopped at a step (`halt`) is held by the window in memory: the message, the files, the step that failed and the line that was run. A window that is closed, or that
//! ends where it is, takes all that with it, and the Thread that is opened again has nothing to hold: the next first message made another Worktree beside the one that stood there,
//! on another branch, and ran the setup in it. The record that is written here is what is not lost: it stands in git's folder for the Worktree, beside the mark of the task and the
//! log of its setup, so that it is private to the person, is no file of the project, and goes with the Worktree when git takes it away.
//!
//! The record says what was held; what stands is asked of the disk again each time it is used (`Held::moved_now`: the folder, the project, the folder's registration with git, the branch,
//! the commit and the line), and a record that is not true of a Worktree that stands is told as that and runs nothing. Nothing here runs a step, makes a Worktree or removes one.

use super::*;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// The name of the file in git's folder for the Worktree.
const HELD: &str = "cursio-making";

/// The most of such a file that is read: it holds the first message of a Thread, which may be long, and a file of more than this is not one that was written here.
const MOST_HELD: u64 = 8 << 20;

/// The most of git's folders for Worktrees that are looked in for a record, and the most of records that a project gives back (the newest first).
const MOST_LOOKED_IN: usize = 512;
const MOST_FOUND: usize = 32;

/// What this reads and writes: a file of another version is not read.
const VERSION: u32 = 1;

/// Which making was held.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    /// The Worktree was made, and a step of its setup, or the command that the person gave for a new Worktree, did not end well.
    #[default]
    Setup,
    /// Git made the Worktree whole and then stopped (a hook of the project failed): it stands as it was left, with no mark of a task on it (`Leftover`).
    Git,
}

/// A step that did not end well.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
#[serde(default)]
pub struct Step {
    /// `setup` or `own`.
    pub stage: String,
    pub command: String,
    pub why: String,
    /// Where what it said is kept.
    pub log: String,
}

impl Step {
    /// The step that is meant, where the record names one that is known.
    pub fn stage(&self) -> Option<Stage> {
        match self.stage.as_str() {
            "setup" => Some(Stage::Setup),
            "own" => Some(Stage::Own),
            _ => None,
        }
    }

    pub fn log(&self) -> PathBuf {
        PathBuf::from(&self.log)
    }
}

fn stage_word(stage: Stage) -> &'static str {
    match stage {
        Stage::Own => "own",
        _ => "setup",
    }
}

/// The first message of a Thread that was pressed, as it was said and as it stood in the field, and the files that went with it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Message {
    /// What goes to the agent.
    pub said: String,
    /// What the field held at the press: the Thread that holds the same words after the window was opened again is the one the making was held for.
    pub raw: String,
    pub files: Vec<String>,
}

/// A making that is held, as it is kept.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
#[serde(default)]
pub struct Held {
    pub version: u32,
    pub kind: Kind,
    /// When it was held, in seconds of the epoch: the newest is offered first.
    pub at: u64,
    pub said: String,
    pub raw: String,
    pub files: Vec<String>,
    pub name: String,
    pub branch: String,
    /// `new`, `existing` or `remote` (`Start`).
    pub start: String,
    pub base: String,
    pub base_commit: String,
    /// The folder of the Worktree, as the system names it.
    pub path: String,
    pub main: String,
    pub top: String,
    pub cow: bool,
    /// The commit that the folder was on when the making stopped.
    pub head: String,
    /// What git said, for a making that git stopped (`Kind::Git`).
    pub problem: String,
    /// How long the making had gone on, in milliseconds.
    pub after_ms: u64,
    /// The steps that did not end well, in the order they ran: Retry is for the first (`Kind::Setup`).
    pub steps: Vec<Step>,
}

/// A record that was found in a project, and the folder of git's that holds it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Found {
    pub admin: PathBuf,
    pub held: Held,
}

/// A record that was found, with what stands of its Worktree and what each step said, asked away from the window.
#[derive(Clone, Debug)]
pub struct Checked {
    pub found: Found,
    /// What is not as it was; none where the Worktree stands as it was held.
    pub moved: Option<Drift>,
    /// The end of what each step said, in the order of `Held::steps`: a frame reads no file.
    pub said: Vec<Vec<String>>,
}

fn text_of(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |since| since.as_secs())
}

fn start_word(start: Start) -> &'static str {
    match start {
        Start::New => "new",
        Start::Existing => "existing",
        Start::Remote => "remote",
    }
}

fn start_of(word: &str) -> Start {
    match word {
        "existing" => Start::Existing,
        "remote" => Start::Remote,
        _ => Start::New,
    }
}

impl Held {
    fn from_plan(plan: &Plan, message: &Message, after: Duration) -> Held {
        Held {
            version: VERSION,
            at: now(),
            said: message.said.clone(),
            raw: message.raw.clone(),
            files: message.files.clone(),
            name: plan.name.clone(),
            branch: plan.branch.clone(),
            start: start_word(plan.start).to_string(),
            base: plan.base.clone(),
            base_commit: plan.base_commit.clone(),
            path: text_of(&plan.path),
            main: text_of(&plan.project.main),
            top: text_of(&plan.project.top),
            cow: plan.cow,
            after_ms: u64::try_from(after.as_millis()).unwrap_or(u64::MAX),
            ..Held::default()
        }
    }

    /// A making that stopped at a step after git made the Worktree: the steps of `made` that did not end well, and the commit that the folder was on (`Seal::head`).
    pub fn after_steps(plan: &Plan, made: &Made, head: &str, message: &Message, after: Duration) -> Held {
        let steps = [(Stage::Setup, &made.setup), (Stage::Own, &made.own)]
            .into_iter()
            .filter_map(|(stage, said)| match said {
                Setup::Failed { command, why, log } => Some(Step { stage: stage_word(stage).to_string(), command: command.clone(), why: why.clone(), log: text_of(log) }),
                _ => None,
            })
            .collect();
        Held { kind: Kind::Setup, head: head.to_string(), path: text_of(&made.path), branch: made.branch.clone(), steps, ..Held::from_plan(plan, message, after) }
    }

    /// A making that git stopped, after it had made the Worktree whole: what git said, and the Worktree as it stood.
    pub fn after_git(left: &Leftover, why: &str, message: &Message, after: Duration) -> Held {
        Held { kind: Kind::Git, head: left.head.clone(), problem: why.to_string(), ..Held::from_plan(&left.plan, message, after) }
    }

    /// Keeps the record in `admin`, git's folder for the Worktree: privately, and whole or not at all. A folder of git's that is not there takes none.
    pub fn store(&self, admin: &Path) -> Result<(), String> {
        let text = toml::to_string(self).map_err(|error| error.to_string())?;
        if !admin.is_dir() {
            return Err(crate::io_words::why(&std::io::Error::from(std::io::ErrorKind::NotFound)));
        }
        crate::atomic_file::write(&admin.join(HELD), text.as_bytes(), crate::atomic_file::PRIVATE).map_err(|error| crate::io_words::why(&error))
    }

    /// The record that `admin` holds, where there is one that this reads: a file of another version, one that does not read, one that names no folder or no step that is known, and
    /// one of more than `MOST_HELD` are none.
    pub fn read(admin: &Path) -> Option<Held> {
        // A folder that is no name is the folder the program is in, which holds no record of git's.
        if admin.as_os_str().is_empty() {
            return None;
        }
        let held: Held = toml::from_str(&crate::os_fs::read_plain(&admin.join(HELD), MOST_HELD)?).ok()?;
        let named = [&held.name, &held.branch, &held.path, &held.main, &held.top].into_iter().all(|word| !word.is_empty());
        let steps = held.steps.iter().all(|step| step.stage().is_some());
        (held.version == VERSION && named && steps && !held.head.is_empty()).then_some(held)
    }

    /// Lets go of the record in `admin`. It is gone with the Worktree anyway, and is not there for one that was never held.
    pub fn forget(admin: &Path) {
        if !admin.as_os_str().is_empty() {
            let _ = fs::remove_file(admin.join(HELD));
        }
    }

    /// `forget`, for the folder of a Worktree.
    pub fn forget_at(path: &Path) {
        if let Some(admin) = git_dir_of(path) {
            Held::forget(&admin);
        }
    }

    /// What the record in `admin` says after a step was run again: a step that ended well is not among the ones that did not, and one that did not says what it said this time. A step that
    /// was stopped, or was refused for what had moved, changes nothing. Where there is no record nothing is written: a making that was never kept is not made one now.
    pub fn after_retry(admin: &Path, stage: Stage, said: &Setup, took: Duration) {
        let Some(mut held) = Held::read(admin) else { return };
        let Some(at) = held.steps.iter().position(|step| step.stage() == Some(stage)) else { return };
        match said {
            Setup::Done { .. } => {
                held.steps.remove(at);
            }
            Setup::Failed { command, why, log } => {
                held.steps[at] = Step { stage: stage_word(stage).to_string(), command: command.clone(), why: why.clone(), log: text_of(log) };
            }
            Setup::Stopped { .. } | Setup::Nothing => return,
        }
        held.after_ms = u64::try_from(took.as_millis()).unwrap_or(u64::MAX);
        let _ = held.store(admin);
    }

    /// What a step of the record stood on, as it stood when the step failed.
    pub fn seal_of(&self, admin: &Path, command: &str) -> Seal {
        Seal {
            main: PathBuf::from(&self.main),
            top: PathBuf::from(&self.top),
            path: PathBuf::from(&self.path),
            branch: self.branch.clone(),
            head: self.head.clone(),
            command: command.to_string(),
            name: self.name.clone(),
            admin: admin.to_path_buf(),
        }
    }

    /// The plan of the making, on the project as it is looked at now (the lists of what is carried to a Worktree are the project's today).
    pub fn plan_on(&self, project: &Project) -> Plan {
        Plan {
            project: Project { main: PathBuf::from(&self.main), top: PathBuf::from(&self.top), ..project.clone() },
            name: self.name.clone(),
            branch: self.branch.clone(),
            start: start_of(&self.start),
            base: self.base.clone(),
            base_commit: self.base_commit.clone(),
            path: PathBuf::from(&self.path),
            cow: self.cow,
        }
    }

    /// The Worktree as it stood, with the steps that did not end well as they said they did.
    pub fn made(&self) -> Made {
        let said = |stage: Stage| match self.steps.iter().find(|step| step.stage() == Some(stage)) {
            Some(step) => Setup::Failed { command: step.command.clone(), why: step.why.clone(), log: step.log() },
            None => Setup::Nothing,
        };
        Made { path: PathBuf::from(&self.path), branch: self.branch.clone(), carried: Carried::default(), setup: said(Stage::Setup), own: said(Stage::Own), notes: Vec::new() }
    }

    /// The Worktree that git left, for a Retry that goes on in it where it stands and makes nothing where it does not (`Leftover::strict`).
    pub fn leftover(&self, admin: &Path, project: &Project) -> Leftover {
        Leftover { plan: self.plan_on(project), head: self.head.clone(), admin: admin.to_path_buf(), strict: true }
    }

    /// What is not as it was held, asked of the disk now: none where the Worktree stands as it was. For a making that stopped at a step it is what a Retry of the first step is run on
    /// (`drift`), and for one that git stopped it is the Worktree that stands whole on its branch and its commit with no mark of a task on it (`leftover`). `own_now` is the command that
    /// the config gives for a new Worktree now.
    pub fn moved_now(&self, admin: &Path, own_now: Option<&str>) -> Option<Drift> {
        match (self.kind, self.steps.first()) {
            (Kind::Setup, Some(step)) => match step.stage() {
                Some(stage) => drift(&self.seal_of(admin, &step.command), stage, own_now),
                None => Some(Drift::NoStep),
            },
            (Kind::Setup, None) => moved(&self.seal_of(admin, "")),
            (Kind::Git, _) => {
                moved(&self.seal_of(admin, "")).or_else(|| fs::symlink_metadata(admin.join(MARKER)).is_ok().then_some(Drift::Identity))
            }
        }
    }
}

/// Where the record is kept in `admin`: a test says it is there, or is not.
#[cfg(test)]
pub fn file_in(admin: &Path) -> PathBuf {
    admin.join(HELD)
}

/// The folder where git keeps what is its own of the Worktrees of the project at `main`.
fn common_dir(main: &Path) -> Option<PathBuf> {
    let said = PathBuf::from(ask(main, &["rev-parse", "--git-common-dir"]).ok()?.trim());
    Some(if said.is_absolute() { said } else { main.join(said) })
}

/// Every record that the project at `main` has in git's folders for its Worktrees, the newest first, as many as `MOST_FOUND`. Only reads: git is asked where its folders are, and the
/// folders are looked into, also where the folder of a Worktree is gone.
pub fn found_in(main: &Path) -> Vec<Found> {
    let Some(common) = common_dir(main) else { return Vec::new() };
    let Ok(folders) = fs::read_dir(common.join("worktrees")) else { return Vec::new() };
    let mut found: Vec<Found> = folders
        .flatten()
        .take(MOST_LOOKED_IN)
        .filter_map(|entry| {
            // The folder is named as the system names it, as the Worktree's own `.git` file names it, so that the two are told to be one.
            let admin = crate::os_fs::canonical(entry.path()).ok()?;
            Held::read(&admin).map(|held| Found { admin, held })
        })
        .collect();
    found.sort_by(|one, other| other.held.at.cmp(&one.held.at).then_with(|| one.admin.cmp(&other.admin)));
    found.truncate(MOST_FOUND);
    found
}

/// The records of the project at `main` that hold `words` (what a Thread's field holds), with what stands of each Worktree and the end of what each step said. Only reads, and asks git
/// and the logs for only the records that are wanted.
pub fn checked_in(main: &Path, words: &[String], own_now: Option<&str>) -> Vec<Checked> {
    found_in(main)
        .into_iter()
        .filter(|found| words.iter().any(|said| said.trim() == found.held.raw.trim()))
        .map(|found| {
            let moved = found.held.moved_now(&found.admin, own_now);
            let said = found.held.steps.iter().map(|step| output_of(&step.log(), OUTPUT_LINES, OUTPUT_WIDTH)).collect();
            Checked { found, moved, said }
        })
        .collect()
}
