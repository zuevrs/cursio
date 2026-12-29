//! The stashes of a project: changes put aside so that the folder is clean, and brought back later (`git stash`). They are listed, made, put
//! back and thrown away here, for `cursio git stash` and for the quiet row of the Changes panel.
//!
//! A stash is named by the hash of its commit and not by its place in the list: the place moves when another stash is made or one goes (git's
//! own `stash@{0}` is the newest one at that moment), and a window that asked for "the second one" a moment ago could throw away another. So
//! every call that works on one finds the stash by its hash (or by a place that a person typed, for a command line), turns it into the place it
//! has now and uses it at once.
//!
//! Nothing is lost by putting a stash back: `apply` keeps the stash, and `drop` is the only call that lets one go (it says the hash, which
//! `git stash apply HASH` takes for as long as git has not collected the commit).

use super::*;

/// The most stashes that `stashes` lists.
pub const MOST_STASHES: usize = 100;

/// The longest words that a stash is given with `save`, in characters.
const MOST_WORDS: usize = 200;

/// One stash.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Stash {
    /// Where it stands in the list now, 0 for the newest. It moves when another is made or one goes: the hash is its name.
    pub index: usize,
    pub oid: Oid,
    pub short: String,
    /// What git calls it: `On main: the words it was given`, or `WIP on main: 1a2b3c4 subject of the last commit` when it was given none.
    pub message: String,
    /// The branch it was made on, where the words say.
    pub branch: Option<String>,
    /// Seconds since 1970.
    pub time: i64,
}

impl Stash {
    /// What a list shows of it: the words it was given, and `Changes on main` when it was given none.
    pub fn title(&self) -> String {
        let mine = self.branch.as_deref();
        let given = mine.and_then(|branch| self.message.strip_prefix(&format!("On {branch}: "))).map(str::trim).filter(|words| !words.is_empty());
        match (given, mine) {
            (Some(words), _) => words.to_string(),
            (None, Some(branch)) => format!("Changes on {branch}"),
            (None, None) => crate::graphemes::head(self.message.trim(), MOST_WORDS).to_string(),
        }
    }
}

/// The branch that git's words for a stash name: `On main: ...` and `WIP on main: ...`. A branch name has no colon in it, and `On main:` with nothing
/// after the colon is a stash that was given no words, once its line has lost its last space.
fn branch_of(message: &str) -> Option<String> {
    let rest = message.strip_prefix("WIP on ").or_else(|| message.strip_prefix("On "))?;
    let name = rest.split(": ").next()?;
    let name = name.strip_suffix(':').unwrap_or(name);
    (!name.is_empty() && name.len() < rest.len()).then(|| name.to_string())
}

/// What `git stash list` said in the format that `stashes` asks for, the newest first.
pub(super) fn stashes_in(said: &str) -> Vec<Stash> {
    let mut found = Vec::new();
    // A record ends with the mark and a line break, which git writes after every one: the words have no line break, so a mark in them ends nothing. A list
    // that was cut may end on the mark alone.
    for record in said.split_inclusive("\x1e\n") {
        // The end of the record is the mark and the line break; a mark before it is the words' own.
        let record = record.strip_suffix("\x1e\n").or_else(|| record.strip_suffix('\x1e')).unwrap_or(record);
        // The words are the person's and may hold the mark that ends a field: they are all that is left of the record after the other two.
        let mut fields = record.trim_start_matches('\n').splitn(3, '\x1f');
        let (Some(oid), Some(time), Some(message)) = (fields.next(), fields.next(), fields.next()) else { continue };
        if oid.is_empty() {
            continue;
        }
        found.push(Stash {
            index: found.len(),
            oid: oid.to_string(),
            short: oid.chars().take(7).collect(),
            message: message.trim().to_string(),
            branch: branch_of(message.trim()),
            time: time.parse().unwrap_or(0),
        });
    }
    found
}

/// The stashes of the project, the newest first, up to `MOST_STASHES`. A project that has none, or has no commit yet, has an empty list.
pub fn stashes(root: &Path) -> Result<Vec<Stash>, Error> {
    let count = format!("-n{MOST_STASHES}");
    let ran = git_ok(root, &["stash", "list", &count, "--format=%H%x1f%ct%x1f%gs%x1e"], QUICK, true, None)?;
    Ok(stashes_in(&ran.out()))
}

/// The commit that the newest stash is: none when there is no stash.
fn top(root: &Path) -> Result<Option<Oid>, Error> {
    let ran = git(root, &["rev-parse", "--verify", "--quiet", "refs/stash"], QUICK, true, None)?;
    if ran.ok() {
        let oid = ran.out().trim().to_string();
        return Ok((!oid.is_empty()).then_some(oid));
    }
    // `--quiet` exits with 1 when there is no such ref; anything else is git refusing the folder or the call. Only the code is read: what git writes besides (a trace that
    // the person has asked of it with `GIT_TRACE`) is no part of the answer.
    if ran.code == Some(1) { Ok(None) } else { Err(failure(&ran)) }
}

/// The words that a stash is given: one line, with the spaces of the person's text kept as one each, and cut short.
fn words_of(message: &str) -> String {
    let one: Vec<&str> = message.split_whitespace().collect();
    crate::graphemes::head(&one.join(" "), MOST_WORDS).to_string()
}

/// Puts the changes of the folder away, so that it is as the last commit has it: the files that are staged or not, and the new ones that git does not
/// follow yet unless `untracked` is false (a new file left behind is what a person looking at a clean folder does not expect). Files that git is told to
/// ignore are left alone. With words they are the stash's name, and git's own are used without. Nothing changed is `Error::NothingToStash`, and files in
/// conflict are `Error::Conflicts`: they are settled first. The new stash is what it says.
pub fn save(root: &Path, message: Option<&str>, untracked: bool) -> Result<Stash, Error> {
    let words = message.map(words_of).filter(|words| !words.is_empty());
    let before = top(root)?;
    let mut args = vec!["stash", "push", "--quiet"];
    if untracked {
        args.push("--include-untracked");
    }
    if let Some(words) = words.as_deref() {
        args.extend(["-m", words]);
    }
    let ran = git(root, &args, WRITE, false, None)?;
    if !ran.ok() {
        let said = ran.said();
        // A file that is in conflict "needs merge" for a stash, as it does for a switch.
        if said.to_lowercase().contains("needs merge") {
            return Err(Error::Conflicts);
        }
        return Err(failure(&ran));
    }
    // A folder with nothing changed is not an error to git (it says `No local changes to save` and ends with 0): the stash that is on top is
    // the same one that was, and nothing was made.
    if top(root)? == before {
        return Err(Error::NothingToStash);
    }
    stashes(root)?.into_iter().next().ok_or(Error::NothingToStash)
}

/// The stash that `which` names: the hash of its commit (seven or more hex digits, so many that only one stash begins with them), or a number
/// of up to six digits, its place in the list now.
fn find(root: &Path, which: &str) -> Result<Stash, Error> {
    let word = which.trim();
    let missing = || Error::NoSuchStash { name: crate::graphemes::head(&one_line(which), 80).to_string() };
    if word.is_empty() {
        return Err(missing());
    }
    let all = stashes(root)?;
    if word.len() < 7 && word.bytes().all(|byte| byte.is_ascii_digit()) {
        let index: usize = word.parse().map_err(|_| missing())?;
        return all.into_iter().find(|stash| stash.index == index).ok_or_else(missing);
    }
    if (7..=64).contains(&word.len()) && word.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        let word = word.to_ascii_lowercase();
        let mut hits = all.into_iter().filter(|stash| stash.oid.starts_with(&word));
        return match (hits.next(), hits.next()) {
            (Some(one), None) => Ok(one),
            _ => Err(missing()),
        };
    }
    Err(missing())
}

/// Puts the changes of a stash back in the folder, and keeps the stash (it is the person's to drop). What is staged comes back unstaged, and a new file
/// comes back as it was. A stash that clashes with what is changed now is `Error::Conflicts` when the files took the clash (the markers are in them,
/// to be settled as any other), and `Error::Dirty` when git would not start for it (nothing is changed then).
pub fn apply(root: &Path, which: &str) -> Result<Stash, Error> {
    let stash = find(root, which)?;
    apply_found(root, &stash)?;
    Ok(stash)
}

/// Puts back the changes of the stash that `find` found. The two are apart so that the list may move between them, as it does when another program makes a stash:
/// the stash is given to git by its hash and not by its place (`git stash apply` takes the commit itself), so that what is put back is the one that was asked for.
fn apply_found(root: &Path, stash: &Stash) -> Result<(), Error> {
    let ran = git(root, &["stash", "apply", "--quiet", &stash.oid], WRITE, false, None)?;
    if ran.ok() {
        return Ok(());
    }
    let said = ran.said();
    if said.contains("CONFLICT") || said.to_lowercase().contains("needs merge") || left_in_conflict(root) {
        return Err(Error::Conflicts);
    }
    Err(failure(&ran))
}

/// Whether the index holds a path in conflict. A newer git (2.50) says nothing of a clash under `--quiet` (no `CONFLICT` line, an empty output, code 1), so
/// the words of the refusal are not the only way to tell a clash from a folder that git would not start in: the files that took it are in the index.
fn left_in_conflict(root: &Path) -> bool {
    git(root, &["ls-files", "--unmerged", "-z"], QUICK, true, None).is_ok_and(|ran| ran.ok() && !ran.stdout.is_empty())
}

/// Throws a stash away: its changes are no more in the list, and the only way back is the hash it says (`git stash apply HASH`, until git collects the
/// commit). Not done without `yes`: `Error::NotConfirmed`, before anything is looked at.
pub fn drop(root: &Path, which: &str, yes: bool) -> Result<Stash, Error> {
    if !yes {
        return Err(Error::NotConfirmed);
    }
    let stash = find(root, which)?;
    drop_found(root, &stash)?;
    Ok(stash)
}

/// Throws away the stash that `find` found. The two are apart so that the list may move between them, as it does when another program makes a stash: the place that
/// was read with the stash is looked for again by its hash, just before git is given it (a stash that is gone by then is `Error::NoSuchStash`).
fn drop_found(root: &Path, stash: &Stash) -> Result<(), Error> {
    let at = find(root, &stash.oid)?.index;
    drop_at(root, at, &stash.oid)
}

/// Throws away the stash that stands at `at` in the list, which is to be the one of `oid`. `git stash drop` is given a place and no hash, and it says the hash of what it
/// dropped: when that is another stash (a program moved the list in the moment between the look and the drop) it is put back, and the call is `Error::Busy`, so that
/// no stash is lost for it. A git that says no hash is taken at its word.
fn drop_at(root: &Path, at: usize, oid: &str) -> Result<(), Error> {
    let place = format!("stash@{{{at}}}");
    let ran = git_ok(root, &["stash", "drop", &place], WRITE, false, None)?;
    match dropped_hash(&ran.out()) {
        Some(dropped) if dropped != oid => {
            put_back(root, dropped)?;
            Err(Error::Busy)
        }
        _ => Ok(()),
    }
}

/// The hash in what `git stash drop` says: `Dropped refs/stash@{1} (0123...cdef)`.
fn dropped_hash(said: &str) -> Option<&str> {
    let inside = said.trim().strip_suffix(')')?.rsplit_once('(')?.1;
    (inside.len() >= 40 && inside.bytes().all(|byte| byte.is_ascii_hexdigit())).then_some(inside)
}

/// Puts a stash that was thrown away by mistake back on top of the list, with the words it had (`git stash store`): its commit says them, as the list does.
fn put_back(root: &Path, oid: &str) -> Result<(), Error> {
    let said = git_ok(root, &["log", "-1", "--format=%s", oid], QUICK, true, None)?.out();
    git_ok(root, &["stash", "store", "-m", said.trim(), oid], WRITE, false, None)?;
    Ok(())
}

/// What `save`, `apply` and `drop` tell a person about the stash, in a line.
pub fn told(stash: &Stash) -> String {
    format!("stash {} ({}) {}", stash.index, stash.short, one_line(&stash.title()))
}

#[cfg(test)]
mod hostile_tests;
#[cfg(test)]
mod race_tests;
