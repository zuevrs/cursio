//! Whose a task is, by where its Thread lies. The account of a task is a name, and for a task that was made with no account told apart (which is how the window writes one) the name is empty: the same words
//! for a task that ran on the login of the agent and for one that ran on an account. The folder that the agent kept the Thread in is what says which of them it was (`access::Kept`). The accounts here are
//! stand-ins that keep their Threads in folders of a scratch place, as a person's accounts keep theirs in the accounts folder; no agent is started, nothing is signed in and nothing is asked of the network.

use super::access::{Gated, Hidden};
use super::fixtures::*;
use super::library::Library;
use crate::assistants::agent::Part;
use crate::assistants::binding::{Ended, Identity, Mismatch};
use crate::session_index::{Index, Record, Who};
use crate::sessions::Product;
use crate::task_find::hit::{Found, Gone, Source};
use crate::task_find::port::Tasks as _;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

/// A world in which Claude and Codex are on their own login and keep their Threads as a person's agents do: in the folder of the account under `accounts/AGENT` for an account, and anywhere else (here
/// `own/AGENT`) on the login of the agent itself.
fn world_of_agents(tag: &str) -> World {
    let world = World::new(tag);
    world.ground.keep_threads_under(&world.top.join("accounts"));
    for agent in ["claude", "codex"] {
        world.ground.sign_in(agent, "");
    }
    world
}

/// Where `agent` keeps the Threads of `account`: the folder of the account, or for the empty name the place of the login of the agent itself.
fn home_of(world: &World, agent: &str, account: &str) -> PathBuf {
    if account.is_empty() { world.top.join("own").join(agent) } else { world.top.join("accounts").join(agent).join(account) }
}

/// A Thread of Claude that was begun with a request and answered `said`, kept in the home of `account`.
fn kept_by(world: &World, account: &str, native: &str, said: &str) -> Arc<Record> {
    thread_in(&home_of(world, "claude", account), Product::Claude, native, &[(Who::You, "Please take a look."), (Who::Agent, said)])
}

fn who(agent: &str, account: &str) -> Identity {
    Identity { host: String::new(), agent: agent.into(), account: account.into() }
}

/// What a window makes of a look (`palette/task_look.rs`): the stamp is read before it and after it, and the rows are shown only where the two are the same and are the stamp of the rights that the look says it
/// judged by (`Found::stamp`). `during` is what comes in while the look is made.
fn pending(library: &Library, threads: &Index, typed: &str, during: impl FnOnce()) -> Option<Found> {
    let before = library.stamp();
    let found = library.find(typed, Some(threads), &AtomicBool::new(false));
    during();
    let after = library.stamp();
    (after == before && found.stamp.is_none_or(|judged| judged == after)).then_some(found)
}

#[test]
fn a_task_made_with_no_account_told_apart_is_not_shown_by_the_thread_of_an_account_while_the_agent_is_on_its_own_login() {
    let mut world = world_of_agents("find-own-login");
    let app = world.folder("app");
    let mira = world.personal("Mira", &[&app]);
    // Two tasks as the window writes one today, with no account told apart: Claude did one on its own login and the other on the account `work`.
    let own = world.add(Spec::new(&mira, &app).title("Sweep the cache").account("").child("thr-own"));
    world.add(Spec::new(&mira, &app).title("Review the parser").account("").child("thr-work"));
    let threads = index(vec![kept_by(&world, "", "thr-own", "The tokenizer cache is stale."), kept_by(&world, "work", "thr-work", "A race in the tokenizer.")]);

    // The gate lets both through (the name is empty for both and for the login), and only the one whose Thread lies where the login keeps its own is shown.
    let found = world.library_find("tokenizer", Some(&threads));
    assert_eq!(tasks_of(&found), vec![own.to_string()]);
    assert!(found.hits.iter().all(|hit| !hit.sentence.contains("race")), "nothing that the Thread of the account says is shown: {:?}", found.hits);
    // Not its title either, and not in a list: the task is left out whole, as a task that the gate leaves out.
    assert!(world.library_find("parser", Some(&threads)).hits.is_empty());
    assert_eq!(tasks_of(&world.library_find("@Mira", Some(&threads))), vec![own.to_string()]);
    // The one that is shown is gone to, at the message that said the word.
    let row = hit_of(&found, &own).clone();
    assert!(matches!(row.source, Source::Message(_)));
    assert_eq!(world.library().open(&row), Ok(row.source.clone()));
}

#[test]
fn two_accounts_with_tasks_of_one_name_in_one_project_each_see_only_the_threads_that_are_their_own() {
    let mut world = world_of_agents("find-two-accounts");
    let app = world.folder("app");
    let mira = world.personal("Mira", &[&app]);
    // The same assistant, the same Project and the same words in the two records: only the name of the account is not the same.
    let on_work = world.add(Spec::new(&mira, &app).title("Review the parser").account("work").child("thr-work"));
    let on_private = world.add(Spec::new(&mira, &app).title("Review the parser").account("private").child("thr-private"));
    let threads = index(vec![
        kept_by(&world, "work", "thr-work", "A race in the tokenizer of work."),
        kept_by(&world, "private", "thr-private", "A race in the tokenizer of private."),
    ]);
    for (now, mine, theirs) in [("work", &on_work, &on_private), ("private", &on_private, &on_work)] {
        world.ground.sign_in("claude", now);
        let found = world.library_find("tokenizer", Some(&threads));
        assert_eq!(tasks_of(&found), vec![mine.to_string()], "on {now}");
        assert!(found.hits.iter().all(|hit| hit.task != theirs.as_str() && hit.sentence.contains(&format!("of {now}"))), "on {now}: {:?}", found.hits);
        let Source::Message(message) = &hit_of(&found, mine).source else { panic!("a row goes to the message of the Thread") };
        assert!(message.file.starts_with(home_of(&world, "claude", now)), "on {now} the row is of the Thread in the folder of {now}: {:?}", message.file);
    }
    // The index holds the Thread of the task of `work` in the folder of `private` (it was copied there, or both accounts kept a Thread of that name and the index has the other copy): it is not the Thread
    // of that task for the account that the task is of, and nothing of it is shown.
    let copied = index(vec![kept_by(&world, "private", "thr-work", "A race in the tokenizer of work.")]);
    world.ground.sign_in("claude", "work");
    assert!(world.library_find("tokenizer", Some(&copied)).hits.is_empty());
}

#[test]
fn a_look_in_which_the_account_moved_is_not_shown_and_a_row_that_was_given_is_not_gone_to_on_the_other_account() {
    let mut world = world_of_agents("find-pending");
    let app = world.folder("app");
    let mira = world.personal("Mira", &[&app]);
    let on_work = world.add(Spec::new(&mira, &app).title("Review the parser").account("work").child("thr-work"));
    let on_private = world.add(Spec::new(&mira, &app).title("Review the parser").account("private").child("thr-private"));
    let threads = index(vec![
        kept_by(&world, "work", "thr-work", "A race in the tokenizer of work."),
        kept_by(&world, "private", "thr-private", "A race in the tokenizer of private."),
    ]);
    world.ground.sign_in("claude", "work");
    let library = world.library();
    let shown = pending(&library, &threads, "tokenizer", || {}).expect("nothing moved during the look");
    assert_eq!(tasks_of(&shown), vec![on_work.to_string()]);
    let row = hit_of(&shown, &on_work).clone();
    assert_eq!(library.open(&row), Ok(row.source.clone()));

    // The account moves while a look is made: that look is not shown, whatever it found.
    assert!(pending(&library, &threads, "tokenizer", || world.ground.sign_in("claude", "private")).is_none());
    // The next look is the account that the agent is on, with nothing of the first in it, and the row that was given for `work` is not gone to.
    let found = pending(&library, &threads, "tokenizer", || {}).expect("nothing moved during the look");
    assert_eq!(tasks_of(&found), vec![on_private.to_string()]);
    assert!(found.hits.iter().all(|hit| !hit.sentence.contains("of work")), "{:?}", found.hits);
    assert_eq!(library.open(&row), Err(Gone::Closed));
    // The account is back, and the same row is gone to again: nothing was taken from it for good.
    world.ground.sign_in("claude", "work");
    assert_eq!(library.open(&row), Ok(row.source.clone()));
}

/// The account is turned as a look begins and turned back before it ends: the stamp is the same on both sides of the look, though what it found is of the other account. The look says which rights it judged
/// by (`Found::stamp`), so that a window can tell that it was made under other rights than those it ends under, and shows nothing of it.
#[test]
fn a_look_made_while_the_account_was_another_s_says_which_rights_it_judged_by_though_the_account_is_back_when_it_ends() {
    let mut world = world_of_agents("find-flicker");
    let app = world.folder("app");
    let mira = world.personal("Mira", &[&app]);
    let on_work = world.add(Spec::new(&mira, &app).title("Review the parser").account("work").child("thr-work"));
    let on_private = world.add(Spec::new(&mira, &app).title("Review the parser").account("private").child("thr-private"));
    let threads = index(vec![
        kept_by(&world, "work", "thr-work", "A race in the tokenizer of work."),
        kept_by(&world, "private", "thr-private", "A race in the tokenizer of private."),
    ]);
    world.ground.sign_in("claude", "private");
    let library = world.library();
    let of_private = library.stamp();
    world.ground.sign_in("claude", "work");
    let in_use = library.stamp();
    assert_ne!(of_private, in_use, "the rights are not the same for the two accounts");

    // A look that nothing moved in says the rights that are in use, and is shown.
    let steady = pending(&library, &threads, "tokenizer", || {}).expect("nothing moved during the look");
    assert_eq!(tasks_of(&steady), vec![on_work.to_string()]);
    assert_eq!(steady.stamp, Some(in_use));

    // The account is `private` for the middle of a look and `work` again as it ends: the stamp is the same before and after, and what was found is of `private`.
    let before = library.stamp();
    world.ground.sign_in("claude", "private");
    let flickered = library.find("tokenizer", Some(&threads), &AtomicBool::new(false));
    world.ground.sign_in("claude", "work");
    assert_eq!(library.stamp(), before, "the stamp cannot tell that the account was turned and turned back");
    assert_eq!(tasks_of(&flickered), vec![on_private.to_string()], "what the look found is of the account that was in use in the middle of it");
    assert_eq!(flickered.stamp, Some(of_private), "and the look says so: it is not the stamp of the rights in use, so a window does not show it");
    assert_ne!(flickered.stamp, Some(library.stamp()));
}

#[test]
fn a_task_handed_out_before_a_new_conversation_was_bound_stays_out_when_the_account_is_back() {
    let mut world = world_of_agents("find-rebound");
    let app = world.folder("app");
    let mira = world.personal("Mira", &[&app]);
    // Claude talks and Codex does the work: what moves with the account of Claude is the conversation that hands the tasks out.
    world.ground.sign_in("claude", "work");
    world.ground.sign_in("codex", "work");
    let first = world.people().bind(&mira, Part::Talks, &app.project, &who("claude", "work")).unwrap();
    let old = world.add(Spec::new(&mira, &app).title("Review the parser").agent("codex").binding(&first));
    assert_eq!(tasks_of(&world.find("parser")), vec![old.to_string()]);

    // Claude is on `private` and its conversation is bound there: the binding of `work` is replaced, and the task that it handed out is not the new account's.
    world.ground.sign_in("claude", "private");
    let second = world.people().bind(&mira, Part::Talks, &app.project, &who("claude", "private")).unwrap();
    assert_ne!(first, second);
    let new = world.add(Spec::new(&mira, &app).title("Review the parser too").agent("codex").binding(&second));
    assert_eq!(tasks_of(&world.find("parser")), vec![new.to_string()]);

    // The account is back: the first binding is retired for good and the task that it handed out is not given back for the name; the task of the new one is of the account that it was made on.
    world.ground.sign_in("claude", "work");
    let gate = Gated::read(&world.people(), &world.tasks(), &*world.ground);
    assert_eq!(gate.why_hidden(&old), Some(&Hidden::Binding(Mismatch::Retired(Ended::Replaced))));
    assert_eq!(gate.why_hidden(&new), Some(&Hidden::Binding(Mismatch::Account)));
    assert!(world.find("parser").hits.is_empty());
}

#[test]
fn an_account_that_is_missing_unknown_or_gone_gives_nothing_of_the_task_or_of_its_thread() {
    let mut world = world_of_agents("find-missing-account");
    let app = world.folder("app");
    let mira = world.personal("Mira", &[&app]);
    world.ground.sign_in("claude", "work");
    let task = world.add(Spec::new(&mira, &app).title("Review the parser").account("work").child("thr-work"));
    let threads = index(vec![kept_by(&world, "work", "thr-work", "A race in the tokenizer.")]);
    let found = world.library_find("tokenizer", Some(&threads));
    assert_eq!(tasks_of(&found), vec![task.to_string()]);
    let row = hit_of(&found, &task).clone();

    // What the agent is signed in as cannot be read: nothing is given to anyone in its place.
    world.ground.sign_out("claude");
    assert!(world.library_find("tokenizer", Some(&threads)).hits.is_empty());
    // An account that the task never named, and the login of the agent itself, are other accounts, though the Thread is where it always was.
    for now in ["ghost", ""] {
        world.ground.sign_in("claude", now);
        assert!(world.library_find("tokenizer", Some(&threads)).hits.is_empty(), "signed in as {now:?}");
    }
    // The account was taken away with what it kept, and one of that name is there again: the row that was given for the old one is not gone to, for its Thread is not there and no other is opened in
    // its place.
    std::fs::remove_dir_all(home_of(&world, "claude", "work")).unwrap();
    world.ground.sign_in("claude", "work");
    assert_eq!(world.library().open(&row), Err(Gone::NoThread));
}

#[test]
fn a_folder_that_is_only_called_like_an_account_is_not_the_folder_of_that_account() {
    let mut world = world_of_agents("find-folder-called-work");
    let app = world.folder("app");
    let mira = world.personal("Mira", &[&app]);
    // A folder called `work` that is none of the folders of the accounts: where a Thread lies is told by the folders of the accounts, and a word that is the name of one is no account.
    let named = thread_in(&world.top.join("projects").join("work"), Product::Claude, "thr-named", &[(Who::You, "Please take a look."), (Who::Agent, "A race in the tokenizer.")]);
    let threads = index(vec![named]);
    let task = world.add(Spec::new(&mira, &app).title("Review the parser").account("").child("thr-named"));
    // On its own login the Thread is the login's own: it is in none of the folders of the accounts.
    assert_eq!(tasks_of(&world.library_find("tokenizer", Some(&threads))), vec![task.to_string()]);
    // On the account `work` the same Thread is not that account's: only the folder of the account says it is.
    world.ground.sign_in("claude", "work");
    world.edit(|rows| rows[0]["account"] = serde_json::json!("work"));
    assert!(world.library_find("tokenizer", Some(&threads)).hits.is_empty());
}

#[cfg(unix)]
#[test]
fn replacing_a_session_directory_with_a_link_revokes_the_row_until_recovery() {
    let mut world = world_of_agents("folder-redirect");
    let app = world.folder("app");
    let owner = world.personal("Kay", &[&app]);
    world.add(Spec::new(&owner, &app).account("").child("segment-private"));
    let record = kept_by(&world, "", "segment-private", "A checksum mismatch");
    let home = record.file.parent().unwrap().to_owned();
    let moved = home_of(&world, "claude", "elsewhere");
    std::fs::create_dir_all(moved.parent().unwrap()).unwrap();
    let threads = index(vec![record]);
    let search = || world.library_find("checksum", Some(&threads));
    let hit = search().hits[0].clone();
    std::fs::rename(&home, &moved).unwrap();
    std::os::unix::fs::symlink(&moved, &home).unwrap();
    assert!(search().hits.is_empty());
    assert!(world.library().open(&hit).is_err());
    std::fs::remove_file(&home).unwrap();
    std::fs::rename(&moved, &home).unwrap();
    assert_eq!(world.library().open(&hit), Ok(hit.source));
}
