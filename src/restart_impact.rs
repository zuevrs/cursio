//! What a restart of the window would end, named one by one, and whether the person was told of each (the card of the update, `workspace::update_window`).
//!
//! A restart that keeps the panes (the new build speaks the language of the session server) ends nothing but what the app holds itself: the program of the quick terminal's shell. A restart that
//! ends the panes, or one of a window that holds its panes itself (no server outlives it), ends every Thread and every program that runs. Each of those is an `Item` with the identity of its
//! pane, so that what the person was shown is compared item by item and never by how many there were: one Thread that ended and another that began leave the count as it was and the risk new.
//! A pane keeps its number when the program in front of its shell ends and another takes its place, so what runs there is told by the moment it came in front as well (`Item::began`): a command, an
//! editor, a login or an agent that was shown is not the one that runs in the same pane after it, and one that ended and another that took its pane leave the count as it was and the risk new too.
//! One that the next command line began under the same name, before any look found the shell in front, is told by how many lines the shell had said were over (`Item::lines_over`). Where the shell says
//! nothing of its lines, and the command is the same too, the server's own record of which program is in front says it: it tells the programs of a pane by the group each leads and the moment it began, and
//! never by a name or by what it was started with (`Item::front_swaps`).
//! An impact that cannot be read (the link to the server is down, and the server may hold more than this window knows of) is `Impact::Unknown`, which is its own warning, and only of that: it names
//! nothing. A person who was told that more may end has been told that it may, not what, so the first list that can be read and has something on it is asked about once, and is held as any list is.

use std::collections::BTreeSet;
use std::time::Instant;

/// What kind of thing ends.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    /// A Thread: an agent's session with its history in a pane.
    Thread,
    /// A program that runs in a Terminal: a command, an editor, a build, and the shell of the quick terminal.
    Terminal,
    /// A Terminal that holds a login on another computer (`ssh`): ending it hangs the login up, and whatever runs over there under it.
    Remote,
}

/// The identity of the shell of the quick terminal in an `Item`: it is the app's own, so no pane number names it.
pub const QUICK_TERMINAL: &str = "quick-terminal";

/// One thing that would end: its kind and the identity that tells it from every other (a pane, with the Computer it is on, and for a program the moment it came in front of its shell).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Item {
    pub kind: Kind,
    pub key: String,
    /// When the program in front of its shell came there (`Terminal::program_started`); for a Thread that program is its agent. The pane keeps its number when that program ends and another takes its
    /// place, so the pane alone would take the new program or the new Thread for the one that was shown; the moment tells them apart, and stays the same for as long as the program runs. None where the pane
    /// has no program in front (an agent that works there is told by its pane alone).
    pub began: Option<Instant>,
    /// How many command lines of its shell had been said to be over when the item was read (`Terminal::commands_ended`). A program that the next line began, with the same name, in the same pane and with no
    /// look of the server between that found the shell in front, has the moment of the first (`began`); the shell's own word that the line before was over is what tells the two runs apart, and it stands
    /// still for as long as one program runs, so nothing that the program prints or says of itself, and no line that is typed to a shell that the program runs inside itself, makes the same run another.
    pub lines_over: u32,
    /// How many times the server said that another program took the front of the pane since the window first heard which one is there (`Terminal::front_swaps`). A program that was begun again at once, with the same
    /// name and the same command and under a shell that marks none of its lines, leaves `began` and `lines_over` as they were; the server sees it in a group of its own and gives it another number, and this is
    /// that count. It stands still for as long as one program runs, and never moves where the server does not say which program is in front, so such a pane is told as it always was.
    pub front_swaps: u32,
}

impl Item {
    pub fn new(kind: Kind, key: impl Into<String>) -> Item {
        Item { kind, key: key.into(), began: None, lines_over: 0, front_swaps: 0 }
    }

    /// The same item for the program that came in front of its shell at `at`.
    pub fn begun(mut self, at: Option<Instant>) -> Item {
        self.began = at;
        self
    }

    /// The same item read after the shell of its pane had said that `over` command lines were over.
    pub fn with_lines_over(mut self, over: u32) -> Item {
        self.lines_over = over;
        self
    }

    /// The same item read after the server had said `swaps` times that another program took the front of its pane.
    pub fn with_front_swaps(mut self, swaps: u32) -> Item {
        self.front_swaps = swaps;
        self
    }
}

/// Everything that a restart would end now, or that nothing can say.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Impact {
    /// The things that end: none where the restart ends nothing.
    Known(BTreeSet<Item>),
    /// The window cannot say what ends: the server that holds the panes cannot be reached, and it may hold more than this window knows of.
    Unknown,
}

impl Impact {
    /// A restart that ends nothing.
    #[cfg(test)]
    pub fn nothing() -> Impact {
        Impact::Known(BTreeSet::new())
    }

    /// A restart that ends these things.
    pub fn known(items: impl IntoIterator<Item = Item>) -> Impact {
        Impact::Known(items.into_iter().collect())
    }

    /// Whether nothing ends: an impact that is unknown is not nothing.
    pub fn is_nothing(&self) -> bool {
        matches!(self, Impact::Known(items) if items.is_empty())
    }

    /// Whether what the person was shown (`self`) holds everything that `now` ends. A shown impact that was unknown warned that more may end and named none of it: it holds an impact that is still unknown
    /// and one that ends nothing, but not a list that can be read now, which is asked about once and held after that. A known one holds an impact that is known and has no item that it does not name, and
    /// never one that is unknown now. The same number of items is not enough: one that ended and another that began are not the one that was shown.
    pub fn covers(&self, now: &Impact) -> bool {
        match (self, now) {
            (Impact::Unknown, Impact::Unknown) => true,
            (Impact::Unknown, Impact::Known(now)) => now.is_empty(),
            (Impact::Known(_), Impact::Unknown) => false,
            (Impact::Known(shown), Impact::Known(now)) => now.is_subset(shown),
        }
    }

    /// How many items of this kind end (none for an unknown impact: it counts nothing).
    pub fn count(&self, kind: Kind) -> usize {
        match self {
            Impact::Known(items) => items.iter().filter(|item| item.kind == kind).count(),
            Impact::Unknown => 0,
        }
    }

    /// Whether the shell of the quick terminal is all that ends: the one case that the card has always said in its own words.
    pub fn only_quick_terminal(&self) -> bool {
        matches!(self, Impact::Known(items) if items.len() == 1 && items.iter().all(|item| item.kind == Kind::Terminal && item.key == QUICK_TERMINAL))
    }

    /// What the card says that a restart ends, as one sentence: the Threads, the Terminals and the logins on other computers by number, or that more may end than the window can see. None where nothing ends.
    pub fn words(&self) -> Option<String> {
        if *self == Impact::Unknown {
            return Some(tr!(UNKNOWN_WORDS).to_string());
        }
        if self.is_nothing() {
            return None;
        }
        let mut parts = Vec::new();
        let threads = self.count(Kind::Thread);
        if threads > 0 {
            parts.push(tr_n!(threads, "{n} Thread", "{n} Threads"));
        }
        let terminals = self.count(Kind::Terminal);
        if terminals > 0 {
            parts.push(tr_n!(terminals, "{n} Terminal", "{n} Terminals"));
        }
        let remote = self.count(Kind::Remote);
        if remote > 0 {
            parts.push(tr_n!(remote, "{n} login on another computer", "{n} logins on another computer"));
        }
        Some(tr_f!("The restart ends {what}.", what = parts.join(", ")))
    }
}

/// What the card says when what the restart ends cannot be read.
pub const UNKNOWN_WORDS: &str = tr_const!("The restart may end sessions that this window cannot see.");

/// How what a restart ends now stands to what the person was shown.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Told {
    /// Nothing ends: there is nothing to have been told.
    Nothing,
    /// Something ends and the person was shown all of it.
    All,
    /// Something ends that the person was not shown: it is new, it cannot be read, or it can be read now and was only said to be unreadable before. The person is asked again.
    More,
}

/// How `now` stands to `shown`, what the person was last shown (none where nothing was shown yet).
pub fn told(shown: Option<&Impact>, now: &Impact) -> Told {
    if now.is_nothing() {
        Told::Nothing
    } else if shown.is_some_and(|shown| shown.covers(now)) {
        Told::All
    } else {
        Told::More
    }
}

/// Whether a program is a login on another computer, by the name that the terminal gives the program in front (`Terminal::process`): the first word, without its folder.
pub fn is_remote_login(process: &str) -> bool {
    let first = process.split_whitespace().next().unwrap_or("").trim_start_matches('-');
    let name = first.rsplit(['/', '\\']).next().unwrap_or("").to_ascii_lowercase();
    let name = name.strip_suffix(".exe").unwrap_or(&name);
    matches!(name, "ssh" | "mosh" | "mosh-client" | "telnet")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn known(items: &[(Kind, &str)]) -> Impact {
        Impact::known(items.iter().map(|(kind, key)| Item::new(*kind, *key)))
    }

    #[test]
    fn nothing_that_ends_needs_no_word_and_an_unknown_impact_is_not_nothing() {
        assert!(Impact::nothing().is_nothing());
        assert!(!Impact::Unknown.is_nothing());
        assert_eq!(told(None, &Impact::nothing()), Told::Nothing, "nothing was shown and nothing ends");
        assert_eq!(told(Some(&known(&[(Kind::Thread, "1")])), &Impact::nothing()), Told::Nothing, "what ended since is no risk");
        assert_eq!(told(None, &Impact::Unknown), Told::More, "an impact that cannot be read is a risk that nobody was shown");
    }

    #[test]
    fn what_was_shown_covers_the_same_items_and_fewer_but_never_one_it_did_not_name() {
        let shown = known(&[(Kind::Thread, "1"), (Kind::Thread, "2"), (Kind::Terminal, "3")]);
        assert!(shown.covers(&known(&[(Kind::Thread, "1"), (Kind::Thread, "2"), (Kind::Terminal, "3")])));
        assert!(shown.covers(&known(&[(Kind::Thread, "2")])), "one of them ended since: nothing new");
        assert_eq!(told(Some(&shown), &known(&[(Kind::Thread, "2")])), Told::All);
        assert!(!shown.covers(&known(&[(Kind::Thread, "1"), (Kind::Thread, "2"), (Kind::Terminal, "3"), (Kind::Thread, "9")])), "a new Thread is new risk");
        assert_eq!(told(Some(&shown), &known(&[(Kind::Thread, "9")])), Told::More);
    }

    #[test]
    fn the_same_number_of_items_is_new_risk_when_one_of_them_is_another_session() {
        let shown = known(&[(Kind::Thread, "1"), (Kind::Thread, "2")]);
        let now = known(&[(Kind::Thread, "1"), (Kind::Thread, "7")]);
        assert_eq!(shown.count(Kind::Thread), now.count(Kind::Thread), "the count is the same");
        assert!(!shown.covers(&now), "but Thread 7 was never shown");
        assert_eq!(told(Some(&shown), &now), Told::More);
        // The same pane number as another kind of thing is another thing.
        assert!(!known(&[(Kind::Terminal, "1")]).covers(&known(&[(Kind::Thread, "1")])));
        assert!(!known(&[(Kind::Terminal, "1")]).covers(&known(&[(Kind::Remote, "1")])), "a terminal that now holds a login is more than a terminal");
    }

    #[test]
    fn a_program_a_login_or_a_thread_that_took_the_place_of_another_in_its_pane_is_new_risk_at_the_same_count() {
        let first = Instant::now();
        let later = first + Duration::from_secs(30);
        let run = |kind, key: &str, began| Item::new(kind, key).begun(Some(began));
        // A command in pane 2, a login in pane 3 and an agent's Thread in pane 4, each as it came in front of its shell.
        let all = |command, login, thread| Impact::known([run(Kind::Terminal, "/2", command), run(Kind::Remote, "/3", login), run(Kind::Thread, "/4", thread)]);
        let shown = all(first, first, first);
        // The same ones, still running as they were.
        assert!(shown.covers(&all(first, first, first)));
        assert_eq!(told(Some(&shown), &all(first, first, first)), Told::All);
        // Each of them ended and another began in its pane: the count of its kind is the same, and the one that runs now was never shown.
        for (what, now) in [("command", all(later, first, first)), ("login", all(first, later, first)), ("Thread", all(first, first, later))] {
            assert_eq!((now.count(Kind::Terminal), now.count(Kind::Remote), now.count(Kind::Thread)), (1, 1, 1), "{what}: the count is the same");
            assert!(!shown.covers(&now), "{what}: another one in the same pane is not the one that was shown");
            assert_eq!(told(Some(&shown), &now), Told::More, "{what}");
        }
        // What ended since is no new risk.
        assert!(shown.covers(&Impact::known([run(Kind::Remote, "/3", first)])));
    }

    #[test]
    fn a_program_of_the_same_name_that_the_next_line_began_is_new_risk_at_the_same_moment_and_count() {
        let at = Instant::now();
        let run = |kind, over| Impact::known([Item::new(kind, "/2").begun(Some(at)).with_lines_over(over)]);
        for kind in [Kind::Terminal, Kind::Remote, Kind::Thread] {
            let shown = run(kind, 3);
            assert!(shown.covers(&run(kind, 3)), "{kind:?}: the same run, going on");
            assert_eq!(told(Some(&shown), &run(kind, 3)), Told::All, "{kind:?}");
            assert_eq!(shown.count(kind), run(kind, 4).count(kind), "{kind:?}: the count is the same");
            assert!(!shown.covers(&run(kind, 4)), "{kind:?}: a line that was over since is a run that nobody was shown");
            assert_eq!(told(Some(&shown), &run(kind, 4)), Told::More, "{kind:?}");
        }
        // What ended since is no new risk.
        assert!(run(Kind::Terminal, 3).covers(&Impact::nothing()));
    }

    #[test]
    fn a_program_the_server_saw_another_take_the_front_for_is_new_risk_at_the_same_moment_lines_and_count() {
        let at = Instant::now();
        let run = |kind, swaps| Impact::known([Item::new(kind, "/2").begun(Some(at)).with_lines_over(3).with_front_swaps(swaps)]);
        for kind in [Kind::Terminal, Kind::Remote, Kind::Thread] {
            let shown = run(kind, 1);
            assert!(shown.covers(&run(kind, 1)), "{kind:?}: the same run, going on");
            assert_eq!(told(Some(&shown), &run(kind, 1)), Told::All, "{kind:?}");
            assert_eq!(shown.count(kind), run(kind, 2).count(kind), "{kind:?}: the count is the same");
            assert!(!shown.covers(&run(kind, 2)), "{kind:?}: a program that took the front since is a run that nobody was shown");
            assert_eq!(told(Some(&shown), &run(kind, 2)), Told::More, "{kind:?}");
        }
        // A pane that the server never said anything of keeps no count, so it is told by the moment and the lines alone, as it was.
        assert_eq!(Item::new(Kind::Terminal, "/2").front_swaps, 0);
        assert!(run(Kind::Terminal, 0).covers(&run(Kind::Terminal, 0)));
        // What ended since is no new risk.
        assert!(run(Kind::Terminal, 1).covers(&Impact::nothing()));
    }

    #[test]
    fn an_unknown_impact_is_its_own_warning_and_the_first_list_that_can_be_read_is_asked_about_once() {
        let known_now = known(&[(Kind::Thread, "1")]);
        assert!(!known_now.covers(&Impact::Unknown), "what was shown by name does not warn of what cannot be read");
        assert_eq!(told(Some(&known_now), &Impact::Unknown), Told::More);
        assert!(Impact::Unknown.covers(&Impact::Unknown), "the person was told that more may end, and more may");
        // Mended to the new fact (it said `covers` and `Told::All`): a warning that named nothing does not hold the Thread that can be named now.
        assert!(!Impact::Unknown.covers(&known_now), "a Thread that is up was not named by a warning that named none");
        assert_eq!(told(Some(&Impact::Unknown), &known_now), Told::More, "the first list that can be read is asked about");
        assert_eq!(told(Some(&known_now), &known_now), Told::All, "and, once shown, the same list is not asked about again");
        assert_eq!(told(Some(&Impact::Unknown), &Impact::nothing()), Told::Nothing, "a list with nothing on it needs no word");
        assert_eq!(told(Some(&Impact::Unknown), &Impact::Unknown), Told::All);
        assert_eq!(told(None, &known_now), Told::More, "nothing shown: whatever ends is asked about");
    }

    #[test]
    fn the_quick_terminal_alone_is_the_one_case_that_keeps_its_own_words() {
        assert!(known(&[(Kind::Terminal, QUICK_TERMINAL)]).only_quick_terminal());
        assert!(!known(&[(Kind::Terminal, QUICK_TERMINAL), (Kind::Thread, "1")]).only_quick_terminal());
        assert!(!known(&[(Kind::Terminal, "4")]).only_quick_terminal());
        assert!(!Impact::Unknown.only_quick_terminal() && !Impact::nothing().only_quick_terminal());
    }

    #[test]
    fn the_words_count_each_kind_and_say_nothing_where_nothing_ends() {
        assert_eq!(Impact::nothing().words(), None);
        assert_eq!(Impact::Unknown.words().as_deref(), Some(UNKNOWN_WORDS));
        let two_threads = known(&[(Kind::Thread, "1"), (Kind::Thread, "2")]);
        assert_eq!(two_threads.words().as_deref(), Some("The restart ends 2 Threads."));
        let mixed = known(&[(Kind::Thread, "1"), (Kind::Terminal, "2"), (Kind::Terminal, QUICK_TERMINAL), (Kind::Remote, "5")]);
        assert_eq!(mixed.words().as_deref(), Some("The restart ends 1 Thread, 2 Terminals, 1 login on another computer."));
    }

    #[test]
    fn a_login_on_another_computer_is_told_by_the_program_in_front() {
        for ssh in ["ssh", "/usr/bin/ssh", "-ssh", "ssh user@host", "mosh", "mosh-client", "telnet", "C:\\Windows\\System32\\OpenSSH\\ssh.exe", "SSH"] {
            assert!(is_remote_login(ssh), "{ssh}");
        }
        for other in ["zsh", "vim", "cursio", "sshd-keygen", "ssh-agent", "claude", ""] {
            assert!(!is_remote_login(other), "{other:?}");
        }
    }
}
