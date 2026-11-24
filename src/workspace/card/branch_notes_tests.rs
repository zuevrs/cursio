//! What the Branch view keeps under its checks line when a check failed, as data (b3396): which checks are looked at, which are read now and which are left alone for a while, and what
//! stands under each (the first five notes, `More on GitHub` where there are more).

use super::*;
use crate::gitops::annotations::Level;
use crate::gitops::{Check, Checks, Error, Mergeable};

fn check(name: &str, state: CheckState, url: Option<&str>) -> Check {
    Check { name: name.into(), state, workflow: None, url: url.map(str::to_string) }
}

fn address(job: u64) -> String {
    format!("https://github.com/o/r/actions/runs/7/job/{job}")
}

fn pr_of(state: PrState, checks: Vec<Check>) -> Pr {
    Pr {
        number: 12,
        state,
        url: "https://example.invalid/p/12".into(),
        title: "Rename parse to read".into(),
        draft: false,
        mergeable: Mergeable::Yes,
        review: None,
        head: "cursio/rename".into(),
        base: "main".into(),
        checks: Checks::of(checks),
        head_sha: String::new(),
    }
}

fn notes(count: usize) -> Annotated {
    let notes = (0..count).map(|ix| Note { level: Level::Failure, place: format!("src/lib.rs:{}", ix + 1), words: format!("problem {ix}") }).collect();
    Annotated { notes }
}

fn read_now(said: Result<Annotated, Error>) -> Read {
    Read { at: Instant::now(), said }
}

#[test]
fn only_a_failing_check_with_an_address_of_an_open_pull_request_is_looked_at_and_never_more_than_three() {
    let (one, two, three, four) = (address(1), address(2), address(3), address(4));
    let checks = vec![
        check("passed", CheckState::Passed, Some(&address(9))),
        check("no address", CheckState::Failed, None),
        check("cancelled", CheckState::Cancelled, Some(&address(8))),
        check("running", CheckState::Pending, Some(&address(7))),
        check("build", CheckState::Failed, Some(&one)),
        check("test", CheckState::Failed, Some(&two)),
        check("clippy", CheckState::Failed, Some(&three)),
        check("docs", CheckState::Failed, Some(&four)),
    ];
    let pr = pr_of(PrState::Open, checks.clone());
    assert_eq!(failing(&pr), [("build", one.as_str()), ("test", two.as_str()), ("clippy", three.as_str())], "the first three that failed, in the order that GitHub lists them");
    for state in [PrState::Closed, PrState::Merged] {
        assert!(failing(&pr_of(state, checks.clone())).is_empty(), "{state:?}: a pull request that is over has no checks to mend");
    }
}

#[test]
fn what_was_read_is_kept_and_what_failed_is_asked_again_only_after_a_while() {
    let (one, two) = (address(1), address(2));
    let pr = pr_of(PrState::Open, vec![check("build", CheckState::Failed, Some(&one)), check("test", CheckState::Failed, Some(&two))]);
    let now = Instant::now();
    assert_eq!(to_read(&pr, &Reads::new(), now), [one.clone(), two.clone()], "nothing read yet: both are asked");
    let mut read = Reads::new();
    read.insert(one.clone(), read_now(Ok(notes(2))));
    read.insert(two.clone(), read_now(Err(Error::GhMissing)));
    let soon = now + Duration::from_secs(60);
    assert!(to_read(&pr, &read, soon).is_empty(), "what came is kept and what failed a minute ago is left alone");
    let later = now + RETRY_AFTER + Duration::from_secs(1);
    assert_eq!(to_read(&pr, &read, later), std::slice::from_ref(&two), "what failed is asked again after the wait, and what came is never asked again");
    read.insert(two.clone(), read_now(Ok(Annotated::default())));
    assert!(to_read(&pr, &read, later).is_empty(), "a check that GitHub has nothing to say of is read once");
    // After a push the checks are others: what was read of a check that is gone, or no longer fails, is dropped.
    read.insert("https://github.com/o/r/actions/runs/6/job/99".to_string(), read_now(Ok(notes(1))));
    let mended = pr_of(PrState::Open, vec![check("build", CheckState::Failed, Some(&one)), check("test", CheckState::Passed, Some(&two))]);
    forget_stale(&mended, &mut read);
    assert_eq!(read.keys().collect::<Vec<_>>(), [&one], "only the check that still fails keeps what was read of it");
}

#[test]
fn a_section_has_the_first_five_notes_and_where_there_are_more_the_address_of_the_check() {
    let (one, two, three) = (address(1), address(2), address(3));
    let pr = pr_of(
        PrState::Open,
        vec![
            check("build", CheckState::Failed, Some(&one)),
            check("test", CheckState::Failed, Some(&two)),
            check("clippy", CheckState::Failed, Some(&three)),
        ],
    );
    let mut read = Reads::new();
    read.insert(one.clone(), read_now(Ok(notes(5))));
    read.insert(two.clone(), read_now(Ok(notes(8))));
    read.insert(three.clone(), read_now(Ok(Annotated::default())));
    let sections = section(&pr, &read);
    assert_eq!(sections.iter().map(|one| (one.name.as_str(), one.notes.len(), one.more.as_deref())).collect::<Vec<_>>(), [("build", 5, None), ("test", 5, Some(two.as_str()))]);
    assert_eq!(sections[1].notes, notes(8).notes[..MOST_NOTES], "the first five, in the order that they were read");
    assert_eq!(rows(&sections), (1 + 5) + (1 + 5 + 1), "a row for the name, one for each note and one for `More on GitHub`");
    assert_eq!(rows(&[]), 0);
}

#[test]
fn a_check_that_was_not_read_or_whose_read_failed_has_no_section() {
    let (one, two) = (address(1), address(2));
    let pr = pr_of(PrState::Open, vec![check("build", CheckState::Failed, Some(&one)), check("test", CheckState::Failed, Some(&two))]);
    assert!(section(&pr, &Reads::new()).is_empty(), "nothing was read: the line about the checks is all that is said");
    let mut read = Reads::new();
    read.insert(one, read_now(Err(Error::GhMissing)));
    read.insert(two, read_now(Ok(notes(1))));
    let sections = section(&pr, &read);
    assert_eq!(sections.len(), 1, "the one whose read failed says nothing");
    assert_eq!(sections[0].name, "test");
    // Where the pull request is over, what was read is not shown.
    assert!(section(&pr_of(PrState::Merged, pr.checks.items.clone()), &read).is_empty());
}
