//! The first menu of an agent whose own settings force the level of effort, as data with no window (`build176_switch_keeps_the_picks`, s3; A635 and A636):
//! where `CLAUDE_CODE_EFFORT_LEVEL` is set (in Cursio's own environment, or in the `env` of a settings file) the menu has NO row `Effort` and no block of levels, and
//! says the level and where it is set in one quiet line in the block's place; where it is not set, or says `auto`, the plan is exactly what it always was.

use crate::chat_options::{self, ModelControl};
use crate::testkit::chat_options::fixtures;
use crate::chat_ui::effort_card;
use crate::chat_ui::model_menu::{self, Part};
use crate::testkit::vendors::forced_effort::{EnvPin, pin_environment_in_test};
use std::path::PathBuf;

pub(super) const KEY: &str = "CLAUDE_CODE_EFFORT_LEVEL";
// MENDED to the new fact (build196 e3, rule 8): the line said `Set in your Claude settings (CLAUDE_CODE_EFFORT_LEVEL)`; the name of the variable is gone from it (A635, A656: «для клода
// конечно костыльно выглядит»), and a test at the end says so for both places.
const IN_SETTINGS: &str = "Set in your Claude settings";

/// A person's home folder for one test: the Claude settings file with `env` in it (none: no file), held as the home of this test thread, and the environment of the
/// process held at `process` and nothing else. The folder is gone and both are put back when it is dropped, also when the test panics. `ran_level_plan` has the same homes.
pub(super) struct Person {
    dir: PathBuf,
    _home: crate::testkit::procinfo::HomePin,
    _env: EnvPin,
}

impl Person {
    pub(super) fn new(name: &str, env: Option<&str>, process: &[(&str, &str)]) -> Person {
        let dir = std::env::temp_dir().join(format!("cursio-forced-plan-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("home/.claude")).unwrap();
        std::fs::create_dir_all(dir.join("project")).unwrap();
        if let Some(env) = env {
            std::fs::write(dir.join("home/.claude/settings.json"), format!(r#"{{"model":"x","env":{env}}}"#)).unwrap();
        }
        Person { _home: crate::testkit::procinfo::pin_home_in_test(dir.join("home")), _env: pin_environment_in_test(process), dir }
    }

    /// The folder that a Thread of this person works in: it has no settings of its own.
    pub(super) fn project(&self) -> String {
        self.dir.join("project").to_string_lossy().into_owned()
    }

    pub(super) fn says(level: &str) -> String {
        format!(r#"{{"{KEY}":"{level}"}}"#)
    }
}

impl Drop for Person {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn control(who: &str, said: &serde_json::Value, cwd: &str) -> ModelControl {
    chat_options::footer_in(who, &fixtures::learned(said), Some(cwd)).model.expect("a chip of the model")
}

/// The rows of the first menu, as (row, what it says is on).
fn plan(control: &ModelControl) -> Vec<(Part, String)> {
    model_menu::rows(control).into_iter().map(|row| (row.part, row.value)).collect()
}

#[test]
fn a_level_that_the_settings_of_the_person_force_is_said_in_one_line_and_not_offered() {
    let person = Person::new("forced", Some(&Person::says("max")), &[]);
    let control = control("Claude Code", &fixtures::claude_code(), &person.project());
    // The menu has no row of Effort and no block of levels: the plan of the rows is the model's alone.
    assert_eq!(plan(&control), [(Part::Model, "Default (recommended)".to_string())]);
    assert!(control.levels.is_empty() && control.levels_id.is_none(), "{control:?}");
    // MENDED to the new fact (`fix294_claude_forced_level_respected`, rule 8): this said that the chip had no level. The chip says the level that is IN FORCE, as the line does: the Thread's own
    // pick would not be what the agent runs at, and nothing in the Thread can move it.
    assert_eq!(control.level.as_deref(), Some("Max"), "{control:?}");
    assert_eq!(crate::chat_ui::cards::level_words(&control).as_deref(), Some("Max"), "the word that the chip says after the model's name");
    assert!(!effort_card::takes_a_card(&control), "no slider for a level that nothing can move");
    // In the block's place stands one line: the level in the agent's own name for it, and where it is set.
    assert_eq!(model_menu::quiet_line(&control), Some(("Max".to_string(), IN_SETTINGS.to_string())));
    assert_eq!(control.forced.as_ref().map(|forced| forced.id.as_str()), Some("effort"), "the id of the option, so that a pick of it is not sent");
}

#[test]
fn without_the_key_the_plan_is_exactly_what_it_always_was() {
    let person = Person::new("free", None, &[]);
    let (who, said, cwd) = ("Claude Code", fixtures::claude_code(), person.project());
    let today = chat_options::footer(who, &fixtures::learned(&said));
    assert_eq!(chat_options::footer_in(who, &fixtures::learned(&said), Some(&cwd)), today, "the whole footer is the same");
    let control = control(who, &said, &cwd);
    assert_eq!(plan(&control), [(Part::Effort, "Default".to_string()), (Part::Model, "Default (recommended)".to_string())]);
    assert_eq!(model_menu::quiet_line(&control), None);
    assert!(effort_card::takes_a_card(&control), "the slider is there");
    // A settings file that has other keys and no such one forces nothing either.
    let other = Person::new("other-keys", Some(r#"{"ANTHROPIC_MODEL":"x"}"#), &[]);
    assert_eq!(chat_options::footer_in(who, &fixtures::learned(&said), Some(&other.project())), today);
}

#[test]
fn a_word_that_is_no_level_forces_nothing_in_a_file_or_in_the_environment() {
    for word in ["auto", "unset", "", "ultrathink"] {
        let person = Person::new("no-level", Some(&Person::says(word)), &[]);
        let (who, said) = ("Claude Code", fixtures::claude_code());
        let today = chat_options::footer(who, &fixtures::learned(&said));
        assert_eq!(chat_options::footer_in(who, &fixtures::learned(&said), Some(&person.project())), today, "{word:?} in the file");
        drop(person);
        // The environment says it and the file says a level: the environment is first, and it forces none.
        let person = Person::new("no-level-env", Some(&Person::says("max")), &[(KEY, word)]);
        assert_eq!(chat_options::footer_in(who, &fixtures::learned(&said), Some(&person.project())), today, "{word:?} in the environment, over a file that says max");
    }
}

#[test]
fn the_environment_of_cursio_is_first_and_says_so() {
    let person = Person::new("env-first", Some(&Person::says("max")), &[(KEY, "Low")]);
    let control = control("Claude Code", &fixtures::claude_code(), &person.project());
    // MENDED to the new fact (build196 e3): the words are `Set in your environment`, with no variable's name in them.
    assert_eq!(model_menu::quiet_line(&control), Some(("Low".to_string(), "Set in your environment".to_string())));
    assert_eq!(plan(&control), [(Part::Model, "Default (recommended)".to_string())]);
}

#[test]
fn an_agent_whose_card_knows_no_such_setting_is_never_forced_by_the_one_that_does() {
    let person = Person::new("another", Some(&Person::says("max")), &[(KEY, "max")]);
    for (who, said) in [("Codex", fixtures::codex()), ("omp", fixtures::omp_reasoning()), ("Pi", fixtures::pi())] {
        let today = chat_options::footer(who, &fixtures::learned(&said));
        assert_eq!(chat_options::footer_in(who, &fixtures::learned(&said), Some(&person.project())), today, "{who}");
    }
}

#[test]
fn a_thread_on_another_computer_is_not_told_that_the_files_of_this_one_force_its_level() {
    // The settings of an agent are where it runs: a person whose files here say `max` still has the slider in a Thread that runs on another computer.
    let person = Person::new("elsewhere", Some(&Person::says("max")), &[(KEY, "max")]);
    let (who, said) = ("Claude Code", fixtures::claude_code());
    let today = chat_options::footer(who, &fixtures::learned(&said));
    assert_eq!(chat_options::footer_in(who, &fixtures::learned(&said), None), today, "no folder here: the footer as the agent says it");
    // The same Thread on this computer is forced, so that the place is the only difference.
    let here = chat_options::footer_in(who, &fixtures::learned(&said), Some(&person.project())).model.expect("a chip of the model");
    assert!(here.forced.is_some() && here.levels.is_empty(), "{here:?}");
}

// ---- the words (build196 e3, kept by fix294_claude_forced_level_respected) -----------------------------------------------------------------------

#[test]
fn the_line_of_where_the_level_is_set_names_no_variable() {
    // MENDED to the new fact (`fix294_claude_forced_level_respected`, rule 8): this test also said that an adapter with the door kept its levels and its slider (`footer_in(.., true)`). There is no
    // door any more, so that half is gone; the half that stays is the words: the line names no variable, neither for the person's file nor for the environment of Cursio.
    let person = Person::new("words", Some(&Person::says("max")), &[]);
    let (who, said) = ("Claude Code", fixtures::claude_code());
    let words_of = |person: &Person| model_menu::quiet_line(&control(who, &said, &person.project())).expect("the line of where the level is set").1;
    let in_file = words_of(&person);
    assert_eq!(in_file, "Set in your Claude settings");
    let by_environment = Person::new("words-env", None, &[(KEY, "low")]);
    let in_environment = words_of(&by_environment);
    assert_eq!(in_environment, "Set in your environment");
    for words in [in_file, in_environment] {
        assert!(!words.contains("CLAUDE_") && !words.contains(KEY) && !words.contains('('), "{words}");
    }
}
