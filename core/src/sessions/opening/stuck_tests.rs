//! A session that is picked in a Thread that is up is asked where it opens without the thread that draws the window waiting for a folder on a disk that does not answer (`Past::opening_from`).

use super::*;
use crate::sessions::Product;
#[cfg(unix)]
use crate::stuck_disk::{hold_out, place_of, until_back};
use std::path::PathBuf;
use std::time::SystemTime;
#[cfg(unix)]
use std::time::{Duration, Instant};

fn past(product: Product, cwd: &Path) -> Past {
    Past { product, id: "s1".into(), title: "A session".into(), cwd: PathBuf::from(cwd), at: SystemTime::UNIX_EPOCH, file: None, archived: false, named: false }
}

#[cfg(unix)]
#[test]
fn a_pick_in_a_folder_that_does_not_answer_is_not_waited_for_and_has_the_tab() {
    let outer = crate::testkit::scratch::fresh("opening-stuck");
    let (real, links) = (outer.join("real"), outer.join("links"));
    std::fs::create_dir_all(&real).unwrap();
    std::fs::create_dir_all(&links).unwrap();
    let link = links.join("alias");
    crate::os_fs::symlink(&real, &link).unwrap();
    let session = past(Product::Omp, &real);
    assert_eq!(session.opening_from(Some(&link)), Opening::Here, "the disk answers: the Thread's folder reached by a link is the session's folder");
    // The folder that holds the link stops answering: the question about the two spellings is the one that is out.
    let place = place_of("same_folder", &links);
    let release = hold_out(&place);
    let began = Instant::now();
    assert_eq!(session.opening_from(Some(&link)), Opening::NewTab, "where the disk has not answered the two are two folders, and the session has its tab");
    assert!(began.elapsed() < crate::testkit::slack_for(Duration::from_millis(500)), "the press was held by a disk that does not answer");
    release.send(()).unwrap();
    until_back(&place);
    assert_eq!(session.opening_from(Some(&link)), Opening::Here, "and once it has answered the Thread is asked, as it was");
}
