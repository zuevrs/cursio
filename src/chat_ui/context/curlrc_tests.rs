//! What the fetch of an `@url` mention says to `curl` (`fetch_with`): a stand-in that is a script of the test's own writes down how it was
//! asked. No test starts the real `curl` or reaches a network.

#[cfg(unix)]
use super::*;
#[cfg(unix)]
use crate::testkit::stage;

#[cfg(unix)]
#[test]
fn a_page_is_fetched_by_a_curl_that_reads_no_curlrc_of_the_person_and_sends_no_credential_of_its_own() {
    let dir = crate::testkit::scratch::fresh("context-curl");
    assert!(!dir.to_string_lossy().contains('\''), "the script below quotes the folder in single quotes");
    let here = dir.display();
    let program = stage::executable(&dir.join("curl"), format!("#!/bin/sh\nprintf '%s\\n' \"$@\" > '{here}/calls'\nprintf 'a page'\n"));
    assert_eq!(fetch_with(program.as_os_str(), "https://example.com/page").unwrap(), b"a page");
    let calls = std::fs::read_to_string(dir.join("calls")).unwrap();
    let words: Vec<&str> = calls.lines().collect();
    // `-q` is read as the switch that turns the config file off only when it is the FIRST word of the command line; anywhere else it is
    // an option like another and the file is read (a `user`, a `header` or a `cookie` of the person's own would go to this host).
    assert_eq!(words.first(), Some(&"-q"), "the first word of the command line is -q: {words:?}");
    assert_eq!(&words[words.len() - 2..], ["--", "https://example.com/page"], "the address comes after `--`");
    for word in ["--location-trusted", "--netrc", "-n", "--cookie", "-b", "--user", "-u", "--header", "-H", "--insecure", "-k"] {
        assert!(!words.contains(&word), "{word} is not among the words of the fetch: {words:?}");
    }
    assert!(words.windows(2).any(|pair| pair == ["--proto", "=http,https"]) && words.windows(2).any(|pair| pair == ["--proto-redir", "=http,https"]));
    assert!(fetch_with(program.as_os_str(), "file:///etc/passwd").is_err(), "an address that is not http or https is never given to the program");
}
