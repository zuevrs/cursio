//! c5: every shape of failure that a verb of `--machine` has, through the program's own `on_machine_with`, against a stand-in for the Cursio
//! on the other computer. The owner's sweep (`silent_sweep_machine.sh`, 114 shapes, run against a real ssh) found that 90 of them printed
//! nothing, and no test had known: each verb was tried with a far end that spoke on the standard output. Here the far end speaks on the
//! standard error, as the real one does when it fails, and ends 1 or 2 (or 5, a refusal), and the person must read what it said.
//!
//! The words of a shape are the family of fault, not a quotation of one release: what matters here is that whatever the far Cursio says
//! comes out whole and with its exit, and that no verb can be handed to another computer without a shape in this file.

#[cfg(unix)]
use super::*;
use std::collections::BTreeSet;

/// One shape of failure: the verb, the words after it (`--machine devbox` is added), how the far Cursio ends and what it says on its error
/// output (`\n` inside the text is a line break there).
struct Shape {
    verb: &'static str,
    // The words and what is said are read by the sweep that runs the far Cursio, which is for a Unix.
    #[cfg(unix)]
    words: &'static [&'static str],
    ends: i32,
    #[cfg(unix)]
    says: &'static str,
}

#[cfg(unix)]
const fn shape(verb: &'static str, words: &'static [&'static str], ends: i32, says: &'static str) -> Shape {
    Shape { verb, words, ends, says }
}

#[cfg(not(unix))]
const fn shape(verb: &'static str, _words: &'static [&'static str], ends: i32, _says: &'static str) -> Shape {
    Shape { verb, ends }
}

/// The shapes. Each verb has a fault of the words typed (2), a fault of the place or the thing named (1), and where the verb has them the
/// refusals (5) and the usage that is printed whole over several lines.
const SHAPES: &[Shape] = &[
    shape("hooks", &["install", "nonesuch"], 2, "cursio: hooks: nonesuch is not an agent that says its state: claude, codex, gemini, cursor, grok, pi or opencode"),
    shape("hooks", &["frobnicate"], 2, "cursio: hooks: frobnicate? (install, uninstall, status or look)"),
    shape("hooks", &["install", "claude", "--bogus"], 2, "cursio: --bogus is not an option of this command"),
    shape("hooks", &["uninstall", "codex"], 1, "cursio: hooks: cannot read /home/me/.codex/hooks.json: it is not there"),
    shape("hooks", &["look"], 1, "cursio: hooks: /home/me/.claude/settings.json is not valid JSON at line 3, column 9"),
    shape("doctor", &["--bogus"], 2, "cursio: doctor: --bogus?\nusage: cursio doctor [--machines]\n  --machines   how each computer of the config answers"),
    shape("doctor", &["extra", "words"], 2, "cursio: doctor: extra?\nusage: cursio doctor [--machines]"),
    shape("doctor", &["--machines"], 1, "cursio: doctor: no computer is in the config file (add one in Settings, Computers)"),
    shape("doctor", &[], 1, "cursio: doctor: 2 things need you: no session server is running; the config file is not valid"),
    shape("checkpoint", &["undo"], 2, "cursio: checkpoint: which checkpoint? (cursio checkpoint list shows them)"),
    shape("checkpoint", &["save", "--scope", "bogus"], 2, "cursio: checkpoint: `bogus` is not a plain word (letters, digits, - _ . and at most 64)"),
    shape("checkpoint", &["list", "--root", "/nonexistent"], 1, "cursio: checkpoint: /nonexistent: it is not there"),
    shape("checkpoint", &["diff", "nonesuch"], 1, "cursio: checkpoint: no checkpoint is called nonesuch"),
    shape("checkpoint", &["prune"], 1, "cursio: checkpoint: this folder is not in a project"),
    shape("git", &["status"], 1, "cursio: git: not a git repository (or any of the parent folders): /home/me"),
    shape("git", &["frobnicate"], 2, "cursio: git: frobnicate? (status, branch-status, diff, stage, unstage, commit, push, pull ...)"),
    shape("git", &["--root", "/nonexistent", "status"], 1, "cursio: git: /nonexistent: it is not there"),
    shape("git", &["diff", "--bogus"], 2, "cursio: --bogus is not an option of this command"),
    shape("git", &["commit"], 1, "cursio: git: a commit needs a message: -m TEXT"),
    shape("git", &["switch", "nonesuch"], 1, "cursio: git: nonesuch: no branch is called so\nerror: pathspec 'nonesuch' did not match any file(s) known to git"),
    // With no pane the far end is never asked (c4): the refusal is made here, and ends 2 as a fault of the words typed does.
    shape("project", &["root"], 2, "cursio: on another computer a project is named by its pane: cursio project root --pane PANE --machine NAME"),
    shape("project", &["read", "/nonexistent", "--pane", "1"], 1, "cursio: /nonexistent: it is not in the project"),
    shape("project", &["root", "--pane", "99"], 1, "cursio: no pane is called 99 (`cursio ps` lists them)"),
    shape("project", &["files", "--find", "", "--pane", "1"], 1, "cursio: --find wants a name of 1 to 200 characters"),
    shape("project", &["thread", "--pane", "1"], 1, "cursio: cursio project thread: name one Thread, by the session id that the message which names it gives"),
    shape("project", &["frobnicate", "--pane", "1"], 1, "cursio: cursio project frobnicate? (root, files, read or thread)"),
    shape("project", &["files", "--limit", "x", "--pane", "1"], 1, "cursio: --limit wants a number, not x"),
    shape("worktree", &["list"], 1, "cursio: worktree: this folder is not in a git project"),
    shape("worktree", &["remove", "nonesuch"], 1, "cursio: worktree: no Worktree is called nonesuch"),
    shape("worktree", &["new"], 2, "cursio: worktree new: what is the task called? (cursio worktree new NAME)"),
    shape("worktree", &["frobnicate"], 2, "cursio: worktree: frobnicate? (new, list, remove, merge ...)"),
    shape("worktree", &["new", "task", "--agent", "claude"], 5, "refused: the helper asks for more power than its Manager has (full access against read only)"),
    shape("schedule", &["list"], 1, "cursio: cannot read /home/me/.config/cursio/config.toml: its table of automations is not valid"),
    shape("schedule", &["run", "nonesuch"], 1, "cursio: no automation is called nonesuch"),
    shape("schedule", &["history", "nonesuch"], 1, "cursio: no automation is called nonesuch, and no run of one is kept"),
    shape("schedule", &["check", "every nonesuch"], 2, "cursio: that is not a schedule:\n  every nonesuch\n        ^ a day or a time was wanted here"),
    shape("schedule", &["enable"], 2, "cursio: which automation? (cursio schedule list shows them)"),
    shape("plugin", &["enable", "nonesuch"], 1, "cursio: plugin: nonesuch is not a plugin that is installed"),
    shape("plugin", &["logs", "nonesuch", "-n", "x"], 2, "cursio: -n wants a number, not x"),
    shape("plugin", &["frobnicate"], 2, "cursio: plugin: frobnicate? (list, enable, disable, reload, logs or doctor)"),
    shape("plugin", &["doctor", "nonesuch"], 1, "cursio: plugin: nonesuch: it is not there\ncursio: plugin: 0 plugins are installed"),
    shape("sessions", &["--product", "nonesuch"], 2, "cursio: nonesuch is not an agent that has sessions (claude, codex, omp, pi, cursor or opencode)"),
    shape("sessions", &["--all", "--bogus"], 2, "cursio: --bogus is not an option of this command"),
    shape("sessions", &["--product", "cursor"], 1, "cursio: Cursor Agent keeps its sessions where only it can read them, and says it has none"),
    shape("account", &["use", "nonesuch"], 1, "cursio: account: claude has no profile called nonesuch"),
    shape("account", &["add"], 2, "cursio: account: add what? (cursio account add AGENT PROFILE)"),
    shape("account", &["rotate", "nonesuch"], 1, "cursio: account: nonesuch is not an agent that has accounts"),
    shape("account", &["status", "--bogus"], 2, "cursio: --bogus is not an option of this command"),
    shape("omp-config", &["get", "nonesuch"], 1, "cursio: omp-config: no setting is called nonesuch"),
    shape("omp-config", &["set", "nonesuch", "1"], 1, "cursio: omp-config: no setting is called nonesuch, and nothing was written"),
    shape("omp-config", &["frobnicate"], 2, "cursio: omp-config: frobnicate? (list, get, set or reset)"),
    shape("omp-config", &["reset"], 2, "cursio: omp-config: reset which setting?"),
    shape("omp-config", &["list", "--profile", "/nonexistent"], 1, "cursio: omp-config: /nonexistent: it is not there"),
];

#[cfg(unix)]
#[test]
fn every_failing_shape_of_every_verb_prints_what_the_far_cursio_said_and_ends_as_it_did() {
    let stand = Stand::new("sweep-shapes");
    // An ssh that runs here what it is told to run there: the far Cursio is the program that the Computer's `command` names.
    let ssh = stand.ssh("ssh", "for last; do :; done; exec sh -c \"$last\"");
    let mut silent = Vec::new();
    let mut wrong = Vec::new();
    for (at, shape) in SHAPES.iter().enumerate() {
        let says = stand.file(&format!("says-{at}"), &format!("{}\n", shape.says));
        let far = stand.program(&format!("far-{at}"), &format!("cat '{says}' >&2\nexit {}", shape.ends));
        let (ended, err) = run_on(&ssh, computer(Some(&far)), shape.verb, shape.words);
        if err.trim().is_empty() {
            silent.push(format!("cursio {} {}", shape.verb, shape.words.join(" ")));
        }
        if (ended, err.as_str()) != (Some(shape.ends), format!("{}\n", shape.says).as_str()) {
            wrong.push(format!("cursio {} {}: ended {ended:?}, said {err:?}", shape.verb, shape.words.join(" ")));
        }
    }
    assert!(silent.is_empty(), "these shapes printed nothing through --machine: {silent:#?}");
    assert!(wrong.is_empty(), "these shapes did not end or speak as the far Cursio did: {wrong:#?}");
}

#[test]
fn the_verbs_of_the_sweep_are_the_verbs_that_the_dispatcher_hands_to_another_computer_and_no_others() {
    let handed: BTreeSet<&str> = crate::FAR_VERBS.iter().map(|(verb, _)| *verb).collect();
    let shaped: BTreeSet<&str> = SHAPES.iter().map(|shape| shape.verb).collect();
    let unseen: Vec<_> = handed.difference(&shaped).collect();
    let unhanded: Vec<_> = shaped.difference(&handed).collect();
    assert!(unseen.is_empty(), "these verbs are handed to another computer and have no shape of failure here: {unseen:?}");
    assert!(unhanded.is_empty(), "these verbs have shapes here and are not handed to another computer (`FAR_VERBS` in main.rs): {unhanded:?}");
    // Each has the two kinds of fault: of the words that were typed (2) and of what they named or where they were run (1).
    for verb in &handed {
        let ends: BTreeSet<i32> = SHAPES.iter().filter(|shape| shape.verb == *verb).map(|shape| shape.ends).collect();
        assert!(ends.contains(&1) && ends.contains(&2), "{verb} has shapes that end with {ends:?}: it needs one of 1 and one of 2");
        assert!(SHAPES.iter().filter(|shape| shape.verb == *verb).count() >= 3, "{verb} has too few shapes");
    }
}

#[test]
fn the_dispatcher_hands_a_verb_to_another_computer_only_by_the_one_list() {
    // A verb is handed over by `on_machine`, and the verbs that are handed over are read from `FAR_VERBS` and nowhere else: an arm of the
    // dispatcher that names its own verb for it would be a verb that no list here knows of.
    let main = crate::testkit::tree::read("src/main.rs");
    let stray: Vec<String> =
        main.lines().enumerate().filter(|(_, line)| line.contains("on_machine(\"")).map(|(at, line)| format!("main.rs:{}: {}", at + 1, line.trim())).collect();
    assert!(stray.is_empty(), "a verb is handed to another computer outside `FAR_VERBS`: {stray:#?}");
    assert!(main.contains("far_verb(verb)"), "the dispatcher no longer reads the list");
}

/// The verbs that have lines in `cursio --help`, and whether the lines of each say `--machine` as an option.
fn verbs_that_take_a_computer() -> BTreeSet<String> {
    let verbs: BTreeSet<String> = crate::help()
        .lines()
        .filter_map(|line| line.strip_prefix("       cursio ").or_else(|| line.strip_prefix("cursio ")))
        .filter_map(|named| named.split_whitespace().next())
        .filter(|verb| verb.chars().next().is_some_and(|first| first.is_ascii_alphabetic() || first == '-'))
        .map(str::to_string)
        .collect();
    verbs
        .into_iter()
        .filter(|verb| {
            crate::usage_of(verb).is_some_and(|usage| usage.split(|c: char| c.is_whitespace() || "[]|(),;".contains(c)).any(|word| word == "--machine"))
        })
        .collect()
}

#[test]
fn a_verb_whose_usage_says_it_takes_a_computer_is_handed_over_or_works_panes_and_is_looked_at_here() {
    let known: BTreeSet<&str> =
        crate::FAR_VERBS.iter().map(|(verb, _)| *verb).chain(crate::control::PANE_VERBS.iter().copied()).collect();
    let taking = verbs_that_take_a_computer();
    assert!(taking.len() >= 8, "the scan of the usage found only {taking:?}");
    let unknown: Vec<&String> = taking.iter().filter(|verb| !known.contains(verb.as_str())).collect();
    assert!(unknown.is_empty(), "the usage says these verbs take --machine, and neither FAR_VERBS nor PANE_VERBS has them: {unknown:?}");
}

/// What the commands that work panes were when each was looked at for this sweep. A command added to `control::PANE_VERBS` is a red test
/// until it is looked at: does it take `--machine`, and does a failure of the connection say something?
///
/// Mended in build109 (t5) to the new fact: `notify` was added to the commands that work panes. It takes `--machine` as every one of them does (`control::run`
/// reads it first, so a computer that is not one of the config ends 2 before the text is looked at), and it asks the windows that look at that computer's panes.
///
/// Mended in build137 (t2) to the new fact: `run` was added to the commands that work panes. It takes `--machine` as every one of them does, and on another
/// computer it starts the pane through that computer's server and reads it back through the same connection (the pane's number is that server's).
///
/// Mended in b2778 to the new fact: `workflow` was added to the commands that work panes. It takes `--machine` as every one of them does (`control::run` reads it first, so a
/// computer that is not one of the config ends 2 before the verb is looked at), and on another computer it asks that computer's server, whose runs and panes they are.
///
/// Mended to the new fact: `events` was added to the commands that work panes. It takes `--machine` as every one of them does (`control::run` reads it first, so a computer that is not one of
/// the config ends 2 before the verb is looked at), and on another computer it listens to that computer's server, whose panes they are; the end of its stream says whose server ended.
///
/// Mended to the new fact: `pane` was added to the commands that work panes. It takes `--machine` as every one of them does (`control::run` reads it first, so a computer that is
/// not one of the config ends 2 before the verb is looked at), and on another computer it asks the windows that look at that computer's panes, whose tabs and splits they are.
const PANE_VERBS_LOOKED_AT: [&str; 24] = [
    "ps", "list", "whoami", "spawn", "read", "send", "keys", "answer", "wait", "name", "close", "kill", "tab", "agent", "machine", "skill",
    "restart", "open", "-e", "notify", "run", "workflow", "events", "pane",
];

/// The one of them that connects nowhere: it prints the Skill and has no computer to be about.
const PANE_VERBS_WITH_NO_COMPUTER: [&str; 1] = ["skill"];

#[test]
fn the_commands_that_work_panes_are_the_ones_that_this_sweep_has_looked_at() {
    let mut now: Vec<&str> = crate::control::PANE_VERBS.to_vec();
    let mut seen: Vec<&str> = PANE_VERBS_LOOKED_AT.to_vec();
    now.sort_unstable();
    seen.sort_unstable();
    assert_eq!(now, seen, "a command that works panes was added or taken away: look at what it says when its computer cannot be reached");
}

#[test]
fn a_command_that_works_panes_is_told_when_the_computer_is_not_one_of_the_config_and_ends_with_2() {
    for verb in PANE_VERBS_LOOKED_AT.iter().filter(|verb| !PANE_VERBS_WITH_NO_COMPUTER.contains(verb)) {
        // The words go to this test's standard error, which the harness keeps. What is told here is the code: 2, a fault of the words typed.
        let ended = crate::control::run(verb, &["--machine".to_string(), "nobody-has-named-this".to_string()]);
        assert_eq!(ended, Some(2), "cursio {verb} --machine nobody-has-named-this");
    }
}

/// How ssh stands, as a command that works panes meets it: the ssh stand-in's words, and what the person must read in what is said.
#[cfg(unix)]
const UNREACHED: &[(&str, &str, &[&str])] = &[
    ("a login that is refused", "echo 'me@devbox.example.com: Permission denied (publickey).' >&2; exit 255", &["Permission denied (publickey)", "ssh-copy-id"]),
    ("an ssh that ends with no word", "exit 255", &["me@devbox.example.com closed the connection without saying why"]),
    ("a far shell with no Cursio", "echo 'sh: 1: exec: cursio: not found' >&2; exit 127", &["not found", "not installed"]),
    ("a far end that ends well and says nothing", "exit 0", &["closed the connection without saying why"]),
    ("a host that is not known", "echo 'ssh: Could not resolve hostname devbox.example.com: Name or service not known' >&2; exit 255", &["not known"]),
];

#[cfg(unix)]
#[test]
fn a_command_that_works_panes_names_the_computer_and_says_why_when_it_cannot_be_reached() {
    let stand = Stand::new("sweep-panes-unreached");
    for (at, (what, script, wanted)) in UNREACHED.iter().enumerate() {
        let ssh = stand.ssh(&format!("ssh-{at}"), script);
        let _in_the_place_of_ssh = crate::testkit::remote::program_in_test(&ssh);
        let Err(said) = crate::control::connect_to(Some(&computer(None)), false) else { panic!("{what}: it was reached") };
        assert!(said.starts_with("devbox: "), "{what}: the Computer comes first: {said}");
        for word in *wanted {
            assert!(said.contains(word), "{what}: {word:?} is not in {said:?}");
        }
        assert!(!said.contains("os error"), "{what}: {said}");
    }
}
