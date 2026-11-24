//! The places that a search printed in front of other words (b3898). `chat_tools::hits` reads a line as a place when it is `path:line`, `path:line:text` or a path of its own, and a search of
//! meanings prints its places in other forms: with the lines of the snippet it found (`src/a.rs:12-30`), with words after the line (`src/a.rs:12 the list is measured by its rows`), in a
//! list that is numbered, or as the head of a block of code, whose fence names the lines and the file (the way a reference to code is worded: first line, last line, then the file). Those
//! were drawn as words, three of them at the most, or, where the line has a folder and no space in it, as a path that has the numbers in its name (`rich.rs:1291-1334`) or in front of its
//! folder (the head of a block), so a reader could not tell which file and which line a line came from. Here each says its file and its line, as the lines of a grep do; what is no place is
//! left to `tools::hits`, as it was.

use crate::chat_tools as tools;

/// The places that a search printed, and the lines that are no place, each in the order it came in: the heads of blocks of code (`fence_place`) and the lines that begin with a file and a line
/// (`front_place`) are read here, and every other line as `tools::hits` reads it.
pub(in crate::chat_ui) fn places_of(lines: &[String]) -> (Vec<tools::Hit>, Vec<String>) {
    let (mut found, mut others) = (Vec::new(), Vec::new());
    for line in lines {
        if let Some(hit) = fence_place(line).or_else(|| front_place(line)) {
            found.push(hit);
            continue;
        }
        let (mut hits, words) = tools::hits(std::slice::from_ref(line));
        match hits.pop() {
            Some(hit) => found.push(hit),
            None => others.extend(words),
        }
    }
    (found, others)
}

/// The line of a block of code that says where the block is from: the fence, the first line, the last line and the file (`12:30:src/chat.rs` after the fence). The place is the file and the
/// first line. A fence that names no lines or no file that reads as one (`rust`, `3:4:not a file`) is none.
fn fence_place(line: &str) -> Option<tools::Hit> {
    let info = line.trim().strip_prefix("```")?;
    let mut parts = info.trim().splitn(3, ':');
    let (first, last, path) = (parts.next()?, parts.next()?, parts.next()?.trim());
    let is_number = |text: &str| !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit());
    if !is_number(first) || !is_number(last) {
        return None;
    }
    let candidate = [path.to_string()];
    let hit = tools::hits(&candidate).0.pop()?;
    // The file is read as a place of its own: one that has a line of its own in it is not what a fence says.
    if hit.line.is_some() {
        return None;
    }
    Some(tools::Hit { path: hit.path, line: first.parse().ok() })
}

/// The place that a line begins with, when it is a file and a line and words follow them (`src/a.rs:12 words`), or it is a range of lines (`src/a.rs:12-30`, with words after it or none), after
/// the mark of a list (`-`, a bullet, `3.`) if it has one. The place is the file and the first line. A file with no line is no place here (a word with a dot in it begins many lines), and what
/// the file is read as is what `tools::hits` says of it.
fn front_place(line: &str) -> Option<tools::Hit> {
    let token = without_mark(line).split_whitespace().next()?;
    let colon = crate::os_paths::position_colon(token)?;
    let (path, rest) = (&token[..colon], &token[colon + 1..]);
    let first = rest.bytes().take_while(u8::is_ascii_digit).count();
    if first == 0 {
        return None;
    }
    let (number, mut after) = rest.split_at(first);
    // A range of lines: the end of it is no more than where the place is said to stop.
    if let Some(tail) = after.strip_prefix('-') {
        let last = tail.bytes().take_while(u8::is_ascii_digit).count();
        if last == 0 {
            return None;
        }
        after = &tail[last..];
    }
    // Letters that go on after the number make it no number of a line (`a.rs:12abc`).
    if after.chars().next().is_some_and(char::is_alphanumeric) {
        return None;
    }
    let candidate = [format!("{path}:{number}")];
    tools::hits(&candidate).0.pop().filter(|hit| hit.line.is_some())
}

/// The line without the mark of a list that it may begin with: `-`, `*` or a bullet, or a number with its dot or bracket and a space after it.
fn without_mark(line: &str) -> &str {
    let line = line.trim_start();
    let line = line.strip_prefix(['-', '*', '\u{2022}']).map_or(line, str::trim_start);
    let digits = line.bytes().take_while(u8::is_ascii_digit).count();
    match line[digits..].strip_prefix(['.', ')']) {
        Some(rest) if digits > 0 && rest.starts_with(char::is_whitespace) => rest.trim_start(),
        _ => line,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lines(of: &[&str]) -> Vec<String> {
        of.iter().map(|line| (*line).to_string()).collect()
    }

    fn at(path: &str, line: usize) -> tools::Hit {
        tools::Hit { path: path.to_string(), line: Some(line) }
    }

    #[test]
    fn a_line_that_begins_with_a_file_and_a_line_says_that_place_whatever_follows_it() {
        let (found, others) = places_of(&lines(&[
            "src/chat_ui/rich.rs:1291-1334",
            "src/chat.rs:2751 the ask that was answered is told again",
            "- src/acp/engine.rs:1318-1330: ids begin at 1 again",
            "2) src/lib.rs:7",
            "3. src/main.rs:9-12 the start",
            "the words of a line that has no place",
        ]));
        assert_eq!(
            found,
            [at("src/chat_ui/rich.rs", 1291), at("src/chat.rs", 2751), at("src/acp/engine.rs", 1318), at("src/lib.rs", 7), at("src/main.rs", 9)],
            "the place of each line is its file and the first of its lines, in the order they were printed"
        );
        assert_eq!(others, ["the words of a line that has no place"]);
    }

    #[test]
    fn the_head_of_a_block_of_code_says_its_file_and_its_first_line_and_a_fence_that_names_no_file_says_nothing() {
        let (found, others) = places_of(&lines(&["```12:30:src/chat.rs", "fn main() {}", "```", "```rust", "```3:4:not a file"]));
        assert_eq!(found, [at("src/chat.rs", 12)], "the head of the block is the place, and not a path whose folder is the fence and its numbers");
        assert_eq!(others, ["fn main() {}", "```", "```rust", "```3:4:not a file"]);
    }

    #[test]
    fn what_the_reader_of_places_found_before_is_found_the_same_and_what_it_did_not_is_still_words() {
        let printed = lines(&[
            "src/chat.rs:12:fn main() {",
            "src/chat_ui.rs:340",
            "src/x.rs:7:",
            "README.md",
            "",
            "No matches in docs",
            "a:b",
            "12:30:45 started",
            "10:42:13 INFO started",
            "localhost:8080 listening",
            "weird path/with space.rs:3:x",
            "see a.rs:12abc",
            "version 1.2 of 3.14",
        ]);
        let (found, others) = places_of(&printed);
        assert_eq!((found.clone(), others), tools::hits(&printed), "the lines that it reads, and those that it does not, are as it says them");
        assert_eq!(found, [at("src/chat.rs", 12), at("src/chat_ui.rs", 340), at("src/x.rs", 7), tools::Hit { path: "README.md".to_string(), line: None }]);
    }

    #[test]
    fn a_file_with_no_line_in_front_of_words_is_words_and_a_blank_line_is_no_line() {
        let (found, others) = places_of(&lines(&["README.md says how to start it", "", "   "]));
        assert!(found.is_empty(), "{found:?}");
        assert_eq!(others, ["README.md says how to start it"]);
    }
}
