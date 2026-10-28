//! `waitctl NAME [MS]`: a step that waits until a control has been DRAWN, and not until a clock says that it should have been (fix115, p2).
//!
//! A scene that opens a Thread and presses its model chip used to say `wait 2200` and then `ctl chat-setting-model`. 2.2 s is how long a quiet
//! mini takes to start the stand-in agent and draw the chip; beside a worker's build it takes longer, the press found no control or a Thread with
//! no menu was drawn, and fourteen pictures of one run differed for nothing (r115). This step looks at the registry of the controls that a
//! frame drew (`probe`), draws a frame between the looks, and goes on in the look that finds the box, so a quiet mini loses no time and a busy
//! one loses no picture. When the time is out it says so on stderr in a line that holds `gave up` (what `lanes` and `golden` count), adds a
//! line to the census of `CURSIO_SCRIPT_WAITS_LOG` as a `wait_for` that gave up does, and the script goes on (`CURSIO_SCRIPT_STRICT` ends the
//! run there, as it does for a `wait_for`).

use super::why_not;
use super::Waited;
use std::time::Duration;

/// How long the step waits when the script gives no time: a Thread that starts its agent is up in about 2 s on a quiet mini and in well under 10 s
/// on a loaded one.
pub(super) const DEFAULT_LIMIT: Duration = Duration::from_millis(10_000);

/// How often the registry is looked at: the pace of `wait_for`'s looks.
pub(super) const LOOK_EVERY: Duration = Duration::from_millis(50);

/// How many drawn controls that look like the missing one the give-up line names.
const NEAR_CAP: usize = 6;

/// `NAME [MILLISECONDS]`: the control to wait for and, when the script says it, how long to wait.
pub(super) fn parse(rest: &str) -> Result<(String, Duration), String> {
    let mut words = rest.split_whitespace();
    let name = words.next().ok_or("there is no control name to wait for")?;
    let limit = match words.next() {
        None => DEFAULT_LIMIT,
        Some(ms) => Duration::from_millis(ms.parse::<u64>().map_err(|_| format!("the time to wait is a number of milliseconds, not {ms:?}"))?),
    };
    if let Some(extra) = words.next() {
        return Err(format!("it takes a name and the time to wait, and {extra:?} is a third word"));
    }
    Ok((name.to_string(), limit))
}

/// Where the step stands after a look: found, to be looked at again, or out of time. A control that is drawn when the time is out is found.
pub(super) fn verdict(drawn: bool, waited: Duration, limit: Duration) -> Waited {
    if drawn {
        Waited::Found
    } else if waited >= limit {
        Waited::Out
    } else {
        Waited::Keep
    }
}

/// Whether a frame has drawn the control: its box is in the registry and has a size (a control with no size cannot be pressed).
pub(super) fn is_drawn(name: &str) -> bool {
    crate::probe::drawn_of(name).is_some_and(|(_, _, width, height, ..)| width > 0.0 && height > 0.0)
}

/// The names of the controls that are known now, which is what `controls` writes.
pub(super) fn drawn_names() -> Vec<String> {
    crate::probe::all().lines().filter_map(|line| line.split_once(": ").map(|(name, _)| name.to_string())).collect()
}

/// The drawn controls whose names begin as the missing one does: first up to its last dash (`chat-setting-` for `chat-setting-model`), and when
/// none is there up to its first (`chat-`), so that a name that is a little wrong shows what the window has instead.
fn near(name: &str, drawn: &[String]) -> Vec<String> {
    let cut = |at: Option<usize>| at.map(|at| &name[..=at]).filter(|prefix| prefix.len() > 1);
    for prefix in [cut(name.rfind('-')), cut(name.find('-'))].into_iter().flatten() {
        let mut found: Vec<String> = drawn.iter().filter(|other| other.as_str() != name && other.starts_with(prefix)).cloned().collect();
        if !found.is_empty() {
            found.sort();
            found.truncate(NEAR_CAP);
            return found;
        }
    }
    Vec::new()
}

/// What the step says when its time is out: the control, the time, why it is not drawn where the harness knows (`why_not`: a shut fold, a card that is not
/// open), how many controls there are and the ones that look like it.
pub(super) fn gave_up(name: &str, limit: Duration, drawn: &[String]) -> String {
    let similar = near(name, drawn);
    let why = why_not::why(name, &|other| drawn.iter().any(|one| one == other)).map(|why| format!(" ({})", why.words())).unwrap_or_default();
    format!(
        "cursio: gave up waiting for the control {name} after {} ms: no frame drew it{why}; controls drawn now: {}{}",
        limit.as_millis(),
        drawn.len(),
        if similar.is_empty() { String::new() } else { format!(", near it: {}", similar.join(", ")) }
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::harness::strict;
    use crate::harness::Wait;

    fn names(list: &[&str]) -> Vec<String> {
        list.iter().map(|name| name.to_string()).collect()
    }

    #[test]
    fn the_step_takes_a_name_and_a_time_and_ten_seconds_when_the_time_is_left_out() {
        assert_eq!(parse("chat-setting-model"), Ok(("chat-setting-model".to_string(), Duration::from_millis(10_000))));
        assert_eq!(parse("  chat-setting-model   2500 "), Ok(("chat-setting-model".to_string(), Duration::from_millis(2_500))));
        assert_eq!(parse("x 0"), Ok(("x".to_string(), Duration::ZERO)), "zero is one look and no waiting");
        assert!(parse("").unwrap_err().contains("name"));
        assert!(parse("   ").unwrap_err().contains("name"));
        assert!(parse("x soon").unwrap_err().contains("milliseconds"));
        assert!(parse("x -5").unwrap_err().contains("milliseconds"), "a time before now is not a time");
        assert!(parse("x 100 200").unwrap_err().contains("third word"));
    }

    #[test]
    fn a_drawn_control_is_found_at_any_time_and_one_that_is_not_waits_for_its_time_and_not_a_look_more() {
        let limit = Duration::from_millis(500);
        assert_eq!(verdict(true, Duration::ZERO, limit), Waited::Found);
        assert_eq!(verdict(true, limit * 3, limit), Waited::Found, "a look that finds it at the end of the time has it");
        assert_eq!(verdict(false, Duration::ZERO, limit), Waited::Keep);
        assert_eq!(verdict(false, Duration::from_millis(499), limit), Waited::Keep);
        assert_eq!(verdict(false, limit, limit), Waited::Out);
        assert_eq!(verdict(false, Duration::ZERO, Duration::ZERO), Waited::Out, "no time at all is one look");
    }

    /// What the step does for a control that a frame draws only on its fourth look: the loop of the step, with the clock that it counts by
    /// (each `Keep` is one `LOOK_EVERY`), against the registry that a real frame writes to.
    fn looks_until(name: &str, limit: Duration, draws_at_look: Option<u32>) -> (Waited, Duration, u32) {
        let (mut waited, mut looks) = (Duration::ZERO, 0);
        loop {
            looks += 1;
            if draws_at_look == Some(looks) {
                crate::probe::note(name, gpui_kit::Bounds::new(gpui_kit::point(gpui_kit::px(10.0), gpui_kit::px(20.0)), gpui_kit::size(gpui_kit::px(80.0), gpui_kit::px(24.0))));
            }
            match verdict(is_drawn(name), waited, limit) {
                Waited::Keep => waited += LOOK_EVERY,
                done => return (done, waited, looks),
            }
        }
    }

    #[test]
    fn a_control_that_a_frame_draws_late_is_found_in_the_look_that_has_it_and_a_control_never_drawn_gives_up_at_its_time() {
        let _window = crate::probe::lock_window();
        let (done, waited, looks) = looks_until("late-control", DEFAULT_LIMIT, Some(4));
        assert_eq!((done, looks), (Waited::Found, 4));
        assert_eq!(waited, LOOK_EVERY * 3, "three looks found nothing, the fourth did");
        // It is drawn already: found in the first look, with no time spent.
        assert_eq!(looks_until("late-control", DEFAULT_LIMIT, None), (Waited::Found, Duration::ZERO, 1));
        // One that no frame draws is looked for until its time is out, and not a look longer.
        let (done, waited, looks) = looks_until("never-drawn", Duration::from_millis(200), None);
        assert_eq!((done, waited, looks), (Waited::Out, Duration::from_millis(200), 5));
        // A frame that would draw it after the time is a give-up: the step has gone on by then, and that is what the time is for.
        let (done, waited, looks) = looks_until("slow-control", Duration::from_millis(100), Some(9));
        assert_eq!((done, waited, looks), (Waited::Out, Duration::from_millis(100), 3));
        assert!(!is_drawn("slow-control"));
    }

    #[test]
    fn a_control_with_no_size_or_one_that_was_put_away_is_not_drawn() {
        let _window = crate::probe::lock_window();
        let at = |width: f32, height: f32| gpui_kit::Bounds::new(gpui_kit::point(gpui_kit::px(1.0), gpui_kit::px(2.0)), gpui_kit::size(gpui_kit::px(width), gpui_kit::px(height)));
        assert!(!is_drawn("flat-control"));
        crate::probe::note("flat-control", at(0.0, 20.0));
        assert!(!is_drawn("flat-control"), "no width: nothing to press");
        crate::probe::note("flat-control", at(30.0, 0.0));
        assert!(!is_drawn("flat-control"), "no height: nothing to press");
        crate::probe::note("flat-control", at(30.0, 20.0));
        assert!(is_drawn("flat-control"));
        crate::probe::forget_exact("flat-control");
        assert!(!is_drawn("flat-control"), "a control that was put away is not where it was");
    }

    #[test]
    fn the_names_of_the_drawn_controls_are_the_ones_that_controls_writes() {
        let _window = crate::probe::lock_window();
        let at = gpui_kit::Bounds::new(gpui_kit::point(gpui_kit::px(1.0), gpui_kit::px(2.0)), gpui_kit::size(gpui_kit::px(30.0), gpui_kit::px(20.0)));
        crate::probe::note("alpha-one", at);
        crate::probe::note("alpha-two", at);
        assert_eq!(drawn_names(), names(&["alpha-one", "alpha-two"]));
    }

    #[test]
    fn the_give_up_line_says_what_was_waited_for_for_how_long_and_what_the_window_has_that_looks_like_it() {
        let drawn = names(&["chat-setting-mode", "chat-setting-effort", "chat-model-picker", "tab-0", "bar-board"]);
        let said = gave_up("chat-setting-model", Duration::from_millis(10_000), &drawn);
        assert!(said.starts_with("cursio: gave up waiting for the control chat-setting-model after 10000 ms"), "{said}");
        assert!(said.contains("controls drawn now: 5, near it: "), "{said}");
        assert!(said.contains("near it: chat-setting-effort, chat-setting-mode"), "the controls of the same family, in order: {said}");
        assert!(!said.contains("tab-0") && !said.contains("chat-model-picker"), "only the family of the name: {said}");
        assert!(!said.contains('\n'), "one line: {said}");
        assert!(said.contains("gave up"), "the words that the runners count: {said}");
    }

    #[test]
    fn a_name_that_is_a_little_wrong_is_shown_the_names_that_begin_as_it_does_and_a_family_with_none_shows_the_wider_one() {
        let drawn = names(&["chat-setting-effort", "chat-field", "settings-body"]);
        // `chat-setting-` has the one family; `chat-` is the wider one for a name whose own family is not there.
        assert_eq!(near("chat-setting-model", &drawn), names(&["chat-setting-effort"]));
        assert_eq!(near("chat-sending", &drawn), names(&["chat-field", "chat-setting-effort"]));
        assert_eq!(near("chat-setting-model", &names(&["chat-field", "settings-body"])), names(&["chat-field"]), "the wider family when its own is not there");
        assert_eq!(near("nothing", &drawn), Vec::<String>::new(), "a name with no dash has no family");
        assert_eq!(near("-", &drawn), Vec::<String>::new());
        let many: Vec<String> = (0..20).map(|n| format!("chat-setting-{n:02}")).collect();
        assert_eq!(near("chat-setting-x", &many).len(), NEAR_CAP, "the line stays a line");
        let said = gave_up("zzz", Duration::from_millis(5), &[]);
        assert!(said.ends_with("controls drawn now: 0"), "{said}");
    }

    #[test]
    fn a_give_up_is_a_line_of_the_census_like_the_one_of_a_wait_for_with_the_kind_control() {
        let wait = Wait { kind: "control".to_string(), limit: Duration::from_millis(10_000), text: "chat-setting-model".to_string() };
        assert_eq!(strict::census_line("scene.txt", &wait, Duration::from_millis(10_021)), "scene.txt\tcontrol\t10000\t10021\tchat-setting-model\n");
    }

    #[test]
    fn the_step_is_in_the_doc_of_the_file_and_in_its_match() {
        let source = include_str!("../harness.rs");
        assert!(source.contains("//! waitctl NAME [MS]"), "the doc at the top names the step, as it names `ctlinto`");
        assert!(source.contains("\"waitctl\" =>"), "the step has its arm");
        assert!(source.contains("mod waitctl;"), "and its module is declared");
    }
}
