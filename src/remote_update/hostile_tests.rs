//! What the other computer printed on its error output while a build was put there is whatever its shell and ssh say, and a folder of
//! a person's is in it: what is told of it is cut where a whole cluster ends.

use super::*;
use crate::testkit::hostile;

#[test]
fn what_a_script_of_the_update_said_is_cut_between_whole_clusters() {
    hostile::each_cluster_at_the_cut(300, "tail", |what, line, kept| {
        let short = told("box", &Executed { code: SHORT, stdout: String::new(), stderr: line.to_string() }, "bbb");
        assert!(short.contains(&format!("came short ({kept}):")), "{what} at the cut: {short}");
        let missing = told("box", &Executed { code: MISSING, stdout: String::new(), stderr: line.to_string() }, "bbb");
        assert!(missing.contains(&format!("any more ({kept}):")), "{what} at the cut: {missing}");
    });
}
