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
