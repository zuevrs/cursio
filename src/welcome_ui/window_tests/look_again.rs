//! The first screen when its window comes to the front again: the person went to a terminal or a browser to put an agent in from the link of its row, and what the card knows of the Mac is what
//! the Mac had when the card opened. The card looks at the Mac again when there is an agent that could have come, takes in the agent that did, and leaves every other row as it was. The
//! agents are those of the test: nothing of this Mac is looked at and no program is asked (`stand_in_agents`).

use super::*;

/// What the card is told of the look: for each state, whether the window's coming to the front looks again.
#[test]
fn the_card_looks_again_when_an_agent_is_not_here_nothing_is_being_asked_and_the_last_look_is_not_a_moment_old() {
    let long = LOOK_AGAIN_AFTER;
    let short = LOOK_AGAIN_AFTER / 2;
    let some_away = [ready(Agent::Claude), away(Agent::Codex)];
    let all_here = [ready(Agent::Claude), ready(Agent::Codex)];
    let none: [Row; 0] = [];
    let table: [(&str, &[Row], bool, Duration, bool); 7] = [
        ("an agent is not here, the look was long ago", &some_away, false, long, true),
        ("every agent is here: nothing can have come", &all_here, false, long, false),
        ("no agent at all", &none, false, long, false),
        ("the programs are being asked now", &some_away, true, long, false),
        ("the last look was a moment ago", &some_away, false, short, false),
        ("a look a moment ago, and the programs are being asked", &some_away, true, short, false),
        ("the last look was much later than the least", &some_away, false, long * 100, true),
    ];
    for (state, rows, asking, since, again) in table {
        assert_eq!(worth_another_look(rows, asking, since, false), again, "{state}");
    }
    // The chosen agent that is here and has to be seen again (it was signed out, or could not be run) is looked at on coming back, whatever the other rows say; the rest of the rule holds for it too.
    assert!(worth_another_look(&all_here, false, long, true), "the chosen agent is seen again though every agent is here");
    assert!(!worth_another_look(&all_here, true, long, true), "not while the programs are being asked");
    assert!(!worth_another_look(&all_here, false, short, true), "not a moment after the last look");
}

/// What a look at the Mac changes in the rows: only an agent that was not here and is.
#[test]
fn an_agent_that_came_takes_its_row_from_the_look_and_no_other_row_changes_or_moves() {
    let mut came = ready(Agent::Codex);
    came.program = Some(PathBuf::from("/opt/stand-in/codex"));
    let mut rows = vec![ready(Agent::Claude), away(Agent::Codex), away(Agent::Cursor)];
    // The look says Claude is gone from its folder (a folder that is not looked in now), Codex has come, and Cursor has not.
    let now = vec![away(Agent::Claude), away(Agent::Cursor), came.clone()];
    come_in(&mut rows, now);
    assert_eq!(rows, [ready(Agent::Claude), came, away(Agent::Cursor)], "Codex is taken in where it stood; Claude, which was here, and Cursor, which is not, are as they were");

    // A look that finds nothing new changes nothing, and a look of agents the card has no row for adds none.
    // Mended to the new fact: an agent that is here at another file than the card had is taken in too (`program_changed`), so the look that finds nothing new finds each agent at the file it was.
    let before = rows.clone();
    come_in(&mut rows, vec![ready(Agent::Claude), before[1].clone()]);
    assert_eq!(rows, before, "an agent that is here already is not taken in again");
    come_in(&mut rows, Vec::new());
    assert_eq!(rows, before, "a look with no row changes nothing");
}

/// The card, when the window comes to the front, asks for the Mac again and shows the agent that was put in.
#[gpui_kit::test]
fn an_agent_put_in_while_the_card_was_behind_is_found_when_the_window_is_in_front_again(cx: &mut TestAppContext) {
    let (_guard, _handle, view) = welcome_window(cx, vec![ready(Agent::Claude), away(Agent::Codex)], None, WIDE);
    let here = |cx: &mut TestAppContext| cx.update(|cx| view.read(cx).rows.iter().map(|row| (row.agent, row.here)).collect::<Vec<_>>());
    assert_eq!(here(cx), [(Agent::Claude, true), (Agent::Codex, false)], "the card opened over a Mac that had one of the two");

    // The Mac has the second agent now. Coming back at once changes nothing: the card looked a moment ago.
    stand_in_agents(vec![ready(Agent::Claude), ready(Agent::Codex)]);
    cx.update(|cx| {
        view.update(cx, |view, cx| {
            view.asked_at = Instant::now();
            view.back_in_front(cx);
        })
    });
    cx.executor().run_until_parked();
    assert_eq!(here(cx), [(Agent::Claude, true), (Agent::Codex, false)], "a window that was in front a moment ago is not looked at again");
    // The card looked long ago: the agent that was put in is found.
    cx.update(|cx| {
        view.update(cx, |view, cx| {
            view.asked_at = Instant::now().checked_sub(LOOK_AGAIN_AFTER * 2).unwrap_or_else(Instant::now);
            view.back_in_front(cx);
        })
    });
    cx.executor().run_until_parked();
    assert_eq!(here(cx), [(Agent::Claude, true), (Agent::Codex, true)], "the agent that was put in is found, in the row where it stood");
}
