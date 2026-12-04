//! The rule that says a thought of Codex waits for the person (b822, `fix195` t3). Codex's adapter (`@agentclientprotocol/codex-acp` 2.5.0) sends no ask
//! for the question that its own tool puts to the person in Plan mode: only thoughts titled `Waiting for ...`, and the prompt does not end. The line at the
//! end of the Thread reads the last title of the last thought, and the card of Codex says whether it is one of those. The card had the four titles of the
//! first two runs word for word; a run that hung later titled its thoughts `Waiting for async answer`, `Waiting for answer` and `Waiting for an answer`, and
//! the line said `Working` for ever. The card now has the RULE: the title begins with `waiting for`, then comes at most two small words (`a`, `an`, `the`,
//! `your`, `async`, `user`) and then the word for what a person gives (`answer`, `response`, `input`, `reply`). The raw frames of the hung runs were not
//! kept (the tap does not see an adapter that `npx` runs), so no cause is claimed here for the hang: this is what the line says when the title is one of
//! these. What the line says and when is in `waits_for_person.rs`, and the window in `window_tests::live_waits`.

use super::waits_for_person::{thought, thread_of};
use crate::chat::Event;
use crate::chat_ui::live_line::{facts, waits_in};
use crate::vendors::VendorId;

fn waits(title: &str) -> bool {
    VendorId::Codex.spec().acp_quirks.waits_for_person(title)
}

/// The four titles of the first two real runs (C63), word for word, as the pins of the old list had them.
const FIRST_RUNS: [&str; 4] = ["Waiting for your response", "Waiting for your answer", "Waiting for user input", "Waiting for user response"];

/// The three titles of the run that hung (2026-11-04), word for word.
const THE_HUNG_RUN: [&str; 3] = ["Waiting for async answer", "Waiting for answer", "Waiting for an answer"];

#[test]
fn the_four_titles_of_the_first_runs_and_the_three_of_the_run_that_hung_all_wait() {
    for title in FIRST_RUNS.iter().chain(&THE_HUNG_RUN) {
        assert!(waits(title), "{title}");
        assert!(waits(&title.to_lowercase()) && waits(&title.to_uppercase()), "{title}: the case of the letters is not read");
        assert!(waits(&format!("  {title}  ")), "{title}: nor the spaces round it");
    }
}

#[test]
fn up_to_two_small_words_stand_between_waiting_for_and_the_word_for_what_a_person_gives() {
    for title in [
        "Waiting for response",
        "Waiting for input",
        "Waiting for reply",
        "Waiting for your reply",
        "Waiting for the answer",
        "Waiting for the user response",
        "Waiting for an async answer",
        "Waiting for the async response",
        "Waiting for your input",
        "waiting for user reply",
        // A mark at the end of the title is not a word, and the title may go on after the word for what a person gives.
        "Waiting for your answer.",
        "Waiting for your answer\u{2026}",
        "Waiting for your answer:",
        "Waiting for your answer to the question about the folder",
        "Waiting for your input on the plan",
        "Waiting for the answer from you",
        "Waiting for a response from the user",
        "Waiting   for   your   answer",
    ] {
        assert!(waits(title), "{title}");
    }
}

#[test]
fn what_a_machine_gives_and_a_wait_that_is_not_the_persons_is_not_a_thought_that_waits() {
    for title in [
        // The ones that the task names.
        "Waiting for tests",
        "Waiting for the build",
        "Waiting for the answer from the server",
        "Waiting for async job",
        // The same shapes with the other words, and a source that is a machine and not a person.
        "Waiting for the response from the API",
        "Waiting for input from the build",
        "Waiting for reply from the model",
        "Waiting for an async response from the tool",
        "Waiting for the async job to finish",
        "Waiting for async tasks",
        "Waiting for user",
        "Waiting for the",
        // More than two small words in front, or words that are not small ones.
        "Waiting for the async user answer",
        "Waiting for your own answer",
        // Not at the beginning, or not the phrase.
        "Not waiting for your answer",
        "Still waiting for your answer",
        "Waiting on your answer",
        "Wait for your answer",
        "Waitingfor your answer",
        "Waiting for-your answer",
        "Waiting",
        "Waiting for",
        "Checking the folder",
        "Planning the change",
        "",
        "   ",
    ] {
        assert!(!waits(title), "{title:?}");
    }
}

#[test]
fn no_other_card_has_a_rule_and_the_line_of_their_agents_never_says_that_they_wait() {
    for id in crate::testkit::vendors::all() {
        if *id != VendorId::Codex {
            for title in FIRST_RUNS.iter().chain(&THE_HUNG_RUN) {
                assert!(!id.spec().acp_quirks.waits_for_person(title), "{id:?}: nothing was seen of it, so the line says nothing of it ({title})");
            }
        }
    }
}

#[test]
fn a_thought_titled_waiting_for_async_answer_as_the_last_item_says_in_the_facts_that_the_agent_waits() {
    let rule = |title: &str| waits(title);
    for title in THE_HUNG_RUN {
        let items = [thought(&format!("\n\n**{title}**"))];
        assert!(waits_in(&items, rule), "{title}");
        let log = thread_of("Codex", vec![Event::Thought { text: "\n\n".into() }, Event::Thought { text: format!("**{title}**") }]);
        let told = facts(&log, false, None).expect("an agent at work has facts");
        assert!(told.waits, "{title}: {told:?}");
        // The same thoughts of an agent whose card has no rule say nothing, and so do they once the agent says anything else.
        let other = facts(&thread_of("Claude", vec![Event::Thought { text: format!("**{title}**") }]), false, None).expect("facts");
        assert!(!other.waits, "{title}");
        let mut more = vec![Event::Thought { text: format!("**{title}**") }];
        more.push(Event::Said { text: "I picked the second one.".into(), fresh: true });
        assert!(!facts(&thread_of("Codex", more), false, None).expect("facts").waits, "{title}");
    }
}
