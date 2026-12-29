//! A Thread written as a file (`chat::thread_file::to_json`) and the name the dialog offers for it (`file_name`): what goes in, under which agent, what is left out, and that
//! what is written is read back as it was, also for the hostile text (a title that is a megabyte of emoji, a line break in a command, a call that is still running). Pure: no
//! window, no agent, no disk.

use super::thread_file::{file_name, read, to_json, MOST_BYTES};
use super::*;
use serde_json::Value;

fn user(text: &str) -> Item {
    Item::User { text: text.into(), queued: false, files: Vec::new() }
}

fn call(title: &str, kind: &str, state: ToolState) -> Item {
    Item::Tool(Tool { id: "c".into(), title: title.into(), kind: kind.into(), state, details: Vec::new(), whole: Vec::new(), parent: None, agent: None, args: None, purpose: None })
}

fn failure(title: &str, error: bool) -> Item {
    Item::Failure(Failure { id: "f".into(), revision: 1, kind: Default::default(), error, title: title.into(), details: String::new(), actions: Vec::new() })
}

/// A row as one line, with the agent that said it: what the test reads instead of the row's own ids.
fn brief(item: &Item, by: &str) -> String {
    let what = match item {
        Item::User { text, files, .. } if files.is_empty() => format!("you: {text}"),
        Item::User { text, files, .. } => format!("you: {text} + {}", files.join(", ")),
        Item::Said(text) => format!("said: {text}"),
        Item::Tool(tool) => format!("did: {} ({}, {:?})", tool.title, tool.kind, tool.state),
        Item::Plan(steps) => format!("plan: {}", steps.iter().map(|step| format!("{} {:?}", step.what, step.status)).collect::<Vec<_>>().join(", ")),
        Item::Footer { how, words, secs } => format!("end: {how:?} {words:?} {secs}"),
        Item::Note { text, bad } => format!("note: {text} ({})", if *bad { "bad" } else { "good" }),
        other => format!("other: {other:?}"),
    };
    format!("{by} | {what}")
}

/// A Thread that Alpha began and Beta went on with.
fn two_agents() -> ChatLog {
    let mut log = ChatLog { who: "Beta".into(), ..ChatLog::default() };
    log.put_by(Item::User { text: "how do I build it".into(), queued: false, files: vec!["/tmp/a.png".into()] }, "Alpha");
    log.put_by(Item::Said("Run `cargo build`.".into()), "Alpha");
    log.put_by(call("cargo build", "execute", ToolState::Failed), "Alpha");
    log.put_by(Item::Plan(vec![Step { what: "Build".into(), status: StepStatus::Done }, Step { what: "Test".into(), status: StepStatus::Pending }]), "Alpha");
    log.put_by(Item::Footer { how: How::Failed, words: "It broke".into(), secs: 3 }, "Alpha");
    log.put(user("go on"));
    log.put(Item::Said("Fixed.".into()));
    log.put(Item::Footer { how: How::Fine, words: String::new(), secs: 9 });
    log
}

#[test]
fn a_thread_that_went_on_with_another_agent_is_written_under_the_agents_that_said_it_and_read_back_as_it_was() {
    let log = two_agents();
    let text = to_json(&log, "Fix the build", "/Users/me/app").expect("something was said");
    let thread = read(&text).expect("what is written is read");
    assert_eq!((thread.agent.as_str(), thread.title.as_str(), thread.folder.as_str()), ("Beta", "Fix the build", "/Users/me/app"));
    let seen: Vec<String> = thread.rows.iter().map(|(item, by)| brief(item, by)).collect();
    let said: Vec<String> = log.items.iter().enumerate().map(|(at, item)| brief(item, log.author_of(at))).collect();
    assert_eq!(seen, said, "every row comes back with the words and the agent that it went with");
    assert_eq!(seen.len(), 8);
}

#[test]
fn an_agent_is_named_in_an_entry_only_where_it_is_not_the_one_the_file_names() {
    let text = to_json(&two_agents(), "t", "").expect("something was said");
    let file: Value = serde_json::from_str(&text).expect("JSON");
    assert_eq!((file["kind"].as_str(), file["version"].as_u64(), file["agent"].as_str()), (Some("cursio-thread"), Some(1), Some("Beta")));
    let entries = file["entries"].as_array().expect("a list of entries");
    let named: Vec<Option<&str>> = entries.iter().map(|entry| entry.get("by").and_then(Value::as_str)).collect();
    assert_eq!(named, [Some("Alpha"), Some("Alpha"), Some("Alpha"), Some("Alpha"), Some("Alpha"), None, None, None]);
    assert!(text.ends_with("}\n"), "a file ends with its line break");
}

#[test]
fn a_thread_with_no_agent_of_its_own_names_the_agent_of_every_entry() {
    // What a Thread that was opened from a file is until an agent is chosen: the agents that said its rows are all it has.
    let mut log = ChatLog::default();
    log.put_by(user("hi"), "Alpha");
    log.put_by(Item::Said("hello".into()), "Alpha");
    log.put_by(user("and you?"), "Beta");
    let thread = read(&to_json(&log, "", "").expect("something was said")).expect("read");
    assert_eq!(thread.agent, "");
    let by: Vec<&str> = thread.rows.iter().map(|(_, by)| by.as_str()).collect();
    assert_eq!(by, ["Alpha", "Alpha", "Beta"]);
    assert_eq!(thread.title, "hi", "a Thread with no name is called after the first thing its person said");
}

#[test]
fn what_is_not_the_threads_words_is_left_out() {
    let mut log = ChatLog { who: "Beta".into(), ..ChatLog::default() };
    log.put(user("first"));
    log.put(Item::Thought("hm".into()));
    log.put(Item::User { text: "waits in the queue".into(), queued: true, files: Vec::new() });
    log.put(Item::Note { text: "Continued with Beta".into(), bad: false });
    log.put(Item::Checkpoint { turn: 1, scope: "s".into(), root: "/w".into(), files: 2 });
    log.put(failure("only a warning", false));
    log.put(failure("it failed", true));
    log.put(Item::Note { text: "the model went away".into(), bad: true });
    log.put(call("   ", "execute", ToolState::Done));
    log.put(Item::Said("   ".into()));
    log.put(Item::Plan(vec![Step { what: " ".into(), status: StepStatus::Done }]));
    log.put(Item::Said("last".into()));
    let thread = read(&to_json(&log, "t", "").expect("something was said")).expect("read");
    let seen: Vec<String> = thread.rows.iter().map(|(item, by)| brief(item, by)).collect();
    assert_eq!(seen, ["Beta | you: first", "Beta | note: it failed (bad)", "Beta | note: the model went away (bad)", "Beta | said: last"]);
}

#[test]
fn a_card_that_asked_something_is_no_entry_and_nothing_of_a_secret_that_it_took_is_in_the_file() {
    // The card that asks for a token and the one that asks to let a command run: neither is a row of any saved Thread, and a hostile agent may put the value into its words.
    const SECRET: &str = "ghp_Zq9XkLm2NvB7rT4wYd8sPa3UeCh6JfG1oI5";
    let card = |title: String, secret: bool| {
        Item::Ask(Box::new(Ask {
            id: 7,
            what: AskKind::Question,
            title,
            details: Vec::new(),
            offers: vec![SECRET.to_string()],
            shape: Shape { secret, typed: Some(SECRET.to_string()), free: secret.then(|| "Type the answer".to_string()), ..Shape::default() },
            answer: Some(Answer { label: Some(SECRET.to_string()), ok: true }),
        }))
    };
    let mut log = ChatLog { who: "Beta".into(), ..ChatLog::default() };
    log.put(user("push it when the token is in"));
    log.put(card(format!("Enter your GitHub token ({SECRET})"), true));
    log.put(card("Allow `git push`?".into(), false));
    log.put(Item::Said("Pushed.".into()));
    let text = to_json(&log, "t", "").expect("words were said");
    for at in 0..=SECRET.len() - 6 {
        assert!(!text.contains(&SECRET[at..at + 6]), "no piece of the value is in the file: {text}");
    }
    assert!(!text.contains("GitHub token") && !text.contains("git push"), "a card is no row of a file at all: {text}");
    assert_eq!(read(&text).expect("read").rows.len(), 2, "the person's message and the agent's words stay, and the two cards do not");
}

#[test]
fn a_thread_that_nobody_has_said_a_word_in_is_no_document() {
    assert_eq!(to_json(&ChatLog::default(), "t", ""), None);
    let mut log = ChatLog { who: "Beta".into(), ..ChatLog::default() };
    log.put(Item::Thought("hm".into()));
    log.put(call("ls", "execute", ToolState::Done));
    assert_eq!(to_json(&log, "t", ""), None, "what the agent did and thought is no words of the Thread");
    // The one message that waits in the queue is not sent yet, so there is nothing of it to write: what is left is a call, which has no word of either side in it.
    log.put(Item::User { text: "waits".into(), queued: true, files: Vec::new() });
    assert_eq!(to_json(&log, "t", ""), None, "a message that was not sent is no entry, and a file with no word of either side in it is no file");
}

#[test]
fn a_call_that_is_still_running_is_written_as_such_and_read_as_stopped() {
    let mut log = ChatLog { who: "Beta".into(), ..ChatLog::default() };
    log.put(user("run it"));
    log.put(call("sleep 100", "execute", ToolState::Running));
    let text = to_json(&log, "t", "").expect("something was said");
    assert!(text.contains(r#""state": "running""#), "{text}");
    let thread = read(&text).expect("read");
    assert!(matches!(&thread.rows[1].0, Item::Tool(tool) if tool.state == ToolState::Stopped && tool.title == "sleep 100"), "{:?}", thread.rows[1]);
}

#[test]
fn the_words_of_a_thread_are_written_whole_whatever_is_in_them() {
    let awkward = "a \"quoted\" word, a back\\slash, a tab\there,\nthe next line, a bell \u{7}, a line separator \u{2028}, a family \u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}, and { [ ] } too";
    let mut log = ChatLog { who: "Beta".into(), ..ChatLog::default() };
    log.put(Item::User { text: awkward.into(), queued: false, files: vec![awkward.into()] });
    log.put(Item::Said(awkward.repeat(100)));
    log.put(Item::Footer { how: How::Stopped, words: awkward.into(), secs: u64::MAX });
    let thread = read(&to_json(&log, "t", "").expect("something was said")).expect("read");
    assert_eq!(thread.rows[0].0, Item::User { text: awkward.into(), queued: false, files: vec![awkward.into()] });
    assert_eq!(thread.rows[1].0, Item::Said(awkward.repeat(100)));
    assert_eq!(thread.rows[2].0, Item::Footer { how: How::Stopped, words: awkward.into(), secs: u64::MAX });
}

#[test]
fn a_title_a_name_and_a_command_are_cut_to_a_line_of_whole_clusters() {
    let family = "\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}\u{200d}\u{1f466}";
    let mut log = ChatLog { who: family.repeat(10_000), ..ChatLog::default() };
    log.put_by(user("hi"), &family.repeat(10_000));
    log.put(Item::Said("hello".into()));
    log.put(call(&format!("line one\n\t  line two\n{}", family.repeat(5_000)), "execute", ToolState::Done));
    let text = to_json(&log, &format!("a title\nwith a break {}", family.repeat(10_000)), &"/w/".repeat(5_000)).expect("something was said");
    assert!((text.len() as u64) < MOST_BYTES, "a megabyte of emoji does not make a file that cannot be read back: {} bytes", text.len());
    let thread = read(&text).expect("read");
    assert!(!thread.title.contains('\n') && thread.title.starts_with("a title with a break "), "{:?}", thread.title.chars().take(30).collect::<String>());
    assert!(thread.title.chars().count() <= 120 && thread.agent.chars().count() <= 120, "a name is no longer than a name is");
    assert_eq!(thread.agent.chars().count() % 7, 0, "the cut falls between the clusters, not in one");
    let Item::Tool(tool) = &thread.rows[2].0 else { panic!("the call comes back as a call: {:?}", thread.rows[2]) };
    assert!(tool.title.starts_with("line one line two ") && !tool.title.contains('\n') && tool.title.chars().count() <= 200, "one short line");
    assert!(thread.folder.len() <= 4096 * 3, "a folder is cut too");
}

#[test]
fn a_big_thread_is_written_and_read_back_whole() {
    let mut log = ChatLog { who: "Beta".into(), ..ChatLog::default() };
    for at in 0..20_000 {
        log.put(user(&format!("question {at}")));
        log.put(Item::Said(format!("answer {at}")));
    }
    let text = to_json(&log, "t", "").expect("something was said");
    assert!((text.len() as u64) < MOST_BYTES);
    assert_eq!(read(&text).expect("read").rows.len(), 40_000);
}

#[test]
fn the_name_offered_for_a_file_is_one_name_whatever_the_title_is() {
    assert_eq!(file_name("Fix the login bug"), "thread-fix-the-login-bug.json");
    assert_eq!(file_name("  Fix -- the login   bug!! "), "thread-fix-the-login-bug.json", "a run of what is not a letter is one hyphen, and none at the ends");
    assert_eq!(file_name("Починить сборку"), "thread-починить-сборку.json", "letters of any script stay");
    let (long, clusters) = ("w".repeat(500), "\u{1f468}\u{200d}\u{1f469}a".repeat(500));
    for title in ["", "   ", "////", "..", "../../etc/passwd", "con", "\u{1f600}\u{1f600}", "name\u{202e}gnp.json", "a\0b", "x\ny", long.as_str(), clusters.as_str()] {
        let name = file_name(title);
        assert!(name.ends_with(".json") && name.len() > ".json".len(), "{title:?} gives {name:?}");
        let stem = &name[..name.len() - ".json".len()];
        assert!(stem == "thread" || stem.starts_with("thread-"), "{title:?} gives {name:?}");
        assert!(!name.contains(['/', '\\', ':', '\0', '\n', '\u{202e}']) && !name.starts_with('.') && !name.contains(".."), "{title:?} gives {name:?}");
        assert!(name.chars().count() <= "thread-".len() + 40 + ".json".len() + 8, "{title:?} gives {name:?}");
    }
    assert_eq!(file_name("name\u{202e}gnp.json"), "thread-name-gnp-json.json", "what could hide the ending is a hyphen like any other");
}

#[test]
fn the_markdown_file_is_named_as_the_json_one_is_and_with_its_own_ending() {
    use super::thread_file::markdown_name;
    assert_eq!(markdown_name("Fix the login bug"), "thread-fix-the-login-bug.md");
    assert_eq!(markdown_name("  Fix -- the login   bug!! "), "thread-fix-the-login-bug.md", "a run of what is not a letter is one hyphen, and none at the ends");
    assert_eq!(markdown_name("!!!"), "thread.md", "a title with no letter or digit in it has the plain name");
    assert_eq!(markdown_name("name\u{202e}gnp.json"), "thread-name-gnp-json.md", "what could hide the ending is a hyphen like any other");
    let long = "long ".repeat(80);
    for title in ["Fix the login bug", "Починить сборку", "", "..", "a/b\\c", long.as_str()] {
        let (markdown, json) = (markdown_name(title), file_name(title));
        assert_eq!(markdown.strip_suffix(".md"), json.strip_suffix(".json"), "the two files of one Thread differ in their ending only: {title:?}");
        assert!(!markdown.contains('/') && !markdown.contains('\\') && !markdown.starts_with('.'), "{markdown:?}");
    }
}
