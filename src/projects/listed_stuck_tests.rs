//! The list of projects is made without the thread that draws the window waiting for a folder on a disk that does not answer (`listed`, `same_folder_in_time`).

use super::*;
use crate::stuck_disk::{hold_out, until_back};
use std::time::{Duration, Instant};

#[test]
fn a_root_whose_folder_does_not_answer_keeps_what_it_was_and_holds_neither_the_list_nor_the_roots_of_other_folders() {
    let outer = crate::testkit::scratch::fresh("listed-stuck");
    let (near, far) = (outer.join("near"), outer.join("far"));
    let (a, b, c, e) = (near.join("a"), far.join("b"), far.join("c"), near.join("e"));
    for root in [&a, &b, &c, &e] {
        std::fs::create_dir_all(root).unwrap();
    }
    let notes = crate::disk_seen::Notes::default();
    assert_eq!(listed(&notes, &[a.clone(), b.clone()], &[]), [a.clone(), b.clone()], "the disk answers: the roots that are there, in the order they were given");
    assert_eq!(listed(&notes, std::slice::from_ref(&a), &[e.clone(), a.clone(), outer.join("gone")]), [a.clone(), e.clone()], "what was found follows what was worked in, once each, and a folder that is gone is left out");
    // The folder that holds `b` and `c` stops answering: the question that `listed` asks of it is the one that is out.
    let place = crate::stuck_disk::place_of("recent", &far);
    let release = hold_out(&place);
    let began = Instant::now();
    let held = listed(&notes, &[b.clone(), a.clone()], std::slice::from_ref(&c));
    assert_eq!(held, [b.clone(), a.clone()], "what the disk said of `b` before is what is listed, `a` is asked on its own, and `c`, which it never answered for, is not known to be there");
    assert!(began.elapsed() < crate::testkit::slack_for(Duration::from_millis(500)), "the list was held by a disk that does not answer");
    release.send(()).unwrap();
    until_back(&place);
    assert_eq!(listed(&notes, &[b.clone(), a.clone()], std::slice::from_ref(&c)), [b, a, c], "and once the folder has answered it is asked about again");
}

#[cfg(unix)]
#[test]
fn two_spellings_of_one_folder_are_one_folder_and_a_disk_that_does_not_answer_holds_no_press() {
    let outer = crate::testkit::scratch::fresh("same-in-time");
    let (real, links) = (outer.join("real"), outer.join("links"));
    std::fs::create_dir_all(&real).unwrap();
    std::fs::create_dir_all(&links).unwrap();
    let link = links.join("alias");
    std::os::unix::fs::symlink(&real, &link).unwrap();
    assert!(same_folder_in_time(&link, &real), "the disk answers: a link to a folder is that folder");
    assert!(same_folder_in_time(&real, &real));
    assert!(!same_folder_in_time(&links, &real));
    let place = crate::stuck_disk::place_of("same_folder", &links);
    let release = hold_out(&place);
    let began = Instant::now();
    assert!(!same_folder_in_time(&link, &real), "where the disk has not answered two spellings are two folders");
    assert!(same_folder_in_time(&real, &real), "and a folder is its own spelling");
    assert!(began.elapsed() < crate::testkit::slack_for(Duration::from_millis(500)), "the press was held by a disk that does not answer");
    release.send(()).unwrap();
    until_back(&place);
    assert!(same_folder_in_time(&link, &real), "and once it has answered the link is the folder again");
}
