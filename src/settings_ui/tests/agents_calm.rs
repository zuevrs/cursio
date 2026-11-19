//! The words of the calm Agents page (`build6_settings_agents`) as plain facts: the one sentence, the five state words and the one action
//! of each, the tooltips, the two quiet lines under the card and the titles of the fold. The words lint (`words_test`) sweeps the
//! literals of the page for the old words; this says how the new ones are written.

use super::*;
use crate::welcome::stand::Stand;
use catalogue_page::{more, rows};

/// Sentence case: a capital to begin each sentence, and after that only the names that keep one (Thread and Terminal are two of them).
fn sentence_case(text: &str) -> Result<(), String> {
    // `I` is the person's own word in `When I switch agent, carry` (build126): the pronoun is a capital wherever it stands.
    const NAMES: [&str; 8] = ["Cursio", "Thread", "Threads", "Terminal", "Undo", "Computers", "Mac", "I"];
    let mut begins = true;
    for word in text.split_whitespace() {
        let bare = word.trim_matches(|c: char| !c.is_alphanumeric());
        let Some(first) = bare.chars().next() else { continue };
        let capital = first.is_uppercase();
        if begins && !capital {
            return Err(format!("{word:?} begins a sentence and has no capital: {text}"));
        }
        if !begins && capital && !NAMES.contains(&bare) {
            return Err(format!("{word:?} has a capital in the middle of a sentence: {text}"));
        }
        begins = word.ends_with('.') || word.ends_with('!') || word.ends_with('?');
    }
    Ok(())
}

#[test]
fn what_the_page_says_is_in_sentence_case_with_thread_and_terminal_keeping_their_capitals() {
    // the calm Agents page (build6_settings_agents): every sentence, tooltip, button and title that the page has.
    let mut said: Vec<String> = vec![
        rows::SENTENCE,
        rows::SET_UP_TIP,
        rows::CHECK_TIP,
        rows::TAKE_OUT,
        rows::TAKE_OUT_SAYS,
        rows::HIDDEN_SAYS,
        rows::SHOWN_SAYS,
        rows::COMPUTERS_SAY,
        more::MORE_ABOUT,
        more::SHOW_THINKING,
        more::SHOW_THINKING_ABOUT,
        more::CALLS,
        more::CALLS_ABOUT,
        more::SWITCH_CARRIES,
        more::SWITCH_CARRIES_ABOUT,
        more::NEW_PAGE,
        more::NEW_PAGE_ABOUT,
        more::SEND_WITH,
        more::SEND_WHILE_WORKING,
        more::SEND_WHILE_WORKING_ABOUT,
        more::THREAD_WIDTH,
        more::THREAD_WIDTH_ABOUT,
        more::WRAP_CODE,
        more::WRAP_CODE_ABOUT,
        more::HIDE_CALLS,
        more::HIDE_CALLS_ABOUT,
        more::LET_SLEEP,
        more::LET_SLEEP_ABOUT,
        more::RESUME_AGENTS,
        more::RESUME_AGENTS_ABOUT,
        more::DRAW_VISUALS,
        more::DRAW_VISUALS_ABOUT,
        more::ADD_AGENT,
        more::PROGRAMS,
        more::PALETTE_AGENTS,
        catalogue_page::AGENT_LIST,
        "Start Thread",
        "Open homepage",
        "Make default",
        "Not the default",
        "Opens as a Thread, but it is not found on this Mac",
        "No Thread: it runs in a tab",
        // The open card in four groups: the labels, the two buttons that open a quiet block, and the help lines that are fixed words.
        "Use",
        "Account",
        "Setup",
        "About",
        "Details",
        "Hide details",
        "Show the command",
        "Hide the command",
        // The line `Sign in at a terminal: codex login` takes the small letter that `Install in a terminal` has: it is the place where a command is typed,
        // not the Terminal pane of the window, and its words are pinned by `card::tests` where the line is made.
        "Signs in with a key",
        "Star a model in a Thread to choose it here",
        rows::HEARD_SAYS,
        "Checking\u{2026}",
        "Setting up\u{2026}",
        "Taking out\u{2026}",
    ]
    .into_iter()
    .map(str::to_string)
    .collect();
    for stand in [Stand::Ready, Stand::OneStep, Stand::SignIn, Stand::NotInstalled, Stand::Failed, Stand::Update] {
        said.push(stand.word().to_string());
        said.extend(stand.action().map(str::to_string));
    }
    for step in [rows::Step::SetUp(welcome::Agent::Claude), rows::Step::SignIn, rows::Step::OpenInTab, rows::Step::Install, rows::Step::Check, rows::Step::Update("a line")] {
        said.push(step.label().to_string());
    }
    let wrong: Vec<String> = said.iter().filter_map(|text| sentence_case(text).err()).collect();
    assert!(wrong.is_empty(), "{wrong:#?}");
    // And the two forms of an agent are never written with a small letter.
    for text in &said {
        for word in text.split_whitespace().map(|word| word.trim_matches(|c: char| !c.is_alphanumeric())) {
            assert!(!matches!(word, "thread" | "threads" | "terminal"), "{text}");
        }
    }
}

#[test]
fn the_sentence_over_the_list_is_the_first_screens_without_its_promise_of_a_way_back() {
    // The first screen says "Cursio watches your agents to tell you when one needs you, and teaches them to use it." and then that
    // a way back is kept: the page keeps the first half, and the panel of a row has the way back (Take Cursio out of it).
    assert_eq!(rows::SENTENCE, "Cursio watches your agents to tell you when one needs you, and teaches them to use it.");
    assert!(rows::TAKE_OUT_SAYS.starts_with("Take-out removes only what Cursio added"), "{}", rows::TAKE_OUT_SAYS);
    assert_eq!(rows::TAKE_OUT, "Take Cursio out of it");
}

#[test]
fn the_two_quiet_lines_say_what_is_hidden_or_shown_and_where_the_agents_of_other_computers_are_set_up() {
    assert_eq!(rows::HIDDEN_SAYS, "Agents that are not installed here are hidden.");
    assert_eq!(rows::COMPUTERS_SAY, "Agents on another computer are set up from Computers.");
    // Each sentence has one button: Show or Hide, and Computers. Nothing else of the page is counted in a word.
    assert!(!rows::HIDDEN_SAYS.contains(char::is_numeric) && !rows::SHOWN_SAYS.contains(char::is_numeric), "no count of what is hidden");
}

#[test]
fn the_search_finds_the_list_by_each_state_word_and_each_action() {
    let words = catalogue_page::AGENT_LIST_WORDS;
    for stand in [Stand::Ready, Stand::OneStep, Stand::SignIn, Stand::NotInstalled, Stand::Failed] {
        for word in stand.plain().split(' ') {
            assert!(words.contains(word), "{word:?} of {:?} finds the list: {words}", stand.word());
        }
    }
    for action in ["set up", "sign in", "install", "check", "update", "newer version"] {
        assert!(words.contains(action), "{action:?} finds the list: {words}");
    }
}

#[test]
fn take_out_is_offered_and_explained_only_where_something_of_cursios_is_in_the_agent() {
    use agents_page::Setup;
    assert!(rows::takes_out(&Setup::On) && rows::takes_out(&Setup::Part(vec!["status"])));
    for nothing in [Setup::Off, Setup::Nothing, Setup::Left("a file of yours".to_string())] {
        assert!(!rows::takes_out(&nothing), "{nothing:?} has nothing of Cursio's to take out");
    }
}
