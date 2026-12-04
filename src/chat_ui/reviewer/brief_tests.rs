//! The brief that goes to the reviewer: what it holds, how the answer and the diff are cut, and what it never carries.

use super::brief::{ANSWER_CHARS, DIFF_BYTES, INSTRUCTION, Turn, review_brief};

const LEXER_DIFF: &str = "diff --git a/src/lexer.rs b/src/lexer.rs\n--- a/src/lexer.rs\n+++ b/src/lexer.rs\n@@ -1 +1 @@\n-let a = 1;\n+let a = 2;\n";

fn lexer_turn() -> Turn {
    Turn { request: "Fix the lexer so it handles tabs.".into(), answer: "I changed the lexer.".into(), files: vec!["src/lexer.rs".into()], diff: LEXER_DIFF.into() }
}

/// A diff of one file of `lines` lines of 100 bytes each (99 and the line's end), after git's headers.
fn big_file(path: &str, lines: usize) -> String {
    let mut text = format!("diff --git a/{path} b/{path}\n--- a/{path}\n+++ b/{path}\n@@ -0,0 +1,{lines} @@\n");
    for _ in 0..lines {
        text.push('+');
        text.push_str(&"x".repeat(98));
        text.push('\n');
    }
    text
}

#[test]
fn the_brief_is_the_request_the_answer_the_files_with_their_diff_and_the_one_instruction_and_nothing_else() {
    let expected = format!(
        "What the person asked:\nFix the lexer so it handles tabs.\n\nWhat the agent said:\nI changed the lexer.\n\nThe turn changed 1 file:\nsrc/lexer.rs\n\nThe diff:\n```diff\n{LEXER_DIFF}```\n\n{INSTRUCTION}\n"
    );
    assert_eq!(review_brief(&lexer_turn()), expected);
    // MENDED to the new fact ('never told the main agent's answer is wrong'): the first instruction said 'Say what is wrong or risky', which sends a
    // reviewer looking for a fault; it asks for what the reviewer finds, what it checked and found fine, and says that finding nothing is an answer.
    assert_eq!(
        INSTRUCTION,
        "Review this change, file by file. Say what you find that is risky or unclear, and what you checked and found fine. Write each thing you find that is risky or unclear on a line of its own, as `path:line: what you found`, with the path from the top of the project and the line in the file after the change; write what you checked and found fine as plain sentences that do not start with a path. If you find nothing, say so. Do not edit anything."
    );
    assert_eq!(review_brief(&lexer_turn()).matches(INSTRUCTION).count(), 1, "one instruction, said once");
}

#[test]
fn a_turn_that_said_code_and_changed_no_file_has_no_files_and_no_diff_in_its_brief() {
    let turn = Turn { request: "show me a loop".into(), answer: "```rust\nfor i in 0..3 {}\n```".into(), files: Vec::new(), diff: String::new() };
    let brief = review_brief(&turn);
    assert!(brief.contains("for i in 0..3 {}") && brief.ends_with(&format!("{INSTRUCTION}\n")));
    assert!(!brief.contains("changed") && !brief.contains("The diff"), "nothing is said of files that there are none of:\n{brief}");
}

#[test]
fn a_turn_whose_diff_is_not_kept_says_so_and_names_its_files() {
    let brief = review_brief(&Turn { diff: String::new(), ..lexer_turn() });
    assert!(brief.contains("src/lexer.rs\n") && brief.contains("No diff of this turn is kept, only the names of its files."), "{brief}");
}

#[test]
fn the_answer_is_cut_to_its_first_two_thousand_characters_and_never_inside_a_cluster() {
    // A family of four people with three joiners is seven characters and one cluster: it stands over the place of the cut, so the cut goes before it.
    let answer = format!("{}\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}\u{200D}\u{1F466}{}", "a".repeat(ANSWER_CHARS - 2), "tail");
    let brief = review_brief(&Turn { answer, ..lexer_turn() });
    assert!(brief.contains(&format!("What the agent said (its first {} of {} characters):\n", ANSWER_CHARS - 2, ANSWER_CHARS - 2 + 7 + 4)), "{brief}");
    assert!(!brief.contains('\u{1F468}') && !brief.contains("tail"), "the cluster is not split, and what is past the cut is not sent");
    // An answer of exactly the size is whole and says nothing of a cut.
    let whole = review_brief(&Turn { answer: "b".repeat(ANSWER_CHARS), ..lexer_turn() });
    assert!(whole.contains("What the agent said:\n") && whole.contains(&"b".repeat(ANSWER_CHARS)));
}

#[test]
fn a_diff_of_more_than_sixty_kilobytes_is_cut_at_a_whole_line_with_the_cut_and_the_files_it_left_out_said_in_words() {
    // Three files of 31 KB each: the first is whole, the second is cut, and nothing of the third is in the first 60 KB.
    let diff = format!("{}{}{}", big_file("src/a.rs", 310), big_file("src/b.rs", 310), big_file("src/c.rs", 310));
    let files = vec!["src/a.rs".to_string(), "src/b.rs".to_string(), "src/c.rs".to_string()];
    let brief = review_brief(&Turn { files, diff, ..lexer_turn() });
    assert!(brief.len() < DIFF_BYTES + 2_000, "the brief is about the size of its diff's cap: {} bytes", brief.len());
    assert!(brief.contains("The diff goes on past this: only its first 60 KB are here, cut at a whole line."), "the cut is said in words");
    assert!(brief.contains(" Nothing of the change of src/c.rs is here."), "the file that is not in it at all is named");
    assert!(!brief.contains("Nothing of the change of src/a.rs") && !brief.contains("Nothing of the change of src/b.rs"), "a file that is in it, even in part, is not said to be left out");
    assert!(!brief.contains("diff --git a/src/c.rs"));
    let block = brief.split("```diff\n").nth(1).and_then(|rest| rest.split("\n```\n").next()).expect("the fenced diff");
    assert!(block.lines().all(|line| line.len() == 99 || line.starts_with("diff --git") || line.starts_with("---") || line.starts_with("+++") || line.starts_with("@@")), "every line of the cut diff is a whole line");
    assert!(brief.ends_with(&format!("{INSTRUCTION}\n")), "the instruction is last, after the cut's words");
}

#[test]
fn a_diff_that_holds_a_fence_does_not_end_its_block_early() {
    let diff = "diff --git a/README.md b/README.md\n--- a/README.md\n+++ b/README.md\n@@ -0,0 +1,3 @@\n+```sh\n+cargo run\n+```\n";
    let brief = review_brief(&Turn { files: vec!["README.md".into()], diff: diff.into(), ..lexer_turn() });
    assert!(brief.contains("````diff\n") && brief.contains("+```\n````\n"), "the fence is longer than any run of backticks in the diff:\n{brief}");
}

#[test]
fn a_line_that_looks_like_a_key_is_sent_as_it_is_and_the_brief_never_holds_the_persons_environment() {
    let diff = "diff --git a/config.env b/config.env\n--- a/config.env\n+++ b/config.env\n@@ -0,0 +1 @@\n+API_KEY=sk-live-0123456789abcdef\n";
    let brief = review_brief(&Turn { files: vec!["config.env".into()], diff: diff.into(), ..lexer_turn() });
    assert!(brief.contains("+API_KEY=sk-live-0123456789abcdef\n"), "what the turn wrote is sent as it was written");
    // Nothing of the process's environment is in the text: no value of a variable that is long enough to be told from a word of the text.
    for (name, value) in std::env::vars() {
        if value.chars().count() >= 12 {
            assert!(!brief.contains(&value), "the brief carries the value of {name}");
        }
    }
}

/// The words that would say that the agent whose turn it was is wrong, or that something is.
const JUDGING: [&str; 10] = ["wrong", "incorrect", "mistake", "bug", "error", "flaw", "fault", "broken", "bad", "fail"];

#[test]
fn the_brief_never_tells_the_reviewer_that_the_agents_answer_is_wrong_whatever_part_of_it_is_made() {
    // The words of the turn are plain, so what is found in the brief is what the brief itself says: its labels, its notes of a cut and its instruction.
    let plain = Turn { request: "Add a header to the page.".into(), answer: "I added the header.".into(), files: vec!["src/page.rs".into()], diff: big_file("src/page.rs", 2) };
    let cut = Turn { diff: format!("{}{}", big_file("src/page.rs", 700), big_file("src/other.rs", 700)), files: vec!["src/page.rs".into(), "src/other.rs".into()], ..plain.clone() };
    let long = Turn { answer: "I added the header. ".repeat(ANSWER_CHARS), ..plain.clone() };
    let no_diff = Turn { diff: String::new(), ..plain.clone() };
    let no_files = Turn { files: Vec::new(), diff: String::new(), ..plain.clone() };
    for (what, turn) in [("a plain turn", plain), ("a diff that was cut", cut), ("an answer that was cut", long), ("a turn with no diff kept", no_diff), ("a turn with no file", no_files)] {
        let brief = review_brief(&turn);
        // The diff's own lines are the change, not the brief's words: they are left out of what is read for judging words.
        let said: String = brief.lines().filter(|line| !line.starts_with(['+', '-', '@']) && !line.starts_with("diff --git")).collect::<Vec<_>>().join("\n").to_lowercase();
        for word in JUDGING {
            assert!(!said.contains(word), "{what}: the brief says \"{word}\":\n{brief}");
        }
    }
    assert!(!INSTRUCTION.to_lowercase().contains("wrong"), "the one instruction does not say what is wrong");
}
