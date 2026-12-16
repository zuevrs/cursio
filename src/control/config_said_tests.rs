//! A command whose answer is made of the person's own config (`agent list` names their profiles, `agent start --profile` takes one) says what is wrong with a config that
//! could not be read whole. Read as far as it goes, or not at all, the config gives a smaller answer, and with no word of why it would pass for the person's whole config:
//! the profile that is in the file is "not set".

use super::*;

const PROBLEM: &str = "/home/a/.config/cursio/config.toml: line 3, column 9: expected a value";

/// What the config is read as, and what is said on the error output on the way.
fn said(loaded: (Config, Option<String>), said_already: bool) -> (Config, String) {
    let mut err = Vec::new();
    let config = config_said(loaded, said_already, &mut err);
    (config, String::from_utf8(err).unwrap())
}

#[test]
fn a_profile_in_a_file_that_is_not_toml_is_not_left_out_without_a_word() {
    let folder = crate::testkit::scratch::fresh("config-said");
    let file = folder.join("config.toml");
    std::fs::write(&file, "[[profile]]\nname = \"review\"\nagent = \n").unwrap();
    let (config, err) = said(Config::load_from(&file), false);
    assert!(config.profiles.is_empty(), "the profile cannot be read, so it is not there to be used");
    assert!(err.starts_with("cursio: ") && err.ends_with('\n') && err.contains(&file.display().to_string()), "{err:?}");
}

#[test]
fn what_is_wrong_is_said_once_on_one_line_and_the_config_is_what_was_read() {
    let review = crate::config::ProfileConfig { name: "review".into(), agent: "claude".into(), ..Default::default() };
    let (config, err) = said((Config { profiles: vec![review.clone()], ..Config::default() }, Some(PROBLEM.to_string())), false);
    assert_eq!(err, format!("cursio: {PROBLEM}\n"));
    assert_eq!(config.profiles, [review], "what could be read is used");
}

#[test]
fn a_config_with_nothing_wrong_says_nothing() {
    let (_, err) = said((Config::default(), None), false);
    assert_eq!(err, "");
}

#[test]
fn what_the_computer_option_said_when_it_took_the_computer_is_not_said_again() {
    let (_, err) = said((Config::default(), Some(PROBLEM.to_string())), true);
    assert_eq!(err, "");
}
