//! The file of known bad versions (`known_bad_file.rs`), each rule with a test. What runs here is a stand-in for `curl`: a program of the test's
//! own (a script staged by `testkit::stage`, on Windows a batch file of `testkit::stage_windows`), that writes down how it was asked and says what the
//! test put in `body.txt`, and stand-ins for the agents' programs that say a version and nothing else. No test starts the real `curl` or a real agent, reaches a network or reads the environment.

use super::*;
use crate::testkit::scratch::Scratch;
use crate::testkit::stage_windows::program;
use std::time::Duration;

const REPO: &str = "cursio-dev/cursio";
const NOW: u64 = 1_800_000_000;

/// A file of one row for omp that says nothing of its own, and one for pi that does.
const TWO_ROWS: &str = r#"{"known_bad": [
  {"agent": "omp", "from": "14.9.0", "before": "14.9.3"},
  {"agent": "pi", "from": "1.0.0", "before": "1.2.0", "words": "This pi 1.1 loses its session. Move to 1.2."}
]}"#;

const OMP_WORDS: &str = "This version of omp is known not to work with Cursio.";

/// A `curl` in `dir` that writes down its arguments (a line for each, then `--end`) in `calls` and prints what `body.txt` holds, then ends with
/// `exit`. The body is a file so that a test can change the answer between two runs, and the exit code is a file too (`exit.txt`). Asked for a head (`--head`) it prints
/// what `head.txt` holds, which says 404 until a test says otherwise (`head_says`), and ends well, as curl does for a head.
fn curl(dir: &Path, body: &str, exit: i32) -> PathBuf {
    std::fs::write(dir.join("body.txt"), body).unwrap();
    std::fs::write(dir.join("exit.txt"), exit.to_string()).unwrap();
    head_says(dir, "HTTP/2 404 \r\ncontent-type: text/plain\r\n\r\n");
    let here = dir.display();
    program(
        dir,
        "curl",
        &format!("#!/bin/sh\nprintf '%s\\n' \"$@\" >> '{here}/calls'\nprintf -- '--end\\n' >> '{here}/calls'\ncase \" $* \" in *' --head '*) cat '{here}/head.txt'; exit 0 ;; esac\ncat '{here}/body.txt'\nexit \"$(cat '{here}/exit.txt')\"\n"),
        // The batch file is given each word in quotes, which `%~1` takes off, and the folder it is in is kept before `shift` moves `%0` along with the words.
        r#"set "here=%~dp0"
set "head="
:next
if "%~1"=="" goto done
>>"%here%calls" echo %~1
if "%~1"=="--head" set "head=1"
shift
goto next
:done
>>"%here%calls" echo --end
if defined head (
type "%here%head.txt"
exit /b 0
)
type "%here%body.txt"
set /p code=<"%here%exit.txt"
exit /b %code%"#,
    )
}

/// What the stand-in prints and how it ends from now on.
fn answers(dir: &Path, body: &str, exit: i32) {
    std::fs::write(dir.join("body.txt"), body).unwrap();
    std::fs::write(dir.join("exit.txt"), exit.to_string()).unwrap();
}

/// What the stand-in prints when it is asked for a head: the lines of an answer, the first of which has the status.
fn head_says(dir: &Path, head: &str) {
    std::fs::write(dir.join("head.txt"), head).unwrap();
}

/// How many times the stand-in was started.
fn runs(dir: &Path) -> usize {
    std::fs::read_to_string(dir.join("calls")).map_or(0, |calls| calls.lines().filter(|line| *line == "--end").count())
}

/// A folder for the stand-in and, inside it, the folder of Cursio's own that the copy is kept in.
fn folders(name: &str) -> (Scratch, PathBuf, PathBuf) {
    let scratch = Scratch::new(&format!("known-bad-file-{name}"));
    let dir = scratch.create().to_path_buf();
    let data = dir.join("data");
    std::fs::create_dir_all(&data).unwrap();
    (scratch, dir, data)
}

fn omp() -> VendorId {
    VendorId::Omp
}

#[test]
fn a_file_with_rows_is_kept_and_its_rows_say_the_versions_they_name_in_the_words_of_the_card_or_their_own() {
    let (_scratch, dir, data) = folders("file");
    let program = curl(&dir, TWO_ROWS, 0);
    assert_eq!(refresh(program.as_os_str(), REPO, &data, NOW), Refresh::Fresh);
    assert_eq!(kept_in(&data).len(), 2, "the rows of the file are whole");
    assert_eq!(std::fs::read_to_string(data.join(FILE)).unwrap(), TWO_ROWS, "the file is kept as it was read");

    let rows = kept_in(&data);
    assert_eq!(rows.len(), 2);
    // The row that says nothing of its own says the sentence of the card, with the agent's name in it.
    for inside in ["14.9.0", "14.9.1", "14.9.2", "14.9.2-rc.1"] {
        assert_eq!(words_in(&rows, omp(), inside), Some(OMP_WORDS), "{inside}");
    }
    for outside in ["14.8.9", "14.9.3", "15.0.0", "latest", ""] {
        assert_eq!(words_in(&rows, omp(), outside), None, "{outside:?}");
    }
    // A row is for its own agent: pi's window is not omp's, and pi's own words are pi's.
    assert_eq!(words_in(&rows, VendorId::Pi, "1.1.5"), Some("This pi 1.1 loses its session. Move to 1.2."));
    assert_eq!(words_in(&rows, omp(), "1.1.5"), None);
    assert_eq!(words_in(&rows, VendorId::Claude, "14.9.1"), None, "an agent the file does not name has no row");
}

#[test]
fn the_request_is_a_plain_one_for_the_file_at_the_head_of_the_repository_and_names_no_login_and_no_version() {
    let (_scratch, dir, data) = folders("request");
    let program = curl(&dir, TWO_ROWS, 0);
    refresh(program.as_os_str(), REPO, &data, NOW);
    let calls = std::fs::read_to_string(dir.join("calls")).unwrap();
    let words: Vec<&str> = calls.lines().collect();
    // MENDED to the new fact: the words of every request of the updater (`transport::words`): https for the address and for a redirect, none followed, fifteen seconds to connect, forty-five in all.
    assert_eq!(
        words,
        [
            "-q",
            "--silent",
            "--fail",
            "--proto",
            "=https",
            "--proto-redir",
            "=https",
            "--max-redirs",
            "0",
            "--connect-timeout",
            "15",
            "--max-time",
            "45",
            "--user-agent",
            "Cursio",
            "--",
            "https://raw.githubusercontent.com/cursio-dev/cursio/HEAD/known_bad.json",
            "--end"
        ]
    );
    assert!(!words.iter().any(|word| matches!(*word, "-L" | "--location" | "-H" | "--header" | "-u" | "--user" | "-b" | "--cookie")), "nothing is followed, nothing is said of a person");
    assert!(!calls.contains(env!("CARGO_PKG_VERSION")), "no version of this app is in the request");
}

#[test]
fn no_file_is_the_cards_rows_alone_and_a_copy_that_is_not_there_is_no_rows() {
    let (_scratch, _dir, data) = folders("none");
    assert_eq!(kept_in(&data), Vec::new());
    assert_eq!(kept_in(&data.join("not-here")), Vec::new());
    // The built-in rows of a card are what they were: pi has its own and the others none, whatever the file does.
    assert!(!VendorId::Pi.spec().known_bad.is_empty());
    assert!(rows_for(VendorId::Pi.spec()).is_empty(), "under a test the file is read from what the test gave, and it gave none");
}

#[test]
fn a_404_reads_as_no_file_lets_go_of_the_copy_that_was_kept_and_counts_for_its_hour() {
    let (_scratch, dir, data) = folders("gone");
    let program = curl(&dir, TWO_ROWS, 0);
    assert_eq!(refresh(program.as_os_str(), REPO, &data, NOW), Refresh::Fresh);
    assert_eq!(kept_in(&data).len(), 2, "the rows of the file are whole");
    assert_eq!(kept_in(&data).len(), 2);

    // An hour later the file is gone (curl's `--fail` ends with 22 for an error page and prints no body, and the head of the same address says 404).
    answers(&dir, "", 22);
    assert_eq!(refresh(program.as_os_str(), REPO, &data, NOW + EVERY), Refresh::Gone);
    assert!(!data.join(FILE).exists(), "a row that was taken out of the file is not said any more");
    assert_eq!(kept_in(&data), Vec::new());

    // A repository that is not open says 404 at every ask: nothing is kept, and it is asked once an hour and no more.
    let before = runs(&dir);
    assert_eq!(refresh(program.as_os_str(), REPO, &data, NOW + EVERY + 59 * 60), Refresh::NotDue);
    assert_eq!(runs(&dir), before, "an ask inside the hour starts no curl");
    assert_eq!(refresh(program.as_os_str(), REPO, &data, NOW + 2 * EVERY), Refresh::Gone);
    // MENDED to the new fact: a 404 is told from the other errors by one more ask of the same address (its head), so the hour's ask is two runs of curl and not one.
    assert_eq!(runs(&dir), before + 2);
}

#[test]
fn an_error_that_is_no_404_says_nothing_of_the_file_and_the_copy_that_was_kept_stays() {
    let (_scratch, dir, data) = folders("busy");
    let program = curl(&dir, TWO_ROWS, 0);
    assert_eq!(refresh(program.as_os_str(), REPO, &data, NOW), Refresh::Fresh);
    assert_eq!(kept_in(&data).len(), 2, "the rows of the file are whole");

    // A host in trouble for an hour: a rate limit, a refusal for now, a gateway that is down. `--fail` ends with 22 for each, as it does for a 404.
    answers(&dir, "", 22);
    for (n, status) in ["429 Too Many Requests", "403 Forbidden", "500 Internal Server Error", "502 Bad Gateway", "503 Service Unavailable", "504 Gateway Timeout"].into_iter().enumerate() {
        head_says(&dir, &format!("HTTP/2 {status}\r\ncontent-type: text/plain\r\n\r\n"));
        assert_eq!(refresh(program.as_os_str(), REPO, &data, NOW + EVERY * (n as u64 + 1)), Refresh::Unreachable, "{status}");
        assert_eq!(std::fs::read_to_string(data.join(FILE)).unwrap(), TWO_ROWS, "{status}: the copy stays as it was");
        assert_eq!(kept_in(&data).len(), 2, "{status}");
    }
    // A head that has no status in it says nothing of the file either.
    let at = NOW + EVERY * 10;
    head_says(&dir, "");
    assert_eq!(refresh(program.as_os_str(), REPO, &data, at), Refresh::Unreachable, "a head with nothing in it");
    head_says(&dir, "this is no head\r\n");
    assert_eq!(refresh(program.as_os_str(), REPO, &data, at + EVERY), Refresh::Unreachable, "a head with no status in it");
    assert_eq!(kept_in(&data).len(), 2);

    // The two answers that do say there is no file let go of it, and a 410 says it as a 404 does.
    for (n, status) in ["404 Not Found", "410 Gone"].into_iter().enumerate() {
        answers(&dir, TWO_ROWS, 0);
        assert_eq!(refresh(program.as_os_str(), REPO, &data, at + EVERY * (2 * n as u64 + 3)), Refresh::Fresh, "{status}: the good file first");
        answers(&dir, "", 22);
        head_says(&dir, &format!("HTTP/2 {status}\r\n\r\n"));
        assert_eq!(refresh(program.as_os_str(), REPO, &data, at + EVERY * (2 * n as u64 + 4)), Refresh::Gone, "{status}");
        assert!(!data.join(FILE).exists(), "{status}: nothing is kept of a file that is gone");
    }
}

#[test]
fn a_body_that_is_no_file_of_this_shape_is_read_as_no_file_and_lets_go_of_the_copy() {
    let (_scratch, dir, data) = folders("garbage");
    let program = curl(&dir, TWO_ROWS, 0);
    assert_eq!(refresh(program.as_os_str(), REPO, &data, NOW), Refresh::Fresh);
    assert_eq!(kept_in(&data).len(), 2, "the rows of the file are whole");

    let too_long = format!("{{\"known_bad\": [], \"pad\": \"{}\"}}", "x".repeat(70 * 1024));
    let bad = [
        "not json at all",
        "",
        "[]",
        "[{\"agent\": \"omp\", \"from\": \"1.0.0\", \"before\": \"2.0.0\"}]",
        "{\"other\": []}",
        "{\"known_bad\": 3}",
        "{\"known_bad\": {\"agent\": \"omp\"}}",
        "<html><body>Sign in to GitHub</body></html>",
        too_long.as_str(),
    ];
    for (n, body) in bad.iter().enumerate() {
        // Each is read an hour after the one before it, and each leaves a good copy to let go of.
        let now = NOW + EVERY * (2 * n as u64 + 1);
        answers(&dir, TWO_ROWS, 0);
        assert_eq!(refresh(program.as_os_str(), REPO, &data, now), Refresh::Fresh, "{n}: the good file first");
        answers(&dir, body, 0);
        assert_eq!(refresh(program.as_os_str(), REPO, &data, now + EVERY), Refresh::Garbage, "{n}: {:?}", body.chars().take(40).collect::<String>());
        assert!(!data.join(FILE).exists(), "{n}: nothing is kept of it");
        assert_eq!(kept_in(&data), Vec::new(), "{n}");
    }
}

#[test]
fn an_ask_that_got_no_answer_leaves_the_copy_for_the_start_with_no_network_and_counts_for_its_hour() {
    let (_scratch, dir, data) = folders("offline");
    let program = curl(&dir, TWO_ROWS, 0);
    assert_eq!(refresh(program.as_os_str(), REPO, &data, NOW), Refresh::Fresh);
    assert_eq!(kept_in(&data).len(), 2, "the rows of the file are whole");
    // curl's own codes for a host that is not found (6), a connection that is refused (7) and a timeout (28): no answer is no news.
    for (n, code) in [6, 7, 28, 35].into_iter().enumerate() {
        answers(&dir, "", code);
        assert_eq!(refresh(program.as_os_str(), REPO, &data, NOW + EVERY * (n as u64 + 1)), Refresh::Unreachable, "exit {code}");
        assert_eq!(std::fs::read_to_string(data.join(FILE)).unwrap(), TWO_ROWS, "exit {code}: the copy stays as it was");
        assert_eq!(kept_in(&data).len(), 2);
    }
    // A program that cannot be started is no answer either.
    assert_eq!(refresh(dir.join("no-such-curl").as_os_str(), REPO, &data, NOW + EVERY * 10), Refresh::Unreachable);
    assert_eq!(kept_in(&data).len(), 2);
}

#[test]
fn a_row_that_is_not_whole_is_left_out_and_the_others_stand() {
    let file = r#"{"known_bad": [
      {"agent": "omp", "from": "14.9.0", "before": "14.9.3"},
      {"agent": "no-such-agent", "from": "1.0.0", "before": "2.0.0"},
      {"agent": "pi", "from": "not a version", "before": "2.0.0"},
      {"agent": "pi", "from": "1.0.0", "before": "latest"},
      {"agent": "pi", "from": "2.0.0", "before": "1.0.0"},
      {"agent": "pi", "from": "1.0.0", "before": "1.0.0"},
      {"agent": 7, "from": "1.0.0", "before": "2.0.0"},
      {"agent": "codex", "from": 1, "before": "2.0.0"},
      {"agent": "codex", "before": "2.0.0"},
      "a bare word",
      null,
      {"agent": "codex", "from": "v0.100.0", "before": "rust-v0.101.0", "words": "Codex 0.100 stalls."}
    ]}"#;
    let rows = parse(file.as_bytes()).expect("a file with a list is a file");
    let said: Vec<(VendorId, &str, &str)> = rows.iter().map(|row| (row.agent, row.from.as_str(), row.before.as_str())).collect();
    assert_eq!(said, [(omp(), "14.9.0", "14.9.3"), (VendorId::Codex, "0.100.0", "0.101.0")], "the tags are read as versions, as the update check reads them");
    // A file that says that nothing is known to be bad is a file, and has no rows.
    assert_eq!(parse(b"{\"known_bad\": []}"), Some(Vec::new()));
    assert_eq!(parse(b"{\"known_bad\": [], \"later\": {\"anything\": true}}"), Some(Vec::new()), "what a later version of the file adds is not read");
}

#[test]
fn the_words_of_a_row_are_one_line_of_at_most_three_hundred_characters_and_a_row_with_none_says_the_cards() {
    let long = "w".repeat(400);
    let file = format!(
        r#"{{"known_bad": [
          {{"agent": "omp", "from": "1.0.0", "before": "2.0.0", "words": "first line\nsecond\tline\r\n\u0007 bell   and   spaces"}},
          {{"agent": "pi", "from": "1.0.0", "before": "2.0.0", "words": "   "}},
          {{"agent": "codex", "from": "1.0.0", "before": "2.0.0", "words": "{long}"}},
          {{"agent": "gemini", "from": "1.0.0", "before": "2.0.0", "words": 5}}
        ]}}"#
    );
    let rows = parse(file.as_bytes()).unwrap();
    assert_eq!(rows[0].words, "first line second line bell and spaces", "one line, no control character, the spaces closed up");
    assert_eq!(rows[1].words, "This version of pi is known not to work with Cursio.", "words of nothing are no words");
    assert_eq!(rows[2].words.chars().count(), 300);
    assert_eq!(rows[3].words, "This version of Gemini CLI is known not to work with Cursio.", "words that are not text are no words");
    for row in &rows {
        assert!(!row.words.contains(['\n', '\r', '\t']) && !row.words.chars().any(char::is_control), "{:?}", row.words);
    }
}

#[test]
fn a_window_covers_from_its_start_to_just_below_its_end_and_no_text_that_is_not_a_version() {
    let row = Row { agent: omp(), from: "14.9.0".into(), before: "15.0.0".into(), words: "x" };
    for inside in ["14.9.0", "14.9.1", "14.99.99", "15.0.0-beta.1"] {
        assert!(row.covers(inside), "{inside}");
    }
    for outside in ["14.8.99", "15.0.0", "15.0.1", "16.0.0"] {
        assert!(!row.covers(outside), "{outside}");
    }
    for not_a_version in ["", " ", "latest", "omp", "1..2", "build 9"] {
        assert!(!row.covers(not_a_version), "{not_a_version:?}");
    }
}

#[test]
fn an_hour_lies_between_two_asks_counted_from_the_last_try_and_a_clock_put_back_asks_again() {
    let (_scratch, dir, data) = folders("hour");
    let program = curl(&dir, TWO_ROWS, 0);
    assert!(due(&data, NOW), "nothing was ever asked");
    assert_eq!(refresh(program.as_os_str(), REPO, &data, NOW), Refresh::Fresh);
    assert_eq!(kept_in(&data).len(), 2, "the rows of the file are whole");
    assert!(!due(&data, NOW + 1) && !due(&data, NOW + EVERY - 1));
    assert_eq!(refresh(program.as_os_str(), REPO, &data, NOW + EVERY - 1), Refresh::NotDue);
    assert_eq!(runs(&dir), 1);
    assert!(due(&data, NOW + EVERY));
    // The clock was put back: the last try is in the future, which counts for nothing.
    assert!(due(&data, NOW - 100));
    // A try that came to nothing counts as much as one that did: it is written before the request.
    answers(&dir, "", 6);
    assert_eq!(refresh(program.as_os_str(), REPO, &data, NOW + EVERY), Refresh::Unreachable);
    assert_eq!(refresh(program.as_os_str(), REPO, &data, NOW + EVERY + 1), Refresh::NotDue);
    // MENDED to the new fact: an ask whose road failed is made again twice before it says so (the request and two tries), and the ask inside the hour starts nothing.
    assert_eq!(runs(&dir), 1 + 3);
}

#[test]
fn what_the_file_says_is_text_and_is_never_run() {
    let (_scratch, dir, data) = folders("data");
    let marker = dir.join("ran");
    let words = format!("$(touch {}) && open https://example.org", marker.display());
    let file = format!(r#"{{"known_bad": [{{"agent": "omp", "from": "1.0.0", "before": "2.0.0", "words": {words:?}}}]}}"#);
    let program = curl(&dir, &file, 0);
    assert_eq!(refresh(program.as_os_str(), REPO, &data, NOW), Refresh::Fresh);
    assert_eq!(kept_in(&data).len(), 1, "the rows of the file are whole");
    let rows = kept_in(&data);
    assert_eq!(words_in(&rows, omp(), "1.5.0"), Some(words.as_str()), "the words are the text, as it was written");
    assert!(!marker.exists(), "nothing in the file was run");
    // The only thing started was the stand-in itself, once.
    assert_eq!(runs(&dir), 1);
}

#[test]
fn a_row_of_the_file_is_said_for_an_agent_whose_card_has_none_and_a_card_row_still_says_its_own() {
    let (_scratch, dir, _data) = folders("catalogue");
    let dirs = [dir.clone()];
    let says = |name: &str, line: &str| {
        program(
            &dir,
            name,
            &format!("#!/bin/sh\nif [ \"$1\" = \"--version\" ]; then echo '{line}'; exit 0; fi\nexit 1\n"),
            &format!("if not \"%~1\"==\"--version\" exit /b 1\necho {line}\nexit /b 0"),
        )
    };
    let long = Duration::from_secs(30);
    let rows = parse(TWO_ROWS.as_bytes()).unwrap();

    // Without the file omp has no row, and the program is not even asked.
    says("omp", "omp 14.9.1");
    assert_eq!(crate::catalogue::known_bad_with(VendorId::Omp.spec(), &dirs, long, None), None);
    // With it, a version inside the window gets the sentence, and one outside gets none.
    rows_in_tests(rows.clone());
    assert_eq!(crate::catalogue::known_bad_with(VendorId::Omp.spec(), &dirs, long, None), Some(OMP_WORDS));
    says("omp", "omp 14.9.3");
    assert_eq!(crate::catalogue::known_bad_with(VendorId::Omp.spec(), &dirs, long, None), None);
    // Pi has a built-in row (0.0.0 up to 1.0.0) and a row in the file (1.0.0 up to 1.2.0): each says its own, and the card's wins where both cover.
    says("pi", "pi 0.73.1");
    let card = VendorId::Pi.spec().known_bad[0].words;
    assert_eq!(crate::catalogue::known_bad_with(VendorId::Pi.spec(), &dirs, long, None), Some(card));
    says("pi", "pi 1.1.5");
    assert_eq!(crate::catalogue::known_bad_with(VendorId::Pi.spec(), &dirs, long, None), Some("This pi 1.1 loses its session. Move to 1.2."));
    says("pi", "pi 1.3.0");
    assert_eq!(crate::catalogue::known_bad_with(VendorId::Pi.spec(), &dirs, long, None), None);
    // Where both cover a version the card says its own words: a file adds to a card and never replaces what the card knows.
    rows_in_tests(parse(br#"{"known_bad": [{"agent": "pi", "from": "0.5.0", "before": "0.9.0", "words": "The file's words."}]}"#).unwrap());
    says("pi", "pi 0.73.1");
    assert_eq!(crate::catalogue::known_bad_with(VendorId::Pi.spec(), &dirs, long, None), Some(card));
    // An agent that neither has nor is named is not asked at all.
    says("claude", "0.1.0");
    assert_eq!(crate::catalogue::known_bad_with(VendorId::Claude.spec(), &dirs, long, None), None);
    rows_in_tests(Vec::new());
}

#[test]
fn the_sentences_that_a_run_keeps_are_the_same_text_once_and_bounded() {
    let (_scratch, dir, data) = folders("sentences");
    let program = curl(&dir, TWO_ROWS, 0);
    refresh(program.as_os_str(), REPO, &data, NOW);
    let first = kept_in(&data);
    let second = kept_in(&data);
    // The same sentence is the same text in memory: reading the copy again does not keep another.
    assert!(std::ptr::eq(first[0].words, second[0].words));
    assert!(std::ptr::eq(first[1].words, second[1].words));
}
