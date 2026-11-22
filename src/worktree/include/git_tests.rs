//! What a `.worktreeinclude` names is what a `.gitignore` of the same lines ignores. Each set of lines below is put to git itself (`git check-ignore`) and to the rules of the file, over
//! the same project (a folder of its own for each set, the lines being the `.gitignore` of that folder), and the two must say the same of every path in it, with case folded where git folds it
//! (Windows sets `core.ignorecase`) and not folded where it does not. A double slash (`foo//bar`) names nothing, as it names nothing in git.

use super::*;
use std::collections::HashSet;
use std::fs;
use std::path::Path;
use std::process::{Command, Stdio};

/// The project: a name that ends in a slash is a folder. The folders are made on the disk, since git looks there to know whether a name is a folder; a file is only named.
const PROJECT: &[&str] = &[
    ".env",
    ".env.local",
    ".env.example",
    ".envrc",
    "a.txt",
    "abc",
    "ac",
    "adc",
    "axc",
    "b.txt",
    "keep.txt",
    "notes",
    "#hash",
    "!bang",
    "a b",
    "\u{e9}a",
    "build/",
    "build/out.o",
    "build/keep.txt",
    "build/sub/",
    "build/sub/x.o",
    "certs/",
    "certs/ca.pem",
    "certs/ca.key",
    "certs/old/",
    "certs/old/ca.pem",
    "config/",
    "config/local.json",
    "config/other.json",
    "docs/",
    "docs/readme.md",
    "docs/.env",
    "foo/",
    "foo/bar/",
    "foo/bar/baz",
    "foo/baz/",
    "foo/baz/bar",
    "foo/x.txt",
    "packages/",
    "packages/a/",
    "packages/a/.env",
    "packages/a/src/",
    "packages/a/src/.env",
    "packages/b/",
    "packages/b/.env",
    "src/",
    "src/a.txt",
    "src/b/",
    "src/b/c.txt",
    "src/b/.env",
    "src/b/keep.txt",
    ".vscode/",
    ".vscode/settings.json",
    "web/",
    "web/.env.local",
    "web/a/",
    "web/a/b.env",
    "web/b.env",
    "x/",
    "x/y/",
    "x/y/z",
    // Names with capitals. No two folders differ in case alone, which a disk that folds it would make one folder; the files are only named.
    "README.md",
    "Makefile",
    "Vendor/",
    "Vendor/Key.PEM",
    "Vendor/key.pem",
    "UPPER/",
    "UPPER/FILE.TXT",
];

/// Sets of lines, each the whole of a file.
const CASES: &[&str] = &[
    ".env\n",
    ".env*\n",
    ".env.*\n",
    "*.pem\n",
    "*.local\n",
    "*.json\n!config/other.json\n",
    "*.json\n!other.json\n",
    "certs/\n",
    "certs/\n!certs/ca.key\n",
    "certs/\n!certs/\n",
    "build/\n!build/keep.txt\n",
    "build/*\n!build/keep.txt\n",
    "build/*\n!build/sub/\nbuild/sub/*\n",
    "/*\n!/src\n",
    "/*\n!/src\n/src/*\n!/src/b\n",
    "*\n!*.txt\n",
    "*\n!*/\n!*.txt\n",
    "**/foo\n",
    "foo/**\n",
    "foo/**/bar\n",
    "foo/**/baz\n",
    "**/baz\n",
    "**/baz/**\n",
    "/**/baz\n",
    "x/**/z\n",
    "x/**\n",
    "x/**/\n",
    "src/**/c.txt\n",
    "src/**/.env\n",
    "**\n",
    "**/\n",
    "/foo\n",
    "foo/\n",
    "/foo/\n",
    "foo\n",
    "foo/bar\n",
    "foo/*\n",
    "foo/*/\n",
    "./foo\n",
    "!foo\nfoo\n",
    "foo\n!foo\n",
    "\\!bang\n",
    "\\#hash\n",
    "#hash\n",
    "# a note\n.env\n",
    "a?c\n",
    "a[bd]c\n",
    "a[!b]c\n",
    "a[^b]c\n",
    "a[b-d]c\n",
    "[a-c]*\n",
    "[!.]*\n",
    "?.txt\n",
    "??.txt\n",
    "*.t?t\n",
    "*.txt\n!a.txt\n",
    "!a.txt\n*.txt\n",
    "*.txt\n!a.txt\n*.txt\n",
    "src/*\n!src/b\n",
    "web/*.env\n",
    "web/**/*.env\n",
    "*.env\n",
    "a b\n",
    "a\\ b\n",
    "a b \n",
    "a b\\ \n",
    "\u{e9}*\n",
    "docs/\n!docs/.env\n",
    "docs/*\n!docs/.env\n",
    "x\n",
    "x/\n",
    "x/y/\n",
    "/x/y/z\n",
    "x/y/z/\n",
    "*/z\n",
    "*/*/z\n",
    "*/*/*\n",
    "**/z\n",
    "**/.env\n",
    "**/.env*\n",
    "/.env\n",
    ".env/\n",
    "packages/*/.env\n",
    "packages/**/.env\n",
    "/config/\n",
    "config/local.json\n",
    ".vscode/\n",
    "[a-c]*\n!b.txt\n",
    // Case: git folds the letters of ASCII where `core.ignorecase` is set (Windows sets it), and a capital that a set names by itself it does not fold.
    "readme.md\n",
    "README.MD\n",
    "Readme.*\n",
    "makefile\n",
    "[m-n]akefile\n",
    "[M-N]akefile\n",
    "[M]akefile\n",
    "[m]akefile\n",
    "[!M]akefile\n",
    "[!m]akefile\n",
    "?akefile\n",
    "M*\n",
    "m*\n",
    "vendor/\n",
    "VENDOR/\n",
    "*.PEM\n",
    "vendor/*.pem\n",
    "Vendor/*.PEM\n",
    "vendor/*.pem\n!vendor/KEY.pem\n",
    "upper/file.txt\n",
    "UPPER/*\n",
    "UPPER/**/*.txt\n",
    "**/file.txt\n",
    // A double slash names nothing in git: the empty name between two slashes is no name of a path.
    "foo//bar\n",
    "foo//\n",
    "//foo\n",
    "foo/**//bar\n",
    "x//y/z\n",
    "x/y//z\n",
    "foo/\nfoo//bar\n",
];

/// The folder of the project that has the lines at `at` for its `.gitignore`: the project is made again in each, and what a `.gitignore` says is said of what is below it.
fn case_folder(at: usize) -> String {
    format!("case{at:03}")
}

/// The paths that git ignores, of every project at once: one question for all the sets of lines, where git is told to fold case (`core.ignorecase`) or not. The paths are read from a file, since
/// a long answer fills the pipe that it is read from, and a git that is stopped by it cannot read more of the paths it is given.
fn ignored_by_git(git: &Path, repo: &Path, list: &Path, fold: bool) -> HashSet<String> {
    let mut asked = String::new();
    for at in 0..CASES.len() {
        for path in PROJECT {
            asked.push_str(&case_folder(at));
            asked.push('/');
            asked.push_str(path.trim_end_matches('/'));
            asked.push('\0');
        }
    }
    fs::write(list, asked).unwrap();
    let mut command = Command::new(git);
    command
        .args(["-c", &format!("core.ignorecase={fold}"), "check-ignore", "--no-index", "-z", "--stdin"])
        .current_dir(repo)
        .stdin(Stdio::from(fs::File::open(list).unwrap()))
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    crate::testkit::git::hermetic(&mut command);
    let ran = command.output().unwrap();
    // 0 is some of them ignored and 1 is none: anything else is a git that could not say.
    assert!(matches!(ran.status.code(), Some(0 | 1)), "git said: {}", String::from_utf8_lossy(&ran.stderr));
    String::from_utf8_lossy(&ran.stdout).split('\0').filter(|name| !name.is_empty()).map(str::to_string).collect()
}

#[test]
fn the_lines_of_the_file_name_what_git_ignores_when_the_same_lines_are_a_gitignore() {
    let Some(git) = crate::disk::git() else {
        println!("SKIPPED: git is not here");
        return;
    };
    let scratch = crate::testkit::scratch::Scratch::new("include-git");
    let repo = scratch.join("repo");
    for (at, lines) in CASES.iter().enumerate() {
        let folder = repo.join(case_folder(at));
        // The folders are made on the disk, since git looks there to know whether a name is a folder; a file is only named, and need not be there.
        for path in PROJECT.iter().filter(|path| path.ends_with('/')) {
            fs::create_dir_all(folder.join(path.trim_end_matches('/'))).unwrap();
        }
        fs::write(folder.join(".gitignore"), lines).unwrap();
    }
    let mut init = Command::new(&git);
    init.args(["init", "-q"]).current_dir(&repo);
    crate::testkit::git::hermetic(&mut init);
    assert!(init.output().unwrap().status.success());

    // Where git folds case (it sets `core.ignorecase` on Windows) the file folds it too, and where it does not, it does not.
    let by_git = ignored_by_git(&git, &repo, &scratch.join("asked"), cfg!(windows));
    assert!(!by_git.is_empty() && by_git.len() < CASES.len() * PROJECT.len(), "git ignored all of the paths or none of them: the question was not the one meant");
    let mut differences = Vec::new();
    for (at, lines) in CASES.iter().enumerate() {
        let rules = parse(lines).0;
        for path in PROJECT {
            let folder = path.ends_with('/');
            let path = path.trim_end_matches('/');
            let names: Vec<&str> = path.split('/').collect();
            let here = taken(&rules, &names, folder);
            let there = by_git.contains(&format!("{}/{path}", case_folder(at)));
            if here != there {
                differences.push(format!("{lines:?}: {path}{} git says {there}, the file says {here}", if folder { "/" } else { "" }));
            }
        }
    }
    assert!(differences.is_empty(), "the file does not name what git ignores:\n{}", differences.join("\n"));
}
