//! What `cursio automation add|edit|remove` reads from the line, how what is said lies over the entry that is there, what each ask comes to against the config as it is, and which command is refused where it runs.
//! Nothing here starts a program or a session server: the words, the entries and the file text are all that is looked at.

use super::*;
use crate::config_edit::Change;

fn words(items: &[&str]) -> Vec<String> {
    items.iter().map(|item| item.to_string()).collect()
}

/// Two automations: one that starts an agent and waits when it is due again, and one that runs a program.
const TWO: &str = r#"
[[schedule]]
name = "nightly"
when = "daily 02:00"
agent = "claude"
project = "~/app"
prompt = "Fix the flaky test"
on_overlap = "queue"

[[schedule]]
name = "Weekly Report"
when = "weekly mon 10:00"
command = "echo hi"
"#;

fn config() -> Config {
    Config::parse(TWO).expect("a config with two automations")
}

/// What the text of a config comes to when `what` is made against it, read again as the reader reads it.
fn after(what: &Automation) -> Config {
    let change = change_of(what, &config()).expect("the ask is a change");
    let text = config_edit::apply(TWO, std::slice::from_ref(&change)).expect("the writer takes the change");
    Config::parse(&text).expect("what was written reads again")
}

fn names_of(config: &Config) -> Vec<String> {
    config.schedules.list.iter().map(|schedule| schedule.name.clone()).collect()
}

#[test]
fn an_ask_is_read_from_its_words_and_an_edit_keeps_what_it_leaves_out() {
    let add = read("add", &words(&["nightly", "--when", "daily 09:00", "--agent", "claude", "--prompt", "Fix it", "--project", "~/app", "--queue"])).expect("an add");
    let fields = AutomationFields {
        when: Some("daily 09:00".into()),
        agent: Some("claude".into()),
        prompt: Some("Fix it".into()),
        project: Some("~/app".into()),
        command: None,
        queue: Some(true),
    };
    assert_eq!(add, Automation::Add { name: "nightly".into(), fields });

    // An edit says only what changes, and a word said empty is a word to take out: it is `Some("")`, not left out.
    let edit = read("edit", &words(&["nightly", "--prompt", ""])).expect("an edit");
    assert_eq!(edit, Automation::Edit { name: "nightly".into(), rename: None, fields: AutomationFields { prompt: Some(String::new()), ..AutomationFields::default() } });
    let skip = read("edit", &words(&["nightly", "--skip"])).expect("an edit that says skip");
    assert_eq!(skip, Automation::Edit { name: "nightly".into(), rename: None, fields: AutomationFields { queue: Some(false), ..AutomationFields::default() } });
    let renamed = read("edit", &words(&["nightly", "--rename", "early"])).expect("an edit that renames");
    assert_eq!(renamed, Automation::Edit { name: "nightly".into(), rename: Some("early".into()), fields: AutomationFields::default() });
    assert_eq!(read("remove", &words(&["nightly"])).expect("a remove"), Automation::Remove { name: "nightly".into() });
}

#[test]
fn what_follows_an_option_is_its_value_even_when_it_looks_like_one_and_two_dashes_end_the_options() {
    // A prompt or a name that begins with dashes is text: it is never taken for an option of the command, and cannot turn one on.
    let Automation::Add { name, fields } = read("add", &words(&["--when", "daily 09:00", "--agent", "--dangerous", "--prompt", "--queue", "--", "--odd-name"])).expect("an add") else {
        panic!("an add is read as an add");
    };
    assert_eq!(name, "--odd-name");
    assert_eq!(fields.agent.as_deref(), Some("--dangerous"));
    assert_eq!(fields.prompt.as_deref(), Some("--queue"));
    assert_eq!(fields.queue, None, "the word that was the value of `--prompt` did not turn the queue on");
    // `--when=...` is the same as `--when ...`.
    let Automation::Add { fields, .. } = read("add", &words(&["a", "--when=every 30m", "--command=echo hi"])).expect("an add") else { panic!("an add") };
    assert_eq!((fields.when.as_deref(), fields.command.as_deref()), (Some("every 30m"), Some("echo hi")));
}

#[test]
fn a_line_that_does_not_say_what_it_means_is_refused_in_words_before_anything_is_asked() {
    for (verb, line, said) in [
        ("add", vec!["--when", "daily 09:00"], "which automation?"),
        ("add", vec!["a", "b", "--when", "daily 09:00"], "which automation?"),
        ("add", vec!["a"], "when should it run?"),
        ("add", vec!["a", "--when", "   "], "when should it run?"),
        ("add", vec!["a", "--when", "daily 09:00", "--rename", "b"], "`--rename` is for"),
        ("add", vec!["a", "--when", "daily 09:00", "--queue", "--skip"], "opposite"),
        ("add", vec!["a", "--when", "daily 09:00", "--tz", "Europe/Moscow"], "is not an option"),
        ("edit", vec!["a"], "what should change?"),
        ("edit", vec![], "which automation?"),
        ("remove", vec![], "which automation?"),
        ("remove", vec!["a", "--when", "daily 09:00"], "takes a name and nothing else"),
        ("remove", vec!["a", "--queue"], "takes a name and nothing else"),
        ("wipe", vec!["a"], "not something to do with automations"),
    ] {
        let refused = read(verb, &words(&line)).expect_err(&format!("`{verb} {line:?}` is refused"));
        assert!(refused.contains(said), "`{verb} {line:?}` says {refused:?}, not {said:?}");
    }
}

#[test]
fn an_edit_lays_what_it_says_over_the_entry_and_keeps_the_rest_of_it() {
    let config = config();
    let old = find(&config, "nightly").expect("the first automation");
    let said = AutomationFields { when: Some("daily 03:00".into()), prompt: Some(String::new()), ..AutomationFields::default() };
    let laid = merged(Some(old), "nightly", None, &said);
    assert_eq!(laid.name, "nightly");
    assert_eq!(laid.when, "daily 03:00", "what is said replaces");
    assert_eq!(laid.prompt.as_deref(), Some(""), "a word said empty is passed on empty, which the writer takes out");
    assert_eq!(laid.agent.as_deref(), Some("claude"), "what is not said stays");
    assert_eq!(laid.project.as_deref(), Some("~/app"));
    assert!(laid.queue, "and so does what the entry does when a run is due again");
    assert!(!merged(Some(old), "nightly", None, &AutomationFields { queue: Some(false), ..AutomationFields::default() }).queue, "unless it is said");
    assert_eq!(merged(Some(old), "nightly", Some("early"), &AutomationFields::default()).name, "early");
    // A new one has nothing to keep.
    let fresh = merged(None, "tidy", None, &AutomationFields { when: Some("every 30m".into()), command: Some("echo tidy".into()), ..AutomationFields::default() });
    assert_eq!((fresh.agent, fresh.project, fresh.prompt, fresh.queue), (None, None, None, false));
}

#[test]
fn an_add_of_a_name_that_is_taken_in_any_spelling_and_an_edit_of_one_that_is_not_there_say_so_and_name_those_that_are() {
    let config = config();
    let said = AutomationFields { when: Some("every 30m".into()), command: Some("echo hi".into()), ..AutomationFields::default() };
    for taken in ["nightly", "NIGHTLY", " Nightly ", "weekly report", "Weekly-Report"] {
        let refused = change_of(&Automation::Add { name: taken.into(), fields: said.clone() }, &config).expect_err("a name that is taken");
        assert!(refused.contains("is there already"), "{taken:?}: {refused}");
    }
    for what in [Automation::Edit { name: "weekly".into(), rename: None, fields: said.clone() }, Automation::Remove { name: "weekly".into() }] {
        let refused = change_of(&what, &config).expect_err("a name that is not there");
        assert!(refused.contains("no automation is called weekly") && refused.contains("nightly, Weekly-Report"), "{refused}");
    }
    // With none at all, and with more than the list holds.
    let none = change_of(&Automation::Remove { name: "x".into() }, &Config::default()).expect_err("nothing to remove");
    assert!(none.contains("there are none"), "{none}");
    let many: String = (0..25).map(|n| format!("[[schedule]]\nname = \"a{n}\"\nwhen = \"every 1h\"\ncommand = \"true\"\n")).collect();
    let many = Config::parse(&many).expect("twenty-five automations");
    let long = change_of(&Automation::Remove { name: "x".into() }, &many).expect_err("a name that is not there");
    assert!(long.contains("there are 25, the first of them: a0, a1,") && long.contains("a19") && !long.contains("a20"), "{long}");
}

#[test]
fn an_ask_comes_to_the_change_that_the_writer_makes_and_the_keys_it_does_not_know_stay() {
    // An add: a third entry, with only what was said.
    let added = after(&Automation::Add {
        name: "tidy up".into(),
        fields: AutomationFields { when: Some("every 30m".into()), command: Some("echo tidy".into()), ..AutomationFields::default() },
    });
    // Mended to the new fact: a name is one word in the config (`config::rig_word`: a space or a slash is a dash, which the reader and the writer both say), so `Weekly Report` of the file reads back as
    // `Weekly-Report` and what is typed as `tidy up` is written and read as `tidy-up`; `find` takes either spelling.
    assert_eq!(names_of(&added), ["nightly", "Weekly-Report", "tidy-up"]);
    let tidy = find(&added, "tidy up").expect("the new entry");
    assert_eq!((tidy.when.as_str(), tidy.command_text()), ("every 30m", Some("echo tidy")));

    // An edit that empties the prompt and moves the time: the agent, the folder and the queue are as they were.
    let edited = after(&Automation::Edit {
        name: "nightly".into(),
        rename: None,
        fields: AutomationFields { when: Some("daily 03:00".into()), prompt: Some(String::new()), ..AutomationFields::default() },
    });
    let nightly = find(&edited, "nightly").expect("the entry is still there");
    assert_eq!(nightly.when, "daily 03:00");
    assert_eq!(nightly.prompt_text(), None, "the prompt was taken out");
    assert_eq!((nightly.agent_name(), nightly.project_dir()), (Some("claude"), Some("~/app")));
    assert_eq!(nightly.on_overlap, config::Overlap::Queue);

    // A rename keeps the entry under the new name only.
    let renamed = after(&Automation::Edit { name: "NIGHTLY".into(), rename: Some("early".into()), fields: AutomationFields::default() });
    assert_eq!(names_of(&renamed), ["early", "Weekly-Report"]);

    // A remove takes that entry and no other.
    let removed = after(&Automation::Remove { name: "weekly report".into() });
    assert_eq!(names_of(&removed), ["nightly"]);
}

#[test]
fn what_the_reader_would_not_keep_is_refused_by_the_writer_and_never_reaches_the_file() {
    // The ask is a change; the text it would make is the writer's to judge, and it refuses a `when` that is no time, an entry that starts nothing and one that starts two things.
    let config = config();
    for fields in [
        AutomationFields { when: Some("whenever".into()), command: Some("echo hi".into()), ..AutomationFields::default() },
        AutomationFields { when: Some("every 30m".into()), ..AutomationFields::default() },
        AutomationFields { when: Some("every 30m".into()), command: Some("echo hi".into()), agent: Some("claude".into()), ..AutomationFields::default() },
    ] {
        let change = change_of(&Automation::Add { name: "odd".into(), fields }, &config).expect("the ask is a change");
        assert!(matches!(change, Change::AddSchedule(_)));
        assert!(config_edit::apply(TWO, std::slice::from_ref(&change)).is_err(), "the writer refuses {change:?}");
    }
}

#[test]
fn a_command_that_names_another_computer_is_refused_from_a_pane_or_for_an_agent_and_only_for_the_verbs_that_change() {
    for verb in ["add", "edit", "remove"] {
        let line = words(&[verb, "nightly", "--when", "daily 09:00"]);
        assert!(far_refusal(&line, true, false).is_some_and(|said| said.starts_with(REFUSED)), "{verb} from a pane");
        assert!(far_refusal(&line, false, true).is_some_and(|said| said.starts_with(REFUSED)), "{verb} for an agent");
        assert!(far_refusal(&line, true, true).is_some(), "{verb} from a pane for an agent");
        assert_eq!(far_refusal(&line, false, false), None, "{verb} in a terminal of the person's own");
    }
    // What only looks, and what only switches, is as it was.
    for verb in ["list", "run", "history", "enable", "disable", "check"] {
        assert_eq!(far_refusal(&words(&[verb, "nightly"]), true, true), None, "{verb}");
    }
    assert_eq!(far_refusal(&[], true, true), None);
}

#[test]
fn the_words_for_a_done_change_name_what_was_done_to_which_entry() {
    let fields = AutomationFields::default();
    assert!(done_words(&Automation::Add { name: "tidy up".into(), fields: fields.clone() }).starts_with("tidy-up: made"));
    assert!(done_words(&Automation::Edit { name: "nightly".into(), rename: Some("early".into()), fields }).starts_with("early: changed"));
    assert!(done_words(&Automation::Remove { name: "nightly".into() }).starts_with("nightly: removed"));
}
