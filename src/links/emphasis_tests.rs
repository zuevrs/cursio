//! Where a written address ends when Markdown stands round it and nothing drew the marks: a program that prints `**https://example.com/docs**` has the link to `https://example.com/docs`, not to the
//! page with two stars at its end. A single star at the end of an address that nothing opened stays, as the glob that ends a path.

use super::*;

fn addresses(text: &str) -> Vec<String> {
    let chars: Vec<char> = text.chars().collect();
    find_addresses(&chars).into_iter().map(|range| chars[range].iter().collect()).collect()
}

#[test]
fn an_address_in_bold_or_italic_ends_before_the_closing_marks() {
    assert_eq!(addresses("see **https://example.com/docs** for it"), ["https://example.com/docs"]);
    assert_eq!(addresses("see *https://example.com/docs* for it"), ["https://example.com/docs"]);
    assert_eq!(addresses("**https://example.com/docs**"), ["https://example.com/docs"], "at the end of the line");
    assert_eq!(addresses("**https://example.com/docs**, and https://example.org/"), ["https://example.com/docs", "https://example.org/"]);
}

#[test]
fn bold_words_that_end_with_an_address_do_not_take_the_marks_into_it() {
    assert_eq!(addresses("**Docs: https://example.com/docs**"), ["https://example.com/docs"]);
    assert_eq!(addresses("see **the docs at https://example.com/docs** and then go on"), ["https://example.com/docs"]);
}

#[test]
fn what_ends_a_sentence_inside_the_marks_is_cut_as_it_is_outside_them() {
    assert_eq!(addresses("**(https://example.com/docs)**"), ["https://example.com/docs"], "a bracket that the marks stand outside of");
    assert_eq!(addresses("**https://example.com/docs.**"), ["https://example.com/docs"], "the full stop inside the bold");
    assert_eq!(addresses("**https://example.com/docs**."), ["https://example.com/docs"], "the full stop behind it");
}

#[test]
fn a_star_that_is_part_of_an_address_stays() {
    assert_eq!(addresses("see https://example.com/api/* for it"), ["https://example.com/api/*"], "a glob that ends a path");
    assert_eq!(addresses("https://example.com/a*b/c"), ["https://example.com/a*b/c"], "a star inside");
    assert_eq!(addresses("**https://example.com/a*b/c** x"), ["https://example.com/a*b/c"], "a star inside, with the marks round it");
    assert_eq!(addresses("https://example.com/"), ["https://example.com/"]);
}

#[test]
fn an_address_that_is_nothing_but_the_stars_after_its_scheme_is_no_address() {
    assert!(addresses("**https://**").is_empty());
    assert!(addresses("https://**").is_empty());
}
