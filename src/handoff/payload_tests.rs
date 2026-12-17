//! What a switch sends (`handoff::payload`): one payload for the preview and the go, the parts that the person pinned or left out, a pin that will not fit, and what each part says of itself. No window, no
//! model and no disk: the brief is made by hand.

use super::back::{Plan, Start, Visit, Why};
use super::payload::{Basis, Blocked, Choices, Estimate, Gives, Part, Route, Row, Standing, Unit, VERSION, carries, left_by_person, prepare};
use super::{Brief, DEFAULT_LIMIT, Extras, HandoffMode, Origin};
use crate::acp::{Step, StepStatus};

const PATCH: &str = "diff --git a/src/login.rs b/src/login.rs\n--- a/src/login.rs\n+++ b/src/login.rs\n@@ -1,2 +1,3 @@\n fn login() {}\n-old\n+new\n+more\n";

fn brief() -> Brief {
    Brief {
        origin: Origin { product: "Claude Code".into(), session: Some("abc-123".into()), folder: "/w/app".into(), branch: Some("main".into()) },
        goal: "Fix the login bug".into(),
        asked: vec!["Fix the login bug".into(), "Now the tests".into(), "And the docs".into()],
        asks: 3,
        touched: vec!["src/login.rs".into(), "src/token.rs".into()],
        plan: vec![Step { what: "Renew the token".into(), status: StepStatus::Done }, Step { what: "Add tests".into(), status: StepStatus::Doing }],
        last: "The token is renewed.".into(),
        last_len: 21,
    }
}

fn first() -> Plan {
    Plan { start: Start::First, delta: None }
}

fn made(brief: &Brief, mode: HandoffMode, extras: &Extras, limit: usize, trip: &Plan) -> super::payload::Payload {
    prepare(&Basis { brief, mode, extras, limit, to: "Codex", trip, context: &[] })
}

fn row(rows: &[Row], part: Part) -> &Row {
    rows.iter().find(|row| row.part == part).expect("every part has a row")
}

#[test]
fn the_words_of_a_payload_are_the_words_of_the_brief_and_the_same_inputs_make_the_same_payload() {
    let (brief, extras, trip) = (brief(), Extras::default(), first());
    for mode in HandoffMode::ALL {
        let extras = Extras { diff: Some(PATCH.into()), ..extras.clone() };
        let one = made(&brief, mode, &extras, DEFAULT_LIMIT, &trip);
        assert_eq!(one.markdown, brief.to_markdown_for(mode, &extras, DEFAULT_LIMIT), "{mode:?}: what is shown is what a brief says, to the letter");
        let two = made(&brief, mode, &extras, DEFAULT_LIMIT, &trip);
        assert_eq!(one, two, "{mode:?}: the same inputs make the same payload");
        assert!(one.is_the_same_as(&two) && one.is_sendable());
        assert_eq!(one.version, VERSION);
    }
    // No choice made is no change to the brief: the words are those that were made before the choices were.
    assert_eq!(brief.to_markdown_for(HandoffMode::Full, &Extras::default(), DEFAULT_LIMIT), brief.to_markdown(DEFAULT_LIMIT));
}

#[test]
fn each_thing_the_payload_is_made_of_is_in_its_fingerprint() {
    let (brief, extras, trip) = (brief(), Extras::default(), first());
    let base = made(&brief, HandoffMode::Full, &extras, DEFAULT_LIMIT, &trip);
    let differs = |other: super::payload::Payload, what: &str| assert!(!base.is_the_same_as(&other), "{what} changes the payload");
    differs(made(&brief, HandoffMode::PlanOnly, &extras, DEFAULT_LIMIT, &trip), "the level of what goes along");
    differs(made(&brief, HandoffMode::Full, &extras, DEFAULT_LIMIT - 1, &trip), "the room");
    differs(prepare(&Basis { brief: &brief, mode: HandoffMode::Full, extras: &extras, limit: DEFAULT_LIMIT, to: "Gemini CLI", trip: &trip, context: &[] }), "the agent that is given it");
    differs(prepare(&Basis { brief: &brief, mode: HandoffMode::Full, extras: &extras, limit: DEFAULT_LIMIT, to: "Codex", trip: &trip, context: &["account:b".to_string()] }), "what the window says must not change (the account, the permission, the folder)");
    let said_more = Brief { last: "Something else was said.".into(), ..brief.clone() };
    differs(made(&said_more, HandoffMode::Full, &extras, DEFAULT_LIMIT, &trip), "what was said in the Thread");
    let mut pinned = Extras::default();
    pinned.choices.toggle_pin(Part::Last);
    differs(made(&brief, HandoffMode::Full, &pinned, DEFAULT_LIMIT, &trip), "a pin that does not change one letter of the words");
    let own = Plan { start: Start::Back(Visit { agent: "Codex".into(), session: Some("s-9".into()), seen: 3, at: 1_000, ..Visit::default() }), delta: None };
    differs(made(&brief, HandoffMode::Full, &extras, DEFAULT_LIMIT, &own), "the way that the agent is begun");
}

#[test]
fn a_part_that_is_left_out_is_not_in_the_words_and_the_foot_says_that_the_person_wished_it() {
    let (brief, trip) = (brief(), first());
    let mut extras = Extras::default();
    extras.choices.toggle_removal(Part::Files);
    let payload = made(&brief, HandoffMode::Full, &extras, DEFAULT_LIMIT, &trip);
    assert!(!payload.markdown.contains("## Files touched") && !payload.markdown.contains("src/login.rs"), "the files are not in it:\n{}", payload.markdown);
    assert!(payload.markdown.contains("## Left out at the person's request") && payload.markdown.contains("- the files that were touched"), "and the foot says why:\n{}", payload.markdown);
    assert!(!payload.markdown.contains("## Left out to fit"), "it was not too long: the two are not mixed");
    assert_eq!(row(&payload.rows, Part::Files).standing, Standing::Removed);
    assert!(payload.markdown.contains("## Goal") && payload.markdown.contains("## Plan"), "the rest is as it was");
    // A part that the level does not carry is not a thing that was left out.
    let mut plan_only = Extras::default();
    plan_only.choices.toggle_removal(Part::Files);
    let lean = made(&brief, HandoffMode::PlanOnly, &plan_only, DEFAULT_LIMIT, &trip);
    assert!(!lean.markdown.contains("at the person's request"), "the plan has no files to leave out:\n{}", lean.markdown);
    assert_eq!(left_by_person(HandoffMode::PlanOnly, &plan_only.choices), Vec::<Part>::new());
    assert_eq!(left_by_person(HandoffMode::Full, &plan_only.choices), vec![Part::Files]);
}

fn long_goal() -> Brief {
    let goal = format!("Rebuild the importer so that {}", "every row is checked twice before it is kept. ".repeat(60));
    Brief { asks: 1, asked: vec![goal.clone()], goal, ..brief() }
}

#[test]
fn a_pinned_part_is_whole_where_the_rest_is_cut_and_a_part_that_is_not_pinned_is_cut() {
    let (brief, trip) = (long_goal(), first());
    let loose = made(&brief, HandoffMode::Full, &Extras::default(), DEFAULT_LIMIT, &trip);
    let goal = row(&loose.rows, Part::Goal);
    assert!(matches!(goal.standing, Standing::Cut { unit: Unit::Letters, kept, of } if kept < of), "the goal is cut at a level of detail: {:?}", goal.standing);
    assert!(!loose.markdown.contains(&brief.goal), "and the words say so");
    let mut extras = Extras::default();
    extras.choices.toggle_pin(Part::Goal);
    let pinned = made(&brief, HandoffMode::Full, &extras, DEFAULT_LIMIT, &trip);
    assert!(pinned.markdown.contains(&brief.goal), "a pinned goal is whole, to the letter");
    assert_eq!(row(&pinned.rows, Part::Goal).standing, Standing::Whole);
    assert!(row(&pinned.rows, Part::Goal).pinned, "and the row says that it was pinned");
    assert!(pinned.is_sendable(), "it fits, so nothing is in the way");
}

#[test]
fn a_pin_that_does_not_fit_blocks_the_payload_and_nothing_is_dropped_in_its_place() {
    let (brief, trip) = (long_goal(), first());
    let mut extras = Extras::default();
    extras.choices.toggle_pin(Part::Goal);
    let payload = made(&brief, HandoffMode::Full, &extras, 1_500, &trip);
    match &payload.blocked {
        Some(Blocked::PinsTooBig { need, room, pinned }) => {
            assert!(*need > 1_500 && *room == 1_500, "it says how much it needs and how much there is: {need} {room}");
            assert_eq!(pinned, &vec![Part::Goal]);
        }
        other => panic!("the pin does not fit and blocks: {other:?}"),
    }
    assert!(!payload.is_sendable(), "it is not to be sent");
    // The same room with nothing pinned is no trouble: the least is cut, which was always so.
    let loose = made(&brief, HandoffMode::Full, &Extras::default(), 1_500, &trip);
    assert!(loose.is_sendable() && !loose.cut, "nothing is pinned: the goal gives way and the brief fits");
    // Without the pin on the goal but with one on something small, the pin is kept and it fits.
    let mut small = Extras::default();
    small.choices.toggle_pin(Part::Last);
    let kept = made(&brief, HandoffMode::Full, &small, 1_500, &trip);
    assert!(kept.is_sendable() && kept.markdown.contains("The token is renewed."), "a small pin fits: {:?}", kept.blocked);
}

#[test]
fn leaving_out_everything_that_a_level_carries_blocks_it_and_a_session_with_nothing_in_it_does_not() {
    let (brief, trip) = (brief(), first());
    let mut extras = Extras::default();
    for part in [Part::Goal, Part::Plan, Part::Todos] {
        extras.choices.toggle_removal(part);
    }
    assert_eq!(made(&brief, HandoffMode::PlanOnly, &extras, DEFAULT_LIMIT, &trip).blocked, Some(Blocked::NothingLeft));
    // Nothing was left out by anyone: what there is to carry is what the window asks about before it gets here.
    let empty = Brief { goal: String::new(), asked: Vec::new(), asks: 0, touched: Vec::new(), plan: Vec::new(), last: String::new(), last_len: 0, ..brief };
    assert_eq!(made(&empty, HandoffMode::Full, &Extras::default(), DEFAULT_LIMIT, &trip).blocked, None);
}

#[test]
fn the_rows_say_what_is_whole_what_is_cut_what_could_not_be_read_and_what_the_level_does_not_carry() {
    let (brief, trip) = (brief(), first());
    let full = made(&brief, HandoffMode::Full, &Extras::default(), DEFAULT_LIMIT, &trip);
    assert_eq!(row(&full.rows, Part::Goal).standing, Standing::Whole);
    assert_eq!(row(&full.rows, Part::Goal).lines, vec!["Fix the login bug".to_string()], "the words as the next agent reads them");
    assert_eq!(row(&full.rows, Part::Asked).lines, vec!["2. Now the tests".to_string(), "3. And the docs".to_string()], "the messages are numbered as the brief numbers them");
    assert_eq!(row(&full.rows, Part::Files).gives, Gives::Names, "files are names, not contents");
    assert_eq!(row(&full.rows, Part::Todos).standing, Standing::NotCarried, "the level has no to-dos");
    assert_eq!(row(&full.rows, Part::Diff).standing, Standing::NotCarried, "and no changes");
    // The summary has the changes themselves, which are contents; where git could not be asked they are told as not there.
    let read = Extras { diff: Some(PATCH.into()), ..Extras::default() };
    let with = made(&brief, HandoffMode::SummaryAndDiff, &read, DEFAULT_LIMIT, &trip);
    let diff = row(&with.rows, Part::Diff);
    assert_eq!((diff.gives, diff.standing, diff.lines.clone()), (Gives::Contents, Standing::Whole, vec!["1 files, +2 \u{2212}1".to_string()]));
    let unread = made(&brief, HandoffMode::SummaryAndDiff, &Extras::default(), DEFAULT_LIMIT, &trip);
    assert_eq!(row(&unread.rows, Part::Diff).standing, Standing::Unavailable, "the changes could not be read");
    let clean = made(&brief, HandoffMode::SummaryAndDiff, &Extras { diff: Some("  \n".into()), ..Extras::default() }, DEFAULT_LIMIT, &trip);
    assert_eq!(row(&clean.rows, Part::Diff).standing, Standing::Nothing, "nothing is uncommitted");
    // The plan carries no talk.
    let lean = made(&brief, HandoffMode::PlanOnly, &read, DEFAULT_LIMIT, &trip);
    assert_eq!(row(&lean.rows, Part::Asked).standing, Standing::NotCarried);
    assert_eq!(row(&lean.rows, Part::Diff).standing, Standing::NotCarried);
    assert!(Part::ALL.into_iter().all(|part| carries(HandoffMode::Full, part) == !matches!(row(&full.rows, part).standing, Standing::NotCarried)));
}

#[test]
fn what_does_not_fit_is_a_cut_that_the_row_counts_in_what_it_counts() {
    let many: Vec<String> = (0..40).map(|n| format!("src/file_{n}.rs")).collect();
    let brief = Brief { touched: many, ..brief() };
    let payload = made(&brief, HandoffMode::Full, &Extras::default(), 1_200, &first());
    match row(&payload.rows, Part::Files).standing {
        Standing::Cut { kept, of, unit: Unit::Items } => assert!(kept < of && of == 40, "{kept} of {of}"),
        other => panic!("a long list of files is cut in items: {other:?}"),
    }
    assert!(payload.markdown.contains("## Left out to fit"), "and the foot of the brief says it");
}

#[test]
fn a_return_to_the_agents_own_session_is_told_apart_from_a_new_session_with_the_brief() {
    let brief = brief();
    let visit = Visit { agent: "Codex".into(), session: Some("s-9".into()), seen: 4, at: 1_000, ..Visit::default() };
    let back = Plan { start: Start::Back(visit), delta: Some("# Handoff brief: since you were last here\n\nOne file changed.\n".into()) };
    let payload = made(&brief, HandoffMode::Full, &Extras::default(), DEFAULT_LIMIT, &back);
    assert_eq!(payload.route, Route::Resume { session: Some("s-9".into()), at: 1_000 });
    assert_eq!(payload.told(), "# Handoff brief: since you were last here\n\nOne file changed.\n", "a returning agent is told what it has not seen");
    assert!(payload.markdown.contains("# Handoff brief"), "and the whole brief is kept for the case that its session does not open");
    assert_eq!(payload.estimate, Estimate::of(payload.told()), "the size is of what it is told");
    let quiet = made(&brief, HandoffMode::Full, &Extras::default(), DEFAULT_LIMIT, &Plan { start: back.start.clone(), delta: None });
    assert_eq!(quiet.told(), "", "nothing happened since it left: it is told nothing");
    let fresh = made(&brief, HandoffMode::Full, &Extras::default(), DEFAULT_LIMIT, &Plan { start: Start::Fresh(Why::Refused), delta: Some("ignored".into()) });
    assert_eq!(fresh.route, Route::BriefInstead(Why::Refused));
    assert_eq!(fresh.delta, None, "a new session has no delta");
    assert_eq!(fresh.told(), fresh.markdown.as_str(), "it is told the brief");
    assert_eq!(made(&brief, HandoffMode::Full, &Extras::default(), DEFAULT_LIMIT, &first()).route, Route::Brief);
}

#[test]
fn letters_are_counted_exactly_and_tokens_are_an_estimate_of_them() {
    assert_eq!(Estimate::of("abcde"), Estimate { letters: 5, tokens: 2 });
    assert_eq!(Estimate::of("h\u{e9}llo w\u{f6}rld"), Estimate { letters: 11, tokens: 3 }, "a letter is a letter, not a byte");
    assert_eq!(Estimate::of(""), Estimate { letters: 0, tokens: 0 });
    let payload = made(&brief(), HandoffMode::Full, &Extras::default(), DEFAULT_LIMIT, &first());
    assert_eq!(payload.estimate.letters, payload.markdown.chars().count());
}

#[test]
fn a_part_is_pinned_or_left_out_and_never_both_and_a_second_press_undoes_the_first() {
    let mut choices = Choices::default();
    choices.toggle_pin(Part::Last);
    assert!(choices.pinned.contains(&Part::Last) && choices.removed.is_empty());
    choices.toggle_removal(Part::Last);
    assert!(choices.removed.contains(&Part::Last) && choices.pinned.is_empty(), "leaving it out unpins it");
    choices.toggle_pin(Part::Last);
    assert!(choices.pinned.contains(&Part::Last) && choices.removed.is_empty(), "pinning it brings it back");
    choices.toggle_pin(Part::Last);
    assert!(choices.is_empty(), "a second press undoes the first");
    choices.toggle_pin(Part::Goal);
    choices.toggle_removal(Part::Files);
    assert_eq!(choices.key(), "pin:goal out:files");
    assert!(Part::ALL.into_iter().all(|part| Part::from_key(part.key()) == Some(part)));
}
