//! `Check for Updates`: the look that a person asks for, and the sentence that answers it (`build135_updates_download`, t1).
//!
//! The daily check (`step`, `check`) asks when the app starts, on the day it is due. This one is asked for by a press (the Cursio menu, the
//! palette, the `Check now` button of the About page) and asks the same question of the same place at once, whatever day the last answer came,
//! with three limits: not more than once a minute (`MOST_OFTEN`), not while an agent of the window is at work (the daily check's own rule, and
//! the sentence says so), and not at all while `check_updates` is off. A press is never silent: each way it can end in ONE sentence (`said`,
//! `OFF`, `NO_REPO`, `WORKING`, `CHECKING`), which the About row shows and a one-line note repeats.
//!
//! What is decided is pure (`press`, `said`, `curl_words`) and has literal tests; what is run is `ask_why` (`update_check.rs`).

use super::Answer;
use crate::update_version;

/// A press within this many seconds of the last one that asked is answered from memory, and asks nothing.
pub const MOST_OFTEN: u64 = 60;

/// What the sentence says when `check_updates` is off: nothing was asked.
pub const OFF: &str = "Updates are off";

/// What it says in a build that is told no repository (every build a developer makes, a trial window, a test): the daily check asks nothing
/// there either.
pub const NO_REPO: &str = "This build does not look for updates";

/// What it says while an agent of the window is at work: the daily check waits for it too.
pub const WORKING: &str = "An agent is at work, so Cursio did not look; try again when it is done";

/// What it says when the last look is still out (a second press within the minute, before the first has an answer).
pub const CHECKING: &str = "Cursio is looking now";

/// What it says when the repository has no full release yet.
pub const NO_RELEASE: &str = "No release is out yet";

/// What a press comes to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Press {
    /// `check_updates` is off: nothing is asked.
    Off,
    /// No repository is told: nothing is asked.
    NoRepo,
    /// The last look was less than a minute ago: it is answered again from memory.
    Soon,
    /// An agent of the window is at work: Cursio says so and does not ask.
    Working,
    /// The question is asked now.
    Ask,
}

/// What a press comes to. `last_asked` is when the last look that a press made began (seconds since 1970), `now` the clock. The switch comes
/// first (an off switch asks nothing, whatever else is true), then the repository, then the minute, then the agent at work.
pub fn press(on: bool, has_repo: bool, working: bool, last_asked: Option<u64>, now: u64) -> Press {
    if !on {
        Press::Off
    } else if !has_repo {
        Press::NoRepo
    } else if last_asked.is_some_and(|at| now.saturating_sub(at) < MOST_OFTEN && now >= at) {
        Press::Soon
    } else if working {
        Press::Working
    } else {
        Press::Ask
    }
}

/// What a press keeps of the look it made, for the minute's rest: when it began, when the look reached GitHub, and nothing when it did not. A look
/// that reached nothing (no network, a name that did not resolve) asked GitHub nothing, so the minute protects nothing, and a press that is answered
/// from memory would tell the person who has just put the network back the failure of a moment ago, as if it were the answer now.
pub fn remembered(answer: &Answer, asked_at: Option<u64>) -> Option<u64> {
    match answer {
        Answer::Nothing => None,
        Answer::Newest(_) | Answer::NoRelease => asked_at,
    }
}

/// The sentence for what GitHub answered to a press. `why` is what curl said when it was no answer (`curl_words`). `installed` is the version that
/// runs: a newest that is not newer than it is `up to date`, with the version that was asked about.
pub fn said(answer: &Answer, why: Option<&str>, installed: &str) -> String {
    match answer {
        Answer::Newest(version) if update_version::is_newer(installed, version) => format!("{version} is out"),
        Answer::Newest(_) => format!("Cursio is up to date ({installed})"),
        Answer::NoRelease => NO_RELEASE.to_string(),
        Answer::Nothing => match why.map(str::trim).filter(|why| !why.is_empty()) {
            Some(why) => format!("{NOT_REACHED}: {why}"),
            None => NOT_REACHED.to_string(),
        },
    }
}

/// How the sentence of a look that got no answer begins; the Updates page reads it to say that the computer is offline and not that Cursio is up to date.
pub const NOT_REACHED: &str = "Could not reach GitHub";

/// Whether a sentence of `said` is the one of a look that could not reach GitHub.
pub fn is_offline(sentence: &str) -> bool {
    sentence.starts_with(NOT_REACHED)
}

/// Whether a sentence of `said` only repeats what the row of Cursio on the Updates page says in its own word: a newest that is out (`Update available`), one that is not newer (`Up to date`) or a look
/// that could not reach GitHub (`Offline`). The page leaves such a sentence out of the line under `Last checked`; the notice still says it.
pub fn is_in_the_rows(sentence: &str) -> bool {
    is_offline(sentence) || sentence.starts_with("Cursio is up to date") || sentence.ends_with(" is out")
}

/// What curl's own exit code says, in words that go after a colon (the way `io_words::why` words a failure of the system): lower case, no
/// number where there is a name for it, no full stop. `None` is a program that a signal ended.
pub fn curl_words(code: Option<i32>) -> String {
    let words = match code {
        None => "curl was stopped",
        Some(3) => "the address is not one curl can use",
        Some(5 | 6) => "the address of GitHub could not be found",
        Some(7) => "the connection was refused",
        Some(18 | 52 | 55 | 56) => "the connection was lost",
        Some(22) => "it answered with an error",
        Some(23) => "the file could not be written",
        Some(28) => "it took too long",
        Some(35 | 51 | 53 | 54 | 58 | 59 | 60 | 64 | 66 | 77 | 80 | 82 | 83 | 90 | 91) => "the secure connection failed",
        Some(47) => "it was sent round too many times",
        Some(63) => "the file is bigger than Cursio takes",
        Some(code) => return format!("curl ended with code {code}"),
    };
    words.to_string()
}

/// What a head that is no answer says about GitHub's side of it, for the sentence: a status that is a number, or that there was none.
pub fn head_words(head: &str) -> String {
    let code: u16 = head.lines().next().and_then(|status| status.split_whitespace().nth(1)).and_then(|code| code.parse().ok()).unwrap_or(0);
    match code {
        0 => "GitHub did not answer".to_string(),
        300..=399 => "GitHub sent it somewhere else".to_string(),
        404 => "GitHub has no such page for it".to_string(),
        code => format!("GitHub answered {code}"),
    }
}
