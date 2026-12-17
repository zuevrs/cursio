use super::*;
use crate::chat::parts::{Category, Item as PartItem, Measure, Snapshot, Source};
use crate::chat::parts::local::Totals;
use std::sync::Arc;

fn category(id: &str, name: &str, tokens: Option<u64>) -> Category {
    Category { id: id.to_string(), name: name.to_string(), tokens, measure: Measure::Estimated, items: Vec::new() }
}

/// The eight categories of the owner's study, in thousands: 2.0, 7.2, 5.7, 5.9, 6.5, 2.0, 11.6 and 212.3.
fn study() -> Snapshot {
    let rows = [
        (Known::SYSTEM_PROMPT, "System prompt", 2_000),
        (Known::TOOLS, "Tool definitions", 7_200),
        (Known::RULES, "Rules", 5_700),
        (Known::SKILLS, "Skills", 5_900),
        (Known::MCP, "MCP & dynamic tools", 6_500),
        (Known::SUBAGENTS, "Subagent definitions", 2_000),
        (Known::SUMMARIZED, "Summarized conversation", 11_600),
        (Known::CONVERSATION, "Conversation", 212_300),
    ];
    Snapshot {
        window: Some(300_000),
        total: Some(253_200),
        source: Source::ClaudeContext,
        at: 5,
        categories: rows.iter().map(|(id, name, tokens)| category(id, name, Some(*tokens))).collect(),
        ..Snapshot::default()
    }
}

fn held(snapshot: Snapshot, fresh: Fresh) -> Held {
    Held { snapshot: Arc::new(snapshot), fresh }
}

fn usage(used: u64, size: u64) -> chat::Usage {
    chat::Usage { used, size, cost: None }
}

const ASKABLE: Parts = Parts::Row { wait: None };

#[test]
fn the_study_is_eight_parts_with_the_figures_that_the_owner_gave() {
    let report = report_of(Some(&held(study(), Fresh::Current)), Some(&usage(253_200, 300_000)), "Claude Code", ASKABLE, Look::Idle);
    let said: Vec<(&str, &str, &str)> = report.parts.iter().map(|part| (part.id.as_str(), part.value.as_str(), part.share.as_str())).collect();
    assert_eq!(
        said,
        [
            ("system_prompt", "2k", "0.6%"),
            ("tools", "7.2k", "2.4%"),
            ("rules", "5.7k", "1.9%"),
            ("skills", "5.9k", "1.9%"),
            ("mcp", "6.5k", "2.1%"),
            ("subagents", "2k", "0.6%"),
            ("summarized_conversation", "11.6k", "3.8%"),
            ("conversation", "212k", "70.7%"),
        ]
    );
    assert!(report.parts_known && report.estimated && report.banners.is_empty(), "{:?}", report.banners);
    let (used, full) = summary_words(&report);
    assert_eq!((used.as_str(), full.as_deref()), ("~253k of 300k tokens", Some("84.4% full")), "counts are written by the one writer, and the share to a tenth");
    assert_eq!(report.shape.free, Some(46_800));
}

#[test]
fn the_largest_part_is_pointed_at_from_eighty_percent_and_not_before() {
    // One part of `conversation` tokens in a window of 300k: the share is whole and cut down, so 239,999 is 79%.
    let at = |conversation: u64| {
        let snapshot = Snapshot { window: Some(300_000), categories: vec![category(Known::CONVERSATION, "Messages", Some(conversation)), category(Known::SKILLS, "Skills", Some(1_000))], ..Snapshot::default() };
        callout_of(&Shape::of(&snapshot, None)).map(|callout| callout.id)
    };
    assert_eq!(at(253_200).as_deref(), Some("conversation"), "84% is past the line");
    assert_eq!(at(239_000).as_deref(), Some("conversation"), "240,000 with the skills is 80% exactly");
    assert_eq!(at(238_998), None, "239,998 is 79%, which is not");
    let mut no_window = study();
    no_window.window = None;
    assert_eq!(callout_of(&Shape::of(&no_window, None)), None, "a window that is not known is not full");
    let mut residual_only = Snapshot { window: Some(100_000), total: Some(90_000), ..Snapshot::default() };
    residual_only.categories.push(category(Known::SKILLS, "Skills", Some(1_000)));
    let callout = callout_of(&Shape::of(&residual_only, None)).expect("a callout");
    assert_eq!(callout.id, "skills", "the part that nobody counted is never the largest: it is not a count");
}

#[test]
fn a_report_of_totals_says_so_and_asks_nothing_of_an_agent_that_cannot_be_asked() {
    let totals = usage(21_600, 270_000);
    let report = report_of(None, Some(&totals), "Codex", Parts::No, Look::Idle);
    assert_eq!(report.banners, [Banner::Totals]);
    assert!(!report.parts_known && report.parts.is_empty() && report.callout.is_none());
    assert_eq!((report.shape.total, report.shape.window, report.shape.free), (21_600, Some(270_000), Some(248_400)));
    let (used, full) = summary_words(&report);
    assert_eq!((used.as_str(), full.as_deref()), ("21.6k of 270k tokens", Some("8.0% full")));
    assert_eq!(report.caption, "Counted by Codex");
}

#[test]
fn an_agent_that_can_be_asked_has_the_question_in_the_banner_by_how_it_stands() {
    let totals = usage(21_600, 270_000);
    for (look, banner) in [(Look::Idle, Banner::NotAsked), (Look::Asking, Banner::Asking), (Look::Failed, Banner::Failed)] {
        assert_eq!(report_of(None, Some(&totals), "omp", ASKABLE, look).banners, [banner], "{look:?}");
    }
    assert!(Banner::Failed.warns() && !Banner::NotAsked.warns());
}

#[test]
fn parts_from_before_the_last_message_are_shown_as_they_were_said_and_say_so_and_point_at_nothing() {
    let report = report_of(Some(&held(study(), Fresh::Older)), Some(&usage(260_000, 300_000)), "Claude Code", ASKABLE, Look::Idle);
    assert_eq!(report.banners, [Banner::Older]);
    assert_eq!(report.parts.len(), 8, "the parts that were said are not thrown away");
    assert_eq!(report.callout, None, "and the figures that are not from now are not pointed at");
    assert_eq!(report.shape.total, 253_200, "they are the snapshot's own, not the ring's");
}

#[test]
fn counts_that_disagree_a_window_that_is_passed_and_one_that_is_not_known_are_said() {
    let mut conflicting = study();
    conflicting.total = Some(100_000);
    let report = report_of(Some(&held(conflicting, Fresh::Current)), None, "omp", ASKABLE, Look::Idle);
    assert!(report.banners.contains(&Banner::Conflict), "{:?}", report.banners);
    assert!(report.shape.total >= 253_200, "the total is the greater of what was said and what the parts add up to");

    let mut over = study();
    over.total = Some(320_000);
    let report = report_of(Some(&held(over, Fresh::Current)), None, "omp", ASKABLE, Look::Idle);
    assert!(report.banners.contains(&Banner::Over) && Banner::Over.warns());

    let mut sparse = Snapshot { total: Some(5_000), ..Snapshot::default() };
    sparse.categories.push(category(Known::CONVERSATION, "Messages", Some(5_000)));
    let report = report_of(Some(&held(sparse, Fresh::Current)), None, "omp", ASKABLE, Look::Idle);
    assert_eq!(report.banners, [Banner::NoWindow]);
    assert_eq!(summary_words(&report).1, None, "no share is made up for a window that is not known");
    assert_eq!(report.parts[0].share, "100.0%", "the share is of what was counted: {:?}", report.parts[0]);
}

#[test]
fn a_part_that_the_agent_lists_has_its_lines_bounded_and_the_rest_counted() {
    let mut snapshot = study();
    let items = (0..55)
        .map(|n| PartItem { id: format!("rules/{n}"), name: format!("rule {n}"), kind: Kind::Rule, tokens: Some(100), measure: Measure::Estimated, detail: Some(format!("/work/rule{n}.md")), turn: None })
        .collect();
    snapshot.categories.iter_mut().find(|category| category.id == Known::RULES).expect("rules").items = items;
    let report = report_of(Some(&held(snapshot, Fresh::Current)), None, "Claude Code", ASKABLE, Look::Idle);
    let rules = report.parts.iter().find(|part| part.id == "rules").expect("rules");
    assert_eq!((rules.lines.len(), rules.hidden), (MOST_LINES, 15));
    assert_eq!(rules.lines[0].detail.as_deref(), Some("/work/rule0.md"), "where it is from is what the agent said");
    assert_eq!(rules.lines[0].value.as_deref(), Some("100"));
    let skills = report.parts.iter().find(|part| part.id == "skills").expect("skills");
    assert!(skills.lines.is_empty() && skills.hidden == 0, "a part with no list has none made up for it");
}

#[test]
fn what_the_total_holds_that_no_part_names_is_other_and_says_it_was_worked_out_here() {
    let mut snapshot = study();
    snapshot.total = Some(260_000);
    let report = report_of(Some(&held(snapshot, Fresh::Current)), None, "Claude Code", ASKABLE, Look::Idle);
    let other = report.parts.last().expect("a part");
    assert_eq!((other.id.as_str(), other.tokens, other.residual), ("other", 6_800, true));
    assert_eq!(other.counted, "Worked out here from the total");
    assert_eq!(other.explain, explain_of("other", true, "Claude Code"));
    assert_ne!(explain_of("other", true, "x"), explain_of("other", false, "x"));
}

#[test]
fn an_agents_own_part_is_explained_as_the_agents() {
    assert!(explain_of("x-plugins", false, "omp").contains("omp"));
    for id in Known::ORDER {
        assert!(!explain_of(id, false, "omp").is_empty(), "{id}");
    }
}

fn turn(n: u32, pieces: &[(Kind, &str, u64)]) -> Turn {
    let mut sum = Totals::default();
    for (kind, _, tokens) in pieces {
        let part = match kind {
            Kind::User => &mut sum.user,
            Kind::Agent => &mut sum.agent,
            Kind::Thought => &mut sum.thought,
            _ => &mut sum.tool,
        };
        part.tokens += tokens;
        part.rows += 1;
    }
    Turn { n, sum, pieces: pieces.iter().map(|(kind, name, tokens)| Piece { kind: *kind, name: (*name).to_string(), tokens: *tokens }).collect() }
}

#[test]
fn the_turns_are_listed_with_the_latest_first_and_each_is_headed_by_what_the_person_asked() {
    let estimate = Estimate {
        turns: vec![turn(3, &[(Kind::User, "fix the build", 10), (Kind::Agent, "Done.", 5)]), turn(4, &[(Kind::Agent, "More.", 2_100), (Kind::Tool, "cargo check", 900)])],
        earlier_turns: 2,
        earlier: Totals { user: crate::chat::parts::local::Sum { tokens: 1_000, rows: 2 }, ..Totals::default() },
    };
    let turns = turns_of(&estimate);
    assert_eq!(turns.lines.iter().map(|line| line.n).collect::<Vec<_>>(), [4, 3], "the latest turn is the first");
    assert_eq!(turns.lines[1].heading.as_deref(), Some("fix the build"));
    assert_eq!(turns.lines[0].heading, None, "a turn with no message of the person's has no heading made up");
    assert_eq!((turns.lines[0].value.as_str(), turns.lines[0].pieces.len()), ("3k", 2));
    assert_eq!((turns.earlier, turns.earlier_value.as_deref()), (2, Some("1k")));
    assert_eq!(turns.total, estimate.tokens());
    let words = estimate_words(&turns).expect("words");
    assert!(words.contains("4 turns") && words.contains(&chat::compact(turns.total)), "{words}");
    assert_eq!(estimate_words(&turns_of(&Estimate::default())), None, "an empty Thread has nothing to say");
}

#[test]
fn the_report_says_when_its_figures_were_measured_and_totals_say_none() {
    use std::time::{Duration, UNIX_EPOCH};
    let mut snapshot = study();
    snapshot.at = 1_000_000;
    let report = report_of(Some(&held(snapshot, Fresh::Current)), Some(&usage(253_200, 300_000)), "Claude Code", ASKABLE, Look::Idle);
    assert_eq!(report.at, Some(1_000_000), "the moment of the snapshot is the report's");
    let later = |secs: u64| UNIX_EPOCH + Duration::from_millis(1_000_000 + secs * 1_000);
    assert_eq!(moment_words(report.at, later(5)).as_deref(), Some("just now"));
    assert_eq!(moment_words(report.at, later(5 * 60)).as_deref(), Some("5m ago"));
    assert_eq!(moment_words(report.at, later(2 * 3_600)).as_deref(), Some("2h ago"));
    assert_eq!(moment_words(report.at, UNIX_EPOCH).as_deref(), Some("just now"), "a moment that is ahead of this clock is not a time to come");
    let totals = report_of(None, Some(&usage(90_000, 400_000)), "Codex", Parts::No, Look::Idle);
    assert_eq!((totals.at, moment_words(totals.at, later(0))), (None, None), "an agent's totals carry no moment, and none is made up for them");
}

#[test]
fn a_report_has_one_place_to_ask_the_agent_again_and_a_report_of_totals_has_it_in_its_note() {
    let totals = usage(14_500, 1_048_576);
    // (what the Thread holds, how the last question stands) -> whether the header has the button that asks again.
    for (given, look, buttons) in [
        (None, Look::Idle, false),
        (None, Look::Asking, false),
        (None, Look::Failed, false),
        (Some(held(study(), Fresh::Current)), Look::Idle, true),
        (Some(held(study(), Fresh::Current)), Look::Asking, true),
        (Some(held(study(), Fresh::Older)), Look::Idle, false),
        (Some(held(study(), Fresh::Current)), Look::Failed, false),
    ] {
        let report = report_of(given.as_ref(), Some(&totals), "omp", ASKABLE, look);
        assert_eq!(report.refreshes(), buttons, "{:?} {look:?}", report.banners);
        // The note and the button are never both the link that asks.
        assert!(!(report.refreshes() && report.banners.iter().any(|banner| banner.asks())), "{:?}", report.banners);
    }
    let said = report_of(None, Some(&totals), "omp", ASKABLE, Look::Idle);
    assert!(said.banners.iter().any(|banner| banner.asks()), "a report of totals that can be asked asks in its note: {:?}", said.banners);
    assert!(!report_of(None, Some(&totals), "Codex", Parts::No, Look::Idle).refreshes(), "an agent that cannot be asked has no button either");
}

#[test]
fn a_free_figure_that_reads_as_the_window_is_not_a_line_of_the_report() {
    // 14.5k of 1,048,576 with the parts that the agent gave: the free room is 1.03M, which is `1M` as the window is.
    let mut snapshot = Snapshot { window: Some(1_048_576), total: Some(14_500), free: Some(1_034_076), source: Source::ClaudeContext, at: 5, ..Snapshot::default() };
    snapshot.categories.push(category(Known::CONVERSATION, "Messages", Some(14_500)));
    let report = report_of(Some(&held(snapshot, Fresh::Current)), None, "omp", ASKABLE, Look::Idle);
    assert_eq!(report.shape.free_apart(), Some(1_034_076), "the count is the agent's own and stays in the figures");
    assert_eq!(report.free_words(), None);
    let report = report_of(Some(&held(study(), Fresh::Current)), Some(&usage(253_200, 300_000)), "Claude Code", ASKABLE, Look::Idle);
    assert_eq!(report.free_words().as_deref(), Some("46.8k"));
}
