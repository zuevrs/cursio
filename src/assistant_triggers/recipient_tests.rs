//! The recipient that a trigger was drafted and shown for: the assistant, the Project and the folder that a person saw and said yes to stay the ones that are written, however the people change between the
//! preview and the yes; what is refused writes not a byte, so that the same Save pressed again makes what was asked, once; a change that leaves the words and the clock alone leaves them, even when a form
//! sends them again; and the three moments that a preview shows, across the night that the clocks change, are the ones that wake it. The clock is the `now` that each call is given and the people are the
//! synthetic store of `fixtures`: no agent is started, no account is read and no network is asked.

use super::Fault;
use super::door::Barred;
use super::driver::Woke;
use super::fixtures::{How, Rig, T0, parent};
use super::make::{Edit, Make};
use super::preview::{First, NEXT_SHOWN, Waits, Who};
use super::record::{Cause, Quota, Stand, State, TriggerId};
use crate::assistant_tasks::record::Access;
use crate::assistants::boundary;
use crate::assistants::id::AssistantId;
use crate::assistants::record::{Draft as AssistantDraft, Scope, Seat};
use crate::zone::{DAY, Zone, days_from_civil, local_in_test};

const HOUR: i64 = 3_600;

/// The draft of a trigger of the rig's assistant, in the rig's Project, that wakes at `when` on the clock of `tz`: this Computer's where none is said. Its limits leave room for a day of runs.
fn draft(rig: &Rig, when: &str, tz: Option<&str>) -> Make {
    Make {
        assistant: rig.world.owner.clone(),
        folder: rig.world.root.clone(),
        name: "Watch the build".into(),
        when: when.into(),
        tz: tz.map(str::to_string),
        brief: "Look at what changed and say whether it needs a person.".into(),
        access: Access::Read,
        source: parent("parent-1"),
        quota: Quota { per_day: 12, at_once: 1, minutes: 30 },
    }
}

/// Save: the draft is made into a trigger, switched off.
fn save(rig: &Rig, ask: Make, now: i64) -> Result<TriggerId, Fault> {
    rig.world.triggers.make(&rig.world.people, &rig.world.tasks, ask, now)
}

/// The trigger is tried by hand and what it did is seen: what a person has looked at when they say yes.
fn tried(rig: &Rig, id: &TriggerId, now: i64) {
    rig.run(|process| {
        let n = rig.book().get(id).unwrap().cursor.seq + 1;
        assert_eq!(process.driver.run_now(id, Cause::Trial, now).unwrap(), Woke::Started { n }, "the trial starts a Thread");
        rig.end(&rig.task_of(id, n), How::Done("looked at the project"));
        assert!(process.driver.settle(now) >= 1, "the trial is brought up to date");
    });
}

/// A second assistant that has the name of the first, works in the same Project with the same agents, and so is what a name alone cannot tell from it.
fn twin_of_the_reviewer(rig: &Rig) -> AssistantId {
    let draft = AssistantDraft {
        name: "Reviewer".into(),
        role: "reviews diffs".into(),
        scope: Scope::Personal,
        host: String::new(),
        talks: Seat { agent: "claude".into(), model: None },
        works: Some(Seat { agent: "codex".into(), model: Some("gpt-test".into()) }),
        allowed: vec![boundary::grant("", &rig.world.root, 1).unwrap()],
    };
    rig.world.people.create(draft).unwrap()
}

#[test]
fn a_yes_that_meets_a_project_taken_back_is_refused_and_writes_nothing_and_the_retry_after_it_is_given_again_takes_what_was_shown() {
    let rig = Rig::new("recipient-revoked");
    let id = save(&rig, draft(&rig, "every 1h", Some("+03:00")), T0).unwrap();
    tried(&rig, &id, T0);
    let shown = rig.run(|process| process.driver.preview(&id, T0 + 10)).unwrap();
    let Who::Ready(stand) = &shown.who else { panic!("{:?}", shown.who) };
    let stand = stand.clone();
    assert_eq!(shown.first, First::SwitchOn);
    // After the preview, and before the yes, the Project is taken back from the assistant.
    let owner = rig.world.owner.clone();
    let seen = rig.world.people.read().get(&owner).unwrap().revision;
    rig.world.people.revoke_project(&owner, seen, &stand.project).unwrap();
    let (written, asked) = (rig.book().revision(), rig.agents.asked());
    for now in [T0 + 20, T0 + 30] {
        let said = rig.run(|process| process.driver.enable(&id, now));
        assert!(matches!(said, Err(Fault::Scope(_))), "the Project is gone, so the yes is not taken, and again it is not: {said:?}");
    }
    let one = rig.book().get(&id).unwrap().clone();
    assert_eq!((one.state, one.approved), (State::Disabled, None), "it stays as it was: off, and nobody was said yes to");
    assert_eq!(rig.book().revision(), written, "a refused yes writes not a byte, however often it is pressed");
    let now = rig.run(|process| process.driver.preview(&id, T0 + 40)).unwrap();
    assert!(matches!(now.who, Who::Cannot(Barred::Scope(_))), "the preview says that nobody can do it: {:?}", now.who);
    // A Project that is called the same in another folder is another Project, and no stand-in for the one that was taken back.
    let lookalike = rig.world.top.join("elsewhere").join(rig.world.root.file_name().unwrap());
    std::fs::create_dir_all(lookalike.join("src")).unwrap();
    let seen = rig.world.people.read().get(&owner).unwrap().revision;
    rig.world.people.allow_folder(&owner, seen, &lookalike).unwrap();
    let said = rig.run(|process| process.driver.enable(&id, T0 + 45));
    assert!(matches!(said, Err(Fault::Scope(_))), "the Project that was shown is not the one that is called the same: {said:?}");
    assert_eq!(rig.book().revision(), written, "and nothing is written");
    // The Project is given again. It is the same Project, so the yes that is pressed again is for what was shown.
    let seen = rig.world.people.read().get(&owner).unwrap().revision;
    rig.world.people.allow_folder(&owner, seen, &rig.world.root).unwrap();
    rig.run(|process| process.driver.enable(&id, T0 + 50)).unwrap();
    let one = rig.book().get(&id).unwrap().clone();
    assert!(one.is_enabled());
    assert_eq!(one.approved, Some(stand), "the same agent, account, Project and folder that the person was shown");
    assert_eq!((rig.book().all().len(), rig.agents.asked()), (1, asked), "one trigger, and nothing of it asked a model");
}

#[test]
fn an_assistant_with_the_name_of_one_that_was_put_away_is_given_none_of_its_triggers_and_the_old_one_comes_back_as_itself() {
    let rig = Rig::new("recipient-twin");
    let old = rig.world.owner.clone();
    let id = save(&rig, draft(&rig, "every 1h", Some("+03:00")), T0).unwrap();
    tried(&rig, &id, T0);
    let shown = rig.run(|process| process.driver.preview(&id, T0 + 10)).unwrap();
    let Who::Ready(stand) = &shown.who else { panic!("{:?}", shown.who) };
    let stand = stand.clone();
    // The assistant that the person was shown is put away, and another is made under the same name, in the same Project, with the same agents.
    let seen = rig.world.people.read().get(&old).unwrap().revision;
    rig.world.people.archive(&old, seen).unwrap();
    let new = twin_of_the_reviewer(&rig);
    let name_of = |who: &AssistantId| rig.world.people.read().get(who).unwrap().name.clone();
    assert_ne!(new, old);
    assert_eq!(name_of(&new), name_of(&old), "the same name, as a person reads it");
    let written = rig.book().revision();
    let said = rig.run(|process| process.driver.enable(&id, T0 + 20));
    assert!(matches!(said, Err(Fault::Scope(_))), "the yes was to the assistant that was put away: {said:?}");
    assert_eq!(rig.book().revision(), written, "and nothing is written");
    assert_eq!(rig.book().get(&id).unwrap().assistant, old, "the trigger is still the old assistant's: a name is no id");
    assert_eq!(rig.book().of_assistant(&new).count(), 0, "the twin was given none of it");
    // The twin makes a trigger of its own, and the two do not touch.
    let own = save(&rig, Make { assistant: new.clone(), ..draft(&rig, "every 2h", Some("+03:00")) }, T0 + 30).unwrap();
    assert_ne!(own, id);
    assert_eq!(rig.book().get(&own).unwrap().assistant, new);
    assert_eq!(rig.book().get(&id).unwrap().assistant, old);
    // The old one cannot come back under the name that is the twin's now, and comes back under another: it is the same assistant, so its trigger is its own again.
    let seen = rig.world.people.read().get(&old).unwrap().revision;
    let refused = rig.world.people.restore(&old, seen, None);
    assert!(matches!(&refused, Err(crate::assistants::Fault::NameTaken { by }) if *by == new), "{refused:?}");
    rig.world.people.restore(&old, seen, Some("Reviewer Old")).unwrap();
    rig.run(|process| process.driver.enable(&id, T0 + 40)).unwrap();
    let one = rig.book().get(&id).unwrap().clone();
    assert_eq!((one.assistant, one.approved), (old, Some(stand)), "switched on for the assistant and the Project that were shown");
    assert_eq!(rig.book().get(&own).unwrap().state, State::Disabled, "the twin's own trigger was not touched by any of it");
}

#[test]
fn a_draft_that_cannot_be_saved_writes_nothing_and_the_same_save_pressed_after_the_cause_is_gone_makes_exactly_one_trigger() {
    let rig = Rig::new("recipient-retry");
    let ask = draft(&rig, "every 1h", Some("+03:00"));
    let owner = rig.world.owner.clone();
    let seen = rig.world.people.read().get(&owner).unwrap().revision;
    let project = rig.world.people.read().get(&owner).unwrap().allowed[0].project.clone();
    rig.world.people.revoke_project(&owner, seen, &project).unwrap();
    for now in [T0, T0 + 5] {
        let said = save(&rig, ask.clone(), now);
        assert!(matches!(said, Err(Fault::Scope(_))), "Save is refused, and pressed again it is refused the same way: {said:?}");
    }
    assert!(rig.book().all().is_empty());
    assert_eq!(rig.book().revision(), 0, "not a byte was written");
    let seen = rig.world.people.read().get(&owner).unwrap().revision;
    rig.world.people.allow_folder(&owner, seen, &rig.world.root).unwrap();
    let id = save(&rig, ask, T0 + 10).unwrap();
    assert_eq!(rig.book().all().len(), 1, "exactly one trigger");
    let one = rig.book().get(&id).unwrap().clone();
    assert_eq!((one.state, one.approved, one.project), (State::Disabled, None, project), "off, nobody said yes to, and for the Project that was drafted");
    assert_eq!((one.when.as_str(), one.tz.as_deref(), one.name.as_str()), ("every 1h", Some("+03:00"), "Watch the build"), "with the words and the clock that were drafted");
}

#[test]
fn an_account_that_changes_after_a_preview_is_shown_by_the_next_one_and_the_yes_is_for_the_one_that_is_shown_then() {
    let mut rig = Rig::new("recipient-account");
    let id = save(&rig, draft(&rig, "every 1h", Some("+03:00")), T0).unwrap();
    tried(&rig, &id, T0);
    let shown = rig.run(|process| process.driver.preview(&id, T0 + 10)).unwrap();
    let Who::Ready(first) = &shown.who else { panic!("{:?}", shown.who) };
    let first = first.clone();
    assert_eq!(first.account, "work");
    // The person is signed in as another account when they come to say yes: the next preview says so, and says that nothing else is another.
    rig.account = "personal".into();
    let shown = rig.run(|process| process.driver.preview(&id, T0 + 20)).unwrap();
    let Who::Ready(second) = &shown.who else { panic!("{:?}", shown.who) };
    let second = second.clone();
    assert_eq!(second, Stand { account: "personal".into(), ..first.clone() });
    assert_eq!(shown.differs, None, "it was never switched on, so nothing that it was switched on for has changed");
    // The yes is for what the preview says then, and what is kept is exactly that.
    rig.run(|process| process.driver.enable(&id, T0 + 30)).unwrap();
    assert_eq!(rig.book().get(&id).unwrap().approved, Some(second));
    // Back on the account that was shown first, the preview tells that it is not the one that the trigger was switched on for.
    rig.account = "work".into();
    let shown = rig.run(|process| process.driver.preview(&id, T0 + 40)).unwrap();
    assert_eq!(shown.differs, Some(Stand::ACCOUNT));
}

#[test]
fn a_change_that_leaves_the_words_and_the_clock_alone_leaves_them_even_when_a_form_sends_them_again() {
    let rig = Rig::new("recipient-edit");
    let when = "at 2027-02-01 09:00";
    let id = save(&rig, draft(&rig, when, Some("+03:00")), T0).unwrap();
    tried(&rig, &id, T0);
    let shown = rig.run(|process| process.driver.preview(&id, T0 + 5)).unwrap();
    assert_eq!(shown.first, First::SwitchOn, "tried as it is, so what comes next is a person's yes");
    let edit = |edit: Edit, now: i64| {
        let seen = rig.book().get(&id).unwrap().revision;
        rig.world.triggers.change(|book| book.edit(&id, seen, edit, now))
    };
    let again = |more: Edit| Edit { when: Some(when.into()), tz: Some(Some("+03:00".into())), ..more };
    // Before the moment: the form sends every field, and the ones that are the same change nothing.
    edit(again(Edit { name: Some("Watch the build daily".into()), ..Edit::default() }), T0 + 10).unwrap();
    let one = rig.book().get(&id).unwrap().clone();
    assert_eq!((one.name.as_str(), one.when.as_str(), one.tz.as_deref()), ("Watch the build daily", when, Some("+03:00")));
    // What was shown is of the trigger as it was: a trial by hand comes first again, and a yes to the old preview is not taken.
    let shown = rig.run(|process| process.driver.preview(&id, T0 + 15)).unwrap();
    assert_eq!(shown.first, First::Trial);
    assert_eq!(rig.run(|process| process.driver.enable(&id, T0 + 20)), Err(Fault::NotTrialled));
    // A month later the moment has gone by. A form that sends its words again is not told that they are a moment that has gone by: they are what the trigger had.
    let late = T0 + 30 * DAY;
    let before = rig.book().revision();
    let said = edit(again(Edit { brief: Some("Look at the tests too.".into()), ..Edit::default() }), late);
    assert_eq!(said, Ok(()), "the words and the clock are the ones that the trigger has, so only the brief changes");
    let one = rig.book().get(&id).unwrap().clone();
    assert_eq!((one.brief.as_str(), one.when.as_str(), one.tz.as_deref()), ("Look at the tests too.", when, Some("+03:00")), "the schedule text and the clock are kept as they were written");
    assert_eq!(rig.book().revision(), before + 1, "one write");
    // The same words with spaces about them are the same words.
    let before = rig.book().revision();
    edit(Edit { when: Some(format!("  {when} ")), ..Edit::default() }, late).unwrap();
    assert_eq!((rig.book().revision(), rig.book().get(&id).unwrap().when.as_str()), (before, when), "the same moment, so nothing is written");
    // What is different is still asked as a new moment: another one that has gone by is refused and writes nothing, and one ahead is kept.
    let before = rig.book().revision();
    let refused = edit(Edit { when: Some("at 2027-02-02 09:00".into()), ..Edit::default() }, late);
    assert!(matches!(refused, Err(Fault::Text(_))), "{refused:?}");
    assert_eq!(rig.book().revision(), before, "nothing was written");
    assert_eq!(rig.book().get(&id).unwrap().when, when);
    edit(Edit { when: Some("at 2027-03-01 09:00".into()), ..Edit::default() }, late).unwrap();
    assert_eq!(rig.book().get(&id).unwrap().when, "at 2027-03-01 09:00");
    // The preview that is asked for now tells the moment that it has now.
    let shown = rig.run(|process| process.driver.preview(&id, late)).unwrap();
    let Waits::Times { zone, next, .. } = &shown.waits else { panic!("{:?}", shown.waits) };
    let told: Vec<String> = next.iter().map(|&moment| zone.show(moment)).collect();
    assert_eq!(told, vec!["Mon 2027-03-01 09:00 +03:00".to_string()], "{told:?}");
    // A change that is the same as what is there writes nothing, and a form that was opened on an older revision is refused and writes nothing.
    let before = rig.book().revision();
    let brief = rig.book().get(&id).unwrap().brief.clone();
    edit(Edit { brief: Some(brief), ..Edit::default() }, late + 10).unwrap();
    assert_eq!(rig.book().revision(), before, "the same words are no change");
    let seen = rig.book().get(&id).unwrap().revision;
    let stale = rig.world.triggers.change(|book| book.edit(&id, seen - 1, Edit { name: Some("Another".into()), ..Edit::default() }, late + 20));
    assert_eq!(stale, Err(Fault::Stale { revision: seen }));
    assert_eq!((rig.book().revision(), rig.book().get(&id).unwrap().name.as_str()), (before, "Watch the build daily"), "a stale form changes nothing");
}

/// What a trigger that wakes at `when` on this computer's clock shows as its next moments from `now`, checked against `said`, and then tried and switched on at `now`: the rig, the trigger and the moments.
fn the_moments_across(tag: &str, when: &str, now: i64, said: [&str; 3]) -> (Rig, TriggerId, Vec<i64>) {
    let rig = Rig::new(tag);
    let id = save(&rig, draft(&rig, when, None), now).unwrap();
    let shown = rig.run(|process| process.driver.preview(&id, now)).unwrap();
    let Waits::Times { zone, own, next } = &shown.waits else { panic!("{:?}", shown.waits) };
    assert!(!own, "it names no zone of its own: it is on the clock of this computer");
    assert_eq!(next.len(), NEXT_SHOWN, "{next:?}");
    let told: Vec<String> = next.iter().map(|&moment| zone.show(moment)).collect();
    for (line, want) in told.iter().zip(said) {
        assert!(line.starts_with(want), "{told:?}");
    }
    assert!(next.windows(2).all(|pair| pair[0] < pair[1]), "the moments go forward and none is shown twice: {next:?}");
    let moments = next.clone();
    rig.run(|process| rig.arm(process, &id, now));
    (rig, id, moments)
}

/// The numbers of the runs that a step of the program at `now` started; each of them is ended well, as the task layer would.
fn runs_at(rig: &Rig, id: &TriggerId, now: i64) -> Vec<u64> {
    let step = rig.run(|process| process.driver.step(now));
    let started: Vec<u64> = step.woke.iter().filter_map(|(_, woke)| if let Woke::Started { n } = woke { Some(*n) } else { None }).collect();
    for n in &started {
        rig.end(&rig.task_of(id, *n), How::Done("looked at the project"));
    }
    rig.run(|process| process.driver.settle(now));
    started
}

/// The United States' Eastern time: its clocks go forward on 2027-03-14 and back on 2027-11-07.
fn new_york() -> Zone {
    Zone::posix("EST5EDT,M3.2.0,M11.1.0").unwrap()
}

/// The instant of a time on a clock that is `offset` hours east of UTC.
fn at(offset: i64, year: i64, month: i64, day: i64, hour: i64, minute: i64) -> i64 {
    days_from_civil(year, month, day) * DAY + hour * 3600 + minute * 60 - offset * 3600
}

#[test]
fn the_three_moments_shown_across_the_night_the_clocks_go_forward_are_the_ones_that_wake_it() {
    let _in_new_york = local_in_test(new_york());
    // 2027-03-14: at 02:00 the clock goes to 03:00, so 02:30 is not on it: the moment is the jump itself, and the nights after it are at their own 02:30.
    let said = ["Sun 2027-03-14 03:00 -04:00", "Mon 2027-03-15 02:30 -04:00", "Tue 2027-03-16 02:30 -04:00"];
    let (rig, id, next) = the_moments_across("recipient-spring", "daily 02:30", at(-5, 2027, 3, 13, 12, 0), said);
    assert!(runs_at(&rig, &id, next[0] - 60).is_empty(), "not before the first moment that is shown");
    assert_eq!(runs_at(&rig, &id, next[0]), vec![2], "the first moment that is shown wakes it, once");
    assert!(runs_at(&rig, &id, next[0] + HOUR).is_empty(), "and nothing wakes it an hour after");
    assert_eq!(runs_at(&rig, &id, next[1]), vec![3]);
    assert_eq!(runs_at(&rig, &id, next[2]), vec![4]);
}

#[test]
fn the_three_moments_shown_across_the_night_the_clocks_go_back_wake_it_once_each_and_the_hour_that_is_twice_wakes_nothing_more() {
    let _in_new_york = local_in_test(new_york());
    // 2027-11-07: at 02:00 the clock goes back to 01:00, so 01:30 is on it twice, and the moment is the first of them.
    let said = ["Sun 2027-11-07 01:30 -04:00", "Mon 2027-11-08 01:30 -05:00", "Tue 2027-11-09 01:30 -05:00"];
    let (rig, id, next) = the_moments_across("recipient-fall", "daily 01:30", at(-4, 2027, 11, 6, 12, 0), said);
    assert_eq!(runs_at(&rig, &id, next[0]), vec![2], "the first 01:30 wakes it");
    assert!(runs_at(&rig, &id, next[0] + HOUR).is_empty(), "01:30 on the clock again, an hour later, is the moment that was handled: no second run");
    assert_eq!(runs_at(&rig, &id, next[1]), vec![3]);
    assert_eq!(runs_at(&rig, &id, next[2]), vec![4]);
}

#[test]
fn a_second_card_cannot_add_another_copy_of_the_same_watch() {
    let rig = Rig::new("recipient-copy");
    let world = &rig.world;
    let add = |ask| world.triggers.make_once(&world.people, &world.tasks, ask, T0);
    let mut ask = draft(&rig, "every 1h", None);
    add(ask.clone()).unwrap();
    let before = rig.book().revision();
    ask.brief.push(' ');
    assert!(matches!(add(ask.clone()), Err(Fault::Text(_))));
    assert_eq!(rig.book().revision(), before);
    ask.when = "every 2h".into();
    add(ask).unwrap();
    let files = draft(&rig, super::event::WHEN_FILES, None);
    add(files.clone()).unwrap();
    assert!(matches!(add(files), Err(Fault::Text(_))));
    assert_eq!(rig.book().all().len(), 3);
    assert_eq!(rig.agents.asked(), 0);
}
