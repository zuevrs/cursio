//! The rule that opens the Agents `More` (`catalogue_page::more::more_is_set`, the Agents arm of `advanced_set`): a row inside that is not as it
//! starts opens the fold when the page is, one case for each row, and nothing else does. The file is read the way a person writes it.

use super::*;

/// Whether the fold of the page opens for what this file says.
fn opens(file: &str) -> bool {
    let config = Config::parse(file).unwrap_or_else(|error| panic!("{file:?} is a file: {error}"));
    advanced_set(Page::Agents, &config, false) == [ADVANCED_AGENTS]
}

/// Every row that `More` has a state of, as a file would move it, with the row it is. Mended to the new fact: `Let agents bring a tab to the front` and `Agents may start agents` hold for every
/// agent and stand in the card of the page above the fold, so a file that moves them opens nothing (the card is never behind a line).
const MOVED: [(&str, &str); 27] = [
    ("Programs to follow", "agent_programs = [\"my-agent\"]"),
    ("Agents in the palette", "[[agents]]\nname = \"mine\"\ncommand = \"mine --go\""),
    ("Keep a checkpoint at each turn", "checkpoints = false"),
    ("Checkpoint limits, the files", "checkpoints_max_files = 1000"),
    ("Checkpoint limits, the size", "checkpoints_max_mib = 64"),
    // Mended to the new fact (his A1163d): `Show thinking`, `Calls in a Thread` and `Hide calls` are the one choice `What a Thread shows`, which still reads the two older keys beside its own.
    ("What a Thread shows, by the older key of the thoughts", "show_thoughts = false"),
    ("What a Thread shows, by the older key of the calls left out", "hide_calls = \"worked\""),
    ("What a Thread shows", "thread_calls = \"answers\""),
    ("New message at the top", "new_page = false"),
    ("Let idle Threads sleep", "thread_sleep = \"off\""),
    ("Carry on agents after a restart", "resume_agents = false"),
    // The key is off until it is said, so `true` is the word that moves it (the row stood on the About page until b4532).
    ("Press Return for me when I update an agent", "agent_update_return = true"),
    ("Fence OpenCode, omp and Pi", "fence_agents = true"),
    ("Draw visuals in replies", "draw_visuals = true"),
    ("Thread text size", "thread_text = \"large\""),
    ("Diff view", "diff_view = \"split\""),
    ("Suggest next message", "suggest_next = false"),
    ("Pin the message at the top", "sticky_prompt = false"),
    ("Pin the to-dos at the top", "sticky_todos = false"),
    ("Show the windows the agent looks at", "computer_card = false"),
    ("Show tips in a new Thread", "show_tips = false"),
    // A unit test is no person's own window, where the key is off until it is said: `true` is the word that moves it here (`window_tests/scratch_threads_switch.rs` says both ends in the window of a person).
    ("Folder for a Thread with no project", "scratch_threads = true"),
    ("Show the status bar in a Thread", "show_status_bar = false"),
    // The key is off until it is said, so `true` is the word that moves it.
    ("Check spelling while typing", "spell_check = true"),
    ("Levels down", "[orchestration]\nmax_depth = 2"),
    ("Agents each", "[orchestration]\nmax_children = 3"),
    ("Agents each, in one table with the others", "[orchestration]\nenabled = true\nmax_depth = 1\nmax_children = 12"),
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
    "new_page = true",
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
];

#[test]
fn the_more_of_the_agents_page_opens_for_each_row_in_it_that_is_not_as_it_starts() {
    for (row, file) in MOVED {
        assert!(opens(file), "{row} is not as it starts ({file:?}) and More stays shut");
    }
}

#[test]
fn the_more_of_the_agents_page_stays_shut_for_a_file_that_says_nothing_or_says_what_is_so_already() {
    for file in SAID {
        assert!(!opens(file), "{file:?} moves nothing and More opens");
    }
    assert!(advanced_set(Page::Agents, &Config::default(), false).is_empty());
}

#[test]
fn the_note_at_a_session_start_does_not_open_it_because_a_switch_outside_the_fold_writes_it() {
    // The Set up switch of an agent's row leaves `tell_agents = true` in the file: the fold must not open under the hand that pressed there.
    assert!(!opens("tell_agents = true"), "the note is not a reason to open More");
    // With a real reason beside it the fold opens all the same, and one reason is enough.
    assert!(opens("tell_agents = true\nnew_page = false"));
}

#[test]
fn what_is_set_in_more_opens_no_fold_of_another_page_and_the_other_pages_settings_do_not_open_it() {
    // The keys that stand alone in a file, all of them moved at once.
    let all: String = MOVED.iter().map(|(_, file)| *file).filter(|file| !file.starts_with('[')).collect::<Vec<_>>().join("\n");
    let config = Config::parse(&all).unwrap();
    assert!(advanced_set(Page::Agents, &config, false) == [ADVANCED_AGENTS], "the keys together open it, named once");
    for page in Page::ALL.into_iter().filter(|page| *page != Page::Agents) {
        assert!(advanced_set(page, &config, false).is_empty(), "{} opens a fold for what is set in the Agents More", page.title());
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
