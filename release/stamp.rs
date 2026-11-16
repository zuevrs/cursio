//! The id of a build (`cursio --build`), asked of git, and the files that cargo is told to watch so that the id is asked again when it can have changed.
//! `build.rs` includes this file, and so does `src/build_stamp_tests.rs`, which tries it on repositories that it makes. It uses the standard library
//! alone, and it asks `git` as a person would, in the folder it is given.
//!
//! The id is nine digits of the commit that the tree is on. A tree with changes is not the program of its commit, so the id goes on with `+` and seven
//! more digits that are made of the changes. What a change is, is what `git status --porcelain` says: a file of the commit that is not as the commit
//! has it (changed, staged, deleted, renamed) and a file that is new and is not ignored. A file that `.gitignore`, `.git/info/exclude` or the person's
//! own list names is none: a folder of builds, a log, a copy of someone's tools is not in the program, and nothing that is done to it is a change.

use std::collections::hash_map::DefaultHasher;
use std::hash::Hasher;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Command;

/// What git prints when it is run in `root` with `args`: none where git is not there, `root` is in no repository, or the command fails. It runs with
/// no optional lock (`GIT_OPTIONAL_LOCKS=0`), so that a build that asks never keeps a commit that is made at the same time from the index.
fn git(root: &Path, args: &[&str]) -> Option<Vec<u8>> {
    let output = Command::new("git").env("GIT_OPTIONAL_LOCKS", "0").current_dir(root).args(args).output().ok()?;
    output.status.success().then_some(output.stdout)
}

/// What git printed as one trimmed text; none when it printed nothing.
fn said(printed: Vec<u8>) -> Option<String> {
    let text = String::from_utf8_lossy(&printed).trim().to_string();
    (!text.is_empty()).then_some(text)
}

/// The most of one file that is put into the hash of the changes. A file of a program's own is far smaller; a file that is not (a core dump that
/// nobody ignored) is not read to its end by a build that is only asking which one it is.
const MOST_OF_A_FILE: u64 = 8 << 20;

/// The words of the file at `path` into `hasher`, with how many they are, so that the end of one file is not the start of the next.
fn mix_in_file(hasher: &mut DefaultHasher, path: &Path) {
    let Ok(file) = std::fs::File::open(path) else { return };
    let mut words = Vec::new();
    let _ = file.take(MOST_OF_A_FILE).read_to_end(&mut words);
    hasher.write(&(words.len() as u64).to_le_bytes());
    hasher.write(&words);
}

/// The id of the tree at `root`: the nine digits of its commit, and for a tree with changes `+` and seven digits of a hash of them (what `status`
/// lists, what `git diff HEAD` says of the files of the commit, and the words of the files that are new). `unknown` where git cannot say the commit
/// (no git, no repository, a tarball). A tree is taken for one with no change when git cannot list its status.
pub fn id(root: &Path) -> String {
    let Some(head) = git(root, &["rev-parse", "--short=9", "HEAD"]).and_then(said) else {
        return "unknown".to_string();
    };
    // `-z` and every file by name, so that nothing is quoted and a new folder is not one line for all that is in it.
    let Some(status) = git(root, &["status", "--porcelain", "-z", "--untracked-files=all"]).filter(|status| !status.is_empty()) else {
        return head;
    };
    let mut hasher = DefaultHasher::new();
    hasher.write(&status);
    // The same words whatever colours, prefixes or programs for a diff the person has set, and a file that is not text whole and not as a line that says it differs.
    let diff = git(root, &["diff", "HEAD", "--binary", "--no-color", "--no-ext-diff", "--no-textconv", "--src-prefix=a/", "--dst-prefix=b/"]);
    hasher.write(&diff.unwrap_or_default());
    // A file that is new has only its name in the status: its words are put in as well.
    for entry in status.split(|byte| *byte == 0) {
        if let Some(name) = entry.strip_prefix(b"?? ").and_then(|name| std::str::from_utf8(name).ok()) {
            mix_in_file(&mut hasher, &root.join(name));
        }
    }
    format!("{head}+{:07x}", hasher.finish() & 0x0fff_ffff)
}

/// The files of git's own that change when the commit that the tree is on changes, wherever git keeps them: where HEAD is written (in a worktree
/// that is a folder of its own in the repository's, because `.git` there is a file and has no `HEAD` in it), the file of the branch that HEAD names
/// (a commit writes it; the other branches' files are not asked for, so that a commit of someone else's is not a reason to build again) and the
/// file of the refs that were packed. Only what is there is named, because cargo takes a file that is not there for one that changed and builds
/// again at every call; a branch with no file of its own yet (its ref is packed) is given by the nearest folder above the file, which changes
/// when the file is made.
pub fn watched(root: &Path) -> Vec<PathBuf> {
    let branch = git(root, &["symbolic-ref", "-q", "HEAD"]).and_then(said);
    let mut args = vec!["rev-parse", "--git-path", "HEAD", "--git-path", "packed-refs"];
    if let Some(branch) = &branch {
        args.extend(["--git-path", branch.as_str()]);
    }
    let Some(printed) = git(root, &args) else { return Vec::new() };
    let mut watched = Vec::new();
    for (at, path) in String::from_utf8_lossy(&printed).lines().enumerate() {
        let mut path = PathBuf::from(path.trim());
        if path.is_relative() {
            path = root.join(path);
        }
        // The third is the branch's: a folder stands for it when the file is not there.
        if at == 2 {
            while !path.exists() && path.pop() {}
        }
        if path.exists() {
            watched.push(path);
        }
    }
    watched
}
