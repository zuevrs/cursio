//! omp 19.3.0 "shortened and bracketed bash's notices" (its changelog): the line behind a command's output that said `Wall time: 1.23 seconds` says `[took 1.23s]` and the one
//! that said `Command exited with code 3` says `[exit code 3]` (`formatWallTimeNotice` and `formatExitCodeNotice` of `tools/details/bash.ts`, read in the package of 19.4.8;
//! nothing was run). The Thread's row of a command is what the command printed, so neither line is part of it, in the old words or in the new. The old wording is replayed
//! beside the new in each test, because the omp that a person runs is whichever they have.

use super::*;

/// What omp sends for a command: the echo, then the text of the result with `details` as they came. Whether it ended with a failure is the status.
fn sent(printed: &str, details: Value, status: &str) -> Option<(Vec<Value>, Option<i32>)> {
    let content = [text_block("$ ./run"), text_block(printed)];
    let raw = json!({"content": [{"type": "text", "text": printed}], "details": details});
    omp_shell_output(&content, &raw, None, status)
}

#[test]
fn the_bracketed_lines_are_cut_as_the_old_words_were() {
    let old = sent("hi\n\nWall time: 1.23 seconds\n\nCommand exited with code 2", json!({"exitCode": 2, "wallTimeMs": 1230}), "failed");
    let new = sent("hi\n\n[took 1.23s]\n\n[exit code 2]", json!({"exitCode": 2, "wallTimeMs": 1230, "wallTimeNoticeEmitted": true}), "failed");
    assert_eq!(old, Some((vec![text_block("hi")], Some(2))));
    assert_eq!(new, old, "the same command, said in the new words, is the same row");
}

#[test]
fn a_command_that_succeeded_has_its_time_line_cut_and_ends_with_zero() {
    let old = sent("fine\n\nWall time: 2 seconds", json!({"wallTimeMs": 2000}), "completed");
    let new = sent("fine\n\n[took 2.00s]", json!({"wallTimeMs": 2000, "wallTimeNoticeEmitted": true}), "completed");
    assert_eq!(old, Some((vec![text_block("fine")], Some(0))));
    assert_eq!(new, old);
}

#[test]
fn a_code_of_windows_in_the_bracketed_line_is_read_in_both_spellings() {
    for spelled in ["3221225477", "-1073741819"] {
        let printed = format!("boom\n\n[took 1.00s]\n\n[exit code {spelled}]");
        let (kept, exit) = sent(&printed, json!({"exitCode": 3_221_225_477u64, "wallTimeMs": 1000, "wallTimeNoticeEmitted": true}), "failed").expect("echoed");
        assert_eq!((kept, exit), (vec![text_block("boom")], Some(-1_073_741_819)), "{spelled}");
    }
}

#[test]
fn a_line_that_only_looks_like_a_notice_is_what_the_command_printed() {
    // omp writes no time line under a second (`WALL_TIME_NOTICE_MIN_MS`): the program's own last line of the shape stays.
    let own = "took long\n\n[took 0.50s]";
    let (kept, _) = sent(own, json!({"wallTimeMs": 500, "wallTimeNoticeEmitted": false}), "completed").expect("echoed");
    assert_eq!(kept, vec![text_block(own)]);
    // The old words are not read as a notice where the result carries no time, and the new ones are not read as the exit line of another code.
    let other_code = "tried\n\n[exit code 7]";
    let (kept, exit) = sent(other_code, json!({"exitCode": 2}), "failed").expect("echoed");
    assert_eq!((kept, exit), (vec![text_block(other_code)], Some(2)));
    let (kept, _) = sent("tried\n\n[exit code 7]", json!({}), "failed").expect("echoed");
    assert_eq!(kept, vec![text_block("tried\n\n[exit code 7]")], "no code in the result, so no line of one is cut");
}

#[test]
fn a_notice_that_is_not_known_stays_and_holds_what_is_before_it() {
    // `[timeout clamped: ...]` and the other bracketed lines of 19.3.0 are omp's words that this does not take apart: they stay, and so does the time line before them.
    let printed = "out\n\n[took 1.20s]\n[timeout clamped: 7200s → 3600s]";
    let (kept, _) = sent(printed, json!({"wallTimeMs": 1200, "wallTimeNoticeEmitted": true}), "completed").expect("echoed");
    assert_eq!(kept, vec![text_block(printed)]);
    // A number that is no number is not a time.
    let odd = "out\n\n[took soon s]";
    let (kept, _) = sent(odd, json!({"wallTimeMs": 1200, "wallTimeNoticeEmitted": true}), "completed").expect("echoed");
    assert_eq!(kept, vec![text_block(odd)]);
}
