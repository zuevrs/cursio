//! The agents' half of the pass (`agents.rs`), each rule with a test. What runs here are stand-ins that the test stages itself, whole under
//! their names and runnable at once (`testkit::stage`; on Windows `testkit::stage_windows`, batch files and a program that the test builds): a `curl` that writes down how it was asked and answers from a file for each address,
//! and agents that print a version for `--version` and write down that they were started (each agent is run once when it is staged, ending at once,
//! so that the system's first look at a program that it has not seen is not paid out of the five seconds that the read of a version is given: see
//! `agent`). No real `curl`, no real agent, no network and no environment is read: the programs and the places they are searched in are given.

use super::agents::*;
use super::give::Give;
use super::latest_url;
use super::{Record, DAY};
#[cfg(unix)]
use crate::testkit::stage;
#[cfg(windows)]
use crate::testkit::stage_windows;
use crate::vendors::VendorId;
use crate::vendors::update_feed::Feed;
use std::path::Path;
use std::path::PathBuf;
use std::time::Duration;

const NOW: u64 = 1_800_000_000;

/// What tells the first run of an agent that this run only pays the system's first look at the program: the agent ends at once and writes nothing down.
const FIRST_LOOK: &str = "CURSIO_AGENT_FIRST_LOOK";

/// A folder of this test's own: `bin` is where its agents are, `answers` is what its `curl` says.
pub(crate) fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("cursio-update-agents-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("bin")).unwrap();
    std::fs::create_dir_all(dir.join("answers")).unwrap();
    assert!(!dir.to_string_lossy().contains('\''), "the scripts below quote the folder in single quotes");
    dir
}

/// What the stand-in `curl` calls the file that holds its answer for an address: every sign that is not a letter or a digit is an underscore.
fn answer_name(url: &str) -> String {
    url.chars().map(|sign| if sign.is_ascii_alphanumeric() { sign } else { '_' }).collect()
}

/// A `curl` that writes down its arguments (a line for each, then `--end`) in `calls`, and says the content of `answers/ADDRESS` for the
/// address it is asked (the last of its arguments), or ends in 22, the way `curl --fail` does for a page that is not there.
#[cfg(unix)]
pub(crate) fn curl(dir: &Path) -> PathBuf {
    let here = dir.display();
    stage::executable(
        &dir.join("curl"),
        format!(
            "#!/bin/sh\nprintf '%s\\n' \"$@\" >> '{here}/calls'\nprintf -- '--end\\n' >> '{here}/calls'\nfor last; do :; done\n\
             name=$(printf '%s' \"$last\" | tr -c 'A-Za-z0-9' '_')\nif [ -f '{here}/answers/'\"$name\" ]; then cat '{here}/answers/'\"$name\"; exit 0; fi\nexit 22\n"
        ),
    )
}

/// The `curl` of a Windows: a program of the test's own, built once by the compiler that builds the tests, for a batch file is not given the words of the real one whole (`=https` is a
/// delimiter to it) and has no `tr`. It writes down its `calls` as the script does, takes the last word for the address and says what `answers/ADDRESS` beside it holds, or ends in 22.
#[cfg(windows)]
pub(crate) fn curl(dir: &Path) -> PathBuf {
    stage_windows::built(dir, "curl.exe", "update-agents-curl", CURL_SOURCE).expect("a compiler to build the stand-in with")
}

/// What `curl` is built from on Windows: the rules of the script, in the language of the tests.
#[cfg(windows)]
const CURL_SOURCE: &str = r#"
use std::io::Write as _;

fn main() {
    let here = std::env::current_exe().unwrap().parent().unwrap().to_path_buf();
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut text = String::new();
    for word in &args {
        text.push_str(word);
        text.push('\n');
    }
    text.push_str("--end\n");
    let mut calls = std::fs::OpenOptions::new().create(true).append(true).open(here.join("calls")).unwrap();
    calls.write_all(text.as_bytes()).unwrap();
    drop(calls);
    let last = args.last().cloned().unwrap_or_default();
    let name: String = last.chars().map(|sign| if sign.is_ascii_alphanumeric() { sign } else { '_' }).collect();
    match std::fs::read(here.join("answers").join(name)) {
        Ok(body) => std::io::stdout().write_all(&body).unwrap(),
        Err(_) => std::process::exit(22),
    }
}
"#;

/// What `curl` will say for this address.
pub(crate) fn says(dir: &Path, url: &str, body: &str) {
    std::fs::write(dir.join("answers").join(answer_name(url)), body).unwrap();
}

/// How many times the stand-in `curl` was started.
pub(super) fn runs(dir: &Path) -> usize {
    std::fs::read_to_string(dir.join("calls")).map_or(0, |calls| calls.lines().filter(|line| *line == "--end").count())
}

/// The words the stand-in `curl` was started with, the first start's.
pub(super) fn first_call(dir: &Path) -> Vec<String> {
    let calls = std::fs::read_to_string(dir.join("calls")).unwrap();
    calls.lines().take_while(|line| *line != "--end").map(str::to_string).collect()
}

/// An agent in `bin` that has not been run: it prints `line` for `--version` and writes down every start in `agent-runs` (what it was asked, a line for
/// each), except a start that says it is only the first look (`FIRST_LOOK`). For a test that only looks for the agent, and starts nothing.
#[cfg(unix)]
fn stand_in(dir: &Path, name: &str, line: &str) -> PathBuf {
    let here = dir.display();
    stage::executable(
        &dir.join("bin").join(name),
        format!("#!/bin/sh\n[ -z \"${FIRST_LOOK}\" ] || exit 0\nprintf '%s %s\\n' {name} \"$*\" >> '{here}/agent-runs'\nif [ \"$1\" = \"--version\" ]; then echo '{line}'; fi\n"),
    )
}

/// `stand_in`, run once with nothing written down, for a test whose look starts the agent. The system holds back the first run of a program that it has
/// not seen, one at a time over the whole Mac (sixteen scripts started together began up to three seconds late), and the read of a version is given
/// `VERSION_WITHIN` from the moment that it starts the program, that wait included: an agent that was written a moment ago, when the shards of a gate
/// have each written their own, can lose all five seconds before it has begun, and the look says `Unread` of an agent that was never asked (so no
/// request of `curl`, and no row). The look is paid here, in the time of the test, and the five seconds are what they are for: the agent's own answer.
/// An agent that is staged again (a new version of it) is a new file and is paid again. `curl` is not: nothing waits for it with a time.
#[cfg(unix)]
pub(crate) fn agent(dir: &Path, name: &str, line: &str) {
    let program = stand_in(dir, name, line);
    stage::first_run_with(&program, |command| {
        command.env(FIRST_LOOK, "1");
    });
}

/// The agent of a Windows: a batch file in `bin` (`name.cmd`, as a package manager puts one there) that does what the script does.
#[cfg(windows)]
fn stand_in(dir: &Path, name: &str, line: &str) -> PathBuf {
    let here = dir.display();
    stage_windows::batch(
        &dir.join("bin"),
        name,
        &format!("if defined {FIRST_LOOK} exit /b 0\n>>\"{here}\\agent-runs\" echo {name} %*\nif \"%~1\"==\"--version\" echo {line}\nexit /b 0"),
    )
}

/// `agent` for Windows: `stand_in`, run once with the first look told.
#[cfg(windows)]
pub(crate) fn agent(dir: &Path, name: &str, line: &str) {
    let program = stand_in(dir, name, line);
    stage_windows::first_run_with(&program, |command| {
        command.env(FIRST_LOOK, "1");
    });
}

pub(super) fn bin(dir: &Path) -> Vec<PathBuf> {
    vec![dir.join("bin")]
}

pub(crate) fn feed_url(vendor: VendorId) -> String {
    match vendor.spec().update_feed {
        Feed::Text(url) => url.to_string(),
        Feed::GithubTag(repo) => latest_url(repo),
        npm @ Feed::Npm(_) => npm.body_url().unwrap(),
        manifest @ Feed::Manifest(_) => manifest.body_url().expect("a manifest that this computer has a file for"),
        script @ Feed::Script { .. } => script.body_url().unwrap(),
        Feed::None => unreachable!("no address"),
    }
}

fn manifest(version: &str) -> String {
    format!("{{\"name\":\"x\",\"version\":\"{version}\",\"dependencies\":{{\"a\":\"^1.0.0\"}},\"dist\":{{\"tarball\":\"https://registry.npmjs.org/x.tgz\"}}}}")
}

fn tag_head(repo: &str, tag: &str) -> String {
    format!("HTTP/2 302 \r\nserver: GitHub.com\r\nlocation: https://github.com/{repo}/releases/tag/{tag}\r\ncontent-length: 0\r\n\r\n")
}

#[test]
fn the_version_that_runs_is_read_out_of_the_line_of_each_agent() {
    for (line, version) in [
        ("2.1.2 (Claude Code)", "2.1.2"),
        ("codex-cli 0.162.0", "0.162.0"),
        ("omp 1.4.2", "1.4.2"),
        ("0.63.1", "0.63.1"),
        ("1.4.2", "1.4.2"),
        ("pi v0.2.3-beta.1", "0.2.3-beta.1"),
        ("opencode/1.4.2 darwin-arm64", "1.4.2"),
        ("Version: 3.0", "3.0"),
        ("  agent   9.9.9 (build 17)  ", "9.9.9"),
        ("tool 1.0.0+abc", "1.0.0+abc"),
    ] {
        assert_eq!(installed_in(line).as_deref(), Some(version), "{line}");
    }
}

#[test]
fn a_line_that_has_no_version_in_it_says_none_and_a_hostile_one_is_cut_off_before_it_costs_anything() {
    for line in ["", "   ", "no version here", "build 9 (abc)", "9", "v", "1.2.3.4.5.6", "1..2", ".5", "latest", "2.1.2."] {
        assert_eq!(installed_in(line), None, "{line:?}");
    }
    // A word that is not one is passed over and the next that is, is taken.
    assert_eq!(installed_in("1.2.3.4.5.6 then 2.0.1").as_deref(), Some("2.0.1"));
    // Words beyond the first sixteen are not looked at, and a line of megabytes has no more words than that cost.
    let long = format!("{} 1.2.3", "word ".repeat(40));
    assert_eq!(installed_in(&long), None);
    assert_eq!(installed_in(&"9.".repeat(500_000)), None);
}

#[test]
fn a_page_whose_body_is_the_version_is_read_and_a_page_that_is_anything_else_is_not() {
    for (body, version) in [("2.1.9", "2.1.9"), ("2.1.9\n", "2.1.9"), ("  2.1.9  \r\n", "2.1.9"), ("v2.1.9", "2.1.9"), ("2.1.9-rc.1", "2.1.9-rc.1")] {
        assert_eq!(read_text(body.as_bytes()).as_deref(), Some(version), "{body:?}");
    }
    for body in ["", "latest", "<html>404</html>", "Not Found", "2.1.9 and more", "2.1.9\n2.2.0", "{\"version\":\"2.1.9\"}", "\u{ff}\u{fe}"] {
        assert_eq!(read_text(body.as_bytes()), None, "{body:?}");
    }
    assert_eq!(read_text(&[0xff, 0xfe, b'2']), None, "not text");
    assert_eq!(read_text("1".repeat(5000).as_bytes()), None, "a body of thousands of characters is not a version");
}

// Mended to the new fact (the real look of 2026-11-21): the reader is `read_manifest` now, for the files that Devin and Antigravity publish as well as the registry's `latest` of a package (`real_feeds_tests`
// has theirs).
#[test]
fn a_manifest_names_its_top_level_version_and_anything_else_names_none() {
    assert_eq!(read_manifest(manifest("0.63.1").as_bytes()).as_deref(), Some("0.63.1"));
    assert_eq!(read_manifest(br#"{"version":"1.0.0-beta.2"}"#).as_deref(), Some("1.0.0-beta.2"));
    for body in ["", "{}", "[]", "not json", r#"{"version":5}"#, r#"{"version":null}"#, r#"{"version":"latest"}"#, r#"{"version":""}"#, r#"{"name":"x"}"#, "<html>"] {
        assert_eq!(read_manifest(body.as_bytes()), None, "{body}");
    }
    // A manifest that is a megabyte of other fields still names its version.
    let big = format!("{{\"readme\":\"{}\",\"version\":\"2.0.0\"}}", "x".repeat(900_000));
    assert_eq!(read_manifest(big.as_bytes()).as_deref(), Some("2.0.0"));
}

#[test]
fn a_page_feed_is_one_request_that_fails_on_an_error_is_https_only_and_follows_nothing() {
    let dir = folder("text");
    let program = curl(&dir);
    let url = "https://downloads.claude.ai/claude-code-releases/latest";
    says(&dir, url, "2.1.9\n");
    assert_eq!(ask_feed(program.as_os_str(), Feed::Text(url)).as_deref(), Some("2.1.9"));
    assert_eq!(runs(&dir), 1, "one request");
    let words = first_call(&dir);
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
            "https://downloads.claude.ai/claude-code-releases/latest"
        ]
    );
    assert!(!words.iter().any(|word| matches!(word.as_str(), "-L" | "--location" | "--head")), "no redirect is followed");
    assert!(!words.iter().any(|word| word.contains(env!("CARGO_PKG_VERSION"))), "no version of this app is in the request");
}

#[test]
fn a_github_feed_is_the_head_of_the_latest_release_that_the_apps_own_check_asks_for() {
    let dir = folder("github");
    let program = curl(&dir);
    says(&dir, &latest_url("openai/codex"), &tag_head("openai/codex", "rust-v0.164.0"));
    assert_eq!(ask_feed(program.as_os_str(), Feed::GithubTag("openai/codex")).as_deref(), Some("0.164.0"));
    assert_eq!(runs(&dir), 1);
    let words = first_call(&dir);
    assert!(words.contains(&"--head".to_string()), "{words:?}");
    assert_eq!(words.last().map(String::as_str), Some("https://github.com/openai/codex/releases/latest"));
    assert!(!words.iter().any(|word| matches!(word.as_str(), "-L" | "--location")), "the redirect is read and never followed");
    // A release that names no version, a repository that has none and a place that is not there say nothing.
    says(&dir, &latest_url("openai/codex"), &tag_head("openai/codex", "nightly"));
    assert_eq!(ask_feed(program.as_os_str(), Feed::GithubTag("openai/codex")), None);
    says(&dir, &latest_url("openai/codex"), "HTTP/2 302 \r\nlocation: https://github.com/openai/codex/releases\r\n\r\n");
    assert_eq!(ask_feed(program.as_os_str(), Feed::GithubTag("openai/codex")), None);
    assert_eq!(ask_feed(program.as_os_str(), Feed::GithubTag("other/thing")), None);
}

#[test]
fn an_npm_feed_asks_the_latest_of_the_package_at_the_registry_and_reads_its_version() {
    let dir = folder("npm");
    let program = curl(&dir);
    says(&dir, "https://registry.npmjs.org/@google/gemini-cli/latest", &manifest("0.63.1"));
    assert_eq!(ask_feed(program.as_os_str(), Feed::Npm("@google/gemini-cli")).as_deref(), Some("0.63.1"));
    assert_eq!(first_call(&dir).last().map(String::as_str), Some("https://registry.npmjs.org/@google/gemini-cli/latest"));
    assert_eq!(ask_feed(program.as_os_str(), Feed::Npm("opencode-ai")), None, "a package that the registry does not have says nothing");
}

#[test]
fn an_agent_with_no_feed_is_never_asked_and_a_place_that_answers_wrongly_says_nothing() {
    let dir = folder("wrong");
    let program = curl(&dir);
    assert_eq!(ask_feed(program.as_os_str(), Feed::None), None);
    assert_eq!(runs(&dir), 0, "no feed, no request");
    let url = "https://example.org/latest";
    says(&dir, url, "<html>Sign in</html>");
    assert_eq!(ask_feed(program.as_os_str(), Feed::Text(url)), None, "a page that is not a version");
    // A body of more than the most there is room for is not read to the end and says nothing, and the program is let go.
    #[cfg(unix)]
    let flood = stage::executable(&dir.join("flood"), "#!/bin/sh\nhead -c 3000000 /dev/zero | tr '\\0' '1'\n");
    // On Windows the flood is a batch file that prints a file of three million bytes of `1`.
    #[cfg(windows)]
    let flood = stage_windows::flood(&dir, "flood", b'1', 3_000_000);
    assert_eq!(ask_feed(flood.as_os_str(), Feed::Text(url)), None);
    assert_eq!(ask_feed(flood.as_os_str(), Feed::Npm("opencode-ai")), None);
    // A program that is not there, and one that ends in an error with a good body in its output, say nothing.
    assert_eq!(ask_feed(dir.join("nothing-here").as_os_str(), Feed::Text(url)), None);
    #[cfg(unix)]
    let broken = stage::executable(&dir.join("broken"), "#!/bin/sh\necho 2.1.9\nexit 22\n");
    #[cfg(windows)]
    let broken = stage_windows::batch(&dir, "broken", "echo 2.1.9\nexit /b 22");
    assert_eq!(ask_feed(broken.as_os_str(), Feed::Text(url)), None, "an error is not an answer, whatever it printed");
}

#[test]
fn a_program_that_says_no_version_is_not_asked_about_and_one_that_does_has_its_feed_asked_once() {
    let dir = folder("look");
    let program = curl(&dir);
    agent(&dir, "claude", "garbage without a number");
    agent(&dir, "gemini", "0.60.0");
    let by = candidates(&bin(&dir));
    let of = |vendor: VendorId| by.iter().find(|candidate| candidate.vendor == vendor).cloned().unwrap();
    assert_eq!(look(program.as_os_str(), &of(VendorId::Claude)), Look::Unread);
    assert_eq!(runs(&dir), 0, "the version was not read, so the place was not asked");
    // A good version and a feed that says nothing: the version that runs is known, the newest is not.
    assert_eq!(look(program.as_os_str(), &of(VendorId::Gemini)), Look::Silent { installed: "0.60.0".into() });
    assert_eq!(runs(&dir), 1, "one request");
    says(&dir, &feed_url(VendorId::Gemini), &manifest("0.63.1"));
    assert_eq!(look(program.as_os_str(), &of(VendorId::Gemini)), Look::Told { installed: "0.60.0".into(), newest: "0.63.1".into() });
    assert_eq!(runs(&dir), 2);
    // The agent was only ever asked for its version, and nothing else was run.
    let started = std::fs::read_to_string(dir.join("agent-runs")).unwrap();
    assert!(started.lines().all(|line| line.ends_with(" --version")), "{started}");
}

#[test]
fn the_agents_that_are_looked_at_are_the_installed_ones_that_have_a_feed_in_the_order_of_the_agents_page() {
    let dir = folder("candidates");
    for name in ["gemini", "claude", "grok", "cursor-agent", "dsh", "pi", "codex"] {
        stand_in(&dir, name, "1.0.0");
    }
    let keys: Vec<&str> = candidates(&bin(&dir)).iter().map(|candidate| candidate.vendor.spec().key).collect();
    // The cards have Pi before Gemini CLI; the Agents page (the first screen's order) has Gemini CLI first.
    // build285: Cursor Agent has a feed (its install script), so it stands where the Agents page has it, after Gemini CLI. Mended to a deliberate
    // change (2026-11-19): Grok has one too (its npm package) and a way to read its version (`grok version`), so it stands after Cursor Agent. Mended to the new fact
    // (the real look of 2026-11-21): dsh has a feed too (its npm package), so it stands where the Agents page has it, after Pi.
    assert_eq!(keys, ["claude", "codex", "gemini", "cursor", "grok", "pi", "dsh"], "installed and told, in the order of the Agents page");
    assert!(candidates(&[]).is_empty(), "no place, no agent");
    assert!(candidates(&[dir.join("nowhere")]).is_empty());
    for candidate in candidates(&bin(&dir)) {
        assert!(candidate.program.starts_with(dir.join("bin")), "{:?}", candidate.program);
    }
}

fn looks(items: &[(VendorId, Look)]) -> Vec<(VendorId, Look)> {
    items.to_vec()
}

fn told(installed: &str, newest: &str) -> Look {
    Look::Told { installed: installed.into(), newest: newest.into() }
}

fn silent(installed: &str) -> Look {
    Look::Silent { installed: installed.into() }
}

fn found(key: &str, installed: &str, newest: &str) -> AgentLook {
    AgentLook { key: key.into(), installed: installed.into(), newest: newest.into() }
}

#[test]
fn what_a_pass_found_is_what_was_read_this_time_in_the_order_of_the_looks() {
    let after = learn(
        Record::default(),
        &looks(&[(VendorId::Claude, told("2.1.2", "2.1.9")), (VendorId::Codex, told("0.164.0", "0.164.0")), (VendorId::Pi, Look::Unread)]),
        NOW,
    );
    assert_eq!(after.agents, [found("claude", "2.1.2", "2.1.9"), found("codex", "0.164.0", "0.164.0")]);
    assert_eq!((after.agents_answered, after.agents_failed.len()), (NOW, 0));
    // The look after: Claude was updated, Codex is gone from the Mac, Gemini is new.
    let again = learn(after, &looks(&[(VendorId::Claude, told("2.1.9", "2.1.9")), (VendorId::Gemini, told("0.60.0", "0.63.1"))]), NOW + DAY);
    assert_eq!(again.agents, [found("claude", "2.1.9", "2.1.9"), found("gemini", "0.60.0", "0.63.1")]);
    assert_eq!(again.agents_answered, NOW + DAY);
}

#[test]
fn a_feed_that_says_nothing_keeps_the_newest_of_the_look_before_and_a_program_that_is_not_read_has_no_row() {
    let before = Record { agents: vec![found("claude", "2.1.2", "2.1.9"), found("codex", "0.160.0", "0.164.0")], ..Record::default() };
    let after = learn(
        before,
        &looks(&[(VendorId::Claude, silent("2.1.2")), (VendorId::Codex, Look::Unread), (VendorId::Pi, silent("0.2.0")), (VendorId::Gemini, told("0.60.0", "0.63.1"))]),
        NOW,
    );
    assert_eq!(
        after.agents,
        [found("claude", "2.1.2", "2.1.9"), found("gemini", "0.60.0", "0.63.1")],
        "Claude keeps what it was told, Codex was not read and is gone, Pi was never told anything"
    );
    assert_eq!((after.agents_answered, after.agents_failed.len()), (NOW, 0), "one feed told: the pass has its answer");
}

#[test]
fn a_pass_in_which_every_asked_feed_was_silent_is_a_failed_one_and_a_pass_with_nothing_to_ask_is_answered() {
    let failed = learn(Record::default(), &looks(&[(VendorId::Claude, silent("2.1.2")), (VendorId::Pi, silent("0.2.0")), (VendorId::Codex, Look::Unread)]), NOW);
    assert_eq!((failed.agents_answered, failed.agents_failed.clone()), (0, vec![NOW]), "asked, and none told");
    assert!(failed.agents.is_empty());
    // Nothing installed that has a feed, or nothing readable: nothing was asked and nothing failed, so it is a day's answer and no more is tried.
    for nothing in [looks(&[]), looks(&[(VendorId::Claude, Look::Unread)])] {
        let done = learn(Record::default(), &nothing, NOW);
        assert_eq!((done.agents_answered, done.agents_failed.len(), done.agents.len()), (NOW, 0, 0));
    }
    // A later pass that told clears the failures; one that failed counts only the failures of the last day.
    let mended = learn(failed.clone(), &looks(&[(VendorId::Claude, told("2.1.2", "2.1.9"))]), NOW + 100);
    assert_eq!((mended.agents_answered, mended.agents_failed.len()), (NOW + 100, 0));
    let old = Record { agents_failed: vec![NOW - 2 * DAY, NOW - 10], ..Record::default() };
    let next = learn(old, &looks(&[(VendorId::Claude, silent("2.1.2"))]), NOW);
    assert_eq!(next.agents_failed, [NOW - 10, NOW], "the failure of two days ago is let go");
}

#[test]
fn the_agents_have_a_day_of_their_own_and_the_rule_of_the_apps_ask() {
    let fresh = Record::default();
    assert!(due(&fresh, NOW), "nothing was ever asked");
    let answered = Record { agents_answered: NOW, ..Record::default() };
    assert!(!due(&answered, NOW + DAY - 1), "an answer is good for a day");
    assert!(due(&answered, NOW + DAY), "and a day later it is due again");
    assert!(due(&answered, NOW - 5), "a clock that was put back asks and does not stop the asks");
    let twice = Record { agents_failed: vec![NOW - 100, NOW - 50], ..Record::default() };
    assert!(!due(&twice, NOW), "two failed looks in a day are all there are");
    assert!(due(&twice, NOW + DAY), "and tomorrow it asks again");
    assert!(due(&Record { agents_failed: vec![NOW - 100], ..Record::default() }, NOW), "one failed look leaves one more");
    // The app's own ask and the agents' do not hold each other: an app that failed twice today does not stop the agents, and the other way.
    let app_failed = Record { failed: vec![NOW - 100, NOW - 50], ..Record::default() };
    assert!(!super::due(&app_failed, NOW) && due(&app_failed, NOW));
    let agents_answered = Record { agents_answered: NOW, ..Record::default() };
    assert!(super::due(&agents_answered, NOW) && !due(&agents_answered, NOW));
}

#[test]
fn a_whole_look_runs_each_installed_agent_once_a_day_and_never_starts_a_real_one() {
    let dir = folder("whole");
    let program = curl(&dir);
    let path = dir.join("update.json");
    agent(&dir, "claude", "2.1.2 (Claude Code)");
    agent(&dir, "codex", "codex-cli 0.164.0");
    // Mended to a deliberate change (2026-11-19): the agent that stood here with no feed was Grok, whose card names its package (`@xai-official/grok`) and is looked at like the others;
    // dsh was the one card that still had none. Mended to the new fact (the real look of 2026-11-21): dsh has a feed too, its npm package, so it is looked at like the others, with
    // the two versions that were seen (`0.1.5-rc.2` installed, `0.2.2-rc.5` out).
    agent(&dir, "dsh", "dsh 0.1.5-rc.2");
    says(&dir, &feed_url(VendorId::Claude), "2.1.9\n");
    says(&dir, &feed_url(VendorId::Codex), &tag_head("openai/codex", "rust-v0.164.0"));
    says(&dir, &feed_url(VendorId::Dsh), &manifest("0.2.2-rc.5"));
    let first = run(program.as_os_str(), &bin(&dir), &path, NOW);
    assert_eq!(first.agents, [found("claude", "2.1.2", "2.1.9"), found("codex", "0.164.0", "0.164.0"), found("dsh", "0.1.5-rc.2", "0.2.2-rc.5")], "dsh has a row now, after the others");
    assert_eq!((first.agents_answered, runs(&dir)), (NOW, 3), "one request for each installed agent that has a feed");
    assert_eq!(Record::load(&path), first, "it is kept in the file");
    // The same day: nothing is started, neither the agents nor `curl`.
    let started = std::fs::read_to_string(dir.join("agent-runs")).unwrap().lines().count();
    assert_eq!(run(program.as_os_str(), &bin(&dir), &path, NOW + 3600), first);
    assert_eq!(runs(&dir), 3);
    assert_eq!(std::fs::read_to_string(dir.join("agent-runs")).unwrap().lines().count(), started, "no agent was run again");
    // A day later, with Claude updated and the place saying a still newer one: the look is made again.
    agent(&dir, "claude", "2.1.9 (Claude Code)");
    says(&dir, &feed_url(VendorId::Claude), "2.2.0\n");
    let next = run(program.as_os_str(), &bin(&dir), &path, NOW + DAY);
    assert_eq!(next.agents, [found("claude", "2.1.9", "2.2.0"), found("codex", "0.164.0", "0.164.0"), found("dsh", "0.1.5-rc.2", "0.2.2-rc.5")]);
    // Every program that was started is one of the stand-ins, and was asked for its version and nothing else.
    let all = std::fs::read_to_string(dir.join("agent-runs")).unwrap();
    assert!(all.lines().all(|line| line.ends_with(" --version")), "{all}");
}

#[test]
fn a_failed_look_is_made_again_at_the_next_start_twice_in_a_day_at_the_most() {
    let dir = folder("failing");
    let program = curl(&dir);
    let path = dir.join("update.json");
    agent(&dir, "claude", "2.1.2");
    // No answer anywhere: the place is not there.
    let first = run(program.as_os_str(), &bin(&dir), &path, NOW);
    assert_eq!((first.agents_answered, first.agents_failed.len(), runs(&dir)), (0, 1, 1));
    let second = run(program.as_os_str(), &bin(&dir), &path, NOW + 60);
    assert_eq!((second.agents_failed.len(), runs(&dir)), (2, 2));
    let third = run(program.as_os_str(), &bin(&dir), &path, NOW + 120);
    assert_eq!((third.agents_failed.len(), runs(&dir)), (2, 2), "the third in a day is not made");
    // Tomorrow the place is there and the look is made.
    says(&dir, &feed_url(VendorId::Claude), "2.1.9");
    let next = run(program.as_os_str(), &bin(&dir), &path, NOW + DAY + 500);
    assert_eq!((next.agents, next.agents_failed.len(), next.agents_answered), (vec![found("claude", "2.1.2", "2.1.9")], 0, NOW + DAY + 500));
}

#[test]
fn a_look_that_pauses_between_agents_makes_the_pause_and_one_that_is_not_due_makes_none() {
    let dir = folder("pause");
    let program = curl(&dir);
    agent(&dir, "claude", "2.1.2");
    agent(&dir, "codex", "0.164.0");
    says(&dir, &feed_url(VendorId::Claude), "2.1.9");
    says(&dir, &feed_url(VendorId::Codex), &tag_head("openai/codex", "rust-v0.164.0"));
    let pause = Duration::from_millis(150);
    let begun = std::time::Instant::now();
    let record = check(program.as_os_str(), &bin(&dir), Record::default(), NOW, pause);
    assert!(begun.elapsed() >= pause, "one pause between two agents");
    assert_eq!(runs(&dir), 2);
    let begun = std::time::Instant::now();
    let same = check(program.as_os_str(), &bin(&dir), record.clone(), NOW + 1, Duration::from_secs(30));
    assert!(begun.elapsed() < crate::testkit::slack_below(Duration::from_secs(5), Duration::from_secs(30)), "nothing is due, so nothing waits");
    assert_eq!((same.clone(), runs(&dir)), (record, 2));
    assert_eq!(PAUSE, Duration::from_secs(2), "the programs start one at a time, two seconds apart, and not in a burst");
}

#[test]
fn a_record_of_an_older_build_loads_with_nothing_of_the_agents_and_one_that_is_filled_is_cut_down() {
    let dir = folder("record");
    let path = dir.join("update.json");
    std::fs::write(&path, r#"{"answered":5,"newest":"0.1.0","failed":[],"shown":"0.1.0"}"#).unwrap();
    let old = Record::load(&path);
    assert_eq!((old.answered, old.agents_answered, old.agents.len(), old.agents_failed.len()), (5, 0, 0, 0));
    assert!(due(&old, NOW), "an older build never looked at the agents, so a look is due");
    let kept = Record { agents_answered: NOW, agents: vec![found("claude", "2.1.2", "2.1.9")], agents_failed: vec![1, 2], ..Record::default() };
    kept.save(&path);
    assert_eq!(Record::load(&path), kept, "what a look found is kept whole");
    let many: Vec<AgentLook> = (0..500).map(|at| found("claude", "1.0.0", &format!("1.0.{at}"))).collect();
    Record { agents: many, agents_failed: (0..500).collect(), ..Record::default() }.save(&path);
    let cut = Record::load(&path);
    assert_eq!(cut.agents.len(), VendorId::ALL.len(), "a file that someone filled does not grow what is held");
    assert!(cut.agents_failed.len() <= 4);
}

#[test]
fn an_agent_whose_newest_version_is_inside_the_window_of_its_card_has_no_newer_version_to_offer_and_one_whose_newest_is_outside_it_has() {
    // Gemini CLI's card knows 0.66.0 up to the version before 0.72.2 not to work. An update to a version inside the window gives the same fault back: it is no row, in the notice, on the
    // Agents page and in the count, because all three are made from `newer`.
    let card = VendorId::Gemini.spec().known_bad[0];
    let (inside, outside) = (card.from, card.before);
    let rows = |installed: &str, newest: &str| newer(&Record { agents: vec![found("gemini", installed, newest)], ..Record::default() });
    let one = |installed: &str, newest: &str| Newer { vendor: VendorId::Gemini, installed: installed.into(), newest: newest.into(), give: Give::Update };
    assert!(rows("0.60.0", inside).is_empty(), "behind, and the newest is the first version of the window");
    assert!(rows(inside, "0.72.1").is_empty(), "behind inside the window, and the newest is inside it too");
    assert_eq!(rows(inside, outside), [one(inside, outside)], "the newest is the first version out of the window: an update mends it");
    assert_eq!(rows("0.60.0", "9.9.9"), [one("0.60.0", "9.9.9")], "a version far past the window is a row too");
    // A card with no rows has no window: the same two numbers are a row for Claude Code.
    assert_eq!(newer(&Record { agents: vec![found("claude", "0.5.0", inside)], ..Record::default() }).len(), 1);
}

#[test]
fn the_agents_that_have_a_newer_version_are_the_ones_whose_two_versions_say_so_in_the_order_of_the_agents_page() {
    // Codex is listed before Claude Code here and comes after it in the answer: the Agents page is the order.
    let record = Record {
        agents: vec![
            found("codex", "0.9.0", "0.10.0"),
            found("claude", "2.1.2", "2.1.9"),
            found("omp", "1.0.0", "1.0.0"),
            found("pi", "3.0.0", "2.0.0"),
            found("gemini", "0.5.0", "0.6.0"),
            found("dsh", "0.1.0", "0.2.0"),
            found("nobody", "0.1.0", "0.2.0"),
            found("opencode", "dev", "1.2.3"),
        ],
        ..Record::default()
    };
    let older = |vendor: VendorId, installed: &str, newest: &str| Newer { vendor, installed: installed.into(), newest: newest.into(), give: Give::Update };
    // Mended to the new fact (the real look of 2026-11-21): dsh has a feed, so its newer version is a row, after Gemini CLI where the Agents page has it; the card with no feed that this
    // line named was dsh.
    assert_eq!(
        newer(&record),
        [older(VendorId::Claude, "2.1.2", "2.1.9"), older(VendorId::Codex, "0.9.0", "0.10.0"), older(VendorId::Gemini, "0.5.0", "0.6.0"), older(VendorId::Dsh, "0.1.0", "0.2.0")],
        "the same version, an older newest, a version that is no version and a key of no card are no row"
    );
    assert!(newer(&Record::default()).is_empty());
    // The Agents page puts Gemini CLI before Pi, OpenCode and omp; the cards have omp, Pi and OpenCode before Gemini CLI. The notice follows the page.
    let all_newer = Record {
        agents: vec![
            found("omp", "3.0.0", "3.1.0"),
            found("opencode", "1.0.0", "1.2.3"),
            found("pi", "1.0.0", "1.1.0"),
            found("gemini", "0.5.0", "0.6.0"),
            found("codex", "0.9.0", "0.10.0"),
            found("claude", "2.1.2", "2.1.9"),
        ],
        ..Record::default()
    };
    let order: Vec<&str> = newer(&all_newer).iter().map(|row| row.vendor.spec().key).collect();
    assert_eq!(order, ["claude", "codex", "gemini", "pi", "opencode", "omp"]);
}

#[test]
fn a_partial_reconnect_does_not_renew_an_expired_offer() {
    let first = learn(Record::default(), &[(VendorId::Claude, told("2.1.2", "2.1.9"))], NOW);
    let partial = [(VendorId::Claude, silent("2.1.2")), (VendorId::Codex, told("0.1.0", "0.2.0"))];
    let after = learn(first, &partial, NOW + DAY);
    assert_eq!(after.agents, [found("codex", "0.1.0", "0.2.0")]);
    let recovered = learn(after, &[(VendorId::Claude, told("2.1.4", "2.2.0"))], NOW + DAY + 1);
    assert_eq!(recovered.agents, [found("claude", "2.1.4", "2.2.0")]);
}

#[test]
fn an_offline_retry_has_a_bounded_grace_period() {
    let first = learn(Record::default(), &[(VendorId::Claude, told("2.1.2", "2.1.9"))], NOW);
    let offline = [(VendorId::Claude, silent("2.1.2"))];
    let retry = learn(first, &offline, NOW + DAY);
    assert_eq!(retry.agents.len(), 1);
    let expired = learn(retry, &offline, NOW + 2 * DAY);
    assert!(expired.agents.is_empty());
    assert!(due(&expired, NOW + 2 * DAY + 1));
}
