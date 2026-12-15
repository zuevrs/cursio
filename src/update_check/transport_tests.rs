//! The one way that a request of the updater goes out (`transport.rs`): its words for each kind of request, what a proxy does to them, the line that a failure writes in the log, and the tries
//! that a failure of the road gets. What runs is a stand-in for `curl`, a script of the test's own; no test starts the real `curl`, reaches a network or reads the person's environment.

use super::route::{Proxy, Route, Said};
use super::transport::*;
use std::path::Path;
use std::time::Duration;

const URL: &str = "https://github.com/cursio-dev/cursio/releases/latest";

fn strings(words: Vec<std::ffi::OsString>) -> Vec<String> {
    words.into_iter().map(|word| word.to_string_lossy().into_owned()).collect()
}

fn line(request: &Request, proxied: bool) -> String {
    strings(words(request, proxied)).join(" ")
}

fn proxy(text: &str) -> Proxy {
    Proxy::parse(text).expect("a proxy")
}

#[test]
fn every_kind_of_request_is_made_of_the_same_words_and_differs_only_where_its_kind_needs() {
    let to = Path::new("/tmp/Cursio.dmg.part");
    let common = "-q --silent";
    let https = "--proto =https --proto-redir =https --max-redirs 0 --connect-timeout 15";
    let table = [
        // A head is read for where it goes; a page is read for its body; a failing status is an error for every kind but the head.
        (Ask::Head, false, format!("{common} --head {https} --max-time 45 --user-agent Cursio --")),
        (Ask::Page, false, format!("{common} --fail {https} --max-time 45 --user-agent Cursio --")),
        (Ask::Small { cap: 4096, to }, false, format!("{common} --fail {https} --max-time 45 --max-filesize 4096 --user-agent Cursio -o {} --", to.display())),
        // The big file has no time of its own: a stall of half a minute ends it, and it goes on from what is there when it is told to.
        (
            Ask::Big { cap: 400_000_000, to, resume: false },
            false,
            format!("{common} --fail {https} --speed-limit 1024 --speed-time 30 --max-filesize 400000000 --user-agent Cursio -o {} --", to.display()),
        ),
        (
            Ask::Big { cap: 400_000_000, to, resume: true },
            false,
            format!("{common} --fail {https} --speed-limit 1024 --speed-time 30 --max-filesize 400000000 -C - --user-agent Cursio -o {} --", to.display()),
        ),
        // A proxy is read by curl from its standard input: `-K -` is all of it that the words hold.
        (Ask::Head, true, format!("{common} --head {https} --max-time 45 --user-agent Cursio --suppress-connect-headers -K - --")),
        (Ask::Page, true, format!("{common} --fail {https} --max-time 45 --user-agent Cursio -K - --")),
    ];
    for (ask, proxied, want) in table {
        assert_eq!(line(&Request::new(URL, ask, LOOK), proxied), want, "{ask:?} {proxied}");
    }
}

#[test]
fn a_request_that_a_person_watches_has_a_total_time_of_its_own_and_a_big_file_has_none() {
    let to = Path::new("/tmp/Cursio.dmg.part");
    let watched = Request::new(URL, Ask::Page, LOOK).within(20);
    assert_eq!(line(&watched, false), "-q --silent --fail --proto =https --proto-redir =https --max-redirs 0 --connect-timeout 15 --max-time 20 --user-agent Cursio --");
    assert!(line(&Request::new(URL, Ask::Head, LOOK).within(20), false).contains("--max-time 20"), "a head is asked for in the time a person gives it");
    assert!(line(&Request::new(URL, Ask::Page, LOOK), false).contains("--max-time 45"), "a request that nobody watches keeps the time of a small request");
    let big = line(&Request::new(URL, Ask::Big { cap: 1, to, resume: false }, DOWNLOAD).within(20), false);
    assert!(!big.contains("--max-time"), "a big file is ended by a stall and not by the clock: {big}");
}

#[test]
fn a_server_of_a_tests_own_is_plain_http_to_this_computer_and_never_goes_through_a_proxy() {
    let request = Request::new("http://127.0.0.1:8080/x", Ask::Page, DOWNLOAD).local(true);
    assert_eq!(line(&request, false), "-q --silent --fail --proto =http --proto-redir =http --noproxy * --max-redirs 0 --connect-timeout 15 --max-time 45 --user-agent Cursio --");
    assert_eq!(route_for(&request), Route::Direct);
}

#[test]
fn nothing_that_makes_an_update_safe_is_loosened_by_any_kind_of_request_or_by_a_proxy() {
    let to = Path::new("/tmp/x.part");
    for ask in [Ask::Head, Ask::Page, Ask::Small { cap: 1, to }, Ask::Big { cap: 1, to, resume: true }, Ask::Big { cap: 1, to, resume: false }] {
        for proxied in [false, true] {
            let words = strings(super::transport::words(&Request::new(URL, ask, DOWNLOAD), proxied));
            assert_eq!(words.first().map(String::as_str), Some("-q"), "the person's own .curlrc is never read: {words:?}");
            assert_eq!(words.last().map(String::as_str), Some("--"), "the address is never taken for an option: {words:?}");
            assert!(words.windows(2).any(|pair| pair == ["--proto", "=https"]) && words.windows(2).any(|pair| pair == ["--proto-redir", "=https"]), "https only: {words:?}");
            assert!(words.windows(2).any(|pair| pair == ["--max-redirs", "0"]), "nothing is followed: {words:?}");
            assert!(words.windows(2).any(|pair| pair == ["--user-agent", "Cursio"]), "{words:?}");
            for refused in ["-L", "--location", "-k", "--insecure", "--proxy-insecure", "-b", "--cookie", "-H", "--header", "-u", "--user", "--proxy", "-x", "--netrc"] {
                assert!(!words.iter().any(|word| word == refused), "{refused} is no word of an update request: {words:?}");
            }
            assert_eq!(words.windows(2).any(|pair| pair == ["-K", "-"]), proxied, "{words:?}");
        }
    }
}

#[test]
fn the_line_of_the_log_has_the_step_the_host_the_way_the_code_and_the_seconds_and_nothing_of_a_proxys_login() {
    let direct = failed_line(LOOK, "github.com", &Route::Direct, Some(28), Duration::from_millis(45_300));
    assert_eq!(direct, "update: look github.com direct exit 28 45s");
    let through = Route::Via(proxy("http://alice:s3cret@127.0.0.1:7890"));
    let line = failed_line(DOWNLOAD, "objects.githubusercontent.com", &through, Some(7), Duration::from_secs(2));
    assert_eq!(line, "update: download objects.githubusercontent.com via 127.0.0.1:7890 exit 7 2s");
    assert!(!line.contains("alice") && !line.contains("s3cret"), "{line}");
    assert_eq!(failed_line(FEED, "registry.npmjs.org", &Route::Direct, None, Duration::ZERO), "update: feed registry.npmjs.org direct exit signal 0s");
    assert_eq!(line.lines().count(), 1, "one line");
}

#[test]
fn what_stopped_a_request_says_its_words_and_only_a_failure_of_the_road_is_worth_another_try() {
    let route = Route::Via(proxy("http://127.0.0.1:7890"));
    assert_eq!(Stop::Exit(Some(28)).words(&route), super::now::trouble(Some(28), &route));
    assert_eq!(Stop::Exit(Some(28)).look_words(&route), super::now::look_trouble(Some(28), &route));
    assert_eq!(Stop::NotStarted("curl was not found".into()).look_words(&route), "curl was not found", "what the system said is not touched");
    assert_eq!(Stop::TooMuch.words(&route), super::now::TOO_MUCH);
    for code in [6, 7, 16, 18, 28, 35, 52, 55, 56, 92] {
        assert!(Stop::Exit(Some(code)).worth_asking_again(), "{code}");
    }
    for stop in [Stop::Exit(Some(22)), Stop::Exit(Some(60)), Stop::Exit(Some(63)), Stop::Exit(Some(23)), Stop::Exit(None), Stop::TooMuch, Stop::NotStarted("x".into()), Stop::Wait("x".into())] {
        assert!(!stop.worth_asking_again(), "{stop:?}");
    }
}

/// The folder of this test's own: new and empty, and gone when the test ends.
#[cfg(unix)]
fn folder(name: &str) -> std::path::PathBuf {
    let dir = crate::testkit::scratch::fresh(&format!("update-transport-{name}"));
    assert!(!dir.to_string_lossy().contains('\''), "the script quotes the folder in single quotes");
    dir
}

/// A `curl` that writes its words (a line for each) in `args`, what it was given on its standard input in `stdin`, a line for each start in `calls`, and ends with the code in `exit`; from the
/// start numbered `ok-after` on (a file, where there is one) it prints a head and ends well.
#[cfg(unix)]
fn stand_in(dir: &Path, exit: i32) -> std::path::PathBuf {
    std::fs::write(dir.join("exit"), exit.to_string()).unwrap();
    let here = dir.display();
    crate::testkit::stage::executable(
        &dir.join("curl"),
        format!(
            r#"#!/bin/sh
here='{here}'
printf '%s\n' "$@" > "$here/args"
cat > "$here/stdin"
echo run >> "$here/calls"
runs=$(wc -l < "$here/calls" | tr -d ' ')
if [ -f "$here/ok-after" ] && [ "$runs" -gt "$(cat "$here/ok-after")" ]; then printf 'HTTP/2 302 \r\n\r\n'; exit 0; fi
exit "$(cat "$here/exit")"
"#
        ),
    )
}

#[cfg(unix)]
fn runs(dir: &Path) -> usize {
    std::fs::read_to_string(dir.join("calls")).map_or(0, |calls| calls.lines().count())
}

#[cfg(unix)]
#[test]
fn a_proxy_with_a_password_goes_to_curl_on_its_standard_input_and_never_in_its_words() {
    let dir = folder("proxy");
    let curl = stand_in(&dir, 0);
    let request = Request::new(URL, Ask::Head, LOOK);
    let through = Route::Via(proxy("http://alice:s3cret@127.0.0.1:7890"));
    let got = read_with(&curl, &request, &through).expect("curl ended well");
    assert!(got.bytes.is_empty() && !got.cut);
    let given = std::fs::read_to_string(dir.join("args")).unwrap();
    assert!(!given.contains("s3cret") && !given.contains("alice") && !given.contains("7890") && !given.contains("proxy"), "nothing of the proxy is in a command line that any program can read: {given}");
    assert!(given.lines().collect::<Vec<_>>().windows(2).any(|pair| pair == ["-K", "-"]), "{given}");
    assert_eq!(std::fs::read_to_string(dir.join("stdin")).unwrap(), "proxy = \"http://alice:s3cret@127.0.0.1:7890\"\n", "curl reads its config on its standard input");

    // The direct road has no config to read, and no `-K` for it.
    let direct = folder("direct");
    let curl = stand_in(&direct, 0);
    read_with(&curl, &request, &Route::Direct).expect("curl ended well");
    assert_eq!(std::fs::read_to_string(direct.join("stdin")).unwrap(), "");
    assert!(!std::fs::read_to_string(direct.join("args")).unwrap().lines().any(|word| word == "-K"));
}

#[cfg(unix)]
fn read_with(curl: &Path, request: &Request, route: &Route) -> Result<Read, Stop> {
    read(curl.as_os_str(), request, route, 4096)
}

#[cfg(unix)]
#[test]
fn a_request_that_fails_on_the_road_is_asked_three_times_and_says_its_last_failure() {
    let request = Request::new(URL, Ask::Head, LOOK);
    for code in [6, 7, 16, 18, 28, 35, 52, 55, 56, 92] {
        let dir = folder(&format!("road-{code}"));
        let curl = stand_in(&dir, code);
        let got = asked(&again, &mut || read_with(&curl, &request, &Route::Direct));
        assert_eq!(got, Err(Stop::Exit(Some(code))), "exit {code}");
        assert_eq!(runs(&dir), 3, "exit {code}: the request and two more tries");
    }
}

#[cfg(unix)]
#[test]
fn a_request_that_fails_on_the_road_and_then_succeeds_is_asked_no_more() {
    let dir = folder("then-ok");
    let curl = stand_in(&dir, 28);
    std::fs::write(dir.join("ok-after"), "1").unwrap();
    let request = Request::new(URL, Ask::Head, LOOK);
    let got = asked(&again, &mut || read_with(&curl, &request, &Route::Direct)).expect("the second try is the answer");
    assert!(got.bytes.starts_with(b"HTTP/2 302"), "{got:?}");
    assert_eq!(runs(&dir), 2);
}

#[cfg(unix)]
#[test]
fn a_run_that_used_up_its_time_is_not_asked_again_for_a_request_that_a_person_watches() {
    let request = Request::new(URL, Ask::Page, LOOK).within(20);
    // The stand-in ends at once with each code; what matters is how many times it is started. A failure of the road that came at once has its two more tries, and a time that ran out has none.
    for (code, runs_wanted) in [(28, 1), (6, 3), (7, 3), (18, 3), (52, 3), (22, 1), (60, 1)] {
        let dir = folder(&format!("hurry-{code}"));
        let curl = stand_in(&dir, code);
        let got = asked(&again_in_a_hurry, &mut || read_with(&curl, &request, &Route::Direct));
        assert_eq!(got, Err(Stop::Exit(Some(code))), "exit {code}");
        assert_eq!(runs(&dir), runs_wanted, "exit {code}");
    }
    // And the same stop is asked three times by a request that nobody watches: this is the one place that tells them apart.
    let dir = folder("hurry-not");
    let curl = stand_in(&dir, 28);
    let got = asked(&again, &mut || read_with(&curl, &Request::new(URL, Ask::Page, LOOK), &Route::Direct));
    assert_eq!((got, runs(&dir)), (Err(Stop::Exit(Some(28))), 3));
}

#[cfg(unix)]
#[test]
fn what_the_host_answered_and_a_bad_certificate_are_asked_once() {
    let request = Request::new(URL, Ask::Head, LOOK);
    for code in [22, 60, 63, 23, 3] {
        let dir = folder(&format!("once-{code}"));
        let curl = stand_in(&dir, code);
        let got = asked(&again, &mut || read_with(&curl, &request, &Route::Direct));
        assert_eq!(got, Err(Stop::Exit(Some(code))), "exit {code}");
        assert_eq!(runs(&dir), 1, "exit {code} is the same the next time");
    }
}

#[cfg(unix)]
#[test]
fn a_program_that_is_not_there_is_not_started_and_not_asked_again() {
    let dir = folder("missing");
    let request = Request::new(URL, Ask::Head, LOOK);
    let gone = dir.join("no-curl-here");
    let got = asked(&again, &mut || read_with(&gone, &request, &Route::Direct));
    let words = crate::io_words::not_started("curl", &std::io::Error::from(std::io::ErrorKind::NotFound));
    assert_eq!(got, Err(Stop::NotStarted(words)));
}

#[cfg(unix)]
#[test]
fn more_than_was_asked_for_is_cut_and_told() {
    let dir = folder("cut");
    let curl = crate::testkit::stage::executable(&dir.join("curl"), "#!/bin/sh\nhead -c 100000 /dev/zero | tr '\\0' 'a'\nexit 0\n");
    let request = Request::new(URL, Ask::Page, FEED);
    let got = read(curl.as_os_str(), &request, &Route::Direct, 1000).expect("a cut is not a failure of curl");
    assert!(got.cut && got.bytes.len() == 1000, "{} bytes, cut: {}", got.bytes.len(), got.cut);
}

#[test]
fn the_interpreter_that_reads_the_login_shell_s_proxy_is_known_for_the_shells_that_it_has_words_for() {
    for shell in ["/bin/zsh", "/bin/bash", "/bin/sh", "/usr/bin/dash", "/opt/homebrew/bin/fish", "/usr/local/bin/ksh"] {
        assert!(shell_script(Path::new(shell)).is_some(), "{shell}");
    }
    for shell in ["/opt/homebrew/bin/nu", "/bin/csh", "/bin/tcsh", "/usr/bin/xonsh", ""] {
        assert!(shell_script(Path::new(shell)).is_none(), "{shell}");
    }
}

/// What a login shell makes of the script (zsh, bash and sh are on every Mac), with the six variables given to it and no others: the lines that come back are the ones that `route::from_shell` reads.
#[cfg(unix)]
#[test]
fn the_script_that_asks_a_shell_for_its_proxy_prints_the_variables_that_are_set_and_no_others() {
    for shell in ["/bin/sh", "/bin/bash", "/bin/zsh"] {
        let shell = Path::new(shell);
        if !shell.is_file() {
            continue;
        }
        let script = shell_script(shell).expect("a script");
        let out = std::process::Command::new(shell)
            .args(["-c", script])
            .env_clear()
            .env("https_proxy", "http://127.0.0.1:7890")
            .env("NO_PROXY", "localhost,.internal")
            .env("http_proxy", "http://not.asked.example:1")
            .env("SECRET_TOKEN", "never-read")
            .output()
            .expect("a shell");
        let text = String::from_utf8_lossy(&out.stdout);
        assert_eq!(text.lines().collect::<Vec<_>>(), ["cursio-proxy:https_proxy=http://127.0.0.1:7890", "cursio-proxy:NO_PROXY=localhost,.internal"], "{shell:?}");
        assert!(!text.contains("never-read") && !text.contains("not.asked"), "{text}");
    }
}

#[test]
fn what_the_computer_says_of_its_proxy_is_read_once_for_a_check_and_again_after_a_press_or_a_long_while() {
    let reads = std::cell::Cell::new(0);
    let read = || {
        reads.set(reads.get() + 1);
        Said::read(String::new(), || None, || None)
    };
    forget();
    let began = std::time::Instant::now();
    let first = kept(began, read);
    let second = kept(began + Duration::from_secs(1), read);
    assert!(std::sync::Arc::ptr_eq(&first, &second), "one reading serves the requests of a check");
    assert_eq!(reads.get(), 1);
    // A press of `Check for Updates` or `Update` says that something may have changed: the next request reads again.
    forget();
    kept(began + Duration::from_secs(2), read);
    assert_eq!(reads.get(), 2);
    // A reading that is older than a few minutes is made again, for a window that has run for days.
    kept(began + Duration::from_secs(2) + Duration::from_secs(60 * 60), read);
    assert_eq!(reads.get(), 3);
    forget();
}
