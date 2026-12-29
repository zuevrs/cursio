use super::*;
use crate::testkit::scratch;
use std::fs;
use std::path::PathBuf;

fn project(files: &[(&str, &[u8])]) -> PathBuf {
    let root = scratch::fresh("text-find");
    for (name, bytes) in files {
        let path = root.join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, bytes).unwrap();
    }
    root
}

fn never() -> bool {
    false
}

fn line(number: usize, text: &str) -> Line {
    Line { number, text: text.to_string() }
}

#[test]
fn a_file_is_told_with_the_lines_that_say_the_words_and_their_numbers() {
    let root = project(&[
        ("src/main.rs", b"fn main() {\n    let Needle = 1;\n    println!(\"a needle\");\n}\n"),
        ("README.md", b"nothing is said here\n"),
    ]);
    let found = find(&root, "needle", &never);
    assert_eq!(found.files.len(), 1, "{found:?}");
    assert_eq!(found.files[0].path, "src/main.rs");
    assert_eq!(found.files[0].lines, vec![line(2, "let Needle = 1;"), line(3, "println!(\"a needle\");")]);
    assert_eq!(found.files[0].more, 0);
    assert!(!found.cut);
}

#[test]
fn the_words_are_one_phrase_and_case_does_not_matter() {
    let root = project(&[("a.rs", b"pub FN Main() {}\nfn  main() {}\nmain fn\n")]);
    let found = find(&root, "  fn main ", &never);
    assert_eq!(found.files[0].lines, vec![line(1, "pub FN Main() {}")], "one space, as typed, and the ends of the words are trimmed");
    assert!(find(&root, "main main", &never).files.is_empty());
}

#[test]
fn one_letter_is_not_looked_for() {
    let root = project(&[("a.rs", b"a\nb\n")]);
    assert_eq!(find(&root, "a", &never), Found::default());
    assert_eq!(find(&root, "  a ", &never), Found::default());
    assert!(Needle::new("ab").is_some());
}

#[test]
fn the_lines_past_the_fifth_are_counted_and_not_told() {
    let text: String = (0..8).map(|n| format!("line {n} says needle\n")).collect();
    let root = project(&[("many.txt", text.as_bytes())]);
    let found = find(&root, "needle", &never);
    assert_eq!(found.files[0].lines.len(), MOST_LINES);
    assert_eq!(found.files[0].lines[4], line(5, "line 4 says needle"));
    assert_eq!(found.files[0].more, 3);
    // The list tells five, and the numbers of the other three are carried for F4 (b3828): it walks every line that says the words.
    assert_eq!(found.files[0].more_at, [6, 7, 8]);
}

#[test]
fn the_numbers_of_the_lines_that_f4_walks_past_the_listed_ones_are_held_to_a_bound_and_the_count_still_says_them_all() {
    // The same in a file that is not plain ASCII, which is looked through line by line.
    for letter in ["", "\u{e9}"] {
        let text: String = (1..=1000).map(|n| format!("{letter}line {n} says needle\n")).collect();
        let root = project(&[("many.txt", text.as_bytes())]);
        let found = find(&root, "needle", &never);
        let file = &found.files[0];
        assert_eq!(file.lines.len(), MOST_LINES, "{letter:?}");
        assert_eq!(file.more, 1000 - MOST_LINES, "the count says all the lines that are left: {letter:?}");
        assert_eq!(file.more_at.len(), MOST_WALK, "{letter:?}");
        assert!(file.more_at.iter().copied().eq(MOST_LINES + 1..=MOST_LINES + MOST_WALK), "the first of them, in order: {letter:?}");
    }
}

#[test]
fn a_line_is_found_at_the_end_of_a_file_with_no_break_and_with_windows_breaks() {
    let root = project(&[("crlf.txt", b"one\r\ntwo needle\r\nthree"), ("last.txt", b"first\nsecond\nneedle")]);
    let found = find(&root, "needle", &never);
    assert_eq!(found.files[0].path, "crlf.txt");
    assert_eq!(found.files[0].lines, vec![line(2, "two needle")], "no carriage return at the end of a shown line");
    assert_eq!(found.files[1].lines, vec![line(3, "needle")]);
}

#[test]
fn a_file_that_is_not_text_or_is_too_big_or_is_ignored_is_not_read() {
    let mut binary = b"needle ".to_vec();
    binary.push(0);
    binary.extend_from_slice(b" needle");
    let big = vec![b'x'; usize::try_from(MOST_FILE_BYTES).unwrap() + 1];
    let mut big_with_it = big.clone();
    big_with_it.extend_from_slice(b"\nneedle\n");
    let root = project(&[
        ("image.png", &binary),
        ("huge.log", &big_with_it),
        (".gitignore", b"target/\n"),
        ("target/out.txt", b"needle\n"),
        (".git/config", b"needle\n"),
        ("kept.txt", b"needle\n"),
    ]);
    let found = find(&root, "needle", &never);
    let paths: Vec<&str> = found.files.iter().map(|file| file.path.as_str()).collect();
    assert_eq!(paths, ["kept.txt"], "a zero byte, past two megabytes, left out by `.gitignore` and `.git` are all not read");
}

#[test]
fn a_look_stops_at_thirty_files_and_says_it_was_cut() {
    let names: Vec<String> = (0..45).map(|n| format!("f{n:02}.txt")).collect();
    let files: Vec<(&str, &[u8])> = names.iter().map(|name| (name.as_str(), b"needle\n".as_slice())).collect();
    let root = project(&files);
    let found = find(&root, "needle", &never);
    assert_eq!(found.files.len(), MOST_FILES);
    assert_eq!(found.files[0].path, "f00.txt");
    assert_eq!(found.files[29].path, "f29.txt", "the files are those that come first by path");
    assert!(found.cut);
    let few = project(&[("a.txt", b"needle\n"), ("b.txt", b"nothing\n")]);
    assert!(!find(&few, "needle", &never).cut, "a look that read every file is not cut");
}

#[test]
fn a_look_that_is_not_wanted_any_more_stops_and_is_cut() {
    let root = project(&[("a.txt", b"needle\n")]);
    let found = find(&root, "needle", &|| true);
    assert!(found.files.is_empty());
    assert!(found.cut);
}

#[test]
fn a_long_line_is_cut_around_the_words_at_whole_letters() {
    let family = "\u{1F468}\u{200d}\u{1F469}\u{200d}\u{1F467}\u{200d}\u{1F466}";
    let long = format!("{}{family}{family} needle {family}{}", "x".repeat(300), "y".repeat(300));
    let root = project(&[("long.txt", long.as_bytes()), ("near.txt", format!("    {}needle{}\n", "a".repeat(40), "b".repeat(400)).as_bytes())]);
    let found = find(&root, "needle", &never);
    let far = &found.files[0].lines[0].text;
    assert!(far.starts_with(GAP), "the start of the line is dropped when the words are far in it: {far}");
    assert!(far.contains(" needle "), "{far}");
    assert!(far.chars().count() <= MOST_SHOWN + 1, "{} letters", far.chars().count());
    assert!(!far.contains('\u{fffd}'), "no half of a letter: {far}");
    assert!(far.contains(family), "a family of emoji is whole or not there");
    let near = &found.files[1].lines[0].text;
    assert!(near.starts_with(&"a".repeat(40)), "the indent is gone and the start stays when the words are near it: {near}");
    assert!(near.ends_with(GAP) && near.chars().count() <= MOST_SHOWN + 1, "{near}");
}

#[test]
fn a_line_with_a_tab_a_control_character_and_a_bidi_override_is_shown_plain() {
    let root = project(&[("odd.txt", "\t\tkeep\tneedle\u{202e}here\u{7}\u{1b}[0m end\n".as_bytes())]);
    let found = find(&root, "needle", &never);
    assert_eq!(found.files[0].lines, vec![line(1, "keep needlehere  [0m end")], "the indent is gone, a control is a space, a bidi override is none");
}

#[test]
fn bytes_that_are_not_utf8_do_not_hide_a_line() {
    let root = project(&[("latin.txt", b"caf\xe9 needle \xff\xfe end\nplain needle\n")]);
    let found = find(&root, "needle", &never);
    assert_eq!(found.files[0].lines.len(), 2, "{found:?}");
    assert_eq!(found.files[0].lines[1], line(2, "plain needle"));
    assert!(found.files[0].lines[0].text.contains("needle"));
}

#[test]
fn words_with_a_letter_that_is_not_ascii_are_found_in_either_spelling() {
    for (what, one, other) in crate::fold::SPELLINGS {
        let text = format!("let before = 1;\nlet {other}tail = 2; // {what}\nlet after = 3;\n");
        let root = project(&[("spelled.txt", text.as_bytes())]);
        // The words are the one character, the file has the letter and its mark, and the other way round.
        let found = find(&root, &format!("{one}tail"), &never);
        assert_eq!(found.files.len(), 1, "{what}: {found:?}");
        assert_eq!(found.files[0].lines[0].number, 2, "{what}");
        let text = format!("let {one}tail = 2;\n");
        let root = project(&[("spelled.txt", text.as_bytes())]);
        assert_eq!(find(&root, &format!("{other}tail"), &never).files.len(), 1, "{what}, the other way round");
    }
    let root = project(&[("ru.txt", "Привет, МИР\nпока\n".as_bytes())]);
    let found = find(&root, "мир", &never);
    assert_eq!(found.files[0].lines, vec![line(1, "Привет, МИР")]);
}

#[test]
fn the_marks_are_the_chars_of_the_words_in_the_line() {
    assert_eq!(marks("ab", "xAbyaB"), vec![1, 2, 4, 5]);
    assert_eq!(marks("мир", "Привет, МИР, мир"), vec![8, 9, 10, 13, 14, 15]);
    assert_eq!(marks("aa", "aaa"), vec![0, 1], "stands of the words do not overlap");
    assert!(marks("a", "aaa").is_empty(), "too short to be looked for");
    assert!(marks("zz", "abc").is_empty());
}

#[test]
fn the_ascii_search_finds_the_first_stand_at_any_place_in_any_case() {
    assert_eq!(find_ascii(b"xxNEEDLExx", b"needle"), Some(2));
    assert_eq!(find_ascii(b"nee needle", b"needle"), Some(4));
    assert_eq!(find_ascii(b"needl", b"needle"), None);
    assert_eq!(find_ascii(b"", b"ab"), None);
    assert_eq!(find_ascii(b"ab", b"ab"), Some(0));
    assert_eq!(find_ascii(b"aab", b"ab"), Some(1));
}

/// Words that are typed on are looked for again at every pause (b2656): the project was listed again each time, a walk of every folder for each letter. The list of the
/// files is kept for the looks that follow each other, so a file that was made after the first of them is not in the list of the second; the lines of the files that are
/// in it are read afresh, so a line saved a moment ago is found.
#[test]
fn looks_that_follow_each_other_go_through_one_listing_of_the_project_and_read_the_lines_afresh() {
    // The lists of this test are its own: the program keeps eight for every project, and the tests that run at once look in a project each, so that the list of one is pushed out by the
    // looks of the others between its two looks.
    let lists = std::sync::Mutex::new(Vec::new());
    let root = project(&[("a.txt", b"needle\n")]);
    assert_eq!(find_with(&lists, &root, "need", &never).files.len(), 1);
    fs::write(root.join("b.txt"), b"needle\n").unwrap();
    assert_eq!(find_with(&lists, &root, "needle", &never).files.len(), 1, "the project is not listed again for the look that follows: the file made since is not in the list");
    fs::write(root.join("a.txt"), b"needle\nanother needle again\n").unwrap();
    let found = find_with(&lists, &root, "needle again", &never);
    assert_eq!(found.files.len(), 1, "{found:?}");
    assert_eq!(found.files[0].lines, vec![line(2, "another needle again")], "a line saved since is found: the lines are not kept");
}

/// The list is kept for a moment only, so that a file that is made is found by the look that comes after it (b2656).
#[test]
fn the_listing_of_a_project_is_kept_for_a_moment_and_made_again_after_it() {
    // The lists of this test are its own: it asks as of a time past the one that a list is kept for, and as of that time the lists that the tests that run at once just made are old.
    let lists = std::sync::Mutex::new(Vec::new());
    let root = project(&[("a.txt", b"needle\n")]);
    let then = Instant::now();
    assert_eq!(listing(&lists, &root, then).len(), 1);
    fs::write(root.join("b.txt"), b"needle\n").unwrap();
    assert_eq!(listing(&lists, &root, then + LISTING_KEPT - Duration::from_secs(1)).len(), 1, "a moment later it is the list that was made");
    assert_eq!(listing(&lists, &root, then + LISTING_KEPT + Duration::from_secs(1)).len(), 2, "and after the time that it is kept the folders are walked again, and the file is there");
    let other = project(&[("z.txt", b"needle\n"), ("y.txt", b"needle\n"), ("x.txt", b"needle\n")]);
    assert_eq!(listing(&lists, &other, then).len(), 3, "a project has its own list");
}
