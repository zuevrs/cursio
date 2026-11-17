//! How many times a snapshot starts git (G09). Git starts in a third of a second to half a second on a Windows PC, a snapshot made nine calls, and the snapshot of
//! a LATER turn of a Thread has `HOOK_WAIT` (2.5 s) to be ready: it was not, and the Thread said `Undo off` for the turn. A turn that finds the folder as the last one left it needs no
//! more than four: where HEAD and the top are (one call), the files that git would keep (one), the commit and the ref.
//!
//! The calls are counted where every one of them is made (`Git::command`), one line each, on the thread that asks (the tests run side by side, so a line on the PATH that all of them share
//! would count the calls of the others, and a stand-in `git` there is a `.cmd` file on Windows, which cannot be given what git is given). They run real git in a folder of their own and are
//! skipped where there is none.

use super::*;
use std::cell::RefCell;

thread_local! {
    static CALLS: RefCell<Option<Vec<String>>> = const { RefCell::new(None) };
}

/// Told by `Git::command` of each program that it starts, with what git is given.
pub(super) fn note(args: &[&str]) {
    CALLS.with(|calls| {
        if let Some(list) = calls.borrow_mut().as_mut() {
            list.push(args.join(" "));
        }
    });
}

/// What `work` asks of git, a line for each call.
fn counted<T>(work: impl FnOnce() -> T) -> (T, Vec<String>) {
    CALLS.with(|calls| *calls.borrow_mut() = Some(Vec::new()));
    let done = work();
    (done, CALLS.with(|calls| calls.borrow_mut().take()).unwrap_or_default())
}

/// The command of each call: the word that follows the `-c name=value` pairs.
fn commands(calls: &[String]) -> Vec<&str> {
    calls
        .iter()
        .map(|call| {
            let mut words = call.split(' ');
            while let Some(word) = words.next() {
                if word == "-c" {
                    words.next();
                } else {
                    return word;
                }
            }
            ""
        })
        .collect()
}

/// What git said on its output, without the last line break, for a git that has an index file of its own where `index` is given; the test fails with what git said where it did not do what
/// it was asked.
fn said(dir: &Path, index: Option<&Path>, args: &[&str]) -> String {
    let mut command = Command::new(crate::disk::git().expect("git"));
    command
        .args(["-c", "user.name=Test", "-c", "user.email=test@example.invalid", "-c", "commit.gpgsign=false", "-c", "init.defaultBranch=main", "-c", "core.autocrlf=false"])
        .args(args)
        .current_dir(dir)
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE")
        .env_remove("GIT_INDEX_FILE");
    if let Some(index) = index {
        command.env("GIT_INDEX_FILE", index);
    }
    let output = crate::testkit::git::hermetic(&mut command).output().expect("git ran");
    assert!(output.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&output.stderr));
    String::from_utf8_lossy(&output.stdout).trim_end().to_string()
}

/// A repository in a folder of its own, taken away when the test is done (with `_place`).
struct Folder {
    _place: crate::testkit::scratch::Scratch,
    dir: PathBuf,
}

const FILES: [&str; 2] = ["a.txt", "src/b.txt"];

impl Folder {
    /// A repository with `FILES` committed, as old as the files are that a person has had a while: a file that was written a moment ago may be written again with as many bytes and look the same,
    /// so a snapshot does not take it for one that it has seen (git does not either); none where there is no git.
    fn quiet(name: &str) -> Option<Folder> {
        crate::disk::git()?;
        let place = crate::testkit::scratch::Scratch::new(name);
        let dir = crate::os_fs::canonical(place.create()).unwrap();
        said(&dir, None, &["init", "-q"]);
        // What the code under test asks git is not given `-c core.autocrlf=false` as the fixture's own commands are: a test does not read the settings of whoever runs it.
        said(&dir, None, &["config", "core.autocrlf", "false"]);
        let folder = Folder { _place: place, dir };
        folder.write("a.txt", b"a\n");
        folder.write("src/b.txt", b"b\n");
        said(&folder.dir, None, &["add", "-A"]);
        said(&folder.dir, None, &["commit", "-q", "-m", "base"]);
        folder.age(&FILES);
        Some(folder)
    }

    fn write(&self, rel: &str, bytes: &[u8]) {
        let path = self.dir.join(rel);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, bytes).unwrap();
    }

    /// Makes the files an hour old.
    fn age(&self, rels: &[&str]) {
        for rel in rels {
            let file = std::fs::File::options().write(true).open(self.dir.join(rel)).unwrap();
            file.set_modified(SystemTime::now() - Duration::from_secs(3600)).unwrap();
        }
    }
}

#[test]
fn the_start_of_a_later_turn_that_finds_the_folder_as_the_last_turn_left_it_asks_git_four_times() {
    let Some(folder) = Folder::quiet("calls-quiet") else { return };
    on_turn_start("s", &folder.dir).unwrap().expect("the first start");
    folder.write("src/b.txt", b"changed by the agent\n");
    folder.age(&FILES);
    let end = on_turn_end("s", &folder.dir).unwrap().expect("the end");

    // Nobody touches the folder between the end of the turn and the start of the next one.
    let (second, calls) = counted(|| on_turn_start("s", &folder.dir).unwrap().expect("the second start"));
    assert_eq!(commands(&calls), ["rev-parse", "ls-files", "commit-tree", "update-ref"], "git was started {} times, and a snapshot is waited for 2.5 s: {calls:#?}", calls.len());
    assert_eq!(second.tree, end.tree, "nothing changed, so it is the tree that the end had");
    assert_eq!((second.turn, second.n), (Some(2), 3), "the numbers go on from the last checkpoint");
    let folder_tree = {
        let index = folder.dir.join(".git").join("tree-of-the-folder");
        said(&folder.dir, Some(&index), &["add", "-A"]);
        said(&folder.dir, Some(&index), &["write-tree"])
    };
    assert_eq!(second.tree, folder_tree, "it is the tree that git makes of the folder");
}

#[test]
fn a_turn_that_changed_files_gets_the_tree_that_git_makes_of_the_folder_and_git_is_asked_to_make_it() {
    let Some(folder) = Folder::quiet("calls-changed") else { return };
    let start = on_turn_start("s", &folder.dir).unwrap().expect("the start");
    folder.write("src/b.txt", b"changed by the agent\n");
    folder.write("c.txt", b"made by the agent\n");
    folder.age(&["a.txt", "src/b.txt", "c.txt"]);

    let (end, calls) = counted(|| on_turn_end("s", &folder.dir).unwrap().expect("the end"));
    let commands = commands(&calls);
    assert!(commands.contains(&"add") && commands.contains(&"write-tree"), "files that changed are put in a tree by git: {calls:#?}");
    assert!(calls.len() <= 7, "git was started {} times: {calls:#?}", calls.len());
    let folder_tree = {
        let index = folder.dir.join(".git").join("tree-of-the-folder");
        said(&folder.dir, Some(&index), &["add", "-A"]);
        said(&folder.dir, Some(&index), &["write-tree"])
    };
    assert_eq!(end.tree, folder_tree, "it is the tree that git makes of the folder");
    let changed = said(&folder.dir, None, &["diff-tree", "-r", "--name-only", &start.tree, &end.tree]);
    assert_eq!(changed.replace('\r', ""), "c.txt\nsrc/b.txt", "the turn is what the agent changed and made");
    let message = said(&folder.dir, None, &["log", "-1", "--format=%B", &end.commit]);
    assert_eq!(message.trim(), "cursio checkpoint s 1-end", "the commit says what it is");
    assert_eq!(said(&folder.dir, None, &["rev-parse", &format!("{}^", end.commit)]), said(&folder.dir, None, &["rev-parse", "HEAD"]), "its parent is where HEAD is");
}

#[test]
fn a_file_that_the_agent_wrote_again_with_as_many_bytes_is_not_taken_for_the_one_that_was_kept() {
    let Some(folder) = Folder::quiet("calls-same-size") else { return };
    let start = on_turn_start("s", &folder.dir).unwrap().expect("the start");
    // As many bytes as it had; what is different is the time of the write, which a snapshot looks at as git's index does.
    folder.write("a.txt", b"z\n");
    let end = on_turn_end("s", &folder.dir).unwrap().expect("the end");
    assert_ne!(end.tree, start.tree, "the folder is not as it was");
    assert_eq!(said(&folder.dir, None, &["cat-file", "blob", &format!("{}:a.txt", end.tree)]), "z");
}

#[test]
fn a_number_that_another_took_makes_the_next_start_read_the_list_of_the_scope() {
    let Some(folder) = Folder::quiet("calls-taken") else { return };
    on_turn_start("s", &folder.dir).unwrap().expect("the first start");
    let end = on_turn_end("s", &folder.dir).unwrap().expect("the end");
    // Another program makes the next checkpoint of the scope with git itself, so this one does not hear of it.
    let other = said(&folder.dir, None, &["commit-tree", &end.tree, "-m", "cursio checkpoint s 2-start"]);
    said(&folder.dir, None, &["update-ref", "refs/cursio/checkpoints/s/3", &other, ""]);

    // The list is asked on a thread of its own beside the folder (a start that has no number of its own to go on from), which `counted` does not hear: `starts` hears all of them.
    super::starts::take(&folder.dir);
    let (third, calls) = counted(|| on_turn_start("s", &folder.dir).unwrap().expect("the third start"));
    let asked = super::starts::take(&folder.dir);
    assert_eq!((third.turn, third.n), (Some(3), 4), "the turn and the number are those of the list: {calls:#?}");
    assert!(asked.iter().any(|word| word == "for-each-ref"), "the list was read: {asked:?}");
    let all = list(&folder.dir, "s").unwrap();
    assert_eq!(all.iter().map(|one| one.n).collect::<Vec<_>>(), [1, 2, 3, 4]);
}

#[test]
fn a_tree_that_git_no_longer_has_is_made_again_for_a_folder_that_looks_as_it_did() {
    let Some(folder) = Folder::quiet("calls-pruned") else { return };
    on_turn_start("s", &folder.dir).unwrap().expect("the first start");
    folder.write("src/b.txt", b"changed by the agent\n");
    folder.age(&FILES);
    let end = on_turn_end("s", &folder.dir).unwrap().expect("the end");
    // Every checkpoint that has the tree is gone, and git has cleaned up after them.
    for n in [1, 2] {
        said(&folder.dir, None, &["update-ref", "-d", &format!("refs/cursio/checkpoints/s/{n}")]);
    }
    said(&folder.dir, None, &["prune", "--expire=now"]);
    assert!(!Command::new(crate::disk::git().unwrap()).args(["cat-file", "-e", &end.tree]).current_dir(&folder.dir).status().unwrap().success(), "git still has the tree");

    let second = on_turn_start("s", &folder.dir).unwrap().expect("the start of the next turn");
    assert_eq!(second.tree, end.tree, "the folder is the same, so is its tree");
    said(&folder.dir, None, &["cat-file", "-e", &second.tree]);
}
