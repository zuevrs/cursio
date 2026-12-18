//! Tests only: the line `Context breakdown` of omp's page (`context.rs`): which button follows how the extension stands, that a named profile and a file that is not Cursio's have none, that the
//! first press writes nothing and the second puts in the one file, and that a press of the line has an answer of its own that the card's presses neither hold up nor let go of. Every file is in a
//! folder of the test's own: nothing of this computer's omp is read, written or run.

use super::context::{self, Breakdown, Offer, Tone};
use super::*;
use crate::plugins::omp_context::{self, Around, Standing};
use crate::testkit::scratch::fresh;

fn standing(standing: Standing) -> Breakdown {
    Breakdown { standing, profile: None }
}

/// What `Presses` holds after a press of the line began and, unless it goes on, ended with `course`.
fn after(press: Press, course: Course) -> (Presses, Instant) {
    let mut presses = Presses::default();
    let now = Instant::now();
    assert_eq!(presses.begin(welcome::Agent::Omp, press, None, now), Begin::Started);
    if !matches!(course, Course::Going(_)) {
        presses.end(welcome::Agent::Omp, press, course, now);
    }
    (presses, now)
}

/// A home of the test's own, with the places of the page in it.
fn a_home(name: &str) -> (PathBuf, Places) {
    let home = fresh(name);
    let places = Places::under(&home);
    (home, places)
}

fn file_of(places: &Places) -> PathBuf {
    omp_context::file_in(&places.omp_folder())
}

#[test]
fn the_button_follows_how_the_extension_stands_and_a_named_profile_has_none() {
    let offered = |breakdown: &Breakdown| context::facts(breakdown, None, None, None).offer;
    assert_eq!(offered(&standing(Standing::Absent)), Offer::Install);
    assert_eq!(offered(&standing(Standing::Current)), Offer::TakeOut);
    assert_eq!(offered(&standing(Standing::Older)), Offer::Update);
    assert_eq!(offered(&standing(Standing::Left("x is somebody else's file".to_string()))), Offer::Nothing);
    // A profile reads its own folder: the file is not put in the one it does not read, and the line names the profile, so that a person knows why there is no button.
    for how in [Standing::Absent, Standing::Current, Standing::Older] {
        let named = Breakdown { standing: how.clone(), profile: Some("work".to_string()) };
        let facts = context::facts(&named, None, None, None);
        assert_eq!(facts.offer, Offer::Nothing, "{how:?}");
        assert!(facts.says.iter().any(|(text, tone)| *tone == Tone::Warn && text.contains("work")), "{how:?}: {:?}", facts.says);
    }
}

#[test]
fn a_file_that_is_not_cursios_is_said_with_its_reason_and_has_no_button() {
    let why = "/home/x/.omp/agent/extensions/cursio-context.ts is somebody else's file, not Cursio's";
    let facts = context::facts(&standing(Standing::Left(why.to_string())), None, None, None);
    assert_eq!(facts.offer, Offer::Nothing);
    assert!(facts.says.contains(&(why.to_string(), Tone::Warn)), "{:?}", facts.says);
}

#[test]
fn a_press_that_goes_on_has_no_second_button_and_one_that_failed_says_why_and_offers_the_press_again() {
    let (going, now) = after(Press::ContextIn, Course::Going(None));
    let facts = context::facts(&standing(Standing::Absent), None, going.context(welcome::Agent::Omp, now), None);
    assert_eq!(facts.offer, Offer::Nothing, "a press that goes on has no button for another");
    let lines = vec!["The extension could not be put in omp".to_string(), "omp: it cannot write".to_string()];
    let (failed, now) = after(Press::ContextIn, Course::Failed(lines.clone()));
    let facts = context::facts(&standing(Standing::Absent), None, failed.context(welcome::Agent::Omp, now), None);
    assert_eq!(facts.offer, Offer::Install, "the file is not there: the button is offered again");
    for line in &lines {
        assert!(facts.says.contains(&(line.clone(), Tone::Danger)), "{line}: {:?}", facts.says);
    }
}

#[test]
fn what_a_press_that_put_the_file_in_came_to_is_said_only_while_the_file_is_there() {
    let (done, now) = after(Press::ContextIn, Course::Done(Some("A note".to_string())));
    let says = |breakdown: &Breakdown| context::facts(breakdown, None, done.context(welcome::Agent::Omp, now), None).says;
    assert!(says(&standing(Standing::Current)).contains(&("A note".to_string(), Tone::Quiet)));
    assert!(!says(&standing(Standing::Absent)).iter().any(|(text, _)| text == "A note"), "the file is gone since: the note is not true of it");
}

#[test]
fn the_lines_of_a_look_are_shown_only_to_the_button_that_does_what_they_say() {
    let lines = vec!["would write /x/cursio-context.ts: 144 lines".to_string()];
    let looked = |breakdown: &Breakdown, remove: bool| context::facts(breakdown, None, None, Some((remove, lines.as_slice())));
    let (absent, current) = (standing(Standing::Absent), standing(Standing::Current));
    assert!(looked(&absent, false).confirming && looked(&current, true).confirming);
    // A look at taking out is no look at an extension that is not there, and a look at putting in is none at one that is: the file changed since it was read.
    assert!(!looked(&absent, true).confirming && !looked(&current, false).confirming);
    assert!(looked(&absent, false).says.contains(&(lines[0].clone(), Tone::Plain)));
    assert!(!looked(&absent, true).says.iter().any(|(text, _)| *text == lines[0]));
}

#[test]
fn an_omp_that_gives_an_extension_no_breakdown_is_said_and_one_that_does_or_is_not_known_is_not() {
    let warned = |version: Option<&str>| context::facts(&standing(Standing::Absent), version, None, None).says.iter().any(|(text, tone)| *tone == Tone::Warn && version.is_some_and(|version| text.contains(version)));
    assert!(warned(Some("18.6.1")) && warned(Some("19.0.0")));
    assert!(!warned(Some(omp_context::FIRST_WITH)) && !warned(Some("19.7.1")) && !warned(None));
}

#[test]
fn the_look_writes_nothing_and_the_second_press_writes_the_one_file_that_cursio_puts_there() {
    let (_home, places) = a_home("settings_omp_context_in");
    let (file, around) = (file_of(&places), Around::default());
    let lines = context::look(&places, &around, false);
    assert!(lines.iter().any(|line| line.contains("cursio-context.ts")), "it says which file: {lines:?}");
    assert!(lines.iter().all(|line| !line.contains("nothing was written")), "the page says that in its own words: {lines:?}");
    assert!(!file.exists(), "the first press writes nothing");
    assert_eq!(Breakdown::read(&places).standing, Standing::Absent);
    let done = context::change(&places, &around, false);
    assert!(matches!(done, Ok(Some(_))), "{done:?}");
    assert_eq!(std::fs::read_to_string(&file).unwrap(), omp_context::SOURCE);
    assert_eq!(Breakdown::read(&places).standing, Standing::Current);
    // It comes out again, as the file of Cursio's does, after a look that says that it would.
    assert!(context::look(&places, &around, true).iter().any(|line| line.contains("would remove")));
    assert!(file.exists(), "the look at taking out writes nothing either");
    assert_eq!(context::change(&places, &around, true), Ok(None));
    assert!(!file.exists());
}

#[test]
fn a_file_that_is_not_cursios_is_left_as_it_is_and_a_named_profile_is_given_nothing() {
    let (_home, places) = a_home("settings_omp_context_left");
    let file = file_of(&places);
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(&file, "// my own extension\n").unwrap();
    assert!(matches!(Breakdown::read(&places).standing, Standing::Left(_)));
    for remove in [false, true] {
        let lines = context::change(&places, &Around::default(), remove).expect_err("a file of somebody else's is not touched");
        assert_eq!(lines[0], context::failed(remove), "what could not be done comes first");
        assert!(lines.iter().any(|line| line.contains("somebody else's")), "{lines:?}");
    }
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "// my own extension\n");
    std::fs::remove_file(&file).unwrap();
    let named = Around { profile: Some("work".to_string()), version: None };
    assert!(context::change(&places, &named, false).is_err());
    assert!(!file.exists(), "a named profile reads its own folder: nothing is put in this one");
}

#[test]
fn a_window_that_keeps_its_data_apart_reads_the_file_and_writes_nothing() {
    let (home, _) = a_home("settings_omp_context_trial");
    let places = Places::trial_under(&fresh("settings_omp_context_trial_data"), &home);
    let lines = context::look(&places, &Around::default(), false);
    assert!(lines.iter().any(|line| line.contains("leaves the folders of the agents as they are")), "{lines:?}");
    assert!(context::change(&places, &Around::default(), false).is_err());
    assert!(!file_of(&places).exists());
}

#[test]
fn a_press_of_the_extension_neither_holds_up_the_card_nor_lets_go_of_its_answers() {
    let (omp, now) = (welcome::Agent::Omp, Instant::now());
    // What the extension said went wrong is the line's own: the card's `said` does not carry it, and a Set up that begins does not let go of it.
    let mut presses = Presses::default();
    assert_eq!(presses.begin(omp, Press::ContextIn, None, now), Begin::Started);
    presses.end(omp, Press::ContextIn, Course::Failed(vec!["it failed".to_string()]), now);
    assert!(presses.said(omp, now).is_empty());
    assert_eq!(presses.begin(omp, Press::SetUp, None, now), Begin::Started);
    assert!(presses.context(omp, now).is_some_and(|record| matches!(record.course, Course::Failed(_))));
    // While a press of the line goes on, the files of the card are not held: no agent's Set up waits for it, and no row says that its files are changed.
    let mut presses = Presses::default();
    assert_eq!(presses.begin(omp, Press::ContextOut, None, now), Begin::Started);
    assert_eq!(presses.files_going(), None);
    assert_eq!(presses.begin(welcome::Agent::Codex, Press::SetUp, None, now), Begin::Started);
    // A second press of the same line joins the first and starts no second job.
    assert_eq!(presses.begin(omp, Press::ContextOut, None, now), Begin::Joined);
}
