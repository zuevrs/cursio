//! Every place of the window that has nothing to show, and what it says and offers, in ONE table (`PAIRS`) that the drawing (`controls::next_step`) and the test of this file read alike. A place
//! says ONE sentence that names what is missing and, under it, ONE action that is the next step, with the key of the same thing at its end where it has one. A place is added here when it is
//! drawn empty, with the thing its action does; the test fails for an action that is nothing a person can reach another way (a key or a row of the palette), so that no chip can be
//! the only door to what it does.
//!
//! The sidebar's own empty places (`No tabs open`, `No tab matches`) are not here: they are lines of a list that has its own rule (`workspace/quiet.rs`).

use crate::palette::Command;
use crate::assets;

/// A place that is drawn empty, by what it says. A sentence that has a name in it (the words that were searched for, a branch) is one place, with a hole where the name goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Empty {
    /// The Sessions list of every project, with the projects having none.
    SessionsInProjects,
    /// The Sessions list of every folder, with no session in any.
    SessionsAnywhere,
    /// The Sessions list of a project, which has none.
    SessionsInProject,
    /// The Sessions list of a folder that is not a project, which has none.
    SessionsInFolder,
    /// The Sessions list where nothing says which place it is of.
    SessionsHere,
    /// The Sessions search that lets no session through.
    SessionsNoMatch,
    /// Every session of the list is archived (the fold of the archived ones stands under the sentence).
    SessionsArchived,
    /// Every session of the list is archived or has no title (the folds of both stand under the sentence).
    SessionsArchivedOrUntitled,
    /// A folder with nothing in it, in the Files panel.
    FilesNothing,
    /// The Files search that finds no file.
    FilesNoMatch,
    /// A folder on another computer with nothing in it: a file is not made there from this window.
    FilesNothingElsewhere,
    /// A folder that did not open (the disk would not let it): the sentence says why, as the disk did.
    FilesShut,
    /// The Files panel with no folder open.
    FilesNoFolder,
    /// The Files panel of a folder that was taken away while it was open.
    FilesGone,
    /// The Changes panel of a repository with nothing changed, and its branch is not known.
    ChangesNothing,
    /// The same, with the branch it is on.
    ChangesOnBranch,
    /// The Changes panel whose filter lets no file through.
    ChangesNoMatch,
    /// The Changes panel of a folder that was taken away while it was open.
    ChangesGone,
    /// The Changes panel with no folder open.
    ChangesNoFolder,
    /// The Changes panel of a folder on this Mac that is in no repository and may have one started.
    ChangesNoRepository,
    /// The same, after the first press of the button, which asks once before it starts one.
    ChangesNoRepositoryAsked,
    /// The Changes panel of this Mac's home folder or the top of a disk, which are no project and are offered no repository.
    ChangesNoProject,
    /// The Changes panel of a folder of another computer that is in no repository: no process of this window can start one there.
    ChangesElsewhere,
    /// The palette whose words match nothing.
    PaletteNoMatch,
    /// A Thread whose agent was not found on this computer: the sentence is the field's own (`controls::no_agent_found`), the action stands under it.
    ThreadNoAgent,
    /// The Sessions list where there is no folder to list the sessions of.
    SessionsNoFolder,
}

/// What a press on the action of a place does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Does {
    /// A command of the palette: what its key does (`Workspace::run_command`), and the chip shows the key of its row.
    Command(Command),
    /// What another control of the window does, which is no command and has no key: its probe name (the cross of a field, the line of the panel's menu). The place wires the function of that
    /// control to the chip, so that the two cannot differ.
    Door(&'static str),
    /// A thing that only this chip does: no key, no row of the palette and no other control reaches it. Such a place is listed in the test of this file, and the list may only shrink.
    Alone,
}

/// The action of a place: the name a scripted run knows its chip by, its words, the picture before them, and what it does.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Step {
    pub(crate) name: &'static str,
    pub(crate) label: &'static str,
    pub(crate) icon: &'static str,
    pub(crate) does: Does,
    /// What the chip says when it is rested on, where there is more to know than its words: it is a tooltip, so that nothing stands under the sentence as a second line.
    pub(crate) tip: Option<&'static str>,
}

/// A place, its sentence and its action. A place that has no action is listed with its reason in the test of this file.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Pair {
    pub(crate) state: Empty,
    /// What a scripted run calls the whole place (`state-sessions-empty`).
    pub(crate) place: &'static str,
    /// The one sentence, in English; a hole (`{query}`) is filled by `Pair::said`.
    pub(crate) says: &'static str,
    pub(crate) step: Option<Step>,
}

const NEW_THREAD: Step = Step { name: "", label: tr_const!("New Thread"), icon: assets::CHAT, does: Does::Command(Command::NewChat), tip: None };
const GO_TO_PROJECT: Step = Step { name: "", label: tr_const!("Go to a project"), icon: assets::FOLDER, does: Does::Command(Command::Projects), tip: None };
/// The words of the action that takes a search back, said once for the places that have one.
const CLEAR_SEARCH: &str = tr_const!("Clear search");

/// What the chip that starts a repository says when it is rested on: undo does not need one, and what one is for.
const REPOSITORY_TIP: &str = tr_const!("Undo works without it. Start one to review and commit what changes here");
/// What the chip of a folder that is no project says when it is rested on.
const NOT_A_PROJECT_TIP: &str = tr_const!("Undo works without it. Open a project folder to review and commit");

/// A pair whose action is `step`.
const fn with(state: Empty, place: &'static str, says: &'static str, step: Step) -> Pair {
    Pair { state, place, says, step: Some(step) }
}

/// A pair that has no action: what already stands under the sentence as the way on, or why nothing of this window can do it, is told by the test of this file.
const fn without(state: Empty, place: &'static str, says: &'static str) -> Pair {
    Pair { state, place, says, step: None }
}

/// The pairs, one for each place of `Empty`, in the order of the enum.
pub(crate) const PAIRS: &[Pair] = &[
    with(Empty::SessionsInProjects, "state-sessions-empty", tr_const!("No sessions in your projects"), Step { name: "sessions-new-thread", ..NEW_THREAD }),
    with(Empty::SessionsAnywhere, "state-sessions-empty", tr_const!("No sessions in any folder"), Step { name: "sessions-new-thread", ..NEW_THREAD }),
    with(Empty::SessionsInProject, "state-sessions-empty", tr_const!("No sessions in this project"), Step { name: "sessions-new-thread", ..NEW_THREAD }),
    with(Empty::SessionsInFolder, "state-sessions-empty", tr_const!("No sessions in this folder"), Step { name: "sessions-new-thread", ..NEW_THREAD }),
    with(Empty::SessionsHere, "state-sessions-empty", tr_const!("No sessions here"), Step { name: "sessions-new-thread", ..NEW_THREAD }),
    with(
        Empty::SessionsNoMatch,
        "state-sessions-nomatch",
        tr_const!("No session matches that"),
        Step { name: "sessions-clear-search", label: CLEAR_SEARCH, icon: assets::CLOSE, does: Does::Door("session-filter-clear"), tip: None },
    ),
    without(Empty::SessionsArchived, "state-sessions-archived", tr_const!("Every session here is archived")),
    without(Empty::SessionsArchivedOrUntitled, "state-sessions-archived", tr_const!("Every session here is archived or has no title")),
    with(
        Empty::FilesNothing,
        "state-files-empty",
        tr_const!("Nothing here yet"),
        Step { name: "files-empty-new-file", label: tr_const!("New file"), icon: assets::FILE_PLUS, does: Does::Door("panel-new-file"), tip: None },
    ),
    with(
        Empty::FilesNoMatch,
        "state-files-nomatch",
        tr_const!("No file matches \u{201c}{query}\u{201d}"),
        Step { name: "files-clear-search", label: CLEAR_SEARCH, icon: assets::CLOSE, does: Does::Door("files-search-clear"), tip: None },
    ),
    without(Empty::FilesNothingElsewhere, "state-files-empty", tr_const!("Nothing here yet")),
    with(Empty::FilesShut, "state-files-empty", tr_const!("The folder did not open"), Step { name: "files-go-to-project", ..GO_TO_PROJECT }),
    with(Empty::FilesNoFolder, "state-files-nofolder", tr_const!("Open a folder to see its files"), Step { name: "files-go-to-project", ..GO_TO_PROJECT }),
    with(Empty::FilesGone, "state-files-gone", tr_const!("The folder is not there any more"), Step { name: "files-go-to-project", ..GO_TO_PROJECT }),
    with(Empty::ChangesNothing, "state-changes-empty", tr_const!("No changes"), Step { name: "changes-new-thread", ..NEW_THREAD }),
    with(Empty::ChangesOnBranch, "state-changes-empty", tr_const!("No changes on {name}"), Step { name: "changes-new-thread", ..NEW_THREAD }),
    with(
        Empty::ChangesNoMatch,
        "state-changes-filtered",
        tr_const!("No file matches the filter"),
        Step { name: "changes-reset-filter", label: tr_const!("Reset filter"), icon: assets::CLOSE, does: Does::Door("changes-filter-reset"), tip: None },
    ),
    with(Empty::ChangesGone, "state-changes-gone", tr_const!("The folder is not there any more"), Step { name: "changes-go-to-project", ..GO_TO_PROJECT }),
    with(Empty::ChangesNoFolder, "state-changes-nofolder", tr_const!("Open a folder to see what has changed"), Step { name: "changes-go-to-project", ..GO_TO_PROJECT }),
    with(
        Empty::ChangesNoRepository,
        "state-changes-empty",
        tr_const!("Not in a git repository"),
        Step { name: "changes-git-init", label: tr_const!("Start a git repository"), icon: assets::GIT_BRANCH, does: Does::Alone, tip: Some(REPOSITORY_TIP) },
    ),
    with(
        Empty::ChangesNoRepositoryAsked,
        "state-changes-empty",
        tr_const!("A git repository will start in {folder}"),
        Step { name: "changes-git-init", label: tr_const!("Sure? Start it here"), icon: assets::GIT_BRANCH, does: Does::Alone, tip: Some(REPOSITORY_TIP) },
    ),
    with(
        Empty::ChangesNoProject,
        "state-changes-empty",
        tr_const!("Not in a git repository"),
        Step { name: "changes-go-to-project", tip: Some(NOT_A_PROJECT_TIP), ..GO_TO_PROJECT },
    ),
    without(Empty::ChangesElsewhere, "state-changes-empty", tr_const!("Not in a git repository: run git init in this folder")),
    with(
        Empty::PaletteNoMatch,
        "state-palette-empty",
        tr_const!("Nothing matches"),
        Step { name: "palette-clear-search", label: CLEAR_SEARCH, icon: assets::CLOSE, does: Does::Door("palette-clear"), tip: None },
    ),
    with(
        Empty::ThreadNoAgent,
        "chat-agentless",
        tr_const!("No agent found on this Mac"),
        Step { name: "chat-add-agent", label: tr_const!("Add an agent\u{2026}"), icon: assets::PLUS, does: Does::Door("chat-agent-add"), tip: None },
    ),
    with(Empty::SessionsNoFolder, "state-sessions-nofolder", tr_const!("Open a folder to see its sessions"), Step { name: "sessions-go-to-project", ..GO_TO_PROJECT }),
];

/// The pair of a place. Every place has one (the test of this file counts them), so the first pair is only what a place that was left out would be shown: a wrong sentence, and never the end of a
/// session.
pub(crate) fn pair(state: Empty) -> &'static Pair {
    PAIRS.iter().find(|pair| pair.state == state).unwrap_or(&PAIRS[0])
}

/// The most graphemes of a name (the words searched for, a branch, a folder) that a sentence holds. A longer one is cut in its middle (`graphemes::middle`), so that the name stands whole on a
/// line of the narrowest panel, in a language whose words are long too, and is never torn at a letter by the wrap.
const NAME_MOST: usize = 32;

impl Pair {
    /// The sentence in the language of the window, with the names it holds put in (`("query", &words)`), each name cut in its middle where it is longer than `NAME_MOST`.
    pub(crate) fn said(&self, names: &[(&str, &dyn std::fmt::Display)]) -> String {
        let short: Vec<(&str, String)> = names.iter().map(|(hole, name)| (*hole, crate::graphemes::middle(&name.to_string(), NAME_MOST))).collect();
        let held: Vec<(&str, &dyn std::fmt::Display)> = short.iter().map(|(hole, name)| (*hole, name as &dyn std::fmt::Display)).collect();
        crate::i18n::told(self.says, &[], &held)
    }

    /// The key that does what the action does, as the window writes it (`⌥⌘N`, on a PC `Ctrl+Alt+N`), where the action is a command that has one.
    pub(crate) fn keys(&self) -> Option<&'static str> {
        match self.step?.does {
            Does::Command(command) => command.key_id().and_then(crate::keymap::live::hint),
            Does::Door(_) | Does::Alone => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::{Path, PathBuf};

    /// The place at this place of the enum: a `match` with no catch-all, so that a place that is added to `Empty` is a compile error here until it is listed, and so is its pair below.
    const fn at(state: Empty) -> usize {
        match state {
            Empty::SessionsInProjects => 0,
            Empty::SessionsAnywhere => 1,
            Empty::SessionsInProject => 2,
            Empty::SessionsInFolder => 3,
            Empty::SessionsHere => 4,
            Empty::SessionsNoMatch => 5,
            Empty::SessionsArchived => 6,
            Empty::SessionsArchivedOrUntitled => 7,
            Empty::FilesNothing => 8,
            Empty::FilesNoMatch => 9,
            Empty::FilesNothingElsewhere => 10,
            Empty::FilesShut => 11,
            Empty::FilesNoFolder => 12,
            Empty::FilesGone => 13,
            Empty::ChangesNothing => 14,
            Empty::ChangesOnBranch => 15,
            Empty::ChangesNoMatch => 16,
            Empty::ChangesGone => 17,
            Empty::ChangesNoFolder => 18,
            Empty::ChangesNoRepository => 19,
            Empty::ChangesNoRepositoryAsked => 20,
            Empty::ChangesNoProject => 21,
            Empty::ChangesElsewhere => 22,
            Empty::PaletteNoMatch => 23,
            Empty::ThreadNoAgent => 24,
            Empty::SessionsNoFolder => 25,
        }
    }

    /// The places that have no action, each with its reason. A place that gets an action leaves this list, and a place is never added to it to let a sentence stand with nothing under it.
    const WORDS_ONLY: &[(Empty, &str)] = &[
        (Empty::SessionsArchived, "the row of the archived sessions stands under it and opens them"),
        (Empty::SessionsArchivedOrUntitled, "the rows of the archived sessions and of those with no title stand under it and open them"),
        (Empty::FilesNothingElsewhere, "the folder is on another computer, where a file is not made from this window"),
        (Empty::ChangesElsewhere, "the folder is on another computer, where nothing of this window can start a repository"),
    ];

    /// The places whose chip is the same button as the chip of another place, a step further: it has the name of that chip and says its question in other words.
    const ASKS_AGAIN: &[Empty] = &[Empty::ChangesNoRepositoryAsked];

    /// The places whose action is the only way to what it does (no key, no row of the palette, no other control). The list only shrinks: a row of the palette for each is what takes it off.
    const ALONE: &[Empty] = &[Empty::ChangesNoRepository, Empty::ChangesNoRepositoryAsked];

    /// Every `.rs` file of the sources that is not a test and not this one, with its text.
    fn sources() -> Vec<(PathBuf, String)> {
        fn walk(dir: &Path, found: &mut Vec<PathBuf>) {
            let Ok(entries) = std::fs::read_dir(dir) else { return };
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_dir() {
                    walk(&path, found);
                } else if path.extension().is_some_and(|ext| ext == "rs") {
                    found.push(path);
                }
            }
        }
        let mut files = Vec::new();
        walk(&crate::testkit::tree::root().join("src"), &mut files);
        files.sort();
        files
            .into_iter()
            .filter(|path| !path.ends_with("empty_steps.rs") && !path.to_string_lossy().ends_with("_tests.rs"))
            .filter_map(|path| std::fs::read_to_string(&path).ok().map(|text| (path, text)))
            .collect()
    }

    #[test]
    fn every_place_has_one_pair_and_the_pairs_stand_in_the_order_of_the_places() {
        assert_eq!(PAIRS.len(), 26, "a place of `Empty` and its pair are added together");
        for (ix, pair) in PAIRS.iter().enumerate() {
            assert_eq!(at(pair.state), ix, "{:?} stands at {ix} of the table", pair.state);
            assert_eq!(self::pair(pair.state).says, pair.says, "{:?}: the pair that is asked for is the one in its place", pair.state);
        }
    }

    #[test]
    fn what_a_chip_does_is_a_command_with_its_key_or_a_control_that_exists_or_is_listed_as_the_only_way() {
        let sources = sources();
        let mut alone = Vec::new();
        for pair in PAIRS {
            let Some(step) = pair.step else { continue };
            assert!(!step.name.is_empty() && !step.label.is_empty(), "{:?}: the chip is named and has words", pair.state);
            match step.does {
                Does::Command(command) => {
                    assert!(Command::ALL.contains(&command), "{:?}: {command:?} is not a row of the palette", pair.state);
                    if let Some(id) = command.key_id() {
                        let row = crate::keymap::table::row_of(id).unwrap_or_else(|| panic!("{:?}: no row of the keymap is called {id}", pair.state));
                        assert!(!row.default_chords().is_empty(), "{:?}: the row {id} has no chord, so the chip shows no key for what has one", pair.state);
                    }
                }
                Does::Door(name) => {
                    let quoted = format!("\"{name}\"");
                    assert!(sources.iter().any(|(_, text)| text.contains(&quoted)), "{:?}: no control of the window is called {name}", pair.state);
                }
                Does::Alone => alone.push(pair.state),
            }
        }
        assert_eq!(alone, ALONE, "the places whose chip is the only way to what it does");
    }

    #[test]
    fn a_place_with_nothing_to_press_says_why_and_those_places_are_the_known_few() {
        let bare: Vec<Empty> = PAIRS.iter().filter(|pair| pair.step.is_none()).map(|pair| pair.state).collect();
        let listed: Vec<Empty> = WORDS_ONLY.iter().map(|(state, _)| *state).collect();
        assert_eq!(bare, listed, "the places that say a sentence and offer nothing");
        for (state, why) in WORDS_ONLY {
            assert!(!why.is_empty(), "{state:?}: a place with no action says why");
        }
    }

    #[test]
    fn one_name_of_a_chip_is_one_thing_wherever_it_is_drawn() {
        for pair in PAIRS {
            let Some(step) = pair.step else { continue };
            for (other, chip) in PAIRS.iter().filter_map(|other| other.step.map(|step| (other, step))).filter(|(_, chip)| chip.name == step.name) {
                assert_eq!((chip.icon, chip.does), (step.icon, step.does), "{} is {:?} here and {:?} in {:?}", step.name, step.does, chip.does, other.state);
                if !ASKS_AGAIN.contains(&pair.state) && !ASKS_AGAIN.contains(&other.state) {
                    assert_eq!(chip.label, step.label, "{} says {:?} here and {:?} in {:?}", step.name, step.label, chip.label, other.state);
                }
            }
        }
    }

    #[test]
    fn a_long_name_in_a_sentence_is_cut_in_its_middle_and_a_short_one_is_kept_whole() {
        let long = "feature/make-the-parser-keep-going-after-an-error-and-then-some-more";
        let said = pair(Empty::ChangesOnBranch).said(&[("name", &long)]);
        let name: String = said.chars().skip_while(|ch| *ch != 'f').collect();
        assert!(name.chars().count() <= NAME_MOST, "the name is cut to the most that a sentence holds: {said}");
        assert!(name.starts_with("feature/") && name.ends_with("some-more") && name.contains('\u{2026}'), "both ends of the name stay and the middle is marked: {said}");
        let said = pair(Empty::ChangesOnBranch).said(&[("name", &"main")]);
        assert!(said.ends_with("main") && !said.contains('\u{2026}'), "a name that fits is kept whole: {said}");
    }

    #[test]
    fn the_names_in_a_sentence_are_filled_and_nothing_else_is_left_in_braces() {
        let (query, name, folder) = ("zz9", "feature-x", "/work/alpha");
        let names: [(&str, &dyn std::fmt::Display); 3] = [("query", &query), ("name", &name), ("folder", &folder)];
        for pair in PAIRS {
            let said = pair.said(&names);
            assert!(!said.contains('{') && !said.contains('}'), "{:?}: a hole is left in {said:?}", pair.state);
            assert_eq!(said.contains(query), pair.says.contains("{query}"), "{:?}", pair.state);
            assert_eq!(said.contains(name), pair.says.contains("{name}"), "{:?}", pair.state);
            assert_eq!(said.contains(folder), pair.says.contains("{folder}"), "{:?}", pair.state);
        }
    }
}
