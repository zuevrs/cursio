//! What the tracked files of a checkout are: no build folder, no build product, and no big file that the commit before does not hold (b711, `pack_hidden_reds` t7b).
//!
//! r164 (2026-11-03): a worker's commit carried 715 files of `target-headless/` (87 MiB) into the merge of a round. `git add -A` took a build folder that had no ignore line, and nothing
//! between the worker and the tip of the merge looked at what the tree HOLDS (`gitignore_tests` is the other half: the ignore lines of every shape's folder). The tools of the fleet look at
//! the tip of a merge (`.par/tools/tree_junk.py`: `round start` after the merge, `pm gate` as its first line); this is the same look as a test of the crate, for the checkout it runs in, so
//! that a worker's own gate and the CI's test job find it too. The three rules have no exception and no switch:
//! 1. a path whose first part begins with `target`, or that begins with `.par/e2e-runs`;
//! 2. a path that ends with `.rlib`, `.rmeta`, `.o` or `.dylib`;
//! 3. a file of more than 2 MiB whose blob the first parent of the checkout's commit (`HEAD^1`) does not hold (judged by the object, so the same file under a new name is not new; for a
//!    merge the first parent is the side that was merged into, which is what the round's tool asks too). A rule about what is NEW needs a base, and the crate can know only this one: `main`
//!    may be absent or thousands of commits behind (in a worker's own repository it was 3,182 behind, and named the font of `assets/fonts`, 2.6 MB and old, as new). Where there is no parent
//!    (a checkout of one commit on a runner) this rule is not asked. A file that a commit adds on purpose stops that commit's gate and the tool's merge step, and the orchestrator takes it
//!    by hand: that is the cost of having no exception.
//!
//! The test of the checkout is skipped where there is no git folder or no `git` (a source archive, a sandbox that has none), and says so; the others make a repository of their own.

use crate::testkit::scratch::Scratch;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::Command;

/// A file of more than this many bytes is big.
const BIG: u64 = 2 * 1024 * 1024;
/// What a build leaves, by the end of its name.
const PRODUCTS: [&str; 4] = [".rlib", ".rmeta", ".o", ".dylib"];
/// Who commits in the repositories of these tests.
const IDENTITY: [&str; 4] = ["-c", "user.name=tree", "-c", "user.email=tree@example.com"];

/// A tracked file: its path, its blob in the index, and its size where it stands.
struct Tracked {
    path: String,
    blob: String,
    size: u64,
}

fn entry(path: &str, blob: &str, size: u64) -> Tracked {
    Tracked { path: path.to_string(), blob: blob.to_string(), size }
}

/// `git ARGS` in `repo`, reading none of the settings of whoever runs the test and none of the variables that would point it at another repository.
fn git(binary: &Path, repo: &Path, args: &[&str]) -> std::process::Output {
    let mut command = Command::new(binary);
    crate::testkit::git::hermetic(&mut command);
    command.arg("-C").arg(repo).args(args).env_remove("GIT_DIR").env_remove("GIT_WORK_TREE").env_remove("GIT_INDEX_FILE").output().expect("git runs")
}

/// The files of the index of `repo` (`git ls-files -s -z`), or none when git could not say.
fn tracked(binary: &Path, repo: &Path) -> Option<Vec<Tracked>> {
    let ran = git(binary, repo, &["ls-files", "-s", "-z"]);
    if !ran.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&ran.stdout).into_owned();
    let mut files = Vec::new();
    for record in text.split('\0').filter(|record| !record.is_empty()) {
        // `100644 <blob> 0<TAB><path>`
        let (head, path) = record.split_once('\t')?;
        let blob = head.split(' ').nth(1)?;
        let size = std::fs::symlink_metadata(repo.join(path)).map(|meta| meta.len()).unwrap_or(0);
        files.push(entry(path, blob, size));
    }
    Some(files)
}

/// The blobs that `base` holds (`git ls-tree -r -z base`), or none when `base` is no name in this repository (`HEAD^1` of a root commit).
fn blobs_of(binary: &Path, repo: &Path, base: &str) -> Option<BTreeSet<String>> {
    let ran = git(binary, repo, &["ls-tree", "-r", "-z", base]);
    if !ran.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&ran.stdout).into_owned();
    let mut blobs = BTreeSet::new();
    for record in text.split('\0').filter(|record| !record.is_empty()) {
        // `100644 blob <id><TAB><path>` (a folder that is another repository is a `commit`, and holds no blob of ours)
        let Some((head, _)) = record.split_once('\t') else { continue };
        let mut parts = head.split(' ');
        if let (Some(_mode), Some("blob"), Some(id)) = (parts.next(), parts.next(), parts.next()) {
            blobs.insert(id.to_string());
        }
    }
    Some(blobs)
}

/// What the three rules name in `files`: a line for each build folder (with how many files it holds) and for each other path.
fn named(files: &[Tracked], base: Option<&BTreeSet<String>>) -> Vec<String> {
    let mut folders: BTreeMap<String, usize> = BTreeMap::new();
    let mut others = Vec::new();
    for tracked in files {
        let top = tracked.path.split('/').next().unwrap_or("");
        if tracked.path.starts_with(".par/e2e-runs") {
            *folders.entry(".par/e2e-runs/".to_string()).or_default() += 1;
        } else if top.starts_with("target") {
            let key = if tracked.path.contains('/') { format!("{top}/") } else { tracked.path.clone() };
            *folders.entry(key).or_default() += 1;
        } else if PRODUCTS.iter().any(|end| tracked.path.ends_with(end)) {
            others.push(format!("{}: a build product", tracked.path));
        } else if tracked.size > BIG && base.is_some_and(|base| !base.contains(&tracked.blob)) {
            others.push(format!("{}: {} bytes, and the commit before does not hold it", tracked.path, tracked.size));
        }
    }
    let mut lines: Vec<String> = folders.into_iter().map(|(folder, count)| format!("{folder}: {count} file(s) of a build")).collect();
    lines.extend(others);
    lines
}

#[test]
fn the_three_rules_name_what_a_commit_must_not_carry_and_nothing_else() {
    let held: BTreeSet<String> = ["known".to_string()].into_iter().collect();
    let files = [
        entry("src/main.rs", "a", 10),
        entry("target-headless/release/deps/libx.rlib", "b", 3_000_000),
        entry("target-headless/release/x", "c", 10),
        entry("target/debug/y", "d", 10),
        entry(".par/e2e-runs/mini-r1/results.tsv", "e", 10),
        entry("deep/inside/libz.rmeta", "f", 10),
        entry("objects/z.o", "g", 10),
        entry("libs/libz.dylib", "h", 10),
        entry("assets/known.ttf", "known", 3_000_000),
        entry("assets/renamed.ttf", "known", 3_000_000),
        entry("assets/new.bin", "new", 3_000_000),
        entry("assets/small.bin", "new2", BIG),
        entry("targets.md", "i", 10),
        entry("src/target-notes/a.rs", "j", 10),
        entry("docs/target/x.md", "k", 10),
    ];
    let lines = named(&files, Some(&held));
    assert_eq!(
        lines,
        [
            ".par/e2e-runs/: 1 file(s) of a build",
            "target-headless/: 2 file(s) of a build",
            "target/: 1 file(s) of a build",
            "targets.md: 1 file(s) of a build",
            "deep/inside/libz.rmeta: a build product",
            "objects/z.o: a build product",
            "libs/libz.dylib: a build product",
            "assets/new.bin: 3000000 bytes, and the commit before does not hold it",
        ],
        "a top part that begins with `target` and `.par/e2e-runs` are folders of a build (no exception: a file named `targets.md` is named too), a product is named by its end, and a big file only when the commit before does not hold its blob"
    );
    // Without a base the third rule is not asked, and the others are.
    assert!(named(&files, None).iter().all(|line| !line.contains("does not hold it")));
    assert_eq!(named(&files, None).len(), lines.len() - 1);
}

fn run(binary: &Path, repo: &Path, args: &[&str]) {
    let ran = git(binary, repo, args);
    assert!(ran.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&ran.stderr));
}

fn commit(binary: &Path, repo: &Path, message: &str) {
    let mut args: Vec<&str> = IDENTITY.to_vec();
    args.extend(["commit", "-q", "-m", message]);
    run(binary, repo, &args);
}

fn write(repo: &Path, path: &str, bytes: &[u8]) {
    let at = repo.join(path);
    std::fs::create_dir_all(at.parent().expect("a folder")).expect("a folder");
    std::fs::write(at, bytes).expect("a file");
}

/// A repository for a test: `main` holds `src/lib.rs` and a big font; a branch of it then adds what a worker's `git add -A` took.
fn repository_with_a_build_folder(binary: &Path, repo: &Path) {
    run(binary, repo, &["-c", "init.defaultBranch=main", "init", "-q"]);
    write(repo, "src/lib.rs", b"pub fn a() {}\n");
    write(repo, "assets/font.ttf", &vec![7u8; (BIG + 1) as usize]);
    run(binary, repo, &["add", "src/lib.rs", "assets/font.ttf"]);
    commit(binary, repo, "main");
    run(binary, repo, &["switch", "-q", "-c", "work"]);
    // What a worker's `git add -A` took: a build folder with a product in it, a product of another shape, a big file that is new, and the font under a new name.
    write(repo, "target-x/a.rlib", b"not really a library");
    write(repo, "target-x/deps/b.txt", b"b");
    write(repo, "src/c.o", b"o");
    write(repo, "notes/big.bin", &vec![9u8; (BIG + 1) as usize]);
    write(repo, "assets/font-renamed.ttf", &vec![7u8; (BIG + 1) as usize]);
    write(repo, "src/more.rs", b"pub fn b() {}\n");
    run(binary, repo, &["add", "target-x/a.rlib", "target-x/deps/b.txt", "src/c.o", "notes/big.bin", "assets/font-renamed.ttf", "src/more.rs"]);
    commit(binary, repo, "work");
}

#[test]
fn a_repository_with_a_fake_build_folder_staged_in_it_is_named_and_the_source_beside_it_is_not() {
    let Some(binary) = crate::disk::git() else {
        println!("SKIPPED: git is not here");
        return;
    };
    let keep = Scratch::new("tree-tests");
    let repo = keep.create().to_path_buf();
    repository_with_a_build_folder(&binary, &repo);
    let files = tracked(&binary, &repo).expect("git lists the files");
    let base = blobs_of(&binary, &repo, "HEAD^1");
    assert!(base.as_ref().is_some_and(|base| !base.is_empty()), "the commit before is a name in the repository: {base:?}");
    assert_eq!(base, blobs_of(&binary, &repo, "main"), "here the commit before is `main`");
    let lines = named(&files, base.as_ref());
    assert!(lines.iter().any(|line| line == "target-x/: 2 file(s) of a build"), "the folder is named with its two files: {lines:?}");
    assert!(lines.iter().any(|line| line == "src/c.o: a build product"), "{lines:?}");
    assert!(lines.iter().any(|line| line.starts_with("notes/big.bin: ") && line.contains("does not hold it")), "{lines:?}");
    assert_eq!(lines.len(), 3, "the font under a new name is not new, and the source is nobody's business: {lines:?}");
    // Without a base to look at, the third rule is skipped and the others still stand.
    assert_eq!(named(&files, None).len(), 2);
    // The first commit has no parent: that is no base, and not an empty one (an empty one would name every big file).
    assert!(blobs_of(&binary, &repo, "main^1").is_none(), "a base that does not resolve is not an empty base");
    assert!(blobs_of(&binary, &repo, "no-such-base").is_none());
}

#[test]
fn the_tracked_files_of_this_checkout_hold_no_build_folder_no_build_product_and_no_big_new_file() {
    let Some(binary) = crate::disk::git() else {
        println!("SKIPPED: git is not here");
        return;
    };
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    if !root.join(".git").exists() {
        println!("SKIPPED: {} has no git folder", root.display());
        return;
    }
    let Some(files) = tracked(&binary, &root) else {
        println!("SKIPPED: git could not list the files of {}", root.display());
        return;
    };
    assert!(!files.is_empty(), "a checkout that has a git folder tracks files: {}", root.display());
    let base = blobs_of(&binary, &root, "HEAD^1");
    let lines = named(&files, base.as_ref());
    assert!(
        lines.is_empty(),
        "this tree carries what a build leaves, or a big file that the commit before it does not have (b711): {}\n`git rm -r -q --cached FOLDER` takes a folder out of the commit and keeps it on the disk; add files by name, never `git add -A`",
        lines.join("; ")
    );
}
