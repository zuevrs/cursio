//! What the heading of a Computer in the list of the tabs says of how it stands, in words, on the line where the eye already is (`b5232`). A computer that is being reached says so, one that is in
//! trouble says why in two or three words and in the ink of how bad it is, and one that is well says nothing: a computer that had dropped looked like one that was fine, and a person found out by typing
//! into its dead pane. Rex's host header says it with a symbol and a tooltip (`Show why`, `Shows connection details and Retry`); the list here has no bar chip to carry words, so the heading carries them,
//! and a press on the sign or on the words opens the popover, which is the computer's menu with the reason on top of its rows (`computer_menu.rs`).
//!
//! Both questions are one function of what the shell knows and have no window in them: `says` (the status, whether the link is up and silent, what ssh said when the computer could not be reached the first
//! time: `Machines::told_of`) and `reason_of` (what the popover says under the words).

use crate::machines::Status;
use crate::remote::Needs;
use crate::theme::Theme;
use gpui_kit::Hsla;
use std::time::Duration;

/// How bad what the heading says is: the ink of its words.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::workspace) enum Ink {
    /// Something is going on and nothing is wrong: quiet words.
    Dim,
    /// It is down for now and picks itself up again, or a thing is missing that a person can put there: the ink that reads as a word of warning.
    Warn,
    /// A person has to do something.
    Danger,
}

impl Ink {
    /// The colour of the theme that reads as words on the list.
    pub(in crate::workspace) fn of(self, theme: &Theme) -> Hsla {
        match self {
            Ink::Dim => theme.text_dim,
            Ink::Warn => theme.warn,
            Ink::Danger => theme.danger,
        }
    }
}

/// What a heading says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::workspace) struct Says {
    pub(in crate::workspace) words: String,
    pub(in crate::workspace) ink: Ink,
    /// Whether there is a reason to show: a computer in trouble has the popover, one that is only being reached has none yet.
    pub(in crate::workspace) explains: bool,
}

/// What the heading of a computer says, or nothing: a computer that is well, and This Mac, which has no link to lose, say none.
pub(in crate::workspace) fn says(remote: bool, status: Status, quiet: bool, told: Option<&str>) -> Option<Says> {
    if !remote {
        return None;
    }
    let (words, ink, explains) = match status {
        Status::Connecting => (tr!("Connecting").to_string(), Ink::Dim, false),
        Status::Reconnecting(_) => (tr!("Reconnecting").to_string(), Ink::Warn, true),
        Status::Stuck(short) => match super::super::computer_menu::needs_of_short(short) {
            Some(needs) => (needs_title(needs).to_string(), ink_of_need(needs), true),
            None => (short.to_string(), Ink::Danger, true),
        },
        Status::Failed => {
            let (words, ink) = trouble_of(told.unwrap_or_default());
            (words, ink, true)
        }
        Status::Ready if quiet => (tr!(crate::machines::NO_ANSWER_CHIP).to_string(), Ink::Warn, true),
        Status::Ready => return None,
    };
    Some(Says { words, ink, explains })
}

/// What a person has to do, in the words of a title: the ones that the Computers page names under `Standing` (`remote::Needs::title`), so that a list of the needs is kept in one place.
pub(in crate::workspace) fn needs_title(needs: Needs) -> &'static str {
    needs.title()
}

/// How loud a need is: a Cursio that is not there yet is a thing to put there (the Computers page says it in `warn` too), the rest are for a person to settle.
fn ink_of_need(needs: Needs) -> Ink {
    if needs == Needs::Cursio { Ink::Warn } else { Ink::Danger }
}

/// The words and the ink of a computer that could not be reached the first time, from what ssh said: a need of a person first (`remote::needs_of`), then the plain cause that ssh names, and where it
/// names none, that the computer is offline (the word that the Computers page uses for it).
fn trouble_of(told: &str) -> (String, Ink) {
    match crate::remote::needs_of(told) {
        Some(needs) => (needs_title(needs).to_string(), ink_of_need(needs)),
        None => (cause_of(told).to_string(), Ink::Danger),
    }
}

/// The plain cause that ssh names in its own words (the first paragraph of what `remote::explain` made of them; the second is advice, which would name causes of its own), in two words or three,
/// or none where it names none.
fn cause_named(told: &str) -> Option<&'static str> {
    let lower = told.split("\n\n").next().unwrap_or_default().to_lowercase();
    let has = |word: &str| lower.contains(word);
    if has("connection refused") {
        Some(tr!("Refused"))
    } else if has("timed out") || has("did not answer within") {
        Some(tr!("Timed out"))
    } else if has("could not resolve hostname") || has("name or service not known") || has("nodename nor servname") {
        Some(tr!("Unknown host"))
    } else if has("no route to host") {
        Some(tr!("No route"))
    } else if has("network is unreachable") || has("network is down") {
        Some(tr!("No network"))
    } else {
        None
    }
}

/// The words of a computer that could not be reached and whose cause ssh names: that cause, and where it names none, that the computer is offline (the word that the Computers page uses for it).
fn cause_of(told: &str) -> &'static str {
    cause_named(told).unwrap_or(tr!("Offline"))
}

/// What the popover says under the words: what ssh said and what to do about it for a computer that could not be reached, how long a link has been broken while it is picked up again, and for a
/// link that waits for a person the advice that the link itself carries (`said`). `held` is how long the link has stood in its condition. Empty where there is nothing to add. The advice marks a command or
/// a setting with backticks, for the places that draw them as code; the popover is plain text, where they would show as marks of nothing, so they are left out.
pub(in crate::workspace) fn reason_of(status: Status, quiet: bool, told: Option<&str>, said: Option<&str>, held: Option<Duration>) -> String {
    let text = match status {
        Status::Failed => reason_text(told.unwrap_or_default()),
        Status::Stuck(_) => said.unwrap_or_default().to_string(),
        Status::Reconnecting(_) => held.map(|held| tr_f!("Down for {held}, reconnecting", held = crate::elapsed::span_fine(held.as_secs()))).unwrap_or_default(),
        Status::Ready if quiet => tr!("The link is up and the computer has not answered for a few seconds").to_string(),
        Status::Ready | Status::Connecting => String::new(),
    };
    text.replace('`', "")
}

/// What ssh said and what to do about it, as `remote::explain` worded them (the last lines of what ssh printed, then a paragraph of advice). The advice says the cause in plain words and what to do about
/// it, so where the words of the heading already name the cause (a need of a person, or a cause that ssh names) it is the whole reason: ssh's own line would say the title again, in its jargon, over
/// two lines of the popover. Where nothing is named (`Offline`) the line that says what went wrong, the last of the first paragraph, goes first, as the one thing known. A text of one paragraph is that line alone.
pub(in crate::workspace) fn reason_text(told: &str) -> String {
    let (heard, advice) = told.split_once("\n\n").unwrap_or((told, ""));
    let (verdict, advice) = (heard.lines().rev().map(str::trim).find(|line| !line.is_empty()).unwrap_or_default(), advice.trim());
    let named = crate::remote::needs_of(told).is_some() || cause_named(told).is_some();
    match (verdict.is_empty(), advice.is_empty(), named) {
        (true, ..) => advice.to_string(),
        (false, true, _) => verdict.to_string(),
        (false, false, true) => advice.to_string(),
        (false, false, false) => format!("{verdict}\n{advice}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn said(status: Status, quiet: bool, told: Option<&str>) -> Option<(String, Ink, bool)> {
        says(true, status, quiet, told).map(|says| (says.words, says.ink, says.explains))
    }

    /// A computer that is well says nothing and This Mac, which has no link to lose, says nothing in any state; one that is being reached says so in quiet words with no popover to open.
    #[test]
    fn a_computer_that_is_well_says_nothing_and_one_that_is_being_reached_says_so_quietly() {
        assert_eq!(said(Status::Ready, false, None), None);
        for status in [Status::Connecting, Status::Failed, Status::Reconnecting(2), Status::Stuck("needs a login")] {
            assert_eq!(says(false, status, true, Some("Connection refused")), None, "{status:?}: this Mac has none");
        }
        assert_eq!(said(Status::Connecting, false, None), Some(("Connecting".to_string(), Ink::Dim, false)));
    }

    /// A link that dropped and is picked up again, one that is up and silent and one that waits for a person each say what they are in words that the chip of the bar uses, and each has a reason.
    #[test]
    fn a_link_in_trouble_says_it_in_words_and_has_a_popover() {
        assert_eq!(said(Status::Reconnecting(3), false, None), Some(("Reconnecting".to_string(), Ink::Warn, true)));
        assert_eq!(said(Status::Ready, true, None), Some(("No answer".to_string(), Ink::Warn, true)));
        assert_eq!(said(Status::Stuck("needs a login"), false, None), Some(("Needs a login".to_string(), Ink::Danger, true)));
        assert_eq!(said(Status::Stuck("host key changed"), false, None), Some(("Host key changed".to_string(), Ink::Danger, true)));
        assert_eq!(said(Status::Stuck("no Cursio there"), false, None), Some(("No Cursio there".to_string(), Ink::Warn, true)), "a thing to put there is a warning, as on the Computers page");
        assert_eq!(said(Status::Stuck("something new"), false, None), Some(("something new".to_string(), Ink::Danger, true)), "a short that no need has is said as it came");
    }

    /// A computer that could not be reached says why from what ssh said: a need of a person first, then the plain cause that ssh names, and where it names none, that it is offline.
    #[test]
    fn a_computer_that_could_not_be_reached_says_why_from_what_ssh_said() {
        let words = |told: &str| said(Status::Failed, false, Some(told)).map(|(words, ink, _)| (words, ink));
        assert_eq!(words("connect to host devbox port 22: Connection refused"), Some(("Refused".to_string(), Ink::Danger)));
        assert_eq!(words("connect to host devbox port 22: Operation timed out"), Some(("Timed out".to_string(), Ink::Danger)));
        assert_eq!(words("ssh: Could not resolve hostname devbox: Name or service not known"), Some(("Unknown host".to_string(), Ink::Danger)));
        assert_eq!(words("connect to host devbox port 22: No route to host"), Some(("No route".to_string(), Ink::Danger)));
        assert_eq!(words("connect to host devbox port 22: Network is unreachable"), Some(("No network".to_string(), Ink::Danger)));
        assert_eq!(words("me@devbox: Permission denied (publickey,password)."), Some(("Needs a login".to_string(), Ink::Danger)), "a login that is refused is what a person does something about");
        assert_eq!(words("Host key verification failed."), Some(("Unknown host key".to_string(), Ink::Danger)));
        assert_eq!(words("zsh:1: command not found: cursio"), Some(("No Cursio there".to_string(), Ink::Warn)));
        assert_eq!(words("devbox closed the connection without saying why"), Some(("Offline".to_string(), Ink::Danger)));
        assert_eq!(said(Status::Failed, false, None), Some(("Offline".to_string(), Ink::Danger, true)), "a failure that has no words with it is still one");
    }

    /// A question of ssh that was put away or left is not a login that is refused, whether the first try of the computer ended so or its link waits: the heading says the need that it is, the popover
    /// says the one sentence that is the way on, and a login that is refused is told as it was.
    #[test]
    fn a_question_that_was_not_answered_is_not_told_as_a_login_that_is_refused() {
        use crate::remote::{CANCELLED, UNANSWERED, unanswered_words};
        let refused = crate::remote::explain("me@devbox: Permission denied (publickey,password).", "me@devbox");
        let (login, _, _) = said(Status::Failed, false, Some(&refused)).unwrap();
        for why in [UNANSWERED, CANCELLED] {
            let told = unanswered_words(why, "me@devbox");
            let (words, _, explains) = said(Status::Failed, false, Some(&told)).unwrap();
            assert_eq!(words, Needs::Unanswered.title(), "{told}");
            assert!(explains && words != login, "{told}");
            assert_eq!(reason_text(&told), Needs::Unanswered.hint("me@devbox"), "{told}");
        }
        let (words, _, explains) = said(Status::Stuck(Needs::Unanswered.short()), false, None).unwrap();
        assert_eq!((words.as_str(), explains), (Needs::Unanswered.title(), true));
        assert_eq!(reason_of(Status::Stuck(Needs::Unanswered.short()), false, None, Some(&Needs::Unanswered.hint("me@devbox")), None), Needs::Unanswered.hint("me@devbox"));
    }

    /// A computer that was given up on for not answering in the time it is given says what one that ssh itself timed out on says: for a person they are one cause, with one way back.
    #[test]
    fn a_computer_that_was_given_up_on_for_staying_silent_is_named_as_one_that_timed_out() {
        let by_ssh = "connect to host devbox port 22: Operation timed out";
        let silent = "me@devbox did not answer within 25 seconds\n\nIs it on, and is the network up?";
        assert!(cause_named(by_ssh).is_some());
        assert_eq!(cause_named(silent), cause_named(by_ssh));
    }

    /// The advice that follows ssh's own words names causes of its own and must not decide the words of the heading.
    #[test]
    fn the_advice_after_what_ssh_said_does_not_decide_the_words() {
        let told = "devbox closed the connection without saying why\n\nIf the network is unreachable or the connection timed out, wait; a connection refused means it is off.";
        assert_eq!(said(Status::Failed, false, Some(told)).map(|(words, ..)| words), Some("Offline".to_string()));
    }

    /// The popover says the advice after what ssh said where the heading names the cause (the title says what ssh did, so its line would say it twice) and, where nothing is named, ssh's last line
    /// and then the advice; the age of a link that is picked up again, the advice that a link that waits for a person carries, and nothing for a computer that is well or is being reached.
    #[test]
    fn the_reason_is_the_advice_or_what_ssh_said_where_no_cause_is_named_or_how_long_the_link_has_been_down() {
        let told = "Warning: something\nconnect to host devbox port 22: Connection refused\n\nIs Remote Login on at devbox?";
        assert_eq!(reason_text(told), "Is Remote Login on at devbox?", "the heading says Refused already");
        let login = "me@devbox: Permission denied (publickey,password).\n\nAdd a key.";
        assert_eq!(reason_text(login), "Add a key.", "a need of a person is named by the heading too");
        let unnamed = "kex_exchange_identification: read: Connection reset by peer\n\nIs devbox on?";
        assert_eq!(said(Status::Failed, false, Some(unnamed)).map(|(words, ..)| words), Some("Offline".to_string()));
        assert_eq!(reason_text(unnamed), "kex_exchange_identification: read: Connection reset by peer\nIs devbox on?", "the one thing known goes first where the heading names nothing");
        assert_eq!(reason_text("connect to host devbox port 22: Connection refused"), "connect to host devbox port 22: Connection refused", "a text with no advice is its line");
        assert_eq!(reason_text("only one line"), "only one line");
        assert_eq!(reason_text("\n\nadvice alone"), "advice alone");
        assert_eq!(reason_text(""), "");
        assert_eq!(reason_of(Status::Failed, false, Some(told), None, None), reason_text(told));
        assert_eq!(reason_of(Status::Stuck("needs a login"), false, None, Some("Add your key"), Some(Duration::from_secs(75))), "Add your key");
        // The advice marks commands with backticks for the places that draw code; the plain popover shows none of them, whichever way the reason came.
        let marked = "ssh: Could not resolve hostname devbox: Name or service not known\n\nCheck the `Host` name in ~/.ssh/config, and try `ssh me@devbox` once.";
        assert_eq!(reason_of(Status::Failed, false, Some(marked), None, None), "Check the Host name in ~/.ssh/config, and try ssh me@devbox once.");
        assert_eq!(reason_of(Status::Stuck("needs a login"), false, None, Some("Name it as `IdentityFile`"), None), "Name it as IdentityFile");
        assert_eq!(
            reason_of(Status::Reconnecting(1), false, None, None, Some(Duration::from_secs(75))),
            // Mended: the words of a link that is down (`Up for`, `Down for`, `Stuck for`).
            format!("Down for {}, reconnecting", crate::elapsed::span_fine(75)),
            "the age of the link is said as the Diagnostics page says it"
        );
        assert_eq!(reason_of(Status::Reconnecting(1), false, None, None, None), "");
        assert_eq!(reason_of(Status::Ready, true, None, None, None), "The link is up and the computer has not answered for a few seconds");
        assert_eq!(reason_of(Status::Ready, false, None, None, None), "");
        assert_eq!(reason_of(Status::Connecting, false, None, None, None), "");
    }
}
