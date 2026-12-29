//! The corpus traces of omp and pi, held against the rules of the recordings' table (`super`).
//!
//! omp and pi have no recording in `captures/`: what is kept of them is the corpus of `src/vendors/traces/` (README, groups 2 and 3), which is replayed there for its events (`trace_tests`, `trace_cells_tests`).
//! Here the same traces are held against the rules of the recordings' table, so that a call of theirs is a row, ends once, and is the same row in a session that is loaded again. A trace has the agent's lines and, where a person was
//! at the window, the person's moves (`{"person": ...}`) and the silences (`{"pause": ...}`); a trace with no move of the person's was recorded with the first message given at the start, which is said here as
//! the one message of the replay.

use super::*;

/// The corpus traces that are run here: the card that reads each, and the same table of what the wire cannot say of itself (`Case`).
const TRACE_CASES: &[Case] = &[
    Case { name: "omp/omp_subagent", vendor: VendorId::Omp, no_row: &[], at_work: &[], known: &[] },
    Case { name: "pi/pi_todo", vendor: VendorId::Pi, no_row: &[], at_work: &[
        ("pi-s1", "a sub-agent that the trace shows at work (`in_progress`) and never ends: the trace stops with the turn, and a window that is shown a call of a turn that has a footer shows it as stopped (`Tree::state`)"),
    ], known: &[] },
];

/// The corpus traces of omp and pi that hold no call at all (the five commands of Pi's own that a person types): nothing in them is a row, so they have no case.
const TRACES_WITHOUT_CALLS: &[&str] = &["pi/pi_first"];

/// The folder of the corpus.
fn traces_folder() -> PathBuf {
    crate::testkit::tree::root().join("core/src/vendors/traces")
}

/// The message that a trace with none of the person's own is replayed with.
const TRACE_MESSAGE: &str = "Run what was recorded.";

/// The moves of a corpus trace: the agent's lines as they stand, the window's requests numbered as the README says (`initialize` is 1, `session/new` is 2, then one `session/prompt` for each message of the person),
/// the person's moves, and the silences.
pub(super) fn steps_of_trace(name: &str) -> Vec<Step> {
    let path = traces_folder().join(format!("{name}.jsonl"));
    let text = std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("{name}: {} is not read: {error}", path.display()));
    let mut steps = Vec::new();
    // A trace that has no message of the person's was recorded with the first one given at the start: it is said as soon as the session is there.
    let says_itself = !text.contains("\"person\"");
    // The agent's last request for a leave, with the ids of what it offered: an `answer` of the person is the offer of that number.
    let mut offered: Option<(Value, Vec<String>)> = None;
    for (number, line) in text.lines().enumerate().filter(|(_, line)| !line.trim().is_empty()) {
        let record: Value = serde_json::from_str(line).unwrap_or_else(|error| panic!("{name} line {}: {error}", number + 1));
        if let Some(secs) = record["pause"].as_f64() {
            steps.push(Step::Wait(secs));
        } else if record.get("cut").is_some() {
            // Pieces of a stream of thoughts that the recording leaves out: nothing to replay.
        } else if let Some(move_) = record["person"].as_str() {
            match move_ {
                "say" => steps.push(Step::Say(record["text"].as_str().unwrap_or_default().to_string())),
                "stop" => steps.push(Step::Stop),
                "answer" => {
                    let choice = usize::try_from(record["choice"].as_u64().unwrap_or_default()).unwrap_or_default();
                    let Some((request, ids)) = offered.clone() else { panic!("{name} line {}: an answer with no request of the agent's before it", number + 1) };
                    let Some(option) = ids.get(choice) else { panic!("{name} line {}: the request offered no choice {choice}", number + 1) };
                    steps.push(Step::Answer { request, option: option.clone() });
                }
                other => panic!("{name} line {}: a move of the person that nothing knows: {other}", number + 1),
            }
        } else if record["method"].is_string() {
            if record["method"] == "session/request_permission" {
                let ids = record["params"]["options"].as_array().into_iter().flatten().filter_map(|offer| offer["optionId"].as_str().map(str::to_string)).collect();
                offered = Some((record["id"].clone(), ids));
            }
            steps.push(Step::Agent(record));
        } else if let Some(id) = record["id"].as_u64() {
            let (method, nth) = match id {
                1 => ("initialize", 0),
                2 => ("session/new", 0),
                later => ("session/prompt", usize::try_from(later.saturating_sub(3)).unwrap_or_default()),
            };
            let began = method == "session/new";
            steps.push(Step::Reply { method: method.to_string(), nth, body: record });
            if began && says_itself {
                steps.push(Step::Say(TRACE_MESSAGE.to_string()));
            }
        }
    }
    steps
}

#[test]
fn every_call_of_the_corpus_traces_of_omp_and_pi_is_a_row_that_says_what_the_agent_said_of_it() {
    let (wrong, mended) = rows_problems_of(TRACE_CASES, |case| steps_of_trace(case.name));
    for line in &mended {
        println!("{line}");
    }
    assert!(wrong.is_empty(), "{} things are wrong with the rows that the corpus traces make:\n{}", wrong.len(), wrong.join("\n"));
}

#[test]
fn a_session_of_omp_or_pi_that_is_loaded_again_shows_the_rows_it_showed_live() {
    let wrong = history_problems_of(TRACE_CASES, |case| steps_of_trace(case.name));
    assert!(wrong.is_empty(), "{} rows of the corpus traces are not the same live and in history:\n{}", wrong.len(), wrong.join("\n"));
}

#[test]
fn every_wire_trace_of_omp_and_pi_in_the_corpus_has_a_case_or_holds_no_call_and_every_case_its_file() {
    let mut without_case = Vec::new();
    for folder in ["omp", "pi"] {
        for entry in std::fs::read_dir(traces_folder().join(folder)).expect("the folder of the corpus").flatten() {
            let file = entry.file_name().to_string_lossy().to_string();
            // `session.jsonl` is the agent's own file on disk (README, group 1), read by another table.
            let Some(stem) = file.strip_suffix(".jsonl").filter(|stem| *stem != "session") else { continue };
            let name = format!("{folder}/{stem}");
            if TRACE_CASES.iter().any(|case| case.name == name) {
                continue;
            }
            let text = std::fs::read_to_string(entry.path()).unwrap_or_default();
            if !TRACES_WITHOUT_CALLS.contains(&name.as_str()) || text.contains("toolCallId") {
                without_case.push(name);
            }
        }
    }
    without_case.sort();
    assert!(without_case.is_empty(), "a wire trace of omp or pi that holds a call and has no case is never run here: {}", without_case.join(", "));
    let nothing: Vec<&str> = TRACE_CASES.iter().map(|case| case.name).filter(|name| !traces_folder().join(format!("{name}.jsonl")).exists()).collect();
    assert!(nothing.is_empty(), "a case with no file in the corpus reads nothing: {}", nothing.join(", "));
}
