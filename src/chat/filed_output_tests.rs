//! What a command printed, filed whole (`filed_output`): what is read back of it for a card that is opened to all of its lines, the names that are never opened,
//! how the old files go, and what a window keeps of the event that names the file.

use super::*;
use crate::testkit::scratch::Scratch;
use super::filed_output::{WINDOW, file_away, folder, is_name, sweep, sweep_to, whole_of_file};
use std::time::{Duration, SystemTime};

fn out(text: impl Into<String>) -> Detail {
    Detail::Output(text.into())
}

/// `count` lines that carry `tag` and no other test prints, so that the file of one test is never the file of another.
fn printed(tag: &str, count: usize, width: usize) -> Vec<Detail> {
    (0..count).map(|at| out(format!("{tag} {at} {}", "x".repeat(width)))).collect()
}

/// What was read of `lines` that did not fit a card: the first ones, the count of those between, and the last ones, as they were printed.
fn assert_ends(lines: &[Detail], whole: &[Detail]) {
    assert_eq!(whole.len(), WINDOW, "a card sets no more than a window");
    let gap = whole.iter().position(|row| matches!(row, Detail::Left(_))).expect("the count of the lines between");
    let after = whole.len() - gap - 1;
    assert!(gap > 0 && after > 0, "both ends are there");
    assert_eq!(&whole[..gap], &lines[..gap]);
    assert_eq!(&whole[gap + 1..], &lines[lines.len() - after..]);
    assert_eq!(whole[gap], Detail::Left(lines.len() - gap - after));
}

#[test]
fn what_fits_a_card_is_read_back_line_for_line() {
    let lines = printed("fits", 1500, 20);
    let (name, held) = file_away(&lines).expect("it is filed");
    assert!(is_name(&name));
    assert_eq!(held, 1500);
    assert_eq!(whole_of_file(&name, held), Some(lines));
}

#[test]
fn what_is_longer_is_read_at_both_ends_with_the_lines_between_counted() {
    let lines = printed("long", 5000, 20);
    let (name, held) = file_away(&lines).expect("it is filed");
    assert_eq!(held, 5000);
    assert_ends(&lines, &whole_of_file(&name, held).expect("it is read"));
}

#[test]
fn a_file_longer_than_what_is_read_through_is_read_at_its_two_ends() {
    // Thirty thousand lines of a hundred letters are three megabytes: the file is read at its head and its tail and not through.
    let lines = printed("huge", 30_000, 90);
    let (name, held) = file_away(&lines).expect("it is filed");
    assert!(std::fs::metadata(folder().join(&name)).expect("the file").len() > 2 * 1024 * 1024);
    assert_ends(&lines, &whole_of_file(&name, held).expect("it is read"));
    // An event that told fewer lines than the file's two ends hold is not what this file is for.
    assert_eq!(whole_of_file(&name, 100), None);
}

#[test]
fn only_a_name_that_was_made_here_is_opened() {
    let outside = folder().parent().expect("a folder above").join("outside.out");
    std::fs::create_dir_all(outside.parent().unwrap()).unwrap();
    std::fs::write(&outside, "not for a card\n").unwrap();
    assert!(is_name("0123456789abcdef.out"));
    for name in [
        "../outside.out",
        "/etc/hosts",
        "outside.out",
        "0123456789ABCDEF.out",
        "0123456789abcde.out",
        "0123456789abcdef0.out",
        "0123456789abcdef",
        "0123456789abcdef.txt",
        "0123456789abcdef.out/../../outside.out",
        ".out",
        "",
    ] {
        assert!(!is_name(name), "{name:?}");
        assert_eq!(whole_of_file(name, 1), None, "{name:?}");
    }
}

#[test]
fn a_file_that_is_not_here_opens_to_nothing() {
    assert_eq!(whole_of_file("fedcba9876543210.out", 5000), None);
}

#[test]
fn the_same_lines_are_the_same_file() {
    let lines = printed("again", 300, 10);
    let first = file_away(&lines).expect("it is filed");
    assert_eq!(file_away(&lines), Some(first.clone()), "told again, it is the file that was made");
    let same = std::fs::read_dir(folder()).unwrap().flatten().filter(|entry| entry.file_name().to_string_lossy() == first.0).count();
    assert_eq!(same, 1);
    assert_ne!(file_away(&printed("other", 300, 10)).expect("it is filed").0, first.0);
}

#[test]
fn nothing_is_filed_where_nothing_was_printed() {
    assert_eq!(file_away(&[]), None);
    assert_eq!(file_away(&[Detail::Exit(1), Detail::Left(4), Detail::Skip(2)]), None);
}

#[test]
fn a_line_that_holds_a_break_stays_one_line() {
    let (name, held) = file_away(&[out("a\nb"), out("c\r\nd"), out("e")]).expect("it is filed");
    assert_eq!(held, 3);
    assert_eq!(whole_of_file(&name, held), Some(vec![out("a b"), out("c  d"), out("e")]));
}

#[test]
fn the_sweep_takes_what_is_old_and_then_the_oldest_when_the_folder_holds_too_much() {
    let scratch = Scratch::new("filed-sweep");
    let folder = scratch.create();
    let day = Duration::from_secs(24 * 60 * 60);
    let now = SystemTime::now();
    let make = |name: &str, days: u32| {
        let file = std::fs::File::create(folder.join(name)).unwrap();
        file.set_len(10).unwrap();
        file.set_modified(now - day * days).unwrap();
    };
    make("0000000000000001.out", 8);
    make("0000000000000002.out", 6);
    make("0000000000000003.out", 0);
    // What is no file of this folder is left to be, whatever its age.
    make("notes.txt", 30);
    sweep(folder, now);
    let left = |name: &str| folder.join(name).exists();
    assert!(!left("0000000000000001.out"), "a file that is a week old goes");
    assert!(left("0000000000000002.out") && left("0000000000000003.out") && left("notes.txt"));
    // Two files of ten bytes are what the folder may hold: the older of the two goes.
    make("0000000000000004.out", 1);
    sweep_to(folder, now, 20);
    assert!(!left("0000000000000002.out"), "the oldest goes when the rest is too much");
    assert!(left("0000000000000003.out") && left("0000000000000004.out") && left("notes.txt"));
}

/// A call that ran and printed `lines`, as a window is told of it: how it ended, the part that one event holds, and where the rest is, if `filed` says.
fn ran(lines: &[Detail], filed: Option<(String, usize)>) -> ChatLog {
    let total = lines.len();
    let mut log = ChatLog::default();
    log.apply(Event::ToolBegan { id: "c1".into(), title: "cargo build".into(), kind: "execute".into(), parent: None, agent: None, args: None });
    log.apply(Event::ToolEnded { id: "c1".into(), title: "cargo build".into(), ok: true, details: vec![lines[0].clone(), Detail::Left(total - 2), lines[total - 1].clone()], stopped: false });
    let mut told: Vec<Detail> = lines[..60].to_vec();
    told.push(Detail::Left(total - 240));
    told.extend_from_slice(&lines[total - 180..]);
    log.apply(Event::Output { id: "c1".into(), lines: told });
    if let Some((name, lines)) = filed {
        log.apply(Event::Filed { id: "c1".into(), name, lines });
    }
    log
}

fn whole_of_call(log: &ChatLog) -> Vec<Detail> {
    let Some(Item::Tool(tool)) = log.items.first() else { panic!("{:?}", log.items) };
    tool.whole.clone()
}

#[test]
fn a_window_that_has_the_file_opens_the_card_to_the_lines_it_holds() {
    let lines = printed("window", 5000, 10);
    let filed = file_away(&lines).expect("it is filed");
    let log = ran(&lines, Some(filed));
    let whole = whole_of_call(&log);
    assert_ends(&lines, &whole);
    let Some(Item::Tool(tool)) = log.items.first() else { panic!("{:?}", log.items) };
    assert_eq!(tool.whole_lines(), (WINDOW - 1, 5000 - (WINDOW - 1)));
}

#[test]
fn a_window_that_has_no_such_file_keeps_what_the_program_told_and_never_opens_a_path() {
    let lines = printed("elsewhere", 5000, 10);
    let told = whole_of_call(&ran(&lines, None));
    assert_eq!(told.len(), 241);
    for name in ["fedcba9876543211.out", "../outside.out", "/etc/hosts"] {
        let log = ran(&lines, Some((name.to_string(), 5000)));
        assert_eq!(whole_of_call(&log), told, "{name:?}");
    }
}

#[test]
fn the_event_that_names_the_file_is_spelled_as_it_is_told() {
    let event = Event::Filed { id: "c1".into(), name: "0123456789abcdef.out".into(), lines: 5000 };
    let json = serde_json::to_string(&event).unwrap();
    assert_eq!(json, r#"{"t":"filed","id":"c1","name":"0123456789abcdef.out","lines":5000}"#);
    assert_eq!(serde_json::from_str::<Event>(&json).unwrap(), event);
}
