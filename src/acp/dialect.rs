use super::*;

// ---- what a tool's result says of a command ---------------------------------------------------
//
// Agents do not agree on where a command's output and its exit code are. Most say the output in `content` and the code nowhere;
// OpenCode and omp say both in `rawOutput`, each in a shape of its own, and omp puts an echo of the command and notices of its own
// in `content` too, and Claude Code and Codex put the output of a command in a markdown fence there, for the screens that set markdown.
// Each shape is read here by what is in it and not by who sent it (a wrapper has another name), into what a row shows: the content to
// print, which is lines and has no fence marks, and the code the command ended with.

/// The code of an internal error, which is what omp answers a prompt with when nothing is signed in.
pub(super) const INTERNAL_ERROR: i64 = -32603;

/// What a finished tool call shows of itself.
#[derive(Debug, Clone, PartialEq, Default)]
pub(super) struct Shown {
    /// What it printed and changed, as `details_of` reads it: its `content`, but for the echo and the notices that omp puts around
    /// a command's output, and with the output that OpenCode and the shared words give, where `content` has none.
    pub content: Vec<Value>,
    /// The code the command ended with, where the update says one. Zero is given where it is known; none where it is not.
    pub exit: Option<i32>,
}

/// The words of a block of `content` that says text.
fn words_of(block: &Value) -> Option<&str> {
    if text(block, "type") != Some("content") {
        return None;
    }
    let inner = block.get("content")?;
    if text(inner, "type") == Some("text") { text(inner, "text") } else { None }
}

fn text_block(words: &str) -> Value {
    json!({"type": "content", "content": {"type": "text", "text": words}})
}

/// Whether some of the blocks have anything to read in them.
fn has_words(content: &[Value]) -> bool {
    content.iter().any(|block| text(block, "type") == Some("content") && !block_text(block.get("content")).trim().is_empty())
}

/// What a fence is, as one line says it: the mark it is made of (a backtick or a tilde), how many there are, and the word after the
/// run (what the block is, when the line opens one). A line that is not one of these gives none. As in Markdown a fence is up to
/// three spaces in, is at least three marks, and a backtick fence has no backtick in its word.
fn fence_of(line: &str) -> Option<(char, usize, &str)> {
    let line = line.trim_end();
    let bare = line.trim_start_matches(' ');
    let mark = bare.chars().next().filter(|mark| matches!(mark, '`' | '~'))?;
    let count = bare.chars().take_while(|ch| *ch == mark).count();
    let word = bare[count..].trim();
    (line.len() - bare.len() <= 3 && count >= 3 && !(mark == '`' && word.contains('`'))).then_some((mark, count, word))
}

/// What a text holds, when all of it is one fenced block, which is how Claude Code and Codex say what a command printed (a line of three
/// backticks and the word `console`, the lines, and a line of three backticks): the lines between the fence that opens it and the one
/// that closes it. The closing fence is the last line, when it is one of the same mark that is not shorter than the opening one, so that
/// a fence among the lines that were printed stays among them. A fence that is never closed holds what follows it, as in Markdown. The
/// word after the opening fence says what is in the block and is not a line of it. Text that has anything else before the fence or after
/// the block is left to be read as it is.
fn unfenced(words: &str) -> Option<String> {
    let lines: Vec<&str> = words.trim_matches(['\r', '\n']).lines().collect();
    let (first, rest) = lines.split_first()?;
    let (mark, count, _) = fence_of(first)?;
    let closes = |line: &&str| fence_of(line).is_some_and(|(other, many, word)| other == mark && many >= count && word.is_empty());
    match rest.last() {
        Some(last) if closes(last) => Some(rest[..rest.len() - 1].join("\n")),
        _ if rest.iter().any(closes) => None,
        _ => Some(rest.join("\n")),
    }
}

/// `content`, with the blocks of text that are one fenced block (see `unfenced`) as what is in them, and gone where nothing is: a row
/// that lists the lines of an output would list the marks of the fence as lines of it, and say that there are two more.
fn unwrapped(content: &[Value]) -> Vec<Value> {
    content
        .iter()
        .filter_map(|block| match words_of(block).and_then(unfenced) {
            Some(inside) if inside.trim().is_empty() => None,
            Some(inside) => Some(text_block(&inside)),
            None => Some(block.clone()),
        })
        .collect()
}

/// A whole number that an exit code can be: what is written `2.0` is 2.
fn whole(value: &Value) -> Option<i32> {
    let number = value.as_i64().or_else(|| value.as_f64().filter(|number| number.fract() == 0.0).map(|number| number as i64))?;
    i32::try_from(number).ok()
}

/// Whether the result is in the words that agents share (`stdout`, `exitCode`, ...): it is then as its agent said it.
fn shared(raw: &Value) -> bool {
    ["exitCode", "exit_code", "stdout", "stderr", "output_for_prompt"].iter().any(|key| raw.get(key).is_some())
        || raw.get("signal").is_some_and(|signal| !signal.is_null())
        || raw.get("timed_out") == Some(&Value::Bool(true))
}

/// The code a command ended with, as any of the agents says it: `exitCode` or `exit_code`, OpenCode's `metadata.exit` (null while
/// it is not over), omp's `details.exitCode`.
fn exit_of(raw: &Value) -> Option<i32> {
    ["exitCode", "exit_code"]
        .iter()
        .find_map(|key| raw.get(key).and_then(whole))
        .or_else(|| raw.get("metadata").and_then(|metadata| metadata.get("exit")).and_then(whole))
        .or_else(|| raw.get("details").and_then(|details| details.get("exitCode")).and_then(whole))
}

/// What a command printed, as the result says it where `content` does not: what the shared words call its two outputs, else what
/// they call its output for the prompt, else OpenCode's `output`, or its `metadata.output`.
fn output_of(raw: &Value) -> Option<String> {
    let written: Vec<&str> = ["stdout", "stderr"].iter().filter_map(|key| some(text(raw, key))).collect();
    if !written.is_empty() {
        return Some(written.join("\n"));
    }
    some(text(raw, "output_for_prompt"))
        .or_else(|| some(text(raw, "output")))
        .or_else(|| some(raw.get("metadata").and_then(|metadata| text(metadata, "output"))))
        .map(str::to_string)
}

/// Words that have something in them.
fn some(words: Option<&str>) -> Option<&str> {
    words.filter(|words| !words.trim().is_empty())
}

/// What omp wrote behind a command's output: the line of how it exited (where the result says the same code, so that output that
/// only looks like it is left alone) and the line of how long it took (omp times what it runs in the foreground).
fn without_notices(printed: &str, exit: Option<i32>, timed: bool) -> String {
    let mut rest = printed;
    loop {
        if let Some(code) = exit
            && let Some(before) = rest.strip_suffix(&format!("\n\nCommand exited with code {code}"))
        {
            rest = before;
        } else if timed && let Some(before) = before_wall_time(rest) {
            rest = before;
        } else {
            return rest.to_string();
        }
    }
}

/// The text up to a closing `\n\nWall time: 0.4 seconds`, if it has one.
fn before_wall_time(printed: &str) -> Option<&str> {
    const MARK: &str = "\n\nWall time: ";
    let at = printed.rfind(MARK)?;
    let number = printed[at + MARK.len()..].strip_suffix(" seconds")?;
    let (whole, fraction) = match number.split_once('.') {
        Some((whole, fraction)) => (whole, Some(fraction)),
        None => (number, None),
    };
    let digits = |part: &str| !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit());
    (digits(whole) && fraction.is_none_or(digits)).then(|| &printed[..at])
}

/// omp says a command in `content` as an echo of it (`$ ./run`) and then what it printed; the same text is in `rawOutput.content`,
/// with the code in `rawOutput.details`, where a zero is left out. The echo and the notices are not what it printed.
fn omp(content: &[Value], raw: &Value, input: Option<&Value>, status: &str) -> Option<Shown> {
    let echo = content.first().and_then(words_of).filter(|echo| echo.starts_with("$ "))?;
    let results: Vec<&str> =
        raw.get("content")?.as_array()?.iter().filter(|block| text(block, "type") == Some("text")).filter_map(|block| text(block, "text")).collect();
    // A result that begins with "$ " itself has no echo before it, and one in the shared words is as its agent said it.
    if results.contains(&echo) || shared(raw) {
        return None;
    }
    let detail = |key: &str| raw.get("details").and_then(|details| details.get(key));
    let exit = detail("exitCode").and_then(whole);
    let timed = detail("wallTimeMs").and_then(Value::as_f64).is_some_and(|millis| millis >= 0.0);
    let printed = without_notices(&results.join("\n"), exit, timed);
    // What else came with it stays; its own text is the one block that has what was printed.
    let mut kept: Vec<Value> = content[1..].iter().filter(|block| words_of(block).is_none_or(|words| !results.contains(&words))).cloned().collect();
    if !printed.trim().is_empty() {
        kept.push(text_block(&printed));
    }
    // A command that ran to its end in the foreground and says no code ended with 0. One that is still at it, was cut short, was
    // left running or is no process (a service that was started) says nothing of how it ended.
    let ended = status == "completed"
        && timed
        && detail("timedOut") != Some(&Value::Bool(true))
        && detail("signal").is_none_or(Value::is_null)
        && detail("async").is_none()
        && detail("service").is_none()
        && input.and_then(|input| input.get("async")) != Some(&Value::Bool(true));
    Some(Shown { content: kept, exit: exit.or(ended.then_some(0)) })
}

/// What a tool call shows of itself, when it is over: its `content` (that of the call, as far as it was told), `raw_output` and
/// `input` as the agent said them, and its `status`. A result that fits no shape is shown as its `content` says it, and has no code;
/// what `content` says in a fence is said without it (`unwrapped`). What omp prints, and what the shared words and OpenCode say apart
/// from `content`, is the program's own output and is not read for fences.
pub(super) fn shown_of(content: &[Value], raw_output: Option<&Value>, input: Option<&Value>, status: &str) -> Shown {
    let Some(raw) = raw_output.filter(|raw| raw.is_object()) else {
        return Shown { content: unwrapped(content), exit: None };
    };
    if let Some(shown) = omp(content, raw, input, status) {
        return shown;
    }
    let mut shown = Shown { content: unwrapped(content), exit: exit_of(raw) };
    if !has_words(&shown.content)
        && let Some(printed) = output_of(raw)
    {
        shown.content.push(text_block(&printed));
    }
    shown
}

/// The words with which omp, when nothing is signed in, begins what it says is wrong with a prompt (in `data.details` of an
/// internal error): no model is chosen, or the provider of the one that is has no key.
const SIGNED_OUT: [&str; 2] = ["No model selected.\n\nUse /login", "No API key found for "];

/// Whether an agent's refusal of a prompt says that nothing is signed in (omp's way of saying it).
pub(super) fn signed_out(failure: &Failure) -> bool {
    failure.code == INTERNAL_ERROR
        && failure
            .data
            .as_ref()
            .and_then(|data| text(data, "details"))
            .is_some_and(|details| SIGNED_OUT.iter().any(|prefix| details.starts_with(prefix)))
}

/// Whether a tool call or update names omp's `todo` / `todo_write` tool.
pub(super) fn is_todo_call(title: &str, update: &Value) -> bool {
    for key in ["toolName", "name"] {
        if let Some(name) = text(update, key).or_else(|| update.get("rawInput").and_then(|input| text(input, key))) {
            let bare = name.trim();
            if bare.eq_ignore_ascii_case("todo") || bare.eq_ignore_ascii_case("todo_write") || bare.eq_ignore_ascii_case("todowrite") {
                return true;
            }
        }
    }
    let trimmed = title.trim();
    for prefix in ["todo_write", "todowrite", "update todos", "todos", "todo"] {
        if trimmed.eq_ignore_ascii_case(prefix) {
            return true;
        }
        if let Some(rest) = trimmed.get(prefix.len()..)
            && trimmed[..prefix.len()].eq_ignore_ascii_case(prefix)
            && rest.trim_start().starts_with(':')
        {
            return true;
        }
    }
    false
}

fn phases_from_container(container: &Value, allow_flat_todos: bool) -> Option<Vec<plan::Phase>> {
    if let Some(phases) = plan::phases_of_result(container)
        .or_else(|| container.get("phases").and_then(plan::phases_of))
        .or_else(|| container.get("todoPhases").and_then(plan::phases_of))
        .or_else(|| container.get("details").and_then(|details| details.get("todoPhases")).and_then(plan::phases_of))
    {
        return Some(phases);
    }
    if allow_flat_todos {
        let flat = container
            .get("details")
            .and_then(|details| details.get("todos").or_else(|| details.get("tasks")))
            .or_else(|| container.get("todos"))
            .or_else(|| container.get("tasks"))
            .and_then(plan::todos_of)?;
        return Some(if flat.is_empty() {
            Vec::new()
        } else {
            vec![plan::Phase { name: "Todos".to_string(), tasks: flat }]
        });
    }
    None
}

/// Extracts `omp` todo phases from a `todo` / `todo_write` tool call (`rawInput` or `rawOutput`) or a `todo_reminder` /
/// `todo_state` / `todo_auto_clear` session update. Returns `None` when the update is unrelated or failed.
pub(super) fn todo_phases_of(update: &Value, title: &str) -> Option<Vec<plan::Phase>> {
    if text(update, "status") == Some("failed") {
        return None;
    }
    match text(update, "sessionUpdate").or_else(|| text(update, "type")) {
        Some("todo_auto_clear") => return Some(Vec::new()),
        Some("todo_reminder" | "todo_state") => return phases_from_container(update, true),
        _ => {}
    }
    let todo_call = is_todo_call(title, update);
    if let Some(output) = update.get("rawOutput")
        && let Some(phases) = phases_from_container(output, todo_call)
    {
        return Some(phases);
    }
    if let Some(input) = update.get("rawInput")
        && let Some(phases) = phases_from_container(input, todo_call)
    {
        return Some(phases);
    }
    phases_from_container(update, false)
}

fn format_duration_ms(millis: u64) -> String {
    if millis < 1_000 {
        format!("{millis}ms")
    } else if millis < 60_000 {
        let tenths = (millis + 50) / 100;
        if tenths.is_multiple_of(10) {
            format!("{}s", tenths / 10)
        } else {
            format!("{}.{}s", tenths / 10, tenths % 10)
        }
    } else {
        let secs = millis / 1_000;
        let mins = secs / 60;
        let rem = secs % 60;
        if rem == 0 {
            format!("{mins}m")
        } else {
            format!("{mins}m {rem}s")
        }
    }
}

/// Formats the live progress of an omp subagent (`currentTool`, `toolCount`, `durationMs`, and `aborted`/`pending` status)
/// into the `Tool.args` summary shown on subagent cards.
pub fn subagent_args_of(sub: &plan::Subagent) -> Option<String> {
    let mut parts = Vec::new();
    match sub.status {
        plan::AgentStatus::Aborted => parts.push("aborted".to_string()),
        plan::AgentStatus::Pending => parts.push("pending".to_string()),
        _ => {}
    }
    if let Some(glance) = &sub.glance {
        if let Some(tool) = glance.tool.as_deref().filter(|tool| !tool.is_empty()) {
            parts.push(tool.to_string());
        }
        if glance.tool_count > 0 {
            parts.push(if glance.tool_count == 1 {
                "1 tool".to_string()
            } else {
                format!("{} tools", glance.tool_count)
            });
        }
        if glance.millis > 0 {
            parts.push(format_duration_ms(glance.millis));
        }
    }
    (!parts.is_empty()).then(|| parts.join(" \u{b7} "))
}

/// Extracts `(parent_call_id, Vec<plan::Subagent>)` from an `omp` `task` tool update (`rawOutput.details.progress`) or
/// a `subagent_progress` notification. Returns `None` when the update is failed or has no subagent progress records.
pub(super) fn task_agents_of(update: &Value, default_call: Option<&str>) -> Option<(String, Vec<plan::Subagent>)> {
    if text(update, "status") == Some("failed") {
        return None;
    }
    let call_hint = text(update, "toolCallId")
        .or_else(|| text(update, "parentToolCallId"))
        .or_else(|| update.get("progress").and_then(|progress| text(progress, "parentToolCallId")))
        .or(default_call);
    let mut agents = update
        .get("rawOutput")
        .and_then(|out| plan::agents_of_result(out).or_else(|| out.get("progress").and_then(plan::agents_of_progress)))
        .or_else(|| plan::agents_of_result(update))
        .or_else(|| update.get("progress").and_then(plan::agents_of_progress))
        .or_else(|| update.get("agents").and_then(plan::agents_of_progress))
        .or_else(|| update.get("subagents").and_then(plan::agents_of_progress))?;
    let parent_id = call_hint
        .or_else(|| agents.iter().find_map(|agent| agent.parent_call.as_deref()))?
        .to_string();
    for agent in &mut agents {
        if agent.parent_call.is_none() {
            agent.parent_call = Some(parent_id.clone());
        }
    }
    Some((parent_id, agents))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn block(words: &str) -> Value {
        text_block(words)
    }

    fn words(shown: &Shown) -> Vec<String> {
        shown.content.iter().filter_map(|block| words_of(block).map(str::to_string)).collect()
    }

    /// An omp command as it comes: the echo and the result in `content`, and the result with its details in `rawOutput`.
    fn omp_command(status: &str, text: &str, details: Value, input: Option<Value>) -> Shown {
        let content = [block("$ ./run"), block(text)];
        let raw = json!({"content": [{"type": "text", "text": text}], "details": details});
        shown_of(&content, Some(&raw), input.as_ref(), status)
    }

    #[test]
    fn a_result_of_no_known_shape_is_shown_as_its_content_says_it() {
        let content = [block("file body")];
        let unchanged = Shown { content: content.to_vec(), exit: None };
        assert_eq!(shown_of(&content, None, None, "completed"), unchanged);
        for raw in [json!("a string"), json!([1, 2]), json!(null), json!({"something": "else"}), json!({"content": [{"type": "text", "text": "file body"}], "details": {}})] {
            assert_eq!(shown_of(&content, Some(&raw), None, "completed"), unchanged, "{raw}");
        }
        // Where there is no content, the words that no agent said are not made up.
        assert_eq!(shown_of(&[], Some(&json!({"something": "else"})), None, "completed"), Shown::default());
    }

    #[test]
    fn omp_has_its_echo_and_its_notices_taken_away_and_its_code_read_from_the_details() {
        let shown = omp_command("failed", "hi\n\nCommand exited with code 3", json!({"exitCode": 3}), None);
        assert_eq!((words(&shown), shown.exit), (vec!["hi".to_string()], Some(3)));
        // How long it took is a notice too, in front of the code or behind it, and only where the update has its time.
        let both = omp_command("failed", "hi\n\nWall time: 0.4 seconds\n\nCommand exited with code 2", json!({"exitCode": 2, "wallTimeMs": 400}), None);
        assert_eq!((words(&both), both.exit), (vec!["hi".to_string()], Some(2)));
        let other = omp_command("failed", "hi\n\nCommand exited with code 2\n\nWall time: 12 seconds", json!({"exitCode": 2, "wallTimeMs": 12000}), None);
        assert_eq!(words(&other), ["hi"]);
        let untimed = omp_command("failed", "hi\n\nWall time: 0.4 seconds", json!({"exitCode": 2}), None);
        assert_eq!(words(&untimed), ["hi\n\nWall time: 0.4 seconds"]);
        // Several lines are kept as they are, and what else came in `content` besides the echo and the result stays.
        let raw = json!({"content": [{"type": "text", "text": "a\nb"}], "details": {"wallTimeMs": 5}});
        let diff = json!({"type": "diff", "path": "x.rs", "oldText": "a", "newText": "b"});
        let shown = shown_of(&[block("$ ls"), diff.clone(), block("a\nb")], Some(&raw), None, "completed");
        assert_eq!(shown.content, [diff, block("a\nb")]);
    }

    #[test]
    fn a_zero_is_given_for_a_command_that_ran_to_its_end_and_only_for_that() {
        for details in [json!({"wallTimeMs": 12}), json!({"wallTimeMs": 0, "signal": null})] {
            assert_eq!(omp_command("completed", "ok", details.clone(), None).exit, Some(0), "{details}");
        }
        // Not for one that is at it, timed out, was killed, runs in the background, or has no timing at all.
        let nothing = [
            omp_command("in_progress", "ok", json!({"wallTimeMs": 12}), None),
            omp_command("completed", "ok", json!({"wallTimeMs": 12, "timedOut": true}), None),
            omp_command("completed", "ok", json!({"wallTimeMs": 12, "signal": "SIGTERM"}), None),
            omp_command("completed", "ok", json!({"wallTimeMs": 12, "async": {"jobId": "job-1"}}), None),
            omp_command("completed", "ok", json!({"wallTimeMs": 12}), Some(json!({"command": "./run", "async": true}))),
            omp_command("completed", "ok", json!({}), None),
            omp_command("completed", "ok", json!({"signal": null}), None),
            omp_command("completed", "ok", json!(null), None),
        ];
        for shown in nothing {
            assert_eq!((words(&shown), shown.exit), (vec!["ok".to_string()], None));
        }
        // A service that was started is no process that ended, with a time or without.
        for timing in [json!({}), json!({"wallTimeMs": 12})] {
            let mut details = timing;
            details["service"] = json!({"name": "web", "state": "running", "ready": true, "pid": 123});
            let shown = omp_command("completed", "web: running pid=123 ready", details, None);
            assert_eq!((words(&shown), shown.exit), (vec!["web: running pid=123 ready".to_string()], None));
        }
    }

    #[test]
    fn a_notice_of_omp_that_its_details_do_not_confirm_is_output_like_any_other() {
        for code in [0, 3] {
            let output = format!("done\n\nCommand exited with code {code}");
            let shown = omp_command("completed", &output, json!({"wallTimeMs": 12}), None);
            assert_eq!((words(&shown), shown.exit), (vec![output.clone()], Some(0)), "{code}");
        }
        // A result that begins with "$ " itself has no echo before it.
        let content = [block("$ 5.00")];
        let raw = json!({"content": [{"type": "text", "text": "$ 5.00"}], "details": {}});
        assert_eq!(shown_of(&content, Some(&raw), None, "completed"), Shown { content: content.to_vec(), exit: None });
    }

    #[test]
    fn a_result_in_the_words_agents_share_is_left_as_it_is_and_its_code_is_read() {
        for (extra, exit) in [
            (json!({"exitCode": 3}), Some(3)),
            (json!({"exit_code": 4}), Some(4)),
            (json!({"stdout": "original"}), None),
            (json!({"stderr": "error"}), None),
            (json!({"output_for_prompt": "original"}), None),
            (json!({"signal": "SIGTERM"}), None),
            (json!({"timed_out": true}), None),
        ] {
            let mut raw = json!({"content": [{"type": "text", "text": "ok"}], "details": {"wallTimeMs": 12}});
            for (key, value) in extra.as_object().unwrap() {
                raw[key] = value.clone();
            }
            let content = [block("$ ./run"), block("ok")];
            let shown = shown_of(&content, Some(&raw), None, "completed");
            assert_eq!(shown, Shown { content: content.to_vec(), exit }, "{extra}");
        }
    }

    #[test]
    fn opencode_says_the_code_in_its_metadata_and_the_output_beside_it() {
        let raw = json!({"output": "boom", "metadata": {"exit": 1, "output": "boom (cut)"}});
        // With no output in `content`, what it printed is `output`.
        let shown = shown_of(&[], Some(&raw), None, "completed");
        assert_eq!((words(&shown), shown.exit), (vec!["boom".to_string()], Some(1)));
        // With some, it is not said twice.
        let content = [block("boom")];
        let shown = shown_of(&content, Some(&raw), None, "completed");
        assert_eq!(shown, Shown { content: content.to_vec(), exit: Some(1) });
        // Its `metadata.output` stands in for an `output` that is not there, and a code that is null is none.
        let raw = json!({"metadata": {"exit": null, "output": "still going"}});
        let shown = shown_of(&[], Some(&raw), None, "in_progress");
        assert_eq!((words(&shown), shown.exit), (vec!["still going".to_string()], None));
        // A code of 0 is known, and is not the same as none.
        assert_eq!(shown_of(&[], Some(&json!({"output": "fine", "metadata": {"exit": 0}})), None, "completed").exit, Some(0));
    }

    #[test]
    fn the_shared_words_give_the_output_and_the_code_where_content_says_none() {
        let raw = json!({"stdout": "out\n", "stderr": "err", "exit_code": 2});
        let shown = shown_of(&[], Some(&raw), None, "failed");
        assert_eq!((words(&shown), shown.exit), (vec!["out\n\nerr".to_string()], Some(2)));
        let raw = json!({"output_for_prompt": "for the model", "exitCode": 2.0});
        let shown = shown_of(&[], Some(&raw), None, "failed");
        assert_eq!((words(&shown), shown.exit), (vec!["for the model".to_string()], Some(2)));
        // The shared words come before OpenCode's, and what is not a whole number that fits is no code.
        assert_eq!(shown_of(&[], Some(&json!({"exitCode": 5, "metadata": {"exit": 1}})), None, "failed").exit, Some(5));
        for odd in [json!("2"), json!(2.5), json!(1e12), json!(true), json!(null)] {
            assert_eq!(shown_of(&[], Some(&json!({"exitCode": odd})), None, "failed").exit, None, "{odd}");
        }
    }

    /// What a result in `content` alone says, as the lines that a row shows.
    fn said(text: &str) -> Vec<String> {
        words(&shown_of(&[block(text)], None, None, "completed"))
    }

    #[test]
    fn what_a_command_printed_in_a_fence_is_shown_without_it_with_or_without_a_word_after_it() {
        assert_eq!(said("```console\nEFFORT=xhigh\n```"), ["EFFORT=xhigh"]);
        assert_eq!(said("```\nEFFORT=xhigh\n```"), ["EFFORT=xhigh"]);
        assert_eq!(said("```sh\na\nb\n```\n"), ["a\nb"]);
        assert_eq!(said("\n```bash\r\na\r\nb\r\n```\r\n"), ["a\nb"]);
        // Tildes are a fence too, and a block is closed by a fence of its own mark.
        assert_eq!(said("~~~\na\n~~~"), ["a"]);
        assert_eq!(said("~~~\na\n```\n~~~"), ["a\n```"]);
        // Up to three spaces in, as in Markdown; four is a line of code.
        assert_eq!(said("  ```\na\n  ```"), ["a"]);
        assert_eq!(said("    ```\na\n    ```"), ["    ```\na\n    ```"]);
    }

    #[test]
    fn a_fence_that_is_never_closed_holds_what_follows_it_and_one_that_holds_nothing_shows_nothing() {
        assert_eq!(said("```console\nEFFORT=xhigh"), ["EFFORT=xhigh"]);
        assert_eq!(said("```\na\nb"), ["a\nb"]);
        // An output that is only a fence has no line to show, and no block that says so.
        for only in ["```", "```console", "```\n```", "```console\n\n```", "~~~\n~~~", "````\n````\n"] {
            assert!(said(only).is_empty(), "{only:?}");
        }
        // A closing fence has no word after it, so one that has is a line of the output.
        assert_eq!(said("```a\nb\n```c"), ["b\n```c"]);
    }

    #[test]
    fn a_fence_among_the_lines_that_were_printed_stays_among_them() {
        // Not longer than the one that opens: the block is closed by the last line, and the others are what was printed (`cat README.md`).
        assert_eq!(said("```console\n# Title\n```rust\nfn main() {}\n```\n```"), ["# Title\n```rust\nfn main() {}\n```"]);
        assert_eq!(said("```\na\n```\nb\n```"), ["a\n```\nb"]);
        // An agent that knows it makes the one that opens longer.
        assert_eq!(said("````\n```\ninner\n```\n````"), ["```\ninner\n```"]);
        // A shorter fence does not close it.
        assert_eq!(said("````\na\n```"), ["a\n```"]);
    }

    #[test]
    fn text_that_is_more_than_a_fenced_block_is_shown_as_it_says_it() {
        for text in [
            "Output:\n```\nEFFORT=xhigh\n```",
            "```\na\n```\nand then some words",
            "a ```b``` c",
            "``\nnot a fence\n``",
            "```a`b\nc\n```",
            "plain words",
            "",
        ] {
            assert_eq!(said(text), [text], "{text:?}");
        }
        // Blocks that are not text are not looked into, and each block of text is read by itself.
        let diff = json!({"type": "diff", "path": "x.rs", "oldText": "```\na\n```", "newText": "b"});
        let shown = shown_of(&[diff.clone(), block("```\nb\n```"), block("c")], None, None, "completed");
        assert_eq!(shown.content, [diff, block("b"), block("c")]);
    }

    #[test]
    fn the_fence_is_taken_out_whatever_the_agent_says_besides_content_and_the_code_is_still_read() {
        // Claude Code: the output again as text in the raw output, which is no object, and no code.
        let content = [block("```console\nEFFORT=xhigh\n```")];
        for raw in [json!("EFFORT=xhigh"), json!([{"type": "text", "text": "EFFORT=xhigh"}])] {
            let shown = shown_of(&content, Some(&raw), None, "completed");
            assert_eq!((words(&shown), shown.exit), (vec!["EFFORT=xhigh".to_string()], None), "{raw}");
        }
        // Codex: the shared words say the code, and what is in `content` is as fenced as it is for the others.
        let raw = json!({"exit_code": 2, "stdout": "boom", "stderr": ""});
        let shown = shown_of(&[block("```sh\nboom\n```")], Some(&raw), None, "failed");
        assert_eq!((words(&shown), shown.exit), (vec!["boom".to_string()], Some(2)));
        // A fence with nothing in it does not stand for the output that the raw output has.
        let shown = shown_of(&[block("```\n```")], Some(&json!({"output": "from the raw", "metadata": {"exit": 0}})), None, "completed");
        assert_eq!((words(&shown), shown.exit), (vec!["from the raw".to_string()], Some(0)));
    }

    #[test]
    fn what_a_program_prints_itself_is_not_read_for_fences() {
        // OpenCode and the shared words: the output that is in the raw output is the program's, and a fence in it is its own.
        let shown = shown_of(&[], Some(&json!({"output": "```\nx\n```", "metadata": {"exit": 0}})), None, "completed");
        assert_eq!(words(&shown), ["```\nx\n```"]);
        let shown = shown_of(&[], Some(&json!({"stdout": "```\nx\n```", "exit_code": 0})), None, "completed");
        assert_eq!(words(&shown), ["```\nx\n```"]);
        // omp: what is printed after the echo stays as it was, with the code of the details.
        let shown = omp_command("completed", "```\nx\n```", json!({"wallTimeMs": 5}), None);
        assert_eq!((words(&shown), shown.exit), (vec!["```\nx\n```".to_string()], Some(0)));
    }

    #[test]
    fn a_command_that_claude_code_ran_has_one_line_of_output_and_not_three() {
        let mut transcript = Transcript::default();
        let call = json!({"sessionUpdate": "tool_call", "toolCallId": "c1", "title": "printf 'EFFORT=%s\\n' \"$CLAUDE_EFFORT\"", "kind": "execute", "status": "in_progress"});
        transcript.update(&call);
        let done = json!({"sessionUpdate": "tool_call_update", "toolCallId": "c1", "status": "completed", "rawOutput": "EFFORT=xhigh",
            "content": [{"type": "content", "content": {"type": "text", "text": "```console\nEFFORT=xhigh\n```"}}]});
        let ended: Vec<Vec<Detail>> = transcript.update(&done).into_iter().filter_map(|draw| match draw {
            Draw::Ended { details, .. } => Some(details),
            _ => None,
        }).collect();
        assert_eq!(ended, [vec![Detail::Output("EFFORT=xhigh".to_string())]]);
    }

    #[test]
    fn nothing_is_signed_in_when_omp_says_so() {
        let failure = |code: i64, data: Option<Value>| Failure { code, message: "Internal error".into(), data };
        for details in ["No model selected.\n\nUse /login to sign in.", "No API key found for anthropic.\n\nUse /login or set a key."] {
            assert!(signed_out(&failure(INTERNAL_ERROR, Some(json!({"details": details})))), "{details}");
        }
        assert!(!signed_out(&failure(INTERNAL_ERROR, None)));
        assert!(!signed_out(&failure(INTERNAL_ERROR, Some(json!({"details": "the model is overloaded"})))));
        assert!(!signed_out(&failure(INTERNAL_ERROR, Some(json!("No API key found for x")))));
        assert!(!signed_out(&failure(-32000, Some(json!({"details": "No API key found for x"})))));
    }

    #[test]
    fn omp_todo_write_and_reminder_updates_become_plan_steps() {
        let mut transcript = Transcript::default();
        let input_call = json!({
            "sessionUpdate": "tool_call",
            "toolCallId": "todo-1",
            "title": "todo_write: 2 phases",
            "kind": "other",
            "status": "in_progress",
            "rawInput": {
                "phases": [
                    {"id": "p1", "name": "Phase 1", "tasks": [
                        {"id": "1", "content": "Inspect dialect", "status": "completed"},
                        {"id": "2", "content": "Wire transcript", "status": "in_progress"}
                    ]},
                    {"id": "p2", "name": "Phase 2", "tasks": [
                        {"id": "3", "content": "Run unit tests", "status": "pending"}
                    ]}
                ]
            }
        });
        let draws = transcript.update(&input_call);
        let plans: Vec<Vec<Step>> = draws
            .into_iter()
            .filter_map(|draw| match draw {
                Draw::Plan(steps) => Some(steps),
                _ => None,
            })
            .collect();
        assert_eq!(
            plans,
            vec![vec![
                Step { what: "Inspect dialect".into(), status: StepStatus::Done },
                Step { what: "Wire transcript".into(), status: StepStatus::Doing },
                Step { what: "Run unit tests".into(), status: StepStatus::Pending },
            ]]
        );

        let reminder = json!({
            "sessionUpdate": "todo_reminder",
            "todos": [
                {"id": "2", "content": "Wire transcript", "status": "completed"},
                {"id": "3", "content": "Run unit tests", "status": "in_progress"}
            ]
        });
        let draws = transcript.update(&reminder);
        assert_eq!(
            draws,
            vec![Draw::Plan(vec![
                Step { what: "Wire transcript".into(), status: StepStatus::Done },
                Step { what: "Run unit tests".into(), status: StepStatus::Doing },
            ])]
        );
    }
}
