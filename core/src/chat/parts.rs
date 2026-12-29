//! What the context of an agent is made of, when something says: the breakdown behind the ring.
//!
//! The ring of the context is a total (`Usage`: how much is used, how big the window is). A few agents also say what the total is made of, but only when they are asked, and each in its own
//! words: Claude Code lists the categories of its context in the answer to `/context`, omp does in its own lines. A `Snapshot` is what such an answer says, kept in one shape for the tray and the report:
//! the categories with their tokens, the items under them where the answer lists some, and the window and the free space it says. It is OPTIONAL everywhere: an agent that says nothing of the kind, a
//! server that is older than the window, and a Thread that was saved before there were snapshots all have none, and the ring, the tray and the report say the totals and say that the rest is not said.
//!
//! What a snapshot holds is kept apart from three things that are not it, and never added to it: what the session cost (`Usage::cost`), what the prompt cache read or wrote (`Event::Cache`), and the total
//! that the ring says now. Each count says who made it (`Measure`): the provider counted it, the agent says it is its own estimate, or Cursio counted what the Thread shows. A count that was not said is
//! `None`, which is not a count of nothing: the report says that it does not know, and draws nothing for it.
//!
//! A snapshot belongs to one Thread, one agent and one model (`Basis`) and to the moment it was made (`at`): another session, another agent or another model makes it no snapshot of this one
//! (`Readout`), a newer one replaces it and an older one that comes late is dropped, and the first message of a new turn, or a compaction, makes what it says old (`Fresh`). Nothing here is made up:
//! a category that an answer did not name is not a category, and the part of the total that no category covers is `Other` and is said so.
//!
//! The words of the answers are read in `acp::context_parts`; what is counted from the rows of a Thread is `local`; how a snapshot is shaped for the eye (the share of each category, the
//! residual, the width of a segment) is `figures`.

use serde::{Deserialize, Serialize};

pub mod figures;
pub mod local;

/// Who counted what a figure says.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Measure {
    /// The provider counted it: its own tokenizer, the count of its last request.
    Reported,
    /// Cursio counted it from what the Thread shows, at about four characters to a token.
    Local,
    /// The agent says it is its own estimate (Claude Code's `/context` says `Estimated usage by category`), or did not say which it is. Last, because serde takes the last variant for a word it does not know.
    #[default]
    #[serde(other)]
    Estimated,
}

/// What the figures of a snapshot are of.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Scope {
    /// What the Thread shows. Where an agent does not say what its window holds, this is all that can be told, and it is no part of the window's count.
    Thread,
    /// The window of the agent: what its next request holds. Last, because serde takes the last variant for a word it does not know.
    #[default]
    #[serde(other)]
    Window,
}

/// Where a snapshot came from. The names are the wire's and never change.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Source {
    /// The answer of Claude Code to `/context`.
    ClaudeContext,
    /// The answer of omp to `/context`.
    OmpContext,
    /// A breakdown that an agent or its adapter gives as data, with no words to read.
    Agent,
    /// Counted here from the rows of the Thread.
    Local,
    /// A source that a newer program names and this one does not know.
    #[default]
    #[serde(other)]
    Unknown,
}

/// What an item of a category is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    /// A message of the person.
    User,
    /// A message of the agent.
    Agent,
    /// What the agent thought before it said.
    Thought,
    /// A call of a tool and what it gave back.
    Tool,
    /// A file that is in the context.
    File,
    /// A standing rule or an instruction file.
    Rule,
    /// A skill.
    Skill,
    /// A server of tools.
    Server,
    /// A helper that the agent can hand work to.
    Helper,
    /// What a compaction left of the conversation.
    Summary,
    #[default]
    #[serde(other)]
    Other,
}

/// One thing under a category: a tool, a file, a message.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Item {
    /// Stable inside its snapshot: the category's id, a slash and the item's place among those of the category (`tools/3`).
    pub id: String,
    /// What the source calls it: a tool's name, a file's name, the title of a turn.
    pub name: String,
    #[serde(default)]
    pub kind: Kind,
    /// Its tokens; none where the source did not say.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tokens: Option<u64>,
    #[serde(default)]
    pub measure: Measure,
    /// Where it is from, as the source said it (a path, a server's name), cut short.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
    /// The turn of the Thread that it belongs to, counted from one, where the source says.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub turn: Option<u32>,
}

/// One slice of the context.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Category {
    /// Stable: one of the names of `Known` for the eight that every agent's slices fall under, `other`, or `x-` and the source's own name for a slice that only this agent has.
    pub id: String,
    /// What the source calls it, as it said it; the window says its own words for a known id.
    pub name: String,
    /// Its tokens; none where the source named it and gave no count, which is not zero.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tokens: Option<u64>,
    #[serde(default)]
    pub measure: Measure,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub items: Vec<Item>,
}

/// The Thread, the agent and the model that a snapshot is of. A part that is none is one that was not known when the snapshot was made, and fits any.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Basis {
    /// The agent, as its `Hello` names it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub who: Option<String>,
    /// The session of the agent that the Thread is of.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session: Option<String>,
    /// The model that answered, as the agent said it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
}

impl Basis {
    /// Whether what was made for `self` can be shown for `now`: no part that both know differs.
    pub fn fits(&self, now: &Basis) -> bool {
        let agrees = |said: &Option<String>, known: &Option<String>| match (said, known) {
            (Some(said), Some(known)) => said == known,
            _ => true,
        };
        agrees(&self.who, &now.who) && agrees(&self.session, &now.session) && agrees(&self.model, &now.model)
    }
}

/// What an agent or Cursio says of the context at one moment: the optional breakdown.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Snapshot {
    /// When it was made, in milliseconds since 1970: what puts two snapshots of one Thread in order, so that one that comes late is known for it.
    #[serde(default)]
    pub at: u64,
    #[serde(default)]
    pub basis: Basis,
    #[serde(default)]
    pub source: Source,
    #[serde(default)]
    pub scope: Scope,
    /// How big the window is, as the source says; none where it did not.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub window: Option<u64>,
    /// How much the source says is used, in all, as it said it: the sum of the categories is its own, and the greater of the two is what is drawn (`figures`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub total: Option<u64>,
    /// The room that the source says is free, as it said it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub free: Option<u64>,
    /// What the source keeps free of the window for its own compaction, where it says (Claude Code's `Autocompact buffer`): room that is not used and is not left to the conversation.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub buffer: Option<u64>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub categories: Vec<Category>,
    /// The source says that it listed part of what is there (a list that was cut): the totals of the categories are whole, the items under them are not.
    #[serde(default, skip_serializing_if = "is_false")]
    pub partial: bool,
}

fn is_false(value: &bool) -> bool {
    !*value
}

/// The ids of the categories that every agent's slices fall under. A source that names its slices otherwise is mapped to these (`Known::of_name`), or keeps its own under `x-`.
pub struct Known;

impl Known {
    pub const SYSTEM_PROMPT: &'static str = "system_prompt";
    pub const TOOLS: &'static str = "tools";
    pub const RULES: &'static str = "rules";
    pub const SKILLS: &'static str = "skills";
    pub const MCP: &'static str = "mcp";
    pub const SUBAGENTS: &'static str = "subagents";
    pub const SUMMARIZED: &'static str = "summarized_conversation";
    pub const CONVERSATION: &'static str = "conversation";
    /// What no category covers.
    pub const OTHER: &'static str = "other";

    /// The nine ids in the order a legend lists them.
    pub const ORDER: [&'static str; 9] = [Self::SYSTEM_PROMPT, Self::TOOLS, Self::RULES, Self::SKILLS, Self::MCP, Self::SUBAGENTS, Self::SUMMARIZED, Self::CONVERSATION, Self::OTHER];

    /// Whether `id` is one of the nine.
    #[cfg(any(test, test_support))]
    pub fn has(id: &str) -> bool {
        Self::ORDER.contains(&id)
    }
}

/// The id of a category that only one agent has: `x-` and the words of its name, lower case, with a dash between the words (`Memory files` is `x-memory-files`).
pub fn own_id(name: &str) -> String {
    let mut slug = String::new();
    for ch in name.chars() {
        if ch.is_alphanumeric() {
            slug.extend(ch.to_lowercase());
        } else if !slug.is_empty() && !slug.ends_with('-') {
            slug.push('-');
        }
    }
    let slug = slug.trim_end_matches('-');
    format!("x-{}", if slug.is_empty() { "unnamed" } else { slug })
}

/// How many items a snapshot lists, in all, at most: a window drops an event of more than `osc::REPORT_LIMIT` bytes whole, and a list of a hundred and twenty is a long one already.
pub const MOST_ITEMS: usize = 120;
/// The longest name or place of an item or a category, in characters a person sees.
const MOST_WORDS: usize = 120;

/// The moment now, in milliseconds since 1970 (`Snapshot::at`).
pub fn wall_ms() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |since| u64::try_from(since.as_millis()).unwrap_or(u64::MAX))
}

impl Snapshot {
    /// The snapshot cut to what an event carries: every name and place short, at most `MOST_ITEMS` items in all (the biggest of each category stay, and the order they were said in is kept), and
    /// `partial` set where any were left out, so that what is listed is never taken for the whole.
    pub fn bounded(mut self) -> Snapshot {
        let cut = |words: &str| crate::graphemes::head(words.trim(), MOST_WORDS).to_string();
        for category in &mut self.categories {
            category.name = cut(&category.name);
            for item in &mut category.items {
                item.name = cut(&item.name);
                item.detail = item.detail.as_deref().map(cut).filter(|detail| !detail.is_empty());
            }
        }
        let mut over = self.item_count().saturating_sub(MOST_ITEMS);
        if over > 0 {
            self.partial = true;
            // The smallest items go first, one at a time from the longest list, so that no category is emptied while another has dozens.
            while over > 0 {
                let Some(longest) = self.categories.iter_mut().filter(|category| !category.items.is_empty()).max_by_key(|category| category.items.len()) else { break };
                let smallest = longest.items.iter().enumerate().min_by_key(|(_, item)| item.tokens.unwrap_or(0)).map(|(at, _)| at).unwrap_or(0);
                longest.items.remove(smallest);
                over -= 1;
            }
        }
        self
    }

    /// The category with this id.
    #[cfg(any(test, test_support))]
    pub fn category(&self, id: &str) -> Option<&Category> {
        self.categories.iter().find(|category| category.id == id)
    }

    /// How many items the categories list, in all.
    pub fn item_count(&self) -> usize {
        self.categories.iter().map(|category| category.items.len()).sum()
    }
}

/// How old what a snapshot says is, against the Thread that holds it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fresh {
    /// Nothing has been said to the agent since: the Thread is what the snapshot describes.
    Current,
    /// A message of the person began a turn after the snapshot was made: the context has grown since.
    Older,
}

/// A snapshot as a Thread holds it: with what has become of it since it was made.
#[derive(Clone, Debug, PartialEq)]
pub struct Held {
    /// Shared, so that a window that draws the tray at every frame copies a pointer and no list.
    pub snapshot: std::sync::Arc<Snapshot>,
    pub fresh: Fresh,
}

impl super::ChatLog {
    /// What the context is made of, as it was said for this Thread, this agent and this model, with whether a turn has begun since: none where nothing was said, and where it went with the session,
    /// the agent or the model.
    pub fn context_parts(&self) -> Option<&Held> {
        self.readout.parts()
    }
}

#[cfg(test)]
mod tests;
