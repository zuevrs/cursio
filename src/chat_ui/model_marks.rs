//! Which company made a model, so that the list of an agent that has models of many companies (omp, OpenCode, Pi, Cursor Agent, Goose, a
//! router) can show the logo of each beside its name (`build77_thread_first`, the owner's "возле названий модели делать иконки провайдеров").
//!
//! `provider_of` is the ONE reading of a model: from the name of its group (`Anthropic`), from the `provider/id` that many agents give
//! as the value (`openrouter/anthropic/claude-sonnet-4`), and from the words of its name (`Claude`, `GPT`, `o3`, `Gemini`, `Grok` ...).
//! What the three say must agree: a model that two companies are named for, or that none is, has NO mark. A wrong logo is worse than
//! none, so every doubt is a model with no mark.
//!
//! `marks_for` is what a list does with it: a list whose models are all of ONE company (Claude Code's, Codex's, Gemini CLI's) shows no
//! mark at each row, since the name of the agent says it already; a list that has models of two companies or more shows each model's.
//! The logos are the one-colour set of `assets/logos` (they are drawn in `currentColor`), so the mark takes the ink of the row and follows
//! the theme as a glyph does; a company that has no logo there (Meta, Zhipu) is a known company and has no mark either.

use crate::chat_options::ModelRow;

/// A company whose models an agent may list.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Provider {
    Anthropic,
    OpenAi,
    Google,
    Xai,
    DeepSeek,
    Moonshot,
    Mistral,
    Qwen,
    Meta,
    Zhipu,
}

impl Provider {
    /// Every company that is known, in the order the table reads them.
    #[cfg(test)]
    pub(crate) const ALL: [Provider; 10] = [
        Provider::Anthropic,
        Provider::OpenAi,
        Provider::Google,
        Provider::Xai,
        Provider::DeepSeek,
        Provider::Moonshot,
        Provider::Mistral,
        Provider::Qwen,
        Provider::Meta,
        Provider::Zhipu,
    ];

    /// What the company is called, for the words of the tests that say which company a model was read as.
    #[cfg(test)]
    pub(crate) fn name(self) -> &'static str {
        match self {
            Provider::Anthropic => "Anthropic",
            Provider::OpenAi => "OpenAI",
            Provider::Google => "Google",
            Provider::Xai => "xAI",
            Provider::DeepSeek => "DeepSeek",
            Provider::Moonshot => "Moonshot",
            Provider::Mistral => "Mistral",
            Provider::Qwen => "Qwen",
            Provider::Meta => "Meta",
            Provider::Zhipu => "Zhipu",
        }
    }

    /// The logo that says it: a file of `assets/logos` (the logo of the agent of the same company where there is one), or none where the set
    /// has no mark of the company.
    pub(crate) fn logo(self) -> Option<&'static str> {
        match self {
            Provider::Anthropic => Some("cursio/logo-claude.svg"),
            Provider::OpenAi => Some("cursio/logo-codex.svg"),
            Provider::Google => Some("cursio/logo-gemini.svg"),
            Provider::Xai => Some("cursio/logo-grok.svg"),
            Provider::DeepSeek => Some("cursio/logo-deepseek.svg"),
            Provider::Moonshot => Some("cursio/logo-kimi.svg"),
            Provider::Mistral => Some("cursio/logo-mistral.svg"),
            Provider::Qwen => Some("cursio/logo-qwen.svg"),
            Provider::Meta | Provider::Zhipu => None,
        }
    }

    /// The word that names the mark of this company in the name of a control: `chat-model-mark-anthropic`.
    pub(crate) fn key(self) -> &'static str {
        match self {
            Provider::Anthropic => "anthropic",
            Provider::OpenAi => "openai",
            Provider::Google => "google",
            Provider::Xai => "xai",
            Provider::DeepSeek => "deepseek",
            Provider::Moonshot => "moonshot",
            Provider::Mistral => "mistral",
            Provider::Qwen => "qwen",
            Provider::Meta => "meta",
            Provider::Zhipu => "zhipu",
        }
    }
}

/// How the words of a model's name say who made it: a word that is the whole token, and a stem that a token is or that a token is the
/// version of (`gpt` is also `gpt5` and `gpt4o`, `qwen` is also `qwen3`: `is_stem_of`).
struct Words {
    provider: Provider,
    whole: &'static [&'static str],
    stems: &'static [&'static str],
}

/// The table. Each row has a test in `tests/model_marks.rs` that reads one model of it, and the rules that keep a mark from being wrong are
/// there too: a word that is the name of a company (`google`) counts like a model's own family (`gemini`), and a router (`openrouter`,
/// `together`, `groq`, `bedrock`) is no company of the models it carries, so it is in no row.
const TABLE: &[Words] = &[
    Words { provider: Provider::Anthropic, whole: &["anthropic", "sonnet", "opus", "haiku"], stems: &["claude"] },
    Words { provider: Provider::OpenAi, whole: &["openai", "chatgpt", "codex", "o1", "o3", "o4"], stems: &["gpt"] },
    Words { provider: Provider::Google, whole: &["google", "deepmind"], stems: &["gemini", "gemma"] },
    Words { provider: Provider::Xai, whole: &["xai"], stems: &["grok"] },
    Words { provider: Provider::DeepSeek, whole: &["deepseek"], stems: &["deepseek"] },
    Words { provider: Provider::Moonshot, whole: &["moonshot", "moonshotai"], stems: &["kimi"] },
    Words {
        provider: Provider::Mistral,
        whole: &["mistral", "mistralai"],
        stems: &["mistral", "mixtral", "codestral", "devstral", "magistral", "ministral", "pixtral"],
    },
    Words { provider: Provider::Qwen, whole: &["qwen", "alibaba", "qwq"], stems: &["qwen"] },
    Words { provider: Provider::Meta, whole: &["meta", "metallama"], stems: &["llama"] },
    Words { provider: Provider::Zhipu, whole: &["zhipu", "zhipuai", "zai"], stems: &["glm"] },
];

/// How much of a text is read: a hostile name of thousands of letters costs no more than a long real one.
const READ: usize = 200;

/// The lower-case words of `text`: runs of letters and digits, at most `READ` characters of it.
fn tokens(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut word = String::new();
    for ch in text.chars().take(READ) {
        if ch.is_alphanumeric() {
            word.extend(ch.to_lowercase());
        } else if !word.is_empty() {
            out.push(std::mem::take(&mut word));
        }
    }
    if !word.is_empty() {
        out.push(word);
    }
    out
}

/// Whether `word` is `stem` or `stem` with a version after it (`gpt5`, `gpt4o`, `qwen3`, `llama4`): a word that goes on with a letter is another
/// word (`grokking`, `gptq`, `llamas`) and no company is told by it.
fn is_stem_of(word: &str, stem: &str) -> bool {
    word == stem || word.strip_prefix(stem).is_some_and(|rest| rest.starts_with(|ch: char| ch.is_ascii_digit()))
}

/// The company that a single word says, where it says one.
fn of_word(word: &str) -> Option<Provider> {
    TABLE
        .iter()
        .find(|row| row.whole.contains(&word) || row.stems.iter().any(|stem| is_stem_of(word, stem)))
        .map(|row| row.provider)
}

/// What may follow `o1`, `o3` and `o4` in one word for it still to be the model of that name: `o3mini`, `o1preview`. A longer tail is some
/// other word (`o3d`), which no company is told by.
const O_TAILS: [&str; 4] = ["", "mini", "pro", "preview"];

/// Whether a token is one of the `o` models of OpenAI, written as one word.
fn of_o_model(word: &str) -> Option<Provider> {
    let tail = word.strip_prefix("o1").or_else(|| word.strip_prefix("o3")).or_else(|| word.strip_prefix("o4"))?;
    O_TAILS.contains(&tail).then_some(Provider::OpenAi)
}

/// Adds `provider` to `found` unless it is there.
fn push_new(found: &mut Vec<Provider>, provider: Provider) {
    if !found.contains(&provider) {
        found.push(provider);
    }
}

/// The companies that `text` says by its words, each once.
fn said_by(text: &str) -> Vec<Provider> {
    let mut found: Vec<Provider> = Vec::new();
    for word in tokens(text) {
        if let Some(provider) = of_word(&word).or_else(|| of_o_model(&word)) {
            push_new(&mut found, provider);
        }
    }
    found
}

/// The companies that the segments of a `provider/id` value say, where the value has a slash: `x-ai/grok-4` is xAI by its first segment
/// (the hyphen is not a word break there: the segment is read whole, with only its letters and digits kept), and `openrouter/anthropic/claude-x`
/// is Anthropic by its middle one (the router says nothing). The last segment is the id and is read by its words, as a name is.
fn said_by_value(value: &str) -> Vec<Provider> {
    let mut found: Vec<Provider> = Vec::new();
    let segments: Vec<&str> = value.split('/').take(8).collect();
    for (at, segment) in segments.iter().enumerate() {
        let squeezed: String = segment.chars().take(READ).filter(|ch| ch.is_alphanumeric()).flat_map(char::to_lowercase).collect();
        let is_the_id = at + 1 == segments.len();
        if !is_the_id && let Some(row) = TABLE.iter().find(|row| row.whole.contains(&squeezed.as_str())) {
            push_new(&mut found, row.provider);
            continue;
        }
        for provider in said_by(segment) {
            push_new(&mut found, provider);
        }
    }
    found
}

/// The company that made a model, from its group, its value and its title, or none. Every source that says a company must say the SAME
/// one: a group that says OpenAI over a model whose name says Claude is a router that rewrote a name, and the model has no mark.
pub(crate) fn provider_of(group: &str, value: &str, title: &str) -> Option<Provider> {
    let mut found: Vec<Provider> = Vec::new();
    for source in [said_by(group), said_by_value(value), said_by(title)] {
        for provider in source {
            push_new(&mut found, provider);
        }
    }
    match found.as_slice() {
        [only] => Some(*only),
        _ => None,
    }
}

/// The company of the row of a list of models.
pub(crate) fn provider_of_row(row: &ModelRow) -> Option<Provider> {
    provider_of(&row.group, &row.value, &row.title)
}

/// What a list of models shows at the start of each row: where the models in it are of two companies or more, the company of each (none for a
/// model whose company is not known: its place is kept, so that the names stand in one column); where they are of one company or none, nothing
/// at all and the names stand where they always stood. The same length as `rows`.
pub(crate) fn marks_for(rows: &[ModelRow]) -> Vec<Option<Provider>> {
    only_where_mixed(rows.iter().map(provider_of_row).collect())
}

/// The same for models that are not `ModelRow`s, each said as its group, its value and its title: omp's own window of models is one (its rows are
/// what omp's catalog says). The rule of which lists show a mark is the one below, so no window has a reading of its own.
pub(crate) fn marks_among(models: &[(&str, &str, &str)]) -> Vec<Option<Provider>> {
    only_where_mixed(models.iter().map(|(group, value, title)| provider_of(group, value, title)).collect())
}

/// What the companies of a list's models are as marks: themselves where there are two or more, and none at all where there are fewer.
fn only_where_mixed(of: Vec<Option<Provider>>) -> Vec<Option<Provider>> {
    let mut seen: Vec<Provider> = Vec::new();
    for provider in of.iter().flatten() {
        if !seen.contains(provider) {
            seen.push(*provider);
        }
    }
    if seen.len() < 2 {
        return vec![None; of.len()];
    }
    of
}

/// Whether the list has any mark to draw, so that the rows without one keep the place of it.
pub(crate) fn any_mark(marks: &[Option<Provider>]) -> bool {
    marks.iter().flatten().any(|provider| provider.logo().is_some())
}

/// What the row of a model starts with.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Lead {
    /// The mark of its company: the company and the file of `assets/logos` that draws it.
    Mark(Provider, &'static str),
    /// The empty place of a mark: the list has marks and this model has none (its company is not known, or the set has no logo of it), so the names
    /// of all the rows stand in one column.
    Place,
    /// Nothing: the list shows no marks, and the name stands where it always stood.
    #[default]
    Nothing,
}

/// What a row starts with, from the company of its model and whether its list has any mark (`any_mark`).
pub(crate) fn lead_of(provider: Option<Provider>, list_has_marks: bool) -> Lead {
    match provider.and_then(|provider| provider.logo().map(|logo| (provider, logo))) {
        Some((provider, logo)) => Lead::Mark(provider, logo),
        None if list_has_marks => Lead::Place,
        None => Lead::Nothing,
    }
}
