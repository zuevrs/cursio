//! A folder or a file that is named with brackets, as the routes of a web framework are: `app/[id]/page.tsx`, `app/(auth)/login/page.tsx`, `routes/[[...slug]]/+page.svelte`
//! (`paths::path_marks`). The brackets that stand in such a name are part of the path, so a click on the line a compiler prints for it finds the file; every other bracket still
//! ends a path, as it always did.

use super::paths::{self, written_around};

fn chars(text: &str) -> Vec<char> {
    text.chars().collect()
}

fn paths_of(text: &str) -> Vec<String> {
    paths::all_written(&chars(text)).into_iter().map(|written| written.path).collect()
}

#[test]
fn the_brackets_of_a_route_folder_or_file_are_part_of_the_path() {
    assert_eq!(paths_of("error in app/[id]/page.tsx now"), ["app/[id]/page.tsx"]);
    assert_eq!(paths_of("./src/app/(auth)/login/page.tsx"), ["./src/app/(auth)/login/page.tsx"]);
    assert_eq!(paths_of("routes/[[...slug]]/+page.svelte"), ["routes/[[...slug]]/+page.svelte"]);
    assert_eq!(paths_of("app/(.)photo/[id]/page.tsx"), ["app/(.)photo/[id]/page.tsx"]);
    assert_eq!(paths_of("pages/api/[...all].ts"), ["pages/api/[...all].ts"]);
    assert_eq!(paths_of("Error: ENOENT, open '/x/app/[id]/page.tsx'"), ["/x/app/[id]/page.tsx"]);
}

#[test]
fn the_line_and_the_column_after_a_bracketed_name_are_read_as_ever_from_any_character_of_it() {
    let text = chars("at app/[locale]/(shop)/page.tsx:12:5)");
    let first = text.iter().position(|ch| *ch == 'l').expect("a letter of the path");
    let found = written_around(&text, first).expect("a path");
    assert_eq!((found.path.as_str(), found.line, found.column), ("app/[locale]/(shop)/page.tsx", Some(12), Some(5)));
    // The brackets are on the path as the letters are: the same path is found from each of its characters.
    for place in found.range.clone() {
        assert_eq!(written_around(&text, place).as_ref(), Some(&found), "at {place}");
    }
}

#[test]
fn a_bracket_that_is_not_in_a_name_still_ends_the_path() {
    assert_eq!(paths_of("(src/a.js:10:5)"), ["src/a.js"]);
    assert_eq!(paths_of("see [src/a.rs] and (b/c.rs)"), ["src/a.rs", "b/c.rs"]);
    assert_eq!(paths_of("[docs](/docs/b.md)"), ["/docs/b.md"]);
    assert_eq!(paths_of("open(/etc/hosts)"), ["/etc/hosts"]);
    assert_eq!(paths_of("a/b.rs[3] c/d.rs(4)"), ["a/b.rs", "c/d.rs"]);
}

#[test]
fn a_bracket_that_is_not_closed_by_its_mate_is_not_in_the_path() {
    for text in ["app/[id/page.tsx", "app/(id]/page.tsx", "app/[id )/page.tsx"] {
        let found = paths_of(text);
        assert!(found.iter().all(|path| !path.chars().any(|ch| "[]()".contains(ch))), "{text:?}: {found:?}");
    }
}

#[test]
fn a_line_of_brackets_and_slashes_is_read_at_every_character_without_a_panic() {
    for text in ["/[", "/[]", "/[[]", "/(/)", "[/]", "//[[[[[", "/[a/[b]]/c.rs", "/((((((a))))))/b.rs", "/[[a]]]/x.rs:1", ")(/", "/[(])/a.rs", "/[a b]/c.rs"] {
        let line = chars(text);
        for at in 0..=line.len() {
            if let Some(written) = written_around(&line, at) {
                let covered: String = line[written.range.clone()].iter().collect();
                assert!(written.range.contains(&at) && covered.starts_with(&written.path), "{text:?} at {at}: {written:?}");
            }
        }
        for written in paths::all_written(&line) {
            assert!(written.range.end <= line.len(), "{text:?}: {written:?}");
        }
    }
}
