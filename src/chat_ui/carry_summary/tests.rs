use super::*;
use crate::acp::{Detail, Step, StepStatus};
use crate::chat::{Event, Tool, ToolState};
use crate::testkit::hostile;

const FOLDER: &str = "/work/proj";

fn folder() -> &'static Path {
    Path::new(FOLDER)
}

fn user(text: &str) -> Item {
    Item::User { text: text.to_string(), queued: false, files: Vec::new() }
}

fn said(text: &str) -> Item {
    Item::Said(text.to_string())
}

fn footer(how: How, words: &str) -> Item {
    Item::Footer { how, words: words.to_string(), secs: 3 }
}

fn note(text: &str, bad: bool) -> Item {
    Item::Note { text: text.to_string(), bad }
}

fn edit(path: &str) -> Item {
    Item::Tool(Tool {
        id: path.to_string(),
        title: format!("Edit {path}"),
        kind: "edit".to_string(),
        state: ToolState::Done,
        details: vec![Detail::File(path.to_string())],
        whole: Vec::new(),
        parent: None,
        agent: None,
        args: None,
        purpose: None,
    })
}

fn step(what: &str, status: StepStatus) -> Step {
    Step { what: what.to_string(), status }
}

/// The names of the files that a summary lists, in order.
fn named_files(text: &str) -> Vec<&str> {
    let from = text.find("Files changed").unwrap_or(text.len());
    text[from..].lines().skip(1).take_while(|line| line.starts_with("- ")).map(|line| &line[2..]).filter(|name| !name.starts_with("and ")).collect()
}

fn log_of(events: Vec<Event>) -> ChatLog {
    let mut log = ChatLog::default();
    for event in events {
        log.apply(event);
    }
    log
}

fn hello() -> Event {
    Event::Hello { who: "Claude Code".into(), cwd: FOLDER.into(), ready: true, session: Some("s-1".into()) }
}

fn turn(ask: &str, answer: &str) -> Vec<Event> {
    vec![
        Event::User { text: ask.into(), queued: false, files: Vec::new() },
        Event::Said { text: answer.into(), fresh: true },
        Event::Done { how: How::Fine, words: "Done".into(), secs: 2 },
    ]
}

// ---- the words of it ------------------------------------------------------------------------------------------------------------

#[test]
fn a_long_thread_is_said_in_plain_words_within_the_bound_with_its_first_and_newest_things() {
    let mut items = Vec::new();
    for n in 0..40 {
        items.push(user(&format!("message {n}: {}", "please change the parser a little more. ".repeat(40))));
        items.push(said(&format!("answer {n}: {}", "I changed the parser as asked. ".repeat(60))));
        items.push(edit(&format!("{FOLDER}/src/file{n}.rs")));
        items.push(footer(How::Fine, "Done"));
    }
    let text = of_rows(&items, "Claude Code", folder()).expect("a Thread of forty turns has a summary");
    assert!(text.chars().count() <= MOST, "{} characters", text.chars().count());
    let head = text.lines().next().unwrap();
    assert_eq!(head, "This is a summary of an earlier session with Claude Code, not the session itself: look at the files yourself before you rely on it.");
    assert!(text.contains("First message:\n> message 0:"), "{text}");
    assert!(text.contains("> message 39:"), "the newest message is said");
    assert!(text.contains("> message 38:") && text.contains("> message 37:"), "and the two before it");
    assert!(!text.contains("message 36:") && !text.contains("message 20:"), "the ones between are left out");
    assert!(text.contains("(36 messages in between left out)"), "forty asked, the first and the newest three are said: {text}");
    assert!(text.contains("answer 39:") && !text.contains("answer 38:"), "only the agent's last answer");
    assert!(text.ends_with(CARRY_ON));
    let files = named_files(&text);
    assert!(!files.is_empty() && files.len() <= MOST_FILES, "{files:?}");
    assert_eq!(files[0], "src/file0.rs", "the names are inside the folder, as it knows them");
    assert!(text.contains("Files changed (40):"), "{text}");
    assert!(text.contains(&format!("- and {} more files", 40 - files.len())), "{text}");
    assert!(!text.contains(FOLDER), "no path of the folder is spelled out");
}

#[test]
fn a_thread_that_is_short_keeps_all_of_what_it_says_whole() {
    let items = vec![
        user("Make the parser keep going after an error"),
        said("Looking at it."),
        edit(&format!("{FOLDER}/src/parser.rs")),
        edit(&format!("{FOLDER}/src/parser.rs")),
        footer(How::Fine, "Done"),
        user("Also keep the line number"),
        said("Done with the loop; the test is next."),
        footer(How::Fine, "Done"),
    ];
    let text = of_rows(&items, "Claude Code", folder()).unwrap();
    let want = "\
This is a summary of an earlier session with Claude Code, not the session itself: look at the files yourself before you rely on it.

First message:
> Make the parser keep going after an error

Later messages, the newest last:
> Also keep the line number

The last thing Claude Code said:
> Done with the loop; the test is next.

Files changed (1):
- src/parser.rs

Carry on from where it stopped.";
    assert_eq!(text, want);
}

#[test]
fn a_thread_with_a_plan_and_an_error_says_what_is_still_open_and_what_went_wrong() {
    let raw = "Claude usage limit reached. Your limit will reset at 5pm.";
    let items = vec![
        user("Add the flag to the parser"),
        Item::Plan(vec![
            step("Read the parser", StepStatus::Done),
            step("Add the flag", StepStatus::Doing),
            step("Test it", StepStatus::Pending),
        ]),
        said("Half way through."),
        footer(How::Failed, raw),
    ];
    let text = of_rows(&items, "Claude Code", folder()).unwrap();
    assert!(text.contains("Still open in the plan:\n- [~] Add the flag (in progress)\n- [ ] Test it"), "{text}");
    assert!(!text.contains("Read the parser"), "what is done is not open");
    let plain = crate::chat_states::plain_error(raw).line;
    assert!(text.contains(&format!("The last error:\n> {plain}")), "{text}");
    assert!(!text.contains("reset at 5pm"), "the plain words are said and not what the program wrote: {text}");
    assert!(text.ends_with(CARRY_ON));
}

#[test]
fn a_plan_that_is_all_done_and_a_turn_that_ended_well_say_nothing_open_and_no_error() {
    let items = vec![
        user("Add the flag"),
        Item::Plan(vec![step("Read the parser", StepStatus::Done), step("Add the flag", StepStatus::Done)]),
        said("Done."),
        footer(How::Fine, "Done"),
    ];
    let text = of_rows(&items, "Claude Code", folder()).unwrap();
    assert!(!text.contains("Still open") && !text.contains("The last error"), "{text}");
}

#[test]
fn the_error_of_an_older_turn_is_over_and_is_not_carried_but_a_note_that_failed_in_the_newest_is() {
    let older = vec![user("one"), footer(How::Failed, "it failed: model not available"), user("two"), said("fine"), footer(How::Fine, "Done")];
    assert!(!of_rows(&older, "Claude Code", folder()).unwrap().contains("The last error"));
    let newest = vec![user("one"), note("it failed: The model gpt-9 is not available", true)];
    let text = of_rows(&newest, "Claude Code", folder()).unwrap();
    assert!(text.contains("The last error:\n> "), "{text}");
    // A quiet note is no error.
    let quiet = vec![user("one"), note("compacted: 120k -> 20k", false)];
    assert!(!of_rows(&quiet, "Claude Code", folder()).unwrap().contains("The last error"));
}

#[test]
fn an_agent_that_is_not_named_is_an_earlier_session_all_the_same() {
    let text = of_rows(&[user("hello"), said("hi"), footer(How::Fine, "Done")], "", folder()).unwrap();
    assert!(text.starts_with("This is a summary of an earlier session, not the session itself"), "{text}");
    assert!(text.contains("The last thing the agent said:"), "{text}");
}

#[test]
fn a_thread_in_which_the_person_said_nothing_has_no_summary() {
    assert_eq!(of_rows(&[], "Claude Code", folder()), None);
    assert_eq!(of_rows(&[note("starting claude", false), said("Hello, what are we doing?")], "Claude Code", folder()), None);
    // A message that waits for its turn is not yet said.
    let waiting = Item::User { text: "later".into(), queued: true, files: Vec::new() };
    assert_eq!(of_rows(&[waiting], "Claude Code", folder()), None);
    assert_eq!(of_rows(&[user("   \n ")], "Claude Code", folder()), None);
    assert!(kept_rows(&[]).is_empty(), "nothing to mark where nothing stays");
}

// ---- what must not be in it -----------------------------------------------------------------------------------------------------

#[test]
fn a_tool_output_of_a_megabyte_a_picture_and_a_path_outside_the_folder_are_not_in_it() {
    let output = "TOPSECRETOUTPUT\n".repeat(70_000);
    assert!(output.len() > 1_000_000);
    let shell = Item::Tool(Tool {
        id: "t1".into(),
        title: "Run the build".into(),
        kind: "execute".into(),
        state: ToolState::Done,
        details: vec![Detail::Output(output.clone())],
        whole: vec![Detail::Output(output)],
        parent: None,
        agent: None,
        args: None,
        purpose: None,
    });
    let with_picture = Item::User { text: "look at this".into(), queued: false, files: vec![format!("{FOLDER}/shots/error-screen.png"), "/Users/me/Desktop/private.png".into()] };
    let items = vec![
        with_picture,
        shell,
        edit(&format!("{FOLDER}/src/ok.rs")),
        edit("/etc/hosts"),
        edit("/work/other/x.rs"),
        edit("../escape.rs"),
        edit(&format!("{FOLDER}/../../etc/passwd")),
        edit("~/.zshrc"),
        said("Built it."),
        footer(How::Fine, "Done"),
    ];
    let text = of_rows(&items, "Claude Code", folder()).unwrap();
    assert!(!text.contains("TOPSECRETOUTPUT"), "no raw output of a tool");
    assert!(!text.contains("error-screen") && !text.contains("private.png") && !text.contains(".png"), "no picture, no path of one");
    assert_eq!(named_files(&text), ["src/ok.rs"], "{text}");
    for outside in ["/etc/hosts", "/work/other", "escape.rs", "passwd", ".zshrc"] {
        assert!(!text.contains(outside), "{outside} is outside the folder: {text}");
    }
}

#[test]
fn a_path_with_a_key_in_its_name_is_not_named_and_a_key_in_the_words_is_taken_out() {
    let key = "sk-ant-api03-ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789abcd";
    let items = vec![
        user(&format!("My key is {key}, use it. Also API_KEY=abcdefghijklmnopqrstuvwxyz123456 is set")),
        edit(&format!("{FOLDER}/keys/{key}.pem")),
        edit(&format!("{FOLDER}/src/lib.rs")),
        said(&format!("I will not print {key} and the header was Authorization: Bearer abcdefghijklmnop0123456789")),
        footer(How::Failed, &format!("it failed: 401 for token {key}")),
    ];
    let text = of_rows(&items, "Claude Code", folder()).unwrap();
    assert!(!text.contains(key) && !text.contains("sk-ant"), "{text}");
    assert!(!text.contains("abcdefghijklmnopqrstuvwxyz123456") && !text.contains("abcdefghijklmnop0123456789"), "{text}");
    assert_eq!(named_files(&text), ["src/lib.rs"], "the file with a key in its name is not named: {text}");
    assert_eq!(crate::report::redact(&text), text, "what the hooks' filter would hide is not there");
}

#[test]
fn what_a_terminal_would_act_on_is_not_words_of_the_summary() {
    let items = vec![user("\u{1b}[31mred\u{1b}[0m and a bell \u{7} and a nul \0 end"), said("plain\r\nlines\r\n"), footer(How::Fine, "Done")];
    let text = of_rows(&items, "Claude Code", folder()).unwrap();
    assert!(!text.chars().any(|ch| ch.is_control() && ch != '\n' && ch != '\t'), "{text:?}");
    assert!(text.contains("red") && text.contains("plain\n> lines"), "{text:?}");
}

#[test]
fn a_message_of_a_megabyte_is_cut_whole_and_the_summary_stays_in_its_bound() {
    let big = format!("{}. The end of it.", "A sentence of the pasted log goes here, and here, and here. ".repeat(20_000));
    assert!(big.len() > 1_000_000);
    let items = vec![user(&big), said(&big), user(&big), said(&big), footer(How::Fine, "Done")];
    let began = std::time::Instant::now();
    let text = of_rows(&items, "Claude Code", folder()).unwrap();
    assert!(text.chars().count() <= MOST, "{}", text.chars().count());
    assert!(text.contains("\u{2026}"), "the cut says that it is one");
    assert!(began.elapsed() < crate::testkit::slack_for(std::time::Duration::from_secs(20)), "a megabyte is read at most once: {:?}", began.elapsed());
    // The cut is where a sentence ends.
    let first = text.split("First message:\n").nth(1).unwrap().lines().next().unwrap();
    assert!(first.trim_end_matches('\u{2026}').ends_with("and here."), "{first}");
}

// ---- the cut ----------------------------------------------------------------------------------------------------------------------

#[test]
fn a_cut_is_at_a_paragraph_else_a_sentence_else_a_word_and_never_inside_a_cluster() {
    let paragraphs = format!("{}\n\n{}\n\n{}", "First paragraph, and some more of it.", "Second paragraph is here.", "Third one is long enough to be cut in the middle of itself.");
    let (out, cut) = cut_whole(&paragraphs, 80);
    assert!(cut);
    assert_eq!(out, "First paragraph, and some more of it.\n\nSecond paragraph is here.\u{2026}");
    let sentences = "One sentence ends here. Another follows it quite closely. And a third that will not fit in the room.";
    let (out, _) = cut_whole(sentences, 60);
    assert_eq!(out, "One sentence ends here. Another follows it quite closely.\u{2026}");
    let words = "word ".repeat(30);
    let (out, _) = cut_whole(&words, 23);
    assert_eq!(out, "word word word word\u{2026}", "{out:?}");
    assert_eq!(cut_whole("short", 10), ("short".to_string(), false));
    let nothing = "x".repeat(50);
    assert_eq!(cut_whole(&nothing, 10).0, format!("{}\u{2026}", "x".repeat(9)));
}

#[test]
fn a_cut_at_a_cluster_keeps_the_family_the_flag_and_the_letter_with_its_accent_whole() {
    hostile::each_cluster_at_the_cut(100, " and then the rest of the line goes on", |what, line, _| {
        let (out, cut) = cut_whole(line, 100);
        assert!(cut, "{what}");
        hostile::assert_cut_whole(line, 100, &out);
    });
    hostile::each_cluster_at_the_cut(300, "", |what, line, _| {
        let (out, _) = cut_whole(&format!("{line}{line}"), 300);
        hostile::assert_cut_whole(&format!("{line}{line}"), 300, &out);
        assert!(out.chars().count() <= 300, "{what}");
    });
}

#[test]
fn every_hostile_text_is_cut_to_a_bound_without_a_panic_and_whole() {
    hostile::each_cut(40, |text, width| {
        let most = width.max(1);
        let (out, _) = cut_whole(text, most);
        hostile::assert_cut_whole(text, most, &out);
        let named = short(text, most);
        hostile::assert_cut_whole(text, most, &named);
    });
}

#[test]
fn a_summary_of_every_hostile_text_is_in_its_bound_and_ends_as_it_should() {
    for (name, text) in hostile::texts() {
        let long = hostile::long_of(&text, 3_000);
        let items = vec![
            user(&long),
            said(&long),
            user(&long),
            user(&text),
            said(&long),
            edit(&format!("{FOLDER}/{}", text.replace('\n', " "))),
            footer(How::Failed, &long),
        ];
        let Some(summary) = of_rows(&items, &text, folder()) else {
            // A text that is only blanks is no message.
            assert!(text.trim().is_empty() || text.chars().all(|ch| ch.is_control() || ch.is_whitespace()), "{name}");
            continue;
        };
        assert!(summary.chars().count() <= MOST, "{name}: {}", summary.chars().count());
        assert!(summary.ends_with(CARRY_ON), "{name}");
        assert!(!summary.contains(['\u{2028}', '\u{2029}']), "{name}: a line separator breaks a line of the field that the list does not see");
        assert!(!summary.chars().any(|ch| ch.is_control() && ch != '\n' && ch != '\t'), "{name}");
    }
}

#[test]
fn a_summary_that_is_too_long_for_its_bound_is_made_again_with_less_in_each_part() {
    // Every part is as long as it may be at the first level and the whole is more than the bound.
    let many = |n: usize| (0..n).map(|ix| format!("{FOLDER}/crates/some/deeply/nested/folder/with/a/long/path/file_{ix}.rs")).collect::<Vec<_>>();
    let mut items = vec![user(&"first ".repeat(500))];
    for n in 0..6 {
        items.push(user(&format!("{n} {}", "ask ".repeat(300))));
    }
    items.push(Item::Plan((0..30).map(|n| step(&format!("{n} {}", "a step of the plan ".repeat(12)), StepStatus::Pending)).collect()));
    items.extend(many(60).iter().map(|path| edit(path)));
    items.push(said(&"answer ".repeat(600)));
    items.push(footer(How::Failed, &"it failed: something went wrong ".repeat(40)));
    let text = of_rows(&items, "Claude Code", folder()).unwrap();
    assert!(text.chars().count() <= MOST, "{}", text.chars().count());
    assert!(text.contains("Files changed (60):") && text.contains("- and "), "{text}");
    assert!(named_files(&text).len() < MOST_FILES, "less than the first level names: {}", named_files(&text).len());
}

// ---- the brief of a file ----------------------------------------------------------------------------------------------------------

#[test]
fn the_brief_of_a_session_file_makes_the_same_summary_as_the_rows_of_the_session() {
    let items = vec![
        user("Make the parser keep going after an error"),
        Item::Plan(vec![step("Change the loop", StepStatus::Doing), step("Add a test", StepStatus::Pending)]),
        edit(&format!("{FOLDER}/src/parser.rs")),
        edit("/etc/hosts"),
        said("Done with the loop."),
        footer(How::Fine, "Done"),
    ];
    let mut builder = Builder::new();
    items.iter().for_each(|item| builder.push(item));
    let brief = builder.finish(origin_of("Claude Code", folder()), &[]);
    assert_eq!(of_brief(&brief, None), of_rows(&items, "Claude Code", folder()));
    let with_error = of_brief(&brief, Some("The usage limit was reached")).unwrap();
    assert!(with_error.contains("The last error:\n> The usage limit was reached"), "{with_error}");
    assert_eq!(named_files(&with_error), ["src/parser.rs"]);
    // A session in which nothing was asked has none.
    assert_eq!(of_brief(&Builder::new().finish(origin_of("Claude Code", folder()), &[]), None), None);
}

// ---- when it is offered, and what stays ---------------------------------------------------------------------------------------------

#[test]
fn it_is_offered_where_a_turn_is_over_and_none_is_at_work() {
    let empty = log_of(vec![hello()]);
    assert_eq!(finished_turns(&empty), 0);
    assert!(!offered(&empty), "nothing was said");
    let mut events = vec![hello()];
    events.extend(turn("first", "one"));
    let over = log_of(events.clone());
    assert_eq!(finished_turns(&over), 1);
    assert!(offered(&over));
    events.push(Event::User { text: "second".into(), queued: false, files: Vec::new() });
    events.push(Event::Working { doing: None, secs: 1 });
    let working = log_of(events);
    assert!(working.working.is_some() && !offered(&working), "a turn that goes on is not cut off by a new session");
}

#[test]
fn an_ask_that_waits_holds_the_door_back_until_the_agent_hangs_up() {
    let mut events = vec![hello()];
    events.extend(turn("first", "one"));
    events.push(Event::Ask {
        id: 1,
        what: crate::chat::AskKind::Question,
        title: "Which one?".into(),
        details: Vec::new(),
        offers: vec!["A".into()],
        shape: crate::chat::Shape::default(),
    });
    let mut log = log_of(events);
    assert!(log.asked().is_some() && !log.over);
    assert!(!offered(&log), "the agent waits for an answer that a new session would cut off");
    log.apply(Event::Over);
    // Mended to the new fact (night_thread_interactions, D1): the end of the program settles the question that waited, as one that nobody
    // answered, so none is asked any more; it stayed open and live before, which was the fault.
    assert!(log.asked().is_none() && log.over);
    assert!(offered(&log), "an agent that is gone asks nothing any more: the way on is the summary");
}

#[test]
fn the_turns_that_an_agent_told_again_when_a_session_was_gone_back_to_are_over_too() {
    let log = log_of(vec![
        hello(),
        Event::User { text: "an old ask".into(), queued: false, files: Vec::new() },
        Event::Said { text: "an old answer".into(), fresh: true },
        Event::Resumed { loaded: true, told: 2 },
    ]);
    assert!(log.history > 0, "the replay is the history");
    assert_eq!(finished_turns(&log), 1);
    assert!(offered(&log));
}

#[test]
fn what_stays_above_is_the_talk_and_the_turns_that_ended_well_then_the_hairline_and_no_try_again() {
    let items = vec![
        user("one"),
        Item::Thought("hm".into()),
        edit(&format!("{FOLDER}/a.rs")),
        said("answer one"),
        footer(How::Fine, "Done"),
        user("two"),
        said("half of it"),
        Item::Note { text: "it failed: limit".into(), bad: true },
        footer(How::Failed, "it failed: limit"),
        Item::Checkpoint { turn: 2, scope: "s".into(), root: FOLDER.into(), files: 1 },
        Item::User { text: "waits".into(), queued: true, files: Vec::new() },
    ];
    let kept = kept_rows(&items);
    assert_eq!(kept, vec![user("one"), said("answer one"), footer(How::Fine, "Done"), user("two"), said("half of it"), note(EARLIER_SESSION, false)]);
    // A log made of what stays has no line that offers to try the failed turn again: the new Thread is not in the old one's trouble.
    let mut log = ChatLog::default();
    for item in kept {
        log.put(item);
    }
    assert!(log.retry().is_none());
}
