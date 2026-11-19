//! A card that says the agent has no native way on Windows said `Needs WSL on Windows: it has no native way there.` without asking whether WSL is there. It is said where no distribution is listed
//! and not where one is. What `wsl.exe -l -q` printed is read by a function that is given the bytes, so that every system reads the same ones: the program writes UTF-16 (little-endian, with
//! or without a mark), and a computer that has no WSL gets a message in the same coding in the place of a list.

use super::windows::{OnWindows, wsl_distributions};

const NEEDS_WSL: &str = "Needs WSL on Windows: it has no native way there.";

fn utf16(text: &str, mark: bool) -> Vec<u8> {
    let mut bytes = if mark { vec![0xFF, 0xFE] } else { Vec::new() };
    bytes.extend(text.encode_utf16().flat_map(u16::to_le_bytes));
    bytes
}

#[test]
fn the_message_of_a_computer_that_has_no_wsl_lists_no_distribution_in_any_of_its_codings() {
    for message in [
        "Windows Subsystem for Linux has no installed distributions.\r\nYou can resolve this by installing a distribution with the instructions below:\r\n\r\nUse 'wsl.exe --list --online' to list available distributions\r\nand 'wsl.exe --install <Distro>' to install.\r\n",
        "The Windows Subsystem for Linux optional component is not enabled. Please enable it and try again.\r\nSee https://aka.ms/wslinstall for details.\r\n",
    ] {
        assert!(wsl_distributions(&utf16(message, false)).is_empty(), "UTF-16 as the program writes it: {message:?}");
        assert!(wsl_distributions(&utf16(message, true)).is_empty(), "with a mark: {message:?}");
        assert!(wsl_distributions(message.as_bytes()).is_empty(), "in UTF-8: {message:?}");
    }
}

#[test]
fn nothing_printed_and_lines_with_nothing_on_them_list_no_distribution() {
    for printed in [Vec::new(), utf16("", true), utf16("\r\n\r\n", false), b"\r\n  \r\n".to_vec(), vec![0xFF, 0xFE], vec![0xFF, 0xFE, b'U'], vec![0, 0, 0]] {
        assert!(wsl_distributions(&printed).is_empty(), "{printed:?}");
    }
}

#[test]
fn a_name_is_read_with_the_mark_of_its_coding_the_mark_of_the_default_and_the_blanks_around_it() {
    assert_eq!(wsl_distributions(&utf16("Ubuntu\r\n", true)), ["Ubuntu"], "one name, with the mark of UTF-16");
    assert_eq!(wsl_distributions(&utf16("Ubuntu\r\nDebian\r\n", false)), ["Ubuntu", "Debian"], "two, as `wsl.exe` writes them: no mark");
    assert_eq!(wsl_distributions(&utf16("  Ubuntu-22.04 (Default)\r\nopenSUSE-Leap-15.5\r\n\r\n", false)), ["Ubuntu-22.04", "openSUSE-Leap-15.5"], "the mark of the one that starts with no name");
    assert_eq!(wsl_distributions(b"Ubuntu\nDebian"), ["Ubuntu", "Debian"], "UTF-8 (WSL_UTF8=1), with no end to the last line");
    assert_eq!(wsl_distributions(b"\xEF\xBB\xBFUbuntu (Default)\r\n"), ["Ubuntu"], "UTF-8 with its mark");
    assert_eq!(wsl_distributions(&utf16("\u{424}\u{435}\u{434}\u{43e}\u{440}\u{430}\r\n", true)), ["\u{424}\u{435}\u{434}\u{43e}\u{440}\u{430}"], "a name in other letters");
}

#[test]
fn the_card_says_it_needs_wsl_where_no_distribution_is_listed_and_says_nothing_where_one_is() {
    let card = OnWindows::NEEDS_WSL;
    assert_eq!(card.words_when(false), Some(NEEDS_WSL), "none listed");
    assert_eq!(card.words_when(true), None, "one listed: the card has nothing to add to what the row says everywhere");
    // The other cards have their words whatever is listed: WSL is no part of what they say.
    for listed in [false, true] {
        assert_eq!(OnWindows::UNKNOWN.words_when(listed), None);
        assert_eq!(OnWindows::NATIVE.words_when(listed), None);
        let look = OnWindows { install_words: Some("Look there."), ..OnWindows::NATIVE };
        assert_eq!(look.words_when(listed), Some("Look there."));
    }
}
