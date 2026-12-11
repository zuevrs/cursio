//! A list says whether it was cut from the one read of the files (`earlier_listed_counted`, `earlier_everywhere_counted`): the Sessions card used to read them a second time for one row more to find out.

use super::everywhere::earlier_everywhere_counted;
use super::project_bound_tests::{claude_file, folder, homes_in};
use super::*;

fn ids(rows: &[Past]) -> Vec<String> {
    rows.iter().map(|past| past.id.clone()).collect()
}

#[test]
fn a_project_list_says_it_was_cut_only_when_the_project_has_more_sessions_than_it_was_asked_for() {
    let dir = folder("counted-project");
    let (now, root) = (SystemTime::now(), dir.join("app"));
    let homes = homes_in(&dir);
    for n in 0..6u64 {
        claude_file(&homes.claude, &root, &format!("c{n}"), &format!("asked c{n}"), 100 + n, now);
    }
    let (rows, cut) = earlier_listed_counted(&root, &homes, 4, now);
    assert_eq!((rows.len(), cut), (4, true), "six sessions and four places");
    let (rows, cut) = earlier_listed_counted(&root, &homes, 5, now);
    assert_eq!((rows.len(), cut), (5, true), "one more than the places is a cut");
    let (rows, cut) = earlier_listed_counted(&root, &homes, 6, now);
    assert_eq!((rows.len(), cut), (6, false), "as many places as sessions is no cut");
    let (rows, cut) = earlier_listed_counted(&root, &homes, 7, now);
    assert_eq!((rows.len(), cut), (6, false), "and more places than sessions is none");
    assert_eq!(ids(&earlier_listed_counted(&root, &homes, 4, now).0), ids(&earlier_listed(&root, &homes, 4, now)), "the rows are the rows of a list of that length");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_list_of_every_folder_says_it_was_cut_from_one_read() {
    let dir = folder("counted-everywhere");
    let (now, root) = (SystemTime::now(), dir.join("app"));
    let homes = homes_in(&dir);
    for n in 0..6u64 {
        claude_file(&homes.claude, &root, &format!("c{n}"), &format!("asked c{n}"), 100 + n, now);
    }
    let (rows, cut) = earlier_everywhere_counted(&homes, 4, now);
    assert_eq!((rows.len(), cut), (4, true), "six sessions and four places");
    let (rows, cut) = earlier_everywhere_counted(&homes, 6, now);
    assert_eq!((rows.len(), cut), (6, false), "as many places as sessions is no cut");
    let (rows, cut) = earlier_everywhere_counted(&homes, 9, now);
    assert_eq!((rows.len(), cut), (6, false));
    assert_eq!(ids(&earlier_everywhere_counted(&homes, 4, now).0), ids(&earlier_everywhere(&homes, 4, now)), "the rows are the rows of a list of that length");
    let _ = std::fs::remove_dir_all(&dir);
}
