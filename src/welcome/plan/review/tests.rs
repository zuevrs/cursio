use super::*;
use crate::welcome::Standing;

fn row(agent: Agent, probe: Probe) -> Row {
    Row { agent, here: true, program: Some("tools/agent".into()), probe, hooks: Standing::Open }
}

fn status(signed_in: Option<bool>) -> Probe {
    Probe::Answered { version: None, signed_in }
}

#[test]
fn the_same_program_can_expire_and_recover_independently_of_its_neighbour() {
    let (selected, other) = (Agent::Codex, Agent::Claude);
    let sibling = row(other, status(Some(true)));
    let mut rows = vec![sibling.clone(), row(selected, status(Some(true)))];
    for result in [Some(false), None, Some(false), Some(true)] {
        let fresh = row(selected, Probe::Pending);
        refresh(&mut rows, vec![fresh.clone(), row(other, Probe::Pending)], Some(selected));
        assert_eq!(rows[1], fresh);
        answer(&mut rows, selected, status(result));
        assert_eq!(rows[1].probe, status(result));
        assert_eq!(rows[0], sibling);
    }
}

#[test]
fn a_missing_program_or_a_configured_command_cannot_inherit_a_session() {
    let agent = Agent::Claude;
    let mut rows = [row(agent, status(Some(true)))];
    assert!(!present(&rows[0], |_| false));
    let missing = Row { here: false, program: None, ..row(agent, Probe::Pending) };
    refresh(&mut rows, vec![missing.clone()], Some(agent));
    answer(&mut rows, agent, status(Some(true)));
    assert_eq!(rows[0], missing);
    assert!(!present(&rows[0], |_| true));

    let custom = row(agent, Probe::NotAsked);
    refresh(&mut rows, vec![custom.clone()], Some(agent));
    answer(&mut rows, agent, status(Some(true)));
    assert_eq!(rows[0], custom);
    refresh(&mut rows, Vec::new(), Some(agent));
    assert!(!rows[0].here);
    refresh(&mut rows, vec![row(agent, Probe::Pending)], Some(agent));
    answer(&mut rows, agent, status(Some(true)));
    assert_eq!(rows[0], row(agent, status(Some(true))));
}

#[test]
fn reopening_after_an_interruption_forgets_the_session_without_probing_an_override() {
    let (a, b) = (Agent::Claude, Agent::Codex);
    let mut rows = [row(a, status(Some(true))), row(b, Probe::NotAsked)];
    let mut invalidated = Vec::new();
    reopen(&mut rows, |agent| invalidated.push(agent));
    assert_eq!(invalidated, [a]);
    assert_eq!(rows[0].probe, Probe::Pending);
    assert_eq!(rows[1].probe, Probe::NotAsked);
    answer(&mut rows, a, status(Some(false)));
    reopen(&mut rows, |agent| invalidated.push(agent));
    assert_eq!(rows[0].probe, Probe::Pending);
    answer(&mut rows, a, status(Some(true)));
    assert_eq!(rows[0].probe, status(Some(true)));
    assert_eq!(rows[1].probe, Probe::NotAsked);
}
