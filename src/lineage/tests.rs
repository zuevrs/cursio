//! `lineage`: the memory of who started whom, as plain functions on a list that is told the time. The file is in a folder of the test's own.

use super::*;
use crate::testkit::{hostile, scratch};
use std::path::PathBuf;

const NOW: u64 = 1_800_000_000;
const DAY: u64 = 24 * 60 * 60;
const FAMILY: &str = "\u{1F468}\u{200d}\u{1F469}\u{200d}\u{1F467}\u{200d}\u{1F466}";

/// The memory of a server that has started once: run 1.
fn fresh() -> Lineage {
    let mut lineage = Lineage::default();
    lineage.start(NOW);
    lineage
}

fn lead(pane: u32, session: &str) -> Lead {
    Lead { pane, agent: Some("claude".into()), session: Some(session.into()), folder: Some("/work/app".into()) }
}

fn who(name: &str) -> Who<'_> {
    Who { name, agent: Some("Claude Code"), session: Some("11111111-aaaa"), folder: Some("/work/app/wt"), thread: false }
}

fn folder() -> PathBuf {
    scratch::fresh("lineage")
}

#[cfg(unix)]
fn mode_of(path: &Path) -> u32 {
    #[cfg(unix)]
    use std::os::unix::fs::PermissionsExt as _;
    std::fs::metadata(path).unwrap().permissions().mode() & 0o777
}

fn names_in(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir).unwrap().flatten().map(|entry| entry.file_name().to_string_lossy().into_owned()).collect();
    names.sort();
    names
}

// ---- add and end ---------------------------------------------------------------------------------------------------------

#[test]
fn a_helper_is_added_with_what_is_known_and_a_pane_is_not_added_twice() {
    let mut lineage = fresh();
    let id = lineage.begin(5, lead(1, "mgr-1"), who("fix-ci"), NOW);
    assert_eq!(lineage.kin().len(), 1);
    let kin = &lineage.kin()[0];
    assert_eq!((kin.id, kin.run, kin.pane, kin.began), (id, 1, 5, NOW));
    assert_eq!(kin.name, "fix-ci");
    assert_eq!(kin.agent.as_deref(), Some("claude"), "kept as the key of its card, however it was called");
    assert_eq!(kin.session.as_deref(), Some("11111111-aaaa"));
    assert_eq!(kin.folder.as_deref(), Some("/work/app/wt"));
    assert_eq!(kin.lead, lead(1, "mgr-1"));
    assert_eq!(kin.ended, None);
    assert!(lineage.knows(5) && !lineage.knows(6));
    // Told again: the same entry, with what is new, and the name it had stays when the new word has none.
    let again = lineage.begin(5, lead(1, "mgr-1"), Who { name: "", session: Some("22222222-bbbb"), ..who("") }, NOW + 5);
    assert_eq!(again, id);
    assert_eq!(lineage.kin().len(), 1);
    assert_eq!((lineage.kin()[0].name.as_str(), lineage.kin()[0].session.as_deref()), ("fix-ci", Some("22222222-bbbb")));
    // The numbers of entries are never used again.
    let next = lineage.begin(6, lead(1, "mgr-1"), who("b"), NOW);
    assert!(next > id);
}

#[test]
fn a_helper_that_ends_is_worded_by_its_last_turn_and_then_by_how_the_pane_went() {
    // (what its last turn said, whether somebody closed it, how the program ended, the end)
    let table: &[(Option<End>, bool, Option<i32>, End)] = &[
        (None, true, None, End::Closed),
        (None, true, Some(137), End::Closed),
        (None, false, Some(0), End::Done),
        (None, false, Some(1), End::Failed),
        (None, false, None, End::Closed),
        (Some(End::Done), true, None, End::Done),
        (Some(End::Done), false, Some(2), End::Done),
        (Some(End::Failed), false, Some(0), End::Failed),
        (Some(End::Failed), true, None, End::Failed),
        // Only a turn that is done or failed counts: a word that is not one of the two is no turn.
        (Some(End::Closed), true, None, End::Closed),
        (Some(End::Lost), false, Some(0), End::Done),
    ];
    for (n, &(turn, closed, code, want)) in table.iter().enumerate() {
        let mut lineage = fresh();
        lineage.begin(5, lead(1, "mgr-1"), who("a"), NOW);
        lineage.turn(5, turn);
        assert!(lineage.end(5, closed, code, NOW + 60), "row {n}");
        assert_eq!(lineage.kin()[0].ended, Some(Ended { how: want, at: NOW + 60 }), "row {n}: {turn:?} {closed} {code:?}");
    }
    // A helper that was done and works again is no longer done.
    let mut lineage = fresh();
    lineage.begin(5, lead(1, "mgr-1"), who("a"), NOW);
    lineage.turn(5, Some(End::Done));
    lineage.turn(5, None);
    lineage.end(5, true, None, NOW + 1);
    assert_eq!(lineage.kin()[0].ended.map(|ended| ended.how), Some(End::Closed));
}

#[test]
fn ending_twice_or_ending_a_pane_that_is_not_known_changes_nothing() {
    let mut lineage = fresh();
    lineage.begin(5, lead(1, "mgr-1"), who("a"), NOW);
    assert!(!lineage.end(9, true, None, NOW + 1), "no such pane");
    assert!(lineage.end(5, true, None, NOW + 2));
    assert!(!lineage.end(5, false, Some(1), NOW + 3), "it is over already");
    assert_eq!(lineage.kin()[0].ended, Some(Ended { how: End::Closed, at: NOW + 2 }));
    // What it says after it is over changes neither its turn nor its end.
    lineage.turn(5, Some(End::Failed));
    assert_eq!(lineage.kin()[0].ended, Some(Ended { how: End::Closed, at: NOW + 2 }));
}

#[test]
fn every_helper_that_works_is_lost_in_one_call() {
    let mut lineage = fresh();
    for pane in 2..6 {
        lineage.begin(pane, lead(1, "mgr-1"), who("a"), NOW);
    }
    lineage.end(2, false, Some(0), NOW + 1);
    assert_eq!(lineage.end_open(End::Lost, NOW + 9), 3);
    let ends: Vec<(u32, End, u64)> = lineage.kin().iter().map(|kin| (kin.pane, kin.ended.unwrap().how, kin.ended.unwrap().at)).collect();
    assert_eq!(ends, [(2, End::Done, NOW + 1), (3, End::Lost, NOW + 9), (4, End::Lost, NOW + 9), (5, End::Lost, NOW + 9)]);
    assert_eq!(lineage.end_open(End::Lost, NOW + 10), 0, "nothing is left to lose");
}

#[test]
fn what_is_found_later_fills_in_and_a_new_session_replaces_the_old() {
    let mut lineage = fresh();
    lineage.begin(5, lead(1, "mgr-1"), Who { name: "a", ..Who::default() }, NOW);
    assert_eq!((lineage.kin()[0].agent.clone(), lineage.kin()[0].session.clone()), (None, None));
    assert!(lineage.learn(5, Who { agent: Some("codex"), session: Some("s-1"), thread: true, ..Who::default() }));
    assert!(!lineage.learn(5, Who { agent: Some("codex"), session: Some("s-1"), ..Who::default() }), "the same again is nothing new");
    let kin = &lineage.kin()[0];
    assert_eq!((kin.agent.as_deref(), kin.session.as_deref(), kin.thread, kin.name.as_str()), (Some("codex"), Some("s-1"), true, "a"));
    assert!(lineage.learn(5, Who { session: Some("s-2"), ..Who::default() }), "an agent that began another session is in that one");
    assert_eq!(lineage.kin()[0].session.as_deref(), Some("s-2"));
    // An id that is an option of the agent is no id, and nothing is put in its place.
    assert!(!lineage.learn(5, Who { session: Some("--dangerously-skip-permissions"), ..Who::default() }));
    assert_eq!(lineage.kin()[0].session.as_deref(), Some("s-2"));
    assert!(!lineage.learn(99, Who { agent: Some("codex"), ..Who::default() }), "no such pane");
}

#[test]
fn a_manager_that_learns_its_session_later_tells_it_to_the_helpers_it_started() {
    let mut lineage = fresh();
    let unknown = Lead { pane: 1, ..Lead::default() };
    lineage.begin(5, unknown.clone(), who("a"), NOW);
    lineage.begin(6, Lead { pane: 2, ..Lead::default() }, who("b"), NOW);
    assert!(lineage.learn_lead(1, Some("Claude Code"), Some("mgr-9"), Some("/work/app")));
    assert!(!lineage.learn_lead(1, Some("Claude Code"), Some("mgr-9"), Some("/work/app")));
    let a = &lineage.kin()[0].lead;
    assert_eq!((a.agent.as_deref(), a.session.as_deref(), a.folder.as_deref()), (Some("claude"), Some("mgr-9"), Some("/work/app")));
    assert_eq!(lineage.kin()[1].lead.session, None, "another pane's helper is not told");
    // A session that is not one is not taken, and what was known stays.
    assert!(!lineage.learn_lead(1, None, Some("--x"), None));
    assert_eq!(lineage.kin()[0].lead.session.as_deref(), Some("mgr-9"));
}

// ---- the bounds ----------------------------------------------------------------------------------------------------------

#[test]
fn what_is_older_than_thirty_days_goes_and_thirty_days_exactly_stays() {
    let mut lineage = fresh();
    for (pane, ended) in [(2u32, NOW), (3, NOW + 20 * DAY), (4, NOW + DAY)] {
        lineage.begin(pane, lead(1, "mgr-1"), who("a"), ended);
        lineage.end(pane, false, Some(0), ended);
    }
    lineage.prune(NOW + 30 * DAY);
    assert_eq!(lineage.kin().len(), 3, "the oldest is exactly thirty days old: kept");
    lineage.prune(NOW + 30 * DAY + 1);
    let panes: Vec<u32> = lineage.kin().iter().map(|kin| kin.pane).collect();
    assert_eq!(panes, [3, 4], "one second more, and it goes; the others are younger");
    lineage.prune(NOW + 52 * DAY);
    assert!(lineage.kin().is_empty());
    // A helper that works is judged by its start: nothing is kept for ever on a clock that was never told it ended.
    let mut lineage = fresh();
    lineage.begin(2, lead(1, "mgr-1"), who("a"), NOW);
    lineage.prune(NOW + 31 * DAY);
    assert!(lineage.kin().is_empty());
}

#[test]
fn a_clock_that_goes_back_loses_nothing() {
    let mut lineage = fresh();
    lineage.begin(2, lead(1, "mgr-1"), who("a"), NOW);
    lineage.end(2, true, None, NOW + 10);
    lineage.prune(5);
    lineage.prune(0);
    assert_eq!(lineage.kin().len(), 1);
}

#[test]
fn the_oldest_that_are_over_go_first_when_there_are_too_many_and_a_helper_that_works_goes_last() {
    let mut lineage = fresh();
    for n in 0..150u32 {
        lineage.begin(n + 10, lead(1, "mgr-1"), who("over"), NOW + u64::from(n));
        lineage.end(n + 10, false, Some(0), NOW + u64::from(n));
    }
    for n in 0..100u32 {
        lineage.begin(n + 1000, lead(1, "mgr-1"), who("works"), NOW + 500 + u64::from(n));
    }
    assert_eq!(lineage.kin().len(), MOST);
    let working = lineage.kin().iter().filter(|kin| kin.ended.is_none()).count();
    assert_eq!(working, 100, "all that work are kept");
    let over: Vec<u32> = lineage.kin().iter().filter(|kin| kin.ended.is_some()).map(|kin| kin.pane).collect();
    assert_eq!((over.len(), over.first(), over.last()), (100, Some(&60), Some(&159)), "the fifty oldest of the ones that are over went");
    // Only helpers that work, more than there is room for: the oldest of them go.
    let mut lineage = fresh();
    for n in 0..250u32 {
        lineage.begin(n + 10, lead(1, "mgr-1"), who("works"), NOW + u64::from(n));
    }
    assert_eq!(lineage.kin().len(), MOST);
    assert_eq!(lineage.kin().first().map(|kin| kin.pane), Some(60));
    assert_eq!(lineage.kin().last().map(|kin| kin.pane), Some(259));
}

#[test]
fn the_numbers_of_entries_are_not_used_again_when_the_oldest_have_gone() {
    let mut lineage = fresh();
    let mut ids = Vec::new();
    for n in 0..(MOST as u32 + 20) {
        ids.push(lineage.begin(n + 10, lead(1, "mgr-1"), who("a"), NOW + u64::from(n)));
    }
    let mut sorted = ids.clone();
    sorted.sort_unstable();
    sorted.dedup();
    assert_eq!(sorted.len(), ids.len());
    assert!(ids.windows(2).all(|pair| pair[0] < pair[1]));
}

// ---- the file ------------------------------------------------------------------------------------------------------------

/// A memory with some of everything: a helper that is done with its words, one that was closed with no session, one that works, a mark.
fn with_some_of_everything() -> Lineage {
    let mut lineage = fresh();
    lineage.begin(5, lead(1, "mgr-1"), who("fix-ci"), NOW);
    lineage.said(5, "All 14 tests pass");
    lineage.turn(5, Some(End::Done));
    lineage.end(5, true, None, NOW + 60);
    lineage.begin(6, lead(1, "mgr-1"), Who { name: "scout", agent: Some("codex"), thread: true, ..Who::default() }, NOW + 5);
    lineage.end(6, true, None, NOW + 70);
    lineage.begin(7, lead(2, "mgr-2"), who("still-going"), NOW + 80);
    lineage.mark("mgr-1", Some("claude"), Some("/work/app"), NOW);
    lineage
}

#[test]
fn the_memory_goes_through_the_file_and_comes_back() {
    let dir = folder();
    let path = dir.join(FILE);
    let before = with_some_of_everything();
    before.save(&path).unwrap();
    #[cfg(unix)]
    {
        assert_eq!(mode_of(&path), 0o600, "the person's alone");
    }
    assert_eq!(names_in(&dir), [FILE], "nothing is left beside it");
    let (after, read) = Lineage::load(&path, NOW + 100);
    assert_eq!(read, Read::Whole);
    assert_eq!(after.run(), before.run() + 1, "a server that starts is a new run");
    assert_eq!(after.marks(), before.marks());
    // What was over is as it was; the one that still worked is lost now, and says when it was found so.
    assert_eq!(after.kin()[..2], before.kin()[..2]);
    assert_eq!(after.kin()[2].ended, Some(Ended { how: End::Lost, at: NOW + 100 }));
    assert_eq!(after.kin()[2].name, "still-going");
    // The next id goes on from the file's, not from one.
    let mut after = after;
    let id = after.begin(1, lead(9, "mgr-9"), who("new"), NOW + 101);
    assert!(id > before.kin()[2].id);
}

#[test]
fn a_file_that_is_not_there_is_an_empty_memory_and_nothing_is_kept_beside() {
    let dir = folder();
    let (lineage, read) = Lineage::load(&dir.join(FILE), NOW);
    assert_eq!((read, lineage.kin().len(), lineage.marks().len(), lineage.run()), (Read::Missing, 0, 0, 1));
    for text in ["", "  \n\t "] {
        std::fs::write(dir.join(FILE), text).unwrap();
        let (lineage, read) = Lineage::load(&dir.join(FILE), NOW);
        assert_eq!((read, lineage.kin().len()), (Read::Missing, 0), "nothing in it is no data and nothing to keep: {text:?}");
    }
    assert_eq!(names_in(&dir), [FILE]);
}

#[test]
fn a_file_of_a_newer_version_is_read_as_empty_and_kept_beside_as_it_was() {
    let dir = folder();
    let path = dir.join(FILE);
    let newer = br#"{"version":9,"run":4,"kin":[{"id":1,"shape":"not ours any more"}],"something":["new"]}"#;
    std::fs::write(&path, newer).unwrap();
    let (lineage, read) = Lineage::load(&path, NOW);
    assert_eq!(read, Read::Newer(9));
    assert!(lineage.kin().is_empty() && lineage.marks().is_empty());
    assert_eq!(std::fs::read(dir.join("lineage.json.bad")).unwrap(), newer, "the copy is the file as the newer Cursio wrote it");
    // Writing the empty memory takes the file's place, and the copy stays.
    lineage.save(&path).unwrap();
    assert_eq!(std::fs::read(dir.join("lineage.json.bad")).unwrap(), newer);
    assert_eq!(Lineage::load(&path, NOW).1, Read::Whole);
}

/// What a person who opens the file in an editor of Windows and saves it again has made (`os_fs::drop_text_mark`): the three bytes of the mark in front of the text, and the line ends
/// of that system. The memory in it is whole; it was read as a file that is not ours, as empty, with a copy kept beside it.
#[cfg(windows)]
#[test]
fn a_file_that_a_windows_editor_saved_again_with_its_mark_in_front_is_read_whole() {
    let dir = folder();
    let path = dir.join(FILE);
    let before = with_some_of_everything();
    before.save(&path).unwrap();
    let text = std::fs::read_to_string(&path).unwrap();
    let inner = text.trim().strip_prefix('{').and_then(|rest| rest.strip_suffix('}')).expect("the file is an object");
    let mut edited = vec![0xEF, 0xBB, 0xBF];
    edited.extend_from_slice(format!("{{\r\n{inner}\r\n}}\r\n").as_bytes());
    std::fs::write(&path, &edited).unwrap();
    let (after, read) = Lineage::load(&path, NOW + 100);
    assert_eq!(read, Read::Whole, "a memory that was whole is read, whatever the editor put in front of it");
    assert_eq!(after.kin().len(), before.kin().len());
    assert_eq!(after.marks(), before.marks());
    assert_eq!(names_in(&dir), [FILE], "nothing is kept beside a file that was whole");
    // The mark and nothing else is no data, as an empty file is none.
    std::fs::write(&path, [0xEF, 0xBB, 0xBF]).unwrap();
    let (empty, read) = Lineage::load(&path, NOW);
    assert_eq!((read, empty.kin().len()), (Read::Missing, 0));
    assert_eq!(names_in(&dir), [FILE]);
}

#[test]
fn a_file_cut_in_the_middle_is_read_as_empty_and_kept_beside() {
    let dir = folder();
    let path = dir.join(FILE);
    with_some_of_everything().save(&path).unwrap();
    let whole = std::fs::read(&path).unwrap();
    assert!(whole.len() > 300, "{} bytes", whole.len());
    let step = whole.len() / 24;
    for cut in (1..whole.len()).step_by(step) {
        std::fs::write(&path, &whole[..cut]).unwrap();
        let (lineage, read) = Lineage::load(&path, NOW);
        assert_eq!(read, Read::Damaged, "cut at {cut}");
        assert!(lineage.kin().is_empty() && lineage.marks().is_empty(), "cut at {cut}");
        assert_eq!(std::fs::read(dir.join("lineage.json.bad")).unwrap(), &whole[..cut], "cut at {cut}: the copy is what was there");
    }
    std::fs::write(&path, &whole).unwrap();
    assert_eq!(Lineage::load(&path, NOW).1, Read::Whole);
}

#[test]
fn files_that_are_not_ours_are_read_as_empty_and_never_stop_a_start() {
    let dir = folder();
    let path = dir.join(FILE);
    let table: &[&[u8]] = &[b"[]", b"null", b"{}", br#"{"version":0,"kin":[]}"#, br#"{"version":"1"}"#, b"\xff\xfe\x00garbage", b"{\"version\":1,\"kin\":{}}", b"{\"version\":1,\"kin\":[1,2,3]}"];
    for bytes in table {
        std::fs::write(&path, bytes).unwrap();
        let (lineage, read) = Lineage::load(&path, NOW);
        assert_eq!(read, Read::Damaged, "{:?}", String::from_utf8_lossy(bytes));
        assert!(lineage.kin().is_empty());
    }
    // A path that is a folder cannot be read at all, and that is an empty memory too.
    let folder_at_path = dir.join("other");
    std::fs::create_dir(&folder_at_path).unwrap();
    let (lineage, read) = Lineage::load(&folder_at_path, NOW);
    assert_eq!((read, lineage.kin().len()), (Read::Damaged, 0));
}

#[test]
fn a_file_with_too_much_in_it_is_cut_down_when_it_is_read() {
    let dir = folder();
    let path = dir.join(FILE);
    let huge_name = "я".repeat(3_000);
    let one = |n: u32| {
        serde_json::json!({
            "id": n, "run": 3, "pane": n, "name": huge_name, "agent": "claude", "session": "--evil", "folder": "/a\0b",
            "lead": {"pane": 1, "session": "mgr 1; rm -rf", "agent": "Claude Code"}, "began": NOW, "ended": {"how": "done", "at": NOW},
            "said": "x".repeat(2_000),
        })
    };
    let file = serde_json::json!({"version": 1, "run": 3, "next": 1, "kin": (0..500).map(one).collect::<Vec<_>>(), "marks": [{"session": "a b", "at": NOW}]});
    std::fs::write(&path, serde_json::to_vec(&file).unwrap()).unwrap();
    let (lineage, read) = Lineage::load(&path, NOW);
    assert_eq!(read, Read::Whole);
    assert_eq!(lineage.kin().len(), MOST);
    for kin in lineage.kin() {
        assert!(kin.name.chars().count() <= MOST_NAME, "{}", kin.name.chars().count());
        assert_eq!((kin.session.as_deref(), kin.folder.as_deref()), (None, None), "neither an option nor a path with a NUL is kept");
        assert_eq!(kin.lead.session, None);
        assert_eq!(kin.lead.agent.as_deref(), Some("claude"));
        assert!(kin.said.as_deref().is_some_and(|said| said.chars().count() <= MOST_SAID));
    }
    assert!(lineage.marks().is_empty(), "a session id with a space is no id");
    assert!(lineage.kin().iter().all(|kin| kin.id < 500), "ids are the file's own");
    let id = fresh_id_after(lineage);
    assert!(id >= 500, "the next number is past every one in the file, also the ones that went: {id}");
}

fn fresh_id_after(mut lineage: Lineage) -> u64 {
    lineage.begin(1, lead(1, "mgr-1"), who("a"), NOW)
}

#[test]
fn two_hundred_entries_go_into_one_write_and_come_back() {
    let dir = folder();
    let path = dir.join(FILE);
    let mut lineage = fresh();
    for n in 0..MOST as u32 {
        let name = format!("{n}-{}", "я".repeat(400));
        let id = lineage.begin(n + 10, lead(1 + n % 3, "mgr-1"), Who { name: &name, session: Some(&format!("session-{n}")), ..who("") }, NOW + u64::from(n));
        assert!(id > 0);
        lineage.said(n + 10, &format!("{n}: {}", "я".repeat(400)));
        lineage.end(n + 10, n % 2 == 0, Some(0), NOW + 1000 + u64::from(n));
    }
    assert_eq!(lineage.kin().len(), MOST);
    lineage.save(&path).unwrap();
    let size = std::fs::metadata(&path).unwrap().len();
    assert!(size < 400_000, "{size} bytes for {MOST} entries");
    let (back, read) = Lineage::load(&path, NOW + 2000);
    assert_eq!(read, Read::Whole);
    assert_eq!(back.kin(), lineage.kin());
    assert!(back.kin().iter().all(|kin| kin.name.chars().count() <= MOST_NAME && kin.said.as_deref().is_some_and(|said| said.chars().count() <= MOST_SAID)));
}

// ---- hostile words -------------------------------------------------------------------------------------------------------

#[test]
fn a_name_of_four_hundred_letters_and_a_family_of_emoji_are_cut_whole() {
    let mut lineage = fresh();
    lineage.begin(2, lead(1, "mgr-1"), who(&"я".repeat(400)), NOW);
    assert_eq!(lineage.kin()[0].name, "я".repeat(MOST_NAME));
    // A family is seven chars: forty letters hold five of them and never half of a sixth.
    lineage.begin(3, lead(1, "mgr-1"), who(&FAMILY.repeat(30)), NOW);
    assert_eq!(lineage.kin()[1].name, FAMILY.repeat(5));
}

#[test]
fn every_hostile_text_is_kept_as_a_name_and_as_last_words_without_tearing_a_letter() {
    let mut lineage = fresh();
    for (n, (name, text)) in hostile::texts().into_iter().enumerate() {
        let pane = 10 + n as u32;
        lineage.begin(pane, lead(1, "mgr-1"), who(&text), NOW);
        lineage.said(pane, &text);
        let kin = lineage.kin().iter().find(|kin| kin.pane == pane).unwrap();
        let clean = |text: &str| -> String { text.chars().map(|ch| if ch.is_control() { ' ' } else { ch }).collect() };
        assert!(kin.name.chars().count() <= MOST_NAME && !kin.name.chars().any(char::is_control), "{name}: {:?}", kin.name);
        hostile::assert_whole_start(&clean(&text), &kin.name);
        if let Some(said) = &kin.said {
            assert!(said.chars().count() <= MOST_SAID && !said.chars().any(char::is_control), "{name}: {said:?}");
            // What the secrets left of the text, its first line with something in it: that is what the cut is of.
            let redacted = crate::report::redact(text.trim());
            let first = redacted.lines().map(str::trim).find(|line| !line.is_empty()).unwrap_or_default();
            hostile::assert_whole_start(&clean(first), said.strip_suffix('\u{2026}').unwrap_or(said));
        }
    }
}

#[test]
fn last_words_are_one_line_with_the_secrets_gone_and_cut_to_a_hundred_and_sixty() {
    let mut lineage = fresh();
    lineage.begin(2, lead(1, "mgr-1"), who("a"), NOW);
    lineage.said(2, "\n\n  Pushed the fix.\nSecond line that is not kept");
    assert_eq!(lineage.kin()[0].said.as_deref(), Some("Pushed the fix."));
    lineage.said(2, "   \n  ");
    assert_eq!(lineage.kin()[0].said.as_deref(), Some("Pushed the fix."), "words that say nothing leave what was there");
    lineage.said(2, "token is Bearer abcdefghijklmnopqrstuvwxyz0123456789 and more");
    let said = lineage.kin()[0].said.clone().unwrap();
    assert!(!said.contains("abcdefghijklmnopqrstuvwxyz0123456789"), "{said}");
    lineage.said(2, &"word ".repeat(100));
    let said = lineage.kin()[0].said.clone().unwrap();
    assert_eq!(said.chars().count(), MOST_SAID);
    assert!(said.ends_with('\u{2026}'));
    lineage.said(2, &FAMILY.repeat(100));
    let said = lineage.kin()[0].said.clone().unwrap();
    assert!(said.chars().count() <= MOST_SAID && said.ends_with('\u{2026}'));
    hostile::assert_whole_start(&FAMILY.repeat(100), said.strip_suffix('\u{2026}').unwrap());
    lineage.said(77, "no such pane");
    assert_eq!(lineage.kin().len(), 1);
}

// ---- who is whose --------------------------------------------------------------------------------------------------------

#[test]
fn a_helper_of_another_lead_is_not_found_under_this_one() {
    let mut lineage = fresh();
    lineage.begin(5, lead(1, "mgr-a"), who("a"), NOW);
    lineage.begin(6, lead(2, "mgr-b"), who("b"), NOW);
    lineage.begin(7, lead(1, "mgr-a"), who("still-works"), NOW);
    lineage.end(5, true, None, NOW + 10);
    lineage.end(6, true, None, NOW + 20);
    let names = |found: Vec<&Kin>| found.iter().map(|kin| kin.name.clone()).collect::<Vec<_>>();
    assert_eq!(names(lineage.closed_of(1, Some("mgr-a"), 50)), ["a"], "a helper that works is not a closed one");
    assert_eq!(names(lineage.closed_of(2, Some("mgr-b"), 50)), ["b"]);
    assert_eq!(names(lineage.closed_of(1, None, 50)), ["a"]);
    assert!(lineage.closed_of(3, None, 50).is_empty(), "a pane that started nobody");
    assert!(lineage.closed_of(3, Some("mgr-c"), 50).is_empty(), "a session that started nobody");
    // The same session in another pane is the same Manager, which is what a Manager that came back in a new pane is.
    assert_eq!(names(lineage.closed_of(9, Some("mgr-a"), 50)), ["a"]);
}

#[test]
fn a_pane_number_of_an_earlier_run_means_nothing_and_the_session_is_what_finds_the_manager() {
    let dir = folder();
    let path = dir.join(FILE);
    let mut lineage = fresh();
    lineage.begin(5, lead(1, "mgr-a"), who("fix-ci"), NOW);
    lineage.end(5, true, None, NOW + 10);
    lineage.begin(6, lead(2, "mgr-b"), who("other"), NOW);
    lineage.end(6, true, None, NOW + 11);
    lineage.begin(7, lead(1, "mgr-a"), who("lost-one"), NOW + 12);
    lineage.save(&path).unwrap();
    let (after, _) = Lineage::load(&path, NOW + 100);
    assert_eq!(after.run(), 2);
    // Pane 1 of this run is another pane than pane 1 of the run before: with no session it is nobody's Manager.
    assert!(after.closed_of(1, None, 50).is_empty());
    assert!(after.closed_of(2, None, 50).is_empty());
    // With the agent's session it is the Manager it was, in whatever pane it is.
    let found: Vec<(&str, End)> = after.closed_of(40, Some("mgr-a"), 50).iter().map(|kin| (kin.name.as_str(), kin.ended.unwrap().how)).collect();
    assert_eq!(found, [("lost-one", End::Lost), ("fix-ci", End::Closed)], "the newest end first");
    let other: Vec<&str> = after.closed_of(41, Some("mgr-b"), 50).iter().map(|kin| kin.name.as_str()).collect();
    assert_eq!(other, ["other"], "and the other Manager has its own");
    // The one that is cut at the count says the newest.
    assert_eq!(after.closed_of(40, Some("mgr-a"), 1).len(), 1);
    assert_eq!(after.closed_of(40, Some("mgr-a"), 1)[0].name, "lost-one");
    assert!(after.closed_of(40, Some("mgr-a"), 0).is_empty());
}

#[test]
fn a_pane_that_took_the_place_of_another_keeps_what_was_kept_of_it() {
    let mut lineage = fresh();
    lineage.begin(5, lead(1, "mgr-a"), who("fix-ci"), NOW);
    lineage.begin(6, lead(5, "helper-session"), who("grandchild"), NOW);
    lineage.moved(5, 50);
    assert!(lineage.knows(50) && !lineage.knows(5));
    assert_eq!(lineage.kin()[1].lead.pane, 50, "what it started is started by the new pane");
    lineage.end(50, true, None, NOW + 1);
    assert_eq!(lineage.closed_of(1, None, 5).len(), 1);
    // A pane that was put under another Manager follows it.
    lineage.begin(8, lead(1, "mgr-a"), who("moved"), NOW);
    lineage.moved_under(8, lead(2, "mgr-b"));
    lineage.end(8, true, None, NOW + 2);
    assert_eq!(lineage.closed_of(2, None, 5).len(), 1);
    assert_eq!(lineage.closed_of(1, None, 5).len(), 1);
}

// ---- the way back --------------------------------------------------------------------------------------------------------

#[test]
fn what_starts_a_helper_again_is_the_sessions_panel_line_or_the_cause_why_there_is_none() {
    let kin = |who: Who<'_>| {
        let mut lineage = fresh();
        lineage.begin(2, lead(1, "mgr-1"), who, NOW);
        lineage.kin()[0].clone()
    };
    assert_eq!(kin(who("a")).way_back(), Ok("claude --resume 11111111-aaaa\r".to_string()));
    let codex = Who { agent: Some("codex"), session: Some("0199-abc"), ..who("a") };
    assert_eq!(kin(codex).way_back(), Ok("codex resume 0199-abc\r".to_string()));
    // A Thread goes back as one, run by Cursio as the Sessions panel runs it.
    let thread = kin(Who { thread: true, ..who("a") }).way_back().unwrap();
    assert!(thread.starts_with("\"$CURSIO_BIN\" acp --name \"Claude Code\" --resume 11111111-aaaa -- ") && thread.ends_with('\r'), "{thread}");
    assert_eq!(kin(Who { session: None, ..who("a") }).way_back(), Err(NoWay::Session));
    assert_eq!(kin(Who { agent: None, ..who("a") }).way_back(), Err(NoWay::Agent));
    assert_eq!(kin(Who { agent: Some("Aider"), ..who("a") }).way_back(), Err(NoWay::Agent), "no card knows it");
    // Mended to the new fact (the door of Grok): Grok goes back to a session in its own screen now. Mended again (the door of Hermes Agent): the card with no way back that this line named was
    // Hermes Agent's, and it goes back to a session in its own screen by `--resume` now too, so no card is left with no way back (`NoWay::Resume` stays the answer for a card that gets none, `lineage.rs`).
    assert_eq!(kin(Who { agent: Some("Grok"), ..who("a") }).way_back(), Ok("grok --resume 11111111-aaaa\r".to_string()));
    assert_eq!(kin(Who { agent: Some("Hermes"), ..who("a") }).way_back(), Ok("hermes --resume 11111111-aaaa\r".to_string()));
    // An id that is an option is dropped at the door, so there is no session to go back to.
    assert_eq!(kin(Who { session: Some("--dangerously-skip-permissions"), ..who("a") }).way_back(), Err(NoWay::Session));
    // An entry that is still remembered has its agent's name for a row; one that no card knows has what it called itself.
    assert_eq!(kin(who("a")).agent_name().as_deref(), Some("Claude Code"));
    assert_eq!(kin(Who { agent: Some("Aider"), ..who("a") }).agent_name().as_deref(), Some("Aider"));
    assert_eq!(kin(Who { agent: None, ..who("a") }).agent_name(), None);
}

#[test]
fn a_way_back_that_is_used_takes_the_entry_out_and_gives_it_once() {
    let mut lineage = fresh();
    lineage.begin(5, lead(1, "mgr-a"), who("fix-ci"), NOW);
    lineage.begin(6, lead(2, "mgr-b"), who("other"), NOW);
    lineage.end(5, true, None, NOW + 1);
    lineage.end(6, true, None, NOW + 1);
    let line = "claude --resume 11111111-aaaa\r";
    assert!(lineage.take_way(1, Some("mgr-a"), "claude --resume 22222222-zzzz\r").is_none(), "another line is no way back of its");
    assert!(lineage.take_way(1, Some("mgr-a"), "claude --resume 11111111-aaaa").is_none(), "the line is exactly what is typed, with its Return");
    assert_eq!(lineage.take_way(3, Some("mgr-c"), line).map(|kin| kin.name), None, "a Manager that started nobody is given nothing");
    let taken = lineage.take_way(1, Some("mgr-a"), line).unwrap();
    assert_eq!((taken.name.as_str(), taken.session.as_deref()), ("fix-ci", Some("11111111-aaaa")));
    assert_eq!(lineage.kin().len(), 1, "the other Manager's entry stays, though its line is the same");
    assert!(lineage.take_way(1, Some("mgr-a"), line).is_none(), "once");
    assert!(lineage.closed_of(1, Some("mgr-a"), 5).is_empty());
    // One that works is not taken: only a helper that is over has a way back to take.
    lineage.begin(9, lead(1, "mgr-a"), who("works"), NOW + 5);
    assert!(lineage.take_way(1, Some("mgr-a"), line).is_none());
}

// ---- the Managers --------------------------------------------------------------------------------------------------------

#[test]
fn a_manager_is_marked_by_its_session_and_the_mark_goes_when_it_is_unmarked() {
    let mut lineage = fresh();
    assert!(lineage.mark("mgr-1", Some("Claude Code"), Some("/work/app"), NOW));
    assert!(!lineage.mark("mgr-1", Some("Claude Code"), Some("/work/app"), NOW + 1), "the same word again is nothing new");
    assert!(lineage.mark("mgr-1", None, Some("/work/other"), NOW + 2), "a folder that changed is");
    assert_eq!(lineage.marks().len(), 1);
    assert_eq!(lineage.marks()[0].agent.as_deref(), Some("claude"), "what was said before stays when the new word has none");
    assert!(lineage.is_marked("mgr-1") && !lineage.is_marked("mgr-2"));
    assert!(!lineage.mark("--evil", None, None, NOW), "an option is no session");
    assert!(!lineage.mark("", None, None, NOW));
    assert!(lineage.unmark("mgr-1"));
    assert!(!lineage.unmark("mgr-1"));
    assert!(!lineage.is_marked("mgr-1"));
}

#[test]
fn marks_are_bounded_by_count_and_by_age_as_the_entries_are() {
    let mut lineage = fresh();
    for n in 0..(MOST_MARKS as u64 + 10) {
        lineage.mark(&format!("mgr-{n}"), None, None, NOW + n);
    }
    assert_eq!(lineage.marks().len(), MOST_MARKS);
    assert!(!lineage.is_marked("mgr-0") && lineage.is_marked("mgr-73"), "the oldest went");
    lineage.prune(NOW + 31 * DAY);
    assert!(lineage.marks().is_empty());
}

#[test]
fn the_memory_is_one_writer_whole_and_the_next_start_loses_what_the_last_one_left_open() {
    let dir = folder();
    let path = dir.join(FILE);
    let mut first = Lineage::load(&path, NOW).0;
    first.begin(5, lead(1, "mgr-a"), who("a"), NOW);
    first.save(&path).unwrap();
    // The server was killed with the helper at work; the next one finds it so and says it was lost, and writes that.
    let (second, read) = Lineage::load(&path, NOW + 50);
    assert_eq!((read, second.run()), (Read::Whole, 2));
    assert_eq!(second.kin()[0].ended, Some(Ended { how: End::Lost, at: NOW + 50 }));
    second.save(&path).unwrap();
    let (third, _) = Lineage::load(&path, NOW + 60);
    assert_eq!((third.run(), third.kin()[0].ended), (3, Some(Ended { how: End::Lost, at: NOW + 50 })), "lost once, at the first time it was found so");
}

// ---- the helper that is back ---------------------------------------------------------------------------------------------

#[test]
fn a_helper_that_is_back_in_a_session_takes_the_entry_that_ended_in_it_away_and_nothing_else() {
    let mut lineage = fresh();
    let over = lineage.begin(5, lead(1, "mgr-1"), who("fix-ci"), NOW);
    let other = lineage.begin(6, lead(1, "mgr-1"), Who { session: Some("22222222-bbbb"), ..who("docs") }, NOW);
    // The same id of another agent is another session.
    let codex = lineage.begin(7, lead(1, "mgr-1"), Who { agent: Some("Codex"), ..who("same-id-other-agent") }, NOW);
    for pane in [5, 6, 7] {
        assert!(lineage.end(pane, true, None, NOW + 60));
    }
    assert_eq!(lineage.kin().len(), 3);
    // The session of the first comes back in a pane with a new number, whoever typed the line.
    let back = lineage.begin(8, lead(1, "mgr-1"), who("fix-ci"), NOW + 120);
    assert_eq!(lineage.supersede(8), 1, "the one entry that ended in that session of that agent");
    let ids: Vec<u64> = lineage.kin().iter().map(|kin| kin.id).collect();
    assert!(!ids.contains(&over), "the helper that is back is no row to bring back");
    assert!(ids.contains(&other) && ids.contains(&codex) && ids.contains(&back), "nothing else went: {ids:?}");
    assert_eq!(lineage.supersede(8), 0, "nothing more to take");
    assert_eq!(lineage.supersede(99), 0, "a pane that is no helper takes nothing");
    // A helper that has said no session takes nothing: there is no session to be the same as.
    let blank = lineage.begin(9, lead(1, "mgr-1"), Who { session: None, ..who("blank") }, NOW + 130);
    assert_eq!(lineage.supersede(9), 0);
    assert!(lineage.kin().iter().any(|kin| kin.id == blank));
}

#[test]
fn an_agent_in_a_pane_with_no_entry_takes_away_the_entries_that_ended_in_the_session_it_works_in_and_nothing_else() {
    let mut lineage = fresh();
    let over = lineage.begin(5, lead(1, "mgr-1"), who("fix-ci"), NOW);
    let other = lineage.begin(6, lead(1, "mgr-1"), Who { session: Some("22222222-bbbb"), ..who("docs") }, NOW);
    let codex = lineage.begin(7, lead(1, "mgr-1"), Who { agent: Some("Codex"), ..who("same-id-other-agent") }, NOW);
    let working = lineage.begin(8, lead(1, "mgr-1"), Who { session: Some("33333333-cccc"), ..who("works-on") }, NOW);
    for pane in [5, 6, 7] {
        assert!(lineage.end(pane, true, None, NOW + 60));
    }
    // The agent is called by its name as a hook says it, the entry has the key of its card: they are the same agent.
    assert!(!lineage.knows(30));
    assert_eq!(lineage.supersede_session("Claude Code", "11111111-aaaa"), 1, "the one entry of that agent that ended in that session");
    let ids: Vec<u64> = lineage.kin().iter().map(|kin| kin.id).collect();
    assert!(!ids.contains(&over) && ids.contains(&other) && ids.contains(&codex) && ids.contains(&working), "{ids:?}");
    assert_eq!(lineage.supersede_session("claude", "11111111-aaaa"), 0, "nothing more to take");
    // One that works is not taken, however its session is said; a word that is no session takes nothing.
    assert_eq!(lineage.supersede_session("claude", "33333333-cccc"), 0);
    for bad in ["", "a b", "x;rm -rf /"] {
        assert_eq!(lineage.supersede_session("claude", bad), 0, "{bad:?}");
    }
    assert_eq!(lineage.kin().len(), 3);
}

#[test]
fn a_session_id_is_kept_when_it_can_be_typed_after_resume_and_is_no_longer_than_agents_write_them() {
    for good in ["11111111-aaaa", "ses_2b7c0d5e1ffeY7", "a"] {
        assert!(keeps_session(good), "{good}");
    }
    let long = "a".repeat(MOST_SESSION + 1);
    for bad in ["", "a b", "--resume", "x;rm -rf /", "a\nb", "id'quoted", long.as_str()] {
        assert!(!keeps_session(bad), "{bad:?}");
    }
    assert!(keeps_session(&"a".repeat(MOST_SESSION)), "as long as it is let be");
}

// ---- the helper that was lost at work ------------------------------------------------------------------------------------

#[test]
fn a_helper_is_at_work_only_while_it_is_open_and_only_a_change_is_news() {
    let mut lineage = fresh();
    lineage.begin(5, lead(1, "mgr-a"), who("fix-ci"), NOW);
    assert!(!lineage.kin()[0].busy, "a helper that has said nothing was not at work, as far as is known");
    assert!(lineage.at_work(5, true));
    assert!(!lineage.at_work(5, true), "the same is no news");
    assert!(lineage.at_work(5, false));
    assert!(!lineage.at_work(9, true), "no such pane");
    assert!(lineage.at_work(5, true));
    lineage.end(5, true, None, NOW + 1);
    assert!(!lineage.at_work(5, false), "a helper that is over keeps what it was doing when it ended");
    assert!(lineage.kin()[0].busy);
}

#[test]
fn a_helper_lost_while_it_worked_is_owed_to_its_manager_once_and_the_others_are_not() {
    let dir = folder();
    let path = dir.join(FILE);
    let mut first = Lineage::load(&path, NOW).0;
    first.begin(5, lead(1, "mgr-a"), who("at-work"), NOW);
    first.begin(6, lead(1, "mgr-a"), who("had-said-done"), NOW);
    first.begin(7, lead(1, "mgr-a"), who("never-spoke"), NOW);
    first.begin(8, lead(2, "mgr-b"), who("another-managers"), NOW + 1);
    first.begin(9, lead(1, "mgr-a"), who("closed"), NOW + 2);
    first.begin(10, lead(1, "mgr-a"), who("also-at-work"), NOW + 3);
    for pane in [5, 6, 8, 9, 10] {
        assert!(first.at_work(pane, true));
    }
    assert!(first.at_work(6, false));
    assert!(first.end(9, true, None, NOW + 5));
    first.save(&path).unwrap();
    // The server was killed with them open; the next one finds the open ones lost.
    let (mut second, _) = Lineage::load(&path, NOW + 50);
    let names = |found: Vec<&Kin>| found.iter().map(|kin| kin.name.clone()).collect::<Vec<_>>();
    assert_eq!(names(second.lost_unheard(1, Some("mgr-a"))), ["at-work", "also-at-work"], "the ones that were at work, the oldest first");
    assert_eq!(names(second.lost_unheard(2, Some("mgr-b"))), ["another-managers"], "each Manager has its own");
    assert!(second.lost_unheard(3, None).is_empty(), "a pane that started nobody");
    assert!(second.lost_unheard(1, None).is_empty(), "a pane number of the run before means nothing without the session");
    assert_eq!(names(second.lost_unheard(40, Some("mgr-a"))), ["at-work", "also-at-work"], "the session finds the Manager in whatever pane it is");
    // Told once: what was told is remembered, also by the next start.
    let ids: Vec<u64> = second.lost_unheard(1, Some("mgr-a")).iter().map(|kin| kin.id).collect();
    assert!(second.heard_ending(&ids));
    assert!(second.lost_unheard(1, Some("mgr-a")).is_empty());
    assert!(!second.heard_ending(&ids), "nothing changed the second time");
    assert!(!second.heard_ending(&[]) && !second.heard_ending(&[u64::MAX]), "nothing to tell, and no such helper");
    assert_eq!(names(second.lost_unheard(2, Some("mgr-b"))), ["another-managers"], "the other Manager's is still owed");
    second.save(&path).unwrap();
    let (third, _) = Lineage::load(&path, NOW + 60);
    assert!(third.lost_unheard(1, Some("mgr-a")).is_empty());
    assert_eq!(names(third.lost_unheard(2, Some("mgr-b"))), ["another-managers"]);
}
