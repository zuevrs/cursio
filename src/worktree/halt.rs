//! A Worktree whose making stopped before its end, and the one step of it that may be tried again.
//!
//! The first message of a Thread that makes a Worktree (`workspace::isolation`) goes through git, the files that are carried over, the project's setup and the command that a person gave
//! for a new Worktree. The setup and the command can fail, and so can git, and what happens next is the person's to say: nothing here runs unless it is asked to, and no step is run
//! twice by itself. Four things are true of such a Worktree, and the window asks them of this file:
//!
//! * `stand` says what is at the folder where a Worktree was being made: nothing, a whole Worktree of the task, or something that git does not take for one (a making that was left
//!   halfway). Nothing is ever removed, whichever it is.
//! * `Seal` is what a failed step stood on: the project, the folder, the branch, the commit that the folder was on and the line that was run. `drift` says what of it is not as it was,
//!   and `retry` runs the one step again only where nothing is: in that folder and never in another, with that line and never another, and never the steps before or after it.
//! * `output_of` is the end of what the step said, bounded and with nothing in it that a terminal would take for a command, for the Thread to show where the step failed.
//! * `Leftover` is a Worktree that git made whole and then stopped on (a hook of the project that failed): `make_files_leaving` tells it with the failure, and `resume` goes on in it, where it
//!   still stands as it was left, and never asks git for a second one on a second branch.
//! * `held` keeps a making that is held in git's folder for its Worktree, so that a window that is opened after the one that held it ended finds the same making and the same folder, and
//!   offers the same ways on, and says what has moved where something has. It runs nothing and makes nothing.

use super::*;

pub mod held;

/// How many lines of what a step said are kept for the Thread to show, and how wide each is: the end of a long install is what says why it stopped.
pub const OUTPUT_LINES: usize = 5;
pub const OUTPUT_WIDTH: usize = 160;
/// How much of the end of a log is read: a log of a build can be megabytes, and the last lines are all that are shown.
const OUTPUT_READ: u64 = 16 << 10;

/// Which step of the making stopped.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    /// Git made the folder, or tried to. No step of it is run again in place, there being no Worktree to stand on: the Thread holds the first message and the files, and Retry makes the
    /// Worktree afresh from them (`workspace::isolation`), which plans again and so is safe where a name was taken meanwhile. Where git made the folder whole and then stopped (`Leftover`),
    /// there is a Worktree to stand on, and Retry goes on in it.
    Git,
    /// The project's setup (`.cursio/worktree.toml`).
    Setup,
    /// The command that the person gave for a new Worktree (`worktree_made_command`).
    Own,
}

/// What is at the folder where a Worktree was being made.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Stand {
    /// Nothing is there, and git lists nothing for it.
    Nothing,
    /// A worktree of the project on the branch of the task: whole, and a Thread can work in it as it is. `head` is the commit it is on.
    Whole { head: String },
    /// Something is there that is no whole worktree of the task: a making that git did not finish, a folder that git does not list, a folder of another project or on another branch.
    /// It is told as it is and left where it is.
    Partial { why: String },
    /// A folder is there and git could not be asked what it lists for it (`said`: what git said, or why it was not run): nothing is known of the folder, so it is not told as one that git does not
    /// list. It is left where it is, and the next look asks again.
    Silent { said: String },
}

/// Whether two folders are one place, one of which may be gone: each is made whole as far as it is there (`whole`), so that a link in the path is the same on both, and what is left of one that is gone
/// is read by its words (`os_fs::same_place`): where the system does not tell a capital letter from a small one, nor `/` from `\`, the folder that git lists as it was typed is the folder of a plan
/// that spells it otherwise, and no name of a folder that is gone is there to be read from the disk in its real case. A Unix tells them apart by their letters, as it always did.
pub(super) fn same_place(a: &Path, b: &Path) -> bool {
    a == b || crate::os_fs::same_place(&whole(a), &whole(b))
}

/// What stands at `path`, where a Worktree of the project `main` on `branch` was being made. Only looks: git is asked what it lists and the folder is read, and nothing is written.
pub fn stand(main: &Path, path: &Path, branch: &str) -> Stand {
    let there = fs::symlink_metadata(path).is_ok();
    // The first of the worktrees is the project itself, which is no task's place. A git that does not answer lists nothing for any folder, and that is no word on this one.
    let listing = list(main);
    let unanswered = listing.as_ref().err().cloned();
    let listed = listing.ok().and_then(|all| all.into_iter().skip(1).find(|entry| same_place(&entry.path, path)));
    let partial = |why: String| Stand::Partial { why };
    match (there, listed) {
        (false, None) => Stand::Nothing,
        (false, Some(_)) => partial(tr!("git lists the folder, but it is not there").to_string()),
        (true, None) => match unanswered {
            Some(said) => Stand::Silent { said },
            None => partial(tr!("the folder is there, but git does not list it as a worktree of the project").to_string()),
        },
        (true, Some(entry)) if entry.prunable => partial(tr!("git says the worktree is broken").to_string()),
        (true, Some(entry)) if entry.branch.as_deref() != Some(branch) => match entry.branch {
            Some(other) => partial(tr_f!("it is on {other}, not on {branch}", other = other, branch = branch)),
            None => partial(tr_f!("it is on no branch, not on {branch}", branch = branch)),
        },
        (true, Some(entry)) => match git_dir_of(path) {
            Some(_) => Stand::Whole { head: entry.head },
            None => partial(tr!("the folder has no git folder of its own").to_string()),
        },
    }
}

/// What a making that git stopped left at its folder, as the end of a sentence that begins with what git said (in lower case and with no full stop, as `worktree` says things): a
/// Worktree of this project that is there whole (the name was taken by one, and it was not touched) or what git did not finish (it was not removed). None where nothing is there.
/// Only looks.
pub fn left_behind(plan: &Plan, home: Option<&Path>) -> Option<String> {
    let folder = shown(&plan.path, home);
    match stand(&plan.project.main, &plan.path, &plan.branch) {
        Stand::Nothing => None,
        Stand::Whole { .. } => Some(tr_f!("{folder} is a Worktree of this project already, on {branch}, and was not touched", folder = folder, branch = plan.branch)),
        Stand::Partial { why } => Some(tr_f!("part of a Worktree is left in {folder} ({why}), and nothing was removed", folder = folder, why = why)),
        // Git did not answer, so nothing is known of what is there: nothing is told of it, and nothing is touched.
        Stand::Silent { .. } => None,
    }
}

/// A Worktree that git made whole at the folder of a plan and then stopped on (a hook of the project that exits with an error, or a mark that could not be written), which nothing has
/// touched since: the one that was being made. It goes with its plan, so that a Retry goes on in it (`resume`) and does not make a second Worktree beside it, on a second branch.
#[derive(Clone, Debug)]
pub struct Leftover {
    pub plan: Plan,
    /// The commit that the folder was on when git stopped.
    head: String,
    /// Git's folder for this Worktree, which says which registration the folder is: a Worktree that was made again at the same place is another one, and is not gone on in.
    admin: PathBuf,
    /// The Worktree was found again after the window that held it ended (`held`), and so is gone on in where it stands and never made afresh in its place: a Retry that finds it moved
    /// makes nothing, and says so.
    strict: bool,
}

impl Leftover {
    /// Git's folder for the Worktree, where the record of the held making is kept (`held`).
    pub fn admin(&self) -> &Path {
        &self.admin
    }

    /// Whether the Worktree was made in the repository of `project`: the first worktree of the repository is one place by its words (`same_place`). Where the system does not tell a capital letter
    /// from a small one, a project whose folder was renamed in its case since the making was held (`C:\Work\app` is `C:\Work\App` now) is still the one the Worktree was made for, and a project of the
    /// same name on another root (`D:\Work\App`) is not.
    pub fn is_of(&self, project: &Project) -> bool {
        same_place(&self.plan.project.main, &project.main)
    }
}

/// Why a Worktree was not made, and the Worktree that git made whole before it came to that, where there is one.
#[derive(Debug)]
pub struct Unmade {
    pub why: String,
    pub left: Option<Leftover>,
    /// Git could not be asked whether `left` is still as it was left (what it said, or why it was not run): the Retry that came decided nothing and made nothing, `left` is still the Worktree to go on
    /// in, and the record of the making stands as it was kept. None for every other refusal.
    pub silent: Option<String>,
}

impl From<String> for Unmade {
    /// A refusal that came before git was asked has no Worktree with it.
    fn from(why: String) -> Unmade {
        Unmade { why, left: None, silent: None }
    }
}

/// The Worktree that stands whole at the folder of `plan`, on its branch, with no mark of a task on it yet: what git leaves when it has made the folder and then stops. Only looks.
fn leftover(plan: &Plan) -> Option<Leftover> {
    let Stand::Whole { head } = stand(&plan.project.main, &plan.path, &plan.branch) else { return None };
    let admin = git_dir_of(&plan.path)?;
    fs::symlink_metadata(admin.join(MARKER)).is_err().then(|| Leftover { plan: plan.clone(), head, admin, strict: false })
}

/// The words of a Retry that finds the Worktree that git left not as it was left, where the Worktree was found again after a window ended (`Leftover::strict`).
const NOT_AS_LEFT: &str = tr_const!("The Worktree is not as it was left any more, so nothing was made.");

/// `make_files_unless`, and where it fails with a Worktree that git made whole (and nobody had marked) the Worktree is told with the answer. It is the one that git made only where nothing was at
/// the folder before git was asked: a Worktree that stood there already, or that another making has made and marked, is somebody's, is never told as the leftover, and is not touched.
pub fn make_files_leaving(plan: &Plan, stop: &Stop) -> Result<Made, Unmade> {
    let free = fs::symlink_metadata(&plan.path).is_err();
    make_files_unless(plan, stop).map_err(|why| Unmade { left: if free { leftover(plan) } else { None }, why, silent: None })
}

/// A Retry that goes on in `left`: the Worktree is marked as a task and given the submodules and the files that the making had not come to. Git is asked to make nothing, so no branch is made
/// and no hook is run again, and nothing that is there is written over or removed. None where the folder is not as it was left (it is gone, or is a part of one, or is on another branch or
/// commit, or was marked since, or git lists no such folder for the project): the caller then makes the Worktree afresh, which plans again. Else the answer of going on, which can be that the
/// mark could not be written (the Worktree is then left as it is, and told again as the leftover, to be tried again). Where git cannot be asked at all (it did not answer, or could not be run) the
/// folder is not judged: that says nothing of it, so the answer is an `Unmade::silent` that tells the same Worktree as the leftover, and nothing is made in its place, written or taken away. The next
/// Retry asks git again.
pub fn resume(left: &Leftover, stop: &Stop) -> Option<Result<Made, Unmade>> {
    let Some(now) = leftover(&left.plan).filter(|now| now.head == left.head && same_place(&now.admin, &left.admin)) else {
        // `stand` reads a git that did not answer as a git that lists nothing for the folder, and a Worktree that is judged gone on that is made again beside the one that stands, on a second branch.
        if let Err(said) = list(&left.plan.project.main) {
            return Some(Err(Unmade { why: said.clone(), left: Some(left.clone()), silent: Some(said) }));
        }
        // A Worktree that was found again after the window that held it ended is never made afresh: the Retry says that it is not as it was left, and the person decides.
        return left.strict.then(|| Err(Unmade::from(tr!(NOT_AS_LEFT).to_string())));
    };
    if stop.asked() {
        return Some(Err(Unmade::from(STOPPED_FIRST.to_string())));
    }
    Some(match mark(&now.plan) {
        Ok(created) => Ok(carry_to(&now.plan, created, stop)),
        Err(why) => Err(Unmade { why, left: Some(now), silent: None }),
    })
}

/// A Retry found `left` not as it was left (`resume` said none) and made the Worktree afresh at `made`, which went well: the making is done, so the record that kept it is taken away and no window
/// after this one is offered a making that was made good in another Worktree. Only the record that git's stop kept for this folder, branch and commit is taken away. One that says otherwise (another
/// making wrote its own in the same folder of git's, after a step of its setup failed there) and a Worktree that bears a mark of a task (somebody went on in it) are not this making's and stay, as
/// does the record where `made` is the same folder, and where a Cancel came: that is the last word, and what was kept is kept, as it is for a Retry that is refused. No Worktree, branch or file is
/// touched. True where a record was taken away.
pub fn forget_moved(left: &Leftover, made: &Path, stop: &Stop) -> bool {
    if stop.asked() || same_place(&left.plan.path, made) {
        return false;
    }
    let ours = held::Held::read(&left.admin).is_some_and(|kept| {
        kept.kind == held::Kind::Git && kept.branch == left.plan.branch && kept.head == left.head && same_place(Path::new(&kept.path), &left.plan.path)
    });
    if !ours || fs::symlink_metadata(left.admin.join(MARKER)).is_ok() {
        return false;
    }
    held::Held::forget(&left.admin);
    true
}

/// A Retry went on from a card that held only the record of an earlier attempt in `admin` (the Retry before it was refused, or a Cancel stopped it, before it made a Worktree) and made the
/// Worktree afresh at `made`, which went well: the making is done, so that record is taken away and no window after this one is offered it. Only the record that git's stop kept, in a folder of
/// git's that bears no mark of a task, is. One that says otherwise is another making's, and stays, as it does where `made` is the Worktree that the record is of, and where a Cancel came, which is
/// the last word. No Worktree, branch or file is touched. True where a record was taken away.
pub fn forget_kept(admin: &Path, made: &Path, stop: &Stop) -> bool {
    if stop.asked() {
        return false;
    }
    let ours = held::Held::read(admin).is_some_and(|kept| kept.kind == held::Kind::Git && !same_place(Path::new(&kept.path), made));
    if !ours || fs::symlink_metadata(admin.join(MARKER)).is_ok() {
        return false;
    }
    held::Held::forget(admin);
    true
}

/// What a step that failed stood on. A retry is run only where all of it still stands.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Seal {
    /// The project: the first worktree of the repository.
    pub main: PathBuf,
    /// The checkout that the person was in, which is where the project's file of settings is read.
    pub top: PathBuf,
    /// The folder of the Worktree, as the system names it.
    pub path: PathBuf,
    pub branch: String,
    /// The commit that the folder was on when the step failed.
    pub head: String,
    /// The line that was run, as the setup or the command was given.
    pub command: String,
    /// The name of the task.
    pub name: String,
    /// Git's folder for the Worktree, which says which registration the folder is (`same_registration`). Empty where git has none of its own to name: nothing is then asked of it.
    pub admin: PathBuf,
}

/// What a step that failed stood on, read from the Worktree as it is: none where the commit it is on cannot be read.
pub fn seal(plan: &Plan, made: &Made, command: &str) -> Option<Seal> {
    let head = ask(&made.path, &["rev-parse", "HEAD"]).ok()?;
    Some(Seal {
        main: plan.project.main.clone(),
        top: plan.project.top.clone(),
        path: made.path.clone(),
        branch: made.branch.clone(),
        head,
        command: command.to_string(),
        name: plan.name.clone(),
        admin: git_dir_of(&made.path).unwrap_or_default(),
    })
}

/// Whether the folder at `path` is the Worktree that git keeps in `admin`: the file `.git` of the folder names that folder of git's, and the folder of git's names the folder back. A folder that was
/// replaced by another Worktree or by a clone, or that git's folder was made again for, is not. Only looks. An `admin` that is empty names nothing to ask.
pub fn same_registration(admin: &Path, path: &Path) -> bool {
    if admin.as_os_str().is_empty() {
        return true;
    }
    if git_dir_of(path).is_none_or(|found| !same_place(&found, admin)) {
        return false;
    }
    // The way back: the folder of git's says where its Worktree is, by the file that the Worktree has to name it (a path that is not whole is read from git's folder, as git does).
    crate::os_fs::read_note(&admin.join("gitdir"))
        .and_then(|text| text.lines().next().map(|line| PathBuf::from(line.trim())))
        .map(|file| if file.is_absolute() { file } else { admin.join(file) })
        .and_then(|file| file.parent().map(Path::to_path_buf))
        .is_some_and(|there| same_place(&there, path))
}

/// What is not as it was since a step failed. Each says that nothing is run again until it is put back.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Drift {
    /// The folder of the Worktree is not there any more.
    Folder,
    /// The project is not the one the Worktree was made from: its folder is gone, or git does not list the Worktree among its own.
    Project,
    /// The folder is on another branch.
    Branch,
    /// The folder is on another commit.
    Revision,
    /// The line to run is another from the one that failed (the project's file of settings, or the command in the config, says something else now).
    Setup,
    /// The step that stopped has nothing to run again.
    NoStep,
    /// The folder is not the Worktree that was made: git keeps another folder for it, or none that names it (`same_registration`), so it was replaced, or made again, since.
    Identity,
    /// Git could not be asked (it did not answer, or could not be run): nothing is known of the folder, so it is not said to have moved. Nothing is run or made, and the next press asks again.
    Silent,
}

/// The line that `stage` would run now: the project's setup as its file says it today, or the command of the config that the window gives as `own_now`.
fn line_now(seal: &Seal, stage: Stage, own_now: Option<&str>) -> Option<String> {
    match stage {
        Stage::Setup => read_settings(&seal.top).0.setup,
        Stage::Own => own_now.map(|line| line.trim().to_string()).filter(|line| !line.is_empty()),
        Stage::Git => None,
    }
}

/// What is not as it was for the Worktree that a step stood on, whatever the step: the folder, the project, the folder's own registration, the branch and the commit, in that order,
/// and none where all stand. It reads and writes nothing.
pub fn moved(seal: &Seal) -> Option<Drift> {
    // The folder first: nothing else is asked of one that is gone.
    if !fs::symlink_metadata(&seal.path).is_ok_and(|meta| meta.is_dir()) {
        return Some(Drift::Folder);
    }
    if !seal.main.is_dir() || !seal.top.is_dir() {
        return Some(Drift::Project);
    }
    // A git that does not answer is told as that: it is no word on the project, which a listing that does not hold the folder is.
    let Ok(all) = list(&seal.main) else { return Some(Drift::Silent) };
    let Some(entry) = all.iter().skip(1).find(|entry| same_place(&entry.path, &seal.path)) else { return Some(Drift::Project) };
    // A folder that git lists on the branch and the commit but that is another Worktree than the one that was made (the folder was replaced, or its registration made again) is not gone on in.
    if !same_registration(&seal.admin, &seal.path) {
        return Some(Drift::Identity);
    }
    if entry.branch.as_deref() != Some(seal.branch.as_str()) {
        return Some(Drift::Branch);
    }
    // The commit is asked of the folder itself, as it is now, and not of what the listing said. A commit that git does not say is no other commit than the one that was kept.
    match ask(&seal.path, &["rev-parse", "HEAD"]) {
        Err(_) => Some(Drift::Silent),
        Ok(head) if head != seal.head => Some(Drift::Revision),
        Ok(_) => None,
    }
}

/// What is not as it was for a step of `stage` that failed on `seal`: the folder, the project, its registration, the branch, the commit and the line to run, in that order, and none where all
/// stand. It reads and writes nothing. `own_now` is the command that the config gives for a new Worktree now.
pub fn drift(seal: &Seal, stage: Stage, own_now: Option<&str>) -> Option<Drift> {
    if stage == Stage::Git {
        return Some(Drift::NoStep);
    }
    if let Some(gone) = moved(seal) {
        return Some(gone);
    }
    if line_now(seal, stage, own_now).as_deref().map(str::trim) != Some(seal.command.trim()) {
        return Some(Drift::Setup);
    }
    None
}

/// What stands at `path` for a Thread that goes on in it (`stand`), and where it does, whether it is the Worktree that git keeps in `admin` (`same_registration`): one that was replaced is told as
/// a part of a Worktree that is no whole one of the task.
pub fn stand_as(main: &Path, path: &Path, branch: &str, admin: &Path) -> Stand {
    match stand(main, path, branch) {
        Stand::Whole { .. } if !same_registration(admin, path) => Stand::Partial { why: tr!("it is not the Worktree that was made").to_string() },
        other => other,
    }
}

/// Runs the step that failed again, in the folder that it failed in and with the line that it failed with: nothing is run where `drift` finds anything not as it was (the answer is
/// that), and no other step is run. What the step did the first time stays where it is. It ends at a `Stop`, as the first run did.
pub fn retry(seal: &Seal, stage: Stage, own_now: Option<&str>, stop: &Stop) -> Result<Setup, Drift> {
    if let Some(moved) = drift(seal, stage, own_now) {
        return Err(moved);
    }
    Ok(match stage {
        Stage::Setup => setup(&seal.path, &seal.top, &seal.name, &seal.command, SETUP_PATIENCE, stop),
        Stage::Own => run_own(&seal.path, &seal.top, &seal.name, &seal.command, SETUP_PATIENCE, stop),
        Stage::Git => return Err(Drift::NoStep),
    })
}

/// A line of what a step said, as a person reads it: no escapes of a terminal, no character that shows nothing or turns the text round, blanks trimmed, and not wider than `width`.
/// None for a line that says nothing.
fn clean_line(line: &str, width: usize) -> Option<String> {
    // What a progress bar wrote before a carriage return was written over by what follows it; the escapes are found by the one grammar that the places that clean a stranger's text share
    // (the Thread's own cleaner is not in a build without the window, which this runs in as well).
    let written = crate::escapes::without_escapes(line);
    let plain = written.trim_end_matches('\r').rsplit('\r').next().unwrap_or_default();
    let shown: String = plain.chars().map(|ch| if ch == '\t' { ' ' } else { ch }).filter(|ch| !ch.is_control() && !crate::graphemes::is_unseen(*ch)).collect();
    let shown = shown.trim();
    (!shown.is_empty()).then(|| crate::graphemes::head(shown, width).to_string())
}

/// What a refusal said, from its words and not from a log: cleaned as `output_of` cleans a line, broken into rows of at most `width` at a blank where there is one, and the first
/// `lines` rows of them (a refusal says why at its start, and what it left behind after that), with an ellipsis at the end of the last where something was left out. A row with no blank
/// in it (a path) is broken after a slash, so that no name is split in the middle. Nothing is read from a disk.
pub fn rows_of(text: &str, lines: usize, width: usize) -> Vec<String> {
    let width = width.max(1);
    let mut rows: Vec<String> = Vec::new();
    let mut left_out = false;
    'text: for line in text.lines().filter_map(|line| clean_line(line, usize::MAX)) {
        let mut rest = line.as_str();
        while !rest.is_empty() {
            if rows.len() == lines {
                left_out = true;
                break 'text;
            }
            let row = crate::graphemes::head(rest, width);
            let cut = if row.len() < rest.len() {
                row.rfind(' ').filter(|at| *at > 0).or_else(|| row.rfind('/').filter(|at| *at > 0).map(|at| at + 1)).unwrap_or(row.len())
            } else {
                row.len()
            };
            rows.push(rest[..cut].trim_end().to_string());
            rest = rest[cut..].trim_start();
        }
    }
    if let Some(last) = rows.last_mut().filter(|_| left_out) {
        last.push('\u{2026}');
    }
    rows
}

/// The last `lines` lines of what a step said, from the log that it wrote (`Setup::Failed::log`): the end of the file only is read, a line is at most `width` wide and has nothing in
/// it that a terminal would act on, and the line that begins the log (`$ command`, which the Thread says in its own place) is left out. A line that is not UTF-8 is read in the OEM page of
/// a Windows computer, where a program printed it. Where the log cannot be read there are none.
pub fn output_of(log: &Path, lines: usize, width: usize) -> Vec<String> {
    use std::io::{Read as _, Seek as _, SeekFrom};
    let Ok(mut file) = fs::File::open(log) else { return Vec::new() };
    let Ok(size) = file.metadata().map(|meta| meta.len()) else { return Vec::new() };
    let cut = size > OUTPUT_READ;
    if cut && file.seek(SeekFrom::Start(size - OUTPUT_READ)).is_err() {
        return Vec::new();
    }
    let mut bytes = Vec::new();
    if file.take(OUTPUT_READ).read_to_end(&mut bytes).is_err() {
        return Vec::new();
    }
    // What a program of Windows prints on a console is in the OEM page of the computer (866 on a Russian one), and read as UTF-8 it is only replacement characters. Each line is read as
    // `acp::program_text` reads a program's words, by itself: the line that Cursio wrote (UTF-8) stands beside the lines of the program (the page), and a read that began in the middle of a letter
    // harms the line that it cut and no other.
    let read: Vec<String> = bytes.split(|byte| *byte == b'\n').map(crate::acp::program_text).collect();
    let mut all: Vec<&str> = read.iter().map(String::as_str).collect();
    // Where the file was read from its middle, the first line is the end of one; where it was read whole, it is the command that was run.
    if !all.is_empty() && (cut || all[0].starts_with("$ ")) {
        all.remove(0);
    }
    let mut kept: Vec<String> = all.into_iter().filter_map(|line| clean_line(line, width)).collect();
    let from = kept.len().saturating_sub(lines);
    kept.split_off(from)
}
