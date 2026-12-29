//! Taking one hunk back in the folder (`revert_hunk`) writes the file again with `git apply`, and git writes a file as `core.autocrlf` and the attributes of the project say. A file whose
//! lines end otherwise than that came out with every line ended the way git would have written it, and not only the lines of the hunk: an LF file (what an agent or a script writes)
//! with CR LF at every line where `core.autocrlf` is true, and a CR LF file (what an editor of Windows writes) with LF at every line where it is input or an attribute says `eol=lf`.
//! The lines that the hunk does not touch are as they were, whatever git is set to write. The last tests give `line_ends::keep`, which does it, files of its own to read, with no git.

use super::tests::Place;
use super::*;
use std::fs;

/// The rows of a file of twelve lines, `line N`, each with whether it ends with CR LF.
fn rows(crlf: &dyn Fn(usize) -> bool) -> Vec<(String, bool)> {
    (1..=12).map(|number| (format!("line {number}"), crlf(number))).collect()
}

/// The bytes of a file made of `rows`: a byte order mark in front where `bom`, and the last row with no end where not `final_end`.
fn file(rows: &[(String, bool)], bom: bool, final_end: bool) -> Vec<u8> {
    let mut bytes = if bom { b"\xEF\xBB\xBF".to_vec() } else { Vec::new() };
    for (at, (text, crlf)) in rows.iter().enumerate() {
        bytes.extend_from_slice(text.as_bytes());
        if at + 1 < rows.len() || final_end {
            bytes.extend_from_slice(if *crlf { b"\r\n" } else { b"\n" });
        }
    }
    bytes
}

/// The bytes with their line ends in view, for a failure to say which line ended how.
fn shown(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).replace('\r', "\\r").replace('\n', "\\n").replace('\u{feff}', "<BOM>")
}

/// The file `f.txt` that `committed` was committed as, then written as `edited`, and what it holds after the `which`th of its hunks is taken back. None where there is no git.
fn reverted(name: &str, config: &[(&str, &str)], attributes: Option<&str>, committed: &[u8], edited: &[u8], which: usize) -> Option<Vec<u8>> {
    let place = Place::new(name)?;
    let repo = place.repo("p");
    for (key, value) in config {
        place.git(&repo, &["config", key, value]);
    }
    if let Some(attributes) = attributes {
        place.write(&repo, ".gitattributes", attributes);
    }
    fs::write(repo.join("f.txt"), committed).unwrap();
    place.save(&repo, "first");
    fs::write(repo.join("f.txt"), edited).unwrap();
    let found = hunks(&repo, "f.txt", Scope::Unstaged).unwrap();
    assert!(found.len() > which, "the edit is {} hunks, and the {}th is asked for: {found:?}", found.len(), which + 1);
    revert_hunk(&repo, "f.txt", &found[which].head).unwrap();
    Some(fs::read(repo.join("f.txt")).unwrap())
}

/// Lines 2 and 11 changed in a file that was committed as it is, and the second change taken back: the file is as it was with the first change, line ends and all.
fn second_change_taken_back(name: &str, config: &[(&str, &str)], attributes: Option<&str>, crlf: &dyn Fn(usize) -> bool, bom: bool, final_end: bool) -> Option<(Vec<u8>, Vec<u8>)> {
    let committed = file(&rows(crlf), bom, final_end);
    let mut edited = rows(crlf);
    edited[1].0 = "line 2 changed".to_string();
    edited[10].0 = "line 11 changed".to_string();
    let mut wanted = rows(crlf);
    wanted[1].0 = "line 2 changed".to_string();
    let now = reverted(name, config, attributes, &committed, &file(&edited, bom, final_end), 1)?;
    Some((now, file(&wanted, bom, final_end)))
}

/// A kind of file: what it is called, which of its lines end with CR LF (by the number of the line), whether it begins with a byte order mark, and whether its last line has an end.
type Kind<'a> = (&'a str, &'a dyn Fn(usize) -> bool, bool, bool);

/// Every combination that `cases` names, with the ones that came out wrong said together.
fn all_come_out_as_they_were(name: &str, config: &[(&str, &str)], attributes: Option<&str>, cases: &[Kind<'_>]) {
    let mut wrong = Vec::new();
    for (kind, crlf, bom, final_end) in cases {
        let Some((now, wanted)) = second_change_taken_back(name, config, attributes, *crlf, *bom, *final_end) else { return };
        if now != wanted {
            wrong.push(format!("{kind} (bom {bom}, last line ended {final_end}): the file is {} and not {}", shown(&now), shown(&wanted)));
        }
    }
    assert!(wrong.is_empty(), "with {config:?} and {attributes:?}:\n{}", wrong.join("\n"));
}

const LF: &dyn Fn(usize) -> bool = &|_| false;
const CRLF: &dyn Fn(usize) -> bool = &|_| true;
/// Every third line ends with CR LF, the rest with LF.
const MIXED: &dyn Fn(usize) -> bool = &|number| number % 3 == 0;

/// The files that an agent, a script or a Mac wrote, in a project that git for Windows was installed for: they have LF, and `core.autocrlf=true` has git write CR LF.
#[test]
fn a_hunk_taken_back_leaves_the_other_lines_of_a_file_with_lf_as_they_were_where_autocrlf_is_true() {
    all_come_out_as_they_were("revert-ends-true", &[("core.autocrlf", "true")], None, &[("lf", LF, false, true), ("lf", LF, false, false), ("lf", LF, true, true), ("mixed", MIXED, false, true), ("mixed", MIXED, true, false)]);
}

/// The files that an editor of Windows wrote, in a project where git is set to take the returns out and write none (the choice "checkout as is, commit Unix-style" of the installer).
#[test]
fn a_hunk_taken_back_leaves_the_other_lines_of_a_file_with_cr_lf_as_they_were_where_autocrlf_is_input() {
    all_come_out_as_they_were("revert-ends-input", &[("core.autocrlf", "input")], None, &[("crlf", CRLF, false, true), ("crlf", CRLF, false, false), ("crlf", CRLF, true, true), ("mixed", MIXED, false, true), ("mixed", MIXED, true, false)]);
}

/// A project that says in its `.gitattributes` that its files are LF (the one of this repository does), cloned to a Windows where an editor wrote CR LF in a file.
#[test]
fn a_hunk_taken_back_leaves_the_other_lines_of_a_file_with_cr_lf_as_they_were_where_an_attribute_says_eol_lf() {
    all_come_out_as_they_were("revert-ends-attribute", &[], Some("* text=auto eol=lf\n"), &[("crlf", CRLF, false, true), ("crlf", CRLF, true, false), ("mixed", MIXED, false, true)]);
}

/// And where git writes the file as it is, which is the first thing that was asked of the call: nothing of this changes.
#[test]
fn a_hunk_taken_back_leaves_the_other_lines_as_they_were_where_git_writes_the_file_as_it_is() {
    let every_kind: &[Kind<'_>] = &[("lf", LF, false, true), ("crlf", CRLF, true, true), ("mixed", MIXED, false, false)];
    all_come_out_as_they_were("revert-ends-as-is-false", &[("core.autocrlf", "false")], None, every_kind);
    all_come_out_as_they_were("revert-ends-as-is-true", &[("core.autocrlf", "true")], None, &[("crlf", CRLF, false, true), ("crlf", CRLF, true, false)]);
    all_come_out_as_they_were("revert-ends-as-is-input", &[("core.autocrlf", "input")], None, &[("lf", LF, false, true)]);
    all_come_out_as_they_were("revert-ends-as-is-binary", &[("core.autocrlf", "true")], Some("* -text\n"), every_kind);
}

/// A hunk that puts lines in is taken back by taking them out, and one that takes lines out by putting them back: the lines that come back end as the lines beside them do, in a file
/// where git would write them otherwise.
#[test]
fn lines_that_come_back_or_go_end_as_the_lines_beside_them_do() {
    for (config, crlf) in [([("core.autocrlf", "input")], true), ([("core.autocrlf", "true")], false)] {
        let ends: &dyn Fn(usize) -> bool = if crlf { CRLF } else { LF };
        let committed = file(&rows(ends), false, true);
        // The person took out lines 10 and 11, and put two lines in after line 2: two hunks, far enough apart.
        let mut edited = rows(ends);
        edited.drain(9..11);
        edited.splice(2..2, [("added one".to_string(), crlf), ("added two".to_string(), crlf)]);
        let edited = file(&edited, false, true);
        // The hunk that puts the lines back (the second) leaves the two that were put in.
        let mut wanted = rows(ends);
        wanted.splice(2..2, [("added one".to_string(), crlf), ("added two".to_string(), crlf)]);
        let Some(now) = reverted("revert-ends-lines", &config, None, &committed, &edited, 1) else { return };
        assert_eq!(shown(&now), shown(&file(&wanted, false, true)), "{config:?}: lines that come back");
        // The hunk that took them in (the first) is taken back: the two lines are out, and the file is as the person had it otherwise.
        let mut wanted = rows(ends);
        wanted.drain(9..11);
        let Some(now) = reverted("revert-ends-lines-in", &config, None, &committed, &edited, 0) else { return };
        assert_eq!(shown(&now), shown(&file(&wanted, false, true)), "{config:?}: lines that go");
    }
}

/// From a folder inside the project (a window opened on `app`), the file is found from the top of the project, as git names it, and its line ends are given back.
#[test]
fn a_hunk_taken_back_from_a_folder_inside_the_project_leaves_the_other_lines_as_they_were() {
    let Some(place) = Place::new("revert-ends-inside") else { return };
    let repo = place.repo("p");
    place.git(&repo, &["config", "core.autocrlf", "input"]);
    let inside = repo.join("app");
    fs::create_dir_all(&inside).unwrap();
    fs::write(inside.join("f.txt"), file(&rows(CRLF), false, true)).unwrap();
    place.save(&repo, "first");
    let mut edited = rows(CRLF);
    edited[1].0 = "line 2 changed".to_string();
    edited[10].0 = "line 11 changed".to_string();
    fs::write(inside.join("f.txt"), file(&edited, false, true)).unwrap();
    let found = hunks(&inside, "app/f.txt", Scope::Unstaged).unwrap();
    assert_eq!(found.len(), 2, "{found:?}");
    revert_hunk(&inside, "app/f.txt", &found[1].head).unwrap();
    let mut wanted = rows(CRLF);
    wanted[1].0 = "line 2 changed".to_string();
    assert_eq!(shown(&fs::read(inside.join("f.txt")).unwrap()), shown(&file(&wanted, false, true)));
}
// ---- `keep` on the bytes alone -----------------------------------------------------------------------------------------------------

/// `text` with its line ends in view, for what is wanted to be written as it is read.
fn so(text: &str) -> String {
    shown(text.as_bytes())
}

/// What `keep` makes of `after` (what git wrote) in a file that was `before` (what the person had), with the line ends in view; `after` itself where there is nothing to give back.
fn kept(before: &str, after: &str) -> String {
    shown(&line_ends::keep(before.as_bytes(), after.as_bytes()).unwrap_or_else(|| after.as_bytes().to_vec()))
}

/// The second line is the one that was taken back (`X` is what the person had in it). Git wrote CR LF at every line of a file with LF, LF at every line of a file with CR LF, and LF at every line of
/// a file with both; the lines that were not touched come back as they were, and the line that was taken back ends as the line that stood there did.
#[test]
fn the_lines_of_a_file_come_back_with_the_ends_that_they_had() {
    assert_eq!(kept("a\nX\nc\nd\n", "a\r\nB\r\nc\r\nd\r\n"), so("a\nB\nc\nd\n"));
    assert_eq!(kept("a\r\nX\r\nc\r\n", "a\nB\nc\n"), so("a\r\nB\r\nc\r\n"));
    assert_eq!(kept("a\r\nX\nc\r\nd\n", "a\nB\nc\nd\n"), so("a\r\nB\nc\r\nd\n"));
}

#[test]
fn a_line_that_comes_back_ends_as_the_line_above_it_does_and_at_the_top_as_the_line_below_it() {
    assert_eq!(kept("a\r\nb\r\nc\r\n", "a\nb\nx\ny\nc\n"), so("a\r\nb\r\nx\r\ny\r\nc\r\n"));
    // In a file with both kinds, the line above is the one that counts.
    assert_eq!(kept("a\r\nb\nc\r\n", "a\nb\nx\nc\n"), so("a\r\nb\nx\nc\r\n"));
    assert_eq!(kept("a\r\nb\r\n", "x\na\nb\n"), so("x\r\na\r\nb\r\n"));
    // Lines that go leave the others as they were.
    assert_eq!(kept("a\r\nx\r\ny\r\nb\r\n", "a\nb\n"), so("a\r\nb\r\n"));
}

#[test]
fn a_last_line_with_no_end_has_none_and_one_that_is_given_an_end_has_the_end_of_the_line_above() {
    assert_eq!(kept("a\r\nX", "a\nb"), so("a\r\nb"));
    assert_eq!(kept("a\r\nb", "a\nb\n"), so("a\r\nb\r\n"));
    // A file of one line with no end has none to learn from: what git wrote stays.
    assert_eq!(kept("X", "b\r\n"), so("b\r\n"));
}

#[test]
fn a_return_inside_a_line_and_a_byte_order_mark_are_text() {
    assert_eq!(kept("a\rb\r\nX\r\n", "a\rb\nB\n"), so("a\rb\r\nB\r\n"));
    assert_eq!(kept("\u{feff}a\r\nX\r\n", "\u{feff}a\nB\n"), so("\u{feff}a\r\nB\r\n"));
}

#[test]
fn nothing_is_given_back_where_there_is_nothing_to_give_or_the_file_is_not_text() {
    assert_eq!(line_ends::keep(b"a\nX\n", b"a\nB\n"), None, "the ends are those of the file already");
    assert_eq!(line_ends::keep(b"", b"a\r\n"), None, "a file that was empty had no ends");
    assert_eq!(line_ends::keep(b"a\r\nX\r\n", b""), None, "a file that has nothing left");
    assert_eq!(line_ends::keep(b"a\0\r\nX\r\n", b"a\0\nB\n"), None, "a 0 byte, as in a file of UTF-16: git does not touch it and nor does this");
    assert_eq!(line_ends::keep(b"a\r\nX\r\n", b"a\0\nB\n"), None);
}

/// Every file of up to three lines of two texts, each line with either end, and the last with its end or with none.
fn small_files() -> Vec<String> {
    let mut files = vec![String::new()];
    for count in 1..=3u32 {
        for code in 0..(1u32 << (2 * count + 1)) {
            let mut left = code;
            let mut text = String::new();
            for at in 0..count {
                text.push(if left & 1 == 1 { 'b' } else { 'a' });
                let end = if left & 2 == 2 { "\r\n" } else { "\n" };
                left >>= 2;
                // What is left of the code after the last line is one bit: the last line has no end.
                if at + 1 < count || left & 1 == 0 {
                    text.push_str(end);
                }
            }
            files.push(text);
        }
    }
    files
}

/// Of every file and every file that git may have written from it: the text of the lines is what git wrote and only their ends are the person's, a file that git wrote with the same lines is as it
/// was, and what is given back is not changed by being given back again.
#[test]
fn what_is_given_back_is_the_text_that_git_wrote_in_the_ends_that_the_person_had() {
    let files = small_files();
    let plain = |text: &str| text.replace("\r\n", "\n");
    for before in &files {
        let with_lf = plain(before);
        let with_crlf = with_lf.replace('\n', "\r\n");
        for after in [&with_lf, &with_crlf] {
            assert_eq!(kept(before, after), so(before), "the same lines, written with other ends: {}", so(after));
        }
        for after in &files {
            let Some(given) = line_ends::keep(before.as_bytes(), after.as_bytes()) else { continue };
            let given = String::from_utf8(given).unwrap();
            assert_eq!(plain(&given), plain(after), "only the ends change: {} then {}", so(before), so(after));
            assert_ne!(&given, after, "it says so when there is nothing to do: {} then {}", so(before), so(after));
            assert_eq!(line_ends::keep(before.as_bytes(), given.as_bytes()), None, "given back once is given back: {} then {}", so(before), so(after));
        }
    }
}
