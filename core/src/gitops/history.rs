//! The history of one file: the commits that touched it, the newest first, renames followed (`git log --follow`), for `cursio git log FILE` and for the
//! line `File history` of the menu of a file. It only reads.

use super::*;

/// The most commits that `file_log` gives, and what it gives when it is not asked for a number.
pub const MOST_FILE_LOG: usize = 50;

/// A commit that touched a file, and the name the file had in it: a rename is followed, so before one it is not the name that was asked for (and the
/// file is shown at a commit under the name it had there).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileCommit {
    #[serde(flatten)]
    pub commit: Commit,
    /// The path in that commit, from the root of the project.
    pub path: String,
}

/// What `git log` is asked to say of each commit: the same fields as `log`, with a mark in front of them (the names of the files follow the header). The
/// author is followed by a `<` and not by a 0x1f: a person may have put a 0x1f in a name, and git's name never has a `<` (it ends where the address begins).
const FORMAT: &str = "--format=%x1e%H%x1f%h%x1f%an%x3c%at%x1f%s%x1f";

/// The commits in what `git log --name-only` said in `FORMAT`; `asked` is the name that stands for a path that was not read (a folder has no one name, and
/// git quotes a name that has a quote or a line break in it).
pub(super) fn parse(said: &str, asked: &str) -> Vec<FileCommit> {
    let mut found = Vec::new();
    // A record begins with the mark, after the line break that ends the one before (the first, at the start of the text): a subject has no line break,
    // so a mark in one begins nothing.
    for record in said.split("\n\x1e") {
        let record = record.strip_prefix('\x1e').unwrap_or(record);
        let Some((oid, rest)) = record.trim_start_matches('\n').split_once('\x1f') else { continue };
        let Some((short, rest)) = rest.split_once('\x1f') else { continue };
        let Some((author, rest)) = rest.split_once('<') else { continue };
        let Some((time, rest)) = rest.split_once('\x1f') else { continue };
        // The names of the files are last and have no 0x1f in them, so a subject that has one keeps it.
        let Some((subject, names)) = rest.rsplit_once('\x1f') else { continue };
        // A name is taken as git wrote it: a space at its start is part of it (only a line of nothing but space is no name).
        let named = names.lines().find(|line| !line.trim().is_empty()).filter(|line| !line.starts_with('"'));
        found.push(FileCommit {
            commit: Commit { oid: oid.to_string(), short: short.to_string(), subject: subject.to_string(), author: author.to_string(), time: time.parse().unwrap_or(0) },
            path: named.unwrap_or(asked).to_string(),
        });
    }
    found
}

/// The last `n` commits (50 at most) that touched the file at `path` (from the root of the project), the newest first, with the commits it had under
/// the names it had before a rename, each with the name it had there. A path that no commit touched, or a project with no commit yet, has none; a path
/// that is not a path of the project is `Error::BadPath`. A folder (a path that ends with a slash) is read by the commits that touched anything in it,
/// with no rename to follow and the folder's own name in each.
pub fn file_log(root: &Path, path: &str, n: usize) -> Result<Vec<FileCommit>, Error> {
    let whole = clean(path)?;
    let spec = spec(path)?;
    let count = format!("-n{}", n.clamp(1, MOST_FILE_LOG));
    // `--no-show-signature`: a person who has set `log.showSignature` would have git print the check of each signature among the records, and it is no part of a commit.
    // `--root`: a person who has set `log.showRoot` to false would have the first commit of the file left out of its own history.
    let mut args = vec!["-c", "core.quotepath=off", "log", count.as_str(), "--no-color", "--no-show-signature", "--root", FORMAT];
    // `--follow` is for exactly one file, and so is the name that it says each commit had it under.
    if !path.ends_with('/') {
        args.extend(["--follow", "--name-only"]);
    }
    args.extend(["--", spec.as_str()]);
    let ran = git(root, &args, QUICK, true, None)?;
    if !ran.ok() {
        // `fatal: your current branch 'main' does not have any commits yet`.
        return if ran.said().contains("does not have any commits yet") { Ok(Vec::new()) } else { Err(failure(&ran)) };
    }
    Ok(parse(&ran.out(), &whole))
}

#[cfg(test)]
pub(super) mod signed_tests;
