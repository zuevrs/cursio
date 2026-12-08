//! Tests only: the three tools with which an agent asks the person for an Automation (`automation_add`, `automation_edit`, `automation_remove`). What each is as a
//! command, that the command reads back as what was meant, what each refuses before anything is run, where they stand among the tools and who is given them. What the
//! session server does with the ask is in `server_automation_tests.rs`, and what the command makes of its words is in `schedule_make/tests.rs`.

use super::*;
use crate::wire::{Automation, AutomationFields};

const NAMES: [&str; 3] = ["automation_add", "automation_edit", "automation_remove"];

fn tool(name: &str) -> Tool {
    all_tools(&Options::parse(&words(&["--all"])).unwrap()).into_iter().find(|tool| tool.name == name).unwrap()
}

fn argv_of(name: &str, given: Value) -> Vec<String> {
    comes_to(name, given, &Options::default()).unwrap().argv
}

#[test]
fn the_tools_come_in_their_order_they_do_something_and_a_level_that_only_looks_has_none() {
    let order: Vec<&str> = pane_tools().iter().map(|tool| tool.name).collect();
    // Mended to the NEW fact: the six tools for the later arranging verbs (`arrange_more_words.rs`) were added after these three, as a tool is added at the end of the list, so these are now the
    // three before the last six and no longer the last three.
    assert_eq!(order[order.len() - 9..order.len() - 6], NAMES, "a tool is added at the end of the list: {order:?}");
    for name in NAMES {
        let tool = tool(name);
        assert_eq!((tool.group, tool.effect, tool.strict, tool.web), (Group::Panes, Effect::Does, true, false), "{name}");
        assert_eq!(tool.level(), "panes", "{name}: a tool that makes Cursio start runs is not at the level that only looks");
        // The card is drawn by a window of this computer, so no tool names another one, and none is about a pane's project.
        let args: Vec<&str> = tool.args.iter().map(|arg| arg.name).collect();
        assert!(!args.contains(&"machine") && !args.contains(&"project"), "{name}: {args:?}");
        // What can start a program says so to a client that decides by it.
        let listed = tool.listed();
        assert_eq!(listed["annotations"]["destructiveHint"], true, "{name}");
        assert_eq!(listed["annotations"]["readOnlyHint"], false, "{name}");
        assert_eq!(listed["inputSchema"]["additionalProperties"], false, "{name}");
        assert!(tool.about.len() <= MOST_ABOUT && tool.about.is_ascii() && tool.about.ends_with('.'), "{name}: {}", tool.about);
    }
    use crate::config::ChatTools;
    for (level, given) in [(ChatTools::Read, false), (ChatTools::Panes, true), (ChatTools::All, true)] {
        let options: Vec<String> = level.serve().unwrap().iter().map(|word| word.to_string()).collect();
        let served: Vec<&str> = server(&Options::parse(&options).unwrap(), &Fake::saying("")).tools().iter().map(|tool| tool.name).collect();
        for name in NAMES {
            assert_eq!(served.contains(&name), given, "{level:?}: {name}");
        }
    }
    // A server that was only let look says so, and nothing is run.
    let fake = Fake::saying("ran");
    let looking = server(&Options::parse(&words(&["--read-only"])).unwrap(), &fake);
    for name in NAMES {
        let answer = call_tool(&looking, name, json!({ "name": "nightly", "when": "daily 09:00", "agent": "claude" }));
        assert!(answer["error"]["message"].as_str().unwrap_or_default().contains("read-only"), "{name}: {answer}");
    }
    assert!(fake.calls().is_empty(), "{:?}", fake.calls());
    // The listing of `cursio actions` has them with what they need.
    let listing = listing();
    let add = listing.iter().find(|tool| tool.name == "automation_add").expect("listed");
    assert_eq!((add.group, add.level, add.effect), ("panes", "panes", "does"));
    assert!(add.args.contains(&("name", true)) && add.args.contains(&("when", true)) && add.args.contains(&("agent", false)), "{:?}", add.args);
}

#[test]
fn an_ask_is_the_command_with_each_text_the_value_of_an_option_and_the_name_after_two_dashes() {
    let table: Vec<(&str, Value, Vec<&str>)> = vec![
        (
            "automation_add",
            json!({ "name": "nightly", "when": "daily 09:00", "agent": "claude", "prompt": "Check the build." }),
            vec!["automation", "add", "--when", "daily 09:00", "--agent", "claude", "--prompt", "Check the build.", "--", "nightly"],
        ),
        (
            "automation_add",
            json!({ "name": "tidy", "when": "every 30m", "command": "make clean", "folder": "~/app", "queue": true }),
            vec!["automation", "add", "--when", "every 30m", "--command", "make clean", "--project", "~/app", "--queue", "--", "tidy"],
        ),
        ("automation_add", json!({ "name": "tidy", "when": "every 30m", "command": "make", "queue": false }), vec!["automation", "add", "--when", "every 30m", "--command", "make", "--skip", "--", "tidy"]),
        // A name or a value that looks like an option is a word and nothing more.
        ("automation_add", json!({ "name": "--odd", "when": "every 30m", "command": "--help" }), vec!["automation", "add", "--when", "every 30m", "--command", "--help", "--", "--odd"]),
        // An add leaves out what it does not say, a blank one included.
        (
            "automation_add",
            json!({ "name": "x", "when": "daily 09:00", "agent": "claude", "prompt": "  ", "folder": "" }),
            vec!["automation", "add", "--when", "daily 09:00", "--agent", "claude", "--", "x"],
        ),
        ("automation_edit", json!({ "name": "nightly", "rename": "morning", "when": "daily 08:00" }), vec!["automation", "edit", "--rename", "morning", "--when", "daily 08:00", "--", "nightly"]),
        // An edit that gives a text empty takes that key out, so the empty word goes on.
        ("automation_edit", json!({ "name": "nightly", "agent": "", "command": "make" }), vec!["automation", "edit", "--agent", "", "--command", "make", "--", "nightly"]),
        ("automation_edit", json!({ "name": "nightly", "prompt": "", "queue": true }), vec!["automation", "edit", "--prompt", "", "--queue", "--", "nightly"]),
        ("automation_remove", json!({ "name": "nightly" }), vec!["automation", "remove", "--", "nightly"]),
        ("automation_remove", json!({ "name": "-rf" }), vec!["automation", "remove", "--", "-rf"]),
    ];
    for (name, given, wanted) in table {
        assert_eq!(argv_of(name, given.clone()), wanted, "{name} {given}");
    }
    // It is asked for at once and nothing waits on the person: the answer is that a card is shown.
    let call = comes_to("automation_add", json!({ "name": "x", "when": "daily 09:00", "agent": "claude" }), &Options::default()).unwrap();
    assert!(call.limit <= Duration::from_secs(30) && call.fine == vec![0], "{:?} {:?}", call.limit, call.fine);
}

#[test]
fn what_the_tool_says_is_what_the_command_reads_back() {
    let read = |name: &str, given: Value| -> Automation {
        let argv = argv_of(name, given);
        crate::schedule_make::read(&argv[1], &argv[2..]).unwrap_or_else(|why| panic!("the command was not read: {why}: {argv:?}"))
    };
    let fields = |when: Option<&str>, agent: Option<&str>, prompt: Option<&str>, project: Option<&str>, queue: Option<bool>| AutomationFields {
        when: when.map(str::to_string),
        agent: agent.map(str::to_string),
        prompt: prompt.map(str::to_string),
        project: project.map(str::to_string),
        command: None,
        queue,
    };
    assert_eq!(
        read("automation_add", json!({ "name": "nightly", "when": "daily 09:00", "agent": "claude", "prompt": "Check the build.", "folder": "~/app", "queue": true })),
        Automation::Add { name: "nightly".into(), fields: fields(Some("daily 09:00"), Some("claude"), Some("Check the build."), Some("~/app"), Some(true)) }
    );
    // A name that begins with dashes, and a value that is two of them, are what they are said to be.
    assert_eq!(
        read("automation_add", json!({ "name": "--odd", "when": "--", "agent": "-x" })),
        Automation::Add { name: "--odd".into(), fields: fields(Some("--"), Some("-x"), None, None, None) }
    );
    assert_eq!(
        read("automation_edit", json!({ "name": "nightly", "rename": "morning", "agent": "", "queue": false })),
        Automation::Edit { name: "nightly".into(), rename: Some("morning".into()), fields: fields(None, Some(""), None, None, Some(false)) }
    );
    assert_eq!(read("automation_remove", json!({ "name": "--force" })), Automation::Remove { name: "--force".into() });
}

#[test]
fn what_is_wrong_is_told_in_words_before_anything_is_run() {
    let long_name = "n".repeat(101);
    let long_prompt = "p".repeat(2001);
    let wrong: Vec<(&str, Value, &str)> = vec![
        ("automation_add", json!({ "when": "daily 09:00" }), "name is needed"),
        ("automation_add", json!({ "name": "nightly" }), "when is needed"),
        ("automation_add", json!({ "name": long_name, "when": "daily 09:00" }), "at most 100"),
        ("automation_add", json!({ "name": "two\nlines", "when": "daily 09:00" }), "one line"),
        ("automation_add", json!({ "name": "nightly", "when": "daily\n09:00" }), "one line"),
        ("automation_add", json!({ "name": "nightly", "when": "daily 09:00", "command": "x".repeat(161) }), "at most 160"),
        ("automation_add", json!({ "name": "nightly", "when": "daily 09:00", "prompt": long_prompt }), "at most 2000"),
        ("automation_add", json!({ "name": "nightly", "when": "daily 09:00", "prompt": "a\0b" }), "text of at most"),
        ("automation_add", json!({ "name": "nightly", "when": "daily 09:00", "queue": "maybe" }), "true or false"),
        ("automation_add", json!({ "name": "nightly", "when": "daily 09:00", "machine": "devbox" }), "is not an argument of this tool"),
        ("automation_add", json!({ "name": "nightly", "when": "daily 09:00", "project": "x" }), "is not an argument of this tool"),
        ("automation_edit", json!({ "name": "nightly", "rename": "two\nlines" }), "one line"),
        ("automation_edit", json!({ "name": "nightly", "folder": ["a"] }), "should be text"),
        ("automation_remove", json!({ "name": "nightly", "when": "daily 09:00" }), "is not an argument of this tool"),
        ("automation_remove", json!({}), "name is needed"),
    ];
    let fake = Fake::saying("ran");
    let srv = server(&Options::default(), &fake);
    for (name, given, said) in wrong {
        let answer = call_tool(&srv, name, given.clone());
        let words = if answer.get("error").is_some() { answer["error"]["message"].as_str().unwrap_or_default().to_string() } else { text_of(&answer) };
        assert!(answer.get("error").is_some() || answer["result"]["isError"] == true, "{name} {given}: {answer}");
        assert!(words.contains(said), "{name} {given}: `{said}` is not in {words}");
    }
    assert!(fake.calls().is_empty(), "nothing was run for an ask that was wrong: {:?}", fake.calls());
    // The names that a strict tool lists are the ones it takes.
    let add = tool("automation_add");
    let wrong = add.take(&json!({ "bogus": 1 })).err().expect("a name that is not listed is refused");
    assert!(wrong.contains("name, when, agent, command, prompt, folder, queue"), "{wrong}");
}

#[test]
fn what_the_command_says_is_given_back_whole_and_a_refusal_is_an_error_that_begins_with_its_word() {
    let said = "asked: the person is shown a card for the automation \"nightly\"";
    let fake = Fake::saying(said);
    let srv = server(&Options::default(), &fake);
    let answer = call_tool(&srv, "automation_add", json!({ "name": "nightly", "when": "daily 09:00", "agent": "claude" }));
    assert_eq!(answer["result"]["isError"], false, "{answer}");
    assert_eq!(text_of(&answer), said);
    assert_eq!(fake.calls().len(), 1);
    // Exit 5 is the refusal that every verb shares, and what it says is the agent's to read: wait, ask the person, or do without.
    let refused = "refused: an automation that an automation started is not made from its run";
    let fake = Fake::giving(move |_| outcome(5, "", &format!("cursio: {refused}\n")));
    let srv = server(&Options::default(), &fake);
    for (name, given) in [
        ("automation_add", json!({ "name": "nightly", "when": "daily 09:00", "agent": "claude" })),
        ("automation_edit", json!({ "name": "nightly", "when": "daily 10:00" })),
        ("automation_remove", json!({ "name": "nightly" })),
    ] {
        let answer = call_tool(&srv, name, given);
        assert_eq!(answer["result"]["isError"], true, "{name}: {answer}");
        assert_eq!(text_of(&answer), refused, "{name}");
    }
}

#[test]
fn odd_values_for_any_argument_make_a_command_that_keeps_every_word_where_it_belongs_or_are_refused() {
    let odd = [
        json!(null),
        json!(true),
        json!(0),
        json!(2.5),
        json!(""),
        json!(" "),
        json!("\0"),
        json!("a\0b"),
        json!("\n"),
        json!("--"),
        json!("-"),
        json!("--force"),
        json!("-rf"),
        json!("$(id)"),
        json!("a;b && c"),
        json!("\u{202e}gpj.exe"),
        json!("x".repeat(70_000)),
        json!([]),
        json!(["a"]),
        json!({}),
        json!({ "a": 1 }),
    ];
    // The options that a value follows: whatever the value looks like, it is the value of the option before it.
    const VALUED: [&str; 6] = ["--when", "--agent", "--command", "--project", "--prompt", "--rename"];
    let mut made = 0;
    for name in NAMES {
        let tool = tool(name);
        for arg in &tool.args {
            for value in &odd {
                let mut given = Map::new();
                for needed in tool.args.iter().filter(|needed| needed.need) {
                    given.insert(needed.name.to_string(), json!(if needed.name == "when" { "daily 09:00" } else { "nightly" }));
                }
                given.insert(arg.name.to_string(), value.clone());
                let given = Value::Object(given);
                let Ok(params) = tool.take(&given) else { continue };
                let Ok(call) = (tool.plan)(&params) else { continue };
                made += 1;
                let argv = &call.argv;
                assert!(argv.iter().all(|word| !word.contains('\0')), "{name} {given}: a NUL in the command");
                assert_eq!((argv[0].as_str(), argv[1].as_str()), ("automation", &name["automation_".len()..]), "{name} {given}");
                let mut at = 2;
                while at < argv.len() && argv[at] != "--" {
                    let word = argv[at].as_str();
                    if VALUED.contains(&word) {
                        at += 2;
                    } else {
                        assert!(["--queue", "--skip"].contains(&word), "{name} {given}: `{word}` is no option of the command: {argv:?}");
                        at += 1;
                    }
                }
                assert_eq!(argv.get(at).map(String::as_str), Some("--"), "{name} {given}: {argv:?}");
                assert_eq!(argv.len(), at + 2, "{name} {given}: one word, the name, follows the two dashes: {argv:?}");
            }
        }
    }
    assert!(made >= 30, "only {made} commands were made: the test is not looking at the tools");
}
