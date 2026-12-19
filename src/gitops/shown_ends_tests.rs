//! What a window is shown of a diff does not depend on how the lines of the file end. Windows writes CR LF where a Mac writes LF, a file that two editors have worked on has both, and the encoding of a file
//! is found by the letters of its lines: the return in front of each end is no letter of them, and what is shown of a hunk is what it is with LF, with a CR kept in front of every end that had one.
//! The names in the header of a diff, which git writes in UTF-8 whatever the file is in, are kept apart from the lines of the hunks that are read.

use super::shown::diff;
use encoding_rs::{BIG5, EUC_KR, Encoding, GBK, SHIFT_JIS, WINDOWS_1250, WINDOWS_1251, WINDOWS_1252};

/// A line of a hunk: its sign and the bytes of its text.
type Row = (u8, Vec<u8>);

const LF: &[u8] = b"\n";
const CRLF: &[u8] = b"\r\n";
const NOTE: &[u8] = b" No newline at end of file";

/// What people write in a comment in each of the languages that old files are in, and the encoding that such a file has.
fn comments() -> Vec<(&'static Encoding, Vec<&'static str>)> {
    vec![
        (GBK, vec!["初始化数据库连接", "超时时间，单位为秒", "返回用户列表"]),
        (BIG5, vec!["初始化資料庫連線", "逾時時間，單位為秒"]),
        (SHIFT_JIS, vec!["データベースへの接続を初期化する", "ユーザー一覧を返す"]),
        (EUC_KR, vec!["데이터베이스 연결을 초기화합니다", "제한 시간(초)"]),
        (WINDOWS_1251, vec!["Инициализация подключения к базе данных", "таймаут в секундах"]),
        (WINDOWS_1250, vec!["Inicjalizacja połączenia z bazą danych", "zwróć listę użytkowników"]),
        (WINDOWS_1252, vec!["Créer la fenêtre et afficher le résultat", "Größe der Schrift für die Überschriften", "número de teléfono"]),
    ]
}

fn utf8_row(sign: u8, text: &str) -> Row {
    (sign, text.as_bytes().to_vec())
}

fn encoded(encoding: &'static Encoding, sign: u8, text: &str) -> Row {
    let (bytes, _, unmappable) = encoding.encode(text);
    assert!(!unmappable, "{text:?} has a letter that {} has no place for", encoding.name());
    (sign, bytes.into_owned())
}

/// The bytes that git writes for `f.txt` with the hunk of `rows`, each row ended as `end` says by its place. What git says of the end of a file ends with LF whatever the lines do.
fn diff_of(rows: &[Row], end: impl Fn(usize) -> &'static [u8]) -> Vec<u8> {
    let mut bytes = b"diff --git a/f.txt b/f.txt\nindex 1a2b3c4..5d6e7f8 100644\n--- a/f.txt\n+++ b/f.txt\n".to_vec();
    bytes.extend_from_slice(format!("@@ -1,{0} +1,{0} @@\n", rows.len()).as_bytes());
    for (at, (sign, text)) in rows.iter().enumerate() {
        bytes.push(*sign);
        bytes.extend_from_slice(text);
        bytes.extend_from_slice(if *sign == b'\\' { LF } else { end(at) });
    }
    bytes
}

fn lossy(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

const ABOVE: &str = "    // 初始化数据库连接 café";
const BELOW: &str = "    // Größe der Schrift 中文";

/// A changed pair of lines of every cut of every comment, alone, with lines of UTF-8 around it, and with the note that git writes for a file that has no end after its last line. The comment is in both
/// lines of the pair (a number beside it is what changed), and in a second pair the line put in has a cut of another comment of the same language, so that the two lines have no word in common and what each
/// says of the encoding is added.
fn hunks() -> Vec<(String, Vec<Row>)> {
    let mut all = Vec::new();
    for (encoding, comments) in comments() {
        for (at, comment) in comments.iter().enumerate() {
            let letters = comment.chars().count();
            for cut in [1, 2, 3, 5, 8, letters] {
                if cut > letters {
                    continue;
                }
                let text: String = comment.chars().take(cut).collect();
                let other: String = comments[(at + 1) % comments.len()].chars().take(cut).collect();
                for (kind, put_in) in [("the same comment", &text), ("another comment", &other)] {
                    let changed = vec![encoded(encoding, b'-', &format!("    let x = 30; // {text}")), encoded(encoding, b'+', &format!("    let x = 60; // {put_in}"))];
                    let around = [vec![utf8_row(b' ', ABOVE)], changed.clone(), vec![utf8_row(b' ', BELOW)]].concat();
                    let noted = [changed.clone(), vec![(b'\\', NOTE.to_vec())]].concat();
                    let name = format!("{} {text:?}, {kind}", encoding.name());
                    all.push((format!("{name}, alone"), changed));
                    all.push((format!("{name}, with UTF-8 around"), around));
                    all.push((format!("{name}, with the note"), noted));
                }
            }
        }
    }
    all
}

/// The same hunk is shown with CR LF at every end, and with CR LF at every other end, as it is with LF, and the lines of UTF-8 beside the lines that are not are whole in each.
#[test]
fn a_diff_with_cr_lf_is_read_as_the_same_diff_with_lf_is() {
    let (mut wrong, mut read) = (Vec::new(), 0);
    for (name, rows) in hunks() {
        let lf_bytes = diff_of(&rows, |_| LF);
        let lf = diff(&lf_bytes);
        let crlf = diff(&diff_of(&rows, |_| CRLF));
        let mixed = diff(&diff_of(&rows, |at| if at % 2 == 0 { CRLF } else { LF }));
        if crlf.replace("\r\n", "\n") != lf {
            wrong.push(format!("{name}: with CR LF {crlf:?} and with LF {lf:?}"));
        }
        if mixed.replace("\r\n", "\n") != lf {
            wrong.push(format!("{name}: with both {mixed:?} and with LF {lf:?}"));
        }
        if name.ends_with("with UTF-8 around") {
            for (shown, end) in [(&lf, "\n"), (&crlf, "\r\n")] {
                if !shown.contains(&format!(" {ABOVE}{end}")) || !shown.contains(&format!(" {BELOW}{end}")) {
                    wrong.push(format!("{name}: a line of UTF-8 is not whole: {shown:?}"));
                }
            }
        }
        if lf != lossy(&lf_bytes) {
            read += 1;
        }
    }
    assert!(wrong.is_empty(), "{} hunks:\n{}", wrong.len(), wrong.join("\n"));
    assert!(read > 100, "{read} hunks are read as letters: the test must have lines that are");
}

/// A few bytes are a letter in one encoding and another in the next. What is shown of them is what it always was, with CR LF as with LF, and the lines of UTF-8 around them are whole.
#[test]
fn a_short_hunk_beside_lines_of_utf8_is_shown_as_it_always_was_with_either_end() {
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
        let rows = vec![utf8_row(b' ', ABOVE), (b'+', text.to_vec()), utf8_row(b' ', BELOW)];
        for (kind, end) in [("LF", LF), ("CR LF", CRLF)] {
            let bytes = diff_of(&rows, |_| end);
            assert_eq!(diff(&bytes), lossy(&bytes), "{what}, with {kind}");
        }
    }
    // Two bytes that are one letter of GBK, two of Shift-JIS and "°¡" of Latin-1, changed to the next letter in each.
    let two_letters = vec![utf8_row(b' ', ABOVE), (b'-', b"\xB0\xA1".to_vec()), (b'+', b"\xB0\xA2".to_vec()), utf8_row(b' ', BELOW)];
    for (kind, end) in [("LF", LF), ("CR LF", CRLF)] {
        let bytes = diff_of(&two_letters, |_| end);
        assert_eq!(diff(&bytes), lossy(&bytes), "two letters, with {kind}");
    }
}

/// What git writes for the files of a project on Windows, in one diff: a name with letters beyond ASCII and a space in it (git ends such a name with a tab on the lines of `---` and `+++`), a file that is new,
/// one that is gone, one that was moved, and a binary one, with a hunk in GBK in each but the last. Every line that is not of a hunk is as git wrote it, whatever the names say, and the lines of the hunks are read.
#[test]
fn the_header_of_each_kind_of_change_is_as_git_wrote_it_beside_hunks_that_are_read() {
    let (one, other) = ("初始化数据库连接", "初始化配置文件路径");
    // The diff as git writes it (`read` false: the letters of a hunk are bytes of GBK) and as a window should show it (`read` true: they are UTF-8).
    let made = |read: bool, end: &[u8]| -> Vec<u8> {
        let git = |text: &str| format!("{text}\n").into_bytes();
        let row = |sign: &str, text: &str| -> Vec<u8> {
            let letters = if read { text.as_bytes().to_vec() } else { GBK.encode(text).0.into_owned() };
            [sign.as_bytes(), letters.as_slice(), end].concat()
        };
        [
            git("diff --git a/sub dir/мир файл.txt b/sub dir/мир файл.txt"),
            git("index 1a2b3c4..5d6e7f8 100644"),
            git("--- a/sub dir/мир файл.txt\t"),
            git("+++ b/sub dir/мир файл.txt\t"),
            git("@@ -1,3 +1,3 @@"),
            row(" ", "one"),
            row("-", one),
            row("+", other),
            row(" ", "three"),
            git("diff --git a/日本語.txt b/日本語.txt"),
            git("new file mode 100644"),
            git("index 0000000..5d6e7f8"),
            git("--- /dev/null"),
            git("+++ b/日本語.txt"),
            git("@@ -0,0 +1,2 @@"),
            row("+", one),
            row("+", other),
            git("diff --git a/удалён.txt b/удалён.txt"),
            git("deleted file mode 100644"),
            git("index 5d6e7f8..0000000"),
            git("--- a/удалён.txt"),
            git("+++ /dev/null"),
            git("@@ -1,2 +0,0 @@"),
            row("-", one),
            row("-", other),
            git("diff --git a/старое имя.txt b/новое имя.txt"),
            git("similarity index 90%"),
            git("rename from старое имя.txt"),
            git("rename to новое имя.txt"),
            git("index 1a2b3c4..5d6e7f8 100644"),
            git("--- a/старое имя.txt\t"),
            git("+++ b/новое имя.txt\t"),
            git("@@ -1,3 +1,3 @@"),
            row(" ", "one"),
            row("-", one),
            row("+", other),
            row(" ", "three"),
            git("diff --git a/картинка.png b/картинка.png"),
            git("index 1a2b3c4..5d6e7f8 100644"),
            git("Binary files a/картинка.png and b/картинка.png differ"),
        ]
        .concat()
    };
    for (kind, end) in [("LF", LF), ("CR LF", CRLF)] {
        let bytes = made(false, end);
        assert!(std::str::from_utf8(&bytes).is_err(), "the hunks are in GBK");
        let shown = diff(&bytes);
        assert_eq!(shown, lossy(&made(true, end)), "with {kind}");
        for kept in [
            "--- a/sub dir/мир файл.txt\t\n",
            "+++ /dev/null\n",
            "rename from старое имя.txt\nrename to новое имя.txt\n",
            "+++ b/новое имя.txt\t\n",
            "Binary files a/картинка.png and b/картинка.png differ\n",
        ] {
            assert!(shown.contains(kept), "with {kind}: {kept:?} is not as git wrote it in {shown:?}");
        }
        assert!(shown.contains("--- /dev/null\n+++ b/日本語.txt\n@@ -0,0 +1,2 @@\n+初始化数据库连接"), "with {kind}: the new file");
        assert!(shown.contains(&format!("-初始化数据库连接{}", String::from_utf8_lossy(end))), "with {kind}: the lines are read");
    }
}
