use super::*;
use crate::testkit::{hostile, scratch};
use serde_json::json;
use std::time::Duration;
use crate::project::threads::GOES_ON;

/// Noon, UTC, on 2026-10-14: the same date in every zone from -11 to +11.
fn noon() -> SystemTime {
    SystemTime::UNIX_EPOCH + Duration::from_secs(1_791_979_200)
}

fn past(product: Product, id: &str, title: &str, cwd: &Path, hours_ago: u64, file: Option<PathBuf>) -> Past {
    Past {
        product,
        id: id.to_string(),
        title: title.to_string(),
        cwd: cwd.to_path_buf(),
        at: noon() - Duration::from_secs(hours_ago * 3600),
        file,
        archived: false,
        named: false,
    }
}

fn claude(id: &str, title: &str, cwd: &Path, hours_ago: u64) -> Past {
    // Where the file would be: the offers do not open it, only `read` does.
    past(Product::Claude, id, title, cwd, hours_ago, Some(cwd.join(format!("{id}.jsonl"))))
}

fn thread(id: &str, name: &str, cwd: &Path, hours_ago: u64) -> Thread {
    threads(vec![claude(id, name, cwd, hours_ago)], cwd, None).remove(0)
}

fn user(text: &str) -> String {
    json!({"type": "user", "message": {"role": "user", "content": text}}).to_string()
}

fn assistant(text: &str) -> String {
    json!({"type": "assistant", "message": {"role": "assistant", "content": [{"type": "text", "text": text}]}}).to_string()
}

fn edit(path: &str) -> String {
    json!({"type": "assistant", "message": {"role": "assistant", "content": [{"type": "tool_use", "name": "Edit", "input": {"file_path": path}}]}}).to_string()
}

fn tool_result(text: &str) -> String {
    json!({"type": "user", "message": {"role": "user", "content": [{"type": "tool_result", "tool_use_id": "x", "content": text}]}}).to_string()
}

/// A number of sentences, each its own: where an excerpt may end.
fn sentences(count: usize, what: &str) -> String {
    (1..=count).map(|n| format!("{what} number {n} says something plain. ")).collect()
}

fn session_file(dir: &Path, id: &str, lines: &[String]) -> PathBuf {
    let file = dir.join(format!("{id}.jsonl"));
    std::fs::write(&file, lines.join("\n")).unwrap();
    file
}

// ---- which Threads are offered ---------------------------------------------------------------------------------------------

#[test]
fn the_threads_of_the_project_are_offered_newest_first_with_their_names_and_their_agents() {
    let root = scratch::fresh("thread-refs-list");
    let list = threads(
        vec![
            claude("old-one", "Add tests for login", &root, 50),
            claude("new-one", "Fix the login bug", &root, 2),
            past(Product::Codex, "codex-one", "Refactor the parser", &root, 20, Some(root.join("codex.jsonl"))),
        ],
        &root,
        None,
    );
    let names: Vec<(&str, &str, Product)> = list.iter().map(|one| (one.id.as_str(), one.name.as_str(), one.product)).collect();
    assert_eq!(names, [("new-one", "Fix the login bug", Product::Claude), ("codex-one", "Refactor the parser", Product::Codex), ("old-one", "Add tests for login", Product::Claude)]);
    assert!(list.iter().all(|one| !one.said_only()));
}

#[test]
fn the_thread_of_the_pane_itself_is_not_offered() {
    let root = scratch::fresh("thread-refs-own");
    let all = vec![claude("mine", "What I am in now", &root, 0), claude("another", "An earlier one", &root, 5)];
    let ids = |own: Option<&str>| threads(all.clone(), &root, own).into_iter().map(|one| one.id).collect::<Vec<_>>();
    assert_eq!(ids(Some("mine")), ["another"], "the Thread in front is never put in a message of itself");
    assert_eq!(ids(None), ["mine", "another"]);
    assert_eq!(ids(Some("something else")), ["mine", "another"]);
}

#[test]
fn a_thread_of_another_project_is_not_offered_and_is_refused_when_it_is_asked_for() {
    let root = scratch::fresh("thread-refs-here");
    let other = scratch::fresh("thread-refs-there");
    let list = threads(vec![claude("here-1", "In this project", &root, 3), claude("there-1", "In the other one", &other, 1)], &root, None);
    assert_eq!(list.iter().map(|one| one.id.as_str()).collect::<Vec<_>>(), ["here-1"]);
    // A folder inside the project is the project's.
    let inside = root.join("src/deep");
    std::fs::create_dir_all(&inside).unwrap();
    assert_eq!(threads(vec![claude("deep-1", "From a folder of it", &inside, 1)], &root, None).len(), 1);
    // A list that was mixed up is not trusted: what is chosen is looked at again, and is refused.
    let stranger = Thread { product: Product::Claude, id: "there-1".into(), name: "In the other one".into(), at: noon(), cwd: other, file: None };
    let why = read(&stranger, &root, true).unwrap_err();
    assert!(why.contains("another project") && why.contains("In the other one"), "{why}");
}

#[test]
fn a_thread_that_cannot_be_read_at_all_is_not_offered_and_one_that_is_only_said_to_be_there_is() {
    let root = scratch::fresh("thread-refs-said");
    let all = vec![
        // An agent that keeps files and has none named for this session: there is nothing to read.
        past(Product::Claude, "no-file", "Lost", &root, 1, None),
        // The two that keep their sessions where only they can read them say that they have them.
        past(Product::Cursor, "cursor-1", "What Cursor Agent said it has", &root, 2, None),
        past(Product::OpenCode, "opencode-1", "What OpenCode said it has", &root, 3, None),
        // One that its agent put away.
        Past { archived: true, ..claude("away", "Put away", &root, 4) },
    ];
    let list = threads(all, &root, None);
    assert_eq!(list.iter().map(|one| (one.id.as_str(), one.said_only())).collect::<Vec<_>>(), [("cursor-1", true), ("opencode-1", true)]);
    let (cursor, opencode) = (&list[0], &list[1]);
    // Only the name is known of it, and so the block says that and names no tool that would be refused.
    let block = read(cursor, &root, true).unwrap();
    assert!(block.starts_with(&format!("{HEAD}What Cursor Agent said it has (Cursor Agent, {})\n", day_of(cursor.at))), "{block}");
    assert!(block.contains("keeps this Thread where Cursio cannot read it") && block.contains("Its session id: cursor-1"), "{block}");
    assert!(!block.contains("thread_read"), "{block}");
    assert!(tip_of(cursor).contains("only its name goes along") && tip_of(opencode).contains("OpenCode keeps this Thread"));
}

#[test]
fn an_id_that_no_agent_writes_is_not_offered_and_one_session_is_offered_once() {
    let root = scratch::fresh("thread-refs-ids");
    let long = "a".repeat(200);
    let all = vec![
        claude("../etc/passwd", "Climbing", &root, 1),
        claude("two words", "Blanks", &root, 1),
        claude("new\nline", "A line break", &root, 1),
        claude("", "Nothing", &root, 1),
        claude(&long, "Too long", &root, 1),
        claude("fine-1", "Fine", &root, 2),
        claude("fine-1", "Fine again", &root, 3),
    ];
    let list = threads(all, &root, None);
    assert_eq!(list.iter().map(|one| (one.id.as_str(), one.name.as_str())).collect::<Vec<_>>(), [("fine-1", "Fine")]);
}

#[test]
fn what_is_typed_narrows_the_offers_by_name_then_by_agent_and_at_most_thirty_are_offered() {
    let root = scratch::fresh("thread-refs-narrow");
    let all: Vec<Thread> = threads(
        vec![
            claude("a", "Fix the login bug", &root, 1),
            claude("b", "Add tests for login", &root, 2),
            past(Product::Codex, "c", "Refactor the parser", &root, 3, Some(root.join("c.jsonl"))),
            claude("d", "Relogin flow", &root, 4),
        ],
        &root,
        None,
    );
    let names = |typed: &str| offers(&all, typed, 30).into_iter().map(|one| one.id).collect::<Vec<_>>();
    assert_eq!(names(""), ["a", "b", "c", "d"], "nothing typed: the newest first");
    // A name that begins with it, then a word of a name, then a name that has it.
    assert_eq!(names("re"), ["c", "d"], "begins with it, and in the middle of a word is not a word");
    assert_eq!(names("login"), ["a", "b", "d"], "the words first, `Relogin` last, each the newest first");
    assert_eq!(names("LOGIN"), ["a", "b", "d"], "the case does not matter");
    assert_eq!(names("codex"), ["c"], "the agent's name is a last way in");
    assert!(names("nothing like it").is_empty());
    // What is for another kind of mention is not the Threads' to answer.
    assert!(names("folder:log").is_empty() && names("symbol:log").is_empty() && names("URL:x").is_empty());
    // Thirty at most, the newest.
    let many: Vec<Thread> = (0..45).map(|n| thread(&format!("t{n:02}"), &format!("Thread number {n}"), &root, n + 1)).collect();
    let mut many = many;
    many.sort_by_key(|one| std::cmp::Reverse(one.at));
    let found = offers(&many, "", OFFERED_MOST);
    assert_eq!(found.len(), 30);
    assert_eq!((found[0].id.as_str(), found[29].id.as_str()), ("t00", "t29"));
}

// ---- the names -------------------------------------------------------------------------------------------------------------

// ---- the excerpt -----------------------------------------------------------------------------------------------------------

#[test]
fn an_excerpt_ends_where_a_sentence_does_and_is_never_longer_than_it_was_given_room_for() {
    let text = sentences(100, "Sentence");
    let cut = cut_whole(&text, 300);
    assert!(cut.chars().count() <= 300 && cut.ends_with(&format!(".{GOES_ON}")), "{cut}");
    assert!(text.starts_with(cut.trim_end_matches(GOES_ON)), "what is kept is the beginning");
    // What fits is kept whole, with nothing added.
    assert_eq!(cut_whole("One. Two.", 300), "One. Two.");
    assert_eq!(cut_whole("  padded  ", 300), "padded");
    // Without a stop, at a line break; without one, at a blank; without one, at a cluster.
    let lines = "first line of words\nsecond line of words\nthird line of words that goes on and on";
    assert_eq!(cut_whole(lines, 45), format!("first line of words\nsecond line of words{GOES_ON}"));
    let words = "word ".repeat(60);
    let cut = cut_whole(&words, 52);
    assert!(cut.ends_with(&format!("word{GOES_ON}")) && cut.chars().count() <= 52, "{cut}");
    let one = "x".repeat(400);
    assert_eq!(cut_whole(&one, 100), format!("{}{GOES_ON}", "x".repeat(99)));
    // A stop in the middle of a word or a number (`3.14`, `a.rs`) is not a sentence's end.
    let versions = format!("{} and 3.14 is a number that is {}", "a".repeat(120), "b".repeat(200));
    let cut = cut_whole(&versions, 150);
    assert!(!cut.contains("3.") || cut.contains("3.14"), "{cut}");
    // A stop that comes too soon (less than a third of the room) is not taken: a short first sentence would be all there is.
    let early = format!("Hi. {}", "word ".repeat(80));
    assert!(cut_whole(&early, 150).chars().count() > 100);
    // Hostile text is cut whole at a cluster and does not panic.
    hostile::each_cut(60, |text, width| {
        let cut = cut_whole(text, width);
        assert!(cut.chars().count() <= width.max(1), "{text:?} at {width}: {cut:?}");
    });
}

#[test]
fn a_long_thread_goes_along_as_its_first_message_its_last_answer_and_its_files_and_no_more() {
    let root = scratch::fresh("thread-refs-long");
    let cwd = root.display().to_string();
    let mut lines = vec![user(&sentences(200, "Ask"))];
    for turn in 1..=20 {
        lines.push(assistant(&format!("Working on part {turn}.")));
        lines.push(user(&format!("And now part {}.", turn + 1)));
    }
    // Twenty-five files are changed, five of them twice; the output of a tool and a picture are in the file too.
    for n in 1..=25 {
        lines.push(edit(&format!("{cwd}/src/file{n:02}.rs")));
        lines.push(tool_result("SECRET-OUTPUT-OF-A-TOOL that no other Thread is to be given"));
    }
    for n in 1..=5 {
        lines.push(edit(&format!("{cwd}/src/file{n:02}.rs")));
    }
    lines.push(json!({"type": "user", "message": {"role": "user", "content": [{"type": "image", "source": {"type": "base64", "data": "SECRET-PICTURE-BYTES"}}]}}).to_string());
    lines.push(assistant(&sentences(150, "Answer")));
    let file = session_file(&root, "long-1", &lines);
    let one = threads(vec![past(Product::Claude, "long-1", "Fix the login bug", &root, 49, Some(file))], &root, None).remove(0);
    let block = read(&one, &root, false).unwrap();
    // The words of the Thread stay within the room; the rest of the block is a few lines of its own.
    let excerpt = {
        let brief = handoff::read_file(Product::Claude, one.file.as_deref().unwrap(), Origin { folder: cwd.clone(), ..Origin::default() }, &[]).unwrap();
        excerpt_of(&brief)
    };
    assert!(excerpt.first.chars().count() + excerpt.last.chars().count() <= EXCERPT_MOST, "{} + {}", excerpt.first.chars().count(), excerpt.last.chars().count());
    assert!(excerpt.first.chars().count() <= FIRST_MOST && excerpt.first.ends_with(&format!(".{GOES_ON}")), "{}", excerpt.first);
    assert!(excerpt.last.ends_with(&format!(".{GOES_ON}")) && excerpt.last.starts_with("Answer number 1 says"), "{}", excerpt.last);
    assert_eq!((excerpt.turns, excerpt.files.len(), excerpt.more_files), (21, FILES_MOST, 5));
    assert!(block.len() < EXCERPT_MOST + 1_200, "{} bytes", block.len());
    // What it says of itself.
    let head = format!("{HEAD}Fix the login bug (Claude Code, {}, 21 turns)\n", day_of(one.at));
    assert!(block.starts_with(&head), "{block}");
    assert!(block.contains("The first message:\n> Ask number 1 says something plain.") && block.contains("The last answer:\n> Answer number 1 says"), "{block}");
    assert!(block.contains("The files it changed (25): src/file01.rs, src/file02.rs") && block.contains("src/file20.rs and 5 more\n"), "{block}");
    assert!(!block.contains("src/file21.rs"), "only twenty are named");
    assert!(block.contains("\nIts session id: long-1\n"), "{block}");
    // Never what a tool printed, never a picture, never the middle of the Thread.
    for left_out in ["SECRET-OUTPUT", "SECRET-PICTURE", "Working on part", "And now part"] {
        assert!(!block.contains(left_out), "{left_out} is not carried: {block}");
    }
    // The tool is named only when the Thread in front has Cursio's tools, and then as the last line.
    assert!(!block.contains("thread_read"), "{block}");
    let with_tools = read(&one, &root, true).unwrap();
    assert!(with_tools.ends_with("You can read more with the tool thread_read.\n"), "{with_tools}");
    assert_eq!(with_tools.replace("You can read more with the tool thread_read.\n", ""), block);
    // The words of the Thread are quoted, so that they cannot pass for the words of the message above.
    assert!(block.lines().filter(|line| line.starts_with("> ")).count() >= 2);
}

#[test]
fn a_thread_of_one_turn_says_so_and_a_file_that_is_gone_or_has_no_words_of_the_person_is_refused() {
    let root = scratch::fresh("thread-refs-small");
    let file = session_file(&root, "small-1", &[user("Say hello"), assistant("Hello.")]);
    let one = threads(vec![past(Product::Claude, "small-1", "Hello", &root, 1, Some(file))], &root, None).remove(0);
    let block = read(&one, &root, false).unwrap();
    assert!(block.starts_with(&format!("{HEAD}Hello (Claude Code, {}, 1 turn)\n", day_of(one.at))), "{block}");
    assert!(!block.contains("The files it changed"), "no file, no line");
    // A file that is gone.
    let lost = Thread { file: Some(root.join("gone.jsonl")), id: "gone".into(), ..one.clone() };
    let why = read(&lost, &root, false).unwrap_err();
    assert!(why.contains("could not be opened"), "{why}");
    // A file that has only what the agent said.
    let silent = session_file(&root, "silent-1", &[assistant("Nobody asked me.")]);
    let silent = Thread { file: Some(silent), id: "silent-1".into(), ..one };
    let why = read(&silent, &root, false).unwrap_err();
    assert!(why.contains("nothing in it that could be read"), "{why}");
}

#[test]
fn the_chip_says_what_it_is_and_the_day_is_the_computers_own() {
    let root = scratch::fresh("thread-refs-chip");
    let one = thread("c-1", "Fix the login bug", &root, 1);
    assert_eq!(label_of(&one), "Thread: Fix the login bug");
    // The tip begins with the whole name, which the card cuts at its width (mended with the card: build58_at_past_thread).
    assert!(tip_of(&one).starts_with("Fix the login bug \u{b7} Claude Code, ") && tip_of(&one).contains("its first message, its last answer and the files it changed go along"));
    assert_eq!(day_of(noon()), "2026-10-14");
    assert_eq!(day_of(SystemTime::UNIX_EPOCH + Duration::from_secs(12 * 3600)), "1970-01-01");
}

#[test]
fn the_word_thread_colon_asks_for_the_threads_alone_and_what_follows_it_narrows_them() {
    assert_eq!(named_alone("thread:"), Some(""));
    assert_eq!(named_alone("THREAD:login"), Some("login"));
    assert_eq!(named_alone("thread:two words"), Some("two words"));
    // Not the word: a part of it, another word, nothing.
    assert_eq!(named_alone("thread"), None);
    assert_eq!(named_alone("thre"), None);
    assert_eq!(named_alone("threads:x"), None);
    assert_eq!(named_alone(""), None);
    // A cut through a character is no word either, and never a panic: the word is seven bytes, and a letter with its accent is two.
    hostile::each_cut(0, |text, _| {
        let typed = format!("{text}thread:{text}");
        let found = named_alone(&typed);
        assert_eq!(found.is_some(), text.is_empty(), "{typed:?}");
        let _ = named_alone(text);
    });
    let root = scratch::fresh("thread-refs-alone");
    let all: Vec<Thread> = threads(vec![claude("a", "Fix the login bug", &root, 1), claude("b", "Add tests for build", &root, 2)], &root, None);
    let ids = |typed: &str| offers(&all, typed, 30).into_iter().map(|one| one.id).collect::<Vec<_>>();
    assert_eq!(ids("thread:"), ["a", "b"], "nothing after the word: all of them, the newest first");
    assert_eq!(ids("thread:BUILD"), ids("build"), "what follows narrows them as the same word typed alone does");
    assert!(ids("thread:folder:x").is_empty(), "and a word of another kind after it is nobody's");
}

#[test]
fn a_sent_card_is_called_by_the_name_that_its_blocks_first_line_says_and_a_file_that_is_no_block_is_not_taken_for_one() {
    let root = scratch::fresh("thread-refs-sent");
    let file = session_file(&root, "sent-1", &[user("Say hello"), assistant("Hello.")]);
    let one = threads(vec![past(Product::Claude, "sent-1", "Fix (the) login (bug) \u{1F468}\u{200d}\u{1F469}", &root, 1, Some(file))], &root, None).remove(0);
    let kept = root.join("kept-block.md");
    std::fs::write(&kept, read(&one, &root, true).unwrap()).unwrap();
    let (label, tip) = sent_words(&kept.to_string_lossy()).expect("a block says its name");
    assert_eq!(label, label_of(&one), "the card of a sent message says what the chip said");
    assert_eq!(tip.as_deref(), Some(tip_of(&one).as_str()));
    // A Thread that only its name is known of says so in the same words.
    let said = Thread { file: None, ..one.clone() };
    let other = root.join("kept-said.md");
    std::fs::write(&other, read(&said, &root, true).unwrap()).unwrap();
    let (_, tip) = sent_words(&other.to_string_lossy()).unwrap();
    assert_eq!(tip.as_deref(), Some(tip_of(&said).as_str()));
    assert!(tip.unwrap().contains("only its name goes along"));
    // Not a block, not there, not text: the card is called by its kind, as before.
    let plain = root.join("plain.md");
    std::fs::write(&plain, "# a readme\nnothing of a Thread\n").unwrap();
    assert_eq!(sent_words(&plain.to_string_lossy()), None);
    assert_eq!(sent_words(&root.join("gone.md").to_string_lossy()), None);
    let binary = root.join("binary.md");
    std::fs::write(&binary, [0xff, 0xfe, 0x00, 0x41]).unwrap();
    assert_eq!(sent_words(&binary.to_string_lossy()), None);
    // A first line that begins like a block's and has no agent in it is none either.
    let torn = root.join("torn.md");
    std::fs::write(&torn, format!("{HEAD}Only a name\n")).unwrap();
    assert_eq!(sent_words(&torn.to_string_lossy()), None);
}

#[test]
fn the_row_that_says_the_threads_are_there_wears_the_picture_of_the_chip_and_not_the_globe_of_a_web_page() {
    use crate::chat_ui::{context::Kind, offer_icon};
    let row = chat_offer::Offer::Hint(chat_offer::THREAD_HINT);
    assert_eq!(offer_icon(&row), Kind::Thread.icon(), "the list and the chip it leads to are drawn alike");
    assert_ne!(offer_icon(&row), crate::assets::GLOBE, "`@url:` is the row with the globe");
    // The Thread rows themselves wear the mark of their agent, as the Sessions card does.
    let one = chat_offer::Earlier { product: Product::Claude, id: "x".into(), name: "n".into(), ago: "2d ago".into(), said_only: false };
    assert_ne!(offer_icon(&chat_offer::Offer::Thread(one)), crate::assets::GLOBE);
}
