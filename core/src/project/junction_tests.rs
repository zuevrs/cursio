//! The files that an agent is told a project has (`files_of`) where a junction in the project leads out of it, or back to a folder above it (Windows). Git for Windows lists what is behind a
//! junction as it lists a folder, so the list held the files of another folder, and the same ones again and again round a link that leads back; `read` refuses each of them as outside the
//! project, so what the agent was told was files that it cannot open. The list holds the files of the project and none that a link leads to.

use super::odd_names_tests::{unreadable, with_links};
use super::*;
use crate::testkit::odd::Odd;
use std::time::{Duration, Instant};

#[test]
fn a_junction_that_leads_out_of_the_project_or_back_to_its_parent_is_no_folder_of_the_project_in_what_an_agent_is_listed() {
    let odd = Odd::new("project-junctions");
    let Some((project, outside)) = with_links(&odd, true) else { return };
    let began = Instant::now();
    let files = files_of(&project);
    let took = began.elapsed();
    assert_eq!(files, ["a.txt", "src/lib.rs"], "the files of the project, and none that a link leads to or round to (read refuses them: {:?})", unreadable(&project, &files).first());
    assert!(unreadable(&project, &files).is_empty(), "{:?}", unreadable(&project, &files));
    assert!(took < crate::testkit::slack_for(Duration::from_secs(30)), "no endless walk: {took:?}");
    assert!(outside.join("outside.txt").is_file(), "what the link leads to is as it was");
}
