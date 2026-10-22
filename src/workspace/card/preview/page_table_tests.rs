//! The page that a Markdown file makes is the text the library reads, and the rows of a table in it that have no pipe at the start have
//! one there (the owner's "таблицы ломаются!", 2026-10-22, `fix28_tables_rows_no_pipe`). The lines of the file as they are shown raw, which
//! the numbers and the picks go by, are not touched: only the page is.

use super::lines::{page_of, rows_of};
use std::path::Path;

#[test]
fn a_page_has_the_pipes_that_the_rows_of_its_tables_were_missing_and_the_raw_lines_do_not() {
    let text = "# Skills\n\n**Kind** | What\n--|--\n**Skill** | Knowledge\n*Rule* | Habits\n\nThe end.\n";
    let page = page_of(Path::new("/p/README.md"), text, false).expect("a Markdown file is a page");
    assert_eq!(&*page, "# Skills\n\n| **Kind** | What\n| --|--\n| **Skill** | Knowledge\n| *Rule* | Habits\n\nThe end.\n");
    let raw: Vec<String> = rows_of(text, None).iter().map(|row| row.text.to_string()).collect();
    assert_eq!(raw.join("\n") + "\n", text, "the lines that are picked are the file's own");
}

#[test]
fn a_page_with_no_table_to_mend_is_the_text_of_the_file() {
    for text in ["# Title\n\nWords with a | pipe.\n", "| a | b |\n|---|---|\n| *c* | d |\n", "a\tb\n", ""] {
        assert_eq!(page_of(Path::new("/p/notes.md"), text, false).as_deref(), Some(text));
    }
    // What is not a page is not one for a table either.
    assert_eq!(page_of(Path::new("/p/notes.txt"), "*a* | b\n--|--\n*c* | d\n", false), None);
    assert_eq!(page_of(Path::new("/p/notes.md"), "*a* | b\n--|--\n*c* | d\n", true), None);
}
