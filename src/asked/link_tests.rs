//! The file that an answer of an agent is kept in, when the person keeps their dotfiles in a repository and the file is a link into it:
//! it is a link after the answer is kept again, and the file that it points at has the answer.

#[cfg(unix)]
use super::*;
#[cfg(unix)]
use crate::atomic_file::kit;

#[cfg(unix)]
fn kept(when: u64) -> Cache {
    Cache { agent: "Cursor Agent".into(), root: "/work/app".into(), machine: None, when, sessions: Vec::new() }
}

#[cfg(unix)]
#[test]
fn a_link_at_the_kept_answer_stays_a_link_and_the_file_it_points_at_has_the_new_answer() {
    let dir = kit::folder("asked-links");
    let file = cache_file(&dir, None, "Cursor Agent", Path::new("/work/app"));
    let mut times = 0;
    kit::links_stay_links(&file, b"{}", || {
        times += 1;
        let _ = save(&dir, &kept(1_000 + times));
    });
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(unix)]
#[test]
fn an_answer_that_was_kept_through_a_link_is_read_back_from_where_the_link_points() {
    let dir = kit::folder("asked-links-read");
    let file = cache_file(&dir, None, "Cursor Agent", Path::new("/work/app"));
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    let theirs = dir.join("dotfiles").join("answer.json");
    std::fs::create_dir_all(theirs.parent().unwrap()).unwrap();
    crate::os_fs::symlink(&theirs, &file).unwrap();
    save(&dir, &kept(77)).unwrap();
    assert_eq!(load(&dir, None, "Cursor Agent", Path::new("/work/app")).map(|cache| cache.when), Some(77));
    assert_eq!(std::fs::read_link(&file).unwrap(), theirs);
    let _ = std::fs::remove_dir_all(&dir);
}
