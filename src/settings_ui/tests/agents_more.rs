//! The rule that opens the fold of the Agents page (`catalogue_page::more::more_is_set`, the Agents arm of `advanced_set`): the fold of the tab Connections holds the agents of a person's own, and one of them
//! that is set opens it, one case for each row; the rows of the tabs Thread and Workers & access are never behind a fold, and nothing else opens it. The file is read the way a person writes it.

use super::*;

/// Whether the fold of the page opens for what this file says.
fn opens(file: &str) -> bool {
    let config = Config::parse(file).unwrap_or_else(|error| panic!("{file:?} is a file: {error}"));
    advanced_set(Page::Agents, &config, false) == [ADVANCED_AGENTS]
}

/// What the fold of the tab Connections has a state of, as a file would move it, with the row it is: the agents of a person's own. Mended to the NEW fact: the rows that stood in this fold (what a Thread
/// shows, how a message is sent, the checkpoints, the helpers and the rest) are on the tabs Thread and Workers & access, which have no fold, so they are never behind a line and open nothing (`MOVED_OUT`).
const MOVED: [(&str, &str); 2] =
    [("Extra agent programs", "agent_programs = [\"my-agent\"]"), ("Agents in the palette", "[[agents]]\nname = \"mine\"\ncommand = \"mine --go\"")];

/// The rows that left the fold for a tab of their own, as a file would move each: the page has them in view at once, so none of them opens a fold.
const MOVED_OUT: [(&str, &str); 22] = [
    ("Keep checkpoints", "checkpoints = false"),
    // Mended to the new fact (his A1163d): `Show thinking`, `Calls in a Thread` and `Hide calls` are the one choice `What a Thread shows`, which still reads the two older keys beside its own.
    ("What a Thread shows, by the older key of the thoughts", "show_thoughts = false"),
    ("What a Thread shows, by the older key of the calls left out", "hide_calls = \"worked\""),
    ("Thread detail", "thread_calls = \"answers\""),
    ("Idle tabs sleep", "thread_sleep = \"off\""),
    ("Resume agents", "resume_agents = false"),
    // The key is off until it is said, so `true` is the word that moves it (the row stood on the About page until b4532).
    ("Run update lines", "agent_update_return = true"),
    ("Fence agents", "fence_agents = true"),
    ("Draw visuals", "draw_visuals = true"),
    ("Thread text size", "thread_text = \"large\""),
    ("Diff view", "diff_view = \"split\""),
    ("Suggest next message", "suggest_next = false"),
    ("Pin message", "sticky_prompt = false"),
    ("Pin to-dos", "sticky_todos = false"),
    ("Computer windows", "computer_card = false"),
    ("Show tips", "show_tips = false"),
    // A unit test is no person's own window, where the key is off until it is said: `true` is the word that moves it here (`window_tests/scratch_threads_switch.rs` says both ends in the window of a person).
    ("Scratch folder", "scratch_threads = true"),
    ("Status bar", "show_status_bar = false"),
    // The key is off until it is said, so `true` is the word that moves it.
    ("Check spelling", "spell_check = true"),
    ("Worker depth", "[orchestration]\nmax_depth = 2"),
    ("Workers per agent", "[orchestration]\nmax_children = 3"),
    ("Workers per agent, in one table with the others", "[orchestration]\nenabled = true\nmax_depth = 1\nmax_children = 12"),
];

/// What a file says when it says what is already so, in as many words: not a change.
const SAID: [&str; 20] = [
    "",
    "diff_view = \"unified\"",
    "thread_text = \"normal\"",
    "suggest_next = true",
    "sticky_prompt = true",
    "sticky_todos = true",
    "computer_card = true",
    "show_thoughts = true",
    "hide_calls = \"none\"",
    "thread_sleep = \"30m\"",
    "checkpoints = true",
    "resume_agents = true\nagents_may_focus = false",
    "draw_visuals = false",
    "fence_agents = false",
    "show_tips = true",
    "show_status_bar = true",
    "spell_check = false",
    "agent_update_return = false",
    "[orchestration]\nenabled = true\nmax_depth = 1\nmax_children = 6",
    // Mended to the NEW fact: the limits of the checkpoints are said in the words of the switch and are no row of their own, so a limit that was moved opens nothing.
    "checkpoints_max_files = 1000\ncheckpoints_max_mib = 64",
];

#[test]
fn the_fold_of_the_connections_tab_opens_for_each_row_in_it_that_is_not_as_it_starts() {
    for (row, file) in MOVED {
        assert!(opens(file), "{row} is not as it starts ({file:?}) and the fold stays shut");
    }
}

#[test]
fn the_fold_of_the_connections_tab_stays_shut_for_a_file_that_says_nothing_or_says_what_is_so_already() {
    for file in SAID {
        assert!(!opens(file), "{file:?} moves nothing and the fold opens");
    }
    assert!(advanced_set(Page::Agents, &Config::default(), false).is_empty());
}

#[test]
fn a_row_that_stands_on_the_thread_or_the_workers_tab_opens_no_fold_because_no_fold_holds_it() {
    for (row, file) in MOVED_OUT {
        assert!(!opens(file), "{row} ({file:?}) is in view on its tab and the fold opens for it");
    }
}

#[test]
fn the_note_at_a_session_start_does_not_open_it_because_a_switch_outside_the_fold_writes_it() {
    // The Set up switch of an agent's row leaves `tell_agents = true` in the file: the fold must not open under the hand that pressed there.
    assert!(!opens("tell_agents = true"), "the note is not a reason to open the fold");
    // With a real reason beside it the fold opens all the same, and one reason is enough.
    assert!(opens("tell_agents = true\nagent_programs = [\"my-agent\"]"));
}

#[test]
fn what_is_set_in_the_fold_opens_no_fold_of_another_page_and_the_other_pages_settings_do_not_open_it() {
    // The keys that stand alone in a file, all of them moved at once.
    let all: String = MOVED.iter().map(|(_, file)| *file).filter(|file| !file.starts_with('[')).collect::<Vec<_>>().join("\n");
    let config = Config::parse(&all).unwrap();
    assert!(advanced_set(Page::Agents, &config, false) == [ADVANCED_AGENTS], "the keys together open it, named once");
    for page in Page::ALL.into_iter().filter(|page| *page != Page::Agents) {
        assert!(advanced_set(page, &config, false).is_empty(), "{} opens a fold for what is set in the Agents fold", page.title());
    }
    // And what the other pages' folds are about leaves the Agents fold shut.
    let elsewhere = Config::parse("browser_panel = \"manual\"\n[terminal]\nhistory_file = \"~/.cache/zsh/history\"").unwrap();
    assert!(advanced_set(Page::Agents, &elsewhere, true).is_empty());
}

/// Each of the seven words of `What a Thread shows` has a sentence of its own under the title, and no two say the same: the row says what the word that stands does.
#[test]
fn each_word_of_what_a_thread_shows_says_its_own_sentence() {
    use crate::config::ThreadCalls::*;
    let said: Vec<&str> = [Answers, Quiet, NoThinking, Grouped, Every, DiffFocus, Detailed].into_iter().map(crate::settings_ui::catalogue_page::more::thread_shows_says).collect();
    for (at, one) in said.iter().enumerate() {
        assert!(!one.is_empty(), "word {at} says something");
        assert!(said.iter().enumerate().all(|(other, text)| other == at || text != one), "no two words say the same: {said:?}");
    }
}
