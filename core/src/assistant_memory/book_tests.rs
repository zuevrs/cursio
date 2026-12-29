//! The rules of the decisions: what may be done to them, said on data alone.

use super::fixtures::{empty, people, source, work, work_of};
use super::id::DecisionId;
use super::record::{Proposer, Reach, State};
use super::scope::Anchor;
use super::words::MOST_TEXT;
use super::{Fault, MOST_EARLIER, MOST_PER_PROJECT, MOST_PROPOSED};

#[test]
fn a_proposal_is_inert_until_a_person_says_yes() {
    let world = people();
    let at = world.anchor(&world.mira, &world.app);
    let mut book = empty();
    let id = book.put_forward(&at, "Keep the ZIP", Some(source("conv-a")), 10).unwrap();
    let one = book.get(&id).unwrap();
    assert_eq!((one.state, one.proposer, one.revision, one.made), (State::Proposed, Proposer::Assistant, 1, 10));
    assert!(!one.is_accepted());
    let told = book.context(&world.all, &work(&world, "task-1"));
    assert_eq!((told.text.as_str(), told.items.len()), ("", 0), "a proposal is given to no work");

    book.accept(&at, &id, 1, 11).unwrap();
    let told = book.context(&world.all, &work(&world, "task-1"));
    assert!(told.text.contains("Keep the ZIP"), "after the yes it is given: {}", told.text);
    assert_eq!((book.get(&id).unwrap().revision, told.items.len()), (2, 1));

    // A second yes changes nothing, and a yes from a view that is older than the decision is refused.
    book.accept(&at, &id, 2, 12).unwrap();
    assert_eq!(book.get(&id).unwrap().revision, 2);
    assert_eq!(book.accept(&at, &id, 1, 13), Err(Fault::Stale { revision: 2 }));
}

#[test]
fn the_same_words_are_one_decision_and_a_yes_to_them_accepts_the_proposal() {
    let world = people();
    let at = world.anchor(&world.mira, &world.app);
    let mut book = empty();
    let first = book.put_forward(&at, "Keep the ZIP", Some(source("conv-a")), 10).unwrap();
    let again = book.put_forward(&at, "  keep   the zip \n", None, 11).unwrap();
    assert_eq!((first.clone(), book.all().len()), (again, 1), "words said again, in other letters and spaces, are the same decision");

    let saved = book.save(&at, "Keep the ZIP", Some(source("conv-b")), 12).unwrap();
    assert_eq!(saved, first);
    let one = book.get(&first).unwrap();
    assert_eq!((one.state, one.revision, one.source.as_ref().map(|from| from.thread.as_str())), (State::Accepted, 2, Some("conv-a")), "it is yes now, and it came from where it came first");

    book.put_forward(&at, "keep the zip", None, 13).unwrap();
    assert_eq!(book.get(&first).unwrap().state, State::Accepted, "a proposal never takes a yes back");
    assert_eq!(book.all().len(), 1);
}

#[test]
fn words_are_plain_text_and_what_cannot_be_seen_is_refused_and_never_cleaned() {
    let world = people();
    let at = world.anchor(&world.mira, &world.app);
    let mut book = empty();
    let hidden_order = "keep the ZIP\u{e0069}\u{e0067}\u{e006e}\u{e006f}\u{e0072}\u{e0065}";
    for bad in ["", "   \n\t ", "ke\u{200b}ep the ZIP", hidden_order, "a\u{202e}b", "bell\u{7}", "soft\u{ad}hyphen", "nel\u{85}line"] {
        assert!(matches!(book.save(&at, bad, None, 1), Err(Fault::Text(_))), "{bad:?} is not for a person to read");
    }
    assert!(book.all().is_empty(), "nothing of it was kept");

    assert!(matches!(book.save(&at, &"a".repeat(MOST_TEXT + 1), None, 1), Err(Fault::Text(_))));
    assert!(matches!(book.save(&at, &"b".repeat(100_000), None, 1), Err(Fault::Text(_))), "words of any size are refused without being read");
    book.save(&at, &"c".repeat(MOST_TEXT), None, 1).unwrap();

    let id = book.save(&at, "\r\n  keep the ZIP  \r\n\r\n\r\n   and the checksum\t\n", None, 1).unwrap();
    assert_eq!(book.get(&id).unwrap().text, "keep the ZIP\n\nand the checksum", "lines are trimmed and a run of blank lines is one");
    let family = book.save(&at, "keep the \u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467} photos", None, 1).unwrap();
    assert!(book.get(&family).unwrap().text.contains('\u{200d}'), "a joiner that holds a picture together is not hidden text");
}

#[test]
fn a_change_made_from_an_old_view_is_refused_and_one_made_from_the_newest_is_not() {
    let world = people();
    let at = world.anchor(&world.mira, &world.app);
    let mut book = empty();
    let id = book.save(&at, "Keep the ZIP", None, 10).unwrap();
    book.edit(&at, &id, 1, "Keep the ZIP and the checksum", 11).unwrap();
    let stale = Fault::Stale { revision: 2 };
    assert_eq!(book.edit(&at, &id, 1, "Keep nothing", 12), Err(stale.clone()));
    assert_eq!(book.narrow(&at, &id, 1, Reach::Agent { agent: "claude".into() }, 12), Err(stale.clone()));
    assert_eq!(book.undo(&at, &id, 1, 12), Err(stale.clone()));
    assert_eq!(book.remove(&id, 1).map(|_| ()), Err(stale));
    assert_eq!(book.get(&id).unwrap().text, "Keep the ZIP and the checksum", "nothing of the old view was written");

    let ghost = DecisionId::fresh(|_| false).unwrap();
    assert_eq!(book.remove(&ghost, 1).map(|_| ()), Err(Fault::Unknown(ghost.clone())));
    assert_eq!(book.accept(&at, &ghost, 1, 12), Err(Fault::Unknown(ghost)));
}

#[test]
fn a_correction_is_taken_back_and_only_the_newest_few_are_kept() {
    let world = people();
    let at = world.anchor(&world.mira, &world.app);
    let mut book = empty();
    let id = book.save(&at, "v0", None, 10).unwrap();
    let mut seen = 1;
    for number in 1..=MOST_EARLIER + 2 {
        book.edit(&at, &id, seen, &format!("v{number}"), 20).unwrap();
        seen += 1;
    }
    let one = book.get(&id).unwrap();
    assert_eq!((one.before.len(), one.before[0].text.as_str()), (MOST_EARLIER, "v6"), "the newest are kept, the newest first");

    book.undo(&at, &id, seen, 30).unwrap();
    seen += 1;
    assert_eq!(book.get(&id).unwrap().text, "v6");
    book.edit(&at, &id, seen, "v6", 31).unwrap();
    assert_eq!(book.get(&id).unwrap().revision, seen, "the same words again change nothing");
    while book.undo(&at, &id, seen, 32).is_ok() {
        seen += 1;
    }
    assert!(matches!(book.undo(&at, &id, seen, 33), Err(Fault::Text(_))), "there is a limit to taking back");
    assert_eq!(book.get(&id).unwrap().text, "v2", "the oldest that was kept is where it ends");
}

#[test]
fn a_correction_may_not_be_the_words_of_another_decision() {
    let world = people();
    let at = world.anchor(&world.mira, &world.app);
    let mut book = empty();
    let zip = book.save(&at, "Keep the ZIP", None, 10).unwrap();
    book.save(&at, "Run the checks first", None, 10).unwrap();
    assert!(matches!(book.edit(&at, &zip, 1, "run the CHECKS first", 11), Err(Fault::Text(_))));
    assert_eq!(book.get(&zip).unwrap().revision, 1);
    // The same words in another Project are another decision's, and fine.
    let other = world.anchor(&world.pavel, &world.other_app);
    book.save(&other, "Run the checks first", None, 10).unwrap();
    assert_eq!(book.all().len(), 3);
}

#[test]
fn a_decision_is_made_narrower_and_never_wider() {
    let world = people();
    let at = world.anchor(&world.mira, &world.app);
    let mut book = empty();
    let id = book.save(&at, "Keep the ZIP", None, 10).unwrap();
    book.narrow(&at, &id, 1, Reach::Agent { agent: "Codex".into() }, 11).unwrap();
    assert_eq!(book.get(&id).unwrap().reach, Reach::Agent { agent: "codex".into() }, "an agent is kept by the key of its card");
    assert_eq!(book.narrow(&at, &id, 2, Reach::Project, 12), Err(Fault::Wider));
    assert_eq!(book.narrow(&at, &id, 2, Reach::Agent { agent: "claude".into() }, 12), Err(Fault::Wider));
    assert!(matches!(book.narrow(&at, &id, 2, Reach::Agent { agent: " ".into() }, 12), Err(Fault::Text(_))));
    book.narrow(&at, &id, 2, Reach::Agent { agent: "codex".into() }, 12).unwrap();
    assert_eq!(book.get(&id).unwrap().revision, 2, "the same reach again changes nothing");

    book.undo(&at, &id, 2, 13).unwrap();
    assert_eq!(book.get(&id).unwrap().reach, Reach::Project, "a person who narrowed it by mistake takes it back");
}

#[test]
fn removing_takes_the_decision_and_what_was_kept_of_where_it_went_and_says_how_many_conversations_had_it() {
    let world = people();
    let at = world.anchor(&world.mira, &world.app);
    let mut book = empty();
    let id = book.save(&at, "Keep the ZIP", None, 10).unwrap();
    let keep = book.save(&at, "Run the checks first", None, 10).unwrap();
    let (first, second) = (work(&world, "bind-1"), work(&world, "task-9"));
    for who in [&first, &second] {
        let told = book.context(&world.all, who);
        book.mark_given(who.key, who.agent, &told.items.iter().map(|item| (item.decision.clone(), item.revision)).collect::<Vec<_>>(), 20);
    }
    assert_eq!(book.given_count(&id), 2);

    let removed = book.remove(&id, 1).unwrap();
    assert_eq!((removed.was, removed.given), (State::Accepted, 2));
    assert!(book.get(&id).is_none());
    assert_eq!(book.given_count(&id), 0, "nothing is kept of where a removed decision went");
    assert_eq!(book.given_count(&keep), 2, "what was not removed is as it was");
    let told = book.context(&world.all, &work(&world, "task-10"));
    assert!(!told.text.contains("ZIP") && told.text.contains("checks"), "a removed decision is given to no new work: {}", told.text);

    let proposal = book.put_forward(&at, "Use tabs", None, 30).unwrap();
    assert_eq!(book.remove(&proposal, 1).unwrap().was, State::Proposed, "a proposal is dismissed the same way");
}

#[test]
fn clearing_takes_every_decision_of_one_assistant_in_one_project_and_no_other() {
    let world = people();
    let (mira, pavel, ola_in_app) = (world.anchor(&world.mira, &world.app), world.anchor(&world.pavel, &world.other_app), world.anchor(&world.ola, &world.app));
    let mut book = empty();
    for words in ["one", "two", "three"] {
        book.save(&mira, words, None, 1).unwrap();
    }
    book.put_forward(&mira, "four", None, 1).unwrap();
    book.save(&pavel, "one", None, 1).unwrap();
    book.save(&ola_in_app, "one", None, 1).unwrap();

    assert_eq!(book.clear(&world.mira, &world.app), 4);
    assert_eq!(book.clear(&world.mira, &world.app), 0);
    assert_eq!((book.of(&world.pavel, &world.other_app).count(), book.of(&world.ola, &world.app).count()), (1, 1), "another assistant's, in this Project or another, is left");
}

#[test]
fn a_decision_is_its_assistants_and_its_projects_alone() {
    let world = people();
    let (mira, pavel, ola_in_app, ola_in_other) =
        (world.anchor(&world.mira, &world.app), world.anchor(&world.pavel, &world.other_app), world.anchor(&world.ola, &world.app), world.anchor(&world.ola, &world.other_app));
    let mut book = empty();
    let zip = book.save(&mira, "Keep the ZIP", None, 1).unwrap();
    book.save(&pavel, "Keep the tarball", None, 1).unwrap();
    book.save(&ola_in_app, "Answer in Russian", None, 1).unwrap();

    // Two Projects that are both called `app` are two: the Computer and the real place are what tells them apart.
    assert_ne!(world.app, world.other_app);
    let of = |who: &_, project: &_| book.of(who, project).map(|one| one.text.clone()).collect::<Vec<_>>();
    assert_eq!(of(&world.mira, &world.app), ["Keep the ZIP"]);
    assert_eq!(of(&world.pavel, &world.other_app), ["Keep the tarball"]);
    assert_eq!(of(&world.ola, &world.app), ["Answer in Russian"]);
    assert!(of(&world.mira, &world.other_app).is_empty() && of(&world.ola, &world.other_app).is_empty(), "nothing is shared across Projects");

    // The personal assistant is another owner from the Project's own in the very same Project: nothing is shared with it implicitly, either way.
    let told_to_ola = book.context(&world.all, &work_of(&world.ola, &world.app, "task-1"));
    assert!(told_to_ola.text.contains("Russian") && !told_to_ola.text.contains("ZIP"), "{}", told_to_ola.text);
    let told_to_mira = book.context(&world.all, &work(&world, "task-1"));
    assert!(told_to_mira.text.contains("ZIP") && !told_to_mira.text.contains("Russian"), "{}", told_to_mira.text);

    // A change that names a decision of another assistant or Project is refused, whatever its id.
    assert!(matches!(book.edit(&pavel, &zip, 1, "Keep the tarball too", 2), Err(Fault::Scope(_))));
    assert!(matches!(book.accept(&ola_in_other, &zip, 1, 2), Err(Fault::Scope(_))));
    assert_eq!(book.get(&zip).unwrap().text, "Keep the ZIP");
}

#[test]
fn a_decision_can_only_be_made_for_an_assistant_in_use_that_is_allowed_in_the_project() {
    let mut world = people();
    assert!(Anchor::check(&world.all, &world.mira, &world.other_app).is_err(), "a Project's assistant is for its Project alone");
    let ghost = crate::assistants::id::AssistantId::fresh(|_| false).unwrap();
    assert!(matches!(Anchor::check(&world.all, &ghost, &world.app), Err(Fault::Scope(_))));
    let seen = world.all.get(&world.mira).unwrap().revision;
    world.all.archive(&world.mira, seen, 5).unwrap();
    assert!(matches!(Anchor::check(&world.all, &world.mira, &world.app), Err(Fault::Scope(words)) if words.contains("put away")));
}

#[test]
fn a_project_that_was_taken_back_leaves_what_is_kept_out_of_reach_and_still_removable() {
    let mut world = people();
    let at = world.anchor(&world.ola, &world.other_app);
    let mut book = empty();
    let id = book.save(&at, "Keep the tarball", None, 1).unwrap();
    let who = work_of(&world.ola, &world.other_app, "task-1");
    assert!(book.context(&world.all, &who).text.contains("tarball"));

    let seen = world.all.get(&world.ola).unwrap().revision;
    world.all.revoke(&world.ola, seen, &world.other_app, 9).unwrap();
    let one = book.get(&id).unwrap().clone();
    assert_eq!(book.standing_of(&world.all, &one), super::scope::Standing::ProjectTakenBack);
    let told = book.context(&world.all, &who);
    assert_eq!((told.text.as_str(), told.held_back.is_some()), ("", true), "what is out of reach is given to no work");
    assert!(Anchor::check(&world.all, &world.ola, &world.other_app).is_err(), "and no new decision is made there");

    book.remove(&id, 1).unwrap();
    assert!(book.all().is_empty(), "removing needs no allowance");
}

#[test]
fn what_an_assistant_remembers_goes_with_it_when_it_is_let_go_of() {
    let mut world = people();
    let (mira, pavel) = (world.anchor(&world.mira, &world.app), world.anchor(&world.pavel, &world.other_app));
    let mut book = empty();
    book.save(&mira, "Keep the ZIP", None, 1).unwrap();
    book.save(&pavel, "Keep the tarball", None, 1).unwrap();

    // Put away, an assistant keeps what it remembers and gives it to nothing.
    let seen = world.all.get(&world.mira).unwrap().revision;
    world.all.archive(&world.mira, seen, 4).unwrap();
    assert_eq!(book.drop_unowned(&world.all), 0);
    assert!(book.context(&world.all, &work(&world, "task-1")).held_back.is_some());
    // Let go of, it takes them with it.
    let seen = world.all.get(&world.mira).unwrap().revision;
    world.all.let_go(&world.mira, seen).unwrap();
    assert_eq!(book.drop_unowned(&world.all), 1);
    assert_eq!(book.all().len(), 1);
    assert_eq!(book.let_go_of(&world.pavel), 1);
    assert!(book.all().is_empty());
}

#[test]
fn only_a_few_proposals_wait_and_none_crowds_out_a_decision() {
    let world = people();
    let at = world.anchor(&world.mira, &world.app);
    let mut book = empty();
    let kept = book.save(&at, "Keep the ZIP", None, 1).unwrap();
    for number in 0..MOST_PROPOSED + 5 {
        book.put_forward(&at, &format!("suggestion {number}"), None, 2 + number as u64).unwrap();
    }
    let waiting: Vec<String> = book.of(&world.mira, &world.app).filter(|one| one.state == State::Proposed).map(|one| one.text.clone()).collect();
    assert_eq!(waiting.len(), MOST_PROPOSED);
    assert_eq!(waiting[0], "suggestion 5", "the oldest let go");
    assert!(book.get(&kept).is_some());

    // A Project holds so many decisions, and a person's own yes is refused past that, in words, and writes nothing.
    let mut full = empty();
    for number in 0..MOST_PER_PROJECT {
        full.save(&at, &format!("decision {number}"), None, 1).unwrap();
    }
    assert_eq!(full.save(&at, "one more", None, 1), Err(Fault::Full { what: "decisions for one Project", most: MOST_PER_PROJECT }));
    assert!(full.put_forward(&at, "one more", None, 1).is_err(), "no proposal crowds out a decision, so there is no room for one either");
    full.save(&world.anchor(&world.pavel, &world.other_app), "another Project has its own room", None, 1).unwrap();
}

#[test]
fn where_a_decision_came_from_is_kept_as_names_and_a_number_and_a_bad_place_is_refused() {
    let world = people();
    let at = world.anchor(&world.mira, &world.app);
    let mut book = empty();
    let mut from = source("conv-a");
    from.title = "  Release\n\u{200b}notes \u{e0041} ".into();
    from.agent = "Claude Code".into();
    let id = book.save(&at, "Keep the ZIP", Some(from), 10).unwrap();
    let kept = book.get(&id).unwrap().source.clone().unwrap();
    assert_eq!((kept.agent.as_str(), kept.title.as_str(), kept.message), ("claude", "Release notes", Some(3)), "the agent by its card, the title for the eye only");

    for bad in [source("conv a"), source("-flag"), source(""), source(&"x".repeat(300)), super::record::Source { message: Some(0), ..source("conv-a") }, super::record::Source { task: Some("a b".into()), ..source("conv-a") }] {
        assert!(matches!(book.save(&at, "Run the checks first", Some(bad), 11), Err(Fault::Text(_))));
    }
    assert_eq!(book.all().len(), 1, "a place that cannot be kept makes no decision");
}

#[test]
fn a_damaged_earlier_version_does_not_replace_the_current_decision() {
    let world = people();
    let at = world.anchor(&world.ola, &world.app);
    let mut book = empty();
    let id = book.save(&at, "Store drafts", None, 1).unwrap();
    book.edit(&at, &id, 1, "Store releases", 2).unwrap();
    book.decisions[0].before[0].text = "  ".into();
    let saved = book.get(&id).unwrap().clone();
    assert!(matches!(book.undo(&at, &id, 2, 3), Err(Fault::Text(_))));
    assert_eq!(book.get(&id), Some(&saved));
}
