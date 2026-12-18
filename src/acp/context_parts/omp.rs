//! The answer of omp to `/context`, read into a snapshot.
//!
//! omp answers `/context` with a report of lines: `Context window: 200000 tokens (23% used)`, and under it a line for each category that has tokens (`System prompt`, `System tools`, `System context`,
//! `Instruction files`, `Skills`, `Messages`), then the reserve it keeps for its own compaction (`Auto-compact buf`) and what is free (`Free`), each as the label padded to sixteen places, a bar,
//! the share of the window that the line is (`6%`) and `N tokens` (the two spaces that indent a line are not asked for: a line is read for what it says). The bar is drawn in brackets of glyphs
//! with its share after it (`[██░░░░] 6%`: `renderAsciiBar` of omp's `format.ts`, read at 745aa29ba5, 2026-12-17), so the words between the label and the count are a bar and a share and nothing
//! else; a line with no brackets or no share is read as well. Where omp colours its bars the escapes of the terminal are no words of the report, and are taken out before a line is read. The counts
//! are omp's own estimates. The report in a session whose breakdown cannot be made is a shorter text (`Context usage is unavailable`), which is not read.
//!
//! Only that form is read: the header must say a window and a share, and a line must be one of the eight labels followed by a bar and a count. The lines have to come near the window the header says (what
//! is used, the reserve and the free room make it) and near the share it says: a report that does not is another text and is no snapshot, and the Thread says the totals only. A report that is near and
//! is not exact is kept, and the shape marks it as two counts that disagree.
//! The reserve is room that is not used and is not the point where omp compacts: it is a part of the free room and is shown as it is said, and it makes no `Limit`.
//!
//! Where omp has categories for a client at all (read in omp's own source, 88de534fc3, on 2026-12-17): its ordinary session (`omp --mode rpc`, which the Thread runs, and `omp acp`, its fallback) says TOTALS
//! only, in `get_state.contextUsage` (`rpc-mode.ts`), `get_session_stats` and the ACP `usage_update` (`acp-agent.ts`). The breakdown by category is `getContextBreakdown` of the context that an EXTENSION of omp
//! is given (`extensions/types.ts`; wired in `acp-agent.ts`, `runtime-init.ts` and `extension-ui-controller.ts`): it is no RPC command and no ACP method, and reaching it would take an extension installed into the
//! person's omp, which is a download and a permission that this window does not ask for. The one place omp writes the categories out for a person is `/context` (`slash-commands/helpers/context-report.ts`),
//! which the person presses in the tray and this module reads. So a Thread of omp has its totals until it is asked, and it is never asked by itself.
//!
//! The one exception needs nothing of this window: an extension that the person already runs in omp can hand the numbers over by itself. From omp 19.7.1 (`runtime-init.ts` gives an extension
//! `getContextBreakdown`; 18.6.1 has none) it may write them as the status line `cursio.context.v1` (`ctx.ui.setStatus`, which RPC mode sends on as a frame, `rpc-mode.ts`) when a turn ends, after a compaction
//! and when the session changes, and the window reads that line and no other (`omp_status`). Nothing is installed or asked for it. With no such extension, an older omp, or a start with `--no-extensions`,
//! the totals stand as they were and the tray says so.

use super::{amount_of, id_of};
use crate::chat::parts::{Category, Measure, Scope, Snapshot, Source};

/// The labels of the lines of the report, each as omp writes it.
const LABELS: [&str; 8] = ["System prompt", "System tools", "System context", "Instruction files", "Skills", "Messages", "Auto-compact buf", "Free"];

/// `Context window: 200000 tokens (23% used)`: the window and the share, each a whole number.
fn header(line: &str) -> Option<(u64, u64)> {
    let rest = line.trim().strip_prefix("Context window:")?.trim();
    let (window, rest) = rest.split_once(" tokens (")?;
    let share = rest.strip_suffix("% used)")?;
    let window = window.trim().replace(',', "").parse::<u64>().ok().filter(|window| (1_000..=100_000_000).contains(window))?;
    Some((window, share.trim().parse::<u64>().ok().filter(|share| *share <= 1_000)?))
}

/// What stands between the label of a line and its count: a bar of glyphs and brackets, and the share of the window that omp says after it (`[██░░░░] 6%`), once. A line that has letters or any other
/// number there is words and no report. A line with no bar at all is no fault: it is the count that says what the line is.
fn is_bar(between: &str) -> bool {
    let mut share = false;
    between.split_whitespace().all(|word| {
        let is_share = word.strip_suffix('%').is_some_and(|digits| !digits.is_empty() && digits.len() <= 4 && digits.bytes().all(|byte| byte.is_ascii_digit()));
        if is_share {
            return !std::mem::replace(&mut share, true);
        }
        !word.chars().any(char::is_alphanumeric)
    })
}

/// A line of the report: its label and its count, where the line is `label`, a bar with its share, and `N tokens`, and no other.
fn line_of(line: &str) -> Option<(&'static str, u64)> {
    let rest = line.trim_start();
    let label = LABELS.iter().find(|label| rest.strip_prefix(**label).is_some_and(|after| after.starts_with(' ')))?;
    let after = &rest[label.len()..];
    let head = after.strip_suffix(" tokens")?;
    let (bar, count) = head.rsplit_once(' ')?;
    if !is_bar(bar) || !count.chars().all(|ch| ch.is_ascii_digit()) {
        return None;
    }
    Some((label, amount_of(count)?))
}

/// The snapshot that the report of omp makes, or none where the text is not that report or does not add up. The Thread, the agent, the model and the moment are the caller's to put in.
pub(crate) fn read(report: &str) -> Option<Snapshot> {
    // The colours that some versions of omp give the bars are escapes of a terminal and no words of the report.
    let plain = crate::escapes::without_escapes(report);
    let mut lines = plain.lines().filter(|line| !line.trim().is_empty());
    let (window, share) = header(lines.next()?)?;
    let (mut categories, mut free, mut buffer) = (Vec::new(), None, None);
    let mut seen: Vec<&str> = Vec::new();
    for line in lines {
        let Some((label, count)) = line_of(line) else { continue };
        if seen.contains(&label) {
            continue;
        }
        seen.push(label);
        match label {
            "Free" => free = Some(count),
            "Auto-compact buf" => buffer = Some(count),
            _ => categories.push(Category { id: id_of(label), name: label.to_string(), tokens: Some(count), measure: Measure::Estimated, items: Vec::new() }),
        }
    }
    let used: u64 = categories.iter().filter_map(|category| category.tokens).sum();
    if categories.is_empty() || used == 0 {
        return None;
    }
    let made = used + buffer.unwrap_or(0) + free.unwrap_or(0);
    // Lines that are far from the window they say, or a share that is far from what they use, are another report than this one. Lines that are near it and are not it to the count are kept, and the shape
    // marks them as two counts that disagree (`Shape::conflict`).
    let near = if free.is_some() { made.abs_diff(window) <= window / 10 } else { made <= window + window / 10 };
    let share_agrees = (used.saturating_mul(100) / window).abs_diff(share) <= 5;
    if !near || !share_agrees {
        return None;
    }
    Some(Snapshot { source: Source::OmpContext, scope: Scope::Window, window: Some(window), total: None, free, buffer, categories, ..Snapshot::default() })
}
