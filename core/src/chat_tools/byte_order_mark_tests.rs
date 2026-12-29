//! A hunk of the first line of a file that begins with a byte order mark (what Notepad, Visual Studio and a PowerShell that writes `-Encoding UTF8` leave in front of a
//! file) is applied and put back like any other, and the mark stays. The mark is no part of the line, and the lines of a hunk are the agent's own text, which has none:
//! compared with the mark in front of them the first line never matched, and the hunk was refused as one that no longer fits the file.

use super::*;

/// The hunk that turns the first line `old` into `new`, with a line after it that stays, for the file `path`.
fn first_line(path: &str, old: &str, new: &str) -> ToolHunk {
    let lines = [Detail::Removed(old.into()), Detail::Added(new.into()), Detail::Same("class A {}".into())];
    hunks_from_details(Some(path), &lines).remove(0)
}

#[test]
fn a_hunk_of_the_first_line_of_a_file_with_a_byte_order_mark_is_put_back_or_applied_and_the_mark_stays() {
    let hunk = first_line("a.cs", "using System;", "using System.IO;");
    assert_eq!(patch_content_with_hunk("\u{feff}using System.IO;\r\nclass A {}\r\n", "a.cs", &hunk, true).unwrap(), "\u{feff}using System;\r\nclass A {}\r\n");
    assert_eq!(patch_content_with_hunk("\u{feff}using System;\nclass A {}\n", "a.cs", &hunk, false).unwrap(), "\u{feff}using System.IO;\nclass A {}\n");
}

#[test]
fn a_file_with_no_byte_order_mark_is_given_none_and_a_mark_is_kept_where_the_hunk_is_not_of_the_first_line() {
    let hunk = first_line("a.cs", "using System;", "using System.IO;");
    assert_eq!(patch_content_with_hunk("using System.IO;\nclass A {}\n", "a.cs", &hunk, true).unwrap(), "using System;\nclass A {}\n");
    let later = hunks_from_details(Some("a.cs"), &[Detail::Same("class A {".into()), Detail::Removed("  old();".into()), Detail::Added("  new();".into()), Detail::Same("}".into())]).remove(0);
    assert_eq!(patch_content_with_hunk("\u{feff}class A {\n  new();\n}\n", "a.cs", &later, true).unwrap(), "\u{feff}class A {\n  old();\n}\n");
}

#[test]
fn a_file_on_disk_that_begins_with_a_byte_order_mark_begins_with_it_still_where_a_hunk_of_its_first_line_is_put_back() {
    let dir = crate::testkit::scratch::fresh("byte-order-mark");
    let file = dir.join("a.cs");
    std::fs::write(&file, b"\xEF\xBB\xBFusing System.IO;\r\nclass A {}\r\n").unwrap();
    revert_hunk(&dir, None, &first_line("a.cs", "using System;", "using System.IO;")).unwrap();
    assert_eq!(std::fs::read(&file).unwrap(), b"\xEF\xBB\xBFusing System;\r\nclass A {}\r\n");
    let _ = std::fs::remove_dir_all(&dir);
}
