//! The same keys on the other layout: a query typed with the Russian layout on finds the name that was meant, the form that was typed ranks first, and an English query that finds anything is
//! what it always was. The table of the keys is tested beside it (`layout.rs`).

use super::*;

fn strings(names: &[&str]) -> Vec<String> {
    names.iter().map(|name| name.to_string()).collect()
}

fn places(found: &Ranked) -> Vec<usize> {
    found.best.iter().map(|one| one.at).collect()
}

#[test]
fn a_query_typed_on_the_russian_layout_finds_the_name_it_meant() {
    let paths = strings(&["docs/readme.md", "src/main.rs", "src/workspace/card.rs", "Cargo.toml"]);
    // `ыкс` is `src`.
    let found = rank_paths("ыкс", &paths, 8);
    assert_eq!(found.total, 2);
    assert!(found.best.iter().all(|one| paths[one.at].starts_with("src/")), "{found:?}");
    // The dot of `main.rs` is the key of `ю`, and the name is found by it.
    assert_eq!(places(&rank_paths("ьфштюкы", &paths, 8)), vec![1]);
    // A capital letter of the Russian layout is the capital of the English one, and the search takes no notice of it.
    assert_eq!(places(&rank_paths("Ьфшт", &paths, 8)), vec![1]);
}

#[test]
fn the_form_that_was_typed_ranks_first_whatever_the_other_form_scores() {
    // The Russian name has the typed letters strewn through its words, and the English one is the whole of the other form: the other form scores the higher, and stands second.
    let paths = strings(&["src/main.rs", "разыскать_ключ_строки.txt"]);
    let found = rank_paths("ыкс", &paths, 8);
    assert_eq!(found.total, 2);
    assert_eq!(places(&found), vec![1, 0]);
    assert!(found.best[0].score < found.best[1].score, "it is the form that puts it first, not the score: {found:?}");
    // With room for one row only, it is the typed form's.
    assert_eq!(places(&rank_paths("ыкс", &paths, 1)), vec![1]);
    assert_eq!(rank_paths("ыкс", &paths, 1).total, 2);
}

#[test]
fn an_english_query_that_finds_something_finds_what_it_always_found() {
    // `ыкс.txt` is what the Russian layout's form of `src` would find, and it is not looked for, as `src` finds names as it was typed.
    let paths = strings(&["src/main.rs", "ыкс.txt", "docs/readme.md", "src/workspace/card.rs"]);
    let always = top(scan_paths("src", &paths, &mut None), 8);
    let found = rank_paths("src", &paths, 8);
    assert_eq!((found.total, &found.best), (always.total, &always.best));
    assert!(!places(&found).contains(&1), "{found:?}");
    // The same for a list of rows and for the lines of the history.
    let rows = [Cand { title: "Split right", detail: "", keywords: "" }, Cand { title: "Ыкс", detail: "", keywords: "" }];
    let typed = top(scan("spl", rows.iter().map(unkeyed_row), Reach::Any, Lead::Counts), 8);
    let found = rank("spl", rows.iter().copied(), 8);
    assert_eq!((found.total, &found.best), (typed.total, &typed.best));
}

fn unkeyed_row(cand: &Cand<'static>) -> (Cand<'static>, &'static str) {
    (*cand, "")
}

#[test]
fn an_english_query_that_finds_nothing_is_tried_on_the_russian_layout() {
    // `ghbdtn` is `привет`.
    let paths = strings(&["docs/привет.md", "src/main.rs"]);
    assert_eq!(places(&rank_paths("ghbdtn", &paths, 8)), vec![0]);
    // And where the other form finds nothing either, nothing is listed.
    assert_eq!(rank_paths("zzzzzz", &paths, 8).total, 0);
}

#[test]
fn the_rows_of_the_palette_and_the_lines_of_the_history_are_asked_both_ways() {
    let rows = [
        Cand { title: "Agent settings", detail: "", keywords: "" },
        Cand { title: "New tab", detail: "", keywords: "" },
        Cand { title: "Новая вкладка", detail: "", keywords: "" },
        Cand { title: "Закрыть вкладку", detail: "", keywords: "" },
    ];
    let titles = |query: &str| -> Vec<&str> { rank(query, rows.iter().copied(), 8).best.iter().map(|one| rows[one.at].title).collect() };
    // The English title, typed with the Russian layout on: `фпуте` is `agent`.
    assert_eq!(titles("фпуте"), vec!["Agent settings"]);
    // The Russian title, typed with the English layout on, which nothing in English matches: `yjdfz drkflrf` is `новая вкладка`.
    assert_eq!(titles("yjdfz drkflrf"), vec!["Новая вкладка"]);
    // A Russian query that finds Russian titles finds them as it did, and one that finds nothing in either layout finds nothing.
    let mut found = titles("вкладк");
    found.sort();
    assert_eq!(found, vec!["Закрыть вкладку", "Новая вкладка"]);
    assert!(titles("щщщ").is_empty());
    // What a row says besides its title is looked in on the other layout too: `ырщц` is `show`, a word of the second line.
    let rows = [Cand { title: "Review", detail: "show changes of the project", keywords: "" }];
    assert_eq!(rank("ырщц", rows.iter().copied(), 8).total, 1);
    // The history: `пше ыефегы` is `git status`.
    let lines = strings(&["cargo test", "git status", "ls -la"]);
    assert_eq!(places(&rank_lines("пше ыефегы", &lines, 8)), vec![1]);
}

#[test]
fn typing_it_letter_by_letter_gives_what_asking_for_it_whole_gives() {
    // A tree large enough to be kept between the keys, with names in both alphabets.
    let mut paths: Vec<String> = (0..120).map(|at| format!("src/part{at}/card_{at}.rs")).collect();
    paths.push("docs/ыкс.md".to_string());
    paths.push("заметки/card.md".to_string());
    let typed: Vec<char> = "ыкс.ьфштюкы".chars().collect();
    for end in 1..=typed.len() {
        let query: String = typed[..end].iter().collect();
        let stepped = rank_paths(&query, &paths, 8);
        let whole = rank_paths_both(&query, &paths, 8, &mut None, &mut None);
        assert_eq!((stepped.total, &stepped.best), (whole.total, &whole.best), "after {query:?}");
    }
}
