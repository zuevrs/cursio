//! `chat_kept`: the rows above a session are put in a file by the session's id, read back as they were, cut by their caps from the oldest, and a
//! file that does not belong, or is not a file of this kind, is no file. Every file is in a folder of the test's own.

use super::*;
use crate::handoff::CONTINUED;
use crate::testkit::scratch::Scratch;

fn user(text: &str) -> Item {
    Item::User { text: text.to_string(), queued: false, files: Vec::new() }
}

fn said(text: &str) -> Item {
    Item::Said(text.to_string())
}

fn footer() -> Item {
    Item::Footer { how: How::Fine, words: "Everything".to_string(), secs: 4 }
}

fn note(text: &str) -> Item {
    Item::Note { text: text.to_string(), bad: false }
}

/// Three agents' rows as a Thread that went on twice keeps them.
fn three_agents() -> Kept {
    Kept {
        pointer: None,
        stale: None, carried: Vec::new(),
        title: Some("Count the pelicans".to_string()),
        rows: vec![
            (user("How many pelicans are there?"), "Claude Code".to_string()),
            (said("Seven."), "Claude Code".to_string()),
            (footer(), "Claude Code".to_string()),
            (note(&format!("{CONTINUED}Codex \u{b7} Everything")), "Claude Code".to_string()),
            (user("And now?"), "Codex".to_string()),
            (said("Eight."), "Codex".to_string()),
            (Item::Checkpoint { turn: 2, scope: "all".to_string(), root: "/tmp/p".to_string(), files: 3 }, "Codex".to_string()),
        ],
    }
}

fn plain_files(folder: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(folder).map(|dir| dir.flatten().map(|entry| entry.file_name().to_string_lossy().into_owned()).collect()).unwrap_or_default();
    names.sort();
    names
}

#[test]
fn the_rows_come_back_as_they_were_with_their_agents_and_the_title() {
    let scratch = Scratch::new("kept-round");
    let folder = scratch.create();
    let kept = three_agents();
    save_in(folder, "abc-123", &kept, MOST_FILES).unwrap();
    assert_eq!(load_in(folder, "abc-123"), Some(kept));
    assert_eq!(plain_files(folder), vec!["abc-123.json".to_string()], "one file, and nothing left beside it");
}

#[test]
fn the_pointer_that_waits_for_the_next_message_and_an_undo_that_was_said_come_back_with_the_rows() {
    let scratch = Scratch::new("kept-pointer");
    let folder = scratch.create();
    let mut kept = three_agents();
    kept.pointer = Some("You are continuing work that was started in Codex, in `/w`.".to_string());
    kept.rows.push((
        Item::Undone { turn: 2, scope: "all".to_string(), again: false, words: "Undid 3 files".to_string(), root: "/tmp/p".to_string(), around: None },
        "Codex".to_string(),
    ));
    save_in(folder, "waits", &kept, MOST_FILES).unwrap();
    assert_eq!(load_in(folder, "waits"), Some(kept.clone()), "the words that wait and the line of the undo are in the file");
    // The way back that an undo held is not kept: it comes back as the line of words, as an undo that was taken back is.
    let mut with_way = kept.clone();
    with_way.rows.pop();
    with_way.rows.push((
        Item::Undone { turn: 3, scope: "all".to_string(), again: true, words: "Brought 1 file back".to_string(), root: "/tmp/p".to_string(), around: None },
        "Codex".to_string(),
    ));
    save_in(folder, "again", &with_way, MOST_FILES).unwrap();
    assert_eq!(load_in(folder, "again"), Some(with_way));
    // A file with no words that wait says none (a file of an older build has no field for them).
    save_in(folder, "plain", &three_agents(), MOST_FILES).unwrap();
    assert_eq!(load_in(folder, "plain").and_then(|kept| kept.pointer), None);
}

#[test]
fn a_user_row_keeps_its_files_and_every_hostile_text_survives_the_file() {
    let scratch = Scratch::new("kept-hostile");
    let folder = scratch.create();
    let mut rows = vec![(Item::User { text: "look at this".to_string(), queued: false, files: vec!["/tmp/a b.png".to_string(), "\u{65e5}\u{672c}.txt".to_string()] }, "Claude Code".to_string())];
    for (_, text) in crate::testkit::hostile::texts() {
        rows.push((said(&text), "Codex".to_string()));
        rows.push((user(&text), "omp".to_string()));
    }
    let kept = Kept { pointer: None, stale: None, carried: Vec::new(), title: Some("\u{1f469}\u{200d}\u{1f4bb} \"quoted\" \\ title".to_string()), rows };
    save_in(folder, "hostile", &kept, MOST_FILES).unwrap();
    assert_eq!(load_in(folder, "hostile"), Some(kept));
}

#[test]
fn a_helpers_report_is_kept_as_the_quiet_line_it_was_before_it_had_a_row_and_a_failure_is_not_kept_as_before() {
    use crate::wire::AgentState;
    let report = |state, said: &str| Item::Report { task_key: None, pane: 4, name: "builder".to_string(), state, said: said.to_string() };
    let Some(Mirror::Note { text }) = Mirror::of(&report(AgentState::Done, "Settings page written")) else { panic!("a report of an end that went well is a kept note") };
    assert_eq!(Some(text), crate::manager::wake_note("builder", AgentState::Done, Some("Settings page written")));
    assert!(Mirror::of(&report(AgentState::Error, "Build failed")).is_none(), "the red note of a failure was never kept, and neither is its row");
}

#[test]
fn task_results_do_not_follow_an_agent_switch_as_unkeyed_notes() {
    let row = Item::Report {
        task_key: Some("review-r4".into()), pane: 0, name: "Review".into(),
        state: crate::wire::AgentState::Done, said: "One dependency changed.".into(),
    };
    assert!(Mirror::of(&row).is_none());
}

#[test]
fn what_belongs_to_the_session_that_made_it_is_not_kept() {
    let scratch = Scratch::new("kept-kinds");
    let folder = scratch.create();
    let kept = Kept {
        pointer: None,
        stale: None, carried: Vec::new(),
        title: None,
        rows: vec![
            (user("go"), "Claude Code".to_string()),
            (Item::Thought("hmm".to_string()), "Claude Code".to_string()),
            (Item::User { text: "waits".to_string(), queued: true, files: Vec::new() }, "Claude Code".to_string()),
            (Item::Note { text: "no network".to_string(), bad: true }, "Claude Code".to_string()),
            (said("done"), "Claude Code".to_string()),
        ],
    };
    save_in(folder, "kinds", &kept, MOST_FILES).unwrap();
    let back = load_in(folder, "kinds").unwrap();
    assert_eq!(back.rows.iter().map(|(item, _)| item.clone()).collect::<Vec<_>>(), vec![user("go"), said("done")]);
}

#[test]
fn the_caps_cut_the_oldest_rows_and_the_thread_says_so_once_at_its_top() {
    let kept = Kept { pointer: None, stale: None, carried: Vec::new(), title: Some("T".to_string()), rows: (0..10).map(|n| (said(&format!("row {n}")), "Codex".to_string())).collect() };
    let by_rows = kept.capped_to(4, usize::MAX);
    assert_eq!(by_rows.rows.len(), 5, "the note and the newest four");
    assert_eq!(by_rows.rows[0].0, note(CUT_NOTE));
    assert_eq!(by_rows.rows[1].0, said("row 6"));
    assert_eq!(by_rows.rows[4].0, said("row 9"));
    assert_eq!(by_rows.title.as_deref(), Some("T"));
    // Each row is five bytes: a room of 12 bytes takes the newest two.
    let by_bytes = kept.capped_to(usize::MAX, 12);
    assert_eq!(by_bytes.rows.len(), 3);
    assert_eq!(by_bytes.rows[1].0, said("row 8"));
    // A row that alone is over the room is not kept, and nothing older than it is either (a Thread is not made of pieces that skip a row).
    let big = Kept { pointer: None, stale: None, carried: Vec::new(), title: None, rows: vec![(said("old"), "A".to_string()), (said(&"x".repeat(100)), "A".to_string()), (said("new"), "A".to_string())] };
    let by_big = big.capped_to(usize::MAX, 50);
    assert_eq!(by_big.rows.iter().map(|(item, _)| item.clone()).collect::<Vec<_>>(), vec![note(CUT_NOTE), said("new")]);
    // Within the caps nothing is cut and no note is made; a second cut does not pile a second note.
    assert_eq!(kept.capped_to(10, usize::MAX), kept);
    assert_eq!(by_rows.capped_to(4, usize::MAX).rows.len(), 5, "a note that is there is not made again");
    const { assert!(MOST_ROWS >= 1_000 && MOST_BYTES >= 1024 * 1024, "the caps are several days of one Thread, not a handful of rows") };
}

#[test]
fn a_file_that_is_cut_by_the_caps_is_read_back_cut_too() {
    let scratch = Scratch::new("kept-cut");
    let folder = scratch.create();
    let rows = (0..MOST_ROWS + 30).map(|n| (said(&format!("row {n}")), "Codex".to_string())).collect();
    save_in(folder, "long", &Kept { pointer: None, stale: None, carried: Vec::new(), title: None, rows }, MOST_FILES).unwrap();
    let back = load_in(folder, "long").unwrap();
    assert_eq!(back.rows.len(), MOST_ROWS + 1);
    assert_eq!(back.rows[0].0, note(CUT_NOTE));
    assert_eq!(back.rows.last().unwrap().0, said(&format!("row {}", MOST_ROWS + 29)));
}

#[test]
fn a_file_of_another_session_or_another_version_or_none_is_no_file() {
    let scratch = Scratch::new("kept-foreign");
    let folder = scratch.create();
    save_in(folder, "mine", &three_agents(), MOST_FILES).unwrap();
    // The same file under another session's name says it is another session's.
    std::fs::copy(folder.join("mine.json"), folder.join("theirs.json")).unwrap();
    assert_eq!(load_in(folder, "theirs"), None);
    assert_eq!(load_in(folder, "none-at-all"), None);
    assert!(folder.join("theirs.json").exists(), "a file of another session is left where it is");
    // A newer build's file stays as it is, and so does one of a version nobody wrote.
    let text = std::fs::read_to_string(folder.join("mine.json")).unwrap().replace("\"version\":1", "\"version\":2");
    std::fs::write(folder.join("mine.json"), &text).unwrap();
    assert_eq!(load_in(folder, "mine"), None);
    assert_eq!(std::fs::read_to_string(folder.join("mine.json")).unwrap(), text, "a newer file is not touched");
}

#[test]
fn a_file_that_cannot_be_read_is_put_aside_and_the_thread_shows_what_the_session_holds() {
    let scratch = Scratch::new("kept-garbled");
    let folder = scratch.create();
    for (session, bytes) in [("cut", &b"{\"version\":1,\"session\":\"cut\",\"rows\":[{\"by\":"[..]), ("empty", &b""[..]), ("list", &b"[1,2,3]"[..]), ("binary", &[0u8, 159, 146, 150][..])] {
        std::fs::write(folder.join(format!("{session}.json")), bytes).unwrap();
        assert_eq!(load_in(folder, session), None, "{session}");
        assert!(!folder.join(format!("{session}.json")).exists(), "{session}: the file that cannot be read is moved beside itself");
        assert!(folder.join(format!("{session}.json.bad")).exists(), "{session}: and kept");
    }
    // A file of the folder that is not a file at all (a folder in its place) is no file, and nothing breaks.
    std::fs::create_dir_all(folder.join("dir.json")).unwrap();
    assert_eq!(load_in(folder, "dir"), None);
}

#[test]
fn an_id_that_cannot_be_the_name_of_a_file_makes_nothing_and_finds_nothing() {
    let scratch = Scratch::new("kept-names");
    let folder = scratch.create();
    for session in ["", "-x", "../x", "a/b", "a b", "x.y", &"s".repeat(201), "\u{65e5}\u{672c}"] {
        save_in(folder, session, &three_agents(), MOST_FILES).unwrap();
        assert_eq!(load_in(folder, session), None, "{session:?}");
    }
    assert!(plain_files(folder).is_empty(), "nothing was written for any of them, and nothing outside the folder");
}

#[test]
fn rows_that_are_none_make_no_file() {
    let scratch = Scratch::new("kept-empty");
    let folder = scratch.create();
    save_in(folder, "none", &Kept { pointer: None, stale: None, carried: Vec::new(), title: Some("T".to_string()), rows: Vec::new() }, MOST_FILES).unwrap();
    assert!(plain_files(folder).is_empty());
}

#[test]
fn the_folder_keeps_the_newest_files_and_lets_the_oldest_go() {
    let scratch = Scratch::new("kept-prune");
    let folder = scratch.create();
    let now = std::time::SystemTime::now();
    for (n, name) in ["a", "b", "c", "d", "e"].into_iter().enumerate() {
        save_in(folder, name, &three_agents(), 100).unwrap();
        let file = std::fs::File::options().write(true).open(folder.join(format!("{name}.json"))).unwrap();
        file.set_modified(now - std::time::Duration::from_secs(1000 - n as u64 * 100)).unwrap();
    }
    save_in(folder, "f", &three_agents(), 3).unwrap();
    assert_eq!(plain_files(folder), vec!["d.json".to_string(), "e.json".to_string(), "f.json".to_string()], "the newest three, the one just written among them");
}

#[test]
fn a_session_that_is_closed_for_good_is_forgotten_by_its_id() {
    let session = format!("forget-{}", std::process::id());
    save(&session, &three_agents()).unwrap();
    assert!(load(&session).is_some());
    forget(&session);
    assert_eq!(load(&session), None);
    forget(&session);
    forget("../not-a-name");
}

#[test]
fn a_card_that_an_older_build_filed_twice_comes_back_once_and_another_hops_card_stays() {
    use crate::handoff::{first_prompt, Where};
    let scratch = Scratch::new("kept-twice");
    let folder = scratch.create();
    let one = first_prompt("Claude Code", "/work/app", Where::File(Path::new("/tmp/handoff-one.md")));
    let two = first_prompt("Codex", "/work/app", Where::File(Path::new("/tmp/handoff-two.md")));
    let by = |agent: &str, item: Item| (item, agent.to_string());
    let filed = Kept {
        pointer: None,
        stale: None, carried: Vec::new(),
        title: None,
        rows: vec![
            by("Claude Code", user("what is two plus two")),
            by("Claude Code", said("Four.")),
            by("Codex", note(&format!("{CONTINUED}Codex \u{b7} Everything"))),
            by("Codex", user(&one)),
            by("Codex", note("Codex does not take tools at an address")),
            by("Codex", user(&one)),
            by("Codex", user("and times three")),
            by("Codex", said("Twelve.")),
            by("OpenCode", note(&format!("{CONTINUED}OpenCode \u{b7} Everything"))),
            by("OpenCode", user(&two)),
        ],
    };
    save_in(folder, "abc-twice", &filed, MOST_FILES).unwrap();
    let back = load_in(folder, "abc-twice").expect("the file is read");
    let pointers: Vec<&str> = back.rows.iter().filter_map(|(item, _)| match item { Item::User { text, .. } if crate::handoff::carried_from(text).is_some() => Some(text.as_str()), _ => None }).collect();
    assert_eq!(pointers, [one.as_str(), two.as_str()], "one card for each hop");
    assert_eq!(back.rows.len(), filed.rows.len() - 1, "and only the second of the two equal cards went");
    // The person's own words that are the same twice are not cards: nothing of them is touched.
    let words = Kept { pointer: None, stale: None, carried: Vec::new(), title: None, rows: vec![by("Claude Code", user("again")), by("Claude Code", said("Done.")), by("Claude Code", user("again"))] };
    assert_eq!(words.clone().without_repeated_cards(), words);
}

#[test]
fn the_name_that_the_window_let_go_of_is_filed_and_comes_back_and_a_file_without_it_reads_as_none() {
    let scratch = Scratch::new("kept-stale");
    let folder = scratch.create();
    // `build258`: the name that the agent told before the person spoke, and the window let go of, goes into the file with the rows (`Across::stale`).
    let mut kept = three_agents();
    kept.stale = Some("Quadrupling".to_string());
    save_in(folder, "stale-a", &kept, MOST_FILES).unwrap();
    assert_eq!(load_in(folder, "stale-a").expect("the file is read").stale.as_deref(), Some("Quadrupling"), "the name comes back with the rows");
    assert_eq!(kept.capped().stale.as_deref(), Some("Quadrupling"), "the caps cut rows, never the name");
    // A file that an earlier build wrote has no such word: it reads as none, and a file that has it is still a file of version 1 to a build that does not know it.
    save_in(folder, "stale-b", &three_agents(), MOST_FILES).unwrap();
    let text = std::fs::read_to_string(folder.join("stale-b.json")).unwrap();
    assert!(!text.contains("\"stale\""), "no key of it where there is none: {text}");
    assert_eq!(load_in(folder, "stale-b").expect("the file is read").stale, None);
}
