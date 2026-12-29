//! What the history file says when a program of Windows wrote it or saved it: lines that end in `\r\n`, in `\n`, in a lone `\r` or in a mix of them, the mark of its encoding in front of a line, letters
//! of every width of UTF-8 (one outside the Basic Multilingual Plane is four bytes, and two units for a program that thinks in UTF-16), a last line that was cut at any byte, and the order and the last
//! words of the runs when the file is written and read again. The bytes are made here, and every file is in a folder of the test's own.

use super::*;

/// Words of every width of UTF-8: two bytes (an e with an accent), three (Japanese), four (a crab, outside the Basic Multilingual Plane), and a woman at a computer, which is two such letters joined by one that
/// no one sees.
const WORDS: [&str; 4] = ["caf\u{e9}", "\u{591c}\u{9593}\u{30d3}\u{30eb}\u{30c9}", "\u{1f980} crab", "\u{1f469}\u{200d}\u{1f4bb} deploy"];

fn run(id: u64, schedule: &str, note: Option<&str>) -> Run {
    Run {
        id,
        schedule: schedule.to_string(),
        started: 1_760_000_000 + id as i64 * 60,
        finished: Some(1_760_000_000 + id as i64 * 60 + 30),
        status: Status::Done,
        why: "schedule".to_string(),
        seats: vec![Seat { pane: 1 << 20, name: format!("{schedule}-{id}/run"), machine: None, watch: true }],
        note: note.map(str::to_string),
        read: false,
        finding: None,
        spent: None,
    }
}

fn file(name: &str) -> PathBuf {
    crate::testkit::scratch::fresh(&format!("runs-lines-{name}")).join("history.jsonl")
}

fn ids(runs: &[Run]) -> Vec<u64> {
    runs.iter().map(|run| run.id).collect()
}

/// The line of a run, as the history writes it, with no end.
fn line_of(run: &Run) -> Vec<u8> {
    serde_json::to_string(run).unwrap().into_bytes()
}

/// The lines of `runs`, each followed by the end that `ends` gives it, in turn.
fn written(runs: &[Run], ends: &[&str]) -> Vec<u8> {
    let mut bytes = Vec::new();
    for (run, end) in runs.iter().zip(ends.iter().cycle()) {
        bytes.extend_from_slice(&line_of(run));
        bytes.extend_from_slice(end.as_bytes());
    }
    bytes
}

/// Four runs whose names and notes hold a letter of each width.
fn runs_of_every_width() -> Vec<Run> {
    WORDS
        .iter()
        .enumerate()
        .map(|(at, word)| run(at as u64 + 1, word, Some(&format!("{word}: \u{fc} \u{65e5}\u{672c}\u{8a9e} \u{1f980}"))))
        .collect()
}

#[test]
fn lines_that_end_each_way_or_in_a_mix_of_them_are_read_with_every_letter_whole() {
    let runs = runs_of_every_width();
    let endings: [&[&str]; 5] = [&["\n"], &["\r\n"], &["\r"], &["\n", "\r\n", "\r\n", "\r"], &["\r\n", "\r\n", "\n\r\n", "\n"]];
    for ends in endings {
        assert_eq!(runs_in(&written(&runs, ends)), runs, "lines that end in {ends:?}");
    }
    // And from a disk: the same bytes in a file, read the way the scheduler, a window and the command line read it.
    let path = file("mixed");
    std::fs::write(&path, written(&runs, endings[3])).unwrap();
    assert_eq!(load(&path), runs);
    assert_eq!(try_load(&path).unwrap(), runs);
    assert_eq!(asked(&path, false), runs);
}

#[test]
fn a_run_that_is_written_next_stands_on_its_own_line_after_a_line_of_any_end() {
    let runs = runs_of_every_width();
    // The end of the last line that the file has, and what is put in front of the new line: a line end that is whole is left as it is, and one that is not is made one.
    for (end, glue) in [("\n", ""), ("\r\n", ""), ("", "\n"), ("\r", "\n")] {
        let path = file("glue");
        let mut before = written(&runs[..1], &["\r\n"]);
        before.extend_from_slice(&written(&runs[1..2], &[end]));
        std::fs::write(&path, &before).unwrap();
        record(&path, &runs[2]).unwrap();
        let mut want = before.clone();
        want.extend_from_slice(glue.as_bytes());
        want.extend_from_slice(&line_of(&runs[2]));
        want.push(b'\n');
        assert_eq!(std::fs::read(&path).unwrap(), want, "a file whose last line ends in {end:?}");
        assert_eq!(load(&path), runs[..3].to_vec(), "a file whose last line ends in {end:?}");
    }
}

#[test]
fn a_file_that_begins_with_the_mark_of_its_encoding_is_read_from_its_first_run() {
    let runs = runs_of_every_width();
    // What a program of Windows puts in front of a text that it saves as UTF-8.
    let mark = [0xEF_u8, 0xBB, 0xBF];
    let mut bytes = mark.to_vec();
    bytes.extend_from_slice(&written(&runs, &["\r\n"]));
    assert_eq!(runs_in(&bytes), runs, "the first run is the one that the mark stands in front of");
    assert_eq!(runs_in(&mark), vec![], "a file that is the mark alone has no run");
    // Two files that were joined hold the mark of the second where its first line begins.
    let mut joined = written(&runs[..2], &["\r\n"]);
    joined.extend_from_slice(&mark);
    joined.extend_from_slice(&written(&runs[2..], &["\r\n"]));
    assert_eq!(runs_in(&joined), runs);
    // The history goes on from it: the next line is a line of its own, and the file made over has no mark.
    let path = file("mark");
    std::fs::write(&path, bytes).unwrap();
    record(&path, &run(5, "weekly", None)).unwrap();
    assert_eq!(ids(&load(&path)), [1, 2, 3, 4, 5]);
    tidy(&path).unwrap();
    assert_eq!(ids(&load(&path)), [1, 2, 3, 4, 5]);
    assert!(!std::fs::read(&path).unwrap().starts_with(&mark), "the file that is written again is the history's own");
}

#[test]
fn a_last_line_that_was_cut_at_any_byte_leaves_every_run_before_it() {
    let before = vec![run(1, WORDS[0], Some("one \u{fc}")), run(2, WORDS[2], Some("two \u{1f980}"))];
    let last = run(3, WORDS[3], Some("three \u{65e5}\u{672c}\u{8a9e} \u{1f980} and more after it"));
    let mut head = written(&before[..1], &["\r\n"]);
    head.extend_from_slice(&written(&before[1..], &["\n"]));
    let last_line = line_of(&last);
    for cut in 0..last_line.len() {
        let mut bytes = head.clone();
        bytes.extend_from_slice(&last_line[..cut]);
        assert_eq!(runs_in(&bytes), before, "a last line cut after {cut} of its {} bytes", last_line.len());
    }
    let mut whole = head;
    whole.extend_from_slice(&last_line);
    assert_eq!(ids(&runs_in(&whole)), [1, 2, 3], "a last line that is whole is a run, with its end or without it");
}

#[test]
fn a_run_written_after_a_last_line_that_was_cut_stands_on_its_own_line() {
    let before = vec![run(1, WORDS[0], Some("one \u{fc}")), run(2, WORDS[2], Some("two \u{1f980}"))];
    let last = run(3, WORDS[3], Some("three \u{65e5}\u{672c}\u{8a9e} \u{1f980} and more after it"));
    let next = run(4, "weekly", Some("next"));
    let mut head = written(&before[..1], &["\r\n"]);
    head.extend_from_slice(&written(&before[1..], &["\n"]));
    let last_line = line_of(&last);
    let crab = String::from_utf8(last_line.clone()).unwrap().find('\u{1f980}').unwrap();
    // At the start of the line, in the middle of it, inside each of the four bytes of the crab (the second to the fourth), and the whole line with no end.
    for cut in [0, last_line.len() / 2, crab + 1, crab + 2, crab + 3, last_line.len()] {
        let path = file(&format!("cut-{cut}"));
        let mut bytes = head.clone();
        bytes.extend_from_slice(&last_line[..cut]);
        std::fs::write(&path, bytes).unwrap();
        record(&path, &next).unwrap();
        let mut want = before.clone();
        if cut == last_line.len() {
            want.push(last.clone());
        }
        want.push(next.clone());
        assert_eq!(load(&path), want, "a last line cut after {cut} of its {} bytes", last_line.len());
    }
}

#[test]
fn the_runs_come_back_in_order_with_the_last_words_of_each_as_the_file_is_made_over() {
    let path = file("order");
    let mut one = run(1, "nightly", None);
    (one.status, one.finished) = (Status::Running, None);
    let mut two = run(2, WORDS[0], None);
    (two.status, two.finished) = (Status::Running, None);
    let three = run(3, WORDS[1], Some("three"));
    record(&path, &one).unwrap();
    record(&path, &two).unwrap();
    two.status = Status::NeedsYou;
    two.note = Some("which one? \u{1f980}".to_string());
    record(&path, &two).unwrap();
    record(&path, &three).unwrap();
    (one.status, one.finished, one.note) = (Status::Done, Some(one.started + 5), Some("first line\r\nsecond line: \u{65e5}\u{672c}\u{8a9e}".to_string()));
    record(&path, &one).unwrap();
    (two.status, two.finished, two.note) = (Status::Failed, Some(two.started + 9), Some("last words: \u{fc} \u{1f980}\r\n".to_string()));
    record(&path, &two).unwrap();
    let want = vec![one, two, three];
    assert_eq!(load(&path), want, "by number, each as its last line says");
    tidy(&path).unwrap();
    assert_eq!(load(&path), want, "the same when the file is made over from what it held");
    let once = std::fs::read(&path).unwrap();
    tidy(&path).unwrap();
    assert_eq!(std::fs::read(&path).unwrap(), once, "and a file that is made over again is the same bytes");
    assert_eq!(once.iter().filter(|&&byte| byte == b'\n').count(), 3, "a line for each run, and a note's own line ends are inside its line");
    assert!(!once.contains(&b'\r'), "a note's own are written as letters, not as line ends");
}

#[test]
fn a_file_of_lines_that_end_in_crlf_is_made_over_with_the_same_runs_in_the_same_order() {
    let runs = runs_of_every_width();
    let path = file("crlf-tidy");
    std::fs::write(&path, written(&runs, &["\r\n"])).unwrap();
    assert_eq!(load(&path), runs);
    tidy(&path).unwrap();
    assert_eq!(load(&path), runs);
    assert_eq!(std::fs::read(&path).unwrap(), written(&runs, &["\n"]), "each line as the history writes it");
}

#[test]
fn a_note_with_every_kind_of_line_end_in_it_stays_one_line_and_comes_back_as_it_was() {
    let note = "a\r\nb\rc\nd\u{2028}e\u{85}f\u{b}g\u{c}h\u{0}i";
    let one = run(1, "nightly", Some(note));
    let path = file("ends-in-a-note");
    record(&path, &one).unwrap();
    let bytes = std::fs::read(&path).unwrap();
    assert_eq!(bytes.iter().filter(|&&byte| byte == b'\n').count(), 1, "one line: {}", String::from_utf8_lossy(&bytes));
    assert!(!bytes.contains(&b'\r'));
    assert_eq!(load(&path), vec![one.clone()]);
    assert_eq!(load(&path)[0].note.as_deref(), Some(note));
    // The same line with a CR LF written by a program of Windows after it.
    assert_eq!(runs_in(&written(std::slice::from_ref(&one), &["\r\n"])), vec![one]);
}
