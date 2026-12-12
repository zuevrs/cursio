//! The feed that is an install script (`Feed::Script`, build285): Cursor Agent's newest build is only a date and a hash written into the address
//! that its install script downloads from. Every rule of reading it has a literal test, the hostile shapes first: no marker, a version that has
//! a letter, a space or a quote in it, two lines with the marker, a body with a NUL and a body of a megabyte. What runs here is the stand-in `curl`
//! of `agents_tests` and stand-in agents; no network and no real agent.

use super::agents::*;
use crate::vendors::{update_feed::Feed, VendorId};

use super::agents_tests::{agent, bin, curl, first_call, folder, runs, says};
#[cfg(unix)]
use crate::testkit::stage;
#[cfg(windows)]
use crate::testkit::stage_windows;

/// The text that stands before the version in Cursor Agent's script, as its card says it.
const MARKER: &str = "https://downloads.cursor.com/lab/";

/// The line of the real script that names the newest build (looked at on 2026-11-14), the build it names, and the build that runs on a Mac eight days behind.
const LINE: &str = "DOWNLOAD_URL=\"https://downloads.cursor.com/lab/2026.11.13-eacade1/${OS}/${ARCH}/agent-cli-package.tar.gz\"";
const NEWEST: &str = "2026.11.13-eacade1";
/// The build of a Cursor Agent that is eight days behind: only the test that stages `curl` and the agent says it.
const BEHIND: &str = "2026.11.05-86047df";

/// A script of the shape the real one has: words and functions around the one line.
fn script(line: &str) -> String {
    format!("#!/usr/bin/env bash\nset -euo pipefail\n\n# Install\nOS=darwin\nARCH=arm64\n\n{line}\n\necho \"Downloading...\"\ncurl -fsSL \"$DOWNLOAD_URL\" | tar --strip-components=1 -xzf -\necho done\n")
}

fn read(body: &str) -> Option<String> {
    read_script(body.as_bytes(), MARKER)
}

#[test]
fn the_build_that_the_line_names_is_the_text_after_the_marker_up_to_the_next_slash() {
    assert_eq!(read(LINE).as_deref(), Some(NEWEST));
    assert_eq!(read(&script(LINE)).as_deref(), Some(NEWEST), "the line among the others of a whole script");
    // The line may be written another way, and the version is still what stands between the marker and the next slash.
    for line in [
        "  DOWNLOAD_URL=\"https://downloads.cursor.com/lab/2026.11.13-eacade1/${OS}/${ARCH}/agent-cli-package.tar.gz\"  ",
        "curl -fsSL https://downloads.cursor.com/lab/2026.11.13-eacade1/darwin/arm64/agent-cli-package.tar.gz | tar xz",
        "URL=https://downloads.cursor.com/lab/2026.11.13-eacade1/",
        "URL=https://downloads.cursor.com/lab/2026.11.13-eacade1",
        "\tx https://downloads.cursor.com/lab/2026.11.13-eacade1/y",
    ] {
        assert_eq!(read(line).as_deref(), Some(NEWEST), "{line:?}");
    }
    // The ends of the lines of a page that was written on Windows are not part of anything.
    assert_eq!(read(&script(LINE).replace('\n', "\r\n")).as_deref(), Some(NEWEST));
    assert_eq!(read("a\r\nURL=https://downloads.cursor.com/lab/2026.11.13-eacade1\r\nb\r\n").as_deref(), Some(NEWEST), "a version that ends its line has no slash after it");
    // The marker is what is looked for, so another marker finds another place.
    assert_eq!(read_script(LINE.as_bytes(), "https://downloads.example.com/lab/"), None);
    assert_eq!(read_script(b"URL=https://downloads.example.com/lab/2026.10.22-27dcf5f/x", "https://downloads.example.com/lab/").as_deref(), Some("2026.10.22-27dcf5f"));
}

#[test]
fn a_page_with_no_line_that_has_the_marker_names_nothing() {
    for body in [
        "",
        "\n",
        "no line here",
        "<html><body>Not Found</body></html>",
        "DOWNLOAD_URL=\"https://downloads.cursor.com/stable/2026.11.13-eacade1/x\"",
        "https://downloads.cursor.com/lab",
        "https://downloads.cursor.com/lab/",
        "https://downloads.cursor.com/",
        "http://downloads.cursor.com/lab/2026.11.13-eacade1/x",
        "HTTPS://DOWNLOADS.CURSOR.COM/LAB/2026.11.13-eacade1/x",
        "https://downloads.cursor.com\n/lab/2026.11.13-eacade1/x",
    ] {
        assert_eq!(read(body), None, "{body:?}");
    }
    assert_eq!(read_script(LINE.as_bytes(), ""), None, "an empty marker is in every line, and it names nothing");
}

#[test]
fn a_version_that_is_not_a_build_of_a_day_and_a_hash_is_no_version_and_no_guess() {
    for after in [
        // Letters, spaces, quotes and the other things that are no digits and no hash.
        "latest/x", "stable/x", "2026.11.13-latest/x", "2026.11.13-eacadeg/x", "2026.11.13-EACADEZ/x", "v2026.11.13-eacade1/x", "2026.11.13 eacade1/x",
        "2026.11.13-eacade1 /x", " 2026.11.13-eacade1/x", "\"2026.11.13-eacade1\"/x", "'2026.11.13-eacade1'/x", "`2026.11.13-eacade1`/x", "2026.11.13-eacade1\"/x",
        "$VERSION/x", "${VERSION}/x", "2026.11.13-${HASH}/x", "2026.11.13-eacade1;rm -rf ~/x", "2026.11.13-eacade1&x/y", "2026.11.13-eacade1%2Fx/y",
        // Not the shape: no hash, a short hash, a day that is not one, more or fewer numbers, a pre-release that is not a hash.
        "2026.11.13/x", "2026.11.13-/x", "2026.11.13-eacad/x", "2026.11/x", "2026/x", "2026.11.13.1-eacade1/x", "26.11.13-eacade1/x", "2026.13.01-eacade1/x",
        "2026.00.10-eacade1/x", "2026.11.00-eacade1/x", "2026.11.32-eacade1/x", "2026.11.13-eacade1-x/y", "2026.11.13-eacade1.1/y", "2026.11.13+eacade1/x",
        "0.1.0-alpha.2/x", "2.1.9/x", "1.0.0-eacade1/x", "-1.0.0/x", "", "/x", "\u{1f642}/x", "२०२६.११.१३-eacade1/x", "２０２６.１１.１３-eacade1/x",
    ] {
        let line = format!("DOWNLOAD_URL=\"{MARKER}{after}");
        assert_eq!(read(&line), None, "{after:?}");
    }
    // A hash of 6 to 40 digits is what a hash is, and 41 is not.
    assert_eq!(read(&format!("{MARKER}2026.11.13-{}/x", "a".repeat(40))), Some(format!("2026.11.13-{}", "a".repeat(40))));
    assert_eq!(read(&format!("{MARKER}2026.11.13-{}/x", "a".repeat(41))), None);
    assert_eq!(read(&format!("{MARKER}2026.11.13-{}/x", "b".repeat(5_000))), None, "a hash of thousands of letters");
    assert_eq!(read(&format!("{MARKER}{}/x", "9".repeat(5_000))), None, "a version of thousands of digits");
    assert_eq!(read("https://downloads.cursor.com/lab/2026.1.3-ABCDEF0/x").as_deref(), Some("2026.1.3-ABCDEF0"), "a month and a day of one digit, hex of either case");
}

#[test]
fn of_two_lines_with_the_marker_the_first_is_the_answer_and_a_bad_first_is_not_mended_by_the_second() {
    let good = "A=https://downloads.cursor.com/lab/2026.11.13-eacade1/x";
    let other = "B=https://downloads.cursor.com/lab/2026.12.24-1234567/y";
    let bad = "C=https://downloads.cursor.com/lab/latest/z";
    assert_eq!(read(&format!("{good}\n{other}\n")).as_deref(), Some("2026.11.13-eacade1"), "the first wins");
    assert_eq!(read(&format!("{other}\n{good}\n")).as_deref(), Some("2026.12.24-1234567"), "and the order of the page is what decides");
    assert_eq!(read(&format!("{bad}\n{good}\n")), None, "a first line that says nothing readable is the answer: there is none, and the next line is not tried");
    assert_eq!(read(&format!("{good}\n{bad}\n")).as_deref(), Some("2026.11.13-eacade1"), "a bad line after the good one is never read");
    // Two markers in one line: the first of them.
    assert_eq!(read(&format!("{good} {other}")).as_deref(), Some("2026.11.13-eacade1"));
    assert_eq!(read(&format!("{bad} {good}")), None);
    // A line of the marker's own words in a comment before the real one is the first line that has it, and it names no build.
    assert_eq!(read(&format!("# the builds are under {MARKER}\n{good}\n")), None);
}

#[test]
fn a_body_that_is_not_text_is_not_a_script_and_names_nothing() {
    let good = format!("{LINE}\n");
    // A NUL anywhere, before the line, in the middle of the version and after it.
    for at in [0, 10, good.find("2026").unwrap() + 4, good.find("2026").unwrap() + 18, good.len() - 1] {
        let mut body = good.clone().into_bytes();
        body.insert(at, 0);
        assert_eq!(read_script(&body, MARKER), None, "a NUL at byte {at}");
    }
    assert_eq!(read_script(b"\0", MARKER), None);
    assert_eq!(read_script(&[0u8; 4096], MARKER), None);
    // Bytes that are not UTF-8, anywhere in it: the whole of it is not text.
    for junk in [&[0xffu8, 0xfe][..], &[0xc3, 0x28][..], &[0xe2, 0x82][..]] {
        let mut body = good.clone().into_bytes();
        body.extend_from_slice(junk);
        assert_eq!(read_script(&body, MARKER), None, "{junk:?} after the line");
        let mut before = junk.to_vec();
        before.extend_from_slice(good.as_bytes());
        assert_eq!(read_script(&before, MARKER), None, "{junk:?} before the line");
    }
    // A body that is a megabyte of text and has the line at its very end is read as it is (the cap is the request's: `ask_feed`), and takes no time.
    let big = format!("{}\n{LINE}\n", "# padding\n".repeat(100_000));
    let started = std::time::Instant::now();
    assert_eq!(read_script(big.as_bytes(), MARKER).as_deref(), Some(NEWEST));
    assert!(started.elapsed() < crate::testkit::slack_for(std::time::Duration::from_secs(2)), "it took {:?}", started.elapsed());
}

#[test]
fn the_card_of_cursor_agent_names_the_install_script_and_the_text_that_stands_before_the_version() {
    let feed = VendorId::Cursor.spec().update_feed;
    assert_eq!(feed, Feed::Script { url: "https://cursor.com/install", marker: MARKER });
    assert!(feed.is_told() && VendorId::Cursor.spec().version_args.is_some(), "told, and the program says its version: it is a candidate");
    assert_eq!(feed.body_url().as_deref(), Some("https://cursor.com/install"));
    // Its row has a button: the line that its own `--help` names.
    assert_eq!(VendorId::Cursor.spec().update_line, Some("cursor-agent update"));
}

/// The script's request: one start of `curl`, the words of every other page's request and the script's address last, and no more than the room of 64 KiB is read.
#[test]
fn the_script_is_one_plain_request_that_fails_on_an_error_is_https_only_and_follows_nothing() {
    let dir = folder("script_one");
    let program = curl(&dir);
    let url = "https://cursor.com/install";
    says(&dir, url, &script(LINE));
    let feed = VendorId::Cursor.spec().update_feed;
    assert_eq!(ask_feed(program.as_os_str(), feed).as_deref(), Some(NEWEST));
    assert_eq!(runs(&dir), 1, "one request");
    let words = first_call(&dir);
    // MENDED to the new fact: the words of every request of the updater (`transport::words`): https for the address and for a redirect, none followed, fifteen seconds to connect, forty-five in all.
    assert_eq!(
        words,
        ["-q", "--silent", "--fail", "--proto", "=https", "--proto-redir", "=https", "--max-redirs", "0", "--connect-timeout", "15", "--max-time", "45", "--user-agent", "Cursio", "--", url]
    );
    assert!(!words.iter().any(|word| matches!(word.as_str(), "-L" | "--location" | "--head" | "-X" | "--request" | "-d" | "--data" | "-H" | "--header" | "--cookie" | "-b")), "{words:?}");
    assert!(!words.iter().any(|word| word.contains(env!("CARGO_PKG_VERSION"))), "no version of this app is in the request");
    // A page that is not there is `curl --fail`'s 22: nothing, and no row.
    let missing = folder("script_missing");
    assert_eq!(ask_feed(curl(&missing).as_os_str(), feed), None);
    assert_eq!(runs(&missing), 1);
    // A page that is there and has no line that names a build, and one whose line names something else, say nothing.
    says(&dir, url, "<html>Sign in</html>");
    assert_eq!(ask_feed(program.as_os_str(), feed), None);
    says(&dir, url, &script("DOWNLOAD_URL=\"https://downloads.cursor.com/lab/latest/${OS}/${ARCH}/agent-cli-package.tar.gz\""));
    assert_eq!(ask_feed(program.as_os_str(), feed), None);
}

#[test]
fn a_script_of_more_than_64_kib_is_not_read_to_the_end_and_a_body_of_a_megabyte_says_nothing() {
    let dir = folder("script_cap");
    let feed = VendorId::Cursor.spec().update_feed;
    // Exactly 64 KiB, with the line first, is the most that is read; one byte more is a page that is not a script and is not looked into.
    let exactly = |bytes: usize| {
        let mut body = format!("{LINE}\n");
        body.push_str(&"#".repeat(bytes - body.len() - 1));
        body.push('\n');
        assert_eq!(body.len(), bytes);
        body
    };
    let (full, over) = (dir.join("full.txt"), dir.join("over.txt"));
    std::fs::write(&full, exactly(64 * 1024)).unwrap();
    std::fs::write(&over, exactly(64 * 1024 + 1)).unwrap();
    #[cfg(unix)]
    let cat = |name: &str, file: &std::path::Path| stage::executable(&dir.join(name), format!("#!/bin/sh\ncat '{}'\n", file.display()));
    #[cfg(windows)]
    let cat = |name: &str, file: &std::path::Path| stage_windows::batch(&dir, name, &format!("type \"{}\"", file.display()));
    assert_eq!(ask_feed(cat("full", &full).as_os_str(), feed).as_deref(), Some(NEWEST), "64 KiB are read");
    assert_eq!(ask_feed(cat("over", &over).as_os_str(), feed), None, "64 KiB and one byte are not");
    // A megabyte and more of the right line's own text: the program is let go and nothing is told.
    #[cfg(unix)]
    let flood = stage::executable(&dir.join("flood"), "#!/bin/sh\nhead -c 3000000 /dev/zero | tr '\\0' '1'\n");
    #[cfg(windows)]
    let flood = stage_windows::flood(&dir, "flood", b'1', 3_000_000);
    assert_eq!(ask_feed(flood.as_os_str(), feed), None);
    let megabyte = dir.join("megabyte.txt");
    std::fs::write(&megabyte, format!("{LINE}\n{}", "# padding\n".repeat(110_000))).unwrap();
    assert!(std::fs::metadata(&megabyte).unwrap().len() > 1_000_000);
    assert_eq!(ask_feed(cat("megabyte", &megabyte).as_os_str(), feed), None, "the line is at the top of a page of a megabyte: still a page that is not a script");
    // A program that ends in an error with the good page in its output, and a program that is not there, say nothing.
    #[cfg(unix)]
    let broken = stage::executable(&dir.join("broken"), format!("#!/bin/sh\ncat '{}'\nexit 22\n", full.display()));
    #[cfg(windows)]
    let broken = stage_windows::batch(&dir, "broken", &format!("type \"{}\"\nexit /b 22", full.display()));
    assert_eq!(ask_feed(broken.as_os_str(), feed), None, "an error is not an answer, whatever it printed");
    assert_eq!(ask_feed(dir.join("nothing-here").as_os_str(), feed), None);
}

/// The whole look at an installed Cursor Agent, with the programs staged: the version it prints is read, the script is asked once, and the row follows
/// the day: eight days behind is a row, the same day with another hash is none, and a program that prints no build is not even asked about.
#[test]
fn a_cursor_agent_that_is_eight_days_behind_has_a_row_and_one_of_the_same_day_has_none() {
    let dir = folder("script_look");
    let program = curl(&dir);
    let url = "https://cursor.com/install";
    says(&dir, url, &script(LINE));
    agent(&dir, "cursor-agent", BEHIND);
    let list = candidates(&bin(&dir));
    assert_eq!(list.iter().map(|candidate| candidate.vendor.spec().key).collect::<Vec<_>>(), ["cursor"]);
    let found = look(program.as_os_str(), &list[0]);
    assert_eq!(found, Look::Told { installed: BEHIND.into(), newest: NEWEST.into() });
    assert_eq!(runs(&dir), 1);
    let record = learn(super::Record::default(), &[(VendorId::Cursor, found)], 1_800_000_000);
    let rows = newer(&record);
    assert_eq!(rows.len(), 1, "{rows:?}");
    assert_eq!((rows[0].vendor, rows[0].installed.as_str(), rows[0].newest.as_str()), (VendorId::Cursor, BEHIND, NEWEST));
    // The same day with another hash: a second build of the day is no newer one.
    agent(&dir, "cursor-agent", "2026.11.13-86047df");
    let same_day = look(program.as_os_str(), &list[0]);
    assert_eq!(same_day, Look::Told { installed: "2026.11.13-86047df".into(), newest: NEWEST.into() });
    assert!(newer(&learn(super::Record::default(), &[(VendorId::Cursor, same_day)], 1_800_000_000)).is_empty(), "the same day is no row");
    // The build that runs is the newest: no row. One that is a day after the newest (the feed is behind): no row.
    for installed in [NEWEST, "2026.11.14-ffffff0", "2027.01.01-abcdef0"] {
        agent(&dir, "cursor-agent", installed);
        let told = look(program.as_os_str(), &list[0]);
        assert!(newer(&learn(super::Record::default(), &[(VendorId::Cursor, told)], 1_800_000_000)).is_empty(), "{installed}");
    }
    // A program that prints no build that can be read is not asked about: no request, no row.
    let before = runs(&dir);
    agent(&dir, "cursor-agent", "Cursor Agent, no build here");
    assert_eq!(look(program.as_os_str(), &list[0]), Look::Unread);
    assert_eq!(runs(&dir), before, "the script is not asked for when the build that runs is not read");
    // A script that names nothing readable keeps the row of the look before and makes none by itself.
    says(&dir, url, "<html>moved</html>");
    agent(&dir, "cursor-agent", BEHIND);
    assert_eq!(look(program.as_os_str(), &list[0]), Look::Silent { installed: BEHIND.into() });
    let kept = learn(record, &[(VendorId::Cursor, Look::Silent { installed: BEHIND.into() })], 1_800_000_000 + 86_400);
    assert_eq!(newer(&kept).len(), 1, "the newest of the look before is kept when the page says nothing");
    let none = learn(super::Record::default(), &[(VendorId::Cursor, Look::Silent { installed: BEHIND.into() })], 1_800_000_000);
    assert!(newer(&none).is_empty(), "and with nothing before it there is no row and no guess");
}
