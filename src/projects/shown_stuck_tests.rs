//! A folder is said to a person (`shown`) without the thread that draws the window waiting for the links of a path on a disk that does not answer.

#[cfg(unix)]
use super::*;
#[cfg(unix)]
use crate::testkit::stuck_disk::{hold_out, until_back};
#[cfg(unix)]
use std::time::{Duration, Instant};

#[cfg(unix)]
#[test]
fn a_path_that_reaches_home_by_a_link_is_said_below_it_and_a_disk_that_does_not_answer_holds_no_row() {
    let outer = crate::testkit::scratch::fresh("shown-links");
    let home = outer.join("home");
    let work = home.join("work");
    std::fs::create_dir_all(&work).unwrap();
    let elsewhere = outer.join("elsewhere");
    std::fs::create_dir_all(&elsewhere).unwrap();
    let (told, unknown) = (elsewhere.join("told"), elsewhere.join("unknown"));
    std::os::unix::fs::symlink(&work, &told).unwrap();
    std::os::unix::fs::symlink(&work, &unknown).unwrap();
    assert_eq!(shown(&told, Some(&home)), "~/work", "the disk answers: the link is followed and the path is said below the home folder");
    // The folder that holds the links stops answering.
    let place = crate::stuck_disk::place_of("shown", &elsewhere);
    let release = hold_out(&place);
    let began = Instant::now();
    assert_eq!(shown(&told, Some(&home)), "~/work", "what the disk told before is what is said");
    assert_eq!(shown(&unknown, Some(&home)), unknown.display().to_string(), "a path that it never answered for is said as it is spelled");
    assert!(began.elapsed() < crate::testkit::slack_for(Duration::from_millis(500)), "the list was held by a disk that does not answer");
    release.send(()).unwrap();
    until_back(&place);
    assert_eq!(shown(&unknown, Some(&home)), "~/work", "and the next time it is asked about again");
}
