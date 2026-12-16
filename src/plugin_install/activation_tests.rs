//! What an install turns on, what an update leaves of the person's choices, and what a new plugin must not inherit. A plugin runs when two things hold: its id is on in the settings file, and the approval on record is of the
//! files that are there. An install opens neither; an update writes neither; and a plugin put where an earlier one of the same id stood does not find that one's turn-on in them. The sources are folders of the test's own:
//! no git is run and no program is started. The host is asked what it would do (`Engine::sync` answers with effects and starts nothing itself), and a start is the effect that these tests look for.

use super::*;
use crate::plugin_host::{ApprovalStore, Engine, EngineEffect};
use crate::plugin_proto::{LUAU_SINCE, PluginStatus};
use crate::testkit::scratch::Scratch;
use std::collections::{BTreeMap, HashSet};
use std::time::Instant;

fn options(root: &Path) -> InstallOptions {
    InstallOptions {
        plugins_dir: root.join("config_plugins"),
        data_dir: root.join("data"),
        catalogs: Vec::new(),
        from_pane: false,
        max_total_bytes: MAX_TOTAL_BYTES,
        max_file_bytes: MAX_SINGLE_FILE_BYTES,
        git_timeout: Duration::from_secs(30),
        budgets: Budgets::default(),
    }
}

/// A folder `<root>/src/<id>` of Luau code.
fn luau_source(root: &Path, id: &str, code: &str) -> PathBuf {
    let dir = root.join("src").join(id);
    fs::create_dir_all(&dir).unwrap();
    let manifest = format!("id = \"{id}\"\nname = \"Luau {id}\"\nversion = \"0.1.0\"\ndescription = \"Luau code for a test\"\nkind = \"luau\"\nengines = {{ cursio = \"{LUAU_SINCE}\" }}\n");
    fs::write(dir.join("plugin.toml"), manifest).unwrap();
    fs::write(dir.join("init.luau"), code).unwrap();
    dir
}

/// The text of the manifest of a plugin that is a program, at `version`.
fn program_manifest(id: &str, version: &str) -> String {
    format!("id = \"{id}\"\nname = \"Script {id}\"\nversion = \"{version}\"\ndescription = \"A program for a test\"\nprotocol = 1\nrun = [\"sh\", \"run.sh\"]\n")
}

/// A folder `<root>/src/<id>` of a plugin that is a program: `sh run.sh`, which no test runs.
fn program_source(root: &Path, id: &str, script: &str) -> PathBuf {
    let dir = root.join("src").join(id);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("plugin.toml"), program_manifest(id, "0.1.0")).unwrap();
    fs::write(dir.join("run.sh"), script).unwrap();
    dir
}

fn install(source: &Path, opts: &InstallOptions) -> InstallOutcome {
    install_plugin(&source.to_string_lossy(), None, false, opts).expect("a folder of the test installs")
}

/// What a host that finds the folders of `opts`, with the ids `on` turned on in the settings file and `approvals` on record, makes of every plugin, and what it would do about them.
fn host_looks(opts: &InstallOptions, on: &[&str], approvals: &ApprovalStore) -> (Engine, Vec<EngineEffect>) {
    let mut engine = Engine::new(Budgets::default(), opts.data_dir.clone(), None, false);
    let on: HashSet<String> = on.iter().map(|one| one.to_string()).collect();
    let effects = engine.sync(plugin_host::discover_plugins(&opts.plugins_dir), &on, approvals, &BTreeMap::new(), Instant::now());
    (engine, effects)
}

/// The status that the host gives the plugin `id`.
fn status_of(engine: &Engine, id: &str) -> PluginStatus {
    engine.summaries().into_iter().find(|summary| summary.id == id).unwrap_or_else(|| panic!("{id} is not in the list")).status
}

/// `host_looks` at one plugin: its status, and whether the host would start a program for it (or build one to start it).
fn view(opts: &InstallOptions, on: &[&str], approvals: &ApprovalStore, id: &str) -> (PluginStatus, bool) {
    let (engine, effects) = host_looks(opts, on, approvals);
    (status_of(&engine, id), starts(&effects, id))
}

/// Whether the effects hold a start of a program of the plugin `id`, or a build that is for starting it.
fn starts(effects: &[EngineEffect], id: &str) -> bool {
    effects.iter().any(|effect| matches!(effect, EngineEffect::Spawn { id: of, .. } | EngineEffect::BuildAndStart { id: of, .. } if of == id))
}

/// The person's own turning on, as the host does it: the approval of the files as they are, pinned with the manifest at once. Written to the file, and returned as it was read back.
fn approve(opts: &InstallOptions, id: &str) -> ApprovalStore {
    let found = plugin_host::discover_one(id, &opts.plugins_dir.join(id));
    let sha = found.manifest_sha256.clone().expect("a manifest that reads has a hash");
    let mut approvals = ApprovalStore::load(&opts.data_dir);
    approvals.approve(id, &sha, "test", 1);
    approvals.look_at_files(id, Some(&sha), found.run_sha256.as_deref());
    approvals.save(&opts.data_dir).unwrap();
    ApprovalStore::load(&opts.data_dir)
}

#[test]
fn an_install_approves_nothing_turns_nothing_on_and_the_host_starts_nothing_until_the_person_does() {
    let scratch = Scratch::new("activation-fresh");
    let root = scratch.create().to_path_buf();
    let opts = options(&root);
    install(&luau_source(&root, "code", "return 1"), &opts);
    install(&program_source(&root, "script", "#!/bin/sh\nexit 0\n"), &opts);
    // A folder that a person put in the plugins' folder with their own hands is no more on than one that an install put there.
    let dropped = program_source(&root, "dropped", "#!/bin/sh\nexit 0\n");
    copy_tree_preserving_symlinks(&dropped, &opts.plugins_dir.join("dropped")).unwrap();

    assert!(!ApprovalStore::path(&opts.data_dir).exists(), "an install writes no approval, not even an empty table");
    let approvals = ApprovalStore::load(&opts.data_dir);
    for id in ["code", "script", "dropped"] {
        let (status, started) = view(&opts, &[], &approvals, id);
        assert_eq!(status, PluginStatus::Off, "{id} is off until it is turned on");
        assert!(!started, "{id}: nothing starts for a plugin that is off");
        // The settings file alone is one lock: a name in `enabled` that nobody approved is no start either.
        let (status, started) = view(&opts, &[id], &approvals, id);
        assert_eq!(status, PluginStatus::NeedsApproval, "{id}: on in the file and approved by nobody");
        assert!(!started, "{id}");
    }

    // The person's own turning on is what opens the second lock, for that plugin and no other.
    let approvals = approve(&opts, "script");
    let (status, started) = view(&opts, &["script"], &approvals, "script");
    if cfg!(unix) {
        assert!(status == PluginStatus::Running && started, "a program that is approved and on starts: {status:?}");
    }
    for id in ["code", "dropped"] {
        let (status, started) = view(&opts, &[id], &approvals, id);
        assert_eq!(status, PluginStatus::NeedsApproval, "{id} is not approved by the approval of another plugin");
        assert!(!started, "{id}");
    }
    let (status, _) = view(&opts, &[], &approvals, "script");
    assert_eq!(status, PluginStatus::Off, "an approval with no turn-on in the file is off");
    let approvals = approve(&opts, "code");
    let (status, started) = view(&opts, &["code"], &approvals, "code");
    assert!(!matches!(status, PluginStatus::Off | PluginStatus::NeedsApproval), "Luau code that is approved and on is let through: {status:?}");
    assert!(!started, "and it starts no program");
}

#[cfg(unix)]
#[test]
fn an_install_that_is_refused_leaves_the_approval_of_the_plugin_that_is_there() {
    let scratch = Scratch::new("activation-refused");
    let root = scratch.create().to_path_buf();
    let opts = options(&root);
    let source = program_source(&root, "script", "#!/bin/sh\nexit 0\n");
    install(&source, &opts);
    approve(&opts, "script");
    let before = fs::read(ApprovalStore::path(&opts.data_dir)).unwrap();

    let err = install_plugin(&source.to_string_lossy(), None, false, &opts).expect_err("the id is taken");
    assert_eq!(err, "script is already installed");
    assert_eq!(fs::read(ApprovalStore::path(&opts.data_dir)).unwrap(), before, "a refusal writes nothing to the approvals");
    let (status, started) = view(&opts, &["script"], &ApprovalStore::load(&opts.data_dir), "script");
    assert!(status == PluginStatus::Running && started, "the plugin that was there is as the person left it: {status:?}");
}

#[cfg(unix)]
#[test]
fn a_plugin_put_where_one_was_taken_away_does_not_inherit_its_approval_by_hand_or_by_the_command() {
    for by_the_command in [false, true] {
        let scratch = Scratch::new("activation-stale");
        let root = scratch.create().to_path_buf();
        let opts = options(&root);
        let source = program_source(&root, "script", "#!/bin/sh\nexit 0\n");
        install(&source, &opts);
        install(&program_source(&root, "keeper", "#!/bin/sh\nexit 0\n"), &opts);
        approve(&opts, "script");
        let approvals = approve(&opts, "keeper");
        let (status, started) = view(&opts, &["script", "keeper"], &approvals, "script");
        assert!(status == PluginStatus::Running && started, "the setup is a plugin that the person turned on");

        if by_the_command {
            // What `cursio plugin remove` does to the files: the approval, the data, the snapshots and the folder.
            let mut table = ApprovalStore::load(&opts.data_dir);
            plugin_host::remove::remove_files(&opts.plugins_dir, &opts.data_dir, "script", &mut table).unwrap();
        } else {
            // The person takes the folder away with their own hands, so that nothing forgets what they chose.
            fs::remove_dir_all(opts.plugins_dir.join("script")).unwrap();
        }
        // The same files come back from the same place.
        install(&source, &opts);

        let approvals = ApprovalStore::load(&opts.data_dir);
        assert!(!approvals.plugins.contains_key("script"), "the approval was of the plugin that is gone (by the command: {by_the_command})");
        assert!(approvals.plugins.contains_key("keeper"), "the approval of another plugin is not touched");
        let (status, started) = view(&opts, &["script", "keeper"], &approvals, "script");
        assert_eq!(status, PluginStatus::NeedsApproval, "the same files are a new plugin: it asks again (by the command: {by_the_command})");
        assert!(!started);
        let (status, started) = view(&opts, &["script", "keeper"], &approvals, "keeper");
        assert!(status == PluginStatus::Running && started, "{status:?}");
    }
}

#[test]
fn an_approval_that_an_earlier_plugin_left_goes_with_its_turn_on_and_what_the_person_wrote_stays() {
    let scratch = Scratch::new("activation-settings");
    let root = scratch.create().to_path_buf();
    let (file, data) = (root.join("config.toml"), root.join("data"));
    // `script` and `other` were approved; `synced` is named by a file that came from another computer, and nobody approved it here.
    let text = "# my own words\ntheme = \"light\"\n\n[plugins]\nenabled = [\"script\", \"other\", \"synced\"]\ndisabled = [\"old\"]\n\n[plugin.script]\nenv = [\"GITHUB_TOKEN\"]\nwatch = true\n\n[plugin.other]\nenv = [\"LINEAR_API_KEY\"]\n";
    fs::write(&file, text).unwrap();
    let mut approvals = ApprovalStore::default();
    approvals.approve("script", "sha-of-script", "test", 1);
    approvals.approve("other", "sha-of-other", "test", 1);
    approvals.save(&data).unwrap();

    forget_earlier_turn_on(Some(&file), &data, "script").unwrap();

    let after = fs::read_to_string(&file).unwrap();
    let read = Config::parse(&after).unwrap();
    assert_eq!(read.plugins.enabled, ["other", "synced"], "only the id of the new plugin is taken out of the list: {after}");
    assert_eq!(read.plugin["script"].env, ["GITHUB_TOKEN"], "what the person wrote of it, and its `watch`, stay: {after}");
    assert!(read.plugin["script"].watch);
    assert_eq!(read.plugin["other"].env, ["LINEAR_API_KEY"], "another plugin's table is as it was");
    assert_eq!(read.plugins.disabled, ["old"]);
    assert!(after.starts_with("# my own words\ntheme = \"light\""), "the person's own words stay: {after}");
    let kept = ApprovalStore::load(&data);
    assert!(!kept.plugins.contains_key("script") && kept.plugins.contains_key("other"), "{:?}", kept.plugins);

    // With no approval to drop there is nothing to tidy: a name that the file has, and that nobody approved, stays as it is, and so does the file. Nor is a file made.
    let once = fs::read(&file).unwrap();
    for id in ["script", "synced"] {
        forget_earlier_turn_on(Some(&file), &data, id).unwrap();
        assert_eq!(fs::read(&file).unwrap(), once, "{id}");
    }
    let mut approvals = ApprovalStore::load(&data);
    approvals.approve("ghost", "sha-of-ghost", "test", 1);
    approvals.save(&data).unwrap();
    let none = root.join("none.toml");
    forget_earlier_turn_on(Some(&none), &data, "ghost").unwrap();
    assert!(!none.exists(), "no settings file is made to tidy a list that is not there");
    assert!(!ApprovalStore::load(&data).plugins.contains_key("ghost"));
}

#[test]
fn a_settings_file_that_names_the_plugin_and_cannot_be_changed_stops_the_install_and_one_that_does_not_is_not_read() {
    let scratch = Scratch::new("activation-unreadable");
    let root = scratch.create().to_path_buf();
    let (file, data) = (root.join("config.toml"), root.join("data"));
    let mut approvals = ApprovalStore::default();
    approvals.approve("script", "sha-of-script", "test", 1);
    approvals.save(&data).unwrap();

    // A file that is half typed, and says nothing of the plugin, stops the install of no plugin.
    let half = "[plugins\nenabled = [\"other\"\n";
    fs::write(&file, half).unwrap();
    forget_earlier_turn_on(Some(&file), &data, "script").expect("a file that does not name the plugin is not read");
    assert_eq!(fs::read_to_string(&file).unwrap(), half);
    assert!(!ApprovalStore::load(&data).plugins.contains_key("script"), "the approval was dropped all the same");

    // One that names it and cannot be changed is a refusal in words: the host that runs holds the earlier approval, and only the list keeps the new plugin from starting on it.
    approvals.save(&data).unwrap();
    let named = "[plugins\nenabled = [\"script\"\n";
    fs::write(&file, named).unwrap();
    let err = forget_earlier_turn_on(Some(&file), &data, "script").expect_err("the file names the plugin and cannot be changed");
    assert!(err.starts_with("could not turn off the earlier script in the settings file, so it was not installed"), "{err}");
    assert_eq!(fs::read_to_string(&file).unwrap(), named);
}

#[test]
fn a_plugin_that_comes_with_the_app_keeps_its_settings_and_its_off_but_loses_a_stale_approval() {
    let scratch = Scratch::new("activation-included");
    let root = scratch.create().to_path_buf();
    let (file, data) = (root.join("config.toml"), root.join("data"));
    let text = "[plugins]\ndisabled = [\"scenes\"]\n\n[plugin.scenes]\nmotion = \"calm\"\n";
    fs::write(&file, text).unwrap();
    let mut approvals = ApprovalStore::default();
    approvals.approve("scenes", "sha-of-an-earlier-folder", "test", 1);
    approvals.save(&data).unwrap();
    // The app has a plugin of that name.
    let app = root.join("app");
    fs::create_dir_all(app.join("scenes")).unwrap();
    fs::write(app.join("scenes").join("plugin.toml"), "id = \"scenes\"\n").unwrap();

    forget_earlier_turn_on_beside(Some(&file), &data, "scenes", Some(&app)).unwrap();

    assert_eq!(fs::read_to_string(&file).unwrap(), text, "the person's choices about the app's own plugin are theirs");
    assert!(!ApprovalStore::load(&data).plugins.contains_key("scenes"), "an approval of an earlier folder of that name is not kept");
}

#[test]
fn the_settings_file_of_an_install_is_this_computers_only_where_the_folders_are_its_own() {
    let scratch = Scratch::new("activation-pairing");
    let root = scratch.create().to_path_buf();
    let mut opts = options(&root);
    assert_eq!(live_config_file(&opts), None, "the folders of a test have no settings file of their own to forget in");
    opts.plugins_dir = config::plugins_dir();
    assert_eq!(live_config_file(&opts), Some(config::config_path()), "this computer's plugins go with this computer's settings");
}

#[cfg(unix)]
#[test]
fn an_update_writes_no_choice_and_the_host_asks_again_only_for_what_the_update_changed() {
    let scratch = Scratch::new("activation-update");
    let root = scratch.create().to_path_buf();
    let opts = options(&root);
    // `off` was never turned on; `declined` was turned on once and then off, so its approval is still on record; `steady`, `moved` and `bumped` are on and approved.
    // The update writes the program of `off` and `moved` again, and the manifest of `bumped`.
    let sources: Vec<(&str, PathBuf)> =
        ["off", "declined", "steady", "moved", "bumped"].iter().map(|id| (*id, program_source(&root, id, "#!/bin/sh\necho one\n"))).collect();
    for (_, source) in &sources {
        install(source, &opts);
    }
    approve(&opts, "declined");
    approve(&opts, "steady");
    approve(&opts, "moved");
    let approvals = approve(&opts, "bumped");
    let on = ["steady", "moved", "bumped"];
    let before = approvals.plugins.clone();
    for id in on {
        assert!(view(&opts, &on, &approvals, id).1, "{id}: the setup is a plugin that the person turned on");
    }
    for id in ["off", "moved"] {
        fs::write(root.join("src").join(id).join("run.sh"), "#!/bin/sh\necho two\n").unwrap();
    }
    fs::write(root.join("src/bumped/plugin.toml"), format!("{}# written again\n", program_manifest("bumped", "0.2.0"))).unwrap();

    let said: BTreeMap<&str, (bool, bool)> = sources
        .iter()
        .map(|(id, _)| {
            let out = update_plugin(id, &opts).unwrap_or_else(|why| panic!("{id}: {why}"));
            (*id, (out.manifest_changed, out.program_changed))
        })
        .collect();
    assert_eq!(
        said,
        BTreeMap::from([("off", (false, true)), ("declined", (false, false)), ("steady", (false, false)), ("moved", (false, true)), ("bumped", (true, false))])
    );

    let approvals = ApprovalStore::load(&opts.data_dir);
    assert_eq!(approvals.plugins, before, "an update approves nothing and takes nothing away: the table is as the person left it");
    let (engine, effects) = host_looks(&opts, &on, &approvals);
    assert_eq!(status_of(&engine, "off"), PluginStatus::Off, "a plugin that was off is off after its update, and nothing asks about it");
    assert!(!starts(&effects, "off"));
    // A turn-off is a choice too: the approval that is still good does not turn the plugin back on, and an update that changed nothing of it does not either.
    assert_eq!(status_of(&engine, "declined"), PluginStatus::Off, "a plugin that the person turned off stays off through an update");
    assert!(!starts(&effects, "declined"));
    assert_eq!((status_of(&engine, "steady"), starts(&effects, "steady")), (PluginStatus::Running, true), "an update that changed nothing leaves it as it was");
    for id in ["moved", "bumped"] {
        assert_eq!(status_of(&engine, id), PluginStatus::NeedsApproval, "{id}: what changed after the approval is not approved");
        assert!(!starts(&effects, id), "{id}");
    }

    // `moved` goes back to the files that the person approved: the approval is of those, and it starts again with no asking.
    rollback_plugin("moved", &opts).expect("the update left a copy to go back to");
    let (status, started) = view(&opts, &on, &ApprovalStore::load(&opts.data_dir), "moved");
    assert!(status == PluginStatus::Running && started, "{status:?}");
}

#[cfg(unix)]
#[test]
fn the_host_reloads_an_updated_plugin_as_the_person_left_it() {
    let scratch = Scratch::new("activation-reload");
    let root = scratch.create().to_path_buf();
    let opts = options(&root);
    let ids = ["off", "steady", "moved"];
    for id in ids {
        install(&program_source(&root, id, "#!/bin/sh\necho one\n"), &opts);
    }
    approve(&opts, "steady");
    let approvals = approve(&opts, "moved");
    let (mut engine, effects) = host_looks(&opts, &["steady", "moved"], &approvals);
    assert!(starts(&effects, "steady") && starts(&effects, "moved") && !starts(&effects, "off"));

    for id in ["off", "moved"] {
        fs::write(root.join("src").join(id).join("run.sh"), "#!/bin/sh\necho two\n").unwrap();
    }
    for id in ids {
        update_plugin(id, &opts).unwrap();
    }
    let approvals = ApprovalStore::load(&opts.data_dir);
    let mut started: Vec<&str> = Vec::new();
    for id in ids {
        let found = plugin_host::discover_one(id, &opts.plugins_dir.join(id));
        if starts(&engine.reload_after_update(id, found, &approvals, "folder", Instant::now()), id) {
            started.push(id);
        }
    }
    assert_eq!(started, ["steady"], "the host starts again only the plugin that is on and whose approval still holds");
    assert_eq!(status_of(&engine, "off"), PluginStatus::Off);
    assert_eq!(status_of(&engine, "steady"), PluginStatus::Running);
    assert_eq!(status_of(&engine, "moved"), PluginStatus::NeedsApproval, "its choice stays and it asks again");
}
