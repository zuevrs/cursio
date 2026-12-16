//! The layout file (`state.json`, and one for each other computer) against what a disk, a folder and a name do to a save: a folder that
//! refuses it a thousand times, a path that is a folder, the piece that a crash left, a size limit that cuts the write, the name of a
//! computer that is longer than a file's name can be, a parent that goes while the bytes are written, and what a save costs the window's
//! own thread (the layout is written from it). The ask of each: no panic, the old layout is whole afterwards (bytes compared), no piece
//! of the save is left, the failure is the system's own and has plain words, and the next save that can be made is made. Nothing here
//! touches the real layout of a person (`data_dir` is a folder of the test process's own) and no root, no full disk, nothing mounted is
//! used: the limit belongs to a child process (`kit::run_child`).

use super::*;
use crate::atomic_file::kit;
#[cfg(unix)]
use std::collections::BTreeMap;
#[cfg(unix)]
use std::os::unix::fs::PermissionsExt as _;
use std::path::{Path, PathBuf};
#[cfg(unix)]
use crate::atomic_file::kit::is_root;
use crate::testkit::scratch::names_in;

fn layout(server_id: u64) -> State {
    State { server_id, ..State::default() }
}

/// A layout of about 100 KB (two thousand locked projects): bigger than the limits below, and what a save of a big layout costs.
fn heavy(server_id: u64) -> State {
    State {
        server_id,
        locked: (0..2_000).map(|n| PathBuf::from(format!("/Users/someone/code/project-number-{n:05}"))).collect(),
        ..State::default()
    }
}

fn read_layout(path: &Path) -> State {
    serde_json::from_slice(&std::fs::read(path).unwrap()).expect("the file is a whole layout")
}

/// A folder of the test's own that is opened again (mode 755) before it is taken away, whatever the test ends with.
struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Folder {
        Folder(kit::folder(name))
    }
}

impl std::ops::Deref for Folder {
    type Target = Path;
    fn deref(&self) -> &Path {
        &self.0
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = crate::os_fs::set_mode(&self.0, 0o755);
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[cfg(unix)]
#[test]
fn a_folder_that_refuses_a_thousand_saves_leaves_the_layout_whole_and_the_save_after_it_opens_is_written() {
    if is_root() {
        return;
    }
    let dir = Folder::new("state-refused");
    let path = dir.join("state.json");
    layout(77).save_to(&path).unwrap();
    let old = std::fs::read(&path).unwrap();
    std::fs::set_permissions(&*dir, std::fs::Permissions::from_mode(0o555)).unwrap();

    let started = std::time::Instant::now();
    let mut told: BTreeMap<String, usize> = BTreeMap::new();
    for id in 0..1_000 {
        let error = layout(1_000 + id).save_to(&path).expect_err("the folder refuses the save");
        *told.entry(crate::io_words::why(&error)).or_default() += 1;
    }
    let took = started.elapsed();
    assert_eq!(told, BTreeMap::from([("permission was denied".to_string(), 1_000)]), "every refusal has the same plain words");
    assert!(took < crate::testkit::slack_for(std::time::Duration::from_secs(10)), "a refused save does not hold the window's thread: 1,000 of them took {took:?}");
    assert!(std::fs::read(&path).unwrap() == old, "the old layout is whole");
    assert_eq!(names_in(&dir), ["state.json"], "no piece is left");

    // The change that comes after the folder is opened again is the one that is written: nothing was remembered of the refusals.
    std::fs::set_permissions(&*dir, std::fs::Permissions::from_mode(0o755)).unwrap();
    layout(2_000).save_to(&path).unwrap();
    assert_eq!(read_layout(&path).server_id, 2_000);
    assert_eq!(names_in(&dir), ["state.json"]);
}

#[test]
fn a_layout_path_that_is_a_folder_is_not_replaced_and_the_save_says_so_in_words() {
    let dir = Folder::new("state-is-a-folder");
    let path = dir.join("state.json");
    std::fs::create_dir(&path).unwrap();
    std::fs::write(path.join("theirs.txt"), b"a person's own file\n").unwrap();

    let error = layout(1).save_to(&path).expect_err("a folder is not a layout");
    assert_eq!(crate::io_words::why(&error), "it is a folder, not a file", "{error}");
    assert!(path.is_dir() && std::fs::read(path.join("theirs.txt")).unwrap() == b"a person's own file\n", "the folder and what is in it are as they were");
    let left: Vec<String> = names_in(&dir).into_iter().filter(|name| name.ends_with(".tmp") || name.ends_with(".part")).collect();
    assert!(left.is_empty(), "no piece is left: {left:?}");
    // And it is read as no layout, not as a panic.
    assert_eq!(State::load_from(&path), State::default());
}

#[test]
fn a_piece_that_a_crash_left_is_taken_away_by_the_first_save_of_the_next_run_and_a_live_one_is_not() {
    let dir = Folder::new("state-crash-piece");
    // The folder as the system names it (a link of the temporary folder followed: `/tmp` is one on a Mac). The folder of a file is looked through once
    // for each file and process, and the file is told by the place that the save gives (`atomic_file::clean_after_crashes`): a file that is not there
    // yet gives the path as it was written, and the same file once it is there gives its real place. A test that saved first, put the pieces in
    // and swept at its SECOND save was true only where the temporary folder was reached through a link (the second save was a file of its own, then)
    // and failed under `/private/tmp` (b592). Here the pieces are in the folder before the first save, as the crash of the run before left them,
    // and the path is the real one from that save on, so the test is the same under either.
    let path = crate::os_fs::canonical(&*dir).unwrap().join("state.json");
    // The piece of a process that is gone (a pid that no machine has), the piece of this process, of the process that is always running and
    // not ours to signal (the first on a Unix; `System` on Windows, which the system keeps from being opened and which is there all the same),
    // and a name that is no piece's.
    let always = if cfg!(windows) { 4 } else { 1 };
    let theirs = format!("state.json.{always}-0.tmp");
    let own = format!("state.json.{}-99999.tmp", std::process::id());
    for name in ["state.json.4000000-0.tmp", own.as_str(), theirs.as_str(), "state.json.tmp", "other.json.4000000-0.tmp"] {
        std::fs::write(dir.join(name), vec![b'x'; 4096]).unwrap();
    }
    std::fs::write(dir.join("not-a-piece.txt"), b"theirs\n").unwrap();

    layout(1).save_to(&path).unwrap();
    let mut want = vec!["not-a-piece.txt".to_string(), "other.json.4000000-0.tmp".into(), "state.json".into(), theirs, "state.json.tmp".into(), own];
    // The piece of ANOTHER file's name in the folder is that file's to take away, and is left here: only this file's pieces are swept.
    want.sort();
    assert_eq!(names_in(&dir), want, "the dead process's piece of this file is gone and nothing else is");
    assert_eq!(read_layout(&path).server_id, 1);

    // The folder is looked through once, at the first save of the process: a piece that is left by a process that goes while this one runs waits
    // for the next run, and the save that comes is not slowed by a look at the folder.
    std::fs::write(dir.join("state.json.4000001-0.tmp"), vec![b'x'; 4096]).unwrap();
    layout(2).save_to(&path).unwrap();
    want.push("state.json.4000001-0.tmp".into());
    want.sort();
    assert_eq!(names_in(&dir), want, "the second save of the process does not look through the folder again");
    assert_eq!(read_layout(&path).server_id, 2);
}

#[cfg(unix)]
#[test]
fn a_size_limit_cuts_a_save_and_leaves_the_layout_whole_with_no_piece_and_a_small_one_after_it_is_saved() {
    if let Some(dir) = kit::child_folder() {
        let path = dir.join("state.json");
        heavy(5).save_to(&path).unwrap();
        let old = std::fs::read(&path).unwrap();
        assert!(old.len() > 64 * 1024, "the layout is bigger than the limit: {} bytes", old.len());
        kit::limit_files_to(16 * 1024);

        let error = heavy(6).save_to(&path).expect_err("the limit cuts the save");
        assert_eq!(error.raw_os_error(), Some(libc::EFBIG), "{error}");
        assert_eq!(crate::io_words::why(&error), "file too large");
        assert!(std::fs::read(&path).unwrap() == old, "the old layout is whole");
        assert_eq!(names_in(&dir), ["state.json"], "the piece that was cut is taken away");

        // A layout that fits is saved: the failure is not remembered.
        layout(7).save_to(&path).unwrap();
        assert_eq!(read_layout(&path).server_id, 7);
        assert_eq!(names_in(&dir), ["state.json"]);
        return;
    }
    let dir = Folder::new("state-fsize");
    kit::run_child_to_pass("config::disk_failure_tests::a_size_limit_cuts_a_save_and_leaves_the_layout_whole_with_no_piece_and_a_small_one_after_it_is_saved", &dir);
}

#[test]
fn the_layout_file_of_a_computer_with_a_very_long_name_fits_the_name_that_a_file_can_have_and_is_still_its_own() {
    let dir = Folder::new("state-long-names");
    let mut seen: Vec<PathBuf> = Vec::new();
    for length in [12, 234, 235, 236, 255, 300, 1_024, 5_000] {
        let name = "h".repeat(length);
        let path = state_path_for(Some(&name));
        let file = path.file_name().unwrap().to_str().unwrap().to_string();
        assert!(file.len() <= 255, "{length} letters make a file name of {} bytes", file.len());
        // The name works on this disk, as a file that is made and read.
        std::fs::write(dir.join(&file), b"{}").unwrap_or_else(|error| panic!("{length} letters: {file:?} cannot be made: {error}"));
        assert_eq!(state_path_for(Some(&name)), path, "the same name is the same file");
        assert!(!seen.contains(&path), "two names share a file");
        seen.push(path);
    }
    // Two names that are the same for all that the file's name keeps are told apart by what the name had after it.
    let (a, b) = ("h".repeat(400) + "a", "h".repeat(400) + "b");
    assert_ne!(state_path_for(Some(&a)), state_path_for(Some(&b)));
    // A name that was short enough before is the file that it was (nothing that a person has saved is moved).
    assert!(state_path_for(Some("studio")).file_name().unwrap().to_str().unwrap().starts_with("state-studio-"));
    // A name of letters that are not ASCII is the same, each letter being one underscore and never half of a letter.
    let wide = "é".repeat(600);
    assert!(state_path_for(Some(&wide)).file_name().unwrap().len() <= 255);
}

#[cfg(windows)]
#[test]
fn a_new_layout_that_a_program_holds_when_the_save_gives_up_is_taken_away_once_the_program_lets_go() {
    let dir = Folder::new("state-piece-held");
    let path = dir.join("state.json");
    layout(1).save_to(&path).unwrap();
    let old = std::fs::read(&path).unwrap();
    let mut held = None;
    layout(2)
        .save_to_with(&path, &mut |file, bytes| {
            std::io::Write::write_all(file, bytes)?;
            // A program that looks at what was just made (a virus scanner does) holds the new file: it cannot be put in place.
            held = Some(kit::hold_a_piece(&dir, |name| name.ends_with(".tmp")));
            Ok(())
        })
        .expect_err("a new layout that a program holds took the old one's place");
    assert!(std::fs::read(&path).unwrap() == old, "the old layout is whole");
    let pieces = || names_in(&dir).into_iter().filter(|name| name.ends_with(".tmp")).count();
    assert_eq!(pieces(), 1, "the new file is held, so it is still there");
    drop(held);
    // The next write of this process, of whichever file, asks for it again, and the program has let go.
    let mut later = 0;
    while pieces() > 0 && later < 100 {
        crate::atomic_file::write(&dir.join("other.json"), b"{}\n", crate::atomic_file::Mode::Usual).unwrap();
        later += 1;
        if pieces() > 0 {
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
    }
    assert_eq!(names_in(&dir), ["other.json", "state.json"], "the new file that was held is taken away once the program lets go ({later} writes later)");
    assert!(std::fs::read(&path).unwrap() == old, "and the old layout is still whole");
    // The save that comes after is written.
    layout(3).save_to(&path).unwrap();
    assert_eq!(read_layout(&path).server_id, 3);
}

#[test]
fn a_parent_folder_that_goes_while_the_layout_is_written_is_an_error_and_no_panic_and_nothing_is_made_again() {
    let dir = Folder::new("state-parent-goes");
    let parent = dir.join("kept");
    let path = parent.join("state.json");
    layout(3).save_to(&path).unwrap();
    let gone = parent.clone();
    let error = layout(4)
        .save_to_with(&path, &mut |file, bytes| {
            std::io::Write::write_all(file, bytes)?;
            std::fs::remove_dir_all(&gone)
        })
        .expect_err("the folder is gone before the piece takes its place");
    assert_eq!(error.kind(), std::io::ErrorKind::NotFound, "{error}");
    assert!(!parent.exists(), "the save did not make the folder again behind the person's back");
    // The next save makes the folder and is written whole.
    layout(5).save_to(&path).unwrap();
    assert_eq!(read_layout(&path).server_id, 5);
}

#[test]
fn what_a_save_of_the_layout_costs_the_window_thread_is_told_and_is_not_beyond_reason() {
    let dir = Folder::new("state-cost");
    let path = dir.join("state.json");
    // Mended to the new fact (b1626). The save waits for the disk twice over (the file and then the rename), and it was the window's thread
    // that waited: 0.7 to 0.9 s on a disk that a virus scanner watches, and this test, which bounded the whole write at half a second,
    // was red there. The window's thread now hands its layout over (`layout_writer::hand_over`, with the copy that `save_later` makes) and
    // the thread that writes waits for the disk, so what a save costs the window's thread is the handing over. The bound stays what it
    // was; the write is the other thread's, and the end of the program's, to wait for.
    let time_of = |state: &State| {
        let mut best = std::time::Duration::MAX;
        for round in 0..9 {
            let state = State { server_id: round, ..state.clone() };
            let started = std::time::Instant::now();
            super::layout_writer::hand_over(path.clone(), state.clone());
            drop(state);
            best = best.min(started.elapsed());
        }
        best
    };
    let small = time_of(&layout(1));
    let big = time_of(&heavy(1));
    eprintln!("state save handed over, best of 9 on this disk: {small:?} for a small layout, {big:?} for one of about 100 KB");
    assert!(small < std::time::Duration::from_millis(500), "a small layout took {small:?} to hand over");
    assert!(big < std::time::Duration::from_millis(500), "a big layout took {big:?} to hand over");
    // What was handed over is written, and the newest of it is what the file holds, before the folder goes.
    assert!(super::layout_writer::wait(std::time::Duration::from_secs(60)), "the writes were not done in time");
    assert_eq!(read_layout(&path).server_id, 8, "the file does not hold the newest layout that was handed over");
}
