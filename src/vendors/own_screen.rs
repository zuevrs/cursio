//! What an agent's own screen takes for the things that Settings reaches too (a slice of the card, at the end of the list): signing out, managing the servers, plugins, rules and
//! hooks that Customize lists, and reading what the agent was allowed.
//!
//! The window never does these for an agent on its own idea of how. Where the agent has a documented way that a program can ask for (ACP `logout`, a line of its own program), Settings
//! uses it; where only the agent's screen has the word, Settings has ONE link that opens that screen and says which word to type, and where nothing is known the window offers no link at
//! all: a link to a word that the screen may not have is a dead end of its own. So every word here is one that the agent's own list of commands has, and a cell that no such list
//! says is `Way::Unknown`.

/// How one thing is reached on an agent's own screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    /// Nothing that was read says what the screen takes for it: no link is offered.
    Unknown,
    /// The agent advertises the command, so a Thread of it sends the word as words and runs it there: Settings has nothing to open, the person asks in the Thread.
    Thread(&'static str),
    /// Only the agent's screen has it: the word to type there, as the screen spells it, with its slash.
    Screen(&'static str),
}

impl Way {
    /// The word to type on the screen, where only the screen has it.
    pub const fn on_screen(self) -> Option<&'static str> {
        match self {
            Way::Screen(word) => Some(word),
            Way::Unknown | Way::Thread(_) => None,
        }
    }
}

/// How the person is signed out of the agent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SignOut {
    /// Nothing that was read says how: no button is offered.
    Unknown,
    /// ACP `logout`, which the agent advertises in its answer to `initialize` (`agentCapabilities.auth.logout`) and which only that answer can say; where it does not, `line` is typed
    /// at a terminal in its place.
    Acp { line: &'static str },
    /// A line of the agent's own program, typed at a terminal for the person to run (`opencode auth logout`).
    Line(&'static str),
    /// The word of the agent's screen, typed there (`/logout`).
    Screen(&'static str),
}

/// The ways of one agent: how its own screen takes each of the things that Settings reaches too.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OwnScreen {
    pub sign_out: SignOut,
    /// Managing the MCP servers: turning one on or off, its status, signing in to it.
    pub servers: Way,
    /// Installing, enabling and removing plugins and extensions.
    pub plugins: Way,
    /// Opening and editing the rules the agent reads (a memory file, a rules folder).
    pub rules: Way,
    /// Viewing and managing the hooks.
    pub hooks: Way,
    /// Reviewing, and taking back, what the agent was allowed.
    pub allowed: Way,
    /// Listing, and ending, the background tasks that the agent keeps going apart from its turns: the Thread's tray has its own Stop only for a task whose frame said it takes one, and for the
    /// rest this is the word that the person types on the agent's screen.
    pub tasks: Way,
}

/// A card that none of the lists of commands was read for: every way is unknown, so nothing is offered.
pub const NOTHING_KNOWN: OwnScreen = OwnScreen {
    sign_out: SignOut::Unknown,
    servers: Way::Unknown,
    plugins: Way::Unknown,
    rules: Way::Unknown,
    hooks: Way::Unknown,
    allowed: Way::Unknown,
    tasks: Way::Unknown,
};

impl OwnScreen {
    /// How the screen manages the things of a kind that Customize lists: the servers, the plugins, the rules and the hooks have a word; the other kinds are files that Cursio gives and takes
    /// back itself (`Unknown`: no link).
    pub const fn manages(&self, kind: super::customize::Kind) -> Way {
        use super::customize::Kind;
        match kind {
            Kind::Servers => self.servers,
            Kind::Plugins => self.plugins,
            Kind::Rules => self.rules,
            Kind::Hooks => self.hooks,
            Kind::Skills | Kind::Commands | Kind::Subagents => Way::Unknown,
        }
    }

    /// Every word the agent's screen is asked for here, once each, with its slash: what a test holds against the doors of the Thread.
    pub fn words(&self) -> Vec<&'static str> {
        let mut words: Vec<&'static str> = Vec::new();
        if let SignOut::Screen(word) = self.sign_out {
            words.push(word);
        }
        for way in [self.servers, self.plugins, self.rules, self.hooks, self.allowed, self.tasks] {
            if let Some(word) = way.on_screen()
                && !words.contains(&word)
            {
                words.push(word);
            }
        }
        words
    }
}
