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
use super::route::Route;
use crate::update_version;

/// A press within this many seconds of the last one that asked is answered from memory, and asks nothing.
pub const MOST_OFTEN: u64 = 60;

/// What the sentence says when `check_updates` is off: nothing was asked.
pub const OFF: &str = tr_const!("Updates are off");

/// What it says in a build that is told no repository (every build a developer makes, a trial window, a test): the daily check asks nothing
/// there either.
pub const NO_REPO: &str = tr_const!("This build does not look for updates");

/// What it says while an agent of the window is at work: the daily check waits for it too.
pub const WORKING: &str = tr_const!("An agent is at work: try again when it is done");

/// What it says when the last look is still out (a second press within the minute, before the first has an answer).
pub const CHECKING: &str = tr_const!("Looking now");

/// What it says when the repository has no full release yet.
pub const NO_RELEASE: &str = tr_const!("No release is out yet");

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
        Answer::Newest(version) if update_version::app_upgrade(installed, version) => format!("{version} is out"),
        Answer::Newest(_) => format!("Cursio is up to date ({installed})"),
        Answer::NoRelease => NO_RELEASE.to_string(),
        Answer::Nothing => match why.map(str::trim).filter(|why| !why.is_empty()) {
            // A name that does not resolve is what a computer with no network looks like to curl. The sentence says that, and not that GitHub has no address.
            Some(why) if is_no_network(why) => NO_NETWORK.to_string(),
            Some(why) => format!("{NOT_REACHED}: {why}"),
            None => NOT_REACHED.to_string(),
        },
    }
}

/// How the sentence of a look that got no answer begins; the Updates page reads it to say that the computer is offline and not that Cursio is up to date.
pub const NOT_REACHED: &str = tr_const!("Could not reach GitHub");

/// What the sentence says when the look found no address for GitHub (`NO_ADDRESS`), which is how a computer that is off the network fails: the whole sentence, with no reason after it.
pub const NO_NETWORK: &str = tr_const!("No network: Cursio could not reach GitHub");

/// Whether a sentence of `said` is the one of a look that could not reach GitHub.
pub fn is_offline(sentence: &str) -> bool {
    sentence == NO_NETWORK || sentence.starts_with(NOT_REACHED)
}

/// Whether a sentence of a look that got no newest version says that the computer is online, because something answered it: GitHub itself, with a refusal of its own (a rate limit, a server that is down, no such
/// page), or a server whose certificate was not accepted. The Updates page must not say that the computer is offline then. A reason that says nothing was heard (no address, a refused or lost connection, no
/// answer in time, a secure connection that failed) is the computer's own, and so is an answer that could not be read or was sent somewhere else, which is how a network that wants a sign-in answers.
pub fn github_answered(sentence: &str) -> bool {
    let Some(why) = sentence.strip_prefix(NOT_REACHED).and_then(|rest| rest.strip_prefix(": ")) else { return false };
    let cause = split_trouble(why).map_or(why, |(cause, ..)| cause);
    cause == AN_ERROR || cause == NO_PAGE || cause == NOT_ACCEPTED || cause.starts_with(GITHUB_CODE)
}

/// Whether a sentence of `said` only repeats what the row of Cursio on the Updates page says in its own word: a newest that is out (`Update available`), one that is not newer (`Up to date`) or a look
/// that could not reach GitHub (`Offline`). The page leaves such a sentence out of the line under `Last checked`; the notice still says it.
pub fn is_in_the_rows(sentence: &str) -> bool {
    is_offline(sentence) || sentence.starts_with("Cursio is up to date") || sentence.ends_with(" is out")
}

// The reasons that a look which got no answer can give (`curl_words`, `head_words`, `TOO_MUCH`), each as the sentence has it: lower case and no full stop, for it goes after a colon. The English is also
// the key of the table of another language (`reason_shown`), so a window that speaks one says them in its own words.
const STOPPED: &str = tr_const!("the request was stopped");
const BAD_ADDRESS: &str = tr_const!("the address is not valid");
const NO_ADDRESS: &str = tr_const!("the address of GitHub could not be found");
pub(super) const NO_PROXY_ADDRESS: &str = tr_const!("the address of the proxy could not be found");
const REFUSED: &str = tr_const!("the connection was refused");
const LOST: &str = tr_const!("the connection was lost");
const AN_ERROR: &str = tr_const!("the server answered with an error");
const NOT_WRITTEN: &str = tr_const!("the file could not be written");
const TOO_SLOW: &str = tr_const!("no answer in time");
const NOT_SECURE: &str = tr_const!("the secure connection failed");
/// What curl says when the certificate that GitHub's address showed was not taken (`curl_words`): it ran out, it has not begun, nobody it trusts signed it. Its exit code cannot tell which, and the
/// first of them is the one that a wrong clock of this computer makes of every certificate there is, so this reason is the one that `look_trouble` ends with the step of the clock.
const NOT_ACCEPTED: &str = tr_const!("the certificate was not accepted");
const TOO_MANY_TURNS: &str = tr_const!("the request was redirected too many times");
const TOO_BIG: &str = tr_const!("the file is too big");
pub(super) const NO_ANSWER: &str = tr_const!("the answer from GitHub could not be read");
const MOVED: &str = tr_const!("GitHub sent it somewhere else");
const NO_PAGE: &str = tr_const!("GitHub has no such page for it");
/// What a look says when what came back is more than the head of a page can be.
pub(super) const TOO_MUCH: &str = tr_const!("GitHub’s answer was too long");
/// What a code of curl that has no words of its own says (the code is in the log, `transport::failed_line`, and not in the window).
const FAILED: &str = tr_const!("the request failed");
/// How the reason that carries a number begins: a status of GitHub that is none of the three above.
const GITHUB_CODE: &str = "GitHub answered ";

/// Every reason that has words of its own, for `reason_shown` and for the test that holds the table of the other language to them.
pub(super) const REASONS: [&str; 18] = [
    STOPPED,
    BAD_ADDRESS,
    NO_ADDRESS,
    REFUSED,
    LOST,
    AN_ERROR,
    NOT_WRITTEN,
    TOO_SLOW,
    NOT_SECURE,
    NOT_ACCEPTED,
    TOO_MANY_TURNS,
    TOO_BIG,
    NO_ANSWER,
    MOVED,
    NO_PAGE,
    TOO_MUCH,
    NO_PROXY_ADDRESS,
    FAILED,
];

/// What curl's own exit code says, in words that go after a colon (the way `io_words::why` words a failure of the system): lower case, no
/// number where there is a name for it, no full stop. `None` is a program that a signal ended.
pub fn curl_words(code: Option<i32>) -> String {
    let words = match code {
        None => STOPPED,
        Some(3) => BAD_ADDRESS,
        Some(5 | 6) => NO_ADDRESS,
        Some(7) => REFUSED,
        Some(16 | 18 | 52 | 55 | 56 | 92) => LOST,
        Some(22) => AN_ERROR,
        Some(23) => NOT_WRITTEN,
        Some(28) => TOO_SLOW,
        Some(51 | 60) => NOT_ACCEPTED,
        Some(35 | 53 | 54 | 58 | 59 | 64 | 66 | 77 | 80 | 82 | 83 | 90 | 91) => NOT_SECURE,
        Some(47) => TOO_MANY_TURNS,
        Some(63) => TOO_BIG,
        Some(_) => FAILED,
    };
    words.to_string()
}

/// What a head that is no answer says about GitHub's side of it, for the sentence: a status that is a number, or that there was none.
pub fn head_words(head: &str) -> String {
    let code: u16 = head.lines().next().and_then(|status| status.split_whitespace().nth(1)).and_then(|code| code.parse().ok()).unwrap_or(0);
    match code {
        0 => NO_ANSWER.to_string(),
        300..=399 => MOVED.to_string(),
        404 => NO_PAGE.to_string(),
        code => format!("{GITHUB_CODE}{code}"),
    }
}

/// A reason of this file in the words of the window. What the system said (`io_words`) is in the window's words already, and so is any reason that is not one of these: it is given back as it is.
/// A reason that says which way it went, and perhaps what to do next (`trouble`, `look_trouble`), is said part by part.
pub fn reason_shown(why: &str) -> String {
    if let Some((cause, route, next)) = split_trouble(why) {
        let said = format!("{} ({})", reason_shown(cause), route_shown(route));
        return match next {
            Some(step) => format!("{said}. {}", tr!(step)),
            None => said,
        };
    }
    if let Some(known) = REASONS.iter().find(|known| **known == why) {
        return tr!(*known).to_string();
    }
    if let Some(code) = why.strip_prefix(GITHUB_CODE) {
        return tr_f!("GitHub answered {code}", code = code);
    }
    why.to_string()
}

/// How a request that failed says which way it went: `direct`, or `via proxy` and the `host:port` of the proxy, and nothing more of it.
const DIRECT: &str = tr_const!("direct");
const VIA: &str = "via proxy ";

/// What to do about a look that failed on the road.
pub const TRY_AGAIN: &str = tr_const!("Try again in a moment");

pub fn route_words(route: &Route) -> String {
    match route {
        Route::Direct => DIRECT.to_string(),
        Route::Via(proxy) => format!("{VIA}{}", proxy.shown()),
    }
}

fn route_shown(route: &str) -> String {
    if route == DIRECT {
        return tr!(DIRECT).to_string();
    }
    match route.strip_prefix(VIA) {
        Some(proxy) => tr_f!("via proxy {proxy}", proxy = proxy),
        None => route.to_string(),
    }
}

/// What curl's exit code says and which way the request went, to go after a colon: `no answer in time (direct)`. A request through a proxy whose own name was not found says that it is the proxy's.
pub fn trouble(code: Option<i32>, route: &Route) -> String {
    let cause = match (code, route) {
        (Some(5), Route::Via(_)) => NO_PROXY_ADDRESS.to_string(),
        _ => curl_words(code),
    };
    format!("{cause} ({})", route_words(route))
}

/// What a certificate that was not accepted asks of the person, where the date and time are theirs to set: a computer whose clock is wrong meets every certificate as one that has run out or has not begun, and
/// that is the one cause of the refusal that they can mend. It is no claim that this is the cause, so it says what to look at and not what is wrong. Said on a Mac, where the place of it is known.
pub const CHECK_THE_CLOCK: &str = tr_const!("Check the date and time of this Mac");

/// What to do about a look that failed with this reason: the clock for a certificate that was not accepted, a new try for every other way.
fn next_step(cause: &str) -> &'static str {
    if cause == NOT_ACCEPTED && cfg!(target_os = "macos") { CHECK_THE_CLOCK } else { TRY_AGAIN }
}

/// What a card or a note says to do after a failure whose words are `why` (the reason in the words of the window, as `reason_shown` made it), where it is the clock that the person can mend: none for
/// every other failure, which is told to press again.
pub fn clock_step(why: &str) -> Option<&'static str> {
    (cfg!(target_os = "macos") && why.contains(tr!(NOT_ACCEPTED))).then(|| tr!(CHECK_THE_CLOCK))
}

/// `trouble` for a look that a person asked for, which ends in what to do: `no answer in time (direct). Try again in a moment`.
pub fn look_trouble(code: Option<i32>, route: &Route) -> String {
    format!("{}. {}", trouble(code, route), next_step(&curl_words(code)))
}

/// The three parts of what `trouble` or `look_trouble` made: the cause, the route, and the next step where one was said (in English, as it was made).
fn split_trouble(why: &str) -> Option<(&str, &str, Option<&'static str>)> {
    let (body, next) = [TRY_AGAIN, CHECK_THE_CLOCK]
        .into_iter()
        .find_map(|step| why.strip_suffix(format!(". {step}").as_str()).map(|body| (body, Some(step))))
        .unwrap_or((why, None));
    let (cause, route) = body.strip_suffix(')')?.rsplit_once(" (")?;
    (!cause.is_empty() && !route.is_empty()).then_some((cause, route, next))
}

/// Whether a reason is what a computer with no network gives: no address for GitHub, on the direct road (through a proxy it is the proxy's word that tells).
fn is_no_network(why: &str) -> bool {
    match split_trouble(why) {
        Some((cause, route, _)) => cause == NO_ADDRESS && route == DIRECT,
        None => why == NO_ADDRESS,
    }
}

/// A sentence of `said` (or one of the plain ones above) in the words of the window, for where it is shown: the note, and the Updates page under its rows. The sentence itself stays English, which is
/// what `is_offline` and `is_in_the_rows` read and what the tests of this file say; a window in English gets it back unchanged. A sentence that is none of these is given back as it is.
pub fn shown(sentence: &str) -> String {
    if let Some(known) = [OFF, NO_REPO, WORKING, CHECKING, NO_RELEASE, NO_NETWORK].into_iter().find(|known| *known == sentence) {
        return tr!(known).to_string();
    }
    if let Some(rest) = sentence.strip_prefix(NOT_REACHED) {
        return match rest.strip_prefix(": ") {
            Some(why) => format!("{}: {}", tr!(NOT_REACHED), reason_shown(why)),
            None => format!("{}{rest}", tr!(NOT_REACHED)),
        };
    }
    if let Some(version) = sentence.strip_suffix(" is out") {
        return tr_f!("{version} is out", version = version);
    }
    if let Some(installed) = sentence.strip_prefix("Cursio is up to date (").and_then(|rest| rest.strip_suffix(')')) {
        return tr_f!("Cursio is up to date ({installed})", installed = installed);
    }
    sentence.to_string()
}
