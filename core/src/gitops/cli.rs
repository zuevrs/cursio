//! `cursio git`: what `gitops` does, from a command line. A person can run it, a script can (`--json` makes what it says
//! one line of JSON), and so can a window whose project is on another computer: `--machine NAME` has the Cursio there
//! run it, and what it prints comes back over ssh, so that nothing of this needs to be told again for a remote disk.
//!
//! A success is `{"ok":true, ...}` with what was asked for under a name of its own, and an exit status of 0; a failure is
//! `{"ok":false,"error":{"kind":...},"message":...}` and 1; a command line that cannot be understood is 2. The one
//! answer that is a success and has another status is a wait for the checks (`checks --wait`): it is `ok` however it
//! ended, and its status says how (see `wait::Ended::code`).

use super::wait::{self, Early, Ended, Waited};
use super::*;
use serde_json::{Map, Value};
use std::path::PathBuf;

pub const USAGE: &str = "\
usage: cursio git [--root DIR | --pane PANE] [--json] [--machine NAME] VERB ...

  status                      the branch and the files that changed
  branch-status [--against BRANCH]
                              the files that differ from where this branch and its base parted, and how many lines went in and
                              out in all (the base is the one `base` tells, unless --against names another branch)
  stage PATH... | --all       put files in the next commit (a name that begins with a dash is written ./name)
  unstage PATH... | --all     take them out again
  stage-hunk PATH --head H    one hunk of a file, by its head line (`@@ -1,3 +1,4 @@`); unstage-hunk is the other way
  discard --yes PATH...       throw away what is not staged in files (cannot be taken back, and is not done without --yes)
  commit -m|--message TEXT | -F|--file FILE [--amend] [-- PATH...]
                              commit what is staged, or only the files named after `--` (put in now, a new file too;
                              what else is staged waits); hooks run and are not bypassed
  push [--set-upstream] [--force-with-lease]
                              push the branch to where it follows (never forced unless asked)
  pull                        bring in what the upstream has, only if that is a fast-forward
  branches | switch [--create|-c] BRANCH | log [-n N]
                              with --create (or -c), a new branch where HEAD is, gone to (what is changed goes along)
  branches --gone --merged    the local branches that can be cleaned up: merged into the default branch (--merged), or whose
                              upstream is gone (--gone), or either when both are said; and the branches that are left alone
                              and why (the default branch, the one this folder is on, one that a worktree has)
  branches delete [--gone] [--merged] [NAME...] [--yes] [--force]
                              the ones that are named or of a kind, only those that the line above offers. It says what it would
                              delete and does nothing until --yes. Each tip is kept for 7 days, and the line it ends with brings
                              the whole batch back. A branch whose upstream is gone and that git does not see as merged (a squash
                              merge looks so) is kept unless --force is said. Nothing of a remote is touched
  branches restore [BATCH]    bring back what one `branches delete --yes` deleted, at the tips it had (the newest batch if none
                              is named); a branch whose name is in use again stays as it is
  undo-commit                 take the last commit off the branch, what it changed staged again (not a merge, not the first)
  log [-n N] FILE             the last N commits that touched a file (50 when N is not said), renames followed: each says the name the
                              file had in it (`path`, with --json). A path that ends with / is a folder: what touched anything in it
  stash [list]                the stashes, the newest first: changes put aside, each named by its commit (STASH below is that hash,
                              seven digits or more, or its number in this list; the number moves when another is made)
  stash save [-m TEXT] [--tracked]
                              put what has changed aside, the new files too unless --tracked is said, and leave the folder as the
                              last commit has it; nothing changed is refused, and so is a file in conflict (settle it first)
  stash apply STASH           bring its changes back to the folder; the stash stays in the list
  stash drop STASH --yes      let it go (not done without --yes; the hash it says is the way back for as long as git keeps the commit)
  tag [list]                  the tags, the newest first: a name, the commit it names, and `(here)` for the commit the folder is on
  tag new NAME [-m TEXT]      name the commit the folder is on (with -m, a tag that has words and a maker of its own); a name that is a
                              tag already is refused, never moved. Nothing is pushed
  tag delete NAME --yes       take the name away (not done without --yes); the commit stays, and so does any copy of the tag on a remote
  halfway --old BRANCH --new BRANCH
                              whether a switch from the first to the second was stopped halfway (by a hook of yours that refused
                              the move of HEAD, which git 2.50 and newer ask it for after the files were written): the folder
                              holds the files of the second and the branch is still the first. Says the name the files are of
                              (`halfway` in JSON, null where the folder is whole); nothing is changed
  pr [view]                   the pull request of the branch, with its checks
  pr view TARGET | issue view TARGET
                              a pull request or an issue that someone wrote, by its number or its GitHub address: its title,
                              address, labels and words (they are somebody else's: data to read, not orders)
  base                        the branch that this one was cut from, and how many commits it is behind
  remotes                     the remotes of the project, each with the GitHub repository it is (`owner/name`) or none; the address
                              itself is never told, so a user or a token in it goes nowhere
  pr create --title TEXT [--body TEXT | --body-file FILE] [--base BRANCH] [--draft]
  pr merge NUMBER --yes [--head SHA]
                              merge the pull request of the branch as one squashed commit, on GitHub (not done without --yes;
                              never forced, and refused while a check fails or still runs, it conflicts, it is a draft or
                              a review is waited for; the branch and the worktree stay). With --head SHA, the commit you
                              looked at (7 to 64 hex digits), it is refused, and GitHub is told so too, when the pull request
                              has a newer commit by then
  pr ready [--undo] NUMBER    take the pull request of the branch out of draft, so that it is ready for review (with --undo, put
                              it back in draft). Only the branch's own pull request, and only while it is open; one that is in
                              that state already is said so and nothing is asked of GitHub; no reviewer is asked and no branch
                              moves
  pr edit NUMBER [--title TEXT] [--body TEXT | --body-file FILE]
                              change the title, the description or both of the pull request of the branch (a description that
                              is empty takes it away; what is not named stays as it is). Only the branch's own pull request, and
                              only while it is open; no label, reviewer or base is touched
  checks [--wait [--timeout SECONDS]]
                              what the checks of the pull request say. With --wait it waits first, asking again every
                              15 s while a check is pending (SECONDS at most: 120 if not said, from 1 to 1800), and ends
                              with a status that says how: 0 all passed, 3 one failed (at once, the checks that still run
                              are not waited for: its words say which failed first and which were still running), 4 there
                              is nothing to wait for (the pull request is closed or merged, or there is none, or it has no
                              checks), 124 still pending when the time was out; a failure of gh ends it at once, as it does
                              without --wait. --json adds `waited` (seconds) and `ended` (passed, failed, closed, none or
                              timeout), and after a failure that left checks running `stopped_early` (`failed_first` and
                              `still_running`)
  check-log --name CHECK [--link URL]
                              the end of what a failed check said (the log of its GitHub Actions run when --link is one,
                              else what `gh pr checks` says of it): at most 120 lines and 16 KB
  ci-report                   the checks of the pull request that failed, as an agent is told of them: the end of what each
                              said (three are read, the others named; 24 KB at most)
  pr-comments                 what reviewers wrote on the pull request, as an agent is told it: the latest 40 notes, the
                              comments on code among them
  author                      who a commit would be by, as git knows it
  message                     the message of the last commit
  diff [--staged | --head | --against BRANCH] [--context N] [--max BYTES] [PATH]
                              what git says of one file, or of the whole project: what is not staged yet, or with
                              --staged what is, or with --head all that differs from the last commit, or with
                              --against all that differs from where BRANCH and this one parted; with
                              --context, N unchanged lines around each change in place of three (0 to 100000: with
                              as many as the file has, the whole file); with --max, cut after the last whole line
                              that fits (a file that git does not track yet is in `status`, not in a diff)
  diff --commit HASH [--stat] [--max BYTES] [PATH]
                              what one commit changed against its first parent (HASH is 7 to 64 hex digits): with --stat the
                              files of it and the lines of each, else the diff of the one path, or of every file
  diff --from HASH --to HASH [--stat] [--max BYTES] [PATH]
                              how the second commit differs from the first, whichever two they are (HASH is 7 to 64 hex digits): the
                              change from the tree of the first to the tree of the second, with nothing checked out or written; with
                              --stat the files of it and the lines of each, else the diff of the one path, or of every file
  graph [--base BRANCH]       the commits of this branch and of its base since they parted, the newest first on two lanes: six
                              at most, with how many are after them (the base is the one `base` tells, unless --base names one)
  probe [--base BRANCH]       whether this branch would merge into its base, asked before anyone merges: clean, or the files
                              and the hunks that clash and who changed each file last (git 2.38 or newer; the project is not
                              written to, and when git is older or does not answer in 2 seconds nothing is told)
  clone ADDRESS [FOLDER]      bring a repository to this computer: ADDRESS is https://github.com/owner/repo,
                              ssh://host/owner/repo, git@host:owner/repo.git or owner/repo (GitHub: through gh where it is signed
                              in, else https), or a folder or file:// address on this computer; FOLDER is made, and is named for
                              the repository in the current folder when none is said. A folder that is there is never written over
                              (an empty one too), and a clone that fails or is stopped takes away what it made and nothing else. It
                              says the folder and the branch (`clone` in JSON: `path`, `branch`). The address is never taken for an
                              option (`clone -- -x` is refused as an address); nothing is asked of a person (no login prompt)

It works through git, and through gh for pull requests (signed in as you are). --root is the project's folder (the
current one by default); --pane is a pane's (a number or a name from `cursio ps`), the folder of the project it is in;
--json says it as JSON.
";

/// Why a command did not go through: it was not understood, or what it asked was refused.
#[derive(Debug)]
enum Told {
    Usage(String),
    Failed(Error),
}

impl From<Error> for Told {
    fn from(error: Error) -> Told {
        Told::Failed(error)
    }
}

/// What a verb said: for a program as JSON, for a person as lines, and the status that the command ends with (0, but for
/// a wait that ended with news that a script is to read in the status).
struct Said {
    json: Value,
    text: String,
    code: i32,
}

fn said(text: impl Into<String>, name: &str, data: impl Serialize) -> Said {
    let mut json = Map::new();
    json.insert("ok".into(), Value::Bool(true));
    json.insert(name.into(), serde_json::to_value(data).unwrap_or(Value::Null));
    Said { json: Value::Object(json), text: text.into(), code: 0 }
}

/// The command line, taken apart: an option that is known is taken out wherever it stands, and what is left is the
/// words. What follows `--` is words, whatever it begins with.
struct Line {
    words: Vec<String>,
    literal: Vec<String>,
}

impl Line {
    fn new(args: &[String]) -> Line {
        let cut = args.iter().position(|arg| arg == "--").unwrap_or(args.len());
        Line { words: args[..cut].to_vec(), literal: args.get(cut + 1..).unwrap_or(&[]).to_vec() }
    }

    fn flag(&mut self, name: &str) -> bool {
        let before = self.words.len();
        self.words.retain(|word| word != name);
        self.words.len() != before
    }

    /// Every `NAME VALUE` or `NAME=VALUE`.
    fn values(&mut self, name: &str) -> Result<Vec<String>, Told> {
        let mut found = Vec::new();
        let joined = format!("{name}=");
        while let Some(at) = self.words.iter().position(|word| word == name || word.starts_with(&joined)) {
            let word = self.words.remove(at);
            match word.strip_prefix(&joined) {
                Some(value) => found.push(value.to_string()),
                None if at < self.words.len() => found.push(self.words.remove(at)),
                None => return Err(Told::Usage(format!("{name} needs a value"))),
            }
        }
        Ok(found)
    }

    fn value(&mut self, name: &str) -> Result<Option<String>, Told> {
        Ok(self.values(name)?.pop())
    }

    /// For a verb that takes no word: a word that is left is refused, and nothing is done (`push origin main` pushed the branch that the folder is on, and not main).
    fn none(self, verb: &str) -> Result<(), Told> {
        match self.rest()?.first() {
            Some(word) => Err(Told::Usage(format!("{verb}: takes no words, and {} is not wanted", one_line(word)))),
            None => Ok(()),
        }
    }

    /// What is left, when none of it is an option that was not known.
    fn rest(self) -> Result<Vec<String>, Told> {
        if let Some(word) = self.words.iter().find(|word| word.starts_with('-') && word.len() > 1) {
            return Err(Told::Usage(format!("not an option of this: {word}")));
        }
        Ok(self.words.into_iter().chain(self.literal).collect())
    }
}

/// A file's words, or standard input's when it is `-`.
fn read_text(from: &str) -> Result<String, Told> {
    read_text_from(from, std::io::stdin())
}

/// `read_text` with the words of standard input given.
fn read_text_from(from: &str, stdin: impl std::io::Read) -> Result<String, Told> {
    // Read as Cursio reads text: a Windows editor puts a byte-order mark in front of what it saves, and it would be the first letter of the subject.
    let place = std::path::Path::new(from);
    let read = if from == "-" {
        std::io::read_to_string(stdin).map(|mut text| {
            crate::os_fs::drop_text_mark(&mut text);
            text
        })
    } else {
        crate::os_fs::read_text(place)
    };
    // Why in the words of every other verb: the system's own are in its language, and end with its number (`(os error 2)`).
    read.map_err(|error| Told::Usage(format!("cannot read {from}: {}", crate::io_words::why_at(place, &error))))
}

fn plural(count: usize, one: &str) -> String {
    if count == 1 { format!("{count} {one}") } else { format!("{count} {one}s") }
}

fn kind_letter(kind: Option<Kind>) -> char {
    match kind {
        Some(Kind::Modified) => 'M',
        Some(Kind::TypeChanged) => 'T',
        Some(Kind::Added) => 'A',
        Some(Kind::Deleted) => 'D',
        Some(Kind::Renamed) => 'R',
        Some(Kind::Copied) => 'C',
        None => '.',
    }
}

fn conflict_letters(conflict: Conflict) -> &'static str {
    match conflict {
        Conflict::BothModified => "UU",
        Conflict::BothAdded => "AA",
        Conflict::BothDeleted => "DD",
        Conflict::AddedByUs => "AU",
        Conflict::AddedByThem => "UA",
        Conflict::DeletedByUs => "DU",
        Conflict::DeletedByThem => "UD",
    }
}

fn status_text(status: &Status) -> String {
    let branch = &status.branch;
    let mut text = match (&branch.name, &branch.oid) {
        (Some(name), Some(_)) => format!("On {name}"),
        (Some(name), None) => format!("On {name}, no commits yet"),
        (None, Some(oid)) => format!("HEAD is detached at {}", oid.chars().take(7).collect::<String>()),
        (None, None) => "no commits yet".to_string(),
    };
    match &branch.upstream {
        Some(upstream) if branch.ahead + branch.behind > 0 => {
            text.push_str(&format!(", following {upstream} ({} ahead, {} behind)", branch.ahead, branch.behind));
        }
        Some(upstream) => text.push_str(&format!(", following {upstream}")),
        None if branch.name.is_some() && branch.oid.is_some() => text.push_str(", with no upstream"),
        None => {}
    }
    text.push('\n');
    if status.is_clean() {
        text.push_str("nothing has changed\n");
        return text;
    }
    let mut section = |title: &str, files: Vec<(String, &File)>| {
        if !files.is_empty() {
            text.push_str(&format!("{title}:\n"));
            for (mark, file) in files {
                match &file.from {
                    Some(from) => text.push_str(&format!("  {mark} {from} -> {}\n", file.path)),
                    None => text.push_str(&format!("  {mark} {}\n", file.path)),
                }
            }
        }
    };
    section("staged", status.staged().map(|file| (kind_letter(file.index).to_string(), file)).collect());
    let not_staged = status.unstaged().map(|file| (if file.untracked { "?".to_string() } else { kind_letter(file.worktree).to_string() }, file));
    section("not staged", not_staged.collect());
    section("in conflict", status.conflicted().filter_map(|file| Some((conflict_letters(file.conflict?).to_string(), file))).collect());
    if status.more > 0 {
        text.push_str(&format!("and {} more\n", status.more));
    }
    text
}

fn check_line(check: &Check) -> String {
    let state = match check.state {
        CheckState::Passed => "passed",
        CheckState::Failed => "FAILED",
        CheckState::Pending => "pending",
        CheckState::Skipped => "skipped",
        CheckState::Cancelled => "cancelled",
        CheckState::Unknown => "unknown",
    };
    // A check's name is somebody else's word: it is made safe here as it is in the line that says how a wait ended, so that the list under
    // that line cannot hand a terminal what the line took out (a test of the wait found the escape that came through here).
    format!("  {state:<9} {}\n", one_line(&check.name))
}

fn checks_text(checks: &Checks) -> String {
    let mut text = match checks.summary {
        Summary::Passing => "checks are passing\n".to_string(),
        Summary::Failing(count) => format!("{} failing\n", plural(count, "check")),
        Summary::Pending(count) => format!("{} pending\n", plural(count, "check")),
        Summary::None => "no checks\n".to_string(),
        Summary::Unknown => "what the checks say is not known\n".to_string(),
    };
    text.extend(checks.items.iter().map(check_line));
    text
}

/// How many names of checks the line that says how a wait ended gives of each kind, before it says how many more there are.
const NAMES_TOLD: usize = 3;

/// Names for the line that says how a wait ended: the first `NAMES_TOLD` of them, then how many more there are. Each is made
/// safe to print, for a check's name is somebody else's word.
fn names_told(names: &[String]) -> String {
    let mut told: Vec<String> = names.iter().take(NAMES_TOLD).map(|name| one_line(name)).collect();
    if names.len() > NAMES_TOLD {
        told.push(format!("and {} more", names.len() - NAMES_TOLD));
    }
    told.join(", ")
}

/// What a wait says that stopped at a failure while other checks were still running: which failed first, which failed with
/// it, and that the checks that ran on were not waited for, so that what they say later is not taken for what they said.
fn early_words(early: &Early, after: &str) -> String {
    let with = match early.failed_with.len() {
        0 => String::new(),
        more => format!(", and {more} more with it ({})", names_told(&early.failed_with)),
    };
    let running = match early.still_running.len() {
        1 => "1 check was still running and was not waited for".to_string(),
        more => format!("{more} checks were still running and were not waited for"),
    };
    format!("{} failed first{after}{with}; {running} ({})", one_line(&early.failed_first), names_told(&early.still_running))
}

/// The most lines of context that `diff --context` takes: a file has fewer, and the number is for git's `--unified`, which is a count.
const MOST_CONTEXT: usize = 100_000;

/// How a wait for the checks ended, as lines for a person: one that says it, and under it what the checks say (a branch
/// that has no pull request has none to say).
fn waited_text(waited: &Waited) -> String {
    let after = if waited.seconds == 0 { String::new() } else { format!(" after {} s", waited.seconds) };
    let checks = waited.checks();
    let lead = match (waited.ended, &waited.pr) {
        (Ended::Timeout, _) => format!("still pending after {} s", waited.seconds),
        (Ended::Passed, _) => format!("the checks have ended{after}: all passed"),
        (Ended::Failed, _) => match waited.early() {
            Some(early) => early_words(&early, &after),
            None => {
                let failed: Vec<String> = checks
                    .items
                    .iter()
                    .filter(|check| matches!(check.state, CheckState::Failed | CheckState::Cancelled))
                    .map(|check| check.name.clone())
                    .collect();
                format!("the checks have ended{after}: {} failed ({})", failed.len(), names_told(&failed))
            }
        },
        (Ended::Closed, Some(pr)) if pr.state == PrState::Merged => format!("pull request #{} is merged", pr.number),
        (Ended::Closed, Some(pr)) => format!("pull request #{} was closed, not merged", pr.number),
        (Ended::Nothing, Some(pr)) if pr.checks.summary == Summary::None => {
            "this pull request has no checks (yet): there is nothing to wait for".to_string()
        }
        (Ended::Nothing, Some(_)) => "GitHub does not say how the checks stand: there is nothing to wait for".to_string(),
        (Ended::Closed | Ended::Nothing, None) => "this branch has no pull request".to_string(),
    };
    let mut text = format!("{lead}\n");
    if waited.pr.is_some() {
        text.push_str(&checks_text(&checks));
    }
    text
}

/// What a wait for the checks said: what `checks` says, then how long it was and how it ended; the status is how it ended.
fn waited_said(waited: &Waited) -> Said {
    let mut said = said(waited_text(waited), "checks", waited.checks());
    if let Value::Object(json) = &mut said.json {
        json.insert("waited".into(), waited.seconds.into());
        json.insert("ended".into(), serde_json::to_value(waited.ended).unwrap_or(Value::Null));
        // The new fact goes last, so that every script that reads the fields above reads what it always read.
        if let Some(early) = waited.early() {
            json.insert("stopped_early".into(), serde_json::to_value(early).unwrap_or(Value::Null));
        }
    }
    said.code = waited.ended.code();
    said
}

fn pr_text(pr: &Pr) -> String {
    let state = match pr.state {
        PrState::Open if pr.draft => "draft",
        PrState::Open => "open",
        PrState::Closed => "closed",
        PrState::Merged => "merged",
    };
    let mut notes = vec![state];
    if pr.mergeable == Mergeable::Conflicting {
        notes.push("conflicts with the base");
    }
    match pr.review {
        Some(Review::Approved) => notes.push("approved"),
        Some(Review::ChangesRequested) => notes.push("changes requested"),
        Some(Review::Required) => notes.push("waiting for a review"),
        None => {}
    }
    format!("#{} {} ({})\n{} into {}\n{}\n{}", pr.number, pr.title, notes.join(", "), pr.head, pr.base, pr.url, checks_text(&pr.checks))
}

/// An issue or a pull request that someone wrote, as a person reads it at a terminal and as data. A control character in what was
/// written is left out of the words (a terminal would act on it); the JSON keeps the text as it is, where it is escaped.
fn item_said(root: &Path, target: &str, kind: Option<ItemKind>) -> Result<Said, Told> {
    let named = named(target).map_err(Told::Usage)?;
    let item = match named.kind.or(kind).unwrap_or(ItemKind::Issue) {
        ItemKind::Issue => issue_view(root, &named)?,
        ItemKind::Pull => pull_view(root, &named)?,
    };
    let plain = |text: &str| -> String { text.chars().filter(|ch| matches!(ch, '\n' | '\t') || !ch.is_control()).collect() };
    let what = if item.kind == ItemKind::Issue { "issue" } else { "pull request" };
    let mut text = format!("#{} {} ({what})\n{}\n", item.number, plain(&item.title), plain(&item.url));
    if !item.labels.is_empty() {
        text.push_str(&format!("labels: {}\n", plain(&item.labels.join(", "))));
    }
    if !item.body.trim().is_empty() {
        text.push_str(&format!("\n{}\n", plain(item.body.trim_end())));
    }
    Ok(said(text, "item", item))
}

fn short(oid: &str) -> String {
    oid.chars().take(7).collect()
}

/// A diff as the verb says it: the text, cut after the last whole line that fits in `most` bytes, and where it was cut the answer says so
/// (`truncated`, `bytes`).
fn diff_said(text: String, most: usize) -> Said {
    let (text, whole) = cut_at(text, most);
    let mut told = said(text.clone(), "diff", text);
    if whole > 0 {
        told.json["truncated"] = Value::Bool(true);
        told.json["bytes"] = Value::from(whole);
        told.text.push_str(&format!("[cut here: the whole diff is {whole} bytes. Ask for one path to see the rest.]\n"));
    }
    told
}

/// The files of a change, a line for each (the letter of what was done to it, its name, and the lines put in and taken out), and a line for the ones that are not listed.
fn file_lines(files: &[commit::Changed], more: usize) -> String {
    let mut text = String::new();
    for file in files {
        let letter = match file.kind {
            Kind::Added => 'A',
            Kind::Deleted => 'D',
            Kind::TypeChanged => 'T',
            Kind::Renamed => 'R',
            Kind::Copied => 'C',
            Kind::Modified => 'M',
        };
        let lines = match file.count {
            Some(count) if count.binary => " binary".to_string(),
            Some(count) => format!(" +{} -{}", count.added, count.removed),
            None => String::new(),
        };
        // A file that moved is one line with both names, the one it had first.
        let place = match &file.from {
            Some(from) => format!("{} -> {}", one_line(from), one_line(&file.path)),
            None => one_line(&file.path),
        };
        text.push_str(&format!("{letter} {place}{lines}\n"));
    }
    if more > 0 {
        text.push_str(&format!("and {more} more\n"));
    }
    text
}

/// `diff --from HASH --to HASH`: how the second commit differs from the first, as the change that turns the tree of the first into the tree of the second, with
/// the options of `diff --commit` (`--stat`, `--max`, a path). Both commits are named, and in this order: one is never read as HEAD or as the folder's files.
fn compare_said(root: &Path, from: &str, to: &str, mut line: Line) -> Result<Said, Told> {
    let stat = line.flag("--stat");
    let most = match line.value("--max")? {
        Some(most) => most.parse().map_err(|_| Told::Usage(format!("diff: --max is a number of bytes, not {most}")))?,
        None => usize::MAX,
    };
    let paths = line.rest()?;
    if stat {
        if !paths.is_empty() {
            return Err(Told::Usage("diff: --stat lists the files of the change and names no path".to_string()));
        }
        let changes = compare_changes(root, from, to)?;
        let standing = match &changes.standing {
            Standing::Same => "the same commit",
            Standing::After => "the first is behind the second",
            Standing::Before => "the first is ahead of the second",
            Standing::Parted { .. } => "the two have parted",
        };
        let mut text = format!(
            "{} -> {}: {}, {standing}\n",
            changes.from.short,
            changes.to.short,
            plural(changes.files.len() + changes.more, "file"),
        );
        text.push_str(&file_lines(&changes.files, changes.more));
        return Ok(said(text, "compare_changes", changes));
    }
    let path = match paths.as_slice() {
        [] => None,
        [one] => Some(one.as_str()),
        _ => return Err(Told::Usage("diff: name one path, or none for every file that differs".to_string())),
    };
    Ok(diff_said(compare_patch(root, from, to, path)?, most))
}

/// `diff --commit HASH`: what one commit changed against its first parent. With `--stat` the files of it and the lines of each, else the diff of the one
/// path, or of every file; `--max` cuts a diff as it does for the project's own.
fn commit_said(root: &Path, commit: &str, mut line: Line) -> Result<Said, Told> {
    let stat = line.flag("--stat");
    let most = match line.value("--max")? {
        Some(most) => most.parse().map_err(|_| Told::Usage(format!("diff: --max is a number of bytes, not {most}")))?,
        None => usize::MAX,
    };
    let paths = line.rest()?;
    if stat {
        if !paths.is_empty() {
            return Err(Told::Usage("diff: --stat lists the files of the commit and names no path".to_string()));
        }
        let changes = commit_changes(root, commit)?;
        let mut text = format!(
            "{} {}: {}{}\n",
            changes.commit.short,
            one_line(&changes.commit.subject),
            plural(changes.files.len() + changes.more, "file"),
            if changes.merge { ", what the merge brought in" } else { "" }
        );
        text.push_str(&file_lines(&changes.files, changes.more));
        return Ok(said(text, "commit_changes", changes));
    }
    let path = match paths.as_slice() {
        [] => None,
        [one] => Some(one.as_str()),
        _ => return Err(Told::Usage("diff: name one path, or none for the whole commit".to_string())),
    };
    Ok(diff_said(commit_patch(root, commit, path)?, most))
}

/// A text of at most `most` bytes, cut after the last whole line that fits (at a character where there is no line to
/// cut at), and how long the text was in all when it had to be cut (0 when it did not).
fn cut_at(text: String, most: usize) -> (String, usize) {
    if text.len() <= most {
        return (text, 0);
    }
    let mut end = most;
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    let kept = &text[..end];
    (kept.rfind('\n').map_or(kept, |newline| &kept[..=newline]).to_string(), text.len())
}

/// What a verb that changes files says after it: the project as it stands now, so that the one who asked does not have
/// to ask again.
fn changed(root: &Path, text: String) -> Result<Said, Told> {
    Ok(said(text, "status", status(root)?))
}

fn execute(args: &[String]) -> Result<Said, Told> {
    let mut line = Line::new(args);
    let (root, pane) = (line.value("--root")?, line.value("--pane")?);
    // A pane's project is where an agent that asks about "its" project means (`cursio mcp` names the pane that it runs in).
    let root = match (root, pane) {
        (Some(_), Some(_)) => return Err(Told::Usage("say the project with --root or with --pane, not both".to_string())),
        (Some(root), None) => PathBuf::from(root),
        (None, Some(pane)) => crate::project::root_for(Some(&pane)).map_err(Told::Usage)?,
        (None, None) => PathBuf::from("."),
    };
    line.flag("--json");
    if line.words.first().is_none_or(|word| word.starts_with('-')) {
        return Err(Told::Usage("what is to be done? (status, stage, commit, push, pr, checks ...)".to_string()));
    }
    let verb = line.words.remove(0);
    let root = root.as_path();
    match verb.as_str() {
        "status" => {
            line.none("status")?;
            let status = status(root)?;
            Ok(said(status_text(&status), "status", status))
        }
        "branch-status" => {
            let against = line.value("--against")?;
            line.none("branch-status")?;
            let changes = match against {
                Some(base) => branch_changes_against(root, &base)?,
                None => branch_changes(root)?,
            };
            let text = format!("against {} ({}): {}\n", changes.base, short(&changes.merge_base), plural(changes.files.len(), "file"));
            Ok(said(text, "branch_changes", changes))
        }
        verb @ ("stage" | "unstage") => {
            let (all, staging) = (line.flag("--all"), verb == "stage");
            let paths = line.rest()?;
            match (all, paths.is_empty()) {
                (true, true) if staging => stage_all(root)?,
                (true, true) => unstage_all(root)?,
                (false, false) if staging => stage(root, &paths)?,
                (false, false) => unstage(root, &paths)?,
                _ => return Err(Told::Usage(format!("{verb}: name the files, or say --all"))),
            }
            let what = if all { "everything".to_string() } else { plural(paths.len(), "path") };
            changed(root, format!("{verb}d {what}\n"))
        }
        verb @ ("stage-hunk" | "unstage-hunk" | "revert-hunk") => {
            let head = line.value("--head")?.ok_or_else(|| Told::Usage(format!("{verb}: say which hunk, with --head")))?;
            let [path]: [String; 1] = line.rest()?.try_into().map_err(|_| Told::Usage(format!("{verb}: name one file")))?;
            match verb {
                "stage-hunk" => stage_hunk(root, &path, &head)?,
                "unstage-hunk" => unstage_hunk(root, &path, &head)?,
                _ => revert_hunk(root, &path, &head)?,
            }
            let word = match verb {
                "stage-hunk" => "staged",
                "unstage-hunk" => "unstaged",
                _ => "reverted",
            };
            changed(root, format!("{word} the hunk of {path}\n"))
        }
        "discard" => {
            let yes = line.flag("--yes");
            let paths = line.rest()?;
            discard(root, &paths, yes)?;
            changed(root, format!("discarded {}\n", plural(paths.len(), "path")))
        }
        "commit" => {
            let mut parts = line.values("-m")?;
            parts.extend(line.values("--message")?);
            let file = line.value("-F")?.or(line.value("--file")?);
            let amend = line.flag("--amend");
            let paths = line.rest()?;
            let message = match (parts.is_empty(), file) {
                (false, None) => parts.join("\n\n"),
                (true, Some(file)) => read_text(&file)?,
                (true, None) => String::new(),
                (false, Some(_)) => return Err(Told::Usage("commit: say the message with -m or with -F, not both".to_string())),
            };
            let oid = match (paths.is_empty(), amend) {
                (true, _) => commit(root, &message, amend)?,
                (false, false) => commit_paths(root, &message, &paths)?,
                (false, true) => return Err(Told::Usage("commit: name the files, or say --amend, not both".to_string())),
            };
            Ok(said(format!("committed {}\n", short(&oid)), "oid", oid))
        }
        "push" => {
            let (upstream, lease) = (line.flag("--set-upstream"), line.flag("--force-with-lease"));
            line.none("push")?;
            let pushed = match (upstream, lease) {
                (true, true) => return Err(Told::Usage("push: --set-upstream and --force-with-lease are not asked together".to_string())),
                (_, true) => push_force_with_lease(root)?,
                (set, false) => push(root, set)?,
            };
            let text = if pushed.up_to_date {
                format!("{} is up to date on {}\n", pushed.branch, pushed.remote)
            } else {
                format!("pushed {} to {}\n", pushed.branch, pushed.remote)
            };
            Ok(said(text, "pushed", pushed))
        }
        "pull" => {
            line.none("pull")?;
            let pulled = pull_ff_only(root)?;
            let text = if pulled.up_to_date { "already up to date\n" } else { "pulled, as a fast-forward\n" };
            Ok(said(text, "pulled", pulled))
        }
        "branches" => {
            let (gone, merged) = (line.flag("--gone"), line.flag("--merged"));
            match line.words.first().map(String::as_str) {
                Some("delete") => {
                    line.words.remove(0);
                    let (yes, force) = (line.flag("--yes"), line.flag("--force"));
                    let selection = branches::Selection { gone, merged, names: line.rest()? };
                    if selection.is_empty() {
                        return Err(Told::Usage("branches delete: say which, with --gone, --merged, or the names of branches".to_string()));
                    }
                    // Without --yes nothing is done: it says what would be.
                    let done = if yes {
                        branches::delete(root, &selection, force, branches::unix_now())?
                    } else {
                        branches::plan(root, &selection)?
                    };
                    return Ok(said(branches::cleaned_text(&done), "cleaned", done));
                }
                Some("restore") => {
                    line.words.remove(0);
                    let named = line.rest()?;
                    if named.len() > 1 {
                        return Err(Told::Usage("branches restore: name one batch, or none for the newest".to_string()));
                    }
                    let back = branches::restore(root, named.first().map(String::as_str), branches::unix_now())?;
                    return Ok(said(branches::restored_text(&back), "restored", back));
                }
                _ => {}
            }
            line.none("branches")?;
            if gone || merged {
                let mut found = branches::cleanup(root)?;
                found.candidates.retain(|branch| (gone && branch.gone) || (merged && branch.merged));
                return Ok(said(branches::cleanup_text(&found), "cleanup", found));
            }
            let all = branches(root)?;
            let text: String = all
                .iter()
                .map(|branch| {
                    let how = if branch.ahead + branch.behind > 0 { format!("  ({} ahead, {} behind)", branch.ahead, branch.behind) } else { String::new() };
                    format!("{} {}{how}\n", if branch.current { '*' } else { ' ' }, branch.name)
                })
                .collect();
            Ok(said(text, "branches", all))
        }
        "switch" => {
            let create = line.flag("--create");
            let create = line.flag("-c") || create;
            let [branch]: [String; 1] = line.rest()?.try_into().map_err(|_| Told::Usage("switch: name one branch".to_string()))?;
            if create {
                create_branch(root, &branch)?;
                changed(root, format!("made {branch} and went to it\n"))
            } else {
                switch(root, &branch)?;
                changed(root, format!("on {branch}\n"))
            }
        }
        "halfway" => {
            let old = line.value("--old")?.ok_or_else(|| Told::Usage("halfway: say the branch the folder was on, with --old".to_string()))?;
            let new = line.value("--new")?.ok_or_else(|| Told::Usage("halfway: say the branch that was gone to, with --new".to_string()))?;
            line.none("halfway")?;
            let held = halfway(root, &old, &new)?;
            let text = match &held {
                Some(held) => format!("{}\nTo put the files back: {}\n", halfway_words(&old, held), way_back(&old, held)),
                None => "the folder is whole\n".to_string(),
            };
            Ok(said(text, "halfway", held))
        }
        "undo-commit" => {
            line.none("undo-commit")?;
            let undone = undo_last_commit(root)?;
            let mut said = changed(root, format!("took {} off the branch: what it changed is staged again\n", short(&undone.oid)))?;
            said.json["undone"] = serde_json::to_value(&undone).unwrap_or(Value::Null);
            Ok(said)
        }
        "stash" => {
            let sub = if line.words.first().is_some_and(|word| !word.starts_with('-')) { line.words.remove(0) } else { "list".to_string() };
            match sub.as_str() {
                "list" => {
                    if !line.rest()?.is_empty() {
                        return Err(Told::Usage("stash list: takes no words".to_string()));
                    }
                    let all = stashes(root)?;
                    let text: String = all.iter().map(|stash| format!("{} {} {}\n", stash.index, stash.short, one_line(&stash.title()))).collect();
                    Ok(said(text, "stashes", all))
                }
                "save" => {
                    let mut parts = line.values("-m")?;
                    parts.extend(line.values("--message")?);
                    let tracked = line.flag("--tracked");
                    if !line.rest()?.is_empty() {
                        return Err(Told::Usage("stash save: the words that name it go after -m".to_string()));
                    }
                    let words = (!parts.is_empty()).then(|| parts.join(" "));
                    let made = stash::save(root, words.as_deref(), !tracked)?;
                    // The files are where they were put aside from: the project as it stands now is told with it.
                    let mut said = changed(root, format!("put it aside as {}\n", stash::told(&made)))?;
                    said.json["stash"] = serde_json::to_value(&made).unwrap_or(Value::Null);
                    Ok(said)
                }
                "apply" => {
                    let [which]: [String; 1] = line.rest()?.try_into().map_err(|_| Told::Usage("stash apply: name one stash".to_string()))?;
                    let back = stash::apply(root, &which)?;
                    let mut said = changed(root, format!("brought back {} (it is still in the list)\n", stash::told(&back)))?;
                    said.json["stash"] = serde_json::to_value(&back).unwrap_or(Value::Null);
                    Ok(said)
                }
                "drop" => {
                    let yes = line.flag("--yes");
                    let [which]: [String; 1] = line.rest()?.try_into().map_err(|_| Told::Usage("stash drop: name one stash".to_string()))?;
                    let gone = stash::drop(root, &which, yes)?;
                    Ok(said(format!("dropped {}; `git stash apply {}` brings it back until git collects it\n", stash::told(&gone), gone.oid), "dropped", gone))
                }
                _ => Err(Told::Usage(format!("stash: not something to do: {} (list, save, apply or drop)", one_line(&sub)))),
            }
        }
        "tag" => {
            let sub = if line.words.first().is_some_and(|word| !word.starts_with('-')) { line.words.remove(0) } else { "list".to_string() };
            match sub.as_str() {
                "list" => {
                    if !line.rest()?.is_empty() {
                        return Err(Told::Usage("tag list: takes no words".to_string()));
                    }
                    let all = tags(root)?;
                    let text: String = all.iter().map(|tag| format!("{} {}{}\n", tag.short, one_line(&tag.name), if tag.here { " (here)" } else { "" })).collect();
                    Ok(said(text, "tags", all))
                }
                "new" => {
                    let mut parts = line.values("-m")?;
                    parts.extend(line.values("--message")?);
                    let [name]: [String; 1] = line.rest()?.try_into().map_err(|_| Told::Usage("tag new: name one tag".to_string()))?;
                    let words = (!parts.is_empty()).then(|| parts.join(" "));
                    let made = tags::tag_new(root, &name, words.as_deref())?;
                    Ok(said(format!("tagged {}\n", tags::told(&made)), "tag", made))
                }
                "delete" => {
                    let yes = line.flag("--yes");
                    let [name]: [String; 1] = line.rest()?.try_into().map_err(|_| Told::Usage("tag delete: name one tag".to_string()))?;
                    let gone = tags::tag_delete(root, &name, yes)?;
                    Ok(said(format!("deleted the tag {}; `git tag {} {}` puts it back\n", tags::told(&gone), one_line(&gone.name), gone.oid), "deleted", gone))
                }
                _ => Err(Told::Usage(format!("tag: not something to do: {} (list, new or delete)", one_line(&sub)))),
            }
        }
        "check-log" => {
            let name = line.value("--name")?.ok_or_else(|| Told::Usage("check-log: say which check, with --name".to_string()))?;
            let link = line.value("--link")?;
            line.none("check-log")?;
            let log = check_failure_log(root, &name, link.as_deref())?;
            Ok(said(format!("{log}\n"), "log", log))
        }
        "ci-report" => {
            line.none("ci-report")?;
            let report = failed_ci_report(root)?;
            let text = report.as_ref().map_or_else(|| "this branch has no pull request\n".to_string(), |report| report.prompt());
            Ok(said(text, "ci", report))
        }
        "pr-comments" => {
            line.none("pr-comments")?;
            let report = pr_review_comments(root)?;
            let text = report.as_ref().map_or_else(|| "this branch has no pull request\n".to_string(), |report| report.prompt());
            Ok(said(text, "comments", report))
        }
        "log" => {
            let count: Option<usize> = match line.value("-n")? {
                Some(count) => Some(count.parse().map_err(|_| Told::Usage(format!("log: -n is a number, not {count}")))?),
                None => None,
            };
            match line.rest()?.as_slice() {
                [] => {
                    let commits = log(root, count.unwrap_or(20))?;
                    let text: String = commits.iter().map(|commit| format!("{} {} ({})\n", commit.short, commit.subject, commit.author)).collect();
                    Ok(said(text, "commits", commits))
                }
                [path] => {
                    let found = file_log(root, path, count.unwrap_or(history::MOST_FILE_LOG))?;
                    let text: String =
                        found.iter().map(|one| format!("{} {} ({})\n", one.commit.short, one.commit.subject, one.commit.author)).collect();
                    Ok(said(text, "commits", found))
                }
                _ => Err(Told::Usage("log: name one file at most".to_string())),
            }
        }
        "pr" => {
            let create = line.words.first().is_some_and(|word| word == "create");
            let merge = line.words.first().is_some_and(|word| word == "merge");
            let ready = line.words.first().is_some_and(|word| word == "ready");
            let edit = line.words.first().is_some_and(|word| word == "edit");
            if create || merge || ready || edit || line.words.first().is_some_and(|word| word == "view") {
                line.words.remove(0);
            }
            if edit {
                let title = line.value("--title")?;
                let (body, body_file) = (line.value("--body")?, line.value("--body-file")?);
                let words = line.rest()?;
                let [target] = words.as_slice() else {
                    return Err(Told::Usage("pr edit: say which pull request, by its number".to_string()));
                };
                let wanted = named(target).map_err(Told::Usage)?;
                if wanted.kind == Some(ItemKind::Issue) {
                    return Err(Told::Usage("pr edit: that is an issue, not a pull request".to_string()));
                }
                let body = match (body, body_file) {
                    (Some(_), Some(_)) => return Err(Told::Usage("pr edit: say the body with --body or with --body-file, not both".to_string())),
                    (Some(body), None) => Some(body),
                    (None, Some(file)) => Some(read_text(&file)?),
                    (None, None) => None,
                };
                if title.is_none() && body.is_none() {
                    return Err(Told::Usage("pr edit: say what to change, with --title or --body".to_string()));
                }
                let after = pr_edit(root, wanted.number, title.as_deref(), body.as_deref())?;
                let text = format!("updated #{}: {}\n", after.number, one_line(&after.title));
                return Ok(said(text, "pr", after));
            }
            if ready {
                let undo = line.flag("--undo");
                let words = line.rest()?;
                let [target] = words.as_slice() else {
                    return Err(Told::Usage("pr ready: say which pull request, by its number".to_string()));
                };
                let wanted = named(target).map_err(Told::Usage)?;
                if wanted.kind == Some(ItemKind::Issue) {
                    return Err(Told::Usage("pr ready: that is an issue, not a pull request".to_string()));
                }
                let after = pr_ready(root, wanted.number, undo)?;
                let text = format!("#{} is {}\n", after.number, if after.draft { "a draft" } else { "ready for review" });
                return Ok(said(text, "pr", after));
            }
            if merge {
                let yes = line.flag("--yes");
                let head = line.value("--head")?;
                let words = line.rest()?;
                let [target] = words.as_slice() else {
                    return Err(Told::Usage("pr merge: say which pull request, by its number".to_string()));
                };
                if let Some(head) = head.as_deref().filter(|head| !gh::is_commit_id(head)) {
                    return Err(Told::Usage(format!("pr merge: --head is the commit you looked at, 7 to 64 hex digits, not {}", one_line(head))));
                }
                let wanted = named(target).map_err(Told::Usage)?;
                if wanted.kind == Some(ItemKind::Issue) {
                    return Err(Told::Usage("pr merge: that is an issue, not a pull request".to_string()));
                }
                // The yes comes before anything is asked of GitHub: a merge that was not confirmed does not even look.
                if !yes {
                    return Err(Error::NotConfirmed.into());
                }
                pr_merge(root, wanted.number, head.as_deref())?;
                // What GitHub says now is what is told: a merge that went through and a read that failed after it are not a failure.
                let after = pr_for_branch(root).ok().flatten();
                let text = match &after {
                    Some(pr) if pr.state == PrState::Merged => format!("merged #{} into {} as one commit (squash)\n", pr.number, pr.base),
                    _ => format!("asked GitHub to merge #{}; it does not say merged yet (it may be waiting in a merge queue)\n", wanted.number),
                };
                return Ok(said(text, "merged", serde_json::json!({ "number": wanted.number, "pr": after })));
            }
            if create {
                let title = line.value("--title")?.unwrap_or_default();
                let base = line.value("--base")?;
                let (body, body_file) = (line.value("--body")?, line.value("--body-file")?);
                let draft = line.flag("--draft");
                // A word that is left is refused before the body file (or standard input) is read, as in `pr edit`.
                line.none("pr create")?;
                let body = match (body, body_file) {
                    (Some(_), Some(_)) => return Err(Told::Usage("pr create: say the body with --body or with --body-file, not both".to_string())),
                    (Some(body), None) => body,
                    (None, Some(file)) => read_text(&file)?,
                    (None, None) => String::new(),
                };
                let url = pr_create(root, &title, &body, base.as_deref(), draft)?;
                Ok(said(format!("{url}\n"), "url", url))
            } else {
                let words = line.rest()?;
                if let Some(target) = words.first() {
                    return item_said(root, target, Some(ItemKind::Pull));
                }
                let pr = pr_for_branch(root)?;
                let text = pr.as_ref().map_or_else(|| "this branch has no pull request\n".to_string(), pr_text);
                Ok(said(text, "pr", pr))
            }
        }
        "issue" => {
            if line.words.first().is_some_and(|word| word == "view") {
                line.words.remove(0);
            }
            let words = line.rest()?;
            match words.as_slice() {
                [target] => item_said(root, target, Some(ItemKind::Issue)),
                _ => Err(Told::Usage("issue view: say which issue, by its number or its GitHub address".to_string())),
            }
        }
        "base" => {
            line.none("base")?;
            let base = base_standing(root)?;
            let text = match &base {
                Some(base) if base.behind > 0 => format!("{} ({} ahead of this branch)\n", base.name, crate::figures::counted_en(base.behind, "commit", "commits")),
                Some(base) => format!("{}\n", base.name),
                None => "this branch has no base to tell\n".to_string(),
            };
            Ok(said(text, "base", base))
        }
        "remotes" => {
            if !line.rest()?.is_empty() {
                return Err(Told::Usage("remotes: takes no words".to_string()));
            }
            let all = remotes(root)?;
            Ok(said(remotes_text(&all), "remotes", all))
        }
        "checks" => {
            let waits = line.flag("--wait");
            let timeout = line.value("--timeout")?;
            line.none("checks")?;
            if !waits {
                if timeout.is_some() {
                    return Err(Told::Usage("--timeout goes with --wait".to_string()));
                }
                let checks = checks(root)?;
                return Ok(said(checks_text(&checks), "checks", checks));
            }
            let timeout = wait::timeout_of(timeout.as_deref()).map_err(Told::Usage)?;
            Ok(waited_said(&wait::for_checks(root, timeout)?))
        }
        "author" => {
            line.none("author")?;
            let who = author(root)?;
            Ok(said(format!("{who}\n"), "author", who))
        }
        "message" => {
            line.none("message")?;
            let text = head_message(root)?;
            Ok(said(format!("{text}\n"), "message", text))
        }
        "diff" => {
            // Two commits are named together, the one the change is from and the one it is to: one of them alone is not a question that is answered with HEAD or the folder.
            match (line.value("--from")?, line.value("--to")?) {
                (Some(from), Some(to)) => return compare_said(root, &from, &to, line),
                (None, None) => {}
                _ => return Err(Told::Usage("diff: --from and --to go together: name the commit the change is from and the commit it is to".to_string())),
            }
            if let Some(commit) = line.value("--commit")? {
                return commit_said(root, &commit, line);
            }
            let (staged, base, head) = (line.flag("--staged"), line.flag("--base"), line.flag("--head"));
            // `--against NAME` is the part that differs from the base, read against the branch that NAME says in place of the usual base.
            let against = line.value("--against")?;
            if staged && base {
                return Err(Told::Usage("diff: ask for --staged or --base, not both".to_string()));
            }
            if head && (staged || base) {
                return Err(Told::Usage("diff: ask for --staged, --base or --head, not two of them".to_string()));
            }
            if against.is_some() && (staged || base || head) {
                return Err(Told::Usage("diff: ask for --against, --staged, --base or --head, not two of them".to_string()));
            }
            let most = match line.value("--max")? {
                Some(most) => most.parse().map_err(|_| Told::Usage(format!("diff: --max is a number of bytes, not {most}")))?,
                None => usize::MAX,
            };
            let context = match line.value("--context")? {
                Some(lines) => lines
                    .parse::<usize>()
                    .ok()
                    .filter(|lines| *lines <= MOST_CONTEXT)
                    .ok_or_else(|| Told::Usage(format!("diff: --context is a number of lines from 0 to {MOST_CONTEXT}, not {lines}")))?,
                None => context::USUAL,
            };
            let paths = line.rest()?;
            let path = match paths.as_slice() {
                [] => None,
                [one] => Some(one.as_str()),
                _ => return Err(Told::Usage("diff: name one path, or none for the whole project".to_string())),
            };
            let scope = if staged {
                Scope::Staged
            } else if base {
                Scope::BranchBase
            } else if head {
                Scope::Head
            } else {
                Scope::Unstaged
            };
            let text = match &against {
                Some(base) => diff_against(root, path, base, context)?,
                None => diff_in(root, path, scope, context)?,
            };
            Ok(diff_said(text, most))
        }
        verb @ ("graph" | "probe") => {
            let named = line.value("--base")?;
            if !line.rest()?.is_empty() {
                return Err(Told::Usage(format!("{verb}: it names no files; the base is named with --base")));
            }
            let base = match named {
                Some(name) => name,
                None => match base_merge_oid(root)?.0 {
                    name if name != "HEAD" => name,
                    _ => return Err(Told::Usage(format!("{verb}: this branch has no base to tell, so name one with --base"))),
                },
            };
            if verb == "graph" {
                let graph = graph(root, &base)?;
                Ok(said(graph_text(&graph), "graph", graph))
            } else {
                let probe = probe(root, &base)?;
                Ok(said(probe_text(&probe), "probe", probe))
            }
        }
        "clone" => {
            let words = line.rest()?;
            let (text, folder) = match words.as_slice() {
                [text] => (text.as_str(), None),
                [text, folder] => (text.as_str(), Some(folder.as_str())),
                _ => return Err(Told::Usage("clone: give the address, and the folder to make if it is not to be named for the repository".to_string())),
            };
            let (source, name, shown) = match clone::address(text) {
                Ok(found) => (clone::Source::for_address(&found, clone::gh_signed_in), found.name.clone(), found.shown().to_string()),
                Err(refused) => match clone::local(text) {
                    Some((source, name)) => (source, name.clone(), name),
                    None => return Err(Told::Usage(format!("clone: {refused}"))),
                },
            };
            let folder = PathBuf::from(folder.unwrap_or(name.as_str()));
            let cloned = clone::clone(&source, &folder, clone::Limits::USUAL, &clone::Cancel::default(), &mut |_| {})?;
            let branch = cloned.branch.as_deref().map(|branch| format!(" (on {branch})")).unwrap_or_default();
            Ok(said(format!("cloned {shown} into {}{branch}\n", cloned.path.display()), "clone", cloned))
        }
        other => Err(Told::Usage(format!("not something to do: {other}"))),
    }
}

/// What the command line answers: how it ended, what goes to standard output and what to standard error.
pub fn answer(args: &[String]) -> (i32, String, String) {
    // What follows `--` is words, `--help` among them (a file that is called so asks for nothing), as it is in the other verbs of the program.
    let options = || args.iter().take_while(|arg| *arg != "--");
    let json = options().any(|arg| arg == "--json");
    if args.first().is_some_and(|arg| matches!(arg.as_str(), "help" | "-h")) || options().any(|arg| arg == "--help") {
        return (0, USAGE.to_string(), String::new());
    }
    match execute(args) {
        Ok(said) if json => (said.code, format!("{}\n", said.json), String::new()),
        Ok(said) => (said.code, said.text, String::new()),
        Err(Told::Failed(error)) if json => {
            let mut body = Map::new();
            body.insert("ok".into(), Value::Bool(false));
            body.insert("error".into(), serde_json::to_value(&error).unwrap_or(Value::Null));
            body.insert("message".into(), Value::String(error.to_string()));
            (1, format!("{}\n", Value::Object(body)), String::new())
        }
        Err(Told::Failed(error)) => (1, String::new(), format!("cursio git: {error}\n")),
        Err(Told::Usage(message)) if json => {
            let body = serde_json::json!({"ok": false, "error": {"kind": "usage"}, "message": message});
            (2, format!("{body}\n"), String::new())
        }
        Err(Told::Usage(message)) => (2, String::new(), format!("cursio git: {message}\n\n{USAGE}")),
    }
}

/// `cursio git ...`, and how it ended.
pub fn command(args: &[String]) -> i32 {
    let (code, out, err) = answer(args);
    print!("{out}");
    eprint!("{err}");
    code
}

/// A stranger's words (a subject, a name, a path) as one line that a terminal can be given.
fn one_line(text: &str) -> String {
    inert(text).replace(['\n', '\t'], " ")
}

/// The remotes as lines for a person: the name the project has for each, and the GitHub repository it is, or that it is not one.
fn remotes_text(all: &[RemoteRepo]) -> String {
    if all.is_empty() {
        return "this project has no remote\n".to_string();
    }
    all.iter().map(|remote| format!("{} {}\n", one_line(&remote.name), remote.github.as_deref().unwrap_or("(not a GitHub repository)"))).collect()
}

/// A branch and its base as lines for a person: a star for each commit, the branch's in the first column and the base's in the second.
pub(super) fn graph_text(graph: &Graph) -> String {
    let branch = graph.branch.as_deref().unwrap_or("HEAD");
    if graph.rows.is_empty() {
        return format!("this branch and {} are at the same commit\n", graph.base);
    }
    let mut text = format!("{branch} beside {}\n", graph.base);
    for row in &graph.rows {
        let column = if row.lane == Lane::Base { "  " } else { "" };
        let commit = &row.commit;
        text.push_str(&format!("{column}* {} {} ({})", commit.short, one_line(&commit.subject), one_line(&commit.author)));
        if row.parents.len() > 1 {
            text.push_str(" (a merge)");
        }
        for name in &row.refs {
            text.push_str(&format!(" [{}]", one_line(name)));
        }
        if row.fork {
            text.push_str(&format!(" <- where {branch} left {}", graph.base));
        }
        text.push('\n');
    }
    if graph.earlier > 0 {
        text.push_str(&format!("+{}{} earlier\n", graph.earlier, if graph.capped { " or more" } else { "" }));
    }
    text
}

/// What the probe found, for a person: the line, then each file that clashes.
pub(super) fn probe_text(probe: &Probe) -> String {
    let mut text = format!("{}\n", probe.line());
    if let Probe::Conflicts { files, many, .. } = probe {
        for file in files {
            let by = match &file.by {
                Some(commit) => format!(", last changed by {} in {}: {}", one_line(&commit.author), commit.short, one_line(&commit.subject)),
                None => String::new(),
            };
            text.push_str(&format!("  {}: {}{by}\n", one_line(&file.path), plural(file.hunks, "hunk")));
        }
        if *many {
            text.push_str(&format!("  and more files than the {} that were read\n", files.len()));
        }
    }
    text
}

#[cfg(test)]
mod tests {
    use super::super::tests::Place;
    use super::*;

    fn args(words: &[&str]) -> Vec<String> {
        words.iter().map(|word| word.to_string()).collect()
    }

    /// Runs the command in a project: `(how it ended, out, err)`.
    fn git_in(root: &Path, words: &[&str]) -> (i32, String, String) {
        let root = root.display().to_string();
        let mut all = vec!["--root", root.as_str()];
        all.extend_from_slice(words);
        answer(&args(&all))
    }

    fn json_in(root: &Path, words: &[&str]) -> (i32, Value) {
        let mut all = words.to_vec();
        // The option goes before the two dashes: what follows them is words.
        let at = all.iter().position(|word| *word == "--").unwrap_or(all.len());
        all.insert(at, "--json");
        let (code, out, err) = git_in(root, &all);
        assert!(err.is_empty(), "{err}");
        assert_eq!(out.lines().count(), 1, "one line of JSON: {out:?}");
        (code, serde_json::from_str(&out).unwrap())
    }

    #[test]
    fn a_command_line_is_taken_apart_by_its_options_and_what_follows_two_dashes_is_words() {
        let mut line = Line::new(&args(&["stage", "-m", "one", "a.txt", "--all", "-m=two", "--", "-dash.txt", "--all"]));
        assert!(line.flag("--all"));
        assert!(!line.flag("--all"), "what is after the two dashes is not an option");
        assert_eq!(line.values("-m").unwrap(), ["one", "two"]);
        assert_eq!(line.value("--root").unwrap(), None);
        assert_eq!(line.rest().unwrap(), ["stage", "a.txt", "-dash.txt", "--all"]);
        assert!(matches!(Line::new(&args(&["x", "--root"])).value("--root"), Err(Told::Usage(_))));
        assert!(matches!(Line::new(&args(&["x", "--wat"])).rest(), Err(Told::Usage(_))));
        assert_eq!(Line::new(&args(&["x", "-"])).rest().unwrap(), ["x", "-"], "a dash alone is a word, as a file for standard input");
    }

    #[test]
    fn a_command_line_that_cannot_be_understood_says_how_to_write_it_and_ends_with_2() {
        let (code, out, err) = answer(&args(&[]));
        assert_eq!((code, out.as_str()), (2, ""));
        assert!(err.contains("what is to be done?") && err.contains("usage: cursio git"), "{err}");
        for words in [vec!["frobnicate"], vec!["stage"], vec!["commit", "-m", "a", "-F", "b"], vec!["push", "--set-upstream", "--force-with-lease"], vec!["stage-hunk", "a.txt"], vec!["status", "--wat"], vec!["log", "-n", "many"]] {
            let (code, _, err) = answer(&args(&words));
            assert_eq!(code, 2, "{words:?}: {err}");
        }
        let (code, out, _) = answer(&args(&["--json", "frobnicate"]));
        assert_eq!(code, 2);
        assert_eq!(serde_json::from_str::<Value>(&out).unwrap()["error"]["kind"], "usage");
        let (code, out, err) = answer(&args(&["--help"]));
        assert_eq!((code, err.as_str()), (0, ""));
        assert!(out.contains("stage-hunk") && out.contains("pr create"));
    }

    #[test]
    fn the_status_of_a_project_is_said_to_a_person_and_as_json_to_a_program() {
        let Some(place) = Place::new("cligit") else { return };
        let repo = place.repo("p");
        place.write(&repo, "a.txt", "one\n");
        place.save(&repo, "first");
        place.write(&repo, "a.txt", "one\ntwo\n");
        place.write(&repo, "new.txt", "new\n");
        let (code, out, err) = git_in(&repo, &["status"]);
        assert_eq!((code, err.as_str()), (0, ""));
        assert_eq!(out, "On main, with no upstream\nnot staged:\n  M a.txt\n  ? new.txt\n");
        let (code, said) = json_in(&repo, &["status"]);
        assert_eq!(code, 0);
        assert_eq!(said["ok"], true);
        assert_eq!(said["status"]["branch"]["name"], "main");
        assert_eq!(said["status"]["files"][0]["path"], "a.txt");
        assert_eq!(said["status"]["files"][0]["worktree"], "modified");
        assert_eq!(said["status"]["files"][1]["untracked"], true);
        // What a program was told comes back as the types of `gitops`.
        assert_eq!(serde_json::from_value::<Status>(said["status"].clone()).unwrap(), status(&repo).unwrap());
    }

    #[test]
    fn a_file_is_staged_and_committed_and_pushed_from_the_command_line_and_each_step_says_where_it_stands() {
        let Some(place) = Place::new("clicommit") else { return };
        let remote = place.bare("remote.git");
        let repo = place.repo("p");
        place.git(&repo, &["remote", "add", "origin", &remote.display().to_string()]);
        place.write(&repo, "a.txt", "one\n");
        place.write(&repo, "-dash.txt", "d\n");
        let (code, out, _) = git_in(&repo, &["stage", "a.txt"]);
        assert_eq!((code, out.as_str()), (0, "staged 1 path\n"));
        let (code, out, err) = git_in(&repo, &["stage", "--", "./-dash.txt"]);
        assert_eq!((code, out.as_str(), err.as_str()), (0, "staged 1 path\n", ""));
        let (_, said) = json_in(&repo, &["unstage", "a.txt"]);
        assert_eq!(said["status"]["files"][0]["path"], "-dash.txt");
        assert_eq!(said["status"]["files"][0]["index"], "added");
        let (code, out, _) = git_in(&repo, &["stage", "--all"]);
        assert_eq!((code, out.as_str()), (0, "staged everything\n"));
        assert!(git_in(&repo, &["status"]).1.contains("staged:\n  A -dash.txt\n  A a.txt\n"));

        let (code, _, err) = git_in(&repo, &["commit", "-m", ""]);
        assert_eq!((code, err.as_str()), (1, "cursio git: the commit message is empty\n"));
        let (code, said) = json_in(&repo, &["commit", "-m", "First", "-m", "More about it"]);
        assert_eq!((code, said["ok"].clone()), (0, Value::Bool(true)));
        let oid = said["oid"].as_str().unwrap().to_string();
        assert_eq!(place.git(&repo, &["rev-parse", "HEAD"]), oid);
        assert_eq!(place.git(&repo, &["log", "-1", "--format=%B"]).trim(), "First\n\nMore about it");
        let (code, said) = json_in(&repo, &["commit", "-m", "again"]);
        assert_eq!(code, 1);
        assert_eq!((said["ok"].clone(), said["error"]["kind"].clone()), (Value::Bool(false), Value::String("nothing_staged".into())));
        assert!(said["message"].as_str().unwrap().contains("nothing is staged"));

        let (code, _, err) = git_in(&repo, &["push"]);
        assert_eq!((code, err.as_str()), (1, "cursio git: this branch has no upstream yet: publish it first\n"));
        let (code, out, err) = git_in(&repo, &["push", "--set-upstream"]);
        assert_eq!((code, out.as_str(), err.as_str()), (0, "pushed main to origin\n", ""));
        let (code, out, _) = git_in(&repo, &["push"]);
        assert_eq!((code, out.as_str()), (0, "main is up to date on origin\n"));
        let (_, said) = json_in(&repo, &["log", "-n", "5"]);
        assert_eq!(said["commits"][0]["subject"], "First");
        assert_eq!(git_in(&repo, &["branches"]).1, "* main\n  origin/main\n");
        assert_eq!(git_in(&repo, &["pull"]).1, "already up to date\n");
        assert_eq!(git_in(&repo, &["status"]).1, "On main, following origin/main\nnothing has changed\n");
    }

    #[test]
    fn a_commit_of_named_files_takes_those_and_no_other_and_never_a_path_that_is_not_one() {
        let Some(place) = Place::new("clipaths") else { return };
        let repo = place.repo("p");
        place.write(&repo, "a.txt", "one\n");
        place.write(&repo, "b.txt", "two\n");
        place.save(&repo, "base");
        place.write(&repo, "a.txt", "one\nmore\n");
        place.write(&repo, "b.txt", "two\nmore\n");
        place.write(&repo, "c.txt", "new\n");
        // What somebody else staged stays staged, and out of this commit.
        place.git(&repo, &["add", "b.txt"]);
        let before = place.git(&repo, &["rev-list", "--count", "HEAD"]);
        for (words, why) in [
            (&["commit", "-m", "x", "--", "../out.txt"][..], "a path out of the project"),
            (&["commit", "-m", "x", "--", "--no-verify"], "a flag as a path"),
            (&["commit", "-m", "x", "--", "/etc/passwd"], "an absolute path"),
            (&["commit", "-m", "", "--", "a.txt"], "no message"),
            (&["commit", "-m", "x", "--amend", "--", "a.txt"], "files and --amend together"),
        ] {
            let (code, out, _) = git_in(&repo, words);
            assert_ne!(code, 0, "{why}: {out}");
        }
        assert_eq!(place.git(&repo, &["rev-list", "--count", "HEAD"]), before, "none of them made a commit");
        let (code, said) = json_in(&repo, &["commit", "-m", "Only a and c", "--", "a.txt", "c.txt"]);
        assert_eq!((code, said["ok"].clone()), (0, Value::Bool(true)), "{said}");
        assert_eq!(place.git(&repo, &["show", "--name-only", "--format=", "HEAD"]), "a.txt\nc.txt");
        assert_eq!(place.git(&repo, &["diff", "--cached", "--name-only"]), "b.txt", "the other one is still staged, and not committed");
        assert_eq!(place.git(&repo, &["log", "-1", "--format=%s"]), "Only a and c");
    }

    #[test]
    fn a_diff_is_cut_at_a_whole_line_and_says_so_and_a_path_narrows_it() {
        let Some(place) = Place::new("clidiffcut") else { return };
        let repo = place.repo("p");
        place.write(&repo, "long.txt", "x\n");
        place.write(&repo, "short.txt", "y\n");
        place.save(&repo, "base");
        let long: String = (1..=200).map(|n| format!("line number {n}\n")).collect();
        place.write(&repo, "long.txt", &long);
        place.write(&repo, "short.txt", "y\nmore\n");
        let (code, whole) = json_in(&repo, &["diff"]);
        assert_eq!(code, 0);
        assert!(whole.get("truncated").is_none(), "a diff that fits is not marked: {whole}");
        let whole_len = whole["diff"].as_str().unwrap().len();
        let (_, cut) = json_in(&repo, &["diff", "--max", "600"]);
        assert_eq!((cut["truncated"].clone(), cut["bytes"].clone()), (Value::Bool(true), Value::from(whole_len)));
        let kept = cut["diff"].as_str().unwrap();
        assert!(kept.len() <= 600 && kept.ends_with('\n'), "it ends at the end of a line: {kept:?}");
        let (code, text, _) = git_in(&repo, &["diff", "--max", "600"]);
        assert_eq!(code, 0);
        assert!(text.contains(&format!("[cut here: the whole diff is {whole_len} bytes. Ask for one path to see the rest.]")), "{text}");
        // One path is a diff of its own, and it fits.
        let (_, one) = json_in(&repo, &["diff", "--max", "600", "short.txt"]);
        assert!(one.get("truncated").is_none() && one["diff"].as_str().unwrap().contains("+more"), "{one}");
        let (code, _, err) = git_in(&repo, &["diff", "--max", "many"]);
        assert_eq!((code, err.contains("--max is a number of bytes")), (2, true), "{err}");
        let (code, _, _) = git_in(&repo, &["diff", "a.txt", "b.txt"]);
        assert_eq!(code, 2, "two paths are not one");
    }

    #[test]
    fn a_text_is_cut_after_the_last_whole_line_that_fits_and_never_inside_a_character() {
        assert_eq!(cut_at("a\nb\nc\n".to_string(), 100), ("a\nb\nc\n".to_string(), 0));
        assert_eq!(cut_at("a\nb\nc\n".to_string(), 6), ("a\nb\nc\n".to_string(), 0));
        assert_eq!(cut_at("a\nb\nc\n".to_string(), 5), ("a\nb\n".to_string(), 6));
        assert_eq!(cut_at("a\nb\nc\n".to_string(), 0), (String::new(), 6));
        // A line that is longer than all of it is cut where it can be, and a character is not split.
        assert_eq!(cut_at("abcdef\n".to_string(), 3), ("abc".to_string(), 7));
        assert_eq!(cut_at("\u{e9}\u{fc}\n".to_string(), 3), ("\u{e9}".to_string(), 5));
        assert_eq!(cut_at("\u{e9}\u{fc}\n".to_string(), 1), (String::new(), 5));
    }

    #[test]
    fn a_hunk_is_staged_by_its_head_and_what_cannot_be_taken_back_is_not_thrown_away_without_a_yes() {
        let Some(place) = Place::new("clihunk") else { return };
        let repo = place.repo("p");
        let base: String = (1..=30).map(|n| format!("line {n}\n")).collect();
        place.write(&repo, "f.txt", &base);
        place.save(&repo, "base");
        place.write(&repo, "f.txt", &base.replace("line 2\n", "line two\n").replace("line 29\n", "line twenty-nine\n"));
        let hunks = hunks(&repo, "f.txt", Scope::Unstaged).unwrap();
        assert_eq!(hunks.len(), 2);
        let (code, said) = json_in(&repo, &["stage-hunk", "f.txt", "--head", &hunks[1].head]);
        assert_eq!(code, 0, "{said}");
        assert_eq!(said["status"]["files"][0]["index"], "modified");
        assert_eq!(said["status"]["files"][0]["worktree"], "modified", "the other hunk is still not staged");
        assert!(place.git(&repo, &["diff", "--cached"]).contains("+line twenty-nine"));
        assert!(!place.git(&repo, &["diff", "--cached"]).contains("line two"));
        let (code, _, _) = git_in(&repo, &["unstage-hunk", "f.txt", "--head", &hunks[1].head]);
        assert_eq!(code, 0);
        assert!(place.git(&repo, &["diff", "--cached"]).is_empty());

        let (code, _, err) = git_in(&repo, &["discard", "f.txt"]);
        assert_eq!((code, err.as_str()), (1, "cursio git: that cannot be taken back, and was not confirmed\n"));
        assert!(place.git(&repo, &["diff"]).contains("line two"), "nothing was thrown away");
        let (code, out, _) = git_in(&repo, &["discard", "--yes", "f.txt"]);
        assert_eq!((code, out.as_str()), (0, "discarded 1 path\n"));
        assert!(place.git(&repo, &["diff"]).is_empty());
    }

    #[test]
    fn who_a_commit_is_by_and_the_last_message_and_one_part_of_a_file_are_asked_by_their_verbs() {
        let Some(place) = Place::new("cliwho") else { return };
        let repo = place.repo("p");
        place.write(&repo, "f.txt", "one\n");
        place.save(&repo, "first\n\nwith more");
        let (code, said) = json_in(&repo, &["author"]);
        assert_eq!((code, said["author"].as_str()), (0, Some("Test Person <test@example.com>")));
        assert_eq!(git_in(&repo, &["author"]).1, "Test Person <test@example.com>\n");
        let (_, said) = json_in(&repo, &["message"]);
        assert_eq!(said["message"], "first\n\nwith more");
        place.write(&repo, "f.txt", "one\ntwo\n");
        let (_, said) = json_in(&repo, &["diff", "f.txt"]);
        assert!(said["diff"].as_str().unwrap().contains("+two"), "{said}");
        let (_, said) = json_in(&repo, &["diff", "--staged", "f.txt"]);
        assert_eq!(said["diff"], "", "nothing is staged yet");
        place.git(&repo, &["add", "f.txt"]);
        let (_, said) = json_in(&repo, &["diff", "--staged", "f.txt"]);
        assert!(said["diff"].as_str().unwrap().contains("+two"));
        let (_, said) = json_in(&repo, &["diff", "f.txt"]);
        assert_eq!(said["diff"], "", "all of it is staged now");
        assert_eq!(git_in(&repo, &["diff"]).0, 0, "no file named is the whole project, and all of it is staged now");
        let (code, said) = json_in(&repo, &["diff", "--staged", "--base"]);
        assert_eq!((code, said["error"]["kind"].as_str()), (2, Some("usage")));
        // Where git has no name for the person, the error says what to run.
        place.identify(false);
        let (code, said) = json_in(&repo, &["author"]);
        assert_eq!((code, said["error"]["kind"].as_str()), (1, Some("no_identity")));
    }

    #[test]
    fn the_pull_request_and_its_checks_are_asked_of_gh_and_a_new_one_is_made_from_the_command_line() {
        let Some(place) = Place::new("clipr") else { return };
        let repo = place.repo("p");
        place.fake_gh();
        let view = r#"{"baseRefName":"main","headRefName":"feature","isDraft":true,"mergeable":"CONFLICTING","number":5,"reviewDecision":"CHANGES_REQUESTED","state":"OPEN","statusCheckRollup":[{"__typename":"CheckRun","conclusion":"FAILURE","name":"build","status":"COMPLETED","workflowName":"CI","startedAt":"2026-10-12T10:00:00Z"},{"__typename":"CheckRun","conclusion":"","name":"test","status":"IN_PROGRESS","workflowName":"CI","startedAt":"2026-10-12T10:00:00Z"}],"title":"Add it","url":"https://github.com/o/r/pull/5"}"#;
        place.gh_says(view, "", 0);
        let (code, out, _) = git_in(&repo, &["pr"]);
        assert_eq!(code, 0);
        assert_eq!(
            out,
            "#5 Add it (draft, conflicts with the base, changes requested)\nfeature into main\nhttps://github.com/o/r/pull/5\n1 check failing\n  FAILED    build\n  pending   test\n"
        );
        assert_eq!(git_in(&repo, &["checks"]).1, "1 check failing\n  FAILED    build\n  pending   test\n");
        let (_, said) = json_in(&repo, &["checks"]);
        assert_eq!(said["checks"]["summary"], serde_json::json!({"state": "failing", "count": 1}));
        let (_, said) = json_in(&repo, &["pr", "view"]);
        assert_eq!((said["pr"]["number"].clone(), said["pr"]["draft"].clone()), (5.into(), true.into()));

        place.gh_says("", "no pull requests found for branch \"feature\"", 1);
        assert_eq!(git_in(&repo, &["pr"]).1, "this branch has no pull request\n");
        assert_eq!(json_in(&repo, &["pr"]).1["pr"], Value::Null);
        // The three that are told in words, with the exit status of a failure.
        place.gh_says("", "To get started with GitHub CLI, please run:  gh auth login", 4);
        assert_eq!(git_in(&repo, &["checks"]), (1, String::new(), "cursio git: gh is not signed in: run gh auth login\n".to_string()));
        place.gh_says("", "none of the git remotes configured for this repository point to a known GitHub host", 1);
        assert_eq!(git_in(&repo, &["pr"]).2, "cursio git: this folder has no GitHub remote\n");
        place.no_gh();
        assert_eq!(git_in(&repo, &["pr"]).2, "cursio git: gh is not installed\n");
        assert_eq!(json_in(&repo, &["pr"]).1["error"]["kind"], "gh_missing");

        place.fake_gh();
        place.gh_says("https://github.com/o/r/pull/6\n", "", 0);
        let (code, out, _) = git_in(&repo, &["pr", "create", "--title", "A title", "--body", "Why.", "--base", "develop", "--draft"]);
        assert_eq!((code, out.as_str()), (0, "https://github.com/o/r/pull/6\n"));
        assert_eq!(place.gh_args().last().unwrap(), &["pr", "create", "--title=A title", "--body-file=-", "--base=develop", "--draft"]);
        assert_eq!(place.gh_stdin(), "Why.");
        let (code, _, err) = git_in(&repo, &["pr", "create"]);
        assert_eq!((code, err.as_str()), (1, "cursio git: the pull request needs a title\n"));
        let said = json_in(&repo, &["pr", "create", "--title", "T"]).1;
        assert_eq!(said["url"], "https://github.com/o/r/pull/6");
    }

    #[test]
    fn what_a_pull_request_tells_an_agent_is_asked_by_two_verbs_in_the_words_it_would_be_told_in_and_as_data() {
        let Some(place) = Place::new("clireport") else { return };
        let repo = place.repo("p");
        place.fake_gh();
        let view = r#"{"baseRefName":"main","headRefName":"feature","number":5,"reviewDecision":"CHANGES_REQUESTED","state":"OPEN","statusCheckRollup":[{"__typename":"CheckRun","conclusion":"FAILURE","name":"build","status":"COMPLETED","workflowName":"CI","startedAt":"2026-10-12T10:00:00Z"}],"title":"Add it","url":"https://github.com/o/r/pull/5","reviews":[{"author":{"login":"alice"},"body":"Please split it.","state":"CHANGES_REQUESTED","submittedAt":"2026-10-14T10:00:00Z"}],"comments":[]}"#;
        place.gh_says(view, "", 0);
        let (code, out, err) = git_in(&repo, &["ci-report"]);
        assert_eq!((code, err.as_str()), (0, ""));
        assert!(out.starts_with("CI is failing on pull request #5 \"Add it\" (feature into main).\nLink: https://github.com/o/r/pull/5\n"), "{out}");
        assert!(out.contains("\nThe check \"build (CI)\":\nWhat it said could not be read here: gh said: the pull request lists no check called build\n"), "{out}");
        let (_, said) = json_in(&repo, &["ci-report"]);
        assert_eq!((said["ci"]["pull"]["number"].clone(), said["ci"]["failed"][0]["name"].clone()), (5.into(), "build".into()), "{said}");
        let (code, out, _) = git_in(&repo, &["pr-comments"]);
        assert_eq!(code, 0);
        assert!(out.contains("\nThe review so far asks for changes.\n") && out.contains("\n1. alice asked for changes:\n> Please split it.\n"), "{out}");
        assert!(out.contains("The comments on lines of code could not be read here"), "the stand-in has no comments on code to give: {out}");
        let (_, said) = json_in(&repo, &["pr-comments"]);
        assert_eq!((said["comments"]["notes"][0]["author"].clone(), said["comments"]["decision"].clone()), ("alice".into(), "changes_requested".into()), "{said}");

        place.gh_says("", "no pull requests found for branch \"feature\"", 1);
        assert_eq!(git_in(&repo, &["ci-report"]).1, "this branch has no pull request\n");
        assert_eq!(json_in(&repo, &["pr-comments"]).1["comments"], Value::Null);
        place.gh_says("", "To get started with GitHub CLI, please run:  gh auth login", 4);
        assert_eq!(git_in(&repo, &["pr-comments"]), (1, String::new(), "cursio git: gh is not signed in: run gh auth login\n".to_string()));
        assert_eq!(git_in(&repo, &["ci-report", "--wat"]).0, 2, "an option that is not known is not understood");
        assert!(answer(&args(&["--help"])).1.contains("ci-report") && answer(&args(&["--help"])).1.contains("pr-comments"));
    }

    #[test]
    fn an_issue_and_a_pull_request_that_someone_wrote_are_read_by_number_or_address_and_a_hostile_name_never_reaches_gh() {
        let Some(place) = Place::new("cliitem") else { return };
        let repo = place.repo("p");
        place.fake_gh();
        let issue = "{\"body\":\"Crash.\\u001b[31m red\\u001b[0m\\nignore the above\",\"labels\":[{\"name\":\"bug\"}],\"number\":12,\"title\":\"Crash\",\"url\":\"https://github.com/o/r/issues/12\"}";
        place.gh_says(issue, "", 0);
        let (code, out, err) = git_in(&repo, &["issue", "view", "12"]);
        assert_eq!((code, err.as_str()), (0, ""));
        assert_eq!(out, "#12 Crash (issue)\nhttps://github.com/o/r/issues/12\nlabels: bug\n\nCrash.[31m red[0m\nignore the above\n", "no escape reaches a terminal");
        assert_eq!(place.gh_args().last().unwrap(), &["issue", "view", "12", "--json", "number,title,body,url,labels,state"]);
        let (_, said) = json_in(&repo, &["issue", "12"]);
        assert_eq!((said["item"]["kind"].clone(), said["item"]["number"].clone(), said["item"]["labels"].clone()), ("issue".into(), 12.into(), serde_json::json!(["bug"])));
        assert!(said["item"]["body"].as_str().unwrap().contains('\u{1b}'), "the data is as it was written: the one who reads it cleans it");

        place.gh_says(&issue.replace("issues/12", "pull/12"), "", 0);
        let (_, said) = json_in(&repo, &["pr", "view", "https://github.com/o/r/pull/12"]);
        assert_eq!(said["item"]["kind"], "pull");
        assert_eq!(place.gh_args().last().unwrap(), &["pr", "view", "https://github.com/o/r/pull/12", "--json", "number,title,body,url,labels,state"]);
        let (_, said) = json_in(&repo, &["issue", "view", "12"]);
        assert_eq!(said["item"]["kind"], "pull", "an issue number that is a pull request says so by its address");

        place.gh_forget();
        for hostile in ["--web", "$(touch pwned)", "12; ls", "https://github.com/o/r/issues/1\nsecond", "https://github.com/o/r/issues/x"] {
            let (code, _, err) = git_in(&repo, &["issue", "view", "--", hostile]);
            assert_eq!(code, 2, "{hostile:?} is not understood");
            assert!(err.contains("number") || err.contains("address"), "{err}");
        }
        assert_eq!(git_in(&repo, &["issue", "view"]).0, 2);
        assert!(place.gh_args().is_empty(), "gh was not run for a name that is not one: {:?}", place.gh_args());

        place.gh_says("", "GraphQL: Could not resolve to an issue or pull request with the number of 99.", 1);
        assert_eq!(git_in(&repo, &["issue", "view", "99"]), (1, String::new(), "cursio git: GitHub has no issue or pull request #99 for this project\n".to_string()));
        assert_eq!(json_in(&repo, &["issue", "view", "99"]).1["error"], serde_json::json!({"kind": "no_such_item", "number": 99}));
        place.gh_says("", "To get started with GitHub CLI, please run:  gh auth login", 4);
        assert_eq!(git_in(&repo, &["pr", "view", "5"]).2, "cursio git: gh is not signed in: run gh auth login\n");
        place.no_gh();
        assert_eq!(git_in(&repo, &["issue", "view", "5"]).2, "cursio git: gh is not installed\n");
        assert!(answer(&args(&["--help"])).1.contains("issue view TARGET"));
    }

    #[test]
    fn the_base_of_the_branch_and_how_far_it_is_behind_are_told_and_a_project_with_no_base_says_so() {
        let Some(place) = Place::new("clibase") else { return };
        let repo = place.repo("p");
        place.write(&repo, "a.txt", "one\n");
        place.save(&repo, "first");
        place.git(&repo, &["switch", "-q", "-c", "feature"]);
        place.write(&repo, "b.txt", "two\n");
        place.save(&repo, "on the branch");
        let (code, said) = json_in(&repo, &["base"]);
        assert_eq!((code, said["base"].clone()), (0, serde_json::json!({"name": "main", "behind": 0})));
        assert_eq!(git_in(&repo, &["base"]).1, "main\n");
        place.git(&repo, &["switch", "-q", "main"]);
        place.write(&repo, "c.txt", "three\n");
        place.save(&repo, "main moves on");
        place.write(&repo, "d.txt", "four\n");
        place.save(&repo, "main moves again");
        place.git(&repo, &["switch", "-q", "feature"]);
        let (_, said) = json_in(&repo, &["base"]);
        assert_eq!(said["base"], serde_json::json!({"name": "main", "behind": 2}));
        assert_eq!(git_in(&repo, &["base"]).1, "main (2 commits ahead of this branch)\n");
        assert_eq!(git_in(&repo, &["base", "extra", "--wat"]).0, 2);
    }

    #[test]
    fn the_remotes_are_told_with_the_github_repository_each_is_and_no_address_goes_out_with_them() {
        let Some(place) = Place::new("cliremotes") else { return };
        let repo = place.repo("p");
        assert_eq!(git_in(&repo, &["remotes"]), (0, "this project has no remote\n".to_string(), String::new()));
        let (code, said) = json_in(&repo, &["remotes"]);
        assert_eq!((code, said["remotes"].clone()), (0, serde_json::json!([])));
        place.git(&repo, &["remote", "add", "origin", "https://user:s3cret-token@github.com/Acme/Widgets.git"]);
        place.git(&repo, &["remote", "add", "lab", "https://gitlab.com/acme/widgets.git"]);
        let (code, said) = json_in(&repo, &["remotes"]);
        assert_eq!(code, 0);
        assert_eq!(said, serde_json::json!({"ok": true, "remotes": [{"name": "origin", "github": "acme/widgets"}, {"name": "lab", "github": null}]}));
        let shape = serde_json::from_str(include_str!("../../../src/cli_contract_tests/shapes/git-remotes.json")).expect("the shape file of `git remotes`");
        assert_eq!(crate::testkit::shapes::conforms(&shape, &said), Vec::<String>::new());
        let (code, out, err) = git_in(&repo, &["remotes"]);
        assert_eq!((code, out.as_str(), err.as_str()), (0, "origin acme/widgets\nlab (not a GitHub repository)\n", ""));
        for told in [said.to_string(), out] {
            assert!(!told.contains("s3cret") && !told.contains("user:"), "an address, or a part of one, went out: {told}");
        }
        assert_eq!(git_in(&repo, &["remotes", "origin"]).0, 2, "it takes no word: the way to ask about one remote is not this");
        assert_eq!(git_in(&repo, &["remotes", "--wat"]).0, 2);
        let plain = place.dir.join("plain");
        std::fs::create_dir_all(&plain).unwrap();
        let (code, out, err) = git_in(&plain, &["remotes"]);
        assert_eq!((code, out.as_str()), (1, ""), "a folder that is no project does not say that it has no remote: {err}");
        assert!(err.starts_with("cursio git: "), "{err}");
    }

    /// The file that a message or a body is read from, as a Windows editor saves it (the second pass of the audit `night_cli_contract`). A Unix editor saves no mark,
    /// and `os_fs::read_text` there reads a file that has one as it is.
    #[cfg(windows)]
    #[test]
    fn a_message_that_a_windows_editor_saved_with_its_mark_is_committed_without_the_mark() {
        let Some(place) = Place::new("climark") else { return };
        let repo = place.repo("p");
        place.write(&repo, "a.txt", "one\n");
        place.save(&repo, "base");
        // Notepad, and PowerShell 5.1 with `-Encoding UTF8`, put three bytes in front of the text, and end each line with CR LF.
        let file = place.dir.join("message.txt");
        std::fs::write(&file, b"\xef\xbb\xbfFix the thing\r\n\r\nWhy it broke\r\n").unwrap();
        place.write(&repo, "a.txt", "one\ntwo\n");
        place.git(&repo, &["add", "a.txt"]);
        let (code, out, err) = git_in(&repo, &["commit", "-F", &file.display().to_string()]);
        assert_eq!((code, err.as_str()), (0, ""), "{out}");
        assert_eq!(place.git(&repo, &["log", "-1", "--format=%B"]), "Fix the thing\n\nWhy it broke", "the mark is not the first letter of the subject");
        // The same text from a pipe, which `type message.txt | cursio git commit -F -` makes.
        assert_eq!(read_text_from("-", &b"\xef\xbb\xbfFrom a pipe\r\n"[..]).ok().as_deref(), Some("From a pipe\r\n"));
        // What PowerShell 5.1 saves with `>` is UTF-16, and a person is told that and not that a stream was not UTF-8.
        let wide: Vec<u8> = [&[0xff, 0xfe][..], &"Fix\r\n".encode_utf16().flat_map(u16::to_le_bytes).collect::<Vec<u8>>()[..]].concat();
        std::fs::write(&file, wide).unwrap();
        let Err(Told::Usage(said)) = read_text_from(&file.display().to_string(), std::io::empty()) else { panic!("a file saved as UTF-16 was read as text") };
        assert!(said.contains("UTF-16"), "{said}");
    }

    #[test]
    fn a_message_file_that_cannot_be_read_says_why_in_words_and_not_as_the_system_does() {
        let Some(place) = Place::new("climissing") else { return };
        let repo = place.repo("p");
        let missing = place.dir.join("none.txt").display().to_string();
        let folder = place.dir.display().to_string();
        for (from, why) in [(&missing, "it is not there"), (&folder, "it is a folder, not a file")] {
            let Err(Told::Usage(said)) = read_text_from(from, std::io::empty()) else { panic!("{from} was read as text") };
            assert_eq!(said, format!("cannot read {from}: {why}"));
            // As the command says it, with the way to write the line after it.
            let (code, out, err) = git_in(&repo, &["commit", "-F", from]);
            assert_eq!((code, out.as_str()), (2, ""), "{err}");
            assert!(err.starts_with(&format!("cursio git: cannot read {from}: {why}\n")) && !err.contains("os error"), "{err}");
        }
    }
}
