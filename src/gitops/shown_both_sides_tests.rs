//! What a window is shown of a change whose line taken out and line put in have the same words (`shown::diff`). The usual change in a file that is not UTF-8 is a number or a name beside a comment that stays, and
//! then the letters of the comment are in the hunk twice, byte for byte. They say what they say once: a text that says too little in one line (`shown_tests`) says as little in two and is shown as it always was,
//! and a text that says enough is read as it is when it stands in one line. What a file's lines say of their encoding is the words that they have, each counted where it first stands in the file.

use super::shown::diff;
use encoding_rs::{BIG5, EUC_KR, Encoding, GBK, IBM866, KOI8_R, SHIFT_JIS, WINDOWS_1251, WINDOWS_1252};

const LF: &[u8] = b"\n";
const CRLF: &[u8] = b"\r\n";

/// What a line ends with, by the place of the line in the hunk.
type End = fn(usize) -> &'static [u8];

/// How the lines of a file end: all with LF, all with CR LF, and one with each.
const ENDS: [(&str, End); 3] = [("LF", |_| LF), ("CR LF", |_| CRLF), ("both", |at| if at.is_multiple_of(2) { CRLF } else { LF })];

/// What git writes before the first hunk of the file `f.txt`.
const TOP: &[u8] = b"diff --git a/f.txt b/f.txt\nindex 1a2b3c4..5d6e7f8 100644\n--- a/f.txt\n+++ b/f.txt\n";

/// What git says of a file that has no end after its last line.
const NOTE: &[u8] = b"\\ No newline at end of file";

const ABOVE: &str = "    // 初始化数据库连接 café";
const BELOW: &str = "    // Größe der Schrift 中文";

/// A hunk that begins at line `first`, of `rows` (each is its sign and its text), with each end as `end` says by the place of its line. What git says of the end of a file ends with LF whatever the lines do.
fn hunk_of(first: usize, rows: &[Vec<u8>], end: End) -> Vec<u8> {
    let mut bytes = format!("@@ -{first},{0} +{first},{0} @@\n", rows.len()).into_bytes();
    for (at, row) in rows.iter().enumerate() {
        bytes.extend_from_slice(row);
        bytes.extend_from_slice(if row.first() == Some(&b'\\') { LF } else { end(at) });
    }
    bytes
}

/// The bytes that git writes for `f.txt` with the one hunk of `rows`.
fn diff_of(rows: &[Vec<u8>], end: End) -> Vec<u8> {
    [TOP.to_vec(), hunk_of(1, rows, end)].concat()
}

fn lossy(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

fn encoded(encoding: &'static Encoding, text: &str) -> Vec<u8> {
    let (bytes, _, unmappable) = encoding.encode(text);
    assert!(!unmappable, "{text:?} has a letter that {} has no place for", encoding.name());
    bytes.into_owned()
}

/// The line that a change puts in, with the comment `text` after the words of source that stand in front of a comment.
fn put_in(text: &[u8]) -> Vec<u8> {
    [&b"+    let timeout = 60; // "[..], text].concat()
}

/// A number that changes beside a comment that stays: the comment is in the line taken out and in the line put in.
fn number_beside(text: &[u8]) -> Vec<Vec<u8>> {
    vec![[&b"-    let timeout = 30; // "[..], text].concat(), put_in(text)]
}

/// The rows of a change in the shapes that a file gives them: alone, among lines of source, among lines of UTF-8 (which a file that is not UTF-8 may have too), and with the note that git writes for a file that has
/// no end after its last line.
fn shapes(changed: &[Vec<u8>]) -> [(&'static str, Vec<Vec<u8>>); 4] {
    let line = |text: &str| text.as_bytes().to_vec();
    [
        ("alone", changed.to_vec()),
        ("among lines of source", [vec![line(" fn limit() -> u32 {")], changed.to_vec(), vec![line("     timeout"), line(" }")]].concat()),
        ("among lines of UTF-8", [vec![line(&format!(" {ABOVE}"))], changed.to_vec(), vec![line(&format!(" {BELOW}"))]].concat()),
        ("with the note", [changed.to_vec(), vec![NOTE.to_vec()]].concat()),
    ]
}

/// Texts that say too little of their encoding for a window to read them, as the bytes that a file has. The first five are of `shown_tests`, where each is shown as it always was in one line of a hunk; the others
/// are a word or two of the languages that old files are in, which were shown as the letters of another encoding when they stood on both sides of a change (Hebrew for a Russian word, Cyrillic for a Korean one,
/// Chinese for a Russian one of KOI8-R).
fn too_little() -> Vec<(&'static str, Vec<u8>)> {
    vec![
        ("one letter of GBK", b"\xB0\xA1".to_vec()),
        ("a Cyrillic word", b"\xCF\xF0\xE8\xE2\xE5\xF2".to_vec()),
        ("a word of katakana", b"\x83\x65\x83\x58\x83\x67".to_vec()),
        ("two accents of Latin-1", b"Gr\xF6\xDFe".to_vec()),
        ("nine bytes of Shift-JIS", b"\x93\xFA\x96\x7B\x8C\xEA\x82\xCC\x83\x65\x83".to_vec()),
        ("two letters of Windows-1251", encoded(WINDOWS_1251, "Ин")),
        ("two more of Windows-1251", encoded(WINDOWS_1251, "та")),
        ("a word of seven letters of Windows-1251", encoded(WINDOWS_1251, "таймаут")),
        ("a word of EUC-KR", encoded(EUC_KR, "데이터")),
        ("five characters of GBK", encoded(GBK, "初始化数据")),
        ("a word of eight letters of KOI8-R", encoded(KOI8_R, "субагент")),
        ("a word of seven letters of IBM866", encoded(IBM866, "Быстрая")),
        ("two words of Windows-1251, eight letters", encoded(WINDOWS_1251, "Ваш ответ")),
    ]
}

/// A number changes beside a comment that stays. Where the comment says too little by itself, it says as little in the two lines that have it, and is shown as it always was, with every end and among lines of
/// source and of UTF-8. It was shown as the letters of another encoding, for its bytes were counted once in each of the two lines.
#[test]
fn a_text_that_says_too_little_is_shown_as_it_always_was_on_both_sides_of_a_change() {
    let mut wrong = Vec::new();
    for (what, text) in too_little() {
        let one_line = diff_of(&[put_in(&text)], |_| LF);
        assert_eq!(diff(&one_line), lossy(&one_line), "{what} is read in one line: it says enough, and is no sample for this test");
        for (shape, rows) in shapes(&number_beside(&text)) {
            for (kind, end) in ENDS {
                let bytes = diff_of(&rows, end);
                let shown = diff(&bytes);
                if shown != lossy(&bytes) {
                    wrong.push(format!("{what}, {shape}, {kind}: {shown:?}"));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{} hunks:\n{}", wrong.len(), wrong.join("\n"));
}

/// Texts that say enough of their encoding to be read, one of each of the languages that old files are in: by themselves, and on both sides of a change.
fn enough() -> [(&'static str, &'static Encoding, &'static str); 6] {
    [
        ("GBK", GBK, "超时时间，单位为秒"),
        ("Big5", BIG5, "初始化資料庫連線"),
        ("Shift-JIS", SHIFT_JIS, "データベースへの接続を初期化する"),
        ("EUC-KR", EUC_KR, "데이터베이스 연결을 초기화합니다"),
        ("Windows-1251", WINDOWS_1251, "Инициализация подключения к базе данных"),
        ("French in Windows-1252", WINDOWS_1252, "Créer la fenêtre et afficher le résultat"),
    ]
}

/// What a text says of its encoding is the same on both sides of a change as in one line: it is read, as the letters that it has, in every shape and with every end.
#[test]
fn a_text_that_says_enough_is_read_on_both_sides_of_a_change_as_it_is_in_one_line() {
    let mut wrong = Vec::new();
    for (name, encoding, text) in enough() {
        let (as_utf8, as_file) = (number_beside(text.as_bytes()), number_beside(&encoded(encoding, text)));
        let (in_file, in_utf8) = (diff_of(&[put_in(&encoded(encoding, text))], |_| LF), diff_of(&[put_in(text.as_bytes())], |_| LF));
        if diff(&in_file) != lossy(&in_utf8) {
            wrong.push(format!("{name}, in one line: {:?}", diff(&in_file)));
        }
        for ((shape, rows), (_, wanted)) in shapes(&as_file).into_iter().zip(shapes(&as_utf8)) {
            for (kind, end) in ENDS {
                let (bytes, letters) = (diff_of(&rows, end), lossy(&diff_of(&wanted, end)));
                let shown = diff(&bytes);
                if shown != letters {
                    wrong.push(format!("{name}, {shape}, {kind}: {shown:?} and not {letters:?}"));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{} hunks:\n{}", wrong.len(), wrong.join("\n"));
}

/// A word counts where it first stands in the file: in the twenty lines that have it in one hunk and in the two hunks that have it, it says what it says in one.
#[test]
fn a_word_that_stands_in_many_lines_and_hunks_of_a_file_says_what_it_says_once() {
    let words: [(&str, &'static Encoding, &str); 4] =
        [("Windows-1251", WINDOWS_1251, "таймаут"), ("EUC-KR", EUC_KR, "데이터"), ("GBK", GBK, "初始化数据"), ("Windows-1252", WINDOWS_1252, "Größe")];
    for (name, encoding, word) in words {
        let line = |n: usize| encoded(encoding, &format!("+    let n{n} = {n}; // {word}"));
        let twenty: Vec<Vec<u8>> = (1..=20).map(line).collect();
        let in_one_hunk = diff_of(&twenty, |_| LF);
        assert_eq!(diff(&in_one_hunk), lossy(&in_one_hunk), "{name}: {word:?} in twenty lines of a hunk");
        for (kind, end) in ENDS {
            let in_two = [TOP.to_vec(), hunk_of(1, &twenty[..2], end), hunk_of(40, &twenty[2..4], end)].concat();
            assert_eq!(diff(&in_two), lossy(&in_two), "{name}: {word:?} in two hunks, with {kind}");
        }
    }
}

/// The words that differ between the lines of a change add up, as the lines of a file always have: twelve bytes beyond ASCII are the least that a guess of most encodings needs, and three that of Western text.
/// A word that stands on both sides adds once.
#[test]
fn the_words_of_a_change_that_differ_add_up_to_what_a_file_needs_to_be_read() {
    // The encoding, the word taken out, the word put in, and whether the two are read.
    let changes: [(&str, &'static Encoding, &str, &str, bool); 6] = [
        ("Windows-1251, six bytes and six", WINDOWS_1251, "ошибка", "запись", true),
        ("Windows-1251, four bytes and seven", WINDOWS_1251, "порт", "секунды", false),
        ("EUC-KR, six bytes and six", EUC_KR, "데이터", "연결을", true),
        ("EUC-KR, six bytes and four", EUC_KR, "데이터", "연결", false),
        ("Windows-1252, one byte and two", WINDOWS_1252, "café", "été", true),
        ("Windows-1252, the same two bytes on both sides", WINDOWS_1252, "Größe", "Größe", false),
    ];
    for (what, encoding, out, put, read) in changes {
        let rows = [encoded(encoding, &format!("-    let x = 30; // {out}")), encoded(encoding, &format!("+    let x = 60; // {put}"))];
        let letters = [format!("-    let x = 30; // {out}").into_bytes(), format!("+    let x = 60; // {put}").into_bytes()];
        for (kind, end) in ENDS {
            let (bytes, wanted) = (diff_of(&rows, end), lossy(&diff_of(&letters, end)));
            let shown = diff(&bytes);
            if read {
                assert_eq!(shown, wanted, "{what}, with {kind}: the words are read");
            } else {
                assert_eq!(shown, lossy(&bytes), "{what}, with {kind}: the words say too little");
            }
        }
    }
}

/// A line of a hunk with the comment `text` after the words of source that stand in front of a comment.
fn commented(sign: u8, text: &[u8]) -> Vec<u8> {
    [&[sign][..], &b"    // "[..], text].concat()
}

/// The diffs of a change that has `word` on both sides, each with another line that has `other`: a line that stays above the change, one that stays below it, and one that another change puts in, in a hunk of its own.
fn with_another_line(word: &[u8], other: &[u8], end: End) -> [(&'static str, Vec<u8>); 3] {
    let change = number_beside(word);
    [
        ("a line that stays above", diff_of(&[vec![commented(b' ', other)], change.clone()].concat(), end)),
        ("a line that stays below", diff_of(&[change.clone(), vec![commented(b' ', other)]].concat(), end)),
        ("a line that another change puts in", [TOP.to_vec(), hunk_of(1, &change, end), hunk_of(40, &[commented(b'+', other)], end)].concat()),
    ]
}

/// What a change repeats says what it says once, and the other lines of the file are no repeat of it: a word that both sides have is too little for a guess (`too_little`), the words of another line say what they say
/// besides it, and the two are enough together. The text is read as the letters that it has, with the other line above the change, below it and in another hunk, and with every end.
#[test]
fn a_word_that_both_sides_repeat_is_read_with_the_words_that_other_lines_of_the_file_have() {
    // The encoding, the word that both sides of the change have, and the word of the other line: each is too little by itself, and together they are twelve bytes beyond ASCII or more.
    let files: [(&str, &'static Encoding, &str, &str); 4] = [
        ("Windows-1251", WINDOWS_1251, "Авто", "Ответить"),
        ("KOI8-R", KOI8_R, "субагент", "ошибка"),
        ("EUC-KR", EUC_KR, "데이터", "연결을"),
        ("GBK", GBK, "初始化数据", "超时"),
    ];
    let mut wrong = Vec::new();
    for (name, encoding, repeated, other) in files {
        let alone = diff_of(&number_beside(&encoded(encoding, repeated)), |_| LF);
        if diff(&alone) != lossy(&alone) {
            wrong.push(format!("{name}, the word alone: {:?}", diff(&alone)));
        }
        for (kind, end) in ENDS {
            let as_file = with_another_line(&encoded(encoding, repeated), &encoded(encoding, other), end);
            let as_utf8 = with_another_line(repeated.as_bytes(), other.as_bytes(), end);
            for ((place, bytes), (_, wanted)) in as_file.into_iter().zip(as_utf8) {
                let (shown, letters) = (diff(&bytes), lossy(&wanted));
                if shown != letters {
                    wrong.push(format!("{name}, {place}, {kind}: {shown:?} and not {letters:?}"));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{} hunks:\n{}", wrong.len(), wrong.join("\n"));
}

/// A line that stays says no more of a word than a line of a change does: a word that stands on a line that stays and on both sides of a change says what it says once, with one such line and with three, and is shown as it
/// always was. Counted each time that it stands it was shown as the letters of another encoding (Hebrew for a Russian word, Cyrillic for a Korean one).
#[test]
fn a_word_that_a_line_that_stays_repeats_says_what_it_says_once() {
    let words: [(&str, &'static Encoding, &str); 4] =
        [("Windows-1251", WINDOWS_1251, "таймаут"), ("EUC-KR", EUC_KR, "데이터"), ("GBK", GBK, "初始化数据"), ("Windows-1252", WINDOWS_1252, "Größe")];
    for (name, encoding, word) in words {
        let word = encoded(encoding, word);
        let (change, stays) = (number_beside(&word), commented(b' ', &word));
        // One line that stays above the change, and three: two above it and one below it.
        let one = [vec![stays.clone()], change.clone()].concat();
        let three = [vec![stays.clone(); 2], change, vec![stays]].concat();
        for (lines, rows) in [(1, one), (3, three)] {
            for (kind, end) in ENDS {
                let bytes = diff_of(&rows, end);
                assert_eq!(diff(&bytes), lossy(&bytes), "{name}: the word on {lines} lines that stay and on both sides of a change, with {kind}");
            }
        }
    }
}

/// The thresholds are as they were: a word that both sides of a change have adds once, so that a guess of Windows-1251 has the twelve bytes beyond ASCII that it needs from the one side. Eleven are shown as they
/// always were, and twelve are read.
#[test]
fn eleven_bytes_that_both_sides_repeat_are_too_little_and_twelve_are_enough() {
    for (kind, end) in ENDS {
        let eleven = diff_of(&number_beside(&encoded(WINDOWS_1251, "подключение")), end);
        assert_eq!(diff(&eleven), lossy(&eleven), "eleven bytes, with {kind}");
        let twelve = diff_of(&number_beside(&encoded(WINDOWS_1251, "пользователь")), end);
        assert_eq!(diff(&twelve), lossy(&diff_of(&number_beside("пользователь".as_bytes()), end)), "twelve bytes, with {kind}");
    }
}
