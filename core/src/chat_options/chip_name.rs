//! What the chip of the model says of the model's name.
//!
//! The chip is the one place that says which model the Thread runs on, and it stands in a row that has little room, so it says the NAME of the model and leaves the rest to the menu and the tip of the
//! chip, which say it whole: the provider that an agent adds in brackets (`GLM-5.3-Flash (z.ai)`), in front with a slash (`anthropic/claude-sonnet-4-5`) or in front with a spaced slash, the way OpenCode
//! words every model of its list (`OpenCode Go / Hy4 flash`), is not part of the name. Where the agent has two models of one name that only the provider tells apart, the chip keeps it, for it would
//! say the same for both: in brackets or with its slash as the agent wrote it, and for a provider in front with a spaced slash the model comes first and the provider after it, as short as tells the two
//! apart (`Hy4 flash · Go`). A name that the room cannot hold is cut in its middle, with an ellipsis: the start of an id is what its models share (`claude-sonnet-4`) and its end is what tells one from
//! another (`-20250514`, `-thinking`, `:free`), so a cut at the end would keep what every row says. What the chip says is never what is sent: the value of the row is the agent's and stays as it is.

use super::{CHIP_WORDS, is_usual};
use std::borrow::Cow;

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
/// before a slash, spaced or not, go unless another model of the agent has the same name without them (a provider that stays before a spaced slash comes after the model, short: `Hy4 flash · Go`), and
/// what is left is cut to `room` letters in its middle, between whole clusters (`graphemes::middle`). A qualifier that is no provider goes where the name is longer than the short chip says (`CHIP_WORDS`),
/// as it always did. The agent's own `Default` says what it says.
pub fn chip_name(name: &str, siblings: &[&str], room: usize) -> String {
    let room = room.max(1);
    match plain(name.trim(), siblings) {
        Said::Words(words) => crate::graphemes::middle(&words, room),
        Said::WithProvider { model, provider } => with_provider(model, provider, room),
    }
}

/// What a name says before the room it has is looked at.
enum Said<'a> {
    /// The words as they stand: a room that is too small for them cuts them in their middle.
    Words(Cow<'a, str>),
    /// A model that another of the list has the same name of, with its provider after it (`Hy4 flash · Go`): the model stays whole and first, and it is the provider that gives way to the room.
    WithProvider { model: &'a str, provider: &'a str },
}

/// The fewest letters of a provider that the chip keeps beside its model where the room is short: with none, the two models of one name would say the same.
const PROVIDER_LEAST: usize = 5;
/// What stands between a model and its provider.
const PROVIDER_MARK: &str = " \u{b7} ";

/// A model and its provider in `room` letters: both whole where they fit; else the model whole and the provider cut at its end (`Hy4 flash · OpenCode…`), and only where even that leaves the model
/// no room, the model cut in its middle (`graphemes::middle`) beside the few letters of the provider that tell it from its twin.
fn with_provider(model: &str, provider: &str, room: usize) -> String {
    let (model_letters, provider_letters, mark) = (model.chars().count(), provider.chars().count(), PROVIDER_MARK.chars().count());
    if model_letters + mark + provider_letters <= room {
        return format!("{model}{PROVIDER_MARK}{provider}");
    }
    let model_room = model_letters.min(room.saturating_sub(mark + provider_letters.min(PROVIDER_LEAST)).max(1));
    let provider_room = room.saturating_sub(model_room + mark);
    if provider_room < 2 {
        return crate::graphemes::middle(model, room);
    }
    let provider = if provider_room >= provider_letters {
        provider.to_string()
    } else {
        format!("{}\u{2026}", crate::graphemes::head(provider, provider_room - 1).trim_end())
    };
    format!("{}{PROVIDER_MARK}{provider}", crate::graphemes::middle(model, model_room))
}

/// Whether the layout cuts `words` in their middle where its row has less room than they ask: only a name longer than the short chip says (`CHIP_WORDS`), an id, which is told from the others by its
/// end. A shorter name keeps its start, as the name of every chip did: `Claude Sonnet` and not `Claude S…t 4.5`, and not `Claude … 4.5`, which an Opus and a Sonnet are alike.
pub fn cut_in_middle(words: &str) -> bool {
    words.chars().count() > CHIP_WORDS
}

fn plain<'a>(own: &'a str, siblings: &[&str]) -> Said<'a> {
    if is_usual(own) {
        return Said::Words(Cow::Borrowed(own));
    }
    let others = || siblings.iter().copied().map(str::trim).filter(|other| *other != own);
    let name = match base_of(own) {
        Some(base) if !others().any(|other| bare(other) == base) => base,
        _ => own,
    };
    if let Some((provider, model)) = under_provider(name).filter(|(provider, _)| says_a_provider(provider, &others)) {
        // The model first and whole. Where another model of the list has the same name under another provider (or under none) the chip would say the same for both, so the provider follows it, as short as it can be.
        let rivals: Vec<Option<&str>> = others().filter(|other| same_words(model_part(other), model)).map(|other| under_provider(bare(other)).map(|(provider, _)| provider)).collect();
        return if rivals.is_empty() { Said::Words(Cow::Borrowed(model)) } else { Said::WithProvider { model, provider: short_provider(provider, &rivals) } };
    }
    Said::Words(Cow::Borrowed(match model_of(name) {
        Some(model) if !others().any(|other| model_of(bare(other)).unwrap_or_else(|| bare(other)) == model) => model,
        _ => name,
    }))
}

/// The most letters that the provider before a spaced slash has: a longer text is a sentence and no label of a company.
const LABEL_LETTERS: usize = 32;

/// What a name that has its provider in front, set off by a spaced slash (`OpenCode Go / Hy4 flash`, the way OpenCode words every model of its list), says: the provider and the model, where the provider is a
/// short label (letters, digits, spaces and the marks of an address) and the model is a name of `LEAST` letters at least. A slash with no spaces round it is an id (`model_of`) and a path, not this.
fn under_provider(name: &str) -> Option<(&str, &str)> {
    let (provider, model) = name.split_once(" / ")?;
    let (provider, model) = (provider.trim(), model.trim());
    let label = provider.chars().next().is_some_and(char::is_alphanumeric)
        && provider.chars().count() <= LABEL_LETTERS
        && provider.chars().all(|letter| letter.is_alphanumeric() || matches!(letter, ' ' | '.' | '-' | '_' | '+'));
    (label && model.chars().count() >= LEAST).then_some((provider, model))
}

/// Whether the words before a spaced slash are a provider and not a part of the name: one of the companies and routers that are known (`PROVIDERS`, by the first word: `OpenCode Go`), an address, or a label
/// that another model of the list has in front as well, which is how a list that is grouped by provider says it. A label with a figure in it is a model (`Opus 4.5 / 1M context`, `Opus 4.5 / 200K`), whose
/// words after the slash are a variant of it, and is never taken for a provider by repeating.
fn says_a_provider<'a, I: Iterator<Item = &'a str>>(provider: &str, others: &impl Fn() -> I) -> bool {
    provider.split_whitespace().next().is_some_and(is_provider)
        || (!provider.chars().any(|letter| letter.is_ascii_digit()) && others().filter_map(|other| under_provider(bare(other))).any(|(label, _)| same_words(label, provider)))
}

/// What the model of a name is without its provider, in any of the forms that a provider is said in: the name as it stands where it has none.
fn model_part(name: &str) -> &str {
    let name = bare(name);
    under_provider(name).map(|(_, model)| model).or_else(|| model_of(name)).unwrap_or(name)
}

/// Whether two texts are one name to a person: the same words without the case.
fn same_words(one: &str, other: &str) -> bool {
    one == other || crate::fold::lower(one) == crate::fold::lower(other)
}

/// The provider as short as tells it from the `rivals` that have the same model (`None`: a rival that says no provider): the words that every rival's provider begins with the same as it does are left out
/// (`Go` of `OpenCode Go` among `OpenCode`), and the provider whole where that would leave nothing, or where a rival has none to share words with.
fn short_provider<'a>(provider: &'a str, rivals: &[Option<&str>]) -> &'a str {
    let words: Vec<(usize, &str)> = provider.split_whitespace().map(|word| (word.as_ptr() as usize - provider.as_ptr() as usize, word)).collect();
    let shared = (0..words.len())
        .take_while(|&at| {
            !rivals.is_empty() && rivals.iter().all(|rival| rival.and_then(|rival| rival.split_whitespace().nth(at)).is_some_and(|word| same_words(word, words[at].1)))
        })
        .count();
    match words.get(shared) {
        Some(&(start, _)) if shared > 0 => &provider[start..],
        _ => provider,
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
