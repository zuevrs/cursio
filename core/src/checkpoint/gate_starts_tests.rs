//! What a turn's checkpoint asks git (`pack_thread_first_words`, b1603): what the agent asks of the window for its first tool waits for the start's checkpoint (the prompt itself goes at once, b2160), and each question of git
//! is a program that is started (15 to 45 ms where a Mac has one that watches it). The gate asked for the refs of the scope twice, once for the number of
//! the turn and once, after the tree was written, for the number of the ref, and it asked for HEAD after the tree, though neither waits for the other.
//! Now one `for-each-ref` serves both numbers and is asked while the folder is read, and so is HEAD. These tests count what git was asked (`starts`), and set
//! what the gate makes against what the two old questions (`next_number`, `list_in`, which still stand behind a retry) say for a scope that has two thousand
//! refs, some of which are not ours. They run real git in a folder of their own and are skipped where there is none.

use super::*;
use crate::testkit::scratch::Scratch;

/// A repository in a folder of its own, taken away when the test is done (with `_place`).
struct Folder {
    _place: Scratch,
    dir: PathBuf,
}

/// What git said on its output, without the last line break; the test fails with what git said where it did not do what it was asked. `input` is what
/// it is given to read.
fn said_with(dir: &Path, args: &[&str], input: &[u8]) -> String {
    let mut command = Command::new(crate::disk::git().expect("git"));
    command
        .args(["-c", "user.name=Test", "-c", "user.email=test@example.invalid", "-c", "commit.gpgsign=false", "-c", "init.defaultBranch=main"])
        .args(args)
        .current_dir(dir)
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE")
        .env_remove("GIT_INDEX_FILE")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = crate::testkit::git::hermetic(&mut command).spawn().expect("git started");
    let mut stdin = child.stdin.take().expect("a pipe");
    let feed = input.to_vec();
    let writing = std::thread::spawn(move || {
        let _ = stdin.write_all(&feed);
    });
    let output = child.wait_with_output().expect("git ran");
    let _ = writing.join();
    assert!(output.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&output.stderr));
    String::from_utf8_lossy(&output.stdout).trim_end().to_string()
}

fn said(dir: &Path, args: &[&str]) -> String {
    said_with(dir, args, b"")
}

impl Folder {
    /// A repository with a few committed files; none where there is no git.
    fn repo(name: &str) -> Option<Folder> {
        crate::disk::git()?;
        let place = Scratch::new(name);
        let dir = crate::os_fs::canonical(place.create()).unwrap();
        said(&dir, &["init", "-q"]);
        said(&dir, &["config", "core.autocrlf", "false"]);
        std::fs::create_dir_all(dir.join("src")).unwrap();
        for (path, text) in [("a.txt", "one\n"), ("b.txt", "two\n"), ("src/c.rs", "fn c() {}\n")] {
            std::fs::write(dir.join(path), text).unwrap();
        }
        said(&dir, &["add", "-A"]);
        said(&dir, &["commit", "-q", "-m", "first"]);
        Some(Folder { _place: place, dir })
    }

    /// Refs made by one `git fast-import`, a commit for each (`ref`, the words of its message): a few thousand of them are no burst of programs.
    fn refs(&self, made: &[(String, String)]) {
        let mut stream = String::new();
        for (at, (name, message)) in made.iter().enumerate() {
            let message = format!("{message}\n");
            stream.push_str(&format!("commit {name}\ncommitter Cursio <checkpoints@cursio.invalid> {} +0000\ndata {}\n{message}\n", 1_700_000_000 + at, message.len()));
        }
        said_with(&self.dir, &["fast-import", "--quiet"], stream.as_bytes());
    }

    /// A scope that has `turns` turns, each with a start and an end, numbered from 1 as the gate numbers them.
    fn crowd(&self, scope: &str, turns: u32) {
        let mut made = Vec::new();
        for turn in 1..=turns {
            for (n, kind) in [(2 * turn - 1, "start"), (2 * turn, "end")] {
                made.push((format!("{NAMESPACE}{scope}/{n}"), format!("cursio checkpoint {scope} {turn}-{kind}")));
            }
        }
        self.refs(&made);
    }

    /// How many refs there are under `refs/cursio`.
    fn count_refs(&self) -> usize {
        said(&self.dir, &["for-each-ref", "--format=%(refname)", "refs/cursio"]).lines().count()
    }
}

fn count(asked: &[String], word: &str) -> usize {
    asked.iter().filter(|asked| asked.as_str() == word).count()
}

#[test]
fn the_start_and_the_end_of_a_turn_ask_for_the_refs_once_and_number_as_the_old_questions_say_in_a_scope_of_two_thousand_refs() {
    let Some(folder) = Folder::repo("gate-starts") else {
        println!("SKIPPED: git is not here");
        return;
    };
    folder.crowd("pane-7", 1000);
    // What a person's own git may hold in the scope too: a commit of their own at a high number (the list has no word of it, and the number must pass it),
    // a ref whose last piece is no number, and a scope whose name begins with this one's (it is another scope and its numbers are none of this one's).
    folder.refs(&[
        (format!("{NAMESPACE}pane-7/9000"), "hand made".to_string()),
        (format!("{NAMESPACE}pane-7/odd"), "cursio checkpoint pane-7 odd".to_string()),
        (format!("{NAMESPACE}pane-70/99999"), "cursio checkpoint pane-70 1-start".to_string()),
    ]);
    assert_eq!(folder.count_refs(), 2003);
    let limits = Limits::default();
    let repo = Repo::open(&folder.dir, &limits).unwrap();
    // The two questions that the gate used to ask, as they stand behind a retry.
    let old_number = next_number(&repo, "pane-7").unwrap();
    let old_turn = list_in(&repo, "pane-7").unwrap().iter().filter_map(|one| one.turn).max().unwrap_or(0) + 1;
    assert_eq!((old_number, old_turn), (9001, 1001), "the scope is what it was made to be: 1000 turns, a hand-made ref at 9000, and no bleed from pane-70");
    let tree_before = write_tree(&repo).unwrap().id;
    starts::take(&folder.dir);

    let start = on_turn_start_with("pane-7", &folder.dir, &limits).unwrap().expect("a checkpoint at the start");
    let asked = starts::take(&folder.dir);
    assert_eq!((start.n, start.turn, start.kind), (old_number, Some(old_turn), Kind::Start), "numbered as the old questions said: {start:?}");
    assert_eq!(start.label, "1001-start");
    assert_eq!(start.tree, tree_before, "the tree of the folder as it stands");
    assert_eq!(said(&folder.dir, &["rev-parse", &format!("{}^", start.commit)]), said(&folder.dir, &["rev-parse", "HEAD"]), "HEAD is its parent");
    assert_eq!(said(&folder.dir, &["rev-parse", &format!("{NAMESPACE}pane-7/9001")]), start.commit, "and the ref is the one it said");
    assert_eq!(count(&asked, "for-each-ref"), 1, "one question of the refs serves both numbers: {asked:?}");
    // Moved from 2 and 8 on purpose (G09): HEAD comes with the folder's top, so the one `rev-parse` is the open.
    assert_eq!(count(&asked, "rev-parse"), 1, "the folder's top, with HEAD in the same question (open): {asked:?}");
    assert_eq!(asked.len(), 7, "open, the refs, ls-files, add, write-tree, commit-tree, update-ref (it was nine): {asked:?}");
    assert_eq!(folder.count_refs(), 2004, "one ref more and nothing else touched");

    // The end of a turn, in a scope of its own (a scope of a thousand turns is pruned as its turn ends, which is another gate's work and is not counted here).
    folder.crowd("pane-8", 3);
    let (old_number, old_turn) = (next_number(&repo, "pane-8").unwrap(), list_in(&repo, "pane-8").unwrap().iter().filter_map(|one| one.turn).max().unwrap_or(0) + 1);
    assert_eq!((old_number, old_turn), (7, 4));
    let opened = on_turn_start_with("pane-8", &folder.dir, &limits).unwrap().expect("a start");
    assert_eq!((opened.n, opened.turn), (7, Some(4)));
    // The agent changes a file.
    std::fs::write(folder.dir.join("a.txt"), "one, and what the agent wrote\n").unwrap();
    let tree_after = write_tree(&repo).unwrap().id;
    assert_ne!(tree_after, tree_before);
    starts::take(&folder.dir);
    let end = on_turn_end_with("pane-8", &folder.dir, &limits).unwrap().expect("a checkpoint at the end");
    let asked = starts::take(&folder.dir);
    assert_eq!((end.n, end.turn, end.kind), (8, Some(4), Kind::End), "{end:?}");
    assert_eq!(end.tree, tree_after);
    assert_eq!(said(&folder.dir, &["rev-parse", &format!("{}^", end.commit)]), said(&folder.dir, &["rev-parse", "HEAD"]));
    assert_eq!(count(&asked, "for-each-ref"), 1, "{asked:?}");
    // Moved from 8 on purpose (G09): the end no longer asks for HEAD apart.
    assert_eq!(asked.len(), 7, "{asked:?}");
    // Nothing of the person's moved: their branch, their index and their file.
    assert_eq!(said(&folder.dir, &["status", "--porcelain"]), " M a.txt");
    assert_eq!(said(&folder.dir, &["rev-list", "--count", "HEAD"]), "1");
}

#[test]
fn a_number_that_was_taken_while_the_tree_was_written_is_not_taken_twice() {
    let Some(folder) = Folder::repo("gate-retry") else {
        println!("SKIPPED: git is not here");
        return;
    };
    folder.crowd("pane-3", 5);
    let repo = Repo::open(&folder.dir, &Limits::default()).unwrap();
    let tree = write_tree(&repo).unwrap();
    // The list said 11. Another maker took 11 and 12 before this one made its commit: update-ref does not overwrite, and the number is asked again.
    folder.refs(&[
        (format!("{NAMESPACE}pane-3/11"), "cursio checkpoint pane-3 manual".to_string()),
        (format!("{NAMESPACE}pane-3/12"), "cursio checkpoint pane-3 manual".to_string()),
    ]);
    let made = commit(&repo, "pane-3", "6-start", &tree, repo.head(), Some(11)).unwrap();
    assert_eq!(made.n, 13, "{made:?}");
    // A number that is free is taken as it was said: the caller has asked the refs a moment ago.
    let made = commit(&repo, "pane-3", "6-end", &tree, repo.head(), Some(20)).unwrap();
    assert_eq!(made.n, 20, "{made:?}");
    // And with none said, the refs are asked: the way a manual snapshot has always numbered.
    let made = commit(&repo, "pane-3", "manual", &tree, repo.head(), None).unwrap();
    assert_eq!(made.n, 21, "{made:?}");
}

#[test]
fn the_number_after_the_refs_is_read_out_of_the_list_as_the_old_question_read_it() {
    let record = |name: &str, label: &str| format!("{NAMESPACE}{name}\u{1f}aaaa\u{1f}bbbb\u{1f}100\u{1f}{label}\n\u{1e}\n");
    assert_eq!(next_after(""), 1, "no ref: the first");
    let some = [record("s/3", "cursio checkpoint s 1-start"), record("s/17", "hand made\n\nwith a second line"), record("s/x", "cursio checkpoint s odd"), record("s/9", "cursio checkpoint s 5-end")].concat();
    assert_eq!(next_after(&some), 18, "the highest number of any ref, one that is none of ours too, and one that is no number does not count");
    assert_eq!(parse_list(&some).len(), 2, "the list has the two that are ours and numbered: 3 and 9");
    let one = record("s/4", "cursio checkpoint s 2-start").trim_end().to_string();
    assert_eq!(next_after(&one), 5, "an answer that git trimmed, as `text` does");
}

#[test]
fn a_folder_with_no_git_has_no_head_to_ask_for_and_a_manual_snapshot_still_asks_for_the_refs_once() {
    if crate::disk::git().is_none() {
        println!("SKIPPED: git is not here");
        return;
    }
    let plain = Scratch::new("gate-shadow-plain");
    let top = crate::os_fs::canonical(plain.create()).unwrap();
    std::fs::write(top.join("note.txt"), "not in git\n").unwrap();
    let shadows = Scratch::new("gate-shadows");
    let limits = Limits::default();
    // The open that finds no repository and makes the store is the first call, as it was.
    let repo = Repo::open_or_shadow_in(&top, &crate::os_fs::canonical(shadows.create()).unwrap(), &limits).unwrap();
    assert!(repo.shadow);
    starts::take(&top);
    let made = snapshot_in(&repo, "s", "manual").unwrap();
    let asked = starts::take(&top);
    assert_eq!(made.n, 1);
    assert_eq!(count(&asked, "rev-parse"), 0, "a store has no HEAD to ask for: {asked:?}");
    assert_eq!(count(&asked, "for-each-ref"), 1, "{asked:?}");
    let again = snapshot_in(&repo, "s", "manual").unwrap();
    assert_eq!(again.n, 2);
}
