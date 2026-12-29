//! The way into the tasks that the window is given (`Library::here`, which `workspace/goto.rs` hands the palette), on the files and the accounts of a profile that is the test's alone. The other tests of this
//! module look through `Library::at` with a stand-in for the accounts; here the files are the ones `Store::here` and `Tasks::here` read in the data folder, and the account of an agent is what the accounts folder
//! says, so a task is judged as it is judged for a person: an account that is another now, a leave to look that is taken back after a row was given, and what the palette does about it (`palette/task_look.rs`:
//! rows are shown only where the stamp is the same before and after the look, and are taken away at once when it moves).
//!
//! A process has one environment for all its tests, so the test runs this test program again with an environment made of nothing but folders under one scratch folder, and that program refuses to go on when any
//! place that it reads or writes is not inside it. No agent is started, no account is signed in and nothing is asked of the network: an account is a folder and a line in the store of accounts.

use super::fixtures::*;
use super::library::Library;
use crate::accounts;
use crate::assistant_tasks::id::OperationId;
use crate::assistants::agent::Part;
use crate::assistants::binding::Identity;
use crate::assistants::store::Store;
use crate::session_index::{Index, Record, Who};
use crate::sessions::Product;
use crate::task_find::hit::{Found, Gone, Hit, Source};
use crate::task_find::port::Tasks;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

/// Set for the program that runs `inside_the_profile`: the folder that is the whole of its profile.
const PROFILE: &str = "CURSIO_FIND_HERE_PROFILE";
/// The name of that test, as the test program says it.
const INSIDE: &str = "assistant_find::here_tests::inside_the_profile";
/// The moment that the store of accounts is told it is; nothing here reads it.
const NOW: i64 = 1_800_000_000;

/// The places of a profile under `root` and the environment that makes a program use no others. `PROFILE` is the first of them.
fn profile_env(root: &Path) -> Vec<(&'static str, PathBuf)> {
    let home = root.join("home");
    vec![
        (PROFILE, root.to_path_buf()),
        ("CURSIO_HOME", root.join("data")),
        ("CURSIO_ACCOUNTS_DIR", root.join("accounts")),
        ("HOME", home.clone()),
        ("USERPROFILE", home.clone()),
        ("APPDATA", home.join("AppData").join("Roaming")),
        ("LOCALAPPDATA", home.join("AppData").join("Local")),
        ("XDG_CONFIG_HOME", home.join(".config")),
        ("XDG_STATE_HOME", home.join(".local").join("state")),
        ("XDG_CACHE_HOME", home.join(".cache")),
        ("TMPDIR", root.join("tmp")),
        ("TEMP", root.join("tmp")),
        ("TMP", root.join("tmp")),
    ]
}

/// The test program run again for `inside_the_profile` alone, in the environment that is given, with what could name an agent's own folder or Cursio's own settings left out of it.
fn run_in(env: &[(&str, PathBuf)]) -> Output {
    let mut command = Command::new(std::env::current_exe().expect("the test program"));
    command.args(["--exact", INSIDE, "--test-threads=1", "--nocapture"]);
    for (name, place) in env {
        command.env(name, place);
    }
    for name in ["CURSIO_CONFIG", "CURSIO_SOCK", "CURSIO_SCRIPT", "CLAUDE_CONFIG_DIR", "CODEX_HOME", "CURSOR_CONFIG_DIR"] {
        command.env_remove(name);
    }
    command.output().expect("the test program runs")
}

/// What the program said, both ways, as one text.
fn said_by(ran: &Output) -> String {
    format!("{}{}", String::from_utf8_lossy(&ran.stdout), String::from_utf8_lossy(&ran.stderr))
}

/// Whether `place` is under `root`, links followed as far as the place is there (a temporary folder is a link on a Mac), so that a way out by `..` or by a link is not inside.
fn inside(root: &Path, place: &Path) -> bool {
    let Ok(root) = std::fs::canonicalize(root) else { return false };
    let (mut real, mut rest) = (place.to_path_buf(), Vec::new());
    while !real.exists() {
        let Some(name) = real.file_name().map(|name| name.to_os_string()) else { return false };
        rest.push(name);
        real.pop();
    }
    let Ok(mut real) = std::fs::canonicalize(&real) else { return false };
    real.extend(rest.iter().rev());
    real.starts_with(&root)
}

/// Stops the program at the first of `places` that is not in the profile: what it would read or write there would be somebody's own, and nothing has been made yet.
fn refuse_what_is_not_inside(root: &Path, places: &[(&str, PathBuf)]) {
    for (what, place) in places {
        assert!(inside(root, place), "refused: {what} is {}, which is not in the profile {}", place.display(), root.display());
    }
}

#[test]
fn the_door_the_window_is_given_follows_the_accounts_and_the_rights_of_this_computer_and_takes_back_its_rows() {
    let scratch = crate::testkit::scratch::Scratch::new("find-here");
    let root = scratch.create().to_path_buf();
    let env = profile_env(&root);
    for (_, place) in env.iter().skip(1) {
        std::fs::create_dir_all(place).unwrap();
    }
    let ran = run_in(&env);
    assert!(ran.status.success() && said_by(&ran).contains("1 passed; 0 failed"), "in the profile {}:\n{}", root.display(), said_by(&ran));
    // What the program made is in the profile, and the profile takes it away.
    let data = root.join("data");
    assert!(crate::assistants::file::place_in(&data).is_file() && crate::assistant_tasks::file::place_in(&data).is_file());
    assert!(accounts::profile_dir_in(&root.join("accounts"), Product::Claude, ACCOUNT).is_dir());
}

#[test]
fn a_program_with_a_place_outside_its_profile_refuses_before_it_makes_anything() {
    let (scratch, beside) = (crate::testkit::scratch::Scratch::new("find-here"), crate::testkit::scratch::Scratch::new("find-here-beside"));
    let (root, outside) = (scratch.create().to_path_buf(), beside.create().to_path_buf());
    for (name, what) in [("CURSIO_HOME", "the data folder"), ("CURSIO_ACCOUNTS_DIR", "the accounts"), ("HOME", "the home")] {
        let mut env = profile_env(&root);
        for (var, place) in env.iter_mut() {
            if *var == name || (name == "HOME" && *var == "USERPROFILE") {
                *place = outside.clone();
            }
        }
        for (_, place) in env.iter().skip(1) {
            std::fs::create_dir_all(place).unwrap();
        }
        let ran = run_in(&env);
        let said = said_by(&ran);
        assert!(!ran.status.success() && said.contains("refused:") && said.contains(&outside.display().to_string()), "{what} outside the profile is refused:\n{said}");
        assert_eq!(std::fs::read_dir(&outside).unwrap().count(), 0, "nothing is made in {what}, which was refused");
    }
    // The rule itself: a place below the profile is inside, a way out by `..` and a place beside it are not.
    assert!(inside(&root, &root.join("data").join("assistants")));
    assert!(!inside(&root, &root.join("..").join("elsewhere")));
    assert!(!inside(&root, &outside));
}

/// A Thread of the index of the words that has a file in `folder` of the profile, so that it is one that is there: what the first person said, and what the agent answered. Where the file lies says
/// whose Thread it is (`access::Kept`): the folder of an account among the accounts, or any other place for an agent on its own login.
fn a_thread(folder: &Path, product: Product, native: &str, asked: &str, said: &str) -> Arc<Record> {
    thread_in(folder, product, native, &[(Who::You, asked), (Who::Agent, said)])
}

/// What the palette makes of a look (`palette/task_look.rs`) on a thread that is not the window's: the stamp is read before the look and after it, and the rows are shown only where the two are
/// the same and are the stamp of the rights that the look says it judged by (`Found::stamp`). `during` is a change that comes in while the look is made.
fn look(door: &Arc<dyn Tasks>, threads: &Index, during: impl FnOnce() + Send) -> Option<(Found, u64)> {
    std::thread::scope(|scope| {
        scope
            .spawn(|| {
                let before = door.stamp();
                let found = door.find("tokenizer", Some(threads), &AtomicBool::new(false));
                during();
                let after = door.stamp();
                (after == before && found.stamp.is_none_or(|judged| judged == after)).then_some((found, before))
            })
            .join()
            .expect("the look")
    })
}

/// Whether the palette would still show the rows that were found when the stamp was `stamp`: it asks again every little while and takes them away as soon as the stamp is another.
fn still_shown(door: &Arc<dyn Tasks>, stamp: u64) -> bool {
    std::thread::scope(|scope| scope.spawn(|| door.stamp()).join().expect("the stamp")) == stamp
}

/// Where a row is gone to, asked on a thread that is not the window's, as the window asks it.
fn open(door: &Arc<dyn Tasks>, hit: &Hit) -> Result<Source, Gone> {
    std::thread::scope(|scope| scope.spawn(|| door.open(hit)).join().expect("the open"))
}

/// The ids of the tasks of a look, in an order that does not depend on how they rank.
fn ids(found: &Found) -> Vec<String> {
    let mut ids = tasks_of(found);
    ids.sort();
    ids
}

fn these(tasks: &[&OperationId]) -> Vec<String> {
    let mut ids: Vec<String> = tasks.iter().map(|id| id.as_str().to_string()).collect();
    ids.sort();
    ids
}

/// What the program of the profile does. It is no test where `PROFILE` is not set.
#[test]
fn inside_the_profile() {
    let Some(root) = std::env::var_os(PROFILE).map(PathBuf::from) else { return };
    refuse_what_is_not_inside(
        &root,
        &[
            ("the data folder", crate::config::data_dir()),
            ("the file of the assistants", crate::assistants::file::place()),
            ("the file of the tasks", crate::assistant_tasks::file::place()),
            ("the accounts", accounts::accounts_dir()),
            ("the settings", crate::config::config_path()),
            ("the home", crate::os_paths::home_dir()),
        ],
    );
    let base = accounts::accounts_dir();

    // The world, on the files that the window reads: one assistant, allowed in one folder, and five tasks. Two were made with no account told apart, which is how the hand-out of the window writes a
    // task today (`Where::account` of `workspace/delegate.rs` is empty): one that Claude did on its own login, and one that it did on the account `work`. Three were made while the account `work` was in
    // use: one by Claude, one by Codex, and one by Codex that Claude's conversation handed out (its binding says that the conversation is Claude's, on `work`). Each has a Thread in the index that says
    // the word looked for, and the Thread lies where the agent kept it: in the folder of `work` among the accounts for what was done on that account, and in a place of the profile's own for what Claude
    // did on its own login.
    let mut world = World::in_the_profile();
    let app = world.folder("app");
    let mira = world.personal("Mira", &[&app]);
    let conversation = Identity { host: String::new(), agent: "claude".into(), account: ACCOUNT.into() };
    let binding = Store::here().bind(&mira, Part::Talks, &app.project, &conversation).unwrap();
    let bare = world.add(Spec::new(&mira, &app).title("Sweep the cache").account("").child("thr-0"));
    let parser = world.add(Spec::new(&mira, &app).title("Review the parser").child("thr-1"));
    let moves = world.add(Spec::new(&mira, &app).title("Plan the migration").agent("codex").child("thr-2"));
    let relay = world.add(Spec::new(&mira, &app).title("Relay the notes").agent("codex").binding(&binding).child("thr-3"));
    let stray = world.add(Spec::new(&mira, &app).title("Tidy the logs").account("").child("thr-4"));
    let (own_place, claude_work, codex_work) = (world.top.join("threads"), accounts::profile_dir_in(&base, Product::Claude, ACCOUNT), accounts::profile_dir_in(&base, Product::Codex, ACCOUNT));
    let threads = index(vec![
        a_thread(&own_place, Product::Claude, "thr-0", "Sweep the cache.", "The tokenizer cache is stale."),
        a_thread(&claude_work, Product::Claude, "thr-1", "Review the parser.", "A race in the tokenizer."),
        a_thread(&codex_work, Product::Codex, "thr-2", "Plan the migration.", "The tokenizer moves last."),
        a_thread(&codex_work, Product::Codex, "thr-3", "Relay the notes.", "The tokenizer notes go back."),
        a_thread(&claude_work, Product::Claude, "thr-4", "Tidy the logs.", "The tokenizer logs are noisy."),
    ]);
    // The door as `workspace/goto.rs` has it.
    let door: Arc<dyn Tasks> = Arc::new(Library::here());

    // No account is in use on this Computer, so each agent is on its own login: what may be looked at is the task made with none that was done on that login, and the three made on `work` are another
    // account's. The other task made with none was done on `work`, by where its Thread lies: the name says the same of it as of the first, and the Thread, which the agent kept in the folder of `work`,
    // is not a Thread of this login, so that nothing of it is shown.
    let (found, own) = look(&door, &threads, || {}).expect("nothing moved during the look");
    assert_eq!(ids(&found), these(&[&bare]), "the tasks that the files and the disk let through with no account in use");
    assert!(found.hits.iter().all(|hit| !hit.sentence.contains("logs")), "what the Thread of the account says is not shown: {:?}", found.hits);
    let bare_hit = hit_of(&found, &bare).clone();
    assert!(matches!(bare_hit.source, Source::Message(_)), "a row goes to the message of the Thread that said the word");
    assert_eq!(open(&door, &bare_hit), Ok(bare_hit.source.clone()));

    // An account for each agent comes in and is the one in use: the row that was shown is taken away, the task made with none is another account's now, and the three made on `work` may be looked at.
    for product in [Product::Claude, Product::Codex] {
        accounts::add_in(&base, product, ACCOUNT, NOW).unwrap();
    }
    assert!(!still_shown(&door, own), "an account that came in moves what may be looked at");
    assert_eq!(open(&door, &bare_hit), Err(Gone::Closed), "a row that was given is not gone to once its account is another");
    let (found, work) = look(&door, &threads, || {}).expect("nothing moved during the look");
    assert_eq!(ids(&found), these(&[&parser, &moves, &relay]));
    assert!(!ids(&found).contains(&stray.to_string()), "a task made with none is another account's once an account is in use, wherever its Thread lies");
    let rows = [hit_of(&found, &parser).clone(), hit_of(&found, &moves).clone(), hit_of(&found, &relay).clone()];
    let [parser_hit, moves_hit, relay_hit] = &rows;
    for hit in &rows {
        assert_eq!(open(&door, hit), Ok(hit.source.clone()));
    }

    // An account that is only made changes nothing. One that is put in use for Claude takes away the task that Claude made and the one that Claude's conversation handed out, and leaves the one that
    // Codex made alone; a look in which that happens is not shown at all.
    accounts::add_in(&base, Product::Claude, "private", NOW).unwrap();
    assert!(still_shown(&door, work), "an account that is only made is no change");
    accounts::use_profile_in(&base, Product::Claude, "private", NOW).unwrap();
    assert!(!still_shown(&door, work), "the rows that were shown are taken away");
    assert_eq!(open(&door, parser_hit), Err(Gone::Closed), "the agent that made the task is on another account");
    assert_eq!(open(&door, relay_hit), Err(Gone::Closed), "the conversation that handed the task out is on another account");
    assert_eq!(open(&door, moves_hit), Ok(moves_hit.source.clone()), "the account of the agent that made this one was not touched");
    assert_eq!(ids(&look(&door, &threads, || {}).expect("nothing moved during the look").0), these(&[&moves]));
    let moved = look(&door, &threads, || {
        accounts::use_profile_in(&base, Product::Claude, ACCOUNT, NOW).unwrap();
    });
    assert!(moved.is_none(), "a look in which the account moved is not shown");
    assert!(still_shown(&door, work), "the account is back, so the rows that were shown may be looked at again");
    assert_eq!(open(&door, parser_hit), Ok(parser_hit.source.clone()));
    assert_eq!(open(&door, relay_hit), Ok(relay_hit.source.clone()));

    // A Project may work on an account of its own, and the folder of a task is judged by it: while the Project is on `private`, what Claude made or handed out there on `work` is another account's.
    let project = PathBuf::from(app.root());
    accounts::use_for_project_in(&base, Product::Claude, &project, Some("private")).unwrap();
    assert!(!still_shown(&door, work));
    assert_eq!(open(&door, parser_hit), Err(Gone::Closed));
    assert_eq!(open(&door, relay_hit), Err(Gone::Closed));
    assert_eq!(open(&door, moves_hit), Ok(moves_hit.source.clone()));
    accounts::use_for_project_in(&base, Product::Claude, &project, None).unwrap();
    assert!(still_shown(&door, work), "the Project is back on the account in use");

    // The same Project by another path is the same Project, and no other account. A task that is written with its folder by a link to it is judged as the folder is, and moves nothing; a Project that
    // is given an account by a link to its folder is on that account, as it is when it is given it by the folder itself.
    #[cfg(unix)]
    {
        let alias = root.join("app-alias");
        std::os::unix::fs::symlink(&project, &alias).unwrap();
        world.edit(|rows| rows[1]["folder"] = serde_json::json!(alias.to_string_lossy()));
        assert!(still_shown(&door, work), "a task that is written by a link to its folder is no other account's");
        assert_eq!(open(&door, parser_hit), Ok(parser_hit.source.clone()));
        accounts::use_for_project_in(&base, Product::Claude, &alias, Some("private")).unwrap();
        assert!(!still_shown(&door, work), "a Project that is given an account by a link to its folder is on that account");
        assert_eq!(open(&door, parser_hit), Err(Gone::Closed));
        accounts::use_for_project_in(&base, Product::Claude, &alias, None).unwrap();
        assert!(still_shown(&door, work), "the Project is back on the account in use");
        world.edit(|rows| rows[1]["folder"] = serde_json::json!(app.root()));
    }

    // The leave to look is taken away after the rows were given. An assistant that is put away shows nothing and opens nothing, and the same one brought back is as it was; a Project that is taken
    // back is gone for good. After each the rows are taken away and a look finds none.
    let seen = || world.assistant(&mira).revision;
    Store::here().archive(&mira, seen()).unwrap();
    for hit in &rows {
        assert_eq!(open(&door, hit), Err(Gone::Closed), "an assistant that is put away");
    }
    assert!(!still_shown(&door, work));
    assert!(look(&door, &threads, || {}).expect("nothing moved during the look").0.hits.is_empty());
    Store::here().restore(&mira, seen(), None).unwrap();
    assert!(still_shown(&door, work), "the decision is undone, so the rows are as they were");
    for hit in &rows {
        assert_eq!(open(&door, hit), Ok(hit.source.clone()));
    }
    Store::here().revoke_project(&mira, seen(), &app.project).unwrap();
    for hit in &rows {
        assert_eq!(open(&door, hit), Err(Gone::Closed), "a Project that is taken back");
    }
    assert!(!still_shown(&door, work));
    assert!(look(&door, &threads, || {}).expect("nothing moved during the look").0.hits.is_empty());
}
