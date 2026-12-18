//! A plugin that draws the messages of a Thread.
//!
//! A plugin of Luau code that declares `[messages]` in its `plugin.toml` and the permission `messages` may draw the whole content of a message, the person's and the agent's: where its
//! words stand, how they are grouped and in which order, and how they are set in type. It gives Cursio a TREE of a few plain nodes (`tree`), made from what it is told of that one message
//! (`subject`), and Cursio draws the tree with its own controls, in its own theme, in the place where the message stood. The plugin never draws a pixel, never sees another message, and
//! is given nothing but what a person sees in that message.
//!
//! What stays Cursio's, whatever a plugin says (the people who read a Thread depend on these, so no tree can reach them):
//!
//! - The message is still the one that the agent or the person wrote: the words that are copied, quoted, searched, exported and sent again are the original, never what a tree shows.
//! - The buttons under an answer, the corner of what the person said, the menu of a message, the box that edits it, a question that waits for an answer, a warning, a failure and
//!   every note that Cursio itself puts into a Thread are rows of their own, which no tree is drawn in, and the tree has no node that is a button, a field, a link or a menu.
//! - A message that is still being written is drawn as Cursio draws it; the tree draws it once it is complete, so that no frame shows a layout of half its words.
//! - A plugin that is slow, fails, is turned off or is taken away leaves the message as Cursio draws it, at once, and a tree that was made for other words is never drawn.
//!
//! Nothing is drawn by a plugin until a person turns it on for messages (the switch `messages` of its card in Settings, which is the one choice of which plugin draws, `choice`), and a
//! person turns it off the same way. With none chosen, a Thread is what it always was.
//!
//! The pieces: `tree` is the contract (the nodes, their words and the limits), `subject` is what a plugin is told of a message, `choice` says which plugin draws, `book` keeps what
//! was asked of it and what it answered, for the window, and `routes` says which window's half is asked and what becomes of an ask when that window is closed.

pub(crate) mod book;
pub(crate) mod choice;
pub(crate) mod routes;
pub(crate) mod subject;
pub(crate) mod tree;

#[cfg(test)]
#[path = "plugin_message/tree_tests.rs"]
mod tree_tests;

#[cfg(test)]
#[path = "plugin_message/choice_tests.rs"]
mod choice_tests;

#[cfg(test)]
#[path = "plugin_message/subject_tests.rs"]
mod subject_tests;

#[cfg(test)]
#[path = "plugin_message/book_tests.rs"]
mod book_tests;

#[cfg(test)]
#[path = "plugin_message/routes_tests.rs"]
mod routes_tests;

#[cfg(test)]
#[path = "plugin_message/guide_tests.rs"]
mod guide_tests;

/// The version of the contract that this Cursio speaks, which `[messages] api` of a manifest names and the subject says (`api`). A plugin that names another version is refused where its
/// manifest is read (`plugin_host::messages`), and is never half understood.
pub const API: u32 = 1;

/// The function of a plugin's code that makes the tree of a message: it is called with the subject (`subject`) and returns the tree (`tree`).
pub const FUNCTION: &str = "render_message";

/// The key of the switch of a plugin's card that chooses it to draw messages: `[plugin.ID] messages = true` in the config file. It is a setting that the window reads itself, as
/// `parallax` of a plugin that gives scenes is, and a plugin that declares `[messages]` gets the switch whether it writes the row or not (`plugin_host::messages`).
pub const SWITCH: &str = "messages";

/// The kind of message a plugin may draw.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Role {
    /// What an agent said.
    Agent,
    /// What the person said.
    User,
}

impl Role {
    /// The words of the manifest and of the subject for it.
    pub const WORDS: [&'static str; 2] = ["agent", "user"];

    pub fn word(self) -> &'static str {
        match self {
            Role::Agent => "agent",
            Role::User => "user",
        }
    }

    pub fn parse(word: &str) -> Option<Role> {
        match word {
            "agent" => Some(Role::Agent),
            "user" => Some(Role::User),
            _ => None,
        }
    }
}

/// The line that the log of the plugin gets when it is held down for messages (`book::Book::fault`): for how long, and the last thing that went wrong.
pub fn held_line(why: &str) -> String {
    format!("[window] messages: not drawn for {} seconds, because it failed three times in a minute (last: {why})", book::DOWN_FOR.as_secs())
}
