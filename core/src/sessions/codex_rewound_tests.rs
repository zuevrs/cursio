//! A Codex thread that went on in a second rollout file, `rollout-<time>-<thread>_<rollout>.jsonl`, after it was rewound: the thread is the first
//! file up to the line its `history_base` names and then the second. It is found by its id, handed over and searched as that, and listed as ONE row.
//! The pair is made up in the shape of the one that was seen (`codex_fixture::put_rewound`).

use super::codex_fixture::{self as fx, Fixture, PROJECT, SECOND_ROLLOUT};
use super::*;
use crate::handoff::{self, Origin};
use crate::session_index;

fn rows_of<'a>(found: &'a [Past], id: &str) -> Vec<&'a Past> {
    found.iter().filter(|past| past.id == id).collect()
}

#[test]
fn a_file_belongs_to_a_thread_by_its_name_whether_it_is_the_one_it_began_in_or_the_one_it_went_on_in() {
    let id = "0192e3a1-aaaa-7000-8000-000000000001";
    let reach = Reach::one(id);
    for stem in [format!("rollout-2026-09-10T10-00-00-{id}"), format!("rollout-2026-09-12T10-00-00-{id}_{SECOND_ROLLOUT}")] {
        assert!(codex::is_of_thread(reach, &stem), "{stem}");
    }
    for stem in [
        // Another thread; one whose id only ends with this one's; one that goes on as another thread's second file and has this id for its rollout.
        "rollout-2026-09-10T10-00-00-0192e3a1-bbbb-7000-8000-000000000001".to_string(),
        format!("rollout-2026-09-10T10-00-00-x{id}"),
        format!("rollout-2026-09-10T10-00-00-{SECOND_ROLLOUT}_{id}"),
        format!("rollout-2026-09-12T10-00-00-{id}x_{SECOND_ROLLOUT}"),
        // Nothing after the underscore is no second file.
        format!("rollout-2026-09-12T10-00-00-{id}_"),
    ] {
        assert!(!codex::is_of_thread(reach, &stem), "{stem}");
    }
    // Everything is a file of a listing that asks for no thread in particular.
    assert!(codex::is_of_thread(Reach::ALL, "rollout-anything"));
}

#[test]
fn a_thread_that_went_on_in_a_second_file_is_found_by_its_id_and_the_newest_file_is_the_one_read() {
    let fixture = Fixture::new("rewound-find");
    let pair = fx::put_rewound(&fixture.home, fixture.now);
    let homes = fixture.homes();
    // By the id alone, wherever the agent filed it.
    let found = filed::anywhere(Product::Codex, &homes, pair.id).expect("the thread is found by its id");
    assert_eq!((found.id.as_str(), found.file.as_deref()), (pair.id, Some(pair.second.as_path())));
    // By the id among the folders of the project, as a Thread that goes back to it asks.
    let listed = codex_sessions(&[PathBuf::from(PROJECT)], &fixture.home, fixture.now, true, Reach::one(pair.id));
    assert_eq!(listed.iter().map(|past| (past.id.as_str(), past.file.as_deref())).collect::<Vec<_>>(), [(pair.id, Some(pair.second.as_path()))]);
    // Another thread's id finds nothing in the pair, and this one finds nothing else.
    assert!(codex_sessions(&[PathBuf::from(PROJECT)], &fixture.home, fixture.now, true, Reach::one("rw")).is_empty());
}

#[test]
fn a_thread_that_went_on_in_a_second_file_is_one_row_titled_from_the_first() {
    let fixture = Fixture::new("rewound-list");
    let pair = fx::put_rewound(&fixture.home, fixture.now);
    let homes = fixture.homes();
    let newest = std::fs::metadata(&pair.second).unwrap().modified().unwrap();
    for (what, found) in [
        ("the project's", earlier(Path::new(PROJECT), &homes, 50, fixture.now)),
        ("every folder's", all_codex(&fixture.home, 50, None, fixture.now)),
    ] {
        let rows = rows_of(&found, pair.id);
        assert_eq!(rows.len(), 1, "{what}: {:?}", found.iter().map(|past| (&past.id, &past.title)).collect::<Vec<_>>());
        let row = rows[0];
        // What it was asked first is in the first file; the second was asked something else; the row goes back to the file that goes on.
        assert_eq!((row.title.as_str(), row.named, row.cwd.as_path()), ("plant the sunflowers", false, Path::new(PROJECT)), "{what}");
        assert_eq!((row.file.as_deref(), row.at), (Some(pair.second.as_path()), newest), "{what}");
        assert!(!row.archived);
    }
    // The sessions that are not a pair are as many rows as they were.
    assert_eq!(earlier(Path::new(PROJECT), &homes, 50, fixture.now).len(), 6);
}

#[test]
fn a_thread_whose_first_file_is_older_than_the_window_is_still_titled_from_it() {
    let fixture = Fixture::new("rewound-window");
    let pair = fx::put_rewound(&fixture.home, fixture.now);
    // The first file is five days old and the second three: a window of four days lets the second in and keeps the first out.
    let found = all_codex(&fixture.home, 50, Some(std::time::Duration::from_secs(4 * 24 * 3600)), fixture.now);
    let rows = rows_of(&found, pair.id);
    assert_eq!(rows.len(), 1, "{:?}", found.iter().map(|past| (&past.id, &past.title)).collect::<Vec<_>>());
    assert_eq!((rows[0].title.as_str(), rows[0].file.as_deref()), ("plant the sunflowers", Some(pair.second.as_path())));
}

#[test]
fn a_thread_that_is_being_written_to_in_its_second_file_is_not_listed_by_its_first() {
    let fixture = Fixture::new("rewound-going");
    let pair = fx::put_rewound(&fixture.home, fixture.now);
    // The second file is being written to: the thread is going on, and the first file does not make it a row of an earlier session.
    std::fs::File::options().write(true).open(&pair.second).unwrap().set_modified(fixture.now).unwrap();
    let found = earlier(Path::new(PROJECT), &fixture.homes(), 50, fixture.now);
    assert!(rows_of(&found, pair.id).is_empty(), "{:?}", found.iter().map(|past| &past.id).collect::<Vec<_>>());
    // A Thread that asks for the session it is in is told of it, and of its newest file.
    let going = codex_sessions(&[PathBuf::from(PROJECT)], &fixture.home, fixture.now, true, Reach::one(pair.id));
    assert_eq!(going.iter().map(|past| past.file.as_deref()).collect::<Vec<_>>(), [Some(pair.second.as_path())]);
}

#[test]
fn the_hand_over_of_a_thread_that_went_on_in_a_second_file_has_the_first_up_to_the_rewind_and_then_the_second() {
    let fixture = Fixture::new("rewound-handoff");
    let pair = fx::put_rewound(&fixture.home, fixture.now);
    let brief = handoff::read_file(Product::Codex, &pair.second, Origin::default(), &[]).unwrap();
    // The lines before the offset, then the new ones; what the rewind took away is not in it.
    assert_eq!(brief.asked, ["plant the sunflowers", "water the sunflowers", "plant the tulips"]);
    assert_eq!(brief.last, "The tulips are in.");
    // The rows of the project's list: the same thread, a row for each thing said (the answers and the questions).
    let rows = handoff::read_rows(Product::Codex, &pair.second, PROJECT, 50).unwrap();
    assert_eq!((rows.total, rows.asks), (6, 3));
    assert!(!rows.last.contains(&handoff::Row::Person("dig up the sunflowers".into())));
    // Read by its own path, the first file is what it is: the lines that were kept and the ones that were taken away.
    let first = handoff::read_file(Product::Codex, &pair.first, Origin::default(), &[]).unwrap();
    assert_eq!(first.asked, ["plant the sunflowers", "water the sunflowers", "dig up the sunflowers"]);
    assert_eq!(pair.kept_lines, 8);
}

#[test]
fn the_search_of_a_thread_that_went_on_in_a_second_file_reads_both_and_not_what_was_taken_away() {
    let fixture = Fixture::new("rewound-search");
    let pair = fx::put_rewound(&fixture.home, fixture.now);
    let said = session_index::read_messages(Product::Codex, &pair.second).unwrap();
    let words: Vec<&str> = said.iter().map(|said| &*said.text).collect();
    assert_eq!(
        words,
        ["plant the sunflowers", "The sunflowers are planted.", "water the sunflowers", "The sunflowers are watered.", "plant the tulips", "The tulips are in."]
    );
}

#[test]
fn what_a_thread_that_went_on_in_a_second_file_used_is_what_both_of_its_files_used() {
    let fixture = Fixture::new("rewound-spend");
    let pair = fx::put_rewound(&fixture.home, fixture.now);
    let found = earlier(Path::new(PROJECT), &fixture.homes(), 50, fixture.now);
    let row = rows_of(&found, pair.id)[0];
    // The first file's last total came after the part that was taken away: those turns were paid for all the same. 1,700 and 450 tokens.
    assert_eq!(digest(row).unwrap().usage.map(Usage::total), Some(1_700 + 450));
    // The file of each, read by its own path, is what it used alone.
    assert_eq!(digest(&Past { file: Some(pair.first.clone()), ..row.clone() }).unwrap().usage.map(Usage::total), Some(1_700));
}

/// The second file with its `history_base` made to say `thread` and `offset`, written again as it was last written.
fn based_on(pair: &fx::Rewound, thread: &str, offset: u64) {
    let before = std::fs::metadata(&pair.second).unwrap().modified().unwrap();
    let text = std::fs::read_to_string(&pair.second).unwrap();
    let mut lines: Vec<String> = text.lines().map(str::to_string).collect();
    let mut meta: Value = serde_json::from_str(&lines[0]).unwrap();
    meta["payload"]["history_base"] = serde_json::json!({"end_byte_offset": offset, "end_ordinal_exclusive": 8, "thread_id": thread});
    lines[0] = meta.to_string();
    let text: String = lines.iter().map(|line| format!("{line}\n")).collect();
    std::fs::write(&pair.second, text).unwrap();
    std::fs::File::options().write(true).open(&pair.second).unwrap().set_modified(before).unwrap();
}

#[test]
fn a_second_file_is_read_with_the_first_only_where_its_base_is_a_line_of_a_file_of_its_own_thread() {
    let fixture = Fixture::new("rewound-base");
    let pair = fx::put_rewound(&fixture.home, fixture.now);
    let read = |file: &Path| handoff::read_file(Product::Codex, file, Origin::default(), &[]).unwrap().asked;
    let (together, alone) = (["plant the sunflowers", "water the sunflowers", "plant the tulips"], ["plant the tulips"]);
    assert_eq!(read(&pair.second), together);
    // The offset the base names is the end of a line of the first file, and the first file is the longer: the control of what follows.
    based_on(&pair, pair.id, pair.kept);
    assert_eq!(read(&pair.second), together);
    // A thread that no file has, and another thread's file: the first of them is nobody's base, the second is not this thread's.
    based_on(&pair, "no-such-thread", pair.kept);
    assert_eq!(read(&pair.second), alone);
    based_on(&pair, "rw", pair.kept);
    assert_eq!(read(&pair.second), alone);
    // Not the end of a line, nothing of the first file, beyond its end, and what is no number: the second file is read alone.
    for offset in [pair.kept - 1, pair.kept + 1, 0, std::fs::metadata(&pair.first).unwrap().len() + 1, u64::MAX] {
        based_on(&pair, pair.id, offset);
        assert_eq!(read(&pair.second), alone, "{offset}");
    }
    // The end of the first file is the end of a line too, and then the whole of it is the thread's.
    based_on(&pair, pair.id, std::fs::metadata(&pair.first).unwrap().len());
    assert_eq!(read(&pair.second), ["plant the sunflowers", "water the sunflowers", "dig up the sunflowers", "plant the tulips"]);
}

#[test]
fn a_second_file_whose_first_file_is_gone_or_is_not_what_it_names_is_read_alone_and_is_one_row() {
    let fixture = Fixture::new("rewound-lying");
    let pair = fx::put_rewound(&fixture.home, fixture.now);
    let homes = fixture.homes();
    let read = |file: &Path| handoff::read_file(Product::Codex, file, Origin::default(), &[]).unwrap().asked;
    let alone = ["plant the tulips"];
    // The first file is shorter than the offset says: a file that was cut, or the wrong one.
    let before = std::fs::metadata(&pair.first).unwrap().modified().unwrap();
    std::fs::write(&pair.first, "{}\n").unwrap();
    std::fs::File::options().write(true).open(&pair.first).unwrap().set_modified(before).unwrap();
    assert_eq!(read(&pair.second), alone);
    assert_eq!(session_index::read_messages(Product::Codex, &pair.second).unwrap().len(), 2);
    // As long as it was, and with no end of a line where the offset says there is one.
    std::fs::write(&pair.first, vec![b'x'; pair.kept as usize + 100]).unwrap();
    assert_eq!(read(&pair.second), alone);
    // Gone: the second file is what there is, and the row is titled from what it was asked.
    std::fs::remove_file(&pair.first).unwrap();
    assert_eq!(read(&pair.second), alone);
    let found = earlier(Path::new(PROJECT), &homes, 50, fixture.now);
    let rows: Vec<_> = rows_of(&found, pair.id).iter().map(|row| (row.title.as_str(), row.file.as_deref())).collect();
    assert_eq!(rows, [("plant the tulips", Some(pair.second.as_path()))]);
}
