//! The corrected words as the settings file says them (`[[voice_term]]`): read with the rest of the file, held to the one rule that a window's saves are held to, and left as they
//! are when a project is taken out of the list. Logic only: no look and no word of the window.

use super::*;
use crate::atomic_file::kit;

fn parsed(text: &str) -> Config {
    Config::parse(text).unwrap_or_else(|error| panic!("{error}\n{text}"))
}

fn pairs(config: &Config) -> Vec<(&str, &str)> {
    config.voice_terms.iter().map(|term| (term.heard.as_str(), term.text.as_str())).collect()
}

const FILE: &str = r#"[voice]
send_words = ["send it"]

[[voice_term]]
heard = "курсио"
text = "Cursio"

[[voice_term]]
heard = "курсио"
text = "Cursio Dev"
project = "/work/app"

[[voice_term]]
heard = "курсио"
text = "Cursio Box"
project = "/work/app"
machine = "build-box"
"#;

#[test]
fn the_entries_of_a_file_are_read_with_their_words_and_their_place() {
    let config = parsed(FILE);
    assert_eq!(pairs(&config), [("курсио", "Cursio"), ("курсио", "Cursio Dev"), ("курсио", "Cursio Box")]);
    let places: Vec<(Option<&str>, Option<&str>)> = config.voice_terms.iter().map(|term| (term.project.as_deref(), term.machine.as_deref())).collect();
    assert_eq!(places, [(None, None), (Some("/work/app"), None), (Some("/work/app"), Some("build-box"))]);
}

#[test]
fn a_file_that_says_none_has_none_and_the_template_makes_none() {
    assert!(Config::default().voice_terms.is_empty());
    assert!(parsed("").voice_terms.is_empty());
    assert!(parsed(TEMPLATE).voice_terms.is_empty());
}

#[test]
fn the_example_of_the_template_is_an_entry_that_is_kept() {
    let from = TEMPLATE.lines().position(|line| line == "# [[voice_term]]").expect("the template shows one entry");
    let sample: String = TEMPLATE.lines().skip(from).take_while(|line| line.starts_with("# ")).map(|line| format!("{}\n", &line[2..])).collect();
    let config = parsed(&sample);
    assert_eq!(pairs(&config), [("курсио", "Cursio")], "{sample}");
    assert_eq!(config.voice_terms[0].project.as_deref(), Some("~/code/cursio"));
}

#[test]
fn what_a_file_says_is_held_to_the_rule_that_a_window_saves_by_and_the_first_of_two_that_disagree_stays() {
    let config = parsed(
        r#"[voice]
send_words = ["send it"]

[[voice_term]]
heard = "check in"
text = "check-in"

[[voice_term]]
heard = "Check-in!"
text = "Check In"

[[voice_term]]
heard = "do it send it"
text = "Do it"

[[voice_term]]
heard = ""
text = "nothing heard"

[[voice_term]]
heard = "run"
text = "/run"

[[voice_term]]
heard = "same"
text = "same"

[[voice_term]]
heard = "keep"
text = "Keep"
machine = "box"
"#,
    );
    assert_eq!(pairs(&config), [("check in", "check-in"), ("keep", "Keep")]);
    assert_eq!(config.voice_terms[1].machine, None, "a computer that has no project to be the place of says nothing");
}

#[test]
fn a_value_of_the_wrong_kind_costs_that_entry_and_no_other() {
    let text = "[[voice_term]]\nheard = \"one\"\ntext = \"One\"\n\n[[voice_term]]\nheard = 5\ntext = \"Five\"\n\n[[voice_term]]\nheard = \"two\"\ntext = \"Two\"\n";
    assert!(Config::parse(text).is_err(), "the strict reader refuses it, as it does for every list");
    let (config, left_out) = Config::parse_keeping_the_good_keys(text).expect("the rest of the file is read");
    assert_eq!(pairs(&config), [("one", "One"), ("two", "Two")]);
    assert!(left_out.iter().any(|left| left.key.starts_with("voice_term")), "the value that was left out is told: {left_out:?}");
}

#[test]
fn a_project_taken_out_of_the_list_keeps_its_words_in_the_file() {
    let folder = crate::os_fs::canonical(kit::folder("voice-terms-gone")).unwrap();
    let said = crate::testkit::in_toml(&folder);
    let config = parsed(&format!(
        "[projects.\"{said}\"]\nremoved = true\n\n[[voice_term]]\nheard = \"курсио\"\ntext = \"Cursio\"\nproject = \"{said}\"\n\n[[voice_term]]\nheard = \"курсио\"\ntext = \"Cursio\"\n"
    ));
    assert!(config.project_removed(&folder), "the project is out of the lists");
    assert_eq!(config.voice_terms.len(), 2, "its words stay where they were written, so that a project that is put back has them again");
    assert_eq!(config.voice_terms[0].project.as_deref().map(std::path::Path::new), Some(folder.as_path()));
}
