//! The engine that the address field searches with (`browser_search`, the owner's row of the pack `pack_wv_set_links`): DuckDuckGo until the file says another, each engine's address with the
//! words as its one query, and what is typed that is a page or is refused goes to no engine at all. What the config says is in `config::browser_search_tests`; the row that sets it is in
//! `settings_ui`; the field that uses it is `browser_go` of the window.
use super::*;

#[test]
fn the_default_engine_is_the_one_that_was_always_there_and_every_engine_has_an_address_that_ends_in_its_query() {
    assert_eq!(SearchEngine::default(), SearchEngine::DuckDuckGo, "nothing changes for a person who sets nothing");
    assert_eq!(SearchEngine::default().address(), "https://duckduckgo.com/?q=");
    for engine in SearchEngine::ALL {
        let base = engine.address();
        assert!(base.starts_with("https://") && base.ends_with("q="), "{engine:?}: {base}");
        assert_eq!(typed_address_with("how to cook rice", engine).as_deref(), Ok(format!("{base}how+to+cook+rice").as_str()), "{engine:?}");
        assert_eq!(typed_address_with("cursio", engine).as_deref(), Ok(format!("{base}cursio").as_str()), "{engine:?}: one word that is no host is a question too");
    }
    // The engines are four, with four addresses, and no two are the same.
    let mut bases: Vec<&str> = SearchEngine::ALL.iter().map(|engine| engine.address()).collect();
    bases.sort_unstable();
    bases.dedup();
    assert_eq!(bases.len(), SearchEngine::ALL.len(), "{bases:?}");
    assert_eq!(typed_address("how to cook rice"), typed_address_with("how to cook rice", SearchEngine::DuckDuckGo), "`typed_address` is the default engine's");
}

#[test]
fn a_page_is_a_page_and_a_refused_line_is_refused_whatever_the_engine() {
    for engine in SearchEngine::ALL {
        assert_eq!(typed_address_with("example.com/a?b=c", engine).as_deref(), Ok("https://example.com/a?b=c"), "{engine:?}");
        assert_eq!(typed_address_with("localhost:3000", engine).as_deref(), Ok("http://localhost:3000"), "{engine:?}");
        for refused in ["file:///etc/passwd", "javascript:alert(1)", "data:text/html,<b>hi</b>", "ftp://example.com"] {
            assert!(typed_address_with(refused, engine).is_err(), "{engine:?}: {refused:?} is not searched for");
        }
        assert_eq!(typed_address_with("   ", engine), Err("Type an address.".to_string()), "{engine:?}");
        assert!(typed_address_with(&"word ".repeat(200_000), engine).is_err(), "{engine:?}: a paste is no question");
    }
}

#[test]
fn what_is_typed_is_one_query_of_the_engine_and_never_a_parameter_a_fragment_or_a_second_query() {
    for engine in SearchEngine::ALL {
        let base = engine.address();
        let url = typed_address_with("a&b=c #d?e \u{43f}\u{440}\u{438}\u{432}\u{435}\u{442}", engine).expect("a search");
        let query = url.strip_prefix(base).unwrap_or_else(|| panic!("{engine:?}: {url}"));
        assert!(!query.contains(['&', '#', '?', ' ', '=']), "{engine:?}: nothing typed is more than a word of the query: {query}");
        assert!(query.contains("%26") && query.contains("%23") && query.contains("%3F"), "{engine:?}: {query}");
        assert_eq!(url.matches("q=").count(), 1, "{engine:?}: one query: {url}");
    }
}
