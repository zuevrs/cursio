//! What an undo writes into a file that it puts back, where `core.autocrlf` is `true` (b1903, the Windows laptop): the file comes back as the checkpoint had it, byte for
//! byte. A 46-byte README that the agent had added a line to came back with 49, one CR in front of each of its three line ends, because the blob has LF and git writes a
//! blob out with CR LF where `core.autocrlf` is `true`, whatever the file was before: a file with LF in a work tree (an agent's file, a script's, one that a Mac wrote)
//! is a file that `core.autocrlf` leaves alone, and a file with CR LF is one that it made. They run real git in a folder of their own and are skipped where there is none.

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
    /// A repository whose `core.autocrlf` is `true`, as the git of a Windows machine has it set; none where there is no git.
    fn with_autocrlf(name: &str) -> Option<Folder> {
        crate::disk::git()?;
        let place = crate::testkit::scratch::Scratch::new(name);
        let dir = crate::os_fs::canonical(place.create()).unwrap();
        said(&dir, &["init", "-q"]);
        said(&dir, &["config", "core.autocrlf", "true"]);
        Some(Folder { _place: place, dir })
    }

    fn write(&self, rel: &str, bytes: &[u8]) {
        std::fs::write(self.dir.join(rel), bytes).unwrap();
    }

    fn read(&self, rel: &str) -> Vec<u8> {
        std::fs::read(self.dir.join(rel)).unwrap()
    }
}

#[test]
fn an_undo_writes_back_the_line_ends_that_the_file_had_where_core_autocrlf_is_true() {
    let Some(folder) = Folder::with_autocrlf("line-ends-back") else { return };
    // A file with LF in the work tree, as an agent writes one; and one with CR LF, as a checkout writes it.
    let readme: &[u8] = b"# A stand-in project\nIt has three lines,\nand this is the third.\n";
    let windows: &[u8] = b"one\r\ntwo\r\n";
    folder.write("README.md", readme);
    folder.write("windows.txt", windows);
    said(&folder.dir, &["add", "-A"]);
    said(&folder.dir, &["commit", "-q", "-m", "base"]);

    let start = on_turn_start("s", &folder.dir).unwrap().expect("a checkpoint at the start");
    // The turn adds a line of its own to the first, with the line end that the first has, and writes the second again with the line ends that it has.
    folder.write("README.md", &[readme, b"A line that the agent added in its turn.\n"].concat());
    folder.write("windows.txt", b"three\r\nfour\r\n");
    let end = on_turn_end("s", &folder.dir).unwrap().expect("a checkpoint at the end");

    let report = undo(&folder.dir, &start, &end, &[]).unwrap();
    assert_eq!(report.restored, ["README.md", "windows.txt"], "{:?}", report.skipped);
    let back = folder.read("README.md");
    assert_eq!(back, readme, "the file that had LF has LF, and is {} bytes where it was {}: {:?}", back.len(), readme.len(), String::from_utf8_lossy(&back));
    assert_eq!(folder.read("windows.txt"), windows, "the file that had CR LF has CR LF");
}
