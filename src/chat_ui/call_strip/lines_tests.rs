//! What the transcript of the strip is made of (`lines::transcript_of`), as plain values: who said each row, the newest turns only, the mark of the agent's that is lit only while the voice reads the
//! newest reply, a reply read as plain words and cut to what its row holds, and nothing where nothing was said. No window is drawn here: the window tests hold what is drawn and pressed.

use super::lines::{plain, transcript_of};
use super::*;

const ASKED: &str = "Click Add one and tell me the count.";
const REPLY: &str = "The count is now one.";

fn turn(said: &str, reply: Option<&str>) -> Exchange {
    Exchange { said: said.into(), reply: reply.map(str::to_string) }
}

fn rows(lines: &[lines::Line]) -> Vec<(&str, &str, Option<bool>)> {
    lines.iter().map(|line| (line.label.as_str(), line.text.as_str(), line.voice)).collect()
}

#[test]
fn what_was_said_and_what_the_agent_answered_are_two_rows_and_the_reply_is_marked_as_read_while_the_voice_reads_it() {
    let turns = [turn(ASKED, Some(REPLY))];
    assert_eq!(rows(&transcript_of("Codex", &turns, true, 780.0)), [("You", ASKED, None), ("Codex", REPLY, Some(true))], "who said each, and the mark of the reply is lit while it is read");
    assert_eq!(rows(&transcript_of("Codex", &turns, false, 780.0)), [("You", ASKED, None), ("Codex", REPLY, Some(false))], "and quiet once it is read");
}

#[test]
fn words_that_the_thread_took_stand_alone_until_the_agent_has_answered_and_nothing_said_is_no_row() {
    assert_eq!(rows(&transcript_of("Codex", &[turn(ASKED, None)], false, 780.0)), [("You", ASKED, None)]);
    assert!(transcript_of("Codex", &[], false, 780.0).is_empty(), "nothing said is nothing here: the transcript says so in a quiet line of its own");
}

#[test]
fn only_the_newest_turns_stand_and_the_mark_is_the_newest_replys_alone() {
    let said: Vec<String> = (1..=6).map(|count| format!("message {count}")).collect();
    let turns: Vec<Exchange> = said.iter().map(|words| turn(words, Some("fine"))).collect();
    let shown = transcript_of("Codex", &turns, true, 780.0);
    assert_eq!(shown.len(), 2 * lines::MOST, "a card that grew with the conversation would push the Thread away");
    assert_eq!(shown[0].text, "message 3", "the oldest turns are the Thread's");
    let marks: Vec<Option<bool>> = shown.iter().filter(|line| line.voice.is_some()).map(|line| line.voice).collect();
    assert_eq!(marks, [Some(false), Some(false), Some(false), Some(true)], "only the newest reply can be the one that is read");
}

#[test]
fn a_reply_is_read_as_plain_words_and_what_is_not_words_is_left_to_the_thread() {
    let reply = "## Result\n\nThe suite is **green**.\n\n```rust\nlet hidden = 1;\n```\n\n| a | b |\n|---|---|\n| 1 | 2 |\n\n- `3` files changed\n---";
    assert_eq!(plain(reply), "Result The suite is green. 3 files changed");
    assert!(plain("```\nonly code\n```").is_empty(), "a reply of nothing but code has no row of its own");
    assert!(transcript_of("Codex", &[turn(ASKED, Some("```\nonly code\n```"))], false, 780.0).iter().all(|line| line.voice.is_none()), "and no mark");
}

#[test]
fn a_long_turn_is_cut_to_what_its_row_holds_and_a_wider_strip_holds_more() {
    let long = "and then after that run all of the checks again and tell me which of them failed and why ".repeat(6);
    let turns = [turn(&long, Some(&long))];
    let narrow = transcript_of("Codex", &turns, true, 360.0);
    let wide = transcript_of("Codex", &turns, true, 780.0);
    for shown in [&narrow, &wide] {
        assert!(shown.iter().all(|line| line.text.ends_with('\u{2026}') && long.starts_with(line.text.trim_end_matches('\u{2026}'))), "the words begin at the start, and what is left out is said so");
    }
    assert!(wide[1].text.chars().count() > narrow[1].text.chars().count(), "a wider strip holds more");
}

#[test]
fn the_name_of_a_long_agent_is_cut_in_its_row() {
    let shown = transcript_of("A Very Long Name Of An Agent", &[turn(ASKED, Some(REPLY))], false, 780.0);
    assert!(shown[1].label.chars().count() <= 12, "{:?}", shown[1].label);
}
