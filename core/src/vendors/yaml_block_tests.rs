//! The text editor of a YAML block that Cursio owns (`yaml_block.rs`): what goes into a file, what comes out of it again, and what is refused in words. The file
//! is a person's, so every test that adds a block also takes it out and holds the result to the first text byte for byte.

use super::yaml_block::{Block, is_key_line, names_under, put, quoted, seen, take};

const HOOKS: Block = Block::new("hooks", "hooks");
const SERVERS: Block = Block::new("mcp_servers", "MCP servers");

fn body() -> Vec<String> {
    vec!["hooks:".to_string(), "  pre_llm_call:".to_string(), "    - command: \"x hook hermes\"".to_string()]
}

fn added(text: &str) -> String {
    put(Some(text), &HOOKS, &body(), "cursio hooks uninstall hermes").unwrap().expect("a change")
}

/// A file as Hermes writes one: comments, keys, a nested mapping, the examples that are commented out.
const PERSON: &str = "# Hermes settings\nmodel:\n  default: glm\n  provider: custom\n\n# hooks:\n#   pre_llm_call:\n#     - command: \"x\"\nhooks_auto_accept: false\nagent:\n  hooks:\n    keep: 1\n";

#[test]
fn a_block_goes_after_the_last_line_and_comes_out_again_byte_for_byte() {
    let new = added(PERSON);
    assert!(new.starts_with(PERSON), "what was there is not touched");
    let block = &new[PERSON.len()..];
    assert!(block.starts_with("# >>> Cursio hooks >>>"), "{block}");
    assert!(block.ends_with("# <<< Cursio hooks <<<\n"), "{block}");
    assert!(block.contains("\nhooks:\n  pre_llm_call:\n    - command: \"x hook hermes\"\n"), "{block}");
    assert_eq!(take(Some(&new), &HOOKS).unwrap().as_deref(), Some(PERSON), "taking it out gives the first text");
}

#[test]
fn the_opening_line_says_what_takes_the_block_out() {
    let new = added("a: 1\n");
    let first = new.lines().nth(1).unwrap();
    assert!(first.contains("`cursio hooks uninstall hermes`"), "{first}");
}

#[test]
fn putting_the_same_block_again_changes_nothing() {
    let once = added(PERSON);
    assert_eq!(put(Some(&once), &HOOKS, &body(), "cursio hooks uninstall hermes").unwrap(), None);
}

#[test]
fn a_file_with_no_final_line_end_gets_a_line_end_and_a_block_with_none_and_has_none_again() {
    let first = "a: 1\nb:\n  c: 2";
    let new = added(first);
    assert!(new.starts_with("a: 1\nb:\n  c: 2\n# >>> Cursio hooks >>>"), "{new}");
    assert!(!new.ends_with('\n'), "the block is the end of the file, with no line end of its own");
    assert_eq!(take(Some(&new), &HOOKS).unwrap().as_deref(), Some(first));
    // Put again at the end of such a file: nothing moves.
    assert_eq!(put(Some(&new), &HOOKS, &body(), "cursio hooks uninstall hermes").unwrap(), None);
}

#[test]
fn a_file_with_crlf_gets_a_block_with_crlf_and_comes_back_as_it_was() {
    let first = "a: 1\r\nb:\r\n  c: 2\r\n";
    let new = added(first);
    assert!(new.starts_with(first));
    let block = &new[first.len()..];
    assert!(block.lines().count() >= 5);
    assert_eq!(block.matches("\r\n").count(), block.matches('\n').count(), "every line end of the block is CRLF: {block:?}");
    assert_eq!(take(Some(&new), &HOOKS).unwrap().as_deref(), Some(first));
    // The same with no final line end.
    let bare = "a: 1\r\nb: 2";
    let new = added(bare);
    assert_eq!(new.matches("\r\n").count(), new.matches('\n').count(), "{new:?}");
    assert!(!new.ends_with('\n'));
    assert_eq!(take(Some(&new), &HOOKS).unwrap().as_deref(), Some(bare));
}

#[test]
fn an_empty_or_missing_file_gets_only_the_block_and_gives_back_an_empty_file() {
    let new = put(None, &HOOKS, &body(), "u").unwrap().unwrap();
    assert!(new.starts_with("# >>> Cursio hooks >>>") && new.ends_with("# <<< Cursio hooks <<<\n"), "{new}");
    assert_eq!(take(Some(&new), &HOOKS).unwrap().as_deref(), Some(""));
    assert_eq!(put(Some(""), &HOOKS, &body(), "u").unwrap().as_deref(), Some(new.as_str()));
}

#[test]
fn another_body_replaces_the_block_in_its_place() {
    let first = "a: 1\n";
    let mut text = added(first);
    text.push_str("after: 2\n");
    let other = vec!["hooks:".to_string(), "  on_session_end:".to_string(), "    - command: \"y\"".to_string()];
    let new = put(Some(&text), &HOOKS, &other, "u").unwrap().unwrap();
    assert!(new.contains("on_session_end") && !new.contains("pre_llm_call"), "{new}");
    assert!(new.ends_with("# <<< Cursio hooks <<<\nafter: 2\n"), "what came after the block stays after it: {new}");
    assert_eq!(take(Some(&new), &HOOKS).unwrap().as_deref(), Some("a: 1\nafter: 2\n"));
}

#[test]
fn a_hooks_key_of_the_persons_is_refused_in_words_and_never_touched() {
    for own in ["hooks:\n  pre_llm_call: []\n", "hooks: {}\n", "hooks:\n", "\"hooks\":\n  a: 1\n", "'hooks' :\n  a: 1\n", "hooks:   # mine\n  a: 1\n"] {
        let text = format!("model: x\n{own}");
        let problem = put(Some(&text), &HOOKS, &body(), "u").unwrap_err();
        assert!(problem.contains("`hooks:` of its own") && problem.contains("line 2") && problem.contains("never changes a line of yours"), "{own:?}: {problem}");
    }
}

#[test]
fn what_looks_like_the_key_but_is_not_the_key_is_no_refusal() {
    for other in [PERSON, "hooks_auto_accept: true\n", "  hooks:\n    a: 1\n", "# hooks:\n", "xhooks: 1\n", "key: hooks:\n"] {
        assert!(put(Some(other), &HOOKS, &body(), "u").unwrap().is_some(), "{other:?}");
    }
}

#[test]
fn a_second_key_of_the_persons_beside_the_block_is_refused_and_is_told_by_seen() {
    let text = format!("{}hooks:\n  mine: []\n", added("a: 1\n"));
    let problem = put(Some(&text), &HOOKS, &body(), "u").unwrap_err();
    assert!(problem.contains("`hooks:` of its own"), "{problem}");
    let found = seen(Some(&text), &HOOKS).unwrap();
    assert!(found.body.is_some() && found.own_line.is_some(), "{:?}", found.own_line);
    // And the block alone has no key of the person's.
    let alone = seen(Some(&added("a: 1\n")), &HOOKS).unwrap();
    assert_eq!(alone.own_line, None);
    assert_eq!(alone.body.unwrap(), body());
}

#[test]
fn marks_that_are_not_in_order_are_refused_and_nothing_is_taken_out() {
    let once = added("a: 1\n");
    let open = "# >>> Cursio hooks >>> x\n";
    let close = "# <<< Cursio hooks <<<\n";
    let twice = format!("{once}{once}");
    let backwards = format!("a: 1\n{close}b: 2\n{open}");
    let no_close = format!("a: 1\n{open}hooks:\n");
    let no_open = format!("a: 1\nhooks:\n{close}");
    for broken in [twice, backwards, no_close, no_open] {
        let problem = put(Some(&broken), &HOOKS, &body(), "u").unwrap_err();
        assert!(problem.contains("marks of Cursio's hooks lines more than once, or one without the other"), "{problem}");
        assert!(take(Some(&broken), &HOOKS).is_err());
        assert!(seen(Some(&broken), &HOOKS).is_err());
    }
}

#[test]
fn a_file_that_is_one_flow_mapping_or_one_list_is_refused() {
    for flow in ["{a: 1}\n", "---\n{a: 1}\n", "# top\n[a, b]\n", "- hooks: 1\n- b\n", "-\n"] {
        let problem = put(Some(flow), &HOOKS, &body(), "u").unwrap_err();
        assert!(problem.contains("not as lines of keys"), "{flow:?}: {problem}");
    }
}

#[test]
fn taking_a_block_that_is_not_there_gives_none() {
    assert_eq!(take(Some(PERSON), &HOOKS).unwrap(), None);
    assert_eq!(take(None, &HOOKS).unwrap(), None);
}

#[test]
fn two_blocks_of_different_names_live_in_one_file() {
    let both = {
        let first = added("a: 1\n");
        put(Some(&first), &SERVERS, &["mcp_servers:".to_string(), "  one:".to_string(), "    command: x".to_string()], "u2").unwrap().unwrap()
    };
    assert!(both.contains("# >>> Cursio hooks >>>") && both.contains("# >>> Cursio MCP servers >>>"), "{both}");
    let without_hooks = take(Some(&both), &HOOKS).unwrap().unwrap();
    assert!(without_hooks.contains("Cursio MCP servers") && !without_hooks.contains("Cursio hooks"), "{without_hooks}");
    let none = take(Some(&without_hooks), &SERVERS).unwrap().unwrap();
    assert_eq!(none, "a: 1\n");
}

#[test]
fn a_key_line_is_the_key_at_the_first_column_and_nothing_else() {
    assert!(is_key_line("hooks:", "hooks"));
    assert!(is_key_line("hooks: {}", "hooks"));
    assert!(is_key_line("hooks :", "hooks"));
    assert!(is_key_line("\"hooks\":", "hooks"));
    assert!(is_key_line("'hooks': x", "hooks"));
    assert!(!is_key_line(" hooks:", "hooks"), "indented is a nested key");
    assert!(!is_key_line("# hooks:", "hooks"));
    assert!(!is_key_line("hooks_auto_accept: false", "hooks"));
    assert!(!is_key_line("hooks", "hooks"));
    assert!(!is_key_line("hooks:x", "hooks"), "a colon with no space after it is part of a word");
    assert!(!is_key_line("\"hooks:", "hooks"));
}

#[test]
fn the_names_under_a_key_are_its_first_level_keys_in_order() {
    let text = "model: x\nmcp_servers:\n  # the first\n  github:\n    command: npx\n    args:\n      - \"-y\"\n    env:\n      TOKEN: x\n\n  \"docs site\":\n    url: https://example.invalid/mcp\n  'third':\n    command: y\nother:\n  fake:\n    a: 1\n";
    assert_eq!(names_under(text, "mcp_servers").unwrap(), Some(vec!["github".to_string(), "docs site".to_string(), "third".to_string()]));
}

#[test]
fn a_key_with_nothing_under_it_has_no_names_and_a_missing_key_is_none() {
    assert_eq!(names_under("a: 1\nmcp_servers:\nb: 2\n", "mcp_servers").unwrap(), Some(vec![]));
    assert_eq!(names_under("mcp_servers: {}\n", "mcp_servers").unwrap(), Some(vec![]));
    assert_eq!(names_under("mcp_servers: ~\n", "mcp_servers").unwrap(), Some(vec![]));
    assert_eq!(names_under("mcp_servers:   # none yet\n", "mcp_servers").unwrap(), Some(vec![]));
    assert_eq!(names_under("# mcp_servers:\n#   a:\n", "mcp_servers").unwrap(), None);
    assert_eq!(names_under("", "mcp_servers").unwrap(), None);
}

#[test]
fn what_cannot_be_read_is_said_and_no_count_is_given() {
    let one_line = names_under("mcp_servers: {a: {command: x}}\n", "mcp_servers").unwrap_err();
    assert!(one_line.contains("on one line"), "{one_line}");
    let tab = names_under("mcp_servers:\n\ta:\n", "mcp_servers").unwrap_err();
    assert!(tab.contains("tab"), "{tab}");
    let list = names_under("mcp_servers:\n  - a\n  - b\n", "mcp_servers").unwrap_err();
    assert!(list.contains("cannot read"), "{list}");
}

#[test]
fn names_are_read_the_same_with_crlf_and_the_block_of_cursio_counts_like_any_other() {
    let text = "mcp_servers:\r\n  a:\r\n    command: x\r\n  b:\r\n    url: y\r\n";
    assert_eq!(names_under(text, "mcp_servers").unwrap(), Some(vec!["a".to_string(), "b".to_string()]));
    let block = put(Some("x: 1\n"), &SERVERS, &["mcp_servers:".to_string(), "  cursio:".to_string(), "    command: z".to_string()], "u").unwrap().unwrap();
    assert_eq!(names_under(&block, "mcp_servers").unwrap(), Some(vec!["cursio".to_string()]));
}

#[test]
fn a_string_is_quoted_so_that_it_reads_back_as_the_same_string() {
    assert_eq!(quoted("plain"), "\"plain\"");
    assert_eq!(quoted("a \"b\" \\ c"), "\"a \\\"b\\\" \\\\ c\"");
    assert_eq!(quoted("one\ntwo\r\tx"), "\"one\\ntwo\\r\\tx\"");
    assert_eq!(quoted("bell\u{7}"), "\"bell\\u0007\"");
    assert_eq!(quoted("/Applications/My App/Cursio.app/Contents/MacOS/cursio hook hermes"), "\"/Applications/My App/Cursio.app/Contents/MacOS/cursio hook hermes\"");
    assert_eq!(quoted("é — 日本"), "\"é — 日本\"");
}
