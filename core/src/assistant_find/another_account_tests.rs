//! Whether the Thread of a message that the one search of the words listed lies with another account than the one that its agent works on now (`access::is_of_another_account_in`), which the window asks when a
//! message is gone to and when Back would bring the search in front again, since what it holds of where the Threads are is as old as their last read. The accounts are stand-ins: a store and folders of a scratch
//! place of the test's own, with a Thread kept in each. No agent is started, no account is signed in, the environment and the config of whoever runs the test are not read, and nothing is asked of the network.
//! The three places a Thread can lie in are told apart one by one: the folder of an account, the login's own (no account's folder), and the login that the agent is back on after an account was in use. The last
//! test asks the same question of the row of a task on both sides of the wait for the door (`AccountAtPress`).

use super::access::{AccountAtPress, Disk, Ground, is_of_another_account_in};
use crate::accounts;
use crate::sessions::Product;
use crate::task_find::hit::{Hit, Part, Source};
use crate::testkit::task_find::stand_in::hit;
use std::path::{Path, PathBuf};

const NOW: i64 = 1_790_000_000;

/// The accounts `first` and `second` of Claude in a store of the test's own, a Thread kept in the folder of each, and one in the place of the login of Claude itself.
struct Stand {
    top: PathBuf,
    store: PathBuf,
    /// The folder that the work of the Threads was in.
    folder: PathBuf,
    first: PathBuf,
    second: PathBuf,
    own: PathBuf,
}

impl Stand {
    /// `in_use` is the account that Claude is on: none for its own login.
    fn new(tag: &str, in_use: Option<&str>) -> Stand {
        let top = std::env::temp_dir().join(format!("cursio-another-account-{}-{tag}", std::process::id()));
        let _ = std::fs::remove_dir_all(&top);
        let store = top.join("accounts");
        std::fs::create_dir_all(&store).unwrap();
        // The Agents page makes an account without turning to it, so that Claude stays on its own login until one is used.
        for name in ["first", "second"] {
            accounts::add_in_a_click(&store, Product::Claude, name, NOW).unwrap();
        }
        if let Some(name) = in_use {
            accounts::use_profile_in(&store, Product::Claude, name, NOW).unwrap();
        }
        let kept_in = |home: PathBuf| {
            std::fs::create_dir_all(&home).unwrap();
            let file = home.join("thread.jsonl");
            std::fs::write(&file, "x").unwrap();
            file
        };
        let first = kept_in(accounts::profile_dir_in(&store, Product::Claude, "first"));
        let second = kept_in(accounts::profile_dir_in(&store, Product::Claude, "second"));
        let own = kept_in(top.join("own").join(".claude"));
        let folder = top.join("app");
        std::fs::create_dir_all(&folder).unwrap();
        Stand { top, store, folder, first, second, own }
    }

    fn turn_to(&self, name: &str) {
        accounts::use_profile_in(&self.store, Product::Claude, name, NOW).unwrap();
    }

    /// `Remove` of the account in use on the Agents page, the one way that Claude is on its own login again: the store forgets the account, and its folder goes with what was kept in it.
    fn back_to_the_login(&self, name: &str) {
        accounts::remove_in_a_click(&self.store, Product::Claude, name).unwrap();
        assert!(crate::testkit::accounts::active_profile_in(&self.store, Product::Claude, NOW).is_none(), "no account is in use");
    }

    /// What the window asks of the Thread in `file` now.
    fn is_of_another(&self, file: &Path) -> bool {
        is_of_another_account_in(&self.store, Product::Claude, &self.folder.to_string_lossy(), file, |_| false)
    }

    /// What the window says of the Thread of the first account, of the second and of the login itself, in this order.
    fn by_the_window(&self) -> Vec<bool> {
        [&self.first, &self.second, &self.own].map(|file| self.is_of_another(file)).to_vec()
    }

    /// What the gate of the tasks (`Disk`) makes of the same three Threads: the account of the folder, and where that account keeps its Threads. The store is the one that this thread named.
    fn by_the_gate(&self) -> Vec<bool> {
        let account = Disk.account("", "claude", &self.folder).expect("this Computer can say");
        let kept = Disk.kept("", "claude", &account).expect("Claude keeps its Threads in files");
        [&self.first, &self.second, &self.own].map(|file| kept.lies_with_another(file)).to_vec()
    }
}

impl Drop for Stand {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.top);
    }
}

/// The folder of an account is where that account's Threads lie, and the name of the folder is the account: what lies in it is its own while it is in use and another's once another account is.
#[test]
fn a_thread_in_the_folder_of_an_account_is_turned_away_once_another_account_is_in_use_and_not_before() {
    let stand = Stand::new("profile-folder", Some("first"));
    let _held = crate::testkit::accounts::accounts_dir_for_test(&stand.store);
    assert_eq!(Disk.account("", "claude", &stand.folder).as_deref(), Some("first"), "the account is the name of its folder");
    assert_eq!(stand.by_the_window(), vec![false, true, false], "the Thread of the account in use is its own, and the other account's is not");
    assert_eq!(stand.by_the_window(), stand.by_the_gate(), "the gate of the tasks says the same of the same folder");
    // A Thread deeper in the folder of an account is that account's. A folder that only begins as the account's name does is another account's.
    let deeper = accounts::profile_dir_in(&stand.store, Product::Claude, "first").join("projects").join("app").join("thread.jsonl");
    let alike = accounts::profile_dir_in(&stand.store, Product::Claude, "first-copy").join("thread.jsonl");
    assert!(!stand.is_of_another(&deeper), "deeper in the folder of the account in use");
    assert!(stand.is_of_another(&alike), "a folder whose name begins with the account's");
    // The person turns to the second account: what was the first's is another's now, and what is the second's is its own.
    stand.turn_to("second");
    assert_eq!(Disk.account("", "claude", &stand.folder).as_deref(), Some("second"));
    assert_eq!(stand.by_the_window(), vec![true, false, false]);
    assert_eq!(stand.by_the_window(), stand.by_the_gate());
    // And back to the first: the Thread that was turned away is its own again.
    stand.turn_to("first");
    assert_eq!(stand.by_the_window(), vec![false, true, false]);
}

/// The account in use is removed and the agent is on its own login again: the Threads of every account are another's, and the one that lies with no account is the login's own.
#[test]
fn when_the_agent_is_back_on_its_own_login_the_threads_of_the_accounts_are_turned_away_and_the_login_s_own_is_not() {
    let stand = Stand::new("back-to-the-login", Some("first"));
    let _held = crate::testkit::accounts::accounts_dir_for_test(&stand.store);
    assert_eq!(stand.by_the_window(), vec![false, true, false], "the first account is in use");
    stand.back_to_the_login("first");
    assert!(stand.second.is_file(), "the other account's Thread is still there: it is another's, and not one that is gone");
    assert_eq!(Disk.account("", "claude", &stand.folder).as_deref(), Some(""), "the login names no folder");
    // The Thread of the account that was left lies in its folder, there or not: it is no more the login's own than the other account's is.
    assert_eq!(stand.by_the_window(), vec![true, true, false]);
    assert_eq!(stand.by_the_window(), stand.by_the_gate(), "the gate of the tasks says the same of the same folder");
    // An account is turned to again: the same Threads are looked at from the account in use now.
    stand.turn_to("second");
    assert_eq!(stand.by_the_window(), vec![true, false, false]);
}

/// A Thread that lies with no account (the login's own, which the agent keeps anywhere but among the accounts) is nobody's to turn away, whichever account is in use and with none; and a project that was given an
/// account of its own and then had it taken away is on the account in use again.
#[test]
fn a_thread_that_lies_with_no_account_is_not_turned_away_whichever_account_is_in_use_or_none() {
    for in_use in [Some("first"), Some("second"), None] {
        let stand = Stand::new(&format!("no-account-{}", in_use.unwrap_or("none")), in_use);
        let _held = crate::testkit::accounts::accounts_dir_for_test(&stand.store);
        assert!(!stand.is_of_another(&stand.own), "{in_use:?}");
        // A record that tells no folder is asked of the account in use, and the login's own is still no other's.
        assert!(!is_of_another_account_in(&stand.store, Product::Claude, "", &stand.own, |_| false), "{in_use:?} and no folder");
        assert_eq!(stand.by_the_window(), stand.by_the_gate(), "{in_use:?}");
    }
    let stand = Stand::new("no-account-project", Some("second"));
    let _held = crate::testkit::accounts::accounts_dir_for_test(&stand.store);
    accounts::use_for_project_in(&stand.store, Product::Claude, &stand.folder, Some("first")).unwrap();
    assert_eq!(stand.by_the_window(), vec![false, true, false], "the project works on the first account, though the second is in use");
    assert_eq!(stand.by_the_window(), stand.by_the_gate(), "a project with an account of its own");
    accounts::use_for_project_in(&stand.store, Product::Claude, &stand.folder, None).unwrap();
    assert_eq!(stand.by_the_window(), vec![true, false, false], "the account was taken from the project: the one in use is its account again");
    assert_eq!(stand.by_the_window(), stand.by_the_gate());
}

#[test]
fn nothing_is_turned_away_where_the_person_set_the_folder_of_the_agent_or_the_agent_has_no_accounts_or_no_store_says_otherwise() {
    let stand = Stand::new("not-asked", Some("first"));
    let folder = stand.folder.to_string_lossy().into_owned();
    let asked = |product: Product, store: &Path, folder: &str, own: &dyn Fn(&str) -> bool| is_of_another_account_in(store, product, folder, &stand.second, own);
    assert!(asked(Product::Claude, &stand.store, &folder, &|_| false), "the second account's Thread while the first is in use");
    // What the person set is the folder of the agent whatever the store says: no account is another's.
    let set = accounts::env_var(Product::Claude).expect("Claude has a folder variable");
    assert!(!asked(Product::Claude, &stand.store, &folder, &|var| var == set));
    assert!(asked(Product::Claude, &stand.store, &folder, &|var| var != set), "another variable is not the agent's folder");
    // An agent that has no accounts is on none.
    assert!(!asked(Product::Antigravity, &stand.store, &folder, &|_| false));
    // A store that does not exist has no account that a Thread could lie with.
    assert!(!asked(Product::Claude, &stand.top.join("no-store"), &folder, &|_| false));
    // A record that tells no folder is asked of the account in use.
    assert!(asked(Product::Claude, &stand.store, "", &|_| false));
    assert!(!is_of_another_account_in(&stand.store, Product::Claude, "", &stand.first, |_| false));
}

/// The account that a row is pressed on is the one that its agent works on in the folder of its Thread, asked again once the door has answered (`AccountAtPress`): it is turned when the two are not the same, and not
/// when the account was turned and turned back. A task that only its record knows is asked in the folder of its Project, and the account of a Project that was given one of its own is that one whichever account is
/// in use. An agent that has no accounts has none that is turned, and one that Cursio has no Threads of has none to ask.
#[test]
fn the_account_that_a_pressed_row_stands_on_is_turned_once_its_agent_works_on_another_in_the_folder_of_its_thread() {
    let stand = Stand::new("pressed", Some("first"));
    let _held = crate::testkit::accounts::accounts_dir_for_test(&stand.store);
    let folder = stand.folder.to_string_lossy().into_owned();
    let row = hit("task-1", "sweep the cache", Part::Assignment);
    let thread = |product: Product| Hit { source: Source::Thread { product, id: "a1".to_string(), cwd: folder.clone(), title: "Sweep".to_string() }, ..row.clone() };
    let record = Hit { project: crate::task_find::hit::Place { root: folder.clone(), ..row.project.clone() }, ..row.clone() };
    let pressed = |row: &Hit| AccountAtPress::of(row).expect("the agent of the row has Threads that Cursio knows");
    let (by_thread, by_record) = (pressed(&thread(Product::Claude)), pressed(&record));
    assert!(!by_thread.turned() && !by_record.turned(), "nothing was turned since the rows were pressed");

    // The account in use is turned to the second: the Thread that the row names and the Thread of a task that only its record knows are both of the account that was left.
    stand.turn_to("second");
    assert!(by_thread.turned(), "a Thread that the row names");
    assert!(by_record.turned(), "a task that only its record knows");
    // The row that is pressed now is on the account in use, and the answer for the first press is still late.
    let on_the_second = pressed(&thread(Product::Claude));
    assert!(!on_the_second.turned());
    // Turned back before the door answered: the account is the one that the first row was pressed on, and not the one the second was.
    stand.turn_to("first");
    assert!(!by_thread.turned() && !by_record.turned(), "the account was turned and turned back");
    assert!(on_the_second.turned(), "the row that was pressed on the second account is the one that is late now");

    // A project that was given an account of its own is on that one whichever account is in use: turning the account in use does not turn it, and giving the project another does.
    accounts::use_for_project_in(&stand.store, Product::Claude, &stand.folder, Some("first")).unwrap();
    stand.turn_to("second");
    let of_the_project = pressed(&thread(Product::Claude));
    stand.turn_to("first");
    assert!(!of_the_project.turned(), "the account in use moved, and the account of the project did not");
    accounts::use_for_project_in(&stand.store, Product::Claude, &stand.folder, Some("second")).unwrap();
    assert!(of_the_project.turned(), "the project was given another account");
    accounts::use_for_project_in(&stand.store, Product::Claude, &stand.folder, None).unwrap();
    assert!(!of_the_project.turned(), "the project is on the account in use again, which is the one that it was pressed on");

    // An agent that has no accounts is on none, whatever is done to the store; one that Cursio has no Threads of has no account to ask, and its rows are not held to one.
    let without = pressed(&thread(Product::Antigravity));
    stand.turn_to("second");
    assert!(!without.turned());
    let stranger = Hit { executor: crate::task_find::hit::Executor { agent: "no-such-agent".to_string(), ..row.executor.clone() }, ..record.clone() };
    assert!(AccountAtPress::of(&stranger).is_none());
}
