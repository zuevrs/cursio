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
    /// The agent advertises the word and runs it as words (a real run: Devin's `/logout` signed it out in a Thread), so the person types it in the Thread: Settings has nothing to open.
    Thread(&'static str),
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

/// A thing of an agent that only its own screen sets, so that the page of the agent can say once where it is (`OwnScreen::settings`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScreenSetting {
    Themes,
    KeyBindings,
    StatusLine,
    Privacy,
    /// The MCP servers, where the word that manages them is the screen's and a Thread does not run it.
    Servers,
}

impl ScreenSetting {
    /// Every one, in the order that a line names them.
    pub const ALL: [ScreenSetting; 5] = [ScreenSetting::Themes, ScreenSetting::KeyBindings, ScreenSetting::StatusLine, ScreenSetting::Privacy, ScreenSetting::Servers];

    /// The commands of an agent's screen that set it, as a card spells them in `screen_only` (bare, lower case). Whole names only: a command that merely begins like one is no setting of it.
    const fn commands(self) -> &'static [&'static str] {
        match self {
            ScreenSetting::Themes => &["theme", "themes"],
            ScreenSetting::KeyBindings => &["keybindings", "keymap"],
            ScreenSetting::StatusLine => &["statusline", "statusbar"],
            ScreenSetting::Privacy => &["privacy", "privacy-settings"],
            // Not a command of its own: it is the `servers` way of the card.
            ScreenSetting::Servers => &[],
        }
    }
}

impl OwnScreen {
    /// What only the agent's screen sets, as far as its card knows: a thing whose command the card lists among the words only the screen has (`screen_only`), and the servers where the word that
    /// manages them is the screen's (`Way::Screen`; where a Thread runs it, or none is known, they are not). In the order of `ScreenSetting::ALL`, each once, and none where the card names none.
    pub fn settings(&self, screen_only: &[&str]) -> Vec<ScreenSetting> {
        ScreenSetting::ALL
            .into_iter()
            .filter(|setting| match setting {
                ScreenSetting::Servers => matches!(self.servers, Way::Screen(_)),
                named => named.commands().iter().any(|word| screen_only.contains(word)),
            })
            .collect()
    }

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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vendors::VendorId;

    fn screen(servers: Way) -> OwnScreen {
        OwnScreen { servers, ..NOTHING_KNOWN }
    }

    #[test]
    fn a_thing_is_named_by_the_commands_that_a_card_lists_for_the_screen_alone_and_a_line_has_them_in_one_order() {
        let own = screen(Way::Unknown);
        assert_eq!(
            own.settings(&["privacy", "statusline", "keybindings", "themes"]),
            [ScreenSetting::Themes, ScreenSetting::KeyBindings, ScreenSetting::StatusLine, ScreenSetting::Privacy]
        );
        // Two names of one thing say it once.
        assert_eq!(own.settings(&["keymap", "keybindings"]), [ScreenSetting::KeyBindings]);
        assert!(own.settings(&[]).is_empty());
    }

    #[test]
    fn a_command_that_only_begins_like_a_name_sets_nothing() {
        assert!(screen(Way::Unknown).settings(&["privacy-policy", "themes-editor", "key", "status"]).is_empty());
    }

    #[test]
    fn the_servers_are_the_screens_only_where_the_word_that_manages_them_is_not_run_in_a_thread() {
        assert_eq!(screen(Way::Screen("/mcp")).settings(&[]), [ScreenSetting::Servers]);
        assert!(screen(Way::Thread("/mcp")).settings(&[]).is_empty());
        assert!(screen(Way::Unknown).settings(&[]).is_empty());
        // They come last, after the things that a command names.
        assert_eq!(screen(Way::Screen("/mcp")).settings(&["themes"]), [ScreenSetting::Themes, ScreenSetting::Servers]);
    }

    #[test]
    fn every_thing_that_a_line_can_name_is_one_that_some_card_has() {
        for setting in ScreenSetting::ALL {
            let some_card_has_it = VendorId::ALL.into_iter().any(|id| id.spec().own_screen.settings(id.spec().screen_only).contains(&setting));
            assert!(some_card_has_it, "{setting:?}: no card spells a command for it, so its names are dead words");
        }
    }
}
