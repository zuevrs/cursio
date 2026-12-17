//! What a plugin is told of a message (`plugin_message::subject`): the one message, its identity, and nothing that a person does not see in it.

use serde_json::{Value as Json, json};

use super::subject::*;
use super::{API, Role};

fn facts(role: Role, text: &str) -> Facts<'_> {
    Facts { role, session: "session-one", ix: 4, text, blocks: Vec::new(), files: Vec::new(), agent: "" }
}

fn block(kind: BlockKind, text: &str) -> BlockFact {
    BlockFact { kind, level: 0, lang: String::new(), text: text.to_string() }
}

fn keys(subject: &Subject) -> Vec<String> {
    let mut keys: Vec<String> = subject.json.as_object().expect("a table").keys().cloned().collect();
    keys.sort();
    keys
}

#[test]
fn a_message_has_the_same_identity_each_time_and_another_message_has_another() {
    let again = of(&facts(Role::Agent, "one")).id;
    assert_eq!(of(&facts(Role::Agent, "one")).id, again);
    // The identity is the place of the message in its Thread, so the words of a message that is written again do not change it.
    assert_eq!(of(&facts(Role::Agent, "other words")).id, again);
    let mut next = facts(Role::Agent, "one");
    next.ix = 5;
    assert_ne!(of(&next).id, again);
    let mut elsewhere = facts(Role::Agent, "one");
    elsewhere.session = "session-two";
    assert_ne!(of(&elsewhere).id, again);
    assert!(!again.contains("session-one"), "the session's own words are not in the identity: {again}");
}

#[test]
fn the_identity_is_made_of_the_low_bits_of_the_session_number_and_the_place() {
    assert_eq!(id_of(0x1_2345_6789, 7), "23456789-7");
    assert_eq!(id_of(1, 2), "00000001-2");
    assert_eq!(id_of(session_number("a"), 3), id_of(session_number("a"), 3));
}

#[test]
fn the_revision_follows_the_words_the_role_and_the_files_and_nothing_else() {
    let files = vec!["a.txt".to_string()];
    let base = rev_of(Role::Agent, "words", &files);
    assert_eq!(rev_of(Role::Agent, "words", &files), base);
    assert_ne!(rev_of(Role::Agent, "words!", &files), base);
    assert_ne!(rev_of(Role::User, "words", &files), base);
    assert_ne!(rev_of(Role::Agent, "words", &[]), base);
    assert_ne!(rev_of(Role::Agent, "words", &["b.txt".to_string()]), base);
    // Where one part ends and the next begins counts.
    assert_ne!(rev_of(Role::Agent, "ab", &["c".to_string()]), rev_of(Role::Agent, "a", &["bc".to_string()]));
    assert_eq!(of(&facts(Role::Agent, "words")).rev, rev_of(Role::Agent, "words", &[]));
}

#[test]
fn only_a_message_that_has_words_and_is_not_huge_is_offered() {
    assert!(!offered(""));
    assert!(!offered("  \n\t "));
    assert!(offered("hi"));
    assert!(offered(&"a".repeat(MAX_MESSAGE)));
    assert!(!offered(&"a".repeat(MAX_MESSAGE + 1)));
}

#[test]
fn the_subject_holds_what_a_person_sees_in_the_message_and_the_keys_say_so() {
    let text = "Hello **world**\n\n```rust\nfn main() {}\n```";
    let mut said = facts(Role::Agent, text);
    said.agent = "Claude";
    said.files = vec!["notes.md".to_string()];
    said.blocks = vec![
        block(BlockKind::Prose, "Hello **world**"),
        BlockFact { lang: "rust".to_string(), ..block(BlockKind::Code, "fn main() {}") },
        BlockFact { level: 9, ..block(BlockKind::Heading, "Title") },
        BlockFact { level: 0, ..block(BlockKind::Heading, "Zero") },
    ];
    let subject = of(&said);
    assert_eq!(
        keys(&subject),
        ["agent", "api", "blocks", "blocks_cut", "bytes", "cut", "files", "files_cut", "id", "role", "text", "words"],
        "a plugin is told these and no more"
    );
    let json = &subject.json;
    assert_eq!(json["api"], json!(API));
    assert_eq!(json["id"], json!(subject.id));
    assert_eq!(json["role"], json!("agent"));
    assert_eq!(json["text"], json!(text));
    assert_eq!(json["cut"], json!(false));
    assert_eq!(json["bytes"], json!(text.len()));
    assert_eq!(json["words"], json!(text.split_whitespace().count()));
    assert_eq!(json["files"], json!(["notes.md"]));
    assert_eq!(json["agent"], json!("Claude"));
    assert_eq!(subject.blocks, 4);
    assert_eq!(json["blocks"][0], json!({ "index": 1, "kind": "prose", "text": "Hello **world**", "cut": false }));
    assert_eq!(json["blocks"][1], json!({ "index": 2, "kind": "code", "text": "fn main() {}", "cut": false, "lang": "rust" }));
    assert_eq!(json["blocks"][2]["level"], json!(6), "a heading's level is from 1 to 6");
    assert_eq!(json["blocks"][3]["level"], json!(1));
    assert_eq!(json["blocks_cut"], json!(false));
    assert_eq!(json["files_cut"], json!(false));
}

#[test]
fn what_the_person_said_has_no_agent_and_the_subject_says_who_said_it() {
    let subject = of(&facts(Role::User, "please"));
    assert!(subject.json.get("agent").is_none());
    assert_eq!(subject.json["role"], json!("user"));
}

#[test]
fn long_words_are_cut_whole_and_the_subject_says_it_cut() {
    let long = "a".repeat(MAX_TEXT + 100);
    let subject = of(&facts(Role::Agent, &long));
    assert_eq!(subject.json["text"].as_str().map(str::len), Some(MAX_TEXT));
    assert_eq!(subject.json["cut"], json!(true));
    assert_eq!(subject.json["bytes"], json!(MAX_TEXT + 100));

    // A cut never falls inside a character.
    let wide = format!("a{}", "\u{e9}".repeat(MAX_TEXT));
    let subject = of(&facts(Role::Agent, &wide));
    let kept = subject.json["text"].as_str().expect("words").len();
    assert!(kept <= MAX_TEXT && kept + 4 > MAX_TEXT, "{kept} bytes kept");
    assert_eq!(subject.json["cut"], json!(true));
    // The revision is of the whole words, not of the part that a plugin was told.
    assert_eq!(subject.rev, rev_of(Role::Agent, &wide, &[]));
}

#[test]
fn the_blocks_and_the_files_that_are_listed_are_few_and_short_and_the_subject_says_what_it_left_out() {
    let mut many = facts(Role::Agent, "text");
    many.blocks = (0..MAX_BLOCKS + 6).map(|at| block(BlockKind::Prose, &format!("block {at}"))).collect();
    many.blocks[0].text = "b".repeat(MAX_BLOCK_TEXT + 5);
    many.files = (0..MAX_FILES + 4).map(|at| format!("file-{at}.txt")).collect();
    many.files[0] = "f".repeat(300);
    many.agent = "x";
    let subject = of(&many);
    let json = &subject.json;
    assert_eq!(subject.blocks, MAX_BLOCKS);
    assert_eq!(json["blocks"].as_array().map(Vec::len), Some(MAX_BLOCKS));
    assert_eq!(json["blocks_cut"], json!(true));
    assert_eq!(json["blocks"][0]["text"].as_str().map(str::len), Some(MAX_BLOCK_TEXT));
    assert_eq!(json["blocks"][0]["cut"], json!(true));
    assert_eq!(json["blocks"][1]["cut"], json!(false));
    assert_eq!(json["blocks"][MAX_BLOCKS - 1]["index"], json!(MAX_BLOCKS));
    assert_eq!(json["files"].as_array().map(Vec::len), Some(MAX_FILES));
    assert_eq!(json["files"][0].as_str().map(|name| name.chars().count()), Some(120));
    assert_eq!(json["files_cut"], json!(true));
}

#[test]
fn the_agents_name_and_a_language_are_held_to_a_few_letters() {
    let mut said = facts(Role::Agent, "text");
    let name = "n".repeat(200);
    said.agent = &name;
    said.blocks = vec![BlockFact { lang: "l".repeat(200), ..block(BlockKind::Code, "x") }];
    let json: Json = of(&said).json;
    assert_eq!(json["agent"].as_str().map(|text| text.chars().count()), Some(64));
    assert_eq!(json["blocks"][0]["lang"].as_str().map(|text| text.chars().count()), Some(40));
}

#[test]
fn only_a_block_of_code_names_a_language_and_only_when_it_has_one() {
    let mut said = facts(Role::Agent, "text");
    said.blocks = vec![
        block(BlockKind::Code, "no language"),
        BlockFact { lang: "rust".to_string(), ..block(BlockKind::Prose, "prose") },
    ];
    let json = of(&said).json;
    assert!(json["blocks"][0].get("lang").is_none());
    assert!(json["blocks"][1].get("lang").is_none());
}
