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
