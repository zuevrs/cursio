//! Tests only: which agents a pick in Settings puts on (`switch_on.rs`), and what the row of an agent says of a fetch that failed (`catalogue_page::health::fetch_failed_words`). Nothing is
//! fetched and no agent is started: the question is which adapters a pick asks for.

use super::switch_on::put_on_by;
use crate::adapters::{Failed, Reason};
use crate::config::Config;
use crate::config_edit::Pick;

fn ids(words: &[&str]) -> Vec<String> {
    words.iter().map(|word| word.to_string()).collect()
}

fn hiding(ids: &str) -> Config {
    Config::parse(&format!("[agent_menu]\nhidden = [{ids}]\n")).unwrap()
}

#[test]
fn only_a_pick_that_puts_an_agent_on_to_open_as_a_thread_asks_for_its_adapter() {
    let nothing = Config::default();
    let by = |pick: Pick, config: &Config| put_on_by(&pick, config);
    // The choice of the Thread for an agent that goes through an adapter; a choice of the Terminal, and an agent that has no adapter, ask nothing.
    assert_eq!(by(Pick::AcpAgent("Claude Code".into(), true), &nothing), ["claude"]);
    assert_eq!(by(Pick::AcpAgent("Codex".into(), true), &nothing), ["codex"]);
    assert_eq!(by(Pick::AcpAgent("Claude Code".into(), false), &nothing), Vec::<&str>::new());
    assert_eq!(by(Pick::AcpAgent("Cursor Agent".into(), true), &nothing), Vec::<&str>::new());
    // The switch of the `+` menu: the agent that is shown again is put on, one that is hidden is not, and one that stays as it was is not asked a second time.
    let hidden = hiding("\"claude-code\"");
    assert_eq!(by(Pick::AgentMenuHidden(ids(&[])), &hidden), ["claude"]);
    assert_eq!(by(Pick::AgentMenuHidden(ids(&["claude-code"])), &nothing), Vec::<&str>::new());
    assert_eq!(by(Pick::AgentMenuHidden(ids(&["claude-code", "codex"])), &hidden), Vec::<&str>::new());
    assert_eq!(by(Pick::AgentMenuHidden(ids(&["claude-code"])), &hidden), Vec::<&str>::new());
    // Shown again, but it opens in its own screen: no Thread is going to start, so there is nothing to be ready for.
    let in_the_terminal = Config::parse("own_screen_agents = [\"Claude Code\"]\n[agent_menu]\nhidden = [\"claude-code\"]\n").unwrap();
    assert_eq!(by(Pick::AgentMenuHidden(ids(&[])), &in_the_terminal), Vec::<&str>::new());
    // Any other pick is none of this.
    assert_eq!(by(Pick::AgentMenuOrder(ids(&["codex"])), &nothing), Vec::<&str>::new());
}

#[test]
fn a_fetch_that_failed_is_worded_on_the_row_only_where_the_cause_is_one_that_a_person_can_mend() {
    let said = |reason: Option<Reason>| super::super::catalogue_page::health::fetch_failed_words("Codex", &Failed { reason, ..Failed::said("it failed") });
    let mendable = [Reason::Certificate, Reason::Offline, Reason::ProxyLogin, Reason::Registry, Reason::DiskFull, Reason::NoRight];
    for reason in Reason::ALL {
        let expected = mendable.contains(&reason).then(|| crate::thread_states::adapter_words::line("Codex", reason));
        assert_eq!(said(Some(reason)), expected, "{reason:?}");
    }
    // npm's words said no cause: the first Thread tries by itself and says what it met there, and the row stays silent.
    assert_eq!(said(None), None);
}
