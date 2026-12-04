//! The words that ssh and a far end print in letters that are not ASCII (b5382). ssh writes a name or a path with such letters in a line of its own as octal escapes
//! (`\320\237` for a letter that UTF-8 has in two bytes), and a far Windows prints in the code page of its console (866 on a Russian one, 1251 for a program that is
//! not a console's own), which is not UTF-8: read as UTF-8 the first was shown as digits and the second as replacement characters.

use super::*;

/// The sentence of a Russian Windows, and its bytes in the two code pages that a Russian PC has: the OEM page 866 (the console) and the ANSI page 1251.
pub(super) const RUSSIAN: &str = "Системе не удается найти указанный путь.";
pub(super) const IN_866: &[u8] = b"\x91\xa8\xe1\xe2\xa5\xac\xa5 \xad\xa5 \xe3\xa4\xa0\xa5\xe2\xe1\xef \xad\xa0\xa9\xe2\xa8 \xe3\xaa\xa0\xa7\xa0\xad\xad\xeb\xa9 \xaf\xe3\xe2\xec.";
pub(super) const IN_1251: &[u8] = b"\xd1\xe8\xf1\xf2\xe5\xec\xe5 \xed\xe5 \xf3\xe4\xe0\xe5\xf2\xf1\xff \xed\xe0\xe9\xf2\xe8 \xf3\xea\xe0\xe7\xe0\xed\xed\xfb\xe9 \xef\xf3\xf2\xfc.";

#[test]
fn the_octal_that_ssh_writes_for_the_letters_of_its_own_lines_is_the_letters_in_what_a_person_is_told() {
    // As OpenSSH of Windows says it of a key under a folder named in Russian: the backslashes of the path twice, each byte of the letters as `\ooo`.
    let said = r"Warning: Identity file C:\\Users\\\320\237\321\200\320\270\320\262\320\265\321\202\\.ssh\\id_ed25519 not accessible: No such file or directory.";
    let told = explain(said, "devbox");
    assert!(told.contains(r"C:\\Users\\Привет\\.ssh\\id_ed25519"), "{told}");
    assert!(!told.contains(r"\320"), "{told}");
    // What is no letter of UTF-8 is left as ssh wrote it: a backslash that is its own and the digits after it, a byte alone, bytes that are cut, and the bytes of a control character
    // (an escape written in octal stays digits: it is no escape).
    for kept in [r"a\\320b", r"\320", r"\320 and \237", r"\321x", r"\033[31mred", r"\0", r"\400", "trailing \\"] {
        assert_eq!(without_octal_escapes(kept), kept);
    }
    assert_eq!(without_octal_escapes(r"cut \320\237\321 here"), r"cut П\321 here");
    assert_eq!(without_octal_escapes(r"\\\320\237"), r"\\П");
    assert_eq!(without_octal_escapes("nothing to read"), "nothing to read");
    // The bytes of a mark that rewrites the line (the C1 control that begins an escape sequence) are letters of UTF-8, and what a window or a terminal is given has none.
    let marked = explain(r"x: \302\2331;31mred", "devbox");
    assert!(!marked.chars().any(|ch| ch.is_control() && ch != '\n'), "{marked:?}");
}

#[test]
fn what_a_far_end_printed_in_a_console_page_is_read_in_the_page_of_this_console_and_what_is_utf8_stays_so() {
    assert_eq!(far_text(RUSSIAN.as_bytes()), RUSSIAN);
    assert_eq!(far_text(b"plain words\r\n"), "plain words\r\n");
    for (page, bytes) in [(866, IN_866), (1251, IN_1251)] {
        let told = far_text(bytes);
        if cfg!(windows) {
            assert!(!told.contains('\u{fffd}'), "the bytes of page {page} are letters of the console's page: {told:?}");
        } else {
            assert_eq!(told, String::from_utf8_lossy(bytes), "where there is no console page the bytes that are no text are as `from_utf8_lossy` has them");
        }
    }
    // Where the console page of this PC is the page of the bytes they are the sentence (a Russian PC has 866: the other bytes are letters of it, and no sentence).
    if cfg!(windows) {
        assert_eq!(far_text(IN_866) == RUSSIAN, oem_page() == 866, "the page of this PC is {}", oem_page());
        assert_eq!(far_text(IN_1251) == RUSSIAN, oem_page() == 1251, "the page of this PC is {}", oem_page());
    }
}

/// The OEM code page of this PC: the one that the console programs of Windows print in.
#[cfg(windows)]
fn oem_page() -> u32 {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetOEMCP() -> u32;
    }
    // SAFETY: the call takes nothing and says the number of a setting of the system.
    unsafe { GetOEMCP() }
}

#[cfg(not(windows))]
fn oem_page() -> u32 {
    0
}
