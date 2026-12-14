//! What the chip of the model says of the model's name.
//!
//! The chip is the one place that says which model the Thread runs on, and it stands in a row that has little room, so it says the NAME of the model and leaves the rest to the menu and the tip of the
//! chip, which say it whole: the provider that an agent adds in brackets (`GLM-5.3-Flash (z.ai)`) or in front with a slash (`anthropic/claude-sonnet-4-5`) is not part of the name. Where the agent has two
//! models of one name that only the provider tells apart, the chip keeps it, for it would say the same for both. A name that the room cannot hold is cut in its middle, with an ellipsis: the start of
//! an id is what its models share (`claude-sonnet-4`) and its end is what tells one from another (`-20250514`, `-thinking`, `:free`), so a cut at the end would keep what every row says.

use super::{CHIP_WORDS, is_usual};

/// The fewest letters of a name that is kept alone once its qualifier or its provider is taken off: `GLM (z.ai)` would be left with three, which is a word and no name, so it stays whole.
const LEAST: usize = 4;

/// Companies and routers whose ids an agent writes in brackets after the name of a model (`GLM-5.3-Flash (openrouter)`), in lower case. A word that is not here and no address (`z.ai`) says something of the model
/// (`long`, `High`, `preview`), and the chip keeps it.
const PROVIDERS: &[&str] = &[
    "alibaba", "amazon", "anthropic", "azure", "baseten", "bedrock", "cerebras", "cloudflare", "cohere", "copilot", "deepinfra", "deepseek", "fireworks", "github", "google", "groq", "huggingface", "litellm",
    "lmstudio", "minimax", "mistral", "moonshot", "nebius", "nvidia", "ollama", "openai", "opencode", "openrouter", "perplexity", "together", "vercel", "vertex", "xai", "zai",
];

/// What an address ends with (`z.ai`, `together.ai`, `deepinfra.com`).
const ADDRESS_ENDS: [&str; 9] = ["ai", "com", "io", "dev", "net", "app", "co", "org", "cloud"];

/// The name of a model as the chip says it, among the names of the agent's models (`siblings`, the titles of its rows, the model's own among them): the provider in brackets at its end and the provider
/// before a slash go unless another model of the agent has the same name without them, and what is left is cut to `room` letters in its middle, between whole clusters (`graphemes::middle`). A
/// qualifier that is no provider goes where the name is longer than the short chip says (`CHIP_WORDS`), as it always did. The agent's own `Default` says what it says.
pub fn chip_name(name: &str, siblings: &[&str], room: usize) -> String {
    crate::graphemes::middle(plain(name.trim(), siblings), room.max(1))
}

/// Whether the layout cuts `words` in their middle where its row has less room than they ask: only a name longer than the short chip says (`CHIP_WORDS`), an id, which is told from the others by its
/// end. A shorter name keeps its start, as the name of every chip did: `Claude Sonnet` and not `Claude S…t 4.5`, and not `Claude … 4.5`, which an Opus and a Sonnet are alike.
pub fn cut_in_middle(words: &str) -> bool {
    words.chars().count() > CHIP_WORDS
}

fn plain<'a>(own: &'a str, siblings: &[&str]) -> &'a str {
    if is_usual(own) {
        return own;
    }
    let others = || siblings.iter().copied().map(str::trim).filter(|other| *other != own);
    let name = match base_of(own) {
        Some(base) if !others().any(|other| bare(other) == base) => base,
        _ => own,
    };
    match model_of(name) {
        Some(model) if !others().any(|other| model_of(bare(other)).unwrap_or_else(|| bare(other)) == model) => model,
        _ => name,
    }
}

/// What a name with a qualifier in brackets at its end says before it (`GLM-5.3-Flash` of `GLM-5.3-Flash (z.ai)`), where the qualifier is a provider (`is_provider`) or the name is longer than the
/// short chip says, and what is left is a name of `LEAST` letters at least.
fn base_of(name: &str) -> Option<&str> {
    let name = name.trim_end();
    let inside = name.strip_suffix(')')?;
    let start = inside.find(" (")?;
    let base = name[..start].trim_end();
    let kept = &inside[start + 2..];
    ((is_provider(kept) || name.chars().count() > CHIP_WORDS) && base.chars().count() >= LEAST).then_some(base)
}

/// Whether the words in brackets are a provider or a router and nothing else: one of `PROVIDERS` (its id may go on after a hyphen: `openai-codex`, `github-copilot`) or an address (`z.ai`).
fn is_provider(words: &str) -> bool {
    let lower = words.to_ascii_lowercase();
    if lower.is_empty() || !lower.chars().all(|letter| letter.is_ascii_alphanumeric() || matches!(letter, '.' | '-' | '_')) {
        return false;
    }
    let is_address = lower.rsplit_once('.').is_some_and(|(site, end)| !site.is_empty() && ADDRESS_ENDS.contains(&end));
    is_address || lower.split(['-', '_']).next().is_some_and(|first| PROVIDERS.contains(&first))
}

/// A name without its qualifier where it has one: what two models are told apart by, if they are the same here.
fn bare(name: &str) -> &str {
    base_of(name).unwrap_or(name)
}

/// What a name that is a provider's id (`provider/model`, one word, the provider's own words as a program writes them: `openrouter/anthropic/claude-3.5-sonnet`) says after its last slash, where that is a name
/// of `LEAST` letters at least. A path or an address that has a slash in it is no id of a provider and is left as it is.
fn model_of(name: &str) -> Option<&str> {
    if name.contains(char::is_whitespace) {
        return None;
    }
    let at = name.rfind('/')?;
    let provider_words = name[..at].split('/').all(|part| {
        part.chars().next().is_some_and(|first| first.is_ascii_alphanumeric()) && part.chars().all(|letter| letter.is_ascii_alphanumeric() || matches!(letter, '.' | '-' | '_'))
    });
    let model = &name[at + 1..];
    (provider_words && model.chars().count() >= LEAST).then_some(model)
}
