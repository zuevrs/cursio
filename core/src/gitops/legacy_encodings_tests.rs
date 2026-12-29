//! The actions of the Changes view on a file that is saved in a legacy text encoding (GBK, Shift-JIS, Latin-1), and the text that the view is shown of it. What the bytes go through from git to a window
//! and back, and what these tests hold every change of it to:
//!
//! 1. git writes the diff as bytes and `diff_ran` keeps them whole. Git itself cuts the words after the numbers of a hunk head at the first byte that is no UTF-8, so a head is always text.
//! 2. What a window is shown is `diff_from`: those bytes as text. Read as UTF-8, with U+FFFD for every byte that is not, a letter of Latin-1, GBK or Shift-JIS is lost, and where two bytes of it are a letter
//!    of UTF-8 it is another letter ("\xD6\xB1" of GBK is U+05B1). So the lines of a file that is not UTF-8 are read by the encoding that they say they are in (`shown`), where they say enough to tell and
//!    to nobody's doubt, and as UTF-8 reads them where they do not. A file that is UTF-8 is shown as it was written, and that is the way it must stay.
//! 3. Stage hunk, Unstage hunk and Discard hunk read the diff again as bytes (`diff_bytes`), find the hunk by its head and make the patch from the bytes of its lines (`patch_bytes_for`), with the line
//!    ends that the file keeps (`line_ends`). Stage, Unstage and Discard of a whole file are git's own. No byte of the file goes through a `String`, so the file is as it was after each of them.
//!
//! The text that is made for the window out of those bytes changes the second and nothing else; what these tests say is that the third did not change with it, and that the second is what it should be.

use super::tests::Place;
use super::*;
use std::fs;

/// A line of text in one encoding, and another to change it to.
struct Text {
    name: &'static str,
    one: &'static [u8],
    other: &'static [u8],
}

/// What an ordinary file is: "café 中文" and "naïve 日本" in UTF-8.
const UTF8: Text = Text { name: "UTF-8", one: b"caf\xC3\xA9 \xE4\xB8\xAD\xE6\x96\x87", other: b"na\xC3\xAFve \xE6\x97\xA5\xE6\x9C\xAC" };
/// "café crème brûlée" and "naïve façade" in ISO 8859-1.
const LATIN1: Text = Text { name: "Latin-1", one: b"caf\xE9 cr\xE8me br\xFBl\xE9e", other: b"na\xEFve fa\xE7ade" };
/// "中文测试" and "简体字编码" in GBK.
const GBK: Text = Text { name: "GBK", one: b"\xD6\xD0\xCE\xC4\xB2\xE2\xCA\xD4", other: b"\xBC\xF2\xCC\xE5\xD7\xD6\xB1\xE0\xC2\xEB" };
/// "日本語のテスト" and "テスト表" in Shift-JIS. The second byte of "表" is 0x5C, the backslash, and the second line ends with it.
const SHIFT_JIS: Text = Text { name: "Shift-JIS", one: b"\x93\xFA\x96\x7B\x8C\xEA\x82\xCC\x83\x65\x83\x58\x83\x67", other: b"\x83\x65\x83\x58\x83\x67\x95\x5C" };
/// "初始化数据库连接" and "初始化配置文件路径" in GBK.
const GBK_LONG: Text = Text {
    name: "GBK, longer",
    one: b"\xB3\xF5\xCA\xBC\xBB\xAF\xCA\xFD\xBE\xDD\xBF\xE2\xC1\xAC\xBD\xD3",
    other: b"\xB3\xF5\xCA\xBC\xBB\xAF\xC5\xE4\xD6\xC3\xCE\xC4\xBC\xFE\xC2\xB7\xBE\xB6",
};
/// "データベース接続を初期化" and "設定ファイルを読み込む" in Shift-JIS.
const SHIFT_JIS_LONG: Text = Text {
    name: "Shift-JIS, longer",
    one: b"\x83f\x81[\x83^\x83x\x81[\x83X\x90\xDA\x91\xB1\x82\xF0\x8F\x89\x8A\xFA\x89\xBB",
    other: b"\x90\xDD\x92\xE8\x83t\x83@\x83C\x83\x8B\x82\xF0\x93\xC7\x82\xDD\x8D\x9E\x82\xDE",
};
/// "Größe der Schrift prüfen" and "Größe der Schrift für Überschriften" in ISO 8859-1.
const LATIN1_LONG: Text = Text { name: "Latin-1, longer", one: b"Gr\xF6\xDFe der Schrift pr\xFCfen", other: b"Gr\xF6\xDFe der Schrift f\xFCr \xDCberschriften" };
/// "Инициализация подключения к базе" and "Инициализация файла настроек" in Windows-1251.
const CYRILLIC_LONG: Text = Text {
    name: "Windows-1251, longer",
    one: b"\xC8\xED\xE8\xF6\xE8\xE0\xEB\xE8\xE7\xE0\xF6\xE8\xFF \xEF\xEE\xE4\xEA\xEB\xFE\xF7\xE5\xED\xE8\xFF \xEA \xE1\xE0\xE7\xE5",
    other: b"\xC8\xED\xE8\xF6\xE8\xE0\xEB\xE8\xE7\xE0\xF6\xE8\xFF \xF4\xE0\xE9\xEB\xE0 \xED\xE0\xF1\xF2\xF0\xEE\xE5\xEA",
};
/// Two bytes that are one letter of GBK, two half-width katakana of Shift-JIS and "°¡" of Latin-1: too short for anything to say which they are.
const SHORT: Text = Text { name: "too short to tell", one: b"\xB0\xA1", other: b"\xB0\xA2" };

const PLAIN: &[u8] = b"plain ascii";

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

/// A file of seven lines whose last is `line`, with no end after it: the line that git says has none is the one that is changed.
fn file_ending_with(line: &[u8], crlf: bool) -> Vec<u8> {
    let mut bytes = Vec::new();
    for row in [&b"one"[..], b"two", b"three", b"four", b"five", b"six"] {
        bytes.extend_from_slice(row);
        if crlf {
            bytes.push(b'\r');
        }
        bytes.push(b'\n');
    }
    bytes.extend_from_slice(line);
    bytes
}

/// Thirty lines, `line 01` to `line 30`, but for the fourth and the twenty-seventh, which are `first` and `second`: two hunks, far enough apart.
fn file_of_thirty(first: &[u8], second: &[u8], ends: Ends) -> Vec<u8> {
    let mut bytes = Vec::new();
    for number in 1..=30 {
        match number {
            4 => bytes.extend_from_slice(first),
            27 => bytes.extend_from_slice(second),
            _ => bytes.extend_from_slice(format!("line {number:02}").as_bytes()),
        }
        if ends == Ends::Crlf {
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

fn said<T>(result: Result<T, Error>) -> Result<T, String> {
    result.map_err(|error| format!("{error:?}"))
}

/// A file as it was committed and as it was edited since, and what to call the pair.
struct Case {
    label: String,
    committed: Vec<u8>,
    edited: Vec<u8>,
}

/// Every file that the actions are held to: each text changed in each kind of file, a line of it put in and taken out, and the last line changed where it has no end.
fn cases() -> Vec<Case> {
    let mut all = Vec::new();
    let mut add = |label: String, committed: Vec<u8>, edited: Vec<u8>| all.push(Case { label, committed, edited });
    for text in [&UTF8, &LATIN1, &GBK, &SHIFT_JIS, &GBK_LONG, &SHIFT_JIS_LONG, &LATIN1_LONG, &CYRILLIC_LONG] {
        for (ends, last) in [(Ends::Lf, true), (Ends::Crlf, true), (Ends::Lf, false), (Ends::Crlf, false), (Ends::Mixed, true)] {
            add(format!("{} changed, {ends:?}, last line ended {last}", text.name), file_with(text.one, ends, last), file_with(text.other, ends, last));
        }
        add(format!("{} put in", text.name), file_with(PLAIN, Ends::Lf, true), file_with(text.one, Ends::Lf, true));
        add(format!("{} taken out", text.name), file_with(text.one, Ends::Lf, true), file_with(PLAIN, Ends::Lf, true));
        for crlf in [false, true] {
            add(format!("{} last line changed, crlf {crlf}", text.name), file_ending_with(text.one, crlf), file_ending_with(text.other, crlf));
        }
    }
    for ends in [Ends::Lf, Ends::Crlf] {
        add(format!("{} changed, {ends:?}", SHORT.name), file_with(SHORT.one, ends, true), file_with(SHORT.other, ends, true));
    }
    all
}

/// One case in a project of its own: `f.txt` committed as it was and written as it is.
struct Run<'a> {
    place: &'a Place,
    repo: &'a Path,
    case: &'a Case,
    /// Git takes the returns out of what it is given (`core.autocrlf` is true or input): the index holds LF where the folder holds CR LF.
    normal: bool,
}

impl Run<'_> {
    /// What the index holds of `f.txt`.
    fn index(&self) -> Vec<u8> {
        self.place.raw(self.repo, &["cat-file", "blob", ":f.txt"]).stdout
    }

    fn file(&self) -> Vec<u8> {
        fs::read(self.repo.join("f.txt")).unwrap()
    }

    /// What the index holds of a file that the folder holds as `bytes`.
    fn indexed(&self, bytes: &[u8]) -> Vec<u8> {
        if !self.normal {
            return bytes.to_vec();
        }
        let mut out = Vec::with_capacity(bytes.len());
        for (at, byte) in bytes.iter().enumerate() {
            if *byte != b'\r' || bytes.get(at + 1) != Some(&b'\n') {
                out.push(*byte);
            }
        }
        out
    }

    /// The head of the one hunk that `f.txt` has in `scope`: how a window tells an action which hunk it means.
    fn head(&self, scope: Scope) -> Result<String, String> {
        let found = hunks(self.repo, "f.txt", scope).map_err(|error| format!("{error:?}"))?;
        match found.as_slice() {
            [one] => Ok(one.head.clone()),
            _ => Err(format!("{} hunks and not one: {found:?}", found.len())),
        }
    }
}

/// What `check` found, where it looked, against what it wanted: a name, the bytes that were there, the bytes that should be.
type Found = Vec<(&'static str, Vec<u8>, Vec<u8>)>;

/// `check` run on each of `cases`, in a project of its own with `config` set, and every case that came out wrong said together.
fn each_case(name: &str, config: &[(&str, &str)], cases: &[Case], mut check: impl FnMut(&Run) -> Result<Found, String>) {
    let normal = config.iter().any(|(key, value)| *key == "core.autocrlf" && matches!(*value, "true" | "input"));
    let mut wrong = Vec::new();
    for case in cases {
        let Some(place) = Place::new(name) else { return };
        let repo = place.repo("p");
        for (key, value) in config {
            place.git(&repo, &["config", key, value]);
        }
        fs::write(repo.join("f.txt"), &case.committed).unwrap();
        place.save(&repo, "first");
        fs::write(repo.join("f.txt"), &case.edited).unwrap();
        match check(&Run { place: &place, repo: &repo, case, normal }) {
            Err(why) => wrong.push(format!("{}: {why}", case.label)),
            Ok(found) => {
                for (what, found, wanted) in found.into_iter().filter(|(_, found, wanted)| found != wanted) {
                    wrong.push(format!("{}: {what} is {} and not {}", case.label, shown(&found), shown(&wanted)));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "with {config:?}:\n{}", wrong.join("\n"));
}

#[test]
fn a_hunk_of_a_file_in_a_legacy_encoding_is_staged_with_every_byte_that_it_has() {
    each_case("legacy-enc-stage", &[], &cases(), |run| {
        let head = run.head(Scope::Unstaged)?;
        said(stage_hunk(run.repo, "f.txt", &head))?;
        Ok(vec![("the index", run.index(), run.indexed(&run.case.edited)), ("the file", run.file(), run.case.edited.clone())])
    });
}

#[test]
fn a_hunk_of_a_file_in_a_legacy_encoding_is_unstaged_with_every_byte_that_it_has() {
    each_case("legacy-enc-unstage", &[], &cases(), |run| {
        run.place.git(run.repo, &["add", "f.txt"]);
        let head = run.head(Scope::Staged)?;
        said(unstage_hunk(run.repo, "f.txt", &head))?;
        Ok(vec![("the index", run.index(), run.indexed(&run.case.committed)), ("the file", run.file(), run.case.edited.clone())])
    });
}

#[test]
fn a_hunk_of_a_file_in_a_legacy_encoding_is_taken_back_with_every_byte_that_it_has() {
    each_case("legacy-enc-revert", &[], &cases(), |run| {
        let head = run.head(Scope::Unstaged)?;
        said(revert_hunk(run.repo, "f.txt", &head))?;
        Ok(vec![("the file", run.file(), run.case.committed.clone()), ("the index", run.index(), run.indexed(&run.case.committed))])
    });
}

/// Stage, Unstage and Discard of a whole file are git's own, and the calls that make them must put no text between git and the file.
#[test]
fn a_file_in_a_legacy_encoding_is_staged_unstaged_and_discarded_whole_as_it_is() {
    each_case("legacy-enc-whole", &[], &cases(), |run| {
        let paths = ["f.txt".to_string()];
        said(stage(run.repo, &paths))?;
        let staged = run.index();
        said(unstage(run.repo, &paths))?;
        let unstaged = run.index();
        said(discard(run.repo, &paths, true))?;
        Ok(vec![
            ("the index once staged", staged, run.indexed(&run.case.edited)),
            ("the index once unstaged", unstaged, run.indexed(&run.case.committed)),
            ("the file once discarded", run.file(), run.case.committed.clone()),
        ])
    });
}

/// A person on a Windows has git take the returns out of what it is given and write CR LF in what it checks out, and a Chinese or Japanese Windows is where GBK and Shift-JIS files are.
#[test]
fn where_git_takes_the_returns_out_a_file_in_a_legacy_encoding_keeps_its_bytes_through_the_hunk_actions() {
    let mut windows = Vec::new();
    for text in [&LATIN1, &GBK, &SHIFT_JIS, &GBK_LONG, &SHIFT_JIS_LONG, &LATIN1_LONG, &CYRILLIC_LONG] {
        for (ends, last) in [(Ends::Lf, true), (Ends::Crlf, true), (Ends::Mixed, true), (Ends::Crlf, false)] {
            windows.push(Case {
                label: format!("{} changed, {ends:?}, last line ended {last}", text.name),
                committed: file_with(text.one, ends, last),
                edited: file_with(text.other, ends, last),
            });
        }
    }
    for mode in ["true", "input"] {
        each_case("legacy-enc-autocrlf", &[("core.autocrlf", mode)], &windows, |run| {
            let mut found = Vec::new();
            let head = run.head(Scope::Unstaged)?;
            said(stage_hunk(run.repo, "f.txt", &head))?;
            found.push(("the index once the hunk is staged", run.index(), run.indexed(&run.case.edited)));
            let head = run.head(Scope::Staged)?;
            said(unstage_hunk(run.repo, "f.txt", &head))?;
            found.push(("the index once it is unstaged", run.index(), run.indexed(&run.case.committed)));
            let head = run.head(Scope::Unstaged)?;
            said(revert_hunk(run.repo, "f.txt", &head))?;
            found.push(("the file once it is taken back", run.file(), run.case.committed.clone()));
            Ok(found)
        });
    }
}

/// Two hunks in one file: each is staged, unstaged and taken back alone, with the lines of the other as they were.
#[test]
fn one_of_two_hunks_of_a_file_in_a_legacy_encoding_is_staged_unstaged_and_taken_back_alone() {
    for text in [&LATIN1, &GBK, &SHIFT_JIS, &GBK_LONG, &SHIFT_JIS_LONG] {
        for ends in [Ends::Lf, Ends::Crlf] {
            let label = format!("{} with {ends:?}", text.name);
            let (committed, edited) = (file_of_thirty(text.one, PLAIN, ends), file_of_thirty(text.other, text.one, ends));
            let (only_second, only_first) = (file_of_thirty(text.one, text.one, ends), file_of_thirty(text.other, PLAIN, ends));
            let Some(place) = Place::new("legacy-enc-two") else { return };
            let repo = place.repo("p");
            fs::write(repo.join("f.txt"), &committed).unwrap();
            place.save(&repo, "first");
            fs::write(repo.join("f.txt"), &edited).unwrap();
            let index = || place.raw(&repo, &["cat-file", "blob", ":f.txt"]).stdout;
            let heads = |scope: Scope| hunks(&repo, "f.txt", scope).unwrap().into_iter().map(|hunk| hunk.head).collect::<Vec<String>>();

            let found = heads(Scope::Unstaged);
            assert_eq!(found.len(), 2, "{label}: two hunks: {found:?}");
            stage_hunk(&repo, "f.txt", &found[1]).unwrap();
            assert_eq!(shown(&index()), shown(&only_second), "{label}: the second hunk staged alone");
            let left = heads(Scope::Unstaged);
            assert_eq!(left.len(), 1, "{label}: one hunk is left: {left:?}");
            stage_hunk(&repo, "f.txt", &left[0]).unwrap();
            assert_eq!(shown(&index()), shown(&edited), "{label}: both staged");
            let staged = heads(Scope::Staged);
            assert_eq!(staged.len(), 2, "{label}: two staged hunks: {staged:?}");
            unstage_hunk(&repo, "f.txt", &staged[0]).unwrap();
            assert_eq!(shown(&index()), shown(&only_second), "{label}: the first hunk unstaged alone");
            assert_eq!(shown(&fs::read(repo.join("f.txt")).unwrap()), shown(&edited), "{label}: the file is as it was written");

            unstage(&repo, &["f.txt".to_string()]).unwrap();
            let found = heads(Scope::Unstaged);
            assert_eq!(found.len(), 2, "{label}: two hunks again: {found:?}");
            revert_hunk(&repo, "f.txt", &found[1]).unwrap();
            assert_eq!(shown(&fs::read(repo.join("f.txt")).unwrap()), shown(&only_first), "{label}: the second hunk taken back alone");
            assert_eq!(shown(&index()), shown(&committed), "{label}: the index is as it was committed");
        }
    }
}

/// A zero byte among the first 8000 is what makes git take a file for binary, whatever else is in it: it says only that the file differs, and no hunk is there to act on.
#[test]
fn a_file_that_git_takes_for_binary_has_no_hunk_to_act_on_and_is_left_as_it_is() {
    let Some(place) = Place::new("legacy-enc-binary") else { return };
    let repo = place.repo("p");
    let (committed, edited) = (b"\x00\x01 GBK \xD6\xD0\xCE\xC4\n".to_vec(), b"\x00\x02 GBK \xD6\xD0\xCE\xC5\n".to_vec());
    fs::write(repo.join("f.txt"), &committed).unwrap();
    place.save(&repo, "first");
    fs::write(repo.join("f.txt"), &edited).unwrap();
    let text = diff_text(&repo, "f.txt", Scope::Unstaged).unwrap();
    let parsed = diff::parse(&text);
    assert!(parsed.binary && parsed.hunks.is_empty(), "git says that it differs and shows no lines: {text:?}");
    for head in ["@@ -1 +1 @@", "@@ -1,1 +1,1 @@"] {
        assert_eq!(stage_hunk(&repo, "f.txt", head), Err(Error::Stale), "{head}: staged");
        assert_eq!(revert_hunk(&repo, "f.txt", head), Err(Error::Stale), "{head}: taken back");
    }
    assert_eq!(shown(&fs::read(repo.join("f.txt")).unwrap()), shown(&edited), "the file is as it was");
    assert_eq!(shown(&place.raw(&repo, &["cat-file", "blob", ":f.txt"]).stdout), shown(&committed), "the index is as it was");
}

/// What a window is shown of a file that is UTF-8 is what the file says, and a line of UTF-8 that stands beside a line of GBK is as whole as it is where all are UTF-8. A text that is made
/// for the lines that are not UTF-8 is held to this by it. The name of the file is no part of that text: it is shown as git wrote it, and the hunks of a file of such a name are acted on.
#[test]
fn the_text_shown_of_a_utf8_file_is_what_it_says_and_a_utf8_line_beside_gbk_is_whole() {
    let Some(place) = Place::new("legacy-enc-shown") else { return };
    let repo = place.repo("p");
    let name = "\u{65e5}\u{672c}\u{8a9e}.txt";
    let rows = |third: &[u8], fourth: &[u8]| {
        let mut bytes = Vec::new();
        for row in [&b"one"[..], b"two", third, fourth, b"five", b"six", b"seven"] {
            bytes.extend_from_slice(row);
            bytes.push(b'\n');
        }
        bytes
    };
    let (utf8, gbk, other) = (&b"caf\xC3\xA9 \xE4\xB8\xAD"[..], &b"\xD6\xD0\xCE\xC4"[..], &b"\xBC\xF2\xCC\xE5"[..]);
    fs::write(repo.join(name), rows(utf8, gbk)).unwrap();
    fs::write(repo.join("u.txt"), rows(utf8, UTF8.one)).unwrap();
    place.save(&repo, "first");
    fs::write(repo.join(name), rows(utf8, other)).unwrap();
    fs::write(repo.join("u.txt"), rows(utf8, UTF8.other)).unwrap();

    let ordinary = diff::parse(&diff_text(&repo, "u.txt", Scope::Unstaged).unwrap());
    let lines: Vec<(diff::Side, &str)> = ordinary.hunks[0].lines.iter().map(|line| (line.side, line.text.as_str())).collect();
    assert!(lines.contains(&(diff::Side::Removed, "caf\u{e9} \u{4e2d}\u{6587}")), "{lines:?}");
    assert!(lines.contains(&(diff::Side::Added, "na\u{ef}ve \u{65e5}\u{672c}")), "{lines:?}");

    let mixed = diff_text(&repo, name, Scope::Unstaged).unwrap();
    assert!(mixed.contains("\n caf\u{e9} \u{4e2d}\n"), "the line of UTF-8 is whole: {mixed:?}");
    assert!(mixed.contains(&format!("diff --git a/{name} b/{name}\n")), "the name of the file is as git wrote it: {mixed:?}");
    let head = hunks(&repo, name, Scope::Unstaged).unwrap()[0].head.clone();
    stage_hunk(&repo, name, &head).unwrap();
    let index = place.raw(&repo, &["cat-file", "blob", &format!(":{name}")]).stdout;
    assert_eq!(shown(&index), shown(&rows(utf8, other)), "the index has every byte of it");
}

/// What a window is shown of `f.txt` in `scope`: the text of the line that is taken out and of the one that is put in.
fn shown_pair(repo: &Path, scope: Scope) -> (String, String) {
    let parsed = diff::parse(&diff_text(repo, "f.txt", scope).unwrap());
    let line = |side| parsed.hunks[0].lines.iter().find(|line| line.side == side).map(|line| line.text.clone()).unwrap_or_default();
    (line(diff::Side::Removed), line(diff::Side::Added))
}

/// `one` committed and `other` written over it, in a project of its own: the place and the folder.
fn changed(text: &Text) -> Option<(Place, std::path::PathBuf)> {
    let place = Place::new("legacy-enc-letters")?;
    let repo = place.repo("p");
    fs::write(repo.join("f.txt"), file_with(text.one, Ends::Lf, true)).unwrap();
    place.save(&repo, "first");
    fs::write(repo.join("f.txt"), file_with(text.other, Ends::Lf, true)).unwrap();
    Some((place, repo))
}

/// A file whose lines say which encoding it is in is shown in its letters, changed or staged; and what git said is no different for it, as the tests above hold.
#[test]
fn what_is_shown_of_a_file_in_a_legacy_encoding_is_its_letters_where_its_lines_say_which_it_is() {
    let readable = [
        (&GBK_LONG, "初始化数据库连接", "初始化配置文件路径"),
        (&SHIFT_JIS_LONG, "データベース接続を初期化", "設定ファイルを読み込む"),
        (&LATIN1_LONG, "Größe der Schrift prüfen", "Größe der Schrift für Überschriften"),
        (&CYRILLIC_LONG, "Инициализация подключения к базе", "Инициализация файла настроек"),
    ];
    for (text, one, other) in readable {
        let Some((place, repo)) = changed(text) else { return };
        assert_eq!(shown_pair(&repo, Scope::Unstaged), (one.to_string(), other.to_string()), "{}: changed", text.name);
        place.git(&repo, &["add", "f.txt"]);
        assert_eq!(shown_pair(&repo, Scope::Staged), (one.to_string(), other.to_string()), "{}: staged", text.name);
    }
}

/// A line that the lines of its file do not say enough about is shown as it always was, and one that they say a little about is its letters or that, and never the letters of another encoding: a wrong
/// letter in the place of a right one is what a person cannot tell from the file.
#[test]
fn what_is_shown_of_a_file_whose_lines_say_little_is_never_the_letters_of_another_encoding() {
    let lossy = |bytes: &[u8]| String::from_utf8_lossy(bytes).into_owned();
    let said = [
        (&UTF8, "café 中文", "naïve 日本"),
        (&LATIN1, "café crème brûlée", "naïve façade"),
        (&GBK, "中文测试", "简体字编码"),
        (&SHIFT_JIS, "日本語のテスト", "テスト表"),
        (&SHORT, "啊", "阿"),
    ];
    for (text, one, other) in said {
        let Some((_place, repo)) = changed(text) else { return };
        let (shown_one, shown_other) = shown_pair(&repo, Scope::Unstaged);
        let ok = |shown: &str, letters: &str, bytes: &[u8]| shown == letters || (text.name != UTF8.name && shown == lossy(bytes));
        assert!(ok(&shown_one, one, text.one), "{}: {shown_one:?}", text.name);
        assert!(ok(&shown_other, other, text.other), "{}: {shown_other:?}", text.name);
    }
    let Some((_place, repo)) = changed(&SHORT) else { return };
    assert_eq!(shown_pair(&repo, Scope::Unstaged), ("\u{FFFD}\u{FFFD}".to_string(), "\u{FFFD}\u{FFFD}".to_string()), "two bytes say nothing");
}
