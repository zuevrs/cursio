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

/// What the other computer printed when a script ended with a code that has no words of its own (and when `look` could not ask it) is cut at the
/// 300 that `told` cuts the rest at: the whole stderr, thousands of letters of it, was shown, and a flag or a family at the cut was no better off.
#[test]
fn what_the_other_computer_said_of_a_script_that_ended_badly_is_cut_between_whole_clusters() {
    let tail = "y".repeat(4_000);
    hostile::each_cluster_at_the_cut(300, &tail, |what, line, kept| {
        let done = Executed { code: 1, stdout: String::new(), stderr: line.to_string() };
        assert_eq!(failed("box", &done), format!("box could not do it: {kept}"), "{what} at the cut");
        assert_eq!(told("box", &done, "bbb"), format!("box could not do it: {kept}"), "{what} at the cut, as `told` gives it");
    });
    // No cluster at the cut: as many letters as the cut says, from the first one that is not a blank, and no more.
    let done = Executed { code: 2, stdout: String::new(), stderr: format!("\n  {}\n", "z".repeat(5_000)) };
    let said = format!("box could not do it: {}", "z".repeat(300));
    assert_eq!((failed("box", &done), told("box", &done, "bbb")), (said.clone(), said));
    // What is short, and what is no words at all, is as it was.
    let short = Executed { code: 1, stdout: String::new(), stderr: "no space left on device\n".to_string() };
    assert_eq!(failed("box", &short), "box could not do it: no space left on device");
    let silent = Executed { code: 7, stdout: String::new(), stderr: "  \n".to_string() };
    assert_eq!(failed("box", &silent), "box could not do it (it said 7)");
}
