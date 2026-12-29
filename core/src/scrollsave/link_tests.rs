//! `write_atomic_file`, which keeps the files of the server's state (a pane's scrollback, the list of panes, the plugin host's files, a
//! transcript): when the person keeps their dotfiles in a repository and a file is a link into it, it is a link after it is written
//! again, and the file that it points at has the bytes.

#[cfg(unix)]
use super::*;
#[cfg(unix)]
use crate::atomic_file::kit;

#[cfg(unix)]
#[test]
fn a_link_at_a_file_of_the_servers_state_stays_a_link_and_the_file_it_points_at_has_the_bytes() {
    let dir = kit::folder("scroll-links");
    let file = dir.join("panes").join("7.scroll");
    kit::links_stay_links(&file, b"older", || {
        let _ = write_atomic_file(&file, b"what is written now", 0o600);
    });
    let _ = fs::remove_dir_all(&dir);
}

#[cfg(unix)]
#[test]
fn the_list_of_panes_and_a_pane_s_scrollback_are_written_through_a_link_and_read_back() {
    let dir = kit::folder("scroll-links-read");
    let theirs = dir.join("dotfiles").join("7.scroll");
    fs::create_dir_all(theirs.parent().unwrap()).unwrap();
    fs::create_dir_all(dir.join("panes")).unwrap();
    crate::os_fs::symlink(&theirs, path(&dir, 7)).unwrap();
    let saved = Saved { cols: 80, rows: 24, saved_at: 1_700_000_000, lines: 1, text: b"hello\r\n".to_vec() };
    write(&dir, 7, &saved).unwrap();
    assert_eq!(fs::read_link(path(&dir, 7)).unwrap(), theirs, "the link was replaced by a file");
    assert_eq!(read(&dir, 7).map(|got| got.text), Some(b"hello\r\n".to_vec()));
    let _ = fs::remove_dir_all(&dir);
}
