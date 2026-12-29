//! What the summary of an Automation's history says (`runs::Summary`), in the words of the window: a line for how many runs were made and how they ended, and a line each for how the failures
//! failed, why runs were not made, what is known of findings, what was used, and a history that is full. A line that has nothing to say is not made, and what is not recorded is said
//! once, in words, and never as a zero.

use super::{blame_words, ending_word};
use crate::elapsed::took_secs;
use crate::runs::summary::{Measure, Period, Summary};
use crate::runs::{Blame, Ending, MOST_RUNS};

/// What a choice of a period says on the row that offers it.
pub fn period_label(period: Period) -> &'static str {
    match period {
        Period::Day => tr!("24h"),
        Period::Week => tr!("7d"),
        Period::Month => tr!("30d"),
        Period::All => tr!("All"),
    }
}

/// The parts of a line, each a word and its count, joined; none for a count that is none, and no line of none of them.
fn tally(parts: &[(&str, usize)]) -> Option<String> {
    let parts: Vec<String> = parts.iter().filter(|(_, count)| *count > 0).map(|(word, count)| format!("{word}: {count}")).collect();
    (!parts.is_empty()).then(|| parts.join(" \u{b7} "))
}

/// The lines of a summary, the first of them how many runs it counts. A period in which nothing was made or skipped has the one line that says so, and none for all of the history: an
/// Automation that never ran has a row that says so already.
pub fn summary_lines(summary: &Summary) -> Vec<String> {
    if summary.is_empty() {
        return if summary.period == Period::All { Vec::new() } else { vec![tr!("No runs in this time").to_string()] };
    }
    let mut lines = vec![counts_line(summary)];
    // A failure of the run's own is the "failed" of the first line; the line says more only where the world failed it.
    let failed = summary.failed;
    if failed.all() > failed.itself {
        let word = |blame| blame_words(blame).unwrap_or_default();
        let parts = [
            (tr!("Its own"), failed.itself),
            (word(Blame::Provider), failed.provider),
            (word(Blame::Limit), failed.limit),
            (word(Blame::Network), failed.network),
        ];
        lines.extend(tally(&parts).map(|parts| format!("{}: {parts}", tr!("Failed"))));
    }
    let skipped = summary.skipped;
    let parts = [
        (tr!("The run before was still going"), skipped.still_going),
        (ending_word(Ending::Missed), skipped.missed),
        (tr!("A chain of Automations stopped"), skipped.chain),
        (tr!("Too many pull requests at once"), skipped.burst),
        (tr!("GitHub could not be asked"), skipped.github_down),
        (tr!("Another reason"), skipped.other),
    ];
    lines.extend(tally(&parts).map(|parts| format!("{}: {parts}", tr!("Not made"))));
    // A run that Cursio's background server stopped on before it was known whether its agent was started is neither made nor failed, and is not said to be either: it has its line.
    if summary.start_unknown > 0 {
        lines.push(tr_n!(summary.start_unknown, "{n} run not known to have started: Cursio's background server stopped first", "{n} runs not known to have started: Cursio's background server stopped first"));
    }
    // Keep positive, negative and unreported outcomes separate.
    let findings = summary.findings;
    if findings.found + findings.none + findings.unknown > 0 {
        let mut parts = Vec::new();
        if findings.found > 0 {
            parts.push(tr_n!(findings.found, "found in {n} run", "found in {n} runs"));
        }
        if findings.none > 0 {
            parts.push(tr_n!(findings.none, "none in {n} run", "none in {n} runs"));
        }
        if findings.unknown > 0 {
            parts.push(tr_n!(findings.unknown, "not known for {n} run", "not known for {n} runs"));
        }
        lines.push(tr_f!("Findings: {parts}", parts = parts.join(" \u{b7} ")));
    }
    let time = summary.usage.time;
    if time.of > 0 {
        let run_time = match time.total {
            None if time.of == 1 => tr!("run time not known").to_string(),
            None => tr_f!("run time not known for any of {n} runs", n = time.of),
            Some(total) if time.is_whole() => tr_f!("run time {time}", time = took_secs(total)),
            Some(total) => tr_f!("run time {time}, known for {covered} of {of} runs", time = took_secs(total), covered = time.covered, of = time.of),
        };
        // What the agents recorded is told of the runs whose lines hold it, and the rest is said as not recorded: none is made out of a time, and none of it is a zero.
        let rest = match (tokens_words(summary.usage.tokens), cost_words(summary.usage.cost)) {
            (None, None) => tr!("tokens and cost are not recorded").to_string(),
            (Some(tokens), None) => format!("{tokens} \u{b7} {}", tr!("cost is not recorded")),
            (None, Some(cost)) => format!("{} \u{b7} {cost}", tr!("tokens are not recorded")),
            (Some(tokens), Some(cost)) => format!("{tokens} \u{b7} {cost}"),
        };
        lines.push(tr_f!("Used: {time} \u{b7} {rest}", time = run_time, rest = rest));
    }
    if summary.may_be_less {
        lines.push(tr_f!("The history keeps the newest {n} runs of all Automations, so more may have happened.", n = MOST_RUNS));
    }
    lines
}

/// The tokens that the runs used, where any run's line says: `tokens 12,400`, and, where the rest of the runs recorded none, `tokens 12,400, known for 2 of 3 runs`. None where no run says, which is not zero.
fn tokens_words(measure: Measure) -> Option<String> {
    let sum = crate::diff::thousands_en(usize::try_from(measure.total?).unwrap_or(usize::MAX));
    Some(if measure.is_whole() {
        tr_f!("tokens {tokens}", tokens = sum)
    } else {
        tr_f!("tokens {tokens}, known for {covered} of {of} runs", tokens = sum, covered = measure.covered, of = measure.of)
    })
}

/// The cost that the agents recorded for the runs, in dollars, where any run's line says, with how many runs it is told of when it is not all of them. A recorded zero is `$0.00`; none is none.
fn cost_words(measure: Measure) -> Option<String> {
    let sum = crate::figures::money_words(measure.total? as f64 / 1_000_000_000.0, Some("$"), "");
    Some(if measure.is_whole() {
        tr_f!("cost {cost}", cost = sum)
    } else {
        tr_f!("cost {cost}, known for {covered} of {of} runs", cost = sum, covered = measure.covered, of = measure.of)
    })
}

/// How many runs were made, and how many of them ended each way.
fn counts_line(summary: &Summary) -> String {
    if summary.runs == 0 {
        return tr!("No runs were made").to_string();
    }
    let ends = [
        (ending_word(Ending::Said), summary.said),
        (ending_word(Ending::Quiet), summary.quiet),
        (ending_word(Ending::Running), summary.going),
        (ending_word(Ending::Failed), summary.failed.all()),
    ];
    let runs = tr_n!(summary.runs, "{n} run", "{n} runs");
    match tally(&ends) {
        Some(parts) => format!("{runs}: {parts}"),
        None => runs,
    }
}
