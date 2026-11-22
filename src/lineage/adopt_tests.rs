//! What a server that began over a file that it could not read puts with what the file has once it can be read (`Lineage::adopt`): the entries and marks of the server are added to the memory of the
//! file, numbered and counted as that memory is, and nothing of what either knew is lost.

use super::*;

const NOW: u64 = 1_800_000_000;

fn lead() -> Lead {
    Lead { pane: 1, agent: Some("claude".into()), session: Some("mgr-1".into()), folder: Some("/work/app".into()) }
}

fn who<'a>(name: &'a str, session: &'a str) -> Who<'a> {
    Who { name, agent: Some("Claude Code"), session: Some(session), folder: Some("/work/app/wt"), thread: false }
}

/// What a file that an earlier server left says, read by a server that starts over it (`load`): `older` was still at work when that server went, and `oldest` was done.
fn the_file() -> Lineage {
    let mut earlier = Lineage::default();
    earlier.start(NOW);
    earlier.begin(5, lead(), who("older", "aaaa-1111"), NOW);
    earlier.begin(6, lead(), who("oldest", "aaaa-2222"), NOW);
    assert!(earlier.end(6, false, Some(0), NOW + 1));
    earlier.mark("mgr-1", Some("claude"), Some("/work/app"), NOW);
    earlier.start(NOW + 100);
    earlier
}

/// What a server that began over the same file when it could not read it says: a memory begun from nothing, with panes that have the numbers that the file's own helpers had in their run.
fn mine() -> Lineage {
    let mut mine = Lineage::default();
    mine.start(NOW + 50);
    mine.begin(5, lead(), who("newer", "bbbb-1111"), NOW + 60);
    mine
}

fn kin_called<'a>(lineage: &'a Lineage, name: &str) -> &'a Kin {
    lineage.kin().iter().find(|kin| kin.name == name).unwrap_or_else(|| panic!("no helper called {name}"))
}

#[test]
fn what_a_server_learned_while_the_file_was_held_is_put_after_what_the_file_has_and_in_its_run() {
    let mut memory = the_file();
    let run = memory.run();
    assert_eq!(run, 2, "the file was begun over once before, and the server that reads it now is the second");
    memory.adopt(&mine(), NOW + 200);

    let names: Vec<&str> = memory.kin().iter().map(|kin| kin.name.as_str()).collect();
    assert_eq!(names, ["older", "oldest", "newer"], "the file's entries first, as they were, and then this server's");
    assert_eq!(memory.run(), run, "the memory is still the run that began over the file");

    let (older, oldest, newer) = (kin_called(&memory, "older"), kin_called(&memory, "oldest"), kin_called(&memory, "newer"));
    assert_eq!(older.ended.map(|ended| ended.how), Some(End::Lost), "what was open in the file is lost with the server that held it");
    assert_eq!(oldest.ended.map(|ended| ended.how), Some(End::Done));
    assert_eq!((newer.run, newer.pane, newer.ended), (run, 5, None), "this server's helper is of this run, at its own pane, and still works");
    let mut numbers: Vec<u64> = memory.kin().iter().map(|kin| kin.id).collect();
    numbers.sort_unstable();
    numbers.dedup();
    assert_eq!(numbers.len(), 3, "no two entries have one number: {numbers:?}");
    assert!(newer.id > older.id && newer.id > oldest.id, "this server's entries are numbered after the file's");

    // The pane is this server's: the file's `older` had the same number in the run before.
    assert!(memory.knows(5));
    assert!(memory.learn(5, Who { name: "newer", agent: Some("Claude Code"), session: Some("bbbb-9999"), folder: None, thread: false }));
    assert_eq!(kin_called(&memory, "newer").session.as_deref(), Some("bbbb-9999"));
    assert_eq!(kin_called(&memory, "older").session.as_deref(), Some("aaaa-1111"), "and the file's helper is not the one that was told");
    // The numbers that come after are new ones.
    let next = memory.begin(7, lead(), who("latest", "cccc-1"), NOW + 300);
    assert!(numbers.iter().all(|number| *number < next), "{next} after {numbers:?}");
}

#[test]
fn the_marks_of_both_are_kept_and_the_later_of_two_for_one_manager_stands() {
    let mut memory = the_file();
    let mut server = mine();
    server.mark("mgr-1", Some("claude"), Some("/work/other"), NOW + 70);
    server.mark("mgr-2", Some("codex"), None, NOW + 80);
    memory.adopt(&server, NOW + 200);

    let mut sessions: Vec<&str> = memory.marks().iter().map(|mark| mark.session.as_str()).collect();
    sessions.sort_unstable();
    assert_eq!(sessions, ["mgr-1", "mgr-2"]);
    let first = memory.marks().iter().find(|mark| mark.session == "mgr-1").unwrap();
    assert_eq!((first.at, first.folder.as_deref()), (NOW + 70, Some("/work/other")), "the Manager that both marked has the later mark");

    // The other way round: the file's mark is the later one, and stays.
    let mut memory = the_file();
    memory.mark("mgr-1", Some("claude"), Some("/work/app"), NOW + 90);
    memory.adopt(&server, NOW + 200);
    let first = memory.marks().iter().find(|mark| mark.session == "mgr-1").unwrap();
    assert_eq!((first.at, first.folder.as_deref()), (NOW + 90, Some("/work/app")));
}

#[test]
fn a_helper_that_works_in_a_session_that_the_file_has_over_takes_that_row_away() {
    let mut memory = the_file();
    let mut server = Lineage::default();
    server.start(NOW + 50);
    // `oldest` is over in the file, in the session `aaaa-2222`: this server has the same agent working in it.
    server.begin(9, lead(), who("oldest", "aaaa-2222"), NOW + 60);
    memory.adopt(&server, NOW + 200);

    let oldest: Vec<&Kin> = memory.kin().iter().filter(|kin| kin.name == "oldest").collect();
    assert_eq!(oldest.len(), 1, "one helper, and not the row that was over and the one that is back");
    assert!(oldest[0].ended.is_none() && oldest[0].pane == 9, "the one that works");
    assert_eq!(memory.kin().len(), 2, "and the other one of the file is as it was");
}

#[test]
fn a_server_that_learned_nothing_leaves_the_memory_of_the_file_as_it_is() {
    let mut memory = the_file();
    let before = memory.clone();
    let mut nothing = Lineage::default();
    nothing.start(NOW + 50);
    memory.adopt(&nothing, NOW + 200);
    assert_eq!(memory, before);
}

#[test]
fn what_is_adopted_is_kept_within_the_bounds_of_the_memory() {
    let mut memory = the_file();
    let mut server = Lineage::default();
    server.start(NOW + 50);
    for pane in 0..u32::try_from(MOST + 20).unwrap() {
        server.begin(100 + pane, lead(), who(&format!("h{pane}"), &format!("dddd-{pane}")), NOW + 60);
    }
    memory.adopt(&server, NOW + 200);
    assert!(memory.kin().len() <= MOST, "{} entries", memory.kin().len());
    // The ones that work are the last to be forgotten: everything of this server's that is left works, and the file's entries that were over are what went.
    assert!(memory.kin().iter().filter(|kin| kin.ended.is_none()).count() >= MOST - 1);
}
