//! The one table of the window's commands and the keys that run them.
//!
//! Before k2 the keys of the window were a list of `KeyBinding::new("cmd-t", NewTab, Some("Workspace"))` in `app.rs`, the hints beside the commands in
//! the palette and in the menus were typed again by hand, and a person who wanted another key had no place to say it. Now a command is a row
//! here: its id (the word the config file and the Keyboard page use), its words, the chords it has by default and where they work, and whether a
//! person may change them. `app.rs` binds from it (`bindings`), the palette and the menus read the key to show from it (`hints`), and the page
//! lists it.
//!
//! The order of the rows is the order in which the old list bound them, and the chords of a row are written as GPUI's `unparse` writes them
//! (`alt-cmd-q`, not `cmd-alt-q`), so that `old_keys.txt` can be compared with what is bound now line for line (`table_tests`). A chord that is
//! bound twice on purpose (`cmd-k` is the terminal's Clear screen and the palette's key in a Thread) is one row for each command.

use crate::actions::*;
use crate::palette::Command;
use gpui_kit::Action;
use std::sync::LazyLock;

/// What makes the action of a command. A command that takes a number (the tab to go to) has a row for each number.
pub type Make = fn() -> Box<dyn Action>;

/// The headings of the Keyboard page, in the order it shows them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Group {
    Tabs,
    Panes,
    Terminal,
    GoTo,
    Find,
    Look,
    App,
    /// The commands of the palette that have no row written by hand (`commands.rs`).
    More,
}

impl Group {
    pub const ALL: [Group; 8] = [Group::Tabs, Group::Panes, Group::Terminal, Group::GoTo, Group::Find, Group::Look, Group::App, Group::More];

    /// The heading's words, in the language of the window: the Keyboard page draws what is given here as it is, so the words are asked for in this one place. The name of the program
    /// is its name in every language.
    pub fn words(self) -> &'static str {
        tr!(match self {
            Group::Tabs => tr_const!("Tabs"),
            Group::Panes => tr_const!("Panes"),
            Group::Terminal => tr_const!("Terminal"),
            Group::GoTo => tr_const!("Go to"),
            Group::Find => tr_const!("Find"),
            Group::Look => tr_const!("Look"),
            Group::App => tr_const!("Cursio"),
            Group::More => tr_const!("More commands"),
        })
    }
}

/// The chords that a command has in one context (`""` is none: the key works wherever the keyboard is).
pub struct Bind {
    pub context: &'static str,
    pub chords: &'static [&'static str],
}

/// A command and its keys.
#[derive(Clone)]
pub struct Row {
    /// What the config file calls it, as a bare key of `[keys]`: lower case words joined by hyphens.
    pub id: &'static str,
    /// What the page and the conflict words call it, in the words of the palette. It is the English text of the command and the key of the language's table (`tr_const!`, which
    /// is only the text): code that says it to a person asks `tr!(row.words)`, and `title` does for the page. It is also what the commands of the palette are matched with
    /// (`commands::has_a_row_written`), so it never follows the language itself.
    pub words: &'static str,
    pub group: Group,
    pub make: Make,
    /// Where the default chords work. A chord that a person gives the command works in every one of these contexts.
    pub binds: &'static [Bind],
    /// Whether the page lets a person change the keys. The system's own (the emoji picker), the menu key and the key of the selection's bar are
    /// shown and not changed.
    pub rebindable: bool,
    /// Whether the chord does nothing while the palette is open, so that it does not change the window behind the list.
    pub quiet: bool,
    /// Which of the default chords the palette and the menus show beside the command (`cmd-+` of the two that make the text bigger).
    pub hint: usize,
    /// The command of the palette that a row made for it runs (`commands.rs`): its action is `RunCommand`, and `make` has none of its own. None for a row written here.
    pub command: Option<Command>,
}

/// A command is its id: two rows are the same command when their ids are, and a message that names one names its id.
impl PartialEq for Row {
    fn eq(&self, other: &Row) -> bool {
        self.id == other.id
    }
}

impl Eq for Row {}

/// A row in a log line or the message of a failed test: its id, which no person reads in a window.
impl std::fmt::Debug for Row {
    fn fmt(&self, into: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(into, "Row({})", self.id)
    }
}

const ANY: &str = "";
pub(super) const WORKSPACE: &str = "Workspace";
/// The key context of the change that is looked at over the panes and of the file that is read in the panel (`workspace/peek.rs`, `workspace/card/preview.rs`): the one place
/// where `add-to-prompt` is bound, so that the key is the Thread's own Quote in a Thread and this where one of those two has the keyboard.
pub(crate) const PEEK_CONTEXT: &str = "Peek";
/// The key context of a Browser pane (`workspace/browser_view/pane.rs`): the page and its address bar are inside it. `hard-reload` is bound only here, deeper than the Workspace, so
/// that Shift-Command-R reloads the page where a Browser pane has the keyboard and is Rename tab everywhere else. `edit::parents` does not list it inside the Workspace: the one key
/// that it takes from a command of the Workspace is that, on purpose, and listing it would make the Keyboard page call the two a clash. Spelled with `stringify!` as `CHAT` is, for the
/// same reason (a name of a context is no text of a window).
pub(crate) const BROWSER_CONTEXT: &str = stringify!(Browser);
pub(super) const TERMINAL: &str = "Terminal";
/// The key context of a Terminal whose shell waits for a command and that has no find bar open (`view.rs` adds it to `Terminal`): where Command-G goes to a recent folder, and where it is
/// Find next's in every other place (a program with a screen of its own is typed to, and a bar that is open is a place where the key steps through the matches). It is the name of a context and never
/// read as words, so it is spelled with `stringify!`, as `CHAT` is.
pub(crate) const PROMPT: &str = stringify!(Prompt);
/// The key context of a Thread, which the page keys of the Thread are bound in (here and in the table's twin for Windows). It is the name of a context and never
/// read as words, so it is spelled with `stringify!`, which is no text of a window: `words_test` counts the English that is not yet asked for through `tr!`, and
/// four rows that say the same name over again were eight more texts in its count.
pub(crate) const CHAT: &str = stringify!(Chat);

const fn at(context: &'static str, chords: &'static [&'static str]) -> Bind {
    Bind { context, chords }
}

const fn row(id: &'static str, words: &'static str, group: Group, make: Make, binds: &'static [Bind]) -> Row {
    Row { id, words, group, make, binds, rebindable: true, quiet: true, hint: 0, command: None }
}

/// Where a key that a person gives a command with no row written here works: in the window, as the palette's commands do.
pub(super) const GENERIC_BINDS: &[Bind] = &[at(WORKSPACE, &[])];

/// The rows, in the order the old list bound them.
pub static ROWS: &[Row] = &[
    row("quit", tr_const!("Quit Cursio"), Group::App, || Box::new(Quit), &[at(ANY, &["cmd-q"])]),
    row("quit-and-end-sessions", tr_const!("Quit and end all panes"), Group::App, || Box::new(QuitAndEndSessions), &[at(ANY, &["alt-cmd-q"])]),
    row("hide", tr_const!("Hide Cursio"), Group::App, || Box::new(Hide), &[at(ANY, &["cmd-h"])]),
    row("hide-others", tr_const!("Hide other apps"), Group::App, || Box::new(HideOthers), &[at(ANY, &["alt-cmd-h"])]),
    row("copy", tr_const!("Copy"), Group::Terminal, || Box::new(CopySelection), &[at(TERMINAL, &["cmd-c"])]),
    row("paste", tr_const!("Paste"), Group::Terminal, || Box::new(PasteClipboard), &[at(TERMINAL, &["cmd-v"])]),
    // Command-A in the viewer of a file (every line is picked, `workspace/card/preview.rs`) or of a change (`workspace/peek/select_all.rs`) is the same row in the viewer's own context.
    row("select-all", tr_const!("Select all"), Group::Terminal, || Box::new(SelectAllText), &[at(TERMINAL, &["cmd-a"]), at(PEEK_CONTEXT, &["cmd-a"])]),
    row("clear-screen", tr_const!("Clear screen"), Group::Terminal, || Box::new(ClearScreen), &[at(TERMINAL, &["cmd-k"])]),
    // Between the prompts of a shell that says where they are (iTerm2's keys for its marks). Where there are none the keys go on to the program.
    row("previous-prompt", tr_const!("Go to the previous prompt"), Group::Terminal, || Box::new(PreviousPrompt), &[at(TERMINAL, &["cmd-up"])]),
    row("next-prompt", tr_const!("Go to the next prompt"), Group::Terminal, || Box::new(NextPrompt), &[at(TERMINAL, &["cmd-down"])]),
    // The same two keys between the person's own messages in a Thread. They are bound in the Thread's context, which the field of the Thread is inside of and has
    // `⌘↑` and `⌘↓` of its own in (the start and the end of the draft): the field keeps them, and these work where the keyboard is on the Thread and not in it.
    row("thread-prev-prompt", tr_const!("Go to your previous message"), Group::GoTo, || Box::new(ThreadPreviousPrompt), &[at("Chat", &["cmd-up"])]),
    row("thread-next-prompt", tr_const!("Go to your next message"), Group::GoTo, || Box::new(ThreadNextPrompt), &[at("Chat", &["cmd-down"])]),
    // The page keys of a Thread, in the same context: the field's own (the caret a page up or down, to the start or the end of a line) are in a deeper one and win while it has
    // the keyboard, and a key that the list cannot take (it is at that end, or all of the Thread is in view) goes on to whoever is next.
    row("thread-page-up", tr_const!("Scroll the Thread up a page"), Group::GoTo, || Box::new(ThreadPageUp), &[at(CHAT, &["pageup"])]),
    row("thread-page-down", tr_const!("Scroll the Thread down a page"), Group::GoTo, || Box::new(ThreadPageDown), &[at(CHAT, &["pagedown"])]),
    // Shift-Command-Up and Shift-Command-Down are the second chords of the start and the end of a Thread, as they are the keys of a pane's output (`select-last-output`): a pane
    // shows a Thread or a Terminal, so the two contexts never hold the keyboard together.
    row("thread-start", tr_const!("Go to the start of the Thread"), Group::GoTo, || Box::new(ThreadStart), &[at(CHAT, &["home", "cmd-shift-up"])]),
    row("thread-end", tr_const!("Go to the end of the Thread"), Group::GoTo, || Box::new(ThreadEnd), &[at(CHAT, &["end", "cmd-shift-down"])]),
    // The key back from the field of a Thread to the chips over it and the strip of the person's messages (`chat_ui/key_steps.rs`): Shift-Tab is the agent's mode where it lists one (b3576), and Control-Shift-Tab
    // is the list of the least recent agents (`least-recent-agents`), so it is Option-Shift-Tab, which no row of this table, no key of the fields (`app.rs`) and no key of the system has on a Mac.
    row("chat-field-back", tr_const!("Go back from the field to the chips and your messages"), Group::GoTo, || Box::new(ChatFieldBack), &[at(CHAT, &["alt-shift-tab"])]),
    // The three keys that Claude Code has in its field for what its footer shows (`chat_ui/key_steps.rs`): Option-P the next model, Option-T the next level of how much it thinks and Option-O fast mode on or off.
    // Each asks the agent as the menu of the model does, and is the Thread's only where the agent lists the thing to switch: elsewhere the key goes on to the field, which types what the Option key types.
    row("thread-next-model", tr_const!("Switch to the next model"), Group::App, || Box::new(ThreadNextModel), &[at(CHAT, &["alt-p"])]),
    row("thread-next-thinking", tr_const!("Switch to the next level of thinking"), Group::App, || Box::new(ThreadNextThinking), &[at(CHAT, &["alt-t"])]),
    row("thread-switch-fast", tr_const!("Switch fast mode on or off"), Group::App, || Box::new(ThreadSwitchFast), &[at(CHAT, &["alt-o"])]),
    row("select-last-output", tr_const!("Select the output of the last command"), Group::Terminal, || Box::new(SelectLastOutput), &[at(TERMINAL, &["cmd-shift-up"])]),
    row("copy-last-output", tr_const!("Copy the output of the last command"), Group::Terminal, || Box::new(CopyLastOutput), &[at(TERMINAL, &["cmd-shift-c"])]),
    row("select-block-output", tr_const!("Select the output of the command under the pointer"), Group::Terminal, || Box::new(SelectBlockOutput), &[at(TERMINAL, &["cmd-shift-down"])]),
    // Copy mode: the pane's keys become a cursor over what it keeps, with the selecting, the searching and the yanking of Vim (`copy_mode`). The same key leaves it. The keys
    // inside the mode are the mode's own and are not rows of this table.
    row("copy-mode", tr_const!("Copy mode"), Group::Terminal, || Box::new(EnterCopyMode), &[at(TERMINAL, &["cmd-shift-e"])]),
    Row {
        rebindable: false,
        ..row("emoji-and-symbols", tr_const!("Emoji and symbols"), Group::Terminal, || Box::new(gpui_kit::component::input::ShowCharacterPalette), &[at(TERMINAL, &["ctrl-cmd-space"])])
    },
    // Tabs and panes.
    row("new-tab", tr_const!("New tab"), Group::Tabs, || Box::new(NewTab), &[at(WORKSPACE, &["cmd-t"])]),
    // Command-N starts a Thread as well, the key that agent apps give a new agent; Option-Command-N stays the first chord, the one that the palette and the menus show.
    Row { quiet: false, ..row("new-thread", tr_const!("New Thread"), Group::Tabs, || Box::new(NewThread), &[at(WORKSPACE, &["alt-cmd-n", "cmd-n"])]) },
    // A plain shell, whatever `new_tab` says that New Tab opens (the order of 2026-10-27 asked for Shift-Command-T, which Reopen Closed Tab has held since the
    // browser's own key was taken: Option and Command is its pair with New Thread's Option and Command and N).
    row("new-terminal", tr_const!("New Terminal"), Group::Tabs, || Box::new(NewTerminal), &[at(WORKSPACE, &["alt-cmd-t"])]),
    // Rex Beta's `session.new.on_host` has Command-Option-Shift-N: the list of the computers that a Thread can be started on (the palette's words for it, without the dots of its chevron).
    row("new-thread-on-computer", tr_const!("New Thread on computer"), Group::Tabs, || Box::new(NewThreadOnComputer), &[at(WORKSPACE, &["alt-cmd-shift-n"])]),
    row(
        "close-pane",
        tr_const!("Close pane"),
        Group::Panes,
        || Box::new(ClosePane),
        &[at(WORKSPACE, &["cmd-w"]), at("Settings", &["cmd-w"]), at("Welcome", &["cmd-w"]), at("Import", &["cmd-w"]), at("QuickEntry", &["cmd-w"])],
    ),
    row("close-tab", tr_const!("Close tab"), Group::Tabs, || Box::new(CloseTab), &[at(WORKSPACE, &["alt-cmd-w"])]),
    // What a browser has: the tab that was closed last comes back; and a tab is pinned to the start of the row.
    row("reopen-closed-tab", tr_const!("Reopen closed tab"), Group::Tabs, || Box::new(ReopenClosedTab), &[at(WORKSPACE, &["cmd-shift-t"])]),
    row("pin-tab", tr_const!("Pin tab"), Group::Tabs, || Box::new(PinTab), &[at(WORKSPACE, &["alt-cmd-p"])]),
    row("split-right", tr_const!("Split right"), Group::Panes, || Box::new(SplitRight), &[at(WORKSPACE, &["cmd-d"])]),
    row("split-down", tr_const!("Split down"), Group::Panes, || Box::new(SplitDown), &[at(WORKSPACE, &["cmd-shift-d"])]),
    // Command-Return splits along the longer side of a terminal pane. It is bound for a terminal only: a Thread's field sends with it, and in the palette it splits the row that is lit.
    row("split-best-fit", tr_const!("Split pane best fit"), Group::Panes, || Box::new(SplitBestFit), &[at(TERMINAL, &["cmd-enter"])]),
    // Rex's `pane.split.left` has Command-Shift-Left. Its pair, `pane.split.up`, has Command-Shift-Up, which a Terminal pane takes for `Select the output of the last command`: two places
    // that can both be pressed may not share a chord (`edit::overlap`), so Split up is a place for a key and has none until a person gives it one.
    row("split-left", tr_const!("Split pane left"), Group::Panes, || Box::new(SplitLeft), &[at(WORKSPACE, &["cmd-shift-left"])]),
    row("split-up", tr_const!("Split pane up"), Group::Panes, || Box::new(SplitUp), &[at(WORKSPACE, &[])]),
    // The agents of the window by the keys of Cursor's: Option-Down and Option-Up walk them one by one in the order of the tabs. Where the keyboard types the arrow is the field's, and
    // the key goes on to it (`workspace/agent_walk.rs`).
    row("next-agent", tr_const!("Next agent"), Group::GoTo, || Box::new(NextAgent), &[at(WORKSPACE, &["alt-down"])]),
    row("previous-agent", tr_const!("Previous agent"), Group::GoTo, || Box::new(PreviousAgent), &[at(WORKSPACE, &["alt-up"])]),
    row("next-tab", tr_const!("Next tab"), Group::Tabs, || Box::new(NextTab), &[at(WORKSPACE, &["cmd-shift-]"])]),
    row("previous-tab", tr_const!("Previous tab"), Group::Tabs, || Box::new(PreviousTab), &[at(WORKSPACE, &["cmd-shift-["])]),
    // The agents used last, as a list that Control-Tab opens and goes along while Control is held and that takes the agent it is on when Control is let go of. Control-Tab was a second key of
    // Next tab; the tabs keep `cmd-shift-]` and `cmd-shift-[` (and `ctrl-pagedown` and `ctrl-pageup` on a PC), and a person's file can give either row any key.
    row("recent-agents", tr_const!("Recent agents"), Group::Tabs, || Box::new(OpenRecentAgents), &[at(WORKSPACE, &["ctrl-tab"])]),
    row("least-recent-agents", tr_const!("Recent agents, from the one used longest ago"), Group::Tabs, || Box::new(OpenLeastRecentAgents), &[at(WORKSPACE, &["ctrl-shift-tab"])]),
    // Cursor's `Ctrl+Tab`, the tabs by when they were in front (b3647). Control-Tab opens the list of the agents here (`recent-agents`), and two places that can both be pressed may not share a chord
    // (`edit::overlap`), so this is a place for a key and has none until a person gives it one and takes Control-Tab from `recent-agents` (`recent-tabs = ["ctrl-tab"]`, `recent-agents = []`). The key is
    // heard with the palette open (not quiet): pressed again it walks the list that it opened, with its modifier still held.
    Row { quiet: false, ..row("recent-tabs", tr_const!("Recently used tabs, newest first"), Group::Tabs, || Box::new(RecentTabs), &[at(WORKSPACE, &[])]) },
    // Cursor's `Ctrl+Shift+Tab` (b3648): the same list from its other end, and its key goes UP it. The same reasoning: Control-Shift-Tab opens the agents' list from its other end here (`least-recent-agents`),
    // so a person who wants Cursor's way for the tabs gives this row the chord and takes it from that row.
    Row { quiet: false, ..row("recent-tabs-oldest", tr_const!("Recently used tabs, oldest first"), Group::Tabs, || Box::new(RecentTabsOldest), &[at(WORKSPACE, &[])]) },
    // Rex Beta has Command-apostrophe for this (`client.tab.recent.in_session`, b3540): the tab that was in front before this one, and again back. Here it is a place for a key and has none, because the
    // apostrophe is the key of the 4 on a French AZERTY keyboard: Command and that key arrive as `cmd-'`, which is how Go to tab 4 is heard there (`audit_golden.txt`, `ctrl-4` for `ctrl-'` on a PC), and a
    // twin is never given a chord that another binding of the context has, so a default `cmd-'` would take `cmd-4` away from that keyboard (`layout_tests::TAKEN`). A person on another keyboard gives it the chord.
    row("go-to-recent-tab", tr_const!("Go to recent tab"), Group::Tabs, || Box::new(GoToRecentTab), &[at(WORKSPACE, &[])]),
    // The Board, on the key that a browser has for all its tabs at once; the id is what a person's keymap names, so it stays.
    row("show-all-tabs", tr_const!("Show the board"), Group::Tabs, || Box::new(ShowAllTabs), &[at(WORKSPACE, &["cmd-shift-\\"])]),
    // The funnel of the tab list (Rex Beta's `Show Activity` has Control-I, b2515). Command-I is the Thread's Italic, so the Mac has Option-Command-I; a PC's Control-I is the program's in a pane, so it has
    // Control-Shift-I (`windows.rs`). The key does something where the list stands at the side, and nothing else.
    row("toggle-activity", tr_const!("Show only what the agents do in the tab list"), Group::Tabs, || Box::new(ToggleActivityFilter), &[at(WORKSPACE, &["alt-cmd-i"])]),
    row("next-pane", tr_const!("Next pane"), Group::Panes, || Box::new(FocusNextPane), &[at(WORKSPACE, &["cmd-]"])]),
    row("previous-pane", tr_const!("Previous pane"), Group::Panes, || Box::new(FocusPreviousPane), &[at(WORKSPACE, &["cmd-["])]),
    row("focus-pane-left", tr_const!("Focus the pane on the left"), Group::Panes, || Box::new(FocusPaneLeft), &[at(WORKSPACE, &["alt-cmd-left"])]),
    row("focus-pane-right", tr_const!("Focus the pane on the right"), Group::Panes, || Box::new(FocusPaneRight), &[at(WORKSPACE, &["alt-cmd-right"])]),
    row("focus-pane-up", tr_const!("Focus the pane above"), Group::Panes, || Box::new(FocusPaneUp), &[at(WORKSPACE, &["alt-cmd-up"])]),
    row("focus-pane-down", tr_const!("Focus the pane below"), Group::Panes, || Box::new(FocusPaneDown), &[at(WORKSPACE, &["alt-cmd-down"])]),
    row("equalize-panes", tr_const!("Equalize panes"), Group::Panes, || Box::new(EqualizePanes), &[at(WORKSPACE, &["ctrl-cmd-="])]),
    // Park the pane with the keyboard, and fan the parked ones (Tern's keys): the cards of the hand are walked by the arrows.
    // Rename Tab had a menu line and no key (Tern: the same Shift-Cmd-R, which is free here).
    row("rename-tab", tr_const!("Rename tab"), Group::Tabs, || Box::new(RenameTab), &[at(WORKSPACE, &["cmd-shift-r"])]),
    // The same chord asks the page of a Browser for itself again from the server, as every browser's does (b3811): it was Rename tab's own second life, a branch in its handler, and is a row
    // of its own in a key context of its own now, so that the Keyboard page lists it, a person can give it another key and the palette shows it.
    row("hard-reload", tr_const!("Hard reload"), Group::Tabs, || Box::new(HardReload), &[at(BROWSER_CONTEXT, &["cmd-shift-r"])]),
    row("park-pane", tr_const!("Park pane"), Group::Panes, || Box::new(ParkPane), &[at(WORKSPACE, &["ctrl-shift-down"])]),
    row("parked-panes", tr_const!("Parked panes"), Group::Panes, || Box::new(ParkedPanes), &[at(WORKSPACE, &["ctrl-shift-up"])]),
    // Tern's keys for moving a tab: the same two, which are free here.
    row("move-tab-left", tr_const!("Move tab left"), Group::Tabs, || Box::new(MoveTabLeft), &[at(WORKSPACE, &["ctrl-shift-,", "ctrl-shift-pageup"])]),
    row("move-tab-right", tr_const!("Move tab right"), Group::Tabs, || Box::new(MoveTabRight), &[at(WORKSPACE, &["ctrl-shift-.", "ctrl-shift-pagedown"])]),
    // The same two moves along the list at the side, where a tab has a row above and under it (along the top they are left and right).
    row("move-tab-up", tr_const!("Move tab up"), Group::Tabs, || Box::new(MoveTabUp), &[at(WORKSPACE, &["ctrl-alt-up"])]),
    row("move-tab-down", tr_const!("Move tab down"), Group::Tabs, || Box::new(MoveTabDown), &[at(WORKSPACE, &["ctrl-alt-down"])]),
    // The divider of the pane with the keyboard a step the way of the arrow, and the pane itself against its neighbour (`pane_keys.rs`).
    row("resize-pane-left", tr_const!("Resize the pane to the left"), Group::Panes, || Box::new(ResizePaneLeft), &[at(WORKSPACE, &["ctrl-cmd-left"])]),
    row("resize-pane-right", tr_const!("Resize the pane to the right"), Group::Panes, || Box::new(ResizePaneRight), &[at(WORKSPACE, &["ctrl-cmd-right"])]),
    row("resize-pane-up", tr_const!("Resize the pane upward"), Group::Panes, || Box::new(ResizePaneUp), &[at(WORKSPACE, &["ctrl-cmd-up"])]),
    row("resize-pane-down", tr_const!("Resize the pane downward"), Group::Panes, || Box::new(ResizePaneDown), &[at(WORKSPACE, &["ctrl-cmd-down"])]),
    row("move-pane-left", tr_const!("Move the pane to the left"), Group::Panes, || Box::new(MovePaneLeft), &[at(WORKSPACE, &["alt-cmd-shift-left"])]),
    row("move-pane-right", tr_const!("Move the pane to the right"), Group::Panes, || Box::new(MovePaneRight), &[at(WORKSPACE, &["alt-cmd-shift-right"])]),
    row("move-pane-up", tr_const!("Move the pane up"), Group::Panes, || Box::new(MovePaneUp), &[at(WORKSPACE, &["alt-cmd-shift-up"])]),
    row("move-pane-down", tr_const!("Move the pane down"), Group::Panes, || Box::new(MovePaneDown), &[at(WORKSPACE, &["alt-cmd-shift-down"])]),
    // GPUI names the Return key "enter"; the task's "cmd-shift-return" is this one.
    row("zoom-pane", tr_const!("Zoom pane"), Group::Panes, || Box::new(ZoomPane), &[at(WORKSPACE, &["cmd-shift-enter"])]),
    // Option-Command-Shift-T draws the head of every pane whole for a few seconds (`workspace/glance.rs`): the same chord as Option-Command-B (the top bar's) with Shift.
    row("glance-at-heads", tr_const!("Show the pane heads for a few seconds"), Group::Panes, || Box::new(GlanceAtHeads), &[at(WORKSPACE, &["alt-cmd-shift-t"])]),
    Row { quiet: false, ..row("next-attention", tr_const!("Next pane that needs you in this window"), Group::GoTo, || Box::new(NextAttention), &[at(WORKSPACE, &["cmd-j"])]) },
    row("next-computer", tr_const!("Next computer"), Group::GoTo, || Box::new(NextMachine), &[at(WORKSPACE, &["ctrl-cmd-]"])]),
    row("previous-computer", tr_const!("Previous computer"), Group::GoTo, || Box::new(PreviousMachine), &[at(WORKSPACE, &["ctrl-cmd-["])]),
    // Looks.
    Row { hint: 1, ..row("bigger-text", tr_const!("Bigger text"), Group::Look, || Box::new(IncreaseFontSize), &[at(WORKSPACE, &["cmd-=", "cmd-+"])]) },
    row("smaller-text", tr_const!("Smaller text"), Group::Look, || Box::new(DecreaseFontSize), &[at(WORKSPACE, &["cmd--"])]),
    row("actual-text-size", tr_const!("Actual text size"), Group::Look, || Box::new(ResetFontSize), &[at(WORKSPACE, &["cmd-0"])]),
    // The same three with Option are the interface's size: Command alone is the text of the panes.
    Row { hint: 1, ..row("bigger-interface", tr_const!("Zoom in the interface"), Group::Look, || Box::new(IncreaseUiScale), &[at(WORKSPACE, &["alt-cmd-=", "alt-cmd-+"])]) },
    row("smaller-interface", tr_const!("Zoom out the interface"), Group::Look, || Box::new(DecreaseUiScale), &[at(WORKSPACE, &["alt-cmd--"])]),
    row("reset-interface", tr_const!("Reset the interface zoom"), Group::Look, || Box::new(ResetUiScale), &[at(WORKSPACE, &["alt-cmd-0"])]),
    row("toggle-appearance", tr_const!("Switch light or dark"), Group::Look, || Box::new(ToggleAppearance), &[at(WORKSPACE, &["cmd-shift-l"])]),
    // Zen mode: one view over the whole window and the chrome put away; the same chord leaves it, and Escape twice does too (`workspace/zen.rs`). The palette row says which a press does now.
    row("zen-mode", tr_const!("Enter Zen mode"), Group::Look, || Box::new(ZenMode), &[at(WORKSPACE, &["ctrl-cmd-z"])]),
    row("minimize", tr_const!("Minimize"), Group::App, || Box::new(Minimize), &[at(ANY, &["cmd-m"])]),
    // Control-Command-F takes the window to full screen and back, the chord that macOS gives its own Enter Full Screen; the palette row and the View menu line say which of the two a press does now.
    row("toggle-full-screen", tr_const!("Enter full screen"), Group::App, || Box::new(ToggleFullScreen), &[at(ANY, &["ctrl-cmd-f"])]),
    // Close window (b3536, b3822): Rex Beta's `cmd+shift+w` is `client.window.close` and Cursor's `closeWindow` is Shift-Command-W too; it is heard in no context, as Minimize's is. Close tab has Option-Command-W.
    row("close-window", tr_const!("Close window"), Group::App, || Box::new(CloseWindow), &[at(ANY, &["cmd-shift-w"])]),
    // Option-Command-B shows what the window hides at the top (the list's drawer, the strip of tabs, the top buttons) for a few seconds (`workspace/glance.rs`). Option-Command-T, the
    // first thought, is New Terminal.
    row("glance-at-bar", tr_const!("Show the bar for a few seconds"), Group::Look, || Box::new(GlanceAtBar), &[at(WORKSPACE, &["alt-cmd-b"])]),
    Row {
        quiet: false,
        ..row(
            "command-palette",
            tr_const!("Command palette"),
            Group::GoTo,
            || Box::new(TogglePalette),
            &[at(WORKSPACE, &["cmd-shift-p", "cmd-p"]), at("Chat", &["cmd-k"]), at("Palette", &["cmd-k"])],
        )
    },
    // Quote the words that the bar over a selection of a Thread holds: bound in the context that the Thread has while a bar is up and in no
    // other, so that with no bar the key is the field's and the terminal's as it was.
    Row {
        rebindable: false,
        ..row("quote-selection", tr_const!("Quote the selection"), Group::App, || Box::new(crate::chat_ui::QuoteSelection), &[at(crate::chat_ui::BAR_CONTEXT, &["cmd-l"])])
    },
    // The same chord for the change that is looked at over the panes and the file that is read in the panel: the key of their button `Add to prompt` and no second button (b509,
    // his answer "as a key only"). It is bound in the context that those two have and in no other, as Quote's is, and the page shows it and does not change it.
    Row {
        rebindable: false,
        ..row("add-to-prompt", tr_const!("Add to prompt"), Group::App, || Box::new(AddToPrompt), &[at(PEEK_CONTEXT, &["cmd-l"])])
    },
    // Cursor's key for the link of an agent (b3588): Shift-Command-C in a Thread, where nothing has it. In the agent's own screen the terminal's Copy the output of the last command keeps it, and the palette's
    // row stands over a Thread only, so the key that it shows is always the one that does it.
    row("copy-thread-link", tr_const!("Copy link to this Thread"), Group::App, || Box::new(CopyThreadLink), &[at(CHAT, &["cmd-shift-c"])]),
    // The same key in the Settings' own context: pressed again while they have the keyboard, it puts them away.
    row("open-settings", tr_const!("Open settings"), Group::App, || Box::new(OpenSettings), &[at(WORKSPACE, &["cmd-,"]), at("Settings", &["cmd-,"])]),
    // Rex Beta's Shift-Command-comma (`client.diagnostics`), the second command on the settings' key: the settings, open on the Diagnostics page. In the Settings' own context
    // too, so that it works with them open, and there it goes to the page and does not put them away.
    row("open-diagnostics", tr_const!("Open diagnostics"), Group::App, || Box::new(OpenDiagnostics), &[at(WORKSPACE, &["cmd-shift-,"]), at("Settings", &["cmd-shift-,"])]),
    row("find", tr_const!("Find"), Group::Find, || Box::new(OpenFind), &[at(WORKSPACE, &["cmd-f"])]),
    row("find-next", tr_const!("Find next"), Group::Find, || Box::new(FindNext), &[at(WORKSPACE, &["cmd-g"])]),
    row("find-previous", tr_const!("Find previous"), Group::Find, || Box::new(FindPrevious), &[at(WORKSPACE, &["cmd-shift-g"])]),
    Row { quiet: false, ..row("command-history", tr_const!("Command history"), Group::GoTo, || Box::new(OpenHistory), &[at(WORKSPACE, &["cmd-r"])]) },
    // Control-Command-I: a chord with Command in it costs a program in a pane nothing (`edit::care`). It is a list as the history is, so it takes the place of the list that
    // is open. A person may give it another key on the Keyboard page or with `Change keybinding...`, or none.
    Row { quiet: false, ..row("insert-recent-path", tr_const!("Insert recent path"), Group::GoTo, || Box::new(InsertRecentPath), &[at(WORKSPACE, &["ctrl-cmd-i"])]) },
    // Command-G where the shell of the pane waits for a command (Cursor's Go to Recent Directory has it there too): the window's find-next has it everywhere else, and the two never
    // meet because the context `Prompt` is the pane's alone and is put away while a find bar is open (`view.rs`). A list as the one above, so it takes the place of the list that is open.
    Row { quiet: false, ..row("go-to-recent-directory", tr_const!("Go to recent folder"), Group::GoTo, || Box::new(GoToRecentDirectory), &[at(PROMPT, &["cmd-g"])]) },
    row("toggle-files", tr_const!("Show or hide files"), Group::GoTo, || Box::new(ToggleFiles), &[at(WORKSPACE, &["cmd-b"])]),
    // Shift-Command-M (b3556): Rex Beta's and Cursor's key for the panel that fills the window; Command-M is Minimize, which has no Shift.
    row("toggle-files-fill", tr_const!("Fill the window with the files panel"), Group::GoTo, || Box::new(ToggleFilesFill), &[at(WORKSPACE, &["cmd-shift-m"])]),
    row("find-file", tr_const!("Find a file"), Group::Find, || Box::new(FindFile), &[at(WORKSPACE, &["cmd-shift-b"])]),
    // Shift-Command-F looks for words in the lines of the files of the project, as the editors this key comes from do. It is the one search at its `%`, so it takes the place of the list
    // that is open, and a second press puts it away, as the keys of the sessions do.
    Row { quiet: false, ..row("search-in-files", tr_const!("Search in files"), Group::Find, || Box::new(SearchInFiles), &[at(WORKSPACE, &["cmd-shift-f"])]) },
    // F4 and Shift-F4 go to the next and the previous of the lines that the search of the files found, once one of them was picked (`workspace/text_hits.rs`). A program in a terminal owns F4 (mc,
    // htop), so there the keys are the program's (`F4_STAYS_IN`) and the rows of the palette are the way to them.
    row("next-search-result", tr_const!("Next search result"), Group::Find, || Box::new(NextSearchResult), &[at(WORKSPACE, &["f4"])]),
    row("previous-search-result", tr_const!("Previous search result"), Group::Find, || Box::new(PreviousSearchResult), &[at(WORKSPACE, &["shift-f4"])]),
    Row { quiet: false, ..row("go-to-project", tr_const!("Go to a project"), Group::GoTo, || Box::new(OpenProjects), &[at(WORKSPACE, &["cmd-o"])]) },
    Row { quiet: false, ..row("go-to-tab", tr_const!("Go to a tab"), Group::GoTo, || Box::new(OpenTabs), &[at(WORKSPACE, &["cmd-shift-o"])]) },
    Row { quiet: false, ..row("go-to-session", tr_const!("Go to a session"), Group::GoTo, || Box::new(OpenSessions), &[at(WORKSPACE, &["cmd-shift-s"])]) },
    row("ask-agent", tr_const!("Ask agent"), Group::GoTo, || Box::new(AskAgent), &[at(WORKSPACE, &["cmd-shift-a"])]),
    // One key for each of the three panels (`⌥⌘` + first letter: S for Sessions, F for Files, C for Changes): if closed, opens the panel and puts
    // the keyboard in it; if open, puts the keyboard in it. `⌘B` stays the toggle for the Files panel (`ToggleFiles`), and `⌥⌘S/F/C` are free in
    // `Workspace`, `Terminal`, and `Input`.
    row("focus-sessions", tr_const!("Show the sessions of the project"), Group::GoTo, || Box::new(FocusSessions), &[at(WORKSPACE, &["alt-cmd-s"])]),
    row("focus-files", tr_const!("Go to the files"), Group::GoTo, || Box::new(FocusFiles), &[at(WORKSPACE, &["alt-cmd-f"])]),
    // Command-E shows what changed as well, the key that agent apps give a review of the changes; Option-Command-C stays the first chord.
    row("focus-changes", tr_const!("Show what changed"), Group::GoTo, || Box::new(FocusChanges), &[at(WORKSPACE, &["alt-cmd-c", "cmd-e"])]),
    // Option-Command-. opens the list of branches that the chip of the Changes panel opens: the panel is shown first, so the key works wherever the keyboard is.
    row("open-branch-picker", tr_const!("Open the branch picker"), Group::GoTo, || Box::new(OpenBranchPicker), &[at(WORKSPACE, &["alt-cmd-."])]),
    // Control-G opens the bar that asks for a line of the file that is looked at; the viewer is the only place that has lines to go to, so the key is of its own context.
    row("go-to-line", tr_const!("Go to line"), Group::GoTo, || Box::new(GoToLine), &[at(PEEK_CONTEXT, &["ctrl-g"])]),
    Row { rebindable: false, ..row("context-menu", tr_const!("Open the context menu"), Group::App, || Box::new(ContextMenu), &[at(WORKSPACE, &["shift-f10", "menu"])]) },
    // Shift-Command-' shows the pictures of the Thread in front side by side in one sheet, the newest first (`chat_ui/gallery.rs`): a picture that scrolled out of sight is a press from view.
    row("open-gallery", tr_const!("Show the pictures of this Thread"), Group::App, || Box::new(OpenGallery), &[at(WORKSPACE, &["cmd-shift-'"])]),
    // Float pane (Tern's picture in picture key): the pane pops out of the split as a float, and the same key puts a float back (the palette and the menus say `Dock pane` then).
    // Option-Command-Return floats a pane as well, the key that a terminal app gives a pane over the layout; Control-Command-P stays the first chord.
    row("pop-out-pane", tr_const!("Float pane"), Group::Panes, || Box::new(PopOutPane), &[at(WORKSPACE, &["ctrl-cmd-p", "alt-cmd-enter"])]),
    // The head's switch between a Thread and the agent's own screen, as a key (`build133` t5): `⌃⌘T`, T for Thread and Terminal, beside `⌥⌘T` (New
    // Terminal) and `⌃⌘P` (Float pane). Nothing in this table or in `old_keys.txt` has it, a chord with ⌘ in it costs a program in a pane nothing
    // (`edit::care`), and every layout of `layout_fixtures_tests` types it as it is written. It does what the head's button does for the pane that has
    // the keyboard, and nothing in a pane that has no other form.
    row("switch-form", tr_const!("Switch Thread and Terminal"), Group::Panes, || Box::new(SwitchForm), &[at(WORKSPACE, &["ctrl-cmd-t"])]),
    row("ask-on-the-side", tr_const!("Ask on the side"), Group::GoTo, || Box::new(AskOnTheSide), &[at(WORKSPACE, &["cmd-;"])]),
    // The walk of a review: `⌥⌘V` opens the next file of the Changes list that is not viewed (V for viewed, beside C for Changes). The way back, `Previous file`
    // (b3595), has no key written here (its row is the one made for the palette's command, `commands.rs`, with no chord until a person gives it one): the key that would
    // pair with this one, `⌥⇧⌘V`, is the Mac's Paste and Match Style.
    row("next-unviewed-file", tr_const!("Next unviewed file"), Group::GoTo, || Box::new(NextUnviewed), &[at(WORKSPACE, &["alt-cmd-v"])]),
    row("tab-1", tr_const!("Go to tab 1"), Group::Tabs, || Box::new(SelectTab(0)), &[at(WORKSPACE, &["cmd-1"])]),
    row("tab-2", tr_const!("Go to tab 2"), Group::Tabs, || Box::new(SelectTab(1)), &[at(WORKSPACE, &["cmd-2"])]),
    row("tab-3", tr_const!("Go to tab 3"), Group::Tabs, || Box::new(SelectTab(2)), &[at(WORKSPACE, &["cmd-3"])]),
    row("tab-4", tr_const!("Go to tab 4"), Group::Tabs, || Box::new(SelectTab(3)), &[at(WORKSPACE, &["cmd-4"])]),
    row("tab-5", tr_const!("Go to tab 5"), Group::Tabs, || Box::new(SelectTab(4)), &[at(WORKSPACE, &["cmd-5"])]),
    row("tab-6", tr_const!("Go to tab 6"), Group::Tabs, || Box::new(SelectTab(5)), &[at(WORKSPACE, &["cmd-6"])]),
    row("tab-7", tr_const!("Go to tab 7"), Group::Tabs, || Box::new(SelectTab(6)), &[at(WORKSPACE, &["cmd-7"])]),
    row("tab-8", tr_const!("Go to tab 8"), Group::Tabs, || Box::new(SelectTab(7)), &[at(WORKSPACE, &["cmd-8"])]),
    row("tab-9", tr_const!("Go to tab 9"), Group::Tabs, || Box::new(SelectTab(8)), &[at(WORKSPACE, &["cmd-9"])]),
    // Back and Forward over the places the person has been in, tabs and files, as a browser's pages (`workspace/nav_history.rs`, `build99`). `⌘[`
    // and `⌘]` stay Previous and Next pane (the owner's own keys of old), so these two take the same keys with Option.
    row("go-back", tr_const!("Back"), Group::GoTo, || Box::new(GoBack), &[at(WORKSPACE, &["alt-cmd-["])]),
    row("go-forward", tr_const!("Forward"), Group::GoTo, || Box::new(GoForward), &[at(WORKSPACE, &["alt-cmd-]"])]),
    // F6 moves the keyboard between the areas of the window, left to right: the list of the tabs, the Sessions, the panes, the files
    // (`workspace/focus_areas.rs`, `build99`). A program in a terminal owns F6 (htop, mc), so there the keys are the same with Option and the plain
    // ones are released to the program (`F6_STAYS_IN`).
    row("focus-next-area", tr_const!("Move focus to the next area"), Group::GoTo, || Box::new(FocusNextArea), &[at(WORKSPACE, &["f6"]), at(TERMINAL, &["alt-f6"])]),
    row("focus-previous-area", tr_const!("Move focus to the previous area"), Group::GoTo, || Box::new(FocusPreviousArea), &[at(WORKSPACE, &["shift-f6"]), at(TERMINAL, &["alt-shift-f6"])]),
    // Command-Z for seven seconds after a press of Archive in the Sessions list (b3724): the newest archive still in the fold is taken back, and a press that
    // no archive waits for goes on to the pane or the field that has the keyboard (`Workspace::on_undo_archive`). The field of a Thread and every other field
    // keep their own Command-Z, which is bound in a context deeper than the window's.
    row("undo-archive", tr_const!("Undo the last archive"), Group::App, || Box::new(UndoArchive), &[at(WORKSPACE, &["cmd-z"])]),
    // Shift-Command-Z straight after an undo (b3604): the archive that was taken back last is put away again, and a press of Archive in between empties what can be redone
    // (`Workspace::on_redo_archive`). Where nothing waits for it the key goes on to the pane or the field that has the keyboard; the field keeps its own Redo, bound in a deeper context.
    row("redo-archive", tr_const!("Redo the last archive"), Group::App, || Box::new(RedoArchive), &[at(WORKSPACE, &["cmd-shift-z"])]),
    // The files that the screen of the Terminal in front names, in the system's Quick Look panel (`quicklook.rs`, b3544); the same key again puts the panel away.
    row("quick-look", tr_const!("Quick Look the links on the screen"), Group::GoTo, || Box::new(QuickLook), &[at(WORKSPACE, &["cmd-y"])]),
    // The links that the screen of the Terminal in front shows, as a list to open one from (`links/screen.rs`, b3628). Cursor's chord for it, Shift-Command-O, is `Go to a tab` here, and its
    // Shift-Command-G is `Find previous`, so the list takes Shift-Command-H. It is a list: its key is heard with the palette open and takes the palette's place, as the other lists' keys do.
    Row { quiet: false, ..row("open-screen-link", tr_const!("Open a link on the screen"), Group::GoTo, || Box::new(OpenScreenLink), &[at(WORKSPACE, &["cmd-shift-h"])]) },
    // The session of the pane that has the keyboard, into the fold at the foot of the Sessions list (`workspace/card/session_rows.rs`, b3700); `Unarchive session` is a line of the palette alone.
    // The key is the Thread's: Copy mode has the same chord in the Terminal, and a pane is either one or the other, so the two are bound where they cannot both hold the keyboard (the
    // Workspace would make `edit::clashes` tell every person that the two keys clash); in a Terminal pane the palette's line does it.
    row("archive-session", tr_const!("Archive session"), Group::GoTo, || Box::new(ArchiveSession), &[at(CHAT, &["cmd-shift-e"])]),
    // The update that waits is installed as soon as no agent of the window is at work (`workspace/update_window.rs`, b3538; Rex's `client.update.accept_when_idle` is the same chord).
    row("install-update-when-idle", tr_const!("Install update when idle"), Group::App, || Box::new(InstallUpdateWhenIdle), &[at(WORKSPACE, &["alt-cmd-shift-u"])]),
    // The panes that had the keyboard, newest first (`workspace/pane_trail.rs`): Go to recent pane toggles between the last two, Focus back walks further for each press; each in the window
    // and in the tab. Rex's export names the four commands and gives no chords, so these are four that are free, Control-Command with R for "recent" and B for "back" and Shift for the tab.
    row("go-to-recent-pane", tr_const!("Go to recent pane"), Group::Panes, || Box::new(GoToRecentPane), &[at(WORKSPACE, &["ctrl-cmd-r"])]),
    row("go-to-recent-pane-in-tab", tr_const!("Go to recent pane in tab"), Group::Panes, || Box::new(GoToRecentPaneInTab), &[at(WORKSPACE, &["ctrl-cmd-shift-r"])]),
    row("focus-back-in-window", tr_const!("Focus back in window"), Group::Panes, || Box::new(FocusBackInWindow), &[at(WORKSPACE, &["ctrl-cmd-b"])]),
    row("focus-back-in-tab", tr_const!("Focus back in tab"), Group::Panes, || Box::new(FocusBackInTab), &[at(WORKSPACE, &["ctrl-cmd-shift-b"])]),
    // Cursor's key for the list of its keys: Control-Shift-/ (`keybindingHelp`), free here. It is not quiet: pressed while the palette is open, it puts the page of the keys in the palette's place.
    Row { quiet: false, ..row("show-keyboard-shortcuts", tr_const!("Show keyboard shortcuts"), Group::App, || Box::new(ShowKeyboardShortcuts), &[at(ANY, &["ctrl-shift-/"])]) },
    // Mark as unread (`workspace/unread_marks.rs`, his b4146): the pane that has the keyboard, whatever it is, rings as an unread one. Option-Command-U was free in this table, and it sits with the
    // other Option-Command letters of the tabs (Pin tab's P, New Terminal's T).
    row("mark-as-unread", tr_const!("Mark as unread"), Group::Tabs, || Box::new(MarkAsUnread), &[at(WORKSPACE, &["alt-cmd-u"])]),
];

/// The contexts that keep Tab for themselves: the window root binds Tab and Shift-Tab to move the focus, and a terminal needs them as plain keys,
/// the quick-entry bar keeps Tab for its list of targets, a chat with a permission waiting keeps it for the card (`ask_dock.rs`), and the picker over a Thread (omp's sessions and models) keeps it for
/// the other view of its list (`chat_ui/omp_sheets/view.rs`), and the card of a side keeps it for its two stops, the field and the close button (the
/// root would take the keyboard out of the card to the stops behind it, `chat_ui/side`); the palette's own Tab moves in its list. These are rules
/// and not commands: nobody gives them to a command, and the page does not show them.
pub const TAB_STAYS_IN: [&str; 6] = [TERMINAL, "Palette", "QuickEntry", "Permit", "PickerSheet", "SideCard"];

/// The contexts that keep F6 for the program in them: a terminal's program owns it (htop, mc), so the keys of the areas that are plain F6 are
/// released there and the ones with Option are its keys of the areas. Like `TAB_STAYS_IN`, a rule and not a command.
pub const F6_STAYS_IN: [&str; 1] = [TERMINAL];

/// The contexts that keep F4 for the program in them, as they keep F6: a program in a terminal owns it (mc edits a file with it, htop filters with it), so the plain keys of the
/// results of the search are released there. Like `TAB_STAYS_IN`, a rule and not a command.
pub const F4_STAYS_IN: [&str; 1] = [TERMINAL];

/// The contexts that keep Control-C on a PC for the pane: the component library binds it to Copy in the window root, and the pane's own listener of Copy takes the action and ends
/// the key, so the pane never reads it (it copies what is selected and is the interrupt when nothing is, `windows::press`). Like `TAB_STAYS_IN`, a rule and not a command.
pub const CONTROL_C_STAYS_IN: [&str; 1] = [TERMINAL];

/// The contexts of a menu that is open over the panes, where the keys that change the window are quiet as they are behind the palette (b4778): the library's drop-down (the mode's chip and every other chip of
/// the foot line open one) and the model's first menu, with the block of its levels inside it, which is the same context. A menu has the keyboard while it is open, so a Next tab or a Close pane that is pressed
/// there would change the window behind it, out of sight of the person who is choosing in the menu. Like `TAB_STAYS_IN`, a rule and not a command.
pub const MENUS_ARE_QUIET_IN: [&str; 1] = ["PopupMenu"];

/// Every row there is: the ones written above, then one for each command of the palette that has none (`commands.rs`), so that a key can be given to any command.
/// What shows or changes the keys of the commands asks this, and what pins what is written here asks `ROWS`.
pub fn all() -> &'static [Row] {
    static ALL: LazyLock<Vec<Row>> = LazyLock::new(|| ROWS.iter().cloned().chain(super::commands::rows()).collect());
    &ALL
}

/// The row with this id.
pub fn row_of(id: &str) -> Option<&'static Row> {
    all().iter().find(|row| row.id == id)
}

impl Row {
    /// The action that a key of this row sends: the row's own, or the run of the command that it was made for.
    pub fn action(&self) -> Box<dyn Action> {
        match self.command {
            Some(command) => Box::new(RunCommand(command)),
            None => (self.make)(),
        }
    }

    /// What the Keyboard page calls the command: its words, said the way the system says them (`os_words`: the command that ends the application is Quit on a
    /// Mac and Exit on Windows), in the language of the window. The page draws what is given here as it is, so the words are asked for here.
    pub fn title(&self) -> &'static str {
        tr!(crate::os_words::title_of(self.id, self.words))
    }

    /// The contexts the command has chords in.
    pub fn contexts(&self) -> impl Iterator<Item = &'static str> + '_ {
        self.binds.iter().map(|bind| bind.context)
    }

    /// The chords it has before a person says otherwise, as the page shows them: the ones it has in its home context (`cmd-k` is the palette's
    /// key in a Thread and in the palette itself too, and the page does not list that). On a PC they are the ones that the window binds there
    /// (`windows.rs`), so that what the palette, the menus and the page say is what a press does.
    pub fn default_chords(&self) -> &'static [&'static str] {
        self.default_chords_as(super::windows::windows_keys())
    }

    /// `default_chords` for a window of a PC (`pc`) or not: the system is a parameter so that one test says both.
    pub(super) fn default_chords_as(&self, pc: bool) -> &'static [&'static str] {
        if pc { super::windows::home_chords(self.id) } else { self.binds.first().map_or(&[], |bind| bind.chords) }
    }
}

#[cfg(test)]
mod language_tests;
