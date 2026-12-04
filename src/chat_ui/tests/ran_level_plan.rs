//! The first menu of Claude Code where the agent's own report says that its last turn RAN at another level than the one that was set, as data with no window (`build203_claude_level_in_force`,
//! items 2 and 3): the chip says the level that ran and the control carries the words of ONE quiet line (`ModelControl::ran`, `Claude ran max`). Where the turn ran at the pick, where no report
//! has come, where the pick was made after the report, where nothing was set, and for another agent, the footer is what it always was.

use super::forced_level_plan::{KEY, Person};
use crate::chat;
use crate::chat_options::{self, Footer, ModelControl, Ran};
use crate::testkit::chat_options::fixtures;
use crate::chat_ui::model_menu;
use crate::chat_ui::newroom::menus;
use crate::chat_ui::{MENU_SMALL_LINE, S1};

const WHO: &str = "Claude Code";

/// The adapter of Claude Code with its effort at `pick` (`default` is its word for none).
fn claude_at(pick: &str) -> Vec<chat::Setting> {
    let mut settings = fixtures::learned(&fixtures::claude_code());
    settings.iter_mut().find(|setting| setting.id == "effort").expect("the effort option").current = pick.to_string();
    settings
}

/// What Claude said its last turn ran at, with the pick that the Thread had when it said so.
fn said(level: &str, pick: Option<&str>) -> Ran {
    Ran { level: level.to_string(), pick: pick.map(str::to_string) }
}

fn footer_after(settings: &[chat::Setting], cwd: Option<&str>, report: Option<&Ran>) -> Footer {
    chat_options::footer_ran(WHO, settings, cwd, report)
}

fn control_after(settings: &[chat::Setting], cwd: Option<&str>, report: Option<&Ran>) -> ModelControl {
    footer_after(settings, cwd, report).model.expect("a chip of the model")
}

#[test]
fn a_turn_that_ran_above_the_pick_is_said_by_the_chip_and_by_one_line_and_the_pick_stays_a_pick() {
    let person = Person::new("ran-above", None, &[]);
    let (settings, cwd) = (claude_at("low"), person.project());
    let before = control_after(&settings, Some(&cwd), None);
    assert_eq!((before.level.as_deref(), before.ran.as_deref()), (Some("low"), None), "the pick as it is today: {before:?}");
    let control = control_after(&settings, Some(&cwd), Some(&said("max", Some("low"))));
    // The chip says the level that RAN, in the agent's own name for it, as it says a forced level; one line says it in words.
    assert_eq!(control.level.as_deref(), Some("Max"), "{control:?}");
    assert_eq!(crate::chat_ui::cards::level_words(&control).as_deref(), Some("Max"), "the word that the chip says after the model's name");
    assert_eq!(control.ran.as_deref(), Some("Claude ran max"));
    // The pick is still a pick: the levels, the slider and the lit level are the Thread's own, and nothing is called forced.
    assert!(control.forced.is_none() && control.levels_id == before.levels_id && !control.levels.is_empty(), "{control:?}");
    assert_eq!(control.levels, before.levels);
    assert!(control.levels.iter().any(|row| row.current && row.value == "low"), "the level that was set is still the lit one: {:?}", control.levels);
    // Nothing else moved: with the chip's level and the line put back, the footer is the one that it always was.
    let mut with = footer_after(&settings, Some(&cwd), Some(&said("max", Some("low"))));
    let model = with.model.as_mut().expect("a chip of the model");
    model.level = before.level.clone();
    model.ran = None;
    assert_eq!(with, footer_after(&settings, Some(&cwd), None));
}

#[test]
fn a_turn_that_ran_at_the_pick_changes_nothing_for_any_level_of_the_card() {
    let person = Person::new("ran-pick", None, &[]);
    let cwd = person.project();
    for level in ["low", "medium", "high", "max"] {
        let settings = claude_at(level);
        let report = Ran::heard(level.to_string(), &settings);
        assert_eq!(report.pick.as_deref(), Some(level), "the report keeps the pick that stood when it came");
        assert_eq!(footer_after(&settings, Some(&cwd), Some(&report)), chat_options::footer_in(WHO, &settings, Some(&cwd)), "{level}");
    }
}

#[test]
fn no_report_and_no_word_of_the_cards_levels_are_no_verdict() {
    let person = Person::new("ran-none", None, &[]);
    let cwd = person.project();
    for settings in [claude_at("low"), claude_at("default")] {
        let today = chat_options::footer_in(WHO, &settings, Some(&cwd));
        assert_eq!(footer_after(&settings, Some(&cwd), None), today, "no report has come");
        // A word that is no level of the card is never a verdict, whatever it says (the report is under the pick that stands, so that only the word is in question).
        let pick = chat_options::effort_pick(&settings);
        for word in ["ultra", "auto", "default", "MAX", ""] {
            let report = Ran { level: word.to_string(), pick: pick.clone() };
            assert_eq!(footer_after(&settings, Some(&cwd), Some(&report)), today, "{word:?} under {pick:?}");
        }
    }
}

#[test]
fn where_nothing_was_set_the_level_that_ran_is_said_whatever_it_is() {
    // `default` sets no level, so a turn that ran at one went against nothing that was set: this is where a file that is not read here (managed settings, another config folder) has the agent run at `max`
    // while the Thread's own option says `default` all the time.
    let person = Person::new("ran-default", None, &[]);
    let (settings, cwd) = (claude_at("default"), person.project());
    let before = control_after(&settings, Some(&cwd), None);
    assert_eq!((before.level.as_deref(), before.ran.as_deref()), (None, None), "{before:?}");
    for (level, name) in [("low", "Low"), ("high", "High"), ("max", "Max")] {
        let control = control_after(&settings, Some(&cwd), Some(&Ran::heard(level.to_string(), &settings)));
        assert_eq!((control.level.as_deref(), control.ran.as_deref()), (Some(name), Some(format!("Claude ran {level}").as_str())), "{level}");
        assert!(!control.levels.is_empty() && control.forced.is_none(), "the slider is the Thread's own and nothing is called forced: {control:?}");
    }
}

#[test]
fn a_report_belongs_to_its_turn_and_a_pick_made_since_is_no_verdict_on_it() {
    let person = Person::new("ran-stale", None, &[]);
    let cwd = person.project();
    let report = Ran::heard("max".to_string(), &claude_at("low"));
    assert_eq!(report, said("max", Some("low")));
    // The report came under `low`; the person has picked `high` since: the turn that ran before the pick is none of the pick's business.
    let high = claude_at("high");
    assert_eq!(footer_after(&high, Some(&cwd), Some(&report)), chat_options::footer_in(WHO, &high, Some(&cwd)));
    // And one that came before any pick (it was `default`) is no verdict on a pick that is made after it.
    let before_any = Ran::heard("max".to_string(), &claude_at("default"));
    assert_eq!(before_any.pick, None);
    let low = claude_at("low");
    assert_eq!(footer_after(&low, Some(&cwd), Some(&before_any)), chat_options::footer_in(WHO, &low, Some(&cwd)));
    // Put back to the pick that the report came under, it speaks again.
    assert!(control_after(&claude_at("low"), Some(&cwd), Some(&report)).ran.is_some());
}

#[test]
fn another_agent_is_never_told_what_claude_ran() {
    let person = Person::new("ran-another", None, &[]);
    let cwd = person.project();
    for (who, said_by) in [("Codex", fixtures::codex()), ("omp", fixtures::omp_reasoning()), ("Pi", fixtures::pi())] {
        let settings = fixtures::learned(&said_by);
        let today = chat_options::footer_in(who, &settings, Some(&cwd));
        for report in [Ran::heard("max".to_string(), &settings), said("max", Some("low")), said("low", None)] {
            assert_eq!(chat_options::footer_ran(who, &settings, Some(&cwd), Some(&report)), today, "{who}: {report:?}");
        }
    }
}

#[test]
fn a_level_forced_by_the_environment_keeps_its_line_and_a_turn_that_ran_otherwise_adds_one_under_it() {
    let person = Person::new("ran-env", None, &[(KEY, "max")]);
    let (settings, cwd) = (claude_at("default"), person.project());
    let forced = control_after(&settings, Some(&cwd), None);
    assert_eq!(model_menu::quiet_line(&forced), Some(("Max".to_string(), "Set in your environment".to_string())));
    // Claude ran what the environment forced: nothing is added to what the person is told.
    assert_eq!(footer_after(&settings, Some(&cwd), Some(&said("max", None))), footer_after(&settings, Some(&cwd), None));
    // Claude says it ran `low` (a file that outranks the environment, a project that has its own): the chip says low, the line of the force stays, and one more says what ran.
    let control = control_after(&settings, Some(&cwd), Some(&said("low", None)));
    assert_eq!((control.level.as_deref(), control.ran.as_deref()), (Some("Low"), Some("Claude ran low")), "{control:?}");
    assert_eq!(model_menu::quiet_line(&control), Some(("Max".to_string(), "Set in your environment".to_string())));
    assert!(control.levels.is_empty() && control.levels_id.is_none(), "a forced level has no slider and the line does not bring one: {control:?}");
}

#[test]
fn a_level_forced_by_the_settings_file_keeps_its_line_and_a_turn_that_ran_otherwise_adds_one_under_it() {
    let person = Person::new("ran-file", Some(&Person::says("high")), &[]);
    let (settings, cwd) = (claude_at("default"), person.project());
    assert_eq!(footer_after(&settings, Some(&cwd), Some(&said("high", None))), footer_after(&settings, Some(&cwd), None), "it ran what the file forced");
    let control = control_after(&settings, Some(&cwd), Some(&said("max", None)));
    assert_eq!((control.level.as_deref(), control.ran.as_deref()), (Some("Max"), Some("Claude ran max")), "{control:?}");
    assert_eq!(model_menu::quiet_line(&control), Some(("High".to_string(), "Set in your Claude settings".to_string())));
}

#[test]
fn a_pick_that_claude_overrode_is_said_for_a_thread_on_another_computer_too() {
    // The files that force a level are read where the agent runs, and nothing here can read another computer's; but what Claude said it ran is Claude's own word, wherever it runs.
    let settings = claude_at("low");
    let control = control_after(&settings, None, Some(&said("max", Some("low"))));
    assert_eq!((control.level.as_deref(), control.ran.as_deref()), (Some("Max"), Some("Claude ran max")), "{control:?}");
    assert!(control.forced.is_none(), "no force is called for a computer that cannot be read: {control:?}");
}

#[test]
fn the_line_is_counted_in_the_height_of_the_menu_and_the_menu_without_it_is_as_tall_as_it_was() {
    let person = Person::new("ran-height", None, &[]);
    let (settings, cwd) = (claude_at("low"), person.project());
    let without = control_after(&settings, Some(&cwd), None);
    let with = control_after(&settings, Some(&cwd), Some(&said("max", Some("low"))));
    assert_eq!(menus::first(&without, 0, false), menus::first(&control_after(&settings, Some(&cwd), Some(&said("low", Some("low")))), 0, false), "a report that equals the pick adds nothing");
    // The air between the block and the line (2), over and under the words (4 and 4) and one line of small print (15), and no hairline.
    let more = menus::first(&with, 0, false) - menus::first(&without, 0, false);
    assert!((more - (2.0 + 2.0 * S1 + MENU_SMALL_LINE)).abs() < 0.01, "{more}");
}
