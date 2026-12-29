//! The family of a font that another terminal names is cut between whole clusters (b133: `set_font` took `chars().take(100)`).

use super::*;
use crate::testkit::hostile;

#[test]
fn a_font_family_of_more_than_a_hundred_letters_is_cut_between_whole_clusters() {
    hostile::each_cluster_at_the_cut(100, "tail", |what, line, kept| {
        let mut read = Imported::new(Source::Ghostty);
        read.set_font(line, None);
        assert_eq!(read.font_family.as_deref(), Some(kept), "{what}");
    });
    // A family that fits is kept, trimmed, and one of nothing is not set.
    let mut read = Imported::new(Source::Ghostty);
    read.set_font("  JetBrains Mono ", Some(13.0));
    assert_eq!(read.font_family.as_deref(), Some("JetBrains Mono"));
    let mut none = Imported::new(Source::Ghostty);
    none.set_font("   ", None);
    assert_eq!(none.font_family, None);
}
