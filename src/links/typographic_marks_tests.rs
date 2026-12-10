//! Marks of ordinary prose that stand right behind an address with no blank: the curly quote that closes a quoted address (`“https://example.com/docs”`), which ends the address as any mark of the
//! sentence does, and the em dash that a writer puts after a word with no blank round it (`https://example.com/docs—and`), which no address has.

use super::*;

fn addresses(text: &str) -> Vec<String> {
    let chars: Vec<char> = text.chars().collect();
    find_addresses(&chars).into_iter().map(|range| chars[range].iter().collect()).collect()
}

#[test]
fn a_curly_quote_that_closes_a_quoted_address_is_not_part_of_it() {
    assert_eq!(addresses("see \u{201c}https://example.com/docs\u{201d} for more"), ["https://example.com/docs"]);
    assert_eq!(addresses("see \u{2018}https://example.com/docs\u{2019} for more"), ["https://example.com/docs"]);
    assert_eq!(addresses("\u{201c}https://example.com/docs.\u{201d}"), ["https://example.com/docs"]);
    assert_eq!(addresses("\u{201c}https://example.com/docs,\u{201d} she said"), ["https://example.com/docs"]);
    // Where the mark stands inside an address it is the address's own.
    assert_eq!(addresses("https://example.com/it\u{2019}s ok"), ["https://example.com/it\u{2019}s"]);
}

#[test]
fn an_em_dash_after_an_address_ends_it() {
    assert_eq!(addresses("https://example.com/docs\u{2014}the page says"), ["https://example.com/docs"]);
    assert_eq!(addresses("see https://example.com/a\u{2014}or https://example.com/b\u{2014}either"), ["https://example.com/a", "https://example.com/b"]);
    // An en dash is a letter of names (`Paris–Roubaix`) and stays.
    assert_eq!(addresses("https://en.wikipedia.org/wiki/Paris\u{2013}Roubaix"), ["https://en.wikipedia.org/wiki/Paris\u{2013}Roubaix"]);
}
