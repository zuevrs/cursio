//! What a window is shown of a diff when a file is not UTF-8 (`shown::diff`), on the bytes of a diff that are made here, and what has to stay as it was. The same on a real repository, with the actions of the
//! Changes view after it, is in `legacy_encodings_tests`.

use super::shown::diff;
use encoding_rs::{BIG5, EUC_KR, Encoding, GBK, SHIFT_JIS, WINDOWS_1251, WINDOWS_1252};

/// The lines of a hunk: each is its sign and its text, as bytes.
type Rows = Vec<Vec<u8>>;

/// The header that git writes for the file `name`.
fn top_of(name: &str) -> Vec<u8> {
    format!("diff --git a/{name} b/{name}\nindex 1a2b3c4..5d6e7f8 100644\n--- a/{name}\n+++ b/{name}\n").into_bytes()
}

/// The bytes of a hunk: its head, and each of `rows` with its end.
fn hunk_with(head: &[u8], rows: &[Vec<u8>]) -> Vec<u8> {
    let mut bytes = [head, b"\n"].concat();
    for row in rows {
        bytes.extend_from_slice(row);
        bytes.push(b'\n');
    }
    bytes
}

/// The diff that git writes for the file `name` that has one hunk, of `rows`.
fn named(name: &str, rows: &[Vec<u8>]) -> Vec<u8> {
    [top_of(name), hunk_with(b"@@ -1,3 +1,3 @@", rows)].concat()
}

fn one_file(rows: &[Vec<u8>]) -> Vec<u8> {
    named("f.txt", rows)
}

fn lossy(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

fn encoded(encoding: &'static Encoding, text: &str) -> Vec<u8> {
    let (bytes, _, unmappable) = encoding.encode(text);
    assert!(!unmappable, "{text:?} has a letter that {} has no place for", encoding.name());
    bytes.into_owned()
}

/// Each of `lines` as the bytes of a file in `encoding`.
fn in_encoding(encoding: &'static Encoding, lines: &[&str]) -> Rows {
    lines.iter().map(|line| encoded(encoding, line)).collect()
}

fn as_utf8(lines: &[&str]) -> Rows {
    lines.iter().map(|line| line.as_bytes().to_vec()).collect()
}

fn raw(rows: &[&[u8]]) -> Rows {
    rows.iter().map(|row| row.to_vec()).collect()
}

/// A change of a comment and a number, as people write it in each of the languages that old files are in.
fn languages() -> [(&'static str, &'static Encoding, [&'static str; 3]); 7] {
    [
        ("GBK", GBK, GBK_LINES),
        ("Big5", BIG5, [" // 初始化資料庫連線", "-    let timeout = 30; // 逾時時間", "+    let timeout = 60; // 逾時時間，單位為秒"]),
        ("Shift-JIS", SHIFT_JIS, JAPANESE_LINES),
        ("EUC-KR", EUC_KR, [" // 데이터베이스 연결을 초기화합니다", "-    let timeout = 30; // 제한 시간", "+    let timeout = 60; // 제한 시간(초)"]),
        ("Windows-1251", WINDOWS_1251, [" // Инициализация подключения к базе данных", "-    let timeout = 30; // таймаут", "+    let timeout = 60; // таймаут в секундах"]),
        ("French in Windows-1252", WINDOWS_1252, FRENCH_LINES),
        ("German in Windows-1252", WINDOWS_1252, [" // Größe der Schrift für die Überschriften", "-    let breite = 30; // Breite", "+    let breite = 60; // Breite in Zeichen, nicht größer"]),
    ]
}

const GBK_LINES: [&str; 3] = [" // 初始化数据库连接", "-    let timeout = 30; // 超时时间", "+    let timeout = 60; // 超时时间，单位为秒"];
const JAPANESE_LINES: [&str; 3] = [" // データベースへの接続を初期化する", "-    let timeout = 30; // タイムアウト", "+    let timeout = 60; // タイムアウト時間（秒）"];
const FRENCH_LINES: [&str; 3] = [" // Créer la fenêtre et afficher le résultat à l'écran", "-    let delai = 30; // délai d'attente", "+    let delai = 60; // délai d'attente, en secondes"];

/// Two lines of two bytes, which are a letter of GBK each, two of Shift-JIS and "°¡" of Latin-1: no hunk of them says which.
fn two_letters() -> Rows {
    raw(&[b"-\xB0\xA1", b"+\xB0\xA2"])
}

#[test]
fn a_diff_that_is_utf8_is_shown_as_it_is() {
    let bytes = one_file(&as_utf8(&[" // 初始化数据库连接", "-let a = \"café\";", "+let a = \"naïve\";"]));
    assert_eq!(diff(&bytes), String::from_utf8(bytes).unwrap());
}

#[test]
fn the_lines_of_a_file_in_each_legacy_encoding_are_read_by_it() {
    let mut wrong = Vec::new();
    for (name, encoding, lines) in languages() {
        let (shown, wanted) = (diff(&one_file(&in_encoding(encoding, &lines))), lossy(&one_file(&as_utf8(&lines))));
        if shown != wanted {
            wrong.push(format!("{name}: {shown:?} and not {wanted:?}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// A few bytes are a letter in one encoding and another in the next, and which of them is not for a detector to say: what is shown is what it always was, and not a letter that may be the wrong one.
#[test]
fn lines_that_say_too_little_are_shown_as_they_always_were() {
    let little: [(&str, &[u8]); 8] = [
        ("one letter of GBK", b"\xB0\xA1"),
        ("two letters of GBK", b"\xD6\xD0\xCE\xC4"),
        ("a Cyrillic word", b"\xCF\xF0\xE8\xE2\xE5\xF2"),
        ("a word of katakana", b"\x83\x65\x83\x58\x83\x67"),
        ("one accent of Latin-1", b"caf\xE9"),
        ("two accents of Latin-1", b"Gr\xF6\xDFe"),
        ("three accents of Latin-1 in a row", b"a\xE9\xE8\xE0b"),
        ("nine bytes of Shift-JIS", b"\x93\xFA\x96\x7B\x8C\xEA\x82\xCC\x83\x65\x83"),
    ];
    for (what, text) in little {
        let bytes = one_file(&raw(&[b" before", &[&b"+"[..], text].concat(), b" after"]));
        assert_eq!(diff(&bytes), lossy(&bytes), "{what}");
    }
}

#[test]
fn the_other_hunks_of_a_file_tell_what_one_hunk_cannot() {
    let bytes = [top_of("f.txt"), hunk_with(b"@@ -1,2 +1,2 @@", &two_letters()), hunk_with(b"@@ -9,3 +9,3 @@", &in_encoding(GBK, &GBK_LINES))].concat();
    let wanted = [top_of("f.txt"), hunk_with(b"@@ -1,2 +1,2 @@", &as_utf8(&["-啊", "+阿"])), hunk_with(b"@@ -9,3 +9,3 @@", &as_utf8(&GBK_LINES))].concat();
    assert_eq!(diff(&bytes), lossy(&wanted));
}

#[test]
fn a_file_is_read_by_its_own_lines_and_never_by_those_of_another() {
    let bytes = [named("a.txt", &in_encoding(GBK, &GBK_LINES)), named("b.txt", &in_encoding(SHIFT_JIS, &JAPANESE_LINES)), named("c.txt", &two_letters())].concat();
    // The third is the two letters of GBK that the first file would read for it.
    let wanted = [named("a.txt", &as_utf8(&GBK_LINES)), named("b.txt", &as_utf8(&JAPANESE_LINES)), named("c.txt", &two_letters())].concat();
    assert_eq!(diff(&bytes), lossy(&wanted));
}

/// A patch finds its hunk by the head that the window has, and a head is read as UTF-8 wherever the file is not; so are the names of the files.
#[test]
fn what_git_says_of_its_own_is_read_as_utf8_whatever_the_file_is() {
    let (name, head) = (&b"caf\xE9.txt"[..], &b"@@ -1,3 +1,3 @@ fn caf\xE9()"[..]);
    let top = [&b"diff --git a/"[..], name, b" b/", name, b"\n--- a/", name, b"\n+++ b/", name, b"\n"].concat();
    let bytes = [top.clone(), hunk_with(head, &in_encoding(GBK, &GBK_LINES))].concat();
    let wanted = lossy(&[top, hunk_with(head, &as_utf8(&GBK_LINES))].concat());
    let shown = diff(&bytes);
    assert!(shown.contains("a/caf\u{FFFD}.txt b/caf\u{FFFD}.txt\n") && shown.contains("+1,3 @@ fn caf\u{FFFD}()\n"), "{shown:?}");
    assert_eq!(shown, wanted);
}

#[test]
fn a_line_that_has_a_nul_in_it_is_shown_as_it_always_was() {
    let with_nul = encoded(GBK, "+    // 初始化数据库连接配置文件\0");
    let (mut rows, mut wanted) = (in_encoding(GBK, &GBK_LINES), as_utf8(&GBK_LINES));
    rows.insert(1, with_nul.clone());
    wanted.insert(1, lossy(&with_nul).into_bytes());
    assert_eq!(diff(&one_file(&rows)), lossy(&one_file(&wanted)));
}

#[test]
fn a_line_of_utf8_with_a_stray_byte_is_shown_as_it_always_was_beside_lines_that_are_read() {
    let stray = ["+    // 初始化数据库连接".as_bytes(), b"\xFF"].concat();
    let (mut rows, mut wanted) = (in_encoding(GBK, &GBK_LINES), as_utf8(&GBK_LINES));
    rows.push(stray.clone());
    wanted.push(lossy(&stray).into_bytes());
    assert_eq!(diff(&one_file(&rows)), lossy(&one_file(&wanted)));
}

#[test]
fn a_line_of_utf8_beside_lines_that_are_not_stays_whole() {
    let (mut rows, mut wanted) = (in_encoding(GBK, &GBK_LINES), as_utf8(&GBK_LINES));
    rows.insert(1, "+// café, 中文".as_bytes().to_vec());
    wanted.insert(1, "+// café, 中文".as_bytes().to_vec());
    assert_eq!(diff(&one_file(&rows)), lossy(&one_file(&wanted)));
}

#[test]
fn the_ends_of_lines_and_what_git_says_of_the_end_of_a_file_are_kept() {
    let lines = GBK_LINES.map(|line| format!("{line}\r"));
    let lines: Vec<&str> = lines.iter().map(String::as_str).collect();
    let note = b"\\ No newline at end of file".to_vec();
    let (mut rows, mut wanted) = (in_encoding(GBK, &lines), as_utf8(&lines));
    rows.push(note.clone());
    wanted.push(note);
    let shown = diff(&one_file(&rows));
    assert_eq!(shown, lossy(&one_file(&wanted)));
    assert!(shown.contains("\r\n\\ No newline at end of file\n"), "{shown:?}");
}

/// The detector is given the first lines of a long file and not the last, and a line far down can have what the encoding that it found has no letter for (here, 0xFF after a pair of GBK).
#[test]
fn a_line_that_the_found_encoding_cannot_read_is_shown_as_it_always_was_beside_lines_that_are_read() {
    let line = "+    let timeout = 60; // 超时时间，单位为秒";
    let odd = [&encoded(GBK, "+    // 初始化")[..], b"\xFF"].concat();
    let (mut rows, mut wanted): (Rows, Rows) = (vec![encoded(GBK, line); 3000], vec![line.as_bytes().to_vec(); 3000]);
    rows.push(odd.clone());
    wanted.push(lossy(&odd).into_bytes());
    assert_eq!(diff(&one_file(&rows)), lossy(&one_file(&wanted)));
}

/// Windows-1252 reads 0x81 as a control character of C1, which no text of a person has: the line was not read right.
#[test]
fn a_line_that_comes_out_with_a_control_character_is_shown_as_it_always_was() {
    let odd = b"+cr\xE9\xE9 \x81 d\xE9j\xE0".to_vec();
    let (mut rows, mut wanted) = (in_encoding(WINDOWS_1252, &FRENCH_LINES), as_utf8(&FRENCH_LINES));
    rows.push(odd.clone());
    wanted.push(lossy(&odd).into_bytes());
    assert_eq!(diff(&one_file(&rows)), lossy(&one_file(&wanted)));
}

#[test]
fn a_diff_that_is_not_utf8_only_in_its_names_is_shown_as_it_always_was() {
    let top = b"diff --git a/caf\xE9.txt b/caf\xE9.txt\n--- a/caf\xE9.txt\n+++ b/caf\xE9.txt\n".to_vec();
    let bytes = [top, hunk_with(b"@@ -1,2 +1,2 @@", &as_utf8(&["-// 初始化数据库连接", "+// 初始化数据库连接，配置文件"]))].concat();
    assert_eq!(diff(&bytes), lossy(&bytes));
}

/// A read of git's words that stops at a limit can stop inside a letter. The line that it ends with has no end, and what it says of a few letters is what a Western text says: it is not read.
#[test]
fn a_diff_that_ends_inside_a_letter_of_utf8_ends_there() {
    let line = "+// Créer la fenêtre";
    let mut bytes = one_file(&as_utf8(&[line]));
    bytes.extend_from_slice(&line.as_bytes()[..line.find('ê').unwrap() + 1]);
    assert_eq!(diff(&bytes), lossy(&bytes));
    assert!(diff(&bytes).ends_with("Créer la fen\u{FFFD}"));
}

#[test]
fn every_line_of_a_long_file_is_read_though_the_detector_is_not_given_them_all() {
    let line = "+    let timeout = 60; // 超时时间，单位为秒";
    let rows: Rows = (0..10_000).map(|_| encoded(GBK, line)).collect();
    let shown = diff(&one_file(&rows));
    assert_eq!(shown.lines().filter(|row| *row == line).count(), 10_000);
}
