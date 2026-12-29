//! A write that a crash cut off leaves its piece (`NAME.<pid>-<n>.part`) beside the file that it was writing. When the file of a pane is
//! a link into the person's dotfiles, that file is where the link points, in a folder that `prune` did not read, and nothing took the
//! piece away: it stayed for good. `prune` cleans what it can name there: the pieces of its own writer's name, beside the files that
//! the links of the state folder point at, once they are a day old (b57). Every file is in a folder of the test's own.

use super::*;
use crate::atomic_file::kit;
#[cfg(unix)]
use crate::os_fs::symlink;

const DAY: Duration = Duration::from_secs(24 * 3_600);

fn aged(path: &Path, by: Duration) {
    fs::File::options().write(true).open(path).unwrap().set_modified(SystemTime::now() - by).unwrap();
}

fn piece(folder: &Path, name: &str, age: Duration) -> PathBuf {
    let file = folder.join(name);
    fs::write(&file, b"half of a write").unwrap();
    aged(&file, age);
    file
}

#[cfg(unix)]
#[test]
fn the_old_pieces_of_a_write_through_a_link_are_cleaned_where_the_link_points_and_nothing_else_is() {
    let dir = kit::folder("scroll-link-parts");
    let (state, theirs) = (dir.join("state"), dir.join("dotfiles"));
    fs::create_dir_all(folder(&state)).unwrap();
    fs::create_dir_all(&theirs).unwrap();
    // The link of one pane points at a file under another name, and the link of another at a file that is not there yet.
    let real = theirs.join("pane-seven.scroll");
    fs::write(&real, b"kept").unwrap();
    symlink(&real, path(&state, 7)).unwrap();
    symlink(theirs.join("pane-eight.scroll"), path(&state, 8)).unwrap();

    let old = [piece(&theirs, "pane-seven.scroll.4242-3.part", 2 * DAY), piece(&theirs, "pane-eight.scroll.77-120.part", 2 * DAY)];
    let young = piece(&theirs, "pane-seven.scroll.4242-4.part", Duration::from_secs(3_600));
    let not_ours = [
        piece(&theirs, "pane-nine.scroll.4242-3.part", 2 * DAY),
        piece(&theirs, "pane-seven.scroll.part", 2 * DAY),
        piece(&theirs, "pane-seven.scroll.4242-x.part", 2 * DAY),
        piece(&theirs, "pane-seven.scroll.4242.part", 2 * DAY),
        piece(&theirs, "pane-seven.scroll.4242-3.txt", 2 * DAY),
        piece(&theirs, "pane-seven.scroll.4242-3.part.keep", 2 * DAY),
        piece(&theirs, "notes.4242-3.part", 2 * DAY),
    ];

    prune(&state, TOTAL_CAP, MAX_AGE, None);

    for gone in &old {
        assert!(!gone.exists(), "the piece of a write that a crash cut off is still there after two days: {}", gone.display());
    }
    assert!(young.exists(), "a piece of the last hour may be a write that is not over");
    for stays in &not_ours {
        assert!(stays.exists(), "a file that is not a piece of the writer's own for a file of a link was taken: {}", stays.display());
    }
    assert!(real.exists());
    assert_eq!(fs::read_link(path(&state, 7)).unwrap(), real, "the link is as it was");
    assert!(fs::symlink_metadata(path(&state, 8)).is_ok(), "the link that points at nothing is as it was");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_piece_beside_a_file_that_is_not_the_target_of_a_link_of_the_state_folder_is_left_alone() {
    let dir = kit::folder("scroll-link-parts-else");
    let (state, theirs) = (dir.join("state"), dir.join("dotfiles"));
    fs::create_dir_all(folder(&state)).unwrap();
    fs::create_dir_all(&theirs).unwrap();
    // A file of the state folder that is not a link, and a piece beside a file that nothing of the state folder points at.
    fs::write(path(&state, 3), b"mine").unwrap();
    let other = piece(&theirs, "elsewhere.scroll.4242-3.part", 2 * DAY);
    let own = piece(&folder(&state), "3.scroll.4242-3.part", 2 * DAY);
    prune(&state, TOTAL_CAP, MAX_AGE, None);
    assert!(other.exists(), "a file that no link of the state folder names was taken");
    assert!(!own.exists(), "a piece in the state folder itself goes at a minute, as before");
    let _ = fs::remove_dir_all(&dir);
}

#[cfg(unix)]
#[test]
fn the_pieces_beside_the_files_that_links_point_at_go_when_the_setting_that_keeps_the_files_is_switched_off() {
    let dir = kit::folder("scroll-clear-link-parts");
    let (state, theirs) = (dir.join("state"), dir.join("dotfiles"));
    fs::create_dir_all(folder(&state)).unwrap();
    fs::create_dir_all(&theirs).unwrap();
    // The links of two panes as in the test of `prune` (one to a file under another name, one to a file that is not there yet), and a
    // file of the state folder that is not a link.
    let real = theirs.join("pane-seven.scroll");
    fs::write(&real, b"kept").unwrap();
    symlink(&real, path(&state, 7)).unwrap();
    symlink(theirs.join("pane-eight.scroll"), path(&state, 8)).unwrap();
    fs::write(path(&state, 3), b"mine").unwrap();

    // Nothing is written any more, so a piece of the writer's own name goes whatever its age: what a crash an hour ago left holds what a
    // program printed as much as what one of two days ago did. The piece in the state folder itself went at any age before as well.
    let hour = Duration::from_secs(3_600);
    let gone = [
        piece(&theirs, "pane-seven.scroll.4242-3.part", 2 * DAY),
        piece(&theirs, "pane-seven.scroll.4242-4.part", hour),
        piece(&theirs, "pane-eight.scroll.77-120.part", 2 * DAY),
        piece(&folder(&state), "3.scroll.4242-3.part", hour),
    ];
    let not_ours = [
        piece(&theirs, "pane-nine.scroll.4242-3.part", 2 * DAY),
        piece(&theirs, "pane-seven.scroll.part", 2 * DAY),
        piece(&theirs, "pane-seven.scroll.4242-x.part", 2 * DAY),
        piece(&theirs, "pane-seven.scroll.4242.part", 2 * DAY),
        piece(&theirs, "pane-seven.scroll.4242-3.txt", 2 * DAY),
        piece(&theirs, "pane-seven.scroll.4242-3.part.keep", 2 * DAY),
        piece(&theirs, "notes.4242-3.part", 2 * DAY),
    ];

    clear(&state);

    for gone in &gone {
        assert!(!gone.exists(), "a piece of a write that a crash cut off is still there after the setting was switched off: {}", gone.display());
    }
    for stays in &not_ours {
        assert!(stays.exists(), "a file that is not a piece of the writer's own for a file of a link was taken: {}", stays.display());
    }
    // The files of the state folder are gone, the links too; what a link points at is the person's own file, and stays as it was.
    for pane in [3, 7, 8] {
        assert!(fs::symlink_metadata(path(&state, pane)).is_err(), "the file of pane {pane} is still in the state folder");
    }
    assert_eq!(fs::read(&real).unwrap(), b"kept");
    let _ = fs::remove_dir_all(&dir);
}
