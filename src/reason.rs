//! Why a pane waits for the person (`build105`, t2): the three things that the second line of a tab, the tab's card and the rail's word for how
//! an agent stands can tell apart when all they would say is `Needs you`.
//!
//! The rest of the words are the model's own (`activity::View`): when an agent has said WHAT it asks (`Needs you: Which branch?`,
//! `Needs approval: run git push`) that is more than the kind of ask, and it is kept. The reason fills the line that would be bare, and it is only
//! ever told where Cursio KNOWS it: a program that has switched its echo off and reads a line (`pty::waits_for_a_password`, which
//! `auto_secure_input` follows too) is a password, an ask card of a Thread or of a program is an answer, and an agent's ask to be let do
//! something is a permission. Where it does not know, the line stays `Needs you`.

use crate::activity::Now;
use crate::chat::AskKind;

/// What a pane waits for the person to give.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reason {
    /// A program in the pane reads a line with its echo off: `sudo`, `ssh`, `read -s`.
    Password,
    /// An agent or a program asks a question, or shows a plan to be said yes or no to.
    Answer,
    /// An agent asks to be let do something.
    Permission,
}

impl Reason {
    /// The words after `Needs you: `.
    pub fn words(self) -> &'static str {
        match self {
            Reason::Password => tr!("a password"),
            Reason::Answer => tr!("an answer"),
            Reason::Permission => tr!("a permission"),
        }
    }

    /// The end of the probe name of the word that says it (`rail-reason-password`).
    pub fn slug(self) -> &'static str {
        match self {
            Reason::Password => "password",
            Reason::Answer => "answer",
            Reason::Permission => "permission",
        }
    }
}

/// What a pane waits for, from what the window knows of it: whether its program waits for a password, what kind of ask a Thread's agent has
/// open, whether a program of the pane has an ask card (omp's), and what the agent's hooks say it is doing. A password comes first: a program
/// that reads one is stopped on it, whatever an ask card says over it, and it is the one thing that must never be answered in words. Nothing
/// known is none.
pub fn pick(password: bool, chat: Option<AskKind>, program_asks: bool, now: Option<&Now>) -> Option<Reason> {
    if password {
        return Some(Reason::Password);
    }
    if let Some(kind) = chat {
        return Some(match kind {
            AskKind::Permission => Reason::Permission,
            AskKind::Question | AskKind::Plan => Reason::Answer,
        });
    }
    if program_asks {
        return Some(Reason::Answer);
    }
    match now {
        Some(Now::Approval(_)) => Some(Reason::Permission),
        Some(Now::Asks(_)) => Some(Reason::Answer),
        _ => None,
    }
}

/// `line` with the reason in it, when `line` is no more than the bare word for waiting (`Needs you`): `Needs you: a password`, cut to `most`
/// characters at the end of a whole letter (`graphemes::head`), and the bare word where there is no room for a few letters of the reason. A line
/// that says more already (what it asks, what it asks to be allowed) is returned as it is, and so is any line when the reason is not known.
pub fn told(line: &str, reason: Option<Reason>, most: usize) -> String {
    let word = crate::rail::Look::Waiting.word();
    let Some(reason) = reason.filter(|_| line.trim() == word) else { return line.to_string() };
    let full = format!("{word}: {}", reason.words());
    if full.chars().count() <= most {
        return full;
    }
    let left = most.saturating_sub(word.chars().count() + 2);
    if left < 4 {
        return word.to_string();
    }
    format!("{word}: {}\u{2026}", crate::graphemes::head(reason.words(), left - 1))
}

/// `told`, for the line of a pane that needs the person (the caller has looked at its look): a password is told even over what an ask says,
/// since the ask cannot be answered before the password is given, and a row that said `Needs approval: run git push` while the program is
/// stopped at a password would send the person to the wrong thing.
pub fn told_waiting(line: &str, reason: Option<Reason>, most: usize) -> String {
    match reason {
        Some(Reason::Password) => told(crate::rail::Look::Waiting.word(), reason, most),
        _ => told(line, reason, most),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_reason_has_its_words_and_its_name_for_the_scripts() {
        assert_eq!(Reason::Password.words(), "a password");
        assert_eq!(Reason::Answer.words(), "an answer");
        assert_eq!(Reason::Permission.words(), "a permission");
        assert_eq!(
            [Reason::Password, Reason::Answer, Reason::Permission].map(Reason::slug),
            ["password", "answer", "permission"]
        );
    }

    #[test]
    fn a_pane_that_is_known_to_wait_is_told_as_what_it_waits_for_and_a_pane_that_is_not_known_to_is_none() {
        assert_eq!(pick(false, None, false, None), None, "nothing is known");
        assert_eq!(pick(true, None, false, None), Some(Reason::Password));
        assert_eq!(pick(false, Some(AskKind::Permission), false, None), Some(Reason::Permission));
        assert_eq!(pick(false, Some(AskKind::Question), false, None), Some(Reason::Answer));
        assert_eq!(pick(false, Some(AskKind::Plan), false, None), Some(Reason::Answer));
        assert_eq!(pick(false, None, true, None), Some(Reason::Answer), "an ask card of a program");
        assert_eq!(pick(false, None, false, Some(&Now::Approval(String::new()))), Some(Reason::Permission));
        assert_eq!(pick(false, None, false, Some(&Now::Asks(String::new()))), Some(Reason::Answer));
        assert_eq!(pick(false, None, false, Some(&Now::Thinking)), None, "an agent that thinks waits for nobody");
    }

    #[test]
    fn a_prompt_that_is_both_is_a_password() {
        // The program reads a password while an ask card of a Thread, a program and the hooks all stand over it: the password is the thing.
        let both = pick(true, Some(AskKind::Permission), true, Some(&Now::Asks("Which?".into())));
        assert_eq!(both, Some(Reason::Password));
        // Over a question that is answered and a permission that is not, the nearest of the asks wins in the order above, and never two.
        assert_eq!(pick(false, Some(AskKind::Question), true, Some(&Now::Approval("x".into()))), Some(Reason::Answer));
    }

    #[test]
    fn a_password_is_told_over_what_an_ask_says_and_nothing_else_is() {
        let ask = "Needs approval: run git push";
        assert_eq!(told_waiting(ask, Some(Reason::Password), 160), "Needs you: a password");
        assert_eq!(told_waiting("Needs you: Which branch?", Some(Reason::Password), 160), "Needs you: a password");
        // An answer and a permission only fill the bare word, as `told` has it.
        assert_eq!(told_waiting(ask, Some(Reason::Permission), 160), ask);
        assert_eq!(told_waiting("Needs you", Some(Reason::Answer), 160), "Needs you: an answer");
        assert_eq!(told_waiting(ask, None, 160), ask);
    }

    #[test]
    fn a_program_that_stops_asking_at_once_leaves_the_line_as_it_was() {
        // The window asks again at every look: a pane that reads no password any more has no reason, and the line is the bare word.
        let waiting = told("Needs you", pick(true, None, false, None), 40);
        assert_eq!(waiting, "Needs you: a password");
        let gone = told("Needs you", pick(false, None, false, None), 40);
        assert_eq!(gone, "Needs you");
    }

    #[test]
    fn only_the_bare_word_takes_a_reason() {
        let said = Some(Reason::Permission);
        assert_eq!(told("Needs you", said, 40), "Needs you: a permission");
        assert_eq!(told("  Needs you ", said, 40), "Needs you: a permission", "the blanks round it do not matter");
        // What the agent asked is more than what kind of ask it is: it stays, with every letter of it.
        for kept in [
            "Needs you: Which branch?",
            "Needs approval: run git push",
            "Needs you: \u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467} caf\u{e9} \u{1f1f7}\u{1f1fa} \u{5e9}\u{5dc}\u{5d5}\u{5dd}?",
            "Working",
            "Reading src/lexer.rs",
            "Done",
            "",
        ] {
            assert_eq!(told(kept, said, 40), kept);
        }
        assert_eq!(told("Needs you", None, 40), "Needs you", "a reason that is not known is not made up");
    }

    #[test]
    fn a_reason_that_does_not_fit_is_cut_where_a_whole_letter_ends_and_gives_way_to_the_bare_word() {
        let said = Some(Reason::Permission);
        // 40 is a line of the sidebar, and it has room for all of it.
        assert_eq!(told("Needs you", said, 23), "Needs you: a permission");
        // A little less room: the words are cut at the end of a whole letter and say so.
        let cut = told("Needs you", said, 20);
        assert_eq!(cut, "Needs you: a permis\u{2026}");
        assert!(cut.chars().count() <= 20);
        // Room for no more than a few letters of it is room for none: the line is the word it was.
        for most in 0..=14 {
            assert_eq!(told("Needs you", said, most), "Needs you", "{most}");
        }
        for most in 0..60 {
            let line = told("Needs you", Some(Reason::Password), most);
            assert!(line.chars().count() <= most.max(9), "{most}: {line:?}");
            assert!(line.starts_with("Needs you"));
        }
    }
}
