//! How five agents say that a command went to the background (`VendorAcpQuirks::background_command`): Droid, Hermes Agent, Grok, Gemini CLI and Devin. A command that an agent put in the background goes on
//! after its call ended, after the turn ended and after a Stop (the real wires of 2026-12-06: each of the five still had the process 45 seconds after `session/cancel`), and nothing in the Thread's rows says so once
//! the call is over. Each reader here takes the words that its own agent was seen to use for it, in the call as the engine holds it after a telling, and says the command and the name the agent gave it where it gave one.
//!
//! What each agent says (recorded with the real agent, `python3 -c "import time; time.sleep(91)"` asked to be run in the background):
//! - Droid: the call ends `completed` with a result that begins `Background process started (PID: 56165)` and has a line `Command: ...`.
//! - Hermes Agent: the result is `terminal result`, then the bullet `- **output:** Background process started` and the bullets `- **session_id:** proc_...` and `- **pid:** ...`; the title is `terminal: COMMAND`.
//! - Grok: the call ends `completed` with a `rawOutput` of the type `BackgroundTaskStarted` and the id of the task (`task_id`); its title is `[bg] COMMAND (first eight letters of the id)`.
//! - Gemini CLI: the call ends `completed` with the result `Command moved to background (PID: 79292). Output hidden. Press Ctrl+B to view.` and a title that is the command.
//! - Devin: a telling of the call that is still `in_progress` says it in its `_meta`: `cognition.ai/background` is true, with `cognition.ai/backgroundShellId` and `cognition.ai/backgroundCommand`.
//!
//! None of the five says when the command ends in the call. Grok says it by its own notice (`_x.ai/task_completed`, read in `grok.rs`); for the others the Thread keeps the command until a look at the processes
//! lists its program, until the end that follows a Stop ends it, or until the agent's program ends, as the agents' own words say a command lives (Droid: `The command is stopped when this droid process exits`).
//!
//! A reader asks for the whole wording, never for a word of it: a result that only prints some of these words (`echo` of them) has no process number or no bullet, and is no command that went to the background.

use super::StoppedCall;
use serde_json::Value;

/// A command that an agent's own words say went to the background.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BackgroundCommand {
    /// What the agent calls the command where it names one (Grok's task id, Devin's shell id, Hermes Agent's process id): what a later word of the agent about it says. `None` where it names none, and the id of the
    /// call stands for it.
    pub task: Option<String>,
    /// The command line, as the agent said it.
    pub command: String,
    /// The number of the process that the agent says the command runs in, where it says one (Droid: `Background process started (PID: 56165)`; Gemini CLI: `Command moved to background (PID: 79292)`). A look at the processes under the agent that has no such
    /// process is the end of the command, which no frame of the agent says (`engine::background`). `None` where the agent names no process, or one that cannot be a command's (0 and 1).
    pub pid: Option<i32>,
}

/// The words after `label` on the first line of `words` that begins with it (the line's own left edge is not counted), with no space round them. `None` where no line does or nothing follows.
fn after<'a>(words: &'a str, label: &str) -> Option<&'a str> {
    words.lines().find_map(|line| line.trim_start().strip_prefix(label)).map(str::trim).filter(|rest| !rest.is_empty())
}

/// Whether `words` begin with `opening` and then say a process number in brackets: `(PID: 56165)`, as Droid and Gemini CLI say where the command went.
fn opens_with_a_process(words: &str, opening: &str) -> bool {
    words
        .trim_start()
        .strip_prefix(opening)
        .and_then(|rest| rest.trim_start().strip_prefix("(PID:"))
        .is_some_and(|rest| rest.trim_start().chars().next().is_some_and(|first| first.is_ascii_digit()))
}

/// The process number that follows `opening` in brackets: `56165` of `Background process started (PID: 56165)`. None where the number is missing, too large for a process or one that no command has (0 and 1).
fn process_of(words: &str, opening: &str) -> Option<i32> {
    let rest = words.trim_start().strip_prefix(opening)?.trim_start().strip_prefix("(PID:")?.trim_start();
    let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
    digits.parse::<i32>().ok().filter(|pid| *pid > 1)
}

/// The command that the call's input says (`command`, or `cmd`), where it says one.
fn input_command<'a>(call: &StoppedCall<'a>) -> Option<&'a str> {
    call.input.and_then(|input| input.get("command").or_else(|| input.get("cmd"))).and_then(Value::as_str).map(str::trim).filter(|said| !said.is_empty())
}

/// The command that the call's title says, with the words `before` it that an agent puts in front of the command taken off.
fn title_command<'a>(call: &StoppedCall<'a>, before: &str) -> Option<&'a str> {
    let title = call.title.trim();
    Some(title.strip_prefix(before).unwrap_or(title).trim()).filter(|said| !said.is_empty())
}

/// The command that the call was given: what its input says, and where it says none the title (`title_command`).
fn given(call: &StoppedCall<'_>, before: &str) -> Option<String> {
    input_command(call).or_else(|| title_command(call, before)).map(str::to_string)
}

/// A name that an agent gave: kept when it is a word and not nothing.
fn name_of(value: Option<&Value>) -> Option<String> {
    value.and_then(Value::as_str).map(str::trim).filter(|name| !name.is_empty()).map(str::to_string)
}

/// Droid: `Background process started (PID: N)`, then `Command: ...` on a line of its own.
pub fn droid(call: &StoppedCall<'_>, _update: &Value) -> Option<BackgroundCommand> {
    let said = call.results.iter().find(|words| opens_with_a_process(words, "Background process started"))?;
    let command = after(said, "Command:").map(str::to_string).or_else(|| given(call, ""))?;
    Some(BackgroundCommand { task: None, command, pid: process_of(said, "Background process started") })
}

/// Hermes Agent: the bullet `- **output:** Background process started`, and the id of the process in the bullet `- **session_id:**`.
pub fn hermes(call: &StoppedCall<'_>, _update: &Value) -> Option<BackgroundCommand> {
    let said = call.results.iter().find(|words| after(words, "- **output:**") == Some("Background process started"))?;
    Some(BackgroundCommand { task: after(said, "- **session_id:**").map(str::to_string), command: given(call, "terminal:")?, pid: None })
}

/// Gemini CLI: `Command moved to background (PID: N)`; its title is the command. The number is the process that the command runs in, as Droid's is, and a look at the processes that no
/// longer has it is the command's end (`engine::background`), which no frame of Gemini CLI says.
pub fn gemini(call: &StoppedCall<'_>, _update: &Value) -> Option<BackgroundCommand> {
    let said = call.results.iter().find(|words| opens_with_a_process(words, "Command moved to background"))?;
    Some(BackgroundCommand { task: None, command: given(call, "")?, pid: process_of(said, "Command moved to background") })
}

/// Grok: the telling that carries a `rawOutput` of the type `BackgroundTaskStarted` and the task's id. The id is what its notices name the task by, so a telling with none is not read.
pub fn grok(call: &StoppedCall<'_>, update: &Value) -> Option<BackgroundCommand> {
    let output = update.get("rawOutput")?;
    if output.get("type").and_then(Value::as_str) != Some("BackgroundTaskStarted") {
        return None;
    }
    let task = name_of(output.get("task_id"))?;
    let command = input_command(call).map(str::to_string).or_else(|| title_command(call, "[bg]").map(|title| without_task_mark(title).to_string()))?;
    Some(BackgroundCommand { task: Some(task), command, pid: None })
}

/// A title of Grok's for a command in the background has the first eight letters of the task's id in brackets at its end (`(65910d0c)`): not part of the command.
fn without_task_mark(title: &str) -> &str {
    match title.rsplit_once(" (") {
        Some((command, mark)) if mark.strip_suffix(')').is_some_and(|id| id.len() == 8 && id.chars().all(|ch| ch.is_ascii_hexdigit())) => command.trim_end(),
        _ => title,
    }
}

/// Devin: the telling that says `cognition.ai/background` in its `_meta`, with the shell's id and the command where it says them.
pub fn devin(call: &StoppedCall<'_>, update: &Value) -> Option<BackgroundCommand> {
    let meta = update.get("_meta")?;
    if meta.get("cognition.ai/background").and_then(Value::as_bool) != Some(true) {
        return None;
    }
    let command = name_of(meta.get("cognition.ai/backgroundCommand")).or_else(|| given(call, ""))?;
    Some(BackgroundCommand { task: name_of(meta.get("cognition.ai/backgroundShellId")), command, pid: None })
}

/// The id of a task in a notice of Grok's about it (`_x.ai/task_backgrounded`, `_x.ai/task_completed`): the one in the snapshot of the task where there is one, else the task's, else the call's, in the order
/// that the programs which already read these notices take them in.
pub fn grok_task_of(update: &Value) -> Option<String> {
    name_of(update.pointer("/task_snapshot/task_id")).or_else(|| name_of(update.get("task_id"))).or_else(|| name_of(update.get("tool_call_id")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const SLEEP: &str = "python3 -c \"import time; time.sleep(91)\"";

    fn call<'a>(title: &'a str, input: Option<&'a Value>, results: Vec<&'a str>) -> StoppedCall<'a> {
        StoppedCall { title, input, results }
    }

    #[test]
    fn droid_says_the_command_on_the_line_after_the_process() {
        let said = format!("Background process started (PID: 56165)\nCommand: {SLEEP}\nOutput: /tmp/droid-bg-1.out\nStatus: Running in background\n\nNote: The command is stopped when this droid process exits.");
        let found = droid(&call(SLEEP, None, vec![&said]), &json!({})).expect("the recorded words are the ones of a command in the background");
        // Mended to the new fact: the process number of the words is kept too, for the end that no frame says.
        assert_eq!(found, BackgroundCommand { task: None, command: SLEEP.to_string(), pid: Some(56165) });
        // The command is read from the call where the result leaves its line out.
        let bare = droid(&call(SLEEP, None, vec!["Background process started (PID: 7)"]), &json!({})).unwrap();
        assert_eq!(bare.command, SLEEP);
        assert_eq!(bare.pid, Some(7));
        // A number that no command has (0 and 1) or that is no process number is no process to look for: the command is still one.
        for words in ["Background process started (PID: 1)", "Background process started (PID: 0)", "Background process started (PID: 99999999999)"] {
            assert_eq!(droid(&call(SLEEP, None, vec![words]), &json!({})).map(|found| found.pid), Some(None), "{words}");
        }
    }

    #[test]
    fn a_result_that_only_prints_the_words_of_a_command_in_the_background_is_not_one() {
        // `echo` of the words, the words with no process, a process with no number: none is the wording of the agent.
        for words in ["Background process started", "Background process started (PID: soon)", "see: Background process started (PID: 5)", "Command moved to background"] {
            assert_eq!(droid(&call(SLEEP, None, vec![words]), &json!({})), None, "{words}");
            assert_eq!(gemini(&call(SLEEP, None, vec![words]), &json!({})), None, "{words}");
        }
        assert_eq!(hermes(&call("terminal: ls", None, vec!["- **output:** Background process started yesterday"]), &json!({})), None);
        assert_eq!(grok(&call(SLEEP, None, vec![]), &json!({"rawOutput": {"type": "Output", "task_id": "x"}})), None);
        assert_eq!(grok(&call(SLEEP, None, vec![]), &json!({"rawOutput": {"type": "BackgroundTaskStarted"}})), None, "a task with no id is not told of by name later: it is not read");
        assert_eq!(devin(&call(SLEEP, None, vec![]), &json!({"_meta": {"cognition.ai/background": "yes"}})), None);
        assert_eq!(devin(&call(SLEEP, None, vec![]), &json!({})), None);
    }

    #[test]
    fn hermes_says_the_process_by_its_session_id_and_the_command_after_the_terminal_in_its_title() {
        let said = "terminal result\n- **output:** Background process started\n- **session_id:** proc_9bbcd6025461\n- **pid:** 67287\n- **exit_code:** 0";
        let found = hermes(&call(&format!("terminal: {SLEEP}"), None, vec![said]), &json!({})).expect("the recorded words");
        assert_eq!(found, BackgroundCommand { task: Some("proc_9bbcd6025461".to_string()), command: SLEEP.to_string(), pid: None });
        // An input that names the command is believed over the title.
        let input = json!({"command": "npm run dev"});
        assert_eq!(hermes(&call("terminal: x", Some(&input), vec![said]), &json!({})).unwrap().command, "npm run dev");
    }

    #[test]
    fn gemini_says_the_command_by_its_title_and_the_process_by_its_number() {
        let said = "Command moved to background (PID: 79292). Output hidden. Press Ctrl+B to view.";
        let found = gemini(&call(SLEEP, None, vec!["content", said]), &json!({})).expect("the recorded words");
        // Mended to the new fact: the number is kept, for the end that no frame of Gemini CLI says (a look at the processes that has not the process).
        assert_eq!(found, BackgroundCommand { task: None, command: SLEEP.to_string(), pid: Some(79292) });
        // A number that no command has (0 and 1) or that is no process number is no process to look for: the command is still one.
        for words in ["Command moved to background (PID: 1). Output hidden.", "Command moved to background (PID: 0). Output hidden.", "Command moved to background (PID: 99999999999). Output hidden."] {
            assert_eq!(gemini(&call(SLEEP, None, vec![words]), &json!({})).map(|found| found.pid), Some(None), "{words}");
        }
    }

    #[test]
    fn grok_says_the_task_by_its_id_and_the_command_without_the_mark_of_its_title() {
        let update = json!({"rawOutput": {"type": "BackgroundTaskStarted", "task_id": "65910d0c-8f90-4f13-a96d-be0da60c3a31", "task_type": "bash"}});
        let title = format!("[bg] {SLEEP} (65910d0c)");
        let found = grok(&call(&title, None, vec![]), &update).expect("the recorded words");
        assert_eq!(found, BackgroundCommand { task: Some("65910d0c-8f90-4f13-a96d-be0da60c3a31".to_string()), command: SLEEP.to_string(), pid: None });
        // The input of the call, where Grok said it, is the command and needs no cutting of a title.
        let input = json!({"variant": "Bash", "command": "npm test (watch)"});
        assert_eq!(grok(&call(&title, Some(&input), vec![]), &update).unwrap().command, "npm test (watch)");
        // A bracket at the end of a title that is no task mark stays.
        assert_eq!(grok(&call("[bg] echo (hello)", None, vec![]), &update).unwrap().command, "echo (hello)");
    }

    #[test]
    fn devin_says_the_shell_and_the_command_in_the_meta_of_a_call_that_is_still_open() {
        let update = json!({"sessionUpdate": "tool_call_update", "status": "in_progress", "_meta": {"cognition.ai/background": true, "cognition.ai/backgroundRequested": true, "cognition.ai/backgroundShellId": "3e6f97", "cognition.ai/backgroundCommand": SLEEP}});
        let found = devin(&call("Ran python3", None, vec![]), &update).expect("the recorded words");
        assert_eq!(found, BackgroundCommand { task: Some("3e6f97".to_string()), command: SLEEP.to_string(), pid: None });
        // With no command in the meta the call's own input is the command.
        let input = json!({"command": SLEEP, "timeout": 0});
        let bare = json!({"_meta": {"cognition.ai/background": true}});
        assert_eq!(devin(&call("Ran python3", Some(&input), vec![]), &bare), Some(BackgroundCommand { task: None, command: SLEEP.to_string(), pid: None }));
    }

    #[test]
    fn the_task_of_a_grok_notice_is_found_where_the_notices_of_the_real_program_put_it() {
        assert_eq!(grok_task_of(&json!({"task_snapshot": {"task_id": "a"}, "task_id": "b", "tool_call_id": "c"})).as_deref(), Some("a"));
        assert_eq!(grok_task_of(&json!({"task_id": "b", "tool_call_id": "c"})).as_deref(), Some("b"));
        assert_eq!(grok_task_of(&json!({"tool_call_id": "c"})).as_deref(), Some("c"));
        assert_eq!(grok_task_of(&json!({"task_id": "  "})), None);
    }
}
