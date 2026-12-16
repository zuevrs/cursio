//! What a window is shown of a diff in a legacy encoding (`shown`), and what the actions of the Changes view leave of the file, on repositories that are made here. The lines of the file end with LF, with CR LF or
//! with both; the last line has no end; the file is in a folder, or has a name with letters beyond ASCII and a space in it; or it is UTF-8 with a change of two bytes that no encoding can be told from. Files on
//! Windows end their lines with CR LF, and have names beyond ASCII, more often than not. None of it is a fact of one system, and each case is held to the bytes that git wrote (`shown_tests` has the diffs made by hand).

use super::tests::Place;
use super::*;
use encoding_rs::{Encoding, GBK, WINDOWS_1252};
use std::fs;

/// "初始化数据库连接" and "初始化配置文件路径" in GBK.
const GBK_ONE: &[u8] = b"\xB3\xF5\xCA\xBC\xBB\xAF\xCA\xFD\xBE\xDD\xBF\xE2\xC1\xAC\xBD\xD3";
const GBK_OTHER: &[u8] = b"\xB3\xF5\xCA\xBC\xBB\xAF\xC5\xE4\xD6\xC3\xCE\xC4\xBC\xFE\xC2\xB7\xBE\xB6";
/// "Größe der Schrift prüfen" and "Größe der Schrift für Überschriften" in ISO 8859-1.
const LATIN1_ONE: &[u8] = b"Gr\xF6\xDFe der Schrift pr\xFCfen";
const LATIN1_OTHER: &[u8] = b"Gr\xF6\xDFe der Schrift f\xFCr \xDCberschriften";

/// How the lines of a file end.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Ends {
    Lf,
    Crlf,
    /// The first three lines end with CR LF and the others with LF.
    Mixed,
}

/// A file of seven lines whose fourth is `line`, ended as `ends` says, and with no end after the last line where `last` is false.
fn file_with(line: &[u8], ends: Ends, last: bool) -> Vec<u8> {
    let rows: [&[u8]; 7] = [b"one", b"two", b"three", line, b"five", b"six", b"seven"];
    let mut bytes = Vec::new();
    for (at, row) in rows.iter().enumerate() {
        bytes.extend_from_slice(row);
        if at + 1 == rows.len() && !last {
            continue;
        }
        if ends == Ends::Crlf || (ends == Ends::Mixed && at < 3) {
            bytes.push(b'\r');
        }
        bytes.push(b'\n');
    }
    bytes
}

/// The bytes with every one that is no plain letter in view, so that a letter of GBK and what stands for it in UTF-8 are not the same on the screen.
fn shown(bytes: &[u8]) -> String {
    bytes
        .iter()
        .map(|byte| match byte {
            b'\n' => "\\n".to_string(),
            b'\r' => "\\r".to_string(),
            0x20..=0x7e => (*byte as char).to_string(),
            _ => format!("\\x{byte:02X}"),
        })
        .collect()
}

fn lossy(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

/// What a window should be shown of the bytes that git wrote for a file that is in `encoding`: each line of a hunk that has a letter beyond ASCII is read by it, and every other line, which is git's own or
/// plain, is as it always was.
fn wanted(raw: &[u8], encoding: &'static Encoding) -> String {
    let mut out = String::new();
    let mut inside = false;
    for row in raw.split_inclusive(|byte| *byte == b'\n') {
        if row.starts_with(b"diff --") {
            inside = false;
        } else if row.starts_with(b"@@ ") {
            inside = true;
        } else if inside && matches!(row.first(), Some(b' ' | b'+' | b'-')) && row[1..].iter().any(|byte| *byte >= 0x80) {
            let (text, wrong) = encoding.decode_without_bom_handling(&row[1..]);
            assert!(!wrong, "the bytes of the test are letters of {}", encoding.name());
            out.push(char::from(row[0]));
            out.push_str(&text);
            continue;
        }
        out.push_str(&lossy(row));
    }
    out
}

/// Two texts, with the encoding that their bytes are in, each long enough for its lines to say which it is: two bytes to a letter, and one.
fn texts() -> [(&'static str, &'static Encoding, &'static [u8], &'static [u8]); 2] {
    [("GBK", GBK, GBK_ONE, GBK_OTHER), ("Latin-1", WINDOWS_1252, LATIN1_ONE, LATIN1_OTHER)]
}

/// The text that is shown of a change in a file, in each way that its lines end, with and without an end after the last line: it is what git wrote, with each line of the hunk that is not plain read by the encoding
/// of the file. `config` is what the person has told git of the returns (`core.autocrlf`), which changes what git writes and nothing of how it is read. The two texts take turns: they are read alike whatever the
/// ends are (`shown_ends_tests`), so the repositories that are made here are few: each costs a number of starts of git.
fn shown_in_every_end(tag: &str, config: &[(&str, &str)]) {
    let Some(place) = Place::new(tag) else { return };
    let (mut wrong, mut turn) = (Vec::new(), 0);
    for ends in [Ends::Lf, Ends::Crlf, Ends::Mixed] {
        for last in [true, false] {
            let (name, encoding, one, other) = texts()[turn % 2];
            turn += 1;
            let label = format!("{name}, {ends:?}, last line ended {last}");
            let repo = place.repo(&format!("{ends:?}-{last}"));
            for (key, value) in config {
                place.git(&repo, &["config", key, value]);
            }
            fs::write(repo.join("f.txt"), file_with(one, ends, last)).unwrap();
            place.save(&repo, "first");
            fs::write(repo.join("f.txt"), file_with(other, ends, last)).unwrap();
            let raw = diff_bytes(&repo, "f.txt", Scope::Unstaged).unwrap();
            let want = wanted(&raw, encoding);
            assert_ne!(want, lossy(&raw), "{label}: the lines of the file are letters of {name}");
            let said = shown::diff(&raw);
            if said != want {
                wrong.push(format!("{label}: {} and not {}", shown(said.as_bytes()), shown(want.as_bytes())));
            }
        }
    }
    assert!(wrong.is_empty(), "with {config:?}:\n{}", wrong.join("\n"));
}

#[test]
fn the_text_shown_of_a_file_in_a_legacy_encoding_is_read_alike_whatever_its_line_ends_are() {
    shown_in_every_end("legacy-repo-plain", &[]);
}

#[test]
fn the_text_shown_is_read_alike_where_git_takes_the_returns_out_and_writes_them_back() {
    shown_in_every_end("legacy-repo-true", &[("core.autocrlf", "true")]);
}

#[test]
fn the_text_shown_is_read_alike_where_git_takes_the_returns_out_and_writes_none() {
    shown_in_every_end("legacy-repo-input", &[("core.autocrlf", "input")]);
}

/// A name that is not ASCII is the name as git wrote it in the text that is shown, whatever the lines of the file are in, and the hunk and the whole file of it are staged, unstaged, taken back and
/// thrown away with every byte, by a patch that names it and by the arguments that git is given.
#[test]
fn a_file_whose_name_has_letters_beyond_ascii_and_a_space_is_shown_and_acted_on_by_every_byte() {
    let Some(place) = Place::new("legacy-repo-names") else { return };
    let (committed, edited) = (file_with(GBK_ONE, Ends::Lf, true), file_with(GBK_OTHER, Ends::Lf, true));
    for (at, name) in ["日本語.txt", "中文 文件.txt", "sub dir/мир.txt"].into_iter().enumerate() {
        let repo = place.repo(&format!("p{at}"));
        let path = repo.join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, &committed).unwrap();
        place.save(&repo, "first");
        fs::write(&path, &edited).unwrap();
        let index = || place.raw(&repo, &["cat-file", "blob", &format!(":{name}")]).stdout;

        let raw = diff_bytes(&repo, name, Scope::Unstaged).unwrap();
        let said = diff_text(&repo, name, Scope::Unstaged).unwrap();
        assert!(said.starts_with(&format!("diff --git a/{name} b/{name}\n")), "{name}: the names are as git wrote them: {said:?}");
        assert_eq!(shown(said.as_bytes()), shown(wanted(&raw, GBK).as_bytes()), "{name}: the lines are read and the names are not");

        let head = hunks(&repo, name, Scope::Unstaged).unwrap()[0].head.clone();
        stage_hunk(&repo, name, &head).unwrap();
        assert_eq!(shown(&index()), shown(&edited), "{name}: the hunk is staged");
        assert_eq!(place.raw(&repo, &["ls-files", "-z"]).stdout, format!("{name}\0").into_bytes(), "{name}: the index has the name as it was");
        let head = hunks(&repo, name, Scope::Staged).unwrap()[0].head.clone();
        unstage_hunk(&repo, name, &head).unwrap();
        assert_eq!(shown(&index()), shown(&committed), "{name}: the hunk is unstaged");
        let head = hunks(&repo, name, Scope::Unstaged).unwrap()[0].head.clone();
        revert_hunk(&repo, name, &head).unwrap();
        assert_eq!(shown(&fs::read(&path).unwrap()), shown(&committed), "{name}: the hunk is taken back");
        assert_eq!(shown(&index()), shown(&committed), "{name}: and the index is as it was");

        fs::write(&path, &edited).unwrap();
        let paths = [name.to_string()];
        stage(&repo, &paths).unwrap();
        assert_eq!(shown(&index()), shown(&edited), "{name}: the file is staged");
        unstage(&repo, &paths).unwrap();
        assert_eq!(shown(&index()), shown(&committed), "{name}: the file is unstaged");
        discard(&repo, &paths, true).unwrap();
        assert_eq!(shown(&fs::read(&path).unwrap()), shown(&committed), "{name}: the file is thrown away");

        // A file that git does not know, with a name of the same kind, is deleted and the file beside it is not.
        let fresh = repo.join("новый файл.txt");
        fs::write(&fresh, GBK_ONE).unwrap();
        discard(&repo, &["новый файл.txt".to_string()], true).unwrap();
        assert!(!fresh.exists() && path.exists(), "{name}: only the file that was named is deleted");
    }
}

/// A file that the branch moved to a name with letters beyond ASCII and a space in it, and changed: git names the two files six times in the header (twice in `diff --git`, then `rename from`, `rename to`, `---` and `+++`),
/// and the lines of the hunk are in GBK. The header is as git wrote it, in UTF-8 where the lines of the hunk are not, and the lines of the hunk are read.
#[test]
fn the_header_of_a_file_that_was_moved_to_a_name_beyond_ascii_is_shown_as_git_wrote_it_beside_lines_that_are_read() {
    let Some(place) = Place::new("legacy-repo-moved") else { return };
    let repo = place.repo("moved");
    let tail: Vec<u8> = (0..30).flat_map(|at| format!("a line that no one changes, number {at}\r\n").into_bytes()).collect();
    let file = |line: &[u8]| [file_with(line, Ends::Crlf, true), tail.clone()].concat();
    fs::write(repo.join("日本語.txt"), file(GBK_ONE)).unwrap();
    place.save(&repo, "first");
    place.git(&repo, &["checkout", "-q", "-b", "feature"]);
    place.git(&repo, &["mv", "日本語.txt", "中文 文件.txt"]);
    fs::write(repo.join("中文 文件.txt"), file(GBK_OTHER)).unwrap();
    place.save(&repo, "moved");

    let raw = diff_ran(&repo, Some("中文 文件.txt"), Scope::BranchBase, 3, Some("main")).unwrap().stdout;
    let said = diff_against(&repo, Some("中文 文件.txt"), "main", 3).unwrap();
    assert!(said.starts_with("diff --git a/日本語.txt b/中文 文件.txt\n"), "git sees the move: {said:?}");
    assert!(said.contains("rename from 日本語.txt\nrename to 中文 文件.txt\n"), "the names of the move are as they were: {said:?}");
    assert!(said.contains("--- a/日本語.txt\n+++ b/中文 文件.txt"), "and so are the names of the two files: {said:?}");
    assert_eq!(shown(said.as_bytes()), shown(wanted(&raw, GBK).as_bytes()), "the header is git's and the lines of the hunk are read");
}

/// Two bytes are a letter of GBK, two letters of Shift-JIS or "°¡" of Latin-1, and which of them is not for anyone to say: what is shown is what it always was, with the lines of UTF-8 around them whole,
/// and the bytes that the actions put in the index and in the folder are the ones that the file has.
#[test]
fn a_change_of_two_bytes_among_lines_of_utf8_is_shown_as_it_always_was_and_acted_on_by_its_bytes() {
    let Some(place) = Place::new("legacy-repo-short") else { return };
    let (above, below) = ("caf\u{e9} \u{4e2d}\u{6587} ".as_bytes(), "Gr\u{f6}\u{df}e \u{fc}ber \u{65e5}\u{672c}".as_bytes());
    for (at, (kind, end)) in [("LF", &b"\n"[..]), ("CR LF", &b"\r\n"[..])].into_iter().enumerate() {
        let file = |third: &[u8]| -> Vec<u8> {
            let mut bytes = Vec::new();
            for row in [&b"one"[..], above, third, below, b"five"] {
                bytes.extend_from_slice(row);
                bytes.extend_from_slice(end);
            }
            bytes
        };
        let (committed, edited) = (file(&b"\xB0\xA1"[..]), file(&b"\xB0\xA2"[..]));
        let repo = place.repo(&format!("p{at}"));
        fs::write(repo.join("f.txt"), &committed).unwrap();
        place.save(&repo, "first");
        fs::write(repo.join("f.txt"), &edited).unwrap();
        let index = || place.raw(&repo, &["cat-file", "blob", ":f.txt"]).stdout;

        let raw = diff_bytes(&repo, "f.txt", Scope::Unstaged).unwrap();
        let said = diff_text(&repo, "f.txt", Scope::Unstaged).unwrap();
        assert_eq!(shown(said.as_bytes()), shown(lossy(&raw).as_bytes()), "{kind}: two bytes say nothing");
        assert!(said.contains("caf\u{e9} \u{4e2d}\u{6587} ") && said.contains("Gr\u{f6}\u{df}e \u{fc}ber \u{65e5}\u{672c}"), "{kind}: the lines of UTF-8 are whole: {said:?}");

        let head = hunks(&repo, "f.txt", Scope::Unstaged).unwrap()[0].head.clone();
        stage_hunk(&repo, "f.txt", &head).unwrap();
        assert_eq!(shown(&index()), shown(&edited), "{kind}: the hunk is staged");
        let head = hunks(&repo, "f.txt", Scope::Staged).unwrap()[0].head.clone();
        unstage_hunk(&repo, "f.txt", &head).unwrap();
        assert_eq!(shown(&index()), shown(&committed), "{kind}: the hunk is unstaged");
        let head = hunks(&repo, "f.txt", Scope::Unstaged).unwrap()[0].head.clone();
        revert_hunk(&repo, "f.txt", &head).unwrap();
        assert_eq!(shown(&fs::read(repo.join("f.txt")).unwrap()), shown(&committed), "{kind}: the hunk is taken back");
    }
}
