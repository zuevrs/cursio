//! What a tree must hold to be drawn, and the ways it is refused (`plugin_message::tree`). Logic only: nothing here says how anything looks.

use serde_json::{Value as Json, json};

use super::tree::*;

/// `levels` nodes one inside another, the innermost a rule: the deepest of them is `levels - 1` below the root.
fn nest(levels: usize) -> Json {
    let mut node = json!({ "kind": "rule" });
    for _ in 1..levels {
        node = json!({ "kind": "col", "children": [node] });
    }
    node
}

/// A column that holds `count` rules.
fn rules(count: usize) -> Json {
    let kids = vec![json!({ "kind": "rule" }); count];
    json!({ "kind": "col", "children": kids })
}

/// A column that holds `count` texts of `size` bytes each.
fn texts(count: usize, size: usize) -> Json {
    let kids = vec![json!({ "kind": "text", "text": "a".repeat(size) }); count];
    json!({ "kind": "col", "children": kids })
}

/// A column that places the blocks 1 to `count`, one each.
fn blocks(count: usize) -> Json {
    let kids: Vec<Json> = (1..=count).map(|index| json!({ "kind": "block", "index": index })).collect();
    json!({ "kind": "col", "children": kids })
}

fn read(value: Json) -> Result<Tree, Refusal> {
    parse(&value, 3)
}

fn refusal(value: Json) -> String {
    read(value).expect_err("the tree is refused").0
}

#[test]
fn a_message_that_is_only_its_body_is_the_layout_cursio_draws() {
    let tree = parse(&json!({ "kind": "body" }), 0).unwrap();
    assert_eq!(tree, Tree::stock());
    assert!(tree.is_stock());
    assert!(!read(json!({ "kind": "col", "children": [{ "kind": "body" }] })).unwrap().is_stock());
}

#[test]
fn a_layout_around_the_body_keeps_what_it_says_in_the_steps_of_the_scale() {
    let tree = read(json!({
        "kind": "col", "gap": "md", "pad": "lg", "fill": "quiet", "edge": "start", "tone": "accent",
        "children": [
            { "kind": "row", "gap": "sm", "align": "center", "children": [
                { "kind": "icon", "name": "sparkles", "ink": "accent" },
                { "kind": "text", "text": "Reply", "style": "caption", "weight": "strong", "ink": "dim" }
            ] },
            { "kind": "body" },
            { "kind": "rule" }
        ]
    }))
    .unwrap();
    assert_eq!((tree.nodes, tree.body, tree.blocks.len()), (6, true, 0));
    let Node::Col(frame) = &tree.root else { panic!("the root is a col: {:?}", tree.root) };
    assert_eq!((frame.gap, frame.pad_x, frame.pad_y), (Space::Md, Space::Lg, Space::Lg));
    assert_eq!((frame.fill, frame.edge, frame.tone), (Fill::Quiet, Edge::Start, Tone::Accent));
    assert_eq!(frame.children.len(), 3);
    let Node::Row(row) = &frame.children[0] else { panic!("the first child is a row: {:?}", frame.children[0]) };
    assert_eq!((row.gap, row.align), (Space::Sm, Align::Center));
    assert_eq!(row.children[0], Node::Icon { glyph: Glyph::Sparkles, ink: Ink::Accent });
    assert_eq!(
        row.children[1],
        Node::Text(Words { text: "Reply".into(), style: Style::Caption, weight: Some(Weight::Strong), ink: Ink::Dim, ..Words::default() })
    );
    assert_eq!(frame.children[1], Node::Body);
    assert_eq!(frame.children[2], Node::Rule { tone: Tone::Neutral });
}

#[test]
fn a_pad_sets_both_sides_and_a_side_of_its_own_wins() {
    let Node::Col(frame) = read(json!({ "kind": "col", "pad": "lg", "pad_x": "xs" })).unwrap().root else { panic!("a col") };
    assert_eq!((frame.pad_x, frame.pad_y), (Space::Xs, Space::Lg));
}

#[test]
fn a_property_that_is_null_is_one_that_is_not_said() {
    let tree = read(json!({ "kind": "text", "text": "a", "style": null, "lines": null, "weight": null })).unwrap();
    assert_eq!(tree.root, Node::Text(Words { text: "a".into(), ..Words::default() }));
}

#[test]
fn the_lines_of_a_text_are_from_one_to_the_most() {
    let lines = |count: u64| match read(json!({ "kind": "text", "text": "a", "lines": count })).map(|tree| tree.root) {
        Ok(Node::Text(words)) => Ok(words.lines),
        Ok(other) => panic!("a text: {other:?}"),
        Err(why) => Err(why.0),
    };
    assert_eq!(lines(1), Ok(Some(1)));
    assert_eq!(lines(MOST_LINES), Ok(Some(MOST_LINES as u8)));
    assert!(lines(0).is_err());
    assert!(lines(MOST_LINES + 1).is_err());
}

#[test]
fn blocks_are_placed_one_by_one_in_the_order_the_plugin_gives() {
    let tree = read(json!({ "kind": "col", "children": [{ "kind": "block", "index": 2 }, { "kind": "block", "index": 1 }] })).unwrap();
    assert_eq!(tree.blocks, vec![1, 0]);
    assert!(!tree.body);
    assert_eq!(tree.nodes, 3);
}

#[test]
fn a_tree_that_is_not_made_of_the_nodes_of_the_contract_is_refused_in_words_that_name_the_node() {
    let cases = [
        (json!("hello"), "the root is not a node"),
        (json!({}), "the root has no `kind`"),
        (json!({ "kind": "button" }), "has the kind `button`"),
        (json!({ "kind": "text", "text": "a", "color": "red" }), "has the property `color`"),
        (json!({ "kind": "body", "text": "other words" }), "has the property `text`"),
        (json!({ "kind": "text", "text": "a", "style": "huge" }), "`style` is one of"),
        (json!({ "kind": "col", "gap": 8 }), "`gap` is one of"),
        (json!({ "kind": "text" }), "`text` is needed"),
        (json!({ "kind": "text", "text": 5 }), "`text` is a string of words"),
        (json!({ "kind": "text", "text": "a", "lines": 0 }), "`lines` is a whole number from 1 to 20"),
        (json!({ "kind": "text", "text": "a", "italic": "yes" }), "`italic` is true or false"),
        (json!({ "kind": "col", "children": {} }), "`children` is a list of nodes"),
        (json!({ "kind": "icon" }), "has no `name`"),
        (json!({ "kind": "icon", "name": "rocket" }), "`name` is one of"),
        (json!({ "kind": "space" }), "has no `size`"),
        (
            json!({ "kind": "col", "children": [{ "kind": "rule" }, { "kind": "col", "children": [{ "kind": "text", "text": "a", "ink": "loud" }] }] }),
            "child 2.1 (`text`): `ink` is one of",
        ),
    ];
    for (tree, said) in cases {
        let why = refusal(tree.clone());
        assert!(why.contains(said), "{tree} was refused as `{why}`, which does not say `{said}`");
    }
}

#[test]
fn a_tree_has_no_node_that_acts() {
    for kind in ["button", "input", "link", "image", "menu", "popover", "overlay", "html", "script"] {
        assert!(!KINDS.contains(&kind), "{kind} is not a node");
        assert!(refusal(json!({ "kind": kind })).contains(&format!("`{kind}`")));
    }
    for property in ["on_click", "href", "src", "color", "background", "font", "size_px", "x", "y", "z", "position"] {
        assert!(refusal(json!({ "kind": "text", "text": "a", property: "x" })).contains(&format!("`{property}`")), "{property}");
    }
}

#[test]
fn a_tree_is_held_to_its_depth_its_nodes_and_its_words() {
    assert!(read(nest(MAX_DEPTH + 1)).is_ok());
    assert!(refusal(nest(MAX_DEPTH + 2)).contains("levels deep"));

    assert_eq!(read(rules(MAX_NODES - 1)).unwrap().nodes, MAX_NODES);
    assert!(refusal(rules(MAX_NODES)).contains("more than 160 nodes"));

    assert!(read(json!({ "kind": "text", "text": "a".repeat(MAX_WORDS) })).is_ok());
    assert!(refusal(json!({ "kind": "text", "text": "a".repeat(MAX_WORDS + 1) })).contains("a node may hold 2048"));
    assert!(read(texts(MAX_WORDS_TOTAL / MAX_WORDS, MAX_WORDS)).is_ok());
    assert!(refusal(texts(MAX_WORDS_TOTAL / MAX_WORDS + 1, MAX_WORDS)).contains("KiB in all"));
}

#[test]
fn the_whole_message_is_placed_once_and_not_together_with_its_blocks() {
    assert!(refusal(json!({ "kind": "col", "children": [{ "kind": "body" }, { "kind": "body" }] })).contains("second `body`"));
    assert!(refusal(json!({ "kind": "col", "children": [{ "kind": "body" }, { "kind": "block", "index": 1 }] })).contains("use one of the two"));
    assert!(refusal(json!({ "kind": "col", "children": [{ "kind": "block", "index": 1 }, { "kind": "body" }] })).contains("use one of the two"));
}

#[test]
fn a_block_is_a_number_the_message_has_and_is_placed_once() {
    let block = |index: Json| json!({ "kind": "col", "children": [{ "kind": "block", "index": index }] });
    for wrong in [json!(0), json!(1.5), json!("1"), json!(-1), json!(true)] {
        assert!(refusal(block(wrong.clone())).contains("a whole number from 1"), "{wrong}");
    }
    assert!(refusal(block(json!(4))).ends_with("the message has 3 blocks"));
    assert!(parse(&block(json!(2)), 1).unwrap_err().0.ends_with("the message has 1 block"));
    assert!(parse(&block(json!(1)), 0).unwrap_err().0.ends_with("the message has 0 blocks"));
    assert!(parse(&block(json!(1)), 1).is_ok());
    assert!(refusal(json!({ "kind": "col", "children": [{ "kind": "block", "index": 1 }, { "kind": "block", "index": 1 }] })).contains("block 1 is placed twice"));
}

#[test]
fn only_so_many_blocks_may_be_placed() {
    assert_eq!(parse(&blocks(MAX_BLOCKS), 100).unwrap().blocks.len(), MAX_BLOCKS);
    assert!(parse(&blocks(MAX_BLOCKS + 1), 100).unwrap_err().0.contains("more than 64 blocks"));
}

#[test]
fn the_words_of_a_tree_keep_no_control_that_moves_or_hides_them() {
    let Node::Text(words) = read(json!({ "kind": "text", "text": "a\u{1b}[2Kb\u{202e}c\nd" })).unwrap().root else { panic!("a text") };
    assert_eq!(words.text, "a[2Kbc\nd");
    let Node::Badge { text, .. } = read(json!({ "kind": "badge", "text": "x\u{7}y" })).unwrap().root else { panic!("a badge") };
    assert_eq!(text, "xy");
}
