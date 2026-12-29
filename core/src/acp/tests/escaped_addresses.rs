//! The address that every agent but Gemini CLI is given for an attached file (`wire::escaped_file_uri`), read the way that an ordinary reader of addresses reads it (a browser's `new URL`, Node's
//! `fileURLToPath`), for paths that are written here as text and that no disk has: a volume of Windows that has no letter, a share of a network, the tree of the devices. No such path is opened, asked about or
//! listed; the strings are only text, and the reader below is the URL standard's own reading of an address of a file on Windows.
//!
//! What is pinned is the rule: an address is given only for a path that it tells as it is, and for any other path the file goes in words (`wire::link_block`). A fact of Windows is a test of Windows; what a Unix
//! does with the same marks is the last test.

use crate::acp::wire::{escaped_file_uri, file_uri};
use std::path::Path;

/// The text that the `%XX` of `text` say, or None where a `%` has no two digits after it or the bytes are not text.
#[cfg(windows)]
fn decoded(text: &str) -> Option<String> {
    let bytes = text.as_bytes();
    let (mut out, mut at) = (Vec::new(), 0);
    while at < bytes.len() {
        if bytes[at] == b'%' {
            out.push(u8::from_str_radix(std::str::from_utf8(bytes.get(at + 1..at + 3)?).ok()?, 16).ok()?);
            at += 3;
        } else {
            out.push(bytes[at]);
            at += 1;
        }
    }
    String::from_utf8(out).ok()
}

/// What a reader of addresses that follows the URL standard makes of `address` on Windows (Node's `fileURLToPath` with `windows: true`): the path of a drive for an address with no host and a drive after its first
/// slash, the path of a share for an address with a host (a computer's name has no case), and none for what is neither. The host is a computer: a path that is read from an address whose host the path did not have is a file of
/// another computer.
#[cfg(windows)]
fn read_on_windows(address: &str) -> Option<String> {
    let rest = address.strip_prefix("file://")?;
    let (host, path) = rest.split_at(rest.find('/').unwrap_or(rest.len()));
    let path = decoded(path)?;
    if host.is_empty() {
        let drive = path.strip_prefix('/')?;
        let told = matches!(drive.as_bytes(), [letter, b':', rest @ ..] if letter.is_ascii_alphabetic() && rest.first().is_none_or(|next| *next == b'/'));
        return told.then(|| drive.replace('/', "\\"));
    }
    Some(format!("\\\\{}{}", decoded(host)?.to_ascii_lowercase(), path.replace('/', "\\")))
}

/// A volume that has no letter, as the long prefix names it, which is no place that an address can say.
#[cfg(windows)]
const VOLUME: &str = r"\\?\Volume{01234567-89ab-cdef-0123-456789abcdef}";

#[cfg(windows)]
#[test]
fn a_path_that_an_address_tells_is_read_back_by_an_ordinary_reader_as_the_file_that_it_is() {
    let check = |given: &str, got: &str| {
        let address = escaped_file_uri(Path::new(given)).unwrap_or_else(|| panic!("{given}: an address is told"));
        assert_eq!(read_on_windows(&address).as_deref(), Some(got), "{given} -> {address}");
    };
    // A drive, in either case of its letter, and with the slashes that Windows takes for each other.
    check(r"C:\work\a.png", r"C:\work\a.png");
    check(r"c:\work\a.png", r"c:\work\a.png");
    check(r"C:\", r"C:\");
    check(r"C:\work/mixed\a.png", r"C:\work\mixed\a.png");
    // The long prefix of a path whose links were followed is left off where a drive follows it.
    check(r"\\?\C:\work\a.png", r"C:\work\a.png");
    check(r"\\?\c:\work\a.png", r"c:\work\a.png");
    // A share of a network is a computer's name and the rest of the path; the name has no case, the rest keeps its own.
    check(r"\\server\share\a.png", r"\\server\share\a.png");
    check(r"\\SERVER\Share\a.png", r"\\server\Share\a.png");
    check(r"\\?\UNC\server\share\a.png", r"\\server\share\a.png");
    check(r"\\?\unc\server\share\a.png", r"\\server\share\a.png");
    check(r"\\192.168.0.7\d$\a.png", r"\\192.168.0.7\d$\a.png");
    check(r"\\wsl$\Ubuntu\home\me\a.txt", r"\\wsl$\Ubuntu\home\me\a.txt");
    // Names of every kind: letters beyond ASCII, a space, a percent, and the marks that an address reads.
    for name in ["notes \u{e9} \u{43e} \u{65e5}\u{672c} \u{1f600}.txt", "100% done %20 %C3%A9.txt", "#1 [v2] {x} (y) a&b=c+d,e;f@g!h$i'j^k`l~m.txt", "a.b.c.tar.gz"] {
        check(&format!("C:\\work\\my app\\{name}"), &format!("C:\\work\\my app\\{name}"));
        check(&format!("\\\\?\\C:\\work\\my app\\{name}"), &format!("C:\\work\\my app\\{name}"));
        check(&format!("\\\\server\\my share\\{name}"), &format!("\\\\server\\my share\\{name}"));
    }
    // A path of more than 259 letters, which only a reader that is not the old one of Windows can open, is told as it is as well.
    let long = format!(r"C:\{}\a.png", "x".repeat(300));
    check(&long, &long);
}

#[cfg(windows)]
#[test]
fn the_address_of_a_path_of_windows_is_written_in_the_form_that_a_reader_of_addresses_looks_for() {
    let said = |path: &str| escaped_file_uri(Path::new(path));
    assert_eq!(said("C:\\work\\my app\\\u{e9}.png").as_deref(), Some("file:///C:/work/my%20app/%C3%A9.png"), "a slash for each backslash, one more before the drive, and its colon as it is");
    assert_eq!(said(r"\\?\C:\work\a.png").as_deref(), Some("file:///C:/work/a.png"), "the long prefix is not part of the address");
    assert_eq!(said(r"\\server\share\a b.png").as_deref(), Some("file://server/share/a%20b.png"), "the share's computer is the host");
    assert_eq!(said(r"\\?\UNC\server\share\a.png").as_deref(), Some("file://server/share/a.png"));
    assert_eq!(said(r"C:\work\\a.png").as_deref(), Some("file:///C:/work//a.png"), "a separator that is doubled is not cleaned away: the system that opens the path cleans it as it did before");
    assert_eq!(said(r"C:\work\..\a.png").as_deref(), Some("file:///C:/work/../a.png"), "a place that the system resolves for whoever opens the path is left as it was said");
    assert_eq!(said(r"C:\work\").as_deref(), Some("file:///C:/work/"));
}

#[cfg(windows)]
#[test]
fn the_spellings_of_one_path_that_the_system_reads_alike_are_one_address_and_the_letter_of_a_drive_stays_as_it_was_given() {
    let said = |path: &str| escaped_file_uri(Path::new(path)).unwrap_or_else(|| panic!("{path}: an address is told"));
    assert_eq!(said(r"C:\work\a.png"), said(r"\\?\C:\work\a.png"));
    assert_eq!(said(r"C:\work\mixed\a.png"), said(r"C:\work/mixed\a.png"));
    assert_eq!(said(r"\\server\share\a.png"), said(r"\\?\UNC\server\share\a.png"));
    assert_eq!(said(r"\\server\share\a.png"), said(r"\\?\unc\server\share\a.png"));
    // The two cases of a drive's letter are two spellings of one drive. The address says it as it was given and no more: it is not for the engine to say which folder the agent takes the two to be.
    assert_eq!(said(r"c:\work\a.png"), "file:///c:/work/a.png");
    assert_eq!(said(r"C:\work\a.png"), "file:///C:/work/a.png");
    assert_ne!(said(r"c:\work\a.png"), said(r"C:\work\a.png"));
}

/// The paths that no address tells as they are: written as an address, a reader would be sent to a computer that is not there (a volume's name, the name of the tree of the devices, a pipe's), or to another file than the one that
/// was attached (a name that only the long prefix keeps as it is: with it left off the system cleans a dot or a space off the end of a name and resolves `.` and `..`).
#[cfg(windows)]
fn untold() -> Vec<String> {
    let mut paths: Vec<String> = [
        r"\\?\Volume{01234567-89ab-cdef-0123-456789abcdef}\work\a.txt",
        r"\\?\volume{01234567-89ab-cdef-0123-456789abcdef}\work\a.txt",
        r"\\?\Volume{01234567-89ab-cdef-0123-456789abcdef}\",
        r"\\?\Volume{01234567-89ab-cdef-0123-456789abcdef}",
        r"\\?\GLOBALROOT\Device\HarddiskVolume3\a.txt",
        r"\\?\pipe\x",
        r"\\?\",
        r"\\?",
        r"\\.\C:\work\a.txt",
        r"\\.\Volume{01234567-89ab-cdef-0123-456789abcdef}\work\a.txt",
        r"\\.\pipe\x",
        r"\\.\PhysicalDrive0",
        r"\\.",
        r"\??\C:\work\a.txt",
        r"\??\UNC\server\share\a.txt",
        r"\\?\C:\work\ends in a dot.",
        r"\\?\C:\work\ends in a space \a.txt",
        r"\\?\C:\work\..\a.txt",
        r"\\?\C:\work\.\a.txt",
        r"\\?\UNC\server\share\dir.\a.txt",
        r"\\?\UNC\server\share\dir \a.txt",
    ]
    .iter()
    .map(|path| path.to_string())
    .collect();
    paths.push(format!("{VOLUME}\\\u{414}\u{43e}\u{43a}\u{443}\u{43c}\u{435}\u{43d}\u{442}\u{44b}\\\u{43e}\u{442}\u{447}\u{451}\u{442}.txt"));
    paths
}

#[cfg(windows)]
#[test]
fn a_path_that_no_address_tells_has_none_and_is_never_given_the_address_of_a_computer_that_is_not_there() {
    for path in untold() {
        assert_eq!(escaped_file_uri(Path::new(&path)), None, "{path}");
        // The form that the places that are Cursio's own use says the same as an empty address, and never as another one.
        assert_eq!(file_uri(Path::new(&path)), "", "{path}");
    }
}

#[cfg(windows)]
#[test]
fn a_name_that_is_not_text_has_no_address_and_is_not_given_the_address_of_the_name_that_a_replacement_of_its_letters_makes() {
    use std::os::windows::ffi::OsStringExt;
    // Windows lets a name hold a half of a pair of the letters that it is written in; no text says it, and a character that stands in its place names another file.
    let name = std::ffi::OsString::from_wide(&[u16::from(b'C'), u16::from(b':'), u16::from(b'\\'), u16::from(b'a'), 0xD800, u16::from(b'.'), u16::from(b't')]);
    assert!(Path::new(&name).to_str().is_none());
    assert_eq!(escaped_file_uri(Path::new(&name)), None);
    assert_eq!(file_uri(Path::new(&name)), "");
}

/// The part of a path before a mark, and of its address before what the mark is written as.
fn root_and_head() -> (&'static str, &'static str) {
    if cfg!(windows) { (r"C:\w\", "file:///C:/w/") } else { ("/w/", "file:///w/") }
}

#[test]
fn each_mark_of_a_name_that_a_reader_would_take_for_more_than_a_name_is_written_as_its_bytes_and_a_dash_a_dot_and_a_tilde_stay() {
    let (root, head) = root_and_head();
    let escaped = [
        (' ', "%20"),
        ('!', "%21"),
        ('#', "%23"),
        ('$', "%24"),
        ('%', "%25"),
        ('&', "%26"),
        ('\'', "%27"),
        ('(', "%28"),
        (')', "%29"),
        ('+', "%2B"),
        (',', "%2C"),
        (';', "%3B"),
        ('=', "%3D"),
        ('@', "%40"),
        ('[', "%5B"),
        (']', "%5D"),
        ('^', "%5E"),
        ('`', "%60"),
        ('{', "%7B"),
        ('}', "%7D"),
        ('\u{e9}', "%C3%A9"),
        ('\u{43e}', "%D0%BE"),
        ('\u{65e5}', "%E6%97%A5"),
        ('\u{1f600}', "%F0%9F%98%80"),
    ];
    for (mark, bytes) in escaped {
        let path = format!("{root}a{mark}b.txt");
        assert_eq!(escaped_file_uri(Path::new(&path)), Some(format!("{head}a{bytes}b.txt")), "{mark:?}");
        assert_eq!(file_uri(Path::new(&path)), format!("{head}a{bytes}b.txt"), "{mark:?}");
    }
    for mark in ['-', '_', '.', '~'] {
        let path = format!("{root}a{mark}b.txt");
        assert_eq!(escaped_file_uri(Path::new(&path)), Some(format!("{head}a{mark}b.txt")), "{mark:?}");
    }
}

#[test]
fn a_name_is_written_as_it_was_given_and_two_spellings_of_one_letter_are_two_addresses() {
    // A letter with an accent as one character, and as the letter and the mark after it: the system takes them for two names, and the engine does not make them one.
    let (root, head) = root_and_head();
    assert_eq!(escaped_file_uri(Path::new(&format!("{root}caf\u{e9}.txt"))), Some(format!("{head}caf%C3%A9.txt")));
    assert_eq!(escaped_file_uri(Path::new(&format!("{root}cafe\u{301}.txt"))), Some(format!("{head}cafe%CC%81.txt")));
    // The case of a letter is kept as it was given, in a name, and in the name of a folder.
    assert_eq!(escaped_file_uri(Path::new(&format!("{root}Notes.TXT"))), Some(format!("{head}Notes.TXT")));
    assert_eq!(escaped_file_uri(Path::new(&format!("{root}notes.txt"))), Some(format!("{head}notes.txt")));
}

#[cfg(unix)]
#[test]
fn every_path_of_a_unix_has_an_address_that_is_its_bytes_and_a_fact_of_windows_is_only_a_name_there() {
    use std::os::unix::ffi::OsStrExt;
    let said = |path: &[u8]| escaped_file_uri(Path::new(std::ffi::OsStr::from_bytes(path)));
    assert_eq!(said(b"/work/my app/\xc3\xa9.png").as_deref(), Some("file:///work/my%20app/%C3%A9.png"));
    assert_eq!(said(b"/work/\xff\xfe.txt").as_deref(), Some("file:///work/%FF%FE.txt"), "a name that is not text is its bytes, and that is told");
    assert_eq!(said(b"/work/\\\\?\\Volume{1}\\a.txt").as_deref(), Some("file:///work/%5C%5C%3F%5CVolume%7B1%7D%5Ca.txt"), "a backslash is a letter of a name, and the long prefix is no prefix");
    assert_eq!(said(b"/work/C:/a.txt").as_deref(), Some("file:///work/C%3A/a.txt"), "a colon after a letter is no drive");
    assert_eq!(file_uri(Path::new("/work/a b.txt")), "file:///work/a%20b.txt");
}
