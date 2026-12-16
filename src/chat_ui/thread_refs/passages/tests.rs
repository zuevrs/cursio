use super::*;
use crate::handoff::Spoken;
use crate::sessions::Product;
use crate::testkit::scratch;
use serde_json::json;
use std::time::SystemTime;

fn person(text: &str) -> Spoken {
    Spoken { by_person: true, text: text.to_string() }
}

fn agent(text: &str) -> Spoken {
    Spoken { by_person: false, text: text.to_string() }
}

fn told(spoken: Vec<Spoken>) -> Told {
    Told { spoken, cut: false }
}

fn said(text: &str) -> Item {
    Item::Said(text.to_string())
}

fn asked(text: &str) -> Item {
    Item::User { text: text.to_string(), queued: false, files: Vec::new() }
}

/// The passage of the list that says exactly `text`, as a whole message or as a paragraph.
fn passage<'a>(source: &'a Source, text: &str) -> &'a Passage {
    source.passages.iter().find(|passage| passage.text == text).unwrap_or_else(|| panic!("no passage says {text:?}: {:?}", source.passages.iter().map(|one| &one.text).collect::<Vec<_>>()))
}

// ---- what a paragraph is -----------------------------------------------------------------------------------------------------------------

#[test]
fn a_text_is_cut_into_paragraphs_at_its_empty_lines_and_nowhere_else() {
    assert_eq!(paragraphs("one\ntwo\n\nthree\n\n\n\nfour"), ["one\ntwo", "three", "four"]);
    assert_eq!(paragraphs("  \n\nlone\n\n  \n"), ["lone"]);
    assert!(paragraphs("").is_empty() && paragraphs("   \n \n").is_empty(), "words that are only white space are no paragraph");
    // A line break is the same wherever the file came from.
    assert_eq!(paragraphs("a\r\nb\r\n\r\nc"), ["a\nb", "c"]);
}

#[test]
fn a_fenced_block_of_code_is_one_paragraph_with_the_empty_lines_that_are_in_it() {
    let text = "Here it is:\n\n```rust\nfn main() {\n\n    println!(\"hi\");\n}\n```\n\nThat is all.";
    let parts = paragraphs(text);
    assert_eq!(parts, ["Here it is:", "```rust\nfn main() {\n\n    println!(\"hi\");\n}\n```", "That is all."]);
    // A fence of tildes, a longer fence that has a shorter one in it, and a fence that is never closed (it takes the rest, as a reader of Markdown reads it).
    assert_eq!(paragraphs("~~~\na\n\nb\n~~~\n\nafter"), ["~~~\na\n\nb\n~~~", "after"]);
    assert_eq!(paragraphs("````\n```\ninner\n\n```\n````\n\nafter"), ["````\n```\ninner\n\n```\n````", "after"]);
    assert_eq!(paragraphs("```\nopen\n\nstill open"), ["```\nopen\n\nstill open"]);
}

#[test]
fn a_paragraph_keeps_its_indent_its_list_and_its_letters_whatever_they_are() {
    let list = "- first\n  - nested\n- second\n\n    indented code\n\n1. one\n2. two";
    assert_eq!(paragraphs(list), ["- first\n  - nested\n- second", "    indented code", "1. one\n2. two"]);
    let emoji = "Done \u{1f389} \u{1f469}\u{200d}\u{1f4bb} \u{65e5}\u{672c}\u{8a9e} e\u{301}\n\nnext";
    assert_eq!(paragraphs(emoji), ["Done \u{1f389} \u{1f469}\u{200d}\u{1f4bb} \u{65e5}\u{672c}\u{8a9e} e\u{301}", "next"]);
}

#[test]
fn what_is_no_letter_of_a_text_is_gone_but_the_tab_and_the_line_end() {
    assert_eq!(clean("a\u{1b}[31mred\u{1b}[0m\tb\u{0}\r\nc\u{7}"), "a[31mred[0m\tb\nc");
    assert_eq!(clean("\n\n  body  \n\n"), "  body");
}

// ---- who said it, and where ---------------------------------------------------------------------------------------------------------------

#[test]
fn a_mark_does_not_mind_how_the_white_space_lies_and_tells_the_one_who_said_it() {
    assert_eq!(mark(Voice::Person, "hello  world"), mark(Voice::Person, "  hello\tworld \n"));
    assert_eq!(mark(Voice::Agent, "a\nb"), mark(Voice::Agent, "a b"));
    assert_ne!(mark(Voice::Person, "hello world"), mark(Voice::Agent, "hello world"), "the person's words and the agent's are two places");
    assert_ne!(mark(Voice::Person, "hello world"), mark(Voice::Person, "hello  worlds"));
    assert_ne!(mark(Voice::Person, "ab"), mark(Voice::Person, "a b"), "a space between two letters is a word apart");
    assert_ne!(mark(Voice::Person, ""), 0, "no mark is 0, for 0 stands for no paragraph");
    // A record that an older program kept is read by a newer one: these values are fixed.
    assert_eq!(mark(Voice::Person, "hello world"), 0x7b94_f90d_9d08_bb0d);
    assert_eq!(mark(Voice::Agent, "hello world"), 0x66aa_600b_a23d_b120);
    assert_eq!(mark(Voice::Person, "h\u{e9}llo \u{1f642}"), 0x76c3_bbdc_29fa_dd60);
}

#[test]
fn a_thread_is_listed_by_message_and_by_paragraph_in_the_order_it_was_said() {
    let source = source_of(&told(vec![person("first ask\n\nsecond ask"), agent("answer one"), agent("a\n\nb\n\nc")]));
    let got: Vec<(Voice, usize, Option<usize>, usize, &str)> = source.passages.iter().map(|one| (one.voice, one.message, one.part, one.parts, one.text.as_str())).collect();
    assert_eq!(
        got,
        [
            (Voice::Person, 0, None, 2, "first ask\n\nsecond ask"),
            (Voice::Person, 0, Some(0), 2, "first ask"),
            (Voice::Person, 0, Some(1), 2, "second ask"),
            // A message of one paragraph is that paragraph, and is listed once.
            (Voice::Agent, 1, Some(0), 1, "answer one"),
            (Voice::Agent, 2, None, 3, "a\n\nb\n\nc"),
            (Voice::Agent, 2, Some(0), 3, "a"),
            (Voice::Agent, 2, Some(1), 3, "b"),
            (Voice::Agent, 2, Some(2), 3, "c"),
        ]
    );
    assert_eq!(source.messages, 3);
    assert!(!source.cut);
}

#[test]
fn a_message_of_white_space_is_no_message_and_does_not_count() {
    let source = source_of(&told(vec![person("  \n\n "), agent("real"), agent("")]));
    assert_eq!(source.messages, 1);
    assert_eq!(source.passages.len(), 1);
    assert_eq!(source.passages[0].message, 0, "the messages are numbered among those that are listed");
}

#[test]
fn a_secret_in_a_passage_is_left_out_and_the_passage_says_so() {
    let key = "Authorization: Bearer abcdef0123456789abcdef0123456789abcdef";
    let source = source_of(&told(vec![agent(&format!("Use this header.\n\n{key}"))]));
    let clean = passage(&source, "Use this header.");
    assert!(!clean.hidden);
    let leaky = source.passages.iter().find(|one| one.hidden).expect("the paragraph with the key says that a secret was left out");
    assert!(!leaky.text.contains("abcdef0123456789"), "{}", leaky.text);
    assert!(source.passages.iter().filter(|one| one.part.is_none()).all(|whole| whole.hidden), "the message as a whole has the key in it too");
}

#[test]
fn a_passage_that_is_too_long_is_listed_whole_and_is_not_offered_to_be_taken() {
    let long = "word ".repeat(MOST_PASSAGE / 5 + 10);
    let source = source_of(&told(vec![agent(&long), agent("short")]));
    let one = passage(&source, long.trim_end());
    assert!(one.too_long, "it is more than {MOST_PASSAGE} bytes");
    assert_eq!(one.text.len(), long.trim_end().len(), "it is listed whole and never cut to fit");
    assert!(!passage(&source, "short").too_long);
}

#[test]
fn the_row_of_a_passage_is_its_first_line_and_says_where_it_goes_on() {
    let source = source_of(&told(vec![agent("one line"), agent("first line\nsecond line"), agent(&"x".repeat(300))]));
    assert_eq!(passage(&source, "one line").line(40), "one line");
    assert_eq!(passage(&source, "first line\nsecond line").line(40), "first line\u{2026}");
    let long = passage(&source, &"x".repeat(300)).line(20);
    assert_eq!(long.chars().count(), 21, "{long}");
    assert!(long.ends_with('\u{2026}'));
}

// ---- finding a passage again --------------------------------------------------------------------------------------------------------------

/// The fingerprints of paragraphs said by the agent, by name.
fn marks(words: &[&str]) -> Vec<u64> {
    words.iter().map(|word| mark(Voice::Agent, word)).collect()
}

fn anchor_at(seq: &[u64], start: usize, len: usize) -> Anchor {
    anchor_in(seq, &places_of(seq), start, len)
}

#[test]
fn a_passage_that_was_said_once_is_found_where_it_stands_and_wherever_the_thread_has_grown() {
    let seq = marks(&["alpha", "beta", "gamma"]);
    let anchor = anchor_at(&seq, 1, 1);
    assert_eq!(find(&seq, &anchor), Found::At(1));
    // More was said after it, and before it nothing changed.
    let grown = marks(&["alpha", "beta", "gamma", "delta"]);
    assert_eq!(find(&grown, &anchor), Found::At(1));
    // A paragraph that was said before it moves it, and it is the same one: what is said once is found by what it says.
    let longer = marks(&["intro", "alpha", "beta", "gamma"]);
    assert_eq!(find(&longer, &anchor), Found::At(2));
}

#[test]
fn a_passage_that_said_the_same_as_others_is_found_at_its_own_place_and_never_at_another() {
    let seq = marks(&["x", "ok", "y", "ok", "z", "ok"]);
    let second = anchor_at(&seq, 3, 1);
    let third = anchor_at(&seq, 5, 1);
    let first = anchor_at(&seq, 1, 1);
    assert_eq!((second.nth, second.of), (1, 3));
    assert_eq!(find(&seq, &first), Found::At(1));
    assert_eq!(find(&seq, &second), Found::At(3));
    assert_eq!(find(&seq, &third), Found::At(5));
    // The Thread grew: the places it had are the places it has.
    let grown = marks(&["x", "ok", "y", "ok", "z", "ok", "w", "ok"]);
    assert_eq!((find(&grown, &first), find(&grown, &second), find(&grown, &third)), (Found::At(1), Found::At(3), Found::At(5)));
    // A paragraph that was said before the first of them moves all three and each is still itself.
    let shifted = marks(&["intro", "x", "ok", "y", "ok", "z", "ok"]);
    assert_eq!(find(&shifted, &second), Found::At(4));
}

#[test]
fn a_passage_whose_neighbour_changed_is_not_taken_for_one_that_says_the_same() {
    let seq = marks(&["x", "ok", "y", "ok", "z", "ok"]);
    let second = anchor_at(&seq, 3, 1);
    // The first `ok` was taken out: the one that stands second now is the one after `z`, and it is not the one that was quoted (which stood after `y`).
    let lost_one = marks(&["x", "y", "ok", "z", "ok"]);
    assert_eq!(find(&lost_one, &second), Found::Moved);
    // Only one is left: the words are there and the place is not.
    let one_left = marks(&["x", "y", "z", "ok"]);
    assert_eq!(find(&one_left, &second), Found::Moved);
}

#[test]
fn a_passage_that_is_not_said_in_the_thread_any_more_is_gone_and_nothing_stands_in_its_place() {
    let seq = marks(&["alpha", "beta", "gamma"]);
    let anchor = anchor_at(&seq, 1, 1);
    assert_eq!(find(&marks(&["alpha", "beta changed", "gamma"]), &anchor), Found::Gone);
    assert_eq!(find(&[], &anchor), Found::Gone);
    assert_eq!(find(&seq, &Anchor { marks: Vec::new(), nth: 0, of: 0, before: 0 }), Found::Gone, "an anchor with no words finds nothing");
    // The words of a whole message, of which one paragraph was changed.
    let whole = anchor_at(&seq, 0, 3);
    assert_eq!(find(&seq, &whole), Found::At(0));
    assert_eq!(find(&marks(&["alpha", "beta", "other"]), &whole), Found::Gone);
}

#[test]
fn the_same_words_said_by_the_other_one_are_another_place() {
    let by_person = vec![mark(Voice::Person, "same words")];
    let anchor = anchor_at(&by_person, 0, 1);
    assert_eq!(find(&by_person, &anchor), Found::At(0));
    assert_eq!(find(&[mark(Voice::Agent, "same words")], &anchor), Found::Gone);
}

// ---- the list and the Thread that is shown agree ---------------------------------------------------------------------------------------------

#[test]
fn a_passage_of_the_list_is_found_in_the_thread_as_it_is_shown_by_its_item_and_its_paragraph() {
    let spoken = vec![
        person("Fix the login.\n\nIt fails \u{1f525} when the token is old."),
        agent("I renew it now."),
        agent("Done.\n\n```sh\nmake test\n\nmake lint\n```\n\nSay if you want more."),
    ];
    let source = source_of(&told(spoken));
    let items = vec![
        asked("Fix the login.\n\nIt fails \u{1f525} when the token is old."),
        // What the agent thought, and a message that waits in the queue, are no part of what was said.
        Item::Thought("I should look at the token first.".to_string()),
        said("I renew it now."),
        Item::User { text: "queued words".to_string(), queued: true, files: Vec::new() },
        said("Done.\n\n```sh\nmake test\n\nmake lint\n```\n\nSay if you want more."),
    ];
    let at = |text: &str| place_in(&items, &passage(&source, text).anchor);
    assert_eq!(at("It fails \u{1f525} when the token is old."), Place::At { item: 0, part: 1, parts: 1 });
    assert_eq!(at("Fix the login.\n\nIt fails \u{1f525} when the token is old."), Place::At { item: 0, part: 0, parts: 2 });
    assert_eq!(at("I renew it now."), Place::At { item: 2, part: 0, parts: 1 });
    assert_eq!(at("```sh\nmake test\n\nmake lint\n```"), Place::At { item: 4, part: 1, parts: 1 });
    assert_eq!(at("Say if you want more."), Place::At { item: 4, part: 2, parts: 1 });
}

#[test]
fn a_thread_that_was_edited_shows_nothing_for_a_passage_that_is_not_there_as_it_was() {
    let source = source_of(&told(vec![agent("keep this"), agent("quote this one"), agent("and this")]));
    let anchor = passage(&source, "quote this one").anchor.clone();
    let same = vec![said("keep this"), said("quote this one"), said("and this")];
    assert_eq!(place_in(&same, &anchor), Place::At { item: 1, part: 0, parts: 1 });
    let edited = vec![said("keep this"), said("quote THIS one, reworded"), said("and this")];
    assert_eq!(place_in(&edited, &anchor), Place::Gone);
    let deleted = vec![said("keep this"), said("and this")];
    assert_eq!(place_in(&deleted, &anchor), Place::Gone);
    assert_eq!(place_in(&[], &anchor), Place::Gone, "a Thread with nothing in it has nothing at all");
}

// ---- reading a Thread's own file ---------------------------------------------------------------------------------------------------------

fn user_line(text: &str) -> String {
    json!({"type": "user", "message": {"role": "user", "content": text}}).to_string()
}

fn assistant_line(text: &str) -> String {
    json!({"type": "assistant", "message": {"role": "assistant", "content": [{"type": "text", "text": text}]}}).to_string()
}

fn tool_call_line(path: &str) -> String {
    json!({"type": "assistant", "message": {"role": "assistant", "content": [{"type": "tool_use", "name": "Edit", "input": {"file_path": path}}]}}).to_string()
}

fn tool_result_line(text: &str) -> String {
    json!({"type": "user", "message": {"role": "user", "content": [{"type": "tool_result", "tool_use_id": "x", "content": text}]}}).to_string()
}

fn thread_of(root: &Path, id: &str, lines: &[String]) -> Thread {
    let file = root.join(format!("{id}.jsonl"));
    std::fs::write(&file, lines.join("\n")).unwrap();
    Thread { product: Product::Claude, id: id.to_string(), name: "Fix the login bug".to_string(), at: SystemTime::UNIX_EPOCH, cwd: root.to_path_buf(), file: Some(file) }
}

#[test]
fn what_is_read_of_a_thread_is_what_was_said_in_it_and_not_what_its_tools_did() {
    let root = scratch::fresh("passages-read");
    let thread = thread_of(
        &root,
        "s1",
        &[
            user_line("Why does login fail?\n\nIt worked on Monday."),
            assistant_line("The token is old."),
            tool_call_line("/work/src/auth.rs"),
            tool_result_line("TOOL OUTPUT THAT IS NOT SAID"),
            assistant_line("I renewed it.\n\n```rust\nlet t = renew();\n\nuse_it(t);\n```"),
        ],
    );
    let source = read(&thread, &root).expect("a Thread of this project that has a file is read");
    let texts: Vec<&str> = source.passages.iter().map(|one| one.text.as_str()).collect();
    assert!(texts.contains(&"Why does login fail?") && texts.contains(&"It worked on Monday."), "{texts:?}");
    assert!(texts.contains(&"```rust\nlet t = renew();\n\nuse_it(t);\n```"), "{texts:?}");
    assert!(texts.iter().all(|text| !text.contains("TOOL OUTPUT") && !text.contains("auth.rs")), "what a tool did or was given is not said: {texts:?}");
    assert_eq!(source.messages, 3);
    // The Thread as it is shown, from the same lines, finds each of them where the list put it.
    let items = vec![
        asked("Why does login fail?\n\nIt worked on Monday."),
        said("The token is old."),
        said("I renewed it.\n\n```rust\nlet t = renew();\n\nuse_it(t);\n```"),
    ];
    let code = passage(&source, "```rust\nlet t = renew();\n\nuse_it(t);\n```");
    assert_eq!(place_in(&items, &code.anchor), Place::At { item: 2, part: 1, parts: 1 });
}

#[test]
fn a_thread_that_cannot_be_read_says_why_in_words_and_lists_nothing() {
    let root = scratch::fresh("passages-refuse");
    let other = scratch::fresh("passages-refuse-other");
    let elsewhere = thread_of(&other, "s2", &[user_line("not this project")]);
    let why = read(&elsewhere, &root).unwrap_err();
    assert!(why.contains("Fix the login bug"), "the Thread that is out of reach is named: {why}");
    assert_eq!(unreadable(&elsewhere, &root), Some(why));
    let only_named = Thread { file: None, product: Product::Cursor, ..thread_of(&root, "s3", &[user_line("x")]) };
    let why = read(&only_named, &root).unwrap_err();
    assert!(why.contains("Cursor Agent"), "the agent that keeps it out of reach is named: {why}");
    let gone = Thread { file: Some(root.join("missing.jsonl")), ..thread_of(&root, "s4", &[user_line("x")]) };
    let why = read(&gone, &root).unwrap_err();
    assert!(why.contains("Fix the login bug"), "the Thread whose file went is named: {why}");
    let empty = thread_of(&root, "s5", &[tool_call_line("/a/b"), tool_result_line("only tools")]);
    let why = read(&empty, &root).unwrap_err();
    assert!(why.contains("Fix the login bug"), "a Thread that has nothing to quote is named, and no list is made of it: {why}");
}

#[test]
fn a_thread_that_says_more_than_the_bound_is_listed_from_its_beginning_and_says_so() {
    let root = scratch::fresh("passages-bound");
    let lines: Vec<String> = (0..40).map(|n| if n % 2 == 0 { user_line(&format!("question {n}")) } else { assistant_line(&format!("answer {n}")) }).collect();
    let thread = thread_of(&root, "s6", &lines);
    let file = thread.file.as_deref().unwrap();
    let whole = handoff::read_spoken(Product::Claude, file, MOST_WORDS).expect("read");
    assert!(!whole.cut && whole.spoken.len() == 40);
    let part = handoff::read_spoken(Product::Claude, file, 60).expect("read");
    assert!(part.cut, "the bound was reached");
    assert!(part.spoken.len() < 40 && part.spoken.first().map(|one| one.text.as_str()) == Some("question 0"), "it is the beginning that is kept");
    let source = source_of(&part);
    assert!(source.cut && source.passages.iter().all(|one| !one.text.contains("answer 39")));
}
