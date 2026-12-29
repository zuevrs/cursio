//! What a row of the Thread keeps of a command that Hermes Agent ran with its terminal tool.
//!
//! SEEN on 0.23.2 and 1.0.0 in every command of the real runs kept in `acp/tests/captures/hermes-*` (2026-12-06 to 2026-12-12): its adapter writes the result of the tool for its model, as a line `terminal result`
//! and a bullet for each field that the tool gave back: `- **output:** ` and what the command printed (the lines after the first are the command's own), `- **exit_code:** N` and, after the code, where the tool
//! had something to tell its model, `- **approval:** ...` and `- **hint:** ...`. A command that printed nothing has no `output` bullet. A command that was put in the background has the bullets
//! `- **session_id:** ...` and `- **pid:** ...` between its words (`Background process started`) and its code. The row said every one of those lines as if the command had printed it and read no code, so a command
//! that failed had `- **exit_code:** 127` among its lines and looked like one that went well. Its tool that runs a program (`execute_code`) heads its result in another way, `Exit code: N`, an empty line, `Output:` and
//! what the program printed (SEEN on both versions, with the code 0). Only the shapes that were SEEN are read; any other words are left as they came.

use super::CommandResult;

/// The first line of the result, with its break.
const HEAD: &str = "terminal result\n";

/// The bullet that holds what the command printed, up to the colon, and the bullet that holds its code, with the space after it.
const OUTPUT: &str = "- **output:**";
const CODE: &str = "- **exit_code:** ";

/// The words that open the result of its tool that runs a program, and the ones that stand between its code and what the program printed.
const PROGRAM_CODE: &str = "Exit code: ";
const PROGRAM_OUTPUT: &str = "\n\nOutput:\n";

/// What the tool says of a command that it put in the background, and the two bullets that follow those words for the model.
const BACKGROUND: &str = "Background process started";
const BACKGROUND_BULLETS: [&str; 2] = ["- **session_id:** ", "- **pid:** "];

/// What a command printed and the code it ended with, from the result of its terminal tool or of its tool that runs a program, where it is written in a shape that was SEEN. `None` for any other words.
pub(super) fn command_result(words: &str) -> Option<CommandResult> {
    terminal_result(words).or_else(|| program_result(words))
}

/// The result of its terminal tool: its first line, then the bullet of the output unless the command printed nothing, then the bullet of the code, then the bullets that the tool adds for its model. `None` for
/// any other words: a result of another tool, a first bullet that is not the output, no code, a code that is no number, and words after the code that are no bullet (the line was then one that the command printed).
fn terminal_result(words: &str) -> Option<CommandResult> {
    let body = words.strip_prefix(HEAD)?;
    let (at, code) = code_line(body)?;
    let after = body[at..].split_once('\n').map_or("", |(_, rest)| rest);
    if !after.is_empty() && !after.starts_with("- **") {
        return None;
    }
    let before = &body[..at];
    let printed = if before.is_empty() { "" } else { printed_in(before)? };
    Some(CommandResult { printed: printed.to_string(), exit: Some(code) })
}

/// The result of its tool that runs a program: `Exit code: N`, then an empty line, `Output:` and what the program printed, which ends with the break of its last line. A program that printed nothing may leave
/// the rest out. `None` for any other words.
fn program_result(words: &str) -> Option<CommandResult> {
    let rest = words.strip_prefix(PROGRAM_CODE)?;
    let (code, printed) = match rest.split_once(PROGRAM_OUTPUT) {
        Some((code, printed)) => (code, printed.trim_end_matches('\n')),
        None => (rest, ""),
    };
    Some(CommandResult { printed: printed.to_string(), exit: Some(code.parse::<i32>().ok()?) })
}

/// Where the last line is that is the bullet of a code and nothing else, and the code it says. The last, so that a line of what the command printed that looks like it is not taken for it.
fn code_line(body: &str) -> Option<(usize, i32)> {
    let mut at = 0;
    let mut found = None;
    for line in body.split('\n') {
        if let Some(code) = line.strip_prefix(CODE).and_then(|code| code.parse::<i32>().ok()) {
            found = Some((at, code));
        }
        at += line.len() + 1;
    }
    found
}

/// What the bullet of the output holds, where `before` (what stands between the first line and the line of the code, which ends with a break) opens with it; `None` where it opens with another bullet.
fn printed_in(before: &str) -> Option<&str> {
    let rest = before.strip_prefix(OUTPUT)?;
    // A space follows the colon, unless the first line of the output is empty.
    let rest = match rest.strip_prefix(' ') {
        Some(rest) => rest,
        None if rest.starts_with('\n') => rest,
        None => return None,
    };
    let printed = rest.strip_suffix('\n').unwrap_or(rest);
    if !printed.starts_with(BACKGROUND) {
        return Some(printed);
    }
    let mut at = 0;
    for line in printed.split('\n') {
        if at > 0 && BACKGROUND_BULLETS.iter().any(|bullet| line.starts_with(bullet)) {
            return Some(printed[..at].strip_suffix('\n').unwrap_or(&printed[..at]));
        }
        at += line.len() + 1;
    }
    Some(printed)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn said(words: &str) -> (String, Option<i32>) {
        let made = command_result(words).expect("the words are the result of the terminal tool");
        (made.printed, made.exit)
    }

    #[test]
    fn what_a_command_printed_is_the_lines_after_the_output_bullet_up_to_the_code() {
        let real = "terminal result\n- **output:** total 8\ndrwxr-xr-x@  3 user  wheel    96 Dec  6 03:09 .\n-rw-r--r--@  1 user  wheel     3 Dec  6 03:09 hello.txt\n/tmp/work/hello.txt\n- **exit_code:** 0";
        assert_eq!(said(real), ("total 8\ndrwxr-xr-x@  3 user  wheel    96 Dec  6 03:09 .\n-rw-r--r--@  1 user  wheel     3 Dec  6 03:09 hello.txt\n/tmp/work/hello.txt".to_string(), Some(0)));
    }

    #[test]
    fn a_command_that_printed_nothing_has_no_words_and_a_command_that_failed_has_its_code() {
        assert_eq!(said("terminal result\n- **exit_code:** 1"), (String::new(), Some(1)));
        assert_eq!(said("terminal result\n- **exit_code:** 0"), (String::new(), Some(0)));
        assert_eq!(said("terminal result\n- **output:**\n- **exit_code:** 0"), (String::new(), Some(0)));
        assert_eq!(said("terminal result\n- **output:** \n- **exit_code:** 2"), (String::new(), Some(2)));
    }

    #[test]
    fn the_bullets_after_the_code_are_for_the_model_and_left_out() {
        let failed = "terminal result\n- **output:** /bin/bash: line 6: cursio: command not found\n- **exit_code:** 127\n- **hint:** `cursio` is not installed or not on PATH. Verify with `which cursio`; install it or use an absolute path instead of retrying the same command.";
        assert_eq!(said(failed), ("/bin/bash: line 6: cursio: command not found".to_string(), Some(127)));
        let approved = "terminal result\n- **output:** created, lines: 300\n     300 big.txt\n- **exit_code:** 0\n- **approval:** Command was flagged (script execution via -e/-c flag) and auto-approved by smart approval.";
        assert_eq!(said(approved), ("created, lines: 300\n     300 big.txt".to_string(), Some(0)));
        let stopped = "terminal result\n- **output:** [Command interrupted]\n- **exit_code:** 130";
        assert_eq!(said(stopped), ("[Command interrupted]".to_string(), Some(130)));
    }

    #[test]
    fn a_command_in_the_background_has_the_words_of_its_start_and_no_id_or_hint() {
        let started = "terminal result\n- **output:** Background process started\n- **session_id:** proc_9bbcd6025461\n- **pid:** 67287\n- **exit_code:** 0\n- **approval:** Command was flagged and auto-approved by smart approval.\n- **hint:** background=true without notify_on_complete=true means this process runs SILENTLY.";
        assert_eq!(said(started), ("Background process started".to_string(), Some(0)));
        // The same bullets in the output of a command that is not in the background are what it printed.
        let printed = "terminal result\n- **output:** list\n- **pid:** 12\n- **exit_code:** 0";
        assert_eq!(said(printed), ("list\n- **pid:** 12".to_string(), Some(0)));
    }

    #[test]
    fn a_line_that_the_command_printed_and_looks_like_the_code_is_no_code() {
        let tricky = "terminal result\n- **output:** a\n- **exit_code:** 7\nb\n- **exit_code:** 0";
        assert_eq!(said(tricky), ("a\n- **exit_code:** 7\nb".to_string(), Some(0)));
    }

    #[test]
    fn the_result_of_a_program_that_it_ran_is_the_code_and_what_the_program_printed() {
        assert_eq!(said("Exit code: 0\n\nOutput:\ncwd: /tmp/work\nhello.txt\n"), ("cwd: /tmp/work\nhello.txt".to_string(), Some(0)));
        assert_eq!(said("Exit code: 0\n\nOutput:\n"), (String::new(), Some(0)));
        assert_eq!(said("Exit code: 3"), (String::new(), Some(3)));
        for words in ["Exit code: x\n\nOutput:\nfoo", "exit code: 0\n\nOutput:\nfoo", "Exit code: 0\nOutput:\nfoo", "Exit code: 0\n\nError:\nfoo", "Exit code: 0\n\n"] {
            assert_eq!(command_result(words), None, "{words:?}");
        }
    }

    #[test]
    fn words_of_another_shape_are_left_as_they_came() {
        for words in [
            // No first line, or the first line of another tool.
            "- **output:** x\n- **exit_code:** 0",
            "tool_search result\n- **queries:** 1 item\n- **exit_code:** 0",
            "terminal result",
            "terminal result\n",
            // No code, or a code that is no number.
            "terminal result\n- **output:** x",
            "terminal result\n- **output:** x\n- **exit_code:** none",
            "terminal result\n- **output:** x\n- **exit_code:** 0 ",
            // A first bullet that is not the output.
            "terminal result\n- **error:** x\n- **exit_code:** 1",
            "terminal result\nx\n- **exit_code:** 0",
            // Words after the code that are no bullet.
            "terminal result\n- **output:** x\n- **exit_code:** 0\nmore words",
            // What a command printed, said alone.
            "done\n\n- **exit_code:** 0",
        ] {
            assert_eq!(command_result(words), None, "{words:?}");
        }
    }
}
