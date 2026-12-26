//! The check, each rule with a test. What runs here is a stand-in for `curl`: a script of the test's own, staged by `testkit::stage` (whole
//! under its name, runnable at once; on Windows a batch file of `testkit::stage_windows`), that writes down how it was asked and says what the test put in `head.txt`. No test starts the real
//! `curl`, reaches a network or reads the environment: the program and the repository are given.

use super::*;
use crate::testkit::stage_windows::program;

const REPO: &str = "cursio-dev/cursio";
const NOW: u64 = 1_800_000_000;

/// A folder of this test's own: new and empty, and gone when the test ends, whether it passed or failed.
fn folder(name: &str) -> PathBuf {
    let dir = crate::testkit::scratch::fresh(&format!("update-check-{name}"));
    assert!(!dir.to_string_lossy().contains('\''), "the script below quotes the folder in single quotes");
    dir
}

/// The head that GitHub gives for a release.
fn tag_head(tag: &str) -> String {
    format!("HTTP/2 302 \r\nserver: GitHub.com\r\nlocation: https://github.com/{REPO}/releases/tag/{tag}\r\ncontent-length: 0\r\n\r\n")
}

/// A `curl` that writes down its arguments (a line for each, then `--end`) in `calls` and prints what `head.txt` holds, then ends with
/// `exit`. The head is a file so that a test can change the answer between two runs.
fn curl(dir: &Path, head: &str, exit: i32) -> PathBuf {
    std::fs::write(dir.join("head.txt"), head).unwrap();
    let here = dir.display();
    program(
        dir,
        "curl",
        &format!("#!/bin/sh\nprintf '%s\\n' \"$@\" >> '{here}/calls'\nprintf -- '--end\\n' >> '{here}/calls'\ncat '{here}/head.txt'\nexit {exit}\n"),
        // The batch file is given each word in quotes, which `%~1` takes off, and the folder it is in is kept before `shift` moves `%0` along with the words.
        &format!(
            r#"set "here=%~dp0"
:next
if "%~1"=="" goto done
>>"%here%calls" echo %~1
shift
goto next
:done
>>"%here%calls" echo --end
type "%here%head.txt"
exit /b {exit}"#
        ),
    )
}

/// How many times the stand-in was started.
fn runs(dir: &Path) -> usize {
    std::fs::read_to_string(dir.join("calls")).map_or(0, |calls| calls.lines().filter(|line| *line == "--end").count())
}

#[test]
fn the_request_is_one_head_of_the_latest_page_that_is_not_followed_and_names_no_version() {
    let dir = folder("request");
    let program = curl(&dir, &tag_head("v0.1.0-alpha.2"), 0);
    assert_eq!(ask(program.as_os_str(), REPO), Answer::Newest("0.1.0-alpha.2".into()));
    let calls = std::fs::read_to_string(dir.join("calls")).unwrap();
    let words: Vec<&str> = calls.lines().collect();
    // MENDED to the new fact: the words are the ones that every request of the updater is made of (`transport::words`): https only for the address and for a redirect, none followed, fifteen seconds to
    // connect and forty-five in all (the head had ten), and the same user agent. A head asked for here goes the direct road: a test's own run reads no proxy.
    assert_eq!(
        words,
        [
            "-q",
            "--silent",
            "--head",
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
            "https://github.com/cursio-dev/cursio/releases/latest",
            "--end"
        ]
    );
    assert!(!words.iter().any(|word| matches!(*word, "-L" | "--location")), "the redirect is read, never followed");
    assert!(!calls.contains(env!("CARGO_PKG_VERSION")), "no version of this app is in the request");
}

#[test]
fn an_answer_is_kept_for_a_day_and_the_program_is_not_started_again_inside_it() {
    let dir = folder("day");
    let path = dir.join("update.json");
    let program = curl(&dir, &tag_head("v0.1.0-alpha.2"), 0);
    let first = run(program.as_os_str(), REPO, &path, NOW);
    assert_eq!((first.answered, first.newest.as_str(), first.failed.len()), (NOW, "0.1.0-alpha.2", 0));
    assert_eq!(runs(&dir), 1);
    assert_eq!(Record::load(&path), first, "what came is in the file");
    // The same day, at the start of another window or after a restart: what was found is given, nothing is asked.
    let again = run(program.as_os_str(), REPO, &path, NOW + DAY - 1);
    assert_eq!(again, first);
    assert_eq!(runs(&dir), 1, "a second start inside 24 hours starts no curl");
    // A day after the answer it is asked again, and the new answer replaces the old.
    std::fs::write(dir.join("head.txt"), tag_head("v0.1.0-alpha.3")).unwrap();
    let next = run(program.as_os_str(), REPO, &path, NOW + DAY);
    assert_eq!((next.answered, next.newest.as_str()), (NOW + DAY, "0.1.0-alpha.3"));
    assert_eq!(runs(&dir), 2);
}

#[test]
fn a_repository_with_no_full_release_yet_is_an_answer_that_names_no_version() {
    let dir = folder("none");
    let path = dir.join("update.json");
    let head = format!("HTTP/2 302 \r\nlocation: https://github.com/{REPO}/releases\r\n\r\n");
    let program = curl(&dir, &head, 0);
    let record = run(program.as_os_str(), REPO, &path, NOW);
    assert_eq!((record.answered, record.newest.as_str()), (NOW, ""), "it is an answer: not asked again today");
    assert_eq!(record.newer_than("0.1.0-alpha.1"), None);
    run(program.as_os_str(), REPO, &path, NOW + 60);
    assert_eq!(runs(&dir), 1);
}

#[test]
fn a_failed_answer_is_retried_at_the_next_start_and_never_more_than_twice_in_a_day() {
    let dir = folder("failed");
    let path = dir.join("update.json");
    let program = curl(&dir, "HTTP/2 404 \r\ncontent-type: text/html\r\n\r\n", 0);
    let first = run(program.as_os_str(), REPO, &path, NOW);
    assert_eq!((first.answered, first.newest.as_str(), first.failed.as_slice()), (0, "", &[NOW][..]), "nothing is said, the failure is counted");
    let second = run(program.as_os_str(), REPO, &path, NOW + 600);
    assert_eq!(runs(&dir), 2, "the next start asks again");
    assert_eq!(second.failed, [NOW, NOW + 600]);
    run(program.as_os_str(), REPO, &path, NOW + 1_200);
    assert_eq!(runs(&dir), 2, "and then not the third time in a day");
    // The first failure is a day old at NOW + DAY, and the day goes on from the second.
    let later = run(program.as_os_str(), REPO, &path, NOW + DAY + 1);
    assert_eq!(runs(&dir), 3, "a day later it asks again");
    assert_eq!(later.failed, [NOW + 600, NOW + DAY + 1], "what is older than a day is forgotten");
}

#[test]
fn a_failed_ask_leaves_what_was_found_before_it_and_a_failed_program_says_nothing() {
    let dir = folder("kept");
    let path = dir.join("update.json");
    let program = curl(&dir, &tag_head("v0.1.0-alpha.2"), 0);
    run(program.as_os_str(), REPO, &path, NOW);
    // A day later there is no network: curl ends in an error and has printed nothing.
    let program = curl(&dir, "", 6);
    let record = run(program.as_os_str(), REPO, &path, NOW + DAY);
    assert_eq!(record.newest, "0.1.0-alpha.2", "a failed ask does not take back what was found");
    assert_eq!((record.answered, record.failed.as_slice()), (NOW, &[NOW + DAY][..]));
    // A program that is not there at all is the same: nothing, and no panic.
    assert_eq!(ask(OsStr::new("/nonexistent/cursio-test/curl"), REPO), Answer::Nothing);
    // And one that ends in an error after it printed a good head is not believed.
    let program = curl(&dir, &tag_head("v9.9.9"), 28);
    assert_eq!(ask(program.as_os_str(), REPO), Answer::Nothing);
}

#[test]
fn what_a_program_writes_is_read_to_a_limit_and_a_flood_is_not_an_answer() {
    let dir = folder("flood");
    let program = curl(&dir, &"x-padding: aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\n".repeat(1_000), 0);
    assert_eq!(ask(program.as_os_str(), REPO), Answer::Nothing);
    let flood = format!("{}{}", tag_head("v9.9.9"), "z".repeat(MOST_HEAD_BYTES as usize));
    let program = curl(&dir, &flood, 0);
    assert_eq!(ask(program.as_os_str(), REPO), Answer::Nothing, "a head with a flood after it is not GitHub's");
}

#[test]
fn the_head_of_a_redirect_is_read_as_one_of_three_answers() {
    let tag = |location: &str| format!("HTTP/2 302 \r\nlocation: {location}\r\n\r\n");
    let table = [
        (tag("https://github.com/cursio-dev/cursio/releases/tag/v0.1.0-alpha.2"), Answer::Newest("0.1.0-alpha.2".into())),
        (tag("https://github.com/cursio-dev/cursio/releases/tag/v0.1.0"), Answer::Newest("0.1.0".into())),
        (tag("https://github.com/cursio-dev/cursio/releases/tag/rust-v0.164.0"), Answer::Newest("0.164.0".into())),
        (tag("https://github.com/Cursio-Dev/Cursio/releases/tag/v1.0.0"), Answer::Newest("1.0.0".into())),
        (tag("https://GitHub.com/cursio-dev/cursio/releases/tag/v1.0.0"), Answer::Newest("1.0.0".into())),
        (tag("/cursio-dev/cursio/releases/tag/v1.0.0"), Answer::Newest("1.0.0".into())),
        (tag("https://github.com/cursio-dev/cursio/releases/tag/v1.0.0/"), Answer::Newest("1.0.0".into())),
        (tag("https://github.com/cursio-dev/cursio/releases/tag/v1.0.0?x=1#y"), Answer::Newest("1.0.0".into())),
        ("HTTP/1.1 301 Moved Permanently\nLocation:   https://github.com/cursio-dev/cursio/releases/tag/v2.0.0  \n\n".into(), Answer::Newest("2.0.0".into())),
        (tag("https://github.com/cursio-dev/cursio/releases"), Answer::NoRelease),
        (tag("https://github.com/cursio-dev/cursio/releases/"), Answer::NoRelease),
        // Nothing: a login page, a repository that was renamed, another place, a tag that is not a version, a tag with a path in it.
        (tag("https://github.com/login?return_to=%2Fcursio-dev%2Fcursio%2Freleases%2Flatest"), Answer::Nothing),
        (tag("https://github.com/other/name/releases/latest"), Answer::Nothing),
        (tag("https://github.com/other/name/releases/tag/v1.0.0"), Answer::Nothing),
        (tag("https://github.com/cursio-dev/cursio/releases/latest"), Answer::Nothing),
        (tag("https://github.com/cursio-dev/cursio/releases/tag/latest"), Answer::Nothing),
        (tag("https://github.com/cursio-dev/cursio/releases/tag/v1.0.0/extra"), Answer::Nothing),
        (tag("https://github.com/cursio-dev/cursio/releases/tag/"), Answer::Nothing),
        (tag("https://github.com/cursio-dev/cursio"), Answer::Nothing),
        (tag("https://github.com.example.org/cursio-dev/cursio/releases/tag/v1.0.0"), Answer::Nothing),
        (tag("https://github.com@example.org/cursio-dev/cursio/releases/tag/v1.0.0"), Answer::Nothing),
        (tag("http://github.com/cursio-dev/cursio/releases/tag/v1.0.0"), Answer::Nothing),
        (tag("https://example.org/cursio-dev/cursio/releases/tag/v1.0.0"), Answer::Nothing),
        (tag("//example.org/cursio-dev/cursio/releases/tag/v1.0.0"), Answer::Nothing),
        (tag(""), Answer::Nothing),
        ("HTTP/2 302 \r\ncontent-length: 0\r\n\r\n".into(), Answer::Nothing),
        ("HTTP/2 404 \r\nlocation: https://github.com/cursio-dev/cursio/releases/tag/v1.0.0\r\n\r\n".into(), Answer::Nothing),
        ("HTTP/2 200 \r\nlocation: https://github.com/cursio-dev/cursio/releases/tag/v1.0.0\r\n\r\n".into(), Answer::Nothing),
        ("HTTP/2 500 \r\n\r\n".into(), Answer::Nothing),
        ("HTTP/2\r\n\r\n".into(), Answer::Nothing),
        ("not http at all".into(), Answer::Nothing),
        // A location that comes after the empty line is part of a body, not a header.
        ("HTTP/2 302 \r\n\r\nlocation: https://github.com/cursio-dev/cursio/releases/tag/v1.0.0\r\n".into(), Answer::Nothing),
        (String::new(), Answer::Nothing),
    ];
    for (head, want) in table {
        assert_eq!(read_head(&head, REPO), want, "{head:?}");
    }
}

#[test]
fn a_hostile_head_is_nothing_and_is_answered_at_once() {
    let started = std::time::Instant::now();
    let long_tag = "9".repeat(5_000);
    let heads = [
        format!("HTTP/2 302 \r\nlocation: https://github.com/{REPO}/releases/tag/v{long_tag}\r\n\r\n"),
        format!("HTTP/2 302 \r\nlocation: https://github.com/{REPO}/releases/tag/{}\r\n\r\n", "v1.".repeat(2_000)),
        format!("HTTP/2 302 \r\nlocation: {}\r\n\r\n", "/".repeat(5_000)),
        format!("HTTP/2 302 \r\n{}location: https://github.com/{REPO}/releases/tag/v1.0.0\r\n\r\n", "a: b\r\n".repeat(5_000)),
        "HTTP/2 302 \r\nlocation: https://github.com/\u{1F642}/\u{1F642}/releases/tag/v1\r\n\r\n".to_string(),
        "\u{0}\u{0}\u{0}".to_string(),
        "HTTP/2 99999999999999999999 \r\nlocation: x\r\n\r\n".to_string(),
    ];
    for head in &heads {
        let answer = read_head(head, REPO);
        // The one that has its location after thousands of other headers is read: the headers are what they are, and the tag is a version.
        if head.contains("a: b") {
            assert_eq!(answer, Answer::Newest("1.0.0".into()));
        } else {
            assert_eq!(answer, Answer::Nothing, "{:?}", head.chars().take(80).collect::<String>());
        }
    }
    assert!(started.elapsed() < crate::testkit::slack_for(std::time::Duration::from_secs(1)), "it took {:?}", started.elapsed());
}

#[test]
fn a_repository_is_told_by_the_run_before_the_build_and_neither_means_nobody_asks() {
    assert_eq!(repo_from(None, None), None, "a developer's build, a trial window and a test: nothing is asked");
    assert_eq!(repo_from(Some(""), Some("")), None);
    assert_eq!(repo_from(Some("  "), None), None);
    assert_eq!(repo_from(Some("a/b"), None).as_deref(), Some("a/b"));
    assert_eq!(repo_from(None, Some("c/d")).as_deref(), Some("c/d"));
    assert_eq!(repo_from(Some("a/b"), Some("c/d")).as_deref(), Some("a/b"), "the run's word wins");
    assert_eq!(repo_from(Some(" a/b \n"), Some("c/d")).as_deref(), Some("a/b"));
    assert_eq!(repo_from(Some(""), Some("c/d")).as_deref(), Some("c/d"), "an empty word is no word");
    // A word that is not OWNER/NAME is nobody, and the build's is not put in its place.
    assert_eq!(repo_from(Some("not a repository"), Some("c/d")), None);
}

#[test]
fn only_owner_slash_name_is_a_repository() {
    for good in ["cursio-dev/cursio", "a/b", "A_b.c/d-e.f", "zuevrs/cursio_1.0"] {
        assert!(valid_repo(good), "{good}");
    }
    for bad in [
        "", "/", "a", "a/", "/b", "a/b/c", "a b/c", "a/b c", "../x", "a/..", "./b", "a/.", "a/b?x=1", "a/b#x", "a:b/c", "a@b/c", "https://a/b", "a\\b/c", "a/b\n", "\u{1F642}/b",
        "a/\u{1F642}",
    ] {
        assert!(!valid_repo(bad), "{bad:?}");
    }
    assert!(!valid_repo(&format!("{}/b", "a".repeat(101))), "a name is at most 100 characters");
    assert!(valid_repo(&format!("{}/b", "a".repeat(100))));
    assert_eq!(latest_url("cursio-dev/cursio"), "https://github.com/cursio-dev/cursio/releases/latest");
}

#[test]
fn it_is_due_when_no_answer_is_a_day_old_and_fewer_than_two_asks_failed_in_the_day() {
    let record = |answered: u64, failed: &[u64]| Record { answered, failed: failed.to_vec(), ..Record::default() };
    // No answer yet.
    assert!(due(&Record::default(), NOW));
    // An answer: good for 24 hours to the second.
    assert!(!due(&record(NOW, &[]), NOW));
    assert!(!due(&record(NOW, &[]), NOW + DAY - 1));
    assert!(due(&record(NOW, &[]), NOW + DAY));
    // A clock that was put back: an answer from the future is no answer.
    assert!(due(&record(NOW + 5 * DAY, &[]), NOW));
    // Asks that failed: one is retried, two are not, until the first is a day old.
    assert!(due(&record(0, &[NOW - 10]), NOW));
    assert!(!due(&record(0, &[NOW - 20, NOW - 10]), NOW));
    assert!(due(&record(0, &[NOW - DAY, NOW - 10]), NOW), "one of the two is a day old: it is forgotten");
    assert!(due(&record(0, &[NOW + DAY, NOW + DAY]), NOW), "failures that are dated in the future are no failures");
    // An old answer and one failed ask today.
    assert!(due(&record(NOW - 3 * DAY, &[NOW - 10]), NOW));
    assert!(!due(&record(NOW - 3 * DAY, &[NOW - 20, NOW - 10]), NOW));
    // Numbers that a file may hold and a sum would overflow.
    assert!(due(&record(u64::MAX, &[u64::MAX, u64::MAX]), 0));
    assert!(!due(&record(u64::MAX, &[]), u64::MAX));
}

#[test]
fn a_window_asks_when_no_agent_works_and_waits_a_minute_ten_times_when_one_does() {
    for waited in [0, 1, 9, 10, 11, 1_000] {
        assert_eq!(step(false, waited), Step::Ask, "no agent at work, waited {waited}");
    }
    for waited in 0..MOST_WAITS {
        assert_eq!(step(true, waited), Step::Wait, "at work, waited {waited}");
    }
    for waited in [MOST_WAITS, MOST_WAITS + 1, u32::MAX] {
        assert_eq!(step(true, waited), Step::GiveUp, "at work, waited {waited}");
    }
    assert_eq!((WAIT, MOST_WAITS), (Duration::from_secs(60), 10));
}

#[test]
fn what_is_kept_is_read_back_and_a_file_that_cannot_be_read_is_set_aside_not_lost() {
    let dir = folder("record");
    let path = dir.join("update.json");
    assert_eq!(Record::load(&path), Record::default(), "no file: nothing known, so it asks at once");
    let record = Record { answered: NOW, newest: "0.1.0-alpha.2".into(), failed: vec![NOW - 5], shown: "0.1.0-alpha.2".into(), ..Record::default() };
    record.save(&path);
    assert_eq!(Record::load(&path), record);
    // What a newer build keeps besides is ignored, and what is missing is empty.
    std::fs::write(&path, r#"{"answered": 7, "from_the_future": [1, 2, 3]}"#).unwrap();
    assert_eq!(Record::load(&path), Record { answered: 7, ..Record::default() });
    // A file that is not a record is a record of nothing, and is kept beside before the next save takes its place.
    std::fs::write(&path, "{ not json").unwrap();
    assert_eq!(Record::load(&path), Record::default());
    assert_eq!(std::fs::read_to_string(dir.join("update.json.bad")).unwrap(), "{ not json");
    // A file that someone filled with failures does not fill the memory.
    let many: Vec<u64> = (0..10_000).collect();
    std::fs::write(&path, serde_json::to_vec(&Record { failed: many, ..Record::default() }).unwrap()).unwrap();
    assert!(Record::load(&path).failed.len() <= 4);
}

#[test]
fn a_record_names_a_newer_version_only_when_it_is_newer_than_the_one_that_runs() {
    let record = Record { newest: "0.1.0-alpha.2".into(), ..Record::default() };
    assert_eq!(record.newer_than("0.1.0-alpha.1"), Some("0.1.0-alpha.2"));
    assert_eq!(record.newer_than("0.1.0-alpha.2"), None, "the same: nothing to show");
    assert_eq!(record.newer_than("0.1.0"), None, "the app is already ahead of the answer: nothing to show");
    assert_eq!(Record::default().newer_than("0.1.0-alpha.1"), None);
    let junk = Record { newest: "latest".into(), ..Record::default() };
    assert_eq!(junk.newer_than("0.1.0-alpha.1"), None);
}

#[test]
fn the_agents_half_runs_where_a_repository_is_told_or_the_run_is_a_persons_own_and_a_test_is_never_that() {
    // The two facts, all four ways: only a run that is no person's and is told no repository leaves the agents alone.
    assert!(agents_half_runs(true, true), "a person's window with a repository: both halves");
    assert!(agents_half_runs(true, false), "a run that is driven, with a repository told: as it always was");
    assert!(agents_half_runs(false, true), "a person's window with no repository (a build from the source): the agents' half needs none");
    assert!(!agents_half_runs(false, false), "a test, a script or a run of pictures with no repository: nothing is looked at");
    // This run is a unit test, which is no person's: the door that a person's window has is shut for it.
    assert!(!own_run());
}

#[test]
fn app_answers_survive_offline_restarts_and_only_advance_after_recovery() {
    let dir = crate::testkit::scratch::Scratch::new("app-release-retry");
    dir.create();
    let cache = dir.path().join("update.json");
    let marker = dir.path().join("update-tried");
    let restart = |record: Record| {
        record.save(&cache);
        Record::load(&cache)
    };
    let stable = |tag: &str| head_with(&tag_head(tag), REPO, update_version::app_tag);
    let initial = Record { agents_answered: NOW, agents_shown: vec!["codex 3.0.0".into()], ..Record::default() };
    let offered = restart(learn(initial, &stable("v1.2.0"), NOW, true));
    assert_eq!(offered.newer_than("1.1.0"), Some("1.2.0"));
    assert!(!due(&offered, NOW + 1));
    crate::update_tried::mark_at(&marker, "1.2.0");
    crate::update_tried::reached_at(&marker, "1.1.0");
    let offline = restart(learn(offered, &Answer::Nothing, NOW + 2, false));
    assert!(due(&offline, NOW + 3) && failed_lately(&offline, NOW + 3));
    assert!(offline.failed.is_empty());
    assert_eq!(offline.newer_than("1.1.0"), Some("1.2.0"));
    let tried = crate::update_tried::read_at(&marker);
    assert!(crate::update_tried::blocks(tried.as_deref(), "1.2.0"));
    assert!(crate::update_tried::blocks(tried.as_deref(), "1.1.9"));
    let mut stale = offline;
    for (at, tag) in [(NOW + 4, "dev-99999"), (NOW + 5, "v9.0.0-dev.42")] {
        assert_eq!(stable(tag), Answer::Nothing);
        stale = restart(learn(stale, &stable(tag), at, true));
    }
    assert!(!due(&stale, NOW + 6) && failed_lately(&stale, NOW + 6));
    let feed = format!(r#"<feed><entry><link href="https://github.com/{REPO}/releases/tag/v1.3.0"/></entry></feed>"#);
    let recovered = restart(learn(stale, &feed::read_feed(&feed, REPO), NOW + 7, false));
    assert!(!failed_lately(&recovered, NOW + 8) && !due(&recovered, NOW + 8));
    assert_eq!(recovered.newer_than("1.1.0"), Some("1.3.0"));
    assert!(!crate::update_tried::blocks(tried.as_deref(), &recovered.newest));
    assert_eq!(recovered.agents_answered, NOW);
    assert_eq!(recovered.agents_shown, ["codex 3.0.0"]);
    crate::update_tried::mark_at(&marker, &recovered.newest);
    crate::update_tried::reached_at(&marker, "1.3.0");
    assert_eq!(crate::update_tried::read_at(&marker), None);
    assert_eq!(recovered.newer_than("1.3.0"), None);
    let old = restart(learn(recovered, &stable("v1.0.0"), NOW + 9, false));
    assert_eq!(old.newer_than("1.3.0"), None);
}

#[test]
fn only_app_tags_enter_the_app_comparison() {
    for version in ["12345678", "9.0.0-dev.1", "9.0.0-abcdef1", "9.0.0+git.42", "9.0.0-alpha.01", "09.0.0"] {
        let cached = Record { newest: version.into(), answered: NOW, ..Record::default() };
        assert_eq!(cached.newer_than("1.0.0"), None);
        assert!(due(&cached, NOW + 1));
        assert!(!update_version::app_upgrade(version, "10.0.0"));
    }
    let head = tag_head("rust-v9.0.0");
    assert_eq!(read_head(&head, REPO), Answer::Newest("9.0.0".into()));
    assert_eq!(head_with(&head, REPO, update_version::app_tag), Answer::Nothing);
    assert_eq!(feed::read_feed("<feed>", REPO), Answer::Nothing);
}
