//! The line of the record of a page that jumped says which KIND of row the jump was at (`scroll_jumps`, `"kind"`, b2474): one word of a table, beside the number of the row, and
//! never a word of the Thread. Whoever reads the file of a window that jumped under a reader's hand then knows whether it was an answer, a thought, a run of work, a call, a message,
//! a picture or the foot of a turn that stood at the top, and not only that it was row 214.

use super::*;

/// The number that follows `key` in a line of the record.
fn number_after(line: &str, key: &str) -> usize {
    let rest = line.split(key).nth(1).unwrap_or_else(|| panic!("{key} is in the line: {line}"));
    rest.chars().take_while(char::is_ascii_digit).collect::<String>().parse().unwrap_or_else(|_| panic!("a number follows {key}: {line}"))
}

/// The kind that a line of the record tells, the word between the quotes after `"kind":`.
fn kind_in(line: &str) -> String {
    let rest = line.split(r#""kind":""#).nth(1).unwrap_or_else(|| panic!("the line has a kind: {line}"));
    rest.chars().take_while(|c| *c != '"').collect()
}

/// What the list of the window keeps at row `row`, as the Thread's own function says it (`ChatView::row_kind`).
fn kind_of_row(opened: &Opened, cx: &mut TestAppContext, row: usize) -> &'static str {
    cx.update(|cx| opened.view.read(cx).row_kind(row, cx))
}

/// How many places the reader is taken to: what the places meet depends on the heights of the rows over the end (the first fourteen met three kinds and then two, as the answers and the
/// live line changed their heights), so the walk is long enough to meet three kinds of a Thread of this length whatever those heights are.
const PLACES: usize = 40;

#[gpui_kit::test]
fn a_jump_that_no_hand_made_says_the_kind_of_the_row_that_it_was_at_beside_the_number_of_the_row(cx: &mut TestAppContext) {
    let _front = Front::told();
    let opened = open_the_thread(cx, BIG, Vec::new());
    let mut seen: Vec<String> = Vec::new();
    for place in 0..PLACES {
        // The reader goes up by some screens at a time, so that the row at his top is of one kind and then of another.
        for _ in 0..20 {
            send(&opened, cx, pad(PAD * 3.0));
            opened.frame(cx);
        }
        let before = scroll_jumps::told_here().len();
        cx.update(|cx| opened.view.read(cx).list.clone().update(cx, |list, _| list.stand_in_jump(40.0, "stand-in")));
        opened.frame(cx);
        let lines = scroll_jumps::told_here();
        assert_eq!(lines.len(), before + 1, "place {place}: one line for the one frame: {lines:?}");
        let line = lines.last().expect("a line");
        let row = number_after(line, r#""row":"#);
        let want = kind_of_row(&opened, cx, row);
        assert!(line.contains(&format!(r#""row":{row},"kind":"{want}","#)), "place {place}: the kind of row {row} is told beside its number, as {want}: {line}");
        assert!(scroll_jumps::KINDS.contains(&kind_in(line).as_str()), "place {place}: the kind is a word of the table {:?}: {line}", scroll_jumps::KINDS);
        seen.push(kind_in(line));
        // The frames after it, with the hand still, tell nothing more.
        opened.frame(cx);
        assert_eq!(scroll_jumps::told_here().len(), before + 1, "place {place}: a page that stands still is not a jump");
    }
    seen.sort();
    seen.dedup();
    eprintln!("kinds told in {PLACES} places: {seen:?}");
    assert!(seen.len() >= 3, "the kind follows the row, and is not one word for every row: {seen:?}");
    assert!(!seen.contains(&"other".to_string()), "every row of this Thread is of a kind of the table: {seen:?}");
}
