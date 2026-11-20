//! What the row `Empty Thread background` calls each entry of its list (`backdrops::labels`, b2966): a scene is called what its plugin wrote, and where two entries would read alike (two plugins that give a
//! scene of the same name, or a plugin's scene that is named like one of ours) the plugin's scene says which plugin it is from, in brackets after its name. Where no two entries are alike nothing is
//! added, so no row of a list that was already plain changes.

use crate::chat_ui::backdrops;
use crate::chat_ui::glyph_field::set_background;
use crate::config::ThreadBackground;
use crate::plugin_scenes::SceneData;
use std::sync::Arc;

/// The scenes given to the list for the length of a test, and none when the guard goes: a thread that a test leaves a registry on is the next test's.
struct Given;

impl Given {
    fn scenes(list: &[(&str, &str, &str)]) -> Given {
        backdrops::set_scenes(list.iter().map(|(plugin, id, name)| Arc::new(SceneData::sample(plugin, id, name))).collect());
        Given
    }
}

impl Drop for Given {
    fn drop(&mut self) {
        backdrops::set_scenes(Vec::new());
        set_background(ThreadBackground::Glyphs);
    }
}

/// The words of every row of the list for the scenes given, in the order of the list.
fn rows_of(list: &[(&str, &str, &str)]) -> Vec<String> {
    let _given = Given::scenes(list);
    backdrops::labels(&backdrops::all()).iter().map(|label| label.to_string()).collect()
}

const OURS: [&str; 5] = ["Glyphs", "Plain", "Aurora", "Dot grid", "Dusk"];

#[test]
fn two_plugins_that_give_a_scene_of_the_same_name_are_told_apart_by_their_plugin_and_every_other_row_is_as_it_was() {
    let rows = rows_of(&[("forest", "dusk", "Evening hills"), ("lake", "dusk", "Evening hills"), ("lake", "dawn", "Dawn")]);
    assert_eq!(rows[..5].to_vec(), OURS, "the five of ours are called what they were");
    assert_eq!(rows[5..].to_vec(), ["Evening hills (forest)", "Evening hills (lake)", "Dawn"], "the two that are alike say their plugin and the one that is not is called what its plugin wrote");
}

#[test]
fn a_plugins_scene_that_is_named_like_one_of_ours_says_its_plugin_and_ours_keeps_its_name() {
    let rows = rows_of(&[("forest", "dusk", "Dusk"), ("forest", "plain", "Plain")]);
    assert_eq!(rows[..5].to_vec(), OURS, "ours are the window's words and are never changed");
    assert_eq!(rows[5..].to_vec(), ["Dusk (forest)", "Plain (forest)"]);
}

#[test]
fn where_no_two_rows_are_alike_each_is_called_what_its_label_says_and_nothing_is_added() {
    {
        let _given = Given::scenes(&[("forest", "dawn", "Forest dawn"), ("lake", "night", "Lake night")]);
        let list = backdrops::all();
        let plain: Vec<String> = list.iter().map(|entry| entry.label().to_string()).collect();
        let said: Vec<String> = backdrops::labels(&list).iter().map(|label| label.to_string()).collect();
        assert_eq!(said, plain, "no picture of a list that was plain moves");
    }
    assert_eq!(rows_of(&[]), OURS, "and the list without a scene is the five of ours");
}
