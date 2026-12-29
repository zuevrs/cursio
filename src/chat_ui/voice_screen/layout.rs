//! Reserve space for the call controls and any pending screen decision.
pub(super) fn preview_height(height: f32, deciding: bool) -> f32 {
    let reserved = if deciding { 520.0 } else { 350.0 };
    let available = (height - reserved).max(0.0);
    if deciding && available < 100.0 {
        return 0.0;
    }
    (height * 0.52).min(available).max(1.0)
}

use super::{Detail, Item, ToolState};

/// Only work in the current turn can displace the stage. A closed question
/// or a completed tool without a diff no longer needs the reader's attention.
pub(super) fn work(rows: &[Item], from: usize) -> Option<usize> {
    for at in (from..rows.len()).rev() {
        let visible = match &rows[at] {
            Item::User { queued: false, .. } => break,
            Item::Ask(ask) => ask.answer.is_none(),
            Item::Tool(tool) => matches!(tool.state, ToolState::Running | ToolState::Failed)
                || tool.details.iter().chain(&tool.whole).any(|line| matches!(line, Detail::Added(_) | Detail::Removed(_) | Detail::Cut { .. })),
            Item::Said(words) => words.contains("```") || words.contains("~~~") || words.starts_with("diff --git ")
                || words.contains("\n@@ ") || words.lines().any(|line| line.trim_start().starts_with('|')),
            Item::Checkpoint { files, .. } => *files > 0,
            Item::Plan(steps) => !steps.is_empty(),
            Item::Git(_) | Item::Failure(_) | Item::Report { .. } | Item::Note { bad: true, .. } => true,
            _ => false,
        };
        if visible { return Some(at) }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_decision_can_displace_the_preview_without_ending_the_share() {
        assert_eq!(preview_height(480.0, true), 0.0);
        assert!(preview_height(480.0, false) > 0.0);
        assert!(preview_height(900.0, true) > 0.0);
    }

    #[test]
    fn asking_never_enlarges_the_picture() {
        for height in 1..1600 {
            let height = height as f32;
            assert!(preview_height(height, true) <= preview_height(height, false));
        }
    }
}
