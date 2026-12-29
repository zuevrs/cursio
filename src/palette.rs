//! The command palette: everything that can be done, one search away. Agents
//! come first, since starting one is what it is most often opened for.

use crate::agents::{Agent, Form};
use crate::assets;
use crate::controls;
use crate::controls::card_keys::{Keyboard, Moment, card_takes};
use crate::design::{self, Lit, Surface as _, Tone};
use crate::field::{Field, FieldEvent};
use crate::probe;
use crate::theme::{Scheme, Theme, schemes};
use crate::design::palette as measure;
use gpui_kit::prelude::FluentBuilder as _;
use crate::scale::px;
use gpui_kit::{
    AppContext as _, ClickEvent, Context, Entity, EventEmitter, FocusHandle, HighlightStyle, Hsla,
    InteractiveElement, IntoElement, KeyDownEvent, MouseButton, MouseDownEvent, ParentElement, Render,
    SharedString, StatefulInteractiveElement as _, Styled, StyledText, Subscription, WeakEntity, Window,
    div, svg,
};
use std::collections::HashMap;
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

// What a query is and how candidates are scored is the engine's (`fuzzy`); the window's code still says `goto` for it.
pub(crate) use crate::fuzzy as goto;
use crate::fuzzy::{boundary, fuzzy_folded, lower};
mod command_key;
mod foot;
// The chips under the field that narrow the words of the Threads (project, agent, author, period, archive), and the strip that shows what stands next to the message that is lit.
mod filters;
mod near;
// What the one search does with the lines that `text_find` found in the text of the files (`%`, b1620).
mod text_look;
pub use text_look::TextIn;
// What the one search does with the tasks that assistants gave to other agents, found by `task_find` (`=`). Built for the tests until the window has a door to them (`Sources::tasks`).
mod task_look;
// The words a row is found by in the language of the window and in English (`found_by`), and its English title for the ranker (`build302`).
mod search_words;
use search_words::{english_title, found_by, found_by_title};
// The list that a plugin's question offers (`ui.pick`, b2918): its rows, its ticks and the answer it gives.
mod plugin_pick;
pub use plugin_pick::Pick;
use crate::design::Shaped;
// A key set on a command where it stands in the list: the `Set shortcut` chip and `⌘↵` (b2510).
mod key_recorder;
// The rows as the list draws them: a virtual list of its own, with a row of one height and a row with a subtitle of another, and a heading between the groups.
mod rows;
use rows::Rows;
// The list changing height as the results change: it glides, on the curve of Rex's panel, where it used to jump at every key.
mod glide;
use glide::Glide;
// The pages that are a tree (the list that a `#` opens, and the navigator of the panes): the planner of the rows with its folds and lines, and the rows made of it.
mod tree;
mod tree_rows;
pub use tree_rows::Shape;
#[cfg(test)]
mod tree_tests;
#[cfg(test)]
mod tree_window_tests;
// The navigator of the panes: the same tree, listed whole, with the computers that need a new try and `New tab` under it.
#[cfg(test)]
mod navigator_tests;
// The rest of the word that is being typed, offered by the row that is lit.
mod complete;
// `Insert recent path...` as a place to browse: a path typed in the field is looked into, and the paths that were put into a pane before have a clock and ⌘⌫ takes one out of them.
mod path_page;
use path_page::PathPage;
// `Move pane to tab...` (b5118): the name typed in the list of the other tabs stands last as a row that makes a new tab for the pane.
mod typed_rows;
// `Layouts...`, `Delete layout...` and `Compare with...`: their pages, and the row that a name typed in the first makes at its foot (`workspace/layouts.rs`, `workspace/compare.rs`).
mod layout_rows;
// A command whose name begins with the typed words stands above the door to a row of the settings that they find too.
mod door_order;

// The palette in the language of the window: the English key of a row, the second match, and the words that stay English (`build302`).
#[cfg(test)]
mod language_tests;

// The mode of the one search said once, by the chip and not by the character too, and the list that ends on a whole row.
#[cfg(test)]
mod mode_chip_tests;

#[cfg(test)]
#[path = "palette/titles_tests.rs"]
mod titles_tests;

#[cfg(test)]
#[path = "palette/words_tests.rs"]
mod words_tests;

// The chips that narrow the words of the Threads, and the messages that stand next to the one that is lit.
#[cfg(test)]
#[path = "palette/words_filter_tests.rs"]
mod words_filter_tests;

// The Project chip stays on its folder when the look that offers the projects writes it another way: the spellings of Windows, of a share and of a drive, and a Unix that tells capitals apart.
#[cfg(test)]
mod project_ring_tests;

// What one key typed in the one search holds the window's thread for, by part, on a large index (a measurement, made alone).
#[cfg(test)]
#[path = "palette/search_cost_tests.rs"]
mod search_cost_tests;

#[cfg(test)]
#[path = "palette/text_folding_tests.rs"]
mod text_folding_tests;

#[cfg(test)]
#[path = "palette/text_folding_windows_tests.rs"]
mod text_folding_windows_tests;

#[cfg(all(test, feature = "offscreen"))]
mod dsh_screen_tests;

// What the one search lists first, and what it leaves out (`build96`, t8).
#[cfg(test)]
mod one_order_tests;

// `set ` in the one search: the switches of the settings as commands (`build106`, t3).
#[cfg(test)]
mod set_tests;

// A file that was picked lately, in a folder that does not answer: it is left out of the list, and the list is not held by it.
#[cfg(test)]
mod recalled_stuck_tests;

// Which second line is the folders of a file, cut in the middle when it is long (`rows::is_path`).
#[cfg(test)]
mod path_detail_tests;

// The panes of a tab that has several, as rows of the one search (`palette_panes`): their kind, their words, their place in the lists.
#[cfg(test)]
mod pane_rows_tests;

// What a row of the one search calls the folder of a hit: a Thread's own folder is its two words (his A1131a).
#[cfg(test)]
mod scratch_name_tests;

// What a row of the one search calls the folder that was made for one assistant alone: the name that assistant has now.
#[cfg(test)]
mod home_name_tests;

// The word that a person types to clone a repository.
#[cfg(test)]
mod clone_word_tests;

// That every command and every setup row has words to be found by besides its title.
#[cfg(test)]
mod keywords_tests;

// The commands that put a lens on a command block's output: where they stand in the list and the words they are found by.
#[cfg(test)]
mod lens_commands_tests;

// The row for the shell that a new tab starts with says so under its name.
#[cfg(test)]
mod default_shell_row_tests;

// The words of a query typed in another order than a title's (`tab new` for `New tab`): the title is found first, and its words are the letters drawn in the accent.
#[cfg(test)]
mod title_words_tests;

// The row of a new Thread that names its agent is still found first by `new thread`, before `New Thread with…` (`search_words::english_title`)
#[cfg(test)]
mod retitled_tests;

// A tab that sleeps is said as asleep, with the crescent, in the end of its row in the one search, and keeps it while the search stays open (`Standing::sleep`).
#[cfg(test)]
mod standing_sleep_tests;

// The command that lists what runs in the pane in front: where it stands in the list and the words it is found by.
#[cfg(test)]
mod show_running_tests;

use goto::{Kind, Narrow};

/// Rows that a page of the list moves over (`walk_page`) and that `describe` tells of a list that is not the one search.
const ROWS: usize = 8;
/// Rows in sight at the top of a long list, whole ones: Rex's palette ends on its ninth row, and a list of more rows than this is scrolled.
const IN_SIGHT: usize = 9;
/// The narrowest the card is, and the widest it grows to for long titles.
const MIN_WIDTH: f32 = 480.0;
const MAX_WIDTH: f32 = 620.0;

/// Things the window can do by itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    NewTab,
    SplitRight,
    SplitDown,
    ClosePane,
    CloseTab,
    RenameTab,
    /// The tabs of one project side by side, each project with its colour.
    GroupTabs,
    /// The tabs of the project of the tab in front, folded into one chip of the strip.
    FoldProject,
    /// The tabs of every project that is folded, back in the strip.
    UnfoldProjects,
    /// The tab in front pinned to the start of the row, small, as a browser pins a tab; with the key, a pinned one is unpinned.
    PinTab,
    /// The tab in front taken off the start of the row.
    UnpinTab,
    /// The tab in front muted, so that it tells the system nothing (Rex Beta's `Mute Tab`); while it is muted the same row lets it speak again, and says so. Cursio gives it no key: the row
    /// made for it on the Keyboard page is where a person gives it one (`keymap/commands.rs`).
    MuteTab,
    /// A colour and a picture for the agent in the pane in front, to tell it
    /// by in the tabs and the rail.
    MarkAgent,
    NextTab,
    PreviousTab,
    /// The tabs, to go to one by name: those that ask something of the user first.
    GoToTab,
    /// The tab that was in front before this one comes to the front, and the same command again goes back: two presses toggle between the last two tabs
    /// (Rex Beta's `Go to Recent Tab`; `workspace/goto.rs`). Listed while another tab has been in front. It has no key of its own.
    GoToRecentTab,
    /// What is selected, put on the line of an agent, to ask about it.
    AskAgent,
    NextPane,
    PreviousPane,
    NextAttention,
    /// The next agent of the window in the order of the tabs, and past the last the first (b3590). Its key is Option-Down, as Cursor has it, and not where the keyboard types.
    NextAgent,
    /// The agent before this one in the order of the tabs, and before the first the last.
    PreviousAgent,
    /// The card of the agent that wants the user most, from the rail.
    AnswerAgents,
    /// A frame drawn round something on the screen, and its picture put in
    /// the pane.
    PointAtScreen,
    EqualizePanes,
    ToggleAppearance,
    Bigger,
    Smaller,
    ActualSize,
    ClearScreen,
    Find,
    FindNext,
    FindPrevious,
    /// The commands that were run in the shell before, to put one on the line
    /// again.
    History,
    /// The work panel at the right of the panes, shown or put away: a shut one opens on its Files tab (the tree of the project), an open one is put away from whichever tab it shows.
    Files,
    /// The sessions of the project, the ones it had before, to go back to: the past rows of the list of tabs, shown (his A1089a), or (where the list is put away, or the tabs run along the
    /// top) its drawer or the card that hangs from the strip's clock (`workspace/sessions_door.rs`), with the keyboard in the field that filters them. The panel at the right is left as it is.
    Sessions,
    /// The work panel at the right of the panes, on its Changes tab (what has changed in the project): a shut one opens on it. The Sessions are left as they are.
    Changes,
    /// A file of the project by a few letters of its name, to put its name
    /// on the line of the pane.
    FindFile,
    /// The projects that were worked in lately, to go to one by name.
    Projects,
    OpenSettings,
    OpenWelcome,
    /// The settings, at the other computers, with the name to be typed.
    AddComputer,
    /// The settings, at what an agent can be given to use: Cursio's tools.
    ToolsForAgents,
    Quit,
    QuitAndEnd,
    /// Every tab at once, as small cards with a live picture of each screen.
    ShowAllTabs,
    /// The schemes of colour the window can wear, to try on and choose from.
    ChangeTheme,
    /// ONE theme file, picked by hand (b5145, Rex Beta's `Import Theme File…`): the system's file panel opens, the file is read for its colours as the Appearance page's `Import…` reads it (a Ghostty theme
    /// or an iTerm one), kept in the folder of looks and worn at once. A theme of VS Code is not kept: its colours are shown in the sheet over the window, with what a look has no place for, as that page's `Import…`
    /// shows it. A file that says it is a Thread theme has no colours: it goes to the sheet of the settings that says what it holds before it is added, as that page takes it. A file that is no theme is said in a
    /// line of the window and changes nothing. It has no key of its own.
    ImportThemeFile,
    /// The desktop shows through the window, or stops.
    ToggleGlass,
    /// The tabs down the side of the window that the list stands at (the left, or the right where `tabs_side` put it), in a list that says how each agent is.
    VerticalTabs,
    /// The tabs in a strip along the top, as they were.
    HorizontalTabs,
    /// The sessions of every project, to go back to one by what it was about.
    GoToSession,
    /// An agent started on a piece of work, in a copy of the project of its own: a sheet asks for what it is to do, the agent and
    /// the branch to start from.
    NewTask,
    /// The worktree of the task that the tab in front is in, taken away when nothing would be lost (shown only in one).
    ArchiveTask,
    /// The changes of the project, with the keyboard in the box for the message of a commit.
    Commit,
    /// The branch pushed to where it goes: the first push of a branch sets what it follows.
    Push,
    /// A pull request of the branch, made in a sheet over the panel at the right.
    CreatePullRequest,
    /// Everything that is changed put in the next commit, except what is in conflict.
    StageAll,
    /// The agent that has waited for the user longest, on any computer: Cursio comes forward on its tab and pane, and
    /// the next time on the next one that waits.
    NextWaiting,
    /// The switch of the menu bar's "Over Full-Screen Apps": Cursio, and the rail with it, may be shown over an app that
    /// has the whole screen, at the price of its Dock icon.
    RailOverFullScreen,
    /// The whole interface a step bigger or smaller, or as big as it was; the text of the panes keeps its own size (Text Size: Bigger).
    ZoomInterfaceIn,
    ZoomInterfaceOut,
    ZoomInterfaceReset,
    /// The rows of the lists lower (compact), or as roomy as they were.
    ToggleDensity,
    /// The prompt before the one at the top of the pane, for a shell that says where its prompts are.
    PreviousPrompt,
    /// The prompt after it.
    NextPrompt,
    /// What the last command that printed anything printed, selected.
    SelectLastOutput,
    /// The same, put on the clipboard.
    CopyLastOutput,
    /// What the command under the pointer printed, selected.
    SelectBlockOutput,
    /// The output of a command that printed more than two screens, folded to its first and last rows, or shown whole again: of the command
    /// under the pointer, or of the last one that has such an output.
    FoldLongOutput,
    /// The output of `cargo tree`, `npm why`, `pnpm why` or `bun why`, shown as a tree whose branches open and close, or as the text it was: of the
    /// command under the pointer, or of the last one that was one of those. Listed only where the pane in front has such a command.
    TreeLens,
    /// The output of `ls -l`, `ls -m`, `eza --git` or `lsd -l`, shown as a table of name, size, date and git status, or as the text it was: of
    /// the command under the pointer, or of the last one that was one of those. Listed only where the pane in front has such a command.
    ListingLens,
    /// The output of a command that printed JSON, formatted with its indentation, or as the text it was: of the command under the pointer, or of the last
    /// one that printed JSON. Listed only where the pane in front has such a block, and not while `terminal.lens_json` is off (unless the lens is at work).
    JsonLens,
    /// The output of a command that printed a stack trace, with the frames of the runtime and the libraries folded away, or as the text it was: of the
    /// command under the pointer, or of the last one that printed one. Listed as `JsonLens` is, by `terminal.lens_stacktrace`.
    StacktraceLens,
    /// A file for the person who looks after Cursio to read, made here and sent nowhere: what runs, with the secrets taken out.
    ReportProblem,
    /// The tab in front kept among the tabs of its project, whatever its shell does.
    KeepWithProject,
    /// The tab in front let go of the project it was kept with.
    LetGoOfProject,
    /// The tab in front, or the tabs chosen with it, moved to another project of this window picked from a list of them (b4266, Rex Beta's `Move Tab to Session...`): they join it after its last tab and are kept with it, as a
    /// drop on its heading does (`tab_ops.rs`, `join_project`). It is listed where the window has a project that the tab is not in. It has no key of its own.
    MoveTabToProject,
    /// The same to the project that stands before the tab's own in the list (the order the headings are in), with no list to pick from: it stops at the first and does not go round (b4266). It has no key of its own.
    MoveTabToPreviousProject,
    /// The same to the project that stands after it: it stops at the last, where the tabs of no project are (b4266). It has no key of its own.
    MoveTabToNextProject,
    /// The pane that has the keyboard moved to another tab of this window, picked by words from a page of the other tabs (b5118, Rex Beta's `Move Pane to Tab...`); a name typed there that none of them
    /// has stands last as a row of its own and breaks the pane out into a new tab of that name (`workspace/pane_to_tab.rs`). It is listed where the window has another tab to go to or the pane has company
    /// in its tab to leave. It has no key of its own.
    MovePaneToTab,
    /// Every tab but the one in front is closed, the pinned ones left.
    CloseOtherTabs,
    /// The tabs after the one in front are closed, the pinned ones left.
    CloseTabsToTheRight,
    /// The tab that was closed last is brought back.
    ReopenClosedTab,
    /// The tabs that were closed lately, to bring one back.
    ReopenClosedTabs,
    /// The tabs of the project the tab in front is in are closed (the pinned ones left), after one ask.
    CloseProjectTabs,
    /// A port of the computer that the tab in front is on, made a port of this Mac (shown only in such a tab).
    ForwardPort,
    /// This build of Cursio put on the computer that the tab in front is on, to be used by the next connection.
    UpdateThere,
    /// A file of this Mac sent to the computer that the tab in front is on.
    SendFile,
    /// A file of the computer that the tab in front is on fetched here.
    FetchFile,
    /// A prompt of the library, its variables asked for one line each, typed where the keyboard is: the composer of a chat, or
    /// the line of a terminal (without Enter).
    InsertPrompt,
    /// What is selected, kept in the library as a prompt, under a name that is asked for.
    SaveSelectionAsPrompt,
    /// A schedule of the config, picked from a list, started now.
    RunSchedule,
    /// The rail's card of the runs of the schedules that the person has not seen.
    ShowScheduleRuns,
    /// The pane that has the keyboard made as large as its tab (shown when the tab has more than one pane and none is zoomed).
    ZoomPane,
    /// The zoomed pane put back among its tab's other panes (shown only while a pane is zoomed).
    UnzoomPane,
    /// The pane that has the keyboard taken out of its tab into a tab of its own (shown when the tab has more than one pane).
    BreakPaneOut,
    /// The last turn of the chat in front taken back, from the sheet that its Undo opens (shown only for a chat whose last turn was kept
    /// with checkpoints and changed files).
    UndoLastTurn,
    /// The session in the pane in front forked, or handed to another agent: a menu with the lines that the pane's own menu has for it.
    HandOff,
    /// A chat in a new tab with the agent that is the default (the one the config names, else the first that is ready).
    NewChat,
    /// The agents that can be chatted with, the ones that are ready first, to start a chat with one.
    NewChatWith,
    /// The computers that a Thread can be started on, as a list (`New Thread on computer...`, b3539, Rex Beta's `session.new.on_host`): the one in front, this Mac and the others, the ones that are
    /// open and the ones that are only known. A pick brings that computer to the front and starts the Thread that a New Thread starts in its window; one that is not open is opened first.
    NewThreadOnComputer,
    /// The settings, at the Agents page, with the form of an agent of your own open.
    AddChatAgent,
    /// Toggle the hybrid bottom prompt bar on the terminal pane in front.
    TogglePromptBar,
    /// The sheet of the frame's parts in their states, over the window (listed only while a script runs or `CURSIO_DESIGN` is set).
    DesignGallery,
    /// Copy the session identifier of the pane in front: the Thread's, or the one the agent in the pane's own screen is in.
    CopySessionId,
    /// The quick-entry bar over every window: words to an agent, an answer to what one asks, or a new chat, without Cursio coming forward.
    QuickEntry,
    /// The settings, at the Agents page, where the agents are given a thin skill about Cursio (`cursio library install cursio`) and
    /// the two caps on agents that start agents are.
    TeachAgents,
    /// The agent in the pane in front marked as a manager: the person's word that it leads the panes it started (shown for an agent that
    /// is not one yet). It shows a badge and the feed of what its panes do, and changes nothing else.
    MakeManager,
    /// The mark taken away from the manager in the pane in front (shown only for a manager).
    UnmakeManager,
    /// Words that tell a manager how to lead (where to read it, which teams there are) put on its line, for the person to send; the
    /// typing guard of the server decides when they are typed (shown only for a manager).
    BriefManager,
    /// The settings, at the Plugins page: where plugins are turned on and off, and what each of them is doing.
    OpenPlugins,
    /// The settings, at the Diagnostics page: what the computer, the session server, the agents and the plugins say of themselves. Rex Beta's `cmd+shift+,` (`client.diagnostics`).
    OpenDiagnostics,
    /// The sheet of Customize: what the agents on this Mac can use (skills, MCP servers, rules, commands, hooks, subagents and plugins), in one place.
    OpenCustomize,
    /// The sheet of Customize, on its Skills pill.
    CustomizeSkills,
    /// The sheet of Customize, on its MCP pill.
    CustomizeServers,
    /// The sheet of Customize, on its Rules pill.
    CustomizeRules,
    /// The sheet of Customize, on its Hooks pill.
    CustomizeHooks,
    /// Starts the agents that were running in the panes when the last session server ended, when `resume_agents` is off.
    ResumeLastSessionAgents,
    /// The folder of the project, or the file the card shows at the line that was picked in it, in Cursor.
    OpenInCursor,
    /// The same, in Zed.
    OpenInZed,
    /// The same, in VS Code.
    OpenInVsCode,
    /// The same, in the editor that the config chooses (`editor`), else the first of the three that is installed.
    OpenInEditor,
    /// The six quick asks of the Changes view, from the palette (`workspace/git_asks.rs`): their words go on the line of the agent, to be
    /// read and sent. Each is listed only while the project is in a state where it fits.
    AskCommit,
    AskCommitPush,
    /// Opens the pull request of the branch, or (its title then says so) updates the one it has.
    AskPullRequest,
    AskReview,
    AskFixComments,
    AskConflicts,
    /// Asks for the number or the GitHub address of an issue or a pull request, reads it, and opens a new Thread with the chip on `New worktree`
    /// and what it says in its field: the person reads it there and sends it.
    HandOffIssue,
    /// The same, and what it says goes on the line of the agent in this pane instead.
    HandOffIssueHere,
    /// Asks which folder, in the system's own dialog, and opens a new tab in it: a folder is a project whether it has git or not, and the
    /// one that was opened is remembered as one (`Workspace::open_folder_chosen`).
    OpenFolder,
    /// Asks for the address of a repository (`https://github.com/owner/repo`, `git@github.com:owner/repo.git` or `owner/repo`) and the folder it goes
    /// in, clones it with a line at the foot of the window that says how far it has got and stops it, and opens it as a Project when it is here
    /// (`workspace/open_repo.rs`, `gitops::clone`). This Mac's, as Open Folder is.
    OpenRepository,
    /// What the Terminal in front shows, with what has scrolled off above it, as text in a file of the temporary folder, opened in the
    /// chosen editor at its last line (`Workspace::open_scrollback_in_editor`).
    OpenScrollbackInEditor,
    /// The guide (`docs/GUIDE.md`): the file where the app carries its docs, else its page on the web, opened as a link is (`guide::open`).
    OpenGuide,
    /// The pane with the keyboard leaves its tab and its program runs on, as a card in the pile at the foot of the panes (`workspace/park`).
    ParkPane,
    /// The parked panes' cards fanned over the panes, to pick one and deal it back.
    ParkedPanes,
    /// The tab in front is moved one place left along the strip, or right.
    MoveTabLeft,
    MoveTabRight,
    /// Secure Keyboard Entry on or off (the key `secure_keyboard_entry`), as the item of the Cursio menu does: while it is on, other programs
    /// on this Mac cannot read what is typed into Cursio.
    ToggleSecureKeyboardEntry,
    /// The notes of the version that runs, on its page in the browser (nothing is fetched).
    ReleaseNotes,
    /// The tabs of the project the tab in front is grouped under are locked: each asks once before it closes, as a pinned tab does
    /// (`workspace/project_lock.rs`). Listed for a project that is not locked.
    LockProjectTabs,
    /// The lock of that project taken off (listed only for a project that is locked).
    UnlockProjectTabs,
    /// A tab with a plain shell, whatever `new_tab` says New tab opens (`workspace/agent_switch.rs`).
    NewTerminal,
    /// A tab that is the browser, as the Terminal is a tab that is a shell (`workspace/browser_view/pane.rs`): the page that agents drive, with its address in the head. Where the
    /// window has one already, this goes to it: the window has one browser.
    NewBrowserTab,
    /// The pane with the keyboard pops out of its split as a float over the others, in a corner of its tab (`workspace/float`: Tern 0.9.5's
    /// picture in picture). Listed for a pane that is tiled and has company.
    PopOutPane,
    /// The float with the keyboard goes back into the split (listed only while the pane with the keyboard is a float).
    ReturnPaneToSplit,
    /// The shell of the pane with the keyboard is ended and a fresh one starts in the same folder, place and name; what the old one showed stays
    /// above a quiet line (`workspace/restart.rs`). A program in front of the shell asks first.
    RestartShell,
    /// The `cursio` command linked into a folder of the person's PATH, so that a terminal outside Cursio can run it too (`command_link`):
    /// the same thing as the button of Settings, Terminal, Command line, with the answer said in the window (this Mac's: not listed for a
    /// computer).
    InstallCommandLine,
    /// A question beside the Thread in front, asked in a fork of its session that only reads: the answer is in a card over the pane and is never
    /// put into the Thread (`chat_ui/side`). Listed only where that Thread may have one, or has one open.
    AskOnTheSide,
    /// The review of the Changes list (`card::viewed`): opens the next listed file that is not viewed, going round at the end.
    NextUnviewed,
    /// Every listed file is viewed as its change stands (shown while some is not).
    MarkAllViewed,
    /// Every file of the project is not viewed any more (shown while some is).
    ClearViewed,
    /// Starts a new session of the agent of the Thread in front, in the same pane, with a summary of the Thread in its field, not sent: listed
    /// only where the Thread has a finished turn and nothing at work (`Workspace::carry_on_here`, `chat_ui::carry_summary`).
    ContinueFromSummary,
    /// The sheet that lists the local branches of the project that are merged into its default branch or whose upstream is gone, to delete the
    /// ticked ones in one go (`workspace/tasks/sheet/cleanup.rs`). Listed where a project is shown.
    CleanUpBranches,
    /// A short note of the person's own on the session in the pane in front, typed in its row of the Sessions panel
    /// (`workspace/card/session_note_rows.rs`). Listed where the pane has a session.
    SessionNote,
    /// Twenty more unchanged lines on each side of the piece that is being read, in the change that is open over the panes: what the key
    /// `z` does (`workspace/peek/more.rs`). Listed while such a change has lines to show.
    ShowMoreLines,
    /// The tabs of every project but the one the tab in front is of, each project folded into its one chip (`Workspace::fold_all_projects`);
    /// `Unfold the projects' tabs` opens them all again (`build96`, t4).
    FoldAllProjects,
    /// The tab in front is moved one row up in the list at the side, inside its own project; along the top it is moved left (`build96`, t5).
    MoveTabUp,
    /// The same, one row down (right along the top).
    MoveTabDown,
    /// The number of the pane with the keyboard, put on the clipboard as `cursio ps` and `cursio whoami` print it (`control::pane_number`): what
    /// `cursio read`, `cursio send` and the like take as PANE. The pane's menu has the same line (`workspace/pane_number.rs`). Listed where a pane
    /// has the keyboard.
    CopyPaneNumber,
    /// The Thread with the keyboard, put to sleep at the person's word: its agent is let go of now, with no wait and though the tab is in front, unless something of the Thread itself holds
    /// (a turn, a question, a message in its queue, a command that runs, a draft that is being written, an agent that may not come back), and one line says which
    /// (`workspace/asleep_watch.rs`). The pane's menu has the same line. Listed where the pane with the keyboard is a Thread whose agent is awake.
    SleepThread,
    /// Every Thread that is idle but the one with the keyboard, put to sleep at the person's word, each as `Sleep` does it; one line says how many went.
    /// Listed where a Thread is awake that the keyboard is not in.
    SleepIdleTabs,
    /// The file that is open in the viewer, as it was at `HEAD`, at the branch the project grows from, or at one of the last commits that touched it:
    /// a list to pick from, then the file read only (`workspace/card/preview/at_revision.rs`). Listed while a file of this Mac is open in the viewer.
    OpenFileAtRevision,
    /// Back to the place before this one: the tab, and the file over it, the person was in (`workspace/nav_history.rs`). Listed while there is one.
    GoBack,
    /// Forward again to the place that Back left. Listed while there is one.
    GoForward,
    /// The keyboard goes to the next area of the window, from left to right: the list of the tabs, the Sessions, the panes, the files
    /// (`workspace/focus_areas.rs`), with a ring round it. What F6 does.
    NextArea,
    /// The same the other way (Shift-F6).
    PreviousArea,
    /// The build output (`target`, `.next`) of the Worktree that the tab in front is in is taken away, and the window says how much (`workspace/
    /// tasks/clear_build.rs`, and `cursio worktree clear-build` for the same on the command line). Listed where the tab is in a task of Cursio's;
    /// refused while an agent is at work in it.
    ClearBuildOutput,
    /// The project's dev command started in the Worktree of the task that the tab in front is in, in a tab of its own, on a port that only this task has (`PORT`); the Browser opens on
    /// the page beside the Thread when the server listens (`worktree/run.rs`, `workspace/tasks/run.rs`, b1720). Listed where the tab is in a task of Cursio's whose project has a dev command.
    RunTask,
    /// The project's tests run in the task's Worktree, in a tab of their own. Listed where the project has a `test` command.
    TestTask,
    /// The project's build run in the task's Worktree, in a tab of its own. Listed where the project has a `build` command.
    BuildTask,
    /// The dev server that `Run task` started for the task is ended (Ctrl-C into its tab). Listed while one is up.
    StopTaskRun,
    /// A list of the commands whose keys the Keyboard page can change, to pick the one whose key is to be recorded: the pick opens Settings,
    /// Keyboard, with that command's row waiting for the press (`workspace/keybinding_pick.rs`, `SettingsView::show_key_recording`).
    ChangeKeybinding,
    /// One line with the version, the build, the system and the chip, on the clipboard, to paste into an issue: the item of the Help menu of the
    /// same name (`version_info.rs`).
    CopyVersionInfo,
    /// The head of a pane one step lower with narrower padding, or as it was: half of the switch `Compact layout` on the Appearance page (`pane_style`; the switch writes it together with `density`).
    TogglePaneStyle,
    /// Which Option key sends Alt and which types the layout's characters (`terminal.option_as_meta`: the row `Option as Meta` of Settings): a list of the five, Alt, Special, Left, Right and Auto, the one in use
    /// ticked, where it took the settings to the row before (`workspace/setting_lists.rs`). It has no key of its own.
    ChangeOptionKeyBehavior,
    /// The time between the cursor's blinks (`terminal.cursor_blink_interval`), asked for in milliseconds in the palette itself, on the same question as the other typed numbers (`workspace/terminal_look.rs`, b5126):
    /// the pick is the one the stepper `Blink interval` of Settings makes, and nothing takes the person to that page. It has no key of its own.
    ChangeCursorBlinkInterval,
    /// Colours 16 to 255 of a program's palette made from the look in use, or xterm's again: the row `Extended palette` of Settings, Appearance, which writes the
    /// key of each family of looks (`extended_palette`, build118 t3; `extended_palette_dark` and `_light`, b3499).
    ToggleExtendedPalette,
    /// The list of what goes on (the funnel at the foot of the vertical tabs) also keeps a tab where a program runs and one where a program ended until it
    /// is seen, or goes back to the agents and what rang: the switch of Settings, Appearance, saved the same way (`activity_idle`, `build117`, t1).
    ToggleActivityIdle,
    /// A tab of the list of what goes on with several busy panes has a line for each of them, or is one row again: the switch of Settings,
    /// Appearance, saved the same way (`activity_each_process`, `build117`, t2).
    ToggleEachProcess,
    /// The list of what goes on (the funnel at the foot of the vertical tabs) is put in the order of its sessions, as the line `Session` under `Group by` in the menu of the funnel does
    /// (`eye_group`). Listed always, as the menu lists both lines: the order in force carries the check mark, and a press of it writes nothing.
    GroupActivityBySession,
    /// The same list with what needs the person first: the line `Needs you first` of that menu (`eye_group`).
    GroupActivityByNeed,
    /// The two interface styles, Glass and Classic, as a page of two names with the one in use marked (`interface_style`, build119).
    ChangeInterfaceStyle,
    /// The list of the vertical tabs is not drawn beside the panes: it comes over them when the pointer is at the left edge of the window
    /// (`tabs_hide = "auto"`, the choice `Hidden at the edge` of the row `Tab list` of Settings, Appearance; `build124` t2). Listed while the tabs are vertical and the list stands.
    /// The list of the vertical tabs is not drawn beside the panes: it comes over them when the pointer is at the edge of the window that the list stands at, the left one
    /// or, where it was put on the right (`tabs_side`), the right one (`tabs_hide = "auto"`, the row `Auto-hide the tab list` of Settings, Appearance; `build124` t2).
    /// Listed while the tabs are vertical and the list stands.
    HideTabListUntilNeeded,
    /// The list of the vertical tabs stands beside the panes again (`tabs_hide = "never"`). Listed while the list hides.
    AlwaysShowTabList,
    /// The menu that dresses the window (Customize View): the colour scheme, the tabs, the panes, the look of the interface, and which
    /// buttons the top bar and the head of a pane show (`build127_calm_chrome_rex_model`).
    CustomizeView,
    /// The list of the notices (`notices_list.rs`, build240): what the foot line said, what an agent said of its tool servers, what a command that ran long came
    /// to, an agent's own update. It is also a line of the pane's `...` menu and of the View menu. Listed while the window has a tab to draw it over.
    Notices,
    /// The whole list of the vertical tabs is put away, and the bar names the tab in front (the first button of the list's head does the same;
    /// the window's own memory, nothing is written; `build130_tab_list_one_list`). Listed while the tabs are vertical and the list stands.
    HideTabList,
    /// The list that was put away comes back as wide as it was. Listed while it is away.
    ShowTabList,
    /// Splits the pane that has the keyboard to the right when it is at least as wide as it is tall, and down when it is taller, the pane judged in
    /// points as it is drawn (Rex's `Split Pane Best Fit`; `build132`, b648). It is `Split right` or `Split down`, chosen by the shape, so the rules
    /// of those two (the new pane's folder, what a zoomed or a floating pane does) are theirs. In a terminal pane it has Command-Return (`split-best-fit` of
    /// `keymap/table.rs`), which the palette does not write beside the row: there Command-Return splits the row that is lit.
    SplitBestFit,
    /// Puts the path of the settings file (`config::config_path`) on the clipboard, whole and on one line, and says `Copied the settings file path`
    /// (Rex's `Copy Settings Path`, said with the one name the window has for its file; `build132`, b649). The Diagnostics page of Settings has a button for the
    /// same line. It has no key of its own.
    CopySettingsPath,
    /// Looks for a newer Cursio now, whatever day the last answer came: the daily check's own question of the same place, at most once a minute, not
    /// while an agent of the window is at work and not at all while `Look for updates` is off; it says what it found in one sentence and a
    /// one-line note (`workspace/update_now.rs`; `build135_updates_download`, t1). The Cursio menu and the About page have it too. It has no key of its own.
    CheckForUpdates,
    /// The row of a Thread in the vertical tabs and in the Sessions panel has a second line, the agent's word and the model, or goes back to the
    /// title alone: the switch `Model under Threads` of Settings, Appearance, saved the same way (`list_rows`, `build138` t3). It has no key of its own.
    ToggleListModel,
    /// The icons of the files in the Files tree and in the Changes list are tinted by their type, or go back to the quiet grey: the choice `File icons` of
    /// Settings, Appearance, saved the same way (`file_icons`, `build148`). It has no key of its own.
    ToggleFileIcons,
    /// The list of the vertical tabs shows only the tabs where an agent is at work, or every tab again: what the funnel at the foot of the list does (design36, his
    /// A735 and A762; it was the eye at the top of the list, which the calm top (`build149_one_row_chrome`, his A570: the owner did not see what the icon is for) did
    /// not draw). The funnel is always drawn with the list now, and this is its door in the palette beside the one `...` menu's line for a list that is put away.
    /// Listed while the tabs are vertical. It has no key of its own.
    ToggleActivity,
    /// The floating pane that has the keyboard is put away: it is not drawn, its program goes on, and one chip in the strip along the foot of the tab
    /// brings it back to the box it had (`workspace/float/minimize.rs`, `b681`). Listed while a floating pane has the keyboard. It has no key of its own.
    MinimizeFloatingPane,
    /// Every floating pane of the tab in front is put away into the strip (`MinimizeFloatingPane`, for all of them). Listed while one is drawn. It has no
    /// key of its own. It is a toggle (b2272): while none is drawn and a press of it put some away it is listed as `Show all floating panes` and brings
    /// those back, and no float that was put away by hand.
    MinimizeAllFloatingPanes,
    /// A new shell starts in the folder of the pane under the keyboard and floats over it in the next free corner at once, the split untouched, so a tab with one
    /// pane has a float too (`workspace/float/fresh.rs`, b2273; Rex's `pane.new_floating`). A shell only. Listed while the tab has room for one more float
    /// (three at most). It has no key of its own.
    NewFloatingPane,
    /// The floating pane that has the keyboard goes to the next corner of its tab, clockwise, and a float that stood there takes the corner it leaves
    /// (`workspace/float/mod.rs`): the keyboard's way to do what a drag over a corner does. Listed while a floating pane that is drawn has the keyboard.
    /// It has no key of its own.
    MoveFloatingPaneToNextCorner,
    /// The folders and files that the last commands of this Mac's panes were about, as a list: the one that is picked is typed into the pane that has the
    /// keyboard, whole and quoted for its shell (`build186`, l2). It has a row in the table of keys, with Control-Command-I until a person changes it.
    InsertRecentPath,
    /// The folders that the panes are in and that the last commands were run in or named, as a list: the one that is picked is gone to by the pane that has the
    /// keyboard, at its shell's prompt (`cd`, run: the pane's folder really changes, which `InsertRecentPath` only types a path for). It is listed where the pane in front is a
    /// shell at its prompt, and its key (Command-G, where the shell waits for a command and no find bar is open) is in the table of keys.
    GoToRecentDirectory,
    /// The list of the vertical tabs goes to the other side of the window (`tabs_side`, build187, b673): `Put the tab list on the right` while it
    /// stands at the left, `Put the tab list on the left` while it stands at the right (`title_while_on`, the same way as the other switches). Listed
    /// while the tabs are vertical. It has no key of its own, and it is the same write as the choice `Tab list side` of Settings, Appearance.
    TabsSide,
    /// The strip of the horizontal tabs goes to the other edge (`strip_at`, his A1039f): `Put the tabs at the bottom` while it stands along the top, `Put the tabs at the top` while it stands at the bottom
    /// (`title_while_on`, as `TabsSide` does). Listed while the tabs are horizontal: with the list there is no strip to put anywhere. It has no key of its own, and it is the same write as the choice
    /// `Top` and `Bottom` of `Tab position` in Settings, Appearance.
    TabsStripAt,
    /// The line `About Cursio` of the Mac's menu bar, for a window that has none: Settings opens on its About page, where the version and the build
    /// are (the Mac's own About panel is the system's, and Windows has no such panel). Listed only where there is no menu bar (`listed_when`;
    /// `build177`, t4). It has no key of its own.
    About,
    /// The line `Minimize` of the Mac's Window menu: the window goes to the taskbar. Listed only where there is no menu bar. Its key is the menu's
    /// line's and the Keyboard page's, and it has none of its own here.
    Minimize,
    /// The line `Zoom` of the Mac's Window menu: the window fills the screen (on Windows `zoom_window` maximizes, and the caption button or a double
    /// press on the bar brings it back). It is `Zoom window` here, as `Zoom pane` and `Interface size: bigger` are rows of their own. Listed only where
    /// there is no menu bar. It has no key of its own.
    ZoomWindow,
    /// The line `Next Computer` of the Mac's Window menu: the window goes on to the next computer of the list, as the menu's line asks the shell. Listed
    /// only where there is no menu bar. It has no key of its own here.
    NextComputer,
    /// The line `Previous Computer` of the Mac's Window menu: the other way round. Listed only where there is no menu bar. It has no key of its own here.
    PreviousComputer,
    /// The line `Open Settings File` of the Mac's Help menu: the settings file, as text, in the editor of the machine (`config::open_settings`). Listed only
    /// where there is no menu bar. It has no key of its own.
    OpenConfigFile,
    /// The sessions are opened with their fold of the archived sessions open: where a person finds what they put away (`build201_tabs_calm` t4, A670). It is the same
    /// door as the switch `Show archived` of the funnel's menu in the tab list. It has no key of its own.
    ArchivedSessions,
    /// A new Thread of the agent that New Thread takes, marked as a Manager, with the words that tell a Manager how to lead on its line for the person to read and
    /// send (`BriefManager`'s words): nothing is sent, Enter is the person's. It is a row of the palette and has no key and no place in the `+` menu of its own.
    NewManager,
    /// Every Thread that a limit stopped, whose limit has reset and that stands where the limit left it, is told `continue`, the one that stopped first
    /// first and two seconds apart: what `Continue all 3` on the banner of a limit's reset does (`workspace/continue_all.rs`, `build230`, his A703). Listed
    /// while two or more Threads stand so. It has no key of its own.
    ContinueAllStopped,
    /// The Thread in front goes to the message of the person before the place that is read: what `⌘↑` does with the keyboard on the Thread and not in its field
    /// (`chat_ui/prompt_walk.rs`). Listed where the pane in front is a Thread with a message of the person in it.
    ThreadPreviousPrompt,
    /// The Thread in front goes to the message of the person after the place that is read, and from the last of them to the end of the Thread (`⌘↓`).
    ThreadNextPrompt,
    /// The window fills the screen, or goes back to being a window: `Enter full screen` while it is a window and `Exit full screen` while it fills the screen
    /// (`title_while_on`; each frame notes which, `Workspace::note_full_screen`). The View menu's line `Enter Full Screen` is the same command in the menu's
    /// words (`app::full_screen_words`). A Mac has the green button as well, and a window of Windows has no other door to it. Its key is Control-Command-F on a Mac. This is the
    /// window itself, not `RailOverFullScreen`, which is where the rail shows over the full-screen windows of other apps.
    ToggleFullScreen,
    /// The window's top row (the traffic lights, the window's buttons and the strip of tabs along the top or the foot) comes only under the pointer, in every layout (`chrome`):
    /// `Show the toolbar on hover`. Listed while the row says anything else. It has no key of its own, and with the next two and `RevealToolbar` it is one of the doors of the key
    /// `chrome` (the row `Toolbar` of Settings is the fourth).
    ToolbarOnHover,
    /// The window's top row is drawn all the time and takes its room (`chrome = "always"`): `Always show the toolbar`. Listed while the row says anything else.
    ToolbarAlways,
    /// The window's top row is away until a hand brings it (`chrome = "hidden"`): `Hide the toolbar`. The pointer at the top brings nothing then, and `RevealToolbar` does. Listed
    /// while the row says anything else.
    ToolbarHidden,
    /// The window's top row comes for a few seconds, over the panes, as it comes under the pointer: `Reveal toolbar` (Rex Beta's command of the name). Listed where the row is away and
    /// nothing has brought it, which is what `hidden` is for; a press in a pane or Escape puts it away at once.
    RevealToolbar,
    /// The sessions of the agents that run right now, whoever started them, as a list to open the agent's own screen on one of them in a new pane, for an agent that has a
    /// door onto a session that runs; a press on one that cannot be joined says in one line why (`workspace/card/join.rs`, `build273`). It never starts a second agent on a
    /// session. Listed where the window is on this computer. It has no key of its own, and the `+` menu has the same line.
    JoinSession,
    /// The settings, at the Subscriptions page: what each agent says of its plan (the windows of 5 hours, of a week, of a month, and when each resets), and what the agents
    /// used (`build280_subscriptions_place`; the Usage foot of the Sessions panel is gone and this is where its facts are). It has no key of its own.
    OpenSubscriptions,
    /// Every Thread that a restart cut and that stands offered `Continue where it stopped` is told what the press of its own strip tells it, the lowest pane first and two
    /// seconds apart: what `Continue all 3` on the strip of such a Thread does (`workspace/continue_all.rs`, b2414). Listed while two or more Threads stand so. It is a press,
    /// never by itself, and it has no key of its own.
    ContinueAllCut,
    /// The tabs that are hidden (`tabs_hide = "hidden"`, the choice `Hidden` of the row `Tab list` of Settings, Appearance) are brought by hand, the list as its drawer or the strip, and stay until
    /// Escape, a press in a pane or the same door (`workspace/tabs_hidden.rs`, his A1046b). Listed while the tabs are hidden and not on show. It has no key of its own: F6 brings the list's
    /// drawer, and the View menu's `Show or Hide Tab List` brings either.
    RevealTabs,
    /// The computers that are not connected are left out of the list of the tabs, or every computer is listed again: the switch `Only online` of Settings, Computers, saved the same way
    /// (`computers_only_online`, his A1046c). It has no key of its own.
    ToggleOnlyOnline,
    /// The marks on the tabs, the dot at the corner of a tab's card and the turning dots of a tab at work, are taken off or put on again: the switch `Show activity in tabs` of Settings, Appearance, saved the
    /// same way (`tab_status`, b3179, Rex Beta's `Show Activity in Tabs` and `Hide Activity in Tabs`). It has no key of its own.
    ToggleTabStatus,
    /// What the cursor looks like (`terminal.cursor_shape`), picked from a list of the five shapes with the one in use ticked: Auto, Block, Rounded, Bar or Underline, the words of the row
    /// `Shape` of Settings (`workspace/setting_lists.rs`). `ChangeCursorBlinkInterval` is the other command for the cursor: it asks for the time between the blinks in milliseconds.
    ChangeCursorStyle,
    /// The files that the screen of the pane in front names, shown in the system's Quick Look panel (`quicklook.rs`, b3544; Command-Y): a Mac's own, so a Windows palette does not list it.
    /// A second press puts the panel away. Web addresses are only counted and said, never fetched.
    QuickLook,
    /// The file of ssh (`~/.ssh/config`, where each computer is said how it is reached) opens as text in the editor of the machine, made empty where there is none (b3581, Rex Beta's `Open SSH
    /// Configuration File`): the door that the block `SSH agent` of Settings, Computers has as a button. It has no key of its own.
    OpenSshConfig,
    /// Opens a Thread that was saved as a file (`ExportThread` writes one) in a tab of its own: the dialog asks for the file, and what it holds is the Thread's rows with no agent in it
    /// until one is chosen (this computer's: a window of another computer has none to go on with). It has no key of its own.
    ImportThread,
    /// Writes the Thread in front, where it has had something said in it, to a file whose place the dialog of the system asks for, as the line `Export Thread...` of the pane's head menu
    /// does for its own pane; `ImportThread` opens the file again. It has no key of its own.
    ExportThread,
    /// The words that a person types, looked for in the lines of the files of the project: the one search narrowed to the text of the files (its prefix is `%`). Its key is Shift-Command-F.
    SearchInFiles,
    /// The line after the one that was opened last of what the search of the files found, opened where it stands; after the last line it begins again. Its key is F4.
    NextSearchResult,
    /// The line before the one that was opened last of what the search of the files found; before the first line it goes to the last. Its key is Shift-F4.
    PreviousSearchResult,
    /// The pictures that the Thread in front holds, side by side in one sheet over the window, the newest first: one that scrolled out of sight long ago is a press from view. Its key is Shift-Command-'.
    OpenGallery,
    /// Splits the pane that has the keyboard as `Split right` does, and puts the new pane to its LEFT (Rex's `pane.split.left`, Command-Shift-Left). The rules of `Split right` are its
    /// own (the new pane's folder, what a zoomed or a floating pane does): the new pane is made where `Split right` makes it and is then taken to the other side of the pane.
    SplitLeft,
    /// Splits the pane that has the keyboard as `Split down` does, and puts the new pane ABOVE it (Rex's `pane.split.up`). Rex gives it Command-Shift-Up, which is the key of a Terminal
    /// pane's `Select last output` here, so it has no key of its own unless a person gives it one (`split-up` of `keymap/table.rs`).
    SplitUp,
    /// Draws the head of the pane that has the keyboard whole, or puts it back as the setting `pane_head` has it (Rex's `Reveal Pane Header`). It is listed while the heads are not all drawn
    /// whole already. It has no key of its own.
    RevealPaneHead,
    /// Zen mode: the window keeps one view, the pane that has the keyboard, over all of the window, and puts away the list of the tabs, the panels and the bar
    /// (`workspace/zen.rs`). `Enter Zen mode` while it is off and `Leave Zen mode` while it is on (`title_while_on`); Escape twice and the button of the corner leave it
    /// too. Its key is Control-Command-Z on a Mac.
    ZenMode,
    /// The Terminal pane in front goes into copy mode, or out of it: its keys move a cursor over what the pane keeps (the screen and the history), select by character, line
    /// or block, search, find a letter and copy, as Vim's do (`copy_mode`, `view/copy_mode_pane.rs`). Its key is Command-Shift-E (Alt-Shift-E on Windows). A Thread has no
    /// screen of a shell to go over, so the window says so there.
    CopyMode,
    /// Writes the Thread in front, where it has had something said in it, as the Markdown document that `Copy Thread as Markdown` makes, to a file whose place the dialog of the system asks
    /// for, as the line `Export Thread as Markdown...` of the pane's head menu does for its own pane. It has no key of its own.
    ExportThreadMarkdown,
    /// The session of the pane that has the keyboard, put into the fold at the foot of the Sessions list as the row's own Archive does (`workspace/card/session_rows.rs`, b3700; Shift-Command-E;
    /// Cursor's `archiveActiveAgent`). Offered where the pane has a session that is not in the fold. It is not `Archive task`, which takes a Worktree away.
    ArchiveSession,
    /// The session of the pane that has the keyboard, taken out of the fold (Cursor's `unarchiveActiveAgent`). Offered where the pane's session is in it; it has no key.
    UnarchiveSession,
    /// The whole window goes, with its tabs, as its red button does (b3536, Rex Beta's `client.window.close`): what is kept is written down first, and a window that is always at hand is
    /// only sent away. Shift-Command-W: Option-Command-W is Close tab, and Command-W is Close pane.
    CloseWindow,
    /// The folders that a shell may be taken to are listed, and the one that is picked is gone to by a `cd` that the shell is given and runs (b3545, Rex Beta's `pane.go_to_directory`): listed only
    /// while a shell stands at its prompt in the pane that has the keyboard (`go_to_directory.rs`). Shift-Command-G opens the same list where no find is open, as it is Find previous's otherwise;
    /// the row has no key of its own.
    GoToDirectory,
    /// The work panel (the Files and Changes tabs) fills the whole window, over the panes (b3556, Cursor's `enterEditorPanelFullscreen`), and the same row puts it back
    /// (`files_fill.rs`): the panes stay where they are laid out, so no program in a pane is told another size. Shift-Command-M, as in Rex Beta and Cursor.
    FilesFill,
    /// The link of the pane in front goes on the clipboard (b3588, Cursor's `copyAgentDeeplink`): `cursio://thread?agent=KEY&session=ID`, which goes back to the Thread (`deeplink.rs`). Listed
    /// over a Thread that has said its session (the key is the Terminal's own for the last output in an agent's own screen); Shift-Command-C in a Thread.
    CopyThreadLink,
    /// The picker of looks for the side of the pair that the window wears while the system is light (`theme_light`): what is picked in it is written as that side and as
    /// nothing else, so the window's own look is not touched (`Palette::themes_for`, b3360). Listed beside `ChangeTheme`.
    ChangeLightTheme,
    /// The same for the side that is worn while the system is dark (`theme_dark`).
    ChangeDarkTheme,
    /// What the window hides at the top comes for a few seconds, without the pointer going to find it: the list's drawer or the strip of the tabs that hide (`tabs_hide`) and the top
    /// buttons that come under the pointer (`chrome`); each goes the way the pointer's goes when the time is over, and a press in a pane ends it at once
    /// (`workspace/glance.rs`). Listed while the window hides something that is not on show. Its key is Option-Command-B on a Mac and it has none on Windows.
    GlanceAtBar,
    /// The head of every pane of the tab in front is drawn whole for a few seconds, as it is while a menu of the pane hangs from it, and each is as it was at rest when the time is over
    /// (`workspace/glance.rs`). Its key is Option-Command-Shift-T on a Mac and it has none on Windows.
    GlanceAtHeads,
    /// The update that waits is installed at the first quiet moment: nothing runs or asks in any pane of the window and the person has been away a few minutes (`workspace/update_window.rs`, b3538; Option-Shift-Command-U; Rex's `client.update.accept_when_idle`). Offered only where
    /// the window can install an update itself (a Windows build that runs from the folders of the setup) and has one to install; where it cannot, the key says so.
    InstallUpdateWhenIdle,
    /// Closes every other pane of the tab that has the keyboard, the floats among them, and keeps the pane that has it (Rex's `pane.close_others`, b1618); a pane where an agent works or
    /// waits for an answer asks first, as it does for the `Close other panes` line of the pane's menu. It is listed while the tab has more than one pane, and has no key of its own.
    CloseOtherPanes,
    /// Shows the Changes panel and opens the list of branches in it, with the keyboard in its field: what the branch chip of the panel does when it is pressed, from wherever the keyboard
    /// is (Cursor's `openBranchSelector`). It is listed while the panel has a project to show. Its key is Option-Command-.
    OpenBranchPicker,
    /// Opens the bar under the head of the file that is looked at, with the keyboard in a field that asks for a line (Cursor's `showFileGoToLine`): Enter picks that line and brings it into
    /// view, Escape puts the bar away. It is listed while the file shows lines. Its key is Control-G.
    GoToLine,
    /// Puts a column beside the lines of the file that is looked at that says who wrote each of them and how long ago, from what git knows of them, or takes it away again (Cursor's `toggleGitBlame`). It
    /// is listed while a file of this computer is shown as its lines, and its title says the state a press goes to (`Show git blame`, then `Hide git blame`). It has no key of its own.
    ToggleGitBlame,
    /// Puts the link to the file that is looked at, on the page of the host that keeps the project's remote, on the clipboard, with the lines that are picked in it (Cursor's `copyRemoteFileLink`). It
    /// is listed while a file of this computer is looked at. A project with no remote, a host that has no way of writing a link here and a file that the remote does not have say so in its place.
    CopyRemoteLink,
    /// Takes the keyboard to the pane that had it before this one, in any tab of the window (Rex's `pane.focus_recent`): a second press is back where the first began. It is listed
    /// while there is such a pane (`workspace/pane_trail.rs`). Its key is Control-Command-R.
    GoToRecentPane,
    /// The same among the panes of the tab in front (Rex's `pane.focus_recent.in_tab`). Its key is Shift-Control-Command-R.
    GoToRecentPaneInTab,
    /// Takes the keyboard one pane further back through the panes that had it, in any tab, for each press (Rex's `pane.focus_back.in_session`, whose session is the window here).
    /// Its key is Control-Command-B.
    FocusBackInWindow,
    /// The same among the panes of the tab in front (Rex's `pane.focus_back.in_tab`). Its key is Shift-Control-Command-B.
    FocusBackInTab,
    /// Asks for the name of the pane that has the keyboard, in a card under its head (`workspace/pane_names.rs`; Rex's `Rename Pane…`). It is listed where there is a pane to name, and has no key of its own.
    RenamePane,
    /// Makes the terminal of the pane that has the keyboard new: the screen and the lines above it, the modes and the scrolling region (`workspace/pane_reset.rs`; Rex's `Reset Terminal`). It has no key of its own.
    ResetTerminal,
    /// The terminal's line height set by a typed percentage (Rex Beta's `Change Line Height`): the palette asks for one number, 0 is the spacing the font gives, and Enter writes it as the stepper of
    /// Settings, Terminal does (`workspace/setting_asks.rs`). It has no key of its own.
    ChangeLineHeight,
    /// How thick the strokes of the terminal's text are, picked from a list (Rex Beta's `Change Terminal Font Style`, which this setting is the nearest thing to): Thinner, Normal or Thicker, with the one
    /// in use ticked, and a pick writes what the row `Stroke weight` of Settings, Terminal writes (`workspace/setting_lists.rs`). It has no key of its own.
    ChangeFontWeight,
    /// How loud Cursio's own sounds are, picked from a list: Quiet, Normal or Loud, with the one in use ticked (`workspace/setting_lists.rs`). It has no key of its own.
    ChangeSoundVolume,
    /// Where the line that says what the window just did stands over the panes, picked from a list: the six places of `notifications.position`, with the one in use ticked
    /// (`workspace/setting_lists.rs`). It has no key of its own.
    ChangeNoticePosition,
    /// Which of the bold and italic faces the terminal's text is drawn in, picked from a list: the font's own, drawn by hand where the font has none, or plain, with the one in use ticked
    /// (`font.bold_italic`, the row `Bold and italic` of Settings, Terminal; `workspace/setting_lists.rs`). The row `Font style` of that page (`font.style`) is a face of the family by its name, which is a list that the text
    /// system makes and not a few words, so it stays on its page. It has no key of its own.
    ChangeFontStyle,
    /// The keys of the window as one page to read (Cursor's `keybindingHelp`, Rex Beta's list of its keys): every command that has a key now, under the heading of its group on the Keyboard page of
    /// Settings, with the keys it has; what is typed finds a row by its name or by its keys, and Return only closes the page (`workspace/key_help.rs`). Control-Shift-/.
    ShowKeyboardShortcuts,
    /// The review of the Changes list (`card::viewed`): opens the file that is listed before the one that is open (the last when none is open), going round at the start, whether
    /// it is viewed or not: the way back that stands beside `NextUnviewed`. Listed while files are listed. It has no key of its own: the key that would pair with `⌥⌘V` is the
    /// Mac's for pasting as plain text.
    PreviousFile,
    /// The tabs by when they were in front, newest first (Cursor's `Ctrl+Tab`, b3647): the list of the open tabs with the one that was in front before this one lit. A key that is held when it is
    /// opened goes on down the list with each press and lets the lit tab come to the front when it is let go of; from the palette it is a list like the others. It is listed with two tabs or
    /// more. It has no key of its own: Control-Tab is Next tab (Rex Beta's way), and a person who wants Cursor's gives it one on the Keyboard page (`recent-tabs`).
    RecentTabs,
    /// The same list from its other end (Cursor's `Ctrl+Shift+Tab`, b3648): the open tabs by when they were in front with the one that has been out of front the longest lit, so that a key held
    /// over it goes UP the list, to the tabs that were in front more lately. It is listed with two tabs or more and has no key of its own (`recent-tabs-oldest`).
    RecentTabsOldest,
    /// The agent that has the keyboard, a Thread or an agent's own screen, is taken out of the window into a window of its own and shown there alone (`workspace/agent_window.rs`): it
    /// MOVES, so the session is in one place at a time, and closing that window gives the agent back as a tab where its tab stood. The line `Move to window` of an agent's row in the
    /// Sessions list and in the list of the tabs does the same for its row. It is listed over an agent that runs in this window (not over a plain shell, a Browser, or an agent that is
    /// in a window of its own already) and has no key of its own.
    MoveToWindow,
    /// Asks the page of the Browser for itself again from the server, with nothing of it taken from the cache (`Cmd::HardReload`; b3811). It is listed while a Browser pane is drawn. Its key is
    /// Shift-Command-R where a Browser pane has the keyboard (the context `Browser` of `keymap/table.rs`).
    HardReload,
    /// The links that the screen of the Terminal in front shows, as a list to open one from (`links/screen.rs`, b3628; Cursor's `Open Detected Link...`): the web addresses, the links a
    /// program marked and the paths of files that are there, the one nearest the foot of the screen first, and the one that is picked opens as a Command-click on it opens. Its key is
    /// Shift-Command-H (Alt-Shift-H on Windows): Cursor's own chord for it is `Go to a tab` here.
    OpenScreenLink,
    /// Puts an archive away again that an Undo took back a moment ago (b3604, Rex Beta's `Redo`): the one taken back last, and then the one before it. It is listed only straight after an undo of
    /// an archive (the Command-Z of the window or the Undo on the line) and while seven seconds have not gone by since, and a press of Archive in between takes it away (`workspace/card/session_redo.rs`).
    /// Its key is Shift-Command-Z; a field that has the keyboard keeps its own.
    Redo,
    /// The Help menu's Copy Recent Events (b2577): a short text of what lately happened to the window, on the clipboard, for whoever looks into a fault (`diary.rs`). It has no key of its own: Windows has no
    /// menu bar, so this is its door there.
    CopyDiagnostics,
    /// The keyboard goes to the filter at the foot of the tab list, which opens for it as it opens for a press on the foot (`workspace/foot_filter.rs`, his b4163). It is listed where that filter is drawn: the
    /// tabs are in the list and the list is not put away or hiding. It has no key of its own.
    FocusFilter,
    /// Reads the sessions that are over again now, and not when they are due (`workspace/palette_words.rs`, his b4163): the list or the card that shows them is drawn from what is read. It is listed while the
    /// sessions are shown, as rows of the tab list or as the card, and has no key of its own.
    RefreshSessions,
    /// Which releases the look for a newer Cursio reads, picked from a list: Stable or Preview, with the one in use ticked (`workspace/setting_lists.rs`, his b4163). It writes what the choice on Settings, About
    /// writes, and has no key of its own.
    SetUpdateChannel,
    /// How far Cursio looks after its own updates, picked from a list: not at all, look only, look and download, or (where the build can) install by itself, with the one in use ticked
    /// (`workspace/setting_lists.rs`, his b4163). It writes what the three switches of Settings, About write, and has no key of its own.
    SetUpdateAutomation,
    /// The report that the page Diagnostics copies for an issue goes on the clipboard, as that page's `Copy report` puts it there (`workspace/palette_words.rs`, his b4163): the version, the build and the
    /// system, then each part of the page in the doctor's words. It has no environment, no token and no key in it, and no word of any message. It has no key of its own.
    CopyDebugInfo,
    /// The pane that has the keyboard rings as an unread one, whatever it is, a Terminal, a Browser or a Thread (`workspace/unread_marks.rs`, his b4146): the dot of its tab, the count of the Dock
    /// and the jump key follow it, a look at the pane puts it out, and the mark is kept over a restart. Offered where the pane can be marked (`card/read_marks.rs`). Its key is Option-Command-U.
    MarkAsUnread,
    /// Where the strip of the floating windows that are put away stands, picked from a list of the four corners of the panes with the one in use ticked (`put_away_at`, b4149: the row `Put-away
    /// windows` of Settings, Terminal; `workspace/setting_lists.rs`, `workspace/float/put_away.rs`). It has no key of its own.
    MovePutAwayWindows,
    /// The capsule of Back and Forward, in the top bar of the tabs along the top and in the head of the list of the vertical tabs, comes or goes (`nav_buttons`, b4145, Rex Beta's `Show Back and Forward
    /// Buttons`): the switch of Settings, Appearance, saved the same way. ONE command that says the state it goes to in its title. It has no key of its own: the keys of the two halves are
    /// `Go back` and `Go forward` (`⌥⌘[`, `⌥⌘]`).
    NavButtons,
    /// The bar under the Terminal pane in front that goes back through what its screen was (b1703, `workspace/replay_bar.rs`): a track along the last hour of the tape that the session server keeps of the
    /// pane, a handle to pull, how far back, and `Live`. It is listed over a Terminal pane when the server reads the question that asks for the tape, and has no key of its own; the row says `Hide replay bar`
    /// while the bar is open.
    ToggleReplayBar,
    /// The ten lines for copy mode that Rex Beta's palette has (b4267, `copy_mode::PaletteLine`): each is what a key of the mode does, done by the same function, and none has a key of its own (a person may give
    /// one on the Keyboard page). They are listed while a Terminal pane has the keyboard, and a line that needs the mode takes the pane into it first. This one begins the mode, and leaves one that is on as it is
    /// (`Copy mode` is the one line that goes both ways).
    CopyModeEnter,
    /// `q`: ends copy mode and puts the pane back where it was scrolled to.
    CopyModeExit,
    /// The next key moves the cursor, as it does anywhere in the mode.
    CopyModeMove,
    /// `/`: the line that a search of the whole history is typed in.
    CopyModeSearch,
    /// `f`: a letter to go to in the line.
    CopyModeFind,
    /// `;`: the last find again.
    CopyModeRepeatFind,
    /// `v`: a selection by character from the cursor, or its end.
    CopyModeSelect,
    /// `o`: the cursor goes to the other end of the selection.
    CopyModeSwapEnds,
    /// The next keys are the digits of a count for the next move.
    CopyModeCount,
    /// `y`: copies the selection and ends the mode.
    CopyModeCopy,
    /// The card that chooses what stands behind the Threads (A1145, `chat_ui::scene_card`, `shell/scene.rs`): every background as a live thumbnail over the window, the one the pointer or an arrow
    /// key is on worn by the Thread behind the card, Return or a click to choose it and Escape to put the old one back. It is the same card as the `Choose...` of the row `Thread background` of
    /// Settings, which steps aside while it is open. It has no key of its own.
    ChooseScene,
    /// The Quick Terminal over every app: one terminal in a panel at the edge of the screen (`quick_terminal`), brought up, or brought to the keyboard when it is up already: a window of
    /// Cursio has the keyboard when this runs, so it never puts the panel away (the key of the whole system does). It works with no key, and asked for by name while the panel is off it turns
    /// the panel on. This Mac's: it is a window of the system's own kind.
    ShowQuickTerminal,
    /// The screen the Quick Terminal comes up on (`[quick_terminal] display`): a list of the three ways there are (where the mouse is, where the window in front is, the one with the menu bar), the one in use
    /// ticked, where a press went round them without saying which one it had come to. It has no key of its own. This Mac's.
    ChangeQuickTerminalDisplay,
    /// The five places the Quick Terminal may be pinned to (not at all, the top, the left, the right, the bottom), to pick one of: the row of Settings that writes the same. This Mac's.
    PinQuickTerminalTo,
    /// Whether the Quick Terminal stays up when the keyboard goes elsewhere: the one command, the state a press goes to in its title (`title_while_on`). This Mac's.
    KeepQuickTerminalOnTop,
    /// How thick the line round the pane in front is (`focus_border_strength`, b5130): a list of the three words of the row `Strength of the line` of Settings, the one in use ticked
    /// (`workspace/setting_lists.rs`). It has no key of its own.
    ChangeActivePaneHighlightStrength,
    /// How much of its colour the line round the pane in front keeps (`focus_border_opacity`, b5130: the `Opacity` of the row `Highlight active pane` of Settings): a list of the ten tenths, the one nearest to what the file
    /// says ticked. It has no key of its own.
    ChangeActivePaneHighlightOpacity,
    /// What a selection of the terminal is filled with (`terminal.selection_bg`, b5132: the field `Fill` of the row `Selection colours` of Settings), typed as `#rrggbb`, and the look's own where nothing
    /// is typed. The answer is the pick that the page's `Use` makes (`workspace/terminal_look.rs`). It has no key of its own.
    ChangeSelectionBackground,
    /// The colour of the selected text (`terminal.selection_fg`, b5132: the field `Text` of the same row), typed as the fill is. It has no key of its own.
    ChangeSelectionForeground,
    /// The family that the text of the terminal is drawn in (`font.family`, b5138): a list of the monospaced fonts of this computer, the one in use ticked. The fonts are looked for out of the way of the window
    /// the first time (what Settings does for its chips), and the list opens when they are found. It has no key of its own.
    ChangeTerminalFont,
    /// The size of the terminal's text in points, typed (`font.size`, b5139: the stepper `Font size` of Settings, whose range it keeps); the window follows at once, as it does for `Bigger` and `Smaller`. It has no key of its own.
    ChangeFontSize,
    /// How far apart the characters of the terminal are drawn, typed as the percentage of the width the font gives that the row of Settings shows (`110%`, 100 for the font's own), or as a move from it
    /// (`+10%`) or in points (`1pt`) as before (`font.cell_width`, b5141: the stepper `Cell width` of Settings). It has no key of its own.
    ChangeCharacterSpacing,
    /// The room at the two sides of the terminal's text in points, typed (`terminal.padding_x`, b5143: the stepper `Sides` of the row `Padding` of Settings, whose range it keeps); the panes follow at once, as they
    /// do for a press there. It has no key of its own.
    ChangeHorizontalPadding,
    /// The room under the last row of the terminal's text in points, typed (`terminal.padding_y`, b5143: the stepper `Bottom` of the row `Padding` of Settings, whose range it keeps). It has no key of its own.
    ChangeVerticalPadding,
    /// What the band round the cells of a pane is painted with (`terminal.padding_colour`, b5144: Rex Beta's `Padding fill`, off, automatic and always): a list of the three words that the row `Padding color` of
    /// Settings has, the one in use ticked. It has no key of its own.
    ChangePaddingFill,
    /// The dialog that brings the settings and the colours of a whole other terminal along (the one the Terminal page's `Import from another terminal` opens: what `ImportThemeFile` opened until b5145).
    /// It reads each terminal's own file where that terminal keeps it, so it has no file to pick by hand. It has no key of its own.
    ImportFromTerminal,
    /// The settings are opened on the page `macOS permissions`, with the keyboard in them (Rex Beta's `Grant System Permissions...`): what Cursio asks macOS for, whether it has each, and the
    /// button of each that opens its pane of System Settings. This Mac's: a Windows build has no such page. It has no key of its own.
    OpenPermissions,
    /// The project that stands after the one in front among the headings of the list comes to the front, on the tab of it that was in front last (Rex Beta's `Next Session`): past the last heading it goes round
    /// to the first, and a project that is folded is passed over, as `Next tab` passes over a tab that is. It has no key of its own.
    NextProject,
    /// The same to the project that stands before the one in front, going round from the first to the last (Rex Beta's `Previous Session`). It has no key of its own.
    PreviousProject,
    /// The tab that was in front last of another project than the one in front comes to the front (Rex Beta's `Go to Recent Session`): two presses toggle between the last two projects, as
    /// `Go to recent tab` does for tabs. It has no key of its own.
    GoToRecentProject,
    /// `Back` that stays in the project: the place before this one among those in the tabs of the project the tab in front is in (Rex Beta's `Go Back One Tab in Session`). It is the same history as
    /// `Back` walks, so `Forward` comes back over the places that were passed. It has no key of its own.
    BackInProject,
    /// `Go to recent tab` that stays in the project: the tab of the project that was in front before this one (Rex Beta's `Go to Recent Tab in Session`), so two presses toggle between the last two tabs of
    /// the project. It has no key of its own.
    GoToRecentTabInProject,
    /// `Focus back in window` that stays in the project: the keyboard goes one pane further back through the panes of the tabs of the project the tab in front is in (Rex Beta's `Go Back One Pane in
    /// Session`). It has no key of its own.
    FocusBackInProject,
    /// Asks for the name of the project of the tab in front in the palette's own line (Rex Beta's `Rename Session...`), with the name it has now in the line. An empty line takes the given name away and
    /// the project is called by its folder again; what is typed is written as the Projects page of Settings writes it. It has no key of its own.
    RenameProject,
    /// The navigator of the panes: every project of the window with its tabs and the panes of each tab, all in sight, to go to a pane by where it stands (`Palette::navigator`). It has no key of its own.
    GoToPane,
    /// How the trail of the cursor is drawn when it jumps (`terminal.cursor_trail_style`: the row `Trail style` of Settings): a list of the ten looks, the one in use ticked. It has no key of its own.
    ChangeCursorTrailStyle,
    /// How the panes, the line round the pane in front and the list of tabs move (`animation_style`: the row `Animation style` of Settings): a list of the three, the one in use ticked. It has no key of its own.
    ChangeAnimationStyle,
    /// When a Terminal draws its scrollbar (`terminal.scrollbar`: the row `Scrollbar` of Settings): a list of the three, the one in use ticked. It has no key of its own.
    ChangeScrollbar,
    /// The language of the window's words (`language`: the row `Display language` of Settings): a list of the three, the one in use ticked; Cursio reads the file when it opens, as it does for the row. It has no
    /// key of its own.
    ChangeLanguage,
    /// The settings are opened on the Automations page with the empty form of a new Automation in sight, as the bar's `New automation` does: an agent that stands ready and starts by itself at the
    /// times it is given, asked for in the words that a person has for it. It has no key of its own.
    NewStandingAgent,
    /// The keyboard goes to the pane that lies on the left of the one that has it, as the arrow key does (`move_focus`). It is listed while the tab has another pane. Its key is Option-Command-Left.
    FocusPaneLeft,
    /// The keyboard goes to the pane that lies on the right of the one that has it, as the arrow key does (`move_focus`). It is listed while the tab has another pane. Its key is Option-Command-Right.
    FocusPaneRight,
    /// The keyboard goes to the pane that lies above the one that has it, as the arrow key does (`move_focus`). It is listed while the tab has another pane. Its key is Option-Command-Up.
    FocusPaneUp,
    /// The keyboard goes to the pane that lies below the one that has it, as the arrow key does (`move_focus`). It is listed while the tab has another pane. Its key is Option-Command-Down.
    FocusPaneDown,
    /// The divider along the edge of the pane that has the keyboard goes one step to the left, as the arrow key does (`resize_by_key`). It is listed while the tab has another pane. Its key is Control-Command-Left.
    ResizePaneLeft,
    /// The divider along the edge of the pane that has the keyboard goes one step to the right, as the arrow key does (`resize_by_key`). It is listed while the tab has another pane. Its key is Control-Command-Right.
    ResizePaneRight,
    /// The divider along the edge of the pane that has the keyboard goes one step up, as the arrow key does (`resize_by_key`). It is listed while the tab has another pane. Its key is Control-Command-Up.
    ResizePaneUp,
    /// The divider along the edge of the pane that has the keyboard goes one step down, as the arrow key does (`resize_by_key`). It is listed while the tab has another pane. Its key is Control-Command-Down.
    ResizePaneDown,
    /// The pane that has the keyboard passes the pane that lies on its left and keeps the keyboard, as the arrow key does (`move_by_key`). It is listed while the tab has another pane. Its key is Option-Shift-Command-Left.
    MovePaneLeft,
    /// The pane that has the keyboard passes the pane that lies on its right and keeps the keyboard, as the arrow key does (`move_by_key`). It is listed while the tab has another pane. Its key is Option-Shift-Command-Right.
    MovePaneRight,
    /// The pane that has the keyboard passes the pane that lies above it and keeps the keyboard, as the arrow key does (`move_by_key`). It is listed while the tab has another pane. Its key is Option-Shift-Command-Up.
    MovePaneUp,
    /// The pane that has the keyboard passes the pane that lies below it and keeps the keyboard, as the arrow key does (`move_by_key`). It is listed while the tab has another pane. Its key is Option-Shift-Command-Down.
    MovePaneDown,
    /// A path typed in a list of the folders it names, to go to one in a new tab (Rex Beta's `pane.go_to_directory`, which `GoToDirectory` answers for a shell that waits at its prompt): what is
    /// typed (`/`, `~`, a drive) is looked into, and the list shows the folders in the folder that it names, those that begin with the name typed last, the folder itself first when the text ends
    /// with a separator. Tab completes the one that is lit and goes into it, and Return opens a new tab there. With nothing typed the list is the folders that the panes are in and that the commands
    /// ran in. Listed in a window of this Mac wherever the pane in front is. It has no key of its own: Shift-Command-G is Find previous's, and `GoToDirectory` has it where no find is open.
    GoToFolderInNewTab,
    /// The settings, at the sheet that brings Cursio into every agent that is here: it says first, agent by agent, what it would write and where, and nothing is written before the press.
    /// It has no key of its own.
    BringInAgents,
    /// The settings, at the sheet that takes Cursio out of every agent that has something of it: it says first what comes out of each. It has no key of its own.
    TakeCursioOut,
    /// The port forwards that are open on the Computer that the window is on, in a list to close one: the two ports, how each stands, and whether the settings write it (it then comes back at the next
    /// start) or it was made on demand. It is listed while the Computer has a forward open, and has no key of its own.
    ClosePortForward,
    /// Every port forward of the Computer that the window is on is closed at once. It is listed while the Computer has a forward open, and has no key of its own.
    CloseAllPortForwards,
    /// The forwards of the Computer that were made on demand (for an address of the Browser) and are not written, in a list to write one in the settings as a forward of the Computer, so that it comes
    /// back at the next start. It is listed while there is one, and has no key of its own.
    KeepPortForward,
    /// The Thread with the keyboard is asked to stop what it is doing, by name: the very press of the Stop button at its field (`ChatView::stop_by_name`), for a person whose field has words in it
    /// or who does not see the button. It is listed over a Thread, and while nothing runs there the row is quiet and says so (`Show::Off`); the Edit menu has the same line. It has no key of its own:
    /// Escape is the field's.
    StopAgent,
    /// The list of the automations, as the popover over the panes that the line `Automations` of the window's menu opens: what is coming up and the runs of lately. That menu is not drawn in a
    /// window whose list of tabs has an edge while nothing waits (`one_row::window_door_is_drawn`), so this row is the door to the list that is always there. It is listed over a window that has
    /// a tab, as the list of notices is: the window with none draws no popover. It has no key of its own.
    ShowAutomations,
    /// The first menu of the model's chip, over the field of the Thread with the keyboard: the model, how much it thinks and the mode, as Command-/ opens it from the field
    /// (`ChatView::ask_model_menu_by_key`). It is listed where that chip opens the first menu and nowhere else (`Workspace::thread_with_a_model_menu`), and has no key of its own.
    ChangeModel,
    /// `Resume at 18:40` of the limit line, by name: the Thread with the keyboard goes on by itself when its limit resets, as the press on that button makes it (`ChatView::press_resume`). It is listed
    /// only while the line offers the button (`Workspace::resume_offer`, which asks the window what the line asks it), and has no key of its own.
    ResumeAtReset,
    /// `Compact context` of the ring's tray, by name: the agent of the Thread with the keyboard is told `/compact`, or `/compress` where that is its word, as the tray's button tells it
    /// (`ChatView::compact_by_name`). It is listed where the agent has that command, and quiet with its reason while it cannot be answered now. It has no key of its own.
    CompactContext,
    /// `Fix CI` of a card of the Board, by name: what failed in the checks of the card's pull request is read away from the window and put on the line of the card's agent, as the button reads and puts it
    /// (`Workspace::board_do`). It is listed while the Board is open and the card that its keys are on offers the button, and in a search that was opened over such a card, as the Board goes when a
    /// search opens (`Workspace::board_doors_for_search`); it has no key of its own.
    BoardFixCi,
    /// `Merge` of a card of the Board, by name: the tab of the card comes to the front and the one sheet that asks before a pull request is merged opens, as the button opens it. Listed as `BoardFixCi` is.
    BoardMerge,
    /// `Bring back` of the helpers under a Manager's card, by name: the newest helper of that card's family that is over and has a way back is started again in its own session, by the call that the row's
    /// button makes (`Workspace::board_bring_back`). Listed as `BoardFixCi` is, while such a helper is there to be asked for.
    BoardBringBack,
    /// `Restart agent`, by name: the agent of the Thread with the keyboard is begun again in the same conversation, so that it sees the tool servers, skills, plugins and sign-in as they are now (`ChatView::restart_agent`,
    /// the same press as `/restart` and the door of the pill of a Thread that lost its server). It is listed over a Thread, and an agent that cannot go back to its conversation says so in the Thread. It has no key of its own.
    RestartAgent,
    /// Help with a connection that does not work, by name: the sheet that says what is wrong in plain words and what to do on this computer, and where another agent works offers to prepare a
    /// message for it in a Thread of its own (`connection_help`). Over a Thread it is about that Thread: a wait that is only slow is said to be work, a wait that is old enough is a trouble. It has no key of its own.
    ConnectionHelp,
    /// The sheet that makes an assistant (`workspace/assistant_sheet.rs`): the one that the tile `New assistant…` of the new tab's page and the line of the right press on the plus open, so that
    /// a person who works by the keys makes one without the pointer. It is listed in the window of this Mac, whose assistants they are, and has no key of its own.
    NewAssistant,
    /// A list of the assistants that are in use, to open the Thread of the one that is picked (`Workspace::talk_to_assistant`), as a press on its line in the sidebar does. It is listed while an
    /// assistant is in use, and has no key of its own.
    TalkToAssistant,
    /// What is selected in a Terminal, kept as ONE quote that goes along with the next message of an agent's Thread, as its own chip with a way back to the command that printed it
    /// (`Workspace::quote_terminal`). Ask agent is not changed: it puts the words on the line. It has no key of its own.
    QuoteTerminal,
    /// The next press, said in words and run by nobody: the key as it arrived, the commands that have it in the order they would run, what the window waits for after it, and who is given it
    /// where no command has it (`Workspace::explain_a_shortcut`, `keymap::explain`). It is listed over a window that has a pane, and has no key of its own.
    ExplainShortcut,
    /// The rail's card of what the Threads did while the person was away: the questions that wait first, then what failed and what finished, a row for each Thread, with the way to its
    /// own card or to the Thread (`while_away`). It is listed where a pane rang while nobody looked or an agent waits, and has no key of its own.
    ShowWhileAway,
    /// The layouts of the project in front, as a page (`workspace/layouts.rs`): each is the tabs of the project kept under a name (which pane stands in which tab, how big each is, where the keyboard was, how big the window was),
    /// and a pick puts it back by moving the panes that are open, never by starting or closing one. A name typed that no layout has keeps the tabs as they stand under it. It has no key of its own.
    Layouts,
    /// A list of the layouts of the project in front, to take the one that is picked away (`workspace/layouts.rs`). It is listed where the project has some, and has no key of its own.
    DeleteLayout,
    /// A list of the panes of the other tabs, to show the one that is picked beside the pane that has the keyboard for a while, each in the tab that it is in still (`workspace/compare.rs`); while two are compared, its first row
    /// puts them back. It has no key of its own.
    CompareWith,
}

/// The title of the command that opens the first screen again (`Command::OpenWelcome`). The first screen names it in one clause by this very word, where it says that it comes back from the palette
/// (`welcome_ui`), so that the two cannot drift apart.
pub(crate) const SET_UP_AGENTS: &str = tr_const!("Set up agents");

impl Command {
    pub const ALL: &'static [Command] = &[
        Command::NewTab,
        Command::SplitRight,
        Command::SplitDown,
        Command::ClosePane,
        Command::CloseTab,
        Command::RenameTab,
        Command::GroupTabs,
        Command::FoldProject,
        Command::UnfoldProjects,
        Command::PinTab,
        Command::UnpinTab,
        Command::MuteTab,
        Command::KeepWithProject,
        Command::LetGoOfProject,
        Command::MoveTabToProject,
        Command::MoveTabToPreviousProject,
        Command::MoveTabToNextProject,
        Command::MovePaneToTab,
        Command::CloseOtherTabs,
        Command::CloseTabsToTheRight,
        Command::ReopenClosedTab,
        Command::ReopenClosedTabs,
        Command::CloseProjectTabs,
        Command::VerticalTabs,
        Command::HorizontalTabs,
        Command::MarkAgent,
        Command::NextTab,
        Command::PreviousTab,
        Command::GoToTab,
        Command::GoToPane,
        Command::GoToRecentTab,
        Command::ShowAllTabs,
        Command::AskAgent,
        Command::NextPane,
        Command::PreviousPane,
        Command::NextAttention,
        Command::NextAgent,
        Command::PreviousAgent,
        Command::AnswerAgents,
        Command::QuickEntry,
        Command::PointAtScreen,
        Command::EqualizePanes,
        Command::Find,
        Command::FindNext,
        Command::FindPrevious,
        Command::History,
        Command::Files,
        Command::Sessions,
        Command::ArchivedSessions,
        Command::Changes,
        Command::FindFile,
        Command::Projects,
        Command::ClearScreen,
        Command::ToggleAppearance,
        Command::ChangeTheme,
        Command::ImportThemeFile,
        Command::ChangeLightTheme,
        Command::ChangeDarkTheme,
        Command::ToggleGlass,
        Command::ChangeInterfaceStyle,
        Command::Bigger,
        Command::Smaller,
        Command::ActualSize,
        Command::OpenSettings,
        Command::OpenWelcome,
        Command::AddComputer,
        Command::ToolsForAgents,
        Command::BringInAgents,
        Command::TakeCursioOut,
        Command::Quit,
        Command::QuitAndEnd,
        Command::GoToSession,
        Command::NewTask,
        Command::ArchiveTask,
        Command::Commit,
        Command::Push,
        Command::CreatePullRequest,
        Command::StageAll,
        Command::NextWaiting,
        Command::RailOverFullScreen,
        Command::ZoomInterfaceIn,
        Command::ZoomInterfaceOut,
        Command::ZoomInterfaceReset,
        Command::ToggleDensity,
        Command::PreviousPrompt,
        Command::NextPrompt,
        Command::ThreadPreviousPrompt,
        Command::ThreadNextPrompt,
        Command::SelectLastOutput,
        Command::CopyLastOutput,
        Command::SelectBlockOutput,
        Command::FoldLongOutput,
        Command::TreeLens,
        Command::ListingLens,
        Command::JsonLens,
        Command::StacktraceLens,
        Command::ReportProblem,
        Command::ForwardPort,
        Command::ClosePortForward,
        Command::CloseAllPortForwards,
        Command::KeepPortForward,
        Command::UpdateThere,
        Command::SendFile,
        Command::FetchFile,
        Command::InsertPrompt,
        Command::InsertRecentPath,
        Command::GoToRecentDirectory,
        Command::SaveSelectionAsPrompt,
        Command::ShowAutomations,
        Command::RunSchedule,
        Command::ShowScheduleRuns,
        Command::ZoomPane,
        Command::UnzoomPane,
        Command::BreakPaneOut,
        Command::UndoLastTurn,
        Command::HandOff,
        Command::NewChat,
        Command::NewChatWith,
        Command::NewThreadOnComputer,
        Command::NewManager,
        Command::ContinueAllStopped,
        Command::ContinueAllCut,
        Command::AddChatAgent,
        Command::TogglePromptBar,
        Command::DesignGallery,
        Command::CopySessionId,
        Command::TeachAgents,
        Command::MakeManager,
        Command::UnmakeManager,
        Command::BriefManager,
        Command::OpenPlugins,
        Command::OpenCustomize,
        Command::CustomizeSkills,
        Command::CustomizeServers,
        Command::CustomizeRules,
        Command::CustomizeHooks,
        Command::ResumeLastSessionAgents,
        Command::OpenInCursor,
        Command::OpenInZed,
        Command::OpenInVsCode,
        Command::OpenInEditor,
        Command::AskCommit,
        Command::AskCommitPush,
        Command::AskPullRequest,
        Command::AskReview,
        Command::AskFixComments,
        Command::AskConflicts,
        Command::HandOffIssue,
        Command::HandOffIssueHere,
        Command::OpenFolder,
        Command::OpenRepository,
        Command::OpenScrollbackInEditor,
        Command::OpenGuide,
        Command::ParkPane,
        Command::ParkedPanes,
        Command::MoveTabLeft,
        Command::MoveTabRight,
        Command::ToggleSecureKeyboardEntry,
        Command::ReleaseNotes,
        Command::LockProjectTabs,
        Command::UnlockProjectTabs,
        Command::NewTerminal,
        Command::NewBrowserTab,
        Command::PopOutPane,
        Command::ReturnPaneToSplit,
        Command::RestartShell,
        Command::InstallCommandLine,
        Command::AskOnTheSide,
        Command::NextUnviewed,
        Command::PreviousFile,
        Command::MarkAllViewed,
        Command::ClearViewed,
        Command::ContinueFromSummary,
        Command::CleanUpBranches,
        Command::SessionNote,
        Command::ShowMoreLines,
        Command::FoldAllProjects,
        Command::MoveTabUp,
        Command::MoveTabDown,
        Command::CopyPaneNumber,
        Command::SleepThread,
        Command::SleepIdleTabs,
        Command::OpenFileAtRevision,
        Command::GoBack,
        Command::GoForward,
        Command::NextArea,
        Command::PreviousArea,
        Command::ClearBuildOutput,
        Command::RunTask,
        Command::TestTask,
        Command::BuildTask,
        Command::StopTaskRun,
        Command::ChangeKeybinding,
        Command::CopyVersionInfo,
        Command::TogglePaneStyle,
        Command::ChangeOptionKeyBehavior,
        Command::ChangeCursorBlinkInterval,
        Command::ToggleExtendedPalette,
        Command::ToggleActivityIdle,
        Command::ToggleEachProcess,
        Command::GroupActivityBySession,
        Command::GroupActivityByNeed,
        Command::HideTabListUntilNeeded,
        Command::AlwaysShowTabList,
        Command::CustomizeView,
        Command::Notices,
        Command::HideTabList,
        Command::ShowTabList,
        Command::SplitBestFit,
        Command::CopySettingsPath,
        Command::CheckForUpdates,
        Command::ToggleListModel,
        Command::ToggleFileIcons,
        Command::ToggleActivity,
        Command::MinimizeFloatingPane,
        Command::MinimizeAllFloatingPanes,
        Command::NewFloatingPane,
        Command::TabsSide,
        Command::TabsStripAt,
        Command::About,
        Command::Minimize,
        Command::ZoomWindow,
        Command::NextComputer,
        Command::PreviousComputer,
        Command::OpenConfigFile,
        Command::ToggleFullScreen,
        Command::ToolbarOnHover,
        Command::ToolbarAlways,
        Command::ToolbarHidden,
        Command::RevealToolbar,
        Command::JoinSession,
        Command::OpenSubscriptions,
        Command::RevealTabs,
        Command::ToggleOnlyOnline,
        Command::ToggleTabStatus,
        Command::ChangeCursorStyle,
        Command::ChangeCursorTrailStyle,
        Command::ChangeAnimationStyle,
        Command::ChangeScrollbar,
        Command::ChangeLanguage,
        Command::QuickLook,
        Command::OpenScreenLink,
        Command::OpenSshConfig,
        Command::OpenDiagnostics,
        Command::ImportThread,
        Command::ExportThread,
        Command::SearchInFiles,
        Command::NextSearchResult,
        Command::PreviousSearchResult,
        Command::OpenGallery,
        Command::SplitLeft,
        Command::SplitUp,
        Command::RevealPaneHead,
        Command::ZenMode,
        Command::CopyMode,
        Command::ExportThreadMarkdown,
        Command::ArchiveSession,
        Command::UnarchiveSession,
        Command::CloseWindow,
        Command::GoToDirectory,
        Command::GoToFolderInNewTab,
        Command::FilesFill,
        Command::CopyThreadLink,
        Command::GlanceAtBar,
        Command::GlanceAtHeads,
        Command::InstallUpdateWhenIdle,
        Command::CloseOtherPanes,
        Command::OpenBranchPicker,
        Command::GoToLine,
        Command::ToggleGitBlame,
        Command::CopyRemoteLink,
        Command::GoToRecentPane,
        Command::GoToRecentPaneInTab,
        Command::FocusBackInWindow,
        Command::FocusBackInTab,
        Command::RenamePane,
        Command::ResetTerminal,
        Command::ChangeLineHeight,
        Command::ChangeFontWeight,
        Command::ChangeSoundVolume,
        Command::ChangeNoticePosition,
        Command::ChangeFontStyle,
        Command::ShowKeyboardShortcuts,
        Command::RecentTabs,
        Command::RecentTabsOldest,
        Command::MoveToWindow,
        Command::HardReload,
        Command::Redo,
        Command::CopyDiagnostics,
        Command::FocusFilter,
        Command::RefreshSessions,
        Command::SetUpdateChannel,
        Command::SetUpdateAutomation,
        Command::CopyDebugInfo,
        Command::MarkAsUnread,
        Command::MovePutAwayWindows,
        Command::NavButtons,
        Command::ToggleReplayBar,
        Command::CopyModeEnter,
        Command::CopyModeExit,
        Command::CopyModeMove,
        Command::CopyModeSearch,
        Command::CopyModeFind,
        Command::CopyModeRepeatFind,
        Command::CopyModeSelect,
        Command::CopyModeSwapEnds,
        Command::CopyModeCount,
        Command::CopyModeCopy,
        Command::ChooseScene,
        Command::ShowQuickTerminal,
        Command::ChangeQuickTerminalDisplay,
        Command::PinQuickTerminalTo,
        Command::KeepQuickTerminalOnTop,
        Command::ChangeActivePaneHighlightStrength,
        Command::ChangeActivePaneHighlightOpacity,
        Command::ChangeSelectionBackground,
        Command::ChangeSelectionForeground,
        Command::ChangeTerminalFont,
        Command::ChangeFontSize,
        Command::ChangeCharacterSpacing,
        Command::ChangeHorizontalPadding,
        Command::ChangeVerticalPadding,
        Command::ChangePaddingFill,
        Command::ImportFromTerminal,
        Command::OpenPermissions,
        Command::NextProject,
        Command::PreviousProject,
        Command::GoToRecentProject,
        Command::BackInProject,
        Command::GoToRecentTabInProject,
        Command::FocusBackInProject,
        Command::RenameProject,
        Command::MoveFloatingPaneToNextCorner,
        Command::NewStandingAgent,
        Command::FocusPaneLeft,
        Command::FocusPaneRight,
        Command::FocusPaneUp,
        Command::FocusPaneDown,
        Command::ResizePaneLeft,
        Command::ResizePaneRight,
        Command::ResizePaneUp,
        Command::ResizePaneDown,
        Command::MovePaneLeft,
        Command::MovePaneRight,
        Command::MovePaneUp,
        Command::MovePaneDown,
        Command::StopAgent,
        Command::ChangeModel,
        Command::ResumeAtReset,
        Command::CompactContext,
        Command::BoardFixCi,
        Command::BoardMerge,
        Command::BoardBringBack,
        Command::RestartAgent,
        Command::ConnectionHelp,
        Command::NewAssistant,
        Command::TalkToAssistant,
        Command::QuoteTerminal,
        Command::ExplainShortcut,
        Command::ShowWhileAway,
        Command::Layouts,
        Command::DeleteLayout,
        Command::CompareWith,
    ];

    /// The command's name as the code writes it, in English: the KEY of the command, never what a window says. What a pick is kept by
    /// (`Choice::key`: `cmd:New tab`, so that a language that is changed does not lose what was picked lately), what the table of a language
    /// is asked for (`label`) and the second text that a search holds up to the query (`goto::rank_keyed`, so that English words find a
    /// command that a Russian window shows in Russian). A window that shows the name asks `label`.
    pub fn title(self) -> &'static str {
        match self {
            Command::NewTab => tr_const!("New tab"),
            Command::SplitRight => tr_const!("Split right"),
            Command::SplitDown => tr_const!("Split down"),
            Command::ClosePane => tr_const!("Close pane"),
            Command::CloseTab => crate::row_verbs::CLOSE_TAB,
            Command::RenameTab => tr_const!("Rename tab"),
            Command::GroupTabs => tr_const!("Group tabs by project"),
            Command::FoldProject => tr_const!("Fold this project's tabs into one"),
            Command::UnfoldProjects => tr_const!("Unfold the projects' tabs"),
            Command::PinTab => tr_const!("Pin tab"),
            Command::UnpinTab => tr_const!("Unpin tab"),
            Command::MuteTab => tr_const!("Mute tab"),
            Command::KeepWithProject => tr_const!("Keep tab with project"),
            Command::LetGoOfProject => tr_const!("Let tab go of project"),
            Command::MoveTabToProject => tr_const!("Move tab to project\u{2026}"),
            Command::MoveTabToPreviousProject => tr_const!("Move tab to previous project"),
            Command::MoveTabToNextProject => tr_const!("Move tab to next project"),
            Command::MovePaneToTab => tr_const!("Move pane to tab\u{2026}"),
            Command::CloseOtherTabs => tr_const!("Close other tabs"),
            Command::CloseTabsToTheRight => tr_const!("Close tabs to the right"),
            Command::ReopenClosedTab => tr_const!("Reopen closed tab"),
            Command::ReopenClosedTabs => tr_const!("Reopen closed tab\u{2026}"),
            Command::CloseProjectTabs => tr_const!("Close all tabs of this project"),
            Command::MarkAgent => tr_const!("Mark this agent"),
            Command::NextTab => tr_const!("Next tab"),
            Command::PreviousTab => tr_const!("Previous tab"),
            Command::GoToTab => tr_const!("Go to a tab"),
            Command::GoToPane => tr_const!("Go to a pane"),
            Command::GoToRecentTab => tr_const!("Go to recent tab"),
            Command::AskAgent => tr_const!("Ask agent"),
            Command::NextPane => tr_const!("Next pane"),
            Command::PreviousPane => tr_const!("Previous pane"),
            Command::NextAttention => tr_const!("Next waiting pane in this window"),
            Command::NextAgent => tr_const!("Next agent"),
            Command::PreviousAgent => tr_const!("Previous agent"),
            Command::AnswerAgents => tr_const!("Answer the waiting agent"),
            Command::PointAtScreen => tr_const!("Point at the screen"),
            Command::EqualizePanes => tr_const!("Equalize panes"),
            Command::ToggleAppearance => tr_const!("Switch light or dark"),
            Command::ChangeTheme => tr_const!("Change theme\u{2026}"),
            Command::ImportThemeFile => tr_const!("Import theme file\u{2026}"),
            Command::ChangeLightTheme => tr_const!("Change light theme\u{2026}"),
            Command::ChangeDarkTheme => tr_const!("Change dark theme\u{2026}"),
            Command::ToggleGlass => tr_const!("Interface style: Glass"),
            Command::Bigger => tr_const!("Text size: bigger"),
            Command::Smaller => tr_const!("Text size: smaller"),
            Command::ActualSize => tr_const!("Text size: actual"),
            Command::ClearScreen => tr_const!("Clear screen"),
            Command::Find => tr_const!("Find"),
            Command::FindNext => tr_const!("Find next"),
            Command::FindPrevious => tr_const!("Find previous"),
            Command::History => tr_const!("Command history"),
            Command::Files => tr_const!("Show or hide files"),
            Command::Sessions => tr_const!("Show the sessions of the project"),
            Command::ArchivedSessions => tr_const!("Archived sessions"),
            Command::Changes => tr_const!("Show what changed"),
            Command::FindFile => tr_const!("Find a file"),
            Command::Projects => tr_const!("Go to a project"),
            Command::OpenSettings => tr_const!("Open settings"),
            Command::OpenWelcome => SET_UP_AGENTS,
            Command::AddComputer => tr_const!("Add a computer"),
            Command::ToolsForAgents => tr_const!("Open tools for agents"),
            Command::BringInAgents => tr_const!("Set up agents in Settings"),
            Command::TakeCursioOut => tr_const!("Take Cursio out of agents"),
            Command::Quit => crate::os_words::title_of("quit", tr_const!("Quit Cursio")),
            Command::QuitAndEnd => crate::os_words::title_of("quit-and-end-sessions", tr_const!("Quit and end all panes")),
            Command::ShowAllTabs => tr_const!("Show the Board"),
            Command::VerticalTabs => tr_const!("Switch to vertical tabs"),
            Command::HorizontalTabs => tr_const!("Switch to horizontal tabs"),
            Command::GoToSession => tr_const!("Go to a session"),
            Command::NewTask => tr_const!("New task\u{2026}"),
            Command::ArchiveTask => tr_const!("Archive task"),
            Command::Commit => tr_const!("Commit\u{2026}"),
            Command::Push => tr_const!("Push"),
            Command::CreatePullRequest => tr_const!("Create pull request\u{2026}"),
            Command::StageAll => tr_const!("Stage all"),
            Command::NextWaiting => tr_const!("Go to the waiting agent on any computer"),
            Command::RailOverFullScreen => tr_const!("Show the rail over full-screen apps"),
            Command::ZoomInterfaceIn => tr_const!("Interface size: bigger"),
            Command::ZoomInterfaceOut => tr_const!("Interface size: smaller"),
            Command::ZoomInterfaceReset => tr_const!("Interface size: actual"),
            Command::ToggleDensity => tr_const!("Use compact rows"),
            Command::PreviousPrompt => tr_const!("Go to the previous prompt"),
            Command::NextPrompt => tr_const!("Go to the next prompt"),
            Command::ThreadPreviousPrompt => tr_const!("Go to your previous message"),
            Command::ThreadNextPrompt => tr_const!("Go to your next message"),
            Command::SelectLastOutput => tr_const!("Select last output"),
            Command::CopyLastOutput => tr_const!("Copy last output"),
            Command::SelectBlockOutput => tr_const!("Select hovered output"),
            Command::FoldLongOutput => tr_const!("Fold or unfold long output"),
            Command::TreeLens => tr_const!("Show output as tree"),
            Command::ListingLens => tr_const!("Show output as table"),
            Command::JsonLens => tr_const!("Format JSON output"),
            Command::StacktraceLens => tr_const!("Show stack trace"),
            Command::ReportProblem => tr_const!("Report a problem\u{2026}"),
            Command::ForwardPort => tr_const!("Forward a port\u{2026}"),
            Command::ClosePortForward => tr_const!("Close a port forward\u{2026}"),
            Command::CloseAllPortForwards => tr_const!("Close all port forwards"),
            Command::KeepPortForward => tr_const!("Keep a port forward\u{2026}"),
            Command::UpdateThere => tr_const!("Update Cursio on this computer"),
            Command::SendFile => tr_const!("Send file to this computer\u{2026}"),
            Command::FetchFile => tr_const!("Fetch file from this computer\u{2026}"),
            Command::InsertPrompt => tr_const!("Insert prompt\u{2026}"),
            Command::InsertRecentPath => tr_const!("Insert recent path\u{2026}"),
            Command::GoToRecentDirectory => tr_const!("Go to recent folder\u{2026}"),
            Command::SaveSelectionAsPrompt => tr_const!("Save selection as prompt\u{2026}"),
            Command::RunSchedule => tr_const!("Run an automation\u{2026}"),
            Command::ShowScheduleRuns => tr_const!("Show automation runs"),
            Command::NewStandingAgent => tr_const!("New standing agent"),
            Command::ZoomPane => tr_const!("Zoom pane"),
            Command::UnzoomPane => tr_const!("Unzoom pane"),
            Command::BreakPaneOut => tr_const!("Break pane out to a tab"),
            Command::UndoLastTurn => tr_const!("Undo the last turn"),
            Command::HandOff => tr_const!("Hand off this session\u{2026}"),
            Command::NewChat => tr_const!("New Thread"),
            Command::NewChatWith => tr_const!("New Thread with\u{2026}"),
            Command::NewThreadOnComputer => tr_const!("New Thread on computer\u{2026}"),
            Command::NewManager => tr_const!("New Manager"),
            Command::ContinueAllStopped => tr_const!("Continue all stopped Threads"),
            Command::ContinueAllCut => tr_const!("Continue all Threads that a restart cut"),
            Command::AddChatAgent => tr_const!("Add an agent\u{2026}"),
            Command::TeachAgents => tr_const!("Teach my agents about Cursio"),
            Command::TogglePromptBar => tr_const!("Enable prompt bar"),
            Command::DesignGallery => tr_const!("Design gallery"),
            Command::CopySessionId => tr_const!("Copy session ID"),
            Command::QuickEntry => tr_const!("Quick entry"),
            Command::MakeManager => tr_const!("Make this agent a manager"),
            Command::UnmakeManager => tr_const!("Unmark this manager"),
            Command::BriefManager => tr_const!("Brief this manager"),
            Command::OpenPlugins => tr_const!("Open plugins"),
            Command::OpenDiagnostics => tr_const!("Open diagnostics"),
            Command::OpenCustomize => tr_const!("Customize agents\u{2026}"),
            Command::CustomizeSkills => tr_const!("Customize: skills"),
            Command::CustomizeServers => tr_const!("Customize: MCP"),
            Command::CustomizeRules => tr_const!("Customize: rules"),
            Command::CustomizeHooks => tr_const!("Customize: hooks"), // words-allow: the name of the kind, as the agents' own documents say it (the pill is `Hooks`)
            Command::ResumeLastSessionAgents => tr_const!("Resume agents of the last session"),
            Command::OpenInCursor => tr_const!("Open in Cursor"),
            Command::OpenInZed => tr_const!("Open in Zed"),
            Command::OpenInVsCode => tr_const!("Open in VS Code"),
            Command::OpenInEditor => tr_const!("Open in editor"),
            Command::AskCommit => tr_const!("Ask the agent to commit"),
            Command::AskCommitPush => tr_const!("Ask the agent to commit and push"),
            Command::AskPullRequest => tr_const!("Ask the agent to open the pull request"),
            Command::AskReview => tr_const!("Ask the agent to review"),
            Command::AskFixComments => tr_const!("Ask the agent to fix the comments"),
            Command::AskConflicts => tr_const!("Ask the agent to resolve conflicts"),
            Command::HandOffIssue => tr_const!("Hand an issue or pull request to an agent\u{2026}"),
            Command::HandOffIssueHere => tr_const!("Hand an issue or pull request to the agent in this pane\u{2026}"),
            Command::OpenFolder => tr_const!("Open folder\u{2026}"),
            Command::OpenRepository => tr_const!("Open repository\u{2026}"), // words-allow: The owner's own words for the command (b873, R24): what is pasted is a repository's address, and it is a Project once it is here
            Command::OpenScrollbackInEditor => tr_const!("Open scrollback in editor"),
            Command::OpenGuide => tr_const!("Open the guide"),
            Command::ParkPane => tr_const!("Park pane"),
            Command::ParkedPanes => tr_const!("Parked panes"),
            Command::MoveTabLeft => tr_const!("Move tab left"),
            Command::MoveTabRight => tr_const!("Move tab right"),
            Command::ToggleSecureKeyboardEntry => tr_const!("Enable secure keyboard entry"),
            Command::ReleaseNotes => tr_const!("Release notes"),
            Command::LockProjectTabs => tr_const!("Lock project tabs"),
            Command::UnlockProjectTabs => tr_const!("Unlock project tabs"),
            Command::NewTerminal => tr_const!("New Terminal"),
            Command::NewBrowserTab => tr_const!("New Browser tab"),
            Command::PopOutPane => tr_const!("Float pane"),
            Command::ReturnPaneToSplit => tr_const!("Dock pane"),
            Command::RestartShell => tr_const!("Restart shell"),
            Command::InstallCommandLine => tr_const!("Install the cursio command"),
            Command::AskOnTheSide => tr_const!("Ask on the side"),
            Command::NextUnviewed => tr_const!("Next unviewed file"),
            Command::PreviousFile => tr_const!("Previous file"),
            Command::MarkAllViewed => tr_const!("Mark all viewed"),
            Command::ClearViewed => tr_const!("Clear viewed"),
            Command::ContinueFromSummary => tr_const!("Continue from a summary"),
            Command::CleanUpBranches => tr_const!("Clean up branches"),
            Command::SessionNote => tr_const!("Session note"),
            Command::ShowMoreLines => tr_const!("Show more lines"),
            Command::FoldAllProjects => tr_const!("Fold other projects"),
            Command::MoveTabUp => tr_const!("Move tab up"),
            Command::MoveTabDown => tr_const!("Move tab down"),
            Command::CopyPaneNumber => tr_const!("Copy pane number"),
            Command::SleepThread => tr_const!("Sleep"),
            Command::SleepIdleTabs => tr_const!("Sleep idle tabs"),
            Command::OpenFileAtRevision => tr_const!("Open file at revision\u{2026}"),
            Command::GoBack => tr_const!("Back"),
            Command::GoForward => tr_const!("Forward"),
            Command::NextArea => tr_const!("Move focus to the next area"),
            Command::PreviousArea => tr_const!("Move focus to the previous area"),
            Command::ClearBuildOutput => tr_const!("Clear build output of this Worktree"),
            Command::RunTask => tr_const!("Run task"),
            Command::TestTask => tr_const!("Test task"),
            Command::BuildTask => tr_const!("Build task"),
            Command::StopTaskRun => tr_const!("Stop task run"),
            Command::ChangeKeybinding => tr_const!("Change keybinding\u{2026}"),
            Command::CopyVersionInfo => tr_const!("Copy version info"),
            Command::TogglePaneStyle => tr_const!("Use compact pane heads"),
            Command::ChangeOptionKeyBehavior => tr_const!("Change option key behavior"),
            Command::ChangeCursorBlinkInterval => tr_const!("Change cursor blink interval\u{2026}"),
            Command::ToggleExtendedPalette => tr_const!("Enable extended palette"),
            Command::ToggleActivityIdle => tr_const!("Show programs in list"),
            Command::ToggleEachProcess => tr_const!("Show busy pane lines"),
            Command::GroupActivityBySession => tr_const!("Group activity by session"),
            Command::GroupActivityByNeed => tr_const!("Group activity by what needs you first"),
            Command::ChangeInterfaceStyle => tr_const!("Change interface style\u{2026}"),
            Command::HideTabListUntilNeeded => tr_const!("Auto-hide the tab list"),
            Command::AlwaysShowTabList => tr_const!("Always show the tab list"),
            Command::CustomizeView => tr_const!("Customize view"),
            Command::Notices => tr_const!("Notices"),
            Command::HideTabList => tr_const!("Hide the tab list"),
            Command::ShowTabList => tr_const!("Show the tab list"),
            Command::RevealTabs => tr_const!("Reveal the tabs"),
            Command::ToggleOnlyOnline => tr_const!("Show only online computers"),
            Command::ToggleTabStatus => tr_const!("Show activity in tabs"),
            Command::QuickLook => tr_const!("Quick Look the links on the screen"),
            Command::OpenScreenLink => tr_const!("Open a link on the screen\u{2026}"),
            Command::OpenSshConfig => tr_const!("Open SSH config file"),
            Command::ArchiveSession => tr_const!("Archive session"),
            Command::UnarchiveSession => tr_const!("Unarchive session"),
            Command::InstallUpdateWhenIdle => tr_const!("Update when idle"),
            Command::SplitBestFit => tr_const!("Split best fit"),
            Command::CopySettingsPath => tr_const!("Copy settings file path"),
            Command::CheckForUpdates => tr_const!("Check for updates"),
            Command::ToggleListModel => tr_const!("Show model under Threads"),
            Command::ToggleFileIcons => tr_const!("Use color file icons"),
            Command::ToggleActivity => tr_const!("Show agents only"),
            Command::MinimizeFloatingPane => tr_const!("Minimize floating pane"),
            Command::MinimizeAllFloatingPanes => tr_const!("Minimize all floating panes"),
            Command::NewFloatingPane => tr_const!("New floating pane"),
            Command::MoveFloatingPaneToNextCorner => tr_const!("Move floating pane to the next corner"),
            Command::TabsSide => tr_const!("Put the tab list on the right"),
            Command::TabsStripAt => tr_const!("Put the tabs at the bottom"),
            Command::About => tr_const!("About Cursio"),
            Command::Minimize => tr_const!("Minimize"),
            Command::ZoomWindow => tr_const!("Zoom window"),
            Command::NextComputer => tr_const!("Next computer"),
            Command::PreviousComputer => tr_const!("Previous computer"),
            Command::OpenConfigFile => tr_const!("Open settings file"),
            Command::ToggleFullScreen => tr_const!("Enter full screen"),
            Command::ToolbarOnHover => tr_const!("Show the toolbar on hover"),
            Command::ToolbarAlways => tr_const!("Always show the toolbar"),
            Command::ToolbarHidden => tr_const!("Hide the toolbar"),
            Command::RevealToolbar => tr_const!("Reveal toolbar"),
            Command::JoinSession => tr_const!("Join a session\u{2026}"),
            Command::OpenSubscriptions => tr_const!("Open usage and limits"),
            Command::ChangeCursorStyle => tr_const!("Change cursor style"),
            Command::ChangeCursorTrailStyle => tr_const!("Change cursor trail style\u{2026}"),
            Command::ChangeAnimationStyle => tr_const!("Change animation style\u{2026}"),
            Command::ChangeScrollbar => tr_const!("Change scrollbar\u{2026}"),
            Command::ChangeLanguage => tr_const!("Change display language\u{2026}"),
            Command::ImportThread => tr_const!("Import Thread\u{2026}"),
            Command::ExportThread => tr_const!("Export Thread\u{2026}"),
            Command::SearchInFiles => tr_const!("Search in files"),
            Command::NextSearchResult => tr_const!("Next search result"),
            Command::PreviousSearchResult => tr_const!("Previous search result"),
            Command::OpenGallery => tr_const!("Show Thread pictures"),
            Command::SplitLeft => tr_const!("Split left"),
            Command::SplitUp => tr_const!("Split up"),
            Command::RevealPaneHead => tr_const!("Reveal pane head"),
            Command::ZenMode => tr_const!("Enter Zen mode"),
            Command::CopyMode => tr_const!("Copy mode"),
            Command::ExportThreadMarkdown => tr_const!("Export Thread as Markdown\u{2026}"),
            Command::CloseWindow => tr_const!("Close window"),
            Command::GoToDirectory => tr_const!("Go to folder\u{2026}"),
            Command::GoToFolderInNewTab => tr_const!("Go to folder in new tab\u{2026}"),
            Command::FilesFill => tr_const!("Fill the window with the files panel"),
            Command::CopyThreadLink => tr_const!("Copy link to this Thread"),
            Command::GlanceAtBar => tr_const!("Show the bar for a few seconds"),
            Command::GlanceAtHeads => tr_const!("Show the pane heads for a few seconds"),
            Command::CloseOtherPanes => tr_const!("Close other panes"),
            Command::OpenBranchPicker => tr_const!("Open the branch picker"),
            Command::GoToLine => tr_const!("Go to line"),
            Command::ToggleGitBlame => tr_const!("Show git blame"),
            Command::CopyRemoteLink => tr_const!("Copy remote URL"),
            Command::GoToRecentPane => tr_const!("Go to recent pane"),
            Command::GoToRecentPaneInTab => tr_const!("Go to recent pane in tab"),
            Command::FocusBackInWindow => tr_const!("Focus back in window"),
            Command::FocusBackInTab => tr_const!("Focus back in tab"),
            Command::RenamePane => tr_const!("Rename pane\u{2026}"),
            Command::ResetTerminal => tr_const!("Reset terminal"),
            Command::ChangeLineHeight => tr_const!("Change line height\u{2026}"),
            Command::ChangeFontWeight => tr_const!("Change Terminal stroke weight\u{2026}"),
            Command::ChangeSoundVolume => tr_const!("Change sound volume\u{2026}"),
            Command::ChangeNoticePosition => tr_const!("Change notification position\u{2026}"),
            Command::ChangeFontStyle => tr_const!("Change Terminal font style\u{2026}"),
            Command::ShowKeyboardShortcuts => tr_const!("Show keyboard shortcuts"),
            Command::RecentTabs => tr_const!("Recently used tabs, newest first"),
            Command::RecentTabsOldest => tr_const!("Recently used tabs, oldest first"),
            Command::MoveToWindow => tr_const!("Move to window"),
            Command::HardReload => tr_const!("Hard reload"),
            Command::Redo => tr_const!("Redo"),
            Command::CopyDiagnostics => tr_const!("Copy recent events"),
            Command::FocusFilter => tr_const!("Focus filter"),
            Command::RefreshSessions => tr_const!("Refresh sessions"),
            Command::SetUpdateChannel => tr_const!("Set update channel\u{2026}"),
            Command::SetUpdateAutomation => tr_const!("Set update automation\u{2026}"),
            Command::CopyDebugInfo => tr_const!("Copy diagnostics report"),
            Command::MarkAsUnread => tr_const!("Mark as unread"),
            Command::MovePutAwayWindows => tr_const!("Move put-away windows\u{2026}"),
            Command::NavButtons => tr_const!("Show back and forward buttons"),
            Command::ToggleReplayBar => tr_const!("Show replay bar"),
            Command::CopyModeEnter => tr_const!("Copy mode: enter"),
            Command::CopyModeExit => tr_const!("Copy mode: exit"),
            Command::CopyModeMove => tr_const!("Copy mode: move cursor"),
            Command::CopyModeSearch => tr_const!("Copy mode: search"),
            Command::CopyModeFind => tr_const!("Copy mode: find character"),
            Command::CopyModeRepeatFind => tr_const!("Copy mode: repeat find"),
            Command::CopyModeSelect => tr_const!("Copy mode: select"),
            Command::CopyModeSwapEnds => tr_const!("Copy mode: swap selection ends"),
            Command::CopyModeCount => tr_const!("Copy mode: type count"),
            Command::CopyModeCopy => tr_const!("Copy mode: copy"),
            Command::ChooseScene => tr_const!("Scene\u{2026}"),
            Command::ShowQuickTerminal => tr_const!("Show quick terminal"),
            Command::ChangeQuickTerminalDisplay => tr_const!("Change quick terminal display"),
            Command::PinQuickTerminalTo => tr_const!("Pin quick terminal to\u{2026}"),
            Command::KeepQuickTerminalOnTop => tr_const!("Keep quick terminal on top"),
            Command::ChangeActivePaneHighlightStrength => tr_const!("Change active pane highlight thickness\u{2026}"),
            Command::ChangeActivePaneHighlightOpacity => tr_const!("Change active pane highlight opacity\u{2026}"),
            Command::ChangeSelectionBackground => tr_const!("Change selection background color\u{2026}"),
            Command::ChangeSelectionForeground => tr_const!("Change selection foreground color\u{2026}"),
            Command::ChangeTerminalFont => tr_const!("Change Terminal font family\u{2026}"),
            Command::ChangeFontSize => tr_const!("Change Terminal font size\u{2026}"),
            Command::ChangeCharacterSpacing => tr_const!("Change character spacing\u{2026}"),
            Command::ChangeHorizontalPadding => tr_const!("Change horizontal padding\u{2026}"),
            Command::ChangeVerticalPadding => tr_const!("Change vertical padding\u{2026}"),
            Command::ChangePaddingFill => tr_const!("Change padding color\u{2026}"),
            Command::ImportFromTerminal => tr_const!("Import from another terminal\u{2026}"),
            Command::OpenPermissions => tr_const!("Open macOS permissions"),
            Command::NextProject => tr_const!("Next project"),
            Command::PreviousProject => tr_const!("Previous project"),
            Command::GoToRecentProject => tr_const!("Go to recent project"),
            Command::BackInProject => tr_const!("Back in project"),
            Command::GoToRecentTabInProject => tr_const!("Go to recent tab in project"),
            Command::FocusBackInProject => tr_const!("Focus back in project"),
            Command::RenameProject => tr_const!("Rename project\u{2026}"),
            Command::FocusPaneLeft => tr_const!("Focus pane left"),
            Command::FocusPaneRight => tr_const!("Focus pane right"),
            Command::FocusPaneUp => tr_const!("Focus pane up"),
            Command::FocusPaneDown => tr_const!("Focus pane down"),
            Command::ResizePaneLeft => tr_const!("Resize pane left"),
            Command::ResizePaneRight => tr_const!("Resize pane right"),
            Command::ResizePaneUp => tr_const!("Resize pane up"),
            Command::ResizePaneDown => tr_const!("Resize pane down"),
            Command::MovePaneLeft => tr_const!("Move pane left"),
            Command::MovePaneRight => tr_const!("Move pane right"),
            Command::MovePaneUp => tr_const!("Move pane up"),
            Command::MovePaneDown => tr_const!("Move pane down"),
            Command::StopAgent => tr_const!("Stop the agent"),
            Command::ShowAutomations => tr_const!("Show automations"),
            Command::ChangeModel => tr_const!("Change model, effort or mode"),
            Command::ResumeAtReset => tr_const!("Resume when the limit resets"),
            Command::CompactContext => tr_const!("Compact context"),
            // The names of the buttons of a card of the Board, word for word (`Act::label`): the Russian rows are theirs.
            Command::BoardFixCi => tr_const!("Fix CI"),
            Command::BoardMerge => tr_const!("Merge"),
            Command::BoardBringBack => tr_const!("Bring back"),
            Command::RestartAgent => tr_const!("Restart agent"),
            Command::ConnectionHelp => tr_const!("Connection help"),
            Command::NewAssistant => tr_const!("New bot"),
            Command::TalkToAssistant => tr_const!("Talk to bot\u{2026}"),
            Command::QuoteTerminal => tr_const!("Quote selection in Thread"),
            Command::ExplainShortcut => tr_const!("Explain a shortcut"),
            Command::ShowWhileAway => tr_const!("Show what happened while away"),
            Command::Layouts => tr_const!("Layouts\u{2026}"),
            Command::DeleteLayout => tr_const!("Delete layout\u{2026}"),
            Command::CompareWith => tr_const!("Compare with\u{2026}"),
        }
    }

    /// What the window calls the command: its `title` in the language of the window (the English one where the language has no words for it).
    pub fn label(self) -> &'static str {
        tr!(self.title())
    }

    /// What a command that turns a setting on or off is called while the setting is ON, in the language of the window. `title` is what it
    /// says while the setting is off, and a title says the state the command goes TO (`Interface style: Glass`, then `Interface style: Classic
    /// window`), so that a person reading the list needs no check mark to know what a press does (build104, t2). None for a command that has
    /// no two states. It is what a row shows, not a key: the key of the row stays the `title`.
    pub fn title_while_on(self) -> Option<&'static str> {
        Some(match self {
            Command::ToggleGlass => tr!("Interface style: Classic"),
            Command::ToggleDensity => tr!("Use comfortable rows"),
            Command::TogglePaneStyle => tr!("Use comfortable pane heads"),
            Command::ToggleExtendedPalette => tr!("Disable extended palette"),
            Command::ToggleActivityIdle => tr!("Hide programs in list"),
            Command::ToggleEachProcess => tr!("Hide busy pane lines"),
            Command::ToggleListModel => tr!("Hide model under Threads"),
            Command::ToggleFileIcons => tr!("Use calm file icons"),
            Command::ToggleOnlyOnline => tr!("Show every computer"),
            Command::ToggleTabStatus => tr!("Hide activity in tabs"),
            Command::ToggleActivity => tr!("Show every tab"),
            Command::TabsSide => tr!("Put the tab list on the left"),
            Command::TabsStripAt => tr!("Put the tabs at the top"),
            Command::TogglePromptBar => tr!("Disable prompt bar"),
            Command::ToggleReplayBar => tr!("Hide replay bar"),
            Command::ToggleSecureKeyboardEntry => tr!("Disable secure keyboard entry"),
            Command::ToggleFullScreen => tr!("Exit full screen"),
            Command::ZenMode => tr!("Leave Zen mode"),
            Command::FilesFill => tr!("Put the files panel back beside the panes"),
            // The row that puts the floats away is the way back while none is drawn and its last press put some away (b2272).
            Command::MinimizeAllFloatingPanes => tr!("Show all floating panes"),
            Command::ToggleGitBlame => tr!("Hide git blame"),
            // The row that mutes the tab in front lets it speak again while the tab is muted (b4152): the one command, the state it goes to in its title.
            Command::MuteTab => tr!("Unmute tab"),
            // The capsule of Back and Forward is drawn: the one command offers to take it away (`nav_buttons`, b4145).
            Command::NavButtons => tr!("Hide back and forward buttons"),
            // The panel stays up while the keyboard is elsewhere: the one command says the way back, which lets it hide again.
            Command::KeepQuickTerminalOnTop => tr!("Hide quick terminal on focus loss"),
            // In the window of an agent that was taken out of another, the one command is the way back (`agent_window.rs`).
            Command::MoveToWindow => tr!("Move back to window"),
            _ => return None,
        })
    }

    /// A second line under the title, for what the title does not say. Only what has a price says it.
    pub fn detail(self) -> Option<&'static str> {
        match self {
            Command::RailOverFullScreen => Some(tr!("Hides the Dock icon; again to bring it back")),
            Command::ArchiveTask => Some(tr!("Removes the task's Worktree")),
            Command::ClearBuildOutput => Some(tr!("Takes target and .next out of the task's Worktree")),
            Command::RunTask => Some(tr!("Runs the dev command and opens the Browser on it")),
            Command::CleanUpBranches => Some(tr!("Merged branches and those whose upstream is gone")),
            // What the one line of the title leaves out: when it goes (`workspace/update_window.rs`, `Busy`), which is the same quiet moment that the switch for the update that goes by itself waits for.
            Command::InstallUpdateWhenIdle => Some(tr!("Installs the update once nothing runs or waits for you")),
            // The ten lines of copy mode: one sentence each, which says what the line does and which key of the mode does the same (b4267).
            Command::CopyModeEnter => Some(tr!("A cursor that the keys move over the screen and history")),
            Command::CopyModeExit => Some(tr!("Same as q")),
            Command::CopyModeMove => Some(tr!("Same as the arrows, h j k l, w b e, 0 $, gg G")),
            Command::CopyModeSearch => Some(tr!("Same as /")),
            Command::CopyModeFind => Some(tr!("Same as f")),
            Command::CopyModeRepeatFind => Some(tr!("Same as ;")),
            Command::CopyModeSelect => Some(tr!("Same as v")),
            Command::CopyModeSwapEnds => Some(tr!("Same as o")),
            Command::CopyModeCount => Some(tr!("Digits repeat the next move")),
            Command::CopyModeCopy => Some(tr!("Same as y")),
            _ => None,
        }
    }

    /// The line of copy mode that the command is (`copy_mode::PaletteLine`, b4267): the ten commands that the palette lists for it, and none for any other.
    pub fn copy_mode_line(self) -> Option<crate::copy_mode::PaletteLine> {
        use crate::copy_mode::PaletteLine;
        Some(match self {
            Command::CopyModeEnter => PaletteLine::Enter,
            Command::CopyModeExit => PaletteLine::Exit,
            Command::CopyModeMove => PaletteLine::Move,
            Command::CopyModeSearch => PaletteLine::Search,
            Command::CopyModeFind => PaletteLine::Find,
            Command::CopyModeRepeatFind => PaletteLine::RepeatFind,
            Command::CopyModeSelect => PaletteLine::Select,
            Command::CopyModeSwapEnds => PaletteLine::SwapEnds,
            Command::CopyModeCount => PaletteLine::Count,
            Command::CopyModeCopy => PaletteLine::Copy,
            _ => return None,
        })
    }

    /// Whether it sets something that the settings hold, so that `set ` lists it with the switches of the pages (`build106`, t3): the look, the
    /// glass of the window, the density of the rows, the prompt bar, the secure keyboard entry and the extended palette are written by hand and keep
    /// their words (the last was added by fix163: the table of switches leaves it to its command).
    pub fn is_setting(self) -> bool {
        matches!(
            self,
            Command::ToggleAppearance
                | Command::ChangeTheme
                | Command::ChangeLightTheme
                | Command::ChangeDarkTheme
                | Command::ToggleGlass
                | Command::ToggleDensity
                | Command::TogglePromptBar
                | Command::ToggleSecureKeyboardEntry
                | Command::ToggleExtendedPalette
        )
    }

    /// The keys that run it, as the table of keys says them now (`keymap/table.rs`: a person's own are shown as soon as they are given).
    pub fn shortcut(self) -> Option<&'static str> {
        crate::keymap::live::hint(self.bind_id()?)
    }

    /// Whether the keys of this command can be changed on the Keyboard page: its lit row of the palette has the chip `Set shortcut`, and `⌘↵` records its key where the row stands
    /// (Rex Beta's `⌘↵`, `Change Keybinding`); a pick of `Change keybinding...` goes to the page's recorder.
    pub(crate) fn has_rebindable_key(self) -> bool {
        self.bind_id().and_then(crate::keymap::table::row_of).is_some_and(|row| row.rebindable)
    }

    /// The id of the row that a key for this command goes by: the row written for it (`key_id`), or the one made for it (`keymap/commands.rs`), which a command has
    /// when the table writes none, so that every command the palette lists can be given a key.
    pub(crate) fn bind_id(self) -> Option<&'static str> {
        self.key_id().or_else(|| crate::keymap::commands::id_of(self))
    }

    /// The id of the row of the table of keys that is this command's, for the commands that have one. Every command is named here, so that a
    /// new one has to say whether it has keys.
    pub(crate) fn key_id(self) -> Option<&'static str> {
        Some(match self {
            Command::NewTab => "new-tab",
            Command::NewThreadOnComputer => "new-thread-on-computer",
            Command::SplitRight => "split-right",
            Command::SplitDown => "split-down",
            Command::SplitLeft => "split-left",
            Command::SplitUp => "split-up",
            Command::GoToRecentPane => "go-to-recent-pane",
            Command::GoToRecentPaneInTab => "go-to-recent-pane-in-tab",
            Command::FocusBackInWindow => "focus-back-in-window",
            Command::FocusBackInTab => "focus-back-in-tab",
            Command::ClosePane => "close-pane",
            Command::CloseTab => "close-tab",
            Command::PinTab | Command::UnpinTab => "pin-tab",
            Command::ReopenClosedTab => "reopen-closed-tab",
            Command::NextTab => "next-tab",
            Command::PreviousTab => "previous-tab",
            Command::NextPane => "next-pane",
            Command::PreviousPane => "previous-pane",
            Command::NextAttention => "next-attention",
            Command::NextAgent => "next-agent",
            Command::PreviousAgent => "previous-agent",
            Command::EqualizePanes => "equalize-panes",
            Command::ToggleAppearance => "toggle-appearance",
            Command::Bigger => "bigger-text",
            Command::Smaller => "smaller-text",
            Command::ActualSize => "actual-text-size",
            Command::ClearScreen => "clear-screen",
            Command::Find => "find",
            Command::FindNext => "find-next",
            Command::FindPrevious => "find-previous",
            Command::AskAgent => "ask-agent",
            Command::History => "command-history",
            Command::Files => "toggle-files",
            Command::FindFile => "find-file",
            Command::Projects => "go-to-project",
            Command::ShowAllTabs => "show-all-tabs",
            Command::ToggleActivity => "toggle-activity",
            Command::GoToTab => "go-to-tab",
            Command::GoToPane => "go-to-pane",
            Command::GoToSession => "go-to-session",
            Command::PreviousPrompt => "previous-prompt",
            Command::NextPrompt => "next-prompt",
            Command::SelectLastOutput => "select-last-output",
            Command::CopyLastOutput => "copy-last-output",
            Command::SelectBlockOutput => "select-block-output",
            Command::ParkPane => "park-pane",
            Command::ParkedPanes => "parked-panes",
            Command::MoveTabLeft => "move-tab-left",
            Command::MoveTabRight => "move-tab-right",
            Command::MoveTabUp => "move-tab-up",
            Command::MoveTabDown => "move-tab-down",
            Command::Sessions => "focus-sessions",
            Command::Changes => "focus-changes",
            Command::NewTerminal => "new-terminal",
            Command::NextUnviewed => "next-unviewed-file",
            Command::GoBack => "go-back",
            Command::GoForward => "go-forward",
            Command::NextArea => "focus-next-area",
            Command::PreviousArea => "focus-previous-area",
            Command::OpenDiagnostics => "open-diagnostics",
            Command::RenameTab => "rename-tab",
            Command::OpenSettings => "open-settings",
            Command::NewChat => "new-thread",
            Command::GroupTabs
            | Command::FoldProject
            | Command::UnfoldProjects
            | Command::KeepWithProject
            | Command::LetGoOfProject
            | Command::MoveTabToProject
            | Command::MoveTabToPreviousProject
            | Command::MoveTabToNextProject
            | Command::MovePaneToTab
            | Command::MuteTab
            | Command::CloseOtherTabs
            | Command::CloseTabsToTheRight
            | Command::ReopenClosedTabs
            | Command::CloseProjectTabs
            | Command::LockProjectTabs
            | Command::UnlockProjectTabs
            | Command::CleanUpBranches
            | Command::SessionNote
            | Command::UnarchiveSession
            | Command::ShowMoreLines
            | Command::FoldAllProjects
            | Command::OpenFileAtRevision
            | Command::ChangeKeybinding
            | Command::CopyVersionInfo
            | Command::CopyDiagnostics
            | Command::ToggleReplayBar
            | Command::CopyModeEnter
            | Command::CopyModeExit
            | Command::CopyModeMove
            | Command::CopyModeSearch
            | Command::CopyModeFind
            | Command::CopyModeRepeatFind
            | Command::CopyModeSelect
            | Command::CopyModeSwapEnds
            | Command::CopyModeCount
            | Command::CopyModeCopy
            | Command::ChooseScene
            | Command::ShowQuickTerminal
            | Command::ChangeQuickTerminalDisplay
            | Command::PinQuickTerminalTo
            | Command::KeepQuickTerminalOnTop
            | Command::ChangeActivePaneHighlightStrength
            | Command::ChangeActivePaneHighlightOpacity
            | Command::ChangeSelectionBackground
            | Command::ChangeSelectionForeground
            | Command::ChangeTerminalFont
            | Command::ChangeFontSize
            | Command::ChangeCharacterSpacing
            | Command::ChangeHorizontalPadding
            | Command::ChangeVerticalPadding
            | Command::ChangePaddingFill
            | Command::ImportFromTerminal
            | Command::OpenPermissions
            | Command::NextProject
            | Command::PreviousProject
            | Command::GoToRecentProject
            | Command::BackInProject
            | Command::GoToRecentTabInProject
            | Command::FocusBackInProject
            | Command::RenameProject
            | Command::TogglePaneStyle
            | Command::ToggleExtendedPalette
            | Command::HideTabListUntilNeeded
            | Command::AlwaysShowTabList
            | Command::HideTabList
            | Command::ShowTabList
            | Command::SplitBestFit
            | Command::CopySettingsPath
            | Command::CheckForUpdates
            | Command::CustomizeView
            | Command::Notices
            | Command::MarkAgent
            | Command::ChangeTheme
            | Command::ImportThemeFile
            | Command::ChangeLightTheme
            | Command::ChangeDarkTheme
            | Command::ToggleGlass
            | Command::ChangeInterfaceStyle
            | Command::OpenWelcome
            | Command::AddComputer
            | Command::ToolsForAgents
            | Command::BringInAgents
            | Command::TakeCursioOut
            | Command::AnswerAgents
            | Command::VerticalTabs
            | Command::HorizontalTabs
            | Command::NewTask
            | Command::ArchiveTask
            | Command::ClearBuildOutput
            | Command::RunTask
            | Command::TestTask
            | Command::BuildTask
            | Command::StopTaskRun
            | Command::Commit
            | Command::Push
            | Command::CreatePullRequest
            | Command::StageAll
            | Command::NextWaiting
            | Command::RailOverFullScreen
            | Command::ReportProblem
            | Command::ForwardPort
            | Command::ClosePortForward
            | Command::CloseAllPortForwards
            | Command::KeepPortForward
            | Command::UpdateThere
            | Command::SendFile
            | Command::FetchFile
            | Command::InsertPrompt
            | Command::SaveSelectionAsPrompt
            | Command::NewBrowserTab
            | Command::RunSchedule
            | Command::ShowScheduleRuns
            | Command::NewStandingAgent
            | Command::BreakPaneOut
            | Command::UndoLastTurn
            | Command::HandOff
            | Command::NewChatWith
            | Command::AddChatAgent
            | Command::TeachAgents
            | Command::TogglePromptBar
            | Command::DesignGallery
            | Command::CopySessionId
            | Command::QuickEntry
            | Command::MakeManager
            | Command::UnmakeManager
            | Command::BriefManager
            | Command::NewManager
            | Command::ContinueAllStopped
            | Command::ContinueAllCut
            | Command::OpenPlugins
            | Command::OpenCustomize
            | Command::CustomizeSkills
            | Command::CustomizeServers
            | Command::CustomizeRules
            | Command::CustomizeHooks
            | Command::ResumeLastSessionAgents
            | Command::OpenInCursor
            | Command::OpenInZed
            | Command::OpenInVsCode
            | Command::OpenInEditor
            | Command::AskCommit
            | Command::AskCommitPush
            | Command::AskPullRequest
            | Command::AskReview
            | Command::AskFixComments
            | Command::AskConflicts
            | Command::HandOffIssue
            | Command::HandOffIssueHere
            | Command::OpenFolder
            | Command::OpenRepository
            | Command::OpenScrollbackInEditor
            | Command::OpenGuide
            | Command::ToggleSecureKeyboardEntry
            | Command::ReleaseNotes
            | Command::InstallCommandLine
            | Command::FoldLongOutput
            | Command::TreeLens
            | Command::ListingLens
            | Command::JsonLens
            | Command::StacktraceLens
            | Command::PointAtScreen
            | Command::MarkAllViewed
            | Command::PreviousFile
            | Command::ClearViewed
            | Command::ContinueFromSummary
            | Command::CopyPaneNumber
            | Command::SleepThread
            | Command::SleepIdleTabs
            | Command::ChangeOptionKeyBehavior
            | Command::ChangeCursorBlinkInterval
            | Command::ToggleActivityIdle
            | Command::ToggleEachProcess
            | Command::GroupActivityBySession
            | Command::GroupActivityByNeed
            | Command::ToggleListModel
            | Command::ToggleFileIcons
            | Command::MinimizeFloatingPane
            | Command::MinimizeAllFloatingPanes
            | Command::NewFloatingPane
            | Command::MoveFloatingPaneToNextCorner
            | Command::TabsSide
            | Command::TabsStripAt
            | Command::About
            | Command::Minimize
            | Command::ZoomWindow
            | Command::NextComputer
            | Command::PreviousComputer
            | Command::OpenConfigFile
            | Command::ArchivedSessions
            | Command::ToolbarOnHover
            | Command::ToolbarAlways
            | Command::ToolbarHidden
            | Command::RevealToolbar
            | Command::JoinSession
            | Command::OpenSubscriptions
            | Command::RevealTabs
            | Command::ToggleOnlyOnline
            | Command::ToggleTabStatus
            | Command::ChangeCursorStyle
            | Command::ChangeCursorTrailStyle
            | Command::ChangeAnimationStyle
            | Command::ChangeScrollbar
            | Command::ChangeLanguage
            | Command::OpenSshConfig
            | Command::ImportThread
            | Command::ExportThread
            | Command::RevealPaneHead
            | Command::ExportThreadMarkdown
            | Command::GoToDirectory
            | Command::GoToFolderInNewTab
            | Command::CloseOtherPanes
            | Command::ToggleGitBlame
            | Command::CopyRemoteLink
            | Command::RenamePane
            | Command::ResetTerminal
            | Command::ChangeLineHeight
            | Command::ChangeFontWeight
            | Command::ChangeSoundVolume
            | Command::ChangeNoticePosition
            | Command::ChangeFontStyle
            | Command::FocusFilter
            | Command::RefreshSessions
            | Command::SetUpdateChannel
            | Command::SetUpdateAutomation
            | Command::CopyDebugInfo
            | Command::MoveToWindow
            | Command::MovePutAwayWindows
            | Command::NavButtons
            | Command::RestartShell
            | Command::StopAgent
            | Command::ShowAutomations
            | Command::ChangeModel
            | Command::ResumeAtReset
            | Command::CompactContext
            | Command::BoardFixCi
            | Command::BoardMerge
            | Command::BoardBringBack
            | Command::RestartAgent
            | Command::ConnectionHelp => return None,
            | Command::NewAssistant
            | Command::TalkToAssistant
            | Command::QuoteTerminal
            | Command::ExplainShortcut
            | Command::ShowWhileAway
            | Command::Layouts
            | Command::DeleteLayout
            | Command::CompareWith => return None,
            Command::ToggleFullScreen => "toggle-full-screen",
            Command::ZenMode => "zen-mode",
            Command::CopyMode => "copy-mode",
            Command::CloseWindow => "close-window",
            Command::FilesFill => "toggle-files-fill",
            Command::CopyThreadLink => "copy-thread-link",
            Command::GlanceAtBar => "glance-at-bar",
            Command::GlanceAtHeads => "glance-at-heads",
            Command::ShowKeyboardShortcuts => "show-keyboard-shortcuts",
            Command::HardReload => "hard-reload",
            Command::Redo => "redo-archive",
            Command::MarkAsUnread => "mark-as-unread",
            Command::ZoomPane | Command::UnzoomPane => "zoom-pane",
            Command::PopOutPane | Command::ReturnPaneToSplit => "pop-out-pane",
            Command::Quit => "quit",
            Command::QuitAndEnd => "quit-and-end-sessions",
            Command::ZoomInterfaceIn => "bigger-interface",
            Command::ZoomInterfaceOut => "smaller-interface",
            Command::ZoomInterfaceReset => "reset-interface",
            Command::AskOnTheSide => "ask-on-the-side",
            Command::InsertRecentPath => "insert-recent-path",
            Command::GoToRecentDirectory => "go-to-recent-directory",
            Command::ThreadPreviousPrompt => "thread-prev-prompt",
            Command::ThreadNextPrompt => "thread-next-prompt",
            Command::QuickLook => "quick-look",
            Command::OpenScreenLink => "open-screen-link",
            Command::SearchInFiles => "search-in-files",
            Command::NextSearchResult => "next-search-result",
            Command::PreviousSearchResult => "previous-search-result",
            Command::OpenGallery => "open-gallery",
            Command::ArchiveSession => "archive-session",
            Command::InstallUpdateWhenIdle => "install-update-when-idle",
            Command::OpenBranchPicker => "open-branch-picker",
            Command::GoToLine => "go-to-line",
            Command::RecentTabs => "recent-tabs",
            Command::RecentTabsOldest => "recent-tabs-oldest",
            Command::GoToRecentTab => "go-to-recent-tab",
            Command::FocusPaneLeft => "focus-pane-left",
            Command::FocusPaneRight => "focus-pane-right",
            Command::FocusPaneUp => "focus-pane-up",
            Command::FocusPaneDown => "focus-pane-down",
            Command::ResizePaneLeft => "resize-pane-left",
            Command::ResizePaneRight => "resize-pane-right",
            Command::ResizePaneUp => "resize-pane-up",
            Command::ResizePaneDown => "resize-pane-down",
            Command::MovePaneLeft => "move-pane-left",
            Command::MovePaneRight => "move-pane-right",
            Command::MovePaneUp => "move-pane-up",
            Command::MovePaneDown => "move-pane-down",
            Command::ToggleDensity => return None,
        })
    }

    /// Whether the command is only a row for a line of the Mac's menu bar that the window has no other door to: a window with no menu bar needs the row,
    /// and a Mac has the line (`app::set_menus`; `build177`, t4).
    pub fn stands_in_for_the_menu(self) -> bool {
        matches!(
            self,
            Command::About | Command::Minimize | Command::ZoomWindow | Command::NextComputer | Command::PreviousComputer | Command::OpenConfigFile
        )
    }

    /// Whether what the command does is only a Mac's: the quick-entry bar that opens over every app, the frame that is drawn round the screen (the
    /// picture is taken by the Mac's own tool), the rail over full-screen apps (it takes away the Dock icon), the lock that the Mac's keyboard layer
    /// keeps, the Quick Look panel (the system's own, `quicklook.rs`) and the page of what macOS may ask for (a Windows build has no such page). On Windows each would do nothing, so the palette does not list it there (`listed_when`). It is the one flag of the table for this: the rows of
    /// Settings that only a Mac has are held to it (`settings_ui::mac_only`, `build208_win_words_and_dead_rows`, w3). The two rows of the glass were of
    /// it until Windows could wear the glass too (`build213`); they have a flag of their own (`needs_the_glass`).
    pub fn only_on_a_mac(self) -> bool {
        matches!(
            self,
            Command::QuickEntry
                | Command::PointAtScreen
                | Command::RailOverFullScreen
                | Command::ToggleSecureKeyboardEntry
                | Command::QuickLook
                | Command::ShowQuickTerminal
                | Command::ChangeQuickTerminalDisplay
                | Command::PinQuickTerminalTo
                | Command::KeepQuickTerminalOnTop
                | Command::OpenPermissions
        )
    }

    /// Whether what the command does is seen only where the window can let the desktop through (`theme::glass_supported`): the switch of the translucent
    /// window and the page of the two interface styles. A Mac can, and so can a Windows that blurs what is behind a window; where a window cannot, a pick of
    /// the style is kept and nothing is seen (the window says `asked for, which this build cannot show`), so the palette does not offer the row there
    /// (`listed_with`).
    pub fn needs_the_glass(self) -> bool {
        matches!(self, Command::ToggleGlass | Command::ChangeInterfaceStyle)
    }

    /// Whether the command works on the machine that runs Cursio and on no other: a dialog of the system (the folder, the folder of a repository, the file of a Thread), the command line of this
    /// Mac, the folders it picks by their path, and the sessions of its server. A window that shows another Computer lists it quiet and says why it does nothing there (`reasons::Reason::ThisMacOnly`).
    pub fn this_macs_own(self) -> bool {
        matches!(
            self,
            Command::OpenFolder | Command::OpenRepository | Command::InstallCommandLine | Command::GoToFolderInNewTab | Command::JoinSession | Command::ImportThread
        )
    }

    /// Whether the palette lists it, where the window is a Windows one (`windows`) or is not, and where the glass can be worn (`glass`) or cannot. The rows
    /// that stand in for the menu are listed on Windows and not elsewhere; the rows that only a Mac can do are listed elsewhere and not on Windows; the two
    /// rows of the glass are listed on Windows only where the glass can be worn. A Mac's palette is the list it was, whatever `glass` says.
    pub fn listed_with(self, windows: bool, glass: bool) -> bool {
        if windows { !self.only_on_a_mac() && (glass || !self.needs_the_glass()) } else { !self.stands_in_for_the_menu() }
    }

    /// `listed_with`, with the glass asked of the system (`theme::glass_supported`) for the two rows that need it, and for no other.
    pub fn listed_when(self, windows: bool) -> bool {
        self.listed_with(windows, !self.needs_the_glass() || crate::theme::glass_supported())
    }

    /// Running it shows a list to choose from, and not the thing itself: its row ends in a chevron.
    pub fn opens_a_list(self) -> bool {
        matches!(
            self,
            Command::ChangeTheme
                | Command::ChangeLightTheme
                | Command::ChangeDarkTheme
                | Command::ChangeInterfaceStyle
                | Command::GoToTab
                | Command::GoToPane
                | Command::RecentTabs
                | Command::RecentTabsOldest
                | Command::GoToSession
                | Command::History
                | Command::FindFile
                | Command::Projects
                | Command::ReopenClosedTabs
                | Command::MoveTabToProject
                | Command::MovePaneToTab
                | Command::InsertPrompt
                | Command::InsertRecentPath
                | Command::GoToRecentDirectory
                | Command::OpenScreenLink
                | Command::RunSchedule
                | Command::ClosePortForward
                | Command::KeepPortForward
                | Command::NewChatWith
                | Command::TalkToAssistant
                | Command::Layouts
                | Command::DeleteLayout
                | Command::CompareWith
                | Command::OpenFileAtRevision
                | Command::ChangeKeybinding
                | Command::JoinSession
                | Command::GoToDirectory
                | Command::GoToFolderInNewTab
                | Command::ChangeFontWeight
                | Command::ChangeSoundVolume
                | Command::ChangeNoticePosition
                | Command::ChangeFontStyle
                | Command::SetUpdateChannel
                | Command::SetUpdateAutomation
                | Command::ShowKeyboardShortcuts
                | Command::NewThreadOnComputer
                | Command::MovePutAwayWindows
                | Command::PinQuickTerminalTo
                | Command::ChangeCursorStyle
                | Command::ChangeCursorTrailStyle
                | Command::ChangeAnimationStyle
                | Command::ChangeScrollbar
                | Command::ChangeLanguage
                | Command::ChangeOptionKeyBehavior
                | Command::ChangeQuickTerminalDisplay
                | Command::ChangeActivePaneHighlightStrength
                | Command::ChangeActivePaneHighlightOpacity
                | Command::ChangeTerminalFont
                | Command::ChangePaddingFill
        )
    }

    /// The command opens the list of the values of one setting, to pick one of: how that page is worded. None for every other command; which values there are, and what a pick writes, is the
    /// window's (`workspace/setting_lists.rs`).
    pub fn values_page(self) -> Option<ValuesPage> {
        match self {
            Command::ChangeFontWeight => Some(ValuesPage {
                placeholder: tr_const!("Select stroke weight\u{2026}"),
                chip: tr_const!("Weight"),
                setting: tr_const!("Stroke weight"),
            }),
            Command::ChangeSoundVolume => Some(ValuesPage { placeholder: tr_const!("Select sound volume\u{2026}"), chip: tr_const!("Volume"), setting: tr_const!("Sound volume") }),
            Command::ChangeNoticePosition => {
                Some(ValuesPage { placeholder: tr_const!("Select notification position\u{2026}"), chip: tr_const!("Position"), setting: tr_const!("Notification position") })
            }
            Command::ChangeFontStyle => Some(ValuesPage { placeholder: tr_const!("Select Terminal font style\u{2026}"), chip: tr_const!("Style"), setting: tr_const!("Bold and italic") }),
            Command::SetUpdateChannel => Some(ValuesPage { placeholder: tr_const!("Select update channel\u{2026}"), chip: tr_const!("Channel"), setting: tr_const!("Update channel") }),
            Command::SetUpdateAutomation => Some(ValuesPage { placeholder: tr_const!("Select update automation\u{2026}"), chip: tr_const!("Updates"), setting: tr_const!("Update automation") }),
            Command::MovePutAwayWindows => {
                Some(ValuesPage { placeholder: tr_const!("Select corner for put-away windows\u{2026}"), chip: tr_const!("Position"), setting: tr_const!("Put-away windows") })
            }
            Command::PinQuickTerminalTo => {
                Some(ValuesPage { placeholder: tr_const!("Select quick terminal edge\u{2026}"), chip: tr_const!("Edge"), setting: tr_const!("Quick terminal edge") })
            }
            Command::ChangeCursorStyle => Some(ValuesPage { placeholder: tr_const!("Select cursor style\u{2026}"), chip: tr_const!("Cursor"), setting: tr_const!("Cursor style") }),
            // The row of Settings is `Option as Meta` on a Mac and `Alt as Meta` on a PC, and a pick says it by the page's own name for it; the chip names the key without saying which system's.
            Command::ChangeOptionKeyBehavior => Some(ValuesPage {
                placeholder: tr_const!("Select option key behavior\u{2026}"),
                chip: tr_const!("Key"),
                setting: crate::os_words::system_words(tr_const!("Option as Meta")),
            }),
            Command::ChangeQuickTerminalDisplay => {
                Some(ValuesPage { placeholder: tr_const!("Select quick terminal display\u{2026}"), chip: tr_const!("Display"), setting: tr_const!("Quick terminal display") })
            }
            Command::ChangeCursorTrailStyle => Some(ValuesPage { placeholder: tr_const!("Select cursor trail style\u{2026}"), chip: tr_const!("Trail"), setting: tr_const!("Trail style") }),
            Command::ChangeAnimationStyle => Some(ValuesPage { placeholder: tr_const!("Select animation style\u{2026}"), chip: tr_const!("Animation"), setting: tr_const!("Animation style") }),
            Command::ChangeScrollbar => Some(ValuesPage { placeholder: tr_const!("Select scrollbar\u{2026}"), chip: tr_const!("Scrollbar"), setting: tr_const!("Scrollbar") }),
            Command::ChangeLanguage => Some(ValuesPage { placeholder: tr_const!("Select display language\u{2026}"), chip: tr_const!("Language"), setting: tr_const!("Display language") }),
            Command::ChangeActivePaneHighlightStrength => Some(ValuesPage {
                placeholder: tr_const!("Select active pane highlight thickness\u{2026}"),
                chip: tr_const!("Thickness"),
                setting: tr_const!("Active pane highlight thickness"),
            }),
            Command::ChangeActivePaneHighlightOpacity => Some(ValuesPage {
                placeholder: tr_const!("Select active pane highlight opacity\u{2026}"),
                chip: tr_const!("Opacity"),
                setting: tr_const!("Active pane highlight opacity"),
            }),
            // The row of Settings, the command and the list all say `Padding color` (Rex Beta's list is `Padding fill`; the words `fill` and `padding fill` still find it).
            Command::ChangePaddingFill => Some(ValuesPage { placeholder: tr_const!("Select padding color\u{2026}"), chip: tr_const!("Color"), setting: tr_const!("Padding color") }),
            _ => None,
        }
    }

    /// Other words someone might look for it by.
    pub fn keywords(self) -> &'static str {
        match self {
            Command::NewTab => tr_const!("open thread terminal shell window agent"),
            Command::SplitRight => tr_const!("pane vertical divide side"),
            Command::SplitDown => tr_const!("pane horizontal divide below"),
            Command::ClosePane => tr_const!("kill remove end"),
            Command::CloseTab => tr_const!("kill remove end"),
            Command::RenameTab => tr_const!("name title label call tab"),
            Command::GroupTabs => tr_const!("tabs projects together order sort arrange organise organize colour color workspace group side by side"),
            Command::FoldProject => tr_const!("collapse hide tabs project group one chip fold shrink fewer less clutter many"),
            Command::UnfoldProjects => tr_const!("expand show tabs project group fold collapse open all back"),
            Command::PinTab => tr_const!("pin tab start first left small compact favourite favorite browser stick keep fixed"),
            Command::UnpinTab => tr_const!("unpin tab release unstick start first left small compact browser"),
            Command::MuteTab => tr_const!("mute tab unmute silence quiet banner sound bell dock notification notifications speak"),
            Command::KeepWithProject => tr_const!("pin keep stay tab project group fixed lock anchor attach sticky cd away drift moves"),
            Command::LetGoOfProject => tr_const!("unpin release unlock detach free tab project group let go loose"),
            Command::MoveTabToProject => tr_const!("move tab project group session send put join change another other transfer drag heading"),
            Command::MoveTabToPreviousProject => tr_const!("move tab project group session send put join change another other above up before back"),
            Command::MoveTabToNextProject => tr_const!("move tab project group session send put join change another other below down after forward"),
            Command::MovePaneToTab => tr_const!("move pane tab send put join change another other transfer split break out new name type typed beside"),
            Command::CloseOtherTabs => tr_const!("close tabs others rest all but except kill remove end"),
            Command::CloseTabsToTheRight => tr_const!("close tabs after right below following kill remove end"),
            Command::ReopenClosedTab => tr_const!("undo closed tab restore bring back last recent resume session accident"),
            Command::ReopenClosedTabs => tr_const!("undo closed tabs list restore bring back recent history resume session"),
            Command::CloseProjectTabs => tr_const!("close tabs project group all kill remove end folder fold done finish"),
            Command::MarkAgent => tr_const!("colour color icon picture look tag label mark tell apart identity avatar emoji"),
            Command::NextTab => tr_const!("switch forward"),
            Command::PreviousTab => tr_const!("switch back"),
            Command::GoToTab => tr_const!("list tabs switch find open jump inbox needs you asks waiting projects quickly"),
            Command::GoToPane => tr_const!("navigator tree list panes tabs projects sessions switch find jump split terminal thread reconnect"),
            Command::GoToRecentTab => tr_const!("last previous toggle alternate swap"),
            Command::AskAgent => tr_const!("selected selection text paste send explain error output question ask agent claude codex line prompt highlight"),
            Command::NextPane => tr_const!("focus switch forward"),
            Command::PreviousPane => tr_const!("focus switch back"),
            Command::NextAttention => tr_const!("jump agent waiting asking done failed attention inbox needs"),
            Command::NextAgent => tr_const!("forward switch walk next session thread chat"),
            Command::PreviousAgent => tr_const!("back switch walk before session thread chat"),
            Command::AnswerAgents => tr_const!("inbox rail card agents permission question reply waiting needs answer keys"),
            Command::PointAtScreen => tr_const!("screenshot picture image region frame area show agent look this capture select draw point"),
            Command::EqualizePanes => tr_const!("balance resize same size layout"),
            // `lightordark` is the old title's three words as one: a query of several words is one run of letters to `loose`, and the row now wears
            // the look it goes to (`Switch to light`) while a person may still type the pair.
            Command::ToggleAppearance => tr_const!("lightordark switch theme dark mode light mode appearance"),
            Command::ChangeTheme => tr_const!("theme colour color scheme dark light palette solarized gruvbox nord dracula tokyo catppuccin one rose pine everforest kanagawa ayu monokai github slate dawn day lotus"),
            Command::ImportThemeFile => tr_const!("import theme file colours colors palette scheme look ghostty iterm itermcolors custom add load bring choose pick one file"),
            Command::ChangeLightTheme => tr_const!("theme colour color scheme light day pair side system appearance automatic follow"),
            Command::ChangeDarkTheme => tr_const!("theme colour color scheme dark night pair side system appearance automatic follow"),
            Command::ToggleGlass => tr_const!("toggle enable disable turn on off translucent transparent glass blur frosted see through desktop vibrancy window background"),
            Command::Bigger => tr_const!("zoom in font larger increase"),
            Command::Smaller => tr_const!("zoom out font decrease"),
            Command::ActualSize => tr_const!("zoom reset font default"),
            Command::ClearScreen => tr_const!("clean reset history"),
            Command::Find => tr_const!("search text in this pane scrollback history look for"),
            Command::FindNext => tr_const!("search older match"),
            Command::FindPrevious => tr_const!("search newer match"),
            Command::History => tr_const!("commands ran before earlier past recent shell zsh bash fish again repeat last terminal line warp"),
            Command::Files => tr_const!("tree folder folders project explorer panel right browse directory navigator mention file agent git"),
            Command::Sessions => tr_const!("agents running earlier past previous resume continue go back session history project panel left"),
            Command::ArchivedSessions => tr_const!("archive archived sessions put away hidden old earlier past restore unarchive bring back closed tabs list panel left"),
            Command::Changes => tr_const!("changes changed diff git modified files review since commit patch lines hunk send agent panel right"),
            Command::FindFile => tr_const!("search open quick go to file name mention at agent prompt path fuzzy project"),
            Command::Projects => tr_const!("project folder repo repository git switch change recent open workspace directory go to branch"),
            Command::OpenSettings => tr_const!("config preferences configuration toml agents font"),
            Command::OpenWelcome => tr_const!("set up agents welcome first run setup hooks install sign in login onboarding intro get started walkthrough"),
            Command::AddComputer => tr_const!("computer machine remote ssh server host connect mac mini linux another other new"),
            Command::ToolsForAgents => {
                tr_const!("mcp give agents use panes browser screen computer use mouse keyboard screenshot picture look read only install claude codex cursor omp pi opencode")
            }
            Command::BringInAgents => tr_const!("set up setup install add connect hooks skill status extension all every agents found signed in cursio bring in my"),
            Command::TakeCursioOut => tr_const!("remove uninstall undo leave hooks skill link tools status line all every agents cursio"),
            Command::Quit => tr_const!("exit close window detach keep running"),
            Command::QuitAndEnd => tr_const!("exit kill sessions panes stop everything shutdown quitandendallsessions"),
            Command::ShowAllTabs => {
                tr_const!("overview board kanban lanes columns cards open all tabs see every agent screens managers workers helpers tasks needs you working waiting review done find")
            }
            Command::VerticalTabs => tr_const!("sidebar side list left column tabs layout agents status vertical rex"),
            Command::HorizontalTabs => tr_const!("strip top bar row tabs layout horizontal sidebar back default"),
            Command::GoToSession => tr_const!("chat thread conversation earlier past previous yesterday resume continue go back agent claude codex find open jump history search"),
            Command::NewTask => {
                tr_const!("worktree copy task branch new git agent parallel own folder checkout feature isolated work start session separate")
            }
            Command::ArchiveTask => tr_const!("worktree copy task branch archive remove delete finish done clean up close git merged folder end"),
            Command::Commit => tr_const!("git commit message amend staged changes save checkpoint write ship"),
            Command::Push => tr_const!("git push publish upload remote origin branch upstream ship send"),
            Command::CreatePullRequest => tr_const!("git pr pull request github gh review merge draft open ship publish"),
            Command::StageAll => tr_const!("git stage add all files changes index next commit everything"),
            Command::NextWaiting => {
                tr_const!("jump next agent waiting waits asking asks question permission finished done failed error longest oldest first inbox cycle needs you every computer go for that on any")
            }
            Command::RailOverFullScreen => {
                tr_const!("rail agents pill over full screen fullscreen apps spaces every space desktop dock icon menu bar only accessory show float above")
            }
            Command::ZoomInterfaceIn => tr_const!("ui scale size bigger larger magnify increase interface chrome zoom bars rows not the text of the panes"),
            Command::ZoomInterfaceOut => tr_const!("ui scale size smaller shrink decrease interface chrome zoom bars rows not the text of the panes"),
            Command::ZoomInterfaceReset => tr_const!("ui scale size default hundred percent actual interface chrome zoom reset"),
            Command::ToggleDensity => tr_const!("toggle togglecompact density compact comfortable tight rows spacing lists dense roomy lower smaller"),
            Command::PreviousPrompt => tr_const!("jump scroll back command block shell mark earlier above up iterm"),
            Command::NextPrompt => tr_const!("jump scroll forward command block shell mark later below down iterm"),
            Command::ThreadPreviousPrompt => tr_const!("thread chat message question prompt earlier above up back scroll jump walk previous yours your own sent"),
            Command::ThreadNextPrompt => tr_const!("thread chat message question prompt later below down forward end latest scroll jump walk next yours your own sent"),
            Command::SelectLastOutput => tr_const!("command block result printed text shell mark highlight iterm"),
            Command::CopyLastOutput => tr_const!("command block result printed text shell mark clipboard iterm"),
            Command::SelectBlockOutput => tr_const!("command block result printed text shell mark highlight mouse hover click"),
            Command::FoldLongOutput => tr_const!("collapse expand hide show fold unfold long output command block result printed lines flood scroll screens more shell mark"),
            Command::TreeLens => tr_const!("tree lens branch open close collapse expand dependency dependencies cargo npm pnpm bun why command block result printed shell mark"),
            Command::ListingLens => tr_const!("table lens listing files name size date git status ls eza lsd long command block result printed shell mark"),
            Command::JsonLens => tr_const!("json lens format formatting pretty print indent raw object array api response curl jq command block result printed shell mark"),
            Command::StacktraceLens => tr_const!("stack trace stacktrace lens frames fold unfold panic exception error backtrace library runtime command block result printed shell mark"),
            Command::ReportProblem => tr_const!("report problem bug issue feedback support help diagnostics doctor logs zip file send broken crash"),
            Command::ForwardPort => tr_const!("port forward tunnel ssh localhost dev server web remote computer machine open browser preview"),
            Command::ClosePortForward => tr_const!("close stop end port forward tunnel ssh localhost remote computer machine disconnect"),
            Command::CloseAllPortForwards => tr_const!("close stop end all every port forwards tunnels ssh localhost remote computer machine disconnect"),
            Command::KeepPortForward => tr_const!("keep save remember write port forward tunnel automatic settings permanent ssh localhost remote computer machine"),
            Command::UpdateThere => tr_const!("update upgrade install put copy cursio remote computer machine build version different roll back"),
            Command::SendFile => tr_const!("upload send copy transfer file remote computer machine scp drop put push"),
            Command::FetchFile => tr_const!("download fetch get copy transfer file remote computer machine scp pull"),
            Command::InsertPrompt => tr_const!("library prompt snippet template saved text paste type composer thread chat terminal variable fill reuse"),
            Command::InsertRecentPath => tr_const!("recent path folder directory lately quote"),
            Command::GoToRecentDirectory => tr_const!("recent folder directory cd change go lately jump switch"),
            Command::SaveSelectionAsPrompt => tr_const!("library prompt snippet template save keep selected selection copy remember name store reuse"),
            Command::RunSchedule => tr_const!("automation automations schedule schedules scheduled runaschedule job timer cron every daily now start trigger run by hand"),
            Command::ShowScheduleRuns => tr_const!("automation automations schedule schedules scheduled showscheduleruns runs inbox history done failed needs you rail card unread results"),
            Command::NewStandingAgent => tr_const!("standing agent newstandingagent create make add recurring repeat repeating background by itself daily hourly weekly cron timer job schedule automation automations form"),
            Command::ZoomPane => tr_const!("zoom maximize maximise enlarge fullscreen full screen focus pane fill tab expand"),
            Command::UnzoomPane => tr_const!("unzoom restore minimize minimise shrink back pane split layout zoomed"),
            Command::BreakPaneOut => tr_const!("break move pane out tab own separate detach new tab split off"),
            Command::UndoLastTurn => tr_const!("undo turn checkpoint back restore revert rollback agent thread chat files changes last put"),
            Command::HandOff => tr_const!("hand off handoff fork continue carry on another agent switch transfer move session thread chat conversation brief claude codex omp pi cursor opencode"),
            Command::NewChat => tr_const!("thread chat newchat new agent conversation acp default start talk"),
            Command::NewChatWith => tr_const!("thread chat newchat newchatwith new agent conversation acp choose pick start talk catalogue ready"),
            Command::NewThreadOnComputer => tr_const!("thread chat new agent start computer machine remote ssh server host elsewhere another choose pick"),
            Command::AddChatAgent => tr_const!("thread chat addachatagent agent acp add own custom catalogue program command register new"),
            Command::TeachAgents => {
                tr_const!("teach skill skills cursio library install agents start subagents orchestration depth levels children limit cap family spawn how to")
            }
            Command::TogglePromptBar => tr_const!("toggle enable disable turn on off prompt bar input editor bottom shell agent mode mention file history warp"),
            Command::DesignGallery => tr_const!("design gallery calm tones sheet parts states look"),
            Command::CopySessionId => tr_const!("copy session id identifier clipboard resume thread chat conversation"),
            Command::QuickEntry => tr_const!("quick entry bar ask agent reply answer send message new thread chat floating over every window spotlight field type"),
            Command::MakeManager => tr_const!("manager lead orchestrator boss mark agent family children panes started feed team coordinate badge"),
            Command::UnmakeManager => tr_const!("manager lead unmark remove ordinary agent family children panes started feed badge"),
            Command::BriefManager => tr_const!("manager lead brief tell teach skill presets team teams how to start agents family type words"),
            Command::NewManager => tr_const!("new manager lead leader orchestrator orchestrate orchestration team teams workers helpers agents start thread brief family coordinate"),
            Command::ContinueAllStopped => tr_const!("continue all stopped threads thread limit limits reset rate usage quota resume go on again every each agents banner waiting"),
            Command::ContinueAllCut => tr_const!("continue all threads thread restart restarted update updated cut stopped resume go on again every each agents strip waiting"),
            Command::OpenPlugins => tr_const!("plugins plugin extensions add-ons commands chips tabs turn on off enable disable reload logs write one settings page"),
            Command::OpenDiagnostics => tr_const!("diagnostics diagnose doctor health status check logs agents versions hooks session server plugins settings page"),
            Command::OpenCustomize => tr_const!("customize agents skills mcp servers rules commands hooks subagents plugins one place configure setup sheet claude codex cursor omp opencode"),
            Command::CustomizeSkills => tr_const!("customize skills skill agents teach folder library give take claude codex cursor omp opencode"),
            Command::CustomizeServers => tr_const!("customize mcp servers server tools agents model context protocol library give take"),
            Command::CustomizeRules => tr_const!("customize rules rule agents claude.md agents.md instructions memory cursor rules folder"),
            Command::CustomizeHooks => tr_const!("customize hooks hook agents events status lifecycle pretooluse notify setup"),
            Command::ResumeLastSessionAgents => tr_const!("resume restore restart session agents carry on continue last reboot crash"),
            Command::OpenInCursor => tr_const!("editor ide project folder file code edit cursor"),
            Command::OpenInZed => tr_const!("editor ide project folder file code edit zed"),
            Command::OpenInVsCode => tr_const!("editor ide project folder file code edit vscode visual studio"),
            Command::OpenInEditor => tr_const!("editor ide project folder file code edit chosen open in my"),
            Command::AskCommit => tr_const!("git changes agent line words write message save staged commit quick ask"),
            Command::AskCommitPush => tr_const!("git changes agent line words write message upload staged commit push remote quick ask"),
            Command::AskPullRequest => tr_const!("git agent line words pr github open create make update branch title description quick ask"),
            Command::AskReview => tr_const!("git changes agent line words branch base diff read look over check quick ask"),
            Command::AskFixComments => tr_const!("git agent line words github pr review reviewer comments address answer quick ask"),
            Command::AskConflicts => tr_const!("git agent line words merge rebase conflict conflicts behind base up to date quick ask"),
            Command::HandOffIssue => tr_const!("github issue pr pull request number url link give send agent task new work on gh ticket"),
            Command::HandOffIssueHere => tr_const!("github issue pr pull request number url link give send agent line pane here gh ticket words"),
            Command::OpenFolder => tr_const!("folder directory project add choose browse pick dialog finder new tab plain notes dir"),
            Command::OpenRepository => tr_const!("repository repo clone git github gitlab url address link download fetch get checkout open new project owner"),
            Command::OpenScrollbackInEditor => tr_const!("scrollback history output log terminal pane screen text file read search editor save export open"),
            Command::OpenGuide => tr_const!("guide help docs documentation manual readme how to learn tutorial open"),
            Command::ParkPane => tr_const!("put away hide stash shelve pile card keep running background tuck minimise minimize"),
            Command::ParkedPanes => tr_const!("parked pile cards hand fan deal back bring unpark restore stash shelf"),
            Command::MoveTabLeft => tr_const!("move tab left earlier before reorder shift order strip"),
            Command::MoveTabRight => tr_const!("move tab right later after reorder shift order strip"),
            Command::ToggleSecureKeyboardEntry => tr_const!("toggle enable disable turn on off secure keyboard entry input event tap password privacy keylogger protect typing keys lock"),
            Command::ReleaseNotes => tr_const!("release notes what is new whats new changelog changes version updated github page tag"),
            Command::LockProjectTabs => tr_const!("lock project tabs protect keep safe close ask confirm pin fixed anchor padlock"),
            Command::UnlockProjectTabs => tr_const!("unlock project tabs unprotect release free close padlock"),
            Command::NewTerminal => tr_const!("terminal shell window plain zsh bash fish prompt command line no agent"),
            Command::NewBrowserTab => tr_const!("new browser tab web page website url address chrome chromium globe open site internet agent drives driving click type see like terminal"),
            Command::PopOutPane => tr_const!("pop out float floating picture in picture pip corner window over detach undock hover small"),
            Command::ReturnPaneToSplit => tr_const!("return pane split dock back float floating picture in picture pip corner put back close up"),
            Command::RestartShell => tr_const!("restart shell reset reload fresh new login zsh bash fish stuck frozen hung kill environment env terminal"),
            Command::InstallCommandLine => tr_const!("command line cli cursio command path link symlink shell terminal install uninstall repair usr local bin homebrew type"),
            Command::AskOnTheSide => tr_const!("side question aside btw beside thread fork read only context quick ask without adding another"),
            Command::NextUnviewed => tr_const!("review viewed next unread unseen file changes walk go open diff read"),
            Command::PreviousFile => tr_const!("review previous before back last file changes walk go open diff read"),
            Command::MarkAllViewed => tr_const!("review viewed mark all read seen tick done changes files diff"),
            Command::ClearViewed => tr_const!("review viewed clear reset unmark unread untick forget changes files diff"),
            Command::ContinueFromSummary => tr_const!("carry on new session start over again fresh summary earlier thread agent go on resume restart context"),
            Command::CleanUpBranches => {
                tr_const!("git branch branches delete remove prune tidy merged gone upstream stale old local worktree remote deleted pull request squash")
            }
            Command::SessionNote => tr_const!("session note comment remark label annotate memo describe thread sessions panel write add edit"),
            Command::ShowMoreLines => tr_const!("show more lines context around diff change hunk piece unfold expand open surrounding unchanged peek z"),
            Command::FoldAllProjects => tr_const!("collapse hide every all tabs projects group chip fold shrink fewer less clutter many other rest"),
            Command::MoveTabUp => tr_const!("move tab up higher earlier above reorder shift order list sidebar vertical"),
            Command::MoveTabDown => tr_const!("move tab down lower later below reorder shift order list sidebar vertical"),
            Command::CopyPaneNumber => tr_const!("copy pane number id which cursio ps whoami read send keys target address agent worker helper clipboard identifier"),
            Command::SleepThread => tr_const!("sleep asleep rest thread agent idle quiet let go free save memory ram program now this tab"),
            Command::SleepIdleTabs => tr_const!("sleep asleep rest idle quiet threads agents tabs all every others let go free save memory ram program now"),
            Command::OpenFileAtRevision => tr_const!("file revision commit version history git show view older previous earlier head base branch read only preview as it was at"),
            Command::GoBack => tr_const!("back previous place history return undo navigate tab file earlier last visited came from browser arrow"),
            Command::GoForward => tr_const!("forward next place history redo navigate tab file later again after went back browser arrow"),
            Command::NextArea => tr_const!("next area focus move keyboard region panel rail tabs list sessions panes files changes f6 cycle jump switch"),
            Command::PreviousArea => tr_const!("previous area focus move keyboard region panel rail tabs list sessions panes files changes f6 shift cycle jump back"),
            Command::ClearBuildOutput => tr_const!("clear build output worktree task target next cache clean free space disk size delete remove artifacts cargo"),
            Command::RunTask => tr_const!("run task dev server start serve preview port localhost browser worktree npm pnpm yarn cargo open"),
            Command::TestTask => tr_const!("test task tests check worktree run jest pytest cargo npm"),
            Command::BuildTask => tr_const!("build task compile bundle release worktree run cargo npm make"),
            Command::StopTaskRun => tr_const!("stop task run dev server end kill quit port ctrl c worktree"),
            Command::ChangeKeybinding => tr_const!("keybinding keybindings shortcut shortcuts keys key record rebind remap change set bind chord command keyboard"),
            Command::CopyVersionInfo => tr_const!("copy version info build about which commit macos system arm64 chip issue bug report paste clipboard cursio"),
            Command::TogglePaneStyle => tr_const!("toggle pane style compact comfortable head header title bar tight spacing dense roomy panes padding lower smaller"),
            Command::ChangeOptionKeyBehavior => tr_const!("option key alt meta escape special characters accents left right side auto layout keyboard dead keys sends types terminal"),
            Command::ChangeCursorBlinkInterval => tr_const!("cursor blink interval speed milliseconds ms slow fast custom rate delay time between blinks caret number type typed terminal"),
            Command::ToggleExtendedPalette => tr_const!("toggle extended palette 256 colours colors cube greys grays ansi xterm generate palette-generate terminal look theme"),
            Command::ToggleActivityIdle => tr_const!("toggle programs in list idle processes in activity eye only what the agents do vertical tabs list program running ended finished quiet seen shell switch"),
            Command::ToggleEachProcess => tr_const!("toggle busy pane lines each process in tabs activity eye vertical list panes busy line under the name agent program running one row for each pane switch"),
            Command::GroupActivityBySession => tr_const!("group activity by session order sort eye funnel vertical tabs list what goes on projects as they stand agents rows panes"),
            Command::GroupActivityByNeed => tr_const!("group activity by needs you first order sort priority eye funnel vertical tabs list what goes on asks waiting failed finished working urgent top attention agents rows panes"),
            Command::ChangeInterfaceStyle => tr_const!("interface style look glass classic translucent transparent solid frosted blur see through desktop vibrancy window panels sidebar controls appearance"),
            Command::HideTabListUntilNeeded => {
                tr_const!("hide show tab tabs list sidebar side column vertical auto autohide auto-hide edge drawer hover reveal slide away space room panes wide left pointer mouse until needed")
            }
            Command::AlwaysShowTabList => {
                tr_const!("always show hide tab tabs list sidebar side column vertical auto edge drawer pin pinned keep open stay visible permanent left never")
            }
            Command::CustomizeView => {
                tr_const!("customize customise view buttons bar head pane tab hide show toolbar icons clutter calm quiet colour color scheme interface style tab style pane style reset rex")
            }
            Command::Notices => tr_const!("notices notifications messages log history told said mcp servers did not start update finished command problems what happened missed bell"),
            Command::HideTabList => tr_const!("hide tab tabs list sidebar side column vertical away put away close collapse button panel left space room panes wide whole"),
            Command::ShowTabList => tr_const!("show tab tabs list sidebar side column vertical away bring back open expand reveal button panel left whole"),
            Command::RevealTabs => tr_const!("reveal tabs tab list strip sidebar side column vertical horizontal hidden hide bring back show drawer edge toolbar bar open"),
            Command::ToggleOnlyOnline => tr_const!("show only online computers computer machines machine hosts host ssh connected connection offline reachable list tabs hide leave out every all"),
            Command::ToggleTabStatus => tr_const!("show hide activity in tabs tab status dots dot marks mark loader spinner working turning agent state asks failed finished strip list sidebar appearance settings"),
            Command::QuickLook => tr_const!("quick look preview peek file files image picture pdf link links path paths screen output finder space"),
            Command::OpenScreenLink => tr_const!("open detected link links url urls address web browse click path file screen output terminal visit follow"),
            Command::ArchiveSession => tr_const!("archive session thread agent chat put away hide fold tidy done finished close finish clear list sessions panel current open pane"),
            Command::UnarchiveSession => tr_const!("unarchive session thread agent chat bring back restore show fold undo archived archive list sessions panel current open pane"),
            Command::InstallUpdateWhenIdle => tr_const!("install update when idle updates newer new version download restart relaunch upgrade later quiet agents working stop finished wait waiting accept cursio"),
            Command::SplitBestFit => tr_const!("split pane divide shape wide tall fit best auto automatic right down"),
            Command::CopySettingsPath => tr_const!("copy settings file path config file settings path toml where is the config folder location clipboard paste edit open find cursio"),
            Command::CheckForUpdates => tr_const!("check for updates update updates newer new version look now latest release github download available upgrade cursio"),
            Command::ToggleListModel => tr_const!("toggle show hide model under threads thread rows list rows vertical tabs list sessions panel second line agent name claude codex sonnet opus switch"),
            Command::ToggleFileIcons => tr_const!("toggle use colour color calm file icons files tree changes list tint type language extension glyph quiet grey gray settings appearance"),
            Command::ToggleActivity => tr_const!("toggle activity eye only what the agents do every tab all tabs vertical tabs list filter agents working busy running show hide sidebar side"),
            Command::MinimizeFloatingPane => tr_const!("minimize floating pane float picture in picture pip put away hide shrink chip strip dock taskbar tuck out of the way small"),
            Command::MinimizeAllFloatingPanes => tr_const!("minimize all floating panes floats picture in picture pip put away hide every chips strip dock taskbar tuck out of the way clear the screen show all bring back restore"),
            Command::NewFloatingPane => tr_const!("new floating pane float popup scratchpad shell terminal picture in picture pip corner over small window quick"),
            Command::MoveFloatingPaneToNextCorner => tr_const!("move floating pane float next corner picture in picture pip keyboard cycle rotate clockwise swap shift slide place position top bottom left right other around"),
            Command::TabsSide => tr_const!("put move tab tabs list sidebar side column vertical right left other side of the window mirror flip swap switch edge position place where"),
            Command::TabsStripAt => tr_const!("put move tab tabs strip bar row horizontal top bottom foot below under along window edge other position place where"),
            Command::About => tr_const!("about cursio version build licence license credits info which version what version app"),
            Command::Minimize => tr_const!("minimize minimise window taskbar away shrink"),
            Command::ZoomWindow => tr_const!("zoom window maximize maximise restore fullscreen full screen bigger size"),
            Command::NextComputer => tr_const!("next computer machine remote switch other host ssh"),
            Command::PreviousComputer => tr_const!("previous computer machine remote switch other host ssh back"),
            Command::OpenConfigFile => tr_const!("open settings file config file toml edit text editor configuration"),
            Command::OpenSshConfig => tr_const!("open ssh config configuration file hosts host computers computer remote edit text editor identity agent keys"),
            Command::ToggleFullScreen => tr_const!("full screen fullscreen toggle enter exit leave whole screen borderless immersive presentation"),
            Command::ToolbarOnHover => tr_const!("toolbar show on hover top bar buttons chrome window lights traffic pointer mouse over hide away reveal appear quiet title row strip tabs sidebar"),
            Command::ToolbarAlways => tr_const!("toolbar always show top bar buttons chrome window lights traffic keep drawn all the time title row strip tabs sidebar"),
            Command::ToolbarHidden => tr_const!("toolbar hidden hide never top bar buttons chrome window lights traffic away reveal title row strip tabs sidebar"),
            Command::RevealToolbar => tr_const!("reveal toolbar show bring top bar buttons chrome window lights traffic glance peek hidden away title row strip tabs sidebar"),
            Command::JoinSession => tr_const!("join attach second screen another terminal running session sessions shared server tmux persistent remote watch follow take over into open same"),
            Command::OpenSubscriptions => tr_const!("usage and limits subscriptions subscription plan plans limits limit usage used spend spent cost tokens quota claude codex five hour week month reset resets left remaining refresh agents account accounts login logout sign in out billing settings page"),
            Command::ChangeCursorStyle => tr_const!("cursor style shape block bar underline beam line box rounded auto program caret terminal"),
            Command::ChangeCursorTrailStyle => tr_const!("cursor trail style glide jump comet warp sweep blaze rainbow gradient frozen cells animation smear terminal caret"),
            Command::ChangeAnimationStyle => tr_const!("animation style motion move snappy natural off reduce speed swing bounce panes tabs interface"),
            Command::ChangeScrollbar => tr_const!("scrollbar scroll bar automatic always never overlay show hide terminal thumb track"),
            Command::ChangeLanguage => tr_const!("display language english russian russkiy locale translation words window interface automatic system"),
            Command::ImportThread => tr_const!("import open load restore bring in file json saved chat conversation session thread from disk"),
            Command::ExportThread => tr_const!("export save keep write download backup transcript file json chat conversation session thread to disk share send"),
            Command::SearchInFiles => tr_const!("search text in files find grep ripgrep project contents words lines code string look through every file across"),
            Command::NextSearchResult => tr_const!("next search result hit match line found go to following forward after f4 files text"),
            Command::PreviousSearchResult => tr_const!("previous search result hit match line found go back before earlier backward shift f4 files text"),
            Command::OpenGallery => tr_const!("pictures gallery images image photos screenshots screenshot thumbnails grid sheet show this thread all the pictures"),
            Command::SplitLeft => tr_const!("pane vertical divide side before beside west"),
            Command::SplitUp => tr_const!("pane horizontal divide above top north over"),
            Command::RevealPaneHead => tr_const!("pane head header title bar strip tile name buttons show hide hidden hover always bring back reveal draw"),
            Command::ZenMode => tr_const!("zen mode focus distraction free hide chrome sidebar list panels bar one view only pane whole window calm quiet clean minimal exit leave"),
            Command::CopyMode => tr_const!("copy mode vim vi keyboard select selection visual yank mark cursor search find scrollback history tmux wezterm"),
            Command::ExportThreadMarkdown => tr_const!("export save keep write download markdown md document transcript file chat conversation session thread to disk share send"),
            Command::CloseWindow => tr_const!("close window quit exit shut all tabs whole app red button"),
            Command::GoToDirectory => tr_const!("go to folder directory cd change dir chdir shell recent project path navigate"),
            Command::GoToFolderInNewTab => tr_const!("go to folder directory path type typed browse complete open new tab navigate dir jump"),
            Command::FilesFill => tr_const!("fill window whole screen expand maximize maximise full width wide panel files tree diff review zoom right enter exit leave restore"),
            Command::CopyThreadLink => tr_const!("copy link thread deeplink deep url address share agent session clipboard cursio open conversation chat"),
            Command::GlanceAtBar => tr_const!("bar top buttons tabs tab list strip toolbar chrome peek glance show reveal hidden away hide moment few seconds"),
            Command::GlanceAtHeads => tr_const!("pane heads header headers title bar buttons peek glance show reveal hidden away hide moment few seconds"),
            Command::CloseOtherPanes => tr_const!("close panes others rest all but except kill remove end keep only this one pane split tab"),
            Command::OpenBranchPicker => tr_const!("branch branches picker selector switch checkout change git list changes panel worktree"),
            Command::GoToLine => tr_const!("line number jump goto go to row file text scroll find position"),
            Command::ToggleGitBlame => tr_const!("toggle blame annotate who wrote author gutter column line commit show hide"),
            Command::CopyRemoteLink => tr_const!("remote url link permalink share web page github gitlab bitbucket file line copy address"),
            Command::GoToRecentPane => tr_const!("focus recent previous last toggle alternate swap switch back return pane any tab window"),
            Command::GoToRecentPaneInTab => tr_const!("focus recent previous last toggle alternate swap switch back return pane this tab"),
            Command::FocusBackInWindow => tr_const!("focus back history walk step undo previous earlier older pane any tab window session"),
            Command::FocusBackInTab => tr_const!("focus back history walk step undo previous earlier older pane this tab"),
            Command::RenamePane => tr_const!("rename pane name title label call head tab window"),
            Command::ResetTerminal => tr_const!("reset terminal reinitialize garbled broken stuck mouse mode escape screen state scrollback clean new"),
            Command::ChangeLineHeight => tr_const!("line height spacing leading percent percentage adjustment adjust lines rows gap taller shorter space terminal font"),
            // Rex Beta's `Enable Terminal Font Smoothing` and `Disable Terminal Font Smoothing` (`font-thicken`) are this list: smoother, thicker text is the word Thicker, and it is the one list of the weight (his A1163d).
            Command::ChangeFontWeight => tr_const!("font weight style face bold boldness thin light regular medium heavy thickness stroke typography text terminal smoothing smooth thicken thicker antialiasing font-thicken"),
            Command::ChangeSoundVolume => tr_const!("sound volume loud louder quiet quieter softer silent tone tones bell beep ding notification notifications level audio"),
            Command::ChangeNoticePosition => tr_const!("notification notifications notice position place where corner top bottom left right center middle banner line message toast panes edge"),
            Command::ChangeFontStyle => tr_const!("font style bold italic faces face oblique slanted slant heavy emphasis regular plain both neither text terminal typography"),
            Command::ShowKeyboardShortcuts => tr_const!("keyboard shortcuts shortcut keys key bindings keybindings chords hotkeys cheat sheet help reference list all show"),
            Command::RecentTabs => tr_const!("recent recently used tabs switch switcher mru newest latest last previous walk cycle jump ctrl tab hold"),
            Command::RecentTabsOldest => tr_const!("recent recently used tabs switch switcher mru oldest least earliest first back walk cycle jump ctrl shift tab hold"),
            Command::MoveToWindow => tr_const!("move window agent thread session separate own another second new detach pop out open screen monitor display"),
            Command::HardReload => tr_const!("hard reload refresh page browser cache bypass again server fresh shift"),
            Command::Redo => tr_const!("redo again repeat undo undone archive archived put away session sessions list fold back last"),
            Command::CopyDiagnostics => tr_const!("copy diagnostics diagnose what happened typing keys keyboard focus events log issue bug report paste clipboard cursio"),
            Command::FocusFilter => tr_const!("focus filter narrow tabs list sidebar foot funnel type words keyboard field"),
            Command::RefreshSessions => tr_const!("refresh sessions session reload rescan read again list earlier past previous"),
            Command::SetUpdateChannel => tr_const!("set update channel stable preview beta pre-release release version cursio"),
            Command::SetUpdateAutomation => tr_const!("set update automation automatic automatically auto download install look check manual cursio"),
            Command::CopyDebugInfo => tr_const!("copy debug info diagnostics report issue clipboard paste doctor health hooks plugins cursio"),
            Command::MarkAsUnread => tr_const!("mark as unread read unseen ring dot bell badge flag later come back tab pane terminal browser thread agent notification"),
            Command::MovePutAwayWindows => tr_const!("put away windows floating minimized minimised hidden strip capsules chips taskbar corner move top bottom left right panes"),
            Command::NavButtons => tr_const!("show hide back forward buttons capsule arrows chevrons history navigate places previous next tabs bar list sidebar appearance settings"),
            Command::ToggleReplayBar => tr_const!("replay scrub rewind back earlier past history tape timeline slider handle live now agent screen pane bar show hide"),
            Command::CopyModeEnter
            | Command::CopyModeExit
            | Command::CopyModeMove
            | Command::CopyModeSearch
            | Command::CopyModeFind
            | Command::CopyModeRepeatFind
            | Command::CopyModeSelect
            | Command::CopyModeSwapEnds
            | Command::CopyModeCount
            | Command::CopyModeCopy => tr_const!("copy mode vim vi keyboard select selection visual yank mark cursor search find scrollback history tmux wezterm"),
            Command::ShowQuickTerminal => tr_const!("quick terminal quake dropdown drop-down panel floating pop-up popup over every app hotkey shell show hide toggle terminal window"),
            Command::ChangeQuickTerminalDisplay => tr_const!("quick terminal quake dropdown display screen monitor mouse pointer active window menu bar primary change"),
            Command::PinQuickTerminalTo => tr_const!("quick terminal quake dropdown pin edge top bottom left right side attach dock position floating centre center"),
            Command::KeepQuickTerminalOnTop => tr_const!("quick terminal quake dropdown keep top stay focus blur hide lost leave click away on top pinned"),
            Command::ChangeActivePaneHighlightStrength => tr_const!("active pane highlight line border outline edge focus strength thin normal strong thick thickness width ring frame percent terminal"),
            Command::ChangeActivePaneHighlightOpacity => tr_const!("active pane highlight line border outline edge focus opacity percent transparency transparent faint fainter alpha terminal"),
            Command::ChangeSelectionBackground => tr_const!("selection background fill colour color highlight selected text terminal hex rrggbb paint reset own look"),
            Command::ChangeSelectionForeground => tr_const!("selection foreground text colour color highlight selected terminal hex rrggbb ink reset own look"),
            Command::ChangeTerminalFont => tr_const!("font family typeface face monospaced monospace mono terminal text typography menlo monaco courier jetbrains fira"),
            Command::ChangeFontSize => tr_const!("font size text size points pt number type typed zoom bigger smaller terminal typography exact"),
            Command::ChangeCharacterSpacing => tr_const!("character spacing letter spacing tracking width cell cells kerning horizontal percent points pixels terminal typography wider narrower"),
            Command::ChangeHorizontalPadding => tr_const!("horizontal padding margin room space gutter edge inset sides left right x points pt number type typed pane panes terminal"),
            Command::ChangeVerticalPadding => tr_const!("vertical padding margin room space gutter edge inset bottom under last row y points pt number type typed pane panes terminal"),
            Command::ChangePaddingFill => tr_const!("padding fill color colour background extend band edge program colors window-padding-color off automatic always cells pane panes terminal"),
            Command::ImportFromTerminal => tr_const!("import another other terminal settings fonts keys colours colors ghostty iterm iterm2 wezterm alacritty windows move migrate bring from whole config"),
            Command::ChooseScene => tr_const!("scene scenes background backdrop wallpaper picture image thread behind glyphs koi duck pond sand beetles ripple sparkle sea colony star chart field lines plain parallax plugin theme dark light choose pick preview"),
            Command::OpenPermissions => tr_const!("permissions grant system privacy allow access screen recording accessibility microphone speech notifications security settings page"),
            Command::NextProject => tr_const!("next project walk cycle go switch another other group folder session below down forward round"),
            Command::PreviousProject => tr_const!("previous project walk cycle go switch another other group folder session above up back round"),
            Command::GoToRecentProject => tr_const!("recent project go back previous last toggle return switch another other folder group session earlier before"),
            Command::BackInProject => tr_const!("back previous place history return undo navigate tab file earlier last visited came from this project folder group session only inside within"),
            Command::GoToRecentTabInProject => tr_const!("recent last previous toggle alternate swap switch tab this project folder group session only inside within"),
            Command::FocusBackInProject => tr_const!("focus back history walk step undo previous earlier older pane this project folder group session only inside within"),
            Command::RenameProject => tr_const!("rename project name call called title label folder group session logo change give"),
            Command::FocusPaneLeft => tr_const!("focus pane left west go move keyboard neighbour next beside switch cursor split window"),
            Command::FocusPaneRight => tr_const!("focus pane right east go move keyboard neighbour next beside switch cursor split window"),
            Command::FocusPaneUp => tr_const!("focus pane up north go move keyboard neighbour next beside switch cursor split window"),
            Command::FocusPaneDown => tr_const!("focus pane down south go move keyboard neighbour next beside switch cursor split window"),
            Command::ResizePaneLeft => tr_const!("resize pane left west divider split size wider narrower smaller bigger edge step grow shrink"),
            Command::ResizePaneRight => tr_const!("resize pane right east divider split size wider narrower smaller bigger edge step grow shrink"),
            Command::ResizePaneUp => tr_const!("resize pane up north divider split size wider narrower smaller bigger edge step grow shrink"),
            Command::ResizePaneDown => tr_const!("resize pane down south divider split size wider narrower smaller bigger edge step grow shrink"),
            Command::MovePaneLeft => tr_const!("move pane left west swap shift side place arrange reorder pass beside split window"),
            Command::MovePaneRight => tr_const!("move pane right east swap shift side place arrange reorder pass beside split window"),
            Command::MovePaneUp => tr_const!("move pane up north swap shift side place arrange reorder pass beside split window"),
            Command::MovePaneDown => tr_const!("move pane down south swap shift side place arrange reorder pass beside split window"),
            Command::StopAgent => tr_const!("stop cancel interrupt halt abort end kill escape esc agent thread turn running working answer reply generating"),
            Command::ShowAutomations => tr_const!("automation automations schedule schedules scheduled list cron timer job jobs coming up recent runs standing agents window menu popover"),
            Command::ChangeModel => tr_const!("model models effort thinking reasoning level mode access permissions switch pick choose composer"),
            Command::ResumeAtReset => tr_const!("resume continue go on limit limits reset resets rate quota usage stopped wait later again automatic automatically by itself thread agent"),
            Command::CompactContext => tr_const!("compact compress context window summarize summary shrink shorten tokens full long free up memory agent thread"),
            Command::BoardFixCi => tr_const!("fix ci failing failed checks check red broken build workflow actions pull request pr repair agent board card"),
            Command::BoardMerge => tr_const!("merge squash pull request pr land github ready passed board card task"),
            Command::BoardBringBack => tr_const!("bring back helper helpers worker workers closed over ended finished failed restart start again resume manager board card"),
            Command::RestartAgent => tr_const!("restart reload refresh reconnect begin start again agent thread session server servers mcp tools skills plugins sign in login lost disconnected"),
            Command::ConnectionHelp => tr_const!("connection help connect disconnected offline stuck stalled hang not working slow no answer timeout agent sign in login network proxy install missing ask diagnose"),
            Command::NewAssistant => tr_const!("bot bots assistant assistants new create make add helper specialist role personal project agent thread ask"),
            Command::TalkToAssistant => tr_const!("bot bots assistant assistants talk ask open helper specialist thread chat agent personal project"),
            Command::QuoteTerminal => tr_const!("quote selected selection text terminal output excerpt command lines add attach chip thread agent prompt ask"),
            Command::ExplainShortcut => tr_const!("explain shortcut shortcuts key keys keyboard binding bound chord press what does this do conflict precedence fallback"),
            Command::ShowWhileAway => tr_const!("while away missed absence absent back returned review catch up activity news threads agents asks questions waiting finished failed unread rail card"),
            Command::Layouts => tr_const!("layout layouts arrangement arrange save saved keep name named project tabs panes switch restore back undo previous sizes window"),
            Command::DeleteLayout => tr_const!("delete remove forget layout layouts arrangement saved name project"),
            Command::CompareWith => tr_const!("compare comparison tabs panes side by side two both next to each other beside diff end stop"),
        }
    }
}

/// Getting Cursio set up: each is a command of Cursio's own, run in a tab where
/// what it says can be read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Setup {
    /// So the rail knows what Claude Code and Codex are doing.
    InstallHooks,
    RemoveHooks,
    /// What is set up, and what is not.
    Doctor,
}

impl Setup {
    pub const ALL: [Setup; 3] = [Setup::Doctor, Setup::InstallHooks, Setup::RemoveHooks];

    /// The row's name as the code writes it, in English: the key that `label` asks the table of a language for, and the second text that a search
    /// holds up to the query (as `Command::title`).
    pub fn title(self) -> &'static str {
        match self {
            Setup::InstallHooks => tr_const!("Set up agent status"),
            Setup::RemoveHooks => tr_const!("Remove agent status"),
            Setup::Doctor => tr_const!("Check setup"),
        }
    }

    /// What the window calls the row: its `title` in the language of the window.
    pub fn label(self) -> &'static str {
        tr!(self.title())
    }

    /// The second line of the row, for the two rows whose title does not say what they do to the agents' own settings; `Check setup` says it all.
    pub fn detail(self) -> Option<&'static str> {
        match self {
            Setup::InstallHooks => Some(tr!("so the rail knows what Claude Code and Codex are doing")),
            Setup::RemoveHooks => Some(tr!("takes Cursio's lines out of their settings again")),
            Setup::Doctor => None,
        }
    }

    fn keywords(self) -> &'static str {
        match self {
            Setup::InstallHooks => tr_const!("setup hooks claude codex status rail install enable onboarding"),
            Setup::RemoveHooks => tr_const!("setup hooks claude codex status rail uninstall disable remove"),
            Setup::Doctor => tr_const!("setup doctor check onboarding help what is missing status machines"),
        }
    }

    /// What is typed into the new tab. `CURSIO_BIN` is the program that is
    /// running, which is how it is found even when it is in no `PATH`.
    pub fn command(self) -> &'static str {
        match self {
            Setup::InstallHooks => "\"$CURSIO_BIN\" hooks install",
            Setup::RemoveHooks => "\"$CURSIO_BIN\" hooks uninstall",
            Setup::Doctor => "\"$CURSIO_BIN\" doctor --machines",
        }
    }
}

/// How the page of the values of one setting is worded (`Command::values_page`).
#[derive(Clone, Copy)]
pub struct ValuesPage {
    /// What the field says while nothing is typed in it.
    pub placeholder: &'static str,
    /// The short name that the field wears on its chip.
    pub chip: &'static str,
    /// The name of the setting, for the line that says what a pick did.
    pub setting: &'static str,
}

/// What picking a row does.
#[derive(Clone, Debug, PartialEq)]
pub enum Choice {
    Command(Command),
    Agent(Agent),
    /// Go to the tab at this position.
    Tab(usize),
    /// Show this machine's shells, connecting first if need be.
    Machine(String),
    Setup(Setup),
    /// The program in this pane is an agent, though Cursio does not know it.
    Teach(String),
    /// A command that was run before: to be put on the command line again.
    History(String),
    /// Go to this project: its tab when there is one, else a new tab in it.
    Project(PathBuf),
    /// Put the agent of this pane in its other form: a conversation, or its own screen.
    Switch { chat: bool },
    /// Dress the window in the scheme with this id.
    Scheme(&'static str),
    /// Put the window in this interface style (`Command::ChangeInterfaceStyle`).
    Style(crate::config::InterfaceStyle),
    /// Go back to this session of an agent: what the card's row of it does.
    Session(crate::sessions::Past),
    /// A file of the project: its name goes on the line of the pane.
    File(PathBuf),
    /// The rest of a group that was cut: the list is narrowed to that kind of thing, for what was typed.
    More { narrow: Narrow, count: usize },
    /// A prefix, as the help lists them: it is typed in the field.
    Prefix(Narrow),
    /// A computer that ssh knows by this name and Cursio has not been to: it is added to the list, and gone to.
    SshHost(String),
    /// Bring back the closed tab at this place among the tabs that were closed lately, the latest first.
    Closed(usize),
    /// A prompt of the library, by its name: its variables are asked for, and its text is typed where the keyboard is.
    Prompt(String),
    /// Start a run of the schedule of this name now.
    Schedule(String),
    /// A port forward of the Computer, by the port that it listens on here: closed, or with `keep` written in the settings as a forward of the Computer (the rows of `Close a port forward...` and `Keep a
    /// port forward...`). Never kept among what was picked lately (`key` is none): a forward that is gone is not a thing to go back to.
    Forward { local: u16, keep: bool },
    /// Go along the family of the pane in front to the pane `to`: the pane that began it (`started` is false), or the one of the panes it
    /// began that wants the person most (`started`).
    Family { to: u32, started: bool },
    /// A command that a running plugin declares: asking the plugin to run it, with the pane in front.
    PluginCommand { plugin: String, command: String },
    /// A panel that a running plugin declares: opened as a tab at the right of the panes.
    PluginPanel { plugin: String, panel: String },
    /// Open the sheet of omp's settings over the thread of omp in front (what `/settings` does there).
    ThreadSettings,
    /// A message of a Thread that says the words that were typed (the index of the words, `session_index`): the Thread is gone back to,
    /// and shown at the message. Never kept among what was picked lately (`key` is none): what was typed to find it is not a thing to keep.
    Words(Box<crate::session_index::Hit>),
    /// A file of the project as it was at a revision: the file, and the revision as it is given to git (`HEAD`, a branch's whole name, a commit's hash).
    Revision { path: PathBuf, rev: String },
    /// A command whose key is to be changed: Settings opens at the Keyboard page with that command's row recording (`Command::ChangeKeybinding`).
    /// Never found by the one search and never kept among what was picked lately (`key` is none).
    Rebind(Command),
    /// The switch `id` of the Terminal or Notifications page, set to `to` (`settings_ui::switches`): `Enable bell` while it is off. The
    /// state it goes TO is in the choice, so that a command run from a window that has not seen a change yet sets and never flips.
    Setting { id: String, to: bool },
    /// A key mode of the config file, turned on from the palette: the line `Key mode: NAME` (`keymap::modes`; k4 of `build184`). The name is the
    /// file's spelling of it.
    KeyMode(String),
    /// A folder or a file that the last commands of the panes were about (`Insert recent path...`, `recent_paths.rs`): the whole path, which Return types into the
    /// pane that has the keyboard. Never found by the one search and never kept among what was picked lately (`key` is none).
    RecentPath(PathBuf),
    /// A folder of the list of `Go to folder...` (b3545): Return types `cd` into it on the line of the shell that stands at its prompt in the pane that has the keyboard, and runs it. Never found by
    /// the one search and never kept among what was picked lately (`key` is none): the list is of the folders of now.
    GoToFolder(PathBuf),
    /// A folder of the list of `Go to recent folder...` (`workspace/recent_path_list.rs`): the pane that has the keyboard goes there at its prompt. Never found by the one search and never
    /// kept among what was picked lately (`key` is none).
    RecentDirectory(PathBuf),
    /// A folder of the list of `Go to folder in new tab...` (`workspace/go_to_directory.rs`): a folder that was typed or lit in the list of the folders that a path looks into, and Return opens a new tab in
    /// it. Never found by the one search and never kept among what was picked lately (`key` is none): the list is of the folders of now.
    OpenFolder(PathBuf),
    /// A link that the screen of the Terminal in front shows, in the list of `Open a link on the screen...` (`links::screen`, b3628): picking it opens it as a Command-click on it opens it.
    /// Never found by the one search and never kept among what was picked lately (`key` is none): what the screen showed is gone as soon as it scrolls.
    ScreenLink(crate::links::screen::Found),
    /// A session that runs, in the list of `Join a session...` (`build273`): the agent's own screen is opened on it in a new pane, or one line says why it cannot be
    /// (`workspace/card/join.rs`). Never found by the one search and never kept among what was picked lately (`key` is none): the session is asked about again at the
    /// press, and what ended since the list was read is not one to go back to.
    Join(Box<crate::sessions::Running>),
    /// A line of a file of the project that says the words typed after `%` (`text_find`, b1620), or the file itself as the head of its lines
    /// (`head`): the file is opened in the viewer at that line, here or on the Computer it is on. Never found by the one search in its list and
    /// never kept among what was picked lately (`key` is none): the words that found it are not a thing to keep.
    Text { path: PathBuf, line: usize, head: bool },
    /// A shell that this PC has, to open a new tab in (`New Tab: PowerShell`, `os_shell::list`, b2507): the tab runs that program and its words, as the one of
    /// `terminal_command` does. Kept among what was picked lately by the shell's name.
    Shell(crate::os_shell::list::ListedShell),
    /// A row of a page of the settings (`settings_ui::rows`, b3180): Settings open at the page, with the row lit and the group of advanced settings that holds it open. Found by the name of the row and
    /// listed by `set `, never at rest, as the switches are; kept among what was picked lately by the page and the title.
    SettingRow { page: crate::settings_ui::Page, title: &'static str, group: Option<&'static str> },
    /// A row of the list that a plugin's question offers (`ui.pick`, b2918), by its place among the items. It is never run: the palette answers the question itself (`plugin_pick`).
    PromptItem(usize),
    /// The words that were typed, taken as the answer of a plugin's question that allows words of the person's own.
    PromptOther,
    /// The row that ends a list of many in a plugin's question: the answer is the rows that are ticked.
    PromptDone,
    /// One value of a setting, in the list that a command of the palette opens for it (`Change Terminal stroke weight...`): Return hands the pick on to be written, as the control of the page of
    /// Settings does, and says `said` for a moment. Never found by the one search and never kept among what was picked lately (`key` is none).
    Pick { pick: crate::config_edit::Pick, said: String },
    /// A key of the page of the keys of the window (`Show keyboard shortcuts`): the id of its row of the table of keys. It is for reading: Return only closes the page. Never found by the one search and
    /// never kept among what was picked lately (`key` is none).
    KeyHelp(&'static str),
    /// A computer in the list of `New Thread on computer...` (b3539): the Thread that a New Thread starts is started in that computer's window, which is opened first when it is not (`Shell::start_on`).
    /// Never found by the one search and never kept among what was picked lately (`key` is none): the list is the place of this row, and a computer that was gone to is the window's state.
    ThreadOn(String),
    /// Go to this pane of a tab that has several (`palette_panes`): the tab comes forward with the pane focused, as the pane of a notification does. Never kept among what was picked lately
    /// (`key` is none): a pane is a thing of now.
    Pane(u32),
    /// Disconnect the computer of this name (`computers_disconnected`, b4147): its panes are let go of as removing it lets them go, and its entry stays, with a `Connect` in the closed section at the
    /// foot of the list of the tabs. Found by the one search as a computer is, and never kept among what was picked lately (`key` is none): what a press does depends on how the link stands now.
    Disconnect(String),
    /// A project of this window, in the list of `Move tab to project...` (b4266): the tab `tab`, with the tabs chosen with it, joins it (`Workspace::move_tab_to_project`). The tab is the one the list was opened
    /// for (the tab in front for the palette's command, the tab that was pressed for the line of a tab's menu). Never found by the one search and never kept among what was picked lately (`key` is none).
    MoveTabTo { tab: u64, root: PathBuf },
    /// A tab of this window, in the list of `Move pane to tab...` (b5118): the pane `pane`, the one that had the keyboard when the list was opened, goes into it, beside the pane that has the keyboard there, as a drop on
    /// the tab does (`Workspace::move_pane_picked`). Never found by the one search and never kept among what was picked lately (`key` is none).
    MovePaneTo { pane: u32, tab: u64 },
    /// The name typed in the list of `Move pane to tab...`, as a row of its own at the foot of the list (`typed_rows.rs`): the pane is taken out of its tab into a new tab with that name. Never found by the one
    /// search and never kept among what was picked lately (`key` is none).
    MovePaneToNewTab { pane: u32, name: String },
    /// A row of the page of `Layouts...` or of `Delete layout...` (`named_layouts.rs`, `workspace/layouts.rs`): put a layout back, put back what the last switch took away, keep the tabs as they stand under a typed name (the
    /// row that `layout_rows.rs` makes at the foot of the page), or take a layout away. Never found by the one search and never kept among what was picked lately (`key` is none).
    Layout(crate::named_layouts::Pick),
    /// A row of the page of `Compare with...` and of the line `Compare with...` of a pane's menu (`compare.rs`, `workspace/compare.rs`): show two panes of different tabs side by side, or put them back. Never found by the one search and
    /// never kept among what was picked lately (`key` is none).
    Compare(crate::compare::Pick),
    /// Take the computer of this name off the list that Settings, Computers keeps (b5107, Rex Beta's `client.host.remove`), after one question: the entry of the file goes and a connection that is open ends, and
    /// what runs there carries on, as the button of the page and the `Remove` of the computer's menu do it (`Workspace::forget_computer`). Found by the word and by the name as `Disconnect NAME` is, never listed at
    /// rest and never kept among what was picked lately (`key` is none): a computer that was removed is not there to be removed again.
    ForgetComputer(String),
    /// Try the computer of this name again now, in the navigator of the panes (`Machines::reconnect`, what the chip's `Reconnect now` does): the row stands among the panes for a computer whose link is
    /// down or silent, so that what needs a person is in the list that is read. Never found by the one search and never kept among what was picked lately (`key` is none): how a link stands is the window's state.
    Reconnect(String),
    /// List what runs in the pane in front (`Show what is running`): for a Thread the list behind the chip `Running N` at the foot of its field, for a Terminal the card
    /// of the pane's programs (`workspace/palette.rs`). The window offers it only where something runs there. Never kept among what was picked lately (`key` is none):
    /// what runs is a thing of now.
    ShowRunning,
    /// A profile that a person made in Settings, Agents (`Workspace::profile_lines`): a new Thread whose agent starts with the model, the effort and the mode that the profile names, as the line of
    /// the menu of the `+` starts it (`profile_tab.rs`). Found by its name among the agents to start, and never kept among what was picked lately (`key` is none): a profile can be edited or taken away.
    Profile(String),
    /// A project of this Mac, in the list of `Continue in project...`: the Thread of the tab `tab`, a Thread that has no project, goes on in it with the conversation it has
    /// (`Workspace::continue_in_project`). Never found by the one search and never kept among what was picked lately (`key` is none): which Thread the list was opened for is the window's state.
    ContinueIn { tab: u64, root: PathBuf },
    /// A task that an assistant gave to another agent, or what the Thread of that task said back (`=`, `task_find`): the Thread opens at the message that was found, when that message can still be read
    /// (`Workspace::open_found_task`). Never kept among what was picked lately: what the window may show of a task is judged again each time it is looked for.
    Task(Box<crate::task_find::hit::Hit>),
    /// An assistant in use, in the list of `Talk to assistant...`: its Thread is opened or gone back to (`Workspace::talk_to_assistant`). It is named by its id, which no rename changes. Never found by the
    /// one search and never kept among what was picked lately (`key` is none): which assistants are in use is the file's state now.
    Assistant(String),
}

impl Choice {
    /// What kind of thing it is, for the groups and the prefixes; none for what is not found by the one search.
    fn kind(&self) -> Option<Kind> {
        Some(match self {
            Choice::Agent(_) | Choice::Switch { .. } | Choice::Profile(_) => Kind::Agent,
            Choice::Command(_)
            | Choice::Rebind(_)
            | Choice::Teach(_)
            | Choice::Family { .. }
            | Choice::PluginCommand { .. }
            | Choice::PluginPanel { .. }
            | Choice::Setting { .. }
            | Choice::SettingRow { .. }
            | Choice::KeyMode(_)
            | Choice::Shell(_)
            | Choice::ThreadSettings
            | Choice::ShowRunning => Kind::Command,
            Choice::Tab(_) => Kind::Tab,
            Choice::Pane(_) => Kind::Pane,
            Choice::Machine(_) | Choice::SshHost(_) | Choice::Disconnect(_) | Choice::ForgetComputer(_) => Kind::Computer,
            Choice::Setup(_) => Kind::Setup,
            Choice::Project(_) => Kind::Project,
            Choice::Session(_) => Kind::Session,
            Choice::File(_) => Kind::File,
            Choice::History(_) => Kind::History,
            Choice::Words(_) => Kind::Words,
            Choice::Scheme(_)
            | Choice::Style(_)
            | Choice::More { .. }
            | Choice::Prefix(_)
            | Choice::Closed(_)
            | Choice::Prompt(_)
            | Choice::Schedule(_)
            | Choice::Forward { .. }
            | Choice::RecentPath(_)
            | Choice::GoToFolder(_)
            | Choice::RecentDirectory(_)
            | Choice::OpenFolder(_)
            | Choice::ScreenLink(_)
            | Choice::Join(_)
            | Choice::Text { .. }
            | Choice::Revision { .. }
            | Choice::PromptItem(_)
            | Choice::PromptOther
            | Choice::PromptDone
            | Choice::Pick { .. }
            | Choice::ThreadOn(_)
            | Choice::MoveTabTo { .. }
            | Choice::ContinueIn { .. }
            | Choice::Assistant(_)
            | Choice::MovePaneTo { .. }
            | Choice::MovePaneToNewTab { .. }
            | Choice::Layout(_)
            | Choice::Compare(_)
            | Choice::Reconnect(_)
            | Choice::KeyHelp(_) => return None,
            Choice::Task(_) => return None,
        })
    }

    /// What it is remembered by once it is picked (see `goto::Recent`): only what still means something the next time. A tab is a
    /// place in this window as it is now, and a computer is gone to the window's state: they are not kept.
    pub fn key(&self) -> Option<String> {
        Some(match self {
            Choice::Command(command) => format!("cmd:{}", command.title()),
            Choice::Agent(agent) => format!("agent:{}", agent.command),
            Choice::Session(past) => format!("session:{}", crate::sessions::name_key(past.product, &past.id)),
            Choice::File(path) => format!("file:{}", path.display()),
            Choice::History(command) => format!("history:{command}"),
            Choice::Project(root) => format!("project:{}", root.display()),
            Choice::PluginCommand { plugin, command } => format!("plugin:{plugin}:{command}"),
            Choice::PluginPanel { plugin, panel } => format!("plugin-panel:{plugin}:{panel}"),
            // By the switch and not by the way it goes: `Enable bell` that was picked is `Disable bell` the next time it is found.
            Choice::Setting { id, .. } => format!("setting:{id}"),
            // By the page and the row's English title: the row is the same one in every language.
            Choice::SettingRow { page, title, .. } => format!("setting-row:{}:{title}", format!("{page:?}").to_lowercase()),
            Choice::KeyMode(name) => format!("key-mode:{name}"),
            // By the name of the shell: the place of its program may move from one run to the next, and the row is the same one.
            Choice::Shell(shell) => format!("shell:{}", shell.name),
            _ => return None,
        })
    }

    /// A switch of a page that the palette made a command of: found by typing, never listed at rest (the list of commands is the one a person
    /// knows, and the groups say how many more there are). So are the lines that disconnect or remove a computer: the computers listed at rest are the ones to go to.
    fn quiet_at_rest(&self) -> bool {
        matches!(self, Choice::Setting { .. } | Choice::SettingRow { .. } | Choice::Disconnect(_) | Choice::ForgetComputer(_))
    }

    /// What `set ` lists: the switches of the pages, and the commands written by hand that are one (`Command::is_setting`).
    fn is_setting(&self) -> bool {
        match self {
            Choice::Setting { .. } | Choice::SettingRow { .. } => true,
            Choice::Command(command) => command.is_setting(),
            _ => false,
        }
    }
}

/// The rows for computers that ssh knows by a name and Cursio has not been to: first the ones that the ssh config names (the
/// person wrote those down), then, fewer and saying so, the ones that only `known_hosts` remembers. What `used` has (by name
/// or by what ssh is told) has a row of its own already.
pub fn ssh_rows(hosts: &[crate::machines::SshHost], used: &[(String, String)]) -> Vec<Entry> {
    use crate::machines::Found;
    let rows = |found: Found, most: usize| {
        hosts.iter().filter(move |host| host.found == found && !host.is_used(used)).take(most)
    };
    rows(Found::Config, 12)
        .map(|host| {
            let detail = host.detail().map_or_else(|| tr!("in your ssh config").to_string(), |detail| tr_f!("{detail}, in your ssh config", detail = detail));
            Entry::ssh_host(&host.name, &detail)
        })
        .chain(rows(Found::KnownHosts, 6).map(|host| Entry::ssh_host(&host.name, tr!("ssh has been there"))))
        .collect()
}

/// What a row says at its right edge besides its keys.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Show {
    #[default]
    Nothing,
    /// A mode that is on: a check mark.
    On,
    /// What a setting is now, muted.
    Value(String),
    /// How the agent of a tab or a pane stands: the end of its row says it as the tab list at the side does.
    Standing(Standing),
    /// The row stays in the list but has nothing to act on now: its title is written in the quiet ink, and its second line says why (`Entry::off`). A press still runs it, and what it does
    /// where there is nothing to act on is to say the same words.
    Off,
}

/// How the agent in a tab or a pane stands: what it is doing, and for how many seconds it has been so when that is known. The row says it with the sign of that state and the age (`rows::state_view`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Standing {
    pub look: crate::rail::Look,
    /// Seconds in this look (`rail::Agent::for_secs`).
    pub held: Option<u64>,
    /// It finished or asked while nobody looked: its sign says so (`Badge::unseen`).
    pub unseen: bool,
    /// It stopped at a limit that ends by itself: amber, not the red of a failure (`rail::stopped_at_limit`).
    pub limit: bool,
    /// The tab sleeps, or is being brought back: its row wears the crescent that every list of tabs wears for it (`mark::Sleep`), before the sign and the age, and says `Asleep` where it says what the tab does.
    pub sleep: Option<crate::mark::Sleep>,
}

impl Standing {
    /// What a row says of the tab: the word of its sleep where it sleeps, since a Thread that finished and was let go of says `Asleep` in every list of tabs and not `Done`; otherwise the word of what the agent does.
    pub fn word(&self) -> &'static str {
        self.sleep.map_or_else(|| self.look.word(), |sleep| sleep.word())
    }

    /// The standing of a tab that may sleep: how its agent stands (`standing`), with the sleep on it where there is one. A tab that sleeps stands even where its agent has none to tell, a Thread that was let go of
    /// before it said anything, so that its row has the crescent that every list of tabs has for it; the sign and the age of that standing are empty. A tab that is up, with no agent to tell, has none.
    pub fn with_sleep(standing: Option<Standing>, sleep: Option<crate::mark::Sleep>) -> Option<Standing> {
        match (standing, sleep) {
            (Some(standing), sleep) => Some(Standing { sleep, ..standing }),
            (None, Some(sleep)) => Some(Standing { look: crate::rail::Look::Idle, held: None, unseen: false, limit: false, sleep: Some(sleep) }),
            (None, None) => None,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Entry {
    pub choice: Choice,
    pub title: String,
    /// A second, quieter line.
    pub detail: Option<String>,
    pub keywords: String,
    /// It asks something of the user: it is shown as such, and listed first.
    pub urgent: bool,
    /// A colour it has (a project's), as `0xRRGGBB`.
    pub tint: Option<u32>,
    /// A mode it switches that is on, or the value it changes.
    pub show: Show,
    /// What ⇧↵ copies: the thing as text, when it has one.
    pub copy: Option<String>,
    /// A picture it wears in place of the one its kind has (`icon_for`): the row of a Thread's tab wears the mark of its agent, as a session
    /// of that agent does, and not the Terminal's glyph (b720).
    pub logo: Option<&'static str>,
}

impl Entry {
    /// `entry` as a row that has nothing to act on now: it stays where a person looks for it, written in the quiet ink, and its second line says why in a few words (`Show::Off`). The words are
    /// what a press says as well, where it finds nothing to act on.
    pub fn off(entry: Entry, why: &str) -> Entry {
        Entry { show: Show::Off, detail: Some(why.to_string()), ..entry }
    }

    pub fn command(command: Command) -> Entry {
        Entry {
            choice: Choice::Command(command),
            title: command.label().to_string(),
            detail: command.detail().map(str::to_string),
            keywords: found_by(command.keywords()),
            urgent: false,
            tint: None,
            show: Show::Nothing,
            copy: None,
            logo: None,
        }
    }

    pub fn agent(agent: &Agent) -> Entry {
        Entry {
            choice: Choice::Agent(agent.clone()),
            title: agent.name.clone(),
            detail: Some(agent.shown()),
            keywords: format!("{} {}", found_by(tr_const!("agent ai coding")), agent.command),
            urgent: false,
            tint: None,
            show: Show::Nothing,
            copy: Some(agent.command.clone()),
            logo: None,
        }
    }

    /// A profile that a person made (`Choice::Profile`): its name is the title and what it starts (the agent, the model, the effort and the mode) the line under it. A person finds it by its name, by the
    /// agent it starts and by the word that Settings, Agents calls it by.
    pub fn profile(name: &str, starts: &str) -> Entry {
        Entry {
            choice: Choice::Profile(name.to_string()),
            title: name.to_string(),
            detail: Some(starts.to_string()),
            keywords: found_by(tr_const!("profile profiles preset start agent")),
            urgent: false,
            tint: None,
            show: Show::Nothing,
            copy: None,
            logo: None,
        }
    }

    /// A shell that this PC has (`os_shell::list`, b2507): `New Tab: PowerShell`, with the place of its program under it. A person finds it by what it is called, by the name of its
    /// file (`pwsh`, `cmd`, `bash`) and by what it is (`shell`, `terminal`, and `default` or `linux` where it is the default shell or a distribution of WSL); `New Tab` is in the title, so it is found by that too.
    pub fn shell(shell: &crate::os_shell::list::ListedShell) -> Entry {
        let title = tr_f!("New Tab: {name}", name = shell.name.as_str());
        let words = found_by_title(found_by(tr_const!("shell terminal console prompt")), &title, tr_const!("New Tab: {name}"), &[("name", &shell.name)]);
        let mut keywords = format!("{words} {}", shell.stem());
        // The shell that a new tab starts with is found by being the default, and a distribution of WSL by being Linux.
        if shell.default {
            keywords = format!("{keywords} {}", found_by(tr_const!("default")));
        }
        if shell.distribution.is_some() {
            keywords = format!("{keywords} {}", found_by(tr_const!("linux distribution distro")));
        }
        Entry {
            choice: Choice::Shell(shell.clone()),
            keywords,
            title,
            detail: Some(shell.detail()),
            urgent: false,
            tint: None,
            show: Show::Nothing,
            copy: None,
            logo: None,
        }
    }

    /// A machine that is open (to go to) or one that is only known (to
    /// connect to). `name` is what the machine is found by and `shown` what the row calls it: they differ for this Mac, which the window calls
    /// what the list of tabs does (`Chip::shown`), and its own name stays a word that finds the row.
    pub fn machine(name: &str, shown: &str, host: Option<&str>, open: bool) -> Entry {
        let mut keywords = found_by(tr_const!("machine computer remote ssh server host"));
        if name != shown {
            keywords.push(' ');
            keywords.push_str(name);
        }
        let title = if open { tr_f!("Switch to {shown}", shown = shown) } else { tr_f!("Connect to {shown}", shown = shown) };
        let sentence = if open { tr_const!("Switch to {shown}") } else { tr_const!("Connect to {shown}") };
        Entry {
            choice: Choice::Machine(name.to_string()),
            keywords: found_by_title(keywords, &title, sentence, &[("shown", &shown)]),
            title,
            detail: Some(host.unwrap_or(crate::this_computer::in_a_sentence()).to_string()),
            urgent: false,
            tint: None,
            show: Show::Nothing,
            copy: None,
            logo: None,
        }
    }

    /// `Disconnect NAME` (`computers_disconnected`, b4147): lets go of a computer over ssh that is open and keeps its entry, which the list of the tabs then has under `Disconnected`. It is found as a
    /// computer is, by the word and by its name, and it is never among what the palette lists at rest.
    pub fn disconnect(name: &str) -> Entry {
        let title = tr_f!("Disconnect {name}", name = name);
        let mut keywords = found_by(tr_const!("disconnect machine computer remote ssh server host"));
        keywords.push(' ');
        keywords.push_str(name);
        Entry {
            choice: Choice::Disconnect(name.to_string()),
            keywords: found_by_title(keywords, &title, tr_const!("Disconnect {name}"), &[("name", &name)]),
            title,
            detail: Some(tr_const!("Its entry stays; what runs there carries on").to_string()),
            urgent: false,
            tint: None,
            show: Show::Nothing,
            copy: None,
            logo: None,
        }
    }

    /// `Reconnect NAME`, in the navigator of the panes: a computer over ssh that does not answer, with how it stands under its name, and a press that tries it again now (`Machines::reconnect`). It is found by
    /// the word and by its name, and it is only in the navigator, never in what the one search lists.
    pub fn reconnect(name: &str, standing: &str) -> Entry {
        let title = tr_f!("Reconnect {name}", name = name);
        let mut keywords = found_by(tr_const!("reconnect retry again connection lost dropped computer machine remote ssh server host"));
        keywords.push(' ');
        keywords.push_str(name);
        Entry {
            choice: Choice::Reconnect(name.to_string()),
            keywords: found_by_title(keywords, &title, tr_const!("Reconnect {name}"), &[("name", &name)]),
            title,
            detail: Some(standing.to_string()),
            urgent: true,
            tint: None,
            show: Show::Nothing,
            copy: None,
            logo: None,
        }
    }

    /// `Remove NAME` (b5107): takes a computer off the list of Settings, Computers after one question; what runs there carries on. It is found as a computer is, by the word and by its name (the way
    /// that `Disconnect NAME` is), and it is never among what the palette lists at rest.
    pub fn forget_computer(name: &str) -> Entry {
        let title = tr_f!("Remove {name}", name = name);
        let mut keywords = found_by(tr_const!("remove forget delete computer machine remote ssh server host list"));
        keywords.push(' ');
        keywords.push_str(name);
        Entry {
            choice: Choice::ForgetComputer(name.to_string()),
            keywords: found_by_title(keywords, &title, tr_const!("Remove {name}"), &[("name", &name)]),
            title,
            detail: Some(tr_const!("Off the list; what runs there carries on").to_string()),
            urgent: false,
            tint: None,
            show: Show::Nothing,
            copy: None,
            logo: None,
        }
    }

    /// A computer in the list of `New Thread on computer...` (b3539): picking it starts a Thread in that computer's window, after opening the window when it is not open. `name` is what the computer is
    /// found by and what the pick names, and `shown` what the row calls it: they differ for this Mac, as in `machine`; the detail says where the computer is.
    pub fn thread_on(name: &str, shown: &str, host: Option<&str>) -> Entry {
        let mut keywords = found_by(tr_const!("thread chat new agent start machine computer remote ssh server host"));
        if name != shown {
            keywords.push(' ');
            keywords.push_str(name);
        }
        let title = tr_f!("New Thread on {shown}", shown = shown);
        Entry {
            choice: Choice::ThreadOn(name.to_string()),
            keywords: found_by_title(keywords, &title, tr_const!("New Thread on {shown}"), &[("shown", &shown)]),
            title,
            detail: Some(host.unwrap_or(crate::this_computer::in_a_sentence()).to_string()),
            urgent: false,
            tint: None,
            show: Show::Nothing,
            copy: None,
            logo: None,
        }
    }

    /// A computer that ssh knows by a name and Cursio has not been to: picking it adds it to the list and connects. The
    /// detail says where ssh found the name.
    pub fn ssh_host(name: &str, detail: &str) -> Entry {
        let title = tr_f!("Connect to {name}", name = name);
        Entry {
            choice: Choice::SshHost(name.to_string()),
            keywords: found_by_title(found_by(tr_const!("machine computer remote ssh server host")), &title, tr_const!("Connect to {name}"), &[("name", &name)]),
            title,
            detail: Some(detail.to_string()),
            urgent: false,
            tint: None,
            show: Show::Nothing,
            copy: None,
            logo: None,
        }
    }

    /// Puts the agent of the pane in its other form, where it goes on from its session.
    pub fn switch(agent: &str, chat: bool) -> Entry {
        Entry {
            choice: Choice::Switch { chat },
            // Two whole sentences, not one with a word put in: a language that bends the word for what it goes to has the room to.
            title: if chat { tr_f!("Switch {agent} to Thread", agent = agent) } else { tr_f!("Switch {agent} to Terminal", agent = agent) },
            detail: Some(
                if chat {
                    tr!("a Thread that Cursio draws; it goes on from the session")
                } else {
                    tr!("as in any terminal; it goes on from the session")
                }
                .to_string(),
            ),
            keywords: found_by(tr_const!("switch view thread chat terminal tui screen conversation form agent resume")),
            urgent: false,
            tint: None,
            show: Show::Nothing,
            copy: None,
            logo: None,
        }
    }

    /// Tells that what runs in the pane is an agent.
    pub fn teach(program: &str) -> Entry {
        Entry {
            choice: Choice::Teach(program.to_string()),
            title: tr_f!("Track {program} as an agent", program = program),
            detail: Some(tr!("show it in the rail, and tell you when it waits for you").to_string()),
            keywords: found_by(tr_const!("agent track follow teach add rail unknown program treat")),
            urgent: false,
            tint: None,
            show: Show::Nothing,
            copy: None,
            logo: None,
        }
    }

    /// Goes to the pane that began the pane in front: the detail says which it is.
    pub fn go_to_parent(name: &str, pane: u32) -> Entry {
        Entry {
            choice: Choice::Family { to: pane, started: false },
            title: tr!("Go to parent agent").to_string(),
            detail: Some(name.to_string()),
            keywords: found_by(tr_const!("go to parent agent started by began family branch up")),
            urgent: false,
            tint: None,
            show: Show::Nothing,
            copy: Some(name.to_string()),
            logo: None,
        }
    }

    /// Goes to the panes that the pane in front began, the one that wants the person most first (`pane`): the detail lists them all.
    pub fn go_to_started(names: &[String], pane: u32) -> Entry {
        let named = names.join(", ");
        Entry {
            choice: Choice::Family { to: pane, started: true },
            title: tr!("Go to agents it started").to_string(),
            detail: Some(named.clone()),
            keywords: found_by(tr_const!("go to agents started children child subagents family branch down")),
            urgent: false,
            tint: None,
            show: Show::Nothing,
            copy: Some(named),
            logo: None,
        }
    }

    /// A command that a plugin that is running declares: found among the commands, with the name of the plugin under it. What it
    /// is for, in the plugin's words, and the words that it names it by, find it too. It has no text to copy.
    pub fn plugin_command(plugin: &str, name: &str, spec: &crate::plugin_proto::PluginCommandSpec) -> Entry {
        let about = spec.description.as_deref().unwrap_or_default();
        Entry {
            choice: Choice::PluginCommand { plugin: plugin.to_string(), command: spec.id.clone() },
            title: spec.title.clone(),
            detail: Some(tr_f!("Plugin \u{b7} {name}", name = name)),
            keywords: format!("{} {plugin} {name} {} {about}", found_by(tr_const!("plugin")), spec.keywords.join(" ")),
            urgent: false,
            tint: None,
            show: Show::Nothing,
            copy: None,
            logo: None,
        }
    }

    /// The way to a panel that a plugin that is running declares: found among the commands as `Open <title> panel`, with the name of the
    /// plugin under it. It has no text to copy.
    pub fn plugin_panel(plugin: &str, name: &str, spec: &crate::plugin_proto::PluginPanelSpec) -> Entry {
        Entry {
            choice: Choice::PluginPanel { plugin: plugin.to_string(), panel: spec.id.clone() },
            title: tr_f!("Open {} panel", spec.title),
            detail: Some(tr_f!("Plugin \u{b7} {name}", name = name)),
            keywords: format!("{} {plugin} {name} {} {}", found_by(tr_const!("plugin")), spec.title, found_by(tr_const!("panel tab open show"))),
            urgent: false,
            tint: None,
            show: Show::Nothing,
            copy: None,
            logo: None,
        }
    }

    /// The same row for the Thread of an agent other than omp: its name (`Claude Code`, from the words of its door) is in the detail and
    /// in the words that find the row, in the place of `omp`.
    pub fn thread_settings_of(who: &str) -> Entry {
        let mut entry = Self::thread_settings();
        entry.detail = Some(tr_f!("{who}'s settings, in this Thread", who = who));
        // The words that a search matches are omp's, with the agent's name put in the place of `omp`.
        entry.keywords = entry.keywords.replace("omp", &who.to_lowercase());
        entry
    }

    /// The settings of omp, in the thread of omp in front: the window offers it where the pane in front is such a thread and nowhere else.
    /// What ⇧↵ copies is the word that opens the same sheet from the field of the thread.
    pub fn thread_settings() -> Entry {
        Entry {
            choice: Choice::ThreadSettings,
            title: tr!("Thread settings").to_string(),
            detail: Some(tr!("omp's settings, in this Thread").to_string()),
            keywords: found_by(tr_const!("thread settings omp config preferences options configure /settings")),
            urgent: false,
            tint: None,
            show: Show::Nothing,
            copy: Some("/settings".to_string()),
            logo: None,
        }
    }

    /// The list of what runs in the pane in front, as a command: found as `Show what is running`, with what it lists under it. The window offers it only where
    /// something runs there (`Workspace::palette_entries`).
    pub fn show_running(thread: bool) -> Entry {
        Entry {
            choice: Choice::ShowRunning,
            title: tr!("Show what is running").to_string(),
            detail: Some(if thread { tr!("Left running by the agent") } else { tr!("Processes in this pane") }.to_string()),
            keywords: found_by(tr_const!("running processes programs commands background jobs servers stop")),
            urgent: false,
            tint: None,
            show: Show::Nothing,
            copy: None,
            logo: None,
        }
    }

    pub fn setup(setup: Setup) -> Entry {
        Entry {
            choice: Choice::Setup(setup),
            title: setup.label().to_string(),
            detail: setup.detail().map(str::to_string),
            keywords: found_by(setup.keywords()),
            urgent: false,
            tint: None,
            show: Show::Nothing,
            copy: None,
            logo: None,
        }
    }

    /// A switch of the Terminal or Notifications page as a command (`settings_ui::switches`): `title` says what a press goes to (`Enable
    /// bell` while it is off), the words find it besides, and its second line is the page it is on, which the row says at the end of the title's line, or, where another switch that it
    /// hangs under is off, `blocked`: why a press changes nothing now, which is a sentence and stands under the title (`rows::is_label`).
    pub fn setting(id: &str, title: &str, to: bool, words: &str, page: &str, blocked: Option<&str>) -> Entry {
        Entry {
            choice: Choice::Setting { id: id.to_string(), to },
            title: title.to_string(),
            detail: Some(match blocked {
                Some(why) => tr_f!("{why}, so a press changes nothing", why = why),
                None => page.to_string(),
            }),
            keywords: words.to_string(),
            urgent: false,
            tint: None,
            show: Show::Nothing,
            copy: None,
            logo: None,
        }
    }

    /// A row of a page of the settings as a command (`settings_ui::rows`, b3180): its title, and the page it is on at the end of the line, as a switch's row says it. `group` is the fold of advanced settings that
    /// the row sits behind, which opens with it. The title is said as the page says it on this system.
    pub fn setting_row(page: crate::settings_ui::Page, page_title: &str, title: &'static str, group: Option<&'static str>) -> Entry {
        Entry {
            choice: Choice::SettingRow { page, title, group },
            title: tr!(crate::os_words::system_words(title)).to_string(),
            detail: Some(page_title.to_string()),
            keywords: String::new(),
            urgent: false,
            tint: None,
            show: Show::Nothing,
            copy: None,
            logo: None,
        }
    }

    /// The door to a row of the settings with the words that a person may know the row by besides its name (the fourth column of `rows.tsv`, where the older names of a row that was renamed or joined
    /// are), so that the palette finds the row by what it was called as the search of the settings does.
    pub(crate) fn setting_door(door: &crate::settings_ui::rows::Door) -> Entry {
        Entry { keywords: door.synonyms.replace(',', " "), ..Entry::setting_row(door.page, door.page_title(), door.title, door.group) }
    }

    /// A scheme of colours, as the picker of them lists it: the family stands at the right, and is a word to look
    /// it up by.
    pub fn scheme(scheme: &Scheme) -> Entry {
        Entry {
            choice: Choice::Scheme(scheme.id),
            title: scheme.name.to_string(),
            detail: None,
            keywords: format!("{} {} {}", found_by(tr_const!("theme colour color scheme")), scheme.family.name(), scheme.id),
            urgent: false,
            tint: None,
            show: Show::Nothing,
            copy: None,
            logo: None,
        }
    }

    /// One of the two interface styles, as the page of them lists it: its name, one line of what it is, and a tick when it is the one worn.
    pub fn style(style: crate::config::InterfaceStyle, worn: bool) -> Entry {
        use crate::config::InterfaceStyle;
        Entry {
            choice: Choice::Style(style),
            title: tr!(style.name()).to_string(),
            detail: Some(
                match style {
                    InterfaceStyle::Glass => tr!("The desktop shows faintly through the window"),
                    InterfaceStyle::Classic => tr!("Solid panels and controls, as Cursio always looked"),
                }
                .to_string(),
            ),
            keywords: format!("{} {}", found_by(tr_const!("interface style look translucent transparent solid frosted blur")), style.word()),
            urgent: false,
            tint: None,
            show: if worn { Show::On } else { Show::Nothing },
            copy: None,
            logo: None,
        }
    }

    /// One value of a setting, as the list that a command opens for it shows it: its name, a tick when it is the one in use, found by its name and by `words`. Picking it hands `pick` on and
    /// says `said`.
    pub fn value(label: &str, pick: crate::config_edit::Pick, said: String, on: bool, words: &'static str) -> Entry {
        Entry {
            choice: Choice::Pick { pick, said },
            title: label.to_string(),
            detail: None,
            keywords: found_by(words),
            urgent: false,
            tint: None,
            show: if on { Show::On } else { Show::Nothing },
            copy: None,
            logo: None,
        }
    }

    /// One value of a list that has too many to give each its own words, the monospaced fonts of the system (`Change Terminal font family...`): its name, a tick when it is the one in use, found by its name only.
    /// Picking it hands `pick` on and says `said`.
    pub fn value_plain(label: &str, pick: crate::config_edit::Pick, said: String, on: bool) -> Entry {
        Entry {
            choice: Choice::Pick { pick, said },
            title: label.to_string(),
            detail: None,
            keywords: String::new(),
            urgent: false,
            tint: None,
            show: if on { Show::On } else { Show::Nothing },
            copy: None,
            logo: None,
        }
    }

    /// One key of the window, as the page of the keys lists it: what the command is called, found by its name and by the keys it has now (`⇧⌘D`, on a PC `Ctrl+Shift+D`).
    pub fn key_help(id: &'static str, words: &str, keys: &str) -> Entry {
        Entry {
            choice: Choice::KeyHelp(id),
            title: words.to_string(),
            detail: None,
            keywords: keys.to_string(),
            urgent: false,
            tint: None,
            show: Show::Nothing,
            copy: None,
            logo: None,
        }
    }

    /// A prompt of the library: its name, and what it says it is for, and which variables it asks for.
    pub fn prompt(name: &str, description: &str, variables: &[String]) -> Entry {
        let mut detail = description.to_string();
        if !variables.is_empty() {
            detail.push_str(&format!("{}{{{{{}}}}}", if detail.is_empty() { "" } else { "  " }, variables.join("}} {{")));
        }
        Entry {
            choice: Choice::Prompt(name.to_string()),
            title: name.to_string(),
            detail: (!detail.is_empty()).then_some(detail),
            keywords: format!("{} {description}", found_by(tr_const!("library prompt snippet template"))),
            urgent: false,
            tint: None,
            show: Show::Nothing,
            copy: None,
            logo: None,
        }
    }

    /// A command that was run before.
    pub fn history(command: &str) -> Entry {
        Entry {
            choice: Choice::History(command.to_string()),
            title: command.to_string(),
            detail: None,
            keywords: String::new(),
            urgent: false,
            tint: None,
            show: Show::Nothing,
            copy: Some(command.to_string()),
            logo: None,
        }
    }

    /// A project that was worked in lately: its name, and where it is and which branch it is on. A folder with no git has no branch to
    /// say, and says `Folder` in its place, quietly, so that the two kinds are told apart at a glance. `label` is what the project is called where it is drawn (its name, and its
    /// logo before it where it was given one: `Config::project_label`).
    pub fn project(root: &Path, label: &str, branch: Option<&str>, kind: crate::projects::Kind, home: Option<&Path>, open: bool) -> Entry {
        use crate::projects::Kind;
        let mut detail = crate::projects::shown(root, home);
        // The facts of the row follow one another with a dot between them, and each is a word or a few that stand on their own.
        let mut then = |fact: &str| {
            detail.push_str(" \u{b7} ");
            detail.push_str(fact);
        };
        match (branch, kind) {
            (Some(branch), _) => then(branch),
            (None, Kind::Folder) => then(tr!("Folder")),
            (None, Kind::Git) => {}
        }
        if open {
            then(tr!("open in a tab"));
        }
        Entry {
            choice: Choice::Project(root.to_path_buf()),
            title: label.to_string(),
            detail: Some(detail),
            keywords: found_by(match kind {
                Kind::Git => tr_const!("project folder repo repository git switch go to open recent"),
                Kind::Folder => tr_const!("project folder switch go to open recent directory plain"),
            }),
            urgent: false,
            tint: None,
            show: Show::Nothing,
            copy: Some(crate::os_fs::said(root)),
            logo: None,
        }
    }

    /// A project of this window, as a place to move the tab `tab` to (b4266): its name, and where it is and how many tabs are in it, so that two projects of one name are told apart. `label` is what the
    /// project is called where it is drawn (`Config::project_label`).
    pub fn move_to_project(tab: u64, root: &Path, label: &str, home: Option<&Path>, tabs: usize) -> Entry {
        let detail = format!("{} \u{b7} {}", crate::projects::shown(root, home), tr_n!(tabs, "{n} tab", "{n} tabs"));
        Entry {
            choice: Choice::MoveTabTo { tab, root: root.to_path_buf() },
            title: label.to_string(),
            detail: Some(detail),
            keywords: found_by(tr_const!("project folder group move tab put join send")),
            urgent: false,
            tint: None,
            show: Show::Nothing,
            copy: None,
            logo: None,
        }
    }

    /// A project of this Mac, as a place for the Thread of the tab `tab` to go on in: its name as the list says it, and where it is, so that two projects of one name are told apart. `label` is what the
    /// project is called where it is drawn (`Config::project_label`).
    pub fn continue_in_project(tab: u64, root: &Path, label: &str, home: Option<&Path>) -> Entry {
        Entry {
            choice: Choice::ContinueIn { tab, root: root.to_path_buf() },
            title: label.to_string(),
            detail: Some(crate::projects::shown(root, home)),
            keywords: found_by(tr_const!("project folder continue go on thread work agent move here")),
            urgent: false,
            tint: None,
            show: Show::Nothing,
            copy: None,
            logo: None,
        }
    }

    /// An assistant in use, as a row of `Talk to assistant...`: its name as the sidebar says it, and quietly whose it is and what it talks with (`detail`), so that two of one name are told apart.
    pub fn assistant(id: &str, name: &str, detail: String) -> Entry {
        Entry {
            choice: Choice::Assistant(id.to_string()),
            title: name.to_string(),
            detail: Some(detail),
            keywords: found_by(tr_const!("bot assistant helper specialist talk ask open thread chat agent")),
            urgent: false,
            tint: None,
            show: Show::Nothing,
            copy: None,
            logo: None,
        }
    }

    /// Another tab of this window, as a place to move the pane `pane` to (b5118): the tab's name as the list says it, and quietly what the move does (`detail`: how many panes the tab has, and that the tab the pane
    /// leaves ends with it when the pane is all that tab has, as the line of the pane's menu says it). It has no words but the tab's name: what is typed in this page is a name, and a word such as `tab` or `pane`
    /// that every row was found by would hide the row that makes a tab of the name (`typed_rows.rs`).
    pub fn move_pane_to(pane: u32, tab: u64, name: &str, detail: String) -> Entry {
        Entry {
            choice: Choice::MovePaneTo { pane, tab },
            title: name.to_string(),
            detail: Some(detail),
            keywords: String::new(),
            urgent: false,
            tint: None,
            show: Show::Nothing,
            copy: None,
            logo: None,
        }
    }

    /// A row of the page of the layouts of a project (`Layouts...`, `Delete layout...`): its name, and quietly what it holds (`detail`). It has no words but its name: what is typed in the page is a name, and a word such as `layout`
    /// that every row was found by would hide the row that keeps the tabs under the name (`layout_rows.rs`).
    pub fn layout(pick: crate::named_layouts::Pick, title: &str, detail: Option<String>) -> Entry {
        Entry { choice: Choice::Layout(pick), title: title.to_string(), detail, keywords: String::new(), urgent: false, tint: None, show: Show::Nothing, copy: None, logo: None }
    }

    /// A row of the page of `Compare with...`: a pane of another tab, as the strip names it, and quietly the tab it is in (`detail`), or the row that puts the two panes back. The words are the names only.
    pub fn compare(pick: crate::compare::Pick, title: &str, detail: Option<String>) -> Entry {
        Entry { choice: Choice::Compare(pick), title: title.to_string(), detail, keywords: String::new(), urgent: false, tint: None, show: Show::Nothing, copy: None, logo: None }
    }

    /// A session of an agent that can be gone back to: what it was called, and a quiet line of whose it is, where, and how long ago.
    pub fn session(past: &crate::sessions::Past, title: &str, project: &str, ago: &str) -> Entry {
        Entry {
            choice: Choice::Session(past.clone()),
            title: title.to_string(),
            detail: Some(format!("{} \u{b7} {project} \u{b7} {ago}", past.product.name())),
            // The old words (chat, conversation) stay in the list so that a person who types them finds the row; they are never shown. The list is a
            // plain run of search words now (the names are put after it), which the words lint does not read as text, so it needs no mark.
            keywords: format!("{} {} {project} {}", found_by(tr_const!("session resume thread chat conversation")), past.product.key(), past.cwd.display()),
            urgent: false,
            tint: None,
            show: Show::Nothing,
            copy: past.product.resume(&past.id),
            logo: None,
        }
    }

    /// A message of a Thread that says the words: the sentence, with the words lit, and quietly after it whose it is (what you said, else
    /// the agent that said it is the mark of the row), how long ago, the project and the name of the Thread. The name is last because a
    /// row that is narrow cuts the quiet line at its end, and what is cut is then the name, which the sentence has half said already. `project` is what the project of the Thread is
    /// called where it is drawn (`Config::project_label`).
    pub fn words(hit: &crate::session_index::Hit, now: SystemTime, project: &str) -> Entry {
        // When the MESSAGE was said, where its line says: the time that the Thread was last written to is no time of the message, and a message that has no time of its own says that it has none.
        let ago = match hit.said_at.and_then(crate::asked::time_of_secs) {
            Some(at) => crate::elapsed::ago_at(now, at),
            None => tr!("time unknown").to_string(),
        };
        let cut = crate::graphemes::head(hit.title.trim(), WORDS_TITLE);
        let thread = if cut.len() < hit.title.trim().len() { format!("{cut}\u{2026}") } else { cut.to_string() };
        let said = if hit.who == crate::session_index::Who::You { format!("{} \u{b7} ", tr!("You")) } else { String::new() };
        Entry {
            choice: Choice::Words(Box::new(hit.clone())),
            title: hit.sentence.clone(),
            detail: Some(format!("{said}{ago} \u{b7} {project} \u{b7} {thread}")),
            keywords: String::new(),
            urgent: false,
            tint: None,
            show: Show::Nothing,
            copy: Some(hit.sentence.clone()),
            logo: None,
        }
    }

    /// The note that the person wrote on a session (`session_notes`), said first in the quiet line of its row, where it is the thing they will
    /// know it by, and found by its words. A row with no note is as it was, except that the line says the start of the note and how long ago
    /// where it said whose the session is and where: that line keeps the right edge of the row, and the palette is told the width of its
    /// longest title, not of the window, so in a narrow window a whole note would leave the title no room. What was left out of the line is
    /// still searched, and so is the whole note.
    pub fn with_note(mut self, note: Option<&str>) -> Entry {
        if let Some(note) = note.map(str::trim).filter(|note| !note.is_empty()) {
            let start = crate::graphemes::head(note, NOTE_SAID);
            let said = if start.len() < note.len() { format!("{start}\u{2026}") } else { note.to_string() };
            self.detail = Some(match self.detail.take() {
                Some(facts) => match facts.rsplit_once(" \u{b7} ") {
                    Some((whose, ago)) => {
                        self.keywords.push(' ');
                        self.keywords.push_str(whose);
                        format!("{said} \u{b7} {ago}")
                    }
                    None => format!("{said} \u{b7} {facts}"),
                },
                None => said,
            });
            self.keywords.push(' ');
            self.keywords.push_str(note);
        }
        self
    }

    /// A file of the project: its name, and the folders it is in, quietly. `dir` is empty for a file in the root.
    pub fn file(path: &Path, dir: &str) -> Entry {
        let name = path.file_name().map_or_else(|| path.display().to_string(), |name| name.to_string_lossy().into_owned());
        let logo = crate::files_list::icon_of(&name, false, false);
        Entry {
            choice: Choice::File(path.to_path_buf()),
            title: name,
            detail: (!dir.is_empty()).then(|| dir.to_string()),
            keywords: String::new(),
            urgent: false,
            tint: None,
            show: Show::Nothing,
            copy: Some(path.display().to_string()),
            logo: Some(logo),
        }
    }

    /// A file that the look into the text of the files found, as the head of its lines (b1620): its name, and quietly the folders it is in; at
    /// the right of its row how many of its lines say the words (`count`, those that are shown and those that are not). Picking it opens
    /// the file at the first of them.
    pub fn text_file(path: &Path, dir: &str, first: usize, count: usize) -> Entry {
        let mut entry = Entry::file(path, dir);
        entry.choice = Choice::Text { path: path.to_path_buf(), line: first, head: true };
        entry.show = Show::Value(tr_n!(count, "{n} line", "{n} lines"));
        entry
    }

    /// A line of a file that says the words: the line as the file has it (the words lit by the row's marks), and its number at the right of the
    /// row. ⇧↵ copies the line.
    pub fn text_line(path: &Path, number: usize, text: &str) -> Entry {
        Entry {
            choice: Choice::Text { path: path.to_path_buf(), line: number, head: false },
            title: text.to_string(),
            detail: None,
            keywords: String::new(),
            urgent: false,
            tint: None,
            show: Show::Value(number.to_string()),
            copy: Some(text.to_string()),
            logo: None,
        }
    }

    /// The end of a list of files that say the words, when the look stopped before it had read every file (thirty files, or four seconds) or the list has
    /// no room for the files that are left: how many files it has, that there may be more, and what to do about it (b2656). It is a row that says so and picks
    /// nothing: the list is already narrowed to the text of the files, and the words are what narrows it more.
    pub fn text_more(files: usize) -> Entry {
        Entry {
            choice: Choice::More { narrow: Narrow::Text, count: files },
            title: tr_n!(files, "{n} file so far", "{n} files so far"),
            detail: Some(tr!("Type more to narrow it").to_string()),
            keywords: String::new(),
            urgent: false,
            tint: None,
            show: Show::Nothing,
            copy: None,
            logo: None,
        }
    }

    /// The rest of a group that was cut: choosing it narrows the list to that kind of thing.
    pub fn more(kind: Kind, count: usize) -> Entry {
        let narrow = kind.narrow();
        Entry {
            choice: Choice::More { narrow, count },
            title: goto::more_title(kind, count),
            detail: narrow.prefix().map(|prefix| prefix.to_string()),
            keywords: String::new(),
            urgent: false,
            tint: None,
            show: Show::Nothing,
            copy: None,
            logo: None,
        }
    }

    /// A prefix, as the help lists them: what it narrows to, and what for.
    pub fn prefix(narrow: Narrow) -> Entry {
        Entry {
            choice: Choice::Prefix(narrow),
            title: narrow.name().to_string(),
            detail: Some(narrow.about().to_string()),
            keywords: String::new(),
            urgent: false,
            tint: None,
            show: Show::Nothing,
            copy: None,
            logo: None,
        }
    }

    /// Words it is also found by.
    pub fn knowing(mut self, words: &str) -> Entry {
        self.keywords.push(' ');
        self.keywords.push_str(words);
        self
    }

    /// `knowing`, for a list of English words that a table gives in the language of the window too (`tr_const!` where the list is written, `search_words::found_by`).
    pub fn knowing_by(self, english: &'static str) -> Entry {
        let words = found_by(english);
        self.knowing(&words)
    }

    /// What ⇧↵ copies.
    pub fn copying(mut self, text: &str) -> Entry {
        self.copy = Some(text.to_string());
        self
    }

    /// It wears a picture of its own, where its kind's is not the one that says what it is: a Thread's tab wears its agent's mark (b720).
    pub fn marked(mut self, logo: &'static str) -> Entry {
        self.logo = Some(logo);
        self
    }

    /// It asks something of the user.
    pub fn asking(mut self) -> Entry {
        self.urgent = true;
        self
    }

    /// It has a colour: the one of the project it belongs to.
    pub fn tinted(mut self, rgb: u32) -> Entry {
        self.tint = Some(rgb);
        self
    }

    /// Its row tells how the agent in it stands: the sign of what it is doing and for how long.
    pub fn standing(self, standing: Standing) -> Entry {
        self.showing(Show::Standing(standing))
    }

    /// Its row tells what its mode is now, or what it is set to.
    pub fn showing(mut self, show: Show) -> Entry {
        self.show = show;
        self
    }

    /// A tab that was closed, to be brought back: what it said of itself, and where it was and what bringing it back does.
    pub fn closed(index: usize, title: &str, detail: &str) -> Entry {
        Entry {
            choice: Choice::Closed(index),
            title: title.to_string(),
            detail: Some(detail.to_string()),
            keywords: found_by(tr_const!("reopen closed tab restore undo")),
            urgent: false,
            tint: None,
            show: Show::Nothing,
            copy: None,
            logo: None,
        }
    }

    /// A schedule of the config, to be run now: what it is called, when it comes, and whether it is off.
    /// A command whose key is to be changed: its own title and words, and the key it has now at the right.
    pub fn rebind(command: Command) -> Entry {
        Entry {
            choice: Choice::Rebind(command),
            title: command.label().to_string(),
            detail: None,
            keywords: found_by(command.keywords()),
            urgent: false,
            tint: None,
            show: Show::Nothing,
            copy: None,
            logo: None,
        }
    }

    /// A key mode of the config file: found among the commands as `Key mode: NAME`, with how many keys it has and how it ends under it. It has no
    /// text to copy.
    pub fn key_mode(name: &str, keys: usize, ending: &str) -> Entry {
        Entry {
            choice: Choice::KeyMode(name.to_string()),
            title: tr_f!("Key mode: {name}", name = name),
            detail: Some(format!("{}. {ending}", tr_n!(keys, "{n} key", "{n} keys"))),
            keywords: format!("{} {name}", found_by(tr_const!("key mode keys vim tmux overlay temporary turn on"))),
            urgent: false,
            tint: None,
            show: Show::Nothing,
            copy: None,
            logo: None,
        }
    }

    /// A session that runs, in the list of `Join a session...`: the session's own name, and a quiet line of whose it is, whether it works or waits for the person, and how
    /// long ago it began (`workspace/card/join_words.rs` makes the words). A session that waits for the person is drawn as asking, and the list has those first (the caller
    /// sorts them). The agent's mark is the picture of the row, as for an earlier session; the folder is in the words that find it and not in the line.
    pub fn join(running: &crate::sessions::Running, title: &str, detail: &str, waiting: bool) -> Entry {
        Entry {
            choice: Choice::Join(Box::new(running.clone())),
            title: title.to_string(),
            detail: Some(detail.to_string()),
            keywords: format!("{} {} {}", found_by(tr_const!("join attach second screen running session")), running.product.key(), running.folder.display()),
            urgent: waiting,
            tint: None,
            show: Show::Nothing,
            copy: None,
            logo: None,
        }
    }

    pub fn schedule(name: &str, when: &str, off: bool) -> Entry {
        Entry {
            choice: Choice::Schedule(name.to_string()),
            title: name.to_string(),
            detail: Some(if off { tr_f!("{when} (off)", when = when) } else { when.to_string() }),
            keywords: found_by(tr_const!("run automation schedule now start job")),
            urgent: false,
            tint: None,
            show: Show::Nothing,
            copy: None,
            logo: None,
        }
    }

    /// A port forward of the Computer, to be closed (or, with `keep`, written in the settings): its two ports as the title, and how it stands and how it was made under it. A person finds it by its
    /// numbers, which are in the title, and by what they would say for closing or keeping a forward.
    pub fn forward(local: u16, title: &str, detail: &str, keep: bool) -> Entry {
        Entry {
            choice: Choice::Forward { local, keep },
            title: title.to_string(),
            detail: Some(detail.to_string()),
            keywords: found_by(if keep {
                tr_const!("keep save remember write settings port forward tunnel automatic")
            } else {
                tr_const!("close stop end port forward tunnel ssh localhost")
            }),
            urgent: false,
            tint: None,
            show: Show::Nothing,
            copy: None,
            logo: None,
        }
    }

    /// A folder of the list of `Go to folder...`: made as a folder of the list of `Insert recent path...` is (its name with a slash, the folder that holds it beneath, the whole path in the words and
    /// for Shift and Return to copy), and Return goes there.
    pub fn folder_to_go_to(path: &Path, holder: &str) -> Entry {
        Entry { choice: Choice::GoToFolder(path.to_path_buf()), ..Entry::recent_path(path, holder, true) }
    }

    /// A folder of the list of `Go to folder in new tab...`: made as a folder of the list of `Go to folder...` is, and Return opens a new tab in it.
    pub fn folder_to_open(path: &Path, holder: &str) -> Entry {
        Entry { choice: Choice::OpenFolder(path.to_path_buf()), ..Entry::recent_path(path, holder, true) }
    }

    /// A folder or a file of the list of `Insert recent path...`: a folder is its name with a slash, a file its name, and the second line is the folder that
    /// holds it (`~` for the home folder), so that two folders of one name are told apart. The whole path is what Return types and what Shift and Return copy,
    /// and it is in the words too, so that a part of the way finds the row. The root has no name of its own and is called by the slash.
    pub fn recent_path(path: &Path, holder: &str, is_folder: bool) -> Entry {
        let whole = path.display().to_string();
        let title = match path.file_name().map(|name| name.to_string_lossy().to_string()) {
            Some(name) if is_folder => format!("{name}/"),
            Some(name) => name,
            None => whole.clone(),
        };
        let logo = if is_folder { assets::FOLDER } else { crate::files_list::icon_of(&title, false, false) };
        Entry {
            choice: Choice::RecentPath(path.to_path_buf()),
            title,
            detail: Some(holder.to_string()),
            keywords: format!("{whole} {}", found_by(tr_const!("recent path folder directory file lately"))),
            urgent: false,
            tint: None,
            show: Show::Nothing,
            copy: Some(whole),
            logo: Some(logo),
        }
    }

    /// A folder of the list of `Go to recent folder...`: its name with a slash, and under it the folder that holds it (`~` for the home folder), as the list of
    /// `Insert recent path...` says it. The whole path is in the words, so that a part of the way finds the row, and it is what Shift and Return copy. Return goes there.
    pub fn recent_directory(path: &Path, holder: &str) -> Entry {
        let whole = path.display().to_string();
        let title = match path.file_name().map(|name| name.to_string_lossy().to_string()) {
            Some(name) => format!("{name}/"),
            None => whole.clone(),
        };
        Entry {
            choice: Choice::RecentDirectory(path.to_path_buf()),
            title,
            detail: Some(holder.to_string()),
            keywords: format!("{whole} {}", found_by(tr_const!("recent folder directory cd change go lately"))),
            urgent: false,
            tint: None,
            show: Show::Nothing,
            copy: Some(whole),
            logo: Some(assets::FOLDER),
        }
    }

    /// A link of the list of `Open a link on the screen...` (`links::screen`, b3628): the words as the screen has them, and under them where it goes when that is another thing (a link that a
    /// program marked with words of its own) or, for a file, the folder that holds it (`~` for the home folder). What Return does is what a Command-click on the link does, and Shift and Return
    /// copy the address, or the whole path of a file. The words are in what finds the row, with the address.
    pub fn screen_link(found: &crate::links::screen::Found, home: Option<&Path>) -> Entry {
        let (detail, logo, copy) = match &found.file {
            Some(file) => (Some(crate::recent_paths::shown_folder(&file.path, home)), crate::files_list::icon_of(&file.path.to_string_lossy(), false, false), file.path.display().to_string()),
            None => {
                let logo = if crate::links::apps::is_web(&found.uri) { assets::GLOBE } else { assets::LINK };
                ((found.shown != found.uri).then(|| found.uri.clone()), logo, found.uri.clone())
            }
        };
        Entry {
            choice: Choice::ScreenLink(found.clone()),
            title: found.shown.clone(),
            detail,
            keywords: format!("{} {}", found.uri, found_by(tr_const!("link links address url web path file screen"))),
            urgent: false,
            tint: None,
            show: Show::Nothing,
            copy: Some(copy),
            logo: Some(logo),
        }
    }

    /// A revision that a file can be shown at: what it is called, and what it is.
    pub fn revision(path: &Path, revision: &crate::gitops::Revision) -> Entry {
        Entry {
            choice: Choice::Revision { path: path.to_path_buf(), rev: revision.rev.clone() },
            title: revision.name.clone(),
            detail: Some(revision.detail.clone()),
            keywords: found_by(tr_const!("revision commit version history older previous earlier view file show git")),
            urgent: false,
            tint: None,
            show: Show::Nothing,
            copy: None,
            logo: None,
        }
    }

    pub fn tab(index: usize, heading: &str, folder: Option<&str>) -> Entry {
        Entry {
            choice: Choice::Tab(index),
            title: heading.to_string(),
            detail: folder.map(str::to_string),
            keywords: format!("{} {}", found_by(tr_const!("go to switch tab")), index + 1),
            urgent: false,
            tint: None,
            show: Show::Nothing,
            copy: None,
            logo: None,
        }
    }

    /// A pane of a tab that has several, to go to: the name it is called by, and under it the tab it is in and what it does.
    pub fn pane(pane: u32, name: &str, detail: Option<&str>) -> Entry {
        Entry {
            choice: Choice::Pane(pane),
            title: name.to_string(),
            detail: detail.map(str::to_string),
            keywords: found_by(tr_const!("go to switch pane split")),
            urgent: false,
            tint: None,
            show: Show::Nothing,
            copy: None,
            logo: None,
        }
    }
}

pub enum PaletteEvent {
    /// A row was picked. `alternate` is the second way of running it: for an agent, beside the current pane instead of in a tab of its
    /// own. `other` is for an agent that has two forms (a chat and its own screen): the one that is not the first.
    Run { choice: Choice, alternate: bool, other: bool },
    Dismiss,
    /// The chosen row is a scheme, and the window is to wear it while it is: nothing is kept until it is run.
    Preview(&'static str),
    /// A palette that asks for one line (see `Palette::asking`) was answered: `what` and `state` are what it was given, `text` is
    /// what was typed.
    Answer { what: &'static str, state: String, text: String },
    /// In the picker of looks, the person asked to delete the look of this id (⌘⌫ on its row, or the bin on it): it is a look of the folder of
    /// looks and never one of Cursio's own. The window asks once and does it (`workspace/look_delete.rs`).
    DeleteLook(&'static str),
    /// The list that a plugin's question offers was answered (`Palette::picking`): the rows taken, and the words typed in place of a row when the question allowed them.
    Replied(crate::plugin_proto::prompt::PromptAnswer),
    /// A key was set on a command where it stands in the list (`Palette::record_key`): what the file is to keep, what it kept, and the words that the line at the foot of the window says with Undo.
    Remap { now: crate::keymap::remap::Lines, before: crate::keymap::remap::Lines, words: String },
    /// The page was left by Esc, or by Backspace in an empty field, and the page it was opened from is to be in front again as it was left (`Workspace::palette_back`). A palette that was opened on its own is
    /// put away by Esc and says `Dismiss`; this is said only by one that has a page under it (`Palette::set_returns`).
    Back,
    /// In the list of recent paths, the person asked to take the path of this row out of those that were put into a pane before (⌘⌫ on its row): the window forgets it
    /// (`workspace/recent_path_list.rs`).
    ForgetPath(PathBuf),
    /// `⇧↵` on a row put what the row stands for on the clipboard (`Palette::copy`): the window says that it was copied, and `Dismiss` follows, as the palette goes.
    Copied,
    /// The files of the project could not be read, and `Try again` on the sentence that says so was pressed: the window forgets what it was told of that and reads them once more
    /// (`Workspace::files_try_again`).
    FilesAgain,
}

impl EventEmitter<PaletteEvent> for Palette {}

/// What a palette that asks for one line is asking, and what it carries to the answer.
pub struct Ask {
    /// Which question it is: the window knows what to do with the answer by it.
    pub what: &'static str,
    /// What the window wants back with the answer (it keeps nothing of its own between one question and the next).
    pub state: String,
    /// What is said in the place of the list: what is asked, and what the keys do.
    pub hint: String,
    /// What is in the line to begin with.
    pub preset: String,
}

/// What a palette that lists the commands that were run before says and uses.
struct Past {
    /// What is said when there is nothing to list, and why.
    nothing: String,
    /// The font the commands are written in.
    mono: SharedString,
}

/// How far the reading of the files of the project has come, as the one search is told of it. `Sources::files` holds all of them only when this is `Whole`: while they are `Reading` it is what is
/// known so far (and may be empty), and when they could not be read (`Failed`, with what was said) it is what was known before. Words that nothing in a list that is not whole goes with are
/// not an answer, so they are told as one of those two and not as "nothing matches".
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum FilesRead {
    #[default]
    Whole,
    Reading,
    Failed(String),
}

impl FilesRead {
    pub fn is_whole(&self) -> bool {
        matches!(self, FilesRead::Whole)
    }

    /// The line under what is said of files that are not all read: why, when they could not be; and, with nothing typed, that a name may be typed among those that are known.
    fn said_under(&self, typed: bool) -> Option<String> {
        match self {
            FilesRead::Whole => None,
            FilesRead::Reading if typed => None,
            FilesRead::Reading => Some(tr!("Type part of a name").to_string()),
            FilesRead::Failed(why) => Some(controls::reason_line(why)),
        }
    }
}

/// What the one search looks through besides the entries it is given: more than is worth making into entries.
#[derive(Clone, Default)]
pub struct Sources {
    /// The files of the project, by their paths from its root; and the root.
    pub files: Arc<Vec<String>>,
    pub root: Option<PathBuf>,
    /// How far the reading of `files` has come.
    pub files_read: FilesRead,
    /// What is said in place of the files: why there are none when there are none, and, while the list is not whole (`files_read`), that it is being read or that it did not come.
    pub no_files: String,
    /// The commands that were run in the shell, newest first; and why there are none, when there are none.
    pub history: Arc<Vec<String>>,
    pub no_history: String,
    /// The words that were said in the Threads, as the index of them has them (see `session_index`): none until it has been read, or
    /// when the search of words is off; and why there is none, when there is none.
    pub words: Option<Arc<crate::session_index::Index>>,
    pub no_words: String,
    /// Where the words typed after `%` are looked for in the text of the files (b1620): the project of the pane in front and, when it is on
    /// another computer, the connection to it. None when the pane is in no project (`no_files` says why).
    pub text_in: Option<TextIn>,
    /// What the projects that were given a name or a logo are called where they are drawn, by their folders (`Config::project_label`); a project that was given neither is not here and
    /// is its folder's name (`project_name`).
    pub labels: Arc<Vec<(PathBuf, String)>>,
    /// What each assistant is called now, by its id: a Thread found in the folder that Cursio made for one assistant alone is said to be of the assistant by this name, found by the id that stands in the
    /// folder's path (`assistants::store::owner_of_home`), and not by the last part of the path, which is the name the assistant had when the folder was made (`project_name`).
    pub homes: Arc<Vec<(String, String)>>,
    /// The ids of the sessions whose whole talk a tab of the window has, because the Thread was continued there with another agent: what was said in them is not found again as a Thread
    /// of its own while that tab is open (`Workspace::sessions_carried`).
    pub carried: Arc<Vec<String>>,
    /// What is said while the files or the Threads are still being read and nothing that is typed is found yet (`no_files` or `no_words`, as they say it); empty when no read is going on. The rows that the
    /// read will bring are not there yet, and that is no sign that nothing matches.
    pub reading: String,
    /// What this window may look through of the words of the Threads: the accounts that are in use, the projects that are listed and which Threads the person put away (`session_index::Scope`).
    /// None where no window says it: nothing is left out.
    pub scope: Option<Arc<crate::session_index::Scope>>,
    /// What the chips under the field narrow the words of the Threads to. The palette's own: it is kept when the window gives it new sources (`Palette::set_sources`).
    pub narrowing: crate::session_index::Narrowing,
    /// What the rows said while they were made, for what is drawn under them (`Looked`). The palette's own as well.
    pub looked: Looked,
    /// What the words typed after `=` are looked for in: the tasks that assistants gave to other agents, with the rights each of them has now (`task_find`). None where the window has no such door.
    pub tasks: Option<Arc<dyn crate::task_find::port::Tasks>>,
}

/// What the look through the words of the Threads found out while the rows were made, for what is drawn beside them: what the chips can be turned to (`Facets`), and the strip of the row that is lit
/// (`near::Made`). It is written as the rows are made, which a function that is given the sources only to read cannot do to them, so it is a cell that the clones share.
#[derive(Clone, Default)]
pub struct Looked {
    facets: Arc<std::sync::Mutex<crate::session_index::Facets>>,
    near: Arc<std::sync::Mutex<Option<near::Made>>>,
}

impl Looked {
    /// What the last look through the words offered to choose from.
    fn facets(&self) -> crate::session_index::Facets {
        self.facets.lock().map(|facets| facets.clone()).unwrap_or_default()
    }

    fn found(&self, facets: &crate::session_index::Facets) {
        if let Ok(mut kept) = self.facets.lock() {
            kept.clone_from(facets);
        }
    }
}

impl Sources {
    /// What the project at `folder` is called in a row of the palette: the words that were given it, else the name of its folder, and for the folder that was made for a Thread with no project, which
    /// keeps its date and id on the disk, the two words that its chip and its tab say (`thread_scratch::display_name`), and for the folder that was made for one assistant alone the name that assistant has now.
    pub fn project_name(&self, folder: &Path) -> String {
        match self.labels.iter().find(|(root, _)| crate::os_fs::same_place(root, folder)) {
            Some((_, label)) => label.clone(),
            None => self.home_name(folder).or_else(|| crate::thread_scratch::display_name(folder)).unwrap_or_else(|| crate::projects::name_of(folder)),
        }
    }

    /// What the assistant whose folder of its own is `folder` is called now: none for any other folder, and for one whose assistant the window does not know (it was let go), which is called by what the disk says.
    fn home_name(&self, folder: &Path) -> Option<String> {
        let id = crate::assistants::store::owner_of_home(folder.to_str()?)?;
        self.homes.iter().find(|(have, _)| have == id.as_str()).map(|(_, name)| name.clone())
    }
}

/// What the window gives the one search to begin with.
pub struct Go {
    pub entries: Vec<Entry>,
    pub sources: Sources,
    /// What was picked lately, by `Choice::key`, the latest first.
    pub recent: Vec<String>,
    /// What is typed from the start: a prefix, when it is opened narrowed.
    pub query: String,
    /// The face the commands are written in.
    pub mono: SharedString,
}

/// What the palette that is the one search has besides its entries.
struct One {
    sources: Sources,
    recent: Vec<String>,
}

pub struct Palette {
    field: Entity<Field>,
    entries: Vec<Entry>,
    rows: Vec<Row>,
    selected: usize,
    /// A key or the pointer has put the light on a row since what was typed last changed the rows. Rows that come late (the sessions, the files) keep the light where a hand put it, and
    /// take it to the best row where none did: a light that nobody moved is the list's own and stays on its first row, whatever comes above the row it had.
    by_hand: bool,
    /// The message that a hand chose has gone from the rows that were made again (the Threads were read again and it is not among them, or its Thread has no file any more), and the light went to
    /// another row of its own accord: Return is the pick of the message that was chosen and not of that row (`run_lit`). Let go of when a key, the pointer or what is typed moves the light, and when
    /// the message is among the rows again.
    lost: Option<Choice>,
    /// The list that draws the rows that are in sight, and scrolls them.
    list: Entity<Rows>,
    /// The rows are to be made again from `rows`, and the list is to be taken to the row that is chosen,
    /// the next time it is drawn.
    remake: bool,
    reveal: bool,
    theme: Theme,
    /// Set when the entries are the commands that were run before.
    past: Option<Past>,
    /// Set when the entries are the projects: what is said when there are none.
    note: Option<String>,
    /// Set when the palette is not a list at all but a line that is asked for: Enter answers it.
    ask: Option<(&'static str, String)>,
    name_action: bool,
    /// Set when the entries are the tabs, and nothing else.
    tabs: bool,
    /// Set when the entries are the prompts of the library.
    prompts: bool,
    /// Set when the entries are the schemes of colour: which one the window is in, to be ticked.
    themes: Option<&'static str>,
    /// Set when the picker of looks is the picker of a side of the pair (`themes_for`): which side its pick is the look of. The window reads it when a look is
    /// picked, to write that side (`theme_light` or `theme_dark`) and not the look of the window.
    side: Option<crate::theme::Appearance>,
    /// Set when this is the one search: the prefixes narrow it, and it looks through more than its entries.
    one: Option<One>,
    /// The look into the text of the files that was asked for last for the words after `%`, and what came of it (`text_look`).
    look: Option<text_look::Look>,
    /// The look through the tasks that was asked for what stands after `=`, and what it came back with (`task_look`).
    tasks_look: Option<task_look::Look>,
    /// What the list is narrowed to by the prefix that is typed.
    narrow: Narrow,
    /// What the list offers when it has nothing at all to list (`with_way`).
    way: Option<EmptyWay>,
    /// Where each row of the list ends, counted from the top of its rows with the headings that stand among them (`row_stops`): the list is cut at one of these, so that it ends on a whole row.
    stops: Vec<f32>,
    /// How tall the list is now, and the glide it is on to the height the rows ask for (`glide`).
    glide: Glide,
    /// The character that the search was narrowed by (`>`, `@`, `#`, `/`, `!`, `"` or `%`, and `?` while nothing follows it), taken out of the field as soon as it was typed: the chip
    /// at the left of the field says the mode, and the field holds only the words, so that the mode is said once. It is still the first character of what is searched for
    /// (`query`) and of what a script reads back (`describe`, `typed`); Backspace in an empty field takes it off (`mode_left`).
    prefix: Option<char>,
    /// What the field says while it is empty and no mode is shown.
    placeholder: SharedString,
    /// What the rows of some agents say when the pointer rests on them (`with_tips`).
    tips: Vec<RowTip>,
    /// Set when the entries are the two interface styles (`Palette::styles`): the one worn is ticked by its row's own `Show::On`.
    styles: bool,
    /// Set when the entries are the list that a plugin's question offers (`Palette::picking`): what is ticked and what is answered.
    picking: Option<plugin_pick::Picking>,
    /// Set when the entries are the values of one setting (`Palette::values`).
    listing: Option<Listing>,
    /// Set when the entries are the tabs by when they were in front (`Palette::switcher`, b3647): a key that is held while it is open walks it and the row it
    /// is on is taken when the key is let go of (`Workspace::on_recent_tabs_modifiers`).
    switcher: bool,
    /// Set when the entries are the recent paths (`Palette::recent_paths`, b3651): Control-R goes to the next row and Control-Shift-R to the previous one, as Cursor's recent files picker has it.
    /// Only while this list is open: in a pane Control-R is the shell's.
    recent_path_list: bool,
    /// Set when the list of recent paths browses (`Palette::browsing`, `path_page.rs`): what a typed path names, and the paths that were put into a pane before.
    paths: Option<PathPage>,
    /// Set when the entries are the other tabs of the window, to move a pane to (`Palette::move_pane_to_tab`, `typed_rows.rs`): the pane, and whether a name typed may make a new tab for it.
    pane_to_tab: Option<typed_rows::PaneToTab>,
    /// Set when the entries are the layouts of a project or the panes of the other tabs to compare (`Palette::layouts`, `Palette::compare_with`, `layout_rows.rs`).
    layouts: Option<layout_rows::Page>,
    /// Set while a key is recorded for a command of the list, in place (`record_key`).
    key_recording: Option<key_recorder::Recording>,
    /// Set when this page was opened from another one that stays under it (`Workspace::stack_page`): Esc, and Backspace in an empty field, go back to that one and leave this.
    returns: bool,
    /// Where the keyboard was when this page was made, before its field took it: what the window gives it back to when the search is put away with no pick (`Workspace::dismiss_palette`).
    came_from: Option<FocusHandle>,
    /// How the tabs of the window hang together, for a page that lists them as a tree (`Shape`).
    shape: Shape,
    /// What is folded in that tree; it is kept by the key of a thing, so that it stands while the rows are made again (`tree::Folds`).
    folds: tree::Folds,
    /// Set when this page is the navigator of the panes (`Palette::navigator`): it lists the tree whatever is typed, and opens down to the panes.
    navigator: bool,
    /// For each row of `rows` that a tree made: what it hangs from and how its lines run (`tree::Treed`). Empty where the page is a plain list.
    treed: Vec<tree::Treed>,
    /// The row of the best match of the words typed in a tree: the rows come in the order of the tree and not of the match, so the light goes there.
    best: Option<usize>,
    /// Set while this page is a card that came up by itself over what the person was doing (a plugin's question, `came_up_by_itself`): whether the keyboard was used in it since, by a key that
    /// reached it or a click. A Return answers it, and a Tab takes the row that is lit, only then (`controls::card_keys`). None for a page that the person opened.
    card_used: Option<bool>,
    _subscription: Subscription,
    /// What hears the Tab key before any key binding does (`tab_taken`): it lives as long as the palette.
    _tab: Subscription,
}

/// What a page of the values of one setting, or of the keys of the window, is: what a script's `describe` calls it, the name that the field wears on its chip, and the heading that each
/// of its entries stands under while nothing is typed (the page of the keys has them, the page of values has none).
struct Listing {
    kind: &'static str,
    chip: &'static str,
    groups: Vec<&'static str>,
}

/// What a list that has nothing at all in it offers to do: a line that says what the thing is, and a button, known to scripts as `name`,
/// that picks `choice` as its row would have been picked. (A list that has rows, and a query that matches none of them, has no button.)
#[derive(Clone, Debug)]
struct EmptyWay {
    name: &'static str,
    label: &'static str,
    hint: &'static str,
    choice: Choice,
}

/// What the pointer resting on the row of an agent says: a title and a line more, as every tooltip of the window has. The agent is told
/// by the command that starts it, which is what tells one row of agents from another (two may have the one name).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RowTip {
    pub command: String,
    pub label: String,
    pub body: String,
}

/// An entry that matches the query: its place among the entries, and which characters of its title matched, to be shown.
#[derive(Clone, Debug)]
struct Hit {
    entry: usize,
    matched: Vec<usize>,
}

/// A row of the list: what it is, which letters of its title and of its second line are what was typed, and the heading of the
/// group it stands in.
#[derive(Clone, Debug)]
struct Row {
    entry: Entry,
    matched: Vec<usize>,
    matched_detail: Vec<usize>,
    /// Empty when the list is not in groups.
    group: &'static str,
    /// It stands at the foot of the page, under the rows that scroll, whatever is typed (`pin_rows`).
    pinned: bool,
}

impl Row {
    fn plain(entry: Entry) -> Row {
        Row { entry, matched: Vec::new(), matched_detail: Vec::new(), group: "", pinned: false }
    }

    fn grouped(entry: Entry, group: &'static str) -> Row {
        Row { group, ..Row::plain(entry) }
    }
}

impl Palette {
    /// The one search: what can be gone to, started or done, in one list. It looks through `go.sources` as well, and narrows to a
    /// kind of thing by the first character typed (see `goto::split`).
    pub fn new(go: Go, theme: Theme, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let Go { entries, sources, recent, query, mono } = go;
        let mut palette =
            Self::build(entries, tr!("Search"), None, None, theme, window, cx);
        palette.one = Some(One { sources, recent });
        palette.list.update(cx, |rows, _| rows.mono = Some(mono));
        if !query.is_empty() {
            let (mark, words) = palette.mode_split(&query);
            palette.show_mode(mark, window, cx);
            palette.field.update(cx, |field, cx| field.preset(words, window, cx));
        }
        // Opened on `%` and words, the files are looked through for them at once.
        palette.look_in_text(cx);
        palette.look_in_tasks(cx);
        palette.rank_with(&query);
        palette
    }

    /// A palette of the projects that were worked in lately, the latest
    /// first. `nothing` is what is said when there are none.
    pub fn projects(entries: Vec<Entry>, nothing: String, theme: Theme, window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self::build(entries, tr!("Go to a project"), None, Some(nothing), theme, window, cx)
    }

    /// A palette of the prompts of the library, by name. `nothing` is what is said when there are none, and why.
    pub fn prompts(entries: Vec<Entry>, nothing: String, theme: Theme, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut palette = Self::build(entries, tr!("Insert a prompt"), None, Some(nothing), theme, window, cx);
        palette.prompts = true;
        palette
    }

    /// A palette of the commands whose keys can be changed, to pick the one to record a key for. `nothing` is what is said when there are none.
    pub fn rebinding(entries: Vec<Entry>, nothing: String, theme: Theme, window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self::build(entries, tr!("Change the key of\u{2026}"), None, Some(nothing), theme, window, cx)
    }

    /// A line that is asked for, in the place of a list: what is said (`ask.hint`) is where the rows would be, Enter answers
    /// (`PaletteEvent::Answer`) and Esc leaves it.
    pub fn asking(ask: Ask, theme: Theme, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut palette = Self::build(Vec::new(), tr!("Type it, then Enter"), None, Some(ask.hint), theme, window, cx);
        palette.ask = Some((ask.what, ask.state));
        if !ask.preset.is_empty() {
            palette.field.update(cx, |field, cx| field.preset(&ask.preset, window, cx));
            palette.field.update(cx, |field, cx| field.select_all(window, cx));
        }
        palette
    }

    /// A naming field can be answered by mouse as well as by Return.
    pub fn asking_name(ask: Ask, theme: Theme, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut palette = Self::asking(ask, theme, window, cx);
        palette.name_action = true;
        palette
    }

    /// What the field says while it is empty, in place of the words of its kind of palette: a plugin's question puts its own words there.
    pub fn say_placeholder(&mut self, text: impl Into<SharedString>, window: &mut Window, cx: &mut Context<Self>) {
        self.placeholder = text.into();
        let words = if self.prefix.is_some() { SharedString::default() } else { self.placeholder.clone() };
        self.field.update(cx, |field, cx| field.set_placeholder(words, window, cx));
    }

    /// A palette of the tabs, and nothing else: a way to go to one by its name.
    pub fn tabs(entries: Vec<Entry>, theme: Theme, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut palette = Self::build(entries, tr!("Go to a tab"), None, None, theme, window, cx);
        palette.tabs = true;
        palette
    }

    /// A palette of the tabs by when they were in front, the one in front first (b3647, b3648): the entries come in that order, the row that is lit is the
    /// one before the tab in front, or the last row where `last` is set (the oldest first), and a key that was held to open it walks it
    /// (`walk`) and takes the lit row when it is let go of (`accept`).
    pub fn switcher(entries: Vec<Entry>, last: bool, theme: Theme, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut palette = Self::build(entries, tr!("Go to a tab"), None, None, theme, window, cx);
        palette.tabs = true;
        palette.switcher = true;
        let end = palette.rows.len().saturating_sub(1);
        palette.selected = if last { end } else { 1.min(end) };
        palette.keep_selected_in_view();
        palette
    }

    /// A palette of the tabs that were closed lately, the latest first, to bring one back.
    pub fn closed(entries: Vec<Entry>, theme: Theme, window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self::build(entries, tr!("Reopen a closed tab"), None, None, theme, window, cx)
    }

    /// A palette of the schedules of the config, to run one now. `nothing` is what is said when there are none.
    pub fn schedules(entries: Vec<Entry>, nothing: String, theme: Theme, window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self::build(entries, tr!("Run an automation"), None, Some(nothing), theme, window, cx)
    }

    /// A palette of the port forwards of the Computer: those that are open, to close one, or with `keep` those that were made on demand, to write one in the settings. `nothing` is what is said when there are none.
    pub fn forwards(entries: Vec<Entry>, keep: bool, nothing: String, theme: Theme, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let title = if keep { tr!("Keep a port forward") } else { tr!("Close a port forward") };
        Self::build(entries, title, None, Some(nothing), theme, window, cx)
    }

    /// A palette of the sessions that run right now, to open the agent's own screen on one in a new pane (`Join a session...`). `nothing` is what is said when there are
    /// none, and why.
    pub fn joins(entries: Vec<Entry>, nothing: String, theme: Theme, window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self::build(entries, tr!("Join a session that runs"), None, Some(nothing), theme, window, cx)
    }

    /// A palette of the revisions that a file can be shown at (`HEAD`, the branch the project grows from, the last commits that touched it), to pick one.
    /// `nothing` is what is said when there are none.
    pub fn revisions(entries: Vec<Entry>, nothing: String, theme: Theme, window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self::build(entries, tr!("Show the file at"), None, Some(nothing), theme, window, cx)
    }

    /// A palette of the agents that can be chatted with, the ones that are ready first, to start a chat with one.
    pub fn chat_agents(entries: Vec<Entry>, nothing: String, theme: Theme, window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self::build(entries, tr!("New Thread with\u{2026}"), None, Some(nothing), theme, window, cx)
    }

    /// A palette of the assistants in use, to open the Thread of one (`Talk to assistant...`). `nothing` is what is said when there are none.
    pub fn assistants(entries: Vec<Entry>, nothing: String, theme: Theme, window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self::build(entries, tr!("Talk to a bot"), None, Some(nothing), theme, window, cx)
    }

    /// A palette of the computers that a Thread can be started on, to pick one (`New Thread on computer...`, b3539). `nothing` is what is said when there are none, and why.
    pub fn thread_hosts(entries: Vec<Entry>, nothing: String, theme: Theme, window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self::build(entries, tr!("Start a Thread on"), None, Some(nothing), theme, window, cx)
    }

    /// A palette of the projects of this Mac, in the order the list puts them in, to pick the one that a Thread of no project goes on in (`Continue in project...`). `nothing` is what is said when there
    /// is no project to go on in.
    pub fn continue_in_project(entries: Vec<Entry>, nothing: String, theme: Theme, window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self::build(entries, tr!("Continue a Thread in a project"), None, Some(nothing), theme, window, cx)
    }

    /// A palette of the folders and files that the last commands were about, newest first, to pick one to type into the pane. `nothing` is what is said when
    /// there are none, and why.
    pub fn recent_paths(entries: Vec<Entry>, nothing: String, theme: Theme, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut palette = Self::build(entries, tr!("Insert a recent path"), None, Some(nothing), theme, window, cx);
        palette.recent_path_list = true;
        palette
    }

    /// A palette of the folders that a shell may be taken to, newest first, to pick one to `cd` into in the pane that has the keyboard (`Go to folder...`). `nothing` is what is said when there are
    /// none, and why.
    pub fn folders_to_go_to(entries: Vec<Entry>, nothing: String, theme: Theme, window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self::build(entries, tr!("Go to a folder"), None, Some(nothing), theme, window, cx)
    }

    /// A palette of the folders that the panes are in and that the last commands were run in or named, newest first, which a path typed in its field is looked into for (`browsing_folders`): the one
    /// that is picked, or that the path names, is opened in a new tab (`Go to folder in new tab...`). `nothing` is what is said when there are none, and why.
    pub fn folders_by_path(entries: Vec<Entry>, nothing: String, theme: Theme, window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self::build(entries, tr!("Go to a folder in a new tab"), None, Some(nothing), theme, window, cx)
    }

    /// A palette of the projects of this window, in the order the list puts their headings in, to pick the one that the tab (and the tabs chosen with it) is moved to (`Move tab to project...`, b4266).
    /// `nothing` is what is said when there is no other project to go to.
    pub fn move_to_project(entries: Vec<Entry>, nothing: String, theme: Theme, window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self::build(entries, tr!("Move tab to a project"), None, Some(nothing), theme, window, cx)
    }

    /// A palette of the folders that the panes are in and that the last commands were run in or named, newest first, to pick one for the pane to go to. `nothing` is what is said
    /// when there are none, and why.
    pub fn recent_directories(entries: Vec<Entry>, nothing: String, theme: Theme, window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self::build(entries, tr!("Go to a recent folder"), None, Some(nothing), theme, window, cx)
    }

    /// A palette of the links that the screen of the Terminal in front shows, the one nearest the foot of the screen first, to pick one to open. `nothing` is what is said when the screen has
    /// none.
    pub fn screen_links(entries: Vec<Entry>, nothing: String, theme: Theme, window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self::build(entries, tr!("Open a link on the screen"), None, Some(nothing), theme, window, cx)
    }

    /// The rows of these agents say something more when the pointer rests on them: how much of its plan an agent has left.
    pub fn with_tips(mut self, tips: Vec<RowTip>) -> Self {
        self.tips = tips;
        self
    }

    /// When the list has nothing at all in it (not when what was typed matches none of its rows), it says `hint` under its sentence and
    /// has a button, `label`, that picks `choice` as a row would: the one thing to do from an empty place.
    pub fn with_way(mut self, name: &'static str, label: &'static str, hint: &'static str, choice: Choice) -> Self {
        self.way = Some(EmptyWay { name, label, hint, choice });
        self
    }

    /// A palette of the schemes of colour, on the one that is in use. Moving to a row says so in
    /// `PaletteEvent::Preview`, so that the window can wear the scheme before it is chosen.
    pub fn themes(entries: Vec<Entry>, current: &'static str, theme: Theme, window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self::themes_in(entries, current, None, theme, window, cx)
    }

    /// The same list of looks, for one side of the pair (b3360): `current` is the look that side has now, ticked and chosen; its field says which side it is, and
    /// the pick of a row is that side's (`side`), not the look of the window.
    pub fn themes_for(entries: Vec<Entry>, current: &'static str, side: crate::theme::Appearance, theme: Theme, window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self::themes_in(entries, current, Some(side), theme, window, cx)
    }

    fn themes_in(entries: Vec<Entry>, current: &'static str, side: Option<crate::theme::Appearance>, theme: Theme, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let placeholder = match side {
            None => tr!("Select theme\u{2026}"),
            Some(crate::theme::Appearance::Light) => tr!("Select light theme\u{2026}"),
            Some(crate::theme::Appearance::Dark) => tr!("Select dark theme\u{2026}"),
        };
        let mut palette = Self::build(entries, placeholder, None, None, theme, window, cx);
        palette.themes = Some(current);
        palette.side = side;
        if let Some(at) = palette.rows.iter().position(|row| row.entry.choice == Choice::Scheme(current)) {
            palette.selected = at;
        }
        palette
    }

    /// Which side of the pair this picker of looks picks for (`themes_for`); none for the picker of the look of the window.
    pub fn side(&self) -> Option<crate::theme::Appearance> {
        self.side
    }

    /// A palette of the two interface styles, on the one that is worn: a page of two names, the one in use ticked. Picking one is
    /// `PaletteEvent::Run` with `Choice::Style`; nothing is tried on while the keys move, as the schemes are (a style is a bigger step).
    pub fn styles(entries: Vec<Entry>, worn: crate::config::InterfaceStyle, theme: Theme, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut palette = Self::build(entries, tr!("Select interface style\u{2026}"), None, None, theme, window, cx);
        palette.styles = true;
        if let Some(at) = palette.rows.iter().position(|row| row.entry.choice == Choice::Style(worn)) {
            palette.selected = at;
        }
        palette
    }

    /// A palette of the values of one setting (`Change Terminal stroke weight...`): a page of a few names with the one in use ticked by its row's own `Show::On` and the keys starting on it.
    /// Picking one is `PaletteEvent::Run` with `Choice::Pick`.
    pub fn values(entries: Vec<Entry>, page: ValuesPage, theme: Theme, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut palette = Self::build(entries, tr!(page.placeholder), None, None, theme, window, cx);
        palette.listing = Some(Listing { kind: "values", chip: tr!(page.chip), groups: Vec::new() });
        if let Some(at) = palette.rows.iter().position(|row| row.entry.show == Show::On) {
            palette.selected = at;
        }
        palette
    }

    /// The page of the keys of the window (`Show keyboard shortcuts`): each entry is a command that has a key, and `groups` is the heading it stands under while nothing is typed, as the Keyboard
    /// page of Settings groups them. What is typed finds rows of every group, best first, and the headings are not wanted then. Return only closes it.
    pub fn keys(entries: Vec<Entry>, groups: Vec<&'static str>, theme: Theme, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut palette = Self::build(entries, tr!("Search the keys of the window"), None, None, theme, window, cx);
        palette.listing = Some(Listing { kind: "keys", chip: tr!("Keys"), groups });
        // The headings are put on the rows now that the page knows them.
        palette.rank();
        palette
    }

    /// Whether this is the page of the keys of the window.
    pub fn is_keys(&self) -> bool {
        self.listing.as_ref().is_some_and(|listing| listing.kind == "keys")
    }

    /// A palette of the commands that were run before, newest first. `nothing`
    /// is what is said when there are none, and why.
    pub fn history(
        commands: &[String],
        nothing: String,
        mono: SharedString,
        theme: Theme,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let entries = commands.iter().map(|command| Entry::history(command)).collect();
        Self::build(entries, tr!("Search the commands you ran"), Some(Past { nothing, mono }), None, theme, window, cx)
    }

    fn build(
        entries: Vec<Entry>,
        placeholder: &'static str,
        past: Option<Past>,
        note: Option<String>,
        theme: Theme,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        // Before the field takes the keyboard, at the end of this.
        let came_from = window.focused(cx);
        let field = cx.new(|cx| Field::new(placeholder, theme, 16.0, window, cx));
        let subscription = cx.subscribe_in(&field, window, |this, _, _: &FieldEvent, window, cx| {
            this.field_changed(window, cx);
        });
        let rows = Rows::new(theme, past.as_ref().map(|past| past.mono.clone()), cx.weak_entity());
        let list = cx.new(|_| rows);
        // Tab takes the row that is lit (`build96`, t9). It is asked for before the key bindings are: the library binds Tab, to indent a line and to
        // walk the keyboard on, and its binding would use the key up before a listener of the palette could. Only the palette of this window hears it.
        let (mine, this) = (window.window_handle(), cx.weak_entity());
        // ⌘⌫ on the row of a look of the folder of looks (build118 t1) is asked for the same way, for the same reason: the library binds ⌘⌫ in the field
        // to "delete to the start of the line", an action that runs before a key listener of the palette and keeps the key.
        let tab = cx.intercept_keystrokes(move |event, window, cx| {
            let key = &event.keystroke;
            if window.window_handle() != mine {
                return;
            }
            // While a key is recorded every press is the recorder's, Tab and Backspace too (`key_recorder`).
            if this.update(cx, |palette, _| palette.key_recording.is_some()).unwrap_or(false) {
                return;
            }
            let held = &key.modifiers;
            // A mode is a chip and not a character of the field: Backspace in a field with nothing in it takes the mode off, and the key that takes a whole line takes the words and the mode with it.
            // A key that is held down repeats, and a repeat is not a second press: holding Backspace to clear a long line empties the field, and the repeats that follow do not take the mode off or leave the
            // page it was typed on (`key_repeat.rs`). The key is still the field's, which has nothing left to take.
            let repeat = key.key == "backspace" && crate::key_repeat::repeats(window, key);
            if key.key == "backspace" && !repeat && (command_key::alone(held) || !held.modified()) {
                let whole = held.modified();
                if this.update(cx, |palette, cx| palette.mode_left(whole, window, cx)).unwrap_or(false) {
                    cx.stop_propagation();
                    return;
                }
                // On a page that was opened from another one, Backspace in an empty field goes back to that one, as Esc does.
                if !held.modified() && this.update(cx, |palette, cx| palette.back_taken(window, cx)).unwrap_or(false) {
                    cx.stop_propagation();
                    return;
                }
            }
            if key.key == "backspace" && command_key::alone(held) {
                if this.update(cx, |palette, cx| palette.look_taken(window, cx) || palette.path_taken(window, cx)).unwrap_or(false) {
                    cx.stop_propagation();
                }
                return;
            }
            // Home and End light the first and the last row of the list, with words typed or not (`edge_taken`). The field binds both, so they are asked for before the bindings are, as Tab is. So are the
            // chords that a list under a field takes for the same ends (Control and Home or End, Command and Up or Down on a Mac: `controls::list_key`), which the field binds for the ends of its text.
            let chord = controls::list_key(&key.key, held).filter(|chord| matches!(*chord, "home" | "end"));
            if chord.is_some() || (!held.modified() && (key.key == "home" || key.key == "end")) {
                let first = chord.map_or(key.key == "home", |chord| chord == "home");
                if this.update(cx, |palette, cx| palette.edge_taken(first, window, cx)).unwrap_or(false) {
                    cx.stop_propagation();
                }
                return;
            }
            // With nothing typed, Left and Right fold and unfold the rows of a page that is a tree and go up and down it (`tree_taken`). Otherwise Right takes the rest of the word that the lit row offers, dimmed after the
            // caret (`complete`); with none offered, both keys are the field's own.
            if (key.key == "right" || key.key == "left") && !held.modified() {
                let right = key.key == "right";
                if this.update(cx, |palette, cx| palette.tree_taken(right, window, cx) || (right && palette.ghost_taken(window, cx))).unwrap_or(false) {
                    cx.stop_propagation();
                }
                return;
            }
            if key.key != "tab" || held.modified() {
                return;
            }
            if this.update(cx, |palette, cx| palette.tab_taken(window, cx)).unwrap_or(false) {
                cx.stop_propagation();
            }
        });
        let mut palette = Palette {
            field,
            entries,
            rows: Vec::new(),
            selected: 0,
            by_hand: false,
            lost: None,
            list,
            remake: true,
            reveal: true,
            theme,
            past,
            note,
            ask: None,
            name_action: false,
            tabs: false,
            prompts: false,
            themes: None,
            side: None,
            one: None,
            look: None,
            tasks_look: None,
            narrow: Narrow::All,
            way: None,
            stops: Vec::new(),
            glide: Glide::new(),
            prefix: None,
            placeholder: SharedString::from(placeholder),
            tips: Vec::new(),
            styles: false,
            picking: None,
            listing: None,
            switcher: false,
            recent_path_list: false,
            paths: None,
            pane_to_tab: None,
            layouts: None,
            key_recording: None,
            returns: false,
            came_from,
            shape: Shape::new(),
            folds: tree::Folds::new(tree_rows::SEARCH_OPEN_TO),
            navigator: false,
            treed: Vec::new(),
            best: None,
            card_used: None,
            _subscription: subscription,
            _tab: tab,
        };
        palette.rank();
        palette.focus_handle(cx).focus(window, cx);
        palette
    }

    /// Whether this lists the commands that were run before.
    pub fn is_history(&self) -> bool {
        self.past.is_some()
    }

    /// Whether this lists the projects.
    pub fn is_projects(&self) -> bool {
        self.note.is_some() && self.ask.is_none() && !self.prompts && self.picking.is_none()
    }

    /// Whether this lists the tabs, and nothing else.
    pub fn is_tabs(&self) -> bool {
        self.tabs
    }

    /// Whether this lists the tabs by when they were in front (`Palette::switcher`).
    pub fn is_switcher(&self) -> bool {
        self.switcher
    }

    /// The row that is lit goes on by `delta` rows, round the ends: the key that opened the switcher is pressed again, or the one that goes the other way.
    pub fn walk(&mut self, delta: isize, cx: &mut Context<Self>) {
        self.step(delta, cx);
    }

    /// The row that is lit is taken, as Return takes it: the key that held the switcher open was let go of.
    pub fn accept(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.run(self.selected, false, false, window, cx);
    }

    /// Whether this is the one search.
    pub fn is_one(&self) -> bool {
        self.one.is_some()
    }

    /// Whether a page that is opened from this one may leave it standing under it, to be gone back to (`Workspace::stack_page`): a list of rows may, and a line that is asked for, a plugin's
    /// question and the tabs held open by a key may not.
    pub fn keeps_place(&self) -> bool {
        self.ask.is_none() && self.picking.is_none() && !self.switcher
    }

    /// This page was opened from another one that stays under it (`returns`), or it has none under it any more.
    pub fn set_returns(&mut self, returns: bool) {
        self.returns = returns;
    }

    /// The row that was run was not gone to, because the window turned it away: what a hand chose is no choice now, and the light is the list's own again, on its best row when the list is made again.
    pub fn run_refused(&mut self) {
        self.by_hand = false;
        self.lost = None;
    }

    /// Where the keyboard was before this page took it (`came_from`).
    pub fn came_from(&self) -> Option<FocusHandle> {
        self.came_from.clone()
    }

    /// The page is in front again, after the one that stood over it was left: the keyboard is the field's, and the list is as it was left, with what was typed, the row that was lit and
    /// the place it was scrolled to.
    pub fn restored(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.focus_handle(cx).focus(window, cx);
        self.reveal = true;
        cx.notify();
    }

    /// This page is a card that came up by itself over what the person was doing (a plugin's question): no key was used in it yet, so a Return is not its answer (`card_used`). When `leave_keyboard_with`
    /// is a field that held words, the keyboard goes back to it, as the person was writing there and the next keys, and the Return that sends them, are the field's; Tab and a click give the card the keyboard.
    pub fn came_up_by_itself(&mut self, leave_keyboard_with: Option<FocusHandle>, window: &mut Window, cx: &mut Context<Self>) {
        self.card_used = Some(false);
        if let Some(field) = leave_keyboard_with {
            field.focus(window, cx);
        }
        cx.notify();
    }

    /// The keyboard was used in a card that came up by itself: a key reached it, or a click came into it. A click or Tab with the keyboard elsewhere brings it in as well.
    fn card_used_by_hand(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.card_used.is_none() {
            return;
        }
        self.card_used = Some(true);
        if !self.focus_handle(cx).contains_focused(window, cx) {
            self.focus_handle(cx).focus(window, cx);
        }
        cx.notify();
    }

    /// What is typed in it now: the window keeps it, when the palette is put away, for the next time that the one search opens (`palette_keeps_text`).
    pub fn typed(&self, cx: &gpui_kit::App) -> String {
        self.query(cx)
    }

    /// What is typed is selected, so that the first letter typed takes its place: the one search that opens with the words of the last time in it (`palette_keeps_text`).
    pub fn select_typed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.field.update(cx, |field, cx| field.select_all(window, cx));
    }

    /// What the one search is narrowed to by what is typed.
    pub fn narrowed(&self) -> Narrow {
        self.narrow
    }

    /// Whether a chip of the words of the Threads is on and no row is left: the list then says that the chips are why, and how to take them off (`empty_words`).
    fn filters_left_nothing(&self) -> bool {
        self.filtering() && self.rows.is_empty() && self.one.as_ref().is_some_and(|one| !one.sources.narrowing.is_open())
    }

    /// Whether its rows are what a look that was asked for came back with, and not entries: the text of the files after `%`, the tasks of assistants after `=`. They have no rows until the look comes
    /// and say what it is doing in their place (`empty_words`).
    fn narrowed_to_a_look(&self) -> bool {
        if self.narrow == Narrow::Tasks {
            return true;
        }
        self.narrow == Narrow::Text
    }

    /// The lines of the files that the list shows under `%`, in the order they stand: the file and the number of the line. The head row of a file is left out, because the first of
    /// its lines is a row of its own. After the last line that a file has a row for come the lines of it that say the words and have none (`text_look::walked`): F4 goes through
    /// every line that the file says them in, and the list shows the first five.
    pub fn text_places(&self) -> Vec<(PathBuf, usize)> {
        let lines = self.rows.iter().filter_map(|row| match &row.entry.choice {
            Choice::Text { path, line, head: false } => Some((path.clone(), *line)),
            _ => None,
        });
        text_look::walked(lines.collect(), self.look.as_ref(), self.one.as_ref().and_then(|one| one.sources.text_in.as_ref()))
    }

    /// The search is narrowed to this: what was typed is replaced by its prefix.
    pub fn narrow_to(&mut self, narrow: Narrow, window: &mut Window, cx: &mut Context<Self>) {
        self.set_query(&narrow.prefix().map(String::from).unwrap_or_default(), window, cx);
    }

    /// The commands that were being fetched have come (or there are none, and
    /// `nothing` says why).
    pub fn fill_history(&mut self, commands: &[String], nothing: String, cx: &mut Context<Self>) {
        let Some(past) = &mut self.past else {
            return;
        };
        past.nothing = nothing;
        self.entries = commands.iter().map(|command| Entry::history(command)).collect();
        self.refilter(cx);
    }

    /// The files and the commands have come, or are others now; what was typed stays.
    pub fn set_sources(&mut self, sources: Sources, cx: &mut Context<Self>) {
        let Some(one) = &mut self.one else {
            return;
        };
        // What the palette keeps in its sources itself (the chips and what the rows said) is not the window's to give: it stays.
        let mut sources = sources;
        sources.narrowing = std::mem::take(&mut one.sources.narrowing);
        sources.looked = std::mem::take(&mut one.sources.looked);
        one.sources = sources;
        // The project may be known now (the files came), and the words after `%` wait for it.
        self.look_in_text(cx);
        self.look_in_tasks(cx);
        // The row that a hand chose stays lit where the new rows have it.
        let wanted = self.chosen_by_hand();
        self.rank_with(&self.query(cx));
        let at = self.find_chosen(wanted);
        self.selected = at.unwrap_or_else(|| self.best.unwrap_or(0));
        self.keep_selected_in_view();
        cx.notify();
    }

    /// What a hand chose among the rows as they stand, before they are made again (`set_entries`, `set_sources`): the message that was lost from them already (`lost`), or the row that a hand lit.
    fn chosen_by_hand(&mut self) -> Option<Choice> {
        let lit = self.rows.get(self.selected).map(|row| row.entry.choice.clone()).filter(|_| self.by_hand);
        self.lost.take().or(lit)
    }

    /// Where `chosen` is among the rows that were made again, if it is there: a message of a Thread that was written to since is the same message (`same_row`), and one of another Thread is not.
    /// A message that is not among them any more is kept (`lost`): the light is then on the best row, which is no choice of a hand, and Return is the pick of the message that was chosen (`run_lit`).
    fn find_chosen(&mut self, chosen: Option<Choice>) -> Option<usize> {
        let at = chosen.as_ref().and_then(|chosen| self.rows.iter().position(|row| same_row(&row.entry.choice, chosen)));
        self.lost = chosen.filter(|chosen| at.is_none() && matches!(chosen, Choice::Words(_)));
        at
    }

    /// What it lists and which row is chosen, for tests.
    pub fn describe(&self, cx: &gpui_kit::App) -> String {
        let count = self.rows.len();
        let mut out = format!(
            "palette: {}, query {:?}, {count} result{}\n",
            if self.past.is_some() {
                "history"
            } else if self.ask.is_some() {
                "question"
            } else if self.prompts {
                "prompts"
            } else if self.picking.is_some() {
                "pick"
            } else if self.pane_to_tab.is_some() {
                "pane to tab"
            } else if let Some(page) = &self.layouts {
                page.kind
            } else if self.note.is_some() {
                "projects"
            } else if self.tabs {
                "tabs"
            } else if self.navigator {
                "panes"
            } else if self.themes.is_some() {
                "themes"
            } else if self.styles {
                "styles"
            } else if let Some(listing) = &self.listing {
                listing.kind
            } else {
                "everything"
            },
            self.query(cx),
            if count == 1 { "" } else { "s" },
        );
        if self.narrow != Narrow::All {
            out.push_str(&format!("  narrowed: {}\n", self.narrow.name()));
        }
        // The words of the Threads: which chips are on, and what stands next to the message that is lit, as the window draws them.
        if self.filtering()
            && let Some(one) = &self.one
        {
            out.push_str(&format!("  filters: {}\n", filters::plain(&one.sources.narrowing)));
        }
        if let (Some(one), Some(Choice::Words(hit))) = (&self.one, self.rows.get(self.selected).map(|row| &row.entry.choice)) {
            match near::around(one, hit) {
                Some(around) => out.push_str(&format!("  preview: {} before, {} after\n", around.before.len(), around.after.len())),
                None => out.push_str("  preview: none\n"),
            }
        }
        out.push_str(&self.pick_lede_told());
        // Under `%` the list says what the look is doing while it has no rows (the files are read, no file says the words), as the window draws it; so do the words of the Threads when a chip left none.
        if (self.narrowed_to_a_look() || self.filters_left_nothing()) && self.rows.is_empty() {
            let (title, hint) = self.empty_words(cx);
            out.push_str(&format!("  nothing: {title}\n"));
            if let Some(hint) = hint {
                out.push_str(&format!("  hint: {hint}\n"));
            }
        }
        // The files, when they are what the list has no rows for: that they are still read, that they did not come (with the button that asks again), that the project has none, as the window draws it.
        if self.rows.is_empty()
            && !self.narrowed_to_a_look()
            && !self.filters_left_nothing()
            && self.one.as_ref().is_some_and(|one| self.narrow == Narrow::Files || !one.sources.files_read.is_whole())
        {
            let (title, hint) = self.empty_words(cx);
            out.push_str(&format!("  nothing: {title}\n"));
            if let Some(hint) = hint {
                out.push_str(&format!("  hint: {hint}\n"));
            }
            if self.files_failure(cx).is_some() {
                out.push_str(&format!("  button: {}\n", tr!(controls::RETRY)));
            }
        }
        // A path typed in the list of recent paths that found nothing says why, as the window draws it.
        if let Some(words) = self.path_words(&self.query(cx)) {
            out.push_str(&format!("  nothing: {words}\n"));
            // A folder that is slow to answer says so, with the button that asks again, as the window draws it.
            if self.path_is_slow(&self.query(cx)) {
                out.push_str(&format!("  hint: {}\n  button: {}\n", tr!(controls::TAKING_LONGER), tr!(controls::RETRY)));
            }
        }
        if self.entries.is_empty()
            && let Some(nothing) = self.past.as_ref().map(|past| &past.nothing).or(self.note.as_ref())
        {
            out.push_str(&format!("  nothing: {nothing}\n"));
            if let Some(way) = &self.way {
                out.push_str(&format!("  hint: {}\n  button: {}\n", way.hint, way.label));
            }
        }
        let shown = if self.one.is_some() || self.navigator { DESCRIBED } else { ROWS };
        let mut last = "";
        // A row that is a name (a style of the text, a value that a setting is given) is told by it, and whether it is the one in use.
        let named = |name: &str, on: bool| format!("  [{name}{}]", if on { ", in use" } else { "" });
        // The row the keys are on is told even when it is further down than the first screenful of the one search.
        let told = self.rows.iter().enumerate().filter(|(ix, _)| *ix < shown || ((self.one.is_some() || self.navigator) && *ix == self.selected));
        for (ix, row) in told {
            if !row.group.is_empty() && row.group != last {
                out.push_str(&format!("  == {}\n", row.group));
            }
            last = row.group;
            let entry = &row.entry;
            // What starts an agent is told too: it is the way it is started that is looked at.
            let how = match (&entry.choice, &entry.detail) {
                (
                    Choice::Agent(_)
                    | Choice::Tab(_)
                    | Choice::Pane(_)
                    | Choice::Session(_)
                    | Choice::File(_)
                    | Choice::Prefix(_)
                    | Choice::Words(_)
                    | Choice::Join(_)
                    | Choice::Reconnect(_)
                    | Choice::Forward { .. }
                    | Choice::MovePaneTo { .. }
                    | Choice::Layout(_)
                    | Choice::Compare(_)
                    | Choice::Setting { .. }
                    | Choice::SettingRow { .. },
                    Some(detail),
                ) => format!("  [{detail}]"),
                // What a look into the text of the files lists says what the row says at its right: the file its folder, quietly, and how many of its
                // lines say the words; a line, its number.
                (Choice::Text { .. }, folder) => {
                    let at_right = if let Show::Value(at_right) = &entry.show { at_right.as_str() } else { "" };
                    format!("  [{}{at_right}]", folder.as_ref().map(|folder| format!("{folder}, ")).unwrap_or_default())
                }
                // A task of an assistant says who gave it, to whom, in which project, and when, under the words found; at its right, the part of it that said them.
                (Choice::Task(_), Some(detail)) => format!("  [{detail}, {}]", if let Show::Value(part) = &entry.show { part.as_str() } else { "" }),
                (Choice::Scheme(id), _) => format!("  [{id}{}]", if self.themes == Some(id) { ", in use" } else { "" }),
                (Choice::Style(style), _) => named(style.word(), entry.show == Show::On),
                (Choice::Pick { pick, .. }, _) => named(&format!("{pick:?}"), entry.show == Show::On),
                (Choice::KeyHelp(id), _) => format!("  [{id}, {}]", crate::keymap::live::shown(id)),
                (Choice::PromptItem(_), _) => self.pick_told(row).unwrap_or_default(),
                // A command with nothing to act on says why, as its second line does.
                (Choice::Command(_), Some(detail)) if entry.show == Show::Off => format!("  [{detail}]"),
                _ => String::new(),
            };
            // How the agent of a tab or a pane stands, as the end of its row says it: the state, and for how long.
            let state = match &entry.show {
                Show::Standing(standing) => {
                    let age = standing.held.map(|held| format!(" {}", crate::sidebar::age(held))).unwrap_or_default();
                    format!("  <{}{age}>", standing.word())
                }
                _ => String::new(),
            };
            // A row of a tree stands in by the levels it is under, and says whether it is open (`-`) or folded (`+`) when it has rows under it.
            let nest = self.treed.get(ix).map_or(String::new(), |tree| {
                let sign = match tree.place.fold {
                    tree::Fold::Leaf => "",
                    tree::Fold::Open => "- ",
                    tree::Fold::Folded => "+ ",
                };
                format!("{}{sign}", "  ".repeat(tree.place.depth))
            });
            out.push_str(&format!("  {} {nest}{}{how}{state}\n", if ix == self.selected { ">" } else { " " }, entry.title));
            if let Some(tip) = self.tip_of(entry) {
                out.push_str(&format!("      tip: {}: {}\n", tip.label, tip.body));
            }
        }
        out
    }

    /// Types into the query, as the input method would.
    pub fn type_text(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.field.update(cx, |field, cx| field.type_text(text, window, cx));
    }

    pub fn focus_handle(&self, cx: &gpui_kit::App) -> FocusHandle {
        self.field.read(cx).focus.clone()
    }

    pub fn set_theme(&mut self, theme: Theme, cx: &mut Context<Self>) {
        self.theme = theme;
        self.field.update(cx, |field, cx| field.set_theme(theme, cx));
        cx.notify();
    }

    /// Swaps the list, as when more agents were found; what was typed stays.
    pub fn set_entries(&mut self, entries: Vec<Entry>, cx: &mut Context<Self>) {
        let wanted = self.chosen_by_hand();
        self.entries = entries;
        self.rank_with(&self.query(cx));
        // Where a hand put the light, it stays on that row if the new list has it; where none did, the light is on the best row of the list that is there now. A message of a Thread whose file is gone is
        // not in the list that is made now, whatever the Threads are, for a hit is only listed while its file is: it is kept as it was chosen where the Threads are read again (`lost`).
        let at = self.find_chosen(wanted);
        self.selected = match at {
            Some(at) => at,
            None if self.lost.is_none() && self.by_hand => self.selected,
            None => self.best.unwrap_or(0),
        };
        self.keep_selected_in_view();
        cx.notify();
    }

    /// How the agents of the tabs and the panes stand now, with the order of the rows and what was typed left as they are: the ages tick and the signs follow the agents while the search stays open,
    /// and no row moves under the eyes of a person who is reading the list. A tab or a pane that is not in `now` stands no more.
    pub fn set_standings(&mut self, now: &[(Choice, Standing)], cx: &mut Context<Self>) {
        let mut changed = false;
        for entry in self.entries.iter_mut().chain(self.rows.iter_mut().map(|row| &mut row.entry)) {
            if !matches!(entry.choice, Choice::Tab(_) | Choice::Pane(_)) {
                continue;
            }
            let wanted = now.iter().find(|(choice, _)| *choice == entry.choice).map_or(Show::Nothing, |(_, standing)| Show::Standing(*standing));
            if entry.show != wanted {
                entry.show = wanted;
                changed = true;
            }
        }
        if changed {
            cx.notify();
        }
    }

    /// Whether this is the picker of looks (`themes`).
    pub fn is_themes(&self) -> bool {
        self.themes.is_some()
    }

    /// The picker of looks is given the list as it is now (a file of the folder of looks was written, saved or taken away while the picker
    /// stood open): what was typed stays and the row the keys are on stays lit where it still has a row. Where the look that was lit is gone
    /// the row that stands at its place is lit, or the last one, and the window is told to wear that one, as it is for any move of the keys:
    /// a window that kept wearing a look that has no row would be wearing one that nothing in the list points at.
    pub fn reread_looks(&mut self, entries: Vec<Entry>, cx: &mut Context<Self>) {
        let lit = self.rows.get(self.selected).map(|row| row.entry.choice.clone());
        self.set_entries(entries, cx);
        let kept = lit.is_some_and(|lit| self.rows.get(self.selected).is_some_and(|row| row.entry.choice == lit));
        if !kept {
            self.selected = self.selected.min(self.rows.len().saturating_sub(1));
            self.keep_selected_in_view();
            self.moved(cx);
        }
    }

    /// What is searched for: the character of the mode (the chip says it, the field does not) and the words in the field.
    fn query(&self, cx: &gpui_kit::App) -> String {
        let words = self.field.read(cx).text();
        match self.prefix {
            Some(mark) => format!("{mark}{words}"),
            None => words.to_string(),
        }
    }

    /// A query cut into the character of its mode, where the one search takes the mode out of its field (`mode_of`), and the words that stay in it.
    fn mode_split<'a>(&self, text: &'a str) -> (Option<char>, &'a str) {
        match mode_of(text).filter(|_| self.one.is_some() && self.ask.is_none()) {
            Some((mark, words)) => (Some(mark), words),
            None => (None, text),
        }
    }

    /// The mode is `mark` now, or there is none: the field says what to look for only where no chip says what it looks in.
    fn show_mode(&mut self, mark: Option<char>, window: &mut Window, cx: &mut Context<Self>) {
        if self.prefix == mark {
            return;
        }
        self.prefix = mark;
        let said = if mark.is_some() { SharedString::default() } else { self.placeholder.clone() };
        self.field.update(cx, |field, cx| field.set_placeholder(said, window, cx));
    }

    /// What is typed is replaced, and the list follows.
    fn set_query(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        let (mark, words) = self.mode_split(text);
        self.show_mode(mark, window, cx);
        self.field.update(cx, |field, cx| field.preset(words, window, cx));
        // A click on a row that narrows the list leaves the palette open: the keyboard goes back to what is typed.
        self.focus_handle(cx).focus(window, cx);
        self.refilter(cx);
    }

    /// The field changed by a key or by the input method. A character that names a mode, typed first, leaves the field for the chip; the help (`?`) is a mode only while nothing follows
    /// it, so a word typed after it puts it back among the words and the search goes on as for any query that begins with `?`.
    fn field_changed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.one.is_some() && self.ask.is_none() {
            let text = self.field.read(cx).text().to_string();
            match (self.prefix, mode_of(&text)) {
                (None, Some((mark, words))) => {
                    self.show_mode(Some(mark), window, cx);
                    self.field.update(cx, |field, cx| field.preset(words, window, cx));
                }
                (Some('?'), _) if !text.is_empty() => {
                    self.show_mode(None, window, cx);
                    self.field.update(cx, |field, cx| field.preset(&format!("?{text}"), window, cx));
                }
                _ => {}
            }
        }
        self.refilter(cx);
    }

    /// Backspace in a field that has nothing in it takes the mode off, as it took the character of it before the chip said it; `whole` is the key that takes the whole line (⌘⌫), which
    /// takes the words and the mode together. True when the key is used up.
    fn mode_left(&mut self, whole: bool, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.prefix.is_none() || self.ask.is_some() || !self.focus_handle(cx).contains_focused(window, cx) {
            return false;
        }
        if !whole && !self.field.read(cx).text().is_empty() {
            return false;
        }
        self.show_mode(None, window, cx);
        self.field.update(cx, |field, cx| field.preset("", window, cx));
        self.refilter(cx);
        true
    }

    /// Command-] and Command-[ (`forward` or not): the one search goes to the next narrowing that has a chip, or back to the one before it, with the words that were typed kept (`goto::stepped_query`;
    /// Cursor's `cyclePaletteFilterNext`). Another palette has no narrowings, and a line that is asked for has no list: the key does nothing there.
    fn cycle_filter(&mut self, forward: bool, window: &mut Window, cx: &mut Context<Self>) {
        if self.one.is_none() || self.ask.is_some() {
            return;
        }
        let stepped = goto::stepped_query(&self.query(cx), forward);
        self.set_query(&stepped, window, cx);
    }

    fn refilter(&mut self, cx: &mut Context<Self>) {
        // What follows `%` is looked for in the files after the words have rested (`text_look`); the rows come when the look does.
        self.look_in_text(cx);
        // What follows `=` is looked for in the tasks of assistants in the same way (`task_look`).
        self.look_in_tasks(cx);
        // A path typed in the list of recent paths is looked into on the disk, and the rows are the names of the folder it says.
        self.look_in_paths(cx);
        self.rank_with(&self.query(cx));
        // The rows of a tree come in the order of the tree, not of the match: the light is on the best match, wherever it stands.
        self.selected = self.best.unwrap_or(0);
        self.by_hand = false;
        self.lost = None;
        self.reveal = true;
        self.moved(cx);
        cx.notify();
    }

    /// The chosen row is another one. When the rows are schemes, the window is told to wear it; when what was typed leaves no row, the
    /// window is told to wear the scheme that was in use, so that it never wears one that nothing in the list points at.
    fn moved(&self, cx: &mut Context<Self>) {
        let Some(in_use) = self.themes else {
            return;
        };
        match self.rows.get(self.selected).map(|row| &row.entry.choice) {
            Some(Choice::Scheme(id)) => cx.emit(PaletteEvent::Preview(id)),
            Some(_) => {}
            None => cx.emit(PaletteEvent::Preview(in_use)),
        }
    }

    fn rank(&mut self) {
        self.rank_with("");
    }

    /// The rows for what is typed: the one search cuts the query into a prefix and words, and looks where they say; any other
    /// palette lists its entries, the best match first.
    fn rank_with(&mut self, query: &str) {
        self.treed.clear();
        self.best = None;
        match &self.one {
            Some(one) => {
                (self.narrow, self.rows) = rows_for(&self.entries, one, query);
                // The lines of the files are not entries: they are what the look that was asked for came back with (`text_look`).
                if self.narrow == Narrow::Text {
                    self.rows = text_look::rows(self.look.as_ref(), one.sources.text_in.as_ref(), goto::split(query).1);
                }
                // The tasks of assistants are not entries either: they are what the look through them came back with (`task_look`), judged by what each task's rights are now.
                if self.narrow == Narrow::Tasks {
                    self.rows = task_look::rows(self.tasks_look.as_ref(), goto::split(query).1, crate::sessions::wall_now());
                }
                // The list that a `#` narrows to is a tree: the projects, the tabs in each and the panes of a tab, folded, found and lit as a tree is (`tree_rows`).
                if self.narrow == Narrow::Tabs {
                    self.grow_tree(goto::split(query).1);
                }
                self.pin_rows();
            }
            // The navigator of the panes is a tree whatever is typed: the words find in it as they find in the list that `#` opens.
            None if self.navigator => {
                self.narrow = Narrow::All;
                self.grow_tree(query);
                self.pin_rows();
            }
            None => {
                self.narrow = Narrow::All;
                // A path typed in the list of recent paths that was looked into: its rows are the names of the folder, in the order of the disk's look and not the best match first.
                if let Some(rows) = self.path_rows(query) {
                    self.rows = rows;
                    self.remake = true;
                    return;
                }
                // A page that has headings (the page of the keys) shows them while nothing is typed; what is typed finds rows of every group, best first, under none.
                let at_rest = query.trim().is_empty();
                self.rows = rank(&self.entries, query)
                    .into_iter()
                    .map(|hit| {
                        let group = self.listing.as_ref().filter(|_| at_rest).and_then(|listing| listing.groups.get(hit.entry)).copied().unwrap_or("");
                        Row { matched: hit.matched, group, ..Row::plain(self.entries[hit.entry].clone()) }
                    })
                    .collect();
                // A plugin's list has its ticks, and the rows that take the typed words and end a list of many.
                self.pick_rows(query);
                // The list of the other tabs that a pane may go to ends in the row that makes a tab of the typed name.
                self.typed_rows(query);
            }
        }
        self.remake = true;
    }

    /// The plus of a heading was pressed: the command runs as if its row had been picked.
    fn add_for(&mut self, command: Command, cx: &mut Context<Self>) {
        cx.emit(PaletteEvent::Run { choice: Choice::Command(command), alternate: false, other: false });
    }

    /// The row that stands at the foot of a page, under the rows that scroll, whatever is typed (Rex's pinned rows): where a person who found nothing goes next. It is `New tab` under the tabs and `New Thread`
    /// under the agents and the sessions; the other pages pin none. It is a row like the others to the keys and the pointer, and it stands once.
    fn pin_rows(&mut self) {
        // The navigator of the panes pins `New tab` as the list of tabs does: a person who found no pane goes on from it.
        let Some(command) = pinned_command(self.narrow).or_else(|| self.navigator.then_some(Command::NewTab)) else {
            return;
        };
        let choice = Choice::Command(command);
        let Some(entry) = self.entries.iter().find(|entry| entry.choice == choice) else {
            return;
        };
        let entry = entry.clone();
        self.rows.retain(|row| row.entry.choice != choice);
        self.rows.push(Row { pinned: true, ..Row::plain(entry) });
        // On a page that is a tree the pinned row stands at the top level, in line with the first column of rows.
        if !self.treed.is_empty() {
            self.treed.push(tree::Treed::pinned());
        }
    }

    /// How wide the card is: for the longest title of any row, and so the same whatever is typed.
    fn width(&self) -> f32 {
        let longest = self.entries.iter().map(|entry| entry.title.chars().count()).max().unwrap_or(0).max(self.pick_longest_lede());
        fit_width(longest, self.past.is_some())
    }

    /// The chosen row is one of the rows, and the list is taken to it when it is next drawn.
    fn keep_selected_in_view(&mut self) {
        if self.selected >= self.rows.len() {
            self.selected = self.rows.len().saturating_sub(1);
        }
        self.reveal = true;
    }

    /// The rows as the list is given them: everything that is drawn of a row, ready.
    fn lines(&self) -> Vec<Line> {
        let mut last = "";
        let mut counts: HashMap<&'static str, usize> = HashMap::new();
        self.rows
            .iter()
            .map(|row| {
                let entry = &row.entry;
                let group = (!row.group.is_empty() && row.group != last).then_some(row.group);
                last = row.group;
                let trailing = match &entry.choice {
                    Choice::Command(command) => command_trailing(*command, &entry.show),
                    // The keys it has now stand at the right: those are what a press of the row is going to change.
                    Choice::Rebind(command) => command_trailing(*command, &Show::Nothing),
                    Choice::Prefix(narrow) => Trailing::Prefix(narrow.prefix().unwrap_or(' ')),
                    Choice::Tab(index) if *index < 9 => Trailing::Tab(*index),
                    Choice::Scheme(id) => Trailing::Scheme {
                        family: schemes::find(id).map_or("", |scheme| scheme.family.name()),
                        current: self.themes == Some(*id),
                        custom: (self.themes.is_some() && !id.is_empty() && schemes::is_custom(id)).then_some(*id),
                    },
                    // The tick of the style that is worn is the row's own: the same mark a mode that is on has.
                    Choice::Style(_) | Choice::Pick { .. } => Trailing::Command { show: entry.show.clone(), keys: None, chevron: false },
                    // The keys a command has now, at the right, as its row of the list of commands says them.
                    Choice::KeyHelp(id) => Trailing::Command { show: Show::Nothing, keys: crate::keymap::live::hint(id).map(str::to_string), chevron: false },
                    // The switch of the pane in front says its key, as the head's button does (`build133` t5).
                    Choice::Switch { .. } => switch_trailing(),
                    // The number of a line of a file, or how many lines of the file say the words: quietly at the right (b1620).
                    Choice::Text { .. } => Trailing::Command { show: entry.show.clone(), keys: None, chevron: false },
                    // What part of a task the words were found in (the assignment, its result, a reply of the Thread), quietly at the right.
                    Choice::Task(_) => Trailing::Command { show: entry.show.clone(), keys: None, chevron: false },
                    // The tick of a row of a plugin's list of many is the row's own, as the mark of the style that is worn is.
                    Choice::PromptItem(_) => Trailing::Command { show: entry.show.clone(), keys: None, chevron: false },
                    _ => Trailing::None,
                };
                let (detail, detail_ranges) = if row.pinned { (None, Vec::new()) } else { drawn_detail(entry, &row.matched_detail) };
                let label = rows::is_label(&entry.choice, detail.as_ref());
                Line {
                    group,
                    title: SharedString::from(entry.title.clone()),
                    ranges: highlight_ranges(&entry.title, &row.matched),
                    detail,
                    detail_ranges,
                    icon: icon_of(entry),
                    urgent: entry.urgent,
                    tint: entry.tint.map(|rgb| gpui_kit::rgb(rgb).into()),
                    standing: matches!(entry.choice, Choice::Agent(_) | Choice::Session(_) | Choice::Tab(_) | Choice::Pane(_) | Choice::Words(_)),
                    dim: entry.show == Show::Off,
                    label,
                    words: matches!(entry.choice, Choice::Words(_)),
                    mono: matches!(entry.choice, Choice::History(_)),
                    path: rows::is_path(&entry.choice),
                    text: matches!(entry.choice, Choice::Text { head: false, .. }),
                    swatch: match &entry.choice {
                        Choice::Scheme(id) => schemes::find(id).map(Swatch::of),
                        _ => None,
                    },
                    trailing,
                    state: match &entry.show {
                        Show::Standing(standing) => Some(*standing),
                        _ => None,
                    },
                    pinned: row.pinned,
                    probe: probe_name(&entry.choice, &mut counts),
                    tip: self.tip_of(entry).map(|tip| (SharedString::from(tip.label.clone()), SharedString::from(tip.body.clone()))),
                    command: match &entry.choice {
                        Choice::Command(command) => Some(*command),
                        _ => None,
                    },
                }
            })
            .collect()
    }

    /// What the row of this entry says when the pointer rests on it, when it says anything: only the rows of agents have tips.
    fn tip_of(&self, entry: &Entry) -> Option<&RowTip> {
        let Choice::Agent(agent) = &entry.choice else { return None };
        self.tips.iter().find(|tip| tip.command == agent.command)
    }

    /// The pointer is over a row: it is the chosen one, as if the keys had moved to it (and a list of schemes is previewed on it).
    fn point_at(&mut self, row: usize, cx: &mut Context<Self>) {
        if self.selected != row {
            self.selected = row;
            self.by_hand = true;
            self.lost = None;
            // A key that is recorded for a command is left when the pointer goes to another row.
            let elsewhere = self.key_recording.as_ref().is_some_and(|now| !matches!(self.rows.get(row).map(|row| &row.entry.choice), Some(Choice::Command(command)) if *command == now.command));
            if elsewhere {
                self.stop_recording_key(cx);
            }
            self.moved(cx);
            cx.notify();
        }
    }

    /// The look that the lit row stands for, when this is the picker of looks and the look is one of the folder of looks (`schemes/NAME.toml`):
    /// the one that ⌘⌫ and the bin on its row delete. A look of Cursio's own, a file with a mistake and no look from before, and any other
    /// palette have none.
    fn deletable_look(&self) -> Option<&'static str> {
        self.themes?;
        match self.rows.get(self.selected).map(|row| &row.entry.choice) {
            Some(Choice::Scheme(id)) if !id.is_empty() && schemes::is_custom(id) => Some(*id),
            _ => None,
        }
    }

    /// The bin on the row of a look was pressed: the window is asked to delete that look (it asks once before it does).
    fn delete_look(&mut self, id: &'static str, cx: &mut Context<Self>) {
        if self.themes.is_some() && schemes::is_custom(id) {
            cx.emit(PaletteEvent::DeleteLook(id));
        }
    }

    fn step(&mut self, delta: isize, cx: &mut Context<Self>) {
        let count = self.rows.len() as isize;
        if count == 0 {
            return;
        }
        self.selected = (self.selected as isize + delta).rem_euclid(count) as usize;
        self.by_hand = true;
        self.lost = None;
        self.keep_selected_in_view();
        self.moved(cx);
        cx.notify();
    }

    /// PageUp and PageDown: a page of the rows that the card shows (`controls::walk_page`, which stops at the ends).
    fn page(&mut self, key: &str, cx: &mut Context<Self>) {
        if let Some(at) = controls::walk_page(key, self.selected, self.rows.len(), ROWS) {
            self.light(at, cx);
        }
    }

    /// The row `at` is lit and brought into view.
    fn light(&mut self, at: usize, cx: &mut Context<Self>) {
        self.selected = at;
        self.by_hand = true;
        self.lost = None;
        self.keep_selected_in_view();
        self.moved(cx);
        cx.notify();
    }

    /// Return, or Tab, on the row that is lit. Where the message that a hand chose has gone from the rows since (`lost`), the light went to another row of its own accord and that row is not what was chosen:
    /// the window is given the message that was chosen, which it goes to where it can and says why it cannot where it cannot (`Workspace::found_is_gone`), and nothing else is opened in its place.
    fn run_lit(&mut self, alternate: bool, other: bool, window: &mut Window, cx: &mut Context<Self>) {
        match self.lost.take() {
            Some(choice) => cx.emit(PaletteEvent::Run { choice, alternate, other }),
            None => self.run(self.selected, alternate, other, window, cx),
        }
    }

    fn run(&mut self, at: usize, alternate: bool, other: bool, window: &mut Window, cx: &mut Context<Self>) {
        // A row that is pressed is what is chosen, whatever was chosen before it.
        self.lost = None;
        let Some(choice) = self.rows.get(at).map(|row| row.entry.choice.clone()) else {
            return;
        };
        // A message that is pressed is the one that was chosen, whether or not a hand had put the light on it: when the search is in front again after the message was gone to, that one is lit again (`set_sources`).
        if matches!(choice, Choice::Words(_)) {
            self.selected = at;
            self.by_hand = true;
        }
        // A plugin's question is answered by the list itself: its rows are never run as commands.
        if self.picking.is_some() {
            self.pick_run(choice, alternate, cx);
            return;
        }
        match choice {
            // The row that ends a list of the text of the files says that the look was cut: the list is narrowed to the text already, and there is nothing to run.
            Choice::More { narrow: Narrow::Text, .. } => {}
            // The row that ends a list of tasks says what was left out of it: the words are what narrow it, and there is nothing to run.
            Choice::More { narrow: Narrow::Tasks, .. } => {}
            // What stands for the rest of a group, and a prefix in the help, are not run: they narrow the search, for what is typed.
            Choice::More { narrow, .. } => {
                let kept = words_of(self.narrow, &self.query(cx)).to_string();
                self.set_query(&format!("{}{kept}", narrow.prefix().map(String::from).unwrap_or_default()), window, cx);
            }
            Choice::Prefix(narrow) => self.narrow_to(narrow, window, cx),
            // `⌘↵` on a command that has a key to change records the key where the row stands, as its `Set shortcut` chip does (b2510); the pick of the list `Change keybinding...` is the Keyboard page's recorder.
            Choice::Command(command) if alternate && command.has_rebindable_key() => self.record_key(command, window, cx),
            choice => cx.emit(PaletteEvent::Run { choice, alternate, other }),
        }
    }

    /// Tab (`build96`, t9): the row that is lit is taken, as Return takes it, and the list goes with it; with nothing found it does nothing, and the
    /// list stays for the next word. A palette that is a line asked for has no rows, and Tab is left to the keys of the window there. True when the
    /// key is used up.
    fn tab_taken(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        // A card that came up by itself left the keyboard with a field that held words: Tab is the key that gives the card the keyboard (`card_keys`), and with it there, the first Tab only uses the card
        // and the next one takes the row that is lit, as a Return does.
        if self.card_used.is_some() && (!self.focus_handle(cx).contains_focused(window, cx) || self.card_used == Some(false)) {
            self.card_used_by_hand(window, cx);
            return true;
        }
        if self.ask.is_some() || !self.focus_handle(cx).contains_focused(window, cx) {
            return false;
        }
        // In the list of paths that is looked into, Tab completes what is typed with the name of the row that is lit and goes into a folder; on the folder itself there is nothing to complete.
        let query = self.query(cx);
        if self.browsing_now(&query) {
            if let Some(spelled) = self.path_completion(&query) {
                self.set_query(&spelled, window, cx);
            }
            return true;
        }
        self.run_lit(false, false, window, cx);
        true
    }

    /// ⌘⌫ with nothing typed (typed words keep the field's own ⌘⌫, which clears them) on the row of a look of the folder of looks: the window is asked to
    /// delete it (it asks once before it does). True when the key is used up; on any other row, in a line that is asked for, or with the palette out of
    /// focus it is left to the field.
    fn look_taken(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.ask.is_some() || !self.focus_handle(cx).contains_focused(window, cx) || !self.query(cx).is_empty() {
            return false;
        }
        let Some(id) = self.deletable_look() else {
            return false;
        };
        cx.emit(PaletteEvent::DeleteLook(id));
        true
    }

    /// Home and End light the first and the last row of the list, with words typed or not and wherever the caret is, as Rex's palette goes to the ends of its list; the caret keeps ⌘← and ⌘→ for the
    /// ends of the line. The rows pinned at the foot stand under the list and are not its end: End lights the last row that scrolls, and the pinned row only where there is none. In a line that is asked
    /// for, with the palette out of focus and with no row to light it is left to the field. True when the key is used up.
    fn edge_taken(&mut self, first: bool, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.ask.is_some() || !self.focus_handle(cx).contains_focused(window, cx) {
            return false;
        }
        let scrolled = self.rows.iter().take_while(|row| !row.pinned).count();
        let count = if scrolled > 0 { scrolled } else { self.rows.len() };
        let Some(at) = controls::walk(if first { "home" } else { "end" }, self.selected, count, false) else { return false };
        self.light(at, cx);
        true
    }

    /// The rest of the word that is being typed, as the title of the row that is lit says it (`complete::tail`): the first row until the light moves, and what Return would run all the time, so that
    /// the dimmed letters never describe a row other than the one that is lit. Only in the one search, never over the lines of a file's text or the words of the Threads, and not while a key is being
    /// recorded. The field draws it dimmed after the caret.
    fn ghost_tail(&self, cx: &gpui_kit::App) -> Option<String> {
        if self.one.is_none() || self.ask.is_some() || self.key_recording.is_some() || matches!(self.narrow, Narrow::Text | Narrow::Words) || self.narrowed_to_a_look() {
            return None;
        }
        let row = self.rows.get(self.selected).filter(|row| !row.pinned && !matches!(row.entry.choice, Choice::More { .. } | Choice::Prefix(_)))?;
        complete::tail(self.field.read(cx).text(), &row.entry.title)
    }

    /// Right, with the rest of a word offered after the caret, types it (`Field::take_ghost`). With none offered, with the caret anywhere but at the end, in a line that is asked for and with the palette out
    /// of focus the key is the field's. True when the key is used up.
    fn ghost_taken(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.ask.is_some() || !self.focus_handle(cx).contains_focused(window, cx) {
            return false;
        }
        self.field.update(cx, |field, cx| field.take_ghost(window, cx))
    }

    /// Backspace in an empty field, on a page that stands over another one: it goes back to it, as Esc does. True when the key is used up.
    fn back_taken(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if !self.returns || self.ask.is_some() || self.prefix.is_some() || !self.field.read(cx).text().is_empty() || !self.focus_handle(cx).contains_focused(window, cx) {
            return false;
        }
        cx.emit(PaletteEvent::Back);
        true
    }

    /// Control and a number: the narrowing that has that number among the chips under the field (`Narrow::chips`, the first is 1) is put on, with the words that were typed kept; the number of the one that
    /// is on already goes back to the whole list. Only the one search has chips: in another palette, and in a line that is asked for, the key is left to the field. True when the key is used up.
    fn chip_by_number(&mut self, number: usize, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.one.is_none() || self.ask.is_some() {
            return false;
        }
        let Some(narrow) = number.checked_sub(1).and_then(|place| Narrow::chips().nth(place)) else { return false };
        let words = words_of(self.narrow, &self.query(cx)).to_string();
        let prefix = if self.narrow == narrow { String::new() } else { narrow.prefix().map(String::from).unwrap_or_else(|| "?".to_string()) };
        self.set_query(&format!("{prefix}{words}"), window, cx);
        true
    }

    /// Whether the list is of the words of the Threads, which the chips under the field narrow (`filter_chips`).
    fn filtering(&self) -> bool {
        self.one.is_some() && self.narrow == Narrow::Words && self.ask.is_none()
    }

    /// What a chip of a project or of an agent can be turned to now.
    fn offered(&self) -> filters::Offered {
        match &self.one {
            Some(one) => filters::Offered::of(&one.sources.looked.facets(), one.sources.scope.as_deref()),
            None => filters::Offered::default(),
        }
    }

    /// A chip of the words of the Threads is pressed, or turned by its key (`forward` false: to the value before): the words are looked for again as the chips now narrow them, and the light goes to the
    /// best row.
    fn turn_filter(&mut self, chip: filters::Chip, forward: bool, cx: &mut Context<Self>) {
        if !self.filtering() {
            return;
        }
        let offered = self.offered();
        if let Some(one) = &mut self.one {
            filters::turn(&mut one.sources.narrowing, chip, forward, &offered);
        }
        self.refilter(cx);
    }

    /// `Reset`: every chip of the words of the Threads is off, and the words are looked for as they were typed.
    fn reset_filters(&mut self, cx: &mut Context<Self>) {
        if !self.filtering() {
            return;
        }
        if let Some(one) = &mut self.one {
            one.sources.narrowing = crate::session_index::Narrowing::default();
        }
        self.refilter(cx);
    }

    /// Option or Alt and a number (`command_key::filter`): the chip that has that number is turned, with Shift to the value before; `0` turns every chip off. True when the key is used up. Where the list is
    /// not of the words of the Threads the key is the field's.
    fn filter_by_number(&mut self, number: usize, back: bool, cx: &mut Context<Self>) -> bool {
        if !self.filtering() {
            return false;
        }
        if number == 0 {
            self.reset_filters(cx);
            return true;
        }
        let Some(chip) = number.checked_sub(1).and_then(|place| filters::Chip::ALL.get(place)).copied() else { return false };
        self.turn_filter(chip, !back, cx);
        true
    }

    #[inline(never)]
    fn chip_strip() -> gpui_kit::Div {
        div().flex_none().px(px(controls::MD)).pb(px(controls::SM)).flex().items_center().gap(px(controls::XS))
    }

    /// The chips under the field while the list is of the words of the Threads: one for each thing the words can be narrowed to, and `Reset` once any is on. A chip that is on says its value and is filled; one
    /// that is off says what it narrows. A press turns it to the next value, and Shift to the one before.
    #[inline(never)]
    fn filter_chips(&self, cx: &mut Context<Self>) -> gpui_kit::Div {
        let theme = self.theme;
        let Some(one) = &self.one else { return div() };
        let narrowing = &one.sources.narrowing;
        let mut chips: Vec<gpui_kit::AnyElement> = Vec::new();
        for (place, chip) in filters::Chip::ALL.into_iter().enumerate() {
            let on = filters::said(narrowing, chip, |folder| one.sources.project_name(folder));
            let face = on.clone().unwrap_or_else(|| chip.label().to_string());
            chips.push(
                probe::named(
                    controls::chip(SharedString::from(format!("palette-filter-{}", chip.slug())), face, theme)
                        .on(Tone::Floating)
                        .selected(on.is_some())
                        .tooltip(crate::widgets::tip_for_icon(chip.about(), command_key::filter(place), theme))
                        .on_click(cx.listener(move |this, event: &ClickEvent, _, cx| this.turn_filter(chip, !event.modifiers().shift, cx))),
                    move || format!("palette-filter-{}", chip.slug()),
                )
                .into_any_element(),
            );
        }
        if !narrowing.is_open() {
            chips.push(
                probe::named(
                    controls::chip("palette-filter-reset", tr!("Reset"), theme)
                        .on(Tone::Floating)
                        .tooltip(crate::widgets::tip_for_icon(tr!("Turn every filter off"), Some(command_key::filters_off()), theme))
                        .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.reset_filters(cx))),
                    || "palette-filter-reset".to_string(),
                )
                .into_any_element(),
            );
        }
        Self::chip_strip().children(chips)
    }

    /// The row that is lit and how many rows are listed (a window test asks where a key put the light).
    #[cfg(test)]
    pub(crate) fn lit_of(&self) -> (usize, usize) {
        (self.selected, self.rows.len())
    }

    /// ⇧↵: what the row stands for is copied as text, the window says so (`PaletteEvent::Copied`), and the palette goes; a row that has no text to copy is run.
    fn copy(&mut self, at: usize, window: &mut Window, cx: &mut Context<Self>) {
        match self.rows.get(at).and_then(|row| row.entry.copy.clone()) {
            Some(text) => {
                cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string(text));
                cx.emit(PaletteEvent::Copied);
                cx.emit(PaletteEvent::Dismiss);
            }
            None => self.run(at, false, false, window, cx),
        }
    }

    fn key_down(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let keystroke = &event.keystroke;
        let m = &keystroke.modifiers;
        // A card that came up by itself is answered by a Return only once a key of its own was used in it, and not by one that is held down; a key that reaches it is that use (`controls::card_keys`).
        if let Some(used) = self.card_used {
            if keystroke.key != "enter" {
                if keystroke.key != "escape" {
                    self.card_used = Some(true);
                }
            } else if !card_takes(Keyboard::Card { used }, Moment::Return { held: event.is_held }) {
                cx.stop_propagation();
                return;
            }
        }
        // A line that is asked for is answered with Enter, and has no rows to move over.
        if let Some((what, state)) = &self.ask
            && keystroke.key == "enter"
        {
            cx.emit(PaletteEvent::Answer { what, state: state.clone(), text: self.query(cx) });
            cx.stop_propagation();
            return;
        }
        match (keystroke.key.as_str(), m.control, m.platform, m.shift) {
            // A page that was opened from another one goes back to it; the first page, and a search that was opened on its own, is put away.
            ("escape", ..) => cx.emit(if self.returns { PaletteEvent::Back } else { PaletteEvent::Dismiss }),
            // Option or Alt and a number turn the chips of the words of the Threads (`filter_by_number`), with Shift the other way round. With Control too it would be a letter's, as AltGr's is: that is left to the field.
            (digit, false, false, shift) if m.alt && self.filtering() && digit.len() == 1 && digit.as_bytes()[0].is_ascii_digit() => {
                if !digit.parse::<usize>().is_ok_and(|number| self.filter_by_number(number, shift, cx)) {
                    return;
                }
            }
            // Control and a number is the chip that has it (`chip_by_number`); with Alt too it is a letter's, as AltGr's is, and on a PC it is Go to tab's, which the window binds.
            (digit, true, false, false) if command_key::chips_by_number() && !m.alt && digit.len() == 1 && digit.as_bytes()[0].is_ascii_digit() => {
                if !digit.parse::<usize>().is_ok_and(|number| self.chip_by_number(number, window, cx)) {
                    return;
                }
            }
            ("enter", ..) => match command_key::enter(m) {
                command_key::Enter::Copy => self.copy(self.selected, window, cx),
                command_key::Enter::Run { alternate, other } => self.run_lit(alternate, other, window, cx),
            },
            ("up", ..) => self.step(-1, cx),
            ("down", ..) => self.step(1, cx),
            // Control-P and Control-N are the arrows' rows, but not with Alt too: that is AltGr on a PC, and the key under it types a letter (`ń` of a Polish keyboard, `}` of a Czech
            // and a Hungarian one) that is the field's to take, as Control-J and Control-K below leave it.
            ("p", true, ..) if !m.alt => self.step(-1, cx),
            ("n", true, ..) if !m.alt => self.step(1, cx),
            // Control-J and Control-K are the row below and the row above as Control-N and Control-P are (b4151). The window's keymap may give either key another job, and the field's own
            // line of keys has the two as no action (`app::field_keys_as`), so that whatever the key is bound to elsewhere does not run while the keyboard is in the palette.
            ("j", true, false, false) if !m.alt => self.step(1, cx),
            ("k", true, false, false) if !m.alt => self.step(-1, cx),
            // Cursor's `Ctrl+R` and `Ctrl+Shift+R` while its recent files picker is open (b3651): the next and the previous row. Only in the list of the recent paths.
            ("r", true, false, false) if self.recent_path_list && !m.alt => self.step(1, cx),
            ("r", true, false, true) if self.recent_path_list && !m.alt => self.step(-1, cx),
            // A Tab with no other key held never gets here: `tab_taken` has it before any key binding. These are the ones that have a key with it.
            ("tab", _, _, false) => self.step(1, cx),
            ("tab", _, _, true) => self.step(-1, cx),
            ("pageup", ..) => self.page("pageup", cx),
            ("pagedown", ..) => self.page("pagedown", cx),
            // Command-] and Command-[ go to the next narrowing and the one before it: the keys of the next and the previous pane, which are put out while the palette is open.
            ("]", ..) if command_key::alone(m) => self.cycle_filter(true, window, cx),
            ("[", ..) if command_key::alone(m) => self.cycle_filter(false, window, cx),
            _ => return,
        }
        cx.stop_propagation();
    }
}

/// How many letters of a Thread's name a row of the words has in its quiet line: the rest is an ellipsis.
const WORDS_TITLE: usize = 28;

/// How much of a row of the words the quiet line may take (the sentence has the rest, and it is what the row is for: the others have 45 % of
/// the card's nominal width, which does not shrink with a narrow pane, so there the sentence was left with fifty points).
const WORDS_DETAIL_SHARE: f32 = 0.40;

/// How much of a tab's row its name keeps before the quiet line gets any, now that the row ends in the sign of its agent and for how long: the name has what it needs up to this share of the row and
/// the line has all the rest (a fixed cap on the line left a name a few letters of a narrow window, for the sign took its room from the name and not from the line; a share for the line left room
/// unused beside a short name).
const TAB_TITLE_SHARE: f32 = 0.45;

/// How many rows `describe` tells of the one search: its list is in groups, and the first screenful of them is more than eight.
const DESCRIBED: usize = 16;

// ---- the one search ------------------------------------------------------------------------------------------------

/// How many of what was picked lately stand first in the list when nothing is typed.
const RECENT_SHOWN: usize = 5;

/// How many characters of a session's note its row says in the one search (`Entry::with_note`): about what "Claude Code · alpha" takes.
const NOTE_SAID: usize = 20;

fn cand(entry: &Entry) -> goto::Cand<'_> {
    // The page that a door of the settings says under its title (`Choice::SettingRow`) is for the eye: the words `terminal` are no word of the hundred rows that the page has.
    let detail = if matches!(entry.choice, Choice::SettingRow { .. }) { "" } else { entry.detail.as_deref().unwrap_or("") };
    goto::Cand { title: &entry.title, detail, keywords: &entry.keywords }
}

/// `cand` and the title that the code wrote for the row in English, which is also what a query is held up to where the window speaks another
/// language (`search_words::english_title`; none with English).
fn keyed(entry: &Entry) -> (goto::Cand<'_>, &'static str) {
    (cand(entry), english_title(entry))
}

/// What the foot says of how many rows the list has: a counted noun, so that a language that bends it by the count has its forms.
fn result_count(rows: usize) -> String {
    tr_n!(rows, "{n} result", "{n} results")
}

/// Which characters of a title are what was typed, for the letters that are drawn in the accent.
fn title_marks(query: &str, title: &str) -> Vec<usize> {
    if query.trim().is_empty() {
        return Vec::new();
    }
    // The letters of the same keys on the other layout (`ыкс` is `src`) are the ones the search found, where the query as it was typed is not in the title.
    fuzzy(query, title)
        .or_else(|| goto::other_layout(query).and_then(|other| fuzzy(&other, title)))
        .map(|(_, at)| at)
        .unwrap_or_else(|| word_marks(query, title))
}

/// The letters of a title that a query of several words has when its words are not in the title as they were typed but each begins a word of it, in any
/// order (`tab new` in `New tab`, `goto::Wanted::title_words`): the first letters of each of those words, as many as the word of the query has.
fn word_marks(query: &str, title: &str) -> Vec<usize> {
    let folded = crate::fold::fold(title);
    let chars: Vec<char> = folded.text.chars().map(lower).collect();
    let mut words: Vec<(usize, usize)> = Vec::new();
    let mut begun = None;
    for (at, ch) in chars.iter().enumerate() {
        match (boundary(*ch), begun) {
            (false, None) => begun = Some(at),
            (true, Some(from)) => {
                words.push((from, at));
                begun = None;
            }
            _ => {}
        }
    }
    if let Some(from) = begun {
        words.push((from, chars.len()));
    }
    let mut places = Vec::new();
    for word in query.split_whitespace() {
        let wanted: Vec<char> = crate::fold::fold(word).text.chars().map(lower).collect();
        let Some(ix) = words.iter().position(|&(from, to)| to - from >= wanted.len() && chars[from..from + wanted.len()] == wanted[..]) else {
            return Vec::new();
        };
        let (from, _) = words.remove(ix);
        places.extend(from..from + wanted.len());
    }
    places.sort_unstable();
    folded.original_chars(title, &places)
}

/// Which characters of the name of a file, and of the folders it is in, are what was typed: those of the name when it was the name
/// that matched, else those along the whole path.
fn path_marks(query: &str, rel: &str, by_name: bool) -> (Vec<usize>, Vec<usize>) {
    // The names of the index have `/` between the folders, and `goto` ranked the path as typed with `/` (`rank_paths_step`): a `\` typed on Windows is marked as that.
    let slashed = crate::os_paths::with_slashes(query);
    let query: &str = &slashed;
    if query.trim().is_empty() {
        return (Vec::new(), Vec::new());
    }
    let cut = rel.rfind('/').map_or(0, |slash| slash + 1);
    let (dir, name) = rel.split_at(cut);
    if by_name {
        return (title_marks(query, name), Vec::new());
    }
    let found = fuzzy(query, rel).or_else(|| goto::other_layout(query).and_then(|other| fuzzy(&other, rel)));
    let Some((_, places)) = found else {
        return (Vec::new(), Vec::new());
    };
    let dir_chars = dir.chars().count();
    // The slash that ends the folders is not shown.
    let in_dir = places.iter().copied().filter(|place| place + 1 < dir_chars).collect();
    let in_name = places.iter().filter(|place| **place >= dir_chars).map(|place| place - dir_chars).collect();
    (in_name, in_dir)
}

/// The places of the entries that are of a kind that `wanted` says yes to.
fn entries_where(entries: &[Entry], wanted: impl Fn(Kind) -> bool) -> Vec<usize> {
    entries
        .iter()
        .enumerate()
        .filter(|(_, entry)| entry.choice.kind().is_some_and(&wanted))
        .map(|(at, _)| at)
        .collect()
}

fn row_for(entry: &Entry, found: &goto::Match, query: &str, group: &'static str) -> Row {
    let matched = if found.in_title { title_marks(query, &entry.title) } else { Vec::new() };
    Row { entry: entry.clone(), matched, matched_detail: Vec::new(), group, pinned: false }
}

fn file_row(sources: &Sources, rel: &str, found: &goto::Match, query: &str, group: &'static str) -> Row {
    let root = sources.root.as_deref();
    let path = root.map_or_else(|| PathBuf::from(rel), |root| root.join(rel));
    let dir = rel.rsplit_once('/').map_or("", |(dir, _)| dir);
    let (matched, matched_detail) = path_marks(query, rel, found.in_title);
    Row { entry: Entry::file(&path, dir), matched, matched_detail, group, pinned: false }
}

fn history_row(command: &str, query: &str, group: &'static str) -> Row {
    Row { entry: Entry::history(command), matched: title_marks(query, command), matched_detail: Vec::new(), group, pinned: false }
}

/// The folder a file is in, as a person would say it, for a file that is not one of the project's.
fn parent_shown(path: &Path) -> String {
    path.parent().map(|dir| crate::projects::shown(dir, crate::procinfo::home().as_deref())).unwrap_or_default()
}

/// The entry that a key stands for, when it is still there: what the list has, a file that exists, a command that was run.
fn recalled(entries: &[Entry], key: &str) -> Option<Entry> {
    match key.split_once(':')? {
        ("file", path) => {
            let path = Path::new(path);
            // The folder is asked within a blink (`stuck_disk`): a file on a mount that does not answer is left out of the list until it does, and the list is not held by it.
            (crate::stuck_disk::is_file_in("recent_file", path) == Some(true)).then(|| Entry::file(path, &parent_shown(path)))
        }
        ("history", command) => Some(Entry::history(command)),
        _ => entries.iter().find(|entry| entry.choice.key().as_deref() == Some(key)).cloned(),
    }
}

/// The rows for what is typed in the one search, and the narrowing they were found under. `set ` narrows to the switches of the settings
/// (`set bell`), but the NAME of a command can begin with that word too (`Set up agents`): when the switches have nothing for the words
/// after it and the whole text finds rows elsewhere, those are the rows and nothing is narrowed, so a title typed as it is written is found
/// (r155: `set up agents` listed nothing since the switches became commands). Words that nothing has stay narrowed, and say so.
fn rows_for(entries: &[Entry], one: &One, query: &str) -> (Narrow, Vec<Row>) {
    let (narrow, rest) = goto::split(query);
    let rows = search(entries, one, narrow, rest);
    if narrow == Narrow::Settings && rows.is_empty() && !rest.trim().is_empty() {
        let whole = search(entries, one, Narrow::All, query.trim_start());
        if !whole.is_empty() {
            return (Narrow::All, whole);
        }
    }
    (narrow, rows)
}

/// What the plus at the end of a heading makes: a tab where the tabs are listed, a Thread where the sessions are, another computer where the computers are.
fn heading_adds(head: &str) -> Option<Command> {
    [(Kind::Tab, Command::NewTab), (Kind::Session, Command::NewChat), (Kind::Computer, Command::AddComputer)]
        .into_iter()
        .find(|(kind, _)| kind.heading() == head)
        .map(|(_, command)| command)
}

/// What a page pins at its foot (`Palette::pin_rows`): the way to make the thing that the page lists.
fn pinned_command(narrow: Narrow) -> Option<Command> {
    match narrow {
        Narrow::Tabs => Some(Command::NewTab),
        Narrow::Agents => Some(Command::NewChat),
        _ => None,
    }
}

/// The words that are looked for in what is typed: what `goto::split` leaves after a prefix, but all of it when `set ` was typed and the
/// list was not narrowed by it (`rows_for`: the whole text was a title).
fn words_of(narrow: Narrow, query: &str) -> &str {
    match goto::split(query) {
        (Narrow::Settings, _) if narrow == Narrow::All => query.trim_start(),
        (_, rest) => rest,
    }
}

/// Whether two choices are the same row for a light that is to stay on it when the rows are made again. A message of a Thread is the same message when the Thread was written to since (the size and the time
/// of its file, and so the hit that stands for it, are not what they were): it is the same agent's Thread of the same project, at the same place and beginning the same way. A message of another Thread,
/// though it says the same words, is not. Every other choice is the same when it is equal.
fn same_row(then: &Choice, now: &Choice) -> bool {
    match (then, now) {
        (Choice::Words(then), Choice::Words(now)) => then.product == now.product && then.id == now.id && then.cwd == now.cwd && then.place == now.place && then.anchor == now.anchor,
        _ => then == now,
    }
}

/// The rows for what is typed, and what narrows it.
fn search(entries: &[Entry], one: &One, narrow: Narrow, rest: &str) -> Vec<Row> {
    if narrow == Narrow::Help {
        return Narrow::PREFIXED.iter().map(|narrow| Row::plain(Entry::prefix(*narrow))).collect();
    }
    match (narrow, rest.trim().is_empty()) {
        (Narrow::All, true) => at_hand(entries, one),
        (Narrow::All, false) => across(entries, one, rest),
        (narrow, true) => all_of(entries, one, narrow),
        (narrow, false) => within(entries, one, narrow, rest),
    }
}

/// Nothing typed: what was picked lately; then what is at hand (the tabs, the latest sessions); then the groups as they were. A group
/// that is cut says so in its last row. The files and the history are not listed: there are too many, and they are looked for.
fn at_hand(entries: &[Entry], one: &One) -> Vec<Row> {
    let recent: Vec<Entry> = one.recent.iter().filter_map(|key| recalled(entries, key)).take(RECENT_SHOWN).collect();
    let shown: Vec<String> = recent.iter().filter_map(|entry| entry.choice.key()).collect();
    let mut rows: Vec<Row> = recent.into_iter().map(|entry| Row::grouped(entry, tr!("Recent"))).collect();
    for kind in goto::EMPTY_ORDER {
        // What stands in the recent ones is not shown twice.
        let own: Vec<&Entry> = entries
            .iter()
            .filter(|entry| entry.choice.kind() == Some(kind) && !entry.choice.quiet_at_rest())
            .filter(|entry| !entry.choice.key().is_some_and(|key| shown.contains(&key)))
            .collect();
        let most = goto::most_rows(kind, goto::How::Empty);
        rows.extend(own.iter().take(most).map(|entry| Row::grouped((*entry).clone(), kind.heading())));
        if own.len() > most {
            rows.push(Row::grouped(Entry::more(kind, own.len() - most), kind.heading()));
        }
    }
    rows
}

/// Words typed, no prefix: every kind looks, and the groups come by their best match, each with its best three and a row for the rest.
fn across(entries: &[Entry], one: &One, query: &str) -> Vec<Row> {
    let most = goto::most_rows(Kind::Agent, goto::How::Typed);
    // What was picked lately is first among the entries, so that of two that match as well it is the one that wins.
    let lately = |entry: &Entry| {
        entry.choice.key().and_then(|key| one.recent.iter().position(|kept| *kept == key)).unwrap_or(usize::MAX)
    };
    // The kind, how well its best row matched, the rows, how many more it has.
    let mut groups: Vec<(Kind, i32, Vec<Row>, usize)> = Vec::new();
    for kind in [Kind::Agent, Kind::Command, Kind::Computer, Kind::Setup, Kind::Tab, Kind::Pane, Kind::Project, Kind::Session] {
        let mut at = entries_where(entries, |own| own == kind);
        at.sort_by_key(|&place| lately(&entries[place]));
        // The tabs that are open, and their panes, are listed for what the words mean of them, not for letters strewn through their names (`build96`, t8); a list
        // narrowed to tabs (`#`), which a person asked for, still finds one that way.
        let reach = if matches!(kind, Kind::Tab | Kind::Pane) { goto::Reach::Meant } else { goto::Reach::Any };
        let (ranked, top) = door_order::rank_kind(entries, &at, query, most, reach);
        if !ranked.best.is_empty() {
            let rows = ranked.best.iter().map(|found| row_for(&entries[at[found.at]], found, query, kind.heading())).collect();
            groups.push((kind, top, rows, ranked.total - ranked.best.len()));
        }
    }
    let files = goto::rank_paths(query, &one.sources.files, most);
    if let Some(first) = files.best.first() {
        let rows = files
            .best
            .iter()
            .map(|found| file_row(&one.sources, &one.sources.files[found.at], found, query, Kind::File.heading()))
            .collect();
        groups.push((Kind::File, first.score, rows, files.total - files.best.len()));
    }
    let lines = goto::rank_lines(query, &one.sources.history, most);
    if let Some(first) = lines.best.first() {
        let rows = lines.best.iter().map(|found| history_row(&one.sources.history[found.at], query, Kind::History.heading())).collect();
        groups.push((Kind::History, first.score, rows, lines.total - lines.best.len()));
    }
    let mut tops: Vec<(Kind, i32)> = groups.iter().map(|(kind, top, ..)| (*kind, *top)).collect();
    goto::order_groups(&mut tops);
    let mut rows = Vec::new();
    for (kind, _) in tops {
        if let Some(group) = groups.iter_mut().find(|group| group.0 == kind) {
            rows.append(&mut group.2);
            if group.3 > 0 {
                rows.push(Row::grouped(Entry::more(kind, group.3), kind.heading()));
            }
        }
    }
    // What was said in the Threads is looked for after all the rest, and shown under it whatever the rest matched as well as: a title that
    // matches is always above a message that does. A Thread that is among the rows above by its title is not said again by the first thing
    // its person said, which that title is made of: it comes up here only for what else was said in it.
    let titled: Vec<(crate::sessions::Product, String)> = rows
        .iter()
        .filter_map(|row| match &row.entry.choice {
            Choice::Session(past) => Some((past.product, past.id.clone())),
            _ => None,
        })
        .collect();
    if let Some(found) = words_found(one, query, goto::most_rows(Kind::Words, goto::How::Typed), &titled, false) {
        let now = crate::sessions::wall_now();
        rows.extend(found.hits.iter().map(|hit| words_row(hit, now, Kind::Words.heading(), &one.sources)));
        if found.more > 0 {
            rows.push(Row::grouped(Entry::more(Kind::Words, found.more), Kind::Words.heading()));
        }
    }
    rows
}

/// The Threads that say the words that are typed, one message for each Thread, the best first, when the index of the words is there and
/// the query has words in it that are looked for (a single letter is not).
///
/// What this window may look through (`Sources::scope`) is asked wherever the words are looked for. What the chips narrow it to (`Sources::narrowing`) is asked only in the list of the words
/// (`narrowed`), which is where the chips stand; and what that look found to choose from is kept for them (`Looked`), whether or not it found a Thread.
fn words_found(one: &One, query: &str, most: usize, titled: &[(crate::sessions::Product, String)], narrowed: bool) -> Option<crate::session_index::Found> {
    let index = one.sources.words.as_ref()?;
    let Some(words) = crate::session_index::Words::parse(query) else {
        if narrowed {
            one.sources.looked.found(&crate::session_index::Facets::default());
        }
        return None;
    };
    let open = crate::session_index::Narrowing::default();
    let ask = crate::session_index::Ask {
        words: &words,
        most,
        titled,
        carried: &one.sources.carried,
        narrowing: if narrowed { &one.sources.narrowing } else { &open },
        scope: one.sources.scope.as_deref(),
    };
    let found = index.search_asked(&ask);
    if narrowed {
        one.sources.looked.found(&found.facets);
    }
    (!found.hits.is_empty()).then_some(found)
}

fn words_row(hit: &crate::session_index::Hit, now: SystemTime, group: &'static str, sources: &Sources) -> Row {
    Row { entry: Entry::words(hit, now, &sources.project_name(Path::new(&hit.cwd))), matched: hit.marks.clone(), matched_detail: Vec::new(), group, pinned: false }
}

/// A prefix and nothing after it: all there is of that kind. The files are those that were picked before: the rest of them are looked
/// for, not listed.
fn all_of(entries: &[Entry], one: &One, narrow: Narrow) -> Vec<Row> {
    match narrow {
        Narrow::Files => one
            .recent
            .iter()
            .filter(|key| key.starts_with("file:"))
            .filter_map(|key| recalled(entries, key))
            .map(Row::plain)
            .collect(),
        Narrow::History => {
            one.sources.history.iter().take(goto::NARROWED_MOST).map(|command| Row::plain(Entry::history(command))).collect()
        }
        // Sessions, which are what is gone back to, before the agents, which are started.
        Narrow::Agents => {
            let mut at = entries_where(entries, |kind| narrow.wants(kind));
            at.sort_by_key(|place| entries[*place].choice.kind() != Some(Kind::Session));
            at.into_iter().map(|place| Row::plain(entries[place].clone())).collect()
        }
        // `set ` and nothing after it: every switch there is, by the state it is in.
        Narrow::Settings => entries.iter().filter(|entry| entry.choice.is_setting()).cloned().map(Row::plain).collect(),
        _ => entries_where(entries, |kind| narrow.wants(kind))
            .into_iter()
            .filter(|&at| !entries[at].choice.quiet_at_rest())
            .map(|at| Row::plain(entries[at].clone()))
            .collect(),
    }
}

/// A prefix and words: the best of that kind, flat, up to a screenful of screens.
fn within(entries: &[Entry], one: &One, narrow: Narrow, query: &str) -> Vec<Row> {
    let most = goto::NARROWED_MOST;
    match narrow {
        Narrow::Files => goto::rank_paths(query, &one.sources.files, most)
            .best
            .iter()
            .map(|found| file_row(&one.sources, &one.sources.files[found.at], found, query, ""))
            .collect(),
        Narrow::History => goto::rank_lines(query, &one.sources.history, most)
            .best
            .iter()
            .map(|found| history_row(&one.sources.history[found.at], query, ""))
            .collect(),
        Narrow::Words => {
            let now = crate::sessions::wall_now();
            words_found(one, query, most, &[], true).map(|found| found.hits.iter().map(|hit| words_row(hit, now, "", &one.sources)).collect()).unwrap_or_default()
        }
        // `set bell`: the words are looked for among the switches, whose own words (what the page says of each) find them as well.
        // They are a table with the page's own order: the words decide, not the length of a name (`rank_table`, b596).
        Narrow::Settings => {
            let at: Vec<usize> = (0..entries.len()).filter(|&place| entries[place].choice.is_setting()).collect();
            let mut ranked = goto::rank_table(query, at.iter().map(|&place| cand(&entries[place])), most);
            // The switch that sets what was typed is above the door to the row of the same words (`set done sound`: Return turns the sound on).
            door_order::switches_above_doors(&mut ranked.best, entries, &at, query);
            ranked.best.iter().map(|found| row_for(&entries[at[found.at]], found, query, "")).collect()
        }
        _ => {
            let at = entries_where(entries, |kind| narrow.wants(kind));
            door_order::rank_kind(entries, &at, query, most, goto::Reach::Any)
                .0
                .best
                .iter()
                .map(|found| row_for(&entries[at[found.at]], found, query, ""))
                .collect()
        }
    }
}

/// What a row is called by in scripts (`ctl palette-session-0`): its kind, and its place among the rows of that kind.
fn probe_name(choice: &Choice, counts: &mut HashMap<&'static str, usize>) -> String {
    let kind = match choice {
        Choice::More { narrow, .. } => return format!("palette-more-{}", narrow.slug()),
        Choice::Prefix(narrow) => return format!("palette-prefix-{}", narrow.slug()),
        // `ctl nav-back`, `ctl nav-forward`, `ctl focus-next-area`, `ctl focus-previous-area` (build99): not counted among the commands, whose places
        // stay as they were.
        Choice::Command(Command::GoBack) => return "nav-back".to_string(),
        Choice::Command(Command::GoForward) => return "nav-forward".to_string(),
        Choice::Command(Command::NextArea) => return "focus-next-area".to_string(),
        Choice::Command(Command::PreviousArea) => return "focus-previous-area".to_string(),
        // `ctl palette-mute-tab` (b4152): the one row that mutes the tab in front and lets it speak again; not counted among the commands either.
        Choice::Command(Command::MuteTab) => return "palette-mute-tab".to_string(),
        // `ctl palette-stop-agent`: the row that stops the Thread in front by name, running or not (it is quiet while nothing runs); not counted among the commands either.
        Choice::Command(Command::StopAgent) => return "palette-stop-agent".to_string(),
        // `ctl palette-show-automations`: the row that opens the list of the automations; not counted among the commands either, so that the names of the rows after it do not move.
        Choice::Command(Command::ShowAutomations) => return "palette-show-automations".to_string(),
        // `ctl palette-change-model`: the row that opens the menu of the model's chip over a Thread; not counted among the commands either, so that the names of the rows after it do not move.
        Choice::Command(Command::ChangeModel) => return "palette-change-model".to_string(),
        // `ctl palette-explain-shortcut`: the row that waits for one press and says what it would do; not counted among the commands either, so that the names of the rows after it do not move.
        Choice::Command(Command::ExplainShortcut) => return "palette-explain-shortcut".to_string(),
        // `ctl palette-resume-at-reset` and `ctl palette-compact-context`: the rows that press `Resume at` of the limit line and `Compact context` of the ring's tray over a Thread; not counted among the
        // commands either, so that the names of the rows after them do not move.
        Choice::Command(Command::ResumeAtReset) => return "palette-resume-at-reset".to_string(),
        Choice::Command(Command::CompactContext) => return "palette-compact-context".to_string(),
        // `ctl palette-fix-ci`, `ctl palette-merge` and `ctl palette-bring-back`: the rows that press `Fix CI`, `Merge` and `Bring back` of the Board's card; not counted among the commands either (the names of
        // the buttons themselves are `board-fix-ci-N`, `board-merge-N` and `board-bring-back-N-M`).
        Choice::Command(Command::BoardFixCi) => return "palette-fix-ci".to_string(),
        Choice::Command(Command::BoardMerge) => return "palette-merge".to_string(),
        Choice::Command(Command::BoardBringBack) => return "palette-bring-back".to_string(),
        // `ctl palette-restart-agent`: the row that begins the agent of the Thread in front again; not counted among the commands either, so that the names of the rows after it do not move.
        Choice::Command(Command::RestartAgent) => return "palette-restart-agent".to_string(),
        // `ctl palette-connection-help`: the row that opens the sheet for the Thread in front; not counted among the commands either.
        Choice::Command(Command::ConnectionHelp) => return "palette-connection-help".to_string(),
        // `ctl palette-new-assistant` and `ctl palette-talk-to-assistant`: the rows of the assistants; not counted among the commands either, so that the names of the rows after them do not move.
        Choice::Command(Command::NewAssistant) => return "palette-new-assistant".to_string(),
        Choice::Command(Command::TalkToAssistant) => return "palette-talk-to-assistant".to_string(),
        Choice::Scheme(_) => "scheme",
        Choice::Style(_) => "style",
        Choice::Pick { .. } => "value",
        Choice::KeyHelp(_) => "key",
        Choice::Closed(_) => "closed",
        Choice::Prompt(_) => "prompt",
        Choice::Schedule(_) => "schedule",
        // `ctl palette-profile-0`: the rows of the profiles, counted by themselves so that no agent's row changes its place when a profile is made.
        Choice::Profile(_) => "profile",
        // `ctl palette-port-forward-0`: the rows of `Close a port forward...` and of `Keep a port forward...`, the lowest port there first.
        Choice::Forward { .. } => "port-forward",
        Choice::Revision { .. } => "revision",
        Choice::RecentPath(_) => "recent-path",
        Choice::GoToFolder(_) => "go-to-folder",
        Choice::RecentDirectory(_) => "recent-directory",
        Choice::OpenFolder(_) => "open-folder-in-tab",
        // `ctl palette-move-to-project-0`: the rows of `Move tab to project...`, in the order the headings of the list are in.
        Choice::MoveTabTo { .. } => "move-to-project",
        // `ctl palette-continue-in-project-0`: the rows of `Continue in project...`, the projects in the order the list puts them in.
        Choice::ContinueIn { .. } => "continue-in-project",
        // `ctl palette-task-0`: the rows of what was found in the tasks of assistants (`=`), in the order they are listed.
        Choice::Task(_) => "task",
        // `ctl palette-assistant-0`: the rows of `Talk to assistant...`, in the order the sidebar lists them.
        Choice::Assistant(_) => "assistant",
        // `ctl palette-move-pane-to-0`: the rows of `Move pane to tab...`, the other tabs in the order of the row; `ctl palette-move-pane-to-new` is the row that a typed name makes at the foot of that list.
        Choice::MovePaneTo { .. } => "move-pane-to",
        Choice::MovePaneToNewTab { .. } => return "palette-move-pane-to-new".to_string(),
        // `ctl palette-layout-0`: the layouts of `Layouts...`, in the order they were made; `ctl palette-layout-delete-0` the rows of `Delete layout...`; `ctl palette-layout-save` the row that a typed name makes at the foot of the page and
        // `ctl palette-layout-back` the one that puts back what the last switch took away.
        Choice::Layout(crate::named_layouts::Pick::Save(_)) => return "palette-layout-save".to_string(),
        Choice::Layout(crate::named_layouts::Pick::Undo) => return "palette-layout-back".to_string(),
        Choice::Layout(crate::named_layouts::Pick::Delete(_)) => "layout-delete",
        Choice::Layout(crate::named_layouts::Pick::Switch(_)) => "layout",
        // `ctl palette-compare-0`: the panes of the other tabs in `Compare with...`, in the order of the row; `ctl palette-compare-end` is the row that puts the two panes back.
        Choice::Compare(crate::compare::Pick::End) => return "palette-compare-end".to_string(),
        Choice::Compare(crate::compare::Pick::Begin { .. }) => "compare",
        // `ctl palette-screen-link-0`: the rows of `Open a link on the screen...`, the one nearest the foot of the screen first.
        Choice::ScreenLink(_) => "screen-link",
        // `ctl palette-join-0`: the rows of `Join a session...`, in the order they are listed.
        Choice::Join(_) => "join",
        // `ctl palette-thread-on-0`: the rows of `New Thread on computer...`, in the order they are listed.
        Choice::ThreadOn(_) => "thread-on",
        // `ctl palette-family-parent`: they are not counted among the commands, whose places stay as they were.
        Choice::Family { started: false, .. } => return "palette-family-parent".to_string(),
        Choice::Family { started: true, .. } => return "palette-family-started".to_string(),
        // `ctl palette-plugin-stand-hello`: a plugin's commands are not counted among the commands either.
        Choice::PluginCommand { plugin, command } => return format!("palette-plugin-{plugin}-{command}"),
        // `ctl palette-plugin-panel-stand-main`: the way to a plugin's tab.
        Choice::PluginPanel { plugin, panel } => return format!("palette-plugin-panel-{plugin}-{panel}"),
        // `ctl palette-thread-settings`: not counted among the commands either.
        Choice::ThreadSettings => return "palette-thread-settings".to_string(),
        // `ctl palette-show-running`: not counted among the commands either.
        Choice::ShowRunning => return "palette-show-running".to_string(),
        // `ctl palette-disconnect-studio`: by the computer's name (b4147).
        Choice::Disconnect(name) => return format!("palette-disconnect-{}", crate::probe::slug(name, || "computer".to_string())),
        // `ctl palette-remove-computer-studio`: by the computer's name (b5107).
        Choice::ForgetComputer(name) => return format!("palette-remove-computer-{}", crate::probe::slug(name, || "computer".to_string())),
        // `ctl palette-reconnect-studio`: by the computer's name, in the navigator of the panes.
        Choice::Reconnect(name) => return format!("palette-reconnect-{}", crate::probe::slug(name, || "computer".to_string())),
        // `ctl palette-set-told-bell`: by the name the page gives the switch; not counted among the commands either.
        Choice::Setting { id, .. } => return format!("palette-set-{id}"),
        // `ctl palette-setting-row-terminal-ligatures`: by the page and the title of the row; not counted among the commands either.
        Choice::SettingRow { page, title, .. } => {
            return format!("palette-setting-row-{}-{}", format!("{page:?}").to_lowercase(), crate::probe::slug(title, || "row".to_string()));
        }
        // `ctl palette-key-mode-panes`: not counted among the commands either.
        Choice::KeyMode(name) => return format!("palette-key-mode-{}", crate::probe::slug(name, || "mode".to_string())),
        // `ctl palette-text-0` is a file that the look into the text of the files found and `ctl palette-line-0` a line of one: each is counted by itself.
        Choice::Text { head: true, .. } => "text",
        Choice::Text { head: false, .. } => "line",
        // `ctl palette-shell-git-bash`: by the shell's name; not counted among the commands either.
        Choice::Shell(shell) => return format!("palette-shell-{}", crate::probe::slug(&shell.name, || "shell".to_string())),
        // `ctl palette-pick-0` is the first row of a plugin's list (each is counted by itself), `ctl palette-pick-other` the one that takes the typed words and `ctl palette-pick-done` the one that ends a list of many.
        Choice::PromptItem(_) => "pick",
        Choice::PromptOther => return "palette-pick-other".to_string(),
        Choice::PromptDone => return "palette-pick-done".to_string(),
        other => other.kind().map_or("row", Kind::slug),
    };
    let place = counts.entry(kind).or_insert(0);
    let name = format!("palette-{kind}-{place}");
    *place += 1;
    name
}

/// Entries that match the query, best first. With nothing typed, all of them
/// in the order given.
///
/// A title that the query follows closely comes first, then a word of the
/// keywords or of the second line that the query begins, and last a title in
/// which the letters are only scattered: those are found, but never above a
/// better kind of match (see `goto::rank`).
fn rank(entries: &[Entry], query: &str) -> Vec<Hit> {
    goto::rank_keyed(query, entries.iter().map(keyed), usize::MAX, goto::Reach::Any)
        .best
        .iter()
        .map(|found| Hit {
            entry: found.at,
            matched: if found.in_title { title_marks(query, &entries[found.at].title) } else { Vec::new() },
        })
        .collect()
}

/// Whether the letters of `query` appear in `text` in order, and how well:
/// runs of letters, and letters that start a word, score higher. Also which
/// characters of the text matched.
pub fn fuzzy(query: &str, text: &str) -> Option<(i32, Vec<usize>)> {
    // Both are held up in the one form (`fold`), so that a letter written as itself and the same letter written as a letter and its mark are
    // one letter; the places are told of the text as it was given, every character of a letter that was two (the letters drawn in the accent).
    let (query_folded, text_folded) = (crate::fold::fold(query), crate::fold::fold(text));
    let (score, places) = fuzzy_folded(&query_folded.text, &text_folded.text)?;
    Some((score, text_folded.original_chars(text, &places)))
}

// ---- drawing ---------------------------------------------------------------

/// How wide the card is for a title of `longest` characters: the icon, the padding and the longest thing a row ends in, around the
/// words; never under `MIN_WIDTH`, never over `MAX_WIDTH`.
fn fit_width(longest: usize, mono: bool) -> f32 {
    let letter = if mono { 7.8 } else { 7.4 };
    (longest as f32 * letter + 236.0).clamp(MIN_WIDTH, MAX_WIDTH)
}

/// What stands at the right of a command's row: a check when its mode is on, what it is set to, its keys, a chevron when it
/// opens a list. Nothing when it has none of these.
fn command_trailing(command: Command, show: &Show) -> Trailing {
    let keys = command.shortcut().map(str::to_string);
    let chevron = command.opens_a_list();
    if keys.is_none() && !chevron && *show == Show::Nothing {
        return Trailing::None;
    }
    Trailing::Command { show: show.clone(), keys, chevron }
}

/// What stands at the right of the line that switches the pane in front between its Thread and its own screen: the key of the switch (`switch-form`),
/// or nothing where a person took the key away.
fn switch_trailing() -> Trailing {
    match crate::keymap::live::shown("switch-form") {
        "" => Trailing::None,
        keys => Trailing::Command { show: Show::Nothing, keys: Some(keys.to_string()), chevron: false },
    }
}

/// Where each row of the list ends, counted from the top of its rows: a heading and a row are as tall as `rows::layout` says (a row with a subtitle is taller than one without). The list is cut at one of
/// these (`list_height`), so that what is in sight at the top ends on a whole row and never in the middle of one.
fn row_stops(lines: &[Line]) -> Vec<f32> {
    let rows::Layout { heights, row_place, .. } = rows::layout(lines);
    let mut at = 0.0;
    let ends: Vec<f32> = heights
        .iter()
        .map(|height| {
            at += height;
            at
        })
        .collect();
    row_place.into_iter().map(|place| ends[place]).collect()
}

/// A query cut into the character that names its mode and the words after it, for the modes that a chip says (`Palette::prefix`): the seven prefixes, and `?` while nothing follows it. Spaces
/// before the character are not kept, as `goto::split` does not count them.
fn mode_of(text: &str) -> Option<(char, &str)> {
    let text = text.trim_start();
    let mut chars = text.chars();
    let first = chars.next()?;
    let words = chars.as_str();
    let named = Narrow::PREFIXED.iter().any(|narrow| narrow.prefix() == Some(first));
    (named || (first == '?' && words.trim().is_empty())).then_some((first, words))
}

/// How tall the list is for rows that end at `stops`: all of them and the room round them when they are `IN_SIGHT` or fewer, and else the first `IN_SIGHT` of them and the room above, so that
/// the last row in sight ends where the list does. The rows that come after are a scroll away; a row is cut only in the middle of one.
fn list_height(stops: &[f32]) -> f32 {
    match stops.get(IN_SIGHT) {
        Some(_) => controls::SM + stops[IN_SIGHT - 1],
        None => stops.last().copied().unwrap_or(0.0) + 2.0 * controls::SM,
    }
}

/// How far under the top of the window the card begins: a seventh of the window, and 56 points at the least.
fn card_top(window_height: f32) -> f32 {
    (window_height * 0.14).max(56.0)
}

/// What the card holds besides its list: the field's row, the chips of the prefixes under it while they are shown, the two dividers and the foot.
fn card_apart(prefixes: bool) -> f32 {
    const PREFIXES: f32 = 24.0 + controls::SM;
    measure::FIELD + if prefixes { PREFIXES } else { 0.0 } + 2.0 + measure::FOOT
}

/// How tall the list is in a window `window_height` high: as `list_height` says, but never so tall that the card's foot stands under the window's edge, with a gap of one `LG`
/// where the card ends. `below` is the room of the rows pinned under the list, which the list leaves them. Where that is less, it is the rows that end inside the room, and a window too low for two of them still gives the list two.
fn list_shown(stops: &[f32], window_height: f32, prefixes: bool, below: f32) -> f32 {
    let room = window_height - card_top(window_height) - controls::LG - card_apart(prefixes) - below;
    let whole = list_height(stops);
    if whole <= room {
        return whole;
    }
    let fit = stops.iter().take_while(|stop| controls::SM + **stop <= room).count().max(2).min(stops.len());
    fit.checked_sub(1).and_then(|last| stops.get(last)).map_or(whole, |stop| controls::SM + stop)
}

/// The picture of a row: the one it was given, else its kind's.
fn icon_of(entry: &Entry) -> &'static str {
    entry.logo.unwrap_or_else(|| icon_for(&entry.choice))
}

fn icon_for(choice: &Choice) -> &'static str {
    match choice {
        // An agent that is known has its own logo.
        Choice::Agent(agent) => crate::mark::auto_logo(&agent.name).unwrap_or(assets::BOT),
        Choice::Command(_) | Choice::Rebind(_) | Choice::KeyHelp(_) => assets::ZAP,
        Choice::Tab(_) | Choice::Pane(_) | Choice::History(_) | Choice::Closed(_) | Choice::MovePaneTo { .. } => assets::PROMPT,
        Choice::MovePaneToNewTab { .. } => assets::PLUS,
        Choice::Layout(crate::named_layouts::Pick::Save(_)) => assets::PLUS,
        Choice::Layout(crate::named_layouts::Pick::Delete(_)) => assets::TRASH,
        Choice::Layout(_) | Choice::Compare(_) => assets::SPLIT_RIGHT,
        Choice::Machine(_) | Choice::SshHost(_) | Choice::ThreadOn(_) | Choice::Reconnect(_) => assets::SERVER,
        Choice::Disconnect(_) => assets::PLUG,
        Choice::ForgetComputer(_) => assets::TRASH,
        Choice::Schedule(_) => assets::PLAY,
        Choice::Forward { .. } => assets::PLUG,
        Choice::Revision { .. } => assets::HISTORY,
        Choice::Teach(_) | Choice::Switch { .. } | Choice::Profile(_) => assets::BOT,
        // The two ways along a family go to an agent: the mark of an agent, not the sign of a git branch.
        Choice::Family { .. } => assets::BOT,
        Choice::PluginCommand { .. } | Choice::PluginPanel { .. } | Choice::KeyMode(_) => assets::ZAP,
        // The picture that the Terminal has in the menu of the plus: the row opens one.
        Choice::Shell(_) | Choice::ShowRunning => assets::TERMINAL,
        Choice::ThreadSettings | Choice::Setting { .. } | Choice::SettingRow { .. } => assets::SETTINGS,
        Choice::Setup(Setup::Doctor) => assets::CHECK,
        Choice::Setup(_) => assets::ZAP,
        Choice::Project(_) => assets::FOLDER,
        // A scheme is drawn as its colours (`Swatch`), not with an icon.
        Choice::Scheme(_) => assets::ZAP,
        Choice::Style(_) | Choice::Pick { .. } => assets::SETTINGS,
        Choice::Session(past) => crate::mark::auto_logo(past.product.key()).unwrap_or(assets::BOT),
        Choice::Words(hit) => crate::mark::auto_logo(hit.product.key()).unwrap_or(assets::BOT),
        // A session that runs wears its agent's mark, as the row of an earlier one does.
        Choice::Join(running) => crate::mark::auto_logo(running.product.key()).unwrap_or(assets::BOT),
        Choice::File(_) | Choice::Text { .. } => assets::FILE,
        Choice::More { .. } => assets::CHEVRON_RIGHT,
        Choice::Prefix(_) => assets::SEARCH,
        Choice::Prompt(_) => assets::PROMPT,
        // A row says whether it is a folder or a file by its own logo (`Entry::recent_path`); this is what a row that has none would get.
        Choice::RecentPath(_) => assets::FILE,
        Choice::GoToFolder(_) => assets::FOLDER,
        Choice::RecentDirectory(_) => assets::FOLDER,
        Choice::OpenFolder(_) => assets::FOLDER,
        Choice::MoveTabTo { .. } => assets::FOLDER,
        Choice::ContinueIn { .. } => assets::FOLDER,
        // A task wears the mark of the agent that was given it, as the words found in a Thread wear the mark of the Thread's agent.
        Choice::Task(hit) => crate::mark::auto_logo(&hit.executor.agent).unwrap_or(assets::BOT),
        Choice::Assistant(_) => assets::BOT,
        // A row of a plugin's list wears the picture that the plugin named for it (`Entry::logo`), and this one when it named none.
        Choice::PromptItem(_) => assets::CHEVRON_RIGHT,
        Choice::PromptOther => assets::PLUS,
        Choice::PromptDone => assets::CHECK,
        // Each row says what kind of link it is by its own logo (`Entry::screen_link`); this is what one that has none would get.
        Choice::ScreenLink(_) => assets::LINK,
    }
}

/// Merges matched positions into character ranges, as byte ranges of `text`.
fn highlight_ranges(text: &str, matched: &[usize]) -> Vec<Range<usize>> {
    let offsets: Vec<usize> = text
        .char_indices()
        .map(|(at, _)| at)
        .chain(std::iter::once(text.len()))
        .collect();
    let mut ranges: Vec<Range<usize>> = Vec::new();
    for &at in matched {
        let Some(&start) = offsets.get(at) else {
            continue;
        };
        let Some(&end) = offsets.get(at + 1) else {
            continue;
        };
        match ranges.last_mut() {
            Some(last) if last.end == start => last.end = end,
            _ => ranges.push(start..end),
        }
    }
    ranges
}

/// What a row of the palette is, ready to be drawn.
struct Line {
    /// The heading this row begins a group under.
    group: Option<&'static str>,
    title: SharedString,
    /// Which pieces of the title are what was typed, as byte ranges.
    ranges: Vec<Range<usize>>,
    detail: Option<SharedString>,
    /// Which pieces of the second line are what was typed (the folders of a file).
    detail_ranges: Vec<Range<usize>>,
    icon: &'static str,
    /// It asks something of the user.
    urgent: bool,
    /// The colour of its project.
    tint: Option<Hsla>,
    /// The second line says how it stands (`Needs you`, `working 5m`): a row of an agent, a session or a live tab. A long title gives way
    /// to it, and it is never cut.
    standing: bool,
    /// The row has nothing to act on now (`Show::Off`): its title is in the quiet ink, and the second line says why.
    dim: bool,
    /// The second line is a short label of where the row lives (the page of a setting, the key that narrows to the rest of a group): it stands at the end of the title's line, as how a row
    /// stands does, and does not make the row taller (`rows::is_label`).
    label: bool,
    /// A message that the words were found in: its quiet line has less room than the others', so that the sentence is read.
    words: bool,
    /// The title is a command line: written in the font of the terminal.
    mono: bool,
    /// The second line is the folders of a file (`rows::is_path`): too long, it is cut in the middle.
    path: bool,
    /// The title is a line of a file that says the words typed after `%`: written in the font of the terminal, with no tile before it (its
    /// place is kept, so that the line stands under the name of its file) and the whole room of the row to itself.
    text: bool,
    /// What stands in place of the icon, for a scheme: how it looks.
    swatch: Option<Swatch>,
    trailing: Trailing,
    /// How the agent in a tab or a pane stands: the sign of what it is doing and the age of that, before the keys that the row ends in.
    state: Option<Standing>,
    /// It stands at the foot of the page, under the rows that scroll, and has no second line (`pin_rows`).
    pinned: bool,
    /// What a script calls it by.
    probe: String,
    /// What it says when the pointer rests on it: a title and a line more.
    tip: Option<(SharedString, SharedString)>,
    /// The command it is the row of: the one that a `Set shortcut` chip or a recorded key is for.
    command: Option<Command>,
}

/// A scheme in little: its ground, and the colours it is known by. The picker's rows wear it as a tile, and the select of a look in the
/// settings (`settings_ui/theme_pair.rs`) wears the same tile smaller before the name of each look.
#[derive(Clone, Copy)]
pub(crate) struct Swatch {
    ground: Hsla,
    dots: [Hsla; 4],
}

impl Swatch {
    /// The tile that stands where an icon would, `side` points to a side: the ground of the scheme, and its colours as four dots. No line goes round it: a
    /// ground that is the sheet's own tone is a tile of dots, which says as much. Its parts are in the proportion they have at 24 (the room round the dots, the gap, the dots).
    pub(crate) fn sized(self, side: f32) -> gpui_kit::Div {
        let scale = side / 24.0;
        div()
            .size(px(side))
            .flex_none()
            .flex()
            .flex_wrap()
            .items_center()
            .justify_center()
            .content_center()
            .gap(px(2.0 * scale))
            .p(px(5.0 * scale))
            .shaped(crate::design::Form::Chip)
            .bg(self.ground)
            .children(self.dots.map(|dot| div().size(px(5.0 * scale)).shaped(crate::design::Form::Round).bg(dot)))
    }

    pub(crate) fn of(scheme: &Scheme) -> Swatch {
        let term = &scheme.term;
        let ansi = |at: usize| crate::theme::to_hsla(term.ansi[at]);
        Swatch {
            ground: crate::theme::to_hsla(term.bg),
            // accent: own-colour — the swatch of a look in the list of looks shows that look's own accent
            dots: [Theme::from_scheme(scheme).accent, ansi(1), ansi(2), ansi(4)],
        }
    }
}

/// The forms an agent can be started in: its own screen and a chat are two forms of one agent, and most agents have both. A row
/// says so in words, and the foot says which key starts the other one, where it used to name only the form that `↵` starts
/// (`Entry::detail`), which made Claude Code look like a screen and nothing else, and omp like a chat and nothing else.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Forms {
    /// Both: `↵` starts the first, `⌥↵` the other.
    Both { first: Form },
    /// Only this one, as dsh is only a chat and Aider only a screen.
    Only(Form),
}

impl Forms {
    fn of(agent: &Agent) -> Forms {
        let first = crate::agents::form_of(&agent.command);
        if agent.twin.is_some() { Forms::Both { first } } else { Forms::Only(first) }
    }

    /// What the second line of the row says before the command.
    fn words(self) -> &'static str {
        match self {
            Forms::Both { .. } => tr!("Thread & Terminal"),
            Forms::Only(Form::Chat) => tr!("Thread only"),
            Forms::Only(Form::Terminal) => tr!("Terminal only"),
        }
    }

    /// What `↵` does with the row: it starts the agent in a new tab, and one that is only a chat in a new chat. Like every word of the foot it is the
    /// English text, a key: the foot says it in the language of the window (`foot_hint`) and names its probe by it.
    fn enter(self) -> &'static str {
        match self {
            Forms::Only(Form::Chat) => tr_const!("new Thread"),
            _ => tr_const!("new tab"),
        }
    }

    /// What the keys do with the row that is chosen: `↵` and `⌘↵` start the form it is, and `⌥↵` the other when it has one.
    fn keys(self) -> Vec<(&'static str, &'static str)> {
        let mut keys = vec![("\u{21b5}", self.enter()), (command_key::split(), tr_const!("split"))];
        if let Forms::Both { first } = self {
            keys.push((command_key::other_form(), if first.other() == Form::Chat { tr_const!("as Thread") } else { tr_const!("in terminal") }));
        }
        keys
    }
}

/// The second line of an agent's row as it is drawn: the forms it can be started in. The command that starts it is not said: the name of the row is
/// that already. `Entry::detail` is not this: it says the form that `↵` starts, which is what the search and the text of a script's `describe` read,
/// so it stays as it was.
fn agent_detail(agent: &Agent) -> String {
    Forms::of(agent).words().to_string()
}

/// The second line of a row as it is drawn, and which pieces of it are what was typed. An agent's row that says what
/// `Agent::shown` says gets the forms instead (see `agent_detail`), and nothing of it is marked, for only a file marks its second
/// line (the folders). A row that was given words of its own (the agents to chat with say how ready they are) keeps them.
fn drawn_detail(entry: &Entry, matched: &[usize]) -> (Option<SharedString>, Vec<Range<usize>>) {
    if let Choice::Agent(agent) = &entry.choice
        && entry.detail.as_deref() == Some(agent.shown().as_str())
    {
        return (Some(SharedString::from(agent_detail(agent))), Vec::new());
    }
    let ranges = entry.detail.as_deref().map(|detail| highlight_ranges(detail, matched)).unwrap_or_default();
    (entry.detail.clone().map(SharedString::from), ranges)
}

/// What stands at the end of a row: the keys of a command, or, for the row that is chosen, what the keys do with it.
enum Trailing {
    None,
    /// A command: a check for a mode that is on or the value it sets, its keys, and a chevron when it opens a list.
    Command { show: Show, keys: Option<String>, chevron: bool },
    /// What a prefix is typed as.
    Prefix(char),
    Tab(usize),
    /// A scheme: its family, in words, and a tick when it is the one in use; and, for a look of the folder of looks, the bin that deletes it.
    Scheme { family: &'static str, current: bool, custom: Option<&'static str> },
}

impl Palette {
    /// The field is emptied and the mode is taken off, and the rows are all of them again.
    fn clear(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.show_mode(None, window, cx);
        self.field.update(cx, |field, cx| field.preset("", window, cx));
        self.refilter(cx);
    }
}

impl Palette {
    /// The list with nothing to list, as one sentence and one step (`empty_steps`). A list that has nothing at all offers its way (open a folder: what a project is, which it used to say under its sentence,
    /// is what the button says when it is rested on); a narrowed list with nothing typed says what to type, for that is its step and it is a sentence; and words that match nothing offer to take
    /// the search back, as the cross of the field does.
    fn empty_step(
        &self,
        nothing: String,
        prompt: Option<String>,
        way: Option<EmptyWay>,
        typed: bool,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) -> controls::NextStep {
        let pair = crate::empty_steps::pair(crate::empty_steps::Empty::PaletteNoMatch);
        let block = controls::next_step(controls::Room::Page, nothing, theme).on(Tone::Floating).named(pair.place);
        if self.name_action {
            if self.query(cx).trim().is_empty() {
                return block;
            }
            let probe = match self.ask.as_ref() {
                Some(("assistant-restore-name", _)) => "assistant-restore-save",
                _ => "assistant-group-save",
            };
            return block.action(probe, tr!("Save"), assets::CHECK, None, cx.listener(|this, _: &ClickEvent, _, cx| {
                if let Some((what, state)) = &this.ask {
                    cx.emit(PaletteEvent::Answer { what, state: state.clone(), text: this.query(cx) });
                }
            }));
        }
        if let Some(EmptyWay { name, label, hint, choice }) = way {
            return block
                .action(name, label, assets::FOLDER_OPEN, None, cx.listener(move |_, _: &ClickEvent, _, cx| {
                    cx.emit(PaletteEvent::Run { choice: choice.clone(), alternate: false, other: false })
                }))
                .tip(Some(hint.to_string()));
        }
        if let Some(prompt) = prompt {
            return block.says(prompt);
        }
        match pair.step.filter(|_| typed) {
            Some(step) => block.action(
                step.name,
                crate::i18n::text(step.label),
                step.icon,
                None,
                cx.listener(|this, _: &ClickEvent, window, cx| this.clear(window, cx)),
            ),
            None => block,
        }
    }

    /// What is said when there is nothing to list, and what to try: no commands at all, nothing like the query, or, in the one
    /// search, where it looked.
    #[inline(never)]
    fn empty_words(&self, cx: &gpui_kit::App) -> (String, Option<String>) {
        // A path typed in the list of recent paths that found nothing: what the look says (no name like it, no leave to look, the folder could not be read).
        if let Some(words) = self.path_words(&self.query(cx)) {
            return (words, None);
        }
        if self.entries.is_empty() {
            if let Some(past) = &self.past {
                return (past.nothing.clone(), None);
            }
            if let Some(note) = &self.note {
                return (note.clone(), self.way.as_ref().map(|way| way.hint.to_string()));
            }
        }
        let Some(one) = &self.one else {
            return (tr!("Nothing matches").to_string(), None);
        };
        // The text of the files: what the look says (it is read, it failed, no file says the words), not a sentence of the lists.
        if self.narrow == Narrow::Text {
            return self.text_said(one, words_of(self.narrow, &self.query(cx)));
        }
        // The tasks of assistants: what the look says (it is read, the words are too short, no assistant is called so), and never a sentence of the lists.
        if self.narrow == Narrow::Tasks {
            return self.tasks_said(one, words_of(self.narrow, &self.query(cx)));
        }
        nothing_in_one(one, self.narrow, words_of(self.narrow, &self.query(cx)))
    }

    /// What the list says when it has no rows and the reason is that the files of the project could not be read: the sentence and why, for the block that has `Try again`. None when what the list
    /// says is anything else (the files are read, there are none, nothing matches).
    #[inline(never)]
    fn files_failure(&self, cx: &gpui_kit::App) -> Option<(String, String)> {
        let one = self.one.as_ref()?;
        let FilesRead::Failed(why) = &one.sources.files_read else {
            return None;
        };
        let asked = match self.narrow {
            Narrow::Files => true,
            Narrow::All => !words_of(self.narrow, &self.query(cx)).trim().is_empty(),
            _ => false,
        };
        (asked && !one.sources.no_files.is_empty()).then(|| (one.sources.no_files.clone(), controls::reason_line(why)))
    }

    /// The block that stands in the list when the files of the project could not be read and nothing else is listed (`files_failure`): the sentence, why in a line under it, and `Try again`.
    #[inline(never)]
    fn files_failed_block(&self, cx: &mut Context<Self>) -> Option<controls::StateBlock> {
        let (title, why) = self.files_failure(cx)?;
        let again = controls::Way::retry("palette-files-try-again", cx.listener(|_, _: &ClickEvent, _, cx| cx.emit(PaletteEvent::FilesAgain)));
        Some(controls::StateBlock::failed(controls::Room::Page, title, controls::Why::plain(why), again, &self.theme))
    }

    /// What the list says when it has no rows, for a test of the window that looks at the one search: the sentence and the line under it.
    #[cfg(test)]
    pub fn said_when_empty(&self, cx: &gpui_kit::App) -> (String, Option<String>) {
        self.empty_words(cx)
    }

    /// What the keys do with the row that is chosen, for the line at the foot: each key with what it does, `↵` first. The row has no
    /// keys of its own to show: this is the one place they are said, for the row that is chosen and for no other. What a key does is
    /// the English text, a key of the table of a language: `foot_hint` says it in the language of the window.
    fn footer_keys(&self) -> Vec<(&'static str, &'static str)> {
        const ENTER: &str = "\u{21b5}";
        let with_command = command_key::split();
        let Some(row) = self.rows.get(self.selected) else {
            return vec![(ENTER, tr_const!("run"))];
        };
        if let Some(keys) = self.pick_keys(&row.entry.choice) {
            return keys;
        }
        let mut keys = match &row.entry.choice {
            Choice::Tab(_) | Choice::Pane(_) | Choice::Family { .. } => vec![(ENTER, tr_const!("go to"))],
            Choice::Closed(_) => vec![(ENTER, tr_const!("reopen"))],
            Choice::Forward { keep: false, .. } => vec![(ENTER, tr_const!("close"))],
            Choice::Forward { keep: true, .. } => vec![(ENTER, tr_const!("keep"))],
            Choice::Reconnect(_) => vec![(ENTER, tr_const!("reconnect"))],
            Choice::Revision { .. } => vec![(ENTER, tr_const!("show the file"))],
            Choice::Session(_) => vec![(ENTER, tr_const!("resume")), (with_command, tr_const!("split"))],
            Choice::Words(_) => vec![(ENTER, tr_const!("open the Thread")), (with_command, tr_const!("split"))],
            // Enter opens the file, as a quick open does; the name goes to the pane in front with the key that the other rows have for a second act, under the one name of that act.
            Choice::File(_) => vec![(ENTER, tr_const!("open the file")), (with_command, crate::design::keys_line::ADD_TO_PROMPT.word)],
            Choice::Text { .. } => vec![(ENTER, tr_const!("open the file"))],
            // The Thread of the task opens at the message that was found, as a found message does; ⌘ puts it beside this pane.
            Choice::Task(_) => vec![(ENTER, tr_const!("open the Thread")), (with_command, tr_const!("split"))],
            Choice::History(_) => vec![(ENTER, tr_const!("on the line")), (with_command, tr_const!("run"))],
            Choice::Agent(agent) => Forms::of(agent).keys(),
            Choice::Project(_) => vec![(ENTER, tr_const!("go there")), (with_command, tr_const!("new tab"))],
            // The row that says that a list of the text of the files was cut has no key: the words are what narrow it.
            Choice::More { narrow: Narrow::Text, .. } => Vec::new(),
            Choice::More { narrow: Narrow::Tasks, .. } => Vec::new(),
            Choice::More { .. } => vec![(ENTER, tr_const!("show all"))],
            Choice::Prefix(_) => vec![(ENTER, tr_const!("use it"))],
            // The list of paths that is looked into: Tab completes the name, as a shell's own does.
            Choice::RecentPath(_) if self.browsing_paths() => vec![(ENTER, tr_const!("insert")), (command_key::tab(), tr_const!("complete"))],
            Choice::Prompt(_) | Choice::RecentPath(_) => vec![(ENTER, tr_const!("insert"))],
            Choice::GoToFolder(_) => vec![(ENTER, tr_const!("go there"))],
            // The list of folders that a path looks into: Tab completes the name, as a shell's own does, and Return opens a tab there.
            Choice::OpenFolder(_) if self.browsing_paths() => vec![(ENTER, tr_const!("new tab")), (command_key::tab(), tr_const!("complete"))],
            Choice::OpenFolder(_) => vec![(ENTER, tr_const!("new tab"))],
            Choice::RecentDirectory(_) => vec![(ENTER, tr_const!("go"))],
            Choice::MoveTabTo { .. } | Choice::MovePaneTo { .. } => vec![(ENTER, tr_const!("move here"))],
            Choice::ContinueIn { .. } => vec![(ENTER, tr_const!("continue here"))],
            Choice::Assistant(_) => vec![(ENTER, tr_const!("talk"))],
            Choice::MovePaneToNewTab { .. } => vec![(ENTER, tr_const!("new tab"))],
            Choice::Layout(crate::named_layouts::Pick::Switch(_) | crate::named_layouts::Pick::Undo) => vec![(ENTER, tr_const!("switch"))],
            Choice::Layout(crate::named_layouts::Pick::Save(_)) => vec![(ENTER, tr_const!("save"))],
            Choice::Layout(crate::named_layouts::Pick::Delete(_)) => vec![(ENTER, tr_const!("delete"))],
            Choice::Compare(crate::compare::Pick::Begin { .. }) => vec![(ENTER, tr_const!("compare"))],
            Choice::Compare(crate::compare::Pick::End) => vec![(ENTER, tr_const!("put back"))],
            // The page is for reading: the one key it has is the one that leaves it.
            Choice::KeyHelp(_) => vec![(ENTER, tr_const!("close"))],
            Choice::ScreenLink(_) => vec![(ENTER, tr_const!("open"))],
            Choice::Command(command) if command.has_rebindable_key() => vec![(ENTER, tr_const!("run")), (with_command, tr_const!("change key"))],
            _ => vec![(ENTER, tr_const!("run"))],
        };
        // A row of a tree that has rows under it says what Left or Right does to it, with nothing typed.
        keys.extend(self.fold_hint());
        if row.entry.copy.is_some() {
            keys.push((command_key::copy(), tr_const!("copy")));
        }
        keys
    }
}

/// What the one search says when it has nothing to list under `narrow` for the words `rest`: where it looked, and what to try.
fn nothing_in_one(one: &One, narrow: Narrow, rest: &str) -> (String, Option<String>) {
    let typed = !rest.trim().is_empty();
    let sources = &one.sources;
    match narrow {
        // The list of the files is not the project's whole: a word that nothing in it goes with, and a count of it, say nothing of the project. What is said is that the rest is on its way, or why it did not come.
        Narrow::Files if !sources.files_read.is_whole() && !sources.no_files.is_empty() => (sources.no_files.clone(), sources.files_read.said_under(typed)),
        Narrow::Files if one.sources.files.is_empty() && !one.sources.no_files.is_empty() => (one.sources.no_files.clone(), None),
        // The read is done and there is no file in it: a line with nothing on it would say less than this.
        Narrow::Files if one.sources.files.is_empty() => (tr!("No files in this project").to_string(), None),
        Narrow::History if one.sources.history.is_empty() => (one.sources.no_history.clone(), None),
        Narrow::Words if one.sources.words.is_none() => (one.sources.no_words.clone(), None),
        Narrow::Words if !typed => (
            tr_n!(one.sources.words.as_ref().map_or(0, |index| index.threads()), "{n} Thread is looked through", "{n} Threads are looked through"),
            Some(tr!("Type a few words").to_string()),
        ),
        Narrow::Words if crate::session_index::Words::parse(rest).is_none() => {
            (tr!("Words of three letters or more").to_string(), None)
        }
        // With a chip on, what the chips leave out may be what says them: the line says so, and the chip that is on is what to take off.
        Narrow::Words if !one.sources.narrowing.is_open() => {
            (tr!("No Thread says these words with these filters").to_string(), Some(tr!("Turn a filter off, or press Reset").to_string()))
        }
        Narrow::Words => (tr!("No Thread says these words").to_string(), None),
        Narrow::Files if !typed => {
            // A project that fills the list has more files than it names: the count says `100,000+`, and its noun is the many form.
            let (files, cut) = (one.sources.files.len(), crate::disk::index_is_full(one.sources.files.len()));
            (
                tr_n!(if cut { usize::MAX } else { files }, "{at} file in this project", "{at} files in this project", at = crate::diff::at_least(files, cut)),
                Some(tr!("Type part of a name").to_string()),
            )
        }
        // Nothing typed, so nothing was looked for: it is not that nothing matches, there is nothing to list yet.
        Narrow::Agents if !typed => (tr!("No agents or sessions to show yet").to_string(), None),
        // Words typed and nothing found while a read is not done: the rows that it will bring are not there yet, and it is not yet that nothing matches. When it is the files that did not come, why is the line under.
        Narrow::All if typed && !one.sources.reading.is_empty() => {
            let of_the_files = !sources.files_read.is_whole() && sources.reading == sources.no_files;
            (sources.reading.clone(), if of_the_files { sources.files_read.said_under(typed) } else { None })
        }
        // The prefixes are the chips under the field (`render`), and a page that is narrowed has its name in the field: not a sentence under these words.
        _ => (tr!("Nothing matches").to_string(), None),
    }
}

impl Render for Palette {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        crate::frame_log::count("palette");
        let theme = self.theme;
        let viewport = crate::scale::viewport(window);
        let width = self.width();
        // The list is given the rows when they are not the ones it has, and told which is chosen.
        let remade = std::mem::take(&mut self.remake);
        let lines = remade.then(|| self.lines());
        let treed = remade.then(|| self.treed.clone());
        // The rows that scroll, and under them the rows pinned at the foot (`pin_rows`), which have their own room.
        let listed = self.rows.iter().take_while(|row| !row.pinned).count();
        let pinned = rows::pinned_height(self.rows.len() - listed);
        if let Some(lines) = &lines {
            self.stops = row_stops(&lines[..listed.min(lines.len())]);
        }
        let (selected, any) = (self.selected, !self.rows.is_empty());
        let recording = self.key_recording.as_ref().map(|now| (now.command, now.refused.clone()));
        let reveal = std::mem::take(&mut self.reveal) && any;
        self.list.update(cx, |rows, cx| {
            if let Some(treed) = treed {
                rows.set_tree(treed);
            }
            if let Some(lines) = lines {
                rows.set_lines(lines);
                cx.notify();
            }
            if rows.set_look(theme, selected, width, recording) {
                cx.notify();
            }
            if reveal {
                rows.reveal(selected);
                cx.notify();
            }
        });
        // Nothing is listed when no row scrolls; a row pinned at the foot is still there to move over and run.
        let empty = listed == 0;
        let shown = any;
        // Why there is nothing: no commands at all, or none like the query; and what to try.
        let (nothing, try_this) = self.empty_words(cx);
        // A folder that is read, with nothing before it to list: the block of a read, which says so when the folder takes too long.
        let reading_folder = self.path_wait_block(&self.query(cx), cx);
        // The files of the project that could not be read, with nothing else to list: the block of a failure, which says why and has `Try again`.
        let files_failed = if empty && reading_folder.is_none() { self.files_failed_block(cx) } else { None };
        // The button of a list that has nothing at all in it: the one thing to do from there.
        let way = self.way.clone().filter(|_| empty && self.entries.is_empty());
        let past = self.past.is_some();
        let themes = self.themes.is_some();
        let typed = !self.query(cx).is_empty();
        // The rest of the word that the lit row offers stands dimmed after the caret (`complete`).
        let ghost = self.ghost_tail(cx);
        self.field.update(cx, |field, cx| field.set_ghost(ghost, cx));
        // What the field says it is for besides what is typed: the scheme picker, or what a prefix narrowed the search to.
        let chip = if themes {
            // The picker of a side of the pair says which side, so that a look chosen in it is not taken for the window's own.
            Some(match self.side {
                None => tr!("Theme"),
                Some(crate::theme::Appearance::Light) => tr!("Light theme"),
                Some(crate::theme::Appearance::Dark) => tr!("Dark theme"),
            })
        } else if self.styles {
            Some(tr!("Style"))
        } else if let Some(listing) = &self.listing {
            Some(listing.chip)
        } else if self.narrow != Narrow::All {
            Some(self.narrow.name())
        } else {
            None
        };
        let keys = self.footer_keys();
        // What the foot says, in the order it is drawn, each with how soon it goes in a narrow window (`foot`), and what the card's inside
        // has room for: with nothing listed there is nothing to move over, choose or run, so the one key that is of use is all it says.
        let foot_hints: Vec<foot::Hint> = if self.key_recording.is_some() {
            // A key that is being recorded: Esc leaves it, and nothing else of the list is of use until it is.
            vec![foot::Hint { keys: crate::design::keys_line::CLOSE.keys, what: tr_const!("leave it"), worth: 0 }]
        } else {
            let mut hints = Vec::new();
            if shown {
                hints.push(foot::Hint { keys: crate::design::keys_line::CHOOSE.keys, what: crate::design::keys_line::CHOOSE.word, worth: 2 });
                // The keys of the row that is chosen are said here and nowhere else. The scheme picker has the one key.
                let row_keys = if themes {
                    let mut keep = vec![("\u{21b5}", tr_const!("keep"))];
                    // The look that is lit is one of the folder of looks and nothing is typed: ⌘⌫ would delete it.
                    if !typed && self.deletable_look().is_some() {
                        keep.push((command_key::delete(), tr_const!("delete")));
                    }
                    keep
                } else {
                    let mut keys = keys;
                    // A path that was put into a pane before, with nothing typed: ⌘⌫ takes it out of those.
                    if !typed && self.forgettable_path().is_some() {
                        keys.push((command_key::delete(), tr_const!("remove from recents")));
                    }
                    keys
                };
                hints.extend(row_keys.into_iter().enumerate().map(|(at, (keys, what))| foot::Hint { keys, what, worth: if at == 0 { 1 } else { 2 + at as foot::Worth } }));
            }
            // Esc says what it does: puts the look back, goes back to the page that this one was opened from, or closes the search.
            let esc = if themes {
                tr_const!("put it back")
            } else if self.returns {
                crate::design::keys_line::BACK.word
            } else {
                crate::design::keys_line::CLOSE.word
            };
            hints.push(foot::Hint { keys: crate::design::keys_line::CLOSE.keys, what: esc, worth: 0 });
            hints
        };
        let foot_count: Option<String> = (!empty).then(|| result_count(listed));
        let foot_kept = foot::kept(window, &foot_hints, foot_count.as_deref(), width.min(0.94 * f32::from(viewport.width)) - 2.0 * controls::LG);
        // Under the field, while nothing is typed in it and when what is typed matches nothing: what the prefixes are, to take one up with a
        // click. (`?` lists them.)
        let prefixes = ((!typed || empty) && !themes && !past && self.one.is_some() && self.narrow == Narrow::All).then(|| {
            // A card too narrow for the row, or a language whose words are long, gives up chips from the end and shows the rest whole (`foot::chips_kept`).
            let chips: Vec<Narrow> = Narrow::chips().collect();
            let marks: Vec<(String, &str)> = chips.iter().map(|narrow| (narrow.prefix().unwrap_or('?').to_string(), prefix_word(*narrow))).collect();
            let chips_kept = foot::chips_kept(window, &marks, width.min(0.94 * f32::from(viewport.width)) - 2.0 * controls::MD - 2.0);
            Self::chip_strip().children(
                chips.into_iter().enumerate().filter(|(place, _)| chips_kept[*place]).map(|(place, narrow)| {
                    let mark = narrow.prefix().unwrap_or('?');
                    probe::named(
                        div()
                            .id(SharedString::from(format!("palette-prefix-{}", narrow.slug())))
                            .h(px(24.0))
                            .px(px(controls::SM))
                            .flex()
                            .items_center()
                            .gap(px(controls::XS))
                            .shaped(crate::design::Form::Chip)
                            .cursor_pointer()
                            .text_size(px(11.5))
                            .text_color(theme.text_faint)
                            .lit_shaped(&theme, Lit::Chip)
                            // The tooltip says what the chip narrows to and the keys that pick it: Control and its number.
                            .tooltip(crate::widgets::tip_for_icon(prefix_about(narrow), command_key::chip(place), theme))
                            .child(controls::key_cap(mark.to_string(), &theme))
                            .child(prefix_word(narrow))
                            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| this.set_query(&mark.to_string(), window, cx))),
                        move || format!("palette-prefix-{}", narrow.slug()),
                    )
                }),
            )
        });
        // While the list is of the words of the Threads the chips that narrow them stand where the chips of the prefixes do while nothing is typed (`filter_chips`).
        let filter_row = (self.filtering() && !themes && !past).then(|| self.filter_chips(cx));
        // While the row that is lit is a message that was found, what stands next to it stands under the list (`near`).
        let lit_words: Option<crate::session_index::Hit> = match self.rows.get(self.selected).map(|row| &row.entry.choice) {
            Some(Choice::Words(hit)) if !empty => Some((**hit).clone()),
            _ => None,
        };
        let around = match (&self.one, &lit_words) {
            (Some(one), Some(hit)) => near::around(one, hit),
            _ => None,
        };
        let strip_room = around.as_ref().map_or(0.0, near::height);
        let strip = match (&around, &lit_words) {
            (Some(around), Some(hit)) => Some(near::strip(around, hit, crate::sessions::wall_now(), &theme)),
            _ => None,
        };
        // The list is as tall as its rows ask; when that is not what it was, it glides there (`glide`), and the foot with it.
        let list_asked = if empty {
            0.0
        } else {
            list_shown(&self.stops, f32::from(viewport.height), prefixes.is_some() || filter_row.is_some(), pinned + self.pick_room() + strip_room)
        } + pinned;
        self.glide.ask(list_asked, shown, (f32::from(viewport.width), f32::from(viewport.height)));
        let list = self.glide.of(probe::named(
            div().id("palette-list").h(px(list_asked)).child(self.list.clone()),
            || "palette-list".to_string(),
        ));
        // A list of a question may have lines that are only read over its rows, and a line under them that says what its keys do (`plugin_pick.rs`).
        let (lede, hint) = (self.pick_lede(), self.pick_hint());

        div()
            .id("palette")
            .key_context("Palette")
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .occlude()
            .flex()
            .justify_center()
            .items_start()
            .pt(px(card_top(f32::from(viewport.height))))
            // The card floats over the window with nothing laid over it: a press anywhere outside the card is still the palette's, and leaves it.
            .on_key_down(cx.listener(Self::key_down))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|_, _: &MouseDownEvent, _, cx| cx.emit(PaletteEvent::Dismiss)),
            )
            .child(arrive(
                div()
                    .w(px(width))
                    .max_w(gpui_kit::relative(0.94))
                    .flex()
                    .flex_col()
                    .overflow_hidden()
                    .elevated(&theme, measure::PANEL)
                    .p_0()
                    .children(probe::mark(|| "palette-card".to_string()))
                    // A click inside is the keyboard used there, for a card that came up by itself, whatever it lands on.
                    .capture_any_mouse_down(cx.listener(|this, _: &MouseDownEvent, window, cx| this.card_used_by_hand(window, cx)))
                    // A click inside is not a click outside.
                    .on_mouse_down(MouseButton::Left, |_: &MouseDownEvent, _, cx| {
                        cx.stop_propagation()
                    })
                    .child(
                        div()
                            .h(px(measure::FIELD))
                            .px(px(controls::LG))
                            .flex()
                            .items_center()
                            .gap(px(controls::MD))
                            .child(
                                svg()
                                    .path(assets::SEARCH)
                                    .size(px(controls::ICON))
                                    .flex_none()
                                    .text_color(theme.text_faint),
                            )
                            .when_some(chip, |row, chip| {
                                row.child(probe::named(
                                    div()
                                        .h(px(24.0))
                                        .px(px(controls::SM))
                                        .flex()
                                        .flex_none()
                                        .items_center()
                                        .shaped(crate::design::Form::Chip)
                                        .bg(design::hover(&theme, Tone::Floating))
                                        .text_size(px(12.5))
                                        .font_weight(crate::theme::medium())
                                        .text_color(theme.text)
                                        .child(chip),
                                    || "palette-chip".to_string(),
                                ))
                            })
                            .child(div().flex_1().min_w_0().child(self.field.clone()))
                            .when(typed, |row| {
                                row.child(probe::named(
                                    controls::small_button("palette-clear", assets::CLOSE, theme)
                                        .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.clear(window, cx))),
                                    || "palette-clear".to_string(),
                                ))
                            }),
                    )
                    .children(prefixes)
                    .children(filter_row)
                    .child(design::divider(&theme, Tone::Floating))
                    .when_some(lede, |card, lede| card.child(lede).child(design::divider(&theme, Tone::Floating)))
                    .when(empty, |card| match (reading_folder, files_failed) {
                        (Some(reading), _) => card.child(reading.named("state-palette-empty")),
                        (None, Some(failed)) => card.child(failed.named("state-palette-files-failed")),
                        (None, None) => card.child(self.empty_step(nothing, try_this, way, typed, &theme, cx)),
                    })
                    .when(shown, |card| card.child(list))
                    .when_some(strip, |card, strip| card.child(design::divider(&theme, Tone::Floating)).child(strip))
                    .when_some(hint, |card, hint| card.child(hint))
                    .child(design::divider(&theme, Tone::Floating))
                    .child(
                        div()
                            .h(px(measure::FOOT))
                            .px(px(controls::LG))
                            .flex()
                            .items_center()
                            .gap(px(controls::MD))
                            .text_size(px(11.0))
                            .text_color(theme.text_faint)
                            // The hints that the card has room for, each whole (`foot`): in a narrow window the count goes first, then the
                            // keys of the row from the last, and `esc` stays. With nothing listed the one key that is of use is said.
                            .children(foot_hints.iter().zip(&foot_kept.hints).filter(|(_, stays)| **stays).map(|(hint, _)| foot_hint(hint.keys, hint.what, theme)))
                            .when(foot_kept.count, |foot| foot.child(div().flex_1()).child(SharedString::from(foot_count.clone().unwrap_or_default()))),
                    ),
            ))
    }
}

/// The card comes as the panel of Rex's palette does: it fades in over 200 ms on the curve of that panel and stays where it is (`design::motion::PANEL_IN`). Where motion is not wanted, and in a scripted
/// run, it is there at once.
fn arrive(card: gpui_kit::Div) -> gpui_kit::AnyElement {
    let arrival = design::motion::PANEL_IN;
    crate::widgets::eased(crate::widgets::fades(), card, "palette-card", arrival.motion.time, move |card, done| card.opacity(arrival.at(done).0))
}

/// The word on the quiet chip of a prefix under the field, a short one: the chip of the field says it whole once the prefix is typed.
fn prefix_word(narrow: Narrow) -> &'static str {
    match narrow {
        Narrow::Agents => tr!("Agents"),
        Narrow::Help => tr!("Help"),
        other => other.name(),
    }
}

/// What the tooltip of that chip says it is for.
fn prefix_about(narrow: Narrow) -> &'static str {
    match narrow {
        Narrow::Help => tr!("What the prefixes are"),
        other => other.about(),
    }
}

/// A key and what it does, at the foot of the palette, where keys are caps because a key is the thing being told. A script finds it as
/// `palette-foot-WHAT` (`palette-foot-close`): `what` is the English text, which names the probe in every language, and the words that are drawn
/// (and measured by `foot`) are what the window says it as.
fn foot_hint(keys: &'static str, what: &'static str, theme: Theme) -> impl IntoElement {
    let said = tr!(what);
    // The act of moving the pick is `choose` in the table of the keys' words (`design::keys_line`), and its control keeps the name it had when the word was
    // `select`: a script names it. From here `what` is the English key that names the probe, in every language.
    let what = if what == crate::design::keys_line::CHOOSE.word { "select" } else { what };
    probe::named(
        div().flex().items_center().gap(px(controls::SM)).child(controls::key_cap(keys, &theme)).child(said),
        move || format!("palette-foot-{}", probe::slug(what, || "key".to_string())),
    )
}

#[cfg(test)]
mod hostile_tests;
#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::Appearance;

    fn positions(query: &str, text: &str) -> Option<Vec<usize>> {
        fuzzy(query, text).map(|(_, positions)| positions)
    }

    fn scheme_titles(entries: &[Entry], query: &str) -> Vec<String> {
        rank(entries, query).iter().map(|hit| entries[hit.entry].title.clone()).collect()
    }

    #[test]
    fn the_picker_lists_the_schemes_in_the_order_of_the_catalog() {
        let entries: Vec<Entry> = schemes::all().iter().map(Entry::scheme).collect();
        let catalog: Vec<String> = schemes::all().iter().map(|scheme| scheme.name.to_string()).collect();
        assert_eq!(scheme_titles(&entries, ""), catalog);
        assert_eq!(&catalog[..2], ["Cursio Dark", "Cursio Light"]);
        assert_eq!(entries[0].choice, Choice::Scheme("dark"));
    }

    #[test]
    fn typing_narrows_the_schemes_by_name_and_by_family() {
        let entries: Vec<Entry> = schemes::all().iter().map(Entry::scheme).collect();
        assert_eq!(scheme_titles(&entries, "nord").first().map(String::as_str), Some("Nord"));
        assert_eq!(scheme_titles(&entries, "tokyo").first().map(String::as_str), Some("Tokyo Night"));
        assert_eq!(scheme_titles(&entries, "gruv").len(), 2);
        assert!(scheme_titles(&entries, "zzzz").is_empty());
        // The family is a word to look by: the light ones come first for "light", whatever their names.
        let light = scheme_titles(&entries, "light");
        let families: Vec<Appearance> = light
            .iter()
            .map(|title| schemes::all().iter().find(|scheme| scheme.name == title).unwrap().family)
            .collect();
        let lights = schemes::all().iter().filter(|scheme| scheme.family == Appearance::Light).count();
        assert!(families.len() >= lights && families[..lights].iter().all(|family| *family == Appearance::Light), "{light:?}");
    }

    #[test]
    fn the_commands_of_the_looks_are_there_to_be_found() {
        assert!(Command::ALL.contains(&Command::ChangeTheme) && Command::ALL.contains(&Command::ToggleGlass));
        // build104 t2: a title says the state the command goes to, so the switch is `Interface style: Glass` while the window is classic.
        assert_eq!(Command::ToggleGlass.title(), "Interface style: Glass");
        for word in ["theme", "colour", "color", "scheme", "dark", "light"] {
            assert!(Command::ChangeTheme.keywords().split(' ').any(|keyword| keyword == word), "{word}");
        }
        let entries: Vec<Entry> = Command::ALL.iter().copied().map(Entry::command).collect();
        let first = |query: &str| scheme_titles(&entries, query).into_iter().next();
        assert_eq!(first("change theme").as_deref(), Some("Change theme\u{2026}"));
        // The title is what is typed, so it comes before the command that has "theme" among its other words.
        assert_eq!(first("theme").as_deref(), Some("Change theme\u{2026}"));
        assert_eq!(first("scheme").as_deref(), Some("Change theme\u{2026}"));
        assert_eq!(first("translucent").as_deref(), Some("Interface style: Glass"));
        assert_eq!(first("blur").as_deref(), Some("Interface style: Glass"));
    }

    #[test]
    fn a_task_is_found_by_worktree_task_branch_and_new_and_has_no_key_of_its_own() {
        assert_eq!(Command::ArchiveTask.title(), "Archive task");
        assert!(Command::ALL.contains(&Command::NewTask) && Command::ALL.contains(&Command::ArchiveTask));
        assert!(Command::NewTask.shortcut().is_none() && Command::ArchiveTask.shortcut().is_none());
        assert!(!Command::NewTask.opens_a_list() && !Command::ArchiveTask.opens_a_list());
        for word in ["worktree", "task", "branch", "new"] {
            let hits = |command: Command| command.title().to_lowercase().split(' ').chain(command.keywords().split(' ')).any(|have| have == word);
            assert!(hits(Command::NewTask), "{word}");
        }
        let entries: Vec<Entry> = Command::ALL.iter().copied().map(Entry::command).collect();
        for query in ["worktree", "new task", "task", "branch"] {
            assert!(scheme_titles(&entries, query).iter().any(|title| title == "New task\u{2026}"), "{query}");
        }
        assert_eq!(scheme_titles(&entries, "new task").first().map(String::as_str), Some("New task\u{2026}"));
        assert_eq!(scheme_titles(&entries, "archive task").first().map(String::as_str), Some("Archive task"));
        assert!(scheme_titles(&entries, "worktree").iter().any(|title| title == "Archive task"));
    }

    #[test]
    fn archive_task_says_on_its_row_that_it_removes_the_worktree_and_the_session_rows_say_nothing_of_it() {
        // A task is archived by taking its Worktree away, which is not what archiving a session is (the agent keeps that), so the
        // row says what it costs before it is chosen. The row of New Task has no price to say.
        assert_eq!(Entry::command(Command::ArchiveTask).detail.as_deref(), Some("Removes the task's Worktree"));
        assert_eq!(Entry::command(Command::NewTask).detail, None);
    }

    /// The window's words changed (Thread for Chat, Automation for Schedule, Worktree for copy, Panes for Sessions in "Quit and End");
    /// a person who types the old word still finds the new row, and the new word finds it too. The ranking is the one it was: a
    /// keyword is found below a title that matches, so these say that the row is among the matches and not that it is first.
    #[test]
    fn the_old_word_still_finds_the_new_one() {
        let entries: Vec<Entry> = Command::ALL.iter().copied().map(Entry::command).collect();
        let finds = |query: &str, title: &str| {
            let titles = scheme_titles(&entries, query);
            assert!(titles.iter().any(|have| have == title), "{query:?} must find {title:?}, and finds {titles:?}");
        };
        // chat -> thread (Thread has its capital: fix6_thread_capital)
        for query in ["chat", "conversation", "thread", "new chat", "newthread"] {
            for title in ["New Thread", "New Thread with\u{2026}"] {
                finds(query, title);
            }
        }
        for query in ["chat", "thread"] {
            for title in ["Add an agent\u{2026}", "Go to a session", "Hand off this session\u{2026}", "Copy session ID", "Quick entry", "Insert prompt\u{2026}"] {
                finds(query, title);
            }
        }
        // schedule -> automation
        for query in ["schedule", "schedules", "scheduled", "automation", "automations"] {
            for title in ["Show automations", "Run an automation\u{2026}", "Show automation runs"] {
                finds(query, title);
            }
        }
        finds("cron", "Run an automation\u{2026}");
        finds("cron", "Show automations");
        // an old title that is typed whole (the query has no blanks, as the palette takes it) finds the row that took its place
        for (typed, title) in [
            ("New Chat", "New Thread"),
            ("New Chat with", "New Thread with\u{2026}"),
            ("Add a Chat Agent", "Add an agent\u{2026}"),
            ("Run a Schedule", "Run an automation\u{2026}"),
            ("Show Schedule Runs", "Show automation runs"),
            ("Quit and End All Sessions", "Quit and end all panes"),
        ] {
            finds(typed, title);
        }
        // copy -> worktree
        for query in ["copy", "worktree"] {
            for title in ["New task\u{2026}", "Archive task"] {
                finds(query, title);
            }
        }
        finds("checkout", "New task\u{2026}");
        // sessions -> panes, in what ends them all
        finds("sessions", "Quit and end all panes");
        finds("panes", "Quit and end all panes");
        // machine -> computer
        for query in ["machine", "computer"] {
            finds(query, "Add a computer");
        }
        // and what is typed in the window's own words is a title and ranks as one (Thread has its capital: fix6_thread_capital)
        assert_eq!(scheme_titles(&entries, "new thread").first().map(String::as_str), Some("New Thread"));
        // Mended to the new fact: the list of the automations has a row of its own (`Show automations`), and its title has the whole word, so it comes first; the two rows that were first come after it.
        let found = scheme_titles(&entries, "automations");
        assert_eq!(found.first().map(String::as_str), Some("Show automations"), "the list of the automations comes first: {found:?}");
        let mut rows: Vec<String> = found.into_iter().skip(1).take(2).collect();
        rows.sort();
        assert_eq!(rows, ["Run an automation\u{2026}", "Show automation runs"], "the two rows of the runs come next");
        // the old titles are gone from the list
        for old in ["New Chat", "New Chat with...", "Add a Chat Agent...", "Run a Schedule...", "Show Schedule Runs", "Quit and End All Sessions"] {
            assert!(Command::ALL.iter().all(|command| command.title() != old), "{old}");
        }
    }

    #[test]
    fn the_agent_that_waits_longest_is_found_by_what_it_is_called_and_by_the_words_for_it_and_comes_last() {
        // Near the end of the list, after what was there; it has no key of the window's own (the global one is in the
        // config).
        let at = |wanted: Command| Command::ALL.iter().position(|command| *command == wanted);
        assert!(at(Command::NextWaiting) > at(Command::ArchiveTask));
        assert_eq!(Command::ALL.iter().filter(|command| **command == Command::NextWaiting).count(), 1);
        assert!(Command::NextWaiting.shortcut().is_none() && !Command::NextWaiting.opens_a_list());
        let entries: Vec<Entry> = Command::ALL.iter().copied().map(Entry::command).collect();
        // A word of the quieter fields is found by what it begins: the search does not look for two words there.
        for query in ["next agent that waits", "waits for you", "longest", "jump"] {
            assert!(scheme_titles(&entries, query).iter().any(|title| title == "Go to the waiting agent on any computer"), "{query}");
        }
        assert_eq!(
            scheme_titles(&entries, "next agent that waits").first().map(String::as_str),
            Some("Go to the waiting agent on any computer")
        );
    }

    #[test]
    fn the_doors_to_the_editors_are_found_by_their_names_and_the_words_for_them_and_come_after_what_was_there() {
        let doors = [Command::OpenInCursor, Command::OpenInZed, Command::OpenInVsCode, Command::OpenInEditor];
        assert_eq!(doors.map(Command::title), ["Open in Cursor", "Open in Zed", "Open in VS Code", "Open in editor"]);
        let at = |wanted: Command| Command::ALL.iter().position(|command| *command == wanted);
        for door in doors {
            assert!(at(door) > at(Command::OpenPlugins), "{door:?}");
            assert_eq!(Command::ALL.iter().filter(|command| **command == door).count(), 1, "{door:?}");
            assert!(door.shortcut().is_none() && !door.opens_a_list(), "{door:?}");
        }
        let entries: Vec<Entry> = Command::ALL.iter().copied().map(Entry::command).collect();
        assert_eq!(scheme_titles(&entries, "open in zed").first().map(String::as_str), Some("Open in Zed"));
        assert_eq!(scheme_titles(&entries, "open in editor").first().map(String::as_str), Some("Open in editor"));
        assert_eq!(scheme_titles(&entries, "open in vs code").first().map(String::as_str), Some("Open in VS Code"));
        for (query, title) in [("editor", "Open in editor"), ("ide", "Open in editor"), ("vscode", "Open in VS Code"), ("cursor", "Open in Cursor")] {
            assert!(scheme_titles(&entries, query).iter().any(|found| found == title), "{query}");
        }
        // The title is what the recent ones are remembered by, so no two are alike.
        let titles: std::collections::HashSet<&str> = Command::ALL.iter().map(|command| command.title()).collect();
        assert_eq!(titles.len(), Command::ALL.len());
    }

    #[test]
    fn showing_the_rail_over_full_screen_apps_is_found_by_the_words_for_it_and_says_what_it_costs() {
        assert_eq!(Command::RailOverFullScreen.title(), "Show the rail over full-screen apps");
        // At the end of the list, after what was there (what came later is after it).
        let at = |wanted: Command| Command::ALL.iter().position(|command| *command == wanted);
        assert!(at(Command::RailOverFullScreen) > at(Command::NextWaiting));
        assert!(Command::RailOverFullScreen.shortcut().is_none() && !Command::RailOverFullScreen.opens_a_list());
        let entries: Vec<Entry> = Command::ALL.iter().copied().map(Entry::command).collect();
        for query in ["rail over full", "full screen", "dock", "spaces"] {
            assert!(
                scheme_titles(&entries, query).iter().any(|title| title == "Show the rail over full-screen apps"),
                "{query}"
            );
        }
        // The price is on the row, so that it is not found out afterwards.
        let row = Entry::command(Command::RailOverFullScreen);
        assert!(row.detail.as_deref().is_some_and(|detail| detail.contains("Dock icon")), "{:?}", row.detail);
    }

    #[test]
    fn folding_a_long_output_is_found_by_the_words_for_it_and_sits_with_the_other_commands_of_a_block_with_no_key() {
        assert_eq!(Command::FoldLongOutput.title(), "Fold or unfold long output");
        let at = |wanted: Command| Command::ALL.iter().position(|command| *command == wanted);
        assert_eq!(at(Command::FoldLongOutput), at(Command::SelectBlockOutput).map(|at| at + 1), "next to the command that selects the output under the pointer");
        assert_eq!(Command::ALL.iter().filter(|command| **command == Command::FoldLongOutput).count(), 1);
        assert!(Command::FoldLongOutput.shortcut().is_none() && !Command::FoldLongOutput.opens_a_list());
        let entries: Vec<Entry> = Command::ALL.iter().copied().map(Entry::command).collect();
        for query in ["fold or unfold long output", "fold long", "long output", "collapse", "flood"] {
            assert!(scheme_titles(&entries, query).iter().any(|title| title == "Fold or unfold long output"), "{query}");
        }
    }

    #[test]
    fn letters_must_come_in_order() {
        assert!(fuzzy("ntb", "New Tab").is_some());
        assert!(fuzzy("tbn", "New Tab").is_none());
        assert!(fuzzy("xyz", "New Tab").is_none());
        assert!(fuzzy("", "anything").is_some());
        assert!(fuzzy("  ", "anything").is_some());
    }

    #[test]
    fn case_does_not_matter_and_spaces_are_free() {
        assert_eq!(positions("SPLIT R", "Split Right"), Some(vec![0, 1, 2, 3, 4, 6]));
        assert_eq!(positions("клод", "Клод Код"), Some(vec![0, 1, 2, 3]));
    }

    #[test]
    fn word_starts_beat_scattered_letters() {
        // "nt" is the start of both words of "New Tab", and two letters
        // scattered through "Next Tab Right" are worse.
        let (tight, at) = fuzzy("nt", "New Tab").unwrap();
        assert_eq!(at, vec![0, 4]);
        let (loose, _) = fuzzy("nt", "Equalize Panes Not").unwrap();
        assert!(tight > loose);
    }

    #[test]
    fn a_better_alignment_is_found_after_a_worse_first_one() {
        // The first "s" of "Close Pane Side" is inside a word; the best
        // match for "sid" is the word "Side".
        let at = positions("sid", "Close Side").unwrap();
        assert_eq!(at, vec![6, 7, 8]);
    }

    fn entries() -> Vec<Entry> {
        vec![
            Entry::agent(&Agent {
                twin: None,
                name: "Claude Code".into(),
                command: "claude".into(),
                listed: false,
            }),
            Entry::command(Command::NewTab),
            Entry::command(Command::SplitRight),
            Entry::command(Command::ToggleAppearance),
            Entry::tab(0, "cursio", Some("my-project")),
            Entry::command(Command::SplitDown),
        ]
    }

    #[test]
    fn nothing_typed_lists_everything_in_order() {
        let hits = rank(&entries(), "");
        assert_eq!(hits.iter().map(|hit| hit.entry).collect::<Vec<_>>(), [0, 1, 2, 3, 4, 5]);
    }

    #[test]
    fn typing_narrows_and_ranks() {
        let all = entries();
        let hits = rank(&all, "spl");
        assert_eq!(hits.len(), 2);
        assert_eq!(all[hits[0].entry].title, "Split right");
        assert_eq!(hits[0].matched, vec![0, 1, 2]);

        // Words that only the keywords have still find the command.
        let hits = rank(&all, "dark");
        assert_eq!(all[hits[0].entry].title, "Switch light or dark");

        // A name beats a mention in the keywords.
        let hits = rank(&all, "claude");
        assert_eq!(all[hits[0].entry].title, "Claude Code");
        assert!(rank(&all, "zzz").is_empty());

        // Two letters do not find a command through a word they are only
        // scattered across.
        let hits = rank(&all, "kp");
        assert!(hits.is_empty(), "{hits:?}");
        assert_eq!(rank(&all, "mode").len(), 1);

        // Letters strewn across a title do not outrank a word that starts
        // with the query: "go" is for the tabs, not for "Switch light or dark".
        let titles = |query: &str| -> Vec<String> {
            rank(&all, query)
                .iter()
                .map(|hit| all[hit.entry].title.clone())
                .collect()
        };
        let found = titles("go");
        let tab = found.iter().position(|title| title == "cursio").unwrap();
        let scattered = found.iter().position(|title| title == "Switch light or dark");
        assert!(scattered.is_none_or(|scattered| tab < scattered), "{found:?}");
        // Whereas the first letters of the words are as good as a prefix.
        assert_eq!(titles("sd").first().map(String::as_str), Some("Split down"));
    }

    #[test]
    fn setting_up_is_found_by_what_it_is_for() {
        let mut all = entries();
        all.extend(Setup::ALL.iter().map(|setup| Entry::setup(*setup)));
        let titles = |query: &str| -> Vec<String> {
            rank(&all, query).iter().map(|hit| all[hit.entry].title.clone()).collect()
        };
        assert_eq!(titles("hooks"), ["Set up agent status", "Remove agent status"]);
        assert_eq!(titles("doctor"), ["Check setup"]);
        assert_eq!(titles("uninstall"), ["Remove agent status"]);
        // What the scripts of the e2e suite type to run them.
        assert_eq!(titles("set up agent status"), ["Set up agent status"]);
        assert_eq!(titles("remove agent status"), ["Remove agent status"]);
        let first = titles("onboarding");
        assert!(first.contains(&"Check setup".to_string()) && first.contains(&"Set up agent status".to_string()), "{first:?}");
        assert!(!first.contains(&"Remove agent status".to_string()), "{first:?}");
        // Each is a command of Cursio's own, found by the program that runs.
        for setup in Setup::ALL {
            assert!(setup.command().starts_with("\"$CURSIO_BIN\" "), "{setup:?}");
        }
        assert_eq!(Setup::Doctor.command(), "\"$CURSIO_BIN\" doctor --machines");
    }

    #[cfg(windows)]
    #[test]
    fn a_project_of_windows_is_said_and_copied_without_the_long_spelling_that_canonicalize_gives() {
        use crate::projects::Kind;
        let entry = Entry::project(Path::new(r"\\?\C:\work\dockyard"), "dockyard", Some("main"), Kind::Git, None, false);
        assert_eq!(entry.detail.as_deref(), Some("C:\\work\\dockyard \u{b7} main"));
        assert_eq!(entry.copy.as_deref(), Some(r"C:\work\dockyard"));
        // What it opens is the place as it was found.
        assert_eq!(entry.choice, Choice::Project(PathBuf::from(r"\\?\C:\work\dockyard")));
    }

    #[test]
    fn a_project_is_found_by_its_name_and_by_where_it_is_and_is_said_where_and_on_which_branch() {
        let home = Path::new("/Users/me");
        let mut all = entries();
        use crate::projects::Kind;
        all.push(Entry::project(Path::new("/Users/me/code/dockyard"), "dockyard", Some("main"), Kind::Git, Some(home), false));
        all.push(Entry::project(Path::new("/Users/me/work/billing-api"), "billing-api", Some("feature/x"), Kind::Git, Some(home), true));
        all.push(Entry::project(Path::new("/opt/tools"), "tools", None, Kind::Git, Some(home), false));
        // A folder with no git says `Folder` where a repository says its branch, and is not found as a repository.
        all.push(Entry::project(Path::new("/Users/me/Notes"), "Notes", None, Kind::Folder, Some(home), false));
        let titles = |query: &str| -> Vec<String> {
            rank(&all, query).iter().map(|hit| all[hit.entry].title.clone()).collect()
        };
        // By name, with a few of its letters.
        assert_eq!(titles("billing")[0], "billing-api");
        assert_eq!(titles("bapi")[0], "billing-api");
        // By the folder it is in (letters strewn over a title may come after it, not before).
        assert_eq!(titles("work")[0], "billing-api");
        assert!(titles("code").contains(&"dockyard".to_string()));
        // By what it is: a folder with no git is found as a folder and not as a repository.
        assert!(titles("repo").contains(&"tools".to_string()));
        assert!(!titles("repo").contains(&"Notes".to_string()) && !titles("git").contains(&"Notes".to_string()));
        assert!(titles("folder").contains(&"Notes".to_string()));
        // Said where it is, which branch (or that it is a folder with none), and that it is open.
        let said = |name: &str| all.iter().find(|entry| entry.title == name).and_then(|entry| entry.detail.clone());
        assert_eq!(said("dockyard").as_deref(), Some("~/code/dockyard \u{b7} main"));
        assert_eq!(said("billing-api").as_deref(), Some("~/work/billing-api \u{b7} feature/x \u{b7} open in a tab"));
        assert_eq!(said("tools").as_deref(), Some("/opt/tools"));
        assert_eq!(said("Notes").as_deref(), Some("~/Notes \u{b7} Folder"));
        assert_eq!(
            all.iter().find(|entry| entry.title == "tools").map(|entry| entry.choice.clone()),
            Some(Choice::Project(PathBuf::from("/opt/tools")))
        );
        // The command that lists them is found by its name, and has its key.
        let all: Vec<Entry> = Command::ALL.iter().map(|command| Entry::command(*command)).collect();
        let found: Vec<String> = rank(&all, "project").iter().map(|hit| all[hit.entry].title.clone()).collect();
        assert_eq!(found.first().map(String::as_str), Some("Go to a project"));
        assert_eq!(Command::Projects.shortcut(), Some("\u{2318}O"));
    }

    #[test]
    fn commands_that_were_run_are_found_by_a_few_of_their_letters() {
        let ran = [
            "docker compose up -d",
            "git commit -m \"first\"",
            "git status",
            "cargo build --release",
            "ssh macmini",
        ];
        let all: Vec<Entry> = ran.iter().map(|command| Entry::history(command)).collect();
        let titles = |query: &str| -> Vec<String> {
            rank(&all, query).iter().map(|hit| all[hit.entry].title.clone()).collect()
        };
        // Nothing typed: the order they were given in, which is newest first.
        assert_eq!(titles(""), ran);
        // The first letters of the words, or the words as they are.
        assert_eq!(titles("gs")[0], "git status");
        assert_eq!(titles("git st")[0], "git status");
        assert_eq!(titles("cbr")[0], "cargo build --release");
        assert_eq!(titles("mac"), ["ssh macmini"]);
        // Only the title is looked in: there is nothing else to say about one.
        assert!(titles("history").is_empty());
        assert!(titles("zzz").is_empty());
        // Each is put back as it was typed.
        assert_eq!(all[1].choice, Choice::History("git commit -m \"first\"".to_string()));
    }

    #[test]
    fn the_command_history_is_a_command_with_a_key() {
        assert!(Command::ALL.contains(&Command::History));
        assert_eq!(Command::History.shortcut(), Some("⌘R"));
        // Pin Tab and Unpin Tab, Zoom Pane and Unzoom Pane, Float pane and Dock pane are one key that toggles: the palette shows one of
        // them at a time. (Mended in build81 to the new fact: f2 made the third pair, Control-Command-P, and this pin was not run with it.)
        // Mended again to the new fact in the walk between a person's messages: Go to your previous and next message are the Terminal's two prompt keys,
        // Command-Up and Command-Down, bound in the Thread's own context, so each of the two keys is one key for each kind of pane (the two contexts never
        // share a pane, `keymap::edit::overlap`).
        // Mended again to the new fact where Archive session (b3700) met Copy mode (b3462): both have Shift-Command-E, Copy mode in the Terminal's context and Archive session in the
        // Thread's, so the key is one key for each kind of pane, as the two above are.
        // Mended again to the new fact in b3588: Copy link to this Thread is the key of the Terminal's Copy last output, Shift-Command-C, in the Thread's own context, and its
        // row is listed over a Thread only (`workspace/palette.rs`), so the key is again one key for each kind of pane.
        // Mended again to the new fact: Go to recent folder has Command-G, which Find next has: the pane's own key context `Prompt` (a shell that waits for a command and no find bar open) gives it
        // the key where it is there, and Find next keeps it everywhere else, so each of the two rows says the key it has where it is listed.
        // Mended again to the new fact: Rename tab shows its key (Shift-Command-R) since the palette names its row, and that key is Hard reload's in the Browser's own context, so it is one key for each kind of pane.
        let mut keys: Vec<&str> = Command::ALL
            .iter()
            .filter(|command| {
                !matches!(
                    command,
                    Command::UnpinTab
                        | Command::UnzoomPane
                        | Command::ReturnPaneToSplit
                        | Command::ThreadPreviousPrompt
                        | Command::ThreadNextPrompt
                        | Command::ArchiveSession
                        | Command::CopyThreadLink
                        | Command::GoToRecentDirectory
                        | Command::RenameTab
                )
            })
            .filter_map(|command| command.shortcut())
            .collect();
        let count = keys.len();
        keys.sort_unstable();
        keys.dedup();
        assert_eq!(keys.len(), count, "two commands on one key");
    }

    #[test]
    fn matched_letters_become_byte_ranges() {
        assert_eq!(highlight_ranges("Split", &[0, 1, 3]), vec![0..2, 3..4]);
        // Two bytes per letter.
        assert_eq!(highlight_ranges("привет", &[0, 1, 5]), vec![0..4, 10..12]);
        assert!(highlight_ranges("ab", &[7]).is_empty());
    }

    #[test]
    fn the_letters_typed_are_the_spans_that_are_drawn_bold() {
        // "sr" finds the S of Split and the R of Right: two spans, and what is between is left plain.
        let (_, matched) = fuzzy("sr", "Split Right").expect("it matches");
        assert_eq!(highlight_ranges("Split Right", &matched), vec![0..1, 6..7]);
        // Letters that follow each other are one span.
        let (_, matched) = fuzzy("spl", "Split Right").expect("it matches");
        assert_eq!(highlight_ranges("Split Right", &matched), vec![0..3]);
    }

    /// A row with nothing but the heading it begins a group under.
    fn heading(group: Option<&'static str>) -> Line {
        Line {
            group,
            title: SharedString::from("row"),
            ranges: Vec::new(),
            detail: None,
            detail_ranges: Vec::new(),
            icon: assets::ZAP,
            urgent: false,
            tint: None,
            standing: false,
            dim: false,
            label: false,
            words: false,
            mono: false,
            path: false,
            text: false,
            swatch: None,
            trailing: Trailing::None,
            state: None,
            pinned: false,
            probe: String::new(),
            tip: None,
            command: None,
        }
    }

    #[test]
    fn a_command_row_ends_in_what_it_has_to_say() {
        // A mode that is on is a check, and its keys stay with it.
        assert!(matches!(
            command_trailing(Command::Files, &Show::On),
            Trailing::Command { show: Show::On, keys: Some(keys), chevron: false } if keys == "⌘B"
        ));
        // What a setting is now stands before the keys.
        assert!(matches!(
            command_trailing(Command::ToggleAppearance, &Show::Value("Dark".into())),
            Trailing::Command { show: Show::Value(value), keys: Some(_), chevron: false } if value == "Dark"
        ));
        // A command that opens a list has a chevron, with the value it changes before it.
        assert!(matches!(
            command_trailing(Command::ChangeTheme, &Show::Value("Cursio Dark".into())),
            Trailing::Command { show: Show::Value(_), keys: None, chevron: true }
        ));
        // Keys alone, and nothing at all for a command that has none of the three.
        assert!(matches!(
            command_trailing(Command::NewTab, &Show::Nothing),
            Trailing::Command { show: Show::Nothing, keys: Some(_), chevron: false }
        ));
        // Rename tab, Open settings and New Thread have a row written with a key, and the palette shows it; Split best fit is the one that is left without (⌘↵ splits the row that is lit).
        for command in [Command::RenameTab, Command::OpenSettings, Command::NewChat] {
            assert!(
                matches!(command_trailing(command, &Show::Nothing), Trailing::Command { show: Show::Nothing, keys: Some(_), chevron: false }),
                "{command:?} shows its key"
            );
        }
        assert!(matches!(command_trailing(Command::SplitBestFit, &Show::Nothing), Trailing::None));
        // A mode that is off says nothing: no check, and no keys when it has none.
        assert!(matches!(command_trailing(Command::ToggleGlass, &Show::Nothing), Trailing::None));
    }

    #[test]
    fn only_the_commands_that_show_a_list_have_a_chevron() {
        let lists: Vec<Command> = Command::ALL.iter().copied().filter(|command| command.opens_a_list()).collect();
        // Eleven since `Open file at revision...` (`build100_g3`, t5): it shows the revisions of a file to pick from.
        // Twelve since r142: build104 t2 added `Change keybinding...` (it shows a list of the commands to pick from) on a main that
        // already had the line above, and each of the two took the count one up, so the merge is the first place where both stand.
        // Thirteen since build119, t1: `Change interface style...` shows the two styles, Glass and Classic, to pick from.
        // Fourteen since build186, l2: `Insert recent path...` shows the folders and files of the last commands, to pick one to type.
        // Fifteen since build273: `Join a session...` shows the sessions that run, to pick one to open the agent's own screen on.
        // Sixteen since b3545: `Go to folder...` shows the folders that a shell may be taken to, to pick one to `cd` into.
        // Eighteen since b3360: `Change light theme...` and `Change dark theme...` show the looks, to pick the one of a side of the pair.
        // Nineteen with `Go to recent folder...`, which shows the folders of the panes and of the last commands, to pick one to go to.
        // Twenty-two with the three of the commands that came with the palette's typed question and its lists of values (b3519, b3579): `Change Terminal stroke weight...` and `Change sound volume...` show the values of one setting, to pick one, and `Show keyboard shortcuts` shows the keys of the window, to read.
        // Twenty-four with `Recently used tabs, newest first` and `Recently used tabs, oldest first` (b3647, b3648): they show the open tabs by when they were in front, to pick one.
        // Twenty-six with `Change notification position...` and `Change Terminal font style...` (b3942): two more settings that are a choice from a few values.
        // Twenty-seven with `New Thread on computer...` (b3539): it shows the computers that a Thread can be started on, to pick one, as `Recently used tabs, newest first` and `Recently used tabs, oldest first`
        // (b3647, b3648) show the open tabs by when they were in front.
        // Twenty-eight with `Open a link on the screen...` (b3628): it shows the links of the Terminal in front, to pick one to open.
        // Mended to the new fact (his b4163): thirty, with `Set update channel...` and `Set update automation...`, two more settings that are a choice from a few values.
        // Thirty-one with `Move put-away windows...` (b4149): it shows the four corners of the panes that the strip of the windows that are put away may stand in, to pick one.
        // Thirty-two with `Pin Quick Terminal to...`: it shows the five places that the Quick Terminal may be pinned to, to pick one.
        // Thirty-three with `Move tab to project...` (b4266): it shows the projects of the window, to pick the one to move the tab to.
        // MENDED to the new fact (b5133): thirty-four with `Change cursor style`, which shows the five shapes of the cursor to pick one, where it opened Settings before.
        // MENDED to the new fact (b5130, b5138): thirty-seven with `Change active pane highlight strength...` and `Change active pane highlight opacity...` (the three words and the ten tenths of the line round
        // the pane in front) and `Change Terminal font family...` (the monospaced fonts of this computer), each a list to pick one from.
        // MENDED to the new fact (b5144): thirty-eight with `Change padding fill...`, which shows the three fills of the band round the cells of a pane, to pick one.
        // MENDED to the new fact: thirty-nine with `Go to a pane`, which shows the projects, tabs and panes of the window as a tree, to pick one.
        // MENDED to the new fact: forty-five with `Change option key behavior` and `Change quick terminal display`, which were a door to a row of Settings and a press that went round the screens, and with the four that
        // had no command: `Change cursor trail style...`, `Change animation style...`, `Change scrollbar...` and `Change display language...`. Each shows the values of its row, the one in use ticked, to pick one.
        // MENDED to the new fact (b5118): forty-six with `Move pane to tab...`, which shows the other tabs of the window, to pick the one to move the pane to.
        // MENDED to the new fact: forty-seven with `Go to folder in new tab...`, which lists the folders under a typed path, to pick the one to open in a new tab.
        // MENDED to the new fact: forty-nine with `Close a port forward...` and `Keep a port forward...`, which list the port forwards of the Computer that are open (or that were made on demand), to pick one.
        // MENDED to the new fact: fifty with `Talk to assistant...`, which lists the assistants that are in use, to pick the one whose Thread to open.
        // MENDED to the new fact: fifty-three with `Layouts...`, `Delete layout...` and `Compare with...`, which list the layouts of the project in front, the same to take one away, and the panes of the other tabs to show beside the pane in front.
        assert_eq!(lists.len(), 53);
        for command in [
            Command::ClosePortForward,
            Command::KeepPortForward,
            Command::MovePaneToTab,
            Command::Layouts,
            Command::DeleteLayout,
            Command::CompareWith,
            Command::GoToPane,
            Command::ChangeOptionKeyBehavior,
            Command::ChangeQuickTerminalDisplay,
            Command::ChangeCursorTrailStyle,
            Command::ChangeAnimationStyle,
            Command::ChangeScrollbar,
            Command::ChangeLanguage,
            Command::ChangePaddingFill,
            Command::ChangeCursorStyle,
            Command::ChangeActivePaneHighlightStrength,
            Command::ChangeActivePaneHighlightOpacity,
            Command::ChangeTerminalFont,
            Command::PinQuickTerminalTo,
            Command::SetUpdateChannel,
            Command::SetUpdateAutomation,
            Command::GoToTab,
            Command::RecentTabs,
            Command::RecentTabsOldest,
            Command::GoToSession,
            Command::History,
            Command::FindFile,
            Command::Projects,
            Command::ChangeTheme,
            Command::ChangeLightTheme,
            Command::ChangeDarkTheme,
            Command::ReopenClosedTabs,
            Command::MoveTabToProject,
            Command::InsertPrompt,
            Command::RunSchedule,
            Command::NewChatWith,
            Command::OpenFileAtRevision,
            Command::ChangeKeybinding,
            Command::ChangeInterfaceStyle,
            Command::InsertRecentPath,
            Command::GoToRecentDirectory,
            Command::JoinSession,
            Command::GoToDirectory,
            Command::GoToFolderInNewTab,
            Command::ChangeFontWeight,
            Command::ChangeSoundVolume,
            Command::ChangeNoticePosition,
            Command::ChangeFontStyle,
            Command::ShowKeyboardShortcuts,
            Command::NewThreadOnComputer,
            Command::TalkToAssistant,
            Command::OpenScreenLink,
            Command::MovePutAwayWindows,
        ] {
            assert!(lists.contains(&command), "{command:?}");
        }
    }

    #[test]
    fn computers_that_ssh_knows_are_offered_when_cursio_has_not_been_there() {
        use crate::machines::{Found, SshHost};
        let host = |name: &str, found| SshHost {
            name: name.into(),
            host_name: Some(format!("{name}.example.org")),
            user: Some("me".into()),
            port: None,
            proxy_jump: None,
            found,
        };
        let hosts = [host("box", Found::Config), host("mini", Found::Config), host("old", Found::KnownHosts)];
        // Cursio has been to `box` already, under a name of its own.
        let used = [("devbox".to_string(), "box".to_string())];
        let rows = ssh_rows(&hosts, &used);
        let titles: Vec<&str> = rows.iter().map(|row| row.title.as_str()).collect();
        assert_eq!(titles, ["Connect to mini", "Connect to old"]);
        assert_eq!(rows[0].detail.as_deref(), Some("me@mini.example.org, in your ssh config"));
        assert_eq!(rows[1].detail.as_deref(), Some("ssh has been there"));
        assert_eq!(rows[0].choice, Choice::SshHost("mini".into()));
        assert!(ssh_rows(&hosts, &[]).len() == 3);
        // A long list is cut short, the quiet part more than the other.
        let many: Vec<SshHost> =
            (0..30).map(|n| host(&format!("c{n}"), Found::Config)).chain((0..30).map(|n| host(&format!("k{n}"), Found::KnownHosts))).collect();
        assert_eq!(ssh_rows(&many, &[]).len(), 12 + 6);
    }

    #[test]
    fn rows_come_under_headings_where_the_kind_changes() {
        let kinds = [
            Choice::Agent(Agent { twin: None, name: "A".into(), command: "a".into(), listed: false }),
            Choice::Switch { chat: true },
            Choice::Command(Command::NewTab),
            Choice::Teach("x".into()),
            Choice::Tab(0),
            Choice::Machine("m".into()),
            Choice::Setup(Setup::Doctor),
            Choice::Project(PathBuf::from("/p")),
            Choice::SshHost("h".into()),
            Choice::Family { to: 7, started: false },
        ];
        let names: Vec<&str> = kinds.iter().map(|choice| choice.kind().map_or("", Kind::heading)).collect();
        assert_eq!(
            names,
            ["Agents", "Agents", "Commands", "Commands", "Tabs", "Computers", "Setup", "Projects", "Computers", "Commands"]
        );
        // What the one search looks through has its groups too; a scheme is in none.
        assert_eq!(Choice::History("ls".into()).kind().map(Kind::heading), Some("History"));
        assert_eq!(Choice::File(PathBuf::from("/f")).kind().map(Kind::heading), Some("Files"));
        assert_eq!(Choice::Scheme("cursio-dark").kind(), None);
    }

    #[test]
    fn the_two_ways_along_a_family_are_rows_that_go_to_a_pane_and_have_a_name_to_copy() {
        let up = Entry::go_to_parent("builder", 12);
        assert_eq!((up.title.as_str(), up.detail.as_deref(), up.copy.as_deref()), ("Go to parent agent", Some("builder"), Some("builder")));
        assert_eq!(up.choice, Choice::Family { to: 12, started: false });
        let down = Entry::go_to_started(&["reviewer".to_string(), "builder".to_string()], 14);
        assert_eq!(
            (down.title.as_str(), down.detail.as_deref(), down.copy.as_deref()),
            ("Go to agents it started", Some("reviewer, builder"), Some("reviewer, builder"))
        );
        assert_eq!(down.choice, Choice::Family { to: 14, started: true });
        // They are found by what they say and by the words of a family; the scripts call them by a name of their own, which the commands'
        // places do not count.
        for entry in [&up, &down] {
            assert_eq!(entry.choice.kind().map(Kind::heading), Some("Commands"));
            // Mended to the new fact: a helper is no git branch, so the way to it wears the mark of an agent (it wore the sign of a branch).
            assert_eq!(icon_for(&entry.choice), assets::BOT);
            assert!(entry.keywords.contains("family"));
        }
        let mut counts = HashMap::new();
        assert_eq!(probe_name(&up.choice, &mut counts), "palette-family-parent");
        assert_eq!(probe_name(&down.choice, &mut counts), "palette-family-started");
        assert!(counts.is_empty());
    }

    #[test]
    fn the_settings_of_omp_are_a_command_row_that_copies_the_word_that_opens_them_and_is_found_by_its_words() {
        let row = Entry::thread_settings();
        // Thread has its capital (fix6_thread_capital).
        assert_eq!((row.title.as_str(), row.detail.as_deref(), row.copy.as_deref()), ("Thread settings", Some("omp's settings, in this Thread"), Some("/settings")));
        assert_eq!(row.choice, Choice::ThreadSettings);
        assert_eq!(row.choice.kind().map(Kind::heading), Some("Commands"));
        assert_eq!(icon_for(&row.choice), assets::SETTINGS);
        assert_eq!(row.choice.key(), None, "it depends on the pane in front, so it is not remembered");
        for word in ["omp", "thread", "settings", "config"] {
            assert!(row.keywords.contains(word), "{word}");
        }
        // Its name for scripts is its own, and the commands' places stay as they were.
        let mut counts = HashMap::new();
        assert_eq!(probe_name(&row.choice, &mut counts), "palette-thread-settings");
        assert!(counts.is_empty());
        assert_eq!(rank(std::slice::from_ref(&row), "thread set").len(), 1, "typing its words finds it");
        assert_eq!(rank(&[row], "thread zzz").len(), 0, "and typing others does not");
    }

    #[test]
    fn the_settings_of_another_agent_are_the_same_row_with_the_agents_name_in_it_and_in_the_words_that_find_it() {
        let row = Entry::thread_settings_of("Claude Code");
        assert_eq!(
            (row.title.as_str(), row.detail.as_deref(), row.copy.as_deref()),
            ("Thread settings", Some("Claude Code's settings, in this Thread"), Some("/settings")),
            "the title and the word that opens it are omp's row's: one name for the one thing"
        );
        assert_eq!(row.choice, Choice::ThreadSettings, "and so is what it does: the pane in front says which sheet");
        assert_eq!(row.choice.kind().map(Kind::heading), Some("Commands"));
        assert_eq!(icon_for(&row.choice), assets::SETTINGS);
        for word in ["claude", "code", "thread", "settings", "config", "/settings"] {
            assert!(row.keywords.contains(word), "{word}");
        }
        assert!(!row.keywords.contains("omp"), "omp's name is not the agent's: {:?}", row.keywords);
        assert_eq!(rank(std::slice::from_ref(&row), "claude").len(), 1, "typing the agent's name finds it");
        assert_eq!(rank(std::slice::from_ref(&row), "thread set").len(), 1, "typing its words finds it");
        assert_eq!(rank(&[row], "omp").len(), 0, "and omp's name does not");
        // Another agent's name, with a space in it, goes in whole.
        let cursor = Entry::thread_settings_of("Cursor Agent");
        assert_eq!(cursor.detail.as_deref(), Some("Cursor Agent's settings, in this Thread"));
        assert!(cursor.keywords.contains("cursor agent") && !cursor.keywords.contains("omp"));
    }

    // ---- the forms of an agent ----

    /// The agents that are offered where these programs are, out of the real table of agents, in a window on this Mac. dsh's own screen is
    /// its `tui` profile, which the person makes: the home that this reads is one made for the test, with it (`dsh_screen_tests` has the rows
    /// where it is not made, and `agents::dsh_remote_tests` the ones of a window on another Computer).
    #[cfg(feature = "offscreen")]
    fn offered(programs: &[&str]) -> Vec<Agent> {
        let home = crate::testkit::vendors::dsh::TestHome::new("palette-forms");
        home.make_the_screen();
        let found: std::collections::HashSet<String> = programs.iter().map(|program| program.to_string()).collect();
        crate::agents::available(&crate::agents::candidates(&crate::config::Config::default()), &found, true)
    }

    #[cfg(feature = "offscreen")]
    fn named<'a>(agents: &'a [Agent], name: &str) -> &'a Agent {
        agents.iter().find(|agent| agent.name == name).unwrap_or_else(|| panic!("{name} is not offered"))
    }

    #[cfg(feature = "offscreen")]
    #[test]
    fn an_agent_row_says_which_forms_the_agent_has_and_aider_says_it_is_a_terminal_and_nothing_else() {
        let agents = offered(&["claude", "npx", "omp", "opencode", "gemini", "dsh", "aider"]);
        let drawn = |name: &str| agent_detail(named(&agents, name));
        // Both forms: Claude Code starts as a screen and omp as a chat, and the two rows say the same thing of them.
        assert_eq!(drawn("Claude Code"), "Thread & Terminal");
        assert_eq!(drawn("omp"), "Thread & Terminal");
        assert_eq!(drawn("OpenCode"), "Thread & Terminal");
        assert_eq!(drawn("Gemini CLI"), "Thread & Terminal");
        // dsh starts as a Thread and has a screen of its own as the other form since `fix16_agent_dsh_gemini`.
        assert_eq!(drawn("dsh"), "Thread & Terminal");
        // One form: Aider has no chat.
        assert_eq!(drawn("Aider"), "Terminal only");
        // An agent whose other form cannot be started here says the one it has.
        assert_eq!(agent_detail(named(&offered(&["claude"]), "Claude Code")), "Terminal only");
        // Where only `npx` is the Thread of Claude Code is not offered at all (it was, "Thread only": the adapter was taken for the agent): its own program is what makes it be here.
        assert!(offered(&["npx"]).iter().all(|agent| agent.name != "Claude Code"));
    }

    #[cfg(feature = "offscreen")]
    #[test]
    fn what_the_search_and_the_text_of_a_script_read_of_an_agent_row_is_still_the_form_it_starts_in() {
        // `describe` tells the second line of an agent row in brackets and the scripts of the palette look for these very words.
        let agents = offered(&["claude", "npx", "omp", "dsh", "aider"]);
        let entry = |name: &str| Entry::agent(named(&agents, name));
        assert_eq!(entry("Claude Code").detail.as_deref(), Some("Terminal  \u{b7}  claude"));
        assert_eq!(entry("omp").detail.as_deref(), Some("Thread  \u{b7}  omp --mode rpc"));
        assert_eq!(entry("dsh").detail.as_deref(), Some("Thread  \u{b7}  dsh --profile acp"));
        assert_eq!(entry("Aider").detail.as_deref(), Some("Terminal  \u{b7}  aider"));
        // The drawing says more, with nothing marked as typed (whatever was matched in the old words does not fall in the new).
        let (drawn, ranges) = drawn_detail(&entry("Claude Code"), &[0, 1, 2, 3, 4, 5, 6, 7]);
        assert_eq!(drawn.as_deref(), Some("Thread & Terminal"));
        assert!(ranges.is_empty());
        // What is not an agent is drawn with the words it has and the marks in them.
        let machine = Entry::machine("box", "box", Some("me@box.example.org"), true);
        let (drawn, ranges) = drawn_detail(&machine, &[0, 1]);
        assert_eq!(drawn.as_deref(), Some("me@box.example.org"));
        assert_eq!((ranges.len(), ranges[0].clone()), (1, 0..2));
        assert_eq!(drawn_detail(&Entry::command(Command::NewTab), &[]).1, Vec::<Range<usize>>::new());
        // An agent's row that was given words of its own, as the list of the agents to chat with says how ready each is, keeps them.
        let mut ready = entry("Claude Code");
        ready.detail = Some("ready, the default \u{b7} npx -y @agentclientprotocol/claude-agent-acp".to_string());
        let (drawn, ranges) = drawn_detail(&ready, &[]);
        assert_eq!(drawn.as_deref(), ready.detail.as_deref());
        assert!(ranges.is_empty());
    }

    #[cfg(feature = "offscreen")]
    #[test]
    fn the_words_and_the_keys_of_an_agent_row_follow_the_forms_it_has() {
        let (enter, split, alt) = ("\u{21b5}", "\u{2318}\u{21b5}", "\u{2325}\u{21b5}");
        // Both: `↵` starts the first form and `⌥↵` the other.
        for first in [Form::Chat, Form::Terminal] {
            let both = Forms::Both { first };
            assert_eq!((both.words(), both.enter()), ("Thread & Terminal", "new tab"));
        }
        // Thread has its capital (fix6_thread_capital).
        assert_eq!(Forms::Both { first: Form::Terminal }.keys(), [(enter, "new tab"), (split, "split"), (alt, "as Thread")]);
        assert_eq!(Forms::Both { first: Form::Chat }.keys(), [(enter, "new tab"), (split, "split"), (alt, "in terminal")]);
        // One: no `⌥↵`; a thread that is only a thread is a new Thread, and a screen is a new tab.
        let chat = Forms::Only(Form::Chat);
        assert_eq!((chat.words(), chat.keys()), ("Thread only", vec![(enter, "new Thread"), (split, "split")]));
        let screen = Forms::Only(Form::Terminal);
        assert_eq!((screen.words(), screen.keys()), ("Terminal only", vec![(enter, "new tab"), (split, "split")]));
        // They come from the agent: what is offered here is what is said.
        let agents = offered(&["claude", "npx", "dsh", "aider"]);
        assert_eq!(Forms::of(named(&agents, "Claude Code")), Forms::Both { first: Form::Terminal });
        // dsh starts as a Thread and has its screen as the other form, as omp does (`fix16_agent_dsh_gemini`).
        assert_eq!(Forms::of(named(&agents, "dsh")), Forms::Both { first: Form::Chat });
        assert_eq!(Forms::of(named(&agents, "Aider")), screen);
        // omp starts as a chat and has its own screen as the other form: both need the one program.
        assert_eq!(Forms::of(named(&offered(&["omp"]), "omp")), Forms::Both { first: Form::Chat });
    }

    // ---- the one search ----

    fn a_session(id: &str, title: &str) -> Entry {
        let past = crate::sessions::Past {
            product: crate::sessions::Product::Claude,
            id: id.to_string(),
            title: title.to_string(),
            cwd: PathBuf::from("/work/api"),
            at: std::time::SystemTime::UNIX_EPOCH,
            file: None,
            archived: false,
            named: false,
        };
        Entry::session(&past, title, "api", "3d")
    }

    /// Entries of every kind but files and history, and the sources of those.
    fn the_things() -> (Vec<Entry>, One) {
        let agent =
            |name: &str| Entry::agent(&Agent { twin: None, name: name.into(), command: name.to_lowercase(), listed: false });
        let mut entries = vec![
            agent("Claude Code"),
            agent("Codex"),
            Entry::command(Command::NewTab),
            Entry::command(Command::SplitRight),
        ];
        for ix in 0..6 {
            entries.push(Entry::tab(ix, &format!("build {ix}"), Some("api")));
        }
        entries.push(Entry::tab(6, "notes", Some("docs")));
        entries.push(a_session("s1", "fix the build"));
        entries.push(a_session("s2", "write the docs"));
        let one = One {
            sources: Sources {
                files: Arc::new(["src/build.rs", "src/card.rs", "docs/build.md", "README.md"].map(String::from).to_vec()),
                root: Some(PathBuf::from("/work/api")),
                history: Arc::new(["cargo build --release", "git status", "cargo test"].map(String::from).to_vec()),
                ..Sources::default()
            },
            recent: Vec::new(),
        };
        (entries, one)
    }

    fn titles_of(rows: &[Row]) -> Vec<String> {
        rows.iter().map(|row| row.entry.title.clone()).collect()
    }

    fn groups_of(rows: &[Row]) -> Vec<&'static str> {
        let mut groups = Vec::new();
        for row in rows {
            if groups.last() != Some(&row.group) {
                groups.push(row.group);
            }
        }
        groups
    }

    #[test]
    fn nothing_typed_lists_what_is_recent_then_the_tabs_and_sessions_at_hand_then_the_old_groups() {
        let (entries, mut one) = the_things();
        let rows = search(&entries, &one, Narrow::All, "");
        assert_eq!(groups_of(&rows), ["Tabs", "Sessions", "Agents", "Commands"]);
        // Four tabs, and a row that says how many are not shown.
        let tabs: Vec<&Row> = rows.iter().filter(|row| row.group == "Tabs").collect();
        assert_eq!(tabs.len(), 5);
        assert_eq!(tabs[4].entry.title, "3 more tabs");
        assert!(matches!(tabs[4].entry.choice, Choice::More { narrow: Narrow::Tabs, count: 3 }));
        // The files and the history are looked for, not listed.
        assert!(!rows.iter().any(|row| matches!(row.entry.choice, Choice::File(_) | Choice::History(_))));
        // What was picked lately stands first, and is not shown twice; a file that is gone is skipped.
        let session_key = a_session("s2", "").choice.key().expect("a session has a key");
        one.recent = vec![session_key, Entry::command(Command::SplitRight).choice.key().unwrap(), "file:/gone/away.rs".to_string()];
        let rows = search(&entries, &one, Narrow::All, "");
        assert_eq!(groups_of(&rows)[0], "Recent");
        assert_eq!(titles_of(&rows)[..2], ["write the docs", Command::SplitRight.title()]);
        assert_eq!(titles_of(&rows).iter().filter(|title| *title == "write the docs").count(), 1);
        assert_eq!(rows.iter().filter(|row| row.group == "Recent").count(), 2);
    }

    #[test]
    fn a_typed_query_has_each_group_show_its_best_three_and_a_row_for_the_rest() {
        let (entries, one) = the_things();
        let rows = search(&entries, &one, Narrow::All, "build");
        let in_group = |name: &str| rows.iter().filter(|row| row.group == name).count();
        // Six tabs match: three and "3 more tabs".
        assert_eq!(in_group("Tabs"), 4);
        let more = rows.iter().find(|row| row.group == "Tabs" && matches!(row.entry.choice, Choice::More { .. })).unwrap();
        assert_eq!(more.entry.title, "3 more tabs");
        // One session, two files, one command that was run.
        assert_eq!((in_group("Sessions"), in_group("Files"), in_group("History")), (1, 2, 1));
        assert_eq!(in_group("Agents") + in_group("Commands"), 0);
        // The letters that matched in a title are marked.
        let tab = rows.iter().find(|row| row.entry.title == "build 0").unwrap();
        assert_eq!(tab.matched, [0, 1, 2, 3, 4]);
        // The group with the better match is first: a name that begins as typed beats letters that are scattered.
        let rows = search(&entries, &one, Narrow::All, "card");
        assert_eq!(groups_of(&rows), ["Files", "History"]);
        assert_eq!(rows[0].entry.title, "card.rs");
    }

    #[test]
    fn a_prefix_narrows_the_list_to_one_kind_and_the_list_is_flat() {
        let (entries, one) = the_things();
        let (narrow, rest) = goto::split("/build");
        let rows = search(&entries, &one, narrow, rest);
        assert_eq!(titles_of(&rows), ["build.rs", "build.md"]);
        assert!(rows.iter().all(|row| row.group.is_empty()));
        // A file says the folders it is in, and their letters are marked when it was they that matched.
        assert_eq!(rows[1].entry.detail.as_deref(), Some("docs"));
        let by_folder = search(&entries, &one, Narrow::Files, "docs");
        assert_eq!(titles_of(&by_folder), ["build.md"]);
        assert!(!by_folder[0].matched_detail.is_empty());
        // `#` alone is all the tabs; `@` alone is the sessions, then the agents; `!` alone is the history, as it was given.
        assert_eq!(search(&entries, &one, Narrow::Tabs, "").len(), 7);
        assert_eq!(titles_of(&search(&entries, &one, Narrow::Agents, "")), ["fix the build", "write the docs", "Claude Code", "Codex"]);
        assert_eq!(titles_of(&search(&entries, &one, Narrow::History, "")), ["cargo build --release", "git status", "cargo test"]);
        // `/` alone: only what was picked before; nothing was.
        assert!(search(&entries, &one, Narrow::Files, "").is_empty());
        // `>` is what can be done, and a tab is not.
        let commands = search(&entries, &one, Narrow::Commands, "");
        assert_eq!(titles_of(&commands), [Command::NewTab.title(), Command::SplitRight.title()]);
        assert!(search(&entries, &one, Narrow::Commands, "build").is_empty());
    }

    #[test]
    fn a_question_mark_lists_the_prefixes() {
        let (entries, one) = the_things();
        let (narrow, rest) = goto::split("?");
        let rows = search(&entries, &one, narrow, rest);
        assert_eq!(rows.len(), Narrow::PREFIXED.len());
        assert!(rows.iter().all(|row| matches!(row.entry.choice, Choice::Prefix(_))));
        assert!(rows.iter().all(|row| row.entry.detail.as_deref().is_some_and(|about| !about.is_empty())));
    }

    #[test]
    fn what_is_picked_is_remembered_by_a_key_that_still_means_something_later() {
        let (entries, _) = the_things();
        assert_eq!(Entry::command(Command::NewTab).choice.key(), Some(format!("cmd:{}", Command::NewTab.title())));
        // A tab is a place in this window as it is now; a scheme, a computer and a prefix are not looked for again.
        assert_eq!(Choice::Tab(2).key(), None);
        assert_eq!(Choice::Machine("m".into()).key(), None);
        assert_eq!(Choice::Scheme("dark").key(), None);
        assert_eq!(Choice::Prefix(Narrow::Files).key(), None);
        assert_eq!(Choice::File(PathBuf::from("/a/b.rs")).key().as_deref(), Some("file:/a/b.rs"));
        // A key finds its row again among the entries.
        for entry in &entries {
            if let Some(key) = entry.choice.key() {
                assert_eq!(recalled(&entries, &key).map(|found| found.title), Some(entry.title.clone()), "{key}");
            }
        }
        assert_eq!(recalled(&entries, "history:ls -la").map(|found| found.title).as_deref(), Some("ls -la"));
        assert!(recalled(&entries, "file:/no/such/file.rs").is_none());
        assert!(recalled(&entries, "cmd:Nothing like it").is_none());
    }

    #[test]
    fn what_was_picked_under_a_title_that_changed_finds_the_command_that_has_the_new_one() {
        let entries: Vec<Entry> = Command::ALL.iter().copied().map(Entry::command).collect();
        let titles: Vec<&str> = Command::ALL.iter().map(|command| command.title()).collect();
        for (old, new) in goto::renamed() {
            assert!(entries.iter().any(|entry| entry.choice.key().as_deref() == Some(new)), "no row has the key {new}");
            assert!(entries.iter().all(|entry| entry.choice.key().as_deref() != Some(old)), "{old} is a row's key still");
            let recent = goto::Recent::new(&[old.to_string()], &titles);
            assert_eq!(recent.list(), [new.to_string()]);
            assert!(recent.list().iter().all(|key| recalled(&entries, key).is_some()), "{old} is not found again");
        }
    }

    #[test]
    fn what_was_picked_under_the_title_case_of_a_title_finds_the_command_that_has_its_sentence_case() {
        // Every command's title was Title Case until the sentence-case sweep of 2026-10-20, and what was picked lately was kept by it.
        let entries: Vec<Entry> = Command::ALL.iter().copied().map(Entry::command).collect();
        let titles: Vec<&str> = Command::ALL.iter().map(|command| command.title()).collect();
        for now in &titles {
            let title_case: String = now.split(' ').map(|word| word[..1].to_uppercase() + &word[1..]).collect::<Vec<_>>().join(" ");
            let recent = goto::Recent::new(&[format!("cmd:{title_case}")], &titles);
            assert_eq!(recent.list(), [format!("cmd:{now}")], "{title_case}");
            assert!(recalled(&entries, &recent.list()[0]).is_some(), "{title_case} is not found again");
        }
    }

    #[test]
    fn the_new_kinds_of_row_say_what_they_are() {
        let session = a_session("abc", "fix the build");
        assert_eq!(session.detail, Some(format!("{} \u{b7} api \u{b7} 3d", crate::sessions::Product::Claude.name())));
        assert_eq!(session.copy, crate::sessions::Product::Claude.resume("abc"));
        let file = Entry::file(Path::new("/work/api/src/card.rs"), "src");
        assert_eq!((file.title.as_str(), file.detail.as_deref()), ("card.rs", Some("src")));
        assert_eq!(file.copy.as_deref(), Some("/work/api/src/card.rs"));
        assert_eq!(Entry::file(Path::new("/work/api/README.md"), "").detail, None);
        let more = Entry::more(Kind::File, 124);
        assert_eq!(more.title, "124 more files");
        assert_eq!(more.detail.as_deref(), Some("/"));
        assert!(matches!(more.choice, Choice::More { narrow: Narrow::Files, count: 124 }));
        assert_eq!(Entry::prefix(Narrow::History).title, "History");
        // A tab is found by what is in it too.
        assert!(Entry::tab(0, "shell", None).knowing("cargo build").keywords.contains("cargo build"));
        assert_eq!(Entry::history("ls -la").copy.as_deref(), Some("ls -la"));
    }

    #[test]
    fn the_letters_that_matched_are_marked_in_a_file_name_and_in_the_folders_it_is_in() {
        assert_eq!(path_marks("card", "src/card.rs", true), (vec![0, 1, 2, 3], Vec::new()));
        let (in_name, in_dir) = path_marks("srcard", "src/card.rs", false);
        assert!(!in_name.is_empty() && !in_dir.is_empty());
        assert!(in_dir.iter().all(|place| *place < 3), "the slash is not marked: {in_dir:?}");
        assert!(in_name.iter().all(|place| *place < "card.rs".len()));
        assert_eq!(path_marks("", "src/card.rs", false), (Vec::new(), Vec::new()));
    }

    #[test]
    fn every_kind_of_row_has_a_name_for_scripts() {
        let mut counts = HashMap::new();
        assert_eq!(probe_name(&Choice::Tab(0), &mut counts), "palette-tab-0");
        assert_eq!(probe_name(&Choice::Tab(1), &mut counts), "palette-tab-1");
        assert_eq!(probe_name(&a_session("s", "t").choice, &mut counts), "palette-session-0");
        assert_eq!(probe_name(&Choice::File(PathBuf::from("/a")), &mut counts), "palette-file-0");
        assert_eq!(probe_name(&Choice::History("ls".into()), &mut counts), "palette-history-0");
        assert_eq!(probe_name(&Choice::Command(Command::NewTab), &mut counts), "palette-command-0");
        assert_eq!(probe_name(&Choice::Project(PathBuf::from("/p")), &mut counts), "palette-project-0");
        assert_eq!(probe_name(&Choice::Scheme("dark"), &mut counts), "palette-scheme-0");
        assert_eq!(probe_name(&Choice::More { narrow: Narrow::Files, count: 3 }, &mut counts), "palette-more-files");
        assert_eq!(probe_name(&Choice::Prefix(Narrow::Tabs), &mut counts), "palette-prefix-tabs");
    }

    #[test]
    fn a_heading_stands_before_the_first_row_of_its_group_and_each_row_has_its_place() {
        use rows::Place;
        let lines: Vec<Line> = [Some("Agents"), None, None, Some("Commands"), None, Some("Tabs")].into_iter().map(heading).collect();
        let made = rows::layout(&lines);
        assert_eq!(
            made.places,
            [Place::Head("Agents"), Place::Row(0), Place::Row(1), Place::Row(2), Place::Head("Commands"), Place::Row(3), Place::Row(4), Place::Head("Tabs"), Place::Row(5)]
        );
        assert_eq!(made.row_place, [1, 2, 3, 5, 6, 8]);
        assert_eq!(made.heights.len(), made.places.len());
        // Nothing grouped, or a group with no name, has no heading at all.
        let plain: Vec<Line> = [None, None, Some("")].into_iter().map(heading).collect();
        assert_eq!(rows::layout(&plain).places, [Place::Row(0), Place::Row(1), Place::Row(2)]);
        assert!(rows::layout(&[]).places.is_empty());
    }

    #[test]
    fn the_list_is_cut_where_a_row_ends_whatever_the_rows_before_it_are() {
        // A second line that is a subtitle makes a row taller, and the stops are where the rows of the list end, headings and tall rows counted.
        let mut lines: Vec<Line> = [Some("Files"), None, None, Some("More")].into_iter().map(heading).collect();
        lines[1].detail = Some(SharedString::from("src/ui"));
        let stops = row_stops(&lines);
        let made = rows::layout(&lines);
        assert_eq!(stops.len(), lines.len());
        let mut at = 0.0;
        let ends: Vec<f32> = made.heights.iter().map(|height| { at += height; at }).collect();
        for (row, stop) in stops.iter().enumerate() {
            assert_eq!(*stop, ends[made.row_place[row]], "row {row} ends where the layout says");
        }
        assert!(stops.windows(2).all(|pair| pair[0] < pair[1]), "{stops:?}");
    }

    #[test]
    fn only_a_second_line_that_describes_the_row_is_a_subtitle() {
        let mut line = heading(None);
        assert!(!line.subtitled(), "no second line, no subtitle");
        line.detail = Some(SharedString::from("src/ui"));
        assert!(line.subtitled(), "the folder of a file stands under its name");
        // How a row of an agent, a session or a tab stands is said at the end of its title's line, and so is a line of a file's text, and a label of where a row lives.
        line.standing = true;
        assert!(!line.subtitled());
        line.standing = false;
        line.text = true;
        assert!(!line.subtitled());
        line.text = false;
        line.label = true;
        assert!(!line.subtitled());
    }

    #[test]
    fn a_short_label_of_where_a_row_lives_stays_on_its_line_and_a_sentence_goes_under_it() {
        let page = SharedString::from("Projects settings");
        let hint = SharedString::from("> for commands only");
        let sentence = SharedString::from("Bell is off, so a press changes nothing");
        let setting = Choice::Setting { id: "bell".to_string(), to: true };
        let more = Choice::More { narrow: Narrow::Commands, count: 3 };
        assert!(rows::is_label(&setting, Some(&page)), "the page that a switch is on");
        assert!(rows::is_label(&more, Some(&hint)), "the key that narrows to the rest of a group");
        assert!(!rows::is_label(&setting, Some(&sentence)), "why a switch does nothing is a sentence");
        assert!(!rows::is_label(&setting, None), "no second line, no label");
        // A command's second line says what it is for, and the folder of a file where it is: both go under the title however short they are.
        assert!(!rows::is_label(&Choice::Command(Command::NewTab), Some(&SharedString::from("in the folder"))));
        assert!(!rows::is_label(&Choice::File(PathBuf::from("a.rs")), Some(&SharedString::from("src"))));
    }

    #[test]
    fn the_card_fits_its_longest_title_and_stays_between_its_limits() {
        assert_eq!(fit_width(0, false), MIN_WIDTH);
        assert_eq!(fit_width(32, false), MIN_WIDTH, "the longest command title fits in the least");
        assert!(fit_width(60, false) > MIN_WIDTH);
        assert_eq!(fit_width(500, false), MAX_WIDTH);
        // A longer title never makes it narrower; the commands that were run are in a wider face.
        assert!((0..120).all(|n| fit_width(n + 1, false) >= fit_width(n, false)));
        assert!(fit_width(70, true) >= fit_width(70, false));
        // Every command is read in full by the card at the least.
        let longest = Command::ALL.iter().map(|command| command.title().chars().count()).max().unwrap_or(0);
        assert!(fit_width(longest, false) >= MIN_WIDTH);
    }

    // ---- the picker of schemes in GPUI's test context: what using it tells the window ---------------------------------------

    #[cfg(feature = "offscreen")]
    mod window_tests {
        use super::*;

        /// What a window that listens to the picker of schemes hears, in order.
        #[derive(Clone, Debug, PartialEq, Eq)]
        enum Heard {
            Preview(&'static str),
            Run(&'static str),
            Dismiss,
        }

        /// A picker of schemes that opens on the first scheme of the catalog (the one in use), and what it says while it is used.
        fn open_themes_window(
            cx: &mut gpui_kit::TestAppContext,
        ) -> (gpui_kit::AnyWindowHandle, Entity<Palette>, std::rc::Rc<std::cell::RefCell<Vec<Heard>>>) {
            let current = schemes::all()[0].id;
            let (handle, palette) = cx.update(|cx| {
                gpui_kit::init(cx);
                gpui_kit::open_window(gpui_kit::WindowOptions::default(), cx, |window, cx| {
                    let entries = schemes::all().iter().map(Entry::scheme).collect();
                    cx.new(|cx| Palette::themes(entries, current, Theme::new(Appearance::Dark), window, cx))
                })
                .expect("a window")
            });
            let heard = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
            let log = heard.clone();
            cx.update(|cx| {
                cx.subscribe(&palette, move |_, event: &PaletteEvent, _| {
                    log.borrow_mut().push(match event {
                        PaletteEvent::Preview(id) => Heard::Preview(id),
                        PaletteEvent::Run { choice: Choice::Scheme(id), .. } => Heard::Run(id),
                        PaletteEvent::Dismiss => Heard::Dismiss,
                        _ => panic!("a picker of schemes said something that is not of schemes"),
                    });
                })
                .detach();
            });
            (handle, palette, heard)
        }

        fn themes_window(
            cx: &mut gpui_kit::TestAppContext,
        ) -> (crate::probe::WindowGuard, gpui_kit::AnyWindowHandle, Entity<Palette>, std::rc::Rc<std::cell::RefCell<Vec<Heard>>>) {
            let guard = crate::probe::lock_window();
            let (handle, palette, heard) = open_themes_window(cx);
            (guard, handle, palette, heard)
        }

        /// A key pressed in the palette, as the window gives it to it.
        fn press(cx: &mut gpui_kit::TestAppContext, handle: gpui_kit::AnyWindowHandle, palette: &Entity<Palette>, key: &str) {
            let event = KeyDownEvent {
                keystroke: crate::testkit::keys::parse(key).expect("a key"),
                is_held: false,
                prefer_character_input: false,
            };
            cx.update_window(handle, |_, window, cx| palette.update(cx, |palette, cx| palette.key_down(&event, window, cx))).unwrap();
        }

        #[gpui_kit::test]
        fn the_picker_opens_on_the_scheme_in_use_and_says_nothing_until_a_row_is_moved_to(cx: &mut gpui_kit::TestAppContext) {
            let (_guard, _handle, palette, heard) = themes_window(cx);
            assert!(heard.borrow().is_empty(), "nothing is tried on yet: the first row is what the window wears");
            let told = cx.update(|cx| palette.read(cx).describe(cx));
            assert!(told.starts_with("palette: themes,"), "{told}");
            assert!(told.contains(&format!("> {}", schemes::all()[0].name)), "the row of the scheme in use is the chosen one: {told}");
        }

        #[gpui_kit::test]
        fn each_move_of_the_keys_over_the_schemes_tells_the_window_the_scheme_to_wear_and_the_ends_join_up(cx: &mut gpui_kit::TestAppContext) {
            let (_guard, handle, palette, heard) = themes_window(cx);
            let ids: Vec<&'static str> = schemes::all().iter().map(|scheme| scheme.id).collect();
            for key in ["down", "down", "up", "ctrl-n", "ctrl-p"] {
                press(cx, handle, &palette, key);
            }
            assert_eq!(
                *heard.borrow(),
                [ids[1], ids[2], ids[1], ids[2], ids[1]].map(Heard::Preview),
                "↓ and ⌃N go on, ↑ and ⌃P go back"
            );
            heard.borrow_mut().clear();
            // Up from the first row goes round to the last, and down from the last goes round to the first.
            press(cx, handle, &palette, "up");
            press(cx, handle, &palette, "up");
            let last = *ids.last().unwrap();
            assert_eq!(*heard.borrow(), [Heard::Preview(ids[0]), Heard::Preview(last)]);
            press(cx, handle, &palette, "down");
            assert_eq!(heard.borrow().last(), Some(&Heard::Preview(ids[0])));
        }

        #[gpui_kit::test]
        fn pointing_at_a_scheme_tries_it_on_once_and_pointing_at_the_same_row_again_says_nothing(cx: &mut gpui_kit::TestAppContext) {
            let (_guard, handle, palette, heard) = themes_window(cx);
            let ids: Vec<&'static str> = schemes::all().iter().map(|scheme| scheme.id).collect();
            cx.update_window(handle, |_, _, cx| {
                palette.update(cx, |palette, cx| {
                    palette.point_at(3, cx);
                    palette.point_at(3, cx);
                    palette.point_at(0, cx);
                })
            })
            .unwrap();
            assert_eq!(*heard.borrow(), [Heard::Preview(ids[3]), Heard::Preview(ids[0])]);
        }

        #[gpui_kit::test]
        fn typing_tries_on_the_best_match_and_the_keys_then_go_on_from_it(cx: &mut gpui_kit::TestAppContext) {
            let (_guard, handle, palette, heard) = themes_window(cx);
            let entries: Vec<Entry> = schemes::all().iter().map(Entry::scheme).collect();
            let hits = rank(&entries, "nord");
            let (best, next) = (&entries[hits[0].entry].choice, hits.get(1).map(|hit| &entries[hit.entry].choice));
            cx.update_window(handle, |_, window, cx| palette.update(cx, |palette, cx| palette.type_text("nord", window, cx))).unwrap();
            let Choice::Scheme(best) = best else { panic!("a row of schemes") };
            assert_eq!(heard.borrow().last(), Some(&Heard::Preview(best)), "{:?}", heard.borrow());
            if let Some(Choice::Scheme(next)) = next {
                press(cx, handle, &palette, "down");
                assert_eq!(heard.borrow().last(), Some(&Heard::Preview(next)));
            }
        }

        #[gpui_kit::test]
        fn when_what_is_typed_matches_no_scheme_the_window_is_told_to_wear_the_one_that_was_in_use(cx: &mut gpui_kit::TestAppContext) {
            let (_guard, handle, palette, heard) = themes_window(cx);
            let ids: Vec<&'static str> = schemes::all().iter().map(|scheme| scheme.id).collect();
            press(cx, handle, &palette, "down");
            cx.update_window(handle, |_, window, cx| palette.update(cx, |palette, cx| palette.type_text("zzzz", window, cx))).unwrap();
            assert_eq!(heard.borrow().last(), Some(&Heard::Preview(ids[0])), "{:?}", heard.borrow());
            // The keys have no row to move over, and say nothing more; Enter has nothing to choose.
            let said = heard.borrow().len();
            press(cx, handle, &palette, "down");
            press(cx, handle, &palette, "enter");
            assert_eq!(heard.borrow().len(), said);
        }

        #[gpui_kit::test]
        fn enter_chooses_the_scheme_on_the_row_and_escape_leaves_the_picker_without_one(cx: &mut gpui_kit::TestAppContext) {
            let ids: Vec<&'static str> = schemes::all().iter().map(|scheme| scheme.id).collect();
            let (_guard, handle, palette, heard) = themes_window(cx);
            press(cx, handle, &palette, "down");
            press(cx, handle, &palette, "enter");
            assert_eq!(*heard.borrow(), [Heard::Preview(ids[1]), Heard::Run(ids[1])], "the row that was tried on is the one that is kept");
            let (handle, palette, heard) = open_themes_window(cx);
            press(cx, handle, &palette, "down");
            press(cx, handle, &palette, "down");
            press(cx, handle, &palette, "escape");
            assert_eq!(*heard.borrow(), [Heard::Preview(ids[1]), Heard::Preview(ids[2]), Heard::Dismiss], "Escape chooses nothing");
        }

        #[gpui_kit::test]
        fn the_rows_of_agents_say_the_forms_they_have_in_words_and_have_no_keys_or_chips_of_their_own(cx: &mut gpui_kit::TestAppContext) {
            let _guard = crate::probe::lock_window();
            let agents = offered(&["claude", "npx", "dsh", "aider"]);
            let entries: Vec<Entry> =
                ["Claude Code", "dsh", "Aider"].into_iter().map(|name| Entry::agent(named(&agents, name))).collect();
            let (_handle, palette) = cx.update(|cx| {
                gpui_kit::init(cx);
                gpui_kit::open_window(gpui_kit::WindowOptions::default(), cx, |window, cx| {
                    cx.new(|cx| Palette::chat_agents(entries, "none".to_string(), Theme::new(Appearance::Dark), window, cx))
                })
                .expect("a window")
            });
            let drawn: Vec<(String, String)> = cx.update(|cx| {
                palette
                    .read(cx)
                    .lines()
                    .iter()
                    .map(|line| {
                        assert!(matches!(line.trailing, Trailing::None), "an agent row ends in nothing: its keys are in the foot");
                        (line.title.to_string(), line.detail.as_ref().map(ToString::to_string).unwrap_or_default())
                    })
                    .collect()
            });
            assert_eq!(
                drawn,
                [
                    ("Claude Code".to_string(), "Thread & Terminal".to_string()),
                    ("dsh".to_string(), "Thread & Terminal".to_string()),
                    ("Aider".to_string(), "Terminal only".to_string()),
                ]
            );
            // The foot says what the keys do with the row that is chosen: the other form of an agent that has two is one of them, and
            // an agent has the command it starts to copy (Thread has its capital: fix6_thread_capital).
            let keys = cx.update(|cx| palette.read(cx).footer_keys());
            assert_eq!(
                keys,
                [("\u{21b5}", "new tab"), ("\u{2318}\u{21b5}", "split"), ("\u{2325}\u{21b5}", "as Thread"), ("\u{21e7}\u{21b5}", "copy")]
            );
            // What a script reads of the same rows is still the form each starts in: the scripts of the palette look for it.
            let told = cx.update(|cx| palette.read(cx).describe(cx));
            for row in ["Claude Code  [Terminal  \u{b7}  claude]", "dsh  [Thread  \u{b7}  dsh --profile acp]", "Aider  [Terminal  \u{b7}  aider]"] {
                assert!(told.contains(row), "{row} is not in {told}");
            }
        }

        #[gpui_kit::test]
        fn the_row_of_an_agent_that_has_a_tip_says_it_when_rested_on_and_no_other_row_does(cx: &mut gpui_kit::TestAppContext) {
            let _guard = crate::probe::lock_window();
            let agents = offered(&["claude", "npx", "dsh", "aider"]);
            let claude = named(&agents, "Claude Code");
            let tip = RowTip {
                command: claude.command.clone(),
                label: "Claude Code: plan left".to_string(),
                body: "Weekly: 55% left, resets Tue 08:59".to_string(),
            };
            let entries: Vec<Entry> = ["Claude Code", "dsh"].into_iter().map(|name| Entry::agent(named(&agents, name))).collect();
            let (_handle, palette) = cx.update(|cx| {
                gpui_kit::init(cx);
                gpui_kit::open_window(gpui_kit::WindowOptions::default(), cx, |window, cx| {
                    cx.new(|cx| Palette::chat_agents(entries, "none".to_string(), Theme::new(Appearance::Dark), window, cx).with_tips(vec![tip]))
                })
                .expect("a window")
            });
            let drawn: Vec<Option<(String, String)>> = cx.update(|cx| {
                palette.read(cx).lines().iter().map(|line| line.tip.as_ref().map(|(label, body)| (label.to_string(), body.to_string()))).collect()
            });
            assert_eq!(
                drawn,
                [Some(("Claude Code: plan left".to_string(), "Weekly: 55% left, resets Tue 08:59".to_string())), None],
                "the tip is on the row of the agent that starts with that command, and on no other"
            );
            // A script reads it too, under the row it is of.
            let told = cx.update(|cx| palette.read(cx).describe(cx));
            assert!(told.contains("      tip: Claude Code: plan left: Weekly: 55% left, resets Tue 08:59\n"), "{told}");
            assert_eq!(told.matches("tip:").count(), 1, "one row has a tip: {told}");
        }

        #[gpui_kit::test]
        fn a_palette_that_is_not_of_schemes_never_asks_the_window_to_change_its_look(cx: &mut gpui_kit::TestAppContext) {
            let _guard = crate::probe::lock_window();
            let (handle, palette) = cx.update(|cx| {
                gpui_kit::init(cx);
                gpui_kit::open_window(gpui_kit::WindowOptions::default(), cx, |window, cx| {
                    let entries = Command::ALL.iter().copied().map(Entry::command).collect();
                    cx.new(|cx| Palette::tabs(entries, Theme::new(Appearance::Dark), window, cx))
                })
                .expect("a window")
            });
            let previews = std::rc::Rc::new(std::cell::Cell::new(0));
            let count = previews.clone();
            cx.update(|cx| {
                cx.subscribe(&palette, move |_, event: &PaletteEvent, _| {
                    if matches!(event, PaletteEvent::Preview(_)) {
                        count.set(count.get() + 1);
                    }
                })
                .detach();
            });
            for key in ["down", "down", "up"] {
                press(cx, handle, &palette, key);
            }
            cx.update_window(handle, |_, _, cx| palette.update(cx, |palette, cx| palette.point_at(2, cx))).unwrap();
            assert_eq!(previews.get(), 0);
        }
    }
}
#[cfg(test)]
mod state_titles_tests;
#[cfg(test)]
mod version_info_tests;
// The two commands of `build132_rex_small_parity` (b648, b649): their words, and that neither has a key or a list.
#[cfg(test)]
mod rex_commands_tests;
#[cfg(test)]
mod tabs_hide_tests;
// The commands for the window's top row (`chrome`): their words, and that none has a key or a list.
#[cfg(test)]
mod toolbar_commands_tests;
#[cfg(test)]
mod tab_mark_tests;
// These tests run in GPUI's test context, which the kit has only with its test support: the offscreen shape (as `chat_ui::window_tests`).
#[cfg(all(test, feature = "offscreen"))]
mod switch_key_tests;
// The small words of the palette from Rex (`build134_rex_small_words`): the line of a command that has a price, and the verb of one that flips a setting.
#[cfg(test)]
mod small_words_tests;
// `Insert recent path...` (`build186`, l2): the command's words, its row in the table of keys with no key, and the rows of its list.
#[cfg(test)]
mod recent_paths_command_tests;
// The command that puts the list of the vertical tabs at the other edge (`tabs_side`, build187): its two titles, its words, and that it has no key.
#[cfg(test)]
mod tabs_side_tests;
// The command that puts the strip of the horizontal tabs at the other edge (`strip_at`, his A1039f): its two titles, its words, and that it has no key.
#[cfg(test)]
mod strip_at_tests;
// The rows that stand in for the Mac's menu bar on Windows (`build177_win_keys_fonts_and_look`, t4).
#[cfg(test)]
mod menu_rows_tests;
// The commands that only a Mac has, which the palette of Windows does not list (`build208_win_words_and_dead_rows`, w3).
#[cfg(test)]
mod mac_only_tests;
// `New Browser tab` (`build294_browser_is_a_tab`): its words, that it has no key or list, and where it stands among the lines that make a tab.
#[cfg(test)]
mod browser_tab_tests;
// The rows `New Tab: SHELL` for the shells of a PC (`os_shell::list`, b2507): their titles, the words that find them, and what a pick of one is called by.
#[cfg(test)]
mod shell_rows_tests;
// The commands that came with the choices of the shape of the window (his A1046b, A1046c): `Reveal the tabs` and `Show only online computers`: their titles, their words, and that neither has a key.
#[cfg(test)]
mod shape_choices_tests;
// `Open SSH config file` (b3581): that it is in the list once with no key, and the words that find it.
#[cfg(test)]
mod ssh_config_row_tests;
// `⌘↵` on the row of a command whose key can be changed asks for the recorder of that key, and the foot says so (Rex Beta's `⌘↵ Change Keybinding`).
#[cfg(all(test, feature = "offscreen"))]
mod rebind_foot_tests;
// The keys of the row of a file that the one search found: Enter opens it, `⌘↵` adds its name to the prompt, and the foot says both.
#[cfg(all(test, feature = "offscreen"))]
mod file_row_keys_tests;
// A key set on a command where the command stands in the list: `⌘↵`, the chip and the well, Esc, a refused press, and what the window is told (b2510).
#[cfg(all(test, feature = "offscreen"))]
mod key_recorder_tests;
// The same, when the key is another command's: it is taken from that command and both are written; on a PC a key that Windows keeps is refused.
#[cfg(all(test, feature = "offscreen"))]
mod key_take_tests;
// The character that the AltGr key of a PC types is text in a list of the palette, and no Control-N or Control-P.
#[cfg(all(test, feature = "offscreen"))]
mod altgr_tests;
// `⇧↵` on a row that stands for some text copies it, and the window is told so before it is told that the palette is done.
#[cfg(all(test, feature = "offscreen"))]
mod copy_row_tests;
// `Change cursor style`, the neighbour of `Change cursor blink interval`: its title, the words that find it, and that it has no key and opens the list of the five shapes.
#[cfg(test)]
mod cursor_style_tests;
// `Close a port forward...`, `Close all port forwards` and `Keep a port forward...` (the forwards of the Computer, from the palette): their words, that they have no key, and the row of a forward.
#[cfg(test)]
mod forward_commands_tests;
// The commands for the look of the terminal that Rex Beta's palette sets by words (b5130 to b5141), and the line `Remove NAME` (b5107): found by the words for them, with no key, the chevron only where a list comes next.
#[cfg(test)]
mod terminal_look_commands_tests;
// The room round the text of a pane and what fills it, as the palette sets them (`Change horizontal padding...`, `Change vertical padding...`, `Change padding fill...`, b5143, b5144), and the row for the import of a whole
// other terminal (`Import from another terminal...`, b5145): found by the words for them, with no key, the chevron only where a list comes next.
#[cfg(test)]
mod padding_commands_tests;
// `Import theme file...`, the row that takes ONE theme file (b5145): its words, and that it has no key and opens no list.
#[cfg(test)]
mod import_theme_file_tests;
// `Open diagnostics`, the row of the key Shift-Command-comma: its words, its key and that it opens no list.
#[cfg(test)]
mod open_diagnostics_tests;
// `New standing agent`, the row that opens the form of a new Automation: its words, that it has no key of its own and that it opens no list.
#[cfg(test)]
mod new_standing_agent_tests;
// `Open macOS permissions`, the row for the page of what macOS may ask for: its words, that it can be given a key and that only a Mac lists it.
#[cfg(test)]
mod open_permissions_tests;
// The three rows that walk from one project to another (`Next project`, `Previous project`, `Go to recent project`): their words, that they have no key and open no list.
#[cfg(test)]
mod project_walk_commands_tests;
// The three rows that hold Back, Go to recent tab and Focus back to one project, and `Rename project...`: their words, that they have no key and open no list.
#[cfg(test)]
mod project_history_commands_tests;
// The palette's lines for a Thread as a file (`Import Thread...`): their words, and that they have no key and open no list.
#[cfg(test)]
mod thread_file_commands_tests;
// The next filter of the one search (b3577): the ring of narrowings and the query that a step of it makes.
#[cfg(test)]
mod filter_cycle_tests;
// The rows of the settings pages as doors of the palette (b3180): the line of a row, its key, that it is quiet at rest and listed by `set `.
#[cfg(test)]
mod setting_door_tests;
// The palette's one line for `tab_status` (`Show Activity in Tabs` and `Hide Activity in Tabs`): its words, that it has no key of its own and that it is in the list once.
#[cfg(test)]
mod tab_status_tests;
// The palette's one line for muting the tab in front (`Mute tab`, b4152): its words in each state, that it has no key of its own and a row to give it one, and its name in scripts.
#[cfg(test)]
mod mute_tab_tests;
// `Go to recent folder...`: the command's words, its key, and the rows of its list.
#[cfg(test)]
mod recent_directory_command_tests;
// `Go to folder in new tab...`: the command's words, that it has no key and opens a list, and the rows of its list.
#[cfg(test)]
mod folder_in_new_tab_command_tests;
// The commands that came with the palette's typed question, its lists of values and its page of keys: found by the words for them, and the chevron and the key that each has.
#[cfg(test)]
mod value_commands_tests;
// `Open a link on the screen...` (b3628): the command's words and key, and the rows of its list.
#[cfg(test)]
mod screen_links_tests;
// The five lines in this window's own words, `Focus filter`, `Refresh sessions`, `Set update channel...`, `Set update automation...` and `Copy diagnostics report` (his b4163).
#[cfg(test)]
mod five_commands_tests;
// The three commands that move the tab in front to another project (b4266) and the words `Focus Tab Filter` (b4261) finding `Focus filter`.
#[cfg(test)]
mod move_tab_commands_tests;
// The palette's one line for the capsule of Back and Forward (`Show back and forward buttons` and `Hide back and forward buttons`, b4145): its words in each state, that it has no key of its own and that it is in the list once.
#[cfg(test)]
mod nav_buttons_tests;
// The palette's line `Disconnect NAME` (`computers_disconnected`, b4147): its words, where it is found, that it is quiet at rest, and the name a script presses it by.
#[cfg(test)]
mod disconnect_tests;
// The names that the page of the two interface styles lists them by: said in the words of the window, as the other places that name the styles say them.
#[cfg(test)]
mod style_names_tests;
// The rest of the word that the lit row offers, shown after the caret: when there is one, how far it goes, and that nothing is offered where the typed words are not the beginning of any.
#[cfg(test)]
mod complete_tests;
// The rules of the lists of the one search that keep its place and say what each row is doing, in logic.
#[cfg(test)]
mod list_place_tests;
// `Stop the agent`: in the list once, no key of its own, found by its words, a name in scripts that leaves the places of the other rows, and the quiet row (`Entry::off`).
#[cfg(test)]
mod stop_agent_tests;
// The letters of a row that the same keys on the other layout found are drawn where the English query draws them (`ыкс` for `src`).
#[cfg(test)]
mod other_layout_marks_tests;
// `Move pane to tab...` (b5118): the command's words, that it has no key and opens a list, and the row that a typed name makes at the foot of the list.
#[cfg(test)]
mod move_pane_to_tab_tests;
// A command whose name begins with the typed words stands above the door to a row of the settings that the same words find: the order of the two and what is left alone.
#[cfg(test)]
mod door_order_tests;

#[cfg(test)]
mod nothing_words_tests;
// Words that nothing in a list of files that is not whole goes with: the rest is read, or it did not come, and neither is "nothing matches".
#[cfg(test)]
mod nothing_files_read_tests;
// A command whose title is the typed whole stands first, above the rows that only have the words in their keywords or their second line.
#[cfg(test)]
mod whole_title_tests;

// A row of the settings that was renamed is found by the name it had, in the palette as in the search of the settings.
#[cfg(test)]
mod renamed_doors_tests;

mod needs_a_tab;

#[cfg(test)]
mod names_table_tests;
#[cfg(test)]
mod profile_row_tests;
// `Resume when the limit resets` and `Compact context`: each in the list once, with no key of its own, found by its words, and a name in scripts that leaves the places of the other rows.
#[cfg(test)]
mod resume_compact_rows_tests;
// `Fix CI`, `Merge` and `Bring back`, the words for the buttons of a card of the Board: each in the list once, with no key of its own, found by its words, and a name in scripts that leaves the places of the other rows.
#[cfg(test)]
mod board_acts_rows_tests;
// `Restart agent`: in the list once, with no key of its own, found by its words, and a name in scripts that leaves the places of the other rows.
#[cfg(test)]
mod restart_agent_row_tests;
// `Connection help`: in the list once, with no key of its own, found by the words of a stuck agent, and a name in scripts that leaves the places of the other rows.
#[cfg(test)]
mod connection_help_row_tests;
