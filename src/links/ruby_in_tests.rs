//! Ruby words a place as `a.rb:12:in 'run'` (the backtrace of `ruby`, `rails` and `rspec`: `from /app/a.rb:12:in 'block in <main>'`, `# ./spec/a_spec.rb:7:in 'block (2 levels)'`): the `:in` after the line is
//! the next word and no part of the path, so the path is a link at its line and the underline stops at the number.

use super::odd_names_tests::around;
use super::paths;

#[test]
fn the_in_after_the_line_of_a_ruby_backtrace_is_not_part_of_the_path() {
    for (text, needle, path, line, under) in [
        ("from /app/lib/a.rb:12:in 'block in <main>'", "a.rb", "/app/lib/a.rb", 12, "/app/lib/a.rb:12"),
        ("# ./spec/a_spec.rb:7:in `block (2 levels) in <top (required)>'", "a_spec", "./spec/a_spec.rb", 7, "./spec/a_spec.rb:7"),
        ("\tfrom app/models/user.rb:345:in `each'", "user.rb", "app/models/user.rb", 345, "app/models/user.rb:345"),
        ("a.rb:1:in 'Integer#/'", "a.rb", "a.rb", 1, "a.rb:1"),
        ("lib/a.rb:12:in", "a.rb", "lib/a.rb", 12, "lib/a.rb:12"),
    ] {
        let written = around(text, needle).unwrap_or_else(|| panic!("no path in {text:?} at {needle}"));
        let chars: Vec<char> = text.chars().collect();
        let underlined: String = chars[written.range.clone()].iter().collect();
        assert_eq!((written.path.as_str(), written.line, underlined.as_str()), (path, Some(line), under), "{text:?} at {needle}");
    }
}

#[test]
fn an_in_that_does_not_follow_a_line_is_left_as_it_was() {
    // The pointer on the `in` itself is on no link, and a word that only begins with `in` is no `:in`.
    assert!(around("lib/a.rb:12:in 'run'", ":in").is_none());
    for (text, needle) in [("src/a.rs:in 'x'", "a.rs"), ("src/a.rs:12:index", "a.rs"), ("src/a.rs:12:5:inside", "a.rs")] {
        assert!(around(text, needle).is_none(), "{text:?}");
    }
    let found = paths::all_written(&"from /app/a.rb:12:in 'x', then /app/b.rb:3:in 'y'".chars().collect::<Vec<_>>());
    assert_eq!(found.iter().map(|written| (written.path.as_str(), written.line)).collect::<Vec<_>>(), [("/app/a.rb", Some(12)), ("/app/b.rb", Some(3))]);
}
