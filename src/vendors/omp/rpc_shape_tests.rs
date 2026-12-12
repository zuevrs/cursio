//! omp over `--mode rpc`, the road that a Thread takes first, says a command as its result alone: there is no echo (`$ ./run`) before it, as there is in omp's ACP mode. The notices that omp's `bash`
//! writes behind what the command printed (the time it took, the code it ended with) and its line for no output are not what the command printed there either, and the row has the lines and the code.
//! The words are those that `omp_shell_output` reads behind the echo, from omp's `bash` and as another product's tests of omp's records give them; no real omp was run.

use super::*;

/// What the bridge hands over for a command over RPC: the text of the result as the one block of content, the details as they came, and the input of the call.
fn sent(printed: &str, details: Value, status: &str) -> Option<(Vec<Value>, Option<i32>)> {
    let content = [text_block(printed)];
    let raw = json!({"content": [{"type": "text", "text": printed}], "details": details});
    omp_shell_output(&content, &raw, Some(&json!({"command": "./run"})), status)
}

#[test]
fn a_command_that_took_a_second_has_its_lines_and_not_the_line_of_its_time() {
    let old = sent("fine\n\nWall time: 1.23 seconds", json!({"wallTimeMs": 1230}), "completed");
    let new = sent("fine\n\n[took 1.23s]", json!({"wallTimeMs": 1230, "wallTimeNoticeEmitted": true}), "completed");
    assert_eq!(old, Some((vec![text_block("fine")], Some(0))));
    assert_eq!(new, old, "omp 19.3.0 says the time in other words, and the row is the same");
}

#[test]
fn a_command_that_failed_has_its_lines_and_its_code_and_not_the_line_that_says_it() {
    let old = sent("ls: nope: No such file or directory\n\nCommand exited with code 1", json!({"exitCode": 1, "wallTimeMs": 12}), "failed");
    let new = sent("ls: nope: No such file or directory\n\n[exit code 1]", json!({"exitCode": 1, "wallTimeMs": 12}), "failed");
    assert_eq!(old, Some((vec![text_block("ls: nope: No such file or directory")], Some(1))));
    assert_eq!(new, old);
    // The time and the code together, in the order that omp writes them.
    let both = sent("boom\n\nWall time: 2 seconds\n\nCommand exited with code 3", json!({"exitCode": 3, "wallTimeMs": 2000}), "failed");
    assert_eq!(both, Some((vec![text_block("boom")], Some(3))));
}

#[test]
fn a_command_that_printed_nothing_has_no_lines_and_keeps_its_code() {
    assert_eq!(sent("(no output)", json!({"wallTimeMs": 3}), "completed"), Some((Vec::new(), Some(0))));
    assert_eq!(sent("(no output)\n\nWall time: 1.5 seconds", json!({"wallTimeMs": 1500}), "completed"), Some((Vec::new(), Some(0))));
    assert_eq!(sent("(no output)\n\nCommand exited with code 2", json!({"exitCode": 2, "wallTimeMs": 3}), "failed"), Some((Vec::new(), Some(2))));
    // The same line behind the echo of the ACP mode is no output either.
    let content = [text_block("$ true"), text_block("(no output)")];
    let raw = json!({"content": [{"type": "text", "text": "(no output)"}], "details": {"wallTimeMs": 3}});
    assert_eq!(omp_shell_output(&content, &raw, None, "completed"), Some((Vec::new(), Some(0))));
}

#[test]
fn a_command_that_printed_a_line_like_an_echo_is_still_a_command_whose_notices_are_cut() {
    let (kept, exit) = sent("$ not an echo\n\nWall time: 2 seconds", json!({"wallTimeMs": 2000}), "completed").expect("a command of omp's");
    assert_eq!((kept, exit), (vec![text_block("$ not an echo")], Some(0)));
}

#[test]
fn a_result_that_is_not_omps_bash_is_left_as_it_came() {
    let printed = "done\n\nWall time: 1 seconds\n\nCommand exited with code 1";
    let content = [text_block(printed)];
    let details = json!({"exitCode": 1, "wallTimeMs": 1000});
    let raw = json!({"content": [{"type": "text", "text": printed}], "details": details});
    let command = json!({"command": "./run"});
    // A call with no command in its input, or with none at all, is not a command.
    assert_eq!(omp_shell_output(&content, &raw, None, "failed"), None);
    assert_eq!(omp_shell_output(&content, &raw, Some(&json!({"path": "a.rs"})), "failed"), None);
    assert!(omp_shell_output(&content, &raw, Some(&command), "failed").is_some());
    // Details that carry neither the time nor the code are the details of another program's tool.
    for other in [json!({}), json!({"truncation": null}), json!({"exitCode": "1"})] {
        let raw = json!({"content": [{"type": "text", "text": printed}], "details": other});
        assert_eq!(omp_shell_output(&content, &raw, Some(&command), "failed"), None, "{other}");
    }
    // A result with no details, and one in the shared words, are as their agent said them.
    let bare = json!({"content": [{"type": "text", "text": printed}]});
    assert_eq!(omp_shell_output(&content, &bare, Some(&command), "failed"), None);
    let shared_words = json!({"content": [{"type": "text", "text": printed}], "details": details, "exitCode": 1});
    assert_eq!(omp_shell_output(&content, &shared_words, Some(&command), "failed"), None);
}

#[test]
fn a_line_that_only_looks_like_a_notice_is_what_the_command_printed() {
    // A time that the details do not carry, and a code that is another one, are left in the lines.
    let (kept, _) = sent("tried\n\nWall time: 3 seconds", json!({"exitCode": 2}), "failed").expect("a command of omp's");
    assert_eq!(kept, vec![text_block("tried\n\nWall time: 3 seconds")]);
    let (kept, exit) = sent("tried\n\nCommand exited with code 7", json!({"exitCode": 2, "wallTimeMs": 5}), "failed").expect("a command of omp's");
    assert_eq!((kept, exit), (vec![text_block("tried\n\nCommand exited with code 7")], Some(2)));
    // A placeholder in the middle of what was printed is what was printed.
    let (kept, _) = sent("a\n(no output)\nb", json!({"wallTimeMs": 5}), "completed").expect("a command of omp's");
    assert_eq!(kept, vec![text_block("a\n(no output)\nb")]);
}
