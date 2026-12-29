//! What `omp_jobs` reads of omp's `/jobs` reply and of its list of commands. The replies are stand-ins in the shape that omp's own words give (`[id] bash (running) - 2s`, the command under it); the list of
//! commands is read from the saved copy of omp 18.13.3's wire, which lists `jobs` with its `full` and `kill`. No agent runs.

use super::*;
use serde_json::json;

fn job(id: &str, command: &str) -> Job {
    Job { id: id.to_string(), command: command.to_string() }
}

#[test]
fn a_reply_lists_each_running_command_with_the_line_under_it() {
    let reply = "Background jobs\n[bash_1] bash (running) - 2s\n  sleep 100\n[bash_2] bash (running) - 14s\n  npm run dev -- --port 3000\n";
    assert_eq!(read_jobs(reply), [job("bash_1", "sleep 100"), job("bash_2", "npm run dev -- --port 3000")]);
}

#[test]
fn a_line_that_does_not_have_the_shape_makes_no_row() {
    let reply = "No background jobs\n\n[bash_1 bash (running)\n[bash_2] bash running\n[bash_3] (running)\nbash_4 bash (running)\n[bash_5] bash (running) 3s\n";
    assert!(read_jobs(reply).is_empty(), "{:?}", read_jobs(reply));
    assert!(read_jobs("").is_empty());
}

#[test]
fn only_a_command_of_bash_that_runs_has_a_row() {
    let reply = "[t1] task (running) - 1s\n  explore the tree\n[b1] bash (completed) - 9s\n  ls\n[b2] bash (failed) - 1s\n  false\n[b3] bash (cancelled)\n[b4] bash (running)\n  make\n[b5] BASH (Running) - 4s\n  cargo test\n";
    assert_eq!(read_jobs(reply), [job("b4", "make"), job("b5", "cargo test")]);
}

#[test]
fn the_line_under_a_job_is_its_command_unless_it_is_another_jobs_line() {
    let reply = "[a] bash (running) - 1s\n[b] bash (running) - 2s\n  tail -f log\n[c] bash (running) - 3s\n\nfooter";
    assert_eq!(read_jobs(reply), [job("a", ""), job("b", "tail -f log"), job("c", "")]);
}

#[test]
fn the_colours_and_bullets_that_omp_draws_are_no_part_of_a_line() {
    let reply = "\u{1b}[1mJobs\u{1b}[0m\n  \u{2022} \u{1b}[32m[bash_1]\u{1b}[0m bash (running) \u{2014} 2s\n    \u{1b}[2msleep 100\u{1b}[0m\n- [bash_2] bash (running) - 5s\n    make\n";
    assert_eq!(read_jobs(reply), [job("bash_1", "sleep 100"), job("bash_2", "make")]);
}

#[test]
fn an_id_that_is_not_made_of_the_letters_of_an_id_is_no_row_and_no_prompt() {
    let too_long = "x".repeat(MOST_ID + 1);
    for id in ["a b", "a;b", "$(x)", "a/b", "a\"b", "all", "ALL", "", too_long.as_str(), "\u{e9}t\u{e9}"] {
        assert!(!is_safe_id(id), "{id:?}");
        assert_eq!(kill_prompt(id), None, "{id:?}");
        let reply = format!("[{id}] bash (running)\n  sleep 1\n");
        assert!(read_jobs(&reply).is_empty(), "{id:?}");
    }
    let longest = "x".repeat(MOST_ID);
    for id in ["bash_1", "job-3", "a.b:c", "7", longest.as_str()] {
        assert!(is_safe_id(id), "{id:?}");
        assert_eq!(kill_prompt(id), Some(format!("/jobs kill {id}")));
    }
}

#[test]
fn a_job_listed_twice_is_one_row_and_a_list_is_kept_to_its_bound() {
    assert_eq!(read_jobs("[a] bash (running)\n  one\n[a] bash (running)\n  two\n"), [job("a", "one")]);
    let many: String = (0..MOST_JOBS + 10).map(|n| format!("[j{n}] bash (running)\n  run {n}\n")).collect();
    let read = read_jobs(&many);
    assert_eq!(read.len(), MOST_JOBS);
    assert_eq!(read[0], job("j0", "run 0"));
}

#[test]
fn a_long_command_is_cut_at_a_whole_letter() {
    let reply = format!("[a] bash (running)\n  {}\n", "\u{e9}".repeat(MOST_COMMAND + 50));
    assert_eq!(read_jobs(&reply)[0].command.chars().count(), MOST_COMMAND);
    // A letter with two accents is three chars and one cluster: the cut stops at the last whole one that fits, and never between a letter and its accents.
    let accented = "a\u{301}\u{302}";
    let reply = format!("[a] bash (running)\n  {}\n", accented.repeat(MOST_COMMAND));
    let cut = &read_jobs(&reply)[0].command;
    assert_eq!(cut.chars().count(), 198, "{cut:?}");
    assert!(cut.ends_with('\u{302}'));
}

/// The commands that the saved wire of omp 18.13.3 lists in its answer to `get_available_commands`.
fn recorded_commands() -> Vec<Value> {
    let wire = crate::testkit::tree::read("core/src/acp/tests/wires/omp-18.13.3-rpc-pong.jsonl");
    for line in wire.lines() {
        let Ok(entry) = serde_json::from_str::<Value>(line) else { continue };
        let Some(frame) = entry.get("line").and_then(Value::as_str).and_then(|text| serde_json::from_str::<Value>(text).ok()) else { continue };
        if frame["command"] == "get_available_commands" {
            return frame["data"]["commands"].as_array().cloned().expect("a list of commands");
        }
    }
    panic!("the saved wire has no answer to get_available_commands");
}

#[test]
fn the_saved_wire_of_omp_lists_jobs_with_its_kill() {
    assert_eq!(offer_of(&recorded_commands()), Offer { jobs: true, kill: true });
}

#[test]
fn the_offer_is_the_command_of_omps_own_and_the_subcommand_it_lists() {
    let jobs = |extra: Value| {
        let mut command = json!({"name": "jobs", "description": "Show background jobs", "source": "builtin"});
        for (key, value) in extra.as_object().cloned().unwrap_or_default() {
            command[key] = value;
        }
        command
    };
    let full = json!([{"name": "full"}]);
    let both = json!([{"name": "full"}, {"name": "kill", "usage": "<id>|all"}]);
    assert_eq!(offer_of(&[jobs(json!({"subcommands": both.clone()}))]), Offer { jobs: true, kill: true });
    assert_eq!(offer_of(&[jobs(json!({"subcommands": full}))]), Offer { jobs: true, kill: false });
    assert_eq!(offer_of(&[jobs(json!({}))]), Offer { jobs: true, kill: false });
    assert_eq!(offer_of(&[jobs(json!({"name": "/jobs", "subcommands": both.clone()}))]), Offer { jobs: true, kill: true }, "a name that has its slash is the same command");
    assert_eq!(offer_of(&[jobs(json!({"source": "extension", "subcommands": both.clone()}))]), Offer::default(), "an extension's command of that name is not omp's");
    assert_eq!(offer_of(&[jobs(json!({"source": "", "subcommands": both.clone()}))]), Offer { jobs: true, kill: true }, "a source that is empty says nothing");
    assert_eq!(offer_of(&[json!({"name": "usage", "subcommands": both})]), Offer::default());
    assert_eq!(offer_of(&[]), Offer::default());
    assert_eq!(offer_of(&[json!("jobs"), json!(7), json!(null)]), Offer::default());
}
