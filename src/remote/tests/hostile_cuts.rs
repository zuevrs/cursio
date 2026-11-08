//! What a computer says that Cursio then shows a person, cut to a length: the build that another Cursio says it is, and what a program that was
//! copied there says when it is not the one that was meant. The cut is where a whole cluster ends, never inside one.

use super::*;
use crate::testkit::hostile;

#[test]
fn the_build_that_another_cursio_says_it_is_cut_where_a_whole_cluster_ends() {
    hostile::each_cluster_at_the_cut(40, " and a banner after it", |what, line, kept| {
        assert_eq!(Build::of_answer(0, &format!("a banner\n{line}\n"), "ours"), Build::Other(kept.to_string()), "{what}");
    });
}

#[cfg(unix)]
#[test]
fn what_a_program_says_there_that_is_not_the_one_meant_is_quoted_up_to_where_a_whole_cluster_ends() {
    let fake = here_called("ssh-here-hostile");
    // Each run puts a program there and runs it through the stand-in for ssh: a process or two, and a shell. So the cut that is tested is the one
    // that tears each kind of cluster at its first letter (a flag, a family, a letter with its accent, a key cap), and not every place inside it.
    hostile::each_cluster_at_the_cut(300, " and the rest of the line", |what, line, kept| {
        if kept.chars().count() != 299 {
            return;
        }
        let place = Place::new("hostile", line);
        let error = install_with(fake.program(), &machine(), &place.exe, &[], Some(&place.bin()), "9.9.9").unwrap_err();
        assert!(error.contains(&format!("what runs there says {kept:?}, not ")), "{what}: {error}");
    });
}
