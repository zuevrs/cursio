//! A line of a change that was longer than the Thread keeps of a line is held cut: its head and an ellipsis (`Detail::is_cut_short`). A change that is put back or put on again from such a line
//! would write the head of it and the ellipsis into the person's file where the whole line was, so it is refused, in words that say what it is, and the file is left as it is.

use super::*;

/// A line as the Thread holds one that was far over its limit: the first 159 characters and an ellipsis.
fn cut_line() -> String {
    let whole = format!("let table = [{}];", (0..60).map(|n| n.to_string()).collect::<Vec<_>>().join(", "));
    assert!(whole.chars().count() > 200, "the line is far over what is kept");
    let head: String = whole.chars().take(159).collect();
    format!("{head}\u{2026}")
}

fn hunk(lines: &[Detail]) -> ToolHunk {
    hunks_from_details(Some("a.rs"), lines).remove(0)
}

#[test]
fn a_line_that_was_taken_out_and_is_held_cut_is_not_written_back_into_the_file() {
    // The agent took the long line out of the file: the Thread holds its head and an ellipsis, and the file has no line there now. Put back from that, the file would have the ellipsis in it.
    let taken_out = hunk(&[Detail::Same("one".into()), Detail::Removed(cut_line()), Detail::Same("three".into())]);
    let error = patch_content_with_hunk("one\nthree\n", "a.rs", &taken_out, true).unwrap_err();
    assert!(error.contains("too long"), "{error}");
    assert!(error.contains("a.rs"), "{error}");
    // It was swapped for a short line: the same, and on the disk the file stays as the agent made it.
    let swapped = hunk(&[Detail::Same("one".into()), Detail::Removed(cut_line()), Detail::Added("two".into()), Detail::Same("three".into())]);
    let dir = crate::testkit::scratch::fresh("cut-line-reject");
    let file = dir.join("a.rs");
    std::fs::write(&file, "one\ntwo\nthree\n").unwrap();
    assert!(revert_hunk(&dir, None, &swapped).is_err());
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "one\ntwo\nthree\n");
    // The whole turn is refused the same way, with nothing written.
    assert!(revert_turn_hunks(&dir, &[(None, swapped)]).is_err());
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "one\ntwo\nthree\n");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_paragraph_that_was_rewritten_is_refused_as_a_line_that_is_too_long_and_not_as_a_file_that_changed() {
    // Both sides are held cut, so no line of the file can be looked for by them: the words used to say that the file had changed, which it had not.
    let rewritten = hunk(&[Detail::Same("one".into()), Detail::Removed(cut_line()), Detail::Added(cut_line()), Detail::Same("three".into())]);
    for reverse in [true, false] {
        let error = patch_content_with_hunk("one\nwhatever it is now\nthree\n", "a.rs", &rewritten, reverse).unwrap_err();
        assert!(error.contains("too long"), "reverse {reverse}: {error}");
        assert!(!error.contains("changed after this turn"), "reverse {reverse}: {error}");
    }
    // A line of the context that is held cut is the same: it cannot be looked for either.
    let beside = hunk(&[Detail::Same(cut_line()), Detail::Removed("two".into()), Detail::Added("TWO".into())]);
    assert!(patch_content_with_hunk("whatever\nTWO\n", "a.rs", &beside, true).unwrap_err().contains("too long"));
}

#[test]
fn a_short_line_that_ends_in_an_ellipsis_and_a_long_line_that_is_whole_are_put_back_as_they_were() {
    let loading = hunk(&[Detail::Same("one".into()), Detail::Removed("Loading\u{2026}".into()), Detail::Added("Done".into()), Detail::Same("three".into())]);
    assert_eq!(patch_content_with_hunk("one\nDone\nthree\n", "a.rs", &loading, true).unwrap(), "one\nLoading\u{2026}\nthree\n");
    // A line of 150 characters is whole (the Thread keeps 160): nothing says it was cut.
    let whole = "w".repeat(150);
    let long = hunk(&[Detail::Same("one".into()), Detail::Removed(whole.clone()), Detail::Added("short".into()), Detail::Same("three".into())]);
    assert_eq!(patch_content_with_hunk("one\nshort\nthree\n", "a.rs", &long, true).unwrap(), format!("one\n{whole}\nthree\n"));
}
