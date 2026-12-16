//! A card that says the agent has no native way on Windows said `Needs WSL on Windows: it has no native way there.` without asking whether WSL is there. It is said where no distribution is listed
//! and not where one is. What `wsl.exe -l -q` printed is read by a function that is given the bytes, so that every system reads the same ones: the program writes UTF-16 (little-endian, with
//! or without a mark), and a computer that has no WSL gets a message in the same coding in the place of a list.

use super::windows::{Listed, OnWindows, wsl_distributions};
use crate::testkit::slack_for;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, Instant};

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
fn a_list_with_no_mark_is_read_whatever_letters_its_first_name_is_written_in() {
    // `wsl.exe` writes UTF-16 with no mark, and the name that stands first (the one that starts with no name) may be in any alphabet: the first unit of such a name has no zero byte in it.
    let fedora = "\u{424}\u{435}\u{434}\u{43e}\u{440}\u{430}";
    let japanese = "\u{65e5}\u{672c}\u{8a9e}";
    assert_eq!(wsl_distributions(&utf16(&format!("{fedora}\r\nUbuntu\r\n"), false)), [fedora, "Ubuntu"]);
    assert_eq!(wsl_distributions(&utf16(&format!("{japanese} (Default)\r\nDebian\r\n"), false)), [japanese, "Debian"]);
    assert_eq!(wsl_distributions(&utf16("\u{100}bc\r\nUbuntu\r\n", false)), ["\u{100}bc", "Ubuntu"], "a first unit that has the zero byte first");
    assert_eq!(wsl_distributions(&utf16(&format!("{fedora}\r\n"), false)), [fedora], "one name");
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

/// The first card that needs WSL which is read asks `wsl.exe` (`wsl_listed`), and a card is read on the thread of the window: the program of a WSL that is stopped, or half installed, takes long to answer or never
/// does. The `wsl.exe` here never answers (a channel that nobody sends on), and the cards are read on a thread of the test that is waited for a moment: a read that waited for the program would never come back.
#[test]
fn a_card_that_needs_wsl_is_read_while_wsl_exe_has_not_answered_and_says_so_when_it_answers_none() {
    static LISTED: Listed = Listed::new();
    static ASKED: AtomicUsize = AtomicUsize::new(0);
    static TOLD: AtomicUsize = AtomicUsize::new(0);
    fn told() {
        TOLD.fetch_add(1, Ordering::SeqCst);
    }
    let (release, held) = mpsc::channel::<()>();
    let held = Arc::new(Mutex::new(held));
    let (back, came) = mpsc::channel::<Vec<bool>>();
    std::thread::spawn(move || {
        let reads: Vec<bool> = (0..20)
            .map(|_| {
                let held = held.clone();
                LISTED.read(
                    move || {
                        ASKED.fetch_add(1, Ordering::SeqCst);
                        let _ = held.lock().expect("the stand-in is asked once").recv();
                        false
                    },
                    told,
                )
            })
            .collect();
        let _ = back.send(reads);
    });
    let reads = came.recv_timeout(slack_for(Duration::from_secs(2)));
    // `wsl.exe` answers now, and no distribution is listed: whatever waits for it is let go.
    drop(release);
    let reads = reads.expect("twenty reads of a card came back while wsl.exe had not answered");
    assert!(reads.iter().all(|listed| *listed), "until the program answers the card says nothing of WSL, as it does where a distribution is listed: {reads:?}");
    assert_eq!(OnWindows::NEEDS_WSL.words_when(reads[0]), None);
    let until = Instant::now() + slack_for(Duration::from_secs(10));
    while TOLD.load(Ordering::SeqCst) == 0 {
        assert!(Instant::now() < until, "the windows were never told that wsl.exe answered");
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_eq!((LISTED.known(), ASKED.load(Ordering::SeqCst), TOLD.load(Ordering::SeqCst)), (Some(false), 1, 1), "asked once for the session, and the windows told once that what they drew is out of date");
    assert_eq!(OnWindows::NEEDS_WSL.words_when(LISTED.read(|| true, told)), Some(NEEDS_WSL), "the next card says that it needs WSL");
}

#[test]
fn a_computer_that_lists_a_distribution_is_asked_once_and_the_windows_have_nothing_to_draw_again() {
    static LISTED: Listed = Listed::new();
    static ASKED: AtomicUsize = AtomicUsize::new(0);
    static TOLD: AtomicUsize = AtomicUsize::new(0);
    fn told() {
        TOLD.fetch_add(1, Ordering::SeqCst);
    }
    let first = LISTED.read(
        || {
            ASKED.fetch_add(1, Ordering::SeqCst);
            true
        },
        told,
    );
    let until = Instant::now() + slack_for(Duration::from_secs(10));
    while LISTED.known().is_none() {
        assert!(Instant::now() < until, "wsl.exe never answered");
        std::thread::sleep(Duration::from_millis(10));
    }
    let later: Vec<bool> = (0..20)
        .map(|_| {
            LISTED.read(
                || {
                    ASKED.fetch_add(1, Ordering::SeqCst);
                    false
                },
                told,
            )
        })
        .collect();
    assert!(first && later.iter().all(|listed| *listed), "a distribution is listed, and a card says nothing of WSL: {first} {later:?}");
    assert_eq!((ASKED.load(Ordering::SeqCst), TOLD.load(Ordering::SeqCst)), (1, 0), "asked once for the session, and what was drawn is not out of date");
}
