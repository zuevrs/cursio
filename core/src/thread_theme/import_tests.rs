//! Adding a theme from a file: it is a plugin of its own that starts off, nothing that stands is touched, a taken id is never used, a refusal and a "no" write nothing, and a failure leaves nothing.

use super::*;
use crate::plugin_customize::verdict::{self, Because, Verdict};
use crate::plugin_customize::{record, trial};
use crate::plugin_host::{self, ApprovalStore};
use crate::plugin_proto::{BACKGROUNDS_SINCE, LUAU_SINCE};
use crate::thread_theme::read;
use crate::thread_theme::support::{Kind, Home, home, plugin, png, small_file, snapshot};

fn planned(home: &Home, text: &str) -> Plan {
    let checked = read::check(text.as_bytes()).unwrap_or_else(|refusal| panic!("the file is taken: {refusal}"));
    plan(checked, &home.places).expect("a plan")
}

fn names_in(folder: &std::path::Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(folder).expect("the folder").flatten().map(|entry| entry.file_name().to_string_lossy().into_owned()).collect();
    names.sort();
    names
}

#[test]
fn a_plan_is_all_that_a_look_or_a_no_leaves_behind() {
    let home = home("theme-import-plan");
    let before = snapshot(home.root());
    let plan = planned(&home, &small_file());
    assert_eq!(plan.id, "demo-theme");
    assert!(!plan.renamed);
    assert_eq!(plan.scenes, [("dawn".to_string(), "Scene dawn".to_string())]);
    assert_eq!(plan.pictures, 1);
    assert!(!summary(&plan).is_empty());
    assert_eq!(snapshot(home.root()), before, "nothing was written");
}

#[test]
fn a_theme_is_added_as_a_plugin_of_its_own_that_starts_off_and_has_nothing_that_any_plugin_was_given() {
    let home = home("theme-import-added");
    let added = apply(&planned(&home, &small_file()), &home.places, "off").expect("the theme is added");
    assert_eq!((added.id.as_str(), added.scenes.as_slice()), ("demo-theme", ["dawn".to_string()].as_slice()));
    assert_eq!(added.dir, home.places.plugins_dir.join("demo-theme"));
    assert_eq!(names_in(&added.dir), ["img", "plugin.toml"]);
    assert_eq!(names_in(&added.dir.join("img")), ["1.png"]);
    // It reads as a plugin that only gives a look.
    let found = plugin_host::discover_one("demo-theme", &added.dir);
    let manifest = found.manifest.expect("the manifest reads");
    assert!(manifest.is_data_only() && !manifest.is_luau());
    assert_eq!(manifest.capabilities, ["places"]);
    assert_eq!((manifest.backgrounds.len(), manifest.name.as_str()), (1, "Demo theme"));
    // It was given nothing: no approval, no turn-on, no word in the settings file, nothing stored, and a note that says where it came from.
    assert!(ApprovalStore::load(&home.places.data_dir).plugins.is_empty());
    assert!(!home.places.config_file.as_ref().expect("a settings file is named").exists());
    assert!(!plugin_host::plugin_data_dir(&home.places.data_dir, "demo-theme").exists());
    let note = record::load(&home.places.data_dir, "demo-theme").expect("the note is kept");
    assert_eq!((note.from.as_str(), note.background.as_str()), (record::FROM_FILE, "off"));
    // What is left in the folder of the plugins is the plugin and nothing half made.
    assert_eq!(names_in(&home.places.plugins_dir), ["demo-theme"]);
}

#[test]
fn the_added_theme_is_offered_for_a_look_before_it_is_on_and_is_judged_a_look_and_nothing_else() {
    let home = home("theme-import-look");
    let added = apply(&planned(&home, &small_file()), &home.places, "off").expect("the theme is added");
    let scenes = trial::read(&home.places, &[]);
    assert_eq!(scenes.len(), 1);
    assert_eq!((scenes[0].plugin.as_str(), scenes[0].id.as_str()), ("demo-theme", "dawn"));
    assert!(trial::read(&home.places, &["demo-theme".to_string()]).is_empty(), "a theme that is on is no trial");
    assert_eq!(verdict::judge_imported("demo-theme", &added.dir), Verdict::Visual { scenes: vec!["dawn".to_string()] });
}

#[test]
fn a_theme_that_has_become_code_waits_for_the_review_and_one_that_is_damaged_is_no_theme() {
    let home = home("theme-import-changed");
    let added = apply(&planned(&home, &small_file()), &home.places, "off").expect("the theme is added");
    let manifest_file = added.dir.join("plugin.toml");
    let text = fs::read_to_string(&manifest_file).expect("the manifest");
    // An agent was asked to change it and gave it code.
    let as_code = text.replace("[engines]", "kind = \"luau\"\n\n[engines]").replace(BACKGROUNDS_SINCE, LUAU_SINCE);
    fs::write(&manifest_file, as_code).expect("the manifest is changed");
    fs::write(added.dir.join("init.luau"), "return {}\n").expect("code");
    assert_eq!(verdict::judge_imported("demo-theme", &added.dir), Verdict::Review(vec![Because::Code]));
    assert!(trial::read(&home.places, &[]).is_empty(), "nothing is shown of it before the review");
    // Its picture is gone.
    fs::write(&manifest_file, text).expect("the manifest is as it was");
    fs::remove_file(added.dir.join("init.luau")).expect("the code is gone");
    fs::remove_file(added.dir.join("img").join("1.png")).expect("the picture is gone");
    assert!(matches!(verdict::judge_imported("demo-theme", &added.dir), Verdict::Broken(_)));
}

#[test]
fn an_id_that_something_stands_under_is_never_used_and_what_stands_is_not_touched() {
    let home = home("theme-import-taken");
    let own = plugin(&home.places.plugins_dir, "demo-theme", Kind::Scenes, "", &[("night", png(5, 5, 9))]);
    let approvals_from = plugin_host::discover_one("demo-theme", &own);
    let mut approvals = ApprovalStore::default();
    approvals.approve("demo-theme", approvals_from.manifest_sha256.as_deref().expect("a manifest"), "test", 1);
    approvals.save(&home.places.data_dir).expect("the approval is kept");
    fs::write(home.places.config_file.as_ref().expect("a settings file is named"), "[plugins]\nenabled = [\"demo-theme\"]\n").expect("the settings");
    let before = snapshot(home.root());

    let plan = planned(&home, &small_file());
    assert_eq!((plan.id.as_str(), plan.renamed), ("demo-theme-2", true));
    assert_eq!(snapshot(home.root()), before, "a plan writes nothing");
    let added = apply(&plan, &home.places, "off").expect("the theme is added under another id");
    assert_eq!(added.id, "demo-theme-2");
    // Everything that was there before is there as it was, byte for byte; what is new is only the new plugin and its note.
    let after = snapshot(home.root());
    for (path, bytes) in &before {
        assert_eq!(after.iter().find(|(then, _)| then == path).map(|(_, now)| now), Some(bytes), "{path} is as it was");
    }
    let new: Vec<&str> = after.iter().map(|(path, _)| path.as_str()).filter(|path| !before.iter().any(|(then, _)| then == path)).collect();
    assert!(new.iter().all(|path| path.contains("demo-theme-2") || path.ends_with("demo-theme-2.json") || path.ends_with(".customize/")), "{new:?}");
    // The one that stood is still the one that was approved.
    let again = plugin_host::discover_one("demo-theme", &own);
    assert_eq!(again.manifest_sha256, approvals_from.manifest_sha256);
}

#[test]
fn what_a_folder_that_is_not_there_any_more_still_left_behind_keeps_its_id_taken() {
    let home = home("theme-import-leftovers");
    // A plugin of the name was taken away by hand and left what it stored and its approval; a theme of the name is not given them.
    fs::create_dir_all(plugin_host::plugin_data_dir(&home.places.data_dir, "demo-theme")).expect("stored data");
    assert_eq!(planned(&home, &small_file()).id, "demo-theme-2");
    // A folder that differs in the case of its name only is the same name on a Mac and on a PC.
    fs::create_dir_all(home.places.plugins_dir.join("DEMO-THEME-2")).expect("a folder");
    assert_eq!(planned(&home, &small_file()).id, "demo-theme-3");
    // The settings file's own words are kept clear too.
    fs::write(home.places.config_file.as_ref().expect("a settings file is named"), "[plugin.demo-theme-3]\nmotion = \"off\"\n").expect("the settings");
    assert_eq!(planned(&home, &small_file()).id, "demo-theme-4");
}

#[test]
fn when_every_id_of_the_name_is_taken_the_answer_is_no_and_nothing_is_replaced() {
    let home = home("theme-import-full");
    fs::create_dir_all(home.places.plugins_dir.join("demo-theme")).expect("a folder");
    for number in 2..=MOST_NAMES {
        fs::create_dir_all(home.places.plugins_dir.join(format!("demo-theme-{number}"))).expect("a folder");
    }
    let checked = read::check(small_file().as_bytes()).expect("the file is taken");
    let said = plan(checked, &home.places).expect_err("no id is free");
    assert!(said.contains(&MOST_NAMES.to_string()), "{said}");
}

#[test]
fn a_failure_after_the_files_are_in_place_takes_the_theme_away_and_leaves_no_half_made_folder() {
    let home = home("theme-import-failure");
    let plan = planned(&home, &small_file());
    // The note cannot be kept: what should be a folder of notes is a file.
    fs::create_dir_all(home.places.data_dir.join("plugins")).expect("the data folder");
    fs::write(record::folder(&home.places.data_dir), "in the way").expect("a file where the notes go");
    let said = apply(&plan, &home.places, "off").expect_err("the note cannot be kept");
    assert!(!said.is_empty());
    assert_eq!(names_in(&home.places.plugins_dir), Vec::<String>::new(), "no plugin, and no folder that was being made");
}

#[test]
fn the_summary_tells_what_the_theme_holds_where_it_goes_and_what_is_not_in_it() {
    let home = home("theme-import-summary");
    let text = small_file().replace("name = \"Demo theme\"\n", "name = \"Demo theme\"\nleft_out = [\"code\", \"chip\"]\n");
    let plan = planned(&home, &text);
    let lines = summary(&plan);
    let all = lines.join("\n");
    assert!(all.contains("Demo theme") && all.contains("Scene dawn") && all.contains("demo-theme"), "{all}");
    assert!(all.contains(&lost::heading()), "{all}");
    assert!(all.contains(&lost::words("code")) && all.contains(&lost::words("chip")), "{all}");
    let quiet = summary(&planned(&home, &small_file())).join("\n");
    assert!(!quiet.contains(&lost::heading()), "a theme that left nothing out says nothing of it: {quiet}");
}

#[test]
fn the_id_is_made_of_the_letters_of_the_name_and_is_never_empty_or_too_long() {
    assert_eq!(stem_of("Demo theme"), "demo-theme");
    assert_eq!(stem_of("  --Hello,   World!!  "), "hello-world");
    assert_eq!(stem_of("Тема"), "theme");
    assert_eq!(stem_of("!!!"), "theme");
    assert_eq!(stem_of("A_B"), "a-b");
    let long = stem_of(&"a".repeat(100));
    assert_eq!(long.len(), 30);
    assert!(crate::plugin_host::is_valid_plugin_id(&format!("{long}-99")));
    assert!(crate::plugin_host::is_valid_plugin_id(&stem_of("2024 Winter")), "{}", stem_of("2024 Winter"));
    // A cut that ends on a hyphen does not leave it there.
    assert_eq!(stem_of(&format!("{}-c", "b".repeat(29))), "b".repeat(29));
}

#[test]
fn a_name_that_windows_keeps_for_a_device_never_makes_the_id_on_any_system() {
    for (name, id) in [("Con", "con-theme"), ("NUL", "nul-theme"), ("aux", "aux-theme"), ("Prn", "prn-theme"), ("COM1", "com1-theme"), ("lpt9", "lpt9-theme")] {
        assert_eq!(stem_of(name), id, "{name:?}");
        assert!(crate::plugin_host::is_valid_plugin_id(id), "{id}");
    }
    // Only the whole word is a device: a name that begins with one, or has more than one digit after it, is an id like any other.
    for (name, id) in [("Console", "console"), ("Aux tools", "aux-tools"), ("COM10", "com10"), ("Nulled", "nulled"), ("lpt0 tool", "lpt0-tool")] {
        assert_eq!(stem_of(name), id, "{name:?}");
    }
}

#[test]
fn a_size_is_said_in_kibibytes_or_mebibytes() {
    assert_eq!(size(0), "0 KiB");
    assert_eq!(size(1), "1 KiB");
    assert_eq!(size(1024), "1 KiB");
    assert_eq!(size(1025), "2 KiB");
    assert_eq!(size(1 << 20), "1.0 MiB");
    assert_eq!(size(5 << 19), "2.5 MiB");
}
