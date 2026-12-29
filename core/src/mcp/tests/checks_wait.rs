//! build63 p2: the tool `checks` waits for the checks of a pull request when it is told to `wait`. What command that is, how long
//! the tool is let take (the time asked for, and the ask of `gh` that is out where it ends), which ends are answers, and what an
//! agent reads of it: the tool's own words, the skill, and the brief of a Manager. A look without `wait` is as it was.

use super::*;

fn all() -> Options {
    Options::parse(&words(&["--all"])).unwrap()
}

fn call(given: Value) -> Call {
    comes_to("checks", given, &all()).unwrap()
}

fn argv_of(given: Value) -> Vec<String> {
    call(given).argv
}

fn secs(seconds: u64) -> Duration {
    Duration::from_secs(seconds)
}

#[test]
fn a_look_is_the_command_it_was_and_a_wait_is_that_command_with_wait_and_the_time() {
    assert_eq!(argv_of(json!({})), ["git", "checks"]);
    assert_eq!(argv_of(json!({ "project": 2 })), ["git", "checks", "--pane", "2"]);
    // What a look has no use for is not passed on: the command refuses `--timeout` where it is not waiting.
    assert_eq!(argv_of(json!({ "timeout": 5 })), ["git", "checks"]);
    assert_eq!(argv_of(json!({ "wait": false, "timeout": 5 })), ["git", "checks"]);

    assert_eq!(argv_of(json!({ "wait": true })), ["git", "checks", "--wait", "--timeout", "120"]);
    assert_eq!(argv_of(json!({ "wait": true, "timeout": 45 })), ["git", "checks", "--wait", "--timeout", "45"]);
    // Where and for which project come first, as for every tool of the project, and the wait after them.
    assert_eq!(
        argv_of(json!({ "wait": true, "project": 2, "machine": "devbox", "timeout": 90 })),
        ["git", "checks", "--machine", "devbox", "--pane", "2", "--wait", "--timeout", "90"]
    );
    // Said as words, as the other tools take them.
    assert_eq!(argv_of(json!({ "wait": "yes", "timeout": "30" })), ["git", "checks", "--wait", "--timeout", "30"]);
}

#[test]
fn the_time_of_a_wait_is_one_second_at_the_least_and_1800_at_the_most_as_the_command_takes_it() {
    for (given, sent) in [(0.0, "1"), (0.2, "1"), (-5.0, "1"), (1.0, "1"), (45.4, "45"), (45.6, "46"), (1800.0, "1800"), (99999.0, "1800")] {
        let argv = argv_of(json!({ "wait": true, "timeout": given }));
        assert_eq!(argv[argv.len() - 1], sent, "{given}");
    }
    // The tool says what the command says: the same usual time and the same most.
    assert_eq!((CHECKS_WAIT, CHECKS_MOST), (120, 1800.0));
    assert_eq!(Duration::from_secs(CHECKS_WAIT), crate::gitops::wait::USUAL);
    assert_eq!(CHECKS_MOST, crate::gitops::wait::MOST);
    // What is not a number is refused before anything is run.
    let said = comes_to("checks", json!({ "wait": true, "timeout": "soon" }), &all()).unwrap_err();
    assert_eq!(said, "timeout should be a number");
}

#[test]
fn a_wait_is_stopped_after_the_time_it_was_given_and_the_ask_of_gh_that_may_be_out_and_a_look_after_a_minute() {
    let limit = |given: Value| call(given).limit;
    assert_eq!(limit(json!({})), secs(60));
    assert_eq!(limit(json!({ "timeout": 600 })), secs(60), "a look has no use for a time");
    assert_eq!(limit(json!({ "wait": true })), secs(150), "two minutes, and the 30 seconds that `gh` is given to answer");
    assert_eq!(limit(json!({ "wait": true, "timeout": 600 })), secs(630));
    assert_eq!(limit(json!({ "wait": true, "timeout": 99999 })), secs(1830));
    assert_eq!(limit(json!({ "wait": true, "timeout": 0 })), secs(31));
    // The 30 is what the command gives `gh` to say what a pull request is, and not a number of the tool's own.
    assert_eq!(secs(CHECKS_ASK), crate::gitops::wait::OVER);
    assert!(call(json!({ "wait": true })).limit > secs(CHECKS_WAIT), "the tool is never stopped while the command is still in its time");
}

#[test]
fn the_ends_of_a_wait_are_answers_and_a_failure_of_gh_or_a_wrong_command_is_not() {
    assert_eq!(call(json!({})).fine, [0]);
    assert_eq!(call(json!({ "wait": true })).fine, [0, 3, 4, 124]);

    let ends = [
        (0, "the checks have ended after 30 s: all passed\nchecks are passing\n  passed    build\n"),
        (3, "the checks have ended after 30 s: 1 failed (build)\n1 check failing\n  FAILED    build\n"),
        (4, "pull request #7 is merged\nchecks are passing\n  passed    build\n"),
        (124, "still pending after 120 s\n1 check pending\n  pending   build\n"),
    ];
    for (code, said) in ends {
        let fake = Fake::giving(move |_| outcome(code, said, ""));
        let answer = call_tool(&server(&all(), &fake), "checks", json!({ "wait": true }));
        assert_eq!(answer["result"]["isError"], false, "{code}: {answer}");
        assert_eq!(text_of(&answer), said.trim_end(), "{code}");
        let seen = fake.calls();
        assert_eq!((seen.len(), seen[0].argv.clone()), (1, words(&["git", "checks", "--wait", "--timeout", "120"])));
    }
    // What went wrong is an error, in the words the command has for it (without the `cursio git: ` it begins with): `gh` that is not
    // signed in ends the wait at once with 1.
    let fake = Fake::giving(|_| outcome(1, "", "cursio git: gh is not signed in: run gh auth login\n"));
    let answer = call_tool(&server(&all(), &fake), "checks", json!({ "wait": true }));
    assert_eq!(answer["result"]["isError"], true);
    assert_eq!(text_of(&answer), "gh is not signed in: run gh auth login");
    // A look that ends with one of the numbers of a wait is not an answer: a look has none of them.
    let fake = Fake::giving(|_| outcome(3, "what", ""));
    let answer = call_tool(&server(&all(), &fake), "checks", json!({}));
    assert_eq!(answer["result"]["isError"], true);
    // The time that ran out in the runner (it stopped the command) is the runner's words and not the command's.
    let fake = Fake::giving(|_| Outcome { code: 0, out: String::new(), err: String::new(), end: End::TimedOut });
    let answer = call_tool(&server(&all(), &fake), "checks", json!({ "wait": true, "timeout": 20 }));
    assert_eq!((answer["result"]["isError"].clone(), text_of(&answer)), (true.into(), "it took more than 50 seconds, and was stopped".to_string()));
}

#[test]
fn the_tool_says_what_a_wait_is_and_takes_the_time_as_a_number_and_nothing_else_besides() {
    let tools = all_tools(&all());
    let tool = tools.iter().find(|tool| tool.name == "checks").unwrap();
    assert!(tool.about.contains("With `wait` it returns as soon as the checks end"), "{}", tool.about);
    // Mended to the NEW fact (b855): the one sentence of where a tool works comes after `Changes nothing.`, so the text ends with it now.
    assert!(tool.about.contains("Changes nothing. It works in this pane's project;") && tool.about.ends_with("name another with project and machine."), "{}", tool.about);
    assert!(tool.about.len() <= MOST_ABOUT, "{}", tool.about);
    // It still only reads, and still goes to the remote.
    assert_eq!((tool.effect, tool.web, tool.strict), (Effect::Reads, true, true));

    let listed = tool.listed();
    let properties = &listed["inputSchema"]["properties"];
    assert_eq!(properties["timeout"]["description"], "Seconds to wait at most, with wait (120 when left out).");
    assert_eq!((properties["timeout"]["type"].clone(), properties["wait"]["type"].clone()), ("number".into(), "boolean".into()));
    // Mended to the new fact (g4, b286): a failed check ends the wait, so it no longer says "until no check is pending".
    assert!(properties["wait"]["description"].as_str().unwrap().contains("Wait until the checks end or one fails"));
    assert!(tool.about.contains("or one of them fails (the others may still be running)"), "{}", tool.about);
    assert!(tool.about.contains("which failed first and which were still running"), "{}", tool.about);
    assert!(
        properties["timeout"]["description"].as_str().unwrap().contains(&format!("({CHECKS_WAIT} when left out)")),
        "the words say the number that the tool takes"
    );
    let names: Vec<&str> = properties.as_object().unwrap().keys().map(String::as_str).collect();
    assert_eq!(names, ["project", "wait", "timeout", "machine"]);
    assert_eq!(listed["inputSchema"]["additionalProperties"], false);
    let said = comes_to("checks", json!({ "wait": true, "seconds": 5 }), &all()).unwrap_err();
    assert!(said.contains("\"seconds\" is not an argument of this tool"), "{said}");
}

#[test]
fn the_skill_and_the_brief_of_a_manager_each_have_one_line_for_checks_with_wait_and_no_section_of_their_own() {
    let skill = crate::control::skill_markdown();
    let lines: Vec<&str> = skill.lines().filter(|line| line.contains("cursio git checks --wait")).collect();
    assert_eq!(lines.len(), 1, "one line: {lines:?}");
    let line = lines[0];
    for fact in [
        "`cursio git checks --wait [--timeout <secs>]`",
        "the tool `checks` with `wait` and `timeout`",
        "exit `0` all passed",
        "`3` one failed",
        // Added with g4 (b286): a failed check ends the wait at once, and the words and the JSON say what it left running.
        "or at once when one fails",
        "which failed first and which were still running",
        "`stopped_early`",
        "`4` the pull request is closed or merged, or there is none or it has no checks",
        "`124` still pending when the time was out",
        "120 seconds if `--timeout` is not said, 1800 at most",
        "a failure of `gh` ends it at once",
        "`waited`",
        "`ended`",
    ] {
        assert!(line.contains(fact), "the skill does not say {fact:?}: {line}");
    }
    // It is a line of the section of git, and the line that lists the verbs of `cursio git` is still the first of them (the list of verbs is read from it).
    let at = |text: &str| skill.find(text).unwrap();
    assert!(at("## 6. Git") < at(line) && at(line) < at("## 7. Remote Machines"));
    let first = skill.lines().find(|line| line.starts_with("- `cursio git ")).unwrap();
    assert!(first.contains("status|branch-status") && first.ends_with("inspection."), "{first}");

    let brief = crate::manager::brief_words();
    assert!(brief.contains("call `checks` with `wait`"), "{brief}");
    assert_eq!(brief.matches("`checks`").count(), 1, "one sentence: {brief}");
}
