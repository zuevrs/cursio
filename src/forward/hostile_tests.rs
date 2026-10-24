//! The line that a forward that failed shows of what ssh said: the last of its lines, cut where a whole cluster ends and never inside one.

use super::*;
use crate::testkit::hostile;

#[test]
fn the_last_line_that_ssh_said_is_cut_where_a_whole_cluster_ends() {
    hostile::each_cluster_at_the_cut(200, " and the rest of the line", |what, line, kept| {
        for said in [format!("{line}\n"), format!("Warning: the first of its lines\n{line}\n\n"), format!("  {line}  ")] {
            assert_eq!(last_said(&said), kept, "{what}: {said:?}");
        }
    });
}
