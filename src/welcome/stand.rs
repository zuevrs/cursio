//! The six words that say how an agent stands, and the one step each of them asks for.
//!
//! The first screen says three of them under an agent's mark (a green, an amber or a grey dot: `plan::Dot`), and Settings, Agents says
//! all six (the sixth, `Needs an update`, is the page's alone: it comes from a look at the agent's own version, which the first screen does
//! not make) in rows that wear the same marks, with a button only where a step is left. They are here, once, so that the two cannot drift
//! apart: a word that is changed here is changed on both. Nothing here knows of a window; the colours and the layout are each
//! window's own, and so is the question of how a row of the page comes to stand where it does (that reads the catalogue).

use super::plan::Dot;
use crate::catalogue::State;

/// How an agent stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stand {
    /// It is here, and Cursio is set up for it, or has nothing to set up for it.
    Ready,
    /// It is here, and Cursio is not set up for it yet, or not all the way.
    OneStep,
    /// It is here, and has to be signed in first.
    SignIn,
    /// It is not on this computer.
    NotInstalled,
    /// The last Check could not talk to it.
    Failed,
    /// It is here, but the version of its program is one that its card knows not to work with Cursio (`first_hour::KnownBad`): the page asks for
    /// the update that mends it. Only the page's row says this (`when_known_bad`); the first screen has no look at the version.
    Update,
}

impl Stand {
    /// How an agent stands, from how its program stands (the catalogue's look at it, or what Check learned) and whether Cursio still has
    /// a step to take for it. Signing in comes before setting up: an agent that is signed out is not asked to be set up first.
    pub fn of(state: &State, step_left: bool) -> Stand {
        match state {
            State::NotFound => Stand::NotInstalled,
            State::NeedsSignIn => Stand::SignIn,
            State::Failed(_) => Stand::Failed,
            State::Found | State::Ready if step_left => Stand::OneStep,
            State::Found | State::Ready => Stand::Ready,
        }
    }

    /// How an agent stands once the look at its program found a version that its card knows not to work: it needs an update, whatever else is
    /// left (a program that does not start cannot be set up, signed in to or asked, and a green word over it would be false), and an agent that is
    /// not here is not here whatever a version said once.
    pub fn when_known_bad(self) -> Stand {
        match self {
            Stand::NotInstalled => self,
            _ => Stand::Update,
        }
    }

    /// The word, as a row or a button says it.
    pub fn word(self) -> &'static str {
        match self {
            Stand::Ready => tr!("Ready"),
            Stand::OneStep => tr!("Needs one step"),
            Stand::SignIn => tr!("Needs sign-in"),
            Stand::NotInstalled => tr!("Not installed"),
            Stand::Failed => tr!("Check failed"),
            Stand::Update => tr!("Needs an update"),
        }
    }

    /// The same word in the middle of a sentence or of a dump for the scripts: `Claude Code needs sign-in`.
    pub fn plain(self) -> String {
        self.word().to_lowercase()
    }

    /// The one button that goes with the word, or none when there is nothing to press: setting up, signing in, getting the program, and
    /// for an agent that did not answer, asking it again.
    pub fn action(self) -> Option<&'static str> {
        match self {
            Stand::Ready => None,
            Stand::OneStep => Some(tr!("Set up")),
            Stand::SignIn => Some(tr!("Sign in")),
            Stand::NotInstalled => Some(tr!("Install\u{2026}")),
            Stand::Failed => Some(tr!("Check")),
            Stand::Update => Some(tr!("Update")),
        }
    }
}

impl Dot {
    /// The word that goes with a dot of the first screen: the first screen has three of the six (`Found` is ready there, because most
    /// programs cannot say whether they are signed in, and what is written for them does not depend on it).
    pub fn stand(self) -> Stand {
        match self {
            Dot::Ready => Stand::Ready,
            Dot::NeedsSignIn => Stand::SignIn,
            Dot::NotInstalled => Stand::NotInstalled,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [Stand; 6] = [Stand::Ready, Stand::OneStep, Stand::SignIn, Stand::NotInstalled, Stand::Failed, Stand::Update];

    /// The six words and the one step of each (mended to the new fact: the sixth is fix292's): the page and the first screen read these, and
    /// nothing else says them.
    #[test]
    fn each_of_the_words_has_its_one_action() {
        let said: Vec<(&str, Option<&str>)> = ALL.iter().map(|stand| (stand.word(), stand.action())).collect();
        assert_eq!(
            said,
            [
                ("Ready", None),
                ("Needs one step", Some("Set up")),
                ("Needs sign-in", Some("Sign in")),
                ("Not installed", Some("Install\u{2026}")),
                ("Check failed", Some("Check")),
                ("Needs an update", Some("Update")),
            ]
        );
        assert_eq!(ALL.iter().filter(|stand| stand.action().is_none()).count(), 1, "only a ready agent has nothing to press");
    }

    #[test]
    fn in_a_sentence_a_word_has_no_capital_and_keeps_its_hyphen() {
        assert_eq!(Stand::Ready.plain(), "ready");
        assert_eq!(Stand::SignIn.plain(), "needs sign-in");
        assert_eq!(Stand::NotInstalled.plain(), "not installed");
        assert_eq!(Stand::OneStep.plain(), "needs one step");
        assert_eq!(Stand::Failed.plain(), "check failed");
    }

    /// How a program stands and whether a step is left make the word: not here is not here whatever is left, signing in comes first, a
    /// failed Check is not hidden by a step, and a step is only asked of an agent that can use it.
    #[test]
    fn the_word_of_a_row_comes_from_how_the_program_stands_and_whether_a_step_is_left() {
        let failed = State::Failed("did not answer".to_string());
        for (state, step_left, stand) in [
            (State::NotFound, false, Stand::NotInstalled),
            (State::NotFound, true, Stand::NotInstalled),
            (State::NeedsSignIn, false, Stand::SignIn),
            (State::NeedsSignIn, true, Stand::SignIn),
            (failed.clone(), true, Stand::Failed),
            (failed, false, Stand::Failed),
            (State::Found, true, Stand::OneStep),
            (State::Ready, true, Stand::OneStep),
            (State::Found, false, Stand::Ready),
            (State::Ready, false, Stand::Ready),
        ] {
            assert_eq!(Stand::of(&state, step_left), stand, "{state:?}, a step left: {step_left}");
        }
    }

    /// The first screen has three dots, and each is one of the words: the page's row for the same agent says the same word
    /// where the two stand alike.
    #[test]
    fn the_dots_of_the_first_screen_are_three_of_the_words() {
        assert_eq!(Dot::Ready.stand(), Stand::Ready);
        assert_eq!(Dot::NeedsSignIn.stand(), Stand::SignIn);
        assert_eq!(Dot::NotInstalled.stand(), Stand::NotInstalled);
    }

    /// One place for the words: no other file of the first screen or of the page of the agents spells one out, so that a change of a
    /// word is a change of this file (the lines of a dump for the scripts, which are in the words of `agents_page`, are the only
    /// others, and the tests of the window say what they check).
    #[test]
    fn the_words_are_spelled_out_in_this_file_alone() {
        let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut files = vec![src.join("welcome_ui.rs"), src.join("welcome/plan.rs"), src.join("settings_ui/catalogue_page.rs")];
        let page = src.join("settings_ui/catalogue_page");
        if let Ok(read) = std::fs::read_dir(&page) {
            files.extend(read.map(|entry| entry.unwrap().path()).filter(|file| file.extension().is_some_and(|ext| ext == "rs")));
        }
        let words = [Stand::OneStep, Stand::SignIn, Stand::NotInstalled, Stand::Failed, Stand::Update];
        let mut seen = 0;
        for file in files {
            let Ok(text) = std::fs::read_to_string(&file) else { continue };
            seen += 1;
            // What is inside `#[cfg(test)]` says what it checks; the words are looked for in what is drawn.
            let drawn = text.split("#[cfg(test)]").next().unwrap_or_default();
            for stand in words {
                for spelled in [stand.word().to_string(), stand.plain()] {
                    assert!(!drawn.contains(&format!("\"{spelled}\"")), "{} spells {spelled:?} out; the word is `Stand::word` or `Stand::plain`", file.display());
                }
            }
        }
        assert!(seen >= 2, "the files that draw the words are found");
    }

    /// A version that is known not to work outranks every state but not being here (fix292): a program that does not start is not made ready by
    /// Set up, nor signed in to, nor asked.
    #[test]
    fn a_known_bad_version_makes_every_installed_agent_need_an_update_and_a_missing_one_stays_missing() {
        for stand in ALL.into_iter().filter(|stand| *stand != Stand::NotInstalled) {
            assert_eq!(stand.when_known_bad(), Stand::Update, "{stand:?}");
        }
        assert_eq!(Stand::NotInstalled.when_known_bad(), Stand::NotInstalled);
    }
}
