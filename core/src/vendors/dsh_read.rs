//! How dsh words the answer of its read tool (0.0.1; the real answer is in `acp/tests/captures/dsh-0.0.1-read.jsonl`): the path and the kind of what was read in two tags, then the lines of the file between a third,
//! each after its number and a colon (`1: alpha`), a blank line and a note that says how long the file is (`(End of file - total 2 lines)`). The title of the call says the file already, and the numbers are the
//! agent's way of citing a line and no part of the file, so the row keeps the lines of the file as they are. Any other shape (a folder, an empty file, a read that was cut short) is left as it was said.

/// The line of the file that `line` carries when it is numbered `want`: its digits, a colon, and the one space that the agent puts after it (a line that is empty has the colon and no more).
fn line_numbered(line: &str, want: u64) -> Option<&str> {
    let digits = line.bytes().take_while(u8::is_ascii_digit).count();
    if digits == 0 || line.as_bytes().get(digits) != Some(&b':') || line[..digits].parse::<u64>().ok() != Some(want) {
        return None;
    }
    let after = &line[digits + 1..];
    Some(after.strip_prefix(' ').unwrap_or(after))
}

/// Whether `line` is the note that ends the answer of a read that reached the end of the file: `(End of file - total 2 lines)`, with a count of digits.
fn is_end_note(line: &str) -> bool {
    let Some(count) = line.strip_prefix("(End of file - total ") else { return false };
    let Some(count) = count.strip_suffix(" lines)").or_else(|| count.strip_suffix(" line)")) else { return false };
    !count.is_empty() && count.bytes().all(|byte| byte.is_ascii_digit())
}

/// The answer of a read without its tags, the numbers of the lines of the file and the note of its end, or `None` where the words are not of this shape (the two tags with a path and the word `file`, the opening of the
/// content, then at least one line that is numbered, each one more than the last, and the closing tag at the end). What follows the numbered lines apart from the note of the end (a note that the file goes on, say) is
/// kept as it was said, and so is every line from the first one that is not the next numbered line.
pub(super) fn lines_of_the_file(text: &str) -> Option<String> {
    let (path, rest) = text.strip_prefix("<path>")?.split_once("</path>\n")?;
    if path.is_empty() || path.contains('\n') {
        return None;
    }
    let inside = rest.strip_prefix("<type>file</type>\n<content>\n")?.strip_suffix("\n</content>")?;
    let mut lines: Vec<&str> = inside.split('\n').collect();
    // The note of the end stands after a blank line; both are the agent's own bookkeeping.
    if let [.., blank, note] = lines.as_slice()
        && blank.is_empty()
        && is_end_note(note)
    {
        lines.truncate(lines.len() - 2);
    }
    let top = lines.first()?;
    let first = top[..top.bytes().take_while(u8::is_ascii_digit).count()].parse::<u64>().ok().filter(|first| *first >= 1)?;
    let mut want = first;
    let mut kept: Vec<&str> = Vec::with_capacity(lines.len());
    let mut numbered = true;
    for line in &lines {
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

    /// The answer of the real dsh to a read of a file of two lines (the real frame of `dsh-0.0.1-read`).
    const SEEN: &str = "<path>/tmp/work/hello.txt</path>\n<type>file</type>\n<content>\n1: hello from the fixture\n2: second line\n\n(End of file - total 2 lines)\n</content>";

    #[test]
    fn the_answer_of_the_real_program_is_the_lines_of_the_file_with_no_tags_numbers_or_note() {
        assert_eq!(lines_of_the_file(SEEN).as_deref(), Some("hello from the fixture\nsecond line"));
        let one = "<path>/tmp/work/notes.txt</path>\n<type>file</type>\n<content>\n1: done\n\n(End of file - total 1 lines)\n</content>";
        assert_eq!(lines_of_the_file(one).as_deref(), Some("done"));
    }

    #[test]
    fn a_line_that_looks_numbered_inside_the_file_and_a_blank_line_of_the_file_are_kept() {
        let said = "<path>/w/a.txt</path>\n<type>file</type>\n<content>\n1: 2: not a number of ours\n2: \n3:\n4:   indented\n\n(End of file - total 4 lines)\n</content>";
        assert_eq!(lines_of_the_file(said).as_deref(), Some("2: not a number of ours\n\n\n  indented"));
    }

    #[test]
    fn a_read_from_a_later_line_keeps_the_count_it_began_at_and_a_note_that_the_file_goes_on_is_kept() {
        let said = "<path>/w/big.txt</path>\n<type>file</type>\n<content>\n41: forty one\n42: forty two\n\n(Showing lines 41-42 of 90. Use offset=43 to continue.)\n</content>";
        assert_eq!(lines_of_the_file(said).as_deref(), Some("forty one\nforty two\n\n(Showing lines 41-42 of 90. Use offset=43 to continue.)"));
    }

    #[test]
    fn a_line_that_breaks_the_count_ends_the_lines_and_it_and_what_follows_are_kept_as_said() {
        let said = "<path>/w/a.txt</path>\n<type>file</type>\n<content>\n1: a\n3: c\n4: d\n</content>";
        assert_eq!(lines_of_the_file(said).as_deref(), Some("a\n3: c\n4: d"));
    }

    #[test]
    fn words_of_another_shape_are_left_alone() {
        for said in [
            "",
            "hello",
            // Nothing is numbered: an empty file, or the folder that the tool lists.
            "<path>/w/empty.txt</path>\n<type>file</type>\n<content>\n\n(End of file - total 0 lines)\n</content>",
            "<path>/w</path>\n<type>directory</type>\n<content>\na.txt\nb.txt\n</content>",
            // The tags are not all there, or not in this order, or the path is nobody's.
            "<path>/w/a.txt</path>\n<content>\n1: a\n</content>",
            "<path></path>\n<type>file</type>\n<content>\n1: a\n</content>",
            "<path>/w/a.txt</path>\n<type>file</type>\n<content>\n1: a\n",
            "<type>file</type>\n<content>\n1: a\n</content>",
            // The count does not begin at a line of a file.
            "<path>/w/a.txt</path>\n<type>file</type>\n<content>\n0: a\n</content>",
            "<path>/w/a.txt</path>\n<type>file</type>\n<content>\n: a\n</content>",
            // A command that prints something that looks like it is no read: only the words of a call of kind `read` are asked, and this is not even one.
            "1: a\n2: b",
        ] {
            assert_eq!(lines_of_the_file(said), None, "{said:?}");
        }
    }

    #[test]
    fn only_the_exact_note_of_the_end_is_left_out() {
        for (note, left_out) in [
            ("(End of file - total 2 lines)", true),
            ("(End of file - total 1 line)", true),
            ("(End of file - total two lines)", false),
            ("(End of file - total  lines)", false),
            ("(End of file)", false),
            ("(End of file - total 2 lines) and more", false),
        ] {
            let said = format!("<path>/w/a.txt</path>\n<type>file</type>\n<content>\n1: a\n2: b\n\n{note}\n</content>");
            let kept = lines_of_the_file(&said).expect("the lines are numbered");
            assert_eq!(kept == "a\nb", left_out, "{note}: {kept:?}");
            assert!(left_out || kept.ends_with(note), "{note}: {kept:?}");
        }
    }
}
