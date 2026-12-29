//! The seven words that say how an agent stands, and the one step each of them asks for.
//!
//! The first screen says five of them under an agent's mark (a green dot, none, an amber one, a grey one or a red one: `plan::Dot`), and Settings, Agents says
//! all seven (the seventh, `Needs an update`, is the page's alone: it comes from a look at the agent's own version, which the first screen does
//! not make) in rows that wear the same marks, with a button only where a step is left. They are here, once, so that the two cannot drift
//! apart: a word that is changed here is changed on both. Nothing here knows of a window; the colours and the layout are each
//! window's own, and so is the question of how a row of the page comes to stand where it does (that reads the catalogue).
//!
//! A mark says only what Cursio knows. `Ready` is an agent that is here and that said, or whose files say, that it is signed in (or that none is
//! needed); `Found` is one that is here and that nothing says anything of: eleven of the thirteen cards have no command that tells it, and not finding
//! a sign-in is not finding that one is signed out (`firstrun::signed_in_from`), so for them Cursio says `Installed` (the word of `Found`, which says
//! no more than that the program is here) and the first message of a Thread says the rest. `Installed` is true of a program that ran: one that was only
//! seen on the disk, and has not been run yet, is `Seen` and says `Found` (the page's alone, `catalogue_state`).

use super::plan::Dot;
use crate::catalogue::State;

/// How an agent stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stand {
    /// It is here, Cursio is set up for it (or has nothing to set up for it), and it said that it is signed in, or its files do, or none is needed.
    Ready,
    /// It is here, Cursio is set up for it (or has nothing to set up for it), and nothing says whether it is signed in: its card has no command that
    /// tells it and no file or variable of its own was found. Not the same as `Ready`: the first message may be the one that finds it is not.
    Found,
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
    /// It is here, and that is all that Cursio knows: its file was seen and the program has not been run yet, so it is not told as `Found` (`Installed`), which is true of a program that
    /// ran. The page runs each program for its version when it is shown (`catalogue_ask_runs`) and the word follows the answer; the first screen runs its programs before it draws a dot.
    Seen,
}

impl Stand {
    /// How an agent stands, from how its program stands (the catalogue's look at it, or what Check learned) and whether Cursio still has
    /// a step to take for it. Signing in comes before setting up: an agent that is signed out is not asked to be set up first. A program that was
    /// only found (`State::Found`: nothing has been asked of it) is `Found`, and `Ready` is only one that was asked and wants nothing more.
    pub fn of(state: &State, step_left: bool) -> Stand {
        match state {
            State::NotFound => Stand::NotInstalled,
            State::NeedsSignIn => Stand::SignIn,
            State::Failed(_) => Stand::Failed,
            State::Found | State::Ready if step_left => Stand::OneStep,
            State::Found => Stand::Found,
            State::Ready => Stand::Ready,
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
            Stand::Found => tr!("Installed"),
            Stand::OneStep => tr!("Needs setup"),
            Stand::SignIn => tr!("Needs sign-in"),
            Stand::NotInstalled => tr!("Not installed"),
            Stand::Failed => tr!("Check failed"),
            Stand::Update => tr!("Needs an update"),
            Stand::Seen => tr!("Found"),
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
            // Its card has a line that opens the agent's own screen, where it asks; nothing says that one is wanted, so the step is quiet.
            Stand::Found => Some(tr!("Sign in")),
            Stand::OneStep => Some(tr!("Set up")),
            Stand::SignIn => Some(tr!("Sign in")),
            Stand::NotInstalled => Some(tr!("Install\u{2026}")),
            Stand::Failed => Some(tr!("Check")),
            Stand::Update => Some(tr!("Update")),
            // Nothing is asked of a person for a program that has only been seen: the run that the page makes decides what it is.
            Stand::Seen => None,
        }
    }
}

impl Dot {
    /// The word that goes with a dot of the first screen: the first screen has five of the seven. What Continue writes for an agent does not depend on
    /// whether it is signed in (`Dot::serves`), but what the mark SAYS does: `Found` is not `Ready`.
    pub fn stand(self) -> Stand {
        match self {
            Dot::Ready => Stand::Ready,
            Dot::Found => Stand::Found,
            Dot::NeedsSignIn => Stand::SignIn,
            Dot::NotInstalled => Stand::NotInstalled,
            Dot::Broken => Stand::Failed,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [Stand; 7] = [Stand::Ready, Stand::Found, Stand::OneStep, Stand::SignIn, Stand::NotInstalled, Stand::Failed, Stand::Update];

    /// The six words and the one step of each (the sixth is fix292's): the page and the first screen read these, and nothing else says them. `Found`
    /// (b4738) is left out of the table on purpose: its word and its quiet step are a look of the window, which a test does not pin (it is counted
    /// in the last line, which says that only a ready agent has nothing to press).
    #[test]
    fn each_of_the_words_has_its_one_action() {
        let said: Vec<(&str, Option<&str>)> = ALL.iter().filter(|stand| **stand != Stand::Found).map(|stand| (stand.word(), stand.action())).collect();
        assert_eq!(
            said,
            [
                ("Ready", None),
                ("Needs setup", Some("Set up")),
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
        assert_eq!(Stand::OneStep.plain(), "needs setup");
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
            // Mended to the new fact (b4738): a program that was only found has been asked nothing, so it is `Found`; `Ready` is one that was asked.
            (State::Found, false, Stand::Found),
            (State::Ready, false, Stand::Ready),
        ] {
            assert_eq!(Stand::of(&state, step_left), stand, "{state:?}, a step left: {step_left}");
        }
    }

    /// The first screen has five dots, and each is one of the words: the page's row for the same agent says the same word
    /// where the two stand alike (mended to the new fact: a program that cannot be run is a fifth, and the word of a check that failed).
    #[test]
    fn the_dots_of_the_first_screen_are_five_of_the_words() {
        assert_eq!(Dot::Ready.stand(), Stand::Ready);
        assert_eq!(Dot::Found.stand(), Stand::Found);
        assert_eq!(Dot::NeedsSignIn.stand(), Stand::SignIn);
        assert_eq!(Dot::NotInstalled.stand(), Stand::NotInstalled);
        assert_eq!(Dot::Broken.stand(), Stand::Failed);
    }

    /// A program that was only seen on the disk has not shown that it runs: its word is not the one of a program that did, nothing is asked of a person for it, a version that is known not to work
    /// still outranks it, and the first screen, which runs its programs before it draws a dot, never says it.
    #[test]
    fn a_program_that_was_only_seen_says_no_more_than_that_it_was_found() {
        assert_ne!(Stand::Seen.word(), Stand::Found.word());
        assert_ne!(Stand::Seen.word(), Stand::Ready.word());
        assert_eq!(Stand::Seen.action(), None);
        assert_eq!(Stand::Seen.when_known_bad(), Stand::Update);
        assert!(![Dot::Ready, Dot::Found, Dot::NeedsSignIn, Dot::NotInstalled, Dot::Broken].into_iter().any(|dot| dot.stand() == Stand::Seen));
    }

    /// One place for the words: no other file of the first screen or of the page of the agents spells one out, so that a change of a
    /// word is a change of this file (the lines of a dump for the scripts, which are in the words of `agents_page`, are the only
    /// others, and the tests of the window say what they check).
    #[test]
    fn the_words_are_spelled_out_in_this_file_alone() {
        let src = crate::testkit::tree::root().join("src");
        let mut files = vec![src.join("welcome_ui.rs"), crate::testkit::tree::root().join("core/src/welcome/plan.rs"), src.join("settings_ui/catalogue_page.rs")];
        let page = src.join("settings_ui/catalogue_page");
        if let Ok(read) = std::fs::read_dir(&page) {
            files.extend(read.map(|entry| entry.unwrap().path()).filter(|file| file.extension().is_some_and(|ext| ext == "rs")));
        }
        let words = [Stand::Found, Stand::OneStep, Stand::SignIn, Stand::NotInstalled, Stand::Failed, Stand::Update];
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
