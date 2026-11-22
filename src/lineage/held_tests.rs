//! `Lineage::load` of a file that another program has open: a scan or a backup tool reads it for a moment, and Windows tells a reader that comes in that moment that the file is in use
//! (`ERROR_SHARING_VIOLATION`, and `ERROR_LOCK_VIOLATION` for a part of it that is locked). That is no damage: the file is whole, and the next look finds it free.

use super::*;
use crate::testkit::scratch;
use std::path::PathBuf;
use std::time::Duration;

const NOW: u64 = 1_800_000_000;

fn lead() -> Lead {
    Lead { pane: 1, agent: Some("claude".into()), session: Some("mgr-1".into()), folder: Some("/work/app".into()) }
}

fn who(name: &str) -> Who<'_> {
    Who { name, agent: Some("Claude Code"), session: Some("11111111-aaaa"), folder: Some("/work/app/wt"), thread: false }
}

fn names_in(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir).unwrap().flatten().map(|entry| entry.file_name().to_string_lossy().into_owned()).collect();
    names.sort();
    names
}

/// A file with two helpers in it, as a server that ran before left it.
fn written(dir: &Path) -> PathBuf {
    let path = dir.join(FILE);
    let mut lineage = Lineage::default();
    lineage.start(NOW);
    lineage.begin(5, lead(), who("older"), NOW);
    lineage.begin(6, lead(), who("oldest"), NOW);
    lineage.save(&path).expect("the file is written");
    path
}

/// A program that has the file open and shares with others what `share` says (`FILE_SHARE_*`): none, and a reader that comes is told that the file is in use.
#[cfg(windows)]
fn held(path: &Path, share: u32) -> std::fs::File {
    use std::os::windows::fs::OpenOptionsExt as _;
    std::fs::OpenOptions::new().read(true).share_mode(share).open(path).expect("the test holds the file")
}

/// The file is held for a moment, as a scan holds it, and let go of before the wait that a read is given is over: it is read, whole, and nothing is set aside.
#[cfg(windows)]
#[test]
fn a_file_that_another_program_holds_open_for_a_moment_is_read_when_it_lets_go_and_is_not_taken_for_damaged() {
    let dir = scratch::fresh("lineage-held-moment");
    let path = written(&dir);
    let holder = held(&path, 0);
    let letting_go = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(200));
        drop(holder);
    });

    let (lineage, read) = Lineage::load(&path, NOW + 10);
    letting_go.join().unwrap();

    assert_eq!(read, Read::Whole, "a file that is in use for a moment is read once it is free");
    let mut names: Vec<&str> = lineage.kin().iter().map(|kin| kin.name.as_str()).collect();
    names.sort_unstable();
    assert_eq!(names, ["older", "oldest"], "what the file had is the memory of this server");
    assert_eq!(names_in(&dir), [FILE], "nothing was set aside: the file was no damaged one");
}
