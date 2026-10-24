//! A page that a tool fetched has the title that its author gave it, in any script: the title that a card says is cut where a whole
//! cluster ends, whichever way the page says it (`<title>`, a first heading, a `Title:` line).

use super::*;
use crate::testkit::hostile;

#[test]
fn the_title_of_a_page_is_cut_between_whole_clusters() {
    hostile::each_cluster_at_the_cut(120, "tail", |what, line, kept| {
        for (way, printed) in [("a title tag", format!("<title>{line}</title>")), ("a heading", format!("# {line}")), ("a title line", format!("Title: {line}"))] {
            let found = page("Fetch https://example.com/docs", &[printed]).expect("an address that is opened is a page");
            assert_eq!(found.title.as_deref(), Some(kept), "{what} at the cut of {way}");
        }
    });
}
