//! What the settings file says when a plugin that comes with the app is turned off and on again (`plugin_included`): a plugin of that kind is on when the file says nothing of it, so turning it off
//! writes its id under `[plugins] disabled`, and turning it on takes the id out again and writes nothing else. What else the file says, and the words around it, stay as they are.

use super::*;

fn edited(text: &str, id: &str, on: bool) -> String {
    let mut doc: DocumentMut = text.parse().expect("a file that reads");
    set_included_plugin_in_doc(&mut doc, id, on).expect("a plugin that can be turned off and on");
    doc.to_string()
}

fn read(text: &str) -> Config {
    Config::parse(text).unwrap_or_else(|why| panic!("{text:?}: {why}"))
}

#[test]
fn turning_a_plugin_of_the_app_off_names_it_under_disabled_and_turning_it_on_takes_the_name_out() {
    let off = edited("", "project-grounds", false);
    assert_eq!(read(&off).plugins.disabled, vec!["project-grounds".to_string()], "{off}");
    assert!(read(&off).plugins.enabled.is_empty(), "nothing is written under `enabled`: {off}");

    let on = edited(&off, "project-grounds", true);
    assert!(read(&on).plugins.disabled.is_empty() && read(&on).plugins.enabled.is_empty(), "{on}");

    assert_eq!(edited("theme = \"dark\"\n", "project-grounds", true), "theme = \"dark\"\n", "turning on a plugin that is on writes nothing: the file that says nothing of it is how it is on");
}

#[test]
fn turning_one_off_leaves_what_the_file_says_of_the_others_and_its_comments() {
    let before = "# my plugins\n[plugins]\n# the ones I wrote\nenabled = [\"mine\", \"project-grounds\"]\ncatalogs = [\"owner/repo\"]\ndisabled = [\"other\"]\n";
    let after = edited(before, "project-grounds", false);
    let read = read(&after);
    assert_eq!(read.plugins.enabled, vec!["mine".to_string()], "it is taken out of `enabled`, where the person had put it: {after}");
    assert_eq!(read.plugins.disabled, vec!["other".to_string(), "project-grounds".to_string()], "{after}");
    assert_eq!(read.plugins.catalogs, vec!["owner/repo".to_string()], "{after}");
    assert!(after.contains("# my plugins") && after.contains("# the ones I wrote"), "the comments stay: {after}");

    let again = edited(&after, "project-grounds", false);
    assert_eq!(again, after, "turning off what is off is no change");
}

#[test]
fn what_a_person_turned_off_is_forgotten_with_everything_else_the_file_says_of_the_plugin() {
    let before = "[plugins]\nenabled = [\"mine\"]\ndisabled = [\"mine\", \"other\"]\n\n[plugin.mine]\nwatch = true\n";
    let mut doc: DocumentMut = before.parse().unwrap();
    forget_plugin_in_doc(&mut doc, "mine").unwrap();
    let after = read(&doc.to_string());
    assert!(after.plugins.enabled.is_empty() && after.plugin.is_empty(), "{doc}");
    assert_eq!(after.plugins.disabled, vec!["other".to_string()], "the name of the plugin goes from `disabled` too, and the others stay: {doc}");
}

#[test]
fn a_name_that_is_no_plugins_id_is_refused_and_the_file_is_left_alone() {
    let mut doc: DocumentMut = "theme = \"dark\"\n".parse().unwrap();
    let refused = set_included_plugin_in_doc(&mut doc, "../x", false).unwrap_err();
    assert!(refused.contains("../x"), "{refused}");
    assert_eq!(doc.to_string(), "theme = \"dark\"\n");
}
