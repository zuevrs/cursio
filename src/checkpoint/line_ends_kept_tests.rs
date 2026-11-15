//! What an undo writes into a file that the agent REWROTE with other line ends, or TOOK AWAY, where `core.autocrlf` is `true` (the rest of G10 of the count of the Windows laptop; the first
//! part is `line_ends_back_tests`). A checkpoint keeps a blob with LF whichever line ends the file had, so it cannot say which it had at the start. The first mend looked at the file that
//! stands there now: a file that the agent had rewritten with LF came back with LF though it had CR LF, and a file that it had deleted has nothing to look at and came back with LF too.
//! What a tracked file had at the start is in the index of the repository: the size that it wrote down when it last saw the file, which is the blob and one CR for each line where the
//! file had CR LF. The undo asks the index first and the file that stands there after it. They run real git in a folder of their own and are skipped where there is none.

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
    /// A repository whose `core.autocrlf` is `true`, as the git of a Windows machine has it set, with `files` added and committed as they are (git keeps LF in the blob of each); none
    /// where there is no git.
    fn committed(name: &str, files: &[(&str, &[u8])]) -> Option<Folder> {
        crate::disk::git()?;
        let place = crate::testkit::scratch::Scratch::new(name);
        let dir = crate::os_fs::canonical(place.create()).unwrap();
        said(&dir, &["init", "-q"]);
        said(&dir, &["config", "core.autocrlf", "true"]);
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

#[test]
fn a_file_with_cr_lf_that_the_agent_rewrote_with_lf_comes_back_with_cr_lf_where_core_autocrlf_is_true() {
    let windows: &[u8] = b"one\r\ntwo\r\n";
    let Some(folder) = Folder::committed("crlf-rewritten", &[("windows.txt", windows)]) else { return };
    let start = on_turn_start("s", &folder.dir).unwrap().expect("a checkpoint at the start");
    // The agent writes the file again with the line ends that it writes: LF.
    folder.write("windows.txt", b"three\nfour\nfive\n");
    let end = on_turn_end("s", &folder.dir).unwrap().expect("a checkpoint at the end");

    let report = undo(&folder.dir, &start, &end, &[]).unwrap();
    assert_eq!(report.restored, ["windows.txt"], "{:?}", report.skipped);
    let back = folder.read("windows.txt");
    assert_eq!(back, windows, "the file had CR LF at the start, so it comes back with CR LF: {:?}", String::from_utf8_lossy(&back));
}

#[test]
fn a_file_with_cr_lf_that_the_agent_deleted_comes_back_with_cr_lf_where_core_autocrlf_is_true() {
    let windows: &[u8] = b"one\r\ntwo\r\n";
    let Some(folder) = Folder::committed("crlf-deleted", &[("windows.txt", windows), ("kept.txt", b"kept\n")]) else { return };
    let start = on_turn_start("s", &folder.dir).unwrap().expect("a checkpoint at the start");
    std::fs::remove_file(folder.dir.join("windows.txt")).unwrap();
    let end = on_turn_end("s", &folder.dir).unwrap().expect("a checkpoint at the end");

    let report = undo(&folder.dir, &start, &end, &[]).unwrap();
    assert_eq!(report.restored, ["windows.txt"], "{:?}", report.skipped);
    let back = folder.read("windows.txt");
    assert_eq!(back, windows, "the file had CR LF at the start, so it comes back with CR LF: {:?}", String::from_utf8_lossy(&back));
    assert_eq!(folder.read("kept.txt"), b"kept\n", "a file that the turn did not touch is not written");
}

#[test]
fn a_file_with_lf_that_the_agent_rewrote_with_cr_lf_comes_back_with_lf_where_core_autocrlf_is_true() {
    let unix: &[u8] = b"one\ntwo\n";
    let Some(folder) = Folder::committed("lf-rewritten", &[("unix.txt", unix)]) else { return };
    let start = on_turn_start("s", &folder.dir).unwrap().expect("a checkpoint at the start");
    folder.write("unix.txt", b"three\r\nfour\r\n");
    let end = on_turn_end("s", &folder.dir).unwrap().expect("a checkpoint at the end");

    let report = undo(&folder.dir, &start, &end, &[]).unwrap();
    assert_eq!(report.restored, ["unix.txt"], "{:?}", report.skipped);
    let back = folder.read("unix.txt");
    assert_eq!(back, unix, "the file had LF at the start, so it comes back with LF: {:?}", String::from_utf8_lossy(&back));
}
