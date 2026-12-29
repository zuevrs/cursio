//! What the sidebar says of the assistants: nothing where none was made, one line for each in use, how each stands, and the two of one name told apart.

use super::agent::{Facts, Next, Part, Why};
use super::boundary;
use super::fixtures::{health, personal, place, seat, signed_in, store_at};
use super::lines::{Pulse, away, lines};
use super::record::{Draft, Scope};
use super::sheet::Reach;

#[test]
fn no_assistant_is_no_line_and_no_file() {
    let path = place("lines-none");
    let store = store_at(&path);
    let read = store.read();
    assert!(lines(&read, |one| one.standing(Part::Talks, &Facts::default()), |_| Pulse::Quiet).is_empty());
    assert!(away(&read).is_empty());
    assert!(!path.exists(), "looking at the list made nothing");
}

#[test]
fn the_lines_follow_the_names_and_not_what_the_threads_are_doing() {
    let store = store_at(&place("lines-order"));
    for name in ["Zed", "mira", "Bob"] {
        store.create(personal(name)).unwrap();
    }
    let read = store.read();
    let said = |pulse: Pulse| lines(&read, |one| one.standing(Part::Talks, &Facts::default()), |_| pulse);
    let names: Vec<String> = said(Pulse::Quiet).into_iter().map(|line| line.name).collect();
    assert_eq!(names, ["Bob", "mira", "Zed"].map(String::from), "by the name as a person reads it, whatever the case");
    let busy: Vec<String> = said(Pulse::Working).into_iter().map(|line| line.name).collect();
    assert_eq!(busy, names, "a row does not move when its agent starts working");
    let work = lines(&read, |one| one.standing(Part::Talks, &Facts::default()), |one| if one.name == "Zed" { Pulse::Waiting } else { Pulse::Quiet });
    assert_eq!(work.iter().map(|line| line.pulse).collect::<Vec<_>>(), [Pulse::Quiet, Pulse::Quiet, Pulse::Waiting]);
}

#[test]
fn two_of_one_name_are_told_apart_by_whose_they_are_and_one_is_not_marked() {
    let top = crate::testkit::scratch::fresh("assistants-lines-twins");
    let one = top.join("one");
    std::fs::create_dir_all(&one).unwrap();
    let store = store_at(&place("lines-twins"));
    store.create(personal("Mira")).unwrap();
    let allowed = boundary::grant("", &one, 1).unwrap();
    store.create(Draft { scope: Scope::Project { project: allowed.project.clone() }, allowed: vec![allowed], ..personal("Mira") }).unwrap();
    store.create(personal("Solo")).unwrap();
    let read = store.read();
    let made = lines(&read, |one| one.standing(Part::Talks, &Facts::default()), |_| Pulse::Quiet);
    let twins: Vec<(&str, bool, Reach)> = made.iter().map(|line| (line.name.as_str(), line.twin, line.reach)).collect();
    assert_eq!(twins, [("Mira", true, Reach::Personal), ("Mira", true, Reach::Project), ("Solo", false, Reach::Personal)]);
    assert_eq!(made[1].place, "one", "a Project's own says which Project it is by the folder's name");
    assert_eq!(made[0].place, "", "the person's own says nothing more of whose it is");
}

#[test]
fn an_agent_that_cannot_be_used_is_a_repair_on_its_row_and_the_row_stays() {
    let store = store_at(&place("lines-repair"));
    store.create(personal("Ready")).unwrap();
    store.create(Draft { talks: seat("codex"), ..personal("Off") }).unwrap();
    store.create(Draft { talks: seat("an-agent-of-a-later-build"), ..personal("Unknown") }).unwrap();
    let read = store.read();
    let claude = health("claude", signed_in());
    let made = lines(
        &read,
        |one| match one.talks.agent.as_str() {
            "codex" => one.standing(Part::Talks, &Facts { switched_off: true, ..Facts::default() }),
            _ => one.standing(Part::Talks, &Facts { health: Some(&claude), ..Facts::default() }),
        },
        |_| Pulse::Quiet,
    );
    let by = |name: &str| made.iter().find(|line| line.name == name).unwrap();
    assert!(by("Ready").repair.is_none());
    assert_eq!(by("Off").repair.as_ref().map(|stop| (&stop.why, stop.next)), Some((&Why::SwitchedOff, Next::TurnOn)));
    assert!(matches!(by("Unknown").repair.as_ref().map(|stop| &stop.why), Some(Why::UnknownAgent { .. })));
    assert_eq!(by("Unknown").agent, "an-agent-of-a-later-build", "an agent that this build has no card for is named as it was kept");
    assert_eq!(made.len(), 3, "an assistant whose agent is gone is still listed, to be mended");
}

#[test]
fn an_assistant_that_was_put_away_is_not_a_line_and_is_listed_to_be_brought_back_with_the_newest_first() {
    let store = store_at(&place("lines-away"));
    let first = store.create(personal("First")).unwrap();
    let second = store.create(personal("Second")).unwrap();
    store.create(personal("Kept")).unwrap();
    store.archive(&first, 1).unwrap();
    store.archive(&second, 1).unwrap();
    let read = store.read();
    let made = lines(&read, |one| one.standing(Part::Talks, &Facts::default()), |_| Pulse::Quiet);
    assert_eq!(made.iter().map(|line| line.name.as_str()).collect::<Vec<_>>(), ["Kept"]);
    let put = away(&read);
    assert_eq!(put.len(), 2);
    assert!(put[0].since >= put[1].since);
    assert!(put.iter().all(|one| one.revision > 1));
}
