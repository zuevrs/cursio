//! The line that a person writes in the terminal (`Line`): a letter with its accent typed as two chars, an emoji with its skin, a family joined by its
//! zero-width joiners and a flag of two letters are each one thing to the person, so each is one place for the cursor and one thing for a key to
//! take back (the doctrine of `graphemes`: nothing a person reads is torn).

use super::*;

/// Every one of these is more than one `char` and is one cluster.
const CLUSTERS: [(&str, &str); 5] = [
    ("a letter and its accent", "e\u{301}"),
    ("an emoji and its skin", "\u{1f44d}\u{1f3fd}"),
    ("a person at a computer", "\u{1f9d1}\u{200d}\u{1f4bb}"),
    ("a family", "\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}"),
    ("a flag", "\u{1f1e9}\u{1f1ea}"),
];

fn typed(text: &str) -> Line {
    let mut line = Line::default();
    for ch in text.chars() {
        line.apply(&Key::Char(ch));
    }
    line
}

#[test]
fn one_backspace_takes_back_a_whole_cluster_and_no_half_of_it() {
    for (what, cluster) in CLUSTERS {
        let mut line = typed(&format!("x{cluster}"));
        assert_eq!(line.apply(&Key::Backspace), Edit::Changed, "{what}");
        assert_eq!(line.text(), "x", "{what}: one key takes back what one thing was typed");
        assert_eq!(line.apply(&Key::Backspace), Edit::Changed);
        assert_eq!(line.text(), "", "{what}");
        assert_eq!(line.apply(&Key::Backspace), Edit::Same, "{what}: nothing is left to take back");
    }
}

#[test]
fn a_cluster_in_the_middle_of_a_line_is_taken_back_whole_with_backspace_and_with_delete() {
    for (what, cluster) in CLUSTERS {
        let mut line = typed(&format!("x{cluster}y"));
        line.apply(&Key::Left);
        line.apply(&Key::Backspace);
        assert_eq!(line.text(), "xy", "{what}: backspace");
        let mut line = typed(&format!("x{cluster}y"));
        line.apply(&Key::Home);
        line.apply(&Key::Right);
        assert_eq!(line.apply(&Key::Delete), Edit::Changed, "{what}");
        assert_eq!(line.text(), "xy", "{what}: delete");
        let mut line = typed(&format!("x{cluster}y"));
        line.apply(&Key::Home);
        line.apply(&Key::Right);
        line.apply(&Key::Ctrl('d'));
        assert_eq!(line.text(), "xy", "{what}: control-d");
    }
}

#[test]
fn the_arrows_pass_over_a_cluster_whole_so_that_what_is_typed_is_put_before_or_after_it_and_never_inside() {
    for (what, cluster) in CLUSTERS {
        let mut line = typed(cluster);
        line.apply(&Key::Left);
        line.apply(&Key::Char('z'));
        assert_eq!(line.text(), format!("z{cluster}"), "{what}: left of it");
        let mut line = typed(cluster);
        line.apply(&Key::Home);
        line.apply(&Key::Right);
        line.apply(&Key::Char('z'));
        assert_eq!(line.text(), format!("{cluster}z"), "{what}: right of it");
        // With the control keys of a shell as well.
        let mut line = typed(cluster);
        line.apply(&Key::Ctrl('b'));
        line.apply(&Key::Char('z'));
        assert_eq!(line.text(), format!("z{cluster}"), "{what}: control-b");
        let mut line = typed(cluster);
        line.apply(&Key::Ctrl('a'));
        line.apply(&Key::Ctrl('f'));
        line.apply(&Key::Char('z'));
        assert_eq!(line.text(), format!("{cluster}z"), "{what}: control-f");
    }
}

#[test]
fn the_column_of_the_cursor_after_a_cluster_is_the_width_of_all_of_it() {
    // An emoji with its skin is two chars of two columns (the sum is what Cursio's own screen gives it), and the mark of an accent is none.
    let mut line = typed("a\u{1f44d}\u{1f3fd}e\u{301}");
    let (shown, column) = line.view(40);
    assert_eq!((shown.as_str(), column), ("a\u{1f44d}\u{1f3fd}e\u{301}", 6));
    line.apply(&Key::Left);
    assert_eq!(line.view(40).1, 5, "before the letter with its accent");
    line.apply(&Key::Left);
    assert_eq!(line.view(40).1, 1, "before the whole of the emoji and its skin, not between the two");
    line.apply(&Key::Left);
    assert_eq!(line.view(40).1, 0);
}

#[test]
fn three_regional_letters_are_a_flag_and_a_letter_alone_and_a_key_takes_them_back_in_that_order() {
    // A key takes back the alone one first, and then the flag whole.
    let mut line = typed("\u{1f1e9}\u{1f1ea}\u{1f1eb}");
    line.apply(&Key::Backspace);
    assert_eq!(line.text(), "\u{1f1e9}\u{1f1ea}");
    line.apply(&Key::Backspace);
    assert_eq!(line.text(), "");
}

#[test]
fn what_has_one_char_to_a_place_is_as_it_was() {
    // A line of letters, of another script, of line breaks and of a mark that stands alone is a place for each char.
    for text in ["hello", "\u{43f}\u{440}\u{438}\u{432}\u{435}\u{442}", "\u{65e5}\u{672c}\u{8a9e}", "a\nb", "\u{301}a", "\u{200b}\u{200b}a"] {
        let letters = text.chars().count();
        let mut line = typed(text);
        for left in 1..=letters {
            line.apply(&Key::Backspace);
            assert_eq!(line.text().chars().count(), letters - left, "{text:?}");
        }
        let mut line = typed(text);
        line.apply(&Key::Home);
        for gone in 1..=letters {
            line.apply(&Key::Delete);
            assert_eq!(line.text().chars().count(), letters - gone, "{text:?}");
        }
        let mut line = typed(text);
        for _ in 0..letters {
            assert_eq!(line.apply(&Key::Left), Edit::Changed, "{text:?}");
        }
        assert_eq!(line.apply(&Key::Left), Edit::Same, "{text:?}: the left end");
    }
}

#[test]
fn a_line_of_tens_of_thousands_of_clusters_is_edited_in_the_time_of_its_length_for_each_key() {
    let mut line = Line::default();
    line.apply(&Key::Paste("e\u{301}".repeat(40_000)));
    // What the keys cost is the thread's own CPU time: the wall clock of a machine that is busy counts the waits for a core too, which is what made this fail in a crowd and pass alone.
    let began = crate::testkit::mutate::thread_cpu_time();
    for _ in 0..50 {
        line.apply(&Key::Left);
        line.apply(&Key::Backspace);
        line.apply(&Key::Right);
        line.apply(&Key::Delete);
    }
    let took = crate::testkit::mutate::thread_cpu_time().saturating_sub(began);
    assert!(took < crate::testkit::slack_for(std::time::Duration::from_secs(20)), "took {took:?} of the thread's CPU time");
    // Each round took one cluster of two chars back (the Delete at the end of the line has nothing to take).
    assert_eq!(line.text().chars().count(), 2 * (40_000 - 50));
}
