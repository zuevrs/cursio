//! b727: an agent whose last word is a thought that says it waits for the person. Codex's adapter sends no ask for the question that its own tool puts
//! to the person (`acp::tests::codex_waits` has the real wire): only thoughts titled `Waiting for your response`, and the prompt does not end. The line
//! at the end of the Thread then says `Codex may be waiting for your answer` and what to do, after the agent has told nothing for twenty seconds, and
//! it goes on saying so for as long as that thought is the agent's last word. The words that count as such a title are a fact of the agent's card.
//! A prompt that is silent for any other reason says nothing new. As data, with no window (`window_tests::live_waits` draws it).

use crate::chat::{ChatLog, Event, Item, Tool, ToolState};
use crate::chat_ui::live_line::{Facts, Live, WAITS_FROM, facts, last_title, waits_in, waits_words};
use crate::vendors::VendorId;
use std::time::{Duration, Instant};

/// The rule of Codex's card, as the line reads it. It was a list of four phrases until b822 (`fix195`); the card says it by a rule now, so every
/// pin below that read the list reads the rule, with the same titles.
fn codex_words() -> impl Fn(&str) -> bool {
    |title| VendorId::Codex.spec().acp_quirks.waits_for_person(title)
}

/// The thoughts of the real wire (`acp::tests::codex_waits`), the chunks word for word: each of the four titles that the adapter was seen to send.
const CHUNKS: [&str; 10] = [
    "\n\n",
    "**Waiting for your response**",
    "\n\n",
    "**Waiting for your answer**",
    "\n\n",
    "**Waiting for user input**",
    "\n\n",
    "**Waiting for user input**",
    "\n\n",
    "**Waiting for user response**",
];

fn at(base: Instant, ms: u64) -> Instant {
    base + Duration::from_millis(ms)
}

pub(super) fn thought(text: &str) -> Item {
    Item::Thought(text.to_string())
}

fn tool(title: &str) -> Item {
    Item::Tool(Tool {
        id: title.into(),
        title: title.into(),
        kind: "other".into(),
        state: ToolState::Running,
        details: Vec::new(),
        whole: Vec::new(),
        parent: None,
        agent: None,
        args: None,
        purpose: None,
    })
}

/// A Thread of `who` whose turn is at work, told as a window is told by the engine: the message, the start, and then `after`.
pub(super) fn thread_of(who: &str, after: Vec<Event>) -> ChatLog {
    let mut log = ChatLog::default();
    let mut told = vec![
        Event::Hello { who: who.into(), cwd: "/w".into(), ready: true, session: Some("s1".into()) },
        Event::User { text: "ask me which of the two".into(), queued: false, files: Vec::new() },
        Event::Started,
        Event::Working { doing: None, secs: 0 },
    ];
    told.extend(after);
    for event in told {
        log.apply(event);
    }
    log
}

fn chunks() -> Vec<Event> {
    CHUNKS.iter().map(|text| Event::Thought { text: text.to_string() }).collect()
}

// ---- what counts as a thought that waits ------------------------------------------------------------------------------------------------

#[test]
fn the_card_of_codex_says_yes_to_the_four_titles_that_its_adapter_sent_and_no_other_card_says_yes_to_any() {
    // Mended to the new fact (b822, `fix195`): the card had these four as a list and `assert_eq!` read the list; it has a rule now, so each of the four is
    // asked of the rule. The titles are the same and none is dropped (`tests/waits_rule.rs` has the rest of the rule).
    for title in ["waiting for your response", "waiting for your answer", "waiting for user input", "waiting for user response"] {
        assert!(codex_words()(title), "{title}");
    }
    for id in crate::testkit::vendors::all() {
        if *id != VendorId::Codex {
            for title in ["waiting for your response", "Waiting for async answer", "Waiting for user input"] {
                assert!(!id.spec().acp_quirks.waits_for_person(title), "{id:?}: nothing was seen of it, so the line says nothing of it");
            }
        }
    }
}

#[test]
fn each_of_the_four_titles_of_the_real_wire_is_a_thought_that_waits_and_the_last_of_them_counts() {
    for title in ["Waiting for your response", "Waiting for your answer", "Waiting for user input", "Waiting for user response"] {
        let items = [thought(&format!("\n\n**{title}**"))];
        assert!(waits_in(&items, codex_words()), "{title}");
    }
    // All of the real chunks in one thought, as the log makes of them: the last title is the one that counts.
    let whole: String = CHUNKS.concat();
    assert_eq!(last_title(&whole), Some("Waiting for user response"));
    assert!(waits_in(&[thought(&whole)], codex_words()));
}

#[test]
fn a_title_in_other_case_or_in_a_longer_phrase_is_the_same_and_one_that_says_something_else_is_not() {
    assert!(waits_in(&[thought("**WAITING FOR YOUR ANSWER**")], codex_words()));
    assert!(waits_in(&[thought("**Waiting for your answer to the question about the folder**")], codex_words()));
    for other in ["**Checking the folder**", "**Waiting for the build**", "**Waiting**", "**Planning the change**"] {
        assert!(!waits_in(&[thought(other)], codex_words()), "{other}");
    }
}

#[test]
fn only_the_last_title_counts_and_the_words_under_a_title_are_not_a_title() {
    // The agent went on after it said it waits: its last title is another.
    assert!(!waits_in(&[thought("**Waiting for your answer**\n\n**Checking the folder**")], codex_words()));
    assert_eq!(last_title("**Waiting for your answer**\n\nI asked which of the two it should be."), Some("Waiting for your answer"));
    assert!(waits_in(&[thought("**Waiting for your answer**\n\nI asked which of the two it should be.")], codex_words()));
    // Bold words inside a sentence are no title, and neither is a thought that has none.
    assert_eq!(last_title("I think **Waiting for your response** is what it says"), None);
    assert_eq!(last_title("no title at all\n\n"), None);
    assert_eq!(last_title("****"), None);
    assert!(!waits_in(&[thought("I think **Waiting for your response** is what it says")], codex_words()));
}

#[test]
fn a_thought_that_is_not_the_agents_last_word_does_not_wait_and_a_card_with_no_words_never_does() {
    let waiting = thought("\n\n**Waiting for your answer**");
    assert!(waits_in(std::slice::from_ref(&waiting), codex_words()));
    assert!(!waits_in(&[waiting.clone(), Item::Said("Here is the answer.".into())], codex_words()), "it said something after");
    assert!(!waits_in(&[waiting.clone(), tool("Run cargo test")], codex_words()), "it began a call after");
    assert!(!waits_in(&[Item::Said("Done.".into()), waiting.clone(), Item::Said("Done.".into())], codex_words()));
    assert!(!waits_in(&[waiting], |_: &str| false), "an agent whose card has no such rule is never said to wait");
    assert!(!waits_in(&[], codex_words()));
}

#[test]
fn the_three_titles_of_the_run_that_hung_are_thoughts_that_wait_as_the_first_four_are() {
    // b822 (`fix195`): `Waiting for async answer`, `Waiting for answer` and `Waiting for an answer` came after the four titles of the first runs, and the
    // card said them by a list that had only those four, so the line said `Working` for ever over a wait for an answer.
    for title in ["Waiting for async answer", "Waiting for answer", "Waiting for an answer"] {
        let items = [thought(&format!("\n\n**{title}**"))];
        assert!(waits_in(&items, codex_words()), "{title}");
    }
}

// ---- the facts of a Thread ----------------------------------------------------------------------------------------------------------------

#[test]
fn the_facts_of_a_codex_thread_that_told_the_real_thoughts_say_that_it_waits() {
    let log = thread_of("Codex", chunks());
    let told = facts(&log, false, None).expect("an agent at work has facts");
    assert!(told.waits, "{told:?}");
    assert_eq!(told.agent, "Codex");
    // The same thoughts of an agent whose card has no such words, or of none, say nothing.
    for who in ["Claude", "omp 18.13.3", ""] {
        let other = facts(&thread_of(who, chunks()), false, None).expect("facts");
        assert!(!other.waits, "{who:?}");
    }
    // And once the agent says anything else it does not wait.
    let mut more = chunks();
    more.push(Event::Said { text: "I picked the second one.".into(), fresh: true });
    assert!(!facts(&thread_of("Codex", more), false, None).expect("facts").waits);
}

// ---- when the line says it ------------------------------------------------------------------------------------------------------------------

/// A frame's facts of a Codex that has told `news` things and whose last word is (or is not) a thought that waits.
fn codex(news: u64, waits: bool) -> Facts {
    Facts { doing: Some("Thinking".into()), news, agent: "Codex", waits, ..Facts::default() }
}

fn waits_of(live: &mut Live, facts: &Facts, now: Instant) -> Option<String> {
    live.lay(Some(facts), now, true).line.expect("the line is up").line.waits
}

/// A line that is up: the first frame is at `t0`, the line comes 300 ms later.
fn up_at(live: &mut Live, t0: Instant, first: &Facts) {
    live.lay(Some(first), t0, true);
    assert!(live.lay(Some(first), at(t0, 300), true).line.is_some(), "the line is up");
}

#[test]
fn the_words_say_whose_wait_it_is_and_what_to_do_and_do_not_promise_that_the_words_go_as_they_are_written() {
    assert_eq!(waits_words("Codex"), "Codex may be waiting for your answer: press Stop, then write it in the field");
    assert_eq!(waits_words(""), "The agent may be waiting for your answer: press Stop, then write it in the field");
    assert_eq!(waits_words("   "), "The agent may be waiting for your answer: press Stop, then write it in the field");
}

#[test]
fn the_line_says_nothing_of_it_before_twenty_seconds_and_says_it_then() {
    assert_eq!(WAITS_FROM, 20);
    let (mut live, t0) = (Live::default(), Instant::now());
    up_at(&mut live, t0, &codex(4, true));
    for ms in [301, 10_000, 19_999] {
        assert_eq!(waits_of(&mut live, &codex(4, true), at(t0, ms)), None, "{ms} ms");
    }
    assert_eq!(waits_of(&mut live, &codex(4, true), at(t0, 20_000)).as_deref(), Some(waits_words("Codex").as_str()));
}

#[test]
fn it_stays_across_the_thoughts_and_the_counts_that_come_about_every_minute_while_the_last_word_still_says_it() {
    let (mut live, t0) = (Live::default(), Instant::now());
    let words = waits_words("Codex");
    up_at(&mut live, t0, &codex(4, true));
    assert_eq!(waits_of(&mut live, &codex(4, true), at(t0, 25_000)).as_deref(), Some(words.as_str()));
    // The real wire: a count of tokens at 60 s, a new thought of the same kind at 66 s, and so on. The line does not flicker for them, and it says the same words.
    for (ms, news) in [(60_000, 5), (66_000, 6), (67_000, 7), (126_000, 8), (132_000, 9)] {
        assert_eq!(waits_of(&mut live, &codex(news, true), at(t0, ms)).as_deref(), Some(words.as_str()), "{ms} ms, {news} things told");
    }
}

#[test]
fn it_goes_in_the_frame_in_which_the_agent_says_anything_else_and_comes_again_only_after_twenty_seconds_of_another_wait() {
    let (mut live, t0) = (Live::default(), Instant::now());
    up_at(&mut live, t0, &codex(4, true));
    assert!(waits_of(&mut live, &codex(4, true), at(t0, 25_000)).is_some());
    assert_eq!(waits_of(&mut live, &codex(5, false), at(t0, 25_001)), None, "the agent went on: gone at once");
    assert_eq!(waits_of(&mut live, &codex(6, true), at(t0, 26_000)), None, "a new thought of that kind is counted from its own frame");
    assert_eq!(waits_of(&mut live, &codex(6, true), at(t0, 45_999)), None);
    assert!(waits_of(&mut live, &codex(6, true), at(t0, 46_000)).is_some());
}

#[test]
fn a_prompt_that_is_silent_for_another_reason_says_nothing_new() {
    let (mut live, t0) = (Live::default(), Instant::now());
    up_at(&mut live, t0, &codex(4, false));
    for ms in [20_000, 59_000, 300_000] {
        assert_eq!(waits_of(&mut live, &codex(4, false), at(t0, ms)), None, "{ms} ms: a thought that does not say it waits is no reason to say so");
    }
}

#[test]
fn it_is_not_said_in_a_run_of_pictures_that_is_not_stepped_nor_over_the_words_of_a_wait_that_is_sent_again() {
    let (mut live, t0) = (Live::default(), Instant::now());
    let steady = |at_ms: u64, live: &mut Live| live.lay(Some(&Facts { steady: true, ..codex(4, true) }), at(t0, at_ms), false).line.unwrap().line.waits;
    assert_eq!(steady(0, &mut live), None);
    assert_eq!(steady(90_000, &mut live), None, "such a run has no time to count twenty seconds on");
    let (mut live, t0) = (Live::default(), Instant::now());
    up_at(&mut live, t0, &codex(4, true));
    let wait = crate::chat::Retrying { attempt: 1, of: 3, left: Some(8) };
    let shown = live.lay_with(Some(&codex(4, true)), Some(wait), at(t0, 30_000), true).line.unwrap().line;
    assert_eq!((shown.verb.as_str(), shown.waits), ("Retrying", None), "a wait that has its Stop says its own words");
}

#[test]
fn a_thread_that_stops_standing_forgets_it() {
    let (mut live, t0) = (Live::default(), Instant::now());
    up_at(&mut live, t0, &codex(4, true));
    assert!(waits_of(&mut live, &codex(4, true), at(t0, 25_000)).is_some());
    live.lay(None, at(t0, 26_000), true);
    live.lay(Some(&codex(4, true)), at(t0, 27_000), true);
    assert_eq!(waits_of(&mut live, &codex(4, true), at(t0, 28_000)), None, "an answer was given and the agent goes on: it has twenty seconds again");
    assert!(waits_of(&mut live, &codex(4, true), at(t0, 47_000)).is_some());
}

#[test]
fn the_quiet_words_of_a_silent_agent_are_not_the_words_of_one_that_waits() {
    // An agent that thinks has the verb Thinking, and the quiet words are for the verb Working: the two are never said together.
    let (mut live, t0) = (Live::default(), Instant::now());
    up_at(&mut live, t0, &codex(4, true));
    let shown = live.lay(Some(&codex(4, true)), at(t0, 90_000), true).line.unwrap().line;
    assert_eq!((shown.quiet, shown.waits.is_some()), (None, true));
}
