//! The files that Cursio changes for the agents (their hook settings) and its own `config.toml`, all of which go through
//! `install::rewrite`: what comes of one that was cut half way, of one of another shape, of a link that points nowhere, and of two
//! writers at once (two Cursios, or Cursio and the agent itself). Every file is in a folder of the test's own: nothing of the person
//! who runs the tests is looked at.

use super::*;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

const ALL_AGENTS: [&str; 6] = ["claude", "codex", "gemini", "cursor", "grok", "dsh"];

/// A new empty folder for a test to change files in, `cursio-files-NAME-PID-N`: it goes when the test's thread ends, a pass or a failed assert alike.
fn folder(name: &str) -> PathBuf {
    crate::testkit::scratch::fresh(&format!("files-{name}"))
}

fn read(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap()
}

/// Every file under `dir`, as the way from `dir`, in order.
fn files_in(dir: &Path) -> Vec<PathBuf> {
    fn walk(dir: &Path, base: &Path, out: &mut Vec<PathBuf>) {
        for entry in std::fs::read_dir(dir).unwrap().flatten() {
            let path = entry.path();
            if path.is_dir() {
                walk(&path, base, out);
            } else {
                out.push(path.strip_prefix(base).unwrap().to_path_buf());
            }
        }
    }
    let mut out = Vec::new();
    walk(dir, dir, &mut out);
    out.sort();
    out
}

/// What an edit says for a settings file that gets one more key of its own.
fn with_key(text: Option<&str>, key: &str) -> Result<Option<String>, String> {
    let mut settings = parse_json(text)?;
    settings.insert(key.to_string(), json!(true));
    Ok(Some(pretty(settings)))
}

fn keys_of(text: &str) -> Vec<String> {
    parse_json(Some(text)).unwrap().keys().cloned().collect()
}

// ---- two writers ---------------------------------------------------------------------------------------------------

#[test]
fn a_second_writer_waits_for_the_first_and_neither_change_is_lost() {
    let dir = folder("two-writers");
    let path = dir.join("settings.json");
    std::fs::write(&path, "{\n  \"model\": \"opus\"\n}\n").unwrap();
    let (inside, entered) = std::sync::mpsc::channel();
    let first = {
        let path = path.clone();
        std::thread::spawn(move || {
            rewrite(&path, |text| {
                // It has the turn and has read the file, and is slow to say what the file should be.
                let _ = inside.send(());
                std::thread::sleep(Duration::from_millis(400));
                with_key(text, "first")
            })
        })
    };
    // The second asks when the first has the turn, and not after a number of milliseconds that a thread that is slow to start on a busy machine does not
    // keep: it is the order of their turns that the keys are in. A first that ends without ever being in its edit has dropped its end of the channel.
    entered.recv_timeout(crate::testkit::slack_for(Duration::from_secs(30))).expect("the first writer did not get as far as its edit");
    let second = rewrite(&path, |text| with_key(text, "second"));
    let first = first.join().unwrap();
    assert!(first.is_ok() && second.is_ok(), "{first:?} {second:?}");
    assert_eq!(keys_of(&read(&path)), ["model", "first", "second"], "the one that was slower erased the other's key");
}

#[test]
fn a_file_that_something_else_wrote_meanwhile_is_not_written_over() {
    let dir = folder("changed-meanwhile");
    let path = dir.join("settings.json");
    std::fs::write(&path, "{\n  \"model\": \"opus\"\n}\n").unwrap();
    let theirs = "{\n  \"model\": \"opus\",\n  \"theme\": \"dark\"\n}\n";
    // The agent saves its own settings while Cursio is working out what to put in them: it does not wait for anybody.
    let error = rewrite(&path, |text| {
        std::fs::write(&path, theirs).unwrap();
        with_key(text, "cursio")
    })
    .unwrap_err();
    assert!(error.contains("settings.json") && error.contains("changed"), "{error}");
    assert_eq!(read(&path), theirs, "what the agent wrote is still there");
    let names: Vec<String> = files_in(&dir).iter().map(|rel| rel.display().to_string()).collect();
    assert_eq!(names, ["settings.json"], "nothing is left beside it, not a staging file and not a copy");
    // Said again, it is what it was: the file is changed once it is read as it is now.
    rewrite(&path, |text| with_key(text, "cursio")).unwrap();
    assert_eq!(keys_of(&read(&path)), ["model", "theme", "cursio"]);
}

/// What one run of three writers came to, each changing one file `rounds` times while a reader reads it whole all the while.
struct ManyWriters {
    /// What the writers were told when a change was refused.
    refused: Vec<String>,
    /// How many keys the file has at the end.
    kept: usize,
    /// How long the longest change took, the wait for the turn included.
    longest: Duration,
}

fn many_writers(rounds: usize) -> ManyWriters {
    let dir = folder("many-writers");
    let path = dir.join("settings.json");
    std::fs::write(&path, "{}\n").unwrap();
    let stop = Arc::new(AtomicBool::new(false));
    let reader = {
        let (path, stop) = (path.clone(), Arc::clone(&stop));
        std::thread::spawn(move || {
            while !stop.load(Ordering::Relaxed) {
                // An agent that starts reads the file whole, whenever it starts.
                let text = std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("a reader found no file: {error}"));
                assert!(!text.trim().is_empty() && parse_json(Some(&text)).is_ok(), "a reader found: {text:?}");
            }
        })
    };
    let writers: Vec<_> = (0..3)
        .map(|who| {
            let path = path.clone();
            std::thread::spawn(move || {
                let (mut refused, mut longest) = (Vec::new(), Duration::ZERO);
                for round in 0..rounds {
                    let started = std::time::Instant::now();
                    if let Err(why) = rewrite(&path, |text| with_key(text, &format!("w{who}r{round}"))) {
                        refused.push(why);
                    }
                    longest = longest.max(started.elapsed());
                }
                (refused, longest)
            })
        })
        .collect();
    let mut run = ManyWriters { refused: Vec::new(), kept: 0, longest: Duration::ZERO };
    for writer in writers {
        let (refused, longest) = writer.join().unwrap();
        run.refused.extend(refused);
        run.longest = run.longest.max(longest);
    }
    stop.store(true, Ordering::Relaxed);
    reader.join().unwrap();
    run.kept = keys_of(&read(&path)).len();
    run
}

#[test]
fn writers_that_change_one_file_all_the_time_lose_nothing_and_no_reader_sees_it_half() {
    // A writer waits for the turn of the folder for `HOLD_WAIT` and then goes on without it (the answer to a holder that hung), and the turn is not
    // given in the order that it was asked for. On a disk that takes half a second to write a file (a Windows where a program looks at every file
    // that is opened) the last of 24 changes waits for the others for longer than that, and is refused or erases one of theirs. A run in which a change
    // took as long as the turn is waited for is no verdict on the writers: the next has half the rounds, down to one each. A refusal or a loss in a run
    // in which no change waited so long, or in the smallest run, is a fault.
    let mut rounds = 8;
    let mut run = many_writers(rounds);
    for next in [8, 4, 2, 1] {
        if (run.refused.is_empty() && run.kept == 3 * rounds) || run.longest < HOLD_WAIT {
            break;
        }
        rounds = next;
        run = many_writers(rounds);
    }
    assert!(run.refused.is_empty(), "{} changes were refused ({rounds} rounds each; the longest took {:?}): {:?}", run.refused.len(), run.longest, run.refused);
    assert_eq!(run.kept, 3 * rounds, "a change was erased by another's ({rounds} rounds each; the longest took {:?})", run.longest);
}

/// The turn of `dir`, asked for again until `limit` has gone by. `hold_within` gives up when its own wait is over and another still has the
/// turn, and at once when the folder cannot be opened (the table of open files that is full for a moment, with many tests at work): a test
/// that expects the turn, whatever else is running, is given both ways of being late, and a call that has the turn returns at the first ask.
pub(super) fn turn_within(dir: &Path, limit: Duration) -> Option<std::fs::File> {
    let limit = crate::testkit::slack_for(limit);
    let started = std::time::Instant::now();
    loop {
        if let Some(turn) = hold_within(dir, limit.saturating_sub(started.elapsed())) {
            return Some(turn);
        }
        if started.elapsed() >= limit {
            return None;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn a_writer_that_is_kept_waiting_for_too_long_goes_on_without_the_turn() {
    let dir = folder("turn");
    let first = hold_within(&dir, Duration::from_secs(1)).expect("the first one has the turn");
    // A call that is given 150 ms goes on after them and not after a long wait. A process that was not run for a while (held still, or
    // starved) makes one call take long and never short, and a call that waits for what it should not takes long every time: so when
    // the first call took the bound, the better of two is what the bound is for (the same below).
    let bound = crate::testkit::slack_for(Duration::from_secs(3));
    let mut waited = Duration::MAX;
    for _ in 0..2 {
        let started = std::time::Instant::now();
        assert!(hold_within(&dir, Duration::from_millis(150)).is_none(), "the second one had the turn too");
        waited = waited.min(started.elapsed());
        if waited < bound {
            break;
        }
    }
    assert!(waited >= Duration::from_millis(150) && waited < bound, "the better of two waits was {waited:?}");
    drop(first);
    // The turn is let go of by `drop`, but a `flock` belongs to the open file description and not to the descriptor: a child that another test's
    // thread forked while `first` was open has a copy of that description until it runs its program, and keeps the turn that long, and
    // macOS holds back the first run of a program that it has not seen for far more than 150 ms. So this call has patience, as the first one
    // has: its bound is a limit that a call that is given the turn never comes near, not a time that the turn is to take.
    assert!(turn_within(&dir, Duration::from_secs(10)).is_some(), "the turn was not given back");
    // A folder that is not there is nobody's turn, and nothing waits for it.
    // The bound tells it from a wait for the 5 s that the call was given: stretched by the slack, but never up to them.
    let bound = crate::testkit::slack_below(Duration::from_secs(1), Duration::from_secs(5));
    let mut took = Duration::MAX;
    for _ in 0..2 {
        let started = std::time::Instant::now();
        assert!(hold_within(&dir.join("nowhere"), Duration::from_secs(5)).is_none());
        took = took.min(started.elapsed());
        if took < bound {
            break;
        }
    }
    assert!(took < bound, "the better of two calls took {took:?}");
}

/// What one run of two windows came to, each turning on `rounds` plugins in the config, the two changes of a round asked for at the same moment.
struct TwoWindows {
    /// What the windows were told when a change was refused (or what a change panicked with).
    refused: Vec<String>,
    /// How long the longest change took, the wait for the turn included.
    longest: Duration,
    /// What was turned on and is not turned on at the end.
    lost: Vec<String>,
    /// Whether the person's comment is where it was.
    comment_kept: bool,
}

fn two_windows(rounds: usize) -> TwoWindows {
    let dir = folder("config-two");
    let path = dir.join("config.toml");
    std::fs::write(&path, CONFIG).unwrap();
    let mine = [["alpha", "bravo", "charlie"], ["delta", "echo", "foxtrot"]];
    // The two ask for each change together: a window that is ahead of the other would have the turn again and again while the other waits for all of
    // its changes and not for one. A change that panics is told, and the window goes on to the next round, which the other waits for.
    let together = Arc::new(std::sync::Barrier::new(2));
    let writers: Vec<_> = mine
        .into_iter()
        .map(|ids| {
            let (path, together) = (path.clone(), Arc::clone(&together));
            std::thread::spawn(move || {
                let (mut refused, mut longest) = (Vec::new(), Duration::ZERO);
                for id in &ids[..rounds] {
                    together.wait();
                    let started = std::time::Instant::now();
                    let change = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| crate::config_edit::set_plugin_enabled_in(&path, id, true)));
                    match change {
                        Ok(Ok(_)) => {}
                        Ok(Err(why)) => refused.push(why),
                        Err(_) => refused.push(format!("the change of {id} panicked")),
                    }
                    longest = longest.max(started.elapsed());
                }
                (refused, longest)
            })
        })
        .collect();
    let mut run = TwoWindows { refused: Vec::new(), longest: Duration::ZERO, lost: Vec::new(), comment_kept: false };
    for writer in writers {
        let (refused, longest) = writer.join().unwrap();
        run.refused.extend(refused);
        run.longest = run.longest.max(longest);
    }
    let text = read(&path);
    let table: toml::Table = toml::from_str(&text).unwrap();
    let enabled: Vec<&str> = table["plugins"]["enabled"].as_array().unwrap().iter().filter_map(|id| id.as_str()).collect();
    let wanted = ["a", "b"].into_iter().chain(mine.iter().flat_map(|ids| ids[..rounds].iter().copied()));
    run.lost = wanted.filter(|id| !enabled.contains(id)).map(str::to_string).collect();
    run.comment_kept = text.contains("# mine");
    run
}

#[test]
fn two_windows_that_change_the_config_at_once_both_keep_what_they_changed() {
    // A writer waits for the turn of the folder for `HOLD_WAIT` and then goes on without it (the answer to a holder that hung), and a change that
    // is said to have been changed by something else is what it comes to. On a disk where a change takes a second and a half (a Windows where a program
    // looks at every file that is written, with many tests writing) the second of two windows waits for the first for as long as the changes that
    // come before its own. A run in which a change took as long as the turn is waited for is no verdict on the writers: the next asks for fewer changes
    // of each window, down to one. A refusal or a loss in a run in which no change took so long, or in the smallest run, is a fault.
    let mut rounds = 3;
    let mut run = two_windows(rounds);
    for next in [2, 1] {
        if (run.refused.is_empty() && run.lost.is_empty() && run.comment_kept) || run.longest < HOLD_WAIT {
            break;
        }
        rounds = next;
        run = two_windows(rounds);
    }
    assert!(run.refused.is_empty(), "{} changes were refused ({rounds} rounds each; the longest took {:?}): {:?}", run.refused.len(), run.longest, run.refused);
    assert!(run.lost.is_empty(), "{:?} were turned on and are not ({rounds} rounds each; the longest took {:?})", run.lost, run.longest);
    assert!(run.comment_kept, "the person's comment is not where it was ({rounds} rounds each)");
}

// ---- a link ----------------------------------------------------------------------------------------------------------

#[cfg(unix)]
#[test]
fn a_link_that_points_nowhere_is_not_replaced_by_a_file() {
    let dir = folder("dangling");
    let link = dir.join("settings.json");
    let target = dir.join("dotfiles/settings.json");
    crate::os_fs::symlink(&target, &link).unwrap();
    let error = rewrite(&link, |text| with_key(text, "cursio")).unwrap_err();
    assert!(error.contains("settings.json") && error.contains("link"), "{error}");
    assert!(std::fs::symlink_metadata(&link).unwrap().file_type().is_symlink(), "the link is still a link");
    assert!(!target.exists() && !dir.join("dotfiles").exists(), "and nothing was made where it points");
}

// ---- a file cut half way ---------------------------------------------------------------------------------------------------

/// Whether `text` is a whole file of its kind, for the kinds of file that hooks are kept in; `None` for what is not one.
fn is_whole(rel: &Path, text: &str) -> Option<bool> {
    match rel.extension().and_then(|extension| extension.to_str()) {
        Some("json") => Some(parse_json(Some(text)).is_ok()),
        Some("toml") => Some(toml::from_str::<toml::Table>(text).is_ok()),
        Some("yml") => Some(crate::plugins::dsh::has(Some(text)).is_ok()),
        _ => None,
    }
}

#[test]
fn a_file_that_was_cut_half_way_is_never_written_over_by_the_hooks_of_any_agent() {
    for agent in ALL_AGENTS {
        let dir = folder(&format!("cut-{agent}"));
        let (_, problem) = change_in_folder("install", agent, &dir);
        assert_eq!(problem, None, "{agent}");
        let mut tried = 0;
        for rel in files_in(&dir) {
            let path = dir.join(&rel);
            let whole = read(&path);
            if is_whole(&rel, &whole).is_none() {
                continue;
            }
            // b2718: every cut is a write of the file and an install and an uninstall that look at it, which a virus scanner on Windows makes a minute of for the files of all the agents: there a cut in seven is
            // tried, and every one within sixteen bytes of either end (a file cut inside its first words, or all but its last); everywhere else every cut is.
            let every = |cut: usize| if cfg!(windows) { cut < 16 || whole.len() - cut <= 16 || cut.is_multiple_of(7) } else { true };
            for cut in (0..whole.len()).filter(|cut| whole.is_char_boundary(*cut) && every(*cut)) {
                let torn = &whole[..cut];
                // A cut that leaves a file that can be understood (nothing at all, or all there is) is a file like any other.
                if is_whole(&rel, torn) != Some(false) {
                    continue;
                }
                std::fs::write(&path, torn).unwrap();
                for verb in ["install", "uninstall"] {
                    let told = change_in_folder(verb, agent, &dir);
                    assert_eq!(read(&path), torn, "{agent} {verb}: {} cut at {cut} was written over ({told:?})", rel.display());
                }
                tried += 1;
            }
            std::fs::write(&path, whole).unwrap();
        }
        assert!(tried > 0, "{agent}: no cut was tried");
    }
}

// ---- a file of another shape -------------------------------------------------------------------------------------------------

#[test]
fn settings_of_another_shape_are_left_alone_by_the_hooks_of_every_agent() {
    let shapes = [
        // A mark of UTF-8 in front of the text is read past on Windows (`os_fs::read_text`), where a settings file that PowerShell saved
        // has one, so `{}` with a mark is `{}` there (`windows_text_tests`); anywhere else the file is not JSON and is left alone.
        #[cfg(not(windows))]
        "\u{feff}{}",
        "[]",
        "null",
        "42",
        "\"text\"",
        "{\"hooks\": []}",
        "{\"hooks\": \"x\"}",
        // JSON with comments and with a comma left at the end, as some agents' settings may be written by hand.
        "// mine\n{}",
        "{\n  // mine\n  \"model\": \"opus\"\n}",
        "{\"model\": \"opus\",}",
    ];
    for agent in ["claude", "codex", "gemini", "cursor", "grok"] {
        let dir = folder(&format!("shape-{agent}"));
        let (_, problem) = change_in_folder("install", agent, &dir);
        assert_eq!(problem, None, "{agent}");
        for rel in files_in(&dir).into_iter().filter(|rel| rel.extension().is_some_and(|extension| extension == "json")) {
            let path = dir.join(&rel);
            for shape in shapes {
                std::fs::write(&path, shape).unwrap();
                for verb in ["install", "uninstall"] {
                    let told = change_in_folder(verb, agent, &dir);
                    assert_eq!(read(&path), shape, "{agent} {verb}: {} of the shape {shape:?} was written over ({told:?})", rel.display());
                    if verb == "install" {
                        assert!(told.1.is_some(), "{agent}: {shape:?} was taken for settings and nothing was said");
                    }
                }
            }
        }
    }
}

#[test]
fn what_is_in_an_agents_settings_that_cursio_does_not_know_is_kept_in_value_and_in_place() {
    let own = r#"{"zeta": {"deep": [1, 2.5, {"k": null}], "text": "caf\u00e9 \"q\""}, "alpha": true, "theme": "dark"}"#;
    let before: Value = serde_json::from_str(own).unwrap();
    for (agent, file) in [("claude", "settings.json"), ("codex", "hooks.json"), ("gemini", "settings.json"), ("cursor", "hooks.json")] {
        let dir = folder(&format!("own-{agent}"));
        std::fs::write(dir.join(file), own).unwrap();
        let (_, problem) = change_in_folder("install", agent, &dir);
        assert_eq!(problem, None, "{agent}");
        let between: Value = serde_json::from_str(&read(&dir.join(file))).unwrap();
        for key in ["zeta", "alpha", "theme"] {
            assert_eq!(between[key], before[key], "{agent}: {key}");
        }
        assert_eq!(keys_of(&read(&dir.join(file)))[..3], ["zeta", "alpha", "theme"], "{agent}: the owner's keys stay first, in their order");
        let (_, problem) = change_in_folder("uninstall", agent, &dir);
        assert_eq!(problem, None, "{agent}");
        let after: Value = serde_json::from_str(&read(&dir.join(file))).unwrap();
        for key in ["zeta", "alpha", "theme"] {
            assert_eq!(after[key], before[key], "{agent}: {key} after it is taken out");
        }
    }
}

#[test]
fn the_comments_and_the_rest_of_codexs_config_stay_when_it_is_told_to_trust_the_hooks() {
    let own = "# my note\nmodel = \"o3\" # the cheap one\n\n[profiles.fast]\neffort = \"low\"\n";
    let dir = folder("codex-toml");
    let config = dir.join("config.toml");
    std::fs::write(&config, own).unwrap();
    let (_, problem) = change_in_folder("install", "codex", &dir);
    assert_eq!(problem, None);
    let between = read(&config);
    assert!(between.starts_with(own) && between.contains("trusted_hash"), "{between}");
    let (_, problem) = change_in_folder("uninstall", "codex", &dir);
    assert_eq!(problem, None);
    assert_eq!(read(&config), own, "taking the hooks out leaves the config as it was, comments and all");
    // The same file with the line ends of Windows: every value stays (the line ends are Cursio's to choose, and are said in the report).
    let crlf = own.replace('\n', "\r\n");
    std::fs::write(&config, &crlf).unwrap();
    let (_, problem) = change_in_folder("install", "codex", &dir);
    assert_eq!(problem, None);
    let table: toml::Table = toml::from_str(&read(&config)).unwrap();
    assert_eq!(table["model"].as_str(), Some("o3"));
    assert_eq!(table["profiles"]["fast"]["effort"].as_str(), Some("low"));
    assert!(read(&config).contains("# my note") && read(&config).contains("# the cheap one"));
}

// ---- Cursio's own config ----------------------------------------------------------------------------------------------------

const CONFIG: &str = "# Cursio settings.\n# theme = \"auto\"\n\ntheme = \"dark\" # mine\n\n[plugins]\nenabled = [\"a\", \"b\"]\n";

#[test]
fn a_config_that_was_cut_half_way_is_not_written_over_and_one_that_was_not_keeps_its_comments() {
    let dir = folder("config-cut");
    let path = dir.join("config.toml");
    let mut tried = 0;
    for cut in (0..CONFIG.len()).filter(|cut| CONFIG.is_char_boundary(*cut)) {
        let torn = &CONFIG[..cut];
        if toml::from_str::<toml::Table>(torn).is_ok() {
            continue;
        }
        std::fs::write(&path, torn).unwrap();
        let error = crate::config_edit::set_plugin_enabled_in(&path, "c", true).unwrap_err();
        assert!(error.contains("config.toml"), "{error}");
        assert_eq!(read(&path), torn, "cut at {cut}");
        tried += 1;
    }
    assert!(tried > 10, "{tried}");
    // The whole one: what is asked is written, and the comments (the person's, and the template's) are where they were.
    std::fs::write(&path, CONFIG).unwrap();
    crate::config_edit::set_plugin_enabled_in(&path, "c", true).unwrap();
    let after = read(&path);
    assert!(after.contains("# Cursio settings.") && after.contains("# mine") && after.contains("\"c\""), "{after}");
}

#[test]
fn a_config_that_is_a_byte_order_mark_or_a_line_ending_away_from_plain_is_kept_whole() {
    let dir = folder("config-odd");
    let path = dir.join("config.toml");
    for text in [format!("\u{feff}{CONFIG}"), CONFIG.replace('\n', "\r\n")] {
        std::fs::write(&path, &text).unwrap();
        match crate::config_edit::set_plugin_enabled_in(&path, "c", true) {
            // Refused: it is as it was.
            Err(_) => assert_eq!(read(&path), text),
            // Done: what it said before is there, and what was asked.
            Ok(_) => {
                let after = read(&path);
                assert!(after.contains("# mine") && after.contains("\"c\""), "{after:?}");
                let table: toml::Table = toml::from_str(after.trim_start_matches('\u{feff}')).unwrap();
                assert_eq!(table["theme"].as_str(), Some("dark"));
            }
        }
    }
}
