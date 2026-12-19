//! The turn-on of a plugin, traced through the one supervisor that serves it: what an install leaves is off and approved by nobody; a turn-on that comes from an agent's pane is refused and writes nothing; a name that
//! is no plugin is refused with nothing written; a person's turn-on approves the files as they are and records the choice; code that is written again after that asks again while the choice stays; a turn-on that cannot
//! be written to the settings leaves the approvals as they were; a removal takes the approval and the choice away, so that a plugin that comes back under the name is off and approved by nobody, and a name that was left
//! in the settings is still no start without an approval; a host that is started again keeps what the person chose and turns nothing else on; a yes that says which folder the person was shown (`reviewed`, the pin
//! of the list) is held to that folder at every press, and a fresh look at the list is the way back. The plugins are Luau code: the host lists such a plugin as running and starts no program for it, so nothing runs here.

use super::*;
use crate::plugin_install::{InstallOptions, MAX_SINGLE_FILE_BYTES, MAX_TOTAL_BYTES, install_plugin};
use crate::plugin_proto::LUAU_SINCE;
use crate::testkit::scratch::Scratch;
use std::sync::atomic::{AtomicBool, Ordering};

/// A backend that keeps which plugins are on, forgets one when it is taken away, and says nothing to anybody. While `refuse` is set the settings file cannot be written: a turn-on or a turn-off says so.
#[derive(Default)]
struct Kept {
    on: Mutex<HashSet<String>>,
    refuse: AtomicBool,
}

impl HostBackend for Arc<Kept> {
    fn handle_call(&self, _plugin_id: &str, _call: HostCall) -> Result<Value, (String, String)> {
        Ok(json!({ "ok": true }))
    }
    fn broadcast_plugins(&self, _plugins: Vec<PluginSummary>) {}
    fn broadcast_toast(&self, _plugin: String, _level: String, _title: String, _sub: Option<String>) {}
    fn load_config(&self) -> (HashSet<String>, BTreeMap<String, PluginUserConfig>) {
        (self.on.lock().unwrap().clone(), BTreeMap::new())
    }
    fn set_enabled_in_config(&self, id: &str, on: bool) -> Result<(), String> {
        if self.refuse.load(Ordering::SeqCst) {
            return Err("the settings file cannot be written".to_string());
        }
        let mut all = self.on.lock().unwrap();
        if on {
            all.insert(id.to_string());
        } else {
            all.remove(id);
        }
        Ok(())
    }
    fn forget_in_config(&self, id: &str) -> Result<(), String> {
        self.on.lock().unwrap().remove(id);
        Ok(())
    }
    fn set_setting_in_config(&self, _id: &str, _key: &str, _value: &Value) -> Result<(), String> {
        Ok(())
    }
}

/// A supervisor on a thread of its own, over the folders of a test. It is stopped, and its thread joined, when this is dropped, a pass or a panic alike.
struct Live {
    host: Handle,
    kept: Arc<Kept>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl Live {
    fn start(root: &Path, plugins: &Path, data: &Path) -> Live {
        Live::start_with(root, plugins, data, HashSet::new())
    }

    /// The same, where the settings file already turns the plugins `on` on (a host that is started again reads what an earlier one left).
    fn start_with(root: &Path, plugins: &Path, data: &Path, on: HashSet<String>) -> Live {
        let kept = Arc::new(Kept { on: Mutex::new(on), ..Kept::default() });
        let setup = Setup {
            plugins_dir: plugins.to_path_buf(),
            data_dir: data.to_path_buf(),
            sock_path: root.join("c.sock"),
            machine: None,
            safe_mode: false,
            budgets: Budgets::default(),
            backend: Box::new(Arc::clone(&kept)),
        };
        let (tx, rx) = mpsc::channel();
        let tx_loop = tx.clone();
        let checkers = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let counting = Arc::clone(&checkers);
        let thread = std::thread::spawn(move || run_supervisor(setup, rx, tx_loop, counting));
        Live { host: Handle { tx, checkers }, kept, thread: Some(thread) }
    }

    /// The plugin as the host lists it now (the host looks at the folders when it is asked).
    fn listed(&self, id: &str) -> Option<PluginSummary> {
        let asked = Instant::now();
        loop {
            if let Some(list) = self.host.try_list_within(crate::testkit::slack_for(Duration::from_secs(10))) {
                return list.into_iter().find(|summary| summary.id == id);
            }
            assert!(asked.elapsed() < crate::testkit::slack_for(Duration::from_secs(60)), "the host did not answer");
        }
    }
}

impl Drop for Live {
    fn drop(&mut self) {
        self.host.shutdown();
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

fn luau_source(root: &Path, id: &str, code: &str) -> PathBuf {
    let dir = root.join("src").join(id);
    std::fs::create_dir_all(&dir).unwrap();
    let manifest = format!("id = \"{id}\"\nname = \"Luau {id}\"\nversion = \"0.1.0\"\ndescription = \"Luau code for a test\"\nkind = \"luau\"\nengines = {{ cursio = \"{LUAU_SINCE}\" }}\n");
    std::fs::write(dir.join("plugin.toml"), manifest).unwrap();
    std::fs::write(dir.join("init.luau"), code).unwrap();
    dir
}

fn install(source: &Path, plugins: &Path, data: &Path) {
    let opts = InstallOptions {
        plugins_dir: plugins.to_path_buf(),
        data_dir: data.to_path_buf(),
        catalogs: Vec::new(),
        from_pane: false,
        max_total_bytes: MAX_TOTAL_BYTES,
        max_file_bytes: MAX_SINGLE_FILE_BYTES,
        git_timeout: Duration::from_secs(30),
        budgets: Budgets::default(),
    };
    install_plugin(&source.to_string_lossy(), None, false, &opts).expect("a folder of Luau code installs");
}

/// Whether the host lets the plugin through: neither off nor asking for an approval (a build without the Luau engine says `failed` for code that it lets through, and a build with it says `running`).
fn let_through(summary: &PluginSummary) -> bool {
    !matches!(summary.status, PluginStatus::Off | PluginStatus::NeedsApproval)
}

#[test]
fn a_plugin_that_was_just_installed_is_turned_on_by_a_person_only_and_asks_again_when_its_code_changes() {
    let scratch = Scratch::new("activation-live");
    let root = scratch.create().to_path_buf();
    let (plugins, data) = (root.join("plugins"), root.join("data"));
    install(&luau_source(&root, "code", "return 1"), &plugins, &data);
    let live = Live::start(&root, &plugins, &data);

    let code = live.listed("code").expect("what was installed is listed");
    assert_eq!((code.status, code.enabled, code.approved), (PluginStatus::Off, false, false), "an install leaves it off and approved by nobody");
    assert!(!ApprovalStore::path(&data).exists() && live.kept.on.lock().unwrap().is_empty(), "and wrote no approval and no choice");

    // An agent's pane may not turn a plugin on: the handle says no, and so does the supervisor when it is asked by the message itself.
    assert!(live.host.set_enabled("code", true, true, "cli").unwrap_err().contains("agent pane"));
    let (reply, answer) = mpsc::channel();
    live.host.tx.send(ControlMsg::SetEnabled { id: "code".into(), enabled: true, from_pane: true, via: "cli".into(), reviewed: None, reply }).unwrap();
    let refused = answer.recv_timeout(crate::testkit::slack_for(Duration::from_secs(10))).expect("the supervisor answers").unwrap_err();
    assert!(refused.contains("agent pane"), "{refused}");
    // A name that is no plugin is refused, whoever asks.
    assert!(live.host.set_enabled("ghost", true, false, "cli").unwrap_err().contains("no plugin is called `ghost`"));
    assert!(!ApprovalStore::path(&data).exists() && live.kept.on.lock().unwrap().is_empty(), "nothing was approved or chosen by any of the three");

    // A person's turn-on approves the files as they are, with the way it came, and writes the choice.
    live.host.set_enabled("code", true, false, "cli").expect("a person turns it on");
    let code = live.listed("code").unwrap();
    assert!(code.enabled && code.approved && let_through(&code), "{:?}", code.status);
    let record = ApprovalStore::load(&data).plugins["code"].clone();
    assert_eq!(record.via, "cli");
    assert!(record.run_sha256.is_some(), "the code that was there is pinned at once");
    assert!(live.kept.on.lock().unwrap().contains("code"));

    // Code that is written again is code that nobody approved: the choice stays and the approval does not follow it.
    std::fs::write(plugins.join("code").join("init.luau"), "return 2 -- written again").unwrap();
    let code = live.listed("code").unwrap();
    assert_eq!((code.status, code.enabled, code.approved), (PluginStatus::NeedsApproval, true, false));
    assert_eq!(ApprovalStore::load(&data).plugins["code"], record, "the record is the person's and is not written by an edit");
    live.host.set_enabled("code", false, false, "cli").expect("a person turns it off");
    let code = live.listed("code").unwrap();
    assert_eq!((code.status, code.enabled), (PluginStatus::Off, false));
    assert!(live.kept.on.lock().unwrap().is_empty());
}

#[test]
fn a_plugin_that_was_removed_comes_back_off_and_approved_by_nobody_even_where_its_name_was_left_in_the_settings() {
    let scratch = Scratch::new("activation-live-removed");
    let root = scratch.create().to_path_buf();
    let (plugins, data) = (root.join("plugins"), root.join("data"));
    let source = luau_source(&root, "code", "return 1");
    install(&source, &plugins, &data);
    let live = Live::start(&root, &plugins, &data);
    live.host.set_enabled("code", true, false, "cli").expect("a person turns it on");
    assert!(let_through(&live.listed("code").unwrap()));

    live.host.remove("code", false).expect("a person removes it");
    assert!(live.listed("code").is_none(), "it is gone from the list");
    assert!(!ApprovalStore::load(&data).plugins.contains_key("code") && live.kept.on.lock().unwrap().is_empty(), "and its approval and its choice with it");

    // The same code comes back from the same place: it is a new plugin.
    install(&source, &plugins, &data);
    let code = live.listed("code").expect("it is listed again");
    assert_eq!((code.status, code.enabled, code.approved), (PluginStatus::Off, false, false));

    // A name that a settings file kept (a hand-written line, or a file from another computer) turns on nothing that nobody approved.
    live.kept.on.lock().unwrap().insert("code".to_string());
    let code = live.listed("code").unwrap();
    assert_eq!((code.status, code.enabled, code.approved), (PluginStatus::NeedsApproval, true, false));
}

#[test]
fn a_host_that_is_started_again_keeps_what_the_person_chose_and_turns_nothing_else_on() {
    let scratch = Scratch::new("activation-live-restart");
    let root = scratch.create().to_path_buf();
    let (plugins, data) = (root.join("plugins"), root.join("data"));
    for (id, code) in [("chosen", "return 1"), ("waiting", "return 2"), ("undone", "return 3")] {
        install(&luau_source(&root, id, code), &plugins, &data);
    }
    let on = {
        let first = Live::start(&root, &plugins, &data);
        first.host.set_enabled("chosen", true, false, "cli").expect("a person turns it on");
        first.host.set_enabled("undone", true, false, "cli").expect("and another");
        first.host.set_enabled("undone", false, false, "cli").expect("and takes it back");
        let on = first.kept.on.lock().unwrap().clone();
        on
    };
    assert_eq!(on, HashSet::from(["chosen".to_string()]), "what the first host left in the settings");

    let second = Live::start_with(&root, &plugins, &data, on);
    let chosen = second.listed("chosen").unwrap();
    assert!(chosen.enabled && chosen.approved && let_through(&chosen), "the choice and the approval are as they were left: {:?}", chosen.status);
    for id in ["waiting", "undone"] {
        let other = second.listed(id).unwrap();
        assert_eq!((other.status, other.enabled), (PluginStatus::Off, false), "{id} was not turned on, and a restart does not do it");
    }
    assert!(!second.listed("waiting").unwrap().approved, "nothing approved a plugin that nobody turned on");
}

#[test]
fn a_turn_on_that_cannot_be_written_down_leaves_the_approvals_as_they_were() {
    let scratch = Scratch::new("activation-live-refused-write");
    let root = scratch.create().to_path_buf();
    let (plugins, data) = (root.join("plugins"), root.join("data"));
    install(&luau_source(&root, "code", "return 1"), &plugins, &data);
    let live = Live::start(&root, &plugins, &data);

    // Nothing was approved before: the turn-on is refused in words, and nothing is approved after it, in the table that the host holds or on the disk.
    live.kept.refuse.store(true, Ordering::SeqCst);
    let why = live.host.set_enabled("code", true, false, "cli").unwrap_err();
    assert_eq!(why, "the settings file cannot be written");
    assert!(!ApprovalStore::load(&data).plugins.contains_key("code"), "the disk");
    let code = live.listed("code").unwrap();
    assert_eq!((code.status, code.enabled, code.approved), (PluginStatus::Off, false, false), "a turn-on that was refused is not one");

    // The same turn-on, when the settings can be written, is the person's word.
    live.kept.refuse.store(false, Ordering::SeqCst);
    live.host.set_enabled("code", true, false, "cli").expect("a person turns it on");
    let record = ApprovalStore::load(&data).plugins["code"].clone();
    assert!(live.listed("code").unwrap().approved);

    // Code that was written again asks again. A turn-on that asks and cannot be written down leaves the approval of the code that the person did approve as the only one.
    std::fs::write(plugins.join("code").join("init.luau"), "return 2").unwrap();
    live.kept.refuse.store(true, Ordering::SeqCst);
    live.host.set_enabled("code", true, false, "cli").unwrap_err();
    assert_eq!(ApprovalStore::load(&data).plugins["code"], record, "the disk");
    let code = live.listed("code").unwrap();
    assert_eq!((code.status, code.approved), (PluginStatus::NeedsApproval, false), "the table that the host holds");
}

#[test]
fn a_window_turns_on_a_plugin_as_it_was_listed_and_not_one_that_was_written_again_since() {
    let scratch = Scratch::new("activation-live-window");
    let root = scratch.create().to_path_buf();
    let (plugins, data) = (root.join("plugins"), root.join("data"));
    install(&luau_source(&root, "code", "return 1"), &plugins, &data);
    let live = Live::start(&root, &plugins, &data);
    let listed = live.listed("code").expect("what was installed is listed");
    assert_eq!((listed.status, listed.enabled, listed.approved), (PluginStatus::Off, false, false));

    // The window asked the person on that list, and the code was written again before the yes came: the yes is not for this code, so nothing is approved and nothing is chosen.
    std::fs::write(plugins.join("code").join("init.luau"), "return 2 -- written again").unwrap();
    let why = live.host.set_enabled("code", true, false, "window").unwrap_err();
    assert!(why.contains("`code` changed since you looked at it") && why.contains("was not turned on"), "{why}");
    assert!(!ApprovalStore::path(&data).exists() && live.kept.on.lock().unwrap().is_empty(), "nothing was approved and nothing was chosen");
    let told = live.listed("code").unwrap();
    assert_eq!((told.status, told.enabled, told.approved), (PluginStatus::Off, false, false), "the plugin is where it was, and the host has looked at it again");

    // The person is asked on what is listed now, and that yes is for it: the code that is there is what is pinned.
    live.host.set_enabled("code", true, false, "window").expect("a yes for what the host lists now is a turn-on");
    let record = ApprovalStore::load(&data).plugins["code"].clone();
    assert_eq!(record.via, "window");
    assert!(record.run_sha256.is_some(), "the code that was there is pinned at once");
    assert!(live.kept.on.lock().unwrap().contains("code"));
}

#[test]
fn the_list_carries_a_pin_of_the_manifest_and_the_code_that_changes_when_the_code_does_and_nothing_else_the_list_says_does() {
    let scratch = Scratch::new("activation-live-pin");
    let root = scratch.create().to_path_buf();
    let (plugins, data) = (root.join("plugins"), root.join("data"));
    install(&luau_source(&root, "code", "return 1"), &plugins, &data);
    let live = Live::start(&root, &plugins, &data);

    let before = live.listed("code").expect("what was installed is listed");
    let pin = before.pin.clone().expect("a folder whose manifest was read has a pin");
    assert_eq!(live.listed("code").unwrap().pin.as_deref(), Some(pin.as_str()), "a look at a folder that was left alone says the same");
    assert_eq!(discover_one("code", &plugins.join("code")).pin().as_deref(), Some(pin.as_str()), "the command line reads the same word from the same folder");

    // Code that is written again with a manifest that is as it was: every word that a card shows is the same, and the pin is the one thing in the list that says the code is not.
    std::fs::write(plugins.join("code").join("init.luau"), "return 2 -- written again").unwrap();
    let after = live.listed("code").expect("it is listed");
    assert_ne!(after.pin, before.pin, "the code is not the code that was read");
    let without_pin = |mut summary: PluginSummary| {
        summary.pin = None;
        summary
    };
    assert_eq!(without_pin(after), without_pin(before), "nothing else of the list is different, so a window cannot tell it of itself");
}

#[test]
fn a_yes_for_the_code_that_was_read_is_refused_for_code_written_again_at_every_press_and_a_fresh_look_is_the_way_back() {
    let scratch = Scratch::new("activation-live-pinned");
    let root = scratch.create().to_path_buf();
    let (plugins, data) = (root.join("plugins"), root.join("data"));
    install(&luau_source(&root, "code", "return 1"), &plugins, &data);
    let live = Live::start(&root, &plugins, &data);
    let read = live.listed("code").expect("what was installed is listed").pin.expect("with a pin");

    // The card was read, and the code was written again before the yes came.
    std::fs::write(plugins.join("code").join("init.luau"), "return 2 -- written again").unwrap();

    // Every refusal makes the host look at the folder again, so what the host last listed is the new code from the first press on. A yes that is held to that is the host's own look and not the person's, and its
    // second press would turn on code that nobody read: this one is held to what was read, and is refused at every press.
    for press in 1..=3 {
        let why = live.host.set_enabled_reviewed("code", true, false, "window", Some(&read)).unwrap_err();
        assert!(why.contains("`code` changed since you looked at it") && why.contains("was not turned on"), "press {press}: {why}");
        assert_eq!(refused_for(&why), Some("code"), "a window reads the plugin back from the words, and puts its card up again");
        assert!(!ApprovalStore::path(&data).exists() && live.kept.on.lock().unwrap().is_empty(), "press {press}: nothing was approved and nothing was chosen");
    }
    let told = live.listed("code").unwrap();
    assert_eq!((told.status, told.enabled, told.approved), (PluginStatus::Off, false, false), "the plugin is where it was");

    // The way back is a fresh look: the card is made again from the list as it is now, and a yes with the pin that it has is for the code that is there, which is what is pinned.
    let now = told.pin.clone().expect("the list carries the pin of what is there now");
    assert_ne!(now, read, "the card that is read again is of the new code");
    live.host.set_enabled_reviewed("code", true, false, "window", Some(&now)).expect("a yes for what was read is a turn-on");
    let record = ApprovalStore::load(&data).plugins["code"].clone();
    assert_eq!(record.via, "window");
    assert_eq!(record.run_sha256, discover_one("code", &plugins.join("code")).run_sha256, "what is pinned is the code that the person was shown");
    assert!(live.kept.on.lock().unwrap().contains("code"));
    let code = live.listed("code").unwrap();
    assert!(code.enabled && code.approved && let_through(&code), "{:?}", code.status);
}

#[test]
fn a_yes_for_the_folder_that_is_still_there_is_a_turn_on_whatever_the_host_looked_at_since_and_the_command_line_is_held_by_what_it_read() {
    let scratch = Scratch::new("activation-live-pin-kept");
    let root = scratch.create().to_path_buf();
    let (plugins, data) = (root.join("plugins"), root.join("data"));
    install(&luau_source(&root, "code", "return 1"), &plugins, &data);
    install(&luau_source(&root, "second", "return 1"), &plugins, &data);
    let live = Live::start(&root, &plugins, &data);

    // The host looked at the folders again after the card was made (every question for the list is a look), and the code is as it was: the yes is not refused for what the host did.
    let read = live.listed("code").expect("listed").pin.expect("with a pin");
    let _ = live.listed("second");
    live.host.set_enabled_reviewed("code", true, false, "window", Some(&read)).expect("the folder is as the card showed it");
    assert!(live.kept.on.lock().unwrap().contains("code"));

    // The command line reads the folder itself and says what it read: the host looks at the folder later than the command line did, and holds the turn-on to what was read.
    let read = discover_one("second", &plugins.join("second"));
    std::fs::write(plugins.join("second").join("init.luau"), "return 2 -- written again").unwrap();
    let why = live.host.set_enabled_reviewed("second", true, false, "cli", read.pin().as_deref()).unwrap_err();
    assert_eq!(refused_for(&why), Some("second"), "{why}");
    assert!(!ApprovalStore::load(&data).plugins.contains_key("second") && !live.kept.on.lock().unwrap().contains("second"), "nothing was approved and nothing was chosen");
    let again = discover_one("second", &plugins.join("second"));
    live.host.set_enabled_reviewed("second", true, false, "cli", again.pin().as_deref()).expect("what it reads again is what it turns on");
    assert!(live.kept.on.lock().unwrap().contains("second"));
}
