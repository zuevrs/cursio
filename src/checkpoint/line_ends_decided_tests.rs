//! What an undo writes into a file that the agent REWROTE with other line ends, or TOOK AWAY, where the line ends of a work tree are decided by more than `core.autocrlf` being `true` with
//! nothing else to say (`line_ends_back_tests` and `line_ends_kept_tests` are that): the lines of `.gitattributes` (`* text=auto` is the common one) and `core.autocrlf` being `input`.
//! A checkpoint keeps a blob with LF whichever line ends the file had, and the index keeps the size that the file had when git last looked at it, which says whether it had CR LF. Git's own way
//! of writing a path out (`cat-file --filters`) is the way of a checkout: where `text=auto` meets `core.autocrlf = true` it writes every file with CR LF, a script that a Mac wrote included, and
//! where `core.autocrlf` is `input` it writes LF, the file of an editor of Windows included. An undo that went by it gave a file back with the line ends that git would have made and not with
//! those that it had, which is a file whose every line changed. They run real git in a folder of their own and are skipped where there is none.

use super::*;

/// A repository in a folder of its own, taken away when the test is done (with `_place`).
struct Folder {
    _place: crate::testkit::scratch::Scratch,
    dir: PathBuf,
}

/// What git said on its output, without the last line break; the test fails with what git said where it did not do what it was asked.
fn said(dir: &Path, args: &[&str]) -> String {
    let mut command = Command::new(crate::disk::git().expect("git"));
    command
        .args(["-c", "user.name=Test", "-c", "user.email=test@example.invalid", "-c", "commit.gpgsign=false", "-c", "init.defaultBranch=main"])
        .args(args)
        .current_dir(dir)
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE")
        .env_remove("GIT_INDEX_FILE");
    let output = crate::testkit::git::hermetic(&mut command).output().expect("git ran");
    assert!(output.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&output.stderr));
    String::from_utf8_lossy(&output.stdout).trim_end().to_string()
}

impl Folder {
    /// A repository with these settings (`git config KEY VALUE`) and `files` added and committed as they are; none where there is no git.
    fn committed(name: &str, config: &[(&str, &str)], files: &[(&str, &[u8])]) -> Option<Folder> {
        crate::disk::git()?;
        let place = crate::testkit::scratch::Scratch::new(name);
        let dir = crate::os_fs::canonical(place.create()).unwrap();
        said(&dir, &["init", "-q"]);
        for (key, value) in config {
            said(&dir, &["config", key, value]);
        }
        let folder = Folder { _place: place, dir };
        for (rel, bytes) in files {
            folder.write(rel, bytes);
        }
        said(&folder.dir, &["add", "-A"]);
        said(&folder.dir, &["commit", "-q", "-m", "base"]);
        Some(folder)
    }

    fn write(&self, rel: &str, bytes: &[u8]) {
        std::fs::write(self.dir.join(rel), bytes).unwrap();
    }

    fn read(&self, rel: &str) -> Vec<u8> {
        std::fs::read(self.dir.join(rel)).unwrap()
    }
}

/// `bytes` as a message of a failed assertion reads them: with the line ends in sight.
fn shown(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).replace('\r', "\\r").replace('\n', "\\n")
}

#[test]
fn a_file_with_cr_lf_that_the_agent_rewrote_or_deleted_comes_back_with_cr_lf_where_core_autocrlf_is_input() {
    // `input` makes git keep LF in the blob and write the work tree as it is: a Windows editor's file keeps its CR LF, and a checkout never adds one.
    let windows: &[u8] = b"one\r\ntwo\r\n";
    let files: [(&str, &[u8]); 3] = [("rewritten.txt", windows), ("deleted.txt", windows), ("kept.txt", b"kept\r\n")];
    let Some(folder) = Folder::committed("line-ends-input", &[("core.autocrlf", "input")], &files) else { return };
    let start = on_turn_start("s", &folder.dir).unwrap().expect("a checkpoint at the start");
    folder.write("rewritten.txt", b"three\nfour\n");
    std::fs::remove_file(folder.dir.join("deleted.txt")).unwrap();
    let end = on_turn_end("s", &folder.dir).unwrap().expect("a checkpoint at the end");

    let report = undo(&folder.dir, &start, &end, &[]).unwrap();
    assert_eq!(report.restored, ["deleted.txt", "rewritten.txt"], "{:?}", report.skipped);
    for name in ["rewritten.txt", "deleted.txt"] {
        let back = folder.read(name);
        assert_eq!(back, windows, "{name} had CR LF at the start and comes back so: {}", shown(&back));
    }
    assert_eq!(folder.read("kept.txt"), b"kept\r\n", "a file that the turn did not touch is not written");
}

#[test]
fn a_file_comes_back_with_the_line_ends_it_had_where_gitattributes_say_text_auto_and_core_autocrlf_is_true() {
    // `* text=auto` with `core.autocrlf = true` is what a checkout writes with CR LF, a file that has only LF in its work tree (a script that a Mac wrote, a file of an agent's) included. The
    // file that has LF is not written longer than it was, and the file that has CR LF has it still.
    let (unix, windows): (&[u8], &[u8]) = (b"#!/bin/sh\necho one\n", b"one\r\ntwo\r\n");
    let files: [(&str, &[u8]); 4] = [(".gitattributes", b"* text=auto\n"), ("rewritten.sh", unix), ("deleted.sh", unix), ("windows.txt", windows)];
    let Some(folder) = Folder::committed("line-ends-text-auto", &[("core.autocrlf", "true")], &files) else { return };
    let start = on_turn_start("s", &folder.dir).unwrap().expect("a checkpoint at the start");
    folder.write("rewritten.sh", b"#!/bin/sh\necho two\n");
    std::fs::remove_file(folder.dir.join("deleted.sh")).unwrap();
    folder.write("windows.txt", b"three\nfour\n");
    let end = on_turn_end("s", &folder.dir).unwrap().expect("a checkpoint at the end");

    let report = undo(&folder.dir, &start, &end, &[]).unwrap();
    assert_eq!(report.restored, ["deleted.sh", "rewritten.sh", "windows.txt"], "{:?}", report.skipped);
    let back = folder.read("windows.txt");
    assert_eq!(back, windows, "the file that had CR LF at the start comes back with it: {}", shown(&back));
    for name in ["rewritten.sh", "deleted.sh"] {
        let back = folder.read(name);
        assert_eq!(back, unix, "{name} had LF at the start, so it comes back with LF, {} bytes where it was {}: {}", back.len(), unix.len(), shown(&back));
    }
}
