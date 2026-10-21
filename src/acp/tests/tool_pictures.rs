//! The address of a picture that a tool gave back, as the line of its card: whole, whatever its length, so that the window can draw the picture.

use super::*;

/// A call of a tool that ended with these lines of words, as the content of its last update.
fn said_by_a_tool(lines: &str) -> Vec<Detail> {
    let content = [json!({"type": "content", "content": {"type": "text", "text": lines}})];
    super::super::transcript::details_of(&content, false)
}

#[test]
fn the_address_of_a_kept_picture_is_one_whole_line_however_long_the_path_to_it_is_and_the_words_around_it_are_still_cut() {
    // A `$TMPDIR` of 100 characters and a hash make an address of more than the 160 characters that a line of a card has.
    let folder = "a-folder-with-a-long-name/".repeat(5);
    let address = format!("![image](file:///{folder}cursio-images/image-0123456789abcdef.png)");
    assert!(address.chars().count() > 160, "the address is longer than a line is: {}", address.chars().count());
    let words = "w".repeat(400);
    let details = said_by_a_tool(&format!("window 12, 720x450\n{address}\n{words}"));
    assert_eq!(details.len(), 3, "{details:?}");
    assert_eq!(details[0], Detail::Output("window 12, 720x450".into()));
    assert_eq!(details[1], Detail::Output(address), "the address is not cut: with it cut the card has no picture and a line that begins `![image](file:///`");
    let Detail::Output(cut) = &details[2] else { panic!("{details:?}") };
    assert!(cut.chars().count() == 160 && cut.ends_with('\u{2026}'), "words are cut to a line: {}", cut.chars().count());
}

#[test]
fn a_long_line_that_is_not_the_address_of_a_picture_is_cut_whatever_it_begins_with() {
    let like = |tail: &str| format!("![image](file:///{}{tail}", "x".repeat(300));
    // Words after it, a space in it, no end to it, and a link that is no file: none of these is the address of a kept picture.
    for line in [format!("{} and a word more", like(")")), like(" )"), like(""), format!("![image](https://example.com/{})", "x".repeat(300))] {
        let details = said_by_a_tool(&line);
        let [Detail::Output(kept)] = details.as_slice() else { panic!("{details:?}") };
        assert!(kept.chars().count() == 160 && kept.ends_with('\u{2026}'), "{line:.60}: cut to {}", kept.chars().count());
    }
    // And a path that is past any path (more than 4,096 bytes) is not one that was kept: it is a line of words, and is cut as they are.
    let absurd = format!("![image](file:///{})", "y".repeat(5000));
    let details = said_by_a_tool(&absurd);
    let [Detail::Output(kept)] = details.as_slice() else { panic!("{details:?}") };
    assert!(kept.chars().count() == 160 && kept.ends_with('\u{2026}'), "cut as words are: {}", kept.chars().count());
}
