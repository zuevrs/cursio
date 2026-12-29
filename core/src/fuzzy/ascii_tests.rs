//! A query in another script against names that are all ASCII: the one look at a name that passes it over must answer as taking the name apart does.

use super::*;

#[test]
fn letters_of_another_script_are_in_no_name_that_is_plain_ascii() {
    // The answer of the one look at a name is the answer of taking the name apart, for every pair here.
    let queries = ["клод", "Клод Код", "карта", "ß", "ſ", "é", "e\u{301}", "ünicode", "日本", "œuvre"];
    let names = ["src/main.rs", "Cargo.toml", "docs/README.md", "a", "ss", "s", "e", "unicode", "oeuvre", "src/workspace/card.rs"];
    for query in queries {
        let wanted = Wanted::new(query);
        for name in names {
            let apart = fuzzy_folded(&crate::fold::form(query), &crate::fold::form(name)).map(|(score, places)| (score, firm(name, &places)));
            assert_eq!(wanted.score(name), apart, "query {query:?} in {name:?}");
        }
    }
    // A letter that is another form of an ASCII letter (the Kelvin sign is a `K` in the one form) is an ASCII letter and is found as one.
    assert!(Wanted::new("\u{212a}elvin").score("src/kelvin.rs").is_some());
    // And a name that is not ASCII is looked in by the letters, as it was.
    assert_eq!(rank_paths("карта", &["src/карта.rs".to_string()], 3).total, 1);
}
