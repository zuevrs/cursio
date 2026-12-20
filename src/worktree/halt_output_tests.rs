//! What a step that failed said is read for the card as text (`halt::output_of`), on every system. A program of Windows prints on a console in the OEM page of the computer (866 on a Russian one), which
//! is not UTF-8, and the log that holds it begins with a line that Cursio wrote in UTF-8; a program that prints UTF-8 (git, node) is read as it is, and a read of the end of a long log that begins in
//! the middle of a letter harms the line that it cut and no other. Where the page of the computer is not one that has the letters, nothing is said of them.

use super::halt::{OUTPUT_LINES, OUTPUT_WIDTH, output_of};
use super::*;
use crate::testkit::scratch::Scratch;

/// "сбой установки" as the OEM page 866 has it, and its first word alone.
const RUSSIAN_866: &[u8] = b"\xe1\xa1\xae\xa9 \xe3\xe1\xe2\xa0\xad\xae\xa2\xaa\xa8";
const WORD_866: &[u8] = b"\xe1\xa1\xae\xa9";

/// Whether this computer reads bytes as the page 866, as a Russian Windows does: what a program printed there is the letters. Where it does not, those bytes have no letters to be read as.
fn reads_866() -> bool {
    crate::acp::program_text(WORD_866) == "сбой"
}

#[test]
fn what_a_program_printed_in_the_page_of_the_computer_is_shown_as_its_letters_beside_the_line_of_the_command() {
    let scratch = Scratch::new("output-page");
    let log = scratch.create().join("cursio-setup.log");
    // As the log of a setup is written: the line of the command in UTF-8, with its own letters in it, and then what the program printed, with the line ends of a program of Windows.
    let mut bytes = "$ установить\r\n".as_bytes().to_vec();
    bytes.extend_from_slice(RUSSIAN_866);
    bytes.extend_from_slice(b"\r\nerror: exit 3\r\n");
    fs::write(&log, bytes).unwrap();

    let shown = output_of(&log, OUTPUT_LINES, OUTPUT_WIDTH);
    assert_eq!(shown.len(), 2, "the line of the command is left out, and the two that the program printed are there: {shown:?}");
    assert_eq!(shown[1], "error: exit 3");
    if reads_866() {
        assert_eq!(shown[0], "сбой установки");
    } else {
        assert!(!shown[0].is_empty(), "a computer of another page says what it can: {shown:?}");
    }
}

#[test]
fn a_read_that_begins_in_the_middle_of_a_letter_harms_only_the_line_it_cut() {
    let scratch = Scratch::new("output-cut");
    let log = scratch.create().join("cursio-setup.log");
    // A log of UTF-8 that is much longer than the end that is read, with letters of two bytes at every place of every line: the lines are of one length, and each length is cut at another place, so that
    // the read begins inside a letter for some of them.
    for letters in 25..40 {
        let word = "я".repeat(letters);
        let lines = format!("{word}\n").repeat(1200);
        fs::write(&log, format!("$ build\n{lines}")).unwrap();
        let shown = output_of(&log, OUTPUT_LINES, OUTPUT_WIDTH);
        assert_eq!(shown, vec![word; OUTPUT_LINES], "lines of {letters} letters");
    }
}
