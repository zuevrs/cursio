//! `windows FILE`, `waitwindow KIND N [MS]` and `closewindow agent`: the steps that name the windows of a run and drive the way back from the window of an agent.
//!
//! A script that moves a Thread out into a window of its own (`Move to window`) and gives it back, over and over, has to know which windows are open and to be able to end one the way the
//! red button does. `windows FILE` writes one line for each window (`main X Y W H`, `settings X Y W H`, `agent PANE X Y W H`: the window of an agent says the pane it holds), so that a
//! count of what a cycle leaves behind is a count of lines. `waitwindow agent N [MS]` waits until N windows of the kind are open (0: until the last has gone), as `waitctl` waits for a
//! control and `waitfile` for a file, and gives up in a line that holds `gave up`. `closewindow agent` is the red button of the newest window of an agent: the agent goes back to the window it
//! came from as a tab at the place its tab stood, with the words in its field, and the window goes (`agent_window::give_back_newest`). A scripted window has no red button to press, and
//! `key cmd-w` goes to the window that has the keyboard, which a script cannot always say.

use gpui_kit::AnyWindowHandle;
use std::time::Duration;

/// The kinds of window that a script may wait for: the settings window and the windows of agents (the first window is always there).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Kind {
    Agent,
    Settings,
}

impl Kind {
    pub(super) fn word(self) -> &'static str {
        match self {
            Kind::Agent => "agent",
            Kind::Settings => "settings",
        }
    }
}

/// How long the step waits when the script gives no time: a window opens in a few frames on a quiet machine and in well under ten seconds on a busy one.
pub(super) const DEFAULT_LIMIT: Duration = Duration::from_millis(10_000);

/// `KIND COUNT [MILLISECONDS]`: the kind of window, how many of them are to be open, and when the script says it, how long to wait.
pub(super) fn parse_wait(rest: &str) -> Result<(Kind, usize, Duration), String> {
    let mut words = rest.split_whitespace();
    let kind = match words.next() {
        Some("agent") => Kind::Agent,
        Some("settings") => Kind::Settings,
        Some(other) => return Err(format!("the windows to wait for are `agent` and `settings`, not {other:?}")),
        None => return Err("there is no kind of window to wait for (`agent` or `settings`)".to_string()),
    };
    let count = words.next().ok_or("there is no number of windows to wait for")?;
    let count = count.parse::<usize>().map_err(|_| format!("the number of windows is a number, not {count:?}"))?;
    let limit = match words.next() {
        None => DEFAULT_LIMIT,
        Some(ms) => Duration::from_millis(ms.parse::<u64>().map_err(|_| format!("the time to wait is a number of milliseconds, not {ms:?}"))?),
    };
    if let Some(extra) = words.next() {
        return Err(format!("it takes a kind, a number and the time to wait, and {extra:?} is a fourth word"));
    }
    Ok((kind, count, limit))
}

/// How many windows of the kind are open now.
pub(super) fn count(kind: Kind, cx: &mut gpui_kit::AsyncApp) -> usize {
    cx.update(|cx| match kind {
        Kind::Agent => crate::workspace::agent_window::open_ones(cx).len(),
        Kind::Settings => usize::from(crate::shell::settings_window::open_handle(cx).is_some()),
    })
}

/// A window as `windows` says it: its kind, the pane it holds (a window of an agent), and where it stands in points (none where it was closed as the step looked).
pub(super) struct Row {
    pub(super) kind: &'static str,
    pub(super) pane: Option<u32>,
    pub(super) bounds: Option<[f32; 4]>,
}

/// The lines that `windows` writes: one for each window, in the order they were given.
pub(super) fn describe(rows: &[Row]) -> String {
    let mut out = String::new();
    for row in rows {
        out.push_str(row.kind);
        if let Some(pane) = row.pane {
            out.push_str(&format!(" {pane}"));
        }
        match row.bounds {
            Some([x, y, width, height]) => out.push_str(&format!(" {x} {y} {width} {height}")),
            None => out.push_str(" gone"),
        }
        out.push('\n');
    }
    out
}

/// Where a window stands: its left and top edge and its width and height, in points.
pub(super) fn bounds_of(handle: &AnyWindowHandle, cx: &mut gpui_kit::AsyncApp) -> Option<[f32; 4]> {
    handle
        .update(cx, |_, window, _| {
            let area = window.window_bounds().get_bounds();
            [f32::from(area.origin.x), f32::from(area.origin.y), f32::from(area.size.width), f32::from(area.size.height)]
        })
        .ok()
}

/// What the step says when its time is out: the kind, how many were waited for, how many are open, and for how long.
pub(super) fn gave_up(kind: Kind, wanted: usize, open: usize, limit: Duration) -> String {
    format!(
        "cursio: gave up waiting for {wanted} window{} of the kind {} after {} ms: {open} {} open",
        if wanted == 1 { "" } else { "s" },
        kind.word(),
        limit.as_millis(),
        if open == 1 { "is" } else { "are" }
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_wait_takes_a_kind_a_number_and_a_time_and_ten_seconds_when_the_time_is_left_out() {
        assert_eq!(parse_wait("agent 1"), Ok((Kind::Agent, 1, Duration::from_millis(10_000))));
        assert_eq!(parse_wait("  agent   0  3000 "), Ok((Kind::Agent, 0, Duration::from_millis(3_000))));
        assert_eq!(parse_wait("settings 1 500"), Ok((Kind::Settings, 1, Duration::from_millis(500))));
        assert!(parse_wait("").unwrap_err().contains("no kind"));
        assert!(parse_wait("agent").unwrap_err().contains("no number"));
        assert!(parse_wait("main 1").unwrap_err().contains("`agent` and `settings`"), "the first window is always there and is not waited for");
        assert!(parse_wait("agent two").unwrap_err().contains("is a number"));
        assert!(parse_wait("agent -1").unwrap_err().contains("is a number"), "a number of windows below nothing is not one");
        assert!(parse_wait("agent 1 soon").unwrap_err().contains("milliseconds"));
        assert!(parse_wait("agent 1 100 more").unwrap_err().contains("fourth word"));
    }

    #[test]
    fn the_windows_are_told_one_line_each_with_the_pane_of_an_agent_and_where_the_window_stands() {
        let rows = [
            Row { kind: "main", pane: None, bounds: Some([0.0, 0.0, 1320.0, 836.0]) },
            Row { kind: "agent", pane: Some(7), bounds: Some([120.5, 80.0, 900.0, 640.0]) },
            Row { kind: "agent", pane: Some(9), bounds: None },
        ];
        assert_eq!(describe(&rows), "main 0 0 1320 836\nagent 7 120.5 80 900 640\nagent 9 gone\n");
        assert_eq!(describe(&[]), "", "no window is no line");
    }

    #[test]
    fn the_give_up_line_says_which_windows_how_many_and_for_how_long() {
        let said = gave_up(Kind::Agent, 0, 2, Duration::from_millis(10_000));
        assert_eq!(said, "cursio: gave up waiting for 0 windows of the kind agent after 10000 ms: 2 are open");
        assert!(said.contains("gave up") && !said.contains('\n'), "the words that the runners count, in one line: {said}");
        assert_eq!(gave_up(Kind::Settings, 1, 1, Duration::from_millis(50)), "cursio: gave up waiting for 1 window of the kind settings after 50 ms: 1 is open");
    }

    #[test]
    fn the_steps_are_in_the_doc_of_the_file_and_in_its_match() {
        let source = include_str!("../harness.rs");
        for step in ["windows", "waitwindow", "closewindow"] {
            assert!(source.contains(&format!("//! {step} ")), "the doc at the top names the step `{step}`");
            assert!(source.contains(&format!("\"{step}\" =>")), "the step `{step}` has its arm");
        }
        assert!(source.contains("mod windows_step;"), "and its module is declared");
    }
}
