//! How OpenCode 2 words the answer of its read tool (2.4.4, a file of three lines): a header that says what was read and which of its lines (`Read file /work/notes.txt, lines 1-3`), then each line of the file after its number and
//! a colon (`1: alpha one`). The path is already in the call's `locations`, which is where the row of the Thread takes it from, and the numbers are the agent's way of citing a line and no part of the file, so
//! the row keeps the lines of the file as they are. The 1 line says it in tags (`<file>` with `00001| `): that is another shape and is left alone, as is everything that is not exactly this one.

/// The number of the first line that the header says, where `header` is `Read file PATH, lines A-B` with a path, `A` from 1 and `B` not before it. The path may hold commas, so the words are read from the end.
fn first_line_said(header: &str) -> Option<u64> {
    let said = header.strip_prefix("Read file ")?;
    let (path, range) = said.rsplit_once(", lines ")?;
    let (first, last) = range.split_once('-')?;
    let digits = |word: &str| (!word.is_empty() && word.bytes().all(|byte| byte.is_ascii_digit())).then(|| word.parse::<u64>().ok()).flatten();
    let (first, last) = (digits(first)?, digits(last)?);
    (!path.is_empty() && first >= 1 && last >= first).then_some(first)
}

/// The line of the file that `line` carries when it is numbered `want`: its digits, a colon, and one space that the agent puts after it (a line that is empty has the colon and no more).
fn line_numbered(line: &str, want: u64) -> Option<&str> {
    let digits = line.bytes().take_while(u8::is_ascii_digit).count();
    if digits == 0 || line.as_bytes().get(digits) != Some(&b':') || line[..digits].parse::<u64>().ok() != Some(want) {
        return None;
    }
    let after = &line[digits + 1..];
    Some(after.strip_prefix(' ').unwrap_or(after))
}

/// The answer of a read without its header and the numbers of the lines of the file, or `None` where the words are not of this shape (the header, then at least one line that is numbered from the number the header
/// says, each one more than the last). What follows the numbered lines (a note that the file goes on, say) is kept as it was said, and so is every line from the first one that is not the next numbered line.
pub(super) fn without_header_and_numbers(text: &str) -> Option<String> {
    let (header, rest) = text.split_once('\n')?;
    let first = first_line_said(header)?;
    let mut want = first;
    let mut kept: Vec<&str> = Vec::new();
    let mut numbered = true;
    for line in rest.split('\n') {
        match numbered.then(|| line_numbered(line, want)).flatten() {
            Some(file_line) => {
                kept.push(file_line);
                want += 1;
            }
            None => {
                numbered = false;
                kept.push(line);
            }
        }
    }
    (want > first).then(|| kept.join("\n"))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The answer of the real 2.4.4 to a read of a file of three lines (the path shortened).
    const SEEN: &str = "Read file /work/notes.txt, lines 1-3\n1: alpha one\n2: beta two\n3: gamma three";

    #[test]
    fn the_answer_of_the_real_program_is_the_lines_of_the_file_without_the_header_and_the_numbers() {
        assert_eq!(without_header_and_numbers(SEEN).as_deref(), Some("alpha one\nbeta two\ngamma three"));
    }

    #[test]
    fn an_empty_line_a_line_that_looks_numbered_and_a_path_with_commas_are_the_file_s_own() {
        let said = "Read file /work/a, b/notes.txt, lines 4-7\n4: one\n5: \n6:\n7: 7: seven";
        assert_eq!(without_header_and_numbers(said).as_deref(), Some("one\n\n\n7: seven"), "the colon of an empty line and the number that the file's own line begins with");
    }

    #[test]
    fn a_note_after_the_numbered_lines_and_a_line_that_breaks_the_count_are_kept_as_they_were_said() {
        let said = "Read file /work/big.txt, lines 1-2\n1: a\n2: b\n\n(The file goes on: read from line 3.)";
        assert_eq!(without_header_and_numbers(said).as_deref(), Some("a\nb\n\n(The file goes on: read from line 3.)"));
        let skipped = "Read file /work/big.txt, lines 1-3\n1: a\n3: c\n4: d";
        assert_eq!(without_header_and_numbers(skipped).as_deref(), Some("a\n3: c\n4: d"), "from the first line that is not the next one, nothing is cut");
    }

    #[test]
    fn words_that_are_not_this_shape_are_left_alone() {
        for other in [
            "",
            "Read file /work/notes.txt, lines 1-3",
            "Read file /work/notes.txt, lines 1-3\n",
            "Read file /work/notes.txt, lines 1-3\nalpha one\nbeta two",
            "Read file /work/notes.txt, lines 2-3\n1: alpha one\n2: beta two",
            "Read file /work/notes.txt, lines 0-3\n0: alpha",
            "Read file /work/notes.txt, lines 3-1\n3: alpha",
            "Read file , lines 1-1\n1: alpha",
            "Read file /work/notes.txt\n1: alpha one",
            "Read file /work/notes.txt, lines 1-x\n1: alpha one",
            "Read directory /work, 3 entries\na\nb\nc",
            "<file>\n00001| alpha one\n00002| beta two\n</file>",
            "1: alpha one\n2: beta two",
            "Read a.txt - 3 total lines\n```\n1|one\n```",
        ] {
            assert_eq!(without_header_and_numbers(other), None, "{other:?}");
        }
    }
}
