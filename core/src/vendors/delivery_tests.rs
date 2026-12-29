//! The slice `delivery` of the cards (`vendors::delivery`) against what the code does: a card that says its agent is told by a start hook must have the hook that carries words, a card that
//! says the skill must have the folder the skill is linked into, a card that says nothing must have neither, and a card that names the system prompt of a Thread must be one of the two
//! whose adapter was tried with the field. The slice is the one place that says how each agent is reached, so a card that gains a way and forgets the slice fails here, and a slice that
//! promises a way the card does not have fails here too.

use super::delivery::{ExtensionWay, FlagWay, ScreenWay, ThreadWay};
use super::{VendorId, VendorSpec};
use crate::briefing::{Fact, Surface, fact_words};
use serde_json::{Value, json};

/// A report of the start of a session as the agent's own hook sends it, made from the words of the card (`hook_words`): the card names the event that begins a session. A card that names none
/// (an agent with no hook of ours) is given the common one, which no hook of it answers.
fn start_report(card: &VendorSpec) -> Value {
    let words = card.hook_words;
    match (words.session_start_event, words.session_start.first()) {
        (Some(start), _) => json!({"event": start}),
        (None, Some(name)) => json!({"hook_event_name": name}),
        (None, None) => json!({"hook_event_name": "SessionStart"}),
    }
}

/// What the hook prints for `card` at the start of a session in a pane when the note to say is `note`; `None` where the agent's own way takes nothing.
fn reply_of(card: &VendorSpec, note: &str) -> Option<String> {
    crate::hooks::session_start_note_reply(card.key, Some(&start_report(card)), true, || Some(note.to_string()))
}

#[test]
fn a_card_that_says_start_hook_has_a_hook_that_carries_the_note_to_its_model_and_no_other_card_has() {
    // A note with a character that JSON escapes, so that "carries" is looked at in the form the hook writes it.
    let note = "line one \"quoted\"\nline two";
    let escaped = serde_json::to_string(note).unwrap();
    let escaped = &escaped[1..escaped.len() - 1];
    let mut hooked = 0;
    for agent in VendorId::ALL {
        let card = agent.spec();
        let reply = if card.can_take_session_start_hint { reply_of(card, note) } else { None };
        match card.delivery.screen {
            ScreenWay::StartHook => {
                hooked += 1;
                assert!(card.can_take_session_start_hint && card.hooks.is_some(), "{}: the slice says a start hook, the card has no way to carry the note", card.key);
                assert!(card.hook_words.session_start_event.is_some() || !card.hook_words.session_start.is_empty(), "{}: the card names the event that begins a session", card.key);
                let reply = reply.unwrap_or_else(|| panic!("{}: its hook prints nothing at the start of a session", card.key));
                assert!(reply.contains(escaped) || reply.contains(note), "{}: the reply does not carry the note: {reply}", card.key);
            }
            ScreenWay::Skill | ScreenWay::Nothing(_) => {
                assert!(!card.can_take_session_start_hint, "{}: the card takes a start note but its slice does not say StartHook", card.key);
                assert!(reply_of(card, note).is_none(), "{}: a hook that prints a note for an agent whose slice does not say StartHook", card.key);
            }
        }
    }
    assert_eq!(hooked, 5, "five agents take the note from their start hook: a sixth has to say so in its card, and this test says where");
}

#[test]
fn a_card_that_says_skill_has_the_folder_the_skill_is_linked_into_and_one_that_says_nothing_has_none() {
    let (mut skills, mut nothing) = (0, 0);
    for agent in VendorId::ALL {
        let card = agent.spec();
        match card.delivery.screen {
            ScreenWay::Skill => {
                skills += 1;
                assert!(card.skills_subdir.is_some(), "{}: the slice says the skill, the card has no skills folder to link it into", card.key);
            }
            ScreenWay::Nothing(reason) => {
                nothing += 1;
                assert!(card.skills_subdir.is_none(), "{}: the card has a skills folder, so its slice must say the skill and not nothing", card.key);
                assert!(reason.split_whitespace().count() >= 8 && reason.ends_with(|last: char| last.is_alphanumeric() || last == ')'), "{}: the reason says what was seen: {reason}", card.key);
                assert!(!reason.contains('\n') && reason.len() < 400, "{}: one short line: {reason}", card.key);
            }
            ScreenWay::StartHook => {
                // An agent with a start hook may have a skills folder too (Claude Code has); the hook is the way of its start, and the skill is the manual it can read.
            }
        }
    }
    assert_eq!((skills, nothing), (3, 5), "three agents are reached by the skill and five by nothing of their own: a change has to be a decision, and this test says where");
}

#[test]
fn a_card_names_the_system_prompt_of_a_thread_only_for_the_two_adapters_that_were_tried_with_it() {
    let carriers: Vec<&str> = VendorId::ALL.into_iter().map(VendorId::spec).filter(|card| card.delivery.thread == ThreadWay::SystemPrompt).map(|card| card.key).collect();
    assert_eq!(carriers, ["claude", "codex"], "a third agent has to be tried with the field first (`acp::system_paragraph`), and this test says where");
    for agent in VendorId::ALL {
        let card = agent.spec();
        assert_eq!(card.delivery.takes_the_field(), card.delivery.thread == ThreadWay::SystemPrompt, "{}", card.key);
        // Every agent is told in a Thread one way or the other: there is no cell with nothing in it on that surface.
        assert!(matches!(card.delivery.thread, ThreadWay::SystemPrompt | ThreadWay::FirstTurn), "{}", card.key);
    }
}

/// Whether `sentence` is one short line that says what was seen, as the reasons of the slice are.
fn is_a_sentence(sentence: &str) -> bool {
    sentence.split_whitespace().count() >= 8 && sentence.ends_with(|last: char| last.is_alphanumeric() || last == ')') && !sentence.contains('\n') && sentence.len() < 400
}

#[test]
fn a_card_that_names_a_flag_has_a_program_to_put_it_after_and_says_what_a_start_by_hand_has_instead() {
    let mut flagged = Vec::new();
    let mut unknown = Vec::new();
    for agent in VendorId::ALL {
        let card = agent.spec();
        match card.delivery.flag {
            FlagWay::AppendsFile { flag, by_hand } => {
                flagged.push(card.key);
                assert!(flag.starts_with("--") && !flag.contains(char::is_whitespace) && !flag.contains('='), "{}: one flag word, as the line writes it: {flag}", card.key);
                assert!(!card.tui_binary.is_empty(), "{}: the flag goes after the program of the agent's screen, and the card has none", card.key);
                assert!(is_a_sentence(by_hand) && by_hand.starts_with("A start typed by hand has no flag"), "{}: the sentence says what a start by hand has: {by_hand}", card.key);
                // What it has is what the card says it has: the skill where the screen is reached by it, the extension where the extension carries words, and nothing else is promised.
                assert_eq!(by_hand.contains("skill"), card.delivery.screen == ScreenWay::Skill, "{}: {by_hand}", card.key);
                assert_eq!(by_hand.contains("extension"), card.delivery.extension == ExtensionWay::Appends, "{}: {by_hand}", card.key);
                assert!(!card.can_take_session_start_hint, "{}: an agent with a start hook has no use for the flag: the hook is how its screen is told", card.key);
            }
            FlagWay::Unknown(seen) => {
                unknown.push(card.key);
                assert!(is_a_sentence(seen), "{}: the sentence says what was seen: {seen}", card.key);
            }
            FlagWay::None => {}
        }
    }
    assert_eq!(flagged, ["omp", "pi"], "a third agent has to show a flag on a page of its own first, and this test says where");
    assert_eq!(unknown, ["opencode", "droid"], "an agent that was looked at and has no flag says so in its card, and this test says where");
}

/// The words of the extension file of a card that asks the one command that prints what a session is told (`cursio hint --start`).
const ASKS_FOR_THE_WORDS: &str = "\"hint\", \"--start\"";

#[test]
fn a_card_that_says_its_extension_adds_the_briefing_has_an_extension_that_asks_for_the_words_and_no_other_card_has() {
    let mut appends = Vec::new();
    let mut unknown = Vec::new();
    for agent in VendorId::ALL {
        let card = agent.spec();
        let asks = card.extension.as_ref().is_some_and(|extension| extension.source.contains(ASKS_FOR_THE_WORDS));
        match card.delivery.extension {
            ExtensionWay::Appends => {
                appends.push(card.key);
                let extension = card.extension.as_ref().unwrap_or_else(|| panic!("{}: the slice says the extension adds the briefing, the card has no extension file", card.key));
                assert!(asks, "{}: the extension does not ask for the words", card.key);
                // A prompt that the extension is given is returned as the prompt of the run, and one that already holds the words is left as it is (the flag of the start line put them there).
                assert!(extension.source.contains("systemPrompt") && extension.source.contains(".includes(words)"), "{}: the extension does not hand the words on as the prompt of the run", card.key);
                // The words are asked of `cursio`, never written into the file: a file that held them would say something of its own when the briefing changes.
                for fact in Fact::IN_ORDER {
                    for surface in Surface::ALL {
                        let words = fact_words(fact, surface);
                        assert!(words.is_empty() || !extension.source.contains(&words), "{}: the extension has the words of {fact:?} in it", card.key);
                    }
                }
            }
            ExtensionWay::Unknown(seen) => {
                unknown.push(card.key);
                assert!(is_a_sentence(seen), "{}: the sentence says what was seen: {seen}", card.key);
                assert!(!asks, "{}: an extension that adds words where the card says it is not known that they are taken", card.key);
            }
            ExtensionWay::None => assert!(!asks, "{}: the extension asks for the words and the card does not say it adds them", card.key),
        }
    }
    assert_eq!(appends, ["pi"], "a second agent has to show a hook that takes the words on a page of its own first, and this test says where");
    assert_eq!(unknown, ["opencode"], "an agent that was looked at and shows no such hook says so in its card, and this test says where");
}

#[test]
fn the_slice_is_the_last_field_of_the_card_and_every_card_has_it() {
    // The cards are written as `pub const SPEC` literals, so a card with no `delivery:` does not compile; what this holds is that `by_key` and `by_binary` find the card with its slice.
    for agent in VendorId::ALL {
        let card = agent.spec();
        assert_eq!(crate::vendors::by_key(card.key).map(|found| found.spec().delivery), Some(card.delivery), "{}", card.key);
    }
}
