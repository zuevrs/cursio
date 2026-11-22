//! A program of Windows ends with 32 bits, and omp (which is written in JavaScript) says the code as the unsigned number it is: a crash (0xC0000005, an access violation)
//! is 3221225477 in what omp sends, where a program of Rust says -1073741819. The card of a command shows the signed code, as it does for every agent
//! (`acp::dialect::whole`), and the line that omp prints behind the output of the command (`Command exited with code ...`) is not what the command printed in either
//! spelling. Unix ends with a number of eight bits and meets none of this; the test only says what omp sent, so it is the same on every system (b3028).

use super::*;

/// What omp sends for a command that ended with `code`, whose last printed line says `spelled`.
fn ended_with(code: Value, spelled: &str) -> Option<(Vec<Value>, Option<i32>)> {
    let printed = format!("boom\n\nWall time: 0.2 seconds\n\nCommand exited with code {spelled}");
    let content = [text_block("$ ./crash"), text_block(&printed)];
    let raw = json!({"content": [{"type": "text", "text": printed}], "details": {"exitCode": code, "wallTimeMs": 200}});
    omp_shell_output(&content, &raw, None, "failed")
}

#[test]
fn a_crash_that_omp_says_as_the_unsigned_code_is_read_as_the_signed_code_and_its_line_is_not_left_in_the_output() {
    for spelled in ["3221225477", "-1073741819"] {
        let (kept, exit) = ended_with(json!(3_221_225_477u64), spelled).expect("a command that omp echoed");
        assert_eq!(exit, Some(-1_073_741_819), "the code in the details is 3221225477 and the line under the output says {spelled}");
        assert_eq!(kept, vec![text_block("boom")], "the lines that say how it ended and how long it took are not what it printed ({spelled})");
    }
    // A code of a program of Unix, and one of Windows that the signed spelling already gave, are read as they were.
    let (_, exit) = ended_with(json!(2), "2").expect("a command that omp echoed");
    assert_eq!(exit, Some(2));
    let (kept, exit) = ended_with(json!(-1_073_741_819), "-1073741819").expect("a command that omp echoed");
    assert_eq!((exit, kept), (Some(-1_073_741_819), vec![text_block("boom")]));
}
