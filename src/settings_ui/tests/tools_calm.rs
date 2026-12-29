//! The calm Tools page (the owner's choice A of `design6_settings_calm`, built by `build6_settings_pages2`), the parts that need no window:
//! the three levels' sentences against what each level gives, the state of an agent's row (its word, its one step, whether the tools
//! can be taken away) and the words that find the Threads' row. One test for each promise, named for it.

use super::tools_page::{LEVELS, Level, Stands, level_name, level_of, stands_of};
use super::*;
use crate::mcp::{Group, Options};
use mcp_setup::Standing;

/// What each level's `Options::can` said when its sentence was written. A change of `can` (a power that a level gains, a word that is
/// said another way) fails the first test below, and the sentence of the level is read again before this table is changed.
const CAN: [(config::ToolsSet, &str); 3] = [
    (
        config::ToolsSet::Panes,
        "run agents in Cursio's panes, use Cursio's browser and read the project's files and git state, and start and archive tasks",
    ),
    (config::ToolsSet::Look, "read Cursio's panes, look at what Cursio's browser shows and read the project's files and git state"),
    (
        config::ToolsSet::Screen,
        "run agents in Cursio's panes, use Cursio's browser, see and work any window, read the project's files and git state, and start and \
         archive tasks and commit, push and open pull requests",
    ),
];

/// MENDED to the new words of the three sentences (the cut of the Tools page): the phrases are the ones the shorter sentences say, and the test still holds that a sentence tells every power of its level and none it has not.
/// What a sentence has to say for a group of tools that its level gives: phrases of it, as it is written for a level that acts
/// (`read_only` false) or one that only reads. A group that is added to `Group` has no arm here until someone decides how a sentence
/// tells of it, which is the point of a match with no `_`.
fn witnesses(group: Group, read_only: bool) -> &'static [&'static str] {
    match (group, read_only) {
        (Group::Panes, false) => &["run commands in panes"],
        (Group::Panes, true) => &["what a pane"],
        (Group::Browser, false) => &["use the browser"],
        (Group::Browser, true) => &["the browser shows"],
        (Group::Project, false) => &["read project files", "start and archive tasks"],
        (Group::Project, true) => &["your project\u{2019}s files"],
        (Group::Publish, false) => &["commit, push and pull requests"],
        (Group::Publish, true) => &["checks of a pull request"],
        (Group::Screen, false) => &["any window"],
        (Group::Screen, true) => &["any window"],
        // What plugins declare is the user's own, and `can` says nothing of it unless it is all there is.
        (Group::Plugins, _) => &[],
    }
}

/// The groups that a level's sentence says it gives: those whose phrases it has, with what it takes from the level it says it has
/// everything of (a sentence that begins with the title of that level, `Panes and browser, and ...`).
fn said_groups(level: &Level) -> Vec<Group> {
    let read_only = level.set.options().read_only;
    let text = level.what.to_lowercase();
    let mut said: Vec<Group> = Group::ALL.into_iter().filter(|group| witnesses(*group, read_only).iter().all(|phrase| text.contains(phrase))).collect();
    if let Some(other) = LEVELS.iter().find(|other| level.what.starts_with(other.title)) {
        assert_eq!(other.set.options().read_only, read_only, "{}: everything in a level of the other kind", level.title);
        for group in said_groups(other) {
            if !said.contains(&group) {
                said.push(group);
            }
        }
    }
    // In the order of `Group::ALL`, and only of the groups that a sentence can tell of.
    Group::ALL.into_iter().filter(|group| said.contains(group) && !witnesses(*group, read_only).is_empty()).collect()
}

#[test]
fn what_each_level_can_do_is_what_its_sentence_was_written_for() {
    for (set, said) in CAN {
        assert_eq!(
            set.options().can(),
            said,
            "{}: what an agent at this level can do has changed. Read its sentence on the Tools page (`tools_page::LEVELS`) against it, say \
             what is new, and only then change `CAN`",
            level_name(set)
        );
    }
    assert_eq!(CAN.map(|(set, _)| set), LEVELS.map(|level| level.set), "the three levels, in the order of the page");
}

#[test]
fn each_level_sentence_says_every_power_the_level_gives_and_none_that_it_does_not() {
    for level in &LEVELS {
        let options = level.set.options();
        let given: Vec<Group> =
            Group::ALL.into_iter().filter(|group| options.groups.contains(group) && !witnesses(*group, options.read_only).is_empty()).collect();
        assert_eq!(
            said_groups(level),
            given,
            "{}: the sentence on the page and the tools that the level gives have to be the same set:\n{}",
            level.title,
            level.what
        );
        // A level that only reads says so, and no other does.
        assert_eq!(level.what.starts_with("Only read"), options.read_only, "{}: {}", level.title, level.what);
    }
}

#[test]
fn a_group_that_is_not_in_a_level_stays_out_of_its_sentence() {
    // The levels differ by what they leave out as much as by what they have: the first two never say the screen or publishing.
    for level in LEVELS.iter().filter(|level| level.set != config::ToolsSet::Screen) {
        let text = level.what.to_lowercase();
        for leaked in ["any window", "pull request", "commit"] {
            assert!(!text.contains(leaked), "{} says {leaked:?}, which its level does not give: {}", level.title, level.what);
        }
    }
}

#[test]
fn a_sentence_of_a_level_is_one_line_of_a_calm_hint_on_a_mac_and_on_a_pc() {
    // The page draws it on one line and cuts what is longer (`level_row`), so a sentence that a window of the narrowest width would cut is not written: the words are the longest a hint of a calm page has.
    for level in &LEVELS {
        for windows in [false, true] {
            let words = crate::os_words::system_words_as(windows, level.what);
            assert!(words.chars().count() <= calm::HINT_CHARS_MOST, "{} ({}): {} letters, at most {}: {words}", level.title, if windows { "a PC" } else { "a Mac" }, words.chars().count(), calm::HINT_CHARS_MOST);
        }
    }
}

#[test]
fn the_russian_sentence_of_a_level_is_one_line_of_a_calm_hint_too() {
    // A translation is longer than the English, so the row of each sentence is read from the table that the window reads: a longer one than a hint may be would be cut on a Russian window's page and come back
    // with the next translation. A sentence of a PC that has no row of its own is shown in English (the test above holds it); the ones that have are held here.
    let table = crate::testkit::tree::read("i18n/ru.tsv");
    let mut held = 0;
    for level in &LEVELS {
        for windows in [false, true] {
            let said = crate::os_words::system_words_as(windows, level.what);
            let Some(ru) = table.lines().filter_map(|line| line.split_once('\t')).find(|(english, _)| *english == said).map(|(_, rest)| rest.split('\t').next().unwrap_or_default()) else { continue };
            held += 1;
            assert!(ru.chars().count() <= calm::HINT_CHARS_MOST, "{}: {} letters in Russian, at most {}: {ru}", level.title, ru.chars().count(), calm::HINT_CHARS_MOST);
        }
    }
    assert!(held >= LEVELS.len(), "every sentence of a Mac has its row, so that none is missed by the loop above: {held}");
}

#[test]
fn the_rows_of_the_levels_are_named_as_the_segments_of_the_choice_were() {
    let probes: Vec<String> = LEVELS.iter().map(Level::probe).collect();
    assert_eq!(probes, ["tools-set-panes-and-browser", "tools-set-look-only", "tools-set-also-the-screen"]);
}

#[test]
fn a_level_is_known_by_what_it_starts_the_tools_with_and_a_set_of_ones_own_is_none_of_the_three() {
    for level in &LEVELS {
        assert_eq!(level_of(&level.set.options().words()), Some(level.set), "{}", level.title);
    }
    let own = Options::parse(&["--panes".to_string()]).expect("a set of its own").words();
    assert_eq!(level_of(&own), None);
    assert_eq!(level_name(config::ToolsSet::Screen), "Also the screen");
}

#[test]
fn an_agent_stands_where_the_page_says_by_what_its_own_list_has_and_the_word_the_step_and_the_take_follow() {
    let wanted = config::ToolsSet::Panes.options().words();
    let look = config::ToolsSet::Look.options().words();
    let table: Vec<(&str, Stands, &str, Option<&str>, bool)> = vec![
        ("busy", stands_of(true, &Standing::Absent, true, &wanted), "Working\u{2026}", None, false),
        ("busy and not here", stands_of(false, &Standing::Absent, true, &wanted), "Working\u{2026}", None, false),
        ("not here", stands_of(false, &Standing::Current(wanted.clone()), false, &wanted), "Not installed", None, false),
        ("none", stands_of(true, &Standing::Absent, false, &wanted), "No tools", Some("Give"), false),
        ("the level chosen", stands_of(true, &Standing::Current(wanted.clone()), false, &wanted), "Has tools", None, true),
        ("another level", stands_of(true, &Standing::Current(look.clone()), false, &wanted), "Other level", Some("Update"), true),
        (
            "a list that starts another cursio",
            stands_of(true, &Standing::Elsewhere { command: "/old/cursio".into(), gone: true }, false, &wanted),
            "Points elsewhere",
            Some("Update"),
            true,
        ),
        ("a list that cannot be read", stands_of(true, &Standing::Broken("no such file".into()), false, &wanted), "Cannot read its list", None, false),
    ];
    for (what, stands, word, step, take) in table {
        assert_eq!((stands.word(), stands.step(), stands.can_take()), (word, step, take), "{what}: {stands:?}");
    }
    // The chosen level decides which of the two lists is the one it has: the same list is the level chosen for one and another for the other.
    assert_eq!(stands_of(true, &Standing::Current(look.clone()), false, &look), Stands::Holds(look.clone()));
}

#[test]
fn what_is_said_behind_a_row_names_the_levels_and_what_an_agent_can_do_with_what_it_has() {
    let panes = config::ToolsSet::Panes;
    let (wanted, look) = (panes.options().words(), config::ToolsSet::Look.options().words());
    let holds = stands_of(true, &Standing::Current(wanted.clone()), false, &wanted);
    assert_eq!(holds.sentence(panes), "It has the tools at \u{201c}Panes and browser\u{201d}.");
    assert_eq!(holds.can_line(panes), Some(format!("It can {}.", panes.options().can())));

    let other = stands_of(true, &Standing::Current(look.clone()), false, &wanted);
    assert_eq!(other.sentence(panes), "It has \u{201c}Look only\u{201d}; you chose \u{201c}Panes and browser\u{201d}. Update gives it the one you chose.");
    assert_eq!(other.can_line(panes), Some(format!("It can {}.", config::ToolsSet::Look.options().can())), "what it can do is what IT has");

    let own = stands_of(true, &Standing::Current(vec!["--panes".into()]), false, &wanted);
    assert_eq!(own.sentence(panes), "It has a set of its own; you chose \u{201c}Panes and browser\u{201d}. Update gives it that one.");

    let none = stands_of(true, &Standing::Absent, false, &wanted);
    assert_eq!(none.sentence(panes), "It cannot use Cursio yet. Give puts the tools on its own list.");
    assert!(none.can_line(panes).is_some_and(|line| line.starts_with("At \u{201c}Panes and browser\u{201d} it could ")), "{:?}", none.can_line(panes));

    let gone = stands_of(true, &Standing::Elsewhere { command: "/old/cursio".into(), gone: true }, false, &wanted);
    assert_eq!(gone.sentence(panes), "Its tools start a Cursio that is not there any more.");
    assert_eq!(gone.can_line(panes), Some("It starts /old/cursio.".to_string()));
    let other_cursio = stands_of(true, &Standing::Elsewhere { command: "/other/cursio".into(), gone: false }, false, &wanted);
    assert_eq!(other_cursio.sentence(panes), "Its tools start a different Cursio than this one.");

    let broken = stands_of(true, &Standing::Broken("its list is not valid JSON".into()), false, &wanted);
    assert_eq!(broken.sentence(panes), "its list is not valid JSON");
    assert_eq!(broken.can_line(panes), None);
    assert_eq!(stands_of(false, &Standing::Absent, false, &wanted).can_line(panes), None);
}

#[test]
fn the_words_that_find_the_card_of_the_list_have_every_word_of_the_threads_row_and_the_welcomes_word_for_the_tools() {
    // The row of the Threads is not a row of the page's own (the list is one card), so a search finds the card by the row's name.
    let words = page_words::AGENTS_WITH_THE_TOOLS_WORDS;
    for word in mcp_setup::TOOLS_FOR_THREADS.to_lowercase().split_whitespace() {
        assert!(words.split_whitespace().any(|known| known == word), "{word:?} is in the name of the row ({}) and not in the words of its card", mcp_setup::TOOLS_FOR_THREADS);
    }
    assert!(words.split_whitespace().any(|known| known == "cockpit"), "the Welcome's own word for the tools finds it");
    assert_eq!(mcp_setup::TOOLS_FOR_THREADS, "Threads in Cursio");
    assert!(page_words::TOOLS_FOUND_AT_START.contains("next Thread"));
    assert!(page_words::TOOLS_FOR_THREADS_ABOUT.contains("next Thread") && page_words::TOOLS_FOR_THREADS_ABOUT.contains("MCP servers"));
}
