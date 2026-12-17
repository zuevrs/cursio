use super::*;
use crate::testkit::mutate::thread_cpu_time;
use serde_json::json;
use std::io::Write as _;
#[cfg(unix)]
use std::os::unix::fs::PermissionsExt as _;
use std::time::Duration;

/// A folder of the test's own, empty.
fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("cursio-session-index-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn write_lines(path: &Path, lines: &[Value]) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    let mut file = File::create(path).unwrap();
    for line in lines {
        writeln!(file, "{line}").unwrap();
    }
}

fn said(who: Who, text: &str) -> Said {
    Said { who, at: None, text: text.into() }
}

fn record(id: &str, at: u64, messages: &[(Who, &str)]) -> Arc<Record> {
    Arc::new(Record {
        product: Product::Claude,
        id: id.to_string(),
        cwd: "/work/cursio".to_string(),
        title: format!("Title of {id}"),
        at,
        // Any file that is there: a hit is only shown when its file is.
        file: std::env::current_exe().unwrap(),
        len: 1,
        stamp: 1,
        messages: messages.iter().map(|(who, text)| said(*who, text)).collect(),
    })
}

fn texts(messages: &[Said]) -> Vec<&str> {
    messages.iter().map(|said| &*said.text).collect()
}

fn words(query: &str) -> Words {
    Words::parse(query).unwrap()
}

// ---- letters and words ---------------------------------------------------------------------------------------------

#[test]
fn letters_are_folded_to_what_a_person_types() {
    assert_eq!("Caf\u{e9} \u{c9}COLE Se\u{f1}or \u{141}\u{f3}d\u{17a}".chars().map(fold).collect::<String>(), "cafe ecole senor lodz");
    // Cyrillic: case goes and `ё` is `е`; `й` is a letter of its own and stays.
    assert_eq!("\u{41f}\u{440}\u{438}\u{432}\u{435}\u{442} \u{401}\u{43b}\u{43a}\u{430} \u{419}".chars().map(fold).collect::<String>(), "\u{43f}\u{440}\u{438}\u{432}\u{435}\u{442} \u{435}\u{43b}\u{43a}\u{430} \u{439}");
    // One letter for one letter, whatever the letter is.
    for letter in ['\u{130}', '\u{df}', '\u{1e9e}', '\u{1f468}', '\u{4e2d}', 'a', '0'] {
        let _ = fold(letter);
    }
}

/// b2728: the sigma that ends a word, written small (`ς`), is the sigma (`σ`) that a capital one is made small as, a letter at a time: `ΟΔΟΣ` is `οδος` to a search of the words, and so is `σίσυφος` for `ΣΊΣΥΦΟΣ`.
#[test]
fn the_small_sigma_that_ends_a_word_is_the_sigma_that_a_capital_one_is_made_small_as() {
    assert_eq!(fold('\u{3c2}'), '\u{3c3}');
    assert_eq!(fold('\u{3a3}'), '\u{3c3}');
    let (odos, odos_capital) = ("\u{3bf}\u{3b4}\u{3bf}\u{3c2}", "\u{39f}\u{394}\u{39f}\u{3a3}");
    let (sisyphus, sisyphus_capital) = ("\u{3c3}\u{3af}\u{3c3}\u{3c5}\u{3c6}\u{3bf}\u{3c2}", "\u{3a3}\u{38a}\u{3a3}\u{3a5}\u{3a6}\u{39f}\u{3a3}");
    for (text, query) in [(odos_capital, odos), (odos, odos_capital), (sisyphus_capital, sisyphus), (sisyphus, sisyphus_capital), (odos, odos)] {
        assert!(words(query).say(text), "{query:?} in {text:?}");
    }
    assert!(!words("\u{3bf}\u{3b4}\u{3bf}\u{3c2}").say("\u{3bf}\u{3b4}\u{3bf}\u{3c4}"), "another letter is another word");
}

#[test]
fn a_word_has_its_place_in_letters() {
    let mut found = Vec::new();
    tokens("Fix the caf\u{e9}-cache, 42x!", |word, from, to| found.push((word.to_string(), from, to)));
    assert_eq!(
        found,
        vec![("fix".to_string(), 0, 3), ("the".to_string(), 4, 7), ("cafe".to_string(), 8, 12), ("cache".to_string(), 13, 18), ("42x".to_string(), 20, 23)]
    );
}

#[test]
fn a_mark_that_is_a_letter_of_its_own_does_not_split_a_word() {
    // `e` and a combining acute: the same word as `cafe`, and the marks are counted in the places.
    let mut found = Vec::new();
    tokens("cafe\u{301} and \u{1f389} done", |word, from, to| found.push((word.to_string(), from, to)));
    assert_eq!(found, vec![("cafe".to_string(), 0, 5), ("and".to_string(), 6, 9), ("done".to_string(), 12, 16)]);
}

#[test]
fn kana_and_han_are_a_word_to_the_letter() {
    let mut found = Vec::new();
    tokens("\u{7f13}\u{5b58} cache", |word, _, _| found.push(word.to_string()));
    assert_eq!(found, vec!["\u{7f13}".to_string(), "\u{5b58}".to_string(), "cache".to_string()]);
    assert!(words("\u{7f13}\u{5b58}").say("\u{6211}\u{4eec}\u{9700}\u{8981}\u{7f13}\u{5b58}"));
}

#[test]
fn a_query_with_no_word_worth_looking_for_asks_for_nothing() {
    for query in ["", "  ", "a", "it is", "go", "?!", "1 2 3", "\u{1f389}"] {
        assert!(Words::parse(query).is_none(), "{query:?}");
    }
    assert!(Words::parse("go cache").is_some());
    // Each word once, in its order; no more than six.
    assert_eq!(words("Cache CACHE cache lock").list(), vec!["cache", "lock"]);
    assert_eq!(words("one1 two2 three3 four4 five5 six66 seven7 eight8").list().len(), MOST_WORDS);
}

#[test]
fn a_word_may_be_the_start_of_another_from_three_letters_and_not_before() {
    assert!(words("cach").say("the cache is cold"));
    assert!(words("Cach COLD").say("the cache is cold"));
    // Two letters must be a whole word.
    assert!(!words("ca cold").say("the cache is cold"));
    assert!(words("is cold").say("the cache is cold"));
    // Not in the middle of a word.
    assert!(!words("ache").say("the cache is cold"));
}

#[test]
fn case_and_accents_do_not_matter() {
    assert!(words("CAFE").say("A caf\u{e9} near the \u{c9}cole"));
    assert!(words("caf\u{e9} ecole").say("A CAFE near the ecole"));
    assert!(words("\u{43f}\u{440}\u{438}\u{432}\u{435}\u{442}").say("\u{41f}\u{420}\u{418}\u{412}\u{415}\u{422}, \u{43c}\u{438}\u{440}"));
    assert!(words("\u{435}\u{43b}\u{43a}\u{430}").say("\u{401}\u{43b}\u{43a}\u{430} stands"));
}

#[test]
fn every_word_must_be_in_the_message_in_any_order() {
    assert!(words("lockfile cache").say("the cache goes when the lockfile changes"));
    assert!(!words("lockfile cache").say("the cache goes when the file changes"));
}

// ---- reading the files of the agents -------------------------------------------------------------------------------

#[test]
fn claude_says_what_the_person_and_the_agent_said_and_nothing_more() {
    let dir = folder("claude");
    let file = dir.join("claude.jsonl");
    write_lines(
        &file,
        &[
            json!({"type": "user", "message": {"role": "user", "content": "Why is the cache cold?"}}),
            json!({"type": "assistant", "message": {"role": "assistant", "content": [
                {"type": "thinking", "thinking": "private thought words"},
                {"type": "text", "text": "Because the lockfile changed."},
                {"type": "tool_use", "id": "t1", "name": "Bash", "input": {"command": "echo toolsecret"}}
            ]}}),
            json!({"type": "user", "message": {"role": "user", "content": [{"type": "tool_result", "tool_use_id": "t1", "content": "toolsecret printed"}]}}),
            json!({"type": "user", "isMeta": true, "message": {"role": "user", "content": "meta words"}}),
            json!({"type": "assistant", "isSidechain": true, "message": {"content": [{"type": "text", "text": "sidechain words"}]}}),
            json!({"type": "user", "message": {"role": "user", "content": "<command-name>/clear</command-name>"}}),
            json!({"type": "user", "message": {"role": "user", "content": [
                {"type": "image", "source": {"type": "base64", "data": "AAAA"}},
                {"type": "text", "text": "look at this picture"}
            ]}}),
            json!({"type": "summary", "summary": "summary words"}),
            json!({"type": "file-history-snapshot", "snapshot": {"trackedFileBackups": {"a.rs": "filecontents"}}}),
        ],
    );
    let said = read_messages(Product::Claude, &file).unwrap();
    assert_eq!(texts(&said), vec!["Why is the cache cold?", "Because the lockfile changed.", "look at this picture"]);
    assert_eq!(said.iter().map(|said| said.who).collect::<Vec<_>>(), vec![Who::You, Who::Agent, Who::You]);
}

#[test]
fn codex_says_what_the_person_and_the_agent_said_and_nothing_more() {
    let dir = folder("codex");
    let file = dir.join("rollout.jsonl");
    write_lines(
        &file,
        &[
            json!({"type": "session_meta", "payload": {"id": "c1", "cwd": "/w"}}),
            json!({"type": "response_item", "payload": {"type": "message", "role": "user", "content": [{"type": "input_text", "text": "first ask"}]}}),
            json!({"type": "response_item", "payload": {"type": "message", "role": "user", "content": [{"type": "input_text", "text": "<environment_context>cwd</environment_context>"}]}}),
            json!({"type": "response_item", "payload": {"type": "message", "role": "developer", "content": [{"type": "input_text", "text": "developer rules"}]}}),
            json!({"type": "response_item", "payload": {"type": "reasoning", "summary": [{"type": "summary_text", "text": "reasoning words"}]}}),
            json!({"type": "response_item", "payload": {"type": "function_call", "name": "shell", "arguments": "{\"command\":[\"echo\",\"toolsecret\"]}"}}),
            json!({"type": "response_item", "payload": {"type": "function_call_output", "call_id": "c", "output": "toolsecret printed"}}),
            json!({"type": "response_item", "payload": {"type": "message", "role": "assistant", "content": [{"type": "output_text", "text": "the answer"}]}}),
            json!({"type": "event_msg", "payload": {"type": "agent_message", "message": "the answer again"}}),
        ],
    );
    assert_eq!(texts(&read_messages(Product::Codex, &file).unwrap()), vec!["first ask", "the answer"]);
}

#[test]
fn omp_and_pi_say_what_the_person_and_the_agent_said_and_nothing_more() {
    let dir = folder("omp");
    let file = dir.join("omp.jsonl");
    write_lines(
        &file,
        &[
            json!({"type": "session", "version": 3, "id": "o1", "cwd": "/w"}),
            json!({"type": "message", "message": {"role": "user", "content": "hello omp"}}),
            json!({"type": "message", "message": {"role": "assistant", "content": [
                {"type": "thinking", "thinking": "thought words"},
                {"type": "text", "text": "hi there"},
                {"type": "toolCall", "name": "edit", "arguments": {"path": "a.rs"}}
            ]}}),
            json!({"type": "message", "message": {"role": "toolResult", "content": [{"type": "text", "text": "toolsecret printed"}]}}),
        ],
    );
    for product in [Product::Omp, Product::Pi] {
        assert_eq!(texts(&read_messages(product, &file).unwrap()), vec!["hello omp", "hi there"]);
    }
}

#[test]
fn an_agent_that_keeps_no_file_has_nothing_to_read() {
    let dir = folder("cursor");
    let file = dir.join("cursor.jsonl");
    write_lines(&file, &[json!({"type": "user", "message": {"role": "user", "content": "words"}})]);
    assert!(read_messages(Product::Cursor, &file).unwrap().is_empty());
    assert!(read_messages(Product::OpenCode, &file).unwrap().is_empty());
}

#[test]
fn a_session_of_an_agent_that_keeps_no_file_is_not_a_source() {
    let past = |product| Past {
        product,
        id: "s1".into(),
        title: "Asked".into(),
        cwd: PathBuf::from("/w"),
        at: SystemTime::now(),
        file: Some(PathBuf::from("/tmp/s1.jsonl")),
        archived: false,
        named: false,
    };
    for product in [Product::Claude, Product::Codex, Product::Omp, Product::Pi] {
        assert!(Source::of(&past(product)).is_some(), "{product:?}");
    }
    // Their rows in the search are found by their titles, as they were, and say nothing of messages.
    for product in [Product::Cursor, Product::OpenCode, Product::Gemini, Product::Dsh] {
        assert!(Source::of(&past(product)).is_none(), "{product:?}");
    }
    let no_file = Past { file: None, ..past(Product::Claude) };
    assert!(Source::of(&no_file).is_none());
}

#[test]
fn an_empty_folder_and_a_missing_file_say_nothing() {
    let dir = folder("empty");
    assert!(read_messages(Product::Claude, &dir.join("missing.jsonl")).is_none());
    // A folder where a file should be is no file.
    assert!(read_messages(Product::Claude, &dir).is_none());
    let empty = dir.join("empty.jsonl");
    File::create(&empty).unwrap();
    assert!(read_messages(Product::Claude, &empty).unwrap().is_empty());
    let index = Index::build(Vec::new());
    assert_eq!((index.threads(), index.messages()), (0, 0));
    assert!(index.search(&words("anything"), 8).hits.is_empty());
}

#[test]
fn a_line_that_is_not_json_is_let_go_of() {
    let dir = folder("not-json");
    let file = dir.join("s.jsonl");
    let mut bytes = Vec::new();
    bytes.extend_from_slice(b"this is not json at all\n");
    bytes.extend_from_slice(json!({"type": "user", "message": {"content": "first words"}}).to_string().as_bytes());
    bytes.extend_from_slice(b"\n{\"type\":\"user\",\"message\":{\"content\":\"cut off\n");
    bytes.extend_from_slice(b"\xff\xfe not utf-8 \xc3\n");
    bytes.extend_from_slice(json!({"type": "assistant", "message": {"content": [{"type": "text", "text": "last words"}]}}).to_string().as_bytes());
    bytes.push(b'\n');
    std::fs::write(&file, bytes).unwrap();
    assert_eq!(texts(&read_messages(Product::Claude, &file).unwrap()), vec!["first words", "last words"]);
}

#[test]
fn a_transcript_that_is_being_written_is_read_up_to_its_last_whole_line() {
    let dir = folder("being-written");
    let file = dir.join("s.jsonl");
    let whole = json!({"type": "user", "message": {"content": "whole words"}}).to_string();
    let next = json!({"type": "assistant", "message": {"content": [{"type": "text", "text": "half written"}]}}).to_string();
    // The agent is half way through its next line: no newline yet, and not all of it.
    std::fs::write(&file, format!("{whole}\n{}", &next[..next.len() / 2])).unwrap();
    assert_eq!(texts(&read_messages(Product::Claude, &file).unwrap()), vec!["whole words"]);
    // The line is finished: the next read has it.
    std::fs::write(&file, format!("{whole}\n{next}\n")).unwrap();
    assert_eq!(texts(&read_messages(Product::Claude, &file).unwrap()), vec!["whole words", "half written"]);
    // A file that is whole to its last byte with no newline at the end is read whole too.
    std::fs::write(&file, format!("{whole}\n{next}")).unwrap();
    assert_eq!(read_messages(Product::Claude, &file).unwrap().len(), 2);
}

#[test]
fn a_message_of_fifty_megabytes_is_let_go_of_and_the_rest_is_read() {
    let dir = folder("fifty");
    let file = dir.join("s.jsonl");
    let mut out = File::create(&file).unwrap();
    writeln!(out, "{}", json!({"type": "user", "message": {"content": "before the big one"}})).unwrap();
    let big = "x".repeat(50 << 20);
    writeln!(out, "{{\"type\":\"user\",\"message\":{{\"content\":\"{big}\"}}}}").unwrap();
    writeln!(out, "{}", json!({"type": "assistant", "message": {"content": [{"type": "text", "text": "after the big one"}]}})).unwrap();
    drop(out);
    assert_eq!(texts(&read_messages(Product::Claude, &file).unwrap()), vec!["before the big one", "after the big one"]);
}

#[test]
fn a_message_under_the_bound_is_kept_to_its_first_letters_in_whole_clusters() {
    let dir = folder("long");
    let file = dir.join("s.jsonl");
    let family = "\u{1F468}\u{200d}\u{1F469}\u{200d}\u{1F467}\u{200d}\u{1F466}";
    let long = format!("{}{family}{}", "a".repeat(MOST_TEXT - 3), "b".repeat(100));
    write_lines(&file, &[json!({"type": "user", "message": {"content": long}})]);
    let said = read_messages(Product::Claude, &file).unwrap();
    // The family does not fit in what is left, so none of it is kept: never half of one.
    assert_eq!(said[0].text.chars().count(), MOST_TEXT - 3);
    assert!(said[0].text.chars().all(|letter| letter == 'a'));
}

#[test]
fn a_big_line_that_holds_what_a_tool_printed_is_not_parsed() {
    let dir = folder("tool-output");
    let file = dir.join("s.jsonl");
    let printed = "word ".repeat(BIG_LINE);
    write_lines(
        &file,
        &[
            json!({"type": "user", "message": {"content": [{"type": "tool_result", "tool_use_id": "t", "content": printed}]}}),
            json!({"type": "user", "message": {"content": "the real question"}}),
        ],
    );
    assert_eq!(texts(&read_messages(Product::Claude, &file).unwrap()), vec!["the real question"]);
}

#[test]
fn one_thread_cannot_take_more_than_its_share() {
    let dir = folder("share");
    let file = dir.join("s.jsonl");
    let mut out = File::create(&file).unwrap();
    let block = "w".repeat(MOST_TEXT);
    for _ in 0..(MOST_PER_THREAD / MOST_TEXT + 50) {
        writeln!(out, "{}", json!({"type": "user", "message": {"content": block}})).unwrap();
    }
    drop(out);
    let said = read_messages(Product::Claude, &file).unwrap();
    let bytes: usize = said.iter().map(|said| said.text.len()).sum();
    assert!((MOST_PER_THREAD..MOST_PER_THREAD + MOST_TEXT).contains(&bytes), "{bytes}");
}

// ---- asking it -----------------------------------------------------------------------------------------------------

fn the_things() -> Index {
    Index::build(vec![
        record("old", 100, &[(Who::You, "How do I clear the cache?"), (Who::Agent, "Delete the cache folder and rebuild.")]),
        record("new", 300, &[(Who::You, "Why is the build slow?"), (Who::Agent, "The lockfile changed, so the cached layers are gone.")]),
        record("mid", 200, &[(Who::You, "The lockfile has a cache problem"), (Who::Agent, "Nothing to say about that.")]),
    ])
}

#[test]
fn a_hit_is_a_message_that_holds_every_word() {
    let found = the_things().search(&words("lockfile cache"), 8);
    // `mid` has both in one message (the words themselves); `new` has `cached` (only the beginning of `cache`); `old` has no lockfile.
    let ids: Vec<&str> = found.hits.iter().map(|hit| hit.id.as_str()).collect();
    assert_eq!(ids, vec!["mid", "new"]);
    assert_eq!(found.more, 0);
    assert_eq!(found.hits[0].who, Who::You);
    assert_eq!(found.hits[1].who, Who::Agent);
}

#[test]
fn two_words_said_in_different_messages_are_no_hit() {
    let index = Index::build(vec![record("apart", 100, &[(Who::You, "The lockfile is stale"), (Who::Agent, "Clear the cache then")])]);
    assert!(index.search(&words("lockfile cache"), 8).hits.is_empty());
    assert_eq!(index.search(&words("lockfile"), 8).hits.len(), 1);
}

#[test]
fn a_word_nobody_said_finds_nothing() {
    assert!(the_things().search(&words("zebra"), 8).hits.is_empty());
    assert!(the_things().search(&words("cache zebra"), 8).hits.is_empty());
    // Nothing is nothing: no hit, and no Threads said to be there beyond the ones that are shown.
    assert_eq!(the_things().search(&words("zebra"), 8).more, 0);
    assert_eq!(the_things().search(&words("cache zebra"), 8).more, 0);
}

#[test]
fn the_words_themselves_come_before_words_that_only_begin_with_them_then_the_newer() {
    let index = Index::build(vec![
        record("a", 100, &[(Who::You, "the cached thing")]),
        record("b", 200, &[(Who::You, "the cache thing")]),
        record("c", 300, &[(Who::You, "the cachet thing")]),
        record("d", 50, &[(Who::You, "the cache again")]),
    ]);
    let ids: Vec<String> = index.search(&words("cache"), 8).hits.into_iter().map(|hit| hit.id).collect();
    assert_eq!(ids, vec!["b", "d", "c", "a"]);
}

#[test]
fn a_thread_gives_one_row_and_the_rest_are_counted() {
    let many: Vec<(Who, &str)> = vec![(Who::You, "cache one"), (Who::Agent, "cache two"), (Who::You, "cache three")];
    let index = Index::build((0..12).map(|at| record(&format!("t{at}"), 1000 + at, &many)).collect());
    let found = index.search(&words("cache"), 8);
    assert_eq!(found.hits.len(), 8);
    assert_eq!(found.more, 4);
    let mut ids: Vec<&str> = found.hits.iter().map(|hit| hit.id.as_str()).collect();
    ids.sort();
    ids.dedup();
    assert_eq!(ids.len(), 8);
    // The newest Threads are the ones shown.
    assert_eq!(found.hits[0].id, "t11");
}

#[test]
fn a_hit_knows_how_many_messages_before_it_say_the_words() {
    let index = Index::build(vec![
        record("first", 100, &[(Who::You, "cached once"), (Who::Agent, "nothing"), (Who::You, "the cache itself")]),
        record("second", 90, &[(Who::You, "the cache itself"), (Who::Agent, "cached too")]),
    ]);
    let found = index.search(&words("cache"), 8);
    // The best message of `first` is its third (`cache` itself) and one message before it says `cache` too.
    assert_eq!((found.hits[0].id.as_str(), found.hits[0].nth), ("first", 1));
    assert_eq!((found.hits[1].id.as_str(), found.hits[1].nth), ("second", 0));
    assert!(found.hits[0].words.say("a cache"));
}

#[test]
fn a_thread_that_is_in_the_list_by_its_title_is_found_by_what_else_was_said_in_it() {
    let index = Index::build(vec![
        // The title is its first ask, and an answer says the word too.
        record("both", 300, &[(Who::You, "Clear the cache"), (Who::Agent, "The cache folder is gone.")]),
        // Only the first ask says it, and the row that holds the title has it whole.
        record("only", 200, &[(Who::You, "Clear the cache"), (Who::Agent, "Done.")]),
        // The agent spoke first: that is not what a title is made of.
        record("agent", 100, &[(Who::Agent, "The cache is warm."), (Who::You, "Fine.")]),
        record("other", 50, &[(Who::Agent, "A cache again.")]),
    ]);
    let titled: Vec<(Product, String)> = ["both", "only", "agent"].iter().map(|id| (Product::Claude, id.to_string())).collect();
    let found = index.search_beyond(&words("cache"), 8, &titled, &[]);
    let said: Vec<(&str, Who)> = found.hits.iter().map(|hit| (hit.id.as_str(), hit.who)).collect();
    assert_eq!(said, vec![("both", Who::Agent), ("agent", Who::Agent), ("other", Who::Agent)]);
    assert_eq!(found.more, 0);
    // The message that is lit in the Thread is counted among all that say the words, the first ask too: `both` has it before its answer.
    assert_eq!(found.hits[0].nth, 1);
    // A Thread that only its first ask says is not counted in what is more, and the cut still shows the most there is room for.
    let cut = index.search_beyond(&words("cache"), 2, &titled, &[]);
    assert_eq!((cut.hits.len(), cut.more), (2, 1));
    // With no Thread titled the first ask is a message like the others.
    let all = index.search(&words("cache"), 8);
    assert_eq!(all.hits.iter().map(|hit| hit.id.as_str()).collect::<Vec<_>>(), vec!["both", "only", "agent", "other"]);
    assert_eq!(all.hits[0].who, Who::You);
}

#[test]
fn a_thread_that_was_deleted_after_it_was_indexed_is_dropped_quietly() {
    let dir = folder("deleted");
    let keep = dir.join("keep.jsonl");
    let gone = dir.join("gone.jsonl");
    for file in [&keep, &gone] {
        write_lines(file, &[json!({"type": "user", "message": {"content": "the lockfile words"}})]);
    }
    let sources: Vec<Source> = [("keep", &keep, 200u64), ("gone", &gone, 300)]
        .iter()
        .map(|(id, file, at)| Source {
            product: Product::Claude,
            id: id.to_string(),
            cwd: "/w".into(),
            title: format!("Title {id}"),
            at: UNIX_EPOCH + Duration::from_secs(*at),
            file: (*file).clone(),
        })
        .collect();
    let path = dir.join("index").join(FILE);
    let Refreshed::New(index) = refresh(&path, &sources, 1 << 20, None) else { panic!("not new") };
    assert_eq!(index.search(&words("lockfile"), 8).hits.len(), 2);
    std::fs::remove_file(&gone).unwrap();
    let found = index.search(&words("lockfile"), 8);
    assert_eq!(found.hits.iter().map(|hit| hit.id.as_str()).collect::<Vec<_>>(), vec!["keep"]);
    assert_eq!(found.more, 0);
}

#[test]
fn threads_whose_whole_folder_was_taken_away_are_dropped_as_the_ones_whose_file_was_and_the_others_stay() {
    let dir = folder("folder-gone");
    let files = [("keep", "kept/keep.jsonl", 200u64), ("a", "days/one/a.jsonl", 300), ("b", "days/one/b.jsonl", 310), ("c", "days/two/c.jsonl", 320), ("d", "days/one/d.jsonl", 330)];
    for (_, file, _) in files {
        write_lines(&dir.join(file), &[json!({"type": "user", "message": {"content": "the lockfile words"}})]);
    }
    let sources: Vec<Source> = files
        .iter()
        .map(|(id, file, at)| Source {
            product: Product::Claude,
            id: id.to_string(),
            cwd: "/w".into(),
            title: format!("Title {id}"),
            at: UNIX_EPOCH + Duration::from_secs(*at),
            file: dir.join(file),
        })
        .collect();
    let path = dir.join("index").join(FILE);
    let Refreshed::New(index) = refresh(&path, &sources, 1 << 20, None) else { panic!("not new") };
    assert_eq!(index.search(&words("lockfile"), 8).hits.len(), 5);
    // A folder that holds three of them is taken away, and one file of the folder that is left.
    std::fs::remove_dir_all(dir.join("days/one")).unwrap();
    std::fs::remove_file(dir.join("days/two/c.jsonl")).unwrap();
    let found = index.search(&words("lockfile"), 8);
    assert_eq!(found.hits.iter().map(|hit| hit.id.as_str()).collect::<Vec<_>>(), vec!["keep"]);
    assert_eq!(found.more, 0);
    // A folder that was found missing is not remembered from one search to the next: when it is back, what is written in it is found again (and what
    // is not written in it is still gone).
    write_lines(&dir.join("days/one/a.jsonl"), &[json!({"type": "user", "message": {"content": "the lockfile words"}})]);
    let mut again: Vec<String> = index.search(&words("lockfile"), 8).hits.into_iter().map(|hit| hit.id).collect();
    again.sort();
    assert_eq!(again, ["a", "keep"]);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn what_is_found_is_shown_as_a_sentence_with_the_words_marked() {
    let index = Index::build(vec![record(
        "s",
        1,
        &[(Who::Agent, "Intro sentence here. The cache is invalidated when the lockfile changes, so rebuild it. Later text follows.")],
    )]);
    let hit = index.search(&words("lockfile"), 8).hits.remove(0);
    // The line begins a few words before the first word (LEAD letters, the word that the cut tears let go of), so that a narrow row shows the word:
    // the whole sentence of 66 letters is not what it shows. It ends where the sentence does.
    assert_eq!(hit.sentence, "\u{2026}when the lockfile changes, so rebuild it.");
    let marked: String = hit.sentence.chars().enumerate().filter(|(at, _)| hit.marks.contains(at)).map(|(_, letter)| letter).collect();
    assert_eq!(marked, "lockfile");
}

#[test]
fn a_long_message_is_cut_at_whole_words_with_an_ellipsis() {
    let text = "alpha beta gamma delta epsilon zeta eta theta iota kappa lambda mu nu xi omicron pi rho sigma tau upsilon phi chi psi omega \
                and then the lockfile came along with many more words that go on and on without any full stop at all until the very end of it";
    let index = Index::build(vec![record("s", 1, &[(Who::Agent, text)])]);
    let hit = index.search(&words("lockfile"), 8).hits.remove(0);
    assert!(hit.sentence.starts_with('\u{2026}') && hit.sentence.ends_with('\u{2026}'), "{}", hit.sentence);
    assert!(hit.sentence.contains("the lockfile came along"));
    // No word is torn at either end.
    let inner = hit.sentence.trim_matches('\u{2026}');
    for word in [inner.split(' ').next().unwrap(), inner.rsplit(' ').next().unwrap()] {
        assert!(text.split(' ').any(|whole| whole == word), "{word}");
    }
    assert!(hit.sentence.chars().count() <= LEAD + REACH + 4);
}

#[test]
fn a_sentence_never_tears_a_cluster_and_is_one_line() {
    let family = "\u{1F468}\u{200d}\u{1F469}\u{200d}\u{1F467}\u{200d}\u{1F466}";
    let text = format!("{}\n\n  {family}   the   lockfile   changed {}", "x ".repeat(80), family.repeat(30));
    let index = Index::build(vec![record("s", 1, &[(Who::You, &text)])]);
    let hit = index.search(&words("lockfile"), 8).hits.remove(0);
    assert!(!hit.sentence.contains('\n') && !hit.sentence.contains("  "), "{:?}", hit.sentence);
    // A family that is there is whole: the joiners are never at an end.
    assert!(!hit.sentence.trim_end_matches('\u{2026}').ends_with('\u{200d}'));
    assert!(!hit.sentence.starts_with('\u{200d}'));
}

#[test]
fn text_that_is_not_ascii_is_found_and_shown() {
    let index = Index::build(vec![
        record("ru", 3, &[(Who::You, "\u{41a}\u{430}\u{43a} \u{43e}\u{447}\u{438}\u{441}\u{442}\u{438}\u{442}\u{44c} \u{43a}\u{44d}\u{448}? \u{41f}\u{440}\u{438}\u{432}\u{435}\u{442}, \u{401}\u{43b}\u{43a}\u{430}!")]),
        record("fr", 2, &[(Who::Agent, "Le caf\u{e9} pr\u{e8}s de l'\u{c9}cole est ferm\u{e9}.")]),
        record("zh", 1, &[(Who::Agent, "\u{6211}\u{4eec}\u{9700}\u{8981}\u{6e05}\u{9664}\u{7f13}\u{5b58}\u{3002}")]),
    ]);
    let ids = |query: &str| -> Vec<String> { index.search(&words(query), 8).hits.into_iter().map(|hit| hit.id).collect() };
    assert_eq!(ids("\u{43a}\u{44d}\u{448}"), vec!["ru"]);
    assert_eq!(ids("\u{435}\u{43b}\u{43a}\u{430}"), vec!["ru"]);
    assert_eq!(ids("CAFE ECOLE"), vec!["fr"]);
    assert_eq!(ids("\u{7f13}\u{5b58}"), vec!["zh"]);
    let hit = index.search(&words("ecole"), 8).hits.remove(0);
    assert!(hit.sentence.contains("\u{c9}cole"));
    let marked: String = hit.sentence.chars().enumerate().filter(|(at, _)| hit.marks.contains(at)).map(|(_, letter)| letter).collect();
    assert_eq!(marked, "\u{c9}cole");
}

// ---- keeping it ----------------------------------------------------------------------------------------------------

#[test]
fn the_index_is_the_bytes_of_its_file_and_back() {
    let index = the_things();
    let bytes = index.to_bytes();
    let back = Index::from_bytes(&bytes).unwrap();
    assert_eq!((back.threads(), back.messages()), (3, 6));
    let ids = |index: &Index| -> Vec<String> { index.search(&words("cache"), 8).hits.into_iter().map(|hit| hit.id).collect() };
    assert_eq!(ids(&index), ids(&back));
}

#[test]
fn bytes_that_are_not_an_index_are_none() {
    let bytes = the_things().to_bytes();
    assert!(Index::from_bytes(&[]).is_none());
    assert!(Index::from_bytes(b"short").is_none());
    assert!(Index::from_bytes(&vec![0u8; 4096]).is_none());
    // Cut short, a letter changed, a letter added, another version.
    assert!(Index::from_bytes(&bytes[..bytes.len() - 9]).is_none());
    for at in [0, 9, bytes.len() / 2, bytes.len() - 9] {
        let mut changed = bytes.clone();
        changed[at] ^= 0x55;
        assert!(Index::from_bytes(&changed).is_none(), "{at}");
    }
    let mut longer = bytes.clone();
    longer.insert(20, b'x');
    assert!(Index::from_bytes(&longer).is_none());
    // A count that the rest could never hold, with a sum that is right, is no index and takes no room to find out.
    let mut huge = MAGIC.to_vec();
    huge.extend_from_slice(&u32::MAX.to_le_bytes());
    let sum = checksum(&huge);
    huge.extend_from_slice(&sum.to_le_bytes());
    assert!(Index::from_bytes(&huge).is_none());
}

fn sources_in(dir: &Path, count: usize) -> Vec<Source> {
    (0..count)
        .map(|at| {
            let file = dir.join(format!("s{at}.jsonl"));
            write_lines(
                &file,
                &[
                    json!({"type": "user", "message": {"content": format!("question number {at} about the lockfile")}}),
                    json!({"type": "assistant", "message": {"content": [{"type": "text", "text": format!("answer number {at} says rebuild")}]}}),
                ],
            );
            Source {
                product: Product::Claude,
                id: format!("s{at}"),
                cwd: "/w".into(),
                title: format!("Session {at}"),
                at: UNIX_EPOCH + Duration::from_secs(1_000 + at as u64),
                file,
            }
        })
        .collect()
}

#[cfg(unix)]
#[test]
fn the_file_is_for_the_person_alone_and_the_folder_too() {
    let dir = folder("modes");
    let sources = sources_in(&dir.join("sessions"), 3);
    let path = dir.join("home").join("deeper").join(FILE);
    assert!(matches!(refresh(&path, &sources, 1 << 20, None), Refreshed::New(_)));
    let mode = |path: &Path| std::fs::metadata(path).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode(&path), 0o600);
    assert_eq!(mode(path.parent().unwrap()), 0o700);
    assert_eq!(mode(&path.parent().unwrap().join(LOCK)), 0o600);
    // And a file that comes after the first has the same mode.
    std::fs::remove_file(&sources[0].file).unwrap();
    assert!(matches!(refresh(&path, &sources, 1 << 20, None), Refreshed::New(_)));
    assert_eq!(mode(&path), 0o600);
    assert_eq!(Index::load(&path, 1 << 20).unwrap().threads(), 2);
}

#[test]
fn a_refresh_reads_what_is_new_and_changed_and_nothing_else() {
    let dir = folder("refresh");
    let sources = sources_in(&dir.join("sessions"), 3);
    let path = dir.join("home").join(FILE);
    let Refreshed::New(first) = refresh(&path, &sources, 1 << 20, None) else { panic!("not new") };
    assert_eq!((first.threads(), first.messages()), (3, 6));
    // Nothing changed: nothing is read, nothing is written (the file is not touched).
    let written = std::fs::metadata(&path).unwrap().modified().unwrap();
    std::thread::sleep(Duration::from_millis(20));
    assert!(matches!(refresh(&path, &sources, 1 << 20, Some(&*first)), Refreshed::Same));
    assert!(matches!(refresh(&path, &sources, 1 << 20, None), Refreshed::Same));
    assert_eq!(std::fs::metadata(&path).unwrap().modified().unwrap(), written);
    // A session that grew is read again.
    let mut grown = std::fs::OpenOptions::new().append(true).open(&sources[1].file).unwrap();
    writeln!(grown, "{}", json!({"type": "user", "message": {"content": "one more thing about zebras"}})).unwrap();
    drop(grown);
    let Refreshed::New(second) = refresh(&path, &sources, 1 << 20, Some(&*first)) else { panic!("not new") };
    assert_eq!(second.messages(), 7);
    assert_eq!(second.search(&words("zebras"), 8).hits.len(), 1);
    // A new session is added, a deleted one is dropped, and the index on the disk is what the window has.
    let mut more = sources.clone();
    more.extend(sources_in(&dir.join("other"), 1).into_iter().map(|source| Source { id: "fresh".into(), at: UNIX_EPOCH + Duration::from_secs(9_999), ..source }));
    std::fs::remove_file(&sources[0].file).unwrap();
    let Refreshed::New(third) = refresh(&path, &more, 1 << 20, Some(&*second)) else { panic!("not new") };
    assert_eq!(third.threads(), 3);
    assert_eq!(third.search(&words("lockfile"), 8).hits[0].id, "fresh");
    assert_eq!(Index::load(&path, 1 << 20).unwrap().threads(), 3);
}

#[test]
fn nothing_to_read_leaves_no_file() {
    let dir = folder("nothing");
    let path = dir.join("home").join(FILE);
    let Refreshed::New(index) = refresh(&path, &[], 1 << 20, None) else { panic!("not new") };
    assert_eq!(index.threads(), 0);
    assert!(!path.exists());
}

#[test]
fn when_it_is_full_the_oldest_fall_out_first() {
    let dir = folder("full");
    let sources = sources_in(&dir.join("sessions"), 6);
    let path = dir.join("home").join(FILE);
    let one = Index::build(vec![record("x", 1, &[(Who::You, "question number 0 about the lockfile"), (Who::Agent, "answer number 0 says rebuild")])]).cost();
    // Room for a little more than three Threads of this size.
    let limit = one * 3 + one / 2;
    let Refreshed::New(index) = refresh(&path, &sources, limit, None) else { panic!("not new") };
    assert!(index.threads() >= 2 && index.threads() <= 4, "{}", index.threads());
    assert!(index.cost() <= limit);
    let ids: Vec<String> = index.search(&words("lockfile"), 8).hits.into_iter().map(|hit| hit.id).collect();
    // The newest are what stays: s5, s4, s3 ...
    for (place, id) in ids.iter().enumerate() {
        assert_eq!(*id, format!("s{}", 5 - place));
    }
    assert!(std::fs::metadata(&path).unwrap().len() <= limit * 2);
    // A file that is bigger than the size allows is not read at all.
    assert!(Index::load(&path, 100).is_none());
}

#[test]
fn a_refresh_that_another_cursio_is_at_is_left_to_it() {
    let dir = folder("busy");
    let sources = sources_in(&dir.join("sessions"), 2);
    let path = dir.join("home").join(FILE);
    let held = Lock::take(path.parent().unwrap()).unwrap();
    assert!(matches!(refresh(&path, &sources, 1 << 20, None), Refreshed::Busy));
    assert!(!path.exists());
    drop(held);
    assert!(matches!(refresh(&path, &sources, 1 << 20, None), Refreshed::New(_)));
}

#[test]
fn two_cursios_on_one_folder_never_leave_a_torn_index() {
    let dir = folder("two");
    let sources = Arc::new(sources_in(&dir.join("sessions"), 40));
    let path = Arc::new(dir.join("home").join(FILE));
    let stop = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let writers: Vec<_> = (0..3)
        .map(|_| {
            let (sources, path) = (Arc::clone(&sources), Arc::clone(&path));
            std::thread::spawn(move || {
                for round in 0..8 {
                    // Alternate between work that changes the file and work that does not.
                    let take = if round % 2 == 0 { sources.len() } else { sources.len() - 5 };
                    refresh(&path, &sources[..take], 1 << 20, None);
                }
            })
        })
        .collect();
    let reader = {
        let (path, stop) = (Arc::clone(&path), Arc::clone(&stop));
        std::thread::spawn(move || {
            let mut seen = 0;
            while !stop.load(std::sync::atomic::Ordering::Relaxed) {
                // A file is there whole or not there: never a half of one.
                if path.exists() {
                    let index = Index::load(&path, 1 << 20).expect("a torn index");
                    assert!(index.threads() == 40 || index.threads() == 35, "{}", index.threads());
                    seen += 1;
                }
            }
            seen
        })
    };
    for writer in writers {
        writer.join().unwrap();
    }
    stop.store(true, std::sync::atomic::Ordering::Relaxed);
    reader.join().unwrap();
    let last = Index::load(&path, 1 << 20).unwrap();
    assert!(last.threads() == 40 || last.threads() == 35);
}

#[test]
fn turning_it_off_takes_the_index_away() {
    let dir = folder("forget");
    let sources = sources_in(&dir.join("sessions"), 2);
    let path = dir.join("home").join(FILE);
    refresh(&path, &sources, 1 << 20, None);
    assert!(path.exists());
    forget(&path);
    assert!(!path.exists() && !path.parent().unwrap().join(LOCK).exists());
    // Taking away what is not there is no harm.
    forget(&path);
}

#[test]
fn the_size_in_the_config_is_in_megabytes_and_zero_is_off() {
    assert_eq!(limit_of(0), None);
    assert_eq!(limit_of(1), Some(1 << 20));
    assert_eq!(limit_of(DEFAULT_MB), Some(64 << 20));
}

// ---- how fast ------------------------------------------------------------------------------------------------------

/// A made-up Thread of `messages` short messages, from a vocabulary that has the spread of a language: a few words that everything says
/// and many that few do.
fn synthetic(count: usize, messages: usize) -> Vec<Arc<Record>> {
    let mut state = 0x2545_f491_4f6c_dd1du64;
    let mut next = move || {
        state ^= state >> 12;
        state ^= state << 25;
        state ^= state >> 27;
        state.wrapping_mul(0x2545_f491_4f6c_dd1d) >> 33
    };
    let vocabulary: Vec<String> = (0..6_000).map(|at| format!("{}{}", ["cache", "build", "lock", "agent", "thread", "file", "test", "error", "fix", "merge"][at % 10], at)).collect();
    let common = ["the", "and", "that", "with", "this", "for", "are", "was", "not", "you"];
    (0..count)
        .map(|at| {
            let said: Vec<Said> = (0..messages)
                .map(|place| {
                    let mut line = String::new();
                    for _ in 0..9 {
                        let word = if next() % 3 == 0 { &vocabulary[(next() % 6_000) as usize] } else { common[(next() % 10) as usize] };
                        line.push_str(word);
                        line.push(' ');
                    }
                    said(if place % 2 == 0 { Who::You } else { Who::Agent }, &line)
                })
                .collect();
            Arc::new(Record {
                product: Product::Claude,
                id: format!("synthetic-{at}"),
                cwd: "/work".into(),
                title: format!("Thread {at}"),
                at: at as u64,
                file: std::env::current_exe().unwrap(),
                len: 1,
                stamp: 1,
                messages: said,
            })
        })
        .collect()
}

#[test]
fn a_query_on_ten_thousand_sessions_takes_far_less_than_fifty_milliseconds() {
    let records = synthetic(10_000, 12);
    let began = thread_cpu_time();
    let index = Index::build(records);
    let built = thread_cpu_time() - began;
    assert_eq!((index.threads(), index.messages()), (10_000, 120_000));
    let mut slowest = Duration::ZERO;
    // A word that few say, two words, a beginning that many words share, and words that nothing says.
    for query in ["cache1230", "cache1230 lock1232", "cac", "build thread the", "zebra", "the and that"] {
        let words = words(query);
        let began = thread_cpu_time();
        let found = index.search(&words, 8);
        let took = thread_cpu_time() - began;
        eprintln!("session_index: {query:?}: {} hits and {} more in {took:?} (index of 10,000 Threads built in {built:?}, {} KiB)", found.hits.len(), found.more, index.cost() >> 10);
        slowest = slowest.max(took);
    }
    assert!(slowest < Duration::from_millis(50), "{slowest:?}");
}
