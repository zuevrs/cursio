use super::*;
use crate::chat_ui::context;
use crate::handoff::{Spoken, Told};
use crate::sessions::Product;
use crate::testkit::scratch;
use crate::chat_ui::thread_refs::passages::{source_of, Source};
use std::time::SystemTime;

fn thread(name: &str, id: &str) -> Thread {
    Thread { product: Product::Claude, id: id.to_string(), name: name.to_string(), at: SystemTime::UNIX_EPOCH, cwd: PathBuf::from("/work/app"), file: Some(PathBuf::from("/agent/files/one.jsonl")) }
}

fn told(spoken: &[(bool, &str)]) -> Source {
    source_of(&Told { spoken: spoken.iter().map(|(by_person, text)| Spoken { by_person: *by_person, text: text.to_string() }).collect(), cut: false })
}

fn passage<'a>(source: &'a Source, text: &str) -> &'a Passage {
    source.passages.iter().find(|one| one.text == text).unwrap_or_else(|| panic!("no passage says {text:?}"))
}

/// Words that stand around what is chosen, and that must go nowhere.
const OUTSIDE: [&str; 5] = ["SENTINEL-BEFORE", "SENTINEL-BETWEEN", "SENTINEL-AFTER", "SENTINEL-ASK", "SENTINEL-LAST"];

fn the_thread_of_two_chosen_paragraphs() -> Source {
    told(&[
        (true, "SENTINEL-ASK what is wrong?"),
        (false, "SENTINEL-BEFORE\n\nFIRST CHOSEN, with `code` and **marks**\n\nSENTINEL-BETWEEN\n\nSECOND CHOSEN \u{1f642} \u{65e5}\u{672c}\n  indented\n\nSENTINEL-AFTER"),
        (true, "SENTINEL-LAST"),
    ])
}

// ---- what goes along ---------------------------------------------------------------------------------------------------------------------

#[test]
fn a_quote_is_the_words_of_the_passage_and_a_line_that_says_whose_and_nothing_of_what_stood_around_it() {
    let source = the_thread_of_two_chosen_paragraphs();
    let from = thread("Fix the login bug", "session-4711");
    // Two paragraphs that do not stand side by side: each is its own file, and neither has a word of the other or of what is between them.
    let first = Chosen::new(&from, passage(&source, "FIRST CHOSEN, with `code` and **marks**"));
    let second = Chosen::new(&from, passage(&source, "SECOND CHOSEN \u{1f642} \u{65e5}\u{672c}\n  indented"));
    assert_eq!(first.payload(), format!("{HEAD}the agent:\n\n> FIRST CHOSEN, with `code` and **marks**\n"));
    assert_eq!(second.payload(), format!("{HEAD}the agent:\n\n> SECOND CHOSEN \u{1f642} \u{65e5}\u{672c}\n>   indented\n"));
    for chosen in [&first, &second] {
        let payload = chosen.payload();
        for outside in OUTSIDE {
            assert!(!payload.contains(outside), "{outside} stood outside the passage and went along: {payload}");
        }
        // Where it came from stays here: not the Thread's name, its session, its agent, the folder or the file of it.
        for place in ["Fix the login bug", "session-4711", "Claude", "/work/app", "one.jsonl", "agent/files"] {
            assert!(!payload.contains(place), "{place} was sent with the quote: {payload}");
        }
    }
}

#[test]
fn a_whole_message_is_quoted_whole_with_its_empty_lines_and_the_person_is_named_as_the_person() {
    let source = the_thread_of_two_chosen_paragraphs();
    let from = thread("Fix the login bug", "session-4711");
    let whole = passage(&source, "SENTINEL-BEFORE\n\nFIRST CHOSEN, with `code` and **marks**\n\nSENTINEL-BETWEEN\n\nSECOND CHOSEN \u{1f642} \u{65e5}\u{672c}\n  indented\n\nSENTINEL-AFTER");
    let chosen = Chosen::new(&from, whole);
    assert!(chosen.payload().contains("> SENTINEL-BEFORE\n>\n> FIRST CHOSEN"), "{}", chosen.payload());
    let ask = Chosen::new(&from, passage(&source, "SENTINEL-ASK what is wrong?"));
    assert_eq!(ask.payload(), format!("{HEAD}the user:\n\n> SENTINEL-ASK what is wrong?\n"));
}

#[test]
fn a_line_that_is_already_a_quote_is_quoted_again_and_an_empty_one_is_a_bare_mark() {
    assert_eq!(quoted("a\n\nb"), "> a\n>\n> b");
    assert_eq!(quoted("> said before\nnot"), "> > said before\n> not");
    assert_eq!(quoted("   "), ">    ");
    assert_eq!(quoted("one"), "> one");
}

#[test]
fn the_name_of_a_quote_file_is_its_own_for_each_place_it_was_said() {
    let one = told(&[(false, "ok\n\nx\n\nok")]);
    let (a, b) = (thread("A", "s-a"), thread("B", "s-b"));
    let at = |from: &Thread, source: &Source, nth: usize| {
        let same: Vec<&Passage> = source.passages.iter().filter(|one| one.text == "ok").collect();
        Chosen::new(from, same[nth]).stem()
    };
    // The same words in the same place of the same Thread are one file (the chip is one chip when it is chosen twice).
    assert_eq!(at(&a, &one, 0), at(&a, &one, 0));
    // The same words said twice in one Thread, and in two Threads, are three files, so that each has the record of its own place.
    assert_ne!(at(&a, &one, 0), at(&a, &one, 1));
    assert_ne!(at(&a, &one, 0), at(&b, &one, 0));
    assert!(at(&a, &one, 0).starts_with("quote-"), "the kind of a kept file is read from the start of its name");
}

#[test]
fn a_kept_quote_is_known_as_a_quote_by_its_name_and_by_nothing_else() {
    let dir = scratch::fresh("quote-kind");
    let source = told(&[(false, "words")]);
    let chosen = Chosen::new(&thread("T", "s1"), passage(&source, "words"));
    let path = crate::chat_ui::keep_context_file(chosen.payload().as_bytes(), &chosen.stem(), context::Kind::Quote.extension(), &dir).unwrap();
    assert_eq!(context::kind_of_file(path.to_str().unwrap(), &dir), Some(context::Kind::Quote));
    assert_eq!(std::fs::read_to_string(&path).unwrap(), chosen.payload());
}

// ---- where it came from, kept here ---------------------------------------------------------------------------------------------------------

fn a_record() -> Record {
    let source = told(&[(true, "ask"), (false, "alpha\n\nbeta")]);
    Chosen::new(&thread("Fix the login bug", "session-4711"), passage(&source, "beta")).record()
}

#[test]
fn the_record_of_a_quote_comes_back_whole_from_its_file_and_a_record_that_is_not_one_comes_back_as_nothing() {
    let record = a_record();
    assert_eq!(Record::from_json(&record.to_json()), Some(record.clone()));
    assert_eq!((record.agent.as_str(), record.session.as_str(), record.name.as_str()), ("claude", "session-4711", "Fix the login bug"));
    assert_eq!(record.voice, Voice::Agent);
    assert_eq!(Record::from_json("not json"), None);
    assert_eq!(Record::from_json("{}"), None);
    let mut value: serde_json::Value = serde_json::from_str(&record.to_json()).unwrap();
    value["v"] = serde_json::json!(2);
    assert_eq!(Record::from_json(&value.to_string()), None, "a record of a version that this program does not know is not guessed at");
    let mut value: serde_json::Value = serde_json::from_str(&record.to_json()).unwrap();
    value["marks"] = serde_json::json!([]);
    assert_eq!(Record::from_json(&value.to_string()), None, "a record that stands for no words finds nothing");
    value["marks"] = serde_json::json!(["not hex"]);
    assert_eq!(Record::from_json(&value.to_string()), None);
}

#[test]
fn the_record_is_kept_beside_the_file_and_a_chip_that_has_none_says_nothing_of_a_source() {
    let dir = scratch::fresh("quote-record");
    let record = a_record();
    let file = dir.join("quote-0000abcd-0123456789ab.md");
    std::fs::write(&file, format!("{HEAD}the agent:\n\n> beta\n")).unwrap();
    let path = file.to_str().unwrap();
    assert!(record_of(path).is_none(), "nothing was kept yet");
    keep_record(&file, &record).unwrap();
    assert_eq!(record_path(&file), dir.join("quote-0000abcd-0123456789ab.json"));
    // What is asked for again is not read again: a frame draws the card of a sent message over and over.
    let other = dir.join("quote-0000abce-0123456789ab.md");
    std::fs::write(&other, format!("{HEAD}the agent:\n\n> beta\n")).unwrap();
    keep_record(&other, &record).unwrap();
    let words = sent_words(other.to_str().unwrap()).expect("a quote with its record has words");
    assert_eq!(words.label, record.label);
    assert_eq!(words.under, "Fix the login bug");
    assert!(words.tip.contains("Fix the login bug") && words.tip.contains("beta") && !words.tip.contains(HEAD), "{}", words.tip);
    // No record, no source: the chip is called by its kind and a press says that there is nowhere to go.
    assert!(sent_words(dir.join("quote-0000ffff-0123456789ab.md").to_str().unwrap()).is_none());
}

#[test]
fn the_tip_of_a_chip_names_its_source_and_says_when_it_shows_only_a_part() {
    let record = a_record();
    let short = tip_of(&record, "one\ntwo");
    assert!(short.contains("Fix the login bug") && short.contains("Claude Code"), "{short}");
    assert!(short.ends_with("\n\none\ntwo"), "the words follow in full: {short}");
    let many: String = (1..=40).map(|n| format!("line {n}\n")).collect();
    let cut = tip_of(&record, many.trim_end());
    assert!(cut.contains("line 16") && !cut.contains("line 17"), "{cut}");
    assert!(cut.lines().last().is_some_and(|last| !last.starts_with("line ")), "a tip that shows a part says so, on a line of its own: {cut}");
    let wide = tip_of(&record, &"w".repeat(TIP_LETTERS + 50));
    assert!(wide.lines().last().is_some_and(|last| !last.starts_with('w')), "a line that is cut says so as well: {wide}");
}
