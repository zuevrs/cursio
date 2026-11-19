//! The snapshot of a project that has a junction in it that leads outside the project, and one that leads back to a folder above it (Windows). Git for Windows walks into a junction as into a
//! folder, so a snapshot held the files that are behind it, once more at each turn round a link that leads back, and a turn was told to have changed them. A snapshot holds the files of
//! the project and no file that a link leads to, in a repository and in the store that a folder that is none is kept in.

use super::odd_names_tests::{project, tree_of};
use super::*;
use crate::testkit::odd::Odd;
use std::time::{Duration, Instant};

#[test]
fn a_junction_in_the_project_that_leads_outside_or_back_to_its_parent_is_no_part_of_a_snapshot() {
    for repository in [true, false] {
        let odd = Odd::new("checkpoint-junction");
        let Some(dir) = project(&odd, repository) else { return };
        odd.file(&dir, "a.txt", "a\n");
        let Some((_link, outside)) = odd.link_to_outside(&dir) else { return };
        let Some(_up) = odd.link_to_parent(&dir) else { return };
        let began = Instant::now();
        let kept = snapshot(&dir, "s", "1-start");
        let took = began.elapsed();
        let kept = kept.unwrap_or_else(|error| panic!("a project with a junction in it is kept (repository: {repository}): {error:?}"));
        assert_eq!(tree_of(&dir, &kept.commit), ["a.txt"], "only the files of the project are kept, and none that a link leads to (repository: {repository})");
        // b2715: what this bound catches is a walk that does not come back (the files that are kept, just above, are what catch one that goes round a link and does), so it is set far above what two
        // repositories take on a Windows laptop that has other runs to carry (the whole test takes 44 s alone there, and more in a storm), and not at what a quiet Mac keeps.
        assert!(took < crate::testkit::slack_for(Duration::from_secs(120)), "no endless walk: {took:?}");
        assert!(outside.join("outside.txt").is_file(), "what the link leads to is as it was");
        // A turn that changes a file of the project and writes one beyond the link: only the first is the turn's, and an Undo All leaves the second where it is.
        odd.file(&dir, "a.txt", "a, after\n");
        odd.file(&outside, "beyond.txt", "written beyond the link\n");
        let end = snapshot(&dir, "s", "1-end").unwrap();
        let changes: Vec<String> = turn_diff(&dir, &kept.commit, &end.commit).unwrap().iter().map(|change| format!("{} {}", change.kind.letter(), change.path)).collect();
        assert_eq!(changes, ["M a.txt"], "what is written beyond a link is no change of the project (repository: {repository})");
        let report = undo(&dir, &kept, &end, &[]).unwrap();
        assert_eq!(report.restored, ["a.txt"]);
        assert!(report.skipped.is_empty(), "{:?}", report.skipped);
        assert!(outside.join("beyond.txt").is_file(), "an Undo All does not take away what is beyond a link");
    }
}
