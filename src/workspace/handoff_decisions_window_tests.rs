//! What the assistant of a Project decided, on the card of a switch and in the words that the switch sends, as the window's own keeper tells it (`assistant_memory::keeper`, `handoff::recall`): the file that
//! the card of the assistant keeps, read again at every look and at every go, so that what was taken back a moment ago is not sent and what was approved is not what is sent when it changed; the account that the
//! next agent starts with, which is part of what the card is a card of and which of the Project's decisions go is no business of it. The assistants, their decisions and the accounts are files of the test's
//! own, and no agent is started. (`handoff_records_window_tests.rs` is the same card with keepers that a test holds.)

use super::assistant_notes::View;
use super::assistants_tests::with;
use super::handoff_preview_window_tests::{after_two_asks, chat_of, continued_with, look_at, press_go, shown, stands, written_with};
use super::limit_continue_window_tests::{Scene, no_accounts, thread_now};
use crate::assistant_memory::id::DecisionId;
use crate::assistant_memory::keeper::Decided;
use crate::assistant_memory::record::Reach;
use crate::assistant_memory::scope::Anchor;
use crate::assistant_memory::store::Memory;
use crate::assistants::id::{AssistantId, ProjectId};
use crate::assistants::record::Draft;
use crate::assistants::store::Store;
use crate::handoff::recall::{Ask, Keeper, NONE_RECORDED, Record, Unread};
use crate::sessions::Product;
use crate::testkit::assistants::{of_project, place, seat, store_at};
use gpui_kit::TestAppContext;
use std::sync::{Arc, Mutex};

/// The assistant of the Project that the Thread works in, and the file of what was decided for it: this test's own, and what the window's keeper reads.
struct Mira {
    store: Store,
    memory: Memory,
    owner: AssistantId,
    project: ProjectId,
}

/// The window is told to answer a hand-off from the decisions of an assistant that is this Project's own, as a window is made to (`keep_decisions_for_hand_offs`). The Project is the one that the window
/// asks a hand-off about: what was found for the Thread's pane, else the folder that the Thread works in.
fn mira_of(cx: &mut TestAppContext, scene: &Scene, tag: &str) -> Mira {
    let pane = thread_now(cx, scene).0;
    let root = cx
        .update(|cx| {
            let held = &scene.ws.read(cx).panes[&pane];
            held.project.as_ref().map(|found| found.root.clone()).or_else(|| held.terminal.read(cx).cwd.clone())
        })
        .expect("the Thread works in a folder");
    let root = crate::os_fs::canonical(&root).unwrap_or(root);
    let store = store_at(&place(tag));
    let owner = store.create(Draft { talks: seat("claude"), ..of_project("Mira", &root.to_string_lossy()) }).expect("Mira is made");
    let memory = Memory::at(crate::assistant_memory::file::place_in(&crate::testkit::scratch::fresh(&format!("decided-{tag}")))).with_clock(|| 1_000);
    let (people, decisions) = (store.clone(), memory.clone());
    cx.update(|cx| {
        scene.ws.update(cx, |ws, _| {
            ws.assistants.store = people;
            ws.assistants.notes.memory = decisions;
            ws.keep_decisions_for_hand_offs();
        })
    });
    Mira { project: ProjectId::of("", &root), store, memory, owner }
}

impl Mira {
    fn anchor(&self) -> Anchor {
        Anchor::check(&self.store.read(), &self.owner, &self.project).expect("the assistant is allowed in its Project")
    }

    /// A decision that the person said yes to.
    fn keep(&self, words: &str) -> DecisionId {
        let at = self.anchor();
        self.memory.change(|book, moment| book.save(&at, words, None, moment)).expect("kept")
    }

    /// A decision that was put forward and not said yes to.
    fn propose(&self, words: &str) {
        let at = self.anchor();
        self.memory.change(|book, moment| book.put_forward(&at, words, None, moment)).expect("put forward");
    }

    fn revision(&self, id: &DecisionId) -> u64 {
        self.memory.read().get(id).map(|one| one.revision).expect("the decision is kept")
    }

    fn require(&self, id: &DecisionId) {
        let (at, seen) = (self.anchor(), self.revision(id));
        self.memory.change(|book, moment| book.require(&at, id, seen, true, moment)).expect("marked as a rule");
    }

    fn narrow(&self, id: &DecisionId, agent: &str) {
        let (at, seen) = (self.anchor(), self.revision(id));
        self.memory.change(|book, moment| book.narrow(&at, id, seen, Reach::Agent { agent: agent.to_string() }, moment)).expect("made narrower");
    }

    /// The decision is taken away, as the card of the assistant does.
    fn remove(&self, id: &DecisionId) {
        let seen = self.revision(id);
        self.memory.change(|book, _| book.remove(id, seen)).expect("removed");
    }

    /// How a row of the card of the switch names a record that carries no place it was said.
    fn row(&self, kind: &str, id: &DecisionId, carried: bool) -> String {
        format!("{kind}:{}={}/none", id.as_str(), if carried { "in" } else { "out" })
    }
}

fn records_on_the_card(cx: &mut TestAppContext, scene: &Scene) -> Vec<String> {
    let chat = chat_of(cx, scene);
    cx.update(|cx| chat.read(cx).handoff_card_records())
}

/// What the window asked of the keeper, and what the decisions said: the real keeper, listened to.
struct Heard {
    decided: Decided,
    asked: Mutex<Vec<Ask>>,
}

impl Heard {
    fn last(&self) -> Option<Ask> {
        self.asked.lock().unwrap_or_else(|held| held.into_inner()).last().cloned()
    }
}

impl Keeper for Heard {
    fn read(&self, ask: &Ask) -> Result<Vec<Record>, Unread> {
        self.asked.lock().unwrap_or_else(|held| held.into_inner()).push(ask.clone());
        self.decided.read(ask)
    }
}

#[gpui_kit::test]
fn what_the_assistant_of_the_project_decided_is_on_the_card_and_in_the_words_and_nothing_else_is(cx: &mut TestAppContext) {
    let _accounts = no_accounts("decided-apply");
    let marker = "Marker decided-apply: split the parser";
    let scene = after_two_asks(cx, "decided-apply", marker);
    let mira = mira_of(cx, &scene, "decided-apply");
    let rule = mira.keep("Never force-push DECA-RULE to main.");
    mira.require(&rule);
    let note = mira.keep("Prefer small commits DECA-NOTE.");
    mira.propose("Use tabs DECA-PROPOSAL.");
    let narrowed = mira.keep("Only the work of Claude Code DECA-NARROWED.");
    mira.narrow(&narrowed, "claude");

    look_at(cx, &scene, "Codex");
    assert_eq!(records_on_the_card(cx, &scene), [mira.row("constraint", &rule, true), mira.row("memory", &note, true)], "the rule, then the note: not a proposal and not what is for one agent's work");
    let words = shown(cx, &scene).expect("the card has the words");
    assert!(words.contains("DECA-RULE") && words.contains("DECA-NOTE"), "what was decided is in what would be sent:\n{words}");
    assert!(!words.contains("DECA-PROPOSAL") && !words.contains("DECA-NARROWED"), "what was not is not:\n{words}");

    press_go(cx, &scene);
    assert!(continued_with(&thread_now(cx, &scene).1, "Codex"), "the switch went on");
    assert_eq!(written_with(marker), vec![words], "what was written is what the card showed");
    assert!(written_with("DECA-PROPOSAL").is_empty() && written_with("DECA-NARROWED").is_empty(), "no file has what was not to go");
    assert_eq!(mira.memory.read().of(&mira.owner, &mira.project).count(), 4, "and the switch took nothing from what the assistant keeps");
}

#[gpui_kit::test]
fn a_decision_taken_back_between_the_look_and_the_press_is_not_sent_and_the_card_says_what_is_so_now(cx: &mut TestAppContext) {
    let _accounts = no_accounts("decided-back");
    let marker = "Marker decided-back: split the parser";
    let scene = after_two_asks(cx, "decided-back", marker);
    let mira = mira_of(cx, &scene, "decided-back");
    let rule = mira.keep("Never force-push DECB-RULE to main.");
    mira.require(&rule);
    let note = mira.keep("Prefer small commits DECB-NOTE.");

    look_at(cx, &scene, "Codex");
    assert!(shown(cx, &scene).is_some_and(|words| words.contains("DECB-RULE") && words.contains("DECB-NOTE")));

    // The card of the assistant takes the note back, in this window or another, after the look.
    mira.remove(&note);
    press_go(cx, &scene);
    assert!(!continued_with(&thread_now(cx, &scene).1, "Codex"), "what was approved is not what would be sent now, so nothing was switched");
    assert!(written_with(marker).is_empty(), "and nothing was written");
    assert!(stands(cx, &scene), "the card stands again, with what is so now");
    let chat = chat_of(cx, &scene);
    assert!(cx.update(|cx| chat.read(cx).handoff_card_notice()).is_some_and(|notice| notice.contains("Something changed")), "and says that something changed");
    assert_eq!(records_on_the_card(cx, &scene), [mira.row("constraint", &rule, true)], "the rule is still there, the note is not");
    let words = shown(cx, &scene).expect("the card has the words");
    assert!(words.contains("DECB-RULE") && !words.contains("DECB-NOTE"), "it says what is true now:\n{words}");

    // The rule goes as well, between the second look and the press that follows: again another payload, and a third is the one that is for what was seen.
    mira.remove(&rule);
    press_go(cx, &scene);
    assert!(written_with(marker).is_empty(), "nothing was written for a card that was not what is so");
    assert!(stands(cx, &scene));
    assert!(records_on_the_card(cx, &scene).is_empty(), "nothing is decided now");
    let words = shown(cx, &scene).expect("the card has the words");
    assert!(!words.contains("DECB-RULE") && !words.contains("DECB-NOTE"), "{words}");
    press_go(cx, &scene);
    assert_eq!(written_with(marker), vec![words], "the press that follows is for what was seen");
    assert!(written_with("DECB-RULE").is_empty() && written_with("DECB-NOTE").is_empty(), "what was taken back is in no file");
    assert!(continued_with(&thread_now(cx, &scene).1, "Codex"));
}

#[gpui_kit::test]
fn an_assistant_put_away_between_the_look_and_the_press_tells_nothing_more_and_keeps_its_decisions(cx: &mut TestAppContext) {
    let _accounts = no_accounts("decided-away");
    let marker = "Marker decided-away: split the parser";
    let scene = after_two_asks(cx, "decided-away", marker);
    let mira = mira_of(cx, &scene, "decided-away");
    let rule = mira.keep("Never force-push DECC-RULE to main.");
    mira.require(&rule);

    look_at(cx, &scene, "Codex");
    assert_eq!(records_on_the_card(cx, &scene), [mira.row("constraint", &rule, true)]);

    let seen = mira.store.read().get(&mira.owner).map(|one| one.revision).expect("Mira is kept");
    mira.store.archive(&mira.owner, seen).expect("Mira is put away");
    press_go(cx, &scene);
    assert!(!continued_with(&thread_now(cx, &scene).1, "Codex"), "the assistant is not asked any more, so what was approved is not what would be sent");
    assert!(written_with(marker).is_empty(), "and nothing was written");
    assert!(stands(cx, &scene) && records_on_the_card(cx, &scene).is_empty(), "the card stands again, and carries nothing of hers");
    assert_eq!(mira.memory.read().of(&mira.owner, &mira.project).count(), 1, "the decision waits for the assistant to be back: it was not taken away");

    press_go(cx, &scene);
    let written = written_with(marker);
    assert_eq!(written.len(), 1);
    assert!(!written[0].contains("DECC-RULE"), "the switch that went on is without it:\n{}", written[0]);
}

/// The one brief that a switch wrote for `marker`, as the agent would read it now.
fn the_brief(marker: &str) -> String {
    let mut found = written_with(marker);
    assert_eq!(found.len(), 1, "one brief was written: {found:?}");
    found.remove(0)
}

#[gpui_kit::test]
fn a_decision_taken_back_after_the_go_is_taken_out_of_the_brief_that_the_agent_has_not_read_and_nothing_is_added_to_it(cx: &mut TestAppContext) {
    let _accounts = no_accounts("decided-after");
    let marker = "Marker decided-after: split the parser";
    let scene = after_two_asks(cx, "decided-after", marker);
    let mira = mira_of(cx, &scene, "decided-after");
    let rule = mira.keep("Never force-push DECD-RULE to main.");
    mira.require(&rule);
    let note = mira.keep("Prefer small commits DECD-NOTE.");
    look_at(cx, &scene, "Codex");
    press_go(cx, &scene);
    assert!(continued_with(&thread_now(cx, &scene).1, "Codex"), "the switch went on");
    let made = the_brief(marker);
    assert!(made.contains("DECD-RULE") && made.contains("DECD-NOTE"), "the brief carries what was decided at the go:\n{made}");

    // The person opens the card of the assistant and takes the note back, before the agent has read the brief. Another decision was kept after the go.
    mira.keep("Run the linter DECD-LATE.");
    with(cx, scene.handle, &scene.ws, |ws, window, cx| ws.open_assistant_notes(mira.owner.clone(), View::Decisions, window, cx));
    let seen = mira.revision(&note);
    with(cx, scene.handle, &scene.ws, |ws, _, cx| ws.notes_remove(note.clone(), seen, cx));
    let now = the_brief(marker);
    assert!(now.contains("DECD-RULE") && !now.contains("DECD-NOTE"), "the rule stays and the note that was taken back is not read:\n{now}");
    assert!(!now.contains("DECD-LATE"), "what was kept after the go is not added to what was shown at it:\n{now}");
    let gone: Vec<&str> = made.lines().filter(|line| !now.lines().any(|other| other == *line)).collect();
    assert!(gone.iter().any(|line| line.contains("DECD-NOTE")) && gone.len() <= 2, "only the decision and the line over it are gone: {gone:?}");
    assert!(now.lines().all(|line| made.lines().any(|other| other == line)), "and nothing is new in it:\n{now}");

    // The rule is taken back as well: the brief says what it says where nobody wrote anything down.
    let seen = mira.revision(&rule);
    with(cx, scene.handle, &scene.ws, |ws, _, cx| ws.notes_remove(rule.clone(), seen, cx));
    let none = the_brief(marker);
    assert!(none.contains(&format!("## Decisions\n\n{NONE_RECORDED}")) && !none.contains("DECD-RULE"), "{none}");
    assert_eq!(mira.memory.read().of(&mira.owner, &mira.project).count(), 1, "and the decision that was kept after the go is still kept");
}

#[gpui_kit::test]
fn an_assistant_put_away_after_the_go_takes_its_decisions_out_of_the_brief_and_brought_back_puts_them_in_again(cx: &mut TestAppContext) {
    let _accounts = no_accounts("decided-gone");
    let marker = "Marker decided-gone: split the parser";
    let scene = after_two_asks(cx, "decided-gone", marker);
    let mira = mira_of(cx, &scene, "decided-gone");
    let rule = mira.keep("Never force-push DECE-RULE to main.");
    mira.require(&rule);
    look_at(cx, &scene, "Codex");
    press_go(cx, &scene);
    assert!(the_brief(marker).contains("DECE-RULE"), "the brief carries the rule at the go");

    let seen = mira.store.read().get(&mira.owner).map(|one| one.revision).expect("Mira is kept");
    with(cx, scene.handle, &scene.ws, |ws, _, cx| ws.archive_assistant(&mira.owner, seen, cx));
    let away = the_brief(marker);
    assert!(away.contains(&format!("## Decisions\n\n{NONE_RECORDED}")) && !away.contains("DECE-RULE"), "an assistant that is put away tells nothing more:\n{away}");
    assert_eq!(mira.memory.read().of(&mira.owner, &mira.project).count(), 1, "and keeps what it decided");

    let seen = mira.store.read().get(&mira.owner).map(|one| one.revision).expect("Mira is kept");
    with(cx, scene.handle, &scene.ws, |ws, _, cx| ws.restore_assistant(&mira.owner, seen, cx));
    assert!(the_brief(marker).contains("DECE-RULE"), "brought back, it tells what the hand-off was shown to carry, as the keeper has it now");
}

#[gpui_kit::test]
fn the_account_that_the_next_agent_starts_with_is_asked_and_changes_the_card_and_not_what_the_project_decided(cx: &mut TestAppContext) {
    let store = crate::testkit::scratch::fresh("decided-account");
    let _accounts = crate::testkit::accounts::accounts_dir_for_test(&store);
    let now = crate::limits::now();
    crate::accounts::add_in(&store, Product::Codex, "work", now).unwrap();
    crate::accounts::add_in(&store, Product::Codex, "home", now).unwrap();
    crate::accounts::use_profile_in(&store, Product::Codex, "work", now).unwrap();
    let marker = "Marker decided-account: split the parser";
    let scene = after_two_asks(cx, "decided-account", marker);
    let mira = mira_of(cx, &scene, "decided-account");
    let note = mira.keep("Prefer small commits DECD-NOTE.");
    let heard = Arc::new(Heard { decided: Decided::new(mira.memory.clone(), mira.store.clone()), asked: Mutex::new(Vec::new()) });
    let listening = heard.clone();
    cx.update(|cx| scene.ws.update(cx, |ws, _| ws.assistants.keeper = listening));

    // What the Project decided is the person's own, and it is told whatever account the next agent starts with.
    let said = |account: &str| heard.decided.read(&Ask { project: Some(mira.project.clone()), account: account.to_string() });
    assert_eq!(said("work"), said("home"), "another account is not another Project");
    assert_eq!(said("work"), said(""), "nor is the agent's own account");
    assert_eq!(said("work").expect("read").len(), 1);

    look_at(cx, &scene, "Codex");
    let ask = heard.last().expect("the window asked what was decided");
    assert_eq!((ask.project.as_ref(), ask.account.as_str()), (Some(&mira.project), "work"), "for the Project of the Thread and the account that Codex would start with");
    assert_eq!(records_on_the_card(cx, &scene), [mira.row("memory", &note, true)]);

    // The account in use is another one when the person presses Switch: the card is another card, and nothing goes with the old one.
    crate::accounts::use_profile_in(&store, Product::Codex, "home", now).unwrap();
    press_go(cx, &scene);
    assert!(!continued_with(&thread_now(cx, &scene).1, "Codex"), "what was approved was for another account, so nothing was switched");
    assert!(written_with(marker).is_empty(), "and nothing was written");
    assert!(stands(cx, &scene), "the card stands again");
    assert_eq!(heard.last().map(|ask| ask.account), Some("home".to_string()), "now asked for the account that is in use");
    assert_eq!(records_on_the_card(cx, &scene), [mira.row("memory", &note, true)], "and the Project's decisions are the same ones");
    let words = shown(cx, &scene).expect("the card has the words");

    press_go(cx, &scene);
    assert_eq!(written_with(marker), vec![words], "the press that follows is for what was seen");
    assert!(continued_with(&thread_now(cx, &scene).1, "Codex"));
}
