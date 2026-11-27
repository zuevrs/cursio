//! The plugins that come with the app (`plugin_included`): where their folder is, which of them are on, what is approved of them, and what a folder of the person's own does to them. Files are
//! written in a scratch folder and read; nothing runs.

use super::*;
use crate::plugin_host::{ApprovalStore, Budgets, Engine, discover_one};
use crate::plugin_proto::{LUAU_SINCE, PluginStatus};
use crate::testkit::scratch::Scratch;
use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::time::Instant;

/// A plugin of Luau code in `root`: a manifest and the `init.luau` that a folder of that kind needs.
fn luau(root: &Path, id: &str) -> PathBuf {
    let dir = root.join(id);
    fs::create_dir_all(&dir).expect("the folder");
    let manifest = format!("id = \"{id}\"\nname = \"{id}\"\nversion = \"0.1.0\"\nkind = \"luau\"\nengines = {{ cursio = \"{LUAU_SINCE}\" }}\ncapabilities = [\"places\"]\n");
    fs::write(dir.join("plugin.toml"), manifest).expect("the manifest");
    fs::write(dir.join("init.luau"), "return 1").expect("the code");
    dir
}

/// A plugin that is a program, in `root`.
fn program(root: &Path, id: &str) -> PathBuf {
    let dir = root.join(id);
    fs::create_dir_all(&dir).expect("the folder");
    fs::write(dir.join("plugin.toml"), format!("id = \"{id}\"\nname = \"{id}\"\nversion = \"0.1.0\"\nprotocol = 1\nrun = [\"sh\", \"run.sh\"]\n")).expect("the manifest");
    fs::write(dir.join("run.sh"), "exit 0").expect("the program");
    dir
}

/// The person's folder and the app's, both made, under one scratch folder.
fn places(name: &str) -> (Scratch, Roots) {
    let base = Scratch::new(name);
    base.create();
    let (own, app) = (base.join("own"), base.join("app"));
    fs::create_dir_all(&own).expect("the person's folder");
    fs::create_dir_all(&app).expect("the app's folder");
    let roots = Roots { own, included: Some(app) };
    (base, roots)
}

fn app(roots: &Roots) -> &Path {
    roots.included.as_deref().expect("the app has a folder here")
}

fn config(text: &str) -> Config {
    Config::parse(text).unwrap_or_else(|why| panic!("{text:?}: {why}"))
}

fn ids(of: &[&str]) -> Vec<String> {
    of.iter().map(|id| id.to_string()).collect()
}

#[test]
fn the_folder_of_the_app_is_the_one_a_variable_names_or_the_one_beside_the_program() {
    let base = Scratch::new("included-folder");
    base.create();
    let named = base.join("named");
    fs::create_dir_all(&named).unwrap();
    let program = base.join("Cursio.app/Contents/MacOS/cursio");
    fs::create_dir_all(program.parent().unwrap()).unwrap();
    fs::write(&program, "").unwrap();
    let beside = base.join("Cursio.app/Contents/Resources/plugins");

    assert_eq!(folder_for(None, Some(program.clone())), None, "a program with no folder of plugins beside it has none of the app's");
    fs::create_dir_all(&beside).unwrap();
    assert_eq!(folder_for(None, Some(program.clone())).map(|found| fs::canonicalize(found).unwrap()), Some(fs::canonicalize(&beside).unwrap()), "Resources/plugins of the bundle");
    assert_eq!(folder_for(None, None), None, "a program that is not known has none");

    assert_eq!(folder_for(Some(named.clone().into()), Some(program.clone())), Some(named.clone()), "the variable names another folder in its place");
    assert_eq!(folder_for(Some(base.join("missing").into()), Some(program.clone())), None, "a name that is no folder leaves none, which is how a script asks for none: the bundle's is not used instead");
    assert_eq!(
        folder_for(Some(OsString::new()), Some(program.clone())).map(|found| fs::canonicalize(found).unwrap()),
        Some(fs::canonicalize(&beside).unwrap()),
        "an empty name is no name"
    );
}

#[test]
fn a_folder_of_the_persons_wins_and_the_apps_is_read_where_they_have_none() {
    let (_base, roots) = places("included-wins");
    luau(app(&roots), "grounds");
    luau(app(&roots), "shared");
    luau(&roots.own, "shared");
    luau(&roots.own, "mine");

    assert_eq!(roots.folder("grounds"), app(&roots).join("grounds"), "the app's, where the person has none");
    assert_eq!(roots.folder("shared"), roots.own.join("shared"), "the person's, where both have one");
    assert_eq!(roots.folder("mine"), roots.own.join("mine"));
    assert_eq!(roots.folder("nowhere"), roots.own.join("nowhere"), "a plugin that is nowhere is looked for in the person's folder");
    assert_eq!(roots.folder("../escape"), roots.own.join("../escape"), "a name that is no plugin's id is never looked for in the app's folder");

    let found = roots.discover();
    let ids: Vec<&str> = found.iter().map(|plugin| plugin.id.as_str()).collect();
    assert_eq!(ids, ["grounds", "mine", "shared"], "both places, in the order of their ids, each name once");
    let shared = found.iter().find(|plugin| plugin.id == "shared").unwrap();
    assert_eq!(shared.dir, roots.own.join("shared"), "the plugin of a name that both have is the person's");

    assert!(roots.is_included("grounds"));
    assert!(!roots.is_included("shared"), "the person's folder of the name is the plugin, so it is not the app's");
    assert!(!roots.is_included("mine") && !roots.is_included("nowhere") && !roots.is_included("../escape"));
}

#[test]
fn a_plugin_that_comes_with_the_app_is_on_until_the_file_says_it_is_off() {
    let (_base, roots) = places("included-on");
    luau(app(&roots), "grounds");
    luau(&roots.own, "mine");

    assert_eq!(roots.on_by_default(), ids(&["grounds"]));
    assert_eq!(on(&config(""), &roots), ids(&["grounds"]), "a file that says nothing of it: on");
    assert_eq!(on(&config("[plugins]\nenabled = [\"mine\"]\n"), &roots), ids(&["mine", "grounds"]), "the person's own plugin is on when the file says so, and the app's with it");
    assert_eq!(on(&config("[plugins]\ndisabled = [\"grounds\"]\n"), &roots), Vec::<String>::new(), "the file that says it is off: off");
    assert_eq!(on(&config("[plugins]\nenabled = [\"mine\"]\ndisabled = [\"grounds\"]\n"), &roots), ids(&["mine"]), "turning one off leaves the others as they were");
    assert_eq!(on(&config("[plugins]\nenabled = [\"grounds\"]\ndisabled = [\"grounds\"]\n"), &roots), Vec::<String>::new(), "named in both: the no is the word that is kept");

    let loaded = config("[plugins]\ndisabled = [\" grounds \", \"grounds\", \"../x\", \"\"]\n");
    assert_eq!(loaded.plugins.disabled, ids(&["grounds"]), "the ids are read as the ids of `enabled` are: trimmed, plain and once");

    let without_app = Roots { own: roots.own.clone(), included: None };
    assert_eq!(on(&config(""), &without_app), Vec::<String>::new(), "a program with no folder of the app's turns nothing on by itself");
}

#[test]
fn a_folder_of_the_persons_with_the_apps_name_is_off_until_the_file_turns_it_on() {
    let (_base, roots) = places("included-shadow");
    luau(app(&roots), "grounds");
    luau(&roots.own, "grounds");

    assert!(roots.on_by_default().is_empty(), "the plugin is the person's, so it is not on by itself");
    assert_eq!(on(&config(""), &roots), Vec::<String>::new());
    assert_eq!(on(&config("[plugins]\nenabled = [\"grounds\"]\n"), &roots), ids(&["grounds"]));
}

#[test]
fn only_code_that_starts_no_program_comes_on_by_itself_and_with_no_approval() {
    let (_base, roots) = places("included-kinds");
    luau(app(&roots), "grounds");
    program(app(&roots), "runner");

    assert_eq!(roots.on_by_default(), ids(&["grounds"]), "a program in the app's folder is not turned on for anybody");
    assert_eq!(records(app(&roots)).keys().cloned().collect::<Vec<_>>(), ids(&["grounds"]), "and nobody vouches for it");
    let found = roots.discover();
    assert!(found.iter().any(|plugin| plugin.id == "runner"), "but it is listed, as any plugin is");
    let store = ApprovalStore::default().with_included(Some(app(&roots)));
    let runner = found.iter().find(|plugin| plugin.id == "runner").unwrap();
    assert!(!store.is_approved("runner", runner.manifest_sha256.as_deref(), runner.run_sha256.as_deref()));
}

#[test]
fn the_apps_record_approves_the_folder_as_it_is_and_nothing_that_was_changed() {
    let (base, roots) = places("included-approval");
    let dir = luau(app(&roots), "grounds");
    let store = ApprovalStore::default().with_included(Some(app(&roots)));
    let found = discover_one("grounds", &dir);
    assert!(store.is_approved("grounds", found.manifest_sha256.as_deref(), found.run_sha256.as_deref()), "what the folder holds is what was vouched for");
    assert!(!store.is_approved("other", found.manifest_sha256.as_deref(), found.run_sha256.as_deref()), "a plugin of another name is not");
    assert!(!ApprovalStore::default().is_approved("grounds", found.manifest_sha256.as_deref(), found.run_sha256.as_deref()), "and with no folder of the app's nobody vouched for it");

    fs::write(dir.join("init.luau"), "return 2").unwrap();
    let changed = discover_one("grounds", &dir);
    assert!(!store.is_approved("grounds", changed.manifest_sha256.as_deref(), changed.run_sha256.as_deref()), "code that was changed after the record was made is not approved");
    fs::write(dir.join("plugin.toml"), format!("{}# changed\n", fs::read_to_string(dir.join("plugin.toml")).unwrap())).unwrap();
    let changed = discover_one("grounds", &dir);
    assert!(!store.is_approved("grounds", changed.manifest_sha256.as_deref(), changed.run_sha256.as_deref()), "nor is a manifest that was");

    // The record is of the app and never of the file: what the person approved is saved, what the app vouches for is not.
    let mut saved = ApprovalStore::default().with_included(Some(app(&roots)));
    saved.approve("mine", "abc", "settings", 1);
    let data = base.join("data");
    saved.save(&data).unwrap();
    let text = fs::read_to_string(ApprovalStore::path(&data)).unwrap();
    assert!(text.contains("\"mine\"") && !text.contains("grounds") && !text.contains("included"), "{text}");
    let back: ApprovalStore = serde_json::from_str(&text).unwrap();
    assert!(back.included.is_empty() && back.plugins.contains_key("mine"));
}

#[test]
fn an_included_plugin_runs_with_nobody_having_approved_it_and_stops_when_the_file_says_off() {
    let (base, roots) = places("included-engine");
    luau(app(&roots), "grounds");
    luau(&roots.own, "mine");
    let approvals = ApprovalStore::default().with_included(Some(app(&roots)));
    let mut engine = Engine::new(Budgets::default(), base.join("data"), None, false);

    let on_now: HashSet<String> = on(&config(""), &roots).into_iter().collect();
    engine.sync(roots.discover(), &on_now, &approvals, &BTreeMap::new(), Instant::now());
    let grounds = &engine.slots["grounds"];
    assert!(grounds.enabled && grounds.approved, "on and approved with no word of the person's");
    if cfg!(feature = "luau") {
        assert_eq!(grounds.status, PluginStatus::Running, "the code runs in the window");
    }
    let mine = &engine.slots["mine"];
    assert!(!mine.enabled && !mine.approved && mine.status == PluginStatus::Off, "the person's own plugin is off until they turn it on, and asks to be approved");

    let off_now: HashSet<String> = on(&config("[plugins]\ndisabled = [\"grounds\"]\n"), &roots).into_iter().collect();
    engine.sync(roots.discover(), &off_now, &approvals, &BTreeMap::new(), Instant::now());
    let grounds = &engine.slots["grounds"];
    assert!(!grounds.enabled && grounds.status == PluginStatus::Off, "the file says it is off");
    assert!(grounds.approved, "and what the app vouches for stays so, to be turned on at once");
}

#[test]
fn a_plugin_of_the_app_has_no_remove_and_one_of_the_persons_has() {
    let (_base, roots) = places("included-remove");
    luau(app(&roots), "grounds");
    luau(&roots.own, "mine");
    luau(app(&roots), "shared");
    luau(&roots.own, "shared");

    let refusal = roots.removal_refusal("grounds").expect("the app's folder is not the person's to take things out of");
    assert!(refusal.contains("grounds") && refusal.contains("turn it off"), "{refusal}");
    assert_eq!(roots.removal_refusal("mine"), None);
    assert_eq!(roots.removal_refusal("shared"), None, "a folder of the person's with the app's name is the person's to take away");
    assert_eq!(roots.removal_refusal("nowhere"), None, "a plugin that is nowhere is left to say that");
}
