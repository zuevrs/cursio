//! How much of a scene's own shift the person lets its layers make (`plugin_scenes::Follow`, `scenes_with`, `parallax_word`; b2699): the four steps and their words, the word that the person's file
//! holds for a plugin and that a word that is no step is met with the step a scene begins with, and what a step does to the shift (the arithmetic of the painter has its own tests).

use crate::plugin_scenes::{Follow, parallax_word};

#[test]
fn the_four_steps_have_their_words_in_the_order_the_setting_lists_them_and_any_other_word_is_no_step() {
    assert_eq!(Follow::ALL.map(Follow::word), ["off", "subtle", "normal", "deep"]);
    for step in Follow::ALL {
        assert_eq!(Follow::from_word(step.word()), Some(step), "{}: a word is read as the step it names", step.word());
    }
    for word in ["", "Normal", " normal", "normal ", "medium", "1", "none"] {
        assert_eq!(Follow::from_word(word), None, "{word:?} is no step");
    }
    assert_eq!(Follow::default(), Follow::Normal, "a scene as its author made it");
    assert_eq!(Follow::ALL.map(Follow::factor), [0.0, 0.5, 1.0, 1.8], "off, half, as it is, and a good deal more");
    assert_eq!(Follow::SETTING, "parallax");
}

#[test]
fn the_word_that_the_persons_file_holds_for_a_plugin_is_read_from_its_own_table_and_from_no_other() {
    let config = crate::config::Config::parse("[plugin.forest]\nparallax = \"deep\"\nother = 3\n[plugin.river]\nparallax = 7\n[plugin.lake]\nname = \"x\"\n").expect("a file with plugin tables");
    assert_eq!(parallax_word(&config, "forest").as_deref(), Some("deep"), "the plugin's own word");
    assert_eq!(parallax_word(&config, "river"), None, "a value that is not a word says nothing");
    assert_eq!(parallax_word(&config, "lake"), None, "a table without the key says nothing");
    assert_eq!(parallax_word(&config, "desert"), None, "a plugin that the file does not name says nothing");
    assert_eq!(parallax_word(&crate::config::Config::default(), "forest"), None, "and a file that has no plugin tables says nothing for anyone");
}

#[cfg(feature = "offscreen")]
#[test]
fn the_word_of_the_person_sets_how_far_the_layers_follow_and_a_word_that_is_no_step_is_met_with_normal() {
    use crate::plugin_scenes::scenes_with;
    use crate::testkit::scene_plugin::{self, PLUGIN};
    let plugin = scene_plugin::install("scene-follow-words");
    let read = |word: Option<&'static str>, whose: &'static str| -> Vec<Follow> {
        let chosen = move |id: &str| (id == whose).then(|| word.map(str::to_string)).flatten();
        let found = scenes_with(&plugin.plugins, &[PLUGIN.to_string()], &plugin.approvals, false, &chosen);
        assert_eq!(found.scenes.len(), 2, "both scenes are read whatever the word is");
        found.scenes.iter().map(|scene| scene.follow).collect()
    };
    assert_eq!(read(None, PLUGIN), [Follow::Normal; 2], "no word and no setting of the plugin's own: the scene as its author made it");
    assert_eq!(read(Some("off"), PLUGIN), [Follow::Off; 2]);
    assert_eq!(read(Some("subtle"), PLUGIN), [Follow::Subtle; 2]);
    assert_eq!(read(Some("normal"), PLUGIN), [Follow::Normal; 2]);
    assert_eq!(read(Some("deep"), PLUGIN), [Follow::Deep; 2]);
    assert_eq!(read(Some("wild"), PLUGIN), [Follow::Normal; 2], "a word that is no step is not obeyed");
    assert_eq!(read(Some("deep"), "another-plugin"), [Follow::Normal; 2], "and the word of another plugin is not this one's");
}

/// A `[[settings]]` entry as a plugin declares it, to say what the window makes of it.
fn declared(key: &str, kind: crate::plugin_proto::SettingKind, choices: &[&str], default: serde_json::Value) -> crate::plugin_proto::PluginSettingSpec {
    crate::plugin_proto::PluginSettingSpec {
        key: key.to_string(),
        kind,
        title: "Parallax".to_string(),
        default,
        choices: choices.iter().map(|choice| choice.to_string()).collect(),
        min: None,
        max: None,
        description: None,
    }
}

#[test]
fn only_a_choice_called_parallax_is_the_setting_and_its_steps_are_the_words_of_the_four_that_it_lists_once_each() {
    use crate::plugin_proto::SettingKind;
    use crate::plugin_scenes::FollowSetting;
    use serde_json::json;
    let steps = |setting: Option<FollowSetting>| setting.map(|setting| (setting.steps, setting.begins_as));
    let all = ["off", "subtle", "normal", "deep"];
    assert_eq!(steps(FollowSetting::of(&declared("parallax", SettingKind::Choice, &all, json!("subtle")))), Some((Follow::ALL.to_vec(), Follow::Subtle)), "the plugin's own order and its own beginning");
    assert_eq!(steps(FollowSetting::of(&declared("parallax", SettingKind::Choice, &["deep", "off"], json!("off")))), Some((vec![Follow::Deep, Follow::Off], Follow::Off)));
    assert_eq!(steps(FollowSetting::of(&declared("parallax", SettingKind::Choice, &["off", "deep", "off", "sideways"], json!("deep")))), Some((vec![Follow::Off, Follow::Deep], Follow::Deep)), "a step once, and a word that is no step is not one");
    assert_eq!(steps(FollowSetting::of(&declared("parallax", SettingKind::Choice, &["subtle", "deep"], json!("normal")))), Some((vec![Follow::Subtle, Follow::Deep], Follow::Subtle)), "a beginning that is not offered is the first that is");
    assert_eq!(steps(FollowSetting::of(&declared("parallax", SettingKind::Choice, &["subtle", "deep"], json!(3)))), Some((vec![Follow::Subtle, Follow::Deep], Follow::Subtle)), "and so is one that is no word");
    assert!(FollowSetting::of(&declared("parallax", SettingKind::Choice, &["sideways", "wild"], json!("sideways"))).is_none(), "a choice with no step in it is no setting");
    assert!(FollowSetting::of(&declared("parallax", SettingKind::Choice, &[], json!("normal"))).is_none(), "and neither is one with no choices");
    assert!(FollowSetting::of(&declared("parallax", SettingKind::Text, &all, json!("normal"))).is_none(), "a text is not a choice of steps");
    assert!(FollowSetting::of(&declared("depth", SettingKind::Choice, &all, json!("normal"))).is_none(), "another key is another setting");
}

#[test]
fn the_step_of_a_word_is_the_word_where_the_plugin_offers_it_and_the_beginning_where_it_does_not() {
    use crate::plugin_scenes::FollowSetting;
    let two = FollowSetting { steps: vec![Follow::Deep, Follow::Off], begins_as: Follow::Deep };
    assert_eq!(two.chosen(None), Follow::Deep, "no word: where the setting begins");
    assert_eq!(two.chosen(Some("off")), Follow::Off);
    assert_eq!(two.chosen(Some("deep")), Follow::Deep);
    assert_eq!(two.chosen(Some("normal")), Follow::Deep, "a step that is not among the two is not obeyed, though it is a step of the window");
    assert_eq!(two.chosen(Some("wild")), Follow::Deep, "nor is a word that is no step");
}

#[cfg(feature = "offscreen")]
#[test]
fn a_plugin_that_declares_the_steps_gives_each_scene_what_it_offers_and_a_step_it_does_not_offer_is_not_obeyed() {
    use crate::plugin_scenes::{FollowSetting, scenes_with};
    use crate::testkit::scene_plugin::{self, PLUGIN};
    let two = "[[settings]]\nkey = \"parallax\"\nkind = \"choice\"\ntitle = \"Parallax\"\nchoices = [\"deep\", \"off\"]\ndefault = \"deep\"\n";
    let plugin = scene_plugin::install_with("scene-follow-declared", two);
    let read = |word: Option<&'static str>| {
        let chosen = move |id: &str| (id == PLUGIN).then(|| word.map(str::to_string)).flatten();
        scenes_with(&plugin.plugins, &[PLUGIN.to_string()], &plugin.approvals, false, &chosen).scenes
    };
    let offered = FollowSetting { steps: vec![Follow::Deep, Follow::Off], begins_as: Follow::Deep };
    for (word, step) in [(None, Follow::Deep), (Some("off"), Follow::Off), (Some("deep"), Follow::Deep), (Some("normal"), Follow::Deep), (Some("subtle"), Follow::Deep), (Some("wild"), Follow::Deep)] {
        let scenes = read(word);
        assert_eq!(scenes.len(), 2, "both scenes are read");
        for scene in &scenes {
            assert_eq!((scene.follow, scene.follow_setting.as_ref()), (step, Some(&offered)), "{word:?}: the step the plugin's own setting and the file come to, and what the plugin offers");
        }
    }
    // The plugin that declares nothing offers nothing, and the scene is drawn as its author made it unless the file says another word.
    let plain = scene_plugin::install("scene-follow-undeclared");
    let scenes = scenes_with(&plain.plugins, &[PLUGIN.to_string()], &plain.approvals, false, &|_| None).scenes;
    assert!(scenes.iter().all(|scene| scene.follow_setting.is_none() && scene.follow == Follow::Normal), "no setting declared: none is offered");
}

#[test]
fn the_scenes_are_read_again_when_the_plugins_or_a_plugins_own_table_change_and_for_nothing_else() {
    use crate::config::{Config, PluginEntryConfig};
    use crate::plugin_scenes::scenes_may_differ;
    let parse = |text: &str| Config::parse(text).expect("a file");
    let with_deep = parse("[plugins]\nenabled = [\"forest\"]\n[plugin.forest]\nparallax = \"deep\"\n");
    let mut with_off = with_deep.clone();
    with_off.plugin.insert("forest".to_string(), PluginEntryConfig { settings: [("parallax".to_string(), serde_json::json!("off"))].into(), ..PluginEntryConfig::default() });
    assert!(scenes_may_differ(&with_deep, &with_off), "the step of a plugin was picked");
    assert!(scenes_may_differ(&with_deep, &Config::default()), "plugins were turned off and the table is gone");
    assert!(scenes_may_differ(&Config::default(), &with_deep), "and the other way");
    let mut other_plugin = with_deep.clone();
    other_plugin.plugin.insert("river".to_string(), PluginEntryConfig::default());
    assert!(scenes_may_differ(&with_deep, &other_plugin), "a table of another plugin is a change of the plugins' tables too");
    let mut elsewhere = with_deep.clone();
    elsewhere.thread_background = crate::config::ThreadBackground::Aurora;
    assert!(!scenes_may_differ(&with_deep, &elsewhere), "a setting that is not a plugin's changes no scene");
    assert!(!scenes_may_differ(&with_deep, &with_deep.clone()), "the same file is the same scenes");
}
