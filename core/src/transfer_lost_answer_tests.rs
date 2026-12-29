//! A send whose answer is lost after the whole file has gone (`send`, `after_lost_answer`): the far end may have put the file in place and been cut off before it could say so. The stand-in for ssh runs what it is told in the
//! far home of a test world and ends a receive the way a connection ends that fails at its very end. What each case did is read from the folders and from the count of the receives that the stand-in was given: a file that
//! was put in place is a success by what is there, nothing is sent a second time, and nothing is written over.

use super::tests::World;
use super::*;

static NOT: AtomicBool = AtomicBool::new(false);

/// What the far end does when it is given a file.
#[derive(Clone, Copy)]
enum Ends {
    /// It runs the receive to its end, and the connection fails where its answer was to be.
    AfterPutting,
    /// It reads all that is sent and puts nothing in place, and the connection fails.
    AfterReading,
    /// It ends before it has read any of it.
    BeforeReading,
    /// As `AfterReading`, and from then on nothing can be asked of it: the connection does not come back.
    ForGood,
}

/// An ssh that runs what it is told in the far home of `world`, and ends a receive as `ends` says. Every call, and every receive, is written down in a file of the world (`counted`). A receive is told from
/// the other calls by its own `cat`: the look at the place names the parts of a file that is received as well, so the name of a part tells nothing.
fn far(world: &World, ends: Ends) -> crate::remote::Over {
    let root = world.root.display();
    let lost = "echo 'client_loop: send disconnect: Broken pipe' >&2; exit 255";
    let receive = match ends {
        Ends::AfterPutting => format!("HOME='{root}/home' sh -c \"$last\"; status=$?; if [ $status = 0 ]; then {lost}; fi; exit $status"),
        Ends::AfterReading => format!("cat > /dev/null; {lost}"),
        Ends::BeforeReading => lost.to_string(),
        Ends::ForGood => format!("cat > /dev/null; touch '{root}/down'; {lost}"),
    };
    let script = format!(
        "#!/bin/sh\nfor last; do :; done\necho call >> '{root}/calls'\n\
         case \"$last\" in\n*'cat > \"$tmp\"'*)\necho receive >> '{root}/receives'\n{receive}\n;;\n\
         *)\nif [ -e '{root}/down' ]; then echo 'ssh: connect to host devbox port 22: Connection timed out' >&2; exit 255; fi\nHOME='{root}/home' exec sh -c \"$last\"\n;;\nesac\n"
    );
    let program = crate::testkit::stage::executable(&world.root.join("ssh-lossy"), script);
    let machine = crate::config::MachineConfig { name: "devbox".into(), host: "me@devbox".into(), command: None, ssh_args: Vec::new(), watch: false };
    crate::remote::Over::standing_in(program.to_str().unwrap(), &machine)
}

/// How many times the far end was called (`calls`) or given a file (`receives`).
fn counted(world: &World, what: &str) -> usize {
    std::fs::read_to_string(world.root.join(what)).map_or(0, |text| text.lines().count())
}

#[test]
fn an_answer_lost_after_the_file_was_put_in_place_is_a_success_by_what_is_there_and_nothing_is_sent_twice() {
    let world = World::new("lost-answer-put");
    let over = far(&world, Ends::AfterPutting);
    std::fs::write(world.here("a.txt"), b"the new words").unwrap();
    let plan = prepare_send(&over, "me@devbox", &world.here("a.txt"), "~/inbox/a.txt").unwrap();
    assert!(plan.confirm.is_empty(), "nothing is there to be asked about");
    assert_eq!(send(&over, "me@devbox", &plan, &NOT, &mut |_| {}), Ok(()), "the file is there with the sum that was sent: that is the answer, and the lost one is not");
    assert_eq!(std::fs::read(world.there("inbox/a.txt")).unwrap(), b"the new words");
    assert_eq!(world.left(), ["here:a.txt", "there:inbox/a.txt"], "no part of a file is left beside it");
    assert_eq!(counted(&world, "receives"), 1, "and it was not sent a second time");
    // Over a file that was there: the same, and what the file says now is what was sent.
    std::fs::write(world.here("b.txt"), b"newer").unwrap();
    std::fs::write(world.there("inbox/b.txt"), b"older").unwrap();
    let plan = prepare_send(&over, "me@devbox", &world.here("b.txt"), "~/inbox/b.txt").unwrap();
    assert_eq!(plan.confirm.len(), 1, "a file that is there is asked about");
    assert_eq!(send(&over, "me@devbox", &plan, &NOT, &mut |_| {}), Ok(()));
    assert_eq!(std::fs::read(world.there("inbox/b.txt")).unwrap(), b"newer");
    assert_eq!(counted(&world, "receives"), 2, "one receive for each file");
}

#[test]
fn an_answer_lost_before_the_file_was_put_in_place_says_what_is_at_the_place_and_does_not_call_it_sent() {
    let world = World::new("lost-answer-not-put");
    let over = far(&world, Ends::AfterReading);
    std::fs::write(world.here("a.txt"), b"the new words").unwrap();
    // Where nothing was, nothing is.
    let plan = prepare_send(&over, "me@devbox", &world.here("a.txt"), "~/inbox/a.txt").unwrap();
    let Err(Failure::Said(said)) = send(&over, "me@devbox", &plan, &NOT, &mut |_| {}) else { panic!("a file that is not there was not sent") };
    assert!(said.contains("nothing is at") && said.contains("was not put in place") && said.contains("Send it again."), "{said}");
    assert!(said.contains("Broken pipe"), "what ssh said is kept: {said}");
    assert_eq!(world.left(), ["here:a.txt"]);
    // Where a file was, it is there as it was.
    std::fs::write(world.there("inbox/a.txt"), b"the old words").unwrap();
    let plan = prepare_send(&over, "me@devbox", &world.here("a.txt"), "~/inbox/a.txt").unwrap();
    assert_eq!(plan.confirm.len(), 1, "a file that is there is asked about");
    let Err(Failure::Said(said)) = send(&over, "me@devbox", &plan, &NOT, &mut |_| {}) else { panic!("a file that was not put in place was not sent") };
    assert!(said.contains("is still there as it was") && said.contains("Send it again to replace it."), "{said}");
    assert_eq!(std::fs::read(world.there("inbox/a.txt")).unwrap(), b"the old words");
    // Where something else came to be after the plan was made, it is said and not written over.
    std::fs::remove_file(world.there("inbox/a.txt")).unwrap();
    let plan = prepare_send(&over, "me@devbox", &world.here("a.txt"), "~/inbox/a.txt").unwrap();
    std::fs::write(world.there("inbox/a.txt"), b"somebody else's").unwrap();
    let Err(Failure::Said(said)) = send(&over, "me@devbox", &plan, &NOT, &mut |_| {}) else { panic!("another file is not the one that was sent") };
    assert!(said.contains("is not what was sent") && said.contains("not written over"), "{said}");
    assert_eq!(std::fs::read(world.there("inbox/a.txt")).unwrap(), b"somebody else's");
    // A link that leads to a file with the very words is not the file that was sent either.
    std::fs::remove_file(world.there("inbox/a.txt")).unwrap();
    std::fs::write(world.there("inbox/real.txt"), b"the new words").unwrap();
    std::os::unix::fs::symlink(world.there("inbox/real.txt"), world.there("inbox/a.txt")).unwrap();
    let Err(Failure::Said(said)) = send(&over, "me@devbox", &plan, &NOT, &mut |_| {}) else { panic!("a link is not the file that was sent") };
    assert!(said.contains("is not what was sent"), "{said}");
    assert_eq!(counted(&world, "receives"), 4, "each send gave the far end the file once and no more");
}

#[test]
fn an_answer_lost_for_good_says_that_the_place_could_not_be_looked_at_and_leaves_the_next_step_to_the_person() {
    let world = World::new("lost-answer-for-good");
    let over = far(&world, Ends::ForGood);
    std::fs::write(world.here("a.txt"), b"the new words").unwrap();
    let plan = prepare_send(&over, "me@devbox", &world.here("a.txt"), "~/inbox/a.txt").unwrap();
    let Err(Failure::Said(said)) = send(&over, "me@devbox", &plan, &NOT, &mut |_| {}) else { panic!("an answer that cannot be looked for is no success") };
    assert!(said.contains("could not be looked at") && said.contains("The file may or may not be in place"), "{said}");
    assert!(said.contains("A send asks first where a file is."), "{said}");
    assert_eq!(counted(&world, "receives"), 1, "nothing was sent again to find out");
    assert_eq!(world.left(), ["here:a.txt"]);
}

#[test]
fn a_connection_that_failed_before_all_of_the_file_had_gone_is_not_looked_at_for_a_file_that_cannot_be_there() {
    let world = World::new("lost-before-all-gone");
    let over = far(&world, Ends::BeforeReading);
    std::fs::write(world.here("big.bin"), vec![b'x'; 3 << 20]).unwrap();
    let plan = prepare_send(&over, "me@devbox", &world.here("big.bin"), "~/inbox/big.bin").unwrap();
    let calls = counted(&world, "calls");
    let Err(Failure::Said(said)) = send(&over, "me@devbox", &plan, &NOT, &mut |_| {}) else { panic!("a file that did not go is not sent") };
    assert!(said.contains("Broken pipe") && !said.contains("was looked at"), "{said}");
    assert_eq!(counted(&world, "calls"), calls + 1, "the far end was given the file and was not asked again");
    assert_eq!(world.left(), ["here:big.bin"]);
}
