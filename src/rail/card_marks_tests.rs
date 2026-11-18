//! What the card says of an agent that has helpers, read from its data the way a picture of it shows it: the card of OpenCode that asked a helper about
//! the weather. The answer it quoted had `**9–11°C**` with its stars, a `>` at the start of a line and a pair of stars torn across a line break,
//! because the words were cut to rows with the marks still in them, and the row of the helper said the same marks again. The words go through
//! `chat_msgs::plain_of` (the function Copy uses) before they are cut to rows, and a row does not say again what the card says above it.

use super::*;
use crate::testkit::hostile;
use crate::wire::{Subagent, SubagentNote, note_subagent};

/// What the helper `general` answered, whole. The window keeps the last words of a helper at 60 letters (`wire::note_subagent`), and the manager said
/// it to the person after `Сабагент ответил:`, in a quote.
const SENTENCE: &str = "В Амстердаме сейчас **9–11°C**, ощущается как **6°C**. Облачно, лёгкий дождь. Влажность ~83%, ветер западный.";

/// The same sentence as the card says it once the marks are off and the window's cut at 95 letters has ended it (`last_reply_snippet`).
const SAID: &str = "Сабагент ответил:\nВ Амстердаме сейчас 9–11°C, ощущается как 6°C. Облачно, лёгкий дождь. Влажность ~83%,\u{2026}";

/// Clears what the rail keeps of every slot when a test ends, whichever way it ends.
struct Tidy;

impl Drop for Tidy {
    fn drop(&mut self) {
        clear_slot_controls();
    }
}

fn card_of(agent: Agent) -> Card {
    Card { agent, menu: None, tail: Vec::new(), pending: None, runs: Vec::new(), stack: Stack::default() }
}

/// An agent that is done, as the window makes it, with nothing said yet.
fn opencode(pane: u32, subagents: Vec<Subagent>) -> Agent {
    reset_slot(&(None, pane));
    Agent {
        key: (None, pane),
        name: "OpenCode".to_string(),
        seat: None,
        place: Some("~".to_string()),
        look: Look::Done,
        message: None,
        task: Some("а запусти просто через сабагента".to_string()),
        activity: None,
        for_secs: 0,
        guessed: false,
        silence: None,
        subagents,
        mark: crate::mark::Mark::default(),
        outside: None,
        how: None,
        plan: None,
        gone: None,
    }
}

/// The helper `general`, as the agent tells it: it begins with what it was asked (when that is said) and ends with its answer, whose last words
/// the window keeps cut to one line.
fn general(task: Option<&str>) -> Subagent {
    let mut list = Vec::new();
    note_subagent(&mut list, &SubagentNote { id: "g1".into(), name: Some("general".into()), task: task.map(str::to_string), activity: None, done: false });
    note_subagent(&mut list, &SubagentNote { id: "g1".into(), name: None, task: None, activity: Some(SENTENCE.into()), done: true });
    list.remove(0)
}

/// What the window keeps of an answer: the last two lines of what the agent said (`workspace::rail_agents`), cut once, and stored.
fn say(agent: &Agent, markdown: &str) {
    set_last_reply(&agent.key, Some(last_reply_snippet(markdown).join("\n")));
}

/// The card of an agent that asked one helper: the manager's answer, a quote of what the helper said, and that one helper, done.
fn weather(task: Option<&str>) -> Card {
    let agent = opencode(1, vec![general(task)]);
    say(&agent, &format!("Сабагент ответил:\n\n> {SENTENCE}"));
    card_of(agent)
}

#[test]
fn the_card_says_the_words_of_an_answer_and_not_the_marks_it_was_written_in() {
    let _tidy = Tidy;
    let card = weather(None);
    assert_eq!(said_of(&card).as_deref(), Some(SAID));
    assert_eq!(blocks_of(&card, false).iter().map(Block::name).collect::<Vec<_>>(), ["task", "said", "helpers"]);
    assert!(blocks_of(&card, false).contains(&Block::Said(SAID.to_string())));
    // What is drawn is these words cut to the rows that were counted: no star, no quote mark, so no pair that a break can tear, and one mark at the end.
    let shown = one_mark(SAID, SAID_LINES);
    assert!(!shown.contains('*') && !shown.lines().any(|line| line.starts_with('>')) && shown.matches('\u{2026}').count() == 1, "{shown:?}");
    assert_eq!(lines_of(&shown, SAID_LINES), 3);
    // The marks that stand in the data stand there still: the words are made when they are said, and what the rail keeps is what the agent said.
    assert!(card.agent.last_reply_lines().join("\n").contains("**9–11°C**"));
}

#[test]
fn the_name_of_the_reply_follows_the_words_that_are_said_and_not_the_marks_they_were_in() {
    let _tidy = Tidy;
    let agent = opencode(1, Vec::new());
    say(&agent, "all **green** now");
    assert_eq!(reply_words(&agent), "all green now");
    // What the card says is what the last reply says: the window names the box for it by that.
    assert_eq!(said_of(&card_of(agent)).as_deref(), Some("all green now"));
}

#[test]
fn words_with_marks_that_have_no_partner_or_are_no_marks_are_said_as_they_were_written() {
    let _tidy = Tidy;
    let family = "\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}";
    // The reply as the agent said it, and what the card says of it.
    let table: Vec<(String, String)> = vec![
        ("an answer with **bold**, *italic* and ~~gone~~ words".into(), "an answer with bold, italic and gone words".into()),
        // A mark that nothing answers is a character like another: it is not taken off, and nothing that follows it is lost.
        ("an unfinished **bold with no end".into(), "an unfinished **bold with no end".into()),
        ("a lone ** and **bold** words".into(), "a lone ** and bold words".into()),
        ("what `**kwargs` is for and 2 * 3 = 6".into(), "what **kwargs is for and 2 * 3 = 6".into()),
        // A star inside a word is a mark in the Thread's own Markdown (a person's `2*3*4` is `234` in it too), and the card says what the Thread shows.
        ("2*3*4 is 24".into(), "234 is 24".into()),
        // The underscore of a name is a letter.
        ("snake_case_names and a_b_c stay as they are".into(), "snake_case_names and a_b_c stay as they are".into()),
        // A `>` that does not begin a line is a sign, and one that does is a quote.
        ("x -> y and a > b are no quote".into(), "x -> y and a > b are no quote".into()),
        ("> a quote\nof two lines".into(), "a quote\nof two lines".into()),
        // Code is its own words, and a link is its words.
        ("run `cargo test --lib` or `ls *.rs`".into(), "run cargo test --lib or ls *.rs".into()),
        ("see [the docs](https://x.y/z) and [same](same)".into(), "see the docs (https://x.y/z) and same".into()),
        ("**Привет**, _мир_! Это `код`.".into(), "Привет, мир! Это код.".into()),
        (format!("**{family} семья** и __друзья__"), format!("{family} семья и друзья")),
        // A list keeps its dashes, a heading its words.
        ("## Итог\n- **один**".into(), "Итог\n- один".into()),
        // What is no more than marks says nothing.
        ("```".into(), String::new()),
        ("```\n```".into(), String::new()),
        ("---".into(), String::new()),
        (">".into(), String::new()),
    ];
    for (reply, said) in table {
        let agent = opencode(1, Vec::new());
        say(&agent, &reply);
        let card = card_of(agent);
        assert_eq!(said_of(&card).unwrap_or_default(), said, "{reply:?}");
        // A text that the marks come off to nothing is no block at all, and not an empty one.
        assert_eq!(blocks_of(&card, false).iter().any(|block| matches!(block, Block::Said(_))), !said.is_empty(), "{reply:?}");
    }
}

#[test]
fn the_state_words_of_an_agent_are_not_taken_for_markdown() {
    let _tidy = Tidy;
    // What an agent asks and what failed come from its hooks, not from its Thread: a command in them keeps its stars, as the person is asked to allow it.
    let mut agent = opencode(1, Vec::new());
    agent.look = Look::Waiting;
    agent.message = Some("Wants to run rm -rf a*b*c".to_string());
    assert_eq!(said_of(&card_of(agent)).as_deref(), Some("Wants to run rm -rf a*b*c"));
}

#[test]
fn no_text_of_any_script_makes_the_card_panic_or_say_a_blank_block() {
    let _tidy = Tidy;
    hostile::each_cut(0, |text, _| {
        for reply in [text.to_string(), format!("**{text}**"), format!("> {text}"), format!("`{text}`"), format!("[{text}]({text})"), format!("{text}\n{text}")] {
            let agent = opencode(1, vec![general(Some(&reply))]);
            say(&agent, &reply);
            let card = card_of(agent);
            if let Some(said) = said_of(&card) {
                assert!(!said.trim().is_empty() && said.lines().all(|line| !line.trim().is_empty()), "{reply:?} said as {said:?}");
            }
            let above = said_on_card(&card);
            for helper in card.agent.helpers() {
                for above in [None, above.as_deref()] {
                    if let Some(says) = helper_says(helper, above) {
                        assert!(!says.trim().is_empty() && !says.contains('\n'), "{reply:?} said as {says:?}");
                    }
                }
            }
        }
    });
}

#[test]
fn the_row_of_a_helper_says_its_words_and_not_the_marks_it_was_written_in() {
    let _tidy = Tidy;
    // `general` is done and its last words were the sentence, cut to one line by the window with its stars still in it.
    let done = general(Some("Узнай **погоду** в Амстердаме"));
    assert!(done.activity.as_deref().is_some_and(|words| words.contains("**9–11°C**")), "{done:?}");
    assert_eq!(helper_says(&done, None).as_deref(), Some("В Амстердаме сейчас 9–11°C, ощущается как 6°C. Обла\u{2026}"));
    // At work with no step yet it says what it was asked, and a helper that is done and said nothing says nothing: its word says that.
    let asked = Subagent { activity: None, done: false, ..done.clone() };
    assert_eq!(helper_says(&asked, None).as_deref(), Some("Узнай погоду в Амстердаме"));
    assert_eq!(helper_says(&Subagent { activity: None, done: true, ..done.clone() }, None), None);
    // Words of more than one line are one line in a row.
    assert_eq!(helper_says(&Subagent { activity: Some("a\n\n**b**\tc".into()), ..done.clone() }, None).as_deref(), Some("a b c"));
    // Marks and nothing else is nothing: the row falls back on what it was asked, as it does for a helper that has no step.
    assert_eq!(helper_says(&Subagent { activity: Some("```".into()), done: false, ..done.clone() }, None).as_deref(), Some("Узнай погоду в Амстердаме"));
}

/// What the row of the one helper of `card` says, with the words that the card has above it.
fn row_of(card: &Card) -> Option<String> {
    helper_says(card.agent.helpers()[0], said_on_card(card).as_deref())
}

#[test]
fn a_row_does_not_say_again_the_sentence_that_the_card_says_above_it() {
    let _tidy = Tidy;
    // The quoted answer has the sentence, and the last words of the helper under it are the same sentence: the card said it twice.
    let card = weather(Some("Узнай погоду в Амстердаме"));
    let above = said_on_card(&card).expect("the card says the answer");
    assert!(above.contains("В Амстердаме сейчас 9–11°C, ощущается как 6°C. Облачно"), "{above:?}");
    // The row says what the helper was asked, and only its name when it was asked nothing that is said.
    assert_eq!(row_of(&card).as_deref(), Some("Узнай погоду в Амстердаме"));
    assert_eq!(row_of(&weather(None)), None);
    // What it was asked, when that stands in the words above too, is not said again either.
    let agent = opencode(1, vec![general(Some("ощущается как 6°C"))]);
    say(&agent, &format!("Сабагент ответил:\n\n> {SENTENCE}"));
    assert_eq!(row_of(&card_of(agent)), None);
}

#[test]
fn a_row_keeps_its_sentence_when_the_card_does_not_say_it() {
    let _tidy = Tidy;
    let sentence = "В Амстердаме сейчас 9–11°C, ощущается как 6°C. Обла\u{2026}";
    // The card says other words of the manager's.
    let agent = opencode(1, vec![general(Some("Узнай погоду в Амстердаме"))]);
    say(&agent, "Сабагент ответил, но я не смог его прочесть");
    assert_eq!(row_of(&card_of(agent)).as_deref(), Some(sentence));
    // The card says nothing at all, and says something of the same words only in part: a piece of the sentence is not the sentence.
    let agent = opencode(1, vec![general(None)]);
    assert_eq!(row_of(&card_of(agent.clone())).as_deref(), Some(sentence));
    say(&agent, "В Амстердаме сейчас дождь");
    assert_eq!(row_of(&card_of(agent)).as_deref(), Some(sentence));
    // The words above are what is drawn of the answer: a sentence that the three rows of the card cut off is not on it.
    let agent = opencode(1, vec![general(None)]);
    set_last_reply(&agent.key, Some(format!("{}\n{SENTENCE}", "слово ".repeat(40))));
    let card = card_of(agent);
    assert!(!said_on_card(&card).is_some_and(|above| above.contains("Амстердаме")), "{:?}", said_on_card(&card));
    assert_eq!(row_of(&card).as_deref(), Some(sentence));
}

#[test]
fn a_row_is_said_again_only_by_whole_words_of_the_card() {
    // Whole words, however the card breaks its lines, and the cut that the window made at the end of the helper's own words.
    assert!(stands_in("all green", "The build: all green now"));
    assert!(stands_in("all\ngreen", "the build:\nall  green now"));
    assert!(stands_in("Облач\u{2026}", "Сегодня Облачно, дождь"));
    assert!(stands_in("Done", "Done"));
    // A piece of a word is not the words, at either end, and a text that the window did not cut ends where it ends.
    assert!(!stands_in("ok", "the book is closed"));
    assert!(!stands_in("ok", "the okay sign"));
    assert!(!stands_in("green now", "evergreen now"));
    assert!(!stands_in("Облач", "Сегодня Облачно"));
    // What is only a cut, or nothing, says nothing that the card could say again.
    assert!(!stands_in("\u{2026}", "anything"));
    assert!(!stands_in("", "anything"));
    assert!(!stands_in("a b", ""));
    // Any script, and any cut of it: nothing panics, and words that have any letters stand in themselves.
    hostile::each_cut(0, |text, _| {
        for above in [text.to_string(), format!("{text} {text}"), String::new()] {
            let _ = stands_in(text, &above);
            let _ = stands_in(&format!("{text}\u{2026}"), &above);
        }
        let words = one_line(text);
        let has_words = !words.trim_end_matches('\u{2026}').trim_end().is_empty();
        assert_eq!(stands_in(text, text), has_words, "{text:?}");
    });
}
