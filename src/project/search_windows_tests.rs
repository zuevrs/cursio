//! What `cursio project files --find` is given on Windows: the paths of the listing are written with `/` (git's way), and a person or an agent on Windows writes the part of a path that
//! it looks for with `\`, as the system does.

use super::*;

fn listing() -> Vec<String> {
    ["src/mcp/fuzz.rs", "src/mcp.rs", "src/ui/view.rs", "README.md"].iter().map(|path| path.to_string()).collect()
}

fn found<'a>(files: &'a [String], query: &str) -> Vec<&'a str> {
    search(files, query).into_iter().map(String::as_str).collect()
}

/// A part of a path that is written with `\` between its names is the part of the path that has `/` there: it finds what the same words with `/` find.
#[test]
fn a_part_of_a_path_that_is_written_with_backslashes_finds_what_it_finds_with_slashes() {
    let files = listing();
    assert_eq!(found(&files, r"src\mcp\"), ["src/mcp/fuzz.rs"]);
    assert_eq!(found(&files, r"mcp\fuzz.rs"), ["src/mcp/fuzz.rs"]);
    assert_eq!(found(&files, r"SRC\UI\view"), ["src/ui/view.rs"], "and in whatever case");
    assert_eq!(found(&files, "src/mcp/"), ["src/mcp/fuzz.rs"], "as it was with `/`");
}
