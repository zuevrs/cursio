//! The plan of a read for each card, the readers of what a command prints, a command run through programs that stand in for the agent's, and what a run knows of the reads.
//! No real agent runs: a command is `sh -c` with a script, or a script that stands in under the agent's own name in a folder of the test's.

use super::*;
use crate::testkit::scratch::Scratch;

fn words(line: &[&str]) -> Vec<String> {
    line.iter().map(|word| word.to_string()).collect()
}

fn rows(list: &[(&str, &str)]) -> Vec<(String, String)> {
    list.iter().map(|(value, title)| (value.to_string(), title.to_string())).collect()
}

fn card(key: &str) -> &'static VendorSpec {
    crate::vendors::by_key(key).unwrap_or_else(|| panic!("{key} is a card")).spec()
}

// ---- the plan ------------------------------------------------------------------------------

#[test]
fn every_card_says_how_its_models_are_read_and_the_plan_is_what_it_says() {
    let start = words(&["agent", "acp"]);
    let plans: Vec<(&'static str, Plan)> = crate::vendors::all().iter().map(|vendor| (vendor.spec().key, plan(vendor.spec(), &start))).collect();
    // Mended to the new fact (the card of Droid): ten cards, and the count said nine.
    // Mended to the new fact: Hermes Agent is the eleventh card, and one plan stands for each card.
    assert_eq!(plans.len(), crate::vendors::all().len(), "one plan for each of the cards: {plans:?}");
    let said = |key: &str| plans.iter().find(|(own, _)| *own == key).map(|(_, plan)| plan.clone()).unwrap_or_else(|| panic!("{key} has a plan"));
    // Two agents are read over a connection of their own, as a Thread starts them.
    assert_eq!(said("claude"), Plan::OneShot { command: start.clone(), within: ONE_SHOT_WITHIN });
    assert_eq!(said("codex"), Plan::OneShot { command: start.clone(), within: ONE_SHOT_WITHIN });
    // Four have a command of their own program that prints the models and starts no session.
    assert_eq!(said("omp"), Plan::Command { program: "omp", argv: &["models", "--json"], parse: Parse::OmpJson, within: COMMAND_WITHIN });
    assert_eq!(said("pi"), Plan::Command { program: "pi", argv: &["--list-models"], parse: Parse::PiTable, within: COMMAND_WITHIN });
    assert_eq!(said("opencode"), Plan::Command { program: "opencode", argv: &["models"], parse: Parse::Slugs, within: COMMAND_WITHIN });
    assert_eq!(said("cursor"), Plan::Command { program: "cursor-agent", argv: &["--list-models"], parse: Parse::IdDashName, within: COMMAND_WITHIN });
    // Five have no way that is known to leave nothing behind, and the card says why (Droid's page says a command prints the models, and nobody has seen how). Mended to the new fact: Hermes Agent is one, for its models
    // come in the answer to `session/new`, and a session that is opened only to read them stays in a person's list. Antigravity is one: it has `agy models`, a table that no reader here is written for.
    // Devin is one: it has a command whose output nobody has seen. Mended to the new fact (dsh is asked once, with a probe session): dsh was the third of the seven and is not one of these any more.
    for key in ["gemini", "droid", "hermes", "antigravity", "devin"] {
        match said(key) {
            Plan::Nothing { why } => assert!(why.len() > 20, "{key} says why in a line: {why:?}"),
            other => panic!("{key} is not read: {other:?}"),
        }
    }
    // Mended to the new fact (Grok's answer to `initialize` lists its models): Grok was one of the six and is not one of these any more. It is read over a connection that goes no further than that answer, so it
    // makes no session and leaves nothing behind (`initialize_tests` pins how).
    assert_eq!(said("grok"), Plan::Initialize { command: start.clone(), within: ONE_SHOT_WITHIN });
    // Mended to the new fact (dsh is asked once, with a probe session): dsh is read over a connection of its own like the two above, but it can close a session and not delete one, so its read leaves one empty
    // session behind and is asked ONCE for a home: its plan is a kind of its own, and `once_tests` pins when it is asked.
    assert_eq!(said("dsh"), Plan::OneShotOnce { command: start.clone(), within: ONE_SHOT_WITHIN });
}

#[test]
fn a_command_is_the_program_of_the_card_and_never_a_word_of_the_start_line() {
    // The line that starts an agent can be anything a person wrote; what a read runs is the card's own program with the card's own words.
    for start in [words(&[]), words(&["somewhere-else", "--do-something"])] {
        assert_eq!(plan(card("omp"), &start), Plan::Command { program: "omp", argv: &["models", "--json"], parse: Parse::OmpJson, within: COMMAND_WITHIN }, "{start:?}");
    }
}

#[test]
fn a_one_shot_read_needs_the_line_that_starts_the_agent() {
    assert!(matches!(plan(card("claude"), &[]), Plan::Nothing { .. }), "an agent that cannot be started has no tab, and nothing to ask");
    assert!(matches!(plan(card("codex"), &words(&["codex-acp"])), Plan::OneShot { .. }));
}

#[test]
fn the_cards_of_a_one_shot_read_are_the_two_whose_sessions_were_recorded_to_stay_out_of_their_lists() {
    // The slice is a decision about what a read leaves behind: a card does not take a one-shot read without that being written down in its row of the lists.
    let one_shots: Vec<&str> = crate::vendors::all().iter().filter(|vendor| vendor.spec().model_list == ModelList::OneShot).map(|vendor| vendor.spec().key).collect();
    assert_eq!(one_shots, ["claude", "codex"]);
    // Mended to the new fact (dsh is asked once, with a probe session): a read that LEAVES a session behind is a kind of its own, never a third card of the one above, and dsh is the one card that takes it,
    // with the words that say what is left behind in its row of the lists.
    let once: Vec<(&str, &str)> = crate::vendors::all()
        .iter()
        .filter_map(|vendor| match vendor.spec().model_list {
            ModelList::OneShotOnce { why } => Some((vendor.spec().key, why)),
            _ => None,
        })
        .collect();
    assert_eq!(once.iter().map(|(key, _)| *key).collect::<Vec<_>>(), ["dsh"]);
    assert!(once.iter().all(|(_, why)| why.len() > 60), "the card says what is left behind: {once:?}");
}

// ---- what a command prints ---------------------------------------------------------------------

const OMP_JSON: &str = r#"{"models":[{"provider":"anthropic","kind":"chat","id":"claude-sonnet-4-5","selector":"anthropic/claude-sonnet-4-5","name":"Claude Sonnet 4.5"},{"provider":"openai","kind":"chat","id":"gpt-5","selector":"openai/gpt-5","name":"GPT-5"},{"provider":"x","kind":"chat","id":"nameless","selector":"x/nameless"}]}"#;

#[test]
fn omps_json_gives_the_selector_as_the_value_and_the_name_as_the_title() {
    assert_eq!(
        parse(Parse::OmpJson, OMP_JSON),
        rows(&[("anthropic/claude-sonnet-4-5", "Claude Sonnet 4.5"), ("openai/gpt-5", "GPT-5"), ("x/nameless", "x/nameless")]),
        "a model with no name is called by its value"
    );
    // The JSON is the last line where the program said something before it.
    assert_eq!(parse(Parse::OmpJson, &format!("loading\n{OMP_JSON}\n")).len(), 3);
    // Not JSON, no `models`, a model with no selector or one that is not a word: nothing is made of them.
    assert!(parse(Parse::OmpJson, "no models here").is_empty());
    assert!(parse(Parse::OmpJson, r#"{"models":"many"}"#).is_empty());
    assert!(parse(Parse::OmpJson, r#"{"models":[{"id":"a"},{"selector":"two words"},{"selector":""},{"selector":7}]}"#).is_empty());
}

#[test]
fn pis_table_gives_provider_slash_model_and_wants_its_header() {
    let table = "provider   model              context  max-out  thinking  images\nanthropic  claude-sonnet-4-5  200K     64K      yes       yes\nopenai     gpt-5              400K     128K     yes       yes\n";
    assert_eq!(parse(Parse::PiTable, table), rows(&[("anthropic/claude-sonnet-4-5", "claude-sonnet-4-5"), ("openai/gpt-5", "gpt-5")]));
    // A row of another width is no row of this table, and a table with no header is not read at all.
    let ragged = "provider model context max-out thinking images\nopenai gpt-5 400K\nopenai gpt-5-mini 400K 128K yes yes\n";
    assert_eq!(parse(Parse::PiTable, ragged), rows(&[("openai/gpt-5-mini", "gpt-5-mini")]));
    assert!(parse(Parse::PiTable, "openai gpt-5 400K 128K yes yes\n").is_empty());
    assert!(parse(Parse::PiTable, "No models available. Set an API key.\n").is_empty());
}

#[test]
fn opencodes_lines_are_provider_slash_model_and_nothing_else_is_a_model() {
    let said = "anthropic/claude-sonnet-4-5\nollama-cloud/gemma4:31b\n\nThis is a sentence with a / in it\n/leading\ntrailing/\nanthropic/claude-sonnet-4-5\n";
    assert_eq!(parse(Parse::Slugs, said), rows(&[("anthropic/claude-sonnet-4-5", "anthropic/claude-sonnet-4-5"), ("ollama-cloud/gemma4:31b", "ollama-cloud/gemma4:31b")]), "each once, in order");
}

#[test]
fn cursors_lines_are_an_id_a_dash_and_a_name_and_the_marks_after_the_name_are_not_part_of_it() {
    let said = "Available models\n\nauto - Auto\ncomposer-2.5 - Composer 2.5  (current)\ngpt-5.2-codex-high - GPT-5.2 Codex High (default)\nclaude-sonnet-4-5-thinking - Sonnet 4.5 1M Thinking\n\nTip: use --model <id> or /model <id> to switch.\n";
    assert_eq!(
        parse(Parse::IdDashName, said),
        rows(&[("auto", "Auto"), ("composer-2.5", "Composer 2.5"), ("gpt-5.2-codex-high", "GPT-5.2 Codex High"), ("claude-sonnet-4-5-thinking", "Sonnet 4.5 1M Thinking")])
    );
    assert!(parse(Parse::IdDashName, "Not logged in - run `cursor-agent login`\n").is_empty(), "an id is one word: a sentence with a dash in it is no model");
}

#[test]
fn colour_and_cursor_escapes_and_carriage_returns_are_not_part_of_a_model() {
    let coloured = "\u{1b}[1manthropic/claude\u{1b}[0m\r\n\u{1b}[32mopenai/gpt-5\u{1b}[39m\r\n";
    assert_eq!(parse(Parse::Slugs, coloured), rows(&[("anthropic/claude", "anthropic/claude"), ("openai/gpt-5", "openai/gpt-5")]));
}

#[test]
fn a_list_is_cut_at_the_most_and_a_long_name_is_cut_whole() {
    let many: String = (0..5_000).map(|n| format!("provider/model-{n}\n")).collect();
    let listed = parse(Parse::Slugs, &many);
    assert_eq!(listed.len(), MOST_MODELS);
    assert_eq!(listed[0].0, "provider/model-0");
    let long = format!("a - {}\n", "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467} ".repeat(400));
    let [(value, title)] = parse(Parse::IdDashName, &long).try_into().expect("one model");
    assert_eq!(value, "a");
    assert!(title.chars().count() <= MOST_NAME, "{}", title.chars().count());
    assert!(title.trim_end().ends_with("\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}"), "a family of emoji is cut whole, never in the middle: {title:?}");
    // An id that is longer than an id can be is no model.
    assert!(parse(Parse::Slugs, &format!("{}/x\n", "p".repeat(MOST_ID))).is_empty());
}

#[test]
fn binary_and_one_enormous_line_give_no_model_and_no_panic() {
    let junk: String = (0u8..=255).map(char::from).collect::<String>().repeat(50);
    for kind in [Parse::OmpJson, Parse::PiTable, Parse::Slugs, Parse::IdDashName] {
        assert!(parse(kind, &junk).is_empty(), "{kind:?}");
        assert!(parse(kind, &"x".repeat(5 << 20)).is_empty(), "{kind:?}");
        assert!(parse(kind, "").is_empty(), "{kind:?}");
    }
}

/// b2735: what a command that ended with an error is told to have said is its last line on the error output, read from the left as it stands (none of the characters that turn a line round,
/// `wire::is_turning`) and cut between whole clusters; a line of nothing else is no line.
#[test]
fn what_a_command_said_last_when_it_ended_with_an_error_is_one_line_cut_between_clusters_without_the_characters_that_turn_the_text_round() {
    assert_eq!(ended_badly(Some(3), b"not signed in\nsecond line\n\n"), "it ended with code 3: second line");
    assert_eq!(ended_badly(Some(7), b" \n"), "it ended with code 7");
    assert_eq!(ended_badly(None, b"x"), "it was ended before it printed the models");
    for ch in ('\u{2000}'..='\u{2fff}').filter(|ch| crate::wire::is_turning(*ch)) {
        assert_eq!(ended_badly(Some(1), format!("warming up\nboom{ch}: no key\n").as_bytes()), "it ended with code 1: boom: no key", "{ch:?}");
    }
    assert_eq!(ended_badly(Some(1), "real words\n\u{202e}\u{2069}\n".as_bytes()), "it ended with code 1: real words", "a line of nothing else is no line");
    crate::testkit::hostile::each_cluster_at_the_cut(200, "tail", |what, line, kept| {
        assert_eq!(ended_badly(Some(1), line.as_bytes()), format!("it ended with code 1: {kept}"), "{what} at the cut");
    });
}

/// A program that Windows ended is told with its status in hex and in words (`acp::exit_words`, the one table of every line of a program's end), and the line is still read as it was: the last line
/// that the program printed comes after the first `: `, which the words of a status have none of.
#[test]
fn a_command_that_windows_ended_is_told_with_its_status_in_words_and_a_code_it_chose_with_the_number() {
    for (code, windows) in [(0xC000_0005_u32 as i32, "0xC0000005, access violation"), (0xC000_0135_u32 as i32, "0xC0000135, a library it needs was not found"), (0xC000_0374_u32 as i32, "0xC0000374")] {
        let code_words = if cfg!(windows) { windows.to_string() } else { code.to_string() };
        assert_eq!(ended_badly(Some(code), b"nothing\n"), format!("it ended with code {code_words}: nothing"));
        assert_eq!(ended_badly(Some(code), b""), format!("it ended with code {code_words}"));
        assert_eq!(Why::of(&ended_badly(Some(code), b"nothing\n"), "Codex", Duration::from_secs(30)), Why::Ended { said: Some("nothing".to_string()) });
        assert_eq!(Why::of(&ended_badly(Some(code), b""), "Codex", Duration::from_secs(30)), Why::Ended { said: None });
    }
    for code in [1, 2, 127, 137, -1] {
        assert_eq!(ended_badly(Some(code), b""), format!("it ended with code {code}"));
    }
}

// ---- a command, through programs that stand in ------------------------------------------------

#[cfg(unix)]
fn sh(name: &str, script: &str, within: Duration) -> Result<String, String> {
    let scratch = Scratch::new(name);
    run_command(Path::new("/bin/sh"), &["-c", script], scratch.create(), within)
}

/// `sh`, for the system that runs the test: the script `script` for a Unix, and for a Windows the lines `windows` of a batch file that is run as the program of the command. What it
/// says has the line ends of a Unix: a batch file says `\r\n`, and the test reads what the command printed and not how a system ends its lines.
fn ran(name: &str, script: &str, windows: &str, within: Duration) -> Result<String, String> {
    #[cfg(unix)]
    {
        let _ = windows;
        sh(name, script, within)
    }
    #[cfg(windows)]
    {
        let _ = script;
        let scratch = Scratch::new(name);
        let dir = scratch.create();
        let program = crate::testkit::stage_windows::batch(dir, "stand-in", windows);
        run_command(&program, &[], dir, within).map(|said| said.replace("\r\n", "\n"))
    }
}

/// Whether the process with this number is gone, asked for a moment (a process that was killed is a zombie until the one that holds it lets it go).
#[cfg(unix)]
fn gone(pid: i32) -> bool {
    let until = Instant::now() + crate::testkit::slack_for(Duration::from_secs(5));
    while Instant::now() < until {
        // SAFETY: signal 0 only asks whether the process is there.
        if unsafe { libc::kill(pid, 0) } != 0 {
            return true;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    false
}

fn pid_in(file: &Path) -> i32 {
    let until = Instant::now() + crate::testkit::slack_for(Duration::from_secs(2));
    while Instant::now() < until {
        if let Some(pid) = std::fs::read_to_string(file).ok().and_then(|text| text.trim().parse().ok()) {
            return pid;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    panic!("no number in {}", file.display());
}

#[test]
fn a_command_that_prints_is_read_to_its_end_and_an_error_says_what_the_program_said() {
    assert_eq!(ran("probe-run-prints", "echo a/b; echo c/d", "echo a/b\necho c/d", Duration::from_secs(20)), Ok("a/b\nc/d\n".to_string()));
    let failed = ran(
        "probe-run-fails",
        "echo 'not signed in' >&2; echo 'second line' >&2; exit 3",
        ">&2 echo not signed in\n>&2 echo second line\nexit /b 3",
        Duration::from_secs(20),
    )
    .expect_err("an exit with a code is an error");
    assert!(failed.contains("code 3") && failed.contains("second line"), "{failed}");
    let silent = ran("probe-run-silent", "exit 7", "exit /b 7", Duration::from_secs(20)).expect_err("an error with nothing said");
    assert!(silent.contains("code 7"), "{silent}");
    assert_eq!(ran("probe-run-nothing", "exit 0", "exit /b 0", Duration::from_secs(20)), Ok(String::new()), "a program that prints nothing is ended well, and is no list (`read_in`)");
}

#[cfg(unix)]
#[test]
fn a_command_that_never_ends_is_ended_at_the_limit_with_what_it_started() {
    let scratch = Scratch::new("probe-run-never");
    let dir = scratch.create();
    let (started, then) = (dir.join("child.pid"), Instant::now());
    let script = format!("sleep 60 &\necho $! > '{}'\nsleep 60", started.display());
    let ended = run_command(Path::new("/bin/sh"), &["-c", &script], dir, Duration::from_millis(600));
    let why = ended.expect_err("it did not answer");
    assert!(why.contains("did not answer"), "{why}");
    assert!(then.elapsed() < crate::testkit::slack_for(Duration::from_secs(10)), "the limit was kept: {:?}", then.elapsed());
    assert!(gone(pid_in(&started)), "what the program started is ended with it");
}

#[cfg(unix)]
#[test]
fn a_command_that_prints_without_end_is_stopped_at_four_mebibytes() {
    let then = Instant::now();
    let why = sh("probe-run-flood", "yes provider/model | head -c 9000000", Duration::from_secs(30)).expect_err("more than a list can be");
    assert!(why.contains("more than 4 MiB"), "{why}");
    assert!(then.elapsed() < crate::testkit::slack_for(Duration::from_secs(20)), "{:?}", then.elapsed());
}

#[cfg(unix)]
#[test]
fn a_command_that_ends_and_leaves_a_child_with_its_output_is_not_waited_for() {
    let scratch = Scratch::new("probe-run-child");
    let dir = scratch.create();
    let started = dir.join("child.pid");
    let script = format!("sleep 60 &\necho $! > '{}'\necho p/m", started.display());
    let then = Instant::now();
    assert_eq!(run_command(Path::new("/bin/sh"), &["-c", &script], dir, Duration::from_secs(20)), Ok("p/m\n".to_string()));
    assert!(then.elapsed() < crate::testkit::slack_for(Duration::from_secs(10)), "the child that holds the pipe is ended, not waited for: {:?}", then.elapsed());
    assert!(gone(pid_in(&started)));
}

#[test]
fn a_program_that_is_not_there_says_so() {
    let scratch = Scratch::new("probe-run-missing");
    let why = run_command(&scratch.create().join("no-such-program"), &[], scratch.create(), Duration::from_secs(5)).expect_err("it is not there");
    assert!(why.starts_with("cannot run"), "{why}");
}

/// A program that stands in for an agent's own, by the name that its card gives, in a folder of the test's: staged whole and put in place by a rename.
#[cfg(unix)]
fn stand_in(dir: &Path, name: &str, script: &str) -> PathBuf {
    use std::os::unix::fs::PermissionsExt;
    let path = dir.join(name);
    let part = dir.join(format!("{name}.part"));
    std::fs::write(&part, format!("#!/bin/sh\n{script}\n")).unwrap();
    std::fs::set_permissions(&part, std::fs::Permissions::from_mode(0o755)).unwrap();
    std::fs::rename(&part, &path).unwrap();
    path
}

/// `stand_in`, for the system that runs the test: the script `script` for a Unix, and for a Windows the batch file `NAME.cmd` that a package manager puts where it puts the program of an
/// agent, with the lines `windows`.
fn standing_in(dir: &Path, name: &str, script: &str, windows: &str) -> PathBuf {
    #[cfg(unix)]
    {
        let _ = windows;
        stand_in(dir, name, script)
    }
    #[cfg(windows)]
    {
        let _ = script;
        crate::testkit::stage_windows::batch(dir, name, windows)
    }
}

fn command_plan(program: &'static str, argv: &'static [&'static str], parse: Parse) -> Plan {
    Plan::Command { program, argv, parse, within: Duration::from_secs(20) }
}

#[test]
fn a_command_read_runs_in_a_folder_of_its_own_that_is_taken_away_and_gives_the_models() {
    let scratch = Scratch::new("probe-read-command");
    let dir = scratch.create();
    let log = dir.join("where.log");
    // On Windows the program says where it is with `cd` and each word it was given with a loop that `shift`s.
    let windows = format!("cd >> \"{log}\"\n:next\nif \"%~1\"==\"\" goto done\n>> \"{log}\" echo %~1\nshift\ngoto next\n:done\necho anthropic/claude\necho openai/gpt-5", log = log.display());
    standing_in(dir, "opencode", &format!("pwd >> '{}'\nprintf '%s\\n' \"$@\" >> '{}'\necho anthropic/claude\necho openai/gpt-5", log.display(), log.display()), &windows);
    let plan = command_plan("opencode", &["models"], Parse::Slugs);
    let read = read_in(&plan, "OpenCode", &[dir.to_path_buf()], None).expect("the models");
    assert_eq!(read, rows(&[("anthropic/claude", "anthropic/claude"), ("openai/gpt-5", "openai/gpt-5")]));
    let told = std::fs::read_to_string(&log).unwrap();
    let mut lines = told.lines();
    let folder = lines.next().expect("where it ran");
    assert!(folder.contains("cursio-write-"), "a folder of Cursio's own, which every list of sessions leaves out: {folder}");
    assert!(!Path::new(folder).exists(), "and it is taken away at the end: {folder}");
    assert_eq!(lines.next(), Some("models"), "the words of the card and no other");
}

#[test]
fn a_command_that_prints_nothing_that_is_a_model_is_no_list_and_a_program_that_is_not_found_says_where_it_looked() {
    let scratch = Scratch::new("probe-read-nothing");
    let dir = scratch.create();
    standing_in(dir, "pi", "echo 'No models available. Set an API key.'", "echo No models available. Set an API key.");
    let plan = command_plan("pi", &["--list-models"], Parse::PiTable);
    assert_eq!(read_in(&plan, "pi", &[dir.to_path_buf()], None), Err("it listed no model that could be read".to_string()));
    standing_in(dir, "pi", "exit 0", "exit /b 0");
    assert_eq!(read_in(&plan, "pi", &[dir.to_path_buf()], None), Err("it listed no model that could be read".to_string()), "a program that prints nothing is no list either");
    let missing = read_in(&command_plan("not-installed-anywhere", &["models"], Parse::Slugs), "x", &[dir.to_path_buf()], None).expect_err("not found");
    assert!(missing.contains("not-installed-anywhere") && missing.contains("not found"), "{missing}");
    let nothing = read_in(&Plan::Nothing { why: "no way is known" }, "x", &[], None).expect_err("no plan, no read");
    assert_eq!(nothing, "no way is known");
}

/// The login shell of a person as a stand-in: a login of it puts `hidden` on the PATH, as the profile script of a version manager does, and it is then the real `sh` with the words that
/// are left once the flags of the login (`-l`, `-i`) are taken off, so that it reads no profile of whoever runs the test.
#[cfg(unix)]
fn login_shell_with(dir: &Path, hidden: &Path) -> PathBuf {
    let shells = dir.join("shells");
    std::fs::create_dir_all(&shells).unwrap();
    stand_in(&shells, "sh", &format!("PATH='{}':\"$PATH\"\nexport PATH\nwhile [ \"$1\" = -l ] || [ \"$1\" = -i ]; do shift; done\nexec /bin/sh \"$@\"", hidden.display()))
}

// Stays on Unix: a Windows has no login shell to hand a program to (`os_shell::command_line` gives the words alone there), and the shell here is the `sh` that a profile script changes the PATH of.
#[cfg(unix)]
#[test]
fn a_program_that_only_the_login_shell_finds_is_read_through_that_shell() {
    let scratch = Scratch::new("probe-read-by-shell");
    let dir = scratch.create();
    let hidden = dir.join("hidden");
    std::fs::create_dir_all(&hidden).unwrap();
    let log = dir.join("words.log");
    stand_in(&hidden, "opencode", &format!("printf '%s\\n' \"$@\" >> '{}'\necho anthropic/claude\necho openai/gpt-5", log.display()));
    let shell = login_shell_with(dir, &hidden);
    let plan = command_plan("opencode", &["models"], Parse::Slugs);
    // The places that programs are looked for do not have it (the folder that a login adds is not one of them), as for a window that was opened from the Dock.
    assert!(crate::agents::find("opencode", &[dir.to_path_buf()]).is_none());
    let read = read_in(&plan, "OpenCode", &[dir.to_path_buf()], Some(&shell)).expect("the models, through the shell");
    assert_eq!(read, rows(&[("anthropic/claude", "anthropic/claude"), ("openai/gpt-5", "openai/gpt-5")]));
    assert_eq!(std::fs::read_to_string(&log).unwrap().lines().collect::<Vec<_>>(), ["models"], "it was run with the words of the card and no other");
    // With no shell it is what it was, and a shell that does not have the program says the same.
    let without = read_in(&plan, "OpenCode", &[dir.to_path_buf()], None).expect_err("not found");
    assert!(without.contains("opencode") && without.contains("not found"), "{without}");
    let lacking = read_in(&command_plan("not-installed-anywhere", &["models"], Parse::Slugs), "x", &[dir.to_path_buf()], Some(&shell)).expect_err("not found");
    assert!(lacking.contains("not-installed-anywhere") && lacking.contains("not found"), "{lacking}");
}

// Stays on Unix: the login shell is a shell of the POSIX words (`exec "$0" "$@"`), and a Windows has none to ask.
#[cfg(unix)]
#[test]
fn the_login_shell_is_asked_only_where_the_places_do_not_have_the_program_and_only_if_its_words_are_the_posix_ones() {
    let scratch = Scratch::new("probe-by-shell-refusals");
    let dir = scratch.create();
    let hidden = dir.join("hidden");
    std::fs::create_dir_all(&hidden).unwrap();
    stand_in(&hidden, "opencode", "echo anthropic/claude");
    let shell = login_shell_with(dir, &hidden);
    let args = words(&["models"]);
    // Found only by the shell: the shell, and the words that make it run the program (`exec "$0" "$@"`, the program, its words).
    let (program, line) = by_login_shell("opencode", &args, &[dir.to_path_buf()], Some(&shell)).expect("the shell has it");
    assert_eq!(program, shell);
    assert_eq!(line[line.len() - 2..], ["opencode".to_string(), "models".to_string()]);
    // Where the places have it, the read goes as it always did.
    assert_eq!(by_login_shell("opencode", &args, std::slice::from_ref(&hidden), Some(&shell)), None);
    // A path is asked of no shell, no shell is no way, and a program that the shell does not have is not found.
    assert_eq!(by_login_shell("/opt/x/opencode", &args, &[], Some(&shell)), None);
    assert_eq!(by_login_shell("opencode", &args, &[dir.to_path_buf()], None), None);
    assert_eq!(by_login_shell("not-installed-anywhere", &args, &[dir.to_path_buf()], Some(&shell)), None);
    // A shell whose words are not the POSIX ones (`exec "$0" "$@"` is theirs) is left alone, and not even asked.
    let fish = stand_in(&dir.join("shells"), "fish", "exit 1");
    assert_eq!(by_login_shell("opencode", &args, &[dir.to_path_buf()], Some(&fish)), None);
}

#[cfg(windows)]
mod on_windows;

// ---- what a run knows ------------------------------------------------------------------------

/// A card of its own for a test: another key, and the way to read that the test names, so that no test of the store shares a key with the agents' own cards (a window test
/// tells the store what Claude Code or Codex list, and the tests of this file run beside it).
fn card_of(key: &'static str, how: ModelList) -> &'static VendorSpec {
    let mut spec = *card("opencode");
    spec.key = key;
    spec.model_list = how;
    Box::leak(Box::new(spec))
}

const A_WEEK: Duration = STALE_AFTER;

#[test]
fn a_read_is_asked_once_for_an_agent_in_a_run_and_it_is_marked_as_being_read_at_once() {
    let spec = card_of("probe-test-once", ModelList::OneShot);
    assert!(!reading("probe-test-once"));
    let job = ask(spec, "Once", "agent acp", None, Vec::new()).expect("a job for an agent that has no list");
    assert!(reading("probe-test-once"), "marked at once, before the job runs");
    assert!(ask(spec, "Once", "agent acp", None, Vec::new()).is_none(), "asked once in a run, whatever the list is");
    drop(job);
}

#[test]
fn a_list_that_is_a_week_old_is_asked_again_in_the_background_and_a_newer_one_is_not() {
    let spec = card_of("probe-test-stale", ModelList::OneShot);
    assert!(ask(spec, "Stale", "agent acp", Some(A_WEEK - Duration::from_secs(1)), Vec::new()).is_none(), "a list that is not a week old is known");
    let job = ask(spec, "Stale", "agent acp", Some(A_WEEK), Vec::new());
    assert!(job.is_some(), "a week is old: the list is shown at once and asked again behind it");
    let fresh = card_of("probe-test-fresh", ModelList::OneShot);
    assert!(ask(fresh, "Fresh", "agent acp", Some(Duration::ZERO), Vec::new()).is_none(), "a list that a Thread or a read of this run made is as new as the run");
}

#[test]
fn nothing_is_asked_of_a_card_that_has_no_way_and_nothing_of_a_one_shot_that_has_no_line() {
    let none = card_of("probe-test-none", ModelList::None { why: "no way that leaves nothing behind is known" });
    assert!(ask(none, "None", "agent acp", None, Vec::new()).is_none());
    assert!(!reading("probe-test-none"), "and it is not marked as being read");
    let one_shot = card_of("probe-test-no-line", ModelList::OneShot);
    assert!(ask(one_shot, "No line", "", None, Vec::new()).is_none(), "an agent that cannot start is not asked");
    assert!(!reading("probe-test-no-line"));
}

#[test]
fn a_read_is_not_asked_where_it_is_not_allowed() {
    // A unit test and a scripted run ask for nothing unless they say so (`allow_in_test`, `CURSIO_MODEL_READ`).
    assert!(begin("omp", "omp", "omp --mode rpc", SystemTime::now()).is_none());
    assert!(begin("no-such-card", "x", "x", SystemTime::now()).is_none());
}

#[test]
fn a_job_that_read_tells_the_store_and_one_that_failed_says_why_and_is_not_asked_again() {
    let scratch = Scratch::new("probe-job");
    let dir = scratch.create();
    standing_in(dir, "opencode", "echo anthropic/claude\necho openai/gpt-5", "echo anthropic/claude\necho openai/gpt-5");
    let spec = card_of("probe-test-job-ok", ModelList::Command { argv: &["models"], parse: Parse::Slugs });
    // The card's own program is looked for in the folders the job was given.
    let job = ask(spec, "Job", "", None, vec![dir.to_path_buf()]).expect("a job");
    assert!(reading("probe-test-job-ok"));
    job.run();
    assert!(!reading("probe-test-job-ok"), "a read that ended is no longer going on");
    assert_eq!(crate::small_jobs::listed("probe-test-job-ok"), rows(&[("anthropic/claude", "anthropic/claude"), ("openai/gpt-5", "openai/gpt-5")]));
    assert_eq!(crate::small_jobs::is_listed("probe-test-job-ok", "openai/gpt-5"), Some(true));
    assert!(ask(spec, "Job", "", None, vec![dir.to_path_buf()]).is_none(), "not asked again in this run");

    let failing = card_of("probe-test-job-failed", ModelList::Command { argv: &["models"], parse: Parse::Slugs });
    let nowhere = ask(failing, "Job", "", None, Vec::new()).expect("a job");
    nowhere.run();
    assert!(!reading("probe-test-job-failed"));
    assert!(failed("probe-test-job-failed").is_some_and(|why| why.contains("not found")), "{:?}", failed("probe-test-job-failed"));
    assert!(crate::small_jobs::listed("probe-test-job-failed").is_empty(), "a read that found nothing leaves no list");
    assert!(ask(failing, "Job", "", None, Vec::new()).is_none(), "a failed read is not asked again in this run either");
}

#[cfg(unix)]
#[test]
fn a_million_short_lines_that_fit_are_read_to_their_end_and_make_one_model() {
    let then = Instant::now();
    let said = sh("probe-run-million", "yes a/b | head -n 1000000", Duration::from_secs(30)).expect("four million bytes fit in what is read");
    assert_eq!(said.lines().count(), 1_000_000);
    assert_eq!(parse(Parse::Slugs, &said), rows(&[("a/b", "a/b")]), "each value once, whatever the number of lines");
    assert!(then.elapsed() < crate::testkit::slack_for(Duration::from_secs(25)), "{:?}", then.elapsed());
}

/// What a read leaves behind: the list in the one file that holds the lists, and nothing else of its own; the folder it ran in is taken away and no program of it is left.
#[cfg(unix)]
#[test]
fn a_read_leaves_the_list_and_no_other_file_no_folder_and_no_program() {
    let scratch = Scratch::new("probe-leaves");
    let dir = scratch.create();
    let (data, programs, log) = (dir.join("data"), dir.join("programs"), dir.join("where.log"));
    std::fs::create_dir_all(&data).unwrap();
    std::fs::create_dir_all(&programs).unwrap();
    stand_in(&programs, "opencode", &format!("pwd >> '{log}'\necho $$ >> '{log}'\necho anthropic/claude\necho openai/gpt-5", log = log.display()));
    let _disk = crate::small_jobs::keep_in(&data);
    let spec = card_of("probe-test-leaves", ModelList::Command { argv: &["models"], parse: Parse::Slugs });
    ask(spec, "Leaves", "", None, vec![programs.clone()]).expect("a job").run();
    assert!(crate::small_jobs::kept_on_disk("probe-test-leaves").is_some(), "the list is kept");
    let mut files: Vec<String> = std::fs::read_dir(&data).unwrap().flatten().map(|entry| entry.file_name().to_string_lossy().into_owned()).collect();
    files.sort();
    assert_eq!(files, ["agent_models_seen.json"], "no other file is written");
    let told = std::fs::read_to_string(&log).unwrap();
    let mut lines = told.lines();
    let folder = lines.next().expect("where it ran");
    assert!(!Path::new(folder).exists(), "the folder the read ran in is taken away: {folder}");
    let pid: i32 = lines.next().expect("its number").trim().parse().unwrap();
    assert!(gone(pid), "no program of the read is left");
}
