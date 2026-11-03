//! The notice of a quiet agent has the Stop beside it, for every agent (`fix182_threads_real_runs`, t1, b721): `no word from OpenCode for 1m` was
//! words only, and a person who read it looked for the button that ends the turn. The Stop of a wait for a failed turn to be sent again was the
//! only one in the line. This is the line as data; `window_tests::live_line_stop` draws it and presses it.

use crate::chat_ui::live_line::{Facts, Live};
use std::time::{Duration, Instant};

fn at(base: Instant, ms: u64) -> Instant {
    base + Duration::from_millis(ms)
}

/// A frame's facts for an agent of a card that has told `news` things so far and does `doing`.
fn heard(agent: &'static str, doing: Option<&str>, secs: u64, news: u64) -> Facts {
    Facts { doing: doing.map(str::to_string), secs, news, agent, ..Facts::default() }
}

/// The line as it stands at `ms` after the first frame, the turn having gone on for `secs`.
fn stands(live: &mut Live, t0: Instant, facts: &Facts, ms: u64) -> (bool, Option<String>) {
    let shown = live.lay(Some(facts), at(t0, ms), true).line.expect("the line is up").line;
    (shown.stop, shown.quiet)
}

#[test]
fn the_stop_comes_with_the_quiet_words_at_the_minute_and_goes_with_them_for_every_agent() {
    for agent in ["Claude Code", "Codex", "OpenCode", "Cursor Agent", "omp", ""] {
        let (mut live, t0) = (Live::default(), Instant::now());
        live.lay(Some(&heard(agent, None, 0, 3)), t0, true);
        assert!(live.lay(Some(&heard(agent, None, 0, 3)), at(t0, 300), true).line.is_some(), "the line is up");
        for ms in [301, 30_000, 59_999] {
            assert_eq!(stands(&mut live, t0, &heard(agent, None, ms / 1000, 3), ms), (false, None), "{agent:?} at {ms} ms: a person who is waiting a while has no Stop in the line");
        }
        let (stop, quiet) = stands(&mut live, t0, &heard(agent, None, 60, 3), 60_000);
        assert!(stop && quiet.is_some(), "{agent:?}: the quiet words have their Stop beside them");
        // One more thing told, and both are gone in that frame.
        assert_eq!(stands(&mut live, t0, &heard(agent, None, 61, 4), 61_000), (false, None), "{agent:?}");
    }
}

#[test]
fn a_call_that_goes_on_and_an_agent_that_thinks_have_no_stop_in_the_line() {
    let (mut live, t0) = (Live::default(), Instant::now());
    live.lay(Some(&heard("Claude Code", Some("Reading src/main.rs"), 0, 3)), t0, true);
    live.lay(Some(&heard("Claude Code", Some("Reading src/main.rs"), 0, 3)), at(t0, 300), true);
    assert_eq!(stands(&mut live, t0, &heard("Claude Code", Some("Reading src/main.rs"), 100, 3), 100_000), (false, None), "a call that goes on says what it does and has no Stop");
    assert_eq!(stands(&mut live, t0, &heard("Claude Code", Some("Thinking"), 101, 3), 101_000), (false, None));
}
