//! A thematic break of Markdown (`---`, `***`, `___`, `- - -` on a line of its own) is a block of its own, drawn as one hairline across the answer.
//! The library draws a rule as a box of one point in a colour that Cursio keeps clear on purpose (every
//! stroke of the library would come back with it), so a rule showed as a gap and nothing else. The drawing is in `window_tests/rule_block.rs`.

use super::*;

fn kinds(text: &str) -> Vec<&'static str> {
    blocks(text)
        .iter()
        .map(|part| match part {
            Block::Prose(_) => "prose",
            Block::Heading(..) => "heading",
            Block::Code { .. } => "code",
            Block::Quote(_) => "quote",
            Block::List(_) => "list",
            Block::Call(_) => "call",
            Block::Rule => "rule",
            Block::Fold { .. } => "fold",
        })
        .collect()
}

#[test]
fn a_rule_between_two_paragraphs_is_a_block_of_its_own_whichever_way_it_is_written() {
    for rule in ["---", "***", "___", "- - -", "* * *", "_ _ _", "----------", "  ---", "   ***", "---   ", "-  -  -", "- - - - - - - -"] {
        let text = format!("First words.\n\n{rule}\n\nSecond words.");
        assert_eq!(kinds(&text), ["prose", "rule", "prose"], "{rule:?}: {:?}", blocks(&text));
        assert_eq!(blocks(&text)[0], Block::Prose("First words.".into()), "{rule:?}");
        assert_eq!(blocks(&text)[2], Block::Prose("Second words.".into()), "{rule:?}");
    }
    // At the beginning and at the end, and after blocks that stand alone, with no blank line between.
    assert_eq!(kinds("---\n\nAfter."), ["rule", "prose"]);
    assert_eq!(kinds("Before.\n\n---"), ["prose", "rule"]);
    assert_eq!(kinds("# Title\n---\nbody"), ["heading", "rule", "prose"]);
    assert_eq!(kinds("```\ncode\n```\n---\nbody"), ["code", "rule", "prose"]);
    assert_eq!(kinds("- one\n- two\n---\nafter"), ["list", "rule", "prose"]);
    assert_eq!(kinds("- one\n- two\n* * *\nafter"), ["list", "rule", "prose"], "a rule of stars is no third item");
    assert_eq!(kinds("> said\n---\nafter"), ["quote", "rule", "prose"]);
    assert_eq!(kinds("One.\n\n---\n---\n\nTwo."), ["prose", "rule", "rule", "prose"]);
}

#[test]
fn what_is_not_a_rule_is_what_it_was() {
    // `---` straight under a line of words is the underline of a heading, which the library sets: it is not cut out.
    assert_eq!(kinds("Title\n---"), ["prose"]);
    assert_eq!(kinds("Title\n---\nbody"), ["prose"]);
    for text in [
        "--",
        "**",
        "---x",
        "--- a",
        "-*-",
        "***bold***",
        "---|---",
        "|---|---|",
        "    ---",
        "\t---",
        "- - -x",
        "text\n\n--",
        "a --- b",
    ] {
        assert!(!kinds(text).contains(&"rule"), "{text:?} is no rule: {:?}", blocks(text));
    }
    // In code, in a quotation and in the item of a list it is as written there.
    assert_eq!(kinds("```\n---\n```"), ["code"]);
    assert_eq!(blocks("```\n---\n```"), vec![Block::Code { lang: String::new(), code: "---".into() }]);
    assert_eq!(kinds("> ---"), ["quote"]);
    assert_eq!(kinds("- item\n  ---"), ["list"]);
    // A table's rule line is the table's.
    assert_eq!(kinds("| a | b |\n|---|---|\n| 1 | 2 |"), ["prose"]);
}

#[test]
fn a_rule_is_found_by_no_search_and_equals_another() {
    let said = SharedBlock::from_block(Block::Rule);
    let asks = |words: &str| said.says(&crate::find_kit::Matcher::new(words, crate::find_kit::Options::default()));
    assert!(!asks("-") && !asks("rule"));
    assert!(said.matches_block(&Block::Rule) && !said.matches_block(&Block::Prose("---".into())));
}

#[test]
fn a_flood_of_rules_and_a_rule_of_a_megabyte_are_cut_in_one_pass() {
    let flood = "---\n".repeat(50_000);
    assert_eq!(blocks(&flood).len(), 50_000);
    let long = "-".repeat(1 << 20);
    assert_eq!(blocks(&long), vec![Block::Rule]);
    let spaced = "- ".repeat(500_000);
    assert_eq!(blocks(&spaced), vec![Block::Rule]);
    // A line that is nearly one and then is not: read to its end once, and words.
    let almost = format!("{}x", "-".repeat(1 << 20));
    assert_eq!(kinds(&almost), ["prose"]);
}
