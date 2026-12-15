//! What the fetch of a page for Quick Look asks of `curl`, what it makes of the answer, and what the saved page is called: a stand-in that is a script of the test's own writes down the words
//! it was given and answers as the test says. No test starts the real `curl` or reaches a network.

use super::fetch::*;
#[cfg(unix)]
use crate::testkit::stage;
#[cfg(unix)]
use std::path::PathBuf;
#[cfg(unix)]
use std::sync::atomic::AtomicBool;

#[test]
fn a_saved_page_is_named_by_what_the_host_said_it_is_then_by_the_end_of_the_address_and_else_a_text() {
    assert_eq!(saved_name("https://example.com/docs", "text/html; charset=utf-8"), "docs.html");
    assert_eq!(saved_name("https://example.com/", "text/html"), "example-com.html", "no path: the host names it");
    assert_eq!(saved_name("http://localhost:3000/", "TEXT/HTML"), "localhost.html", "the port is no part of a name, and the kind is read in any case");
    assert_eq!(saved_name("https://example.com/a/b/logo.png?v=2#top", "image/png"), "logo.png");
    assert_eq!(saved_name("https://example.com/download?id=7", "application/pdf"), "download.pdf", "the kind wins over an address that has no end");
    assert_eq!(saved_name("https://example.com/photo.jpeg", "application/octet-stream"), "photo.jpeg", "a kind that says nothing leaves the end of the address");
    assert_eq!(saved_name("https://example.com/readme", ""), "readme.txt", "nothing says what it is: a text");
    assert_eq!(saved_name("https://user:secret@example.com/x", ""), "x.txt", "a login in the address is no part of a name");
    assert_eq!(saved_name("https://example.com/notes", "text/markdown"), "notes.md");
}

#[test]
fn a_name_that_an_address_makes_has_no_separator_no_dot_dot_and_at_most_forty_letters_before_its_end() {
    for address in ["https://example.com/../../etc/passwd", "https://example.com/%2e%2e%2f", "https://example.com/a%2fb", "https://example.com/.hidden", "https://example.com/a\\b"] {
        let name = saved_name(address, "text/plain");
        assert!(!name.contains('/') && !name.contains('\\') && !name.starts_with('.') && !name.contains(".."), "{address:?} gave {name:?}");
    }
    let long = format!("https://example.com/{}", "a".repeat(100));
    assert_eq!(saved_name(&long, "text/html"), format!("{}.html", "a".repeat(40)));
    assert_eq!(saved_name("https://example.com/\u{65e5}\u{672c}.html", ""), "page.html", "letters of no kind that a name keeps leave `page`");
}

/// A stand-in for `curl` in a folder of the test's own: it writes down the words it was given, then does `body` (a piece of `sh`, where `$out` is the file it was asked to write).
/// Gives the program, the folder that a page is to be saved in, and the file where the words are written.
#[cfg(unix)]
fn stand_in(name: &str, body: &str) -> (PathBuf, PathBuf, PathBuf) {
    let dir = crate::testkit::scratch::fresh(name);
    assert!(!dir.to_string_lossy().contains('\''), "the script below quotes the folder in single quotes");
    let here = dir.display();
    let script = format!("#!/bin/sh\nprintf '%s\\n' \"$@\" > '{here}/calls'\nout=''\nwhile [ $# -gt 0 ]; do\n  if [ \"$1\" = '--output' ]; then out=\"$2\"; fi\n  shift\ndone\n{body}\n");
    let program = stage::executable(&dir.join("curl"), script);
    std::fs::create_dir_all(dir.join("saved")).expect("the folder that a fetch saves in is made by the caller");
    (program, dir.join("saved"), dir.join("calls"))
}

#[cfg(unix)]
#[test]
fn a_page_is_fetched_by_a_curl_that_reads_no_curlrc_sends_no_credential_and_is_saved_under_its_kind() {
    let (program, into, calls) = stand_in("quick-look-fetch", "printf 'a page' > \"$out\"\nprintf '200\\ntext/html; charset=utf-8'");
    let got = fetch_with(program.as_os_str(), "https://example.com/docs", &into, &AtomicBool::new(false));
    assert_eq!(got, Fetched::File(into.join("docs.html")));
    assert_eq!(std::fs::read(into.join("docs.html")).unwrap(), b"a page");
    let said = std::fs::read_to_string(&calls).unwrap();
    let words: Vec<&str> = said.lines().collect();
    // `-q` turns the config file off only as the FIRST word of the command line; a `user`, a `header` or a `cookie` of the person's own would go to this host.
    assert_eq!(words.first(), Some(&"-q"), "the first word of the command line is -q: {words:?}");
    assert_eq!(&words[words.len() - 2..], ["--", "https://example.com/docs"], "the address comes after `--`");
    for word in ["--location-trusted", "--netrc", "-n", "--cookie", "-b", "--user", "-u", "--header", "-H", "--insecure", "-k"] {
        assert!(!words.contains(&word), "{word} is not among the words of the fetch: {words:?}");
    }
    assert!(words.windows(2).any(|pair| pair == ["--proto", "=http,https"]) && words.windows(2).any(|pair| pair == ["--proto-redir", "=http,https"]), "http and https only, after a redirect too");
    assert!(words.windows(2).any(|pair| pair == ["--max-filesize".to_string(), MOST_BYTES.to_string()]), "a size that a look is for: {words:?}");
    assert!(words.windows(2).any(|pair| pair == ["--max-time".to_string(), MOST_SECONDS.to_string()]), "and a time: {words:?}");
    assert!(words.contains(&"--fail"), "a page that was refused leaves nothing to show");
    assert!(words.windows(2).any(|pair| pair[0] == "--output" && std::path::Path::new(pair[1]).starts_with(&into)), "the bytes go into the folder of the fetch");
}

#[cfg(unix)]
#[test]
fn what_the_host_says_comes_to_one_of_six_answers_and_a_page_with_nothing_in_it_shows_nothing() {
    let answer = |body: &str| {
        let (program, into, _) = stand_in("quick-look-answers", body);
        fetch_with(program.as_os_str(), "https://example.com/x", &into, &AtomicBool::new(false))
    };
    assert_eq!(answer("printf '404\\ntext/html'\nexit 22"), Fetched::Refused(404));
    assert_eq!(answer("printf '503\\n'\nexit 22"), Fetched::Refused(503));
    assert_eq!(answer("exit 63"), Fetched::TooBig, "curl's own answer for a page that is over the size");
    assert_eq!(answer("exit 28"), Fetched::TooSlow, "and for a page that did not end in time");
    assert_eq!(answer("exit 6"), Fetched::Failed, "no host of that name");
    assert_eq!(answer("printf '' > \"$out\"\nprintf '200\\ntext/html'"), Fetched::Failed, "an empty answer has nothing to show");
}

#[cfg(unix)]
#[test]
fn a_fetch_that_did_not_come_leaves_nothing_of_the_part_that_it_wrote_and_a_page_that_came_stays() {
    // The program writes a part of the page and then ends the way each of the failures ends.
    let table = [
        ("printf 'half of a pa' > \"$out\"\nexit 28", Fetched::TooSlow),
        ("printf 'half of a pa' > \"$out\"\nexit 63", Fetched::TooBig),
        ("printf 'half of a pa' > \"$out\"\nprintf '503\\n'\nexit 22", Fetched::Refused(503)),
        ("printf 'half of a pa' > \"$out\"\nexit 18", Fetched::Failed),
    ];
    for (body, want) in table {
        let (program, into, _) = stand_in("quick-look-leftover", body);
        assert_eq!(fetch_with(program.as_os_str(), "https://example.com/x", &into, &AtomicBool::new(false)), want, "{body}");
        assert!(!into.exists(), "what a fetch that did not come wrote is taken away at once, and not at the next fetch: {body}");
    }
    let (program, into, _) = stand_in("quick-look-stays", "printf 'a page' > \"$out\"\nprintf '200\\ntext/html'");
    let Fetched::File(file) = fetch_with(program.as_os_str(), "https://example.com/x", &into, &AtomicBool::new(false)) else { panic!("the page comes") };
    assert!(file.is_file() && file.starts_with(&into), "the page that came is where the panel will look for it: {file:?}");
}

#[cfg(unix)]
#[test]
fn an_address_that_is_not_http_or_https_is_never_given_to_the_program() {
    let (program, into, calls) = stand_in("quick-look-door", "printf 'x' > \"$out\"\nprintf '200\\ntext/plain'");
    for address in ["file:///etc/passwd", "ftp://example.com/x", "https://example.com/a b", "https://example.com/\"x", "-o /tmp/x", ""] {
        assert_eq!(fetch_with(program.as_os_str(), address, &into, &AtomicBool::new(false)), Fetched::Failed, "{address:?}");
    }
    assert!(!calls.exists(), "the program was started for none of them");
}

#[cfg(unix)]
#[test]
fn a_fetch_that_is_asked_to_stop_ends_the_program_and_leaves_no_folder_behind() {
    let (program, into, _) = stand_in("quick-look-stop", "exec sleep 30");
    let started = std::time::Instant::now();
    let got = fetch_with(program.as_os_str(), "https://example.com/x", &into, &AtomicBool::new(true));
    assert_eq!(got, Fetched::Stopped);
    // However much a busy machine stretches the bound, it stays under the thirty seconds that the stand-in sleeps, so a fetch that waited them out cannot pass.
    assert!(started.elapsed() < crate::testkit::slack_below(std::time::Duration::from_secs(4), std::time::Duration::from_secs(30)), "the program was ended and not waited for");
    assert!(!into.exists(), "and the folder of the fetch is gone");
}

#[cfg(unix)]
#[test]
fn each_page_gets_a_folder_made_new_for_this_person_alone_and_the_folder_of_the_page_before_is_taken_away() {
    use std::os::unix::fs::PermissionsExt as _;
    let first = fresh_folder().expect("a folder is made under the temporary folder");
    std::fs::write(first.join("page.html"), "x").expect("a file in it");
    let second = fresh_folder().expect("and another for the next page");
    assert_ne!(first, second, "a name is never used twice");
    assert!(!first.exists(), "the page before is taken away when the next is asked for");
    assert!(second.is_dir() && second.read_dir().expect("it can be read").next().is_none(), "the new one is empty");
    assert_eq!(std::fs::metadata(&second).expect("it is there").permissions().mode() & 0o777, 0o700, "and no other account can enter it");
    let _ = std::fs::remove_dir_all(&second);
}
