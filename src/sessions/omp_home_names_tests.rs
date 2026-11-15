//! omp 18.20 files the sessions of a place under the person's home folder by the path BELOW home (`-Projects` for `~/Projects`, `-` for home itself),
//! and only a place outside home as `--private-tmp--`. The card looked for the old name alone (`--Users-me-Projects--`, which is what omp 15 and older made
//! and what pi makes), so no omp session of a project under home was ever listed. The folders here are the shapes of a real omp 18.20.2 folder of sessions.

use super::project_bound_tests::write;
use super::*;
use crate::testkit::home::ThrowawayHome;

/// A session of omp in the folder `folder` of `sessions`, begun in `cwd`, as omp 18.20.2 writes one: a `title` record, then `session` (`version: 3`), then what
/// was asked. Last written `age` seconds before `now`.
fn omp_in(sessions: &Path, folder: &str, id: &str, cwd: &Path, age: u64, now: SystemTime) {
    let cwd = serde_json::to_string(&cwd.display().to_string()).unwrap();
    let lines = [
        r#"{"type":"title","v":1,"title":"","source":"auto"}"#.to_string(),
        format!(r#"{{"type":"session","version":3,"id":"{id}","timestamp":"2026-11-10T10:00:00Z","cwd":{cwd}}}"#),
        format!(r#"{{"type":"message","id":"m1","message":{{"role":"user","content":[{{"type":"text","text":"asked in {id}"}}]}}}}"#),
    ];
    write(&sessions.join(folder).join(format!("2026-11-10T10-00-00-000Z_{id}.jsonl")), &lines, age, now);
}

/// The ids that the card lists for a project at `root`, newest first.
fn listed(root: &Path, homes: &Homes, now: SystemTime) -> Vec<String> {
    earlier_listed(root, homes, 50, now).into_iter().map(|past| past.id).collect()
}

#[test]
fn the_sessions_omp_filed_by_the_path_below_home_are_listed_for_a_project_in_the_home_folder() {
    let home = ThrowawayHome::new("omp-home-names");
    let homes = Homes::of(home.path(), None, None, None, None);
    let (now, sessions) = (SystemTime::now(), homes.omp.join("sessions"));
    let below = |path: &str| home.path().join(path);
    // Home itself is `-` (three sessions), then a place one step below, a deep one, and a place outside home, which keeps the `--` name.
    for (id, age) in [("h1", 100), ("h2", 200), ("h3", 300)] {
        omp_in(&sessions, "-", id, home.path(), age, now);
    }
    omp_in(&sessions, "-Projects", "p1", &below("Projects"), 400, now);
    omp_in(&sessions, "-Documents-Codex-2026-09-17-cv", "d1", &below("Documents/Codex/2026-09-17/cv"), 500, now);
    omp_in(&sessions, "--private-tmp--", "t1", Path::new("/private/tmp"), 600, now);

    assert_eq!(
        listed(home.path(), &homes, now),
        ["h1", "h2", "h3", "p1", "d1"],
        "a project in the home folder holds the three of `-` and the two of the places under home, and never the one of `/tmp`"
    );
    assert_eq!(listed(&below("Projects"), &homes, now), ["p1"], "a project at `~/Projects` lists only its own folder");
    assert_eq!(listed(&below("Documents/Codex/2026-09-17/cv"), &homes, now), ["d1"], "and so does a deep one, by its whole path");
    assert_eq!(listed(Path::new("/private/tmp"), &homes, now), ["t1"], "a place outside home is still the `--` name");
}

#[test]
fn the_folders_inside_a_project_under_home_are_its_and_a_neighbour_with_the_same_first_words_is_told_by_its_header() {
    let home = ThrowawayHome::new("omp-home-inside");
    let homes = Homes::of(home.path(), None, None, None, None);
    let (now, sessions) = (SystemTime::now(), homes.omp.join("sessions"));
    let below = |path: &str| home.path().join(path);
    omp_in(&sessions, "-Projects", "p1", &below("Projects"), 100, now);
    omp_in(&sessions, "-Projects-app", "a1", &below("Projects/app"), 200, now);
    // `~/Projects-two` is `-Projects-two`: the same words as a folder inside `~/Projects`, and the header says which place it was.
    omp_in(&sessions, "-Projects-two", "n1", &below("Projects-two"), 300, now);
    // The names that omp 15 and older made for a place under home are still read.
    omp_in(&sessions, &omp_folder(&below("Projects/old")), "o1", &below("Projects/old"), 400, now);

    assert_eq!(listed(&below("Projects"), &homes, now), ["p1", "a1", "o1"], "the folder of the project and the ones inside it, whichever name they have");
    assert_eq!(listed(&below("Projects/app"), &homes, now), ["a1"]);
    assert_eq!(listed(&below("Projects-two"), &homes, now), ["n1"]);
    assert_eq!(listed(home.path(), &homes, now), ["p1", "a1", "n1", "o1"]);
}

#[test]
fn pi_keeps_its_own_name_and_is_not_given_the_one_of_omp() {
    let home = ThrowawayHome::new("pi-no-home-names");
    let homes = Homes::of(home.path(), None, None, None, None);
    let (now, sessions) = (SystemTime::now(), homes.pi.join("sessions"));
    // A folder that is named as omp 18.20 names one is not a folder that pi ever makes: it makes `--path--` for every place.
    let cwd = serde_json::to_string(&home.path().join("Projects").display().to_string()).unwrap();
    let header = format!(r#"{{"type":"session","version":3,"id":"x1","timestamp":"2026-11-10T10:00:00Z","cwd":{cwd}}}"#);
    let asked = r#"{"type":"message","id":"m1","message":{"role":"user","content":[{"type":"text","text":"asked in x1"}]}}"#.to_string();
    write(&sessions.join("-Projects").join("2026-11-10T10-00-00-000Z_x1.jsonl"), &[header, asked], 100, now);

    assert!(listed(&home.path().join("Projects"), &homes, now).is_empty());
}

#[test]
fn the_name_omp_gives_a_place_under_home_is_the_path_below_home_with_dashes() {
    let home = Path::new("/Users/me");
    let name = |place: &str| crate::vendors::omp::home_folder(Path::new(place), home);
    assert_eq!(name("/Users/me").as_deref(), Some("-"), "home itself");
    assert_eq!(name("/Users/me/Projects").as_deref(), Some("-Projects"));
    assert_eq!(name("/Users/me/Documents/Codex/2026-09-17/cv").as_deref(), Some("-Documents-Codex-2026-09-17-cv"));
    assert_eq!(name("/Users/me/.bb/work").as_deref(), Some("-.bb-work"), "a dot stays as it is");
    assert_eq!(name("/Users/me/Projects/").as_deref(), Some("-Projects"), "a slash at the end says nothing");
    assert_eq!(name("/private/tmp"), None, "a place outside home has the other name");
    assert_eq!(name("/Users/meow/app"), None, "and a folder that only begins like home is not inside it");
}
