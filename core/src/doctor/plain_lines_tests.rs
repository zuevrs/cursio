//! What `cursio doctor` prints is read by a terminal. The name and the host of a Computer are what the config holds, a file that a person may have had from anywhere, and are printed in
//! the line of that Computer: an escape in them sets the title of the window or clears its screen, a mark that turns the text round makes the end of the line read as its beginning, and a
//! line break ends the line before its words are said.

use super::tests::facts;
use super::*;

#[test]
fn a_computer_whose_name_or_host_has_a_mark_in_it_that_a_terminal_reads_is_printed_without_it() {
    let mut facts = facts();
    facts.machines = vec![
        MachineFacts { name: "dev\u{1b}]0;a title\u{7}box\u{202e}\nnext".into(), host: "me@\u{9b}31mdev\tbox\r\n".into(), reached: None },
        MachineFacts { name: "plain".into(), host: "me@plain".into(), reached: Some(Ok(())) },
    ];
    let (text, _) = render(&lines(&facts));
    let marks: Vec<char> = text.chars().filter(|ch| (ch.is_control() && *ch != '\n') || crate::wire::is_turning(*ch)).collect();
    assert!(marks.is_empty(), "{text:?}");
    // The words stay (a line break and a tab are a space), the words of a sequence that a terminal acts on go with it, and each Computer is one line: the one that has none of it in its name is
    // printed as it was.
    assert_eq!(text.lines().filter(|line| line.contains(" machine ")).count(), 2, "{text:?}");
    assert!(text.contains("machine devbox next") && text.contains("me@dev box"), "{text:?}");
    assert!(!text.contains("a title") && !text.contains("31m"), "{text:?}");
    assert!(text.contains("machine plain") && text.contains("me@plain: reached"), "{text:?}");
}
