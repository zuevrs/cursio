//! A Markdown file that begins with front matter (a `SKILL.md`, an `AGENTS.md` with a header) set as a page (`b434`, T3 Code's #25804). The library
//! reads `---`, a line, `---` as a rule and a heading, so the page opened with a big heading made of the header; the page now holds the header as
//! a quiet block of code and the body after it. The page is read here as the library reads it (`ParseOptions::gfm()`, which has no front matter
//! of its own), and the lines of the file as they are shown raw are never touched.

use super::lines::{page_of, rows_of};
use markdown::mdast::Node;
use markdown::{ParseOptions, to_mdast};
use std::path::Path;

/// The words of a node as a person reads them: the text of its parts with nothing between.
fn plain(node: &Node) -> String {
    match node {
        Node::Text(text) => text.value.clone(),
        Node::InlineCode(code) => code.value.clone(),
        other => other.children().map(|kids| kids.iter().map(plain).collect::<String>()).unwrap_or_default(),
    }
}

/// The blocks of a page, as the library reads them from the top, each in one line: `heading 2: name: x`, `rule`, `code yaml: a / b`.
fn blocks(page: &str) -> Vec<String> {
    let Node::Root(root) = to_mdast(page, &ParseOptions::gfm()).expect("the library reads any text") else { panic!("a document has a root") };
    root.children
        .iter()
        .map(|node| match node {
            Node::Heading(heading) => format!("heading {}: {}", heading.depth, plain(node)),
            Node::ThematicBreak(_) => "rule".to_string(),
            Node::Code(code) => format!("code {}: {}", code.lang.as_deref().unwrap_or(""), code.value.replace('\n', " / ")),
            Node::Paragraph(_) => format!("paragraph: {}", plain(node)),
            other => format!("{other:?}").chars().take(24).collect(),
        })
        .collect()
}

fn page(text: &str) -> String {
    page_of(Path::new("/p/SKILL.md"), text, false).expect("a Markdown file is a page").to_string()
}

#[test]
fn the_front_matter_of_a_file_is_not_read_as_a_rule_and_a_heading() {
    assert_eq!(blocks(&page("---\nname: x\n---\n# T\n")), ["code yaml: name: x", "heading 1: T"]);
}

#[test]
fn a_skill_file_keeps_each_line_of_its_header_and_its_body_after_it() {
    let text = "---\nname: pdf-tools\ndescription: Read a PDF: pages, text and tables. Use when a file ends in .pdf\nallowed-tools:\n  - Read\n  - Bash(pdftotext:*)\n---\n\n# PDF tools\n\nFirst, ask.\n";
    assert_eq!(
        blocks(&page(text)),
        [
            "code yaml: name: pdf-tools / description: Read a PDF: pages, text and tables. Use when a file ends in .pdf / allowed-tools: /   - Read /   - Bash(pdftotext:*)",
            "heading 1: PDF tools",
            "paragraph: First, ask.",
        ]
    );
}

#[test]
fn a_text_that_is_not_front_matter_is_the_page_it_was() {
    for text in [
        // No closing line: the rest of the file is not a header.
        "---\nname: x\n# T\n",
        // A rule at the head and another one later, with words between that no header holds.
        "---\nSome words that are no header.\n\n---\nMore.\n",
        // A header begins at the first line of the file and at nothing later.
        "\n---\nname: x\n---\n# T\n",
        "# T\n\n---\nname: x\n---\n",
        // The line that opens it is only `---`.
        "--- title\nname: x\n---\n# T\n",
        "----\nname: x\n----\n# T\n",
    ] {
        assert_eq!(page(text), text, "{text:?} is read as it is written");
    }
}

#[test]
fn a_header_with_windows_line_ends_and_a_mark_of_order_is_one_too() {
    let text = "\u{feff}---\r\nname: x\r\ndescription: y\r\n---\r\n# T\r\n";
    assert_eq!(blocks(&page(text)), ["code yaml: name: x / description: y", "heading 1: T"]);
}

#[test]
fn a_header_with_nothing_in_it_is_gone_and_a_file_that_is_only_a_header_is_a_block_of_code() {
    assert_eq!(blocks(&page("---\n---\n# T\n")), ["heading 1: T"]);
    assert_eq!(blocks(&page("---\n\n---\n# T\n")), ["heading 1: T"]);
    assert_eq!(blocks(&page("---\nname: x\n---\n")), ["code yaml: name: x"]);
}

#[test]
fn a_header_that_holds_a_fence_of_its_own_is_not_closed_by_it() {
    let text = "---\nnote: ```not a fence```\nsay: |\n  ```\n---\n# T\n";
    assert_eq!(blocks(&page(text)), ["code yaml: note: ```not a fence``` / say: | /   ```", "heading 1: T"]);
}

#[test]
fn the_lines_of_the_file_as_they_are_shown_raw_are_not_touched() {
    let text = "---\nname: x\n---\n# T\n";
    let raw: Vec<String> = rows_of(text, None).iter().map(|row| row.text.to_string()).collect();
    assert_eq!(raw, ["---", "name: x", "---", "# T"]);
}
