//! Which agents a change in Settings puts on, so that their adapters are fetched at once and the first Thread of each does not wait for npm (`adapters::ahead`). A person who puts an agent on
//! is the moment the fetch is for: the Thread that they choose for an agent that opened in its own screen, and the agents that they show again in the `+` menu. (Set up, the third way, asks
//! for the fetch where it begins its own job, `change_files`; the launch and the first screen ask for theirs where they are.) Nothing here fetches: it says which agents, and the caller asks.

use crate::config::Config;
use crate::config_edit::Pick;

/// The cards' keys of the agents that this pick puts on, as `config` stands BEFORE the pick: an agent that is chosen to open as a Thread, and each agent that leaves the list of the hidden
/// ones of the `+` menu and opens as a Thread. An agent that is not one of those that go through an adapter has no key here, and a pick of anything else puts none on.
pub(in crate::settings_ui) fn put_on_by(pick: &Pick, config: &Config) -> Vec<&'static str> {
    let adapters = crate::adapters::known();
    match pick {
        Pick::AcpAgent(name, true) => adapters.into_iter().filter(|adapter| crate::agents::same_agent(adapter.display, name)).map(|adapter| adapter.name).collect(),
        Pick::AgentMenuHidden(hidden) => adapters
            .into_iter()
            .filter(|adapter| {
                let id = crate::catalogue::id_of_known(adapter.display);
                config.agent_menu.is_hidden(&id) && !hidden.contains(&id) && crate::agents::opens_in(config, adapter.display) == crate::agents::Form::Chat
            })
            .map(|adapter| adapter.name)
            .collect(),
        _ => Vec::new(),
    }
}
