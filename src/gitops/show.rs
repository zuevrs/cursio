//! A file as a revision of the project has it, read and never written (`build100_g3`, t5): `git show REV:path` in the folder of the project,
//! with no shell, for the window's view of a file `at` the commit it is on (`HEAD`), at the branch the project grows from, or at one of the
//! last commits that touched it. `file_at` says what the revision holds at a path (a file, a file too big to be read, a folder, a submodule,
//! nothing, or no such revision) and `revisions_of` lists the revisions that are offered for a file.
//!
//! What is handed to git is checked first: the name of a revision has no option, no path and no space in it (`revision_word`), and is turned into
//! the commit's own hash before it is used again, so that nothing a person typed or a branch is called can reach git as an argument of its own.
//! What is read is bounded: a file of more than `MOST_SHOWN` bytes is told by its size and not read at all, and no more than the runner's own
//! bound (`MOST`) of any is kept.

use super::*;

/// The biggest file that is read at a revision, in bytes; a bigger one is told by its size and not read.
pub const MOST_SHOWN: u64 = 5 * 1024 * 1024;

/// How many commits that touched a file are offered after `HEAD` and the base branch.
pub const MOST_REVISIONS: usize = 10;

/// What a revision holds at a path.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Held {
    /// A file: its size, and its bytes (what git handed over, which is all of them for a file of up to `MOST`).
    File { size: u64, bytes: Vec<u8> },
    /// A file of more than `MOST_SHOWN` bytes: not read.
    TooBig { size: u64 },
    /// A submodule: a commit of another repository stands there, and no file.
    Submodule,
    /// A folder stands there.
    Folder,
    /// The revision has nothing at that path: the file was not there yet, or was gone.
    Missing,
    /// Git has no such revision, or the words are not a name that is given to git.
    NoRevision,
}

/// A file as a revision has it: the commit the words named (whole, and its first seven characters), and what that commit holds there. The
/// two names are empty when there is no such revision.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AtRevision {
    pub oid: Oid,
    pub short: String,
    pub held: Held,
}

impl AtRevision {
    fn nothing(held: Held) -> AtRevision {
        AtRevision { oid: String::new(), short: String::new(), held }
    }
}

/// A revision that a file can be viewed at, as the window offers it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Revision {
    /// What `file_at` is told: `HEAD`, the whole name of a branch, or a commit's hash in full.
    pub rev: String,
    /// What a person calls it: `HEAD`, the branch's name, or the first seven characters of the hash.
    pub name: String,
    /// What it is, in a line: where `HEAD` and the base are, or what the commit said.
    pub detail: String,
}

/// Whether `rev` can be handed to git as the name of a revision: letters, digits and the few marks that branch names, hashes and `HEAD~2` are
/// written with, no `..` (a range), and nothing that begins with `-` (an option) or holds a space, a colon (a path) or a pattern.
pub fn revision_word(rev: &str) -> bool {
    !rev.is_empty()
        && rev.len() <= 255
        && !rev.starts_with('-')
        && !rev.contains("..")
        && rev.chars().all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '/' | '.' | '_' | '-' | '~' | '^' | '@' | '{' | '}' | '+'))
}

/// The commit that `rev` names, whole: none when git has no such commit (a branch that is not there, a project with no commit yet).
fn commit_of(root: &Path, rev: &str) -> Result<Option<Oid>, Error> {
    if !revision_word(rev) {
        return Ok(None);
    }
    let named = format!("{rev}^{{commit}}");
    let ran = git(root, &["rev-parse", "--verify", "--quiet", &named], QUICK, true, None)?;
    if ran.ok() {
        let oid = ran.out().trim().to_string();
        return Ok((!oid.is_empty() && oid.chars().all(|ch| ch.is_ascii_hexdigit())).then_some(oid));
    }
    // `--quiet` exits with 1 for a name that is no commit; anything else is git refusing the folder or the call. Only the code is read: what git writes besides (a trace that
    // the person has asked of it with `GIT_TRACE`) is no part of the answer.
    if ran.code == Some(1) { Ok(None) } else { Err(failure(&ran)) }
}

/// What a tree has at a path, as `git ls-tree -l` tells it: what kind of thing it is, and the size of a file.
struct Entry {
    kind: String,
    size: Option<u64>,
}

/// The entry for exactly `path` in the output of `git ls-tree -z -l`: a part of a name, or a file that is under a folder of that name, is not it.
fn entry_of(said: &[u8], path: &str) -> Option<Entry> {
    let wanted = path.trim_end_matches('/').as_bytes();
    for record in said.split(|byte| *byte == 0) {
        let Some(tab) = record.iter().position(|byte| *byte == b'\t') else { continue };
        if &record[tab + 1..] != wanted {
            continue;
        }
        let head = String::from_utf8_lossy(&record[..tab]);
        let mut fields = head.split_whitespace();
        let (_mode, kind, _oid, size) = (fields.next()?, fields.next()?, fields.next()?, fields.next()?);
        return Some(Entry { kind: kind.to_string(), size: size.parse().ok() });
    }
    None
}

/// The file at `path` (from the root of the project) as the revision `rev` has it. A path that is not a file of the project is an `Err`, as it is
/// everywhere in this module; a revision that is not there, a file that was not there yet, a folder, a submodule and a file that is too big
/// are what the revision holds, and are said in `Held`.
pub fn file_at(root: &Path, rev: &str, path: &str) -> Result<AtRevision, Error> {
    // `ls-tree -- src/` lists what is IN the folder, so the folder itself is asked for as `src`: a slash at the end is no part of the name.
    let path = clean(path)?.trim_end_matches('/').to_string();
    let Some(oid) = commit_of(root, rev)? else { return Ok(AtRevision::nothing(Held::NoRevision)) };
    let short = oid.chars().take(7).collect::<String>();
    let held = |held: Held| Ok(AtRevision { oid: oid.clone(), short: short.clone(), held });
    // Pathspecs are taken as names here: a file called `*.rs` is not every Rust file.
    let listed = git_ok(root, &["--literal-pathspecs", "ls-tree", "-z", "-l", &oid, "--", &path], QUICK, true, None)?;
    let Some(entry) = entry_of(&listed.stdout, &path) else { return held(Held::Missing) };
    match entry.kind.as_str() {
        "commit" => return held(Held::Submodule),
        "tree" => return held(Held::Folder),
        _ => {}
    }
    let size = entry.size.unwrap_or(0);
    if size > MOST_SHOWN {
        return held(Held::TooBig { size });
    }
    // `REV:path` is a path from the root of the project, whatever folder git is run in.
    let spec = format!("{oid}:{path}");
    let shown = git_ok(root, &["show", "--no-color", &spec], QUICK, true, None)?;
    held(Held::File { size, bytes: shown.stdout })
}

/// The revisions that a file is offered at, in the order of the list: `HEAD`, the branch the project grows from when it is not at `HEAD` itself,
/// and the last commits that touched the file, the newest first. A project with no commit has none.
pub fn revisions_of(root: &Path, path: &str) -> Result<Vec<Revision>, Error> {
    let path = clean(path)?;
    let mut found = Vec::new();
    let Some(head) = commit_of(root, "HEAD")? else { return Ok(found) };
    found.push(Revision { rev: "HEAD".to_string(), name: "HEAD".to_string(), detail: "the commit this folder is on".to_string() });
    if let Ok(Some(base)) = base_standing(root) {
        let whole = base_ref::full(root, &base.name);
        if commit_of(root, &whole).ok().flatten().is_some_and(|oid| oid != head) {
            found.push(Revision { rev: whole, name: base.name, detail: "the branch this one grows from".to_string() });
        }
    }
    let count = format!("-n{MOST_REVISIONS}");
    let ran = git(
        root,
        &["log", &count, "--no-color", "--no-show-signature", "--format=%H%x1f%s%x1e", "--", &spec(&path)?],
        QUICK,
        true,
        None,
    )?;
    if ran.ok() {
        // A commit ends with the mark and the line break that git writes after it: a subject has no line break, so a mark in one ends nothing, and the
        // subject is what follows the hash, so a 0x1f in it stays.
        let said = ran.out();
        for record in said.split_inclusive("\x1e\n") {
            let record = record.strip_suffix("\x1e\n").or_else(|| record.strip_suffix('\x1e')).unwrap_or(record);
            let Some((oid, subject)) = record.split_once('\x1f') else { continue };
            let name = oid.chars().take(7).collect::<String>();
            found.push(Revision { rev: oid.to_string(), name, detail: crate::graphemes::head(subject, 80).to_string() });
        }
    }
    Ok(found)
}
