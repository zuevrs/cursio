//! The table of `hermes sessions list --source cli` and what is made of it: read by the columns of its header, never by splitting on spaces. No Hermes runs here: the table is typed from the lines
//! of `FACTS_2.md` point 5 (`Title  Workspace  Last Active  ID`, the Workspace the BASENAME of the folder, the Last Active in words, the ID whole, a dash for a title that is not made yet), with the
//! padding that a program of Python gives (`f"{title:<32} {workspace:<20} {active:<13} {id}"`: by characters). Its layout is that description, apart from `REAL`, one table that a real Hermes printed and
//! that is kept word for word, so what these tests pin is that a line that does not read cleanly is left out and counted, and never read wrongly. The programs that are run are scripts of the test's own, in a folder of its own.

use super::hermes_sessions::{Row, Table, parse};
// What the tests that run a program use: they are for a Unix (a script of `sh`), so on Windows these have no user.
#[cfg(unix)]
use super::hermes_sessions::{add_screen_sessions, room_for_the_table, screen_sessions_in};
#[cfg(unix)]
use crate::asked::Said;
#[cfg(unix)]
use std::path::{Path, PathBuf};
#[cfg(unix)]
use std::time::{Duration, Instant};

/// A moment to read the Last Active words against: 2026-11-22 12:00:00 UTC.
const NOW: u64 = 1_795_348_800;
const MINUTE: u64 = 60;
const HOUR: u64 = 3600;
const DAY: u64 = 86_400;

/// The table as it was typed from the facts: four sessions, one with no title yet, one in a folder with a space in its name, and a title with an arrow and a bar in it.
const FIXTURE: &str = concat!(
    "Title                            Workspace            Last Active   ID\n",
    "──────────────────────────────────────────────────────────────────────────────────────────────────────────────\n",
    "Fix the failing build            app                  just now      local-015e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e\n",
    "—                                app                  6h ago        local-025e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e\n",
    "Say PING                         scratch              yesterday     local-035e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e\n",
    "Rename it → `rn` | then test     my project           3d ago        local-045e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e\n",
);

/// A table that a real Hermes Agent 0.23.2 printed (`hermes sessions list --source acp --limit 6`, 2026-11-26), line for line as it came and saved, not typed: the columns are as wide as the widest
/// cell of that run (29, 19 and 14 characters) and not the fixed 32, 20 and 13 of `FIXTURE`, two sessions have no title yet (`—`), the folders are names, and the last line says that more are not shown.
/// The ids are those of a scratch home.
const REAL: &str = concat!(
    "Title                        Workspace          Last Active   ID\n",
    "──────────────────────────────────────────────────────────────────────────────────────────────────────────────\n",
    "Note item 1 colour is red    hermes_compress2   just now      local-d23acf30195d5204e822de7351c79e3edec6e5e944fb0526ca8babe3c2c5d387\n",
    "Remember code word LIME-7    hermes_compress    3m ago        local-7f2c3db7c57bd68da2e5f2972eeaee64f0f263bd26b8ced498c0153d1e160c14\n",
    "—                            hermes_compress    4m ago        local-363123dbe725534440b61ed9b420ee70417c03cf240377642475654fefb59d07\n",
    "PONG reply check             hermes_home        4d ago        local-906d258e7386698ffc040735a7de21987ca77ab0e64019c03ec6e945125c1a01\n",
    "—                            work_resume        4d ago        local-c458a4019b1148273aeca38321d26d5fdb0a5a86f21c6ce23270dec1a6e9035c\n",
    "—                            work_resume        4d ago        local-9310d6f4d13cb2cbc5fc2d3d2adfe462467b53d9746af7b58152bbf9304e7d2a\n",
    "  … more not shown (use --limit 12 to see more)\n",
);

/// A session id in the shape of a real one, `local-` and 64 hex characters, invented here.
fn id(n: u8) -> String {
    format!("local-{n:02x}{}", "5e".repeat(31))
}

fn row(n: u8, title: Option<&str>, workspace: &str, at: Option<u64>) -> Row {
    Row { id: id(n), title: title.map(str::to_string), workspace: workspace.to_string(), at }
}

/// A table as the program prints it: the title in 32 columns, the folder in 20, the time in 13, then the id; a cell longer than its column is not cut and pushes the rest to the right.
fn table(rows: &[(&str, &str, &str, String)]) -> String {
    let mut text = format!("{:<32} {:<20} {:<13} {}\n", "Title", "Workspace", "Last Active", "ID");
    text.push_str(&"─".repeat(110));
    text.push('\n');
    for (title, folder, active, id) in rows {
        text.push_str(&format!("{title:<32} {folder:<20} {active:<13} {id}\n"));
    }
    text
}

fn one(title: &str, folder: &str, active: &str) -> Table {
    parse(&table(&[(title, folder, active, id(1))]), NOW).expect("a table")
}

// ---- reading the table -------------------------------------------------------------------------------------------------------------------

#[test]
fn the_table_that_was_typed_from_the_facts_is_read_by_the_columns_of_its_header() {
    let read = parse(FIXTURE, NOW).expect("a table");
    assert_eq!(
        read,
        Table {
            rows: vec![
                row(1, Some("Fix the failing build"), "app", Some(NOW)),
                row(2, None, "app", Some(NOW - 6 * HOUR)),
                row(3, Some("Say PING"), "scratch", Some(NOW - 36 * HOUR)),
                row(4, Some("Rename it → `rn` | then test"), "my project", Some(NOW - 3 * DAY)),
            ],
            left_out: 0,
        }
    );
}

#[test]
fn the_table_that_hermes_really_printed_is_read_row_by_row_and_its_last_line_is_left_out() {
    let read = parse(REAL, NOW).expect("a table");
    let real = |id: &str, title: Option<&str>, workspace: &str, at: u64| Row {
        id: id.to_string(),
        title: title.map(str::to_string),
        workspace: workspace.to_string(),
        at: Some(at),
    };
    assert_eq!(
        read,
        Table {
            rows: vec![
                real("local-d23acf30195d5204e822de7351c79e3edec6e5e944fb0526ca8babe3c2c5d387", Some("Note item 1 colour is red"), "hermes_compress2", NOW),
                real("local-7f2c3db7c57bd68da2e5f2972eeaee64f0f263bd26b8ced498c0153d1e160c14", Some("Remember code word LIME-7"), "hermes_compress", NOW - 3 * MINUTE),
                real("local-363123dbe725534440b61ed9b420ee70417c03cf240377642475654fefb59d07", None, "hermes_compress", NOW - 4 * MINUTE),
                real("local-906d258e7386698ffc040735a7de21987ca77ab0e64019c03ec6e945125c1a01", Some("PONG reply check"), "hermes_home", NOW - 4 * DAY),
                real("local-c458a4019b1148273aeca38321d26d5fdb0a5a86f21c6ce23270dec1a6e9035c", None, "work_resume", NOW - 4 * DAY),
                real("local-9310d6f4d13cb2cbc5fc2d3d2adfe462467b53d9746af7b58152bbf9304e7d2a", None, "work_resume", NOW - 4 * DAY),
            ],
            // The line that says more sessions are not shown is no session, and it is counted as a line that was left out.
            left_out: 1,
        }
    );
}

#[test]
fn the_helper_that_makes_tables_makes_the_layout_of_the_fixture() {
    let made = table(&[
        ("Fix the failing build", "app", "just now", id(1)),
        ("—", "app", "6h ago", id(2)),
        ("Say PING", "scratch", "yesterday", id(3)),
        ("Rename it → `rn` | then test", "my project", "3d ago", id(4)),
    ]);
    assert_eq!(made, FIXTURE, "the tests below build their tables the way that the fixture is laid out");
}

#[test]
fn a_title_is_one_cell_whatever_it_has_in_it() {
    for title in [
        "a  b   c",
        "Fix: a → b | c",
        "one — two",
        "日本語のタイトルです",
        "Émigré naïve ☕ café",
        "👨‍👩‍👧 family plan",
        "--flag and -x",
        "Done 6h ago",
        "local-looking title",
        "— not only a dash",
        "ID Workspace Title",
    ] {
        let read = one(title, "app", "1h ago");
        assert_eq!(read.rows, vec![row(1, Some(title), "app", Some(NOW - HOUR))], "{title:?}");
        assert_eq!(read.left_out, 0, "{title:?}");
    }
}

#[test]
fn a_title_that_was_cut_keeps_its_ellipsis_and_a_dash_or_nothing_is_no_title() {
    let cut = "A title that the program cut …";
    assert_eq!(one(cut, "app", "1h ago").rows, vec![row(1, Some(cut), "app", Some(NOW - HOUR))]);
    for none in ["—", "–", "-", "---", "", "   "] {
        assert_eq!(one(none, "app", "1h ago").rows, vec![row(1, None, "app", Some(NOW - HOUR))], "{none:?}");
    }
}

#[test]
fn a_title_has_no_character_in_it_that_a_line_cannot_hold_and_none_is_longer_than_two_hundred() {
    assert_eq!(one("a\u{7}b\u{1b}c", "app", "1h ago").rows[0].title.as_deref(), Some("abc"));
    let long = "x".repeat(500);
    let read = one(&long, "app", "1h ago");
    // A title longer than its column pushes the folder to the right by a lot: such a line is left out, and the line that is not that long stands beside it.
    assert!(read.rows.iter().all(|row| row.workspace != "app"), "{read:?}");
    let beside = parse(&table(&[(&long, "app", "1h ago", id(1)), ("Short one", "app", "2h ago", id(2))]), NOW).expect("a table");
    assert!(beside.rows.contains(&row(2, Some("Short one"), "app", Some(NOW - 2 * HOUR))), "{beside:?}");
}

#[test]
fn a_folder_with_spaces_is_one_name_and_a_name_longer_than_its_column_moves_the_rest_to_the_right() {
    let rows = [
        ("Fix", "my project", "1h ago", id(1)),
        ("Fix two", "a-folder-with-a-name-longer-than-its-column", "2h ago", id(2)),
        ("Fix three", "my very long project folder name", "3h ago", id(3)),
        ("日本語", "プロジェクト", "4h ago", id(4)),
        ("Fix five", "a name with a lot of words in it that runs over", "5 days ago", id(5)),
    ];
    let read = parse(&table(&rows), NOW).expect("a table");
    assert_eq!(
        read.rows,
        vec![
            row(1, Some("Fix"), "my project", Some(NOW - HOUR)),
            row(2, Some("Fix two"), "a-folder-with-a-name-longer-than-its-column", Some(NOW - 2 * HOUR)),
            row(3, Some("Fix three"), "my very long project folder name", Some(NOW - 3 * HOUR)),
            row(4, Some("日本語"), "プロジェクト", Some(NOW - 4 * HOUR)),
            row(5, Some("Fix five"), "a name with a lot of words in it that runs over", Some(NOW - 5 * DAY)),
        ]
    );
    assert_eq!(read.left_out, 0);
}

#[test]
fn the_words_of_a_time_are_read_for_what_they_say_and_words_that_are_not_known_leave_the_time_out() {
    let said = |active: &str| one("Fix", "app", active).rows[0].at;
    assert_eq!(said("just now"), Some(NOW));
    assert_eq!(said("Just now"), Some(NOW));
    assert_eq!(said("30s ago"), Some(NOW - 30));
    assert_eq!(said("5m ago"), Some(NOW - 300));
    assert_eq!(said("6h ago"), Some(NOW - 6 * HOUR));
    assert_eq!(said("yesterday"), Some(NOW - 36 * HOUR));
    assert_eq!(said("3d ago"), Some(NOW - 3 * DAY));
    assert_eq!(said("2w ago"), Some(NOW - 14 * DAY));
    assert_eq!(said("3 days ago"), Some(NOW - 3 * DAY));
    assert_eq!(said("2026-11-01"), Some(1_793_491_200));
    // Words that are not a time: the row stays, with no time (the Sessions panel does not list a row it cannot date).
    for words in ["a while back", "ago", "6h", "ago 6h", "-5h ago", "xh ago", "2026-13-45"] {
        let read = one("Fix", "app", words);
        assert_eq!(read.rows.len(), 1, "{words:?}: {read:?}");
        assert_eq!(read.rows[0].at, None, "{words:?}");
        assert_eq!(read.rows[0].workspace, "app", "{words:?}");
    }
}

#[test]
fn a_line_that_does_not_read_cleanly_is_left_out_and_counted_and_the_rest_stand() {
    let mut text = table(&[("Fix", "app", "1h ago", id(1))]);
    // An id that is cut to what the banner shows (eight characters), an id with an ellipsis, an id that is two words, and a footer.
    text.push_str(&format!("{:<32} {:<20} {:<13} {}\n", "Cut id", "app", "2h ago", "local-68caf3ca"));
    text.push_str(&format!("{:<32} {:<20} {:<13} {}…\n", "Ellipsis id", "app", "3h ago", &id(3)[..40]));
    text.push_str(&format!("{:<32} {:<20} {:<13} {} {}\n", "Two words", "app", "4h ago", id(4), id(5)));
    text.push_str("Showing 5 of 5 sessions\n");
    text.push_str(&format!("{:<32} {:<20} {:<13} {}\n", "Last", "app", "5h ago", id(6)));
    let read = parse(&text, NOW).expect("a table");
    let ids: Vec<&str> = read.rows.iter().map(|row| row.id.as_str()).collect();
    assert_eq!(ids, [id(1), id(6)], "{read:?}");
    assert_eq!(read.left_out, 4, "{read:?}");
}

#[test]
fn what_is_no_table_is_told_in_words_and_a_table_of_none_is_none() {
    assert_eq!(parse("", NOW), Ok(Table { rows: Vec::new(), left_out: 0 }));
    assert_eq!(parse("\n\n", NOW), Ok(Table { rows: Vec::new(), left_out: 0 }));
    assert_eq!(parse("No sessions found.\n", NOW), Ok(Table { rows: Vec::new(), left_out: 0 }));
    let header_only = table(&[]);
    assert_eq!(parse(&header_only, NOW), Ok(Table { rows: Vec::new(), left_out: 0 }));
    for text in [
        "Traceback (most recent call last):\n  File \"x\", line 1\nValueError: nope\n",
        "Error: invalid_params\n",
        // The four names, in another order, and a box with bars.
        "ID    Title    Workspace    Last Active\n",
        "│ Title │ Workspace │ Last Active │ ID │\n│ Fix   │ app       │ 1h ago      │ local-01 │\n",
        "Preview                                            Last Active   Src    ID\n",
    ] {
        let why = parse(text, NOW).expect_err(text);
        assert!(why.contains("not a table of sessions"), "{why}");
    }
}

#[test]
fn colour_in_what_it_printed_and_windows_line_ends_and_an_indented_table_are_read() {
    let plain = table(&[("Fix", "app", "1h ago", id(1)), ("Two", "app", "2h ago", id(2))]);
    let want = parse(&plain, NOW).expect("a table");
    assert_eq!(want.rows.len(), 2);
    assert_eq!(parse(&plain.replace('\n', "\r\n"), NOW).as_ref(), Ok(&want), "line ends of Windows");
    let indented: String = plain.lines().map(|line| format!("  {line}\n")).collect();
    assert_eq!(parse(&indented, NOW).as_ref(), Ok(&want), "a table that is indented as a whole");
    let coloured = format!("\u{1b}[1;36m{}\u{1b}[0m\n{}", plain.lines().next().unwrap(), plain.lines().skip(1).map(|line| format!("{line}\n")).collect::<String>());
    assert_eq!(parse(&coloured, NOW).as_ref(), Ok(&want), "the colour of the header");
}

// ---- asking the program ------------------------------------------------------------------------------------------------------------------

/// A program that is called `hermes`, in a folder of its own, that records what it was asked and prints `printed` (or does `script` as it is). The first run of a program that was never run is
/// held back by the system on macOS, so it is run once to no effect before a test asks it a question with a time of its own.
#[cfg(unix)]
fn hermes(name: &str, script: &str) -> PathBuf {
    let dir = crate::testkit::scratch::fresh(&format!("hermes-sessions-{name}"));
    let path = crate::testkit::stage::executable(&dir.join("hermes"), format!("#!/bin/sh\n[ -n \"$CURSIO_WARM\" ] && exit 0\nprintf '%s\\n' \"$@\" > \"$0.args\"\n{script}\n"));
    for _ in 0..200 * crate::testkit::slack() {
        match std::process::Command::new(&path).env("CURSIO_WARM", "1").output() {
            Err(error) if error.raw_os_error() == Some(libc::ETXTBSY) => std::thread::sleep(Duration::from_millis(10)),
            _ => break,
        }
    }
    path
}

/// A program that prints this table and ends well.
#[cfg(unix)]
fn printing(name: &str, text: &str) -> PathBuf {
    let dir = crate::testkit::scratch::fresh(&format!("hermes-sessions-text-{name}"));
    let file = dir.join("table.txt");
    std::fs::write(&file, text).expect("the table's file");
    hermes(name, &format!("cat '{}'", file.display()))
}

/// What the program was asked, one word to a line.
#[cfg(unix)]
fn asked_of(program: &Path) -> Option<Vec<String>> {
    let text = std::fs::read_to_string(format!("{}.args", program.display())).ok()?;
    Some(text.lines().map(str::to_string).collect())
}

#[cfg(unix)]
fn within() -> Duration {
    crate::testkit::slack_for(Duration::from_secs(20))
}

#[cfg(unix)]
#[test]
fn the_program_is_asked_for_the_screens_sessions_of_one_folder_and_the_rows_of_other_folders_are_not_taken() {
    let rows = [
        ("Fix the failing build", "app", "just now", id(1)),
        ("Same letters in a longer name", "my-app", "1h ago", id(2)),
        ("Another folder", "application", "2h ago", id(3)),
        ("—", "app", "6h ago", id(4)),
        ("Other case", "App", "7h ago", id(5)),
        ("Elsewhere", "scratch", "3d ago", id(6)),
    ];
    let program = printing("one-folder", &table(&rows));
    let found = screen_sessions_in(&program, Path::new("/work/app"), NOW, within());
    assert_eq!(
        found,
        vec![
            Said { agent: String::new(), id: id(1), cwd: "/work/app".into(), title: Some("Fix the failing build".into()), at: Some(NOW) },
            Said { agent: String::new(), id: id(4), cwd: "/work/app".into(), title: None, at: Some(NOW - 6 * HOUR) },
        ]
    );
    // Hermes is asked for the screen's sessions only, a few of them, and of the one folder by its name; each word is one word.
    assert_eq!(asked_of(&program).unwrap(), ["sessions", "list", "--source", "cli", "--limit", "60", "--workspace", "app"]);
}

#[cfg(unix)]
#[test]
fn a_folder_whose_name_has_a_space_in_it_is_asked_for_as_one_word_and_matched_whole() {
    let rows = [("One", "my project", "1h ago", id(1)), ("Two", "project", "2h ago", id(2)), ("Three", "my", "3h ago", id(3))];
    let program = printing("space", &table(&rows));
    let found = screen_sessions_in(&program, Path::new("/work/my project"), NOW, within());
    assert_eq!(found.iter().map(|said| said.id.as_str()).collect::<Vec<_>>(), [id(1)]);
    assert_eq!(found[0].cwd, "/work/my project");
    assert_eq!(asked_of(&program).unwrap().last().map(String::as_str), Some("my project"));
}

#[cfg(unix)]
#[test]
fn a_session_that_is_listed_twice_is_one_row() {
    let rows = [("One", "app", "1h ago", id(1)), ("One again", "app", "1h ago", id(1))];
    let found = screen_sessions_in(&printing("twice", &table(&rows)), Path::new("/work/app"), NOW, within());
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].title.as_deref(), Some("One"));
}

#[cfg(unix)]
#[test]
fn a_program_that_is_not_there_does_not_answer_or_ends_badly_gives_nothing_and_a_folder_with_no_name_is_not_asked() {
    let root = Path::new("/work/app");
    assert!(screen_sessions_in(Path::new("/nonexistent/folder/hermes"), root, NOW, within()).is_empty());
    let table_text = table(&[("One", "app", "1h ago", id(1))]);
    // It ends with a fault, whatever it printed.
    let failing = hermes("fails", &format!("printf '%s' '{}'; exit 1", table_text.replace('\'', "")));
    assert!(screen_sessions_in(&failing, root, NOW, within()).is_empty());
    // It prints words that are no table.
    let words = printing("words", "Error: invalid_params\n");
    assert!(screen_sessions_in(&words, root, NOW, within()).is_empty());
    // It prints a table and ends well: the control for the lines above.
    assert_eq!(screen_sessions_in(&printing("good", &table_text), root, NOW, within()).len(), 1);
    // A folder with no name (the root of a disk) is not a thing to ask about: the program is not run for it.
    let unasked = printing("unasked", &table_text);
    assert!(screen_sessions_in(&unasked, Path::new("/"), NOW, within()).is_empty());
    assert!(asked_of(&unasked).is_none(), "the program was run for a folder with no name");
}

#[cfg(unix)]
#[test]
fn a_program_that_does_not_answer_in_time_is_ended_and_the_answer_is_given_without_it() {
    let program = hermes("hangs", "exec sleep 30");
    let began = Instant::now();
    let found = screen_sessions_in(&program, Path::new("/work/app"), NOW, Duration::from_secs(1));
    assert!(found.is_empty());
    let bound = crate::testkit::slack_below(Duration::from_secs(10), Duration::from_secs(30));
    assert!(began.elapsed() < bound, "it waited for the program for {:?}", began.elapsed());
}

// ---- adding them to what the protocol listed ----------------------------------------------------------------------------------------------

#[cfg(unix)]
fn said(n: u8, title: &str) -> Said {
    Said { agent: "Hermes Agent".into(), id: id(n), cwd: "/work/app".into(), title: Some(title.into()), at: Some(NOW - 5) }
}

#[cfg(unix)]
#[test]
fn the_sessions_that_the_screen_began_are_added_to_what_the_protocol_listed_once_each() {
    let rows = [("Began in a Thread", "app", "1h ago", id(9)), ("Began in the screen", "app", "2h ago", id(1)), ("Elsewhere", "scratch", "2h ago", id(2))];
    let program = printing("added", &table(&rows));
    let argv = vec![program.to_string_lossy().into_owned(), "acp".to_string()];
    let mut listed = vec![said(9, "Began in a Thread")];
    add_screen_sessions(&mut listed, &argv, Path::new("/work/app"), within());
    let ids: Vec<&str> = listed.iter().map(|said| said.id.as_str()).collect();
    assert_eq!(ids, [id(9), id(1)], "the protocol's own row first and not twice, then the screen's");
    assert_eq!(listed[0], said(9, "Began in a Thread"), "what the protocol said is left as it said it");
    assert_eq!(listed[1].title.as_deref(), Some("Began in the screen"));
}

#[cfg(unix)]
#[test]
fn only_hermes_with_acp_after_it_is_asked_and_never_a_wrapper_or_another_word() {
    let rows = [("One", "app", "1h ago", id(1))];
    let program = printing("only", &table(&rows));
    let path = program.to_string_lossy().into_owned();
    let root = Path::new("/work/app");
    for argv in [
        vec![path.clone(), "chat".to_string()],
        vec![path.clone()],
        vec![],
        vec!["npx".to_string(), "-y".to_string(), path.clone(), "acp".to_string()],
        vec!["/bin/sh".to_string(), "acp".to_string()],
    ] {
        let mut listed = Vec::new();
        add_screen_sessions(&mut listed, &argv, root, within());
        assert!(listed.is_empty(), "{argv:?}");
    }
    assert!(asked_of(&program).is_none(), "the program was run for a line that is not Hermes's own with `acp`");
    let mut listed = Vec::new();
    add_screen_sessions(&mut listed, &[path, "acp".to_string()], root, within());
    assert_eq!(listed.len(), 1);
}

#[cfg(unix)]
#[test]
fn the_answer_that_is_kept_for_a_folder_has_both_kinds_and_a_failure_of_the_protocol_is_not_made_shorter() {
    use crate::asked::{Asker, refresh};
    let rows = [("Began in the screen", "app", "2h ago", id(1))];
    let program = printing("kept", &table(&rows));
    let asker = Asker { name: "Hermes Agent".into(), chat: String::new(), argv: vec![program.to_string_lossy().into_owned(), "acp".into()], on_click: false };
    let dir = crate::testkit::scratch::fresh("hermes-sessions-kept");
    let says = |script: &str| {
        let mut command = std::process::Command::new("sh");
        command.arg("-c").arg(script);
        command
    };
    let listed = format!(r#"echo '[{{"sessionId":"{}","cwd":"/work/app","title":"Began in a Thread","updatedAt":"2026-11-22T11:00:00Z","resume":"session/load"}}]'"#, id(9));
    let cache = refresh(&dir, says(&listed), Path::new("/work/app"), &asker, within()).expect("an answer");
    let kept: Vec<(&str, &str, &str)> = cache.sessions.iter().map(|said| (said.id.as_str(), said.title.as_deref().unwrap_or(""), said.agent.as_str())).collect();
    assert_eq!(kept, [(id(9).as_str(), "Began in a Thread", "Hermes Agent"), (id(1).as_str(), "Began in the screen", "Hermes Agent")]);
    // A protocol that fails is the fault that it is: no list of the screen's sessions alone stands for it.
    let before = asked_of(&program);
    let failed = refresh(&dir, says("echo 'it cannot start' >&2; exit 1"), Path::new("/work/app"), &asker, within());
    assert!(failed.is_err(), "{failed:?}");
    assert_eq!(asked_of(&program), before, "the table is not asked for when the protocol did not answer");
    // Another agent's answer is left as it is, by the same code, and its program is not Hermes's.
    let other = Asker { name: "Claude Code".into(), ..asker.clone() };
    let cache = refresh(&dir, says(&listed), Path::new("/work/app"), &other, within()).expect("an answer");
    assert_eq!(cache.sessions.len(), 1);
}

#[cfg(unix)]
#[test]
fn the_table_is_asked_for_what_is_left_of_the_time_that_the_agent_was_given_and_not_for_a_wait_of_its_own() {
    use crate::asked::{Asker, refresh};
    // The protocol answers at once and the table never comes. A pane that goes from Hermes's own screen to its Thread waits for the answer for the ceiling that it is given
    // (`asked::WITHIN_SWITCH`) and no more, and the table had a wait of its own after the protocol's (`WITHIN`, eight seconds), so a real screen could hold the pane for the
    // ceiling and eight seconds more (b5064).
    let program = hermes("table-hangs", "exec sleep 30");
    let asker = Asker { name: "Hermes Agent".into(), chat: String::new(), argv: vec![program.to_string_lossy().into_owned(), "acp".into()], on_click: false };
    let dir = crate::testkit::scratch::fresh("hermes-sessions-left");
    let mut protocol = std::process::Command::new("sh");
    protocol.arg("-c").arg(format!(r#"echo '[{{"sessionId":"{}","cwd":"/work/app","title":"Began in a Thread","updatedAt":"2026-11-22T11:00:00Z","resume":"session/load"}}]'"#, id(9)));
    let began = Instant::now();
    let cache = refresh(&dir, protocol, Path::new("/work/app"), &asker, Duration::from_secs(5)).expect("the protocol's own answer stands when the table does not come");
    let took = began.elapsed();
    assert_eq!(cache.sessions.len(), 1, "the protocol's row, and none of the table that did not come");
    // A call that is held for the table's eight seconds is told from one that is ended inside its five: the bound is never stretched to the wait that it must not make.
    let bound = crate::testkit::slack_below(Duration::from_secs(5), Duration::from_secs(8));
    assert!(took < bound, "the call took {took:?} of the 5 s that it was given: the table had a wait of its own");
}

#[cfg(unix)]
#[test]
fn the_table_has_what_is_left_less_the_end_it_is_given_and_none_when_that_is_too_little_to_start_for() {
    let secs = Duration::from_secs;
    // A long time left is the table's own eight seconds, as it was.
    assert_eq!(room_for_the_table(secs(20)), Some(secs(8)));
    assert_eq!(room_for_the_table(secs(10)), Some(secs(8)));
    // Less than that, the table ends with the asker's time: its own end (two seconds after its time) is taken from what is left.
    assert_eq!(room_for_the_table(secs(7)), Some(secs(5)));
    assert_eq!(room_for_the_table(secs(3)), Some(secs(1)));
    // A start that has under a second would print nothing and hold the asker for its end.
    assert_eq!(room_for_the_table(Duration::from_millis(2999)), None);
    assert_eq!(room_for_the_table(secs(2)), None);
    assert_eq!(room_for_the_table(Duration::ZERO), None);
}

#[cfg(unix)]
#[test]
fn a_table_that_has_no_time_left_is_not_asked_for_and_the_protocols_rows_stand() {
    let rows = [("Began in the screen", "app", "2h ago", id(1))];
    let program = printing("no-time", &table(&rows));
    let argv = vec![program.to_string_lossy().into_owned(), "acp".to_string()];
    let mut listed = vec![said(9, "Began in a Thread")];
    add_screen_sessions(&mut listed, &argv, Path::new("/work/app"), Duration::ZERO);
    assert_eq!(listed, [said(9, "Began in a Thread")], "the protocol used all of the time, and the table was not waited for");
    assert!(asked_of(&program).is_none(), "the program was not even started");
}
