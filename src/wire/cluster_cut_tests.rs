//! What is kept of a text that an agent said or a person typed (the name of a pane, what an agent calls itself, a message, a task) is cut
//! between whole clusters (b132: `tidy` and `tidy_name` took `chars().take(n)`).

use super::*;
use crate::testkit::hostile;

/// A `tidy_*` function: the text said goes in, what is kept of it comes out. The three differ only in their limit.
type Tidy = fn(&str) -> Option<String>;

#[test]
fn what_is_kept_of_a_text_is_cut_between_whole_clusters() {
    let kinds: [(&str, usize, Tidy); 3] =
        [("a name an agent gives itself", MAX_AGENT, tidy_name_of_agent), ("a message", MAX_MESSAGE, tidy_message), ("a task", MAX_TASK, tidy_task)];
    for (kind, most, tidy_it) in kinds {
        hostile::each_cluster_at_the_cut(most - 1, "tail", |what, line, kept| {
            assert_eq!(tidy_it(line), Some(format!("{kept}\u{2026}")), "{kind}: {what}");
        });
    }
}

#[test]
fn the_name_of_a_pane_is_cut_between_whole_clusters() {
    hostile::each_cluster_at_the_cut(MAX_NAME, "tail", |what, line, kept| {
        assert_eq!(tidy_name(line).as_deref(), Some(kept), "{what}");
    });
    // The words are joined by a dash as before, and a name that is a number is no name.
    assert_eq!(tidy_name("  one   two ").as_deref(), Some("one-two"));
    assert_eq!(tidy_name("42"), None);
}
