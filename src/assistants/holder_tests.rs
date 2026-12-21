//! Whose Thread a conversation is, where that can be said: the assistant that has a tie in use to it, and none where two both say it is theirs.

use super::agent::Part;
use super::binding::Identity;
use super::fixtures::{allowed, empty, personal, seat};
use super::id::ProjectId;
use super::record::Draft;
use std::path::Path;

/// The agent `agent` on the account whose folder is called `work`, on this Computer.
fn on(agent: &str) -> Identity {
    Identity { host: String::new(), agent: agent.into(), account: "work".into() }
}

#[test]
fn a_conversation_is_the_thread_of_the_one_assistant_that_has_it_and_of_none_where_two_do() {
    let mut all = empty();
    let app = ProjectId::of("", Path::new("/work/app"));
    let mira = all.create(Draft { allowed: vec![allowed("/work/app")], ..personal("Mira") }, 1).unwrap();
    let nika = all.create(Draft { talks: seat("codex"), allowed: vec![allowed("/work/app")], ..personal("Nika") }, 1).unwrap();
    let hers = all.bind(&mira, Part::Talks, &app, &on("claude"), 5).unwrap();
    all.attach_conversation(&mira, &hers, "conv-1").unwrap();

    let (one, tie) = all.sole_holder_of("conv-1").expect("one assistant has it");
    assert_eq!((&one.id, &tie.id), (&mira, &hers), "the one that has it, by the tie that names it");
    assert!(all.sole_holder_of("conv-2").is_none(), "a conversation that no tie names is nobody's");

    // A file can say it twice where the two agents are not one (`attach_conversation` refuses the same agent only): nobody chose between them, so neither is chosen.
    let his = all.bind(&nika, Part::Talks, &app, &on("codex"), 6).unwrap();
    all.attach_conversation(&nika, &his, "conv-1").unwrap();
    assert!(all.sole_holder_of("conv-1").is_none(), "two both say it is theirs: it is the Thread of neither");

    // The tie that ended says nothing any more, and the other is the one that has it again.
    all.close_binding(&nika, &his, 7).unwrap();
    let (one, tie) = all.sole_holder_of("conv-1").expect("one assistant has it again");
    assert_eq!((&one.id, &tie.id), (&mira, &hers));
}
