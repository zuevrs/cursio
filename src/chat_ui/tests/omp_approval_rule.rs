//! omp's approval mode as the mode of the access chip, as data with no window: the four values and their words, the levels the table gives them, which Thread is given the chip, and how the
//! value is read from what `omp config` says. The window tests (`window_tests::omp_approval_chip`) press the chip and read what it draws; no real omp is run here.

use crate::chat_options::{Footer, ModeControl};
use crate::chat_ui::access::{self, Level, TABLE, level_of};
use crate::chat_ui::omp_approval::{self, ID, VALUES};
use crate::omp_config::{Error, Out, Runner};
use crate::vendors::{ModeKind, VendorId};
use std::sync::Mutex;

fn footer_of(control: ModeControl) -> Footer {
    Footer { model: None, mode: Some(control), others: Vec::new() }
}

fn plan_in(value: &str) -> access::Plan {
    access::plan_of("omp", &footer_of(omp_approval::control(value)), None).expect("omp has a chip once the approval is known")
}

#[test]
fn the_four_values_are_omps_own_in_the_order_of_its_docs_and_carry_the_words_of_the_levels() {
    assert_eq!(ID, "tools.approvalMode");
    assert_eq!(VALUES, ["always-ask", "always-ask-cached", "write", "yolo"]);
    let titles: Vec<&str> = VALUES.iter().map(|value| omp_approval::title_of(value)).collect();
    assert_eq!(titles, ["Supervised", "Ask and remember", "Auto-accept edits", "Full access"]);
    assert_eq!(omp_approval::note_of("always-ask"), "Ask before commands and file changes.");
    assert_eq!(omp_approval::note_of("write"), "Apply edits, ask before other actions.");
    assert_eq!(omp_approval::note_of("yolo"), "Run commands and edits without asking.");
    assert_eq!(omp_approval::note_of("always-ask-cached"), "Ask before commands, edits and reading new files.");
    assert_eq!((omp_approval::title_of("a mode of a newer omp"), omp_approval::note_of("a mode of a newer omp")), ("", ""));
}

#[test]
fn the_mode_that_stands_in_the_footer_lights_the_value_omp_holds_and_names_what_it_is() {
    for value in VALUES {
        let control = omp_approval::control(value);
        // Mended for the owner's A1399: the value that omp begins in (`yolo`) is its usual one and leaves no mark on the chip of the model; every other value is a choice and does.
        assert_eq!((control.id.as_str(), control.name.as_str(), control.usual), (ID, "Approval mode", value == "yolo"), "{value}");
        assert_eq!(control.rows.iter().map(|row| row.value.as_str()).collect::<Vec<_>>(), VALUES, "{value}: a row for each of the four, in omp's order");
        assert_eq!(control.rows.iter().filter(|row| row.current).map(|row| row.value.as_str()).collect::<Vec<_>>(), [value], "{value}: one lit row, the one omp holds");
        assert_eq!(control.chip, omp_approval::title_of(value), "{value}: the chip says the title of the value");
        assert_eq!(control.bar, control.chip, "{value}: and so does the narrow bar");
    }
    // A mode that a newer omp has is said as omp worded it, with no row lit: the four rows are still a way to any of the values.
    let newer = omp_approval::control("ask-twice");
    assert_eq!((newer.chip.as_str(), newer.bar.as_str()), ("ask-twice", "ask-twice"));
    assert!(newer.rows.iter().all(|row| !row.current) && newer.rows.len() == 4);
}

#[test]
fn the_chip_is_the_levels_of_the_table_with_the_value_that_asks_for_more_a_row_under_them() {
    // The usual of omp, which asks nothing: Full access, the warm one.
    let plan = plan_in("yolo");
    assert_eq!((plan.option.as_str(), plan.current.as_str(), plan.level, plan.words.as_str()), (ID, "yolo", Some(Level::Full), "Full access"));
    let rows: Vec<_> = plan.rows.iter().map(|row| (row.level, row.value.as_str(), row.title.as_str(), row.current)).collect();
    assert_eq!(
        rows,
        [(Level::Supervised, "always-ask", "Supervised", false), (Level::AutoEdits, "write", "Auto-accept edits", false), (Level::Full, "yolo", "Full access", true)],
        "the three levels, from the most careful to the freest, omp's own value for each"
    );
    let others: Vec<_> = plan.others.iter().map(|row| (row.value.as_str(), row.title.as_str(), row.current)).collect();
    assert_eq!(others, [("always-ask-cached", "Ask and remember", false)], "the value that is no level has its row under the levels, in omp's words");
    assert!(plan.plan.is_none() && plan.own.is_none(), "omp has no plan to switch here and the menu is the levels, not omp's own list");

    for (value, level, words) in [("always-ask", Level::Supervised, "Supervised"), ("write", Level::AutoEdits, "Auto-accept edits")] {
        let plan = plan_in(value);
        assert_eq!((plan.level, plan.words.as_str()), (Some(level), words), "{value}");
        assert!(plan.rows.iter().any(|row| row.value == value && row.current), "{value}: its level's row is the lit one");
    }

    // "Ask and remember" asks about more than Supervised does, so it is no level: the chip says omp's own words, and no level row is lit; its row under the levels is.
    let cached = plan_in("always-ask-cached");
    assert_eq!((cached.level, cached.words.as_str()), (None, "Ask and remember"));
    assert!(cached.rows.iter().all(|row| !row.current), "no level is lit: {:?}", cached.rows);
    assert_eq!(cached.others.iter().filter(|row| row.current).map(|row| row.value.as_str()).collect::<Vec<_>>(), ["always-ask-cached"]);
}

#[test]
fn the_table_gives_omp_three_levels_for_the_approval_and_none_for_the_mode_of_its_other_protocol() {
    assert_eq!(level_of(VendorId::Omp, ID, "always-ask"), Some(Level::Supervised));
    assert_eq!(level_of(VendorId::Omp, ID, "write"), Some(Level::AutoEdits));
    assert_eq!(level_of(VendorId::Omp, ID, "yolo"), Some(Level::Full));
    assert_eq!(level_of(VendorId::Omp, ID, "always-ask-cached"), None, "it asks for more than the first level, so it is none of the three");
    // `omp acp` tells a mode of its own, Default and Plan: no level, so its list stays its own.
    assert_eq!(level_of(VendorId::Omp, "mode", "default"), None);
    assert_eq!(level_of(VendorId::Omp, "mode", "plan"), None);
    // What the card of omp says each of the four values is agrees with the level the table gave it, and the cached one is read as asking.
    let look = VendorId::Omp.spec().mode_look;
    for (value, kind) in [("always-ask", ModeKind::AsksFirst), ("always-ask-cached", ModeKind::AsksFirst), ("write", ModeKind::EditsOnly), ("yolo", ModeKind::FullAccess)] {
        assert_eq!(look.mode_kind(value), Some(kind), "{value}");
    }
    assert_eq!(TABLE.iter().filter(|fact| fact.agent == VendorId::Omp).count(), 3, "three facts of omp, none of them for an option the session tells");
}

#[test]
fn a_start_line_that_sets_the_mode_is_given_no_chip_and_any_other_is() {
    for line in [
        "omp --yolo",
        "omp --auto-approve",
        "omp --approval-mode write",
        "omp --approval-mode=always-ask",
        "omp --mode rpc --approval-mode yolo",
        "omp --plan-yolo",
        "omp --plan-yolo-into=write",
        "omp --plan-yolo-into write",
        "cursio acp -- omp --mode rpc --auto-approve",
        "omp \"--yolo\"",
    ] {
        assert!(omp_approval::pinned_by(line), "{line}: the run has its own mode, so a change of the config would not reach it");
    }
    for line in [
        "omp",
        "omp --mode rpc",
        "cursio acp --approve read -- omp --mode rpc",
        "omp --model yolo",
        "omp --plan sonnet",
        "omp --yolo-not-a-flag",
        "omp --approval-modes",
        "omp --auto-approve-not",
        "omp --plan-yolo-intofoo",
    ] {
        assert!(!omp_approval::pinned_by(line), "{line}: nothing of the mode is set by the words");
    }
}

/// `omp config get` as a program that answers each way in a fixed form and writes down what it was asked.
struct Says {
    json: Result<Out, Error>,
    plain: Option<Out>,
    calls: Mutex<Vec<String>>,
}

impl Says {
    fn new(json: Result<Out, Error>, plain: Option<Out>) -> Self {
        Self { json, plain, calls: Mutex::new(Vec::new()) }
    }

    fn calls(&self) -> Vec<String> {
        self.calls.lock().unwrap().clone()
    }
}

impl Runner for Says {
    fn run(&self, args: &[String]) -> Result<Out, Error> {
        self.calls.lock().unwrap().push(args.join(" "));
        if args.last().map(String::as_str) == Some("--json") {
            self.json.clone()
        } else {
            self.plain.clone().ok_or_else(|| Error::Failed("a plain `config get` was not expected".to_string()))
        }
    }
}

fn out(stdout: &str, status: i32, stderr: &str) -> Out {
    Out { stdout: stdout.to_string(), stderr: stderr.to_string(), status }
}

const ASKED: &str = "config get tools.approvalMode --json";

#[test]
fn the_value_is_read_from_the_json_of_omps_config_and_from_its_plain_line_where_the_json_is_not_in_the_form() {
    // The form the sheet reads every setting in: one call.
    let json = r#"{"key":"tools.approvalMode","value":"write","type":"enum","description":"When omp asks before a tool runs"}"#;
    let runner = Says::new(Ok(out(json, 0, "")), None);
    assert_eq!(omp_approval::read_value(&runner), Ok("write".to_string()));
    assert_eq!(runner.calls(), [ASKED], "one call, in the form the sheet asks it");

    // An omp whose `--json` is not the object the sheet reads says the plain line; one of the four is taken, with the quotes some print it with.
    for (plain, wanted) in [("yolo\n", "yolo"), ("\"always-ask-cached\"\n", "always-ask-cached"), ("  write  \n", "write")] {
        let runner = Says::new(Ok(out("yolo", 0, "")), Some(out(plain, 0, "")));
        assert_eq!(omp_approval::read_value(&runner), Ok(wanted.to_string()), "{plain:?}");
        assert_eq!(runner.calls(), [ASKED, "config get tools.approvalMode"], "{plain:?}: the json first, then the plain line");
    }
    // A plain line that is none of the four is no value: the chip is not made of what is not known.
    let runner = Says::new(Ok(out("not json", 0, "")), Some(out("banana\n", 0, "")));
    assert!(matches!(omp_approval::read_value(&runner), Err(Error::Format(_))));
    let runner = Says::new(Ok(out("not json", 0, "")), Some(out("yolo", 1, "Error: boom")));
    assert!(matches!(omp_approval::read_value(&runner), Err(Error::Format(_))), "a plain call that failed says nothing");
}

#[test]
fn a_value_that_omp_does_not_give_a_string_is_no_value_and_its_errors_are_its_own() {
    // The setting with no value, a redacted one or a number: nothing to put on a chip.
    for json in [
        r#"{"key":"tools.approvalMode","type":"enum","description":"x"}"#,
        r#"{"key":"tools.approvalMode","value":null,"type":"enum","description":"x"}"#,
        r#"{"key":"tools.approvalMode","value":3,"type":"enum","description":"x"}"#,
        r#"{"key":"tools.approvalMode","value":"yolo","redacted":true,"type":"enum","description":"x"}"#,
    ] {
        let runner = Says::new(Ok(out(json, 0, "")), None);
        assert!(matches!(omp_approval::read_value(&runner), Err(Error::Format(_))), "{json}");
        assert_eq!(runner.calls(), [ASKED], "{json}: an answer in the form that has no value is not asked again in another");
    }
    // An omp that has no such setting, or that did not run, is told as it is: no plain call after it.
    let runner = Says::new(Ok(out("", 1, "Error: Unknown setting: tools.approvalMode")), None);
    assert!(matches!(omp_approval::read_value(&runner), Err(Error::Unknown(_))));
    assert_eq!(runner.calls(), [ASKED]);
    let runner = Says::new(Err(Error::NoOmp("omp was not found".to_string())), None);
    assert!(matches!(omp_approval::read_value(&runner), Err(Error::NoOmp(_))));
    assert_eq!(runner.calls(), [ASKED]);
    // A value of a newer omp is read as it is said, and the control says it.
    let runner = Says::new(Ok(out(r#"{"key":"tools.approvalMode","value":"ask-twice","type":"enum","description":"x"}"#, 0, "")), None);
    assert_eq!(omp_approval::read_value(&runner), Ok("ask-twice".to_string()));
}
