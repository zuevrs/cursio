//! The first rows of a project's list, read from the newest files only (`earlier_listed_first`): the Sessions card shows them while the rest is read.

use super::project_bound_tests::{claude_file, folder, homes_in, omp_file};
use super::*;

fn ids(rows: &[Past]) -> Vec<String> {
    rows.iter().map(|past| past.id.clone()).collect()
}

#[test]
fn the_first_rows_are_the_rows_that_the_whole_list_begins_with() {
    let dir = folder("first-rows");
    let (now, root) = (SystemTime::now(), dir.join("app"));
    let homes = homes_in(&dir);
    for n in 0..120u64 {
        claude_file(&homes.claude, &root, &format!("c{n:03}"), &format!("asked {n}"), 100 + n, now);
    }
    let first = earlier_listed_first(&root, &homes, 25, now);
    assert_eq!(first.len(), 25);
    assert_eq!(ids(&first), ids(&earlier_listed(&root, &homes, 25, now)), "the same rows in the same order");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn only_the_newest_files_of_each_agent_are_opened_for_the_first_rows() {
    let dir = folder("first-rows-bound");
    let (now, root) = (SystemTime::now(), dir.join("app"));
    let homes = homes_in(&dir);
    for n in 0..120u64 {
        claude_file(&homes.claude, &root, &format!("c{n:03}"), &format!("asked {n}"), 100 + n, now);
    }
    for n in 0..120u64 {
        omp_file(&homes.omp, &root, &format!("o{n:03}"), &format!("omp asked {n}"), 100 + n, now);
    }
    // Asked for more rows than the newest files can give, the first read gives what they have: `FIRST_FILES` of each agent, and not the 240 sessions of the project.
    let first = earlier_listed_first(&root, &homes, 500, now);
    assert_eq!(first.len(), 2 * FIRST_FILES);
    assert_eq!(first.iter().filter(|past| past.product == Product::Claude).count(), FIRST_FILES);
    assert_eq!(first.iter().filter(|past| past.product == Product::Omp).count(), FIRST_FILES);
    assert!(first.windows(2).all(|pair| pair[0].at >= pair[1].at), "the newest first");
    let whole = earlier_listed(&root, &homes, 500, now);
    assert_eq!(whole.len(), 240, "the whole list has them all");
    let _ = std::fs::remove_dir_all(&dir);
}
