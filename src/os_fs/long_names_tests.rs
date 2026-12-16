//! A path of Windows in the long spelling (`\\?\C:\a`, `\\?\UNC\host\share\a`) is said in the short one, which a person and a program write, only where the short one names the same place and a folder can be made by it
//! (`plain_spelling`). The 248 from which it cannot is counted as Windows counts, in UTF-16 units and not in letters: an emoji is two, so names of emoji reach it at half the letters.

use super::*;

/// The short spelling of a path under `root` (`C:`, or a share that is made up, `\\srv\share`: no name of a computer in a test is ever looked up) that is `units` long in UTF-16 units: names of at most 150 units each,
/// made of `letter` and, where `letter` is two units and the number is odd, one `a` in front of them.
fn short_path(root: &str, letter: &str, units: usize) -> String {
    let width = letter.encode_utf16().count();
    let mut text = root.to_string();
    let mut left = units - text.encode_utf16().count();
    while left > 0 {
        text.push('\\');
        left -= 1;
        let room = if left <= 150 { left } else { 100 };
        text.push_str(&"a".repeat(room % width));
        text.push_str(&letter.repeat(room / width));
        left -= room;
    }
    assert_eq!(text.encode_utf16().count(), units, "{text}");
    text
}

#[test]
fn a_path_stays_in_the_long_spelling_from_248_units_of_utf16_whatever_its_letters_are() {
    // A Latin, a Cyrillic and a Chinese letter are one unit each (one, two and three bytes of UTF-8), an emoji is two (four bytes): the limit is the same for each.
    for letter in ["a", "я", "漢", "😀"] {
        for (units, kept_short) in [(40, true), (246, true), (247, true), (248, false), (249, false), (400, false)] {
            let (drive, share) = (short_path("C:", letter, units), short_path(r"\\srv\share", letter, units));
            let (long_of_drive, long_of_share) = (format!(r"\\?\{drive}"), format!(r"\\?\UNC\{}", &share[2..]));
            assert_eq!(plain_spelling(&long_of_drive), kept_short.then_some(drive), "{letter} at {units}: {long_of_drive}");
            assert_eq!(plain_spelling(&long_of_share), kept_short.then_some(share), "{letter} at {units}: {long_of_share}");
        }
    }
}

#[test]
fn names_of_emoji_make_a_path_long_by_the_units_that_windows_counts_and_not_by_the_letters() {
    // 123 emoji are 123 letters and 246 units. After `C:\` the path has 126 letters, which a count of letters took for a path that a folder can be made by, and 249 units, which it cannot.
    let (short, long) = (format!(r"C:\{}", "😀".repeat(123)), format!(r"\\?\C:\{}", "😀".repeat(123)));
    assert!(short.chars().count() < 248 && short.encode_utf16().count() >= 248, "{short}");
    assert_eq!(plain_spelling(&long), None, "the path that the short spelling cannot make a folder by stays in the long one");
    // 122 of them are 247 units, the most that the short spelling can make a folder by; one letter more and it is not.
    let (last, over) = (format!(r"C:\{}", "😀".repeat(122)), format!(r"C:\a{}", "😀".repeat(122)));
    assert_eq!(plain_spelling(&format!(r"\\?\{last}")), Some(last.clone()));
    assert_eq!(plain_spelling(&format!(r"\\?\{over}")), None);
    // What says a path to a person and to a program keeps the long spelling for the one and takes it off the other.
    #[cfg(windows)]
    {
        assert_eq!(said(Path::new(&long)), long);
        assert_eq!(plain(Path::new(&long)), Path::new(&long));
        assert_eq!(said(Path::new(&format!(r"\\?\{last}"))), last);
        assert_eq!(plain(Path::new(&format!(r"\\?\{last}"))), Path::new(&last));
    }
}

#[test]
fn a_short_path_with_other_alphabets_spaces_and_emoji_is_still_said_in_the_short_spelling() {
    for (long, short) in [
        (r"\\?\C:\Users\me\Проекты\приложение", r"C:\Users\me\Проекты\приложение"),
        (r"\\?\C:\Users\Мария Иванова\My Project", r"C:\Users\Мария Иванова\My Project"),
        (r"\\?\C:\work\😀 app", r"C:\work\😀 app"),
        (r"\\?\UNC\srv\share\名前 の プロジェクト", r"\\srv\share\名前 の プロジェクト"),
        (r"\\?\D:\Códigos\ação\naïve café", r"D:\Códigos\ação\naïve café"),
        (r"\\?\C:\Program Files\My App", r"C:\Program Files\My App"),
    ] {
        assert_eq!(plain_spelling(long).as_deref(), Some(short), "{long}");
    }
}

#[test]
fn a_long_spelling_is_taken_off_only_where_the_short_one_is_the_same_place_that_a_folder_can_be_made_by() {
    let mut reals: Vec<String> = [
        r"\\?\C:\Users\me\repo",
        r"\\?\c:\",
        r"\\?\UNC\srv\share\x",
        r"\\?\C:\a b\c d",
        r"\\?\C:\a\nul",
        r"\\?\C:\a\COM1.txt",
        r"\\?\C:\a\b.",
        r"\\?\C:\a\b ",
        r"\\?\UNC\srv\share\nul",
        r"\\?\GLOBALROOT\Device\x",
        r"\\?\Volume{0a1b2c3d}\x",
        r"C:\Users\me",
    ]
    .iter()
    .map(|text| text.to_string())
    .collect();
    // 243 units, 248 and 249: the short spelling of the first is a place that a folder can be made by, and of the others it is not.
    reals.push(format!(r"\\?\C:\{}", "я".repeat(240)));
    reals.push(format!(r"\\?\C:\{}", "я".repeat(245)));
    reals.push(format!(r"\\?\C:\{}", "😀".repeat(123)));
    for real in &reals {
        let Some(short) = plain_spelling(real) else {
            // Where the short spelling is no help the long one is what is said, on every system.
            assert_eq!(&said(Path::new(real)), real);
            continue;
        };
        assert_eq!(place_key(&short), place_key(real), "{real}: the short spelling is not the same place");
        assert!(short.encode_utf16().count() < 248 && !short.starts_with(r"\\?\"), "{real}: {short}");
        assert!(short.split('\\').skip(1).all(|part| !part.ends_with(['.', ' '])), "{real}: a part that Windows takes the end off: {short}");
    }
}
