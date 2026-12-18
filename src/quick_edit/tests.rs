//! What a file is for the quick edit, and how its bytes and its text go into each other: a file that is read and written back unchanged is the same bytes.

use super::*;
use crate::testkit::scratch::fresh;

fn utf16(text: &str, big: bool) -> Vec<u8> {
    let mark: [u8; 2] = if big { [0xFE, 0xFF] } else { [0xFF, 0xFE] };
    let units = text.encode_utf16().flat_map(|unit| if big { unit.to_be_bytes() } else { unit.to_le_bytes() });
    mark.into_iter().chain(units).collect()
}

fn with_mark(text: &str) -> Vec<u8> {
    [&[0xEF, 0xBB, 0xBF][..], text.as_bytes()].concat()
}

/// The files that people have, as bytes.
fn files() -> Vec<(&'static str, Vec<u8>)> {
    vec![
        ("empty", Vec::new()),
        ("one line, no end", b"just a line".to_vec()),
        ("lf", b"a\nb\nc\n".to_vec()),
        ("lf, no last end", b"a\nb\nc".to_vec()),
        ("blank lines at the end", b"a\n\n\n".to_vec()),
        ("crlf", b"a\r\nb\r\nc\r\n".to_vec()),
        ("crlf, no last end", b"a\r\nb\r\nc".to_vec()),
        ("crlf, blank lines at the end", b"a\r\n\r\n".to_vec()),
        ("cr", b"a\rb\rc\r".to_vec()),
        ("mark", with_mark("h\u{e9}llo\nw\u{f6}rld\n")),
        ("mark and crlf", with_mark("h\u{e9}llo\r\nw\u{f6}rld")),
        ("utf16 le", utf16("h\u{e9}llo\r\nw\u{f6}rld\r\n", false)),
        ("utf16 be", utf16("h\u{e9}llo\nw\u{f6}rld", true)),
        ("utf16 with a pair", utf16("a \u{1F600} b\r\n", false)),
        ("utf16 empty", utf16("", false)),
        ("emoji and tabs", "\t\u{1F600}\u{200d}\u{1F469} x\n\ttab\n".as_bytes().to_vec()),
    ]
}

#[test]
fn a_file_that_is_read_and_written_back_unchanged_is_the_same_bytes() {
    for (name, bytes) in files() {
        let read = decode(&bytes).unwrap_or_else(|why| panic!("{name}: {why:?}"));
        assert!(!read.text.contains('\r'), "{name}: the text has LF at every end");
        assert_eq!(encode(&read.text, read.format), bytes, "{name}");
    }
}

#[test]
fn the_format_of_a_file_is_what_it_has() {
    let formats: Vec<(&str, Format)> = files().iter().map(|(name, bytes)| (*name, decode(bytes).unwrap().format)).collect();
    let of = |name: &str| formats.iter().find(|(has, _)| *has == name).unwrap().1;
    assert_eq!(of("lf"), Format { encoding: Encoding::Utf8, newline: Newline::Lf });
    assert_eq!(of("crlf"), Format { encoding: Encoding::Utf8, newline: Newline::Crlf });
    assert_eq!(of("cr"), Format { encoding: Encoding::Utf8, newline: Newline::Cr });
    assert_eq!(of("mark and crlf"), Format { encoding: Encoding::Utf8Mark, newline: Newline::Crlf });
    assert_eq!(of("utf16 le"), Format { encoding: Encoding::Utf16Le, newline: Newline::Crlf });
    assert_eq!(of("utf16 be"), Format { encoding: Encoding::Utf16Be, newline: Newline::Lf });
    // A file with no line end at all has none to keep: it is written with LF if the person adds one.
    assert_eq!(of("one line, no end").newline, Newline::Lf);
}

#[test]
fn the_text_has_lf_and_the_last_line_keeps_its_own_end() {
    assert_eq!(decode(b"a\r\nb").unwrap().text, "a\nb");
    assert_eq!(decode(b"a\r\nb\r\n").unwrap().text, "a\nb\n");
    assert_eq!(decode(b"a\rb\r").unwrap().text, "a\nb\n");
}

#[test]
fn what_a_person_pastes_into_the_text_is_written_with_the_file_s_own_line_ends() {
    let crlf = Format { encoding: Encoding::Utf8, newline: Newline::Crlf };
    // A paste may bring CRLF or a lone CR: neither becomes `\r\r\n` or a line end of a second kind.
    assert_eq!(encode("a\r\nb\rc\nd", crlf), b"a\r\nb\r\nc\r\nd");
    let lf = Format { encoding: Encoding::Utf8, newline: Newline::Lf };
    assert_eq!(encode("a\r\nb\rc\nd", lf), b"a\nb\nc\nd");
    let be = Format { encoding: Encoding::Utf16Be, newline: Newline::Crlf };
    assert_eq!(decode(&encode("x\ny", be)).unwrap(), Decoded { text: "x\ny".into(), format: be });
}

#[test]
fn text_that_is_put_in_comes_back_the_same_in_every_format() {
    let texts = ["", "x", "x\n", "\n\n", "caf\u{e9}\n\u{1F600}\n", "a\tb  \n  c\n", "no end\nlast"];
    for encoding in [Encoding::Utf8, Encoding::Utf8Mark, Encoding::Utf16Le, Encoding::Utf16Be] {
        for newline in [Newline::Lf, Newline::Crlf, Newline::Cr] {
            for text in texts {
                let format = Format { encoding, newline };
                let back = decode(&encode(text, format)).unwrap();
                assert_eq!(back.text, text, "{format:?}");
                assert_eq!(back.format.encoding, encoding);
                // With no line end in it a text says nothing of the kind of line end; with one it says it.
                if text.contains('\n') {
                    assert_eq!(back.format.newline, newline, "{format:?} {text:?}");
                }
            }
        }
    }
}

#[test]
fn bytes_that_are_not_text_are_refused_and_never_cut_or_made_over() {
    let png = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0, 0, 0, 0x0D];
    assert_eq!(decode(&png), Err(Refusal::NotText));
    // A zero in the middle of a text.
    assert_eq!(decode(b"abc\0def"), Err(Refusal::NotText));
    // Latin-1, which is not UTF-8: it would be written back as other bytes.
    assert_eq!(decode(b"caf\xe9\n"), Err(Refusal::NotText));
    // A UTF-8 text cut in the middle of a letter.
    assert_eq!(decode(&"caf\u{e9}".as_bytes()[..4]), Err(Refusal::NotText));
    // UTF-16 with a byte missing, and with half of a pair.
    assert_eq!(decode(&utf16("ab", false)[..5]), Err(Refusal::NotText));
    assert_eq!(decode(&[0xFF, 0xFE, 0x3D, 0xD8]), Err(Refusal::NotText));
    // A zero that a UTF-16 file has for every letter of its ASCII is the text's own, but a zero letter is not.
    assert_eq!(decode(&[0xFF, 0xFE, 0x61, 0x00, 0x00, 0x00]), Err(Refusal::NotText));
}

#[test]
fn line_ends_of_two_kinds_are_refused_for_a_save_would_make_them_one() {
    assert_eq!(decode(b"a\r\nb\nc"), Err(Refusal::MixedEnds));
    assert_eq!(decode(b"a\rb\n"), Err(Refusal::MixedEnds));
    assert_eq!(decode(b"a\rb\r\n"), Err(Refusal::MixedEnds));
}

#[test]
fn what_is_too_big_is_refused_by_its_lines_and_by_its_longest_line() {
    let most = "x\n".repeat(MOST_LINES);
    assert!(decode(most.as_bytes()).is_ok(), "the most lines is allowed, with a last line end");
    assert!(decode(most.trim_end().as_bytes()).is_ok(), "and without one");
    assert_eq!(decode(format!("{most}y").as_bytes()).err(), Some(Refusal::TooLong));
    assert_eq!(decode(format!("{most}\n").as_bytes()).err(), Some(Refusal::TooLong));
    assert!(decode("x".repeat(MOST_LINE).as_bytes()).is_ok());
    assert_eq!(decode("x".repeat(MOST_LINE + 1).as_bytes()).err(), Some(Refusal::LongLine));
}

#[test]
fn the_text_that_is_given_to_the_field_is_normalized() {
    assert_eq!(normalized("a\r\nb\rc\n"), "a\nb\nc\n");
    assert!(matches!(normalized("plain\n"), std::borrow::Cow::Borrowed(_)));
}

#[test]
fn a_file_of_the_project_is_read_with_its_text_and_its_format() {
    let root = fresh("quick-read");
    std::fs::write(root.join("notes.md"), b"# t\r\nbody\r\n").unwrap();
    let base = read(&root, "notes.md").unwrap();
    assert_eq!(base.text, "# t\nbody\n");
    assert_eq!(base.format, Format { encoding: Encoding::Utf8, newline: Newline::Crlf });
    assert_eq!(base.revision.len, 11);
    assert_eq!(base.revision.hash, hash_of(b"# t\r\nbody\r\n"));
}

#[test]
fn a_name_that_is_not_inside_the_project_is_not_read() {
    let root = fresh("quick-inside");
    std::fs::create_dir(root.join("p")).unwrap();
    std::fs::write(root.join("secret.txt"), "outside").unwrap();
    for name in ["../secret.txt", "/etc/hosts", "", "a/../../secret.txt", "./", "p/.."] {
        assert_eq!(read(&root.join("p"), name), Err(Refusal::Outside), "{name:?}");
    }
}

#[cfg(unix)]
#[test]
fn a_link_that_leads_out_of_the_project_is_refused_and_one_that_stays_in_is_not() {
    let root = fresh("quick-links");
    let project = root.join("project");
    std::fs::create_dir(&project).unwrap();
    std::fs::write(root.join("outside.txt"), "x\n").unwrap();
    std::fs::write(project.join("inside.txt"), "y\n").unwrap();
    std::os::unix::fs::symlink(root.join("outside.txt"), project.join("out")).unwrap();
    std::os::unix::fs::symlink("inside.txt", project.join("in")).unwrap();
    assert_eq!(read(&project, "out"), Err(Refusal::Outside));
    assert_eq!(read(&project, "in").unwrap().text, "y\n");
}

#[test]
fn what_is_not_a_regular_file_is_refused() {
    let root = fresh("quick-kinds");
    std::fs::create_dir(root.join("folder")).unwrap();
    assert_eq!(read(&root, "folder"), Err(Refusal::NotAFile));
    assert!(matches!(read(&root, "nothing.txt"), Err(Refusal::Unreadable(_))));
}

#[cfg(unix)]
#[test]
fn a_pipe_is_refused_and_not_waited_for() {
    use std::os::unix::ffi::OsStrExt as _;
    let root = fresh("quick-pipe");
    let path = std::ffi::CString::new(root.join("pipe").as_os_str().as_bytes()).unwrap();
    // SAFETY: `path` is a NUL-terminated string that lives for the call.
    assert_eq!(unsafe { libc::mkfifo(path.as_ptr(), 0o600) }, 0);
    assert_eq!(read(&root, "pipe"), Err(Refusal::NotAFile));
}

#[test]
fn a_file_that_is_cut_by_the_size_is_never_read_whole_and_never_edited() {
    let root = fresh("quick-big");
    std::fs::write(root.join("big.txt"), vec![b'x'; MOST_BYTES as usize + 1]).unwrap();
    assert_eq!(read(&root, "big.txt"), Err(Refusal::TooBig));
    std::fs::write(root.join("fits.txt"), "x".repeat(MOST_LINE).repeat(1)).unwrap();
    assert!(read(&root, "fits.txt").is_ok());
    std::fs::write(root.join("png.png"), [0x89, b'P', b'N', b'G', 0, 1, 2]).unwrap();
    assert_eq!(read(&root, "png.png"), Err(Refusal::NotText));
}

#[cfg(unix)]
#[test]
fn a_file_that_the_account_cannot_write_or_that_has_another_name_is_refused() {
    use std::os::unix::fs::PermissionsExt as _;
    let root = fresh("quick-rights");
    std::fs::write(root.join("a.txt"), "a\n").unwrap();
    std::fs::hard_link(root.join("a.txt"), root.join("b.txt")).unwrap();
    assert_eq!(read(&root, "a.txt"), Err(Refusal::Linked));
    std::fs::remove_file(root.join("b.txt")).unwrap();
    assert!(read(&root, "a.txt").is_ok());
    if !crate::testkit::atomic_file::kit::is_root() {
        std::fs::set_permissions(root.join("a.txt"), std::fs::Permissions::from_mode(0o444)).unwrap();
        assert_eq!(read(&root, "a.txt"), Err(Refusal::ReadOnly));
        std::fs::set_permissions(root.join("a.txt"), std::fs::Permissions::from_mode(0o644)).unwrap();
        // A folder that the account cannot make a file in: the new file could not be put beside the old.
        std::fs::set_permissions(&*root, std::fs::Permissions::from_mode(0o555)).unwrap();
        let shut = read(&root, "a.txt");
        std::fs::set_permissions(&*root, std::fs::Permissions::from_mode(0o755)).unwrap();
        assert_eq!(shut, Err(Refusal::ReadOnly));
    }
}

#[test]
fn every_refusal_has_words_and_a_file_is_told_in_them() {
    for refusal in [
        Refusal::NotAFile,
        Refusal::Outside,
        Refusal::Linked,
        Refusal::NotYours,
        Refusal::ReadOnly,
        Refusal::TooBig,
        Refusal::TooLong,
        Refusal::LongLine,
        Refusal::NotText,
        Refusal::MixedEnds,
        Refusal::Unreadable("it is gone".into()),
    ] {
        assert!(refusal.words().ends_with('.') || matches!(refusal, Refusal::Unreadable(_)), "{refusal:?}");
    }
    assert_eq!(Refusal::Unreadable("it is gone".into()).words(), "The file could not be read: it is gone");
}
