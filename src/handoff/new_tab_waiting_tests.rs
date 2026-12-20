//! The brief that a new tab begins from is a file that its agent reads later, and what was written down for the work can be taken back before it is (`payload::brief_without_a_card`, `waiting::Waiting`,
//! the file that `save` keeps). Here the brief is the real one and the file is a real one in a folder of this test's own, held as the window holds it and made again as the keeper says now: a note that was
//! taken back, corrected or put out of reach, a rule that stays, a file that was cleaned away or written over by something else, and the agent that a brief was made for. Every keeper is a stand-in.

use super::payload::brief_without_a_card;
use super::recall::{Ask, Keeper, Kind, NONE_RECORDED, Reach, Record, Unread};
use super::waiting::Waiting;
use super::{Brief, DEFAULT_LIMIT, Extras, HandoffMode, MOST_KEPT, Origin, save};
use crate::acp::{Step, StepStatus};
use crate::assistants::id::ProjectId;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// What is written down, as a test changes it between the brief that was saved and the agent that reads it.
struct Written(Mutex<Vec<Record>>);

impl Written {
    fn change(&self, change: impl FnOnce(&mut Vec<Record>)) {
        let mut held = self.0.lock().unwrap_or_else(|held| held.into_inner());
        change(&mut *held);
    }
}

impl Keeper for Written {
    fn read(&self, _: &Ask) -> Result<Vec<Record>, Unread> {
        Ok(self.0.lock().unwrap_or_else(|held| held.into_inner()).clone())
    }
}

fn project(root: &str) -> ProjectId {
    ProjectId::of("", Path::new(root))
}

/// The work of `/w/app`, for the agent that starts with `account`.
fn ask_for(account: &str) -> Ask {
    Ask { project: Some(project("/w/app")), account: account.into(), ..Ask::default() }
}

fn record(id: &str, kind: Kind, text: &str) -> Record {
    Record { id: id.into(), revision: 1, kind, text: text.into(), reach: Reach::default(), origin: None }
}

fn brief() -> Brief {
    Brief {
        origin: Origin { product: "Claude Code".into(), session: Some("abc-123".into()), folder: "/w/app".into(), branch: Some("main".into()) },
        goal: "Fix the login bug".into(),
        asked: vec!["Fix the login bug".into(), "Now the tests".into()],
        asks: 2,
        touched: vec!["src/login.rs".into()],
        plan: vec![Step { what: "Renew the token".into(), status: StepStatus::Doing }],
        last: "The token is renewed.".into(),
        last_len: 21,
    }
}

/// A rule and three notes, all for this work.
fn a_day_of_notes() -> Written {
    Written(Mutex::new(vec![
        record("rule-installer", Kind::Constraint, "Never touch the installer."),
        record("note-commits", Kind::Memory, "Prefer small commits."),
        record("note-tabs", Kind::Memory, "Use tabs in the Makefile."),
        record("note-docs", Kind::Memory, "Docs go in docs/."),
    ]))
}

/// The brief of a hand-off to a new tab for the agent that starts with the account of `ask`, saved as the window saves it and held with what it carried: the hold, the file and its words.
fn saved(keeper: &Written, mode: HandoffMode, ask: &Ask, folder: &Path, at: u64) -> (Waiting, PathBuf, String) {
    let made = brief_without_a_card(&brief(), mode, Extras::default(), keeper, ask, DEFAULT_LIMIT).expect("a brief is made");
    let file = save(folder, "Claude Code", "Codex", &made.markdown, at).expect("the brief is kept");
    let mut waiting = Waiting::new(ask.clone(), BTreeSet::new(), made.recall.clone());
    waiting.holds(&file, &made.markdown);
    (waiting, file, made.markdown)
}

fn read(file: &Path) -> String {
    std::fs::read_to_string(file).expect("the file is there")
}

/// The lines of `before` that `after` does not have.
fn lines_gone(before: &str, after: &str) -> Vec<String> {
    before.lines().filter(|line| !after.lines().any(|other| other == *line)).map(str::to_string).collect()
}

/// The brief with what stands under its Decisions heading taken out: what it says of everything else.
fn without_decisions(text: &str) -> String {
    const HEADING: &str = "## Decisions\n\n";
    let at = text.find(HEADING).expect("the brief has the block");
    let rest = &text[at + HEADING.len()..];
    let end = rest.find("\n## ").map_or(rest.len(), |end| end + 1);
    format!("{}{}", &text[..at], &rest[end..])
}

#[test]
fn a_note_taken_back_corrected_or_put_out_of_reach_after_the_brief_was_saved_is_not_what_the_new_agent_reads_and_the_rule_stays() {
    for mode in HandoffMode::ALL {
        let keeper = a_day_of_notes();
        let folder = crate::testkit::scratch::fresh("new-tab-waiting-notes");
        let (mut waiting, file, written) = saved(&keeper, mode, &ask_for("work"), &folder, 1_800_000_000);
        assert!(waiting.carries(), "{mode:?}: the brief carries what can be taken back");
        for words in ["- Never touch the installer.", "- Prefer small commits.", "- Use tabs in the Makefile.", "- Docs go in docs/."] {
            assert!(written.contains(words), "{mode:?}: {words}\n{written}");
        }
        assert_eq!(waiting.mend(&keeper), 0, "{mode:?}: nothing was taken back, so nothing is written");
        assert_eq!(read(&file), written);

        // A note is taken back: it is gone from the file, and only its line.
        keeper.change(|all| all.retain(|one| one.id != "note-commits"));
        assert_eq!(waiting.mend(&keeper), 1, "{mode:?}");
        let now = read(&file);
        assert_eq!(lines_gone(&written, &now), ["- Prefer small commits."], "{mode:?}: only the note that was taken back is gone\n{now}");
        assert!(lines_gone(&now, &written).is_empty(), "{mode:?}: and nothing is new in it\n{now}");

        // A note is corrected: the agent reads the correction, and the words that were are in no line.
        keeper.change(|all| {
            if let Some(one) = all.iter_mut().find(|one| one.id == "note-tabs") {
                one.text = "Use tabs in every Makefile.".into();
                one.revision += 1;
            }
        });
        assert_eq!(waiting.mend(&keeper), 1, "{mode:?}");
        let now = read(&file);
        assert!(now.contains("- Use tabs in every Makefile.\n") && !now.contains("- Use tabs in the Makefile."), "{mode:?}: {now}");

        // A note that is for another Project now is not for this work: it is out of the file as well.
        keeper.change(|all| {
            if let Some(one) = all.iter_mut().find(|one| one.id == "note-docs") {
                one.reach.project = Some(project("/w/elsewhere"));
                one.revision += 1;
            }
        });
        assert_eq!(waiting.mend(&keeper), 1, "{mode:?}");
        let now = read(&file);
        assert!(!now.contains("Docs go in docs/") && now.contains("- Use tabs in every Makefile.") && now.contains("- Never touch the installer."), "{mode:?}: {now}");

        // What was written down after the brief was made was not in it, and is not put in.
        keeper.change(|all| all.push(record("note-late", Kind::Memory, "Answer in Russian.")));
        assert_eq!(waiting.mend(&keeper), 0, "{mode:?}");
        assert!(!read(&file).contains("Russian"), "{mode:?}");

        // The rule is the last to go, and only by being taken back; the brief says what it says where nobody wrote anything down.
        keeper.change(|all| all.retain(|one| one.kind == Kind::Memory));
        assert_eq!(waiting.mend(&keeper), 1, "{mode:?}");
        let now = read(&file);
        assert!(!now.contains("Never touch the installer") && now.contains("- Use tabs in every Makefile."), "{mode:?}: {now}");
        keeper.change(|all| all.clear());
        assert_eq!(waiting.mend(&keeper), 1, "{mode:?}");
        let now = read(&file);
        assert!(now.contains(&format!("## Decisions\n\n{NONE_RECORDED}")) && !now.contains("Makefile"), "{mode:?}: {now}");
        assert_eq!(without_decisions(&now), without_decisions(&written), "{mode:?}: the rest of the brief is as it was");
    }
}

#[test]
fn a_brief_that_was_cleaned_away_is_not_made_again_one_written_over_is_left_and_two_of_one_second_are_two_files_held_alone() {
    let keeper = a_day_of_notes();
    let folder = crate::testkit::scratch::fresh("new-tab-waiting-files");
    let (mut first, first_file, first_text) = saved(&keeper, HandoffMode::Full, &ask_for("work"), &folder, 1_800_000_000);
    let (mut second, second_file, second_text) = saved(&keeper, HandoffMode::Full, &ask_for("work"), &folder, 1_800_000_000);
    assert_ne!(first_file, second_file, "two briefs for one agent in one second are two files");
    assert_eq!((read(&first_file), read(&second_file)), (first_text, second_text.clone()));

    // A note is taken back: each hold makes its own file again, and the other file is not its to touch.
    keeper.change(|all| all.retain(|one| one.id != "note-commits"));
    assert_eq!(first.mend(&keeper), 1);
    assert!(!read(&first_file).contains("small commits"));
    assert_eq!(read(&second_file), second_text, "the other file waits for its own hold");
    assert_eq!(second.mend(&keeper), 1);
    assert!(!read(&second_file).contains("small commits"));

    // Something else wrote over one of them: it is not written over again, and the other is made again as before.
    let theirs = "Somebody else's words, with Never touch the installer in them.\n";
    std::fs::write(&second_file, theirs).unwrap();
    keeper.change(|all| all.retain(|one| one.id != "note-tabs"));
    assert_eq!(second.mend(&keeper), 0);
    assert_eq!(read(&second_file), theirs);
    assert_eq!(first.mend(&keeper), 1);
    assert!(!read(&first_file).contains("Makefile") && read(&first_file).contains("- Never touch the installer."));

    // Newer briefs push the oldest out of the folder (`save` keeps the newest `MOST_KEPT`): a file that is gone is not made again by a note that was taken back after it.
    for n in 1..=MOST_KEPT as u64 {
        save(&folder, "Claude Code", "Codex", "# a later brief\n", 1_800_000_000 + n * 60).expect("a later brief is kept");
    }
    assert!(!first_file.exists(), "the oldest brief was cleaned away");
    keeper.change(|all| all.retain(|one| one.id != "note-docs"));
    assert_eq!(first.mend(&keeper), 0, "there is no file to make again");
    assert!(!first_file.exists(), "and none is made");
}

#[test]
fn a_brief_is_held_against_the_account_that_its_agent_starts_with_and_a_note_that_was_not_in_it_is_not_put_in_whatever_comes_first() {
    let home_mirror = {
        let mut one = record("note-mirror", Kind::Memory, "Use the home mirror.");
        one.reach.account = Some("home".into());
        one
    };
    let keeper = a_day_of_notes();
    keeper.change(|all| all.push(home_mirror));
    let folder = crate::testkit::scratch::fresh("new-tab-waiting-accounts");
    let (mut at_work, work_file, work_text) = saved(&keeper, HandoffMode::Full, &ask_for("work"), &folder, 1_800_000_000);
    let (mut at_home, home_file, home_text) = saved(&keeper, HandoffMode::Full, &ask_for("home"), &folder, 1_800_000_060);
    assert!(!work_text.contains("home mirror") && home_text.contains("- Use the home mirror."), "the account decides which note is told");

    // The note is for the work account now: the brief of the agent at work was never told it, and is not told it by a change that was made after.
    keeper.change(|all| {
        if let Some(one) = all.iter_mut().find(|one| one.id == "note-mirror") {
            one.reach.account = Some("work".into());
            one.revision += 1;
        }
    });
    assert_eq!(at_work.mend(&keeper), 0);
    assert_eq!(read(&work_file), work_text);
    // And the one that was told it is not for that agent any more: the late look at it takes it out.
    assert_eq!(at_home.mend(&keeper), 1);
    let now = read(&home_file);
    assert!(!now.contains("home mirror") && now.contains("- Never touch the installer."), "{now}");
}
