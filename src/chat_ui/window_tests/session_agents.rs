//! The card of a message that the agent may not have (`unsent.rs`, `send_policy`, `sends_kept`) for each of the three agents that a Windows laptop runs (Codex, Claude Code and omp), after a window that
//! ended, a pane that has another agent in it, an account that was switched, a folder that is spelled another way, a computer that is another, a file that is gone and an agent that still prints.
//!
//! Every window is told by hand what the agent says; no agent runs, and the only files that are made or read are those that a test made in its own scratch folder. The folders that a Windows laptop has
//! (a drive letter, another case, a name with spaces and Cyrillic letters) are the text of the Thread's hello and no place that is made or read; no other drive is named, since a letter that is not the
//! laptop's own may be a drive with no disk in it or a share that is off (that another drive is another place is held without a disk by `send_policy_tests`). Nothing is said to the agent by a window
//! that only came up (`said_so` stays empty): every road out of a card is a press, made here by calling what the press calls.

use super::send_recovery::{followed, line_says, quiet_notes, said_count, send_with};
use super::*;
use crate::chat;
use crate::send_policy::Standing;
use crate::sends_kept::{self, Kept};
use crate::session::Outcome;
use crate::vendors::session_actions::{Route, Said};

/// The three agents that a Windows machine runs here: how a Thread calls itself, and the key of the card that it is.
const AGENTS: [(&str, &str); 3] = [("Codex", "codex"), ("Claude Code", "claude"), ("omp", "omp")];

/// A folder with what a name may have in it: a space, letters of another script and a number sign. A Windows laptop spells it with a drive letter and backslashes. Any other system has the same names in a place of
/// its own, one that is absolute and has nothing in it (a folder that is not absolute is looked up from the folder that the test runs in, and a Windows spelling is no more than a name there). What these tests are
/// about is the text of the folder as it was said, which no system reads another way, so they are asked on both.
#[cfg(windows)]
const FOLDER: &str = r"C:\Users\Анна Петрова\проект №1";
#[cfg(not(windows))]
const FOLDER: &str = "/no-such-place/Анна Петрова/проект №1";

/// The folder with the other separator between its names: `/` for `\` on Windows; elsewhere `\` for the `/` after the first, so that the folder is still absolute.
fn with_the_other_separator(folder: &str) -> String {
    if cfg!(windows) { folder.replace('\\', "/") } else { format!("/{}", folder[1..].replace('/', "\\")) }
}

/// Where a Thread is: which agent, in which folder and conversation, and under which account where the agent tells one.
#[derive(Clone, Copy)]
struct At<'a> {
    who: &'a str,
    key: &'a str,
    folder: &'a str,
    session: &'a str,
    account: Option<&'a str>,
}

impl<'a> At<'a> {
    fn of(agent: (&'a str, &'a str), session: &'a str) -> At<'a> {
        At { who: agent.0, key: agent.1, folder: FOLDER, session, account: None }
    }

    /// What the program of the pane tells once it is up: that it is there, and what it says of itself.
    fn told(&self) -> Vec<Event> {
        let hello = Event::Hello { who: self.who.into(), cwd: self.folder.into(), ready: true, session: Some(self.session.into()) };
        let route = if self.key == "omp" { Route::OmpRpc } else { Route::Acp };
        let mut said = Said::starting(1, self.key, route);
        if let Some(account) = self.account {
            said.on_account(Some(Path::new(&format!("accounts/{account}"))), true);
        }
        vec![hello, Event::Declared { said }]
    }
}

/// The window comes up over the keys of the window before it, is told by hand what `at` is and what the rows are, and reads what the window before it left.
fn window(cx: &mut TestAppContext, at: At, rows: Vec<Event>) -> (WindowGuard, AnyWindowHandle, Entity<Terminal>, Entity<ChatView>) {
    forget_told();
    let mut said = at.told();
    said.extend(rows);
    let (guard, handle, terminal, view) = chat_window(cx, true, said);
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.sync(cx))).unwrap();
    (guard, handle, terminal, view)
}

/// A window in which the person says `words` (with `files`) and which then ends: what the line said of it is `outcome`, none where the window ended before the line was heard from.
fn said_and_lost(cx: &mut TestAppContext, at: At, words: &str, files: &[&PathBuf], outcome: Option<Outcome>) -> Vec<String> {
    let (_guard, handle, terminal, view) = window(cx, at, Vec::new());
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| send_with(view, words, files, window, cx));
        if let Some(outcome) = outcome {
            let attempt = *followed(&terminal, cx).last().expect("the message is followed");
            line_says(&terminal, attempt, outcome, cx);
            view.update(cx, |view, cx| view.sync(cx));
        }
        view.read(cx).draft_keys_all(cx)
    })
    .unwrap()
}

/// The records that the next window finds for this Thread, oldest first.
fn on_disk(view: &Entity<ChatView>, state: &Path, cx: &App) -> Vec<Kept> {
    records_at(state, &view.read(cx).draft_keys_all(cx))
}

/// The name of a session can be the same in another agent or folder. Check
/// the original files with the keys the sending Thread actually used.
fn records_at(state: &Path, keys: &[String]) -> Vec<Kept> {
    let mut all: Vec<Kept> = Vec::new();
    for key in keys {
        for record in sends_kept::read_in(state, std::slice::from_ref(key)) {
            if !all.iter().any(|seen| seen.id == record.id) {
                all.push(record);
            }
        }
    }
    all.sort_by_key(|record| record.at);
    all
}

/// What the card would offer in this window, oldest first: its words, where it stands and its id.
fn offered(terminal: &Entity<Terminal>, view: &Entity<ChatView>, cx: &App) -> Vec<(String, Standing, String)> {
    let now = view.read(cx).who_now(cx);
    terminal.read(cx).sends_for_test().offered(&now).into_iter().map(|sent| (sent.words.clone(), sent.trace.standing, sent.trace.id.clone())).collect()
}

/// What the window said to the agent as messages of the person's: the words and the files of each, in order.
fn said_messages() -> Vec<(String, Vec<String>)> {
    said_so()
        .into_iter()
        .filter_map(|input| match input {
            chat::Input::Say { text, files } => Some((text, files)),
            _ => None,
        })
        .collect()
}

/// What each record is, as the file keeps it: the words and how many times they went again.
fn words_of(records: &[Kept]) -> Vec<(&str, u8)> {
    records.iter().map(|record| (record.words.as_str(), record.again)).collect()
}

#[gpui_kit::test]
fn the_card_over_a_lost_message_is_the_same_for_each_agent_and_each_press_says_it_once_or_not_at_all(cx: &mut TestAppContext) {
    for agent in AGENTS {
        let key = agent.1;
        let drafts = crate::testkit::scrollsave::use_test_draft_dir(&format!("agents-card-{key}"));
        let shot = a_file(&format!("agents-card-{key}-снимок экрана.png"));
        let at = At::of(agent, "s1");
        said_and_lost(cx, at, "did you get the first", &[&shot], Some(Outcome::Unsure));
        said_and_lost(cx, at, "never left", &[], Some(Outcome::NotSent));
        said_and_lost(cx, at, "maybe arrived", &[], Some(Outcome::Unsure));
        let (_guard, handle, terminal, view) = window(cx, at, Vec::new());
        cx.update_window(handle, |_, window, cx| {
            let kept = on_disk(&view, drafts.path(), cx);
            assert!(
                kept.len() == 3 && kept.iter().all(|record| record.who.agent == key && record.who.project == FOLDER && record.who.session.as_deref() == Some("s1")),
                "{key}: the file has the three, each for the agent, the folder and the conversation that it was said in: {kept:?}"
            );
            let cards = offered(&terminal, &view, cx);
            let standings: Vec<(&str, Standing)> = cards.iter().map(|(words, standing, _)| (words.as_str(), *standing)).collect();
            assert_eq!(
                standings,
                [("did you get the first", Standing::Unknown), ("never left", Standing::NotSent), ("maybe arrived", Standing::Unknown)],
                "{key}: oldest first, and each where the line left it"
            );
            assert!(said_so().is_empty(), "{key}: a window that came up says nothing to the agent");
            let (first, second, third) = (cards[0].2.clone(), cards[1].2.clone(), cards[2].2.clone());
            // `Put in field`: the words and the file as they were, and nothing is sent.
            view.update(cx, |view, cx| view.unsent_put_back(&first, window, cx));
            assert_eq!(view.update(cx, |view, cx| view.draft(cx)), "did you get the first", "{key}");
            assert_eq!(view.update(cx, |view, _| view.attached()), [shot.to_str().unwrap().to_string()], "{key}: the file comes with the words");
            assert_eq!(said_count(), 0, "{key}: nothing was sent by it");
            // `Send again` on the one that never left: the same words, once, and a second press of the same card finds nothing.
            view.update(cx, |view, cx| view.unsent_say_again(&second, window, cx));
            assert_eq!(said_messages(), [("never left".to_string(), Vec::new())], "{key}: the words of that card and no other, once");
            view.update(cx, |view, cx| view.unsent_say_again(&second, window, cx));
            assert_eq!(said_count(), 1, "{key}: a second press says nothing");
            assert_eq!(view.update(cx, |view, cx| view.draft(cx)), "did you get the first", "{key}: and the field is as it was");
            // `Dismiss`: the message is let go of, and nothing is said for it.
            view.update(cx, |view, cx| view.unsent_dismiss(&third, cx));
            assert_eq!(said_count(), 1, "{key}");
            let left = on_disk(&view, drafts.path(), cx);
            assert_eq!(words_of(&left), [("never left", 1)], "{key}: what is left is the new attempt, which says how many times the words went");
        })
        .unwrap();
    }
}

#[gpui_kit::test]
fn the_words_of_the_line_in_another_order_or_twice_change_no_card_and_repeated_words_are_two_messages(cx: &mut TestAppContext) {
    for agent in AGENTS {
        let key = agent.1;
        let drafts = crate::testkit::scrollsave::use_test_draft_dir(&format!("agents-order-{key}"));
        let at = At::of(agent, "s1");
        {
            let (_guard, handle, terminal, view) = window(cx, at, Vec::new());
            cx.update_window(handle, |_, window, cx| {
                for words in ["same words", "second words", "same words"] {
                    view.update(cx, |view, cx| send_with(view, words, &[], window, cx));
                }
                assert_eq!(said_count(), 3, "{key}: each of the three was said once");
                let tries = followed(&terminal, cx);
                assert_eq!(tries.len(), 3, "{key}: and each is followed by the pane");
                // The line speaks in another order than the messages went in, says another thing of one that it has spoken of, and says something late of one that it has let go of.
                line_says(&terminal, tries[2], Outcome::Unsure, cx);
                line_says(&terminal, tries[0], Outcome::NotSent, cx);
                line_says(&terminal, tries[2], Outcome::NotSent, cx);
                line_says(&terminal, tries[0], Outcome::Unsure, cx);
                line_says(&terminal, tries[1], Outcome::Heard, cx);
                line_says(&terminal, tries[1], Outcome::Unsure, cx);
                view.update(cx, |view, cx| view.sync(cx));
                let told = quiet_notes(&terminal, cx);
                assert_eq!(told.len(), 2, "{key}: what went wrong is told once for each message, and what the server read is told of by nobody: {told:?}");
                assert!(told[0].starts_with("May not have arrived") && told[1].starts_with("Not sent"), "{key}: in the order that the line said them: {told:?}");
                assert_eq!(said_count(), 3, "{key}: and nothing that the line said was a word to the agent");
            })
            .unwrap();
        }
        let (_guard, handle, terminal, view) = window(cx, at, Vec::new());
        cx.update_window(handle, |_, window, cx| {
            let cards = offered(&terminal, &view, cx);
            let standings: Vec<(&str, Standing)> = cards.iter().map(|(words, standing, _)| (words.as_str(), *standing)).collect();
            assert_eq!(
                standings,
                [("same words", Standing::NotSent), ("second words", Standing::Unknown), ("same words", Standing::Unknown)],
                "{key}: oldest first by the order of sending, each as the line first said it, and the one that the server read may not have been taken up"
            );
            assert_ne!(cards[0].2, cards[2].2, "{key}: the same words are two messages, each with an id of its own");
            assert!(said_so().is_empty(), "{key}: a window that came up says nothing to the agent");
            // Neither a later uncertain row nor a later definite failure can overtake the head.
            view.update(cx, |view, cx| view.unsent_say_again(&cards[2].2, window, cx));
            assert!(said_messages().is_empty());
            view.update(cx, |view, cx| view.unsent_say_again(&cards[0].2, window, cx));
            assert_eq!(said_messages(), [("same words".to_string(), Vec::new())]);
            assert_eq!(offered(&terminal, &view, cx).iter().map(|card| &card.2).collect::<Vec<_>>(), [&cards[1].2, &cards[2].2]);
            assert_eq!(on_disk(&view, drafts.path(), cx).len(), 3);
        })
        .unwrap();
    }
}

#[gpui_kit::test]
fn a_card_is_the_card_of_the_agent_it_was_said_to_and_a_pane_with_another_agent_in_the_same_folder_and_conversation_never_offers_or_sends_it(cx: &mut TestAppContext) {
    for from in AGENTS {
        for to in AGENTS.into_iter().filter(|to| to.1 != from.1) {
            let name = format!("{} -> {}", from.1, to.1);
            let drafts = crate::testkit::scrollsave::use_test_draft_dir(&format!("agents-switch-{}-{}", from.1, to.1));
            let original = said_and_lost(cx, At::of(from, "s1"), "for the first agent", &[], Some(Outcome::Unsure));
            {
                // The pane has another agent in it, in the same folder and under the same name of a conversation: the owner keys differ, and the card is not offered.
                let (_guard, handle, terminal, view) = window(cx, At::of(to, "s1"), Vec::new());
                cx.update_window(handle, |_, window, cx| {
                    assert!(offered(&terminal, &view, cx).is_empty(), "{name}: the card is the first agent's");
                    assert!(view.update(cx, |view, cx| view.unsent_strip(false, cx)).is_none(), "{name}: and none is drawn");
                    assert!(on_disk(&view, drafts.path(), cx).is_empty(), "{name}: nothing copied to the second agent");
                    let kept = records_at(drafts.path(), &original);
                    assert_eq!(words_of(&kept), [("for the first agent", 0)], "{name}: the file keeps it");
                    let id = kept[0].id.clone();
                    view.update(cx, |view, cx| view.unsent_say_again(&id, window, cx));
                    view.update(cx, |view, cx| view.unsent_put_back(&id, window, cx));
                    assert_eq!(said_count(), 0, "{name}: a press that is made for it says nothing to the other agent");
                    assert_eq!(view.update(cx, |view, cx| view.draft(cx)), "", "{name}: and puts nothing in the field of its Thread");
                    assert!(on_disk(&view, drafts.path(), cx).is_empty(), "{name}: a stale press made no copy");
                    assert_eq!(words_of(&records_at(drafts.path(), &original)), [("for the first agent", 0)], "{name}: and the record is where it was");
                })
                .unwrap();
            }
            // The first agent is in the pane again: the card is there, with the same id and the same words.
            let (_guard, handle, terminal, view) = window(cx, At::of(from, "s1"), Vec::new());
            cx.update_window(handle, |_, _, cx| {
                let cards = offered(&terminal, &view, cx);
                assert_eq!(cards.iter().map(|(words, _, _)| words.as_str()).collect::<Vec<_>>(), ["for the first agent"], "{name}: it waits for its own agent");
            })
            .unwrap();
        }
    }
}

#[gpui_kit::test]
fn a_message_said_under_one_account_is_never_offered_or_said_under_another_and_waits_for_its_own(cx: &mut TestAppContext) {
    for agent in AGENTS {
        let key = agent.1;
        let drafts = crate::testkit::scrollsave::use_test_draft_dir(&format!("agents-account-{key}"));
        let alpha = At { account: Some("alpha"), ..At::of(agent, "s1") };
        let work = At { account: Some("work"), ..At::of(agent, "s2") };
        said_and_lost(cx, alpha, "the old draft", &[], Some(Outcome::NotSent));
        {
            // The account was switched: the agent began again in a session of its own and the pane was told so.
            let (_guard, handle, terminal, view) = window(cx, work, Vec::new());
            cx.update_window(handle, |_, window, cx| {
                assert!(offered(&terminal, &view, cx).is_empty(), "{key}: what was said under `alpha` is not offered under `work`");
                assert!(view.update(cx, |view, cx| view.unsent_strip(false, cx)).is_none(), "{key}");
                let old = sends_kept::read_in(drafts.path(), &["chat-session::s1".to_string()]);
                assert_eq!(words_of(&old), [("the old draft", 0)], "{key}: it is in the file of its own conversation");
                let id = old[0].id.clone();
                view.update(cx, |view, cx| view.unsent_say_again(&id, window, cx));
                view.update(cx, |view, cx| view.unsent_put_back(&id, window, cx));
                assert_eq!(said_count(), 0, "{key}: a late press says nothing under the other account");
                assert_eq!(view.update(cx, |view, cx| view.draft(cx)), "", "{key}: and brings nothing into the field");
                // What is said under this account is its own.
                view.update(cx, |view, cx| send_with(view, "the new words", &[], window, cx));
                assert_eq!(said_messages(), [("the new words".to_string(), Vec::new())], "{key}");
                let attempt = *followed(&terminal, cx).last().expect("the message is followed");
                line_says(&terminal, attempt, Outcome::Unsure, cx);
                view.update(cx, |view, cx| view.sync(cx));
            })
            .unwrap();
        }
        {
            // The same name of a conversation under the other account: the name is no more than a name, and the account tells the Thread apart.
            let (_guard, handle, terminal, view) = window(cx, At { account: Some("work"), ..At::of(agent, "s1") }, Vec::new());
            cx.update_window(handle, |_, window, cx| {
                assert!(offered(&terminal, &view, cx).is_empty(), "{key}: the same conversation under another account is another Thread, and the card waits");
                let old = sends_kept::read_in(drafts.path(), &["chat-session::s1".to_string()]);
                assert_eq!(words_of(&old), [("the old draft", 0)], "{key}");
                let id = old[0].id.clone();
                view.update(cx, |view, cx| view.unsent_say_again(&id, window, cx));
                view.update(cx, |view, cx| view.unsent_put_back(&id, window, cx));
                assert_eq!(said_count(), 0, "{key}: a press made for it says nothing under the other account");
                assert_eq!(view.update(cx, |view, cx| view.draft(cx)), "", "{key}: and brings nothing into the field");
            })
            .unwrap();
        }
        let old = sends_kept::read_in(drafts.path(), &["chat-session::s1".to_string()]);
        assert_eq!(old.iter().map(|record| (record.words.as_str(), record.who.account.as_str())).collect::<Vec<_>>(), [("the old draft", "alpha")], "{key}: the old record stayed as it was");
        // The person goes back to the first session, under the first account: the card is there, and the words go again only there.
        let (_guard, handle, terminal, view) = window(cx, alpha, Vec::new());
        cx.update_window(handle, |_, window, cx| {
            let cards = offered(&terminal, &view, cx);
            assert_eq!(cards.iter().map(|(words, _, _)| words.as_str()).collect::<Vec<_>>(), ["the old draft"], "{key}: the card of the first account is there, and only that one");
            forget_told();
            view.update(cx, |view, cx| view.unsent_say_again(&cards[0].2, window, cx));
            assert_eq!(said_messages(), [("the old draft".to_string(), Vec::new())], "{key}: said again once, where it was said");
        })
        .unwrap();
    }
}

#[gpui_kit::test]
fn a_folder_that_is_spelled_another_way_is_another_target_and_nothing_is_offered_sent_or_lost_for_it(cx: &mut TestAppContext) {
    let mut spellings = vec![
        ("another case", FOLDER.to_lowercase()),
        ("the other separator", with_the_other_separator(FOLDER)),
        ("a separator at the end", format!("{FOLDER}{}", std::path::MAIN_SEPARATOR)),
        ("another folder in the same parent", FOLDER.replace("проект №1", "проект №2")),
        ("the same name under another user", FOLDER.replace("Анна Петрова", "Anna")),
        ("a folder that is not a place", String::new()),
    ];
    if cfg!(windows) {
        // The spelling that Windows gives a path past its usual length: only a Windows reads it as the same place as the folder, and no program here treats it so.
        spellings.push(("the verbatim spelling", format!(r"\\?\{FOLDER}")));
    }
    for agent in AGENTS {
        let key = agent.1;
        let drafts = crate::testkit::scrollsave::use_test_draft_dir(&format!("agents-spelling-{key}"));
        let at = At::of(agent, "s1");
        let original = said_and_lost(cx, at, "said in the folder as spelled", &[], Some(Outcome::Unsure));
        for (name, folder) in &spellings {
            let (_guard, handle, terminal, view) = window(cx, At { folder, ..at }, Vec::new());
            cx.update_window(handle, |_, window, cx| {
                assert!(offered(&terminal, &view, cx).is_empty(), "{key}, {name} ({folder}): another spelling is another target, and the card waits for the one it was said in");
                assert!(view.update(cx, |view, cx| view.unsent_strip(false, cx)).is_none(), "{key}, {name}");
                assert!(on_disk(&view, drafts.path(), cx).is_empty(), "{key}, {name}: nothing copied to the other folder");
                let kept = records_at(drafts.path(), &original);
                assert_eq!(words_of(&kept), [("said in the folder as spelled", 0)], "{key}, {name}: the record is kept");
                assert_eq!(kept[0].who.project, FOLDER, "{key}, {name}: for the folder as it was spelled when it was said");
                let id = kept[0].id.clone();
                view.update(cx, |view, cx| view.unsent_say_again(&id, window, cx));
                view.update(cx, |view, cx| view.unsent_put_back(&id, window, cx));
                assert_eq!(said_count(), 0, "{key}, {name}: a press that is made for it says nothing");
                assert_eq!(view.update(cx, |view, cx| view.draft(cx)), "", "{key}, {name}: and puts nothing in the field");
            })
            .unwrap();
        }
        let (_guard, handle, terminal, view) = window(cx, at, Vec::new());
        cx.update_window(handle, |_, _, cx| {
            assert_eq!(offered(&terminal, &view, cx).len(), 1, "{key}: the folder as it was spelled is offered the card after all of them");
        })
        .unwrap();
    }
}

#[gpui_kit::test]
fn remote_drafts_wait_for_the_account_and_keep_words_typed_before_its_name_arrives(cx: &mut TestAppContext) {
    let drafts = crate::testkit::scrollsave::use_test_draft_dir("remote-draft-account");
    let alpha = At { account: Some("alpha"), ..At::of(("omp", "omp"), "shared") };
    let work = At { account: Some("work"), ..alpha };
    let mut keys = Vec::new();
    {
        let (_guard, handle, _terminal, view) = chat_window(cx, true, alpha.told());
        cx.update_window(handle, |_, window, cx| {
            view.update(cx, |view, cx| {
                view.set_machine(Some("studio".to_owned()), cx);
                view.typed_apart("alpha only", window, cx);
                view.draft_save_now(cx);
                keys = view.current_draft_keys(cx);
            });
        }).unwrap();
    }
    let old = || crate::scrollsave::read_chat_draft_in(drafts.path(), &keys).unwrap().text;
    assert_eq!(old(), "alpha only");
    for (at, early) in [(work, ""), (alpha, "typed before the reply")] {
        let mut events = at.told();
        let declaration = events.pop().unwrap();
        // A replay of the preceding connection still has its declaration.
        // The next startup must not take its name before the new one arrives.
        if early.is_empty() {
            let mut last = alpha.told();
            last.push(Event::Reset);
            last.push(Event::Hello { who: at.who.into(), cwd: at.folder.into(), ready: false, session: Some(at.session.into()) });
            events = last;
        }
        let (_guard, handle, terminal, view) = chat_window(cx, true, events);
        cx.update_window(handle, |_, window, cx| {
            view.update(cx, |view, cx| {
                view.set_machine(Some("studio".to_owned()), cx);
                view.draft_restore(window, cx);
                assert!(view.current_draft_keys(cx).is_empty());
                assert!(view.draft(cx).is_empty());
                if !early.is_empty() {
                    view.typed_apart(early, window, cx);
                    view.draft_save_now(cx);
                }
            });
            assert_eq!(old(), "alpha only");
            terminal.update(cx, |terminal, cx| terminal.hears(&[declaration], cx));
            view.update(cx, |view, cx| {
                view.draft_restore(window, cx);
                let current = view.current_draft_keys(cx);
                assert!(!current.is_empty());
                assert_eq!(view.draft(cx), early);
                if early.is_empty() {
                    assert!(current.iter().all(|key| !keys.contains(key)));
                    assert!(view.stash.is_none());
                    view.typed_apart("work only", window, cx);
                    view.draft_save_now(cx);
                    assert_eq!(old(), "alpha only");
                } else {
                    assert_eq!(current, keys);
                    assert_eq!(view.stash.as_ref().unwrap().text, "alpha only");
                    assert!(old().contains(early));
                }
            });
        }).unwrap();
    }
}

#[gpui_kit::test]
fn the_same_folder_and_conversation_on_another_computer_is_another_target_and_its_keys_are_another_pair_of_files(cx: &mut TestAppContext) {
    for agent in AGENTS {
        let key = agent.1;
        let drafts = crate::testkit::scrollsave::use_test_draft_dir(&format!("agents-computer-{key}"));
        let at = At::of(agent, "s1");
        said_and_lost(cx, at, "said on this computer", &[], Some(Outcome::Unsure));
        let local_keys = ["chat-session::s1".to_string(), "chat-pane::3".to_string()];
        // The Thread is of a computer that the settings name: the same folder, the same name of a conversation and the same number of a pane, all of another computer.
        forget_told();
        {
            let (_guard, handle, terminal, view) = chat_window(cx, true, at.told());
            cx.update_window(handle, |_, window, cx| {
                view.update(cx, |view, cx| {
                    view.set_machine(Some("studio".to_string()), cx);
                    view.sync(cx);
                });
                assert_eq!(view.read(cx).current_draft_keys(cx), ["chat-session:studio:s1".to_string(), "chat-pane:studio:3".to_string()], "{key}: the keys that it writes by are the computer's own");
                assert!(offered(&terminal, &view, cx).is_empty(), "{key}: what was said on this computer is not offered for the other");
                assert!(view.update(cx, |view, cx| view.unsent_strip(false, cx)).is_none(), "{key}");
                let kept = sends_kept::read_in(drafts.path(), &local_keys);
                assert_eq!(words_of(&kept), [("said on this computer", 0)], "{key}: the record is kept in the files of this computer");
                let id = kept[0].id.clone();
                view.update(cx, |view, cx| view.unsent_say_again(&id, window, cx));
                view.update(cx, |view, cx| view.unsent_put_back(&id, window, cx));
                assert_eq!(said_count(), 0, "{key}: a press that is made for it says nothing to the other computer");
                assert_eq!(view.update(cx, |view, cx| view.draft(cx)), "", "{key}");
            })
            .unwrap();
        }
        // This computer again: nothing that the other one's window did took the card away.
        let (_guard, handle, terminal, view) = window(cx, at, Vec::new());
        cx.update_window(handle, |_, _, cx| {
            assert_eq!(offered(&terminal, &view, cx).len(), 1, "{key}: the card of this computer is where it was");
            assert_eq!(words_of(&sends_kept::read_in(drafts.path(), &local_keys)), [("said on this computer", 0)], "{key}");
        })
        .unwrap();
    }
}

#[gpui_kit::test]
fn a_file_with_spaces_and_letters_of_another_script_goes_again_whole_and_one_that_is_gone_stops_the_press_and_the_rest_come_back_by_hand(cx: &mut TestAppContext) {
    for agent in AGENTS {
        let key = agent.1;
        let drafts = crate::testkit::scrollsave::use_test_draft_dir(&format!("agents-files-{key}"));
        let shot = a_file(&format!("agents-files-{key} снимок экрана 2026-12-17 в 07.30 (1).png"));
        let note = a_file(&format!("agents-files-{key} заметки к проекту №1 (копия).md"));
        let (shot_text, note_text) = (shot.to_str().unwrap().to_string(), note.to_str().unwrap().to_string());
        let at = At::of(agent, "s1");
        said_and_lost(cx, at, "look at both", &[&shot, &note], Some(Outcome::NotSent));
        {
            let (_guard, handle, terminal, view) = window(cx, at, Vec::new());
            cx.update_window(handle, |_, window, cx| {
                let kept = on_disk(&view, drafts.path(), cx);
                let paths: Vec<String> = kept[0].files.iter().map(|file| file.path.clone()).collect();
                assert_eq!(paths, [shot_text.clone(), note_text.clone()], "{key}: the paths are written and read back as they were, backslashes and letters and all");
                let id = offered(&terminal, &view, cx)[0].2.clone();
                view.update(cx, |view, cx| view.unsent_say_again(&id, window, cx));
                assert_eq!(said_messages(), [("look at both".to_string(), vec![shot_text.clone(), note_text.clone()])], "{key}: the same words, with both files by the paths they have");
                // The line does not say again: the message may have arrived, and the window ends.
                let attempt = *followed(&terminal, cx).last().expect("the message is followed");
                line_says(&terminal, attempt, Outcome::Unsure, cx);
                view.update(cx, |view, cx| view.sync(cx));
            })
            .unwrap();
        }
        std::fs::remove_file(&note).unwrap();
        let (_guard, handle, terminal, view) = window(cx, at, Vec::new());
        cx.update_window(handle, |_, window, cx| {
            let id = offered(&terminal, &view, cx)[0].2.clone();
            view.update(cx, |view, cx| view.unsent_say_again(&id, window, cx));
            assert_eq!(said_count(), 0, "{key}: a message with a file that is gone is not the message, and is not sent again");
            assert_eq!(offered(&terminal, &view, cx).len(), 1, "{key}: the card stays");
            view.update(cx, |view, cx| view.unsent_put_back(&id, window, cx));
            assert_eq!(view.update(cx, |view, _| view.attached()), [shot_text.clone(), note_text.clone()], "{key}: the missing path remains available for repair");
            assert_eq!(view.update(cx, |view, cx| view.draft(cx)), "look at both", "{key}: with the words whole");
            assert_eq!(said_count(), 0, "{key}");
        })
        .unwrap();
    }
}

#[gpui_kit::test]
fn a_window_that_comes_up_while_the_agent_still_prints_keeps_the_card_and_says_nothing_before_during_or_after_the_output(cx: &mut TestAppContext) {
    for agent in AGENTS {
        let key = agent.1;
        let drafts = crate::testkit::scrollsave::use_test_draft_dir(&format!("agents-printing-{key}"));
        let at = At::of(agent, "s1");
        // The window ends with the message in the file and no word of the line.
        said_and_lost(cx, at, "continue with the tests", &[], None);
        let printing = vec![Event::Working { doing: Some("thinking".into()), secs: 3 }, Event::Said { text: "Looking at the failing ".into(), fresh: true }];
        let (_guard, handle, terminal, view) = window(cx, at, printing);
        cx.update_window(handle, |_, window, cx| {
            let cards = offered(&terminal, &view, cx);
            assert_eq!(cards.iter().map(|(words, standing, _)| (words.as_str(), *standing)).collect::<Vec<_>>(), [("continue with the tests", Standing::Unknown)], "{key}: the rows have no message of the person's, so it may not have arrived");
            assert!(said_so().is_empty(), "{key}: nothing was said while the output began");
            // A newer draft that is written while the output goes on is what the card leaves alone.
            view.update(cx, |view, cx| {
                view.composer.update(cx, |input, cx| {
                    input.set_value("a newer thought", window, cx);
                    input.set_selected_range(2..7, cx);
                })
            });
            // More output, a frame, the end of the turn and the agent up again: none of it says anything.
            terminal.update(cx, |terminal, cx| terminal.hears(&[Event::Said { text: "the second test.".into(), fresh: true }], cx));
            view.update(cx, |view, cx| view.sync(cx));
            terminal.update(cx, |terminal, cx| terminal.hears(&[Event::Done { how: chat::How::Fine, words: String::new(), secs: 5 }], cx));
            view.update(cx, |view, cx| view.sync(cx));
            let again = at.told();
            terminal.update(cx, |terminal, cx| terminal.hears(&again, cx));
            view.update(cx, |view, cx| view.sync(cx));
            assert!(said_so().is_empty(), "{key}: no word went to the agent in the background, whatever the Thread did: {:?}", said_so());
            let cards = offered(&terminal, &view, cx);
            assert_eq!(cards.len(), 1, "{key}: the card is still there, for the person to decide");
            assert_eq!(view.update(cx, |view, cx| view.draft(cx)), "a newer thought", "{key}: and the newer draft is as it was");
            // The press that is made now keeps the draft, its selection and puts the message after it.
            view.update(cx, |view, cx| view.unsent_put_back(&cards[0].2, window, cx));
            let (draft, selected) = view.update(cx, |view, cx| (view.draft(cx), view.composer.read(cx).selected_range()));
            assert_eq!(draft, "a newer thought\n\ncontinue with the tests", "{key}: after what was written, with a blank line between");
            assert_eq!(selected, 2..7, "{key}: the selection of the draft is where it was");
            assert!(said_so().is_empty(), "{key}: and nothing was sent");
            assert!(on_disk(&view, drafts.path(), cx).is_empty(), "{key}: the file lets it go");
        })
        .unwrap();
    }
}
