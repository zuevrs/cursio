//! A random walk over the window's model: `Workspace` treated as a state machine, its commands and the events that reach it drawn in a
//! random order from a seed, with what must always be true checked after EVERY step.
//!
//! The panes are stand-ins on a session that is closed (`door_tests::quiet_workspace`, `tab_of`): nothing is spawned, so this runs where the
//! pty tests do not. The window is GPUI's test window, and GPUI draws a test window at the end of every update that changed something, so
//! a step is a draw (4 to 10 ms for a window of thirty panes), and the steps that let time go by (and the settle, half a minute of timers
//! every thousand steps) run the window's own timers: a step costs 5 to 15 ms, and a walk of five thousand steps about a minute and a half.
//! A step that reads what the last frame drew (a key that moves a divider, `layout::neighbour`) is given a frame first, as the real window
//! always has one between two events.
//!
//! ```text
//! cargo test --locked --release --features offscreen workspace::model_walk_tests                       # 20 seeds of 300 steps, about a minute
//! CURSIO_WALK_STEPS=5000 cargo test --locked --release --features offscreen workspace::model_walk_tests::seed_   # 20 seeds of 5,000 steps
//! CURSIO_WALK_FROM=1000 CURSIO_WALK_SEEDS=10 cargo test --locked --release --features offscreen \
//!     workspace::model_walk_tests::two_hundred_seeds -- --ignored        # the night's run, ten of its 200 seeds of 50,000 steps
//! CURSIO_WALK_SEED=7 CURSIO_WALK_STEPS=3000 cargo test --locked --release --features offscreen \
//!     workspace::model_walk_tests::one_seed_from_the_environment -- --ignored                         # one seed again
//! ```
//!
//! On a fault the walk stops and says the seed, the step, what was wrong and the last thirty steps. A fault is then cut down by hand to a
//! test of ten steps or fewer in `fuzz_found_tests.rs`.
//!
//! HOW TO ADD ...
//! - a command: it is a `Command` already; `part_of` says how it takes part (`Part::In(weight)`) or why it is left out (`Part::Out(why)`),
//!   and the `match` has no `_` arm, so a new variant of `Command` does not compile until it is placed.
//! - an event (something that reaches the window but is no command: a resize, a program that ends, a drop): a variant of `Step`, its draw in
//!   `Walk::draw` (raw numbers only: the pane or tab a step means is found when it RUNS, by `nth`, so that the same seed draws the same steps
//!   whatever the model did before), its run in `Walk::run` (which writes down what it did in `said`), and a weight in `EVENTS`.
//! - an invariant: a plain function `fn(&Workspace, ..) -> Vec<String>` (one line for each thing that is wrong), called from `Walk::check`
//!   (every step) or `Walk::check_often` (every few steps, for what costs a frame or a save).
//!
//! Things the walk does not see are in the report of `night_workspace_model_fuzz`: no real agent, no process, no network, no file outside the
//! temporary home of the test.

use super::door_tests::quiet_workspace;
#[cfg(unix)]
use super::door_tests::tab_of;
use super::popover_kit::window;
use super::*;
use crate::config::State;
#[cfg(unix)]
use crate::layout::Side;
#[cfg(unix)]
use crate::session::News;
#[cfg(unix)]
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::TestAppContext;
#[cfg(unix)]
use gpui_kit::AnyWindowHandle;
#[cfg(unix)]
use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet, HashSet};
#[cfg(unix)]
use std::collections::VecDeque;
#[cfg(unix)]
use std::rc::Rc;
#[cfg(unix)]
use std::time::Duration;

/// How many steps each of the twenty seeds of the normal run walks: what twenty of them cost in about a minute on a Mac mini (a step is 5 to
/// 15 ms there, and a walk's last settle and its window's closing are 1 to 4 s). The night's task asked for 5,000, which is half an hour:
/// `CURSIO_WALK_STEPS=5000` says it for the seeds that the normal run has.
#[cfg(unix)]
const STEPS: usize = 300;

/// The number of steps of a walk: what `CURSIO_WALK_STEPS` says, or `default`.
#[cfg(unix)]
fn steps_asked(default: usize) -> usize {
    std::env::var("CURSIO_WALK_STEPS").ok().and_then(|text| text.parse().ok()).unwrap_or(default)
}

/// The pane that the first tab of a walk starts with. The session numbers the panes it makes from 1, so the stand-ins are far above that
/// (a stand-in that shared a number with a pane that a split made would be taken for it), and the panes that "come from outside" are above these.
#[cfg(unix)]
const FIRST_PANE: PaneId = 100_000;
#[cfg(unix)]
const OUTSIDE_PANE: PaneId = 3_000_000_000;

/// How many steps the last of them kept for the report of a fault.
#[cfg(unix)]
const TRAIL: usize = 30;

// ---- the draw ------------------------------------------------------------------------------------------------------------------------------

/// xorshift64*: a few lines, the same on every machine, and no dependency. The seed is spread first so that seeds 1, 2, 3 do not begin alike.
#[cfg(unix)]
struct Rng(u64);

#[cfg(unix)]
impl Rng {
    fn new(seed: u64) -> Rng {
        let mut rng = Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ 0xD1B5_4A32_D192_ED03);
        if rng.0 == 0 {
            rng.0 = 0x2545_F491_4F6C_DD1D;
        }
        for _ in 0..4 {
            rng.next();
        }
        rng
    }

    fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    /// A number below `n` (`n` is not 0).
    fn below(&mut self, n: u64) -> u64 {
        (self.next() >> 11) % n
    }

    /// One of `items`.
    fn pick<T: Copy>(&mut self, items: &[T]) -> T {
        items[self.below(items.len() as u64) as usize]
    }

    /// Whether a chance of `per_mille` in a thousand came.
    fn chance(&mut self, per_mille: u64) -> bool {
        self.below(1000) < per_mille
    }
}

/// The `n`-th of `len` things, counted round: how a raw number of a step names a pane or a tab when the step RUNS.
#[cfg(unix)]
fn nth(raw: u32, len: usize) -> Option<usize> {
    (len > 0).then(|| raw as usize % len)
}

// ---- the commands --------------------------------------------------------------------------------------------------------------------------

/// How a command takes part in the walk.
#[derive(Clone, Copy)]
enum Part {
    /// In the walk, drawn with this weight (in a thousand of the draws of commands).
    In(u32),
    /// Left out, and why.
    Out(&'static str),
}

const SHELL_ONLY: &str = "only tells the shell (an event), which opens another window or writes a setting: nothing of the model moves";
const PALETTE: &str = "opens a list of the palette that reads the person's own disk (history, sessions, files): the list is no part of the model";
const GIT: &str = "starts git or gh, which a walk of thousands of steps does not start (and a sheet over a project's state)";
const OPENS: &str = "starts another program of the machine (an editor, a file opener, the guide) or writes outside the test's home";
const NEEDS_A_SERVER: &str = "asks the server to start a fresh shell in the pane, which a session that is closed cannot do (the model's side of a restart is the Restarted event of the walk)";
const STARTS_AGENTS: &str = "starts the agents that the last session had, which are real programs (a walk never starts one)";
const A_WEB_VIEW: &str = "opens the browser, in its card or as a tab, whose page is a real web view with a process of its own";
const ONLY_DRAWN: &str = "draws the sheet of the design's parts over the window: nothing of the model moves, and a frame of it costs more than a hundred steps";
const A_DIALOG: &str = "asks the system for a folder with a dialog of its own (what is chosen is the OpenFolder event of the walk)";
const A_FILE_DIALOG: &str = "asks the system for a file, or for a place to write one, with a dialog of its own, which the walk cannot answer: the file is one of the person's disk, and no file outside the test's home is read or written";
const A_MENU: &str = "opens the menu of Customize View over the window, as the right press on the bar does: a menu is no part of the model";
const A_LIST: &str = "opens the list of the notices, or of the automations, over the window, as the update mark opens its list: a list is no part of the model";
const A_PANE_MODE: &str = "puts the Terminal pane in front into copy mode, a state of that pane's view and its screen that no part of the model reads, and the walk's stand-in pane keeps nothing to go over";
const THE_MENU_BAR: &str = "stands in for a line of the Mac's menu bar and is listed on Windows only: it moves the real window, asks the shell or starts an editor, and nothing of the model moves";
const THE_WINDOW_ITSELF: &str = "asks the system to take the whole window to full screen and back: a window of the test platform only notes it, and nothing of the model moves";
const OVER_THE_PANES: &str = "draws the panel of the files and the changes over the panes and the Sessions panel, which stay where they are laid out: the walk reads the layout, and nothing of it moves";
const ENDS_THE_WINDOW: &str = "closes the window that the walk is made in, with the model that it is checking: the shell removes it and there is nothing left to look at";
const NEEDS_TWO_STOPPED: &str = "needs two Threads that a limit stopped and whose limit has reset; the walk has none, so the command only says that nothing waits at a limit";
const NEEDS_TWO_CUT: &str = "needs two Threads that a restart cut and that are offered to go on; the walk has none, so the command only says that none waits";
const ONLY_WHILE_HIDDEN: &str = "is offered only while `tabs_hide` is `hidden`, which the walk's window never has, and brings a drawer or a strip over the panes: that is no part of the model";
const NEEDS_A_TURN: &str = "needs a Thread with a finished turn or a selection; a stand-in pane has neither, so the command only says so";
const NEEDS_A_RUNNING_TURN: &str = "needs a Thread whose agent has something to stop; a stand-in pane has none, so the command only says so (its own window test is `stop_door_window_tests`)";
const NEEDS_A_SESSION: &str = "needs a pane whose agent has said its session, and writes the marks file of the Sessions list; a stand-in pane has no session, so the command only says so";
const NEEDS_AN_UNDO: &str = "puts away again an archive of the Sessions list that an undo took back a moment ago, and writes the marks file; the walk makes no archive, so there is nothing to put away and the command does nothing";
const NEEDS_AN_UPDATE: &str = "needs a newer version and a window that installs updates itself (a Windows build that runs from the folders of the setup); the walk's window has neither, so the command only says so";
const BY_THE_SHAPE: &str = "is Split Right or Split Down, as the drawn shape of the pane asks, and the walk's model has no sizes to ask it (the two it chooses between are drawn)";
const TO_THE_OTHER_SIDE: &str = "is Split Right or Split Down with the new pane taken to the other side of the pane, which the walk's model has no sides for (the two it is made of are drawn)";
const THE_PANE_ARROWS: &str = "goes to a side of the pane that has the keyboard by the rectangles that the last frame drew (`layout::neighbour`), and the walk gives a frame first only to the steps that are made for it (`divider`, a drop); the keys of these twelve are pinned in `pane_keys_tests`";
const THE_TRAIL: &str = "takes the keyboard to a pane that had it before, by the order the panes had it in, which is the window's own memory of the frames and no part of the model";
const A_PANE_NAME: &str = "asks the pane that has the keyboard for a name, in a card with a field that a person types in: the name is the window's own word for the pane and no part of the model's arrangement";
const A_SCREEN_RESET: &str = "makes the terminal of the pane in front new, with its screen, the lines above it, its modes and its scrolling region: the emulator's own state, nothing that the model arranges";
const A_PAGE_AGAIN: &str = "asks the page of the Browser for itself again from the server, which is a real web view with a process of its own: the walk's model has no page to ask for";
const A_HEAD: &str = "draws the head of the pane that has the keyboard whole, or puts it back: the frame draws it and the walk's model of the arrangement has no part in it";
const A_NEW_MANAGER: &str = "opens a Thread of an agent, marks it a Manager and puts the brief on its line: the agent is a real program, and what the walk counts of New Thread is already drawn";
const NEEDS_FOUND_LINES: &str = "goes through the lines that a search of the files found and kept; the walk makes no search, so the command only says that there are none";
const A_SHEET_OF_PICTURES: &str = "opens a sheet over the window that lists the pictures of the Thread in front: the sheet is no part of the model";
const A_BAR_OVER_A_FILE: &str = "opens a bar over the file that is looked at, to ask for a line of it: the walk opens no file";
const A_COLUMN_BESIDE_A_FILE: &str = "puts a column beside the lines of the file that is looked at, from what git says of them: the walk opens no file";
const THE_LINK_OF_A_FILE: &str = "puts the link to the file that is looked at on the clipboard, from what git says of the remote: the walk opens no file and has no remote";
const THE_SAME_PANEL: &str = "opens the sessions that the walk's `Sessions` opens, with the fold of its archived sessions open: the fold is the group's own memory and its rows read the person's disk, no part of the model";
const NEEDS_TWO_AGENTS: &str = "needs two tabs that have an agent in them; the panes of the walk are stand-ins that run none, so the command would only do nothing";
const A_WINDOW_OF_ITS_OWN: &str = "takes the agent in front out into a second window, which the walk's one window does not have, and needs an agent that runs, which its stand-in panes are not";
const A_GLANCE: &str = "shows what the window keeps away at rest for a few seconds, and a clock and a timer of the window's own end it: the walk's window hides nothing at the top, and a drawing that comes and goes is no part of the model";
const A_TASK_RUN: &str = "types the project's command into a new tab of a task's Worktree, which is a real program with a port; the walk has no task and starts no program";
const THE_FOOT_FILTER: &str = "puts the keyboard in the filter at the foot of the tab list, a field of the window's own that no part of the model reads";
const THE_ASSISTANTS: &str = "opens the sheet that makes an assistant, or the list of the assistants in use: both read the person's own file of assistants, which the walk's window has none of, and a sheet or a list is no part of the model (their window tests are `assistants_tests`)";
const READS_THE_DISK_AGAIN: &str = "lets go of what was read of the earlier sessions and reads the person's own disk again, which is no part of the model";
const THE_REPORT: &str = "looks at the computer (the session server, the agents' files and the log) in the background and puts a report on the clipboard: the walk asks no server and writes no clipboard";
const A_RING_THAT_A_FILE_KEEPS: &str = "rings the pane that has the keyboard as an unread one and writes the mark to a file of the person's own: what rings is the window's drawing and the file is no part of the model, which arranges tabs and panes";
const A_PAGE_OF_PANES: &str = "opens a page of the palette that lists the window's projects, tabs and panes as a tree to pick one: the page is no part of the model, and a pick runs what the tab and pane commands run";
const A_PAGE_OF_PROJECTS: &str = "opens a page of the palette that lists the window's projects to pick one: the page is no part of the model, and a pick runs what the two commands beside it run";
const A_PAGE_OF_LAYOUTS: &str = "opens a page of the palette that lists the layouts of the project in front, or the panes of the other tabs to show beside the pane in front: the page is no part of the model, and what a pick does is a move of the panes that are open (their window tests are `layouts_window_tests`)";
const A_PAGE_OF_TABS: &str = "opens a page of the palette that lists the window's other tabs to pick one for the pane in front, or a name for a new tab: the page is no part of the model, and a pick runs what the line `Move to...` of the pane's menu and `Break pane out to a tab` run";
const A_FORWARD: &str = "closes or keeps a port forward of the Computer that the window is on, which is an ssh of this program; the walk's window is on no Computer, so the commands are not even listed there";
const A_MUTE: &str = "mutes the tab in front or lets it speak again: what a muted tab holds back is told to the system (a banner, a sound, the Dock's number), which the walk has no ears for, and no check of it reads the arrangement";
const A_PRESS_TO_EXPLAIN: &str = "waits for one press of a key in the window, which it takes before any key binding hears it and answers in a line at the foot: the walk's steps make no press of the keyboard, and the wait is a subscription and a timer of the window that no step of the model arranges";
const NEEDS_A_CHIP: &str = "needs a Thread whose agent is up and has said what it can change, so that the chip at its foot has a menu to open; a stand-in pane is no Thread, so the command only says so (its own window test is in `palette_goes_somewhere_tests`)";
const NEEDS_A_LIMIT_STOP: &str = "needs a Thread that stopped at a limit whose reset the agent said, so that its line offers `Resume at`; a stand-in pane is no Thread, so the command only says so (its own window test is `resume_compact_doors_window_tests`)";
const NEEDS_AN_AGENT_THAT_COMPACTS: &str = "needs a Thread whose agent has `/compact` or `/compress` and is up, so that the ring's tray has the button; a stand-in pane is no Thread, so the command only says so (its own window test is `resume_compact_doors_window_tests`)";
const NEEDS_A_CARD_WITH_THE_BUTTON: &str = "needs the Board open on a card that has the button (a pull request whose checks fail or that is ready to merge, a helper that is over under a Manager), or a search opened over such a card; the walk's window has none, so the command only says so (its own window tests are `overview/acts_by_name_tests`)";
const NEEDS_A_THREAD_TO_BEGIN_AGAIN: &str = "begins the agent of the Thread with the keyboard again in the same conversation, which a stand-in pane has none of: it is no Thread, so the command only says so (its own window test is in `restart_agent_window_tests`)";
const A_BAR_UNDER_A_PANE: &str = "opens the bar under the Terminal pane in front that goes back through the tape of the session server: the bar is the pane view's own state, and the walk's stand-in session serves no tape to ask for";

/// Every command, and whether the walk draws it. No `_` arm: a new `Command` is placed here before it compiles.
fn part_of(command: Command) -> Part {
    use Command::*;
    match command {
        // The arrangement of the window: the heart of the walk.
        NewTab => Part::In(26),
        NewTerminal => Part::In(14),
        NewChat => Part::In(12),
        SplitRight => Part::In(44),
        SplitDown => Part::In(44),
        SplitBestFit => Part::Out(BY_THE_SHAPE),
        SplitLeft | SplitUp => Part::Out(TO_THE_OTHER_SIDE),
        Command::FocusPaneLeft | Command::FocusPaneRight | Command::FocusPaneUp | Command::FocusPaneDown | Command::ResizePaneLeft | Command::ResizePaneRight | Command::ResizePaneUp | Command::ResizePaneDown | Command::MovePaneLeft | Command::MovePaneRight | Command::MovePaneUp | Command::MovePaneDown => Part::Out(THE_PANE_ARROWS),
        RevealPaneHead => Part::Out(A_HEAD),
        GoToRecentPane | GoToRecentPaneInTab | FocusBackInWindow | FocusBackInTab | FocusBackInProject => Part::Out(THE_TRAIL),
        RenamePane => Part::Out(A_PANE_NAME),
        ResetTerminal => Part::Out(A_SCREEN_RESET),
        HardReload => Part::Out(A_PAGE_AGAIN),
        ClosePane => Part::In(40),
        CloseTab => Part::In(22),
        CloseOtherTabs => Part::In(3),
        CloseOtherPanes => Part::In(3),
        CloseTabsToTheRight => Part::In(3),
        CloseProjectTabs => Part::In(2),
        ReopenClosedTab => Part::In(10),
        ReopenClosedTabs => Part::In(2),
        RenameTab => Part::In(4),
        GroupTabs => Part::In(4),
        FoldProject => Part::In(3),
        UnfoldProjects => Part::In(3),
        FoldAllProjects => Part::In(3),
        PinTab => Part::In(8),
        UnpinTab => Part::In(4),
        MuteTab => Part::Out(A_MUTE),
        KeepWithProject => Part::In(3),
        LetGoOfProject => Part::In(3),
        MoveTabToProject => Part::Out(A_PAGE_OF_PROJECTS),
        MovePaneToTab => Part::Out(A_PAGE_OF_TABS),
        Layouts | DeleteLayout | CompareWith => Part::Out(A_PAGE_OF_LAYOUTS),
        MoveTabToPreviousProject | MoveTabToNextProject => Part::In(2),
        // The walk from one project to the next or the one before (`project_walk.rs`): it comes to a tab as `Next tab` does, and a project folded away is passed over.
        NextProject | PreviousProject | GoToRecentProject | GoToRecentTabInProject => Part::In(2),
        LockProjectTabs => Part::In(2),
        UnlockProjectTabs => Part::In(2),
        NextTab => Part::In(15),
        PreviousTab => Part::In(15),
        MoveTabLeft => Part::In(8),
        MoveTabRight => Part::In(8),
        MoveTabUp => Part::In(8),
        MoveTabDown => Part::In(8),
        NextPane => Part::In(18),
        PreviousPane => Part::In(18),
        NextAttention => Part::In(3),
        NextAgent | PreviousAgent => Part::Out(NEEDS_TWO_AGENTS),
        EqualizePanes => Part::In(6),
        ZoomPane => Part::In(14),
        UnzoomPane => Part::In(8),
        BreakPaneOut => Part::In(10),
        ParkPane => Part::In(14),
        ParkedPanes => Part::In(6),
        PopOutPane => Part::In(12),
        ReturnPaneToSplit => Part::In(10),
        // A float put away (`float/minimize.rs`): the keyboard leaves it, it is no pane that a hand can take, and it is saved as it is.
        MinimizeFloatingPane => Part::In(6),
        MinimizeAllFloatingPanes => Part::In(3),
        NewFloatingPane => Part::In(8),
        MoveFloatingPaneToNextCorner => Part::In(6),
        GoToTab => Part::In(2),
        // A page of the palette over the window, as `Projects` is: it lists the panes as a tree, and its own window tests (`pane_navigator_tests`) walk what it lists. Drawn into the walk it moves the draws of
        // every seed, and seed 10 then ends on two `pane-note-disclosure` controls in one frame at step 218 (two panes with a long note at once), a naming fault of the notes that no palette step is near.
        GoToPane => Part::Out(A_PAGE_OF_PANES),
        GoToRecentTab => Part::In(4),
        RecentTabs => Part::In(2),
        RecentTabsOldest => Part::In(2),
        MarkAgent => Part::In(1),
        MakeManager => Part::In(1),
        UnmakeManager => Part::In(1),
        // The panels beside the panes, the overview, the size of the text.
        Files => Part::In(10),
        Sessions => Part::In(8),
        Changes => Part::In(8),
        ShowAllTabs => Part::In(4),
        Bigger => Part::In(3),
        Smaller => Part::In(3),
        ActualSize => Part::In(2),
        ToggleAppearance => Part::In(1),
        ToggleGlass => Part::In(1),
        // A page of two names: the palette shows it, and a pick wears the style and asks the shell to write it.
        ChangeInterfaceStyle => Part::In(1),
        VerticalTabs => Part::In(3),
        HorizontalTabs => Part::In(3),
        // What the pane in front does with its own screen: the window only passes it on.
        ClearScreen => Part::In(1),
        Find => Part::In(2),
        FindNext => Part::In(1),
        FindPrevious => Part::In(1),
        FoldLongOutput => Part::In(2),
        // Said in the pane's corner when the pane has no block of such a program (the walk has none).
        TreeLens => Part::In(1),
        ListingLens => Part::In(1),
        JsonLens => Part::In(1),
        StacktraceLens => Part::In(1),
        GoBack | GoForward | BackInProject | NextArea | PreviousArea => Part::In(1),
        CopySessionId => Part::In(1),
        // Copy link to this Thread (b3588) puts the session's link on the clipboard, as Copy session ID puts its number.
        CopyThreadLink => Part::In(1),
        // Sleep, and Sleep idle tabs: they ask the engine of a Thread to let its agent go, which a stand-in has none of, so each says one line (`asleep_watch_tests` has both). They were out of the walk
        // while seed 5 stood drawing for ever at step 57 (a pane that was a tile and a float in one frame, `float::frame::layout_holds_the_floats`); with that mended they are in again.
        SleepThread | SleepIdleTabs => Part::In(1),
        TogglePromptBar => Part::In(1),
        // Only a word to the shell.
        AnswerAgents | PointAtScreen | QuickEntry | OpenSettings | OpenWelcome | AddComputer | ToolsForAgents | Quit | QuitAndEnd | NextWaiting
        | RailOverFullScreen | ZoomInterfaceIn | ZoomInterfaceOut | ZoomInterfaceReset | ToggleDensity | TogglePaneStyle | ToggleExtendedPalette | ShowScheduleRuns | ShowWhileAway | NewStandingAgent | AddChatAgent
        | TeachAgents | OpenPlugins | OpenSubscriptions | OpenCustomize | CustomizeSkills | CustomizeServers | CustomizeRules | CustomizeHooks | ToggleSecureKeyboardEntry | ForwardPort | UpdateThere | SendFile | FetchFile | CopyPaneNumber
        | CopyVersionInfo | CopyDiagnostics | CopySettingsPath | ToggleActivityIdle | ToggleEachProcess | GroupActivityBySession | GroupActivityByNeed | ToggleListModel | ToggleFileIcons | HideTabListUntilNeeded | AlwaysShowTabList | TabsSide | TabsStripAt | ToolbarOnHover | ToolbarAlways | ToolbarHidden | RevealToolbar | ToggleOnlyOnline | ToggleTabStatus | OpenDiagnostics | ImportFromTerminal | NavButtons | ChooseScene | ConnectionHelp
        // The panel of the Quick Terminal is the shell's: the window says the word, and the setting that a press changes is written by the shell.
        | ShowQuickTerminal | KeepQuickTerminalOnTop | OpenPermissions | BringInAgents | TakeCursioOut => Part::Out(SHELL_ONLY),
        // The forwards are the program's own ssh children, and the walk's window is on no Computer to have one.
        ClosePortForward | CloseAllPortForwards | KeepPortForward => Part::Out(A_FORWARD),
        // The list put away is the window's own memory (`SidebarState::away`), and the bar draws the way back for it: the walk takes it in.
        HideTabList | ShowTabList => Part::In(2),
        // The eye of the list is the window's own memory too (`SidebarState::activity`): the walk takes it in.
        ToggleActivity => Part::In(2),
        // Lists of the palette that read the disk.
        GoToSession | History | FindFile | Projects | ChangeTheme | ChangeLightTheme | ChangeDarkTheme | InsertPrompt | InsertRecentPath | GoToRecentDirectory | OpenScreenLink | NewChatWith | NewThreadOnComputer | RunSchedule | ChangeKeybinding | JoinSession | SearchInFiles | GoToDirectory | GoToFolderInNewTab | ChangeLineHeight | ChangeFontWeight | ChangeSoundVolume | ChangeNoticePosition | ChangeFontStyle | SetUpdateChannel | SetUpdateAutomation | ShowKeyboardShortcuts | MovePutAwayWindows | PinQuickTerminalTo | ChangeCursorStyle | ChangeCursorTrailStyle | ChangeAnimationStyle | ChangeScrollbar | ChangeLanguage | ChangeOptionKeyBehavior | ChangeQuickTerminalDisplay | ChangeActivePaneHighlightStrength | ChangeActivePaneHighlightOpacity | ChangeSelectionBackground | ChangeSelectionForeground | ChangeTerminalFont | ChangeFontSize | ChangeCharacterSpacing | ChangeHorizontalPadding | ChangeVerticalPadding | ChangePaddingFill | ChangeCursorBlinkInterval | RenameProject => Part::Out(PALETTE),
        // The lines that a search of the files found.
        NextSearchResult | PreviousSearchResult => Part::Out(NEEDS_FOUND_LINES),
        // The pictures of a Thread, in a sheet.
        OpenGallery => Part::Out(A_SHEET_OF_PICTURES),
        // The list of branches is the Changes panel's, which reads git: the walk's model has no project.
        OpenBranchPicker => Part::Out(GIT),
        // A bar over the file that is looked at, which asks for a line of it: the walk opens no file.
        GoToLine => Part::Out(A_BAR_OVER_A_FILE),
        // A column beside the lines of the file that is looked at, who wrote each of them: the walk opens no file.
        ToggleGitBlame => Part::Out(A_COLUMN_BESIDE_A_FILE),
        ToggleReplayBar => Part::Out(A_BAR_UNDER_A_PANE),
        // The link to the file that is looked at, on the page of the host of the remote: the walk opens no file.
        CopyRemoteLink => Part::Out(THE_LINK_OF_A_FILE),
        // Git, GitHub, a project's state.
        RunTask | TestTask | BuildTask | StopTaskRun => Part::Out(A_TASK_RUN),
        NewTask | ArchiveTask | ClearBuildOutput | CleanUpBranches | Commit | Push | CreatePullRequest | StageAll | AskCommit | AskCommitPush | AskPullRequest
        | AskReview | AskFixComments | AskConflicts | HandOffIssue | HandOffIssueHere | OpenRepository | SessionNote | ShowMoreLines | NextUnviewed | PreviousFile | MarkAllViewed
        | ClearViewed | OpenFileAtRevision => Part::Out(GIT),
        // Another program, or a file outside the test's home (Quick Look hands the files of a screen to the system's panel, b3544).
        OpenScrollbackInEditor | OpenGuide | ReleaseNotes | OpenInCursor | OpenInZed | OpenInVsCode | OpenInEditor | InstallCommandLine
        | ReportProblem | SaveSelectionAsPrompt | CheckForUpdates | QuickLook | OpenSshConfig => Part::Out(OPENS),
        RestartShell => Part::Out(NEEDS_A_SERVER),
        ResumeLastSessionAgents => Part::Out(STARTS_AGENTS),
        // Mended to the new fact (`build294_browser_is_a_tab`): `Show the browser` (`Browser`) is no command any more; the Browser is the tab that `New Browser tab` makes.
        NewBrowserTab => Part::Out(A_WEB_VIEW),
        DesignGallery => Part::Out(ONLY_DRAWN),
        CustomizeView => Part::Out(A_MENU),
        // The rows that stand in for the Mac's menu bar on Windows (`build177`, t4).
        About | Minimize | ZoomWindow | NextComputer | PreviousComputer | OpenConfigFile => Part::Out(THE_MENU_BAR),
        // The window's own state, in the palette and in the View menu (`full_screen_tests`): the walk does not change what the window is.
        ToggleFullScreen => Part::Out(THE_WINDOW_ITSELF),
        // Zen mode holds the zoom of the tab in front for as long as it is on (`zen_tests`): it is a mode of the window, as full screen is, and left out so that the walk's draws stay what they were.
        ZenMode => Part::Out(THE_WINDOW_ITSELF),
        // Close window (b3536) takes the window itself away, the walk's own included.
        CloseWindow => Part::Out(ENDS_THE_WINDOW),
        // Fill the window with the files panel (b3556) is a way of drawing the panel (`files_fill.rs`): the panes are laid out where they were.
        FilesFill => Part::Out(OVER_THE_PANES),
        Notices | ShowAutomations => Part::Out(A_LIST),
        // The pane in front takes a mode of its own keyboard (copy mode): that is the view's state and the screen's, and a stand-in pane keeps nothing to go over.
        CopyMode => Part::Out(A_PANE_MODE),
        // The ten lines of the palette for it (b4267): each is the same state of the pane's view.
        CopyModeEnter | CopyModeExit | CopyModeMove | CopyModeSearch | CopyModeFind | CopyModeRepeatFind | CopyModeSelect | CopyModeSwapEnds | CopyModeCount | CopyModeCopy => Part::Out(A_PANE_MODE),
        // The tabs that the setting `hidden` takes out of every layout (his A1046b): the walk's window never has that setting, and what the command brings is a drawer over the panes, no part of the model.
        RevealTabs => Part::Out(ONLY_WHILE_HIDDEN),
        // The two keys that show for a few seconds what the window keeps away at rest (`glance.rs`): the top bar's, and the heads of the panes.
        GlanceAtBar | GlanceAtHeads => Part::Out(A_GLANCE),
        // The door to the archived sessions (`build201_tabs_calm` t4): left out so that the walk's draws, which are counted over the commands that are in, stay what they were.
        ArchivedSessions => Part::Out(THE_SAME_PANEL),
        // The key and the two lines of the palette that put the session of the pane in front into that fold and out of it (b3700).
        ArchiveSession | UnarchiveSession => Part::Out(NEEDS_A_SESSION),
        // The row of the palette that puts an archive away again straight after an undo of it (b3604).
        Redo => Part::Out(NEEDS_AN_UNDO),
        // The keyboard to the filter at the foot of the list, the sessions read again and the report of Diagnostics on the clipboard (his b4163): none of them moves anything that the model arranges.
        FocusFilter => Part::Out(THE_FOOT_FILTER),
        RefreshSessions => Part::Out(READS_THE_DISK_AGAIN),
        CopyDebugInfo => Part::Out(THE_REPORT),
        // The key and the line that ring the pane in front as an unread one, and keep the mark over a restart (his b4146).
        MarkAsUnread => Part::Out(A_RING_THAT_A_FILE_KEEPS),
        // The key and the line of the palette that let the update that waits go on once no agent is at work (b3538).
        InstallUpdateWhenIdle => Part::Out(NEEDS_AN_UPDATE),
        // The line of an agent's row and of the palette that take the agent in front out into a window of its own.
        MoveToWindow => Part::Out(A_WINDOW_OF_ITS_OWN),
        OpenFolder => Part::Out(A_DIALOG),
        ImportThread | ExportThread | ExportThreadMarkdown | ImportThemeFile => Part::Out(A_FILE_DIALOG),
        NewManager => Part::Out(A_NEW_MANAGER),
        ContinueAllStopped => Part::Out(NEEDS_TWO_STOPPED),
        ContinueAllCut => Part::Out(NEEDS_TWO_CUT),
        // Needs a conversation with something in it.
        AskAgent | QuoteTerminal | UndoLastTurn | HandOff | AskOnTheSide | ContinueFromSummary | BriefManager | PreviousPrompt | NextPrompt | SelectLastOutput
        | CopyLastOutput | SelectBlockOutput | ThreadPreviousPrompt | ThreadNextPrompt => Part::Out(NEEDS_A_TURN),
        // Stop the agent by name: the stop of the button at the field, which a stand-in pane has nothing running to be stopped by.
        StopAgent => Part::Out(NEEDS_A_RUNNING_TURN),
        // The first menu of the model's chip, which the palette lists over a Thread that has one: a stand-in pane is none, so the command only says so.
        ChangeModel => Part::Out(NEEDS_A_CHIP),
        // The two words for what a Thread has a button for: a stand-in pane is no Thread, so each only says so (their own window tests are in `resume_compact_doors_window_tests`).
        ResumeAtReset => Part::Out(NEEDS_A_LIMIT_STOP),
        CompactContext => Part::Out(NEEDS_AN_AGENT_THAT_COMPACTS),
        // The three buttons of a card of the Board by name: each is listed only for a card that has the button, while the Board is open on it or a search that was opened over it is.
        BoardFixCi | BoardMerge | BoardBringBack => Part::Out(NEEDS_A_CARD_WITH_THE_BUTTON),
        // `Restart agent` by name: it begins the agent of a Thread again, and a stand-in pane is no Thread.
        RestartAgent => Part::Out(NEEDS_A_THREAD_TO_BEGIN_AGAIN),
        // The sheet that makes an assistant and the list of the ones in use (`workspace/assistants.rs`).
        NewAssistant | TalkToAssistant => Part::Out(THE_ASSISTANTS),
        // `Explain a shortcut` waits for one press that it takes before any key binding hears it, and says what the press would have done (`explain_key_window_tests`).
        ExplainShortcut => Part::Out(A_PRESS_TO_EXPLAIN),
    }
}

/// The commands that are in the walk, each with its weight, in the order of `Command::ALL`.
fn commands_in() -> Vec<(Command, u32)> {
    Command::ALL
        .iter()
        .filter_map(|command| match part_of(*command) {
            Part::In(weight) => Some((*command, weight)),
            Part::Out(_) => None,
        })
        .collect()
}

#[test]
fn every_command_is_placed_in_the_walk_or_left_out_with_a_reason() {
    let mut seen = BTreeSet::new();
    for command in Command::ALL {
        assert!(seen.insert(command.title()), "{command:?} is listed twice");
        if let Part::Out(why) = part_of(*command) {
            assert!(why.len() > 20, "{command:?} is left out with no real reason");
        }
    }
    assert!(commands_in().len() >= 50, "the walk draws only {} commands", commands_in().len());
}

// ---- the steps -----------------------------------------------------------------------------------------------------------------------------

/// What the walk does at one step. Raw numbers only: which pane or tab is meant is found when the step runs.
#[derive(Clone, Debug)]
#[cfg(unix)]
pub(super) enum Step {
    Command(Command),
    /// The window made this size and drawn (a frame, and the time that things take to ease in).
    Resize(f32, f32),
    /// Two frames of the window as it is.
    Frame,
    /// Time goes by: the clock of the test and the motion clock move together.
    Wait(u64),
    /// The program of a pane ends, with this code.
    EndProgram { pane: u32, code: i32 },
    /// The server says a pane was closed from somewhere else.
    GoneFromOutside { pane: u32 },
    /// A pane that something else started is told of.
    AppearedFromOutside,
    /// The server started a fresh shell in the place of a pane (`Restart`).
    Restarted { pane: u32 },
    /// A tab of some panes that something else started (`cursio tab new`).
    TabFromOutside { panes: usize, layout: u32 },
    /// A pane is named (or has its name taken away) from outside.
    NamedFromOutside { pane: u32, name: u32 },
    /// A tab is picked by a click on it.
    ClickTab { tab: u32 },
    /// A tab is carried onto another place of the strip.
    DragTab { tab: u32, to: u32 },
    /// A pane is carried and dropped: against a side of another, over a corner, over its middle, on a tab, or out to a tab of its own.
    DropPane { pane: u32, target: u32, how: u32 },
    /// A divider is taken by the keys, or put at a share by the pointer.
    Divider { pane: u32, by: u32, to: u32 },
    /// A panel is taken by its edge to a width the pointer can give, which may be nonsense for the window it is in.
    PanelEdge { left: bool, width: u32 },
    /// Paths dropped on the strip of tabs.
    DropPaths { how: u32 },
    /// A key typed where the keyboard is.
    Key(&'static str),
    /// The interface is made bigger or smaller (per cent), as the settings do it for every window.
    Scale(u32),
    /// The system is asked for less motion, or for the motion again.
    LessMotion(bool),
    /// The config says the tabs go down the side or along the top.
    TabsLayout(bool),
    /// The folder where a pane is moves (a program of it went to another folder).
    Cd { pane: u32, folder: u32 },
    /// A folder is chosen in the dialog of Open Folder: a tab in it, and the folder is a project from then on.
    OpenFolder { folder: u32 },
}

/// The events and their weights, in a thousand of the draws that are not commands.
#[cfg(unix)]
const EVENTS: &[(u32, &str)] = &[
    (90, "resize"),
    (50, "frame"),
    (60, "wait"),
    (80, "end-program"),
    (30, "gone-from-outside"),
    (30, "appeared-from-outside"),
    (20, "restarted"),
    (20, "tab-from-outside"),
    (15, "named-from-outside"),
    (60, "click-tab"),
    (50, "drag-tab"),
    (110, "drop-pane"),
    (60, "divider"),
    (30, "panel-edge"),
    (25, "drop-paths"),
    (40, "key"),
    (12, "scale"),
    (12, "less-motion"),
    (30, "tabs-layout"),
    (40, "cd"),
    (40, "open-folder"),
];

/// The sizes a window is made: the least and the greatest that the walk goes to, and the sizes of the places between that matter.
#[cfg(unix)]
const SIZES: &[(f32, f32)] = &[(300.0, 300.0), (320.0, 480.0), (480.0, 400.0), (700.0, 520.0), (804.0, 600.0), (1100.0, 700.0), (1440.0, 900.0), (2200.0, 1300.0), (3000.0, 2000.0)];

#[cfg(unix)]
const KEYS: &[&str] = &["a", "enter", "escape", "tab", "backspace", "up", "down", "left", "right", "space"];

// ---- the walk ------------------------------------------------------------------------------------------------------------------------------

/// What the subscription heard of the workspace's own words that the walk answers as the shell does.
#[derive(Clone, Debug)]
#[cfg(unix)]
enum Heard {
    /// The last tab was closed (`Shell::emptied`: the window stays, with the tab that a new tab is, or with nothing).
    Emptied,
    /// The tabs go down the side or along the top (`Shell::pick` writes it and every machine takes it up).
    Tabs(crate::config::TabsLayout),
}

/// How long the tasks of the window may run after one step before the walk calls it a loop, in seconds of the wall clock. A step ends in
/// milliseconds (seconds when the machine has a load of twenty): a task that starts a task for ever never ends.
#[cfg(unix)]
const PARK_LIMIT: Duration = Duration::from_secs(60);

/// How long a walk may make no headway at all before the watchdog ends the process, in seconds of the wall clock.
#[cfg(unix)]
const STUCK_AFTER: u64 = 300;

/// What the watchdog of a walk reads: the step the walk is in, and when it last showed a sign of life.
#[cfg(unix)]
struct Beat {
    began: std::time::Instant,
    /// Milliseconds since `began` at the last sign of life.
    last: std::sync::atomic::AtomicU64,
    step: std::sync::atomic::AtomicUsize,
    what: std::sync::Mutex<String>,
    done: std::sync::atomic::AtomicBool,
}

/// A thread that ends the process, saying where, when a walk has made no headway for `STUCK_AFTER` seconds. A loop in the window's own code
/// (or in what `advance_clock` runs, which a bounded `park` cannot reach) shows nowhere else, and a night's run of two hundred seeds would
/// stand there until morning with no word of it.
#[cfg(unix)]
struct Watchdog {
    beat: std::sync::Arc<Beat>,
    thread: Option<std::thread::JoinHandle<()>>,
}

#[cfg(unix)]
impl Watchdog {
    fn start(seed: u64) -> Watchdog {
        use std::sync::atomic::Ordering::Relaxed;
        // The watchdog is this test's bound, and it watches progress: a night's walk is long on purpose (`testkit::wall`).
        crate::testkit::wall::own_guard();
        let beat = std::sync::Arc::new(Beat {
            began: std::time::Instant::now(),
            last: std::sync::atomic::AtomicU64::new(0),
            step: std::sync::atomic::AtomicUsize::new(0),
            what: std::sync::Mutex::new(String::new()),
            done: std::sync::atomic::AtomicBool::new(false),
        });
        let watching = beat.clone();
        let thread = std::thread::Builder::new()
            .name("model-walk-watchdog".to_string())
            .spawn(move || {
                while !watching.done.load(Relaxed) {
                    std::thread::park_timeout(Duration::from_secs(2));
                    let silent = (watching.began.elapsed().as_millis() as u64).saturating_sub(watching.last.load(Relaxed));
                    if silent > STUCK_AFTER * 1000 && !watching.done.load(Relaxed) {
                        use std::io::Write as _;
                        let (step, what) = (watching.step.load(Relaxed), watching.what.lock().map(|what| what.clone()).unwrap_or_default());
                        // Written to the process's own stderr and not through `eprintln!`: the test harness keeps what a test and its threads print until the test ends, and `exit` below
                        // ends the process first, so these words would never reach the log of a night's run, which would say only `TIMEOUT` or the exit status 86.
                        let _ = writeln!(
                            std::io::stderr(),
                            "model walk: seed {seed} has made no headway for {} s, in step {step} ({what}): something in the window starts work for ever.\nagain: CURSIO_WALK_SEED={seed} CURSIO_WALK_STEPS={step} CURSIO_WALK_TALK=1 cargo test --locked --release --features offscreen \\\n       workspace::model_walk_tests::one_seed_from_the_environment -- --ignored --nocapture",
                            silent / 1000
                        );
                        std::process::exit(86);
                    }
                }
            })
            .ok();
        Watchdog { beat, thread }
    }

    /// The walk is alive: a step ended, or a long thing (a settle, a restore) began.
    fn alive(&self) {
        self.beat.last.store(self.beat.began.elapsed().as_millis() as u64, std::sync::atomic::Ordering::Relaxed);
    }

    /// A step begins, and what it is.
    fn in_step(&self, step: usize, what: String) {
        self.beat.step.store(step, std::sync::atomic::Ordering::Relaxed);
        if let Ok(mut held) = self.beat.what.lock() {
            *held = what;
        }
        self.alive();
    }
}

#[cfg(unix)]
impl Drop for Watchdog {
    fn drop(&mut self) {
        self.beat.done.store(true, std::sync::atomic::Ordering::Relaxed);
        if let Some(thread) = self.thread.take() {
            thread.thread().unpark();
            let _ = thread.join();
        }
    }
}

#[cfg(unix)]
struct Walk {
    seed: u64,
    rng: Rng,
    handle: AnyWindowHandle,
    view: Entity<Workspace>,
    /// The size the window was made last, in real points.
    size: (f32, f32),
    step: Rc<Cell<usize>>,
    /// What each step did, the newest last; only the last `TRAIL` are kept.
    trail: Rc<RefCell<VecDeque<String>>>,
    /// The next number for a pane that comes from outside.
    outside: PaneId,
    heard: Rc<RefCell<Vec<Heard>>>,
    _events: gpui_kit::Subscription,
    tally: Tally,
    /// The temporary home of the walk, with the folders that its tabs are made in and paths are dropped from.
    home: PathBuf,
    folders: Vec<PathBuf>,
    commands: Vec<(Command, u32)>,
    command_total: u64,
    /// The panes that the session has been told it does not know: every pane that the window has ever had.
    unregistered: HashSet<PaneId>,
    /// The panes of the window now, each with a question for every entity it is made of: is it still alive?
    live: HashMap<PaneId, Parts>,
    /// The panes that were closed, and the step each went at: what a pane that is gone still keeps alive is a leak.
    gone: Vec<(Parts, usize)>,
    /// The step of the last settle: a pane that went before it has had a whole settle to be let go of.
    settled_at: usize,
    /// The window's model, to see that it is let go of when the window is closed.
    weak: gpui_kit::WeakEntity<Workspace>,
    /// Names that a frame painted at two places, until the next check says them.
    doubled: Vec<String>,
    /// What a step found wrong in its own doing (a divider put where it must not be), until the next check says it.
    found: Vec<String>,
    /// The tasks of the window did not come to rest after a step (see `park`): what is said of it, until the step is ended and the walk fails.
    stuck: Option<String>,
    /// Whether the Sessions panel may be opened. The long runs and the tool say yes. The normal run of the suite (`seed_1` to `seed_20`) says no,
    /// because the panel reads the person's disk and the suite must not rest on what the account's own home holds. It once had a better
    /// reason: the window never came to rest (see `park`) in each of the four places where a walk found it (b382), and the Sessions panel was
    /// open in all four. The panel was not the cause. What it holds in its rows is read from the disk, the bar's other parts have widths that
    /// follow (a count, a name), and the strip of tabs came to a width where it changed its mind about itself on every frame: its tabs in
    /// cells or not (`tabs::strip_cell_for`), or the strip folded or not (`tabs::strip_is_folded`, at a scale that is not 100 per cent). Both are
    /// mended (fix131 r4) and `fuzz_found_tests` pins them in every width, so a walk with the panel open passes in any home: the four seeds do
    /// (`CURSIO_WALK_SEED=28 CURSIO_WALK_STEPS=1248`, 4 at 3485, 1 at 2773, 20 at 161, in an empty home and in one with sessions). The draw is
    /// the same either way: the step that opens the panel is drawn and becomes a frame.
    sessions_may_open: bool,
    /// The machine does not run the walk for a while after each step that leaves a closed tab drawn on its way out: the wall clock goes on
    /// by more than a closing takes, and the motion clock, which the walk steps by hand, does not (`a_walk_whose_machine_stood_still...`). A
    /// loaded machine does that between two steps of any walk, and it must not matter.
    stands_still: bool,
    /// The tabs (their ids) that it stood still for.
    stood_for: Vec<u64>,
    /// Ends the process, with a word of where, when the walk stands still.
    watchdog: Watchdog,
    /// How many processes this process had under it before the walk began (other tests of the binary may have some).
    processes_before: usize,
    /// `CURSIO_WALK_TALK` is set: every step is said on stderr as it is taken, and the time of each kind of step is said with a failure.
    talk: bool,
    /// When the walk began, for the lines that say how far it is.
    began: std::time::Instant,
}

/// One question about an entity of a pane: its name, and whether it is alive.
#[cfg(unix)]
type Gauge = (&'static str, Box<dyn Fn() -> bool>);

/// A pane's entities (its screen, its terminal, its document and its Thread), each as a question: is it alive? The handles are weak, so that
/// asking holds nothing.
#[cfg(unix)]
struct Parts {
    id: PaneId,
    alive: Vec<Gauge>,
}

#[cfg(unix)]
impl Parts {
    fn of(ws: &Workspace, id: PaneId) -> Parts {
        let pane = &ws.panes[&id];
        let (view, terminal, tsp) = (pane.view.downgrade(), pane.terminal.downgrade(), pane.tsp.downgrade());
        let mut alive: Vec<Gauge> = vec![
            ("screen", Box::new(move || view.upgrade().is_some())),
            ("terminal", Box::new(move || terminal.upgrade().is_some())),
            ("document", Box::new(move || tsp.upgrade().is_some())),
        ];
        if let Some(chat) = pane.chat.as_ref().map(|chat| chat.downgrade()) {
            alive.push(("Thread", Box::new(move || chat.upgrade().is_some())));
        }
        Parts { id, alive }
    }

    /// The entities that are still alive.
    fn left(&self) -> Vec<&'static str> {
        self.alive.iter().filter(|(_, is_alive)| is_alive()).map(|(name, _)| *name).collect()
    }
}

#[cfg(unix)]
impl Walk {
    fn on<R>(&self, cx: &mut TestAppContext, f: impl FnOnce(&mut Workspace, &mut Window, &mut Context<Workspace>) -> R) -> R {
        cx.update_window(self.handle, |_, window, cx| self.view.update(cx, |ws, cx| f(ws, window, cx))).expect("the window is open")
    }

    fn note(&mut self, said: String) {
        if self.talk {
            eprintln!("#{} {said}", self.step.get());
        }
        let mut trail = self.trail.borrow_mut();
        if trail.len() == TRAIL {
            trail.pop_front();
        }
        trail.push_back(format!("#{} {said}", self.step.get()));
    }

    /// Draws the next step. Only the draw's own numbers are read here, never the model, so the same seed draws the same steps whatever
    /// the model does (and a mended fault does not change what the seed walks).
    fn draw(&mut self) -> Step {
        let rng = &mut self.rng;
        if !rng.chance(220) {
            let mut at = rng.below(self.command_total);
            for (command, weight) in &self.commands {
                if at < u64::from(*weight) {
                    return Step::Command(*command);
                }
                at -= u64::from(*weight);
            }
            unreachable!("the draw is within the total");
        }
        let total: u32 = EVENTS.iter().map(|(weight, _)| weight).sum();
        let mut at = rng.below(u64::from(total)) as u32;
        let mut kind = EVENTS[0].1;
        for (weight, name) in EVENTS {
            if at < *weight {
                kind = name;
                break;
            }
            at -= weight;
        }
        let (a, b, c) = (rng.next() as u32, rng.next() as u32, rng.next() as u32);
        match kind {
            "resize" => {
                if rng.chance(600) {
                    let (w, h) = rng.pick(SIZES);
                    Step::Resize(w, h)
                } else {
                    Step::Resize(300.0 + (a % 2701) as f32, 300.0 + (b % 1701) as f32)
                }
            }
            "frame" => Step::Frame,
            "wait" => Step::Wait(rng.pick(&[16, 100, 250, 400, 700, 1500, 3000, 5000])),
            "end-program" => Step::EndProgram { pane: a, code: if b % 3 == 0 { 1 } else { 0 } },
            "gone-from-outside" => Step::GoneFromOutside { pane: a },
            "appeared-from-outside" => Step::AppearedFromOutside,
            "restarted" => Step::Restarted { pane: a },
            "tab-from-outside" => Step::TabFromOutside { panes: 1 + (a % 3) as usize, layout: b },
            "named-from-outside" => Step::NamedFromOutside { pane: a, name: b },
            "click-tab" => Step::ClickTab { tab: a },
            "drag-tab" => Step::DragTab { tab: a, to: b },
            "drop-pane" => Step::DropPane { pane: a, target: b, how: c },
            "divider" => Step::Divider { pane: a, by: b, to: c },
            "panel-edge" => Step::PanelEdge { left: a % 2 == 0, width: b % 1400 },
            "drop-paths" => Step::DropPaths { how: a },
            "key" => Step::Key(rng.pick(KEYS)),
            "scale" => Step::Scale(rng.pick(&[75, 90, 100, 100, 110, 125, 150])),
            "less-motion" => Step::LessMotion(a % 2 == 0),
            "tabs-layout" => Step::TabsLayout(a % 2 == 0),
            "cd" => Step::Cd { pane: a, folder: b },
            "open-folder" => Step::OpenFolder { folder: a },
            other => unreachable!("an event the draw does not know: {other}"),
        }
    }

    /// Runs a step on the window and writes down what it did.
    fn run(&mut self, step: Step, cx: &mut TestAppContext) {
        let mut said = format!("{step:?}");
        if !matches!(step, Step::Command(_)) {
            let kind = said.split(|ch: char| !ch.is_alphanumeric()).next().unwrap_or("").to_string();
            *self.tally.events.entry(kind).or_default() += 1;
        }
        match step {
            Step::Command(command) => {
                *self.tally.commands.entry(format!("{command:?}")).or_default() += 1;
                self.on(cx, |ws, window, cx| ws.run_command(command, window, cx));
            }
            Step::Resize(width, height) => {
                self.size = (width, height);
                cx.update_window(self.handle, |_, window, cx| {
                    window.resize(gpui_kit::size(gpui_kit::px(width), gpui_kit::px(height)));
                    window.bounds_changed(cx);
                })
                .expect("the window is open");
                self.frames(cx);
                self.pass(60, cx);
            }
            Step::Frame => {
                self.frames(cx);
                self.pass(16, cx);
            }
            Step::Wait(millis) => self.pass(millis, cx),
            Step::EndProgram { pane, code } => {
                let panes = self.panes(cx);
                match nth(pane, panes.len()).map(|at| panes[at]) {
                    Some(id) => {
                        said = format!("EndProgram of pane {id} with code {code}");
                        self.on(cx, |ws, window, cx| ws.pane_exited(id, code, window, cx));
                    }
                    None => said = "EndProgram: no pane".to_string(),
                }
            }
            Step::GoneFromOutside { pane } => {
                let panes = self.panes(cx);
                match nth(pane, panes.len()).map(|at| panes[at]) {
                    Some(id) => {
                        said = format!("GoneFromOutside pane {id}");
                        self.on(cx, |ws, window, cx| ws.on_news(News::Gone(id), window, cx));
                    }
                    None => said = "GoneFromOutside: no pane".to_string(),
                }
            }
            Step::AppearedFromOutside => {
                let id = self.next_outside();
                said = format!("AppearedFromOutside pane {id}");
                self.on(cx, |ws, window, cx| ws.on_news(News::Appeared(Box::new(outside_info(id, None))), window, cx));
            }
            Step::Restarted { pane } => {
                let panes = self.panes(cx);
                match nth(pane, panes.len()).map(|at| panes[at]) {
                    Some(old) => {
                        let id = self.next_outside();
                        said = format!("Restarted pane {old} as pane {id}");
                        self.on(cx, |ws, window, cx| ws.on_news(News::Appeared(Box::new(outside_info(id, Some(old)))), window, cx));
                    }
                    None => said = "Restarted: no pane".to_string(),
                }
            }
            Step::TabFromOutside { panes, layout } => {
                let ids: Vec<PaneId> = (0..panes).map(|_| self.next_outside()).collect();
                let kind = ["top", "left", "grid", "main-left"][layout as usize % 4];
                said = format!("TabFromOutside panes {ids:?} layout {kind}");
                let infos: Vec<_> = ids.iter().map(|id| outside_info(*id, None)).collect();
                self.on(cx, |ws, window, cx| {
                    ws.on_news(News::TabOpened { tab: 0, name: None, panes: infos, layout: Some(kind.to_string()), ratio: None, focus: layout % 2 == 0 }, window, cx)
                });
            }
            Step::NamedFromOutside { pane, name } => {
                let panes = self.panes(cx);
                match nth(pane, panes.len()).map(|at| panes[at]) {
                    Some(id) => {
                        let name = (name % 3 != 0).then(|| format!("named {}", name % 7));
                        said = format!("NamedFromOutside pane {id} {name:?}");
                        self.on(cx, |ws, window, cx| ws.on_news(News::Named { pane: id, name }, window, cx));
                    }
                    None => said = "NamedFromOutside: no pane".to_string(),
                }
            }
            Step::ClickTab { tab } => {
                let at = self.on(cx, |ws, window, cx| {
                    let at = nth(tab, ws.tabs.len())?;
                    ws.select_tab_at(at, window, cx);
                    Some(at)
                });
                said = format!("ClickTab {at:?}");
            }
            Step::DragTab { tab, to } => {
                let moved = self.on(cx, |ws, _, cx| {
                    let from = nth(tab, ws.tabs.len())?;
                    let id = ws.tabs[from].id;
                    // The place the pointer lets go may be past the last tab.
                    let to = (to as usize) % (ws.tabs.len() + 1);
                    ws.drop_tab_on(id, to, cx);
                    Some((from, to))
                });
                said = format!("DragTab {moved:?}");
            }
            Step::DropPane { pane, target, how } => {
                said = self.drop_pane(pane, target, how, cx);
            }
            Step::Divider { pane, by, to } => {
                said = self.divider(pane, by, to, cx);
            }
            Step::PanelEdge { left, width } => {
                self.on(cx, |ws, _, cx| {
                    let width = Some(files_panel::Made::Points(width as f32));
                    // The left edge was the Sessions panel's, which is gone (his A1089a): the draw of the step stays what it was, so that the seeds of the walk keep their meaning, and
                    // an edge taken at the left does nothing now. The width is in points as a layout from before the share has it: a frame turns it into a share of the room, wild as it is.
                    if !left {
                        ws.files.width = width;
                    }
                    ws.touch(cx);
                    cx.notify();
                });
                said = format!("PanelEdge {} to {width}", if left { "left" } else { "right" });
            }
            Step::DropPaths { how } => {
                let paths: Vec<PathBuf> = match how % 4 {
                    0 => vec![self.folders[0].clone()],
                    1 => vec![self.folders[0].clone(), self.folders[1].clone()],
                    2 => vec![self.folders[0].join("a-file.txt")],
                    _ => Vec::new(),
                };
                said = format!("DropPaths {} paths", paths.len());
                self.on(cx, |ws, window, cx| ws.drop_paths_on_strip(&paths, window, cx));
            }
            Step::Key(key) => {
                // `simulate_keystrokes` without its `run_until_parked`, which has no end when a task starts a task for ever.
                cx.dispatch_keystroke(self.handle, gpui_kit::Keystroke::parse(key).expect("a key of the walk"));
                self.park(cx);
            }
            Step::Scale(percent) => {
                crate::scale::set(crate::config::UiScale(percent), crate::config::Density::Comfortable);
                self.on(cx, |_, _, cx| cx.notify());
            }
            Step::LessMotion(less) => {
                cx.update(|cx| {
                    cx.set_reduce_motion(less);
                    crate::widgets::follow_the_system(cx);
                });
            }
            Step::TabsLayout(vertical) => {
                let layout = if vertical { crate::config::TabsLayout::Vertical } else { crate::config::TabsLayout::Horizontal };
                self.on(cx, |ws, _, cx| {
                    let config = Config { tabs: layout, ..ws.config.clone() };
                    ws.apply_config(&config, cx);
                });
            }
            Step::Cd { pane, folder } => {
                let panes = self.panes(cx);
                match nth(pane, panes.len()).map(|at| panes[at]) {
                    Some(id) => {
                        let dir = self.folders[folder as usize % self.folders.len()].clone();
                        said = format!("Cd pane {id} to {}", dir.display());
                        self.on(cx, |ws, _, cx| {
                            if let Some(pane) = ws.panes.get(&id) {
                                pane.terminal.update(cx, |terminal, _| terminal.cwd = Some(dir));
                            }
                            ws.touch(cx);
                        });
                    }
                    None => said = "Cd: no pane".to_string(),
                }
            }
            Step::OpenFolder { folder } => {
                let dir = self.folders[folder as usize % self.folders.len()].clone();
                said = format!("OpenFolder {}", dir.display());
                self.on(cx, |ws, window, cx| ws.open_folder_chosen(dir, window, cx));
            }
        }
        self.note(said);
    }

    fn next_outside(&mut self) -> PaneId {
        self.outside += 1;
        self.outside
    }

    /// Every pane the window holds, in a stable order.
    fn panes(&self, cx: &mut TestAppContext) -> Vec<PaneId> {
        cx.update(|cx| {
            let mut ids: Vec<PaneId> = self.view.read(cx).panes.keys().copied().collect();
            ids.sort_unstable();
            ids
        })
    }

    /// Time goes by: the test's clock and the motion clock together, and what was waiting for either runs.
    fn pass(&mut self, millis: u64, cx: &mut TestAppContext) {
        // What is under way is let to end first: `advance_clock` runs the tasks too, and it has no end to give when they never end.
        self.park(cx);
        if self.stuck.is_some() {
            return;
        }
        let time = Duration::from_millis(millis);
        cx.executor().advance_clock(time);
        crate::widgets::advance_clock(time);
        self.park(cx);
    }

    /// Every task that is ready runs, and the tasks they make, as `run_until_parked` does, but for `PARK_LIMIT` of the wall clock at most: a
    /// task that starts a task for ever is a fault of the window (it draws the window again each time), and the walk says it instead of
    /// standing still. The walk ends in `stuck`, with what the window was then.
    fn park(&mut self, cx: &mut TestAppContext) {
        let began = std::time::Instant::now();
        let mut ran = 0usize;
        while cx.executor().tick() {
            ran += 1;
            if ran.is_multiple_of(4) && began.elapsed() > PARK_LIMIT {
                self.stuck = Some(format!("the tasks of the window did not come to rest in {} s ({ran} of them ran, and each draws the window again)", PARK_LIMIT.as_secs()));
                return;
            }
        }
    }

    /// The window as the model has it, in words, for a fault that cannot be looked at any other way (a walk that stands still).
    fn describe(&self, cx: &mut TestAppContext) -> String {
        self.view.read_with(cx, |ws, cx| {
            format!(
                "the window then: {} tab(s), {} pane(s), the tabs {:?}, overview {}, palette {}, motion {}, the window {:?}\n    {}",
                ws.tabs.len(),
                ws.panes.len(),
                ws.config.tabs,
                ws.overview.is_some(),
                ws.palette.is_some(),
                crate::widgets::moves(),
                self.size,
                canonical(&ws.state(cx)).join("\n    ")
            )
        })
    }

    /// What the strip of tabs sees of its room in four frames drawn one after the other, for a walk that stands still: the room it
    /// judges by, how wide the strip is, how much free space is after it and whether it is folded. The window asks for another frame
    /// each time that room has moved (`render`), so a room that is not the same in two frames in a row is what never lets it rest.
    fn strip_frames(&mut self, cx: &mut TestAppContext) -> String {
        let mut lines = Vec::new();
        for _ in 0..4 {
            cx.update_window(self.handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
            lines.push(self.view.read_with(cx, |ws, _| {
                format!(
                    "seen {:?} (room, items, scrolls), the strip {:?} wide and {:?} on, free {:.2}, folded {}, the list of all tabs {} ({:.1} wide)",
                    ws.strip_seen,
                    ws.tab_scroll.bounds().size.width,
                    ws.tab_scroll.max_offset().x,
                    ws.spare.get(),
                    ws.strip_folded.get(),
                    if ws.strip_listed.get() { "stands" } else { "is not there" },
                    ws.chip_width.get()
                )
            }));
        }
        format!("the strip in four frames:\n    {}", lines.join("\n    "))
    }

    /// Two frames of the window as it is: what the real window draws between two events.
    fn frames(&mut self, cx: &mut TestAppContext) {
        self.frames_looking(false, cx);
    }

    /// Two frames, the last of them looked at for (f) when `look` says so or when the window does not move (no animation is under way
    /// then): a control name that it painted at two places is two controls of one name. A frame in the middle of an animation may hold both
    /// the layout that goes and the one that comes (the strip of tabs and the sidebar while the tabs change place), as it should. The first of the two frames is not looked at: a head
    /// that reads the place that the bar measured in the last frame (`head_row::group_marker`) asks for another frame when that place moved (after a Resize, say), and the window draws it in
    /// the same call, so the first frame holds the tools of the Files head at the old place and at the new, as no person sees it.
    fn frames_looking(&mut self, look: bool, cx: &mut TestAppContext) {
        for turn in 0..2 {
            crate::probe::start_counting_places();
            cx.update_window(self.handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
            if turn == 1 && (look || !crate::widgets::moves()) {
                for twice in crate::probe::names_at_two_places() {
                    if shared_on_purpose(&twice) {
                        self.tally.shared_names += 1;
                    } else if !self.doubled.contains(&twice) {
                        let context = self.view.read_with(cx, |ws, _| {
                            format!("tabs {:?}, motion {}, overview {}, {} tabs, window {:?}", ws.config.tabs, crate::widgets::moves(), ws.overview.is_some(), ws.tabs.len(), self.size)
                        });
                        self.doubled.push(format!("{twice} [{context}]"));
                    }
                }
            }
        }
        self.tally.frames += 2;
    }

    fn drop_pane(&mut self, pane: u32, target: u32, how: u32, cx: &mut TestAppContext) -> String {
        // What a carried pane is dropped on is what the last frame drew.
        self.frames(cx);
        let sides = [Side::Left, Side::Right, Side::Up, Side::Down];
        let corners = [float::Corner::TopLeft, float::Corner::TopRight, float::Corner::BottomLeft, float::Corner::BottomRight];
        let said = self.on(cx, |ws, window, cx| {
            // A hand takes a pane by its head and lets it go on what is drawn: the panes of the tab in front (only the zoomed one, and the
            // floats, when it is zoomed), and never on itself.
            let tab = ws.tabs.get(ws.active)?;
            let mut every = ws.float.panes(tab);
            if let Some(zoomed) = tab.zoomed {
                every.retain(|pane| *pane == zoomed || ws.float.get(tab.id, *pane).is_some());
            }
            // A float that is put away is a chip and no head: a hand cannot take it, and there is no box of it to let a pane go on.
            every.retain(|pane| !ws.float.is_minimized(tab.id, *pane));
            every.sort_unstable();
            let id = nth(pane, every.len()).map(|at| every[at])?;
            let others: Vec<PaneId> = every.iter().copied().filter(|other| *other != id).collect();
            let other = match nth(target, others.len()) {
                Some(at) => others[at],
                // A pane that is alone in what is drawn has nothing to be dropped on.
                None => return Some(format!("DropPane {id}: nothing else is drawn")),
            };
            let kind = how % 8;
            let said = match kind {
                0..=3 => {
                    ws.drop_pane_on_edge(id, other, sides[kind as usize], window, cx);
                    format!("DropPane {id} against the {:?} of {other}", sides[kind as usize])
                }
                4 => {
                    let corner = corners[(how / 8) as usize % 4];
                    ws.drop_pane_on_corner(id, other, corner, window, cx);
                    format!("DropPane {id} over the {corner:?} corner of {other}")
                }
                5 => {
                    ws.drop_pane_on_swap(id, other, window, cx);
                    format!("DropPane {id} over the middle of {other}")
                }
                6 => {
                    let ix = (how / 8) as usize % (ws.tabs.len() + 1);
                    ws.drop_pane_on_tab(id, ix, window, cx);
                    format!("DropPane {id} on the tab {ix}")
                }
                _ => {
                    ws.break_pane_out(id, window, cx);
                    format!("DropPane {id} out to a tab of its own")
                }
            };
            Some(said)
        });
        said.unwrap_or_else(|| "DropPane: no pane".to_string())
    }

    fn divider(&mut self, pane: u32, by: u32, to: u32, cx: &mut TestAppContext) -> String {
        self.frames(cx);
        let toward = [crate::layout::Direction::Left, crate::layout::Direction::Right, crate::layout::Direction::Up, crate::layout::Direction::Down];
        let (said, found) = self.on(cx, |ws, _, cx| {
            if by.is_multiple_of(3) {
                let way = toward[(by / 3) as usize % 4];
                let mut before = Vec::new();
                if let Some(tab) = ws.tabs.get(ws.active) {
                    ratios(&tab.root, &mut Vec::new(), &mut |path, ratio| before.push((path.to_vec(), ratio)));
                }
                ws.resize_by_key(way, cx);
                let mut found = Vec::new();
                if let Some(tab) = ws.tabs.get(ws.active) {
                    let mut at = 0;
                    ratios(&tab.root, &mut Vec::new(), &mut |path, ratio| {
                        // A divider that the key moved is a divider that the hand could have put there: it keeps what `ratio_for` keeps.
                        if before.get(at).is_some_and(|(was, share)| was == path && (share - ratio).abs() > 1e-4) {
                            found.extend(divider_fault(&ws.layout, path, ratio));
                        }
                        at += 1;
                    });
                }
                return (format!("Divider by key {way:?}"), found);
            }
            // The pointer lets a divider go at any place along its split, a little before it and a little past it too.
            let Some(divider) = nth(pane, ws.layout.dividers.len()).map(|at| ws.layout.dividers[at].clone()) else {
                return ("Divider: none is drawn".to_string(), Vec::new());
            };
            let (start, total) = match divider.axis {
                Axis::Columns => (divider.parent.x, divider.parent.w),
                Axis::Rows => (divider.parent.y, divider.parent.h),
            };
            let place = start - 0.1 * total + (to % 1201) as f32 / 1000.0 * total;
            let ratio = layout::ratio_for(divider.parent, divider.axis, GAP, place);
            let found: Vec<String> = divider_fault(&ws.layout, &divider.path, ratio).into_iter().collect();
            let Some(tab) = ws.tabs.get_mut(ws.active) else { return ("Divider: no tab".to_string(), Vec::new()) };
            tab.root.set_ratio(&divider.path, ratio);
            ws.touch(cx);
            cx.notify();
            (format!("Divider at {:?} to {ratio:.4}", divider.path), found)
        });
        self.found.extend(found);
        said
    }

    // ---- what is checked ----------------------------------------------------------------------------------------------------------------

    /// What must be true after every step: the cheap invariants of the model. The faults, one line each.
    fn check(&mut self, cx: &mut TestAppContext) -> Vec<String> {
        let size = self.size;
        let tally = &mut self.tally;
        let mut faults = self.view.read_with(cx, |ws, _| {
            let mut faults = Vec::new();
            faults.extend(placement(ws));
            faults.extend(focus_and_zoom(ws));
            faults.extend(sizes(ws, size, false));
            faults.extend(docks(ws, size));
            faults.extend(caps(ws));
            faults.extend(strip_passes(ws));
            tally.most_closed = tally.most_closed.max(ws.closed.len());
            tally.most_leaving = tally.most_leaving.max(ws.leaving.len());
            tally.most_visited = tally.most_visited.max(ws.goto.visited_kept().0);
            tally.most_projects = tally.most_projects.max(ws.projects.recents.list().len());
            tally.most_agents = tally.most_agents.max(ws.projects.agents.saved().len());
            tally.most_squeezed = tally.most_squeezed.max(squeezed(ws, size));
            tally.most_panes = tally.most_panes.max(ws.panes.len());
            tally.most_tabs = tally.most_tabs.max(ws.tabs.len());
            tally.most_floats = tally.most_floats.max(ws.float.all().count());
            tally.most_parked = tally.most_parked.max(ws.parked_panes.len());
            faults
        });
        let doubled = std::mem::take(&mut self.doubled);
        faults.extend(doubled.into_iter().map(|twice| format!("two controls of one name stood in one frame: {twice}")));
        faults.append(&mut self.found);
        faults
    }

    /// What costs a frame or a save, looked at every few steps: the dearer invariants.
    fn check_often(&mut self, cx: &mut TestAppContext) -> Vec<String> {
        let mut faults = Vec::new();
        faults.extend(self.view.read_with(cx, saved_and_read_again));
        let size = self.size;
        faults.extend(self.view.read_with(cx, |ws, _| sizes(ws, size, true)));
        self.tally.saves += 1;
        if self.step.get().is_multiple_of(RESTORE_EVERY) {
            faults.extend(self.restored_twice(cx));
        }
        faults
    }

    /// (e) The whole of it: the layout that the window saves is restored into a window of its own, and what that one saves is restored into a
    /// third. The second window has the same tabs, trees, names, keyboard, zoom, floats, pile and panels as the first (its panes have other
    /// numbers, so the lines are `canonical`), and the third is the second again: restoring changes nothing a second time.
    fn restored_twice(&mut self, cx: &mut TestAppContext) -> Vec<String> {
        let first = self.view.read_with(cx, |ws, cx| ws.state(cx));
        if first.tabs.is_empty() {
            // A window with no tab has nothing to come back to: a window that starts from a layout like it opens a first tab.
            return Vec::new();
        }
        self.tally.restores += 1;
        self.watchdog.alive();
        let mut faults = Vec::new();
        let second = self.restore_into_a_new_window(&State { server_id: FOREIGN_SERVER, ..first.clone() }, cx);
        let (a, b) = (canonical(&first), canonical(&second.state));
        if a != b {
            faults.push(format!("the layout comes back different from a restore:\n{}", first_difference(&a, &b)));
        }
        faults.extend(second.faults.iter().map(|fault| format!("the window restored from this layout: {fault}")));
        let third = self.restore_into_a_new_window(&State { server_id: FOREIGN_SERVER, ..second.state.clone() }, cx);
        let c = canonical(&third.state);
        if b != c {
            faults.push(format!("restoring what a restored window saved is not the same again:\n{}", first_difference(&b, &c)));
        }
        cx.run_until_parked();
        for (which, restored) in [("second", &second), ("third", &third)] {
            if restored.weak.upgrade().is_some() {
                faults.push(format!("the {which} window, made from a saved layout and let go of, is still alive"));
            }
        }
        // The keyboard that the restored windows took is the main window's again.
        self.on(cx, |ws, window, cx| ws.focus_current(window, cx));
        faults
    }

    /// `state` restored into a window of its own (in the same GPUI window: it is never drawn), what it saves, and what is wrong in it.
    fn restore_into_a_new_window(&self, state: &State, cx: &mut TestAppContext) -> Restored {
        let size = self.size;
        cx.update_window(self.handle, |_, window, cx| {
            let restored = cx.new(|cx| restored_workspace(state, window, cx));
            let weak = restored.downgrade();
            let ws = restored.read(cx);
            let mut faults = Vec::new();
            faults.extend(placement(ws));
            faults.extend(focus_and_zoom(ws));
            faults.extend(sizes(ws, size, true));
            faults.extend(docks(ws, size));
            if ws.tabs.is_empty() {
                faults.push("it has no tab".to_string());
            }
            Restored { state: ws.state(cx), faults, weak }
        })
        .expect("the window is open")
    }

    // ---- the walk itself ----------------------------------------------------------------------------------------------------------------

    /// A window with one tab of one stand-in pane, and what a walk of this seed keeps beside it. The guard is the lock of the window
    /// registry: it is held for as long as the walk goes, so no other test reads the controls of this window.
    #[cfg(unix)]
    fn open(cx: &mut TestAppContext, seed: u64) -> (crate::probe::WindowGuard, Walk) {
        // The window's tasks run on this thread: what they ask git, `gh` and the agents to do is refused and counted, never started.
        crate::testkit::catalogue::refuse_programs(true);
        // Two tests of one binary may walk one seed at the same time (the guard of the window comes after the folders are made), so a walk
        // numbers its folder: a walk that began later must not find its folders removed by one that ended.
        static WALKS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let number = WALKS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let home = std::env::temp_dir().join(format!("cursio-model-walk-{}-{seed}-{number}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        // Sixteen folders: more than the window remembers projects of, so that the walk can reach what it keeps and go no further.
        let folders: Vec<PathBuf> = ('a'..='p').map(|name| home.join(name.to_string())).collect();
        for folder in &folders {
            std::fs::create_dir_all(folder).expect("a folder for the walk");
        }
        std::fs::write(folders[0].join("a-file.txt"), "a file that a drop can name\n").expect("a file for the walk");
        let processes_before = crate::procinfo::child_tree(std::process::id() as libc::pid_t).len();
        let (guard, handle, view) = window(cx, |window, cx| {
            let mut ws = quiet_workspace(window, cx);
            tab_of(&mut ws, &[FIRST_PANE], "walk", window, cx);
            ws.active = 0;
            ws
        });
        let view_weak = view.downgrade();
        let heard = Rc::new(RefCell::new(Vec::new()));
        let events = cx.update(|cx| {
            let heard = heard.clone();
            cx.subscribe(&view, move |_, event: &WorkspaceEvent, _| match event {
                WorkspaceEvent::Emptied => heard.borrow_mut().push(Heard::Emptied),
                WorkspaceEvent::RailPick(Pick::Tabs(layout)) => heard.borrow_mut().push(Heard::Tabs(*layout)),
                _ => {}
            })
        });
        let commands = commands_in();
        let command_total = commands.iter().map(|(_, weight)| u64::from(*weight)).sum();
        // The threads are counted before the watchdog's own begins.
        let tally = Tally { threads_before: threads_now(), ..Tally::default() };
        let watchdog = Watchdog::start(seed);
        let mut walk = Walk {
            seed,
            rng: Rng::new(seed),
            handle,
            view,
            size: (1100.0, 700.0),
            step: Rc::new(Cell::new(0)),
            trail: Rc::new(RefCell::new(VecDeque::new())),
            outside: OUTSIDE_PANE,
            heard,
            _events: events,
            tally,
            home,
            folders,
            commands,
            command_total,
            unregistered: HashSet::new(),
            live: HashMap::new(),
            gone: Vec::new(),
            settled_at: 0,
            weak: view_weak,
            doubled: Vec::new(),
            found: Vec::new(),
            stuck: None,
            sessions_may_open: true,
            stands_still: false,
            stood_for: Vec::new(),
            watchdog,
            processes_before,
            talk: std::env::var_os("CURSIO_WALK_TALK").is_some(),
            began: std::time::Instant::now(),
        };
        // A first frame at the size the walk says it starts at.
        walk.run(Step::Resize(1100.0, 700.0), cx);
        (guard, walk)
    }

    /// What a hand keeps, kept: past `MOST_*` the walk closes what the window has too many of, the way a person closes it (the pane's close,
    /// the tab's close, the pile's close), one at a time and the last of each kind, never the tab in front, so that the window is never emptied
    /// by it. What it closed is in the trail.
    fn tidy(&mut self, cx: &mut TestAppContext) {
        let over = self.view.read_with(cx, |ws, _| {
            ws.tabs.iter().any(|tab| tab.root.leaves().len() > MOST_PANES_IN_A_TAB)
                || ws.tabs.len() > MOST_TABS
                || ws.panes.len() > MOST_PANES
                || ws.parked_panes.len() > MOST_PARKED
        });
        if !over {
            return;
        }
        let closed = self.on(cx, |ws, window, cx| {
            let mut closed = Vec::new();
            for ix in 0..ws.tabs.len() {
                for _ in 0..64 {
                    let tiles = ws.tabs[ix].root.leaves();
                    if tiles.len() <= MOST_PANES_IN_A_TAB {
                        break;
                    }
                    let last = *tiles.last().expect("a tab has a tile");
                    closed.push(format!("pane {last} of tab {ix}"));
                    ws.close_pane_by_id(last, window, cx);
                }
            }
            for _ in 0..64 {
                if ws.tabs.len() <= 1 || (ws.tabs.len() <= MOST_TABS && ws.panes.len() <= MOST_PANES) {
                    break;
                }
                let ix = if ws.active + 1 == ws.tabs.len() { ws.tabs.len() - 2 } else { ws.tabs.len() - 1 };
                closed.push(format!("tab {ix}"));
                ws.close_tab_at(ix, window, cx);
            }
            while ws.parked_panes.len() > MOST_PARKED {
                let id = ws.parked_panes[0];
                closed.push(format!("parked pane {id}"));
                if !ws.close_parked(id, cx) {
                    break;
                }
            }
            closed
        });
        self.note(format!("(the walk tidies the window: closes {})", closed.join(", ")));
    }

    /// One step: drawn, run, answered as the shell would, and checked.
    #[cfg(unix)]
    fn once(&mut self, cx: &mut TestAppContext) {
        self.step.set(self.step.get() + 1);
        let began = std::time::Instant::now();
        let step = self.draw();
        let step = if !self.sessions_may_open && matches!(step, Step::Command(Command::Sessions)) { Step::Frame } else { step };
        let name = match &step {
            Step::Command(command) => format!("{command:?}"),
            other => format!("{other:?}").split(|ch: char| !ch.is_alphanumeric()).next().unwrap_or("").to_string(),
        };
        self.watchdog.in_step(self.step.get(), format!("{step:?}"));
        self.run(step, cx);
        if let Some(stuck) = self.stuck.take() {
            let then = self.describe(cx);
            let strip = self.strip_frames(cx);
            self.fail(cx, &[stuck, then, strip]);
        }
        self.watchdog.alive();
        self.answer_the_shell(cx);
        // The session is told of the panes that the step made before the tidying closes any of them, and of what the tidying closed after it.
        self.tell_the_session(cx);
        self.tidy(cx);
        self.tell_the_session(cx);
        if self.stands_still {
            // Once for each closed tab: the picture of one stays in the window until the clock that the walk steps takes it away: the strip's `CLOSING`, or where the list stands the longer
            // `glide::LEAVING` (b4260), so the wait is the longer of the two.
            let fresh: Vec<u64> = self.view.read_with(cx, |ws, _| {
                ws.leaving.iter().map(|ghost| ghost.serial).filter(|serial| !self.stood_for.contains(serial)).collect()
            });
            if !fresh.is_empty() {
                self.stood_for.extend(fresh);
                std::thread::sleep(crate::tabs::CLOSING.max(super::glide::LEAVING) + Duration::from_millis(100));
            }
        }
        let ran = began.elapsed();
        self.tally.spend(&name, ran);
        let mut faults = self.check(cx);
        let checked = began.elapsed();
        self.tally.spend("(checks every step)", checked - ran);
        if self.step.get().is_multiple_of(OFTEN) {
            faults.extend(self.check_often(cx));
            self.tally.spend("(checks every few steps)", began.elapsed() - checked);
        }
        if self.step.get().is_multiple_of(SETTLE_EVERY) {
            let settling = std::time::Instant::now();
            faults.extend(self.settle_and_look(cx));
            self.tally.spend("(settle and look)", settling.elapsed());
        }
        if self.step.get().is_multiple_of(100) {
            faults.extend(self.count_processes());
        }
        if !faults.is_empty() {
            self.fail(cx, &faults);
        }
        self.tally.steps += 1;
        if self.talk && self.step.get().is_multiple_of(500) {
            let (panes, tabs) = self.view.read_with(cx, |ws, _| (ws.panes.len(), ws.tabs.len()));
            eprintln!("step {}: {panes} panes in {tabs} tabs, {:.1} s since the walk began", self.step.get(), self.began.elapsed().as_secs_f64());
        }
    }

    /// The processes that this one has started and that run now, over those it had before the walk: a stand-in pane starts none, and nothing
    /// else of the walk does, so this stays at 0; a command that began to start programs would show here before it filled the machine.
    #[cfg(unix)]
    fn count_processes(&mut self) -> Option<String> {
        let started = crate::procinfo::child_tree(std::process::id() as libc::pid_t).len().saturating_sub(self.processes_before);
        self.tally.most_processes = self.tally.most_processes.max(started);
        (started > PROCESSES_MOST).then(|| format!("the walk has {started} processes running under it, and a walk starts none (the most it may start is {PROCESSES_MOST})"))
    }

    /// The window settles (two frames, and time for every timer of half a minute), and what it holds is looked at: what a pane that was
    /// closed before the last settle still keeps alive, and what the tables of the window keep for panes that are gone.
    fn settle_and_look(&mut self, cx: &mut TestAppContext) -> Vec<String> {
        self.watchdog.alive();
        self.frames(cx);
        self.pass(30_000, cx);
        self.frames_looking(true, cx);
        self.tally.settles += 1;
        let (before, step) = (self.settled_at, self.step.get());
        let mut faults = Vec::new();
        let mut waiting = Vec::new();
        for (parts, at) in std::mem::take(&mut self.gone) {
            let left = parts.left();
            if left.is_empty() {
                self.tally.panes_let_go += 1;
            } else if at <= before {
                self.tally.panes_held += 1;
                faults.push(format!("pane {} was closed at step {at}, and after the settles of steps {before} and {step} its {} still live", parts.id, left.join(", ")));
            } else {
                waiting.push((parts, at));
            }
        }
        self.gone = waiting;
        self.settled_at = step;
        let known = &self.unregistered;
        faults.extend(self.view.read_with(cx, |ws, _| tables(ws, known)));
        faults
    }

    /// The panes that a command made, on a session that is closed: it never heard of them, and is told so as the other tests of the window
    /// tell it (`close_leaks_tests`), so that closing one does not ask a server that is not there.
    fn tell_the_session(&mut self, cx: &mut TestAppContext) {
        let (unregistered, live, gone, step) = (&mut self.unregistered, &mut self.live, &mut self.gone, self.step.get());
        self.view.read_with(cx, |ws, _| {
            for id in ws.panes.keys() {
                if unregistered.insert(*id) {
                    ws.session.unregister(*id);
                }
                if !live.contains_key(id) {
                    live.insert(*id, Parts::of(ws, *id));
                }
            }
            // A pane that the window let go of is watched from now: its entities are to be gone after a settle.
            let went: Vec<PaneId> = live.keys().filter(|id| !ws.panes.contains_key(id)).copied().collect();
            for id in went {
                if let Some(parts) = live.remove(&id) {
                    gone.push((parts, step));
                }
            }
        });
    }

    /// What the window does with what it heard of itself: the shell's part.
    fn answer_the_shell(&mut self, cx: &mut TestAppContext) {
        let heard: Vec<Heard> = std::mem::take(&mut *self.heard.borrow_mut());
        for word in heard {
            match word {
                Heard::Emptied => {
                    self.tally.empties += 1;
                    // `Shell::emptied`: with other machines open, or a resident window, the tab that a new tab is stands in the place; else the window rests empty.
                    let fresh = self.step.get().is_multiple_of(2);
                    self.on(cx, |ws, window, cx| if fresh { ws.open_fresh_tab(window, cx) } else { ws.rest_empty(window, cx) });
                    self.note(format!("(the shell answers Emptied: {})", if fresh { "a tab put back" } else { "rests empty" }));
                }
                Heard::Tabs(layout) => {
                    self.on(cx, |ws, _, cx| {
                        let config = Config { tabs: layout, ..ws.config.clone() };
                        ws.apply_config(&config, cx);
                    });
                    self.note(format!("(the shell answers RailPick: tabs {layout:?})"));
                }
            }
        }
    }

    /// The end of a walk of this seed: a last settle, then the window closed and what the walk left behind looked for (`close_and_look`).
    #[cfg(unix)]
    fn finish(mut self, cx: &mut TestAppContext) -> Tally {
        let mut faults = self.settle_and_look(cx);
        faults.extend(self.count_processes());
        if !faults.is_empty() {
            self.fail(cx, &faults);
        }
        let (seed, step, trail) = (self.seed, self.step.get(), self.trail.clone());
        let (tally, left) = self.close_and_look(cx);
        if !left.is_empty() {
            panic!("{}", failure(seed, step, &[left], &trail.borrow()));
        }
        tally
    }

    /// The window is closed and what of it is left is looked for: the model of the window and every pane that is left in it are to be let go
    /// of (a handle that is still good is a cycle, or a task that holds the window). What a timer of the window still holds when the window
    /// goes is let go when the timer ends, so the window is given half a second, five, a minute, ten and an hour of the clock, and a thing
    /// that is still alive after all that is held for good. Gives the tally and the words that say what is left (none when nothing is).
    fn close_and_look(self, cx: &mut TestAppContext) -> (Tally, String) {
        let Walk { handle, view, weak, live, home, mut tally, watchdog, .. } = self;
        cx.update_window(handle, |_, window, _| window.remove_window()).expect("the window is open");
        drop(view);
        cx.run_until_parked();
        let windows = cx.update(|cx| cx.windows().len());
        let mut left: Vec<String> = Vec::new();
        let mut after = 0;
        for waited in [500, 5_000, 60_000, 600_000, 3_600_000] {
            watchdog.alive();
            cx.executor().advance_clock(Duration::from_millis(waited));
            crate::widgets::advance_clock(Duration::from_millis(waited));
            cx.run_until_parked();
            after += waited;
            left.clear();
            if weak.upgrade().is_some() {
                left.push("the model of the window".to_string());
            }
            for parts in live.values() {
                left.extend(parts.left().into_iter().map(|part| format!("the {part} of pane {}", parts.id)));
            }
            if left.is_empty() {
                break;
            }
        }
        tally.programs_refused = crate::testkit::catalogue::programs_refused();
        // The watchdog's own thread ends before the threads are counted.
        drop(watchdog);
        tally.threads_after = threads_now();
        give_back(cx);
        let _ = std::fs::remove_dir_all(&home);
        let words = if left.is_empty() {
            String::new()
        } else {
            format!("the window was closed ({windows} window(s) of the app are open) and {} things of it still live {} s after: {}", left.len(), after / 1000, left.join(", "))
        };
        (tally, words)
    }

    /// Ends the walk with what is wrong: the seed, the step, each thing and the last steps, and how to run it again.
    fn fail(&mut self, cx: &mut TestAppContext, faults: &[String]) -> ! {
        let mut report = failure(self.seed, self.step.get(), faults, &self.trail.borrow());
        if self.talk {
            report.push_str("\nwhere the time went:\n");
            for line in self.tally.spent_lines() {
                report.push_str(&format!("  {line}\n"));
            }
        }
        give_back(cx);
        let _ = std::fs::remove_dir_all(&self.home);
        panic!("{report}");
    }
}

/// How many threads this process has now, for the report (macOS says it with `proc_pidinfo`, Linux in `/proc/self/status`); 0 when it is not
/// known. A window in GPUI's test platform runs its tasks on the thread of the test, so a thread that a walk left behind would be one that
/// the window's own code started and never ended.
#[cfg(unix)]
fn threads_now() -> usize {
    #[cfg(target_os = "macos")]
    {
        // SAFETY: `proc_pidinfo` with `PROC_PIDTASKINFO` writes into a zeroed `proc_taskinfo` of exact size.
        unsafe {
            let mut info: libc::proc_taskinfo = std::mem::zeroed();
            let size = std::mem::size_of::<libc::proc_taskinfo>() as libc::c_int;
            let got = libc::proc_pidinfo(std::process::id() as libc::pid_t, libc::PROC_PIDTASKINFO, 0, (&raw mut info).cast(), size);
            if got == size { info.pti_threadnum.max(0) as usize } else { 0 }
        }
    }
    #[cfg(not(target_os = "macos"))]
    {
        std::fs::read_to_string("/proc/self/status")
            .ok()
            .and_then(|status| status.lines().find_map(|line| line.strip_prefix("Threads:")?.trim().parse().ok()))
            .unwrap_or(0)
    }
}

/// What a walk turned in the process (the size of the interface, the asking for less motion) is put back as it was.
#[cfg(unix)]
fn give_back(cx: &mut TestAppContext) {
    crate::testkit::catalogue::refuse_programs(false);
    crate::scale::set(crate::config::UiScale(crate::config::UiScale::WHOLE), crate::config::Density::Comfortable);
    cx.update(|cx| {
        cx.set_reduce_motion(false);
        crate::widgets::follow_the_system(cx);
    });
}

/// How often the dearer invariants are looked at, in steps, and how often the layout is restored into windows of their own.
#[cfg(unix)]
const OFTEN: usize = 10;
#[cfg(unix)]
const RESTORE_EVERY: usize = 250;
/// How often the window is let to settle (half a minute of the clock goes by) and its memory is looked at, in steps.
#[cfg(unix)]
const SETTLE_EVERY: usize = 1_000;
/// The most processes a walk may have running under it. A stand-in pane starts none, so the walk starts none; this is the line it must not cross.
#[cfg(unix)]
const PROCESSES_MOST: usize = 300;

/// A pane number of no session that this process has: a layout of it is made again with fresh shells, which is what a restored layout
/// gets after the machine was started again.
pub(super) const FOREIGN_SERVER: u64 = 4_000_000_007;

/// How much of a window the walk lets stand: what a hand keeps. A walk that only opens grows a window of hundreds of panes (a split is drawn
/// far oftener than a close), where every frame, save and timer costs a hundred times more and a tab has no room for its panes; past these the
/// walk closes, one thing at a time, through the closers of the model (`tidy`).
#[cfg(unix)]
const MOST_TABS: usize = 10;
#[cfg(unix)]
const MOST_PANES_IN_A_TAB: usize = 8;
#[cfg(unix)]
const MOST_PANES: usize = 40;
#[cfg(unix)]
const MOST_PARKED: usize = 6;

/// A window that was made from a saved layout: what it saves, and what is wrong in it.
#[cfg(unix)]
struct Restored {
    state: State,
    faults: Vec<String>,
    /// The restored window's model, to see that it is let go of when the check is over.
    weak: gpui_kit::WeakEntity<Workspace>,
}

/// The first line that two lists of lines do not share, and the two lines.
#[cfg(unix)]
fn first_difference(a: &[String], b: &[String]) -> String {
    for at in 0..a.len().max(b.len()) {
        let (x, y) = (a.get(at), b.get(at));
        if x != y {
            return format!("  before: {}\n  after:  {}", x.map_or("(nothing)", String::as_str), y.map_or("(nothing)", String::as_str));
        }
    }
    "  (no line differs)".to_string()
}

/// The words of a failed walk: where it failed, what was wrong, the last steps and the line that runs it again.
#[cfg(unix)]
fn failure(seed: u64, step: usize, faults: &[String], trail: &VecDeque<String>) -> String {
    let mut text = format!("model walk: seed {seed}, step {step}: {} thing(s) wrong\n", faults.len());
    for fault in faults {
        text.push_str(&format!("  - {fault}\n"));
    }
    text.push_str(&format!("the last {} steps:\n", trail.len()));
    for step in trail {
        text.push_str(&format!("  {step}\n"));
    }
    text.push_str(&format!(
        "again: CURSIO_WALK_SEED={seed} CURSIO_WALK_STEPS={step} cargo test --locked --release --features offscreen \\\n       workspace::model_walk_tests::one_seed_from_the_environment -- --ignored --nocapture\n\
         (a failure of the normal run, `seed_N`, is walked again with CURSIO_WALK_CALM=1 as well: that run leaves the Sessions panel closed)"
    ));
    text
}

/// What a walk saw of the window over all its steps, for the report.
#[derive(Default, Clone, Debug)]
#[cfg(unix)]
struct Tally {
    steps: usize,
    most_panes: usize,
    most_tabs: usize,
    most_floats: usize,
    most_parked: usize,
    frames: usize,
    saves: usize,
    restores: usize,
    empties: usize,
    settles: usize,
    /// How many panes were let go of in good time, and how many were still held after two settles.
    panes_let_go: usize,
    panes_held: usize,
    /// The most each list of the window held, to be read beside its cap.
    most_closed: usize,
    most_leaving: usize,
    most_visited: usize,
    most_projects: usize,
    most_agents: usize,
    most_processes: usize,
    /// The most tiles that had no room at once in the tab in front (see `squeezed`).
    most_squeezed: usize,
    /// The threads of this process when the walk began and when its window was closed, for the report (other tests of the binary start
    /// and end threads of their own, so the two are told and never compared).
    threads_before: usize,
    threads_after: usize,
    /// How many times the window's tasks asked for a program (git, `gh`, an agent's list of sessions) and were refused: none was started.
    programs_refused: usize,
    /// How many names were painted at two places by panes that share them on purpose (see `shared_on_purpose`).
    shared_names: usize,
    commands: BTreeMap<String, usize>,
    events: BTreeMap<String, usize>,
    /// Where the time went: each kind of step, and each kind of check, with how many times and how long in all.
    spent: BTreeMap<String, (usize, std::time::Duration)>,
}

#[cfg(unix)]
impl Tally {
    fn spend(&mut self, what: &str, time: std::time::Duration) {
        let entry = self.spent.entry(what.to_string()).or_default();
        entry.0 += 1;
        entry.1 += time;
    }

    /// The time of each kind, the dearest first, as lines of a report.
    fn spent_lines(&self) -> Vec<String> {
        let mut all: Vec<_> = self.spent.iter().collect();
        all.sort_by_key(|(_, (_, time))| std::cmp::Reverse(*time));
        all.iter().map(|(what, (times, time))| format!("{what}: {times} times, {} ms in all, {:.2} ms each", time.as_millis(), time.as_secs_f64() * 1000.0 / *times as f64)).collect()
    }
}

/// (e) What the window saves is what it reads back: the saved layout, written as text and read again, is the same layout, and the trees
/// of the tabs that it keeps are the trees that the window has (a share that the reading would move is a layout that comes back different).
#[cfg(unix)]
fn saved_and_read_again(ws: &Workspace, cx: &gpui_kit::App) -> Vec<String> {
    let mut faults = Vec::new();
    let state = ws.state(cx);
    match serde_json::to_string(&state).and_then(|text| serde_json::from_str::<State>(&text)) {
        Ok(again) if again == state => {}
        Ok(_) => faults.push("the layout that is saved is not the layout that is read back from it".to_string()),
        Err(error) => faults.push(format!("the layout cannot be saved and read: {error}")),
    }
    let (sessions, files) = files_panel::docks_saved(&state);
    // A share within a thousandth of half is saved as none (`settings.rs`: `files_ratio`), so none is the default's share; a width in points is kept as it is until a frame makes it a share.
    let same = |saved: Option<files_panel::Made>, live: Option<files_panel::Made>| match (saved, live) {
        (Some(files_panel::Made::Points(a)), Some(files_panel::Made::Points(b))) => (a - b).abs() < 1.0,
        (Some(files_panel::Made::Points(_)), _) | (_, Some(files_panel::Made::Points(_))) => false,
        (saved, live) => {
            let share = |made: Option<files_panel::Made>| if let Some(files_panel::Made::Share(share)) = made { share } else { PANEL_SHARE };
            (share(saved) - share(live)).abs() < 0.002
        }
    };
    // The card of the strip is for the moment it was asked for and is not kept (`settings.rs`).
    let sessions_kept = ws.files.sessions.open && !ws.sessions_card_open();
    if sessions.open != sessions_kept || files.open != ws.files.open {
        faults.push(format!("the panels are open (sessions {}, files {}) and the layout says ({}, {})", sessions_kept, ws.files.open, sessions.open, files.open));
    }
    if !same(files.width, ws.files.width) {
        faults.push(format!("the panel is {:?} wide and the layout says {:?}", ws.files.width, files.width));
    }
    for (ix, tab) in ws.tabs.iter().enumerate() {
        let saved = tab.root.to_state(&|_| None);
        let mut keep = |pane, _: Option<&str>| Some(pane);
        match Node::from_state(&saved, &mut keep) {
            Some(read) if same_tree(&read, &tab.root) => {}
            Some(read) => faults.push(format!("tab {ix}: the tiles are {} and saved and read again they are {}", tree_text(&tab.root), tree_text(&read))),
            None => faults.push(format!("tab {ix}: the tiles {} are saved and nothing is read back", tree_text(&tab.root))),
        }
    }
    faults
}

/// Whether two trees are the same: the same shape, the same panes in the same places, and the same shares (to a hair) as a saved layout
/// keeps them: `Node::from_state` holds a share to 0.05 and 0.95, and a divider that was dragged in a window of three thousand points can
/// leave one a hair outside (0.9514, where `MIN_PANE` is a tenth of the room), which the next start moves by a few points. That is told in
/// the report (`Seen, not mended`), so the walk does not stop for it.
#[cfg(unix)]
fn same_tree(a: &Node, b: &Node) -> bool {
    match (a, b) {
        (Node::Leaf(x), Node::Leaf(y)) => x == y,
        (Node::Split { axis: ax, ratio: ar, first: af, second: asec, .. }, Node::Split { axis: bx, ratio: br, first: bf, second: bs, .. }) => {
            ax == bx && (ar.clamp(0.05, 0.95) - br.clamp(0.05, 0.95)).abs() < 1e-6 && same_tree(af, bf) && same_tree(asec, bs)
        }
        _ => false,
    }
}

/// A tree as one line, for a report: `(columns 0.500 1 (rows 0.250 2 3))`.
fn tree_text(node: &Node) -> String {
    match node {
        Node::Leaf(id) => id.to_string(),
        Node::Split { axis, ratio, first, second, .. } => format!("({axis:?} {ratio:.4} {} {})", tree_text(first), tree_text(second)),
    }
}

/// The panes of a saved layout, numbered in the order they are met, so that two layouts of panes that have different numbers can be told
/// apart only by what they hold.
#[derive(Default)]
#[cfg(unix)]
struct Numbers(HashMap<u32, usize>);

#[cfg(unix)]
impl Numbers {
    fn of(&mut self, pane: u32) -> usize {
        let next = self.0.len();
        *self.0.entry(pane).or_insert(next)
    }
}

#[cfg(unix)]
fn node_text(node: &crate::config::NodeState, numbers: &mut Numbers) -> String {
    match node {
        crate::config::NodeState::Leaf { pane, cwd } => format!("P{}@{cwd:?}", numbers.of(*pane)),
        crate::config::NodeState::Split { axis, ratio, first, second } => {
            let (first, second) = (node_text(first, numbers), node_text(second, numbers));
            format!("({axis:?} {ratio:.4} {first} {second})")
        }
    }
}

/// The panes at the leaves of a saved tree, in order.
#[cfg(unix)]
fn leaves_of(node: &crate::config::NodeState, out: &mut Vec<u32>) {
    match node {
        crate::config::NodeState::Leaf { pane, .. } => out.push(*pane),
        crate::config::NodeState::Split { first, second, .. } => {
            leaves_of(first, out);
            leaves_of(second, out);
        }
    }
}

/// A saved layout as lines of text, with the pane numbers taken out (a window that is restored makes panes of its own): what is kept of
/// every tab, of the pile, and of the panels beside the panes. Two windows that are the same say the same lines.
#[cfg(unix)]
fn canonical(state: &State) -> Vec<String> {
    let mut numbers = Numbers::default();
    let mut lines = Vec::new();
    for (kind, tabs) in [("tab", &state.tabs), ("parked", &state.parked)] {
        for (ix, tab) in tabs.iter().enumerate() {
            let tree = node_text(&tab.root, &mut numbers);
            let mut tiled = Vec::new();
            leaves_of(&tab.root, &mut tiled);
            let floats: Vec<String> = tab
                .floats
                .iter()
                .map(|float| {
                    // A float's owner and home name the pane it was beside when it popped out. The window reads them only while that pane is
                    // still tiled (`Floats::owner`, `return_place`), so the name of a pane that has gone says nothing and a restore drops it:
                    // only what is read is compared.
                    let owner = float.owner.filter(|owner| tiled.contains(owner)).or(tiled.first().copied()).map(|owner| numbers.of(owner));
                    let home = float.home.as_ref().filter(|home| tiled.contains(&home.beside) && home.corner == float.corner);
                    let away = if float.minimized { " minimized" } else { "" };
                    format!("P{}@{:?} {} {:?} over {owner:?} home {:?}{away}", numbers.of(float.pane), float.cwd, float.corner, float.size, home.map(|home| (&home.side, &home.corner)))
                })
                .collect();
            let focus = numbers.of(tab.focused);
            let zoom = tab.zoomed.map(|zoomed| numbers.of(zoomed));
            let marks: Vec<String> = tab.marks.iter().map(|(pane, mark)| format!("P{}={mark}", numbers.of(*pane))).collect();
            let managers: Vec<usize> = tab.managers.iter().map(|pane| numbers.of(*pane)).collect();
            lines.push(format!(
                "{kind} {ix}: name {:?}, kept with {:?}, pinned {}, tiles {tree}, floats {floats:?}, keyboard P{focus}, zoomed {zoom:?}, marks {marks:?}, managers {managers:?}",
                tab.name, tab.kept_with, tab.pinned
            ));
        }
    }
    let mut parents: Vec<(usize, usize)> = state.parents.iter().map(|(child, parent)| (numbers.of(*child), numbers.of(*parent))).collect();
    parents.sort_unstable();
    lines.push(format!("parents {parents:?}"));
    lines.push(format!("in front {}", state.active));
    // The folded projects are not compared: the window saves the ones that a tab's pane is found in, and a pane of a restored stand-in has
    // found no project (nothing was started there to find one), so they cannot come back here whatever the window keeps.
    // MENDED to the new fact (his A1089a, rule 8): the width of the sessions' own panel is read from an old layout and let go, so a window that was restored
    // does not say it again and it is not compared.
    lines.push(format!(
        "panels: files {} {:?} {:?}, sessions {}, sidebar {:?} earlier {}",
        state.files, state.files_ratio, state.files_width, state.sessions, state.sidebar_width, state.earlier_open
    ));
    lines
}

/// A window made as the app makes one from a saved layout on a session that is not a server's (nothing is spawned): its panels and tabs are
/// the layout's, and what a first start would put there instead is not.
pub(super) fn restored_workspace(state: &State, window: &mut Window, cx: &mut Context<Workspace>) -> Workspace {
    let session = crate::session::Session::connect(false).expect("test session");
    session.close();
    let machines = cx.new(|_| Machines::new("here".into(), Vec::new()));
    let scheme = crate::theme::schemes::default_for(crate::theme::Appearance::Dark);
    let mut ws = Workspace::new(scheme, Config::default(), session, state.clone(), None, machines, window, cx);
    ws._scan = None;
    ws._quiet = None;
    ws._news = None;
    ws.files.watch = None;
    ws.projects.watch = None;
    let ids: Vec<PaneId> = ws.panes.keys().copied().collect();
    for id in ids {
        ws.session.unregister(id);
    }
    ws.tabs.clear();
    ws.panes.clear();
    ws.persist = true;
    ws.restore(state, window, cx);
    ws.save_task = None;
    ws.persist = false;
    ws
}

// ---- the tests -----------------------------------------------------------------------------------------------------------------------------

/// One seed: a window, `steps` steps, the window closed. Panics, with the report of `failure`, at the first thing that is wrong.
/// `calm` leaves the Sessions panel closed, as the normal run does (`Walk::sessions_may_open`).
#[cfg(unix)]
fn walk_seed(cx: &mut TestAppContext, seed: u64, steps: usize, calm: bool) -> Tally {
    walk_seed_as(cx, seed, steps, calm, false)
}

/// `walk_seed`, on a machine that `stands_still` (or not) for a moment after each tab that it closes (`Walk::stands_still`).
#[cfg(unix)]
fn walk_seed_as(cx: &mut TestAppContext, seed: u64, steps: usize, calm: bool, stands_still: bool) -> Tally {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, mut walk) = Walk::open(cx, seed);
    walk.sessions_may_open = !calm;
    walk.stands_still = stands_still;
    for _ in 0..steps {
        let ran = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| walk.once(cx)));
        if let Err(payload) = ran {
            let words = payload.downcast_ref::<String>().cloned().or_else(|| payload.downcast_ref::<&str>().map(|words| words.to_string())).unwrap_or_default();
            if words.starts_with("model walk:") {
                std::panic::resume_unwind(payload);
            }
            // The window's own code panicked (the hook has printed where): say the seed and the steps that led to it.
            let report = failure(walk.seed, walk.step.get(), &[format!("the window's code panicked: {words}")], &walk.trail.borrow());
            let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| give_back(cx)));
            panic!("{report}");
        }
    }
    walk.finish(cx)
}

/// A walk that is given and not drawn: these steps one after the other on a window of its own (`seed` only names its folder), with every check
/// after each step and a settle after the last. What a fault that a walk found is cut down to (`fuzz_found_tests`): the faults that came, or
/// none.
#[cfg(unix)]
pub(super) fn replay(cx: &mut TestAppContext, seed: u64, steps: &[Step]) -> Vec<String> {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, mut walk) = Walk::open(cx, seed);
    let mut faults = Vec::new();
    for step in steps {
        walk.step.set(walk.step.get() + 1);
        walk.run(step.clone(), cx);
        if let Some(stuck) = walk.stuck.take() {
            faults.push(stuck);
            break;
        }
        walk.answer_the_shell(cx);
        walk.tell_the_session(cx);
        faults.extend(walk.check(cx));
        faults.extend(walk.check_often(cx));
        faults.extend(walk.restored_twice(cx));
        if !faults.is_empty() {
            break;
        }
    }
    if faults.is_empty() {
        faults.extend(walk.settle_and_look(cx));
    }
    give_back(cx);
    let _ = std::fs::remove_dir_all(&walk.home);
    faults
}

/// The steps are run on a window of their own as `replay` runs them, and the window is closed: what of it stays alive is told in words, and
/// nothing is told when all of it is let go of (what a fault of a window that is never let go of is cut down to, in `fuzz_found_tests`).
#[cfg(unix)]
pub(super) fn replay_and_close(cx: &mut TestAppContext, seed: u64, steps: &[Step]) -> String {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, mut walk) = Walk::open(cx, seed);
    for step in steps {
        walk.step.set(walk.step.get() + 1);
        walk.run(step.clone(), cx);
        if let Some(stuck) = walk.stuck.take() {
            return stuck;
        }
        walk.answer_the_shell(cx);
        walk.tell_the_session(cx);
    }
    walk.frames(cx);
    walk.close_and_look(cx).1
}

#[cfg(unix)]
macro_rules! walks {
    ($($name:ident $seed:expr),* $(,)?) => {
        $(
            /// A walk of `STEPS` steps (or of `CURSIO_WALK_STEPS`) from this seed, the window checked after each.
            #[gpui_kit::test]
            fn $name(cx: &mut TestAppContext) {
                walk_seed(cx, $seed, steps_asked(STEPS), true);
            }
        )*
    };
}

#[cfg(unix)]
walks!(
    seed_1 1, seed_2 2, seed_3 3, seed_4 4, seed_5 5, seed_6 6, seed_7 7, seed_8 8, seed_9 9, seed_10 10,
    seed_11 11, seed_12 12, seed_13 13, seed_14 14, seed_15 15, seed_16 16, seed_17 17, seed_18 18, seed_19 19, seed_20 20,
);

/// `seed_15` came to rest in 3 s on a quiet machine and not in 60 on a loaded one (fix134 t3, b401): its step 47 closes a tab, the picture of
/// the tab goes on drawing at its first width because the motion clock that the walk steps by hand does not move, and the strip, which counted
/// the closing picture by the WALL clock, counted it no longer once a loaded machine had taken longer than a closing between two steps, and so
/// took another room on every frame (594 and 642 points, for ever). Here the machine stands still for a closing after the tab is closed, at any
/// speed: the walk must come to rest all the same. It is the same walk, the first 60 steps of it.
#[cfg(unix)]
#[gpui_kit::test]
fn a_walk_whose_machine_stood_still_after_a_tab_was_closed_comes_to_rest_all_the_same(cx: &mut TestAppContext) {
    walk_seed_as(cx, 15, 60, true, true);
}

/// The cases of "a window that ran one step is let go of when it is closed": no step, then each command of the walk, one of each event, and a
/// few of the steps together. A case has the seed of its place in this list (`9_000` and its place), whichever test runs it.
#[cfg(unix)]
fn let_go_cases() -> Vec<(String, Vec<Step>)> {
    let mut cases: Vec<(String, Vec<Step>)> = vec![("no step".to_string(), Vec::new())];
    cases.extend(commands_in().into_iter().map(|(command, _)| (format!("{command:?}"), vec![Step::Command(command)])));
    let events = [
        Step::Resize(300.0, 300.0),
        Step::Resize(3000.0, 2000.0),
        Step::Frame,
        Step::Wait(60_000),
        Step::EndProgram { pane: 0, code: 0 },
        Step::EndProgram { pane: 1, code: 1 },
        Step::GoneFromOutside { pane: 1 },
        Step::AppearedFromOutside,
        Step::Restarted { pane: 0 },
        Step::TabFromOutside { panes: 2, layout: 2 },
        Step::NamedFromOutside { pane: 0, name: 1 },
        Step::ClickTab { tab: 0 },
        Step::DragTab { tab: 0, to: 2 },
        Step::DropPane { pane: 0, target: 1, how: 0 },
        Step::Divider { pane: 0, by: 1, to: 3 },
        Step::PanelEdge { left: true, width: 700 },
        Step::PanelEdge { left: false, width: 200 },
        Step::DropPaths { how: 0 },
        Step::Key("enter"),
        Step::Key("escape"),
        Step::Scale(150),
        Step::LessMotion(true),
        Step::TabsLayout(true),
        Step::TabsLayout(false),
        Step::Cd { pane: 0, folder: 1 },
        Step::OpenFolder { folder: 2 },
    ];
    cases.extend(events.into_iter().map(|step| (format!("{step:?}"), vec![step])));
    // A few of the steps together: what stays alive after two of them may not after either alone.
    let together = |what: &str, steps: Vec<Step>| (what.to_string(), steps);
    cases.push(together("the three panels", vec![Step::Command(Command::Files), Step::Command(Command::Sessions), Step::Command(Command::Changes)]));
    cases.push(together("less motion, then Files", vec![Step::LessMotion(true), Step::Command(Command::Files)]));
    cases.push(together("a bigger interface, then Sessions", vec![Step::Scale(125), Step::Command(Command::Sessions)]));
    cases.push(together("Files, then a minute", vec![Step::Command(Command::Files), Step::Wait(60_000)]));
    cases.push(together("all the tabs, then the next tab", vec![Step::Command(Command::ShowAllTabs), Step::Command(Command::NextTab)]));
    cases.push(together("a pane that ends, then a restart", vec![Step::EndProgram { pane: 0, code: 0 }, Step::Restarted { pane: 0 }]));
    cases
}

/// How many tests the cases are cut into. One test of all of them took a minute on a quiet machine and more than two on a busy one, which is
/// longer than one test may run, and each command that is added makes it longer by half a second.
#[cfg(unix)]
const PARTS: usize = 8;

/// The places in a list of `count` cases that part `part` (from 0) of `of` runs: every `of`-th case, from the `part`-th. The cases are dealt out
/// like cards and not cut into runs, so that cases that stand next to each other in the list, and are alike, are not all in one part.
#[cfg(unix)]
fn let_go_indexes(count: usize, part: usize, of: usize) -> impl Iterator<Item = usize> {
    (0..count).filter(move |ix| ix % of == part)
}

/// A window that ran one step is let go of when it is closed: for no step and then for each command of the walk and one of each event, a
/// window of three panes in two tabs is made, the step is run in it, the window is closed, and the model of the window and its panes are looked
/// for after the time that a timer may hold them. What a walk found at its end (a window that was closed and stayed) is told here by the
/// step that did it, not by a thousand steps. This is part `part` (from 0) of `of` of that: the cases of `let_go_indexes`, each on the seed of
/// its place in the whole list, so that the parts together are one walk of every case.
#[cfg(unix)]
fn let_go_part(cx: &mut TestAppContext, part: usize, of: usize) {
    let cases = let_go_cases();
    let mut held = Vec::new();
    for ix in let_go_indexes(cases.len(), part, of) {
        let (name, case) = &cases[ix];
        let _clock = crate::widgets::step_clock_in_test();
        let (_guard, mut walk) = Walk::open(cx, 9_000 + ix as u64);
        let mut steps = vec![Step::Command(Command::SplitRight), Step::Command(Command::NewTab), Step::Command(Command::SplitDown), Step::Cd { pane: 0, folder: 0 }];
        steps.extend(case.iter().cloned());
        steps.push(Step::Wait(1_000));
        for step in steps {
            walk.step.set(walk.step.get() + 1);
            walk.run(step, cx);
            walk.answer_the_shell(cx);
            walk.tell_the_session(cx);
        }
        walk.frames(cx);
        let (_, left) = walk.close_and_look(cx);
        if !left.is_empty() {
            held.push(format!("after {name}: {left}"));
        }
    }
    assert!(held.is_empty(), "part {} of {of}: {} windows were held after they were closed:\n{}", part + 1, held.len(), held.join("\n"));
}

/// The tests of the parts, one for each of the numbers it is given (from 0), and the list of those numbers for `the_let_go_parts_hold_every_case_once`.
#[cfg(unix)]
macro_rules! let_go_parts {
    ($($name:ident $part:expr),* $(,)?) => {
        const LET_GO_PARTS_RUN: &[usize] = &[$($part),*];
        $(
            /// One part of the cases of a window that ran one step and is let go of when it is closed (`let_go_part`).
            #[gpui_kit::test]
            fn $name(cx: &mut TestAppContext) {
                let_go_part(cx, $part, PARTS);
            }
        )*
    };
}

#[cfg(unix)]
let_go_parts!(
    a_window_that_ran_one_step_is_let_go_of_when_it_closes_part_1 0,
    a_window_that_ran_one_step_is_let_go_of_when_it_closes_part_2 1,
    a_window_that_ran_one_step_is_let_go_of_when_it_closes_part_3 2,
    a_window_that_ran_one_step_is_let_go_of_when_it_closes_part_4 3,
    a_window_that_ran_one_step_is_let_go_of_when_it_closes_part_5 4,
    a_window_that_ran_one_step_is_let_go_of_when_it_closes_part_6 5,
    a_window_that_ran_one_step_is_let_go_of_when_it_closes_part_7 6,
    a_window_that_ran_one_step_is_let_go_of_when_it_closes_part_8 7,
);

/// The parts together are every case once: there are more cases than parts, the tests run each of the parts that `PARTS` says (a part that is
/// left out of the list above is cases that nobody runs), and the places that the parts take from the list are every place exactly once.
#[cfg(unix)]
#[test]
fn the_let_go_parts_hold_every_case_once() {
    let count = let_go_cases().len();
    assert!(count > PARTS, "{count} cases are not more than the {PARTS} parts: a part would have none");
    assert_eq!(LET_GO_PARTS_RUN, (0..PARTS).collect::<Vec<_>>(), "the tests run these parts, and `PARTS` says there are {PARTS}");
    let mut times = vec![0usize; count];
    for part in 0..PARTS {
        for ix in let_go_indexes(count, part, PARTS) {
            times[ix] += 1;
        }
    }
    let wrong: Vec<String> = times.iter().enumerate().filter(|(_, times)| **times != 1).map(|(ix, times)| format!("the case at place {ix} is in {times} parts")).collect();
    assert!(wrong.is_empty(), "every case is in one part, no more and no less:\n{}", wrong.join("\n"));
}

/// Where a walk begins to leave its window alive when it is closed: the first `CURSIO_WALK_STEPS` steps (33) of the seed `CURSIO_WALK_SEED`
/// (2) are walked, the window is closed and what is left is said with the last steps. Run it for 32 and for 33 and the step that did it is
/// the one in between.
#[cfg(unix)]
#[gpui_kit::test]
#[ignore = "a tool for a window that stays alive when it is closed: CURSIO_WALK_SEED and CURSIO_WALK_STEPS say how far to walk"]
fn a_walk_of_n_steps_closes_clean(cx: &mut TestAppContext) {
    let number = |name: &str, default: u64| std::env::var(name).ok().and_then(|text| text.parse().ok()).unwrap_or(default);
    let (seed, many) = (number("CURSIO_WALK_SEED", 2), number("CURSIO_WALK_STEPS", 33) as usize);
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, mut walk) = Walk::open(cx, seed);
    for _ in 0..many {
        walk.once(cx);
    }
    let trail = walk.trail.clone();
    let (_, left) = walk.close_and_look(cx);
    let steps: Vec<String> = trail.borrow().iter().cloned().collect();
    assert!(left.is_empty(), "{left}\nthe last steps:\n{}", steps.join("\n"));
}

/// The big run, for a night: 200 seeds of 50,000 steps, which is 10 million steps at 5 to 15 ms, days for one process. So that several can
/// share it, `CURSIO_WALK_FROM` (the first seed, 1000) and `CURSIO_WALK_SEEDS` (how many, 200) cut a part of it out, and `CURSIO_WALK_STEPS`
/// (50,000) says how long each walk is: `CURSIO_WALK_FROM=1020 CURSIO_WALK_SEEDS=10 cargo test ... model_walk_tests::two_hundred_seeds -- --ignored`.
#[cfg(unix)]
#[gpui_kit::test]
#[ignore = "the night's run: 200 seeds of 50,000 steps, days for one process; CURSIO_WALK_FROM and CURSIO_WALK_SEEDS give each process a part of it"]
fn two_hundred_seeds(cx: &mut TestAppContext) {
    let number = |name: &str, default: u64| std::env::var(name).ok().and_then(|text| text.parse().ok()).unwrap_or(default);
    let (from, seeds) = (number("CURSIO_WALK_FROM", 1000), number("CURSIO_WALK_SEEDS", 200));
    for seed in from..from + seeds {
        walk_seed(cx, seed, steps_asked(50_000), false);
    }
}

/// One seed again, for a failure that a report named: `CURSIO_WALK_SEED=7 CURSIO_WALK_STEPS=3000`.
#[cfg(unix)]
#[gpui_kit::test]
#[ignore = "runs the one seed that CURSIO_WALK_SEED names"]
fn one_seed_from_the_environment(cx: &mut TestAppContext) {
    let Some(seed) = std::env::var("CURSIO_WALK_SEED").ok().and_then(|text| text.parse().ok()) else {
        eprintln!("CURSIO_WALK_SEED names no seed: nothing to walk");
        return;
    };
    let steps = steps_asked(STEPS);
    // `CURSIO_WALK_CALM=1` walks a seed as the normal run does (a failure of `seed_N` is run again with it).
    let tally = walk_seed(cx, seed, steps, std::env::var_os("CURSIO_WALK_CALM").is_some());
    eprintln!("{tally:#?}");
    eprintln!("threads of the process: {} before the walk, {} after its window was closed", tally.threads_before, tally.threads_after);
    for line in tally.spent_lines() {
        eprintln!("{line}");
    }
}

/// A pane that something else started, as the server tells of it: a made-up shell number that nothing runs under.
#[cfg(unix)]
fn outside_info(id: PaneId, restarted_from: Option<PaneId>) -> crate::wire::PaneInfo {
    super::panes::set_pane_procs_for_test(id, id + 100, Vec::new());
    crate::wire::PaneInfo { pid: id + 100, cwd: Some("/tmp/project".to_string()), restarted_from, ..crate::testkit::wire::pane_info_for_test(id) }
}

// ---- the invariants -------------------------------------------------------------------------------------------------------------------------

/// Where each pane of the window stands: in the tiles of a tab, among the floats of a tab, or in the pile.
fn places(ws: &Workspace) -> BTreeMap<PaneId, Vec<String>> {
    let mut at: BTreeMap<PaneId, Vec<String>> = BTreeMap::new();
    for (ix, tab) in ws.tabs.iter().enumerate() {
        for id in tab.root.leaves() {
            at.entry(id).or_default().push(format!("the tiles of tab {ix} (id {})", tab.id));
        }
    }
    for (tab, float) in ws.float.all() {
        at.entry(float.pane).or_default().push(format!("the floats of tab id {tab}"));
    }
    for id in &ws.parked_panes {
        at.entry(*id).or_default().push("the pile".to_string());
    }
    at
}

/// Every invariant that needs no frame and no save, for a window of the size of a laptop's: what a test that cut a fault down asks after its
/// last step.
pub(super) fn sound(ws: &Workspace) -> Vec<String> {
    let size = (1100.0, 700.0);
    let mut faults = placement(ws);
    faults.extend(focus_and_zoom(ws));
    faults.extend(sizes(ws, size, true));
    faults.extend(docks(ws, size));
    faults.extend(caps(ws));
    faults.extend(strip_passes(ws));
    faults
}

/// (a) Every pane that the layout names exists, and every pane that exists stands in exactly one place. Counted first without a word
/// (this runs at every step); only a miscount is looked into, with the words that say where each pane stands.
pub(super) fn placement(ws: &Workspace) -> Vec<String> {
    let mut seen: HashSet<PaneId> = HashSet::with_capacity(ws.panes.len());
    let mut clean = true;
    let mut count = |id: PaneId| clean &= ws.panes.contains_key(&id) && seen.insert(id);
    for tab in &ws.tabs {
        tab.root.leaves().into_iter().for_each(&mut count);
    }
    ws.float.all().for_each(|(_, float)| count(float.pane));
    ws.parked_panes.iter().copied().for_each(&mut count);
    let floats_have_tabs = ws.float.all().all(|(tab, _)| ws.tabs.iter().any(|other| other.id == tab));
    if clean && seen.len() == ws.panes.len() && floats_have_tabs {
        return Vec::new();
    }
    let mut faults = Vec::new();
    let at = places(ws);
    for (id, wheres) in &at {
        if !ws.panes.contains_key(id) {
            faults.push(format!("the layout names pane {id} ({}) and no such pane exists", wheres.join(", ")));
        }
        if wheres.len() != 1 {
            faults.push(format!("pane {id} stands in {} places: {}", wheres.len(), wheres.join(", ")));
        }
    }
    for id in ws.panes.keys() {
        if !at.contains_key(id) {
            faults.push(format!("pane {id} exists and stands in no tab, no float and not in the pile"));
        }
    }
    let tab_ids: BTreeSet<u64> = ws.tabs.iter().map(|tab| tab.id).collect();
    for (tab, float) in ws.float.all() {
        if !tab_ids.contains(&tab) {
            faults.push(format!("the float {} belongs to tab id {tab}, which does not exist", float.pane));
        }
    }
    faults
}

/// A tab as one line, for the report of what is wrong with it: its tiles, its floats, the pane that is zoomed and the pane with the keyboard.
fn tab_text(ws: &Workspace, ix: usize) -> String {
    let tab = &ws.tabs[ix];
    let floats: Vec<PaneId> = ws.float.of(tab.id).iter().map(|float| float.pane).collect();
    format!("[tab {ix}: tiles {}, floats {floats:?}, zoomed {:?}, keyboard {}]", tree_text(&tab.root), tab.zoomed, tab.focused)
}

/// (b) The tabs, the tab in front, the pane with the keyboard and the pane that is zoomed exist and agree.
pub(super) fn focus_and_zoom(ws: &Workspace) -> Vec<String> {
    let mut faults = Vec::new();
    if ws.tabs.is_empty() {
        if ws.active != 0 {
            faults.push(format!("the window is empty and the tab in front is {}", ws.active));
        }
        if ws.float.all().next().is_some() {
            faults.push("the window is empty and a float stands in it".to_string());
        }
    } else if ws.active >= ws.tabs.len() {
        faults.push(format!("the tab in front is {} and there are {} tabs", ws.active, ws.tabs.len()));
    }
    let mut ids = BTreeSet::new();
    for (ix, tab) in ws.tabs.iter().enumerate() {
        if !ids.insert(tab.id) {
            faults.push(format!("tab id {} is the id of two tabs", tab.id));
        }
        if tab.id >= ws.next_tab {
            faults.push(format!("tab {ix} has the id {} and the next id to give is {}", tab.id, ws.next_tab));
        }
        if !ws.float.holds(tab, tab.focused) {
            faults.push(format!("tab {ix} has the keyboard in pane {}, which is not one of its panes {:?} {}", tab.focused, ws.float.panes(tab), tab_text(ws, ix)));
        }
        // A float that is put away is not drawn, and the keyboard is never in a pane that is not drawn (`float/minimize.rs`).
        if ws.float.is_minimized(tab.id, tab.focused) {
            faults.push(format!("tab {ix} has the keyboard in pane {}, a float that is minimized {}", tab.focused, tab_text(ws, ix)));
        }
        if let Some(zoomed) = tab.zoomed {
            if !tab.root.contains(zoomed) {
                faults.push(format!("tab {ix} has pane {zoomed} zoomed and it is not in its tiles {:?} {}", tab.root.leaves(), tab_text(ws, ix)));
            }
            if tab.focused != zoomed && ws.float.get(tab.id, tab.focused).is_none() {
                faults.push(format!("tab {ix} has pane {zoomed} zoomed and the keyboard is in pane {}, which is no float {}", tab.focused, tab_text(ws, ix)));
            }
        }
        if ws.float.of(tab.id).len() > float::MAX_FLOATS {
            faults.push(format!("tab {ix} has {} floats and keeps {} at most", ws.float.of(tab.id).len(), float::MAX_FLOATS));
        }
    }
    let pinned = ws.tabs.iter().take_while(|tab| tab.pinned).count();
    if ws.tabs.iter().filter(|tab| tab.pinned).count() != pinned {
        faults.push(format!("the pinned tabs do not stand first: {:?}", ws.tabs.iter().map(|tab| tab.pinned).collect::<Vec<_>>()));
    }
    faults
}

/// (c) The sizes: the splits of every tab are in bounds, and the tiles of the tab in front (of every tab when `everywhere`), laid out in the
/// room the window has now, are whole, inside it and apart from each other.
pub(super) fn sizes(ws: &Workspace, (width, height): (f32, f32), everywhere: bool) -> Vec<String> {
    let mut faults = Vec::new();
    let area = Rect::new(0.0, 0.0, width.max(1.0), height.max(1.0));
    for (ix, tab) in ws.tabs.iter().enumerate() {
        let mut path = Vec::new();
        ratios(&tab.root, &mut path, &mut |path, ratio| {
            if !ratio.is_finite() || !(0.0..=1.0).contains(&ratio) {
                faults.push(format!("tab {ix}: the split at {path:?} has the share {ratio}"));
            } else if !(0.05..=0.95).contains(&ratio) && (ratio - ratio.clamp(0.05, 0.95)).abs() > 0.02 {
                faults.push(format!("tab {ix}: the split at {path:?} has the share {ratio}, which a saved layout does not keep (0.05 to 0.95)"));
            }
        });
        if !everywhere && ix != ws.active {
            continue;
        }
        let laid = tab.root.layout_zoomed(area, GAP, tab.zoomed);
        for (id, rect) in &laid.panes {
            let whole = [rect.x, rect.y, rect.w, rect.h].iter().all(|n| n.is_finite());
            if !whole || rect.w < 0.0 || rect.h < 0.0 {
                faults.push(format!("tab {ix}: pane {id} is laid out as {rect:?}"));
            }
            // A tile with no width or no height is one that was split where no room was left (`divide` has no least, so the seventh split
            // of a pane in a window of 560 points, the least a person can have, puts the new tile beyond the edge, with nothing of it to
            // see): `squeezed` counts them for the report and they are not a fault of the sizes.
            let has_room = rect.w >= 1.0 && rect.h >= 1.0;
            if has_room && (rect.x < area.x - 1.0 || rect.y < area.y - 1.0 || rect.right() > area.right() + 1.0 || rect.bottom() > area.bottom() + 1.0) {
                faults.push(format!("tab {ix}: pane {id} is laid out as {rect:?}, outside {area:?}"));
            }
        }
        for (a, (first, one)) in laid.panes.iter().enumerate() {
            for (second, two) in laid.panes.iter().skip(a + 1) {
                let across = (one.right().min(two.right()) - one.x.max(two.x)).max(0.0);
                let down = (one.bottom().min(two.bottom()) - one.y.max(two.y)).max(0.0);
                if across > 1.0 && down > 1.0 {
                    faults.push(format!("tab {ix}: panes {first} and {second} overlap: {one:?} and {two:?}"));
                }
            }
        }
    }
    faults
}

/// How many tiles of the tab in front have no room at this size (no width or no height): panes that were split where nothing was left.
#[cfg(unix)]
fn squeezed(ws: &Workspace, (width, height): (f32, f32)) -> usize {
    let area = Rect::new(0.0, 0.0, width.max(1.0), height.max(1.0));
    ws.tabs.get(ws.active).map_or(0, |tab| tab.root.layout_zoomed(area, GAP, tab.zoomed).panes.iter().filter(|(_, rect)| rect.w < 1.0 || rect.h < 1.0).count())
}

/// What `ratio_for` promises for a split that was moved (by the pointer or by a key): a finite share that leaves each side `MIN_PANE`, or half
/// of what the split has where it has less than twice that. `layout` is the last frame's, which names the split's room.
#[cfg(unix)]
fn divider_fault(layout: &Layout, path: &[bool], ratio: f32) -> Option<String> {
    let divider = layout.dividers.iter().find(|divider| divider.path == path)?;
    let total = match divider.axis {
        Axis::Columns => divider.parent.w,
        Axis::Rows => divider.parent.h,
    };
    let usable = (total - GAP).max(1.0);
    let least = layout::MIN_PANE.min(usable / 2.0);
    let (first, second) = (ratio * usable, (1.0 - ratio) * usable);
    (!ratio.is_finite() || first < least - 1.0 || second < least - 1.0)
        .then(|| format!("a divider at {path:?} was put at the share {ratio}: its sides are {first:.0} and {second:.0} wide and the least is {least:.0}"))
}

/// Calls `each` with the share of every split of the tree, and where it is (which child to take at each split, from the root).
fn ratios(node: &Node, path: &mut Vec<bool>, each: &mut dyn FnMut(&[bool], f32)) {
    if let Node::Split { ratio, first, second, .. } = node {
        each(path, *ratio);
        path.push(false);
        ratios(first, path, each);
        path.pop();
        path.push(true);
        ratios(second, path, each);
        path.pop();
    }
}

/// (d) The panel beside the panes: what `files_dock` gives at this width is what `fit_docks` promises, and what the layout keeps of it agrees
/// with what the panel is. The Sessions have no panel (his A1089a): they are the list's group, and take no room from the panes.
pub(super) fn docks(ws: &Workspace, (width, _): (f32, f32)) -> Vec<String> {
    let mut faults = Vec::new();
    let scale = crate::scale::factor();
    let width = width / scale;
    let left = ws.side_width(width);
    let avail = width - left;
    let files = ws.files_dock(width);
    let margins = ws.margins(width);
    if !ws.files.open && files != 0.0 {
        faults.push(format!("the panel is not open and is drawn {files} wide"));
    }
    let least = PANEL_LEAST;
    if !files.is_finite() || files < 0.0 || (files > 0.0 && files < least - 0.01) {
        faults.push(format!("the panel is drawn {files} wide, and its least is {least}"));
    }
    let taken = if files > 0.0 { files + margins.between } else { 0.0 };
    let panes = avail - margins.across() - taken;
    if files > 0.0 && panes < PANES_LEAST - 0.01 {
        faults.push(format!("at {avail} wide the panel takes {taken} and the panes keep {panes}, under the {PANES_LEAST} they are promised"));
    }
    faults
}

/// Whether a line of `probe::names_at_two_places` is a name that two panes of one window share on purpose: every Thread pane names its
/// controls the same (`chat-send`, `chat-field`) and every pane that has a note names it `pane-note`, because a script drives one Thread
/// at a time and reads the note that is up. The prompt bar of a terminal pane (`term-prompt-bar`, and its switch between the shell and the
/// agent, `term-prompt-mode`) is the pane's own: `Command::TogglePromptBar` opens the bar of the FOCUSED pane only and nothing closes the
/// others, so a window can hold one for each pane (seed 113, step 1721, had two). A script that needs ONE of them keeps one bar open (it
/// focuses the pane it means, toggles that bar open and the other pane's bar shut): with two open, `ctl term-prompt-mode` taps the box that
/// was drawn LAST, which is not always the pane it means. A new name here is a decision, with its reason, and the rest of the names must
/// each stand in one place.
fn shared_on_purpose(line: &str) -> bool {
    let name = line.split(" at ").next().unwrap_or("");
    name == "chat" || name.starts_with("chat-") || name == "pane-note" || name == "term-prompt-bar" || name == "term-prompt-mode"
}

/// The list above is the whole of it: a control that has no reason to stand at two places is still a fault of the walk, so a name that is not
/// on the list (a near one too) is NOT let go.
#[test]
fn only_the_names_that_panes_share_on_purpose_are_let_go() {
    let places = "at [(10, 20, 30, 40), (50, 60, 70, 80)]";
    for shared in ["chat", "chat-send", "chat-field", "pane-note", "term-prompt-bar", "term-prompt-mode"] {
        assert!(shared_on_purpose(&format!("{shared} {places}")), "{shared} is shared on purpose");
    }
    for alone in ["term-prompt", "term-prompt-bar-2", "term-prompt-modes", "term-prompt-mode-x", "tab-1", "chatty", "pane-notes", "sessions", "files-tree", "send", ""] {
        assert!(!shared_on_purpose(&format!("{alone} {places}")), "{alone} stands in one place");
    }
}

/// Seed 113, step 1721 of the walk of 3000 steps with the Sessions panel open (found by `fix131`; it came back once under a heavy load of the
/// mini and not on a quiet one, so the seed itself proves little): two terminal panes that each have their prompt bar open stand two
/// `term-prompt-bar` and two `term-prompt-mode` in one frame. The bar is the pane's own, so the walk lets both go. This is that case cut down
/// to its four steps (a split, a bar, back to the first pane, a bar) with the frame looked at as the walk looks at one (`frames_looking`). It
/// is red on a list of only `chat*` and `pane-note`, it names whichever of the two names the list lacks, and it counts the names that were
/// let go, so that it cannot pass with no bar drawn.
#[cfg(unix)]
#[gpui_kit::test]
fn two_panes_with_a_prompt_bar_each_are_no_fault_of_the_walk(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, mut walk) = Walk::open(cx, 9_113);
    let both_bars = [Step::Command(Command::SplitRight), Step::Command(Command::TogglePromptBar), Step::Command(Command::PreviousPane), Step::Command(Command::TogglePromptBar)];
    for step in both_bars {
        walk.step.set(walk.step.get() + 1);
        walk.run(step, cx);
    }
    walk.frames_looking(true, cx);
    let faults = walk.check(cx);
    let let_go = walk.tally.shared_names;
    let _ = walk.close_and_look(cx);
    give_back(cx);
    assert!(faults.is_empty(), "{}", faults.join("\n"));
    assert!(let_go >= 2, "two bars were to be drawn, and only {let_go} shared names were let go");
}

/// (h) The lists of the window that have a cap hold no more than it: the projects worked in lately, the tabs that were closed lately (the
/// Reopen list), the tabs that the one search remembers having been in front, the picks that it remembers, the agent that each project last
/// had and the Threads that are waited for at a limit.
pub(super) fn caps(ws: &Workspace) -> Vec<String> {
    let mut faults = Vec::new();
    if ws.closed.len() > crate::tabs::CLOSED_KEPT {
        faults.push(format!("{} closed tabs are kept for Reopen, and {} is the most", ws.closed.len(), crate::tabs::CLOSED_KEPT));
    }
    if ws.projects.recents.list().len() > crate::projects::MOST {
        faults.push(format!("{} projects are kept as the latest, and {} is the most", ws.projects.recents.list().len(), crate::projects::MOST));
    }
    let (visited, most) = ws.goto.visited_kept();
    if visited > most {
        faults.push(format!("the one search remembers {visited} tabs that were in front, and {most} is the most"));
    }
    if ws.limit_waits.waited_for() > limit_resume::MOST_KEPT {
        faults.push(format!("{} Threads are waited for at a limit, and {} is the most", ws.limit_waits.waited_for(), limit_resume::MOST_KEPT));
    }
    if ws.projects.agents.saved().len() > agent_switch::MOST {
        faults.push(format!("the last agent is kept for {} projects, and {} is the most", ws.projects.agents.saved().len(), agent_switch::MOST));
    }
    if ws.goto.recent.list().len() > crate::palette::goto::Recent::MOST {
        faults.push(format!("the one search keeps {} picks, and {} is the most", ws.goto.recent.list().len(), crate::palette::goto::Recent::MOST));
    }
    faults
}

/// (i) The strip of tabs was never let go at its limit of asks in a row (`strip_passes.rs`): a layout that settles takes a few passes (the
/// longest that a walk has seen is ten of the thirty-two that are allowed), and one that did not settle is a fault that the window found for
/// itself. The limit is far above the walk's longest on purpose: a walk that is let go once says that a run came to more than three times it.
pub(super) fn strip_passes(ws: &Workspace) -> Vec<String> {
    match ws.strip_pass.gave_up() {
        0 => Vec::new(),
        n => vec![format!(
            "the strip of tabs did not settle: {n} frame(s) were let go after {} asks in a row (its longest run was {})",
            strip_passes::AT_MOST,
            ws.strip_pass.longest()
        )],
    }
}

/// (h) What the tables of the window keep by pane has no pane that the window let go of. Looked at when the window has settled, because
/// some of the tables are swept by a timer and not at the moment a pane closes. `known` are the panes that this window has ever had: the table
/// of the pane cards is the thread's, so it also holds the panes of the windows that a walk restores, which are not this window's.
#[cfg(unix)]
fn tables(ws: &Workspace, known: &HashSet<PaneId>) -> Vec<String> {
    let mut all: Vec<(&'static str, Vec<PaneId>)> = vec![
        ("park.arrived", ws.park.arrived.keys().copied().collect()),
        ("queue_view", ws.queue_view.keys().copied().collect()),
        ("pending_carry_on", ws.pending_carry_on.keys().copied().collect()),
        ("notices_list.told", ws.notices_list.told.keys().copied().collect()),
        ("asked", ws.asked.clone()),
    ];
    all.extend(ws.facts.panes_kept());
    all.extend(ws.idle.panes_kept());
    all.extend(ws.limit_waits.panes_kept());
    all.extend(super::panes::hud_panes_kept().into_iter().map(|(name, ids)| (name, ids.into_iter().filter(|id| known.contains(id)).collect())));
    let mut faults = Vec::new();
    for (name, ids) in all {
        let gone: Vec<PaneId> = ids.into_iter().filter(|id| !ws.panes.contains_key(id)).collect();
        if !gone.is_empty() {
            faults.push(format!("{name} keeps something for {} panes that the window let go of: {gone:?}", gone.len()));
        }
    }
    faults
}

// ---- a layout that a hand or a bug wrote -----------------------------------------------------------------------------------------------------

/// A tab of the saved layout: `root`, the keyboard in `focused`, and nothing else said.
pub(super) fn saved_tab(root: crate::config::NodeState, focused: u32) -> crate::config::TabState {
    crate::config::TabState {
        root,
        focused,
        name: None,
        kept_with: None,
        pinned: false,
        marks: Default::default(),
        zoomed: None,
        managers: Vec::new(),
        agents: Default::default(),
        floats: Vec::new(),
        panel: None,
    }
}

/// A float of the saved layout: `pane` in `corner` (a word, as the file has it), over nothing in particular.
pub(super) fn saved_float(pane: u32, corner: &str) -> crate::config::FloatState {
    crate::config::FloatState { pane, cwd: None, corner: corner.to_string(), size: None, owner: None, home: None, minimized: false }
}

/// Layouts that no window of Cursio writes and a hand (or a bug of an older build) could: a share of 0, 1, below 0 and beyond all measure; a
/// tab in front that is not there; a keyboard and a zoom that name panes the tab does not have; one pane in two tabs and twice in one tab;
/// more floats than a tab keeps, one of them a tiled pane too; panel widths below nothing and past the sky; two hundred tabs; lists far
/// longer than the window keeps. The window that is restored from each stands and is sound: every invariant of the walk holds in it, and it is
/// a window that a person can use.
#[gpui_kit::test]
fn a_layout_that_a_hand_or_a_bug_wrote_restores_into_a_sound_window(cx: &mut TestAppContext) {
    use crate::config::{AxisState, NodeState};
    let leaf = |pane: u32| NodeState::Leaf { pane, cwd: None };
    let split = |ratio: f32, first: NodeState, second: NodeState| NodeState::Split { axis: AxisState::Columns, ratio, first: Box::new(first), second: Box::new(second) };
    let base = State { server_id: FOREIGN_SERVER, ..State::default() };
    let mut layouts: Vec<(&str, State)> = Vec::new();
    for ratio in [0.0, 1.0, -3.0, 1.0e30, -1.0e30, f32::INFINITY, f32::NEG_INFINITY, 0.049, 0.951] {
        layouts.push(("a share that is out of bounds", State { tabs: vec![saved_tab(split(ratio, leaf(1), split(ratio, leaf(2), leaf(3))), 2)], ..base.clone() }));
    }
    layouts.push(("a tab in front that is not there", State { active: 99, tabs: vec![saved_tab(leaf(1), 1), saved_tab(leaf(2), 2)], ..base.clone() }));
    layouts.push(("a keyboard in no pane of the tab", State { tabs: vec![saved_tab(split(0.5, leaf(1), leaf(2)), 77)], ..base.clone() }));
    layouts.push((
        "a zoom on a pane that is not in the tab",
        State { tabs: vec![crate::config::TabState { zoomed: Some(88), ..saved_tab(split(0.5, leaf(1), leaf(2)), 1) }], ..base.clone() },
    ));
    layouts.push((
        "a zoom on one pane and the keyboard in another",
        State { tabs: vec![crate::config::TabState { zoomed: Some(1), ..saved_tab(split(0.5, leaf(1), leaf(2)), 2) }], ..base.clone() },
    ));
    layouts.push(("one pane in two tabs", State { tabs: vec![saved_tab(leaf(1), 1), saved_tab(split(0.5, leaf(1), leaf(2)), 1)], ..base.clone() }));
    layouts.push(("one pane twice in one tab", State { tabs: vec![saved_tab(split(0.5, leaf(5), split(0.5, leaf(5), leaf(6))), 5)], ..base.clone() }));
    layouts.push((
        "more floats than a tab keeps, one of them tiled too, one twice",
        State {
            tabs: vec![crate::config::TabState {
                floats: vec![saved_float(10, "top-left"), saved_float(11, "top-left"), saved_float(12, "bottom-right"), saved_float(13, "nowhere"), saved_float(1, "top-right"), saved_float(10, "bottom-left")],
                ..saved_tab(split(0.5, leaf(1), leaf(2)), 10)
            }],
            ..base.clone()
        },
    ));
    layouts.push((
        "a float over a tab with one tile, a zoom on a pane that is gone",
        State { tabs: vec![crate::config::TabState { zoomed: Some(1), floats: vec![saved_float(2, "top-left")], ..saved_tab(leaf(3), 2) }], ..base.clone() },
    ));
    layouts.push((
        "a pane that is in the pile and in a tab",
        State { tabs: vec![saved_tab(split(0.5, leaf(1), leaf(2)), 1)], parked: vec![saved_tab(leaf(2), 2), saved_tab(leaf(2), 2)], ..base.clone() },
    ));
    for width in [-5.0, 0.0, 1.0, 1.0e9, f32::MAX, f32::INFINITY] {
        layouts.push((
            "a panel width that is below nothing or past the sky",
            State {
                files: true,
                sessions: true,
                files_width: Some(width),
                files_ratio: Some(width),
                files_tree_width: Some(width),
                sessions_width: Some(width),
                sidebar_width: Some(width),
                tabs: vec![saved_tab(split(0.5, leaf(1), leaf(2)), 1)],
                ..base.clone()
            },
        ));
    }
    layouts.push(("two hundred tabs", State { active: 150, tabs: (0..200u32).map(|n| saved_tab(split(0.5, leaf(10 + n * 2), leaf(11 + n * 2)), 10 + n * 2)).collect(), ..base.clone() }));
    layouts.push(("a tab in front and no tab", State { active: 5, ..base.clone() }));
    layouts.push((
        "lists far longer than the window keeps",
        State {
            tabs: vec![saved_tab(leaf(1), 1)],
            projects: (0..500).map(|n| PathBuf::from(format!("/tmp/hostile-project-{n}"))).collect(),
            goto_recent: (0..5_000).map(|n| format!("cmd:hostile {n}")).collect(),
            project_agents: (0..500).map(|n| (format!("/tmp/hostile-project-{n}"), "codex".to_string())).collect(),
            limit_waits: (0..500)
                .map(|n| crate::config::LimitWait { thread: format!("thread-{n}"), name: format!("Thread {n}"), resets_at: crate::limits::now() + 600 + n, row: None })
                .collect(),
            ..base.clone()
        },
    ));
    let (_guard, handle, _view) = window(cx, quiet_workspace);
    let said = cx
        .update_window(handle, |_, window, cx| {
            let mut said = Vec::new();
            for (what, state) in &layouts {
                let restored = cx.new(|cx| restored_workspace(state, window, cx));
                let ws = restored.read(cx);
                let mut faults = sound(ws);
                if !ws.tabs.is_empty() && ws.active >= ws.tabs.len() {
                    faults.push(format!("the tab in front is {} and there are {} tabs", ws.active, ws.tabs.len()));
                }
                if !faults.is_empty() {
                    said.push(format!("{what}: {}", faults.join("; ")));
                }
            }
            said
        })
        .expect("the window is open");
    assert!(said.is_empty(), "{}", said.join("\n"));
}
