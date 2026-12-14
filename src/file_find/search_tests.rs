//! The search of a list of paths for the words that were typed gives what it gave before it was made to run over three hundred thousand paths at each key (no text made for each path, a
//! path that has not the letters let go at once, the few that are shown put in order and not all that went with the words): the same paths, in the same order, with the same count, for plain
//! names, for names with spaces and capitals, and for the names of other alphabets in either spelling of a letter. The old way is kept below, word for word, as the thing to be held to.

use super::*;
use crate::testkit::{hostile, mutate::Rng};

/// `score` as it was: the path made small as a text of its own, and the last way of `word_score` read out of a text made of the folders and the name.
fn old_score(path: &str, words: &[String]) -> Option<i64> {
    let lower = crate::fold::lower(path);
    let name_at = lower.rfind('/').map_or(0, |at| at + 1);
    let (folders, name) = lower.split_at(name_at);
    let mut total = 0;
    for word in words {
        total += old_word_score(folders, name, word)?;
    }
    Some(total - lower.len() as i64)
}

fn old_word_score(folders: &str, name: &str, word: &str) -> Option<i64> {
    if name == word {
        return Some(5000);
    }
    if name.starts_with(word) {
        return Some(4000 - (name.len() - word.len()) as i64);
    }
    if let Some(at) = name.find(word) {
        return Some(3000 - at as i64);
    }
    if let Some(at) = folders.find(word) {
        return Some(2000 - at as i64);
    }
    if let Some(spread) = spread_of(name, word) {
        return Some(1500 - spread as i64);
    }
    let whole = format!("{folders}{name}");
    spread_of(&whole, word).map(|spread| 800 - spread as i64)
}

/// `find_counted` as it is: the old way for the words as typed, and, where no path goes with them, the old way for the same keys on the other layout (`fuzzy::other_layout`). The second asking is
/// the new fact of this pin (a query typed with the other layout on is found by what it meant); what is asked in each is as it was.
pub(crate) fn old_find_counted(files: &[String], query: &str, most: usize) -> (Vec<usize>, usize) {
    let typed = old_find_counted_for(files, query, most);
    if typed.1 > 0 {
        return typed;
    }
    match crate::fuzzy::other_layout(query) {
        Some(other) => old_find_counted_for(files, &other, most),
        None => typed,
    }
}

/// `find_counted` as it was: every path scored, all that went with the words put in order, the first `most` kept.
fn old_find_counted_for(files: &[String], query: &str, most: usize) -> (Vec<usize>, usize) {
    let words: Vec<String> = query.split_whitespace().map(|word| crate::fold::lower(&crate::os_paths::with_slashes(word))).collect();
    if words.is_empty() {
        return (Vec::new(), 0);
    }
    let mut scored: Vec<(i64, usize)> = files.iter().enumerate().filter_map(|(at, path)| old_score(path, &words).map(|score| (score, at))).collect();
    let total = scored.len();
    scored.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| files[a.1].len().cmp(&files[b.1].len())).then_with(|| files[a.1].cmp(&files[b.1])));
    scored.truncate(most);
    (scored.into_iter().map(|(_, at)| at).collect(), total)
}

/// Pieces of names: plain, with capitals, with a space, Russian in one spelling and in the other (`й` and `и` with its breve, `е` with its two dots), the dotted capital of Turkish, a letter and
/// its accent apart, a family of emoji, Chinese, a zero-width space.
const PIECES: &[&str] = &[
    "src", "lib", "main", "mod", "Workspace", "README", "chat_ui", "view", "draft", "tests", "Тесты", "модуль", "Мой файл", "my file", "docs", "a", "b", "x", "İstanbul", "ёж", "E\u{301}cole", "\u{439}",
    "\u{438}\u{306}od", "e\u{308}\u{436}", "👨\u{200d}👩\u{200d}👧\u{200d}👦", "日本語", "zero\u{200b}width", "ß", "ǅ",
];

const ENDINGS: &[&str] = &[".rs", ".md", ".txt", "", ".TOML", ".json", ".тест"];

/// `count` paths of the shape of a project's, none twice (a project lists a path once).
pub(crate) fn paths(seed: u64, count: usize) -> Vec<String> {
    let mut rng = Rng::new(seed);
    let mut out: Vec<String> = Vec::with_capacity(count);
    for _ in 0..count {
        let mut path = String::new();
        for _ in 0..rng.below(6) {
            path.push_str(PIECES[rng.below(PIECES.len())]);
            path.push('/');
        }
        path.push_str(PIECES[rng.below(PIECES.len())]);
        if rng.below(3) == 0 {
            path.push_str(PIECES[rng.below(PIECES.len())]);
        }
        path.push_str(ENDINGS[rng.below(ENDINGS.len())]);
        out.push(path);
    }
    out.sort();
    out.dedup();
    out
}

fn queries() -> Vec<String> {
    let mut out: Vec<String> = [
        "a", "e", "s", "rs", "mod", "SRC", "src/m", "s m", "\u{439}", "\u{438}\u{306}", "ёж", "Мой", "мой файл", "my file", "main.rs", "x y z", "workspace/", "chat_ui/view", "readme", "istanbul", "école",
        "ecole", "zzzz", "/", "日本", "\u{200b}", "ae", "tests/ т", "👨", " a  b ", "ß", "ǆ", "тест",
    ]
    .iter()
    .map(|query| query.to_string())
    .collect();
    out.extend(hostile::texts().into_iter().map(|(_, text)| text));
    out
}

#[test]
fn the_search_gives_what_it_gave_before_it_made_no_text_for_each_path() {
    for seed in 1..=3u64 {
        let files = paths(seed, 1500);
        for query in queries() {
            for most in [0usize, 1, 7, 40, 5000] {
                assert_eq!(find_counted(&files, &query, most), old_find_counted(&files, &query, most), "seed {seed}, query {query:?}, most {most}");
            }
        }
    }
}

#[test]
fn a_list_long_enough_to_be_trimmed_on_the_way_gives_what_it_gave_before() {
    // Longer than the number of paths that are kept before the ones behind are let go (`TRIM_AT`, or eight for each that is shown), so that the walk trims more than once, with many paths of
    // one score among them.
    for seed in [21u64, 22] {
        let files = paths(seed, 9000);
        assert!(files.len() > 8 * 300, "{} paths", files.len());
        for query in ["a", "e", "s", "rs", "mod", "src/m", "x y", "ё", "т", "main", "тест", "👨"] {
            for most in [1usize, 7, 40, 300] {
                assert_eq!(find_counted(&files, query, most), old_find_counted(&files, query, most), "seed {seed}, query {query:?}, most {most}");
            }
        }
    }
}

#[test]
fn a_path_is_scored_as_it_was_by_itself_too() {
    let files = paths(9, 1200);
    for query in queries() {
        let words: Vec<String> = query.split_whitespace().map(|word| crate::fold::lower(&crate::os_paths::with_slashes(word))).collect();
        for path in &files {
            assert_eq!(score(path, &words), old_score(path, &words), "path {path:?}, query {query:?}");
        }
    }
}

#[test]
fn the_first_of_a_list_by_an_order_are_kept_in_that_order_and_the_rest_let_go() {
    let sorted = |items: &[u32], most: usize| {
        let mut kept = items.to_vec();
        keep_first(&mut kept, most, |a, b| a.cmp(b));
        kept
    };
    assert_eq!(sorted(&[5, 3, 9, 1, 7], 3), [1, 3, 5]);
    assert_eq!(sorted(&[5, 3, 9, 1, 7], 5), [1, 3, 5, 7, 9]);
    assert_eq!(sorted(&[5, 3, 9, 1, 7], 50), [1, 3, 5, 7, 9]);
    assert_eq!(sorted(&[5, 3, 9, 1, 7], 0), Vec::<u32>::new());
    assert_eq!(sorted(&[], 4), Vec::<u32>::new());
    assert_eq!(sorted(&[2, 2, 2, 1], 2), [1, 2]);
}

fn strings(paths: &[&str]) -> Vec<String> {
    paths.iter().map(|path| path.to_string()).collect()
}

#[test]
fn a_file_the_thread_worked_on_stands_before_the_others_that_go_with_the_words_as_well() {
    let files = strings(&["a/lib.rs", "b/lib.rs", "c/lib.rs", "d/lib.rs"]);
    assert_eq!(find_recent_first(&files, &[], "lib", 3), ["a/lib.rs", "b/lib.rs", "c/lib.rs"], "with none worked on it is the order of `find`");
    assert_eq!(find_recent_first(&files, &strings(&["c/lib.rs"]), "lib", 3), ["c/lib.rs", "a/lib.rs", "b/lib.rs"]);
    // The latest first among the recent ones, and each file once whether it is in the list or not.
    assert_eq!(find_recent_first(&files, &strings(&["d/lib.rs", "c/lib.rs", "d/lib.rs"]), "lib", 4), ["d/lib.rs", "c/lib.rs", "a/lib.rs", "b/lib.rs"]);
}

#[test]
fn a_file_that_was_worked_on_never_goes_before_one_that_goes_better() {
    let files = strings(&["src/main.rs", "src/mainframe.rs", "docs/domain/readme.md"]);
    let recent = strings(&["src/domain_model.rs", "docs/domain/readme.md"]);
    // `main` begins the name of two files, is a piece of the name of one recent file and a piece of the folders of another: the recent ones come after the two, the better one first.
    assert_eq!(find_recent_first(&files, &recent, "main", 5), ["src/main.rs", "src/mainframe.rs", "src/domain_model.rs", "docs/domain/readme.md"]);
    // A recent file that has not the letters is not offered because it is recent.
    assert_eq!(find_recent_first(&files, &recent, "zzz", 5), Vec::<String>::new());
}

#[test]
fn a_recent_file_that_is_not_in_the_list_is_found_when_it_goes_with_the_words() {
    // The list is not read yet, or leaves out the folder that the file is in.
    assert_eq!(find_recent_first(&[], &strings(&["notes/todo.md", "notes/ideas.md"]), "todo", 5), ["notes/todo.md"]);
    assert_eq!(find_recent_first(&strings(&["todo.txt"]), &strings(&["notes/todo.md"]), "todo", 5), ["notes/todo.md", "todo.txt"]);
    assert_eq!(find_recent_first(&strings(&["todo.txt"]), &strings(&["notes/todo.md"]), "   ", 5), Vec::<String>::new(), "nothing typed asks `find_recent_first` for nothing");
    assert_eq!(find_recent_first(&strings(&["todo.txt"]), &strings(&["notes/todo.md"]), "todo", 0), Vec::<String>::new());
}

/// The first `most` of every path that there is, each with what it scores: a recent path with the bonus, in the order of `find_counted` and of two recent ones that score alike the later first.
/// The thing that `find_recent_first` has to give by a short way.
fn recent_first_by_the_long_way(files: &[String], recent: &[String], query: &str, most: usize) -> Vec<String> {
    let words: Vec<String> = query.split_whitespace().map(crate::fold::lower).collect();
    let mut all: Vec<(i64, usize, &String)> = Vec::new();
    for path in files.iter().chain(recent.iter()) {
        if all.iter().any(|(_, _, seen)| *seen == path) {
            continue;
        }
        if let Some(score) = score(path, &words) {
            let lately = recent.iter().position(|recent| recent == path);
            all.push((score + if lately.is_some() { RECENT_BONUS } else { 0 }, lately.unwrap_or(usize::MAX), path));
        }
    }
    all.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)).then_with(|| a.2.len().cmp(&b.2.len())).then_with(|| a.2.cmp(b.2)));
    all.into_iter().take(most).map(|(_, _, path)| path.clone()).collect()
}

#[test]
fn the_short_way_to_the_first_of_a_long_list_with_recent_files_gives_what_the_long_way_does() {
    for seed in 1..=12u64 {
        let mut rng = Rng::new(seed);
        let pieces = ["src", "lib", "main", "mod", "util", "chat", "view", "test", "core", "a", "b", "x_y", "draft", "offer"];
        let mut files: Vec<String> = Vec::new();
        for _ in 0..600 {
            let depth = 1 + rng.below(3);
            let mut path = String::new();
            for _ in 0..depth {
                path.push_str(pieces[rng.below(pieces.len())]);
                path.push('/');
            }
            path.push_str(pieces[rng.below(pieces.len())]);
            path.push_str(["", "_tests", "_2"][rng.below(3)]);
            path.push_str([".rs", ".md", ".toml"][rng.below(3)]);
            files.push(path);
        }
        files.sort();
        files.dedup();
        // Some of the recent files are in the list and some are not.
        let mut recent: Vec<String> = (0..9).map(|_| files[rng.below(files.len())].clone()).collect();
        recent.extend(strings(&["docs/main_notes.md", "src/offer/chat_view.rs"]));
        recent.dedup();
        for query in ["m", "ma", "main", "li", "chat", "src ma", "t", "of dr", "x_y", "zz", "re", "d"] {
            for most in [1, 3, 8, 40] {
                assert_eq!(
                    find_recent_first(&files, &recent, query, most),
                    recent_first_by_the_long_way(&files, &recent, query, most),
                    "seed {seed}, query {query:?}, most {most}"
                );
            }
        }
    }
}

/// The search over a list as long as a big project's gives the files and the count of paths that the search it replaced gave. What each costs is said in numbers with `--nocapture`, and
/// only to be looked at (no time is a rule of the tests); the same list ten times as long (`for pkg in 0..60`: three hundred thousand paths) is what to look at on a quiet machine.
#[test]
fn the_search_over_thirty_thousand_paths_gives_what_the_old_search_gave() {
    let mut files: Vec<String> = Vec::with_capacity(30_000);
    for pkg in 0..6 {
        for module in 0..50 {
            for file in 0..100 {
                files.push(format!("packages/pkg{pkg:03}/src/module{module:03}/component_{file:04}.rs"));
            }
        }
    }
    files.push("docs/the_needle_file.md".to_string());
    files.sort();
    for query in ["a", "ma", "comp", "component_00", "needle", "pkg004 mod", "zzz"] {
        let before = std::time::Instant::now();
        let old = old_find_counted(&files, query, 40);
        let old_ms = before.elapsed().as_secs_f64() * 1000.0;
        let before = std::time::Instant::now();
        let new = find_counted(&files, query, 40);
        let new_ms = before.elapsed().as_secs_f64() * 1000.0;
        assert_eq!(new, old, "{query}");
        eprintln!("search {query:>14}: old {old_ms:8.1} ms, new {new_ms:8.1} ms ({} paths went with it)", new.1);
    }
}
