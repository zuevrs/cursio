//! A patch that moves a file (`*** Move to:` after `*** Update File:`): the lines of its hunks are the file's lines at the new name, which is where they are now, and a file that is only moved is
//! still told, by its new name. The block was made under the old name, a path that is gone, and a move with no hunk made none.

use super::*;
use crate::acp::dialect::parse_patch_diffs;

fn paths(blocks: &[Value]) -> Vec<&str> {
    blocks.iter().filter_map(|block| block.get("path").and_then(Value::as_str)).collect()
}

#[test]
fn a_file_that_a_patch_moves_and_changes_is_told_under_its_new_name() {
    let patch = "*** Begin Patch\n*** Update File: src/old.rs\n*** Move to: src/new.rs\n@@\n fn main() {\n-    old();\n+    new();\n }\n*** End Patch";
    let blocks = parse_patch_diffs(patch, None);
    assert_eq!(paths(&blocks), ["src/new.rs"], "{blocks:?}");
    assert_eq!(blocks[0]["oldText"], "fn main() {\n    old();\n}");
    assert_eq!(blocks[0]["newText"], "fn main() {\n    new();\n}");
}

#[test]
fn a_file_that_a_patch_only_moves_is_told_by_its_new_name_with_no_lines() {
    let patch = "*** Begin Patch\n*** Update File: a.txt\n*** Move to: b.txt\n*** Update File: c.txt\n@@\n-x\n+y\n*** End Patch";
    let blocks = parse_patch_diffs(patch, None);
    assert_eq!(paths(&blocks), ["b.txt", "c.txt"], "{blocks:?}");
    assert_eq!((blocks[0]["oldText"].as_str(), blocks[0]["newText"].as_str()), (Some(""), Some("")), "a move changes no line");
    assert_eq!((blocks[1]["oldText"].as_str(), blocks[1]["newText"].as_str()), (Some("x"), Some("y")), "the file after it is not taken for a moved one");
}

#[test]
fn a_file_that_is_not_moved_keeps_its_name_and_a_file_with_no_hunk_is_no_block() {
    let patch = "*** Begin Patch\n*** Update File: keep.rs\n@@\n-a\n+b\n*** Update File: untouched.rs\n*** End Patch";
    let blocks = parse_patch_diffs(patch, None);
    assert_eq!(paths(&blocks), ["keep.rs"], "{blocks:?}");
}
