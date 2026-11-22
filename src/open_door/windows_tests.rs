//! The paths of Windows through the door: a drive, a share, the prefix of a verbatim path and a name of another alphabet each go as one word on one line, and come back as the path
//! that went.

use super::*;

#[test]
fn a_path_of_windows_goes_as_one_word_on_one_line_and_comes_back_as_it_went() {
    for text in [
        r"C:\Users\me\My App",
        r"d:\work\ü\ж.txt",
        r"\\server\share\a b\c.txt",
        r"\\?\C:\Users\me\x y",
        r"rel\ative",
        r"C:\a\new%20line",
        "C:\\tab\there",
        r"E:\",
    ] {
        let path = PathBuf::from(text);
        let word = encode(&path);
        assert!(word.bytes().all(|byte| byte.is_ascii_graphic()), "{text}: {word:?}");
        assert_eq!(decode(&word), Some(path.clone()), "{text}");
        let line = question(&Asked::Open(path.clone()));
        assert!(!line.contains('\n'), "{line:?}");
        assert_eq!(parse(&line), Some(Asked::Open(path)), "{text}");
    }
}
