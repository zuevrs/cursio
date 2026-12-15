//! The words of a page that could not be fetched: what the program that fetches it said, without its own name and the number that it answers
//! with, which a person cannot use and which on a system that holds no word of the program's own language read as noise.

use super::*;

#[test]
fn a_page_that_could_not_be_fetched_says_what_the_program_said_and_not_the_head_that_names_the_program_and_its_number() {
    let cases = [
        ("curl: (6) Could not resolve host: example.invalid\n", "Could not resolve host: example.invalid"),
        ("curl: (28) Connection timed out after 15001 milliseconds", "Connection timed out after 15001 milliseconds"),
        (
            "curl: (35) schannel: next InitializeSecurityContext failed: CRYPT_E_NO_REVOCATION_CHECK (0x80092012) - The revocation function was unable to check revocation for the certificate.\n",
            "schannel: next InitializeSecurityContext failed: CRYPT_E_NO_REVOCATION_CHECK (0x80092012) - The revocation function was unable to check revocation for the certificate.",
        ),
        (
            "\n  curl: (60) SSL certificate problem: unable to get local issuer certificate\nMore details here: https://curl.se/docs/sslcerts.html\n",
            "SSL certificate problem: unable to get local issuer certificate",
        ),
    ];
    for (said, words) in cases {
        assert_eq!(why_it_could_not_fetch(said), words, "{said:?}");
    }
}

#[test]
fn a_line_with_no_head_is_kept_as_it_is_and_a_head_with_nothing_after_it_is_no_answer() {
    assert_eq!(why_it_could_not_fetch("Could not resolve host: no head here"), "Could not resolve host: no head here");
    assert_eq!(why_it_could_not_fetch("(not a number) is kept"), "(not a number) is kept", "a bracket that holds no number is part of the words");
    assert_eq!(why_it_could_not_fetch("(2) came with no program's name"), "came with no program's name", "the number of an answer is no more use alone");
    for nothing in ["", "\n \n", "curl:", "curl: (7)", "  curl: (7)  \n"] {
        assert_eq!(why_it_could_not_fetch(nothing), "it did not answer", "{nothing:?}");
    }
}

/// A `curl` of the test's own that prints `body`, says `said` on its error stream and ends with `code`.
#[cfg(unix)]
fn ending(name: &str, body: &str, said: &str, code: i32) -> std::path::PathBuf {
    let dir = crate::testkit::scratch::fresh(&format!("context-fetch-{name}"));
    crate::testkit::stage::executable(&dir.join("curl"), format!("#!/bin/sh\nprintf '%s' '{body}'\nprintf '%s\\n' '{said}' >&2\nexit {code}\n"))
}

#[cfg(unix)]
#[test]
fn an_error_page_and_half_a_page_are_no_page_and_the_person_is_told_what_curl_said() {
    // What curl printed before it ended, what it said, and how it ended: a status of 400 or more (with `--fail` it prints no body, and a stand-in that did would not be believed either), a time that
    // ran out with half of the page read, and a link that dropped.
    let cases = [
        ("", "curl: (22) The requested URL returned error: 404", 22),
        ("<html><body>Not Found</body></html>", "curl: (22) The requested URL returned error: 503", 22),
        ("<html><body>half of a pa", "curl: (28) Operation timed out after 15001 milliseconds with 24 bytes received", 28),
        ("<html><body>half", "curl: (18) transfer closed with 100 bytes remaining to read", 18),
    ];
    for (n, (body, said, code)) in cases.into_iter().enumerate() {
        let program = ending(&format!("fails-{n}"), body, said, code);
        let told = fetch_with(program.as_os_str(), "https://example.com/page").expect_err(said);
        let words = why_it_could_not_fetch(said);
        assert_eq!(told, format!("the page could not be fetched: {words}"), "{said}");
        assert!(!told.contains("<html>"), "nothing of what came before the end is kept: {told}");
    }
}

#[cfg(unix)]
#[test]
fn a_page_that_is_more_than_the_most_is_cut_there_and_is_a_page_whatever_curl_says_of_its_end() {
    let dir = crate::testkit::scratch::fresh("context-fetch-cut");
    // More than the most is printed, and the stand-in then ends as a curl does that was ended in the middle (it is not a success).
    let program = crate::testkit::stage::executable(&dir.join("curl"), format!("#!/bin/sh\nhead -c {} /dev/zero | tr '\\0' 'a'\nexit 23\n", MOST_PAGE_BYTES + 100));
    let body = fetch_with(program.as_os_str(), "https://example.com/big").expect("a page that is cut by the most is a page");
    assert_eq!(body.len() as u64, MOST_PAGE_BYTES);
    // A page that is whole and ends well is what it is, and so is one that is empty (the page that says nothing is told by what reads it).
    let program = ending("whole", "<p>a page</p>", "", 0);
    assert_eq!(fetch_with(program.as_os_str(), "https://example.com/page").unwrap(), b"<p>a page</p>");
    let program = ending("empty", "", "", 0);
    assert_eq!(fetch_with(program.as_os_str(), "https://example.com/page").unwrap(), b"");
}

#[cfg(windows)]
#[test]
fn a_page_that_cannot_be_reached_is_told_in_the_words_of_a_program_that_runs_here_and_its_head_is_gone() {
    // The program that Windows ships is asked for an address that no name stands for: it says why in one line that begins with its own name.
    let program = std::path::Path::new(&std::env::var_os("SystemRoot").expect("a Windows has its folder")).join("System32").join("curl.exe");
    if !program.exists() {
        return;
    }
    let said = fetch_with(program.as_os_str(), "http://127.0.0.1:1/").expect_err("nothing listens on port 1");
    assert!(said.starts_with("the page could not be fetched: "), "{said}");
    assert!(!said.contains("curl:") && !said.contains("(7)"), "the head that names the program and its number is not shown: {said}");
}
