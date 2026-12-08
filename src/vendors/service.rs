//! The company whose servers an agent's own program talks to: the name a person says it by and the domains that are its own. A failed road to those servers is told with the name
//! (`thread_states::reach`: `Cursio cannot reach Claude’s servers from this network`), and a host that is not one of these domains is a gateway or a cloud of the person's own and is
//! never told as the company's. The names are the companies' own and stay as they are in every language.

use super::VendorId;

/// A company whose servers an agent's own program talks to.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Service {
    /// How a person says it before `’s servers`: `Claude`.
    pub name: &'static str,
    /// The domains whose hosts are the company's own (`api.openai.com` is of `openai.com`).
    pub domains: &'static [&'static str],
}

impl Service {
    /// Whether `host` is the company's own: a domain of it, or a name below one.
    pub(crate) fn owns(&self, host: &str) -> bool {
        self.domains.iter().any(|domain| host == *domain || host.strip_suffix(domain).is_some_and(|front| front.ends_with('.')))
    }
}

const CLAUDE: Service = Service { name: "Claude", domains: &["anthropic.com", "claude.ai", "claude.com"] };
const OPENAI: Service = Service { name: "OpenAI", domains: &["openai.com", "chatgpt.com"] };
const CURSOR: Service = Service { name: "Cursor", domains: &["cursor.sh", "cursor.com"] };
const GOOGLE: Service = Service { name: "Google", domains: &["googleapis.com", "google.com", "gstatic.com"] };
const XAI: Service = Service { name: "xAI", domains: &["x.ai", "grok.com"] };
const FACTORY: Service = Service { name: "Factory", domains: &["factory.ai"] };
const DEVIN: Service = Service { name: "Devin", domains: &["devin.ai", "cognition.ai", "windsurf.com", "codeium.com"] };

/// The company whose servers the agent's own program talks to: none for an agent that is a client of any provider that the person names, which has no servers of its own to name. A new agent
/// has to be put here (the match has no other arm), and `thread_states::reach_tests` says which are which.
pub(crate) fn service_of(id: VendorId) -> Option<&'static Service> {
    match id {
        VendorId::Claude => Some(&CLAUDE),
        VendorId::Codex => Some(&OPENAI),
        VendorId::Cursor => Some(&CURSOR),
        VendorId::Gemini | VendorId::Antigravity => Some(&GOOGLE),
        VendorId::Grok => Some(&XAI),
        VendorId::Droid => Some(&FACTORY),
        VendorId::Devin => Some(&DEVIN),
        VendorId::Omp | VendorId::Pi | VendorId::OpenCode | VendorId::Dsh | VendorId::Hermes => None,
        #[cfg(test)]
        VendorId::Tenth => None,
    }
}
