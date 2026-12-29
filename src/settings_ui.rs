//! The settings: the choices that are made often, as switches and steppers.
//! Each one is written to `config.toml` as it is made (the rest of the file
//! stays as the user wrote it) and is in effect at once. What is not here is
//! in the file, which is one click away.

use crate::agent_sense;
use crate::agents;
use crate::assets;
use crate::config::{self, Config, MachineConfig, RailPeeks, RailShow, RailSide, ThemeChoice};
use crate::config_edit::{Pick, Shortcut};
use crate::controls;
use crate::design::{self, Lit, Surface as _, Tone};
use crate::field::{Field, FieldEvent};
use crate::hotkey;
use crate::mcp_setup;
use crate::probe::{self, named};
use crate::settings_search;
use crate::projects;
use crate::remote;
use crate::speech::{self, Access};
use crate::theme::{Theme, schemes};
use crate::welcome;
use crate::widgets::{self, Kind};
use crate::workspace::glyph;
use gpui_kit::component::switch::Switch;
use gpui_kit::base::FocusTrapElement as _;
use gpui_kit::component::{Disableable as _, Sizable as _, Size};
use gpui_kit::prelude::FluentBuilder as _;
use crate::scale::px;
use gpui_kit::{
    AnyElement, AppContext as _, ClickEvent, Context, Div, ElementId, Entity, EventEmitter, HighlightStyle, StyledText,
    FocusHandle, Focusable, Hsla, InteractiveElement, IntoElement, KeyDownEvent, MouseButton, MouseDownEvent,
    ParentElement, Render, ScrollHandle, SharedString, Stateful, StatefulInteractiveElement, Styled, Subscription, Task,
    Window, div, point,
};
use std::any::Any;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

mod computers;
mod computers_check;
mod count_badge;
// The label of a page in the list of pages: one line, ending at a whole word where the room of its row is less than the words need.
mod rail_label;
pub use computers::{Computing, Reconnect};
pub(crate) use schedules::NOTHING_RUNS;
mod cap_rows;
mod checkpoints_page;
mod clean_rows;
// The Projects page's row `Worktree folder`: where the Worktrees of the Tasks are made (`worktree_dir`).
mod worktree_folder_row;
// The Projects page's switch `Show ignored files`: whether the Files panel lists what git leaves out (`show_ignored_files`).
mod show_ignored_row;
// The Projects page's block `Branch prefix`: what the branch of a new Task begins with (`worktree_branch_prefix`), and the fields of blocks like it (`row_fields`).
mod branch_prefix_row;
mod row_fields;
// The Projects page's switch `Drop agent credit`: whether a merge leaves the line that names an agent out of its message (`merge_drop_agent_line`).
mod merge_line_row;
mod customize;
/// A throwaway home for a window test outside this module that opens the sheet: the sheet reads that, never the home of whoever runs the test.
#[cfg(all(test, feature = "offscreen"))]
pub(crate) use customize::Stand as CustomizeStand;
mod library_page;
pub(crate) mod plugins_get;
mod plugins_list;
pub(crate) mod plugins_page;
mod plugins_review;
mod schedules;
mod schedule_form;
mod schedule_when;
mod browser_card;
// The row `Search engine` in `More` of the Tools page: the engine of the address field (`browser_search`).
mod browser_search_row;
// The row `Default zoom` in `More` of the Tools page: the zoom a page of the Browser opens at (`browser_zoom`).
mod browser_zoom_row;
pub(crate) mod agents_page;
mod catalogue_page;
mod rail_page;
mod about_page;
pub(crate) use about_page::AtStake;
// The page of everything that can be updated: Cursio, each agent and the session server, in one shape, with the settings of the look behind `More` (`updates_page.rs`).
mod updates_page;
// The two sheets that take Cursio out: of every agent (Agents, the foot of More) and off this Mac (About), each on the steps of `cursio uninstall` (`leave.rs`).
mod leave;
// The sheet that brings Cursio into every agent that is here, with the list of what it writes shown first (Agents, More, just above the row that takes Cursio out).
mod bring_in_sheet;
// The sheet that moves some of the settings to another computer or from one, as a file that is saved and a file that is read, with what it would change shown first (General, More).
mod transfer_sheet;
mod reader;
// The card `Help and feedback` that ends About: the guide, the list of settings, a way to tell what is wrong, and the licenses.
mod about_links;
// The card `Server log` of About: the end of what the session server wrote, read when it is opened and when a person asks again.
mod about_server_log;
// The page of what the agents' plans say, and what they used (`build280_subscriptions_place`).
mod subscriptions_page;
pub(crate) mod teach_page;
pub(crate) mod presets;
mod terminal_page;
mod page_tiles;
mod general_page;
mod dictation_page;
mod dictation_test;
mod speech_rows;
mod speech_local;
mod notifications_page;
// The card `Ask first` that follows the rows of General: three switches that make a press that takes something away ask first.
mod ask_first;
mod command_row;
mod editor_row;
// The fold `Editor for a kind of file` after the rows of the Files panel on the Projects page (`[editor_kinds]`).
mod editor_kinds_row;
// The fold `Your projects` at the end of the Projects page: a name and a logo for a project, and the projects that were taken out of the list (`[projects."/folder"]`).
// The palette's `Rename project...` asks it which names it refuses (`name_fault`).
pub(crate) mod your_projects;
mod projects_list;
// Its end: where the project is set up, `Remove` with the question it asks first, and the projects that were taken out with `Put back`.
mod your_projects_remove;
// The folders that a project keeps beside its own, in its open line: `Also works in` (`more_folders.rs`).
mod more_folders;
pub(crate) mod login_item;
mod keys;
mod keyboard_page;
mod long_pages;
// The rows of the Appearance page behind its first card, in folds that each have a name and a count (`Icons (6)`), and the rule of which of them open by themselves.
mod appearance_folds;
// The rows of the Terminal page behind its first card, in folds that each have a name and a count (`Pasting and links (6)`), and the rule of which of them open by themselves.
mod terminal_folds;
mod terminal_tabs;
mod tab_strip;
mod page_words;
// One sentence for each page, under its title and in the search (`design51`).
mod page_leads;
// The calm shape of a page: one row, one group, one fold, the list of pages in its clusters, and the words a row may say, counted.
mod calm;
// The numbers of a page's head and of the labels over its cards, as one table with the reason of each (`design51`).
pub(crate) mod rhythm;
mod result_cards;
mod roots;
mod tools_page;
mod project_scope;
// The settings that projects say for themselves, as a list (`search_filters.rs` gives it to `@project`).
mod project_overrides;
// The row that each setting of the general file is told on, which a line of `@changed` goes to.
mod rows_of_keys;
// The filters of the search: `@changed` and `@project`, and the Reset of a line that they list.
mod search_filters;
mod bring;
mod lit_row;
mod selection_rows;
mod theme_pair;
mod visits;
// Where the keyboard is when a key took the person to a row, and what a reader is told of it (`arrival.rs`).
mod arrival;
// What this visit has changed, with the strip and the tray that show it and take it back (`changed.rs`).
mod changed;
// What a person keeps of the settings from one opening to the next: where the page was scrolled to, the words of the search, the folds that were open, `This project`.
mod memory;
pub use memory::SettingsMemory;
use crate::design::{Form, Shaped};
mod terminal_command_row;
// The rows `App links` and `Trusted links` of the Terminal page (build186, l1).
mod trusted_links;
// The Computers page's block `Name this Mac` (`this_mac_name`, `build132_rex_small_parity` t2, b649).
mod this_mac_name_row;
// The rows `New Worktree command` and `Removal command` at the end of the Worktrees rows of the Projects page (`worktree_made_command`, `worktree_removed_command`).
mod worktree_command_rows;
// The block of the Computers page about the agent that ssh asks for keys (A1065, his Rex Beta survey of 2026-11-22: b3513 to b3516, b3581).
mod ssh_agent_block;
// What the open part of a computer lets a person choose about it: the picture, whether the list of the tabs shows it, the field that narrows the list (A1065: b3510, b3511, b3512).
mod computer_looks_rows;
// The Dictation page's block `Words that send` (`voice.send_words`, b3379).
mod send_words_row;
mod voice_models;
mod voice_health;
mod screen_doctor;
// The Dictation page's block `Corrected words` (`[[voice_term]]`): the list of what a person put right in dictated words, to change, take out and undo.
pub(crate) mod voice_terms_page;
#[cfg(target_os = "macos")]
mod voice_download;
pub(crate) use voice_terms_page::{reply_engine, engine::Engine as ReplyEngine};
// What that block holds of a change that is on its way to the writer and of the way back from the one before.
mod voice_terms_undo;
// The block `Custom instructions` in the fold `More` of the Agents page: one text that every agent is told (`custom_instructions`, b2751).
mod instructions_row;
// The Reset of a text area of a person's own words asks first (`Sure? Reset it`).
mod reset_sure;
// The block `Commit and pull request asks` in the fold `More` of the Agents page: the words of the two asks of the Changes view (`[prompts]`: `git_commit`, `git_pull_request`).
mod ask_words;
// What the three text areas above owe the file when the window goes with the keyboard still in one.
mod typed_kept;
mod typed_picks;
mod merged;
mod pane_rows;
mod sheet_rows;
mod new_tab_row;
mod notify_grid;
// What the events card says of each way that is on and quiet, and what its Play button does: the rules, with no drawing.
mod notify_events;
// The tone of each event at the end of its line in the events card, with a Play button for each (`notifications.working_tone` and the three like it, b3507).
mod tone_rows;
// The faint edge under the head of a page while its body is scrolled (pack_zone_s04, S4-SH09).
mod head_edge;
// The choice `Model for small jobs` in an agent's panel on the Agents page (`build138_thread_send_models` t2).
mod small_job_model;
// The switches of the Terminal and Notifications pages as data, for the palette's `set ` commands (`build106`, t3).
pub(crate) mod switches;
// The rows of the pages as doors of the palette: a line for each row of Settings, found by the name of the row (b3180).
pub(crate) mod rows;
// The row Interface style: Glass or Classic as the two words of a track, and what the system says of Glass (build119).
mod style_cards;
// The words of a track under the miniature: the theme, where the tabs stand and the interface style, each as a track of words with the names the picture cards had.
mod look_track;
// The one miniature of the window over the first card of Appearance and of Rail: the theme, the tabs, the material and the scale of the window as they are worn.
mod miniature;
// The picture of a tab's marks under the heading `Icons` of the Appearance page, which follows the rows under it (b3327).
mod tab_icons_preview;
// The agents that are here, as chips over the field of the agent of an Automation (build140, t2).
mod schedule_agents;
// The row `Scheme editor` of the Appearance page: the button that opens the sheet that edits a colour scheme (`build185_rex_theme_editor`).
mod scheme_editor_row;
// The list `Your schemes` of the Appearance page: the looks of a person's own, with the field that narrows them (b3509).
mod own_themes;
// The row `Import theme` of the Appearance page: a button that opens the file panel for any file and wears the look that the file makes (b3521).
mod theme_import;
// The sheet that a Thread theme file comes to when it is chosen on `Import theme`: what the file holds and what is not in it, shown before anything is added.
mod thread_theme_sheet;
// The row `Color schemes` of the Appearance page: a strip of cards, one for each look, and a pocket for each page of it (b3478).
mod theme_carousel;
// The settings that only a Mac can keep, and the one line that stands in place of their control on Windows (build177, t6).
mod mac_only;
// The rows that hang on another setting and are not drawn while it stands the other way: the one table that the page, the search and the palette go by.
mod hung;
// The rows of the Quick Terminal on the Keyboard page: the switch, the key, the screen, the edge and its size, and when it goes away (`quick_terminal.rs`).
mod quick_terminal_rows;
// The lines of Settings, Computers taken by hand and let go on another, which puts the computers in the order a person likes (`machine_order`).
mod computer_order;
// Calling a computer of the list by another name: `Rename` under its line, once the line is pressed open (`Pick::RenameMachine`).
mod computer_rename;
#[cfg(test)]
mod computer_rename_tests;
// Whether a Manager may put new work on a computer, how many workers at once, and the folders there that hold a clone of a project: the rows under the line of a computer (`Pick::ComputerForWork`).
mod computer_work_rows;
// The page of what `cursio doctor` and `cursio plugin doctor` say, in the window, with the button that copies it for an issue (b2609).
mod diagnostics_page;
// What on that page is not as it should be, first and with one button each: the faults, and where each button goes.
mod diagnostics_attention;
// The report for an issue, read in the page before it is copied.
mod diagnostics_report;
// The live cards of that page: the events of the window, the GPU share of each program, the connections to the session servers and a console that asks the session server one question (b1708).
mod diagnostics_live;
// The page `macOS permissions`: what Cursio asks macOS for, whether it has it, and the button that opens the pane where it is switched on (b2608).
mod permissions_page;
// The way into a pane of System Settings for the doors that are not a page's own: the strip of a spoken conversation and its gear take the step that the page's rows take where the system says no.
pub(crate) use permissions_page::open_system_pane;
// What the tests of those doors say of the system and read of it, and the address of System Settings itself (the panes that a Mac may not have: a PC has no System Settings to fall back to).
#[cfg(all(test, target_os = "macos"))]
pub(crate) use permissions_page::{SETTINGS_ROOT, panes_handed, pretend_panes_not_taken};
// What a Windows PC says to the page `Dictation` and to its test: the microphone, the recognizers that it lists and the way a spoken conversation would be heard, read as the conversation reads them.
#[cfg(any(windows, test))]
mod pc_voice;
// The sentence that the row `Update channel` says under its title for a channel, which the palette's page of the channels says under each of its rows too.
pub(crate) use about_page::channel_detail as update_channel_sentence;
// What a level of Cursio's tools lets an agent do, in the card's words, which the tools rows of a Thread's `+` list say too.
pub(crate) use tools_page::what_a_level_gives;
// The accounts of an agent, as the part of its card that says who it is signed in as: each in the order the rotation tries them, with a bar for each window it was told and `Sign in again` (b2756).
mod accounts_page;
// The parts of the card of one agent, in the order of what a person asks about an agent, and where the two pages that held some of them (Accounts, Usage and limits) take a person now.
mod agent_card;
// The page `Set up this PC`: the four steps that let a Mac open tabs and agents on a Windows PC, each checked while the page is open, with the commands to copy where one is not right (b2449).
mod pc_setup_page;
// The setup of the capture of the window in front, under the four rows of that page: the switch, the leave to record the screen and the key (b2604).
mod permissions_capture;
// The icon of Cursio that a person drags into the list of System Settings, where Screen Recording and Accessibility do not have Cursio yet (b5210).
mod permissions_drag;
// What stands behind a no of macOS to Screen Recording, as a new program of the same code is told it: a screen that is on and waits for Cursio to be opened again is no refusal. The page of the
// permissions and the row under `Also the screen` of the Tools page both say it, in the words that the list of the screen button of a Thread says it in.
mod screen_behind;
// What the scenes of a plugin add to the row `Empty Thread background`, a preview before each name, and the row of the steps under it (b2700).
mod scene_rows;
mod plugin_surfaces;
mod row_reset;
// A number that is pressed and pulled sideways: one step for each 6 points, Shift ten of them, Option a tenth of one (b4157).
mod number_drag;
// A link to one setting, and the offer of it in the menu of a found row (b3477).
mod row_link;
// The sample under the cursor rows of the Terminal page: a cursor on a few commands that plays the look chosen for its trail (`cursor_trail_style`, b3458).
mod terminal_sample;
#[cfg(test)]
mod pc_words_tests;
#[cfg(test)]
mod trial_home_tests;
#[cfg(all(test, feature = "offscreen"))]
mod window_tests;
#[cfg(all(test, feature = "offscreen"))]
#[path = "settings_ui/window_tests/perf.rs"]
mod perf_window_tests;
// What the Projects page tells of a folder that was said from nowhere, with the example of the system it is read on.
#[cfg(test)]
mod root_words_tests;
// A page, a group and a few lines of the Computers and Terminal pages in the words of the window, and the names that stay out of the language.
#[cfg(test)]
mod language_tests;
// The banner at the top of a page: a title, the words under it and the acts at its end (b3525).
mod banner;
// A path that a person types is asked of the disk on a thread of its own: a mount that does not answer holds no key.
mod typed_paths;
// The quiet strip of the Keyboard page about default keys that an update changed, with the same two answers as the line at the foot of the window (`keymap::shipped`).
mod shortcut_change;
// The kit of forms: the row that holds a line to type, the actions inside its field, the line that tells how a thing stands.
mod form;
// The wheel over a text area of a page, which goes on to the page where the text is at its end (`src/settings_ui/area_wheel.rs`).
mod area_wheel;
// Every field of the window in one list, and the one way a script types into the field that has the keyboard (`settingstyping`).
mod typing;

/// What the bar's popover of the automations asks `SettingsView::show_schedules` for when it wants the empty form and not the form of a
/// template (whose place in `schedule_form::TEMPLATES` is what it is asked for otherwise).
pub const NEW_FORM: usize = usize::MAX;

/// What the settings ask of the window.
pub enum SettingsEvent {
    /// A setting was changed: it is to be written, and put into effect.
    Pick(Pick),
    /// The file is to be opened in an editor.
    OpenFile,
    /// A shortcut is being recorded, or is not any more: the shortcuts that
    /// work from anywhere are to be let go of meanwhile, so that pressing one
    /// of them says which key it is rather than doing what it does.
    Recording(bool),
    /// The rail is to go back to the middle of its edge.
    RailMiddle,
    /// macOS is to be asked now for the microphone and speech recognition.
    AllowVoice,
    /// The computer of this name is to be opened in the first window, which comes forward; the settings window stays open.
    OpenMachine(String),
    /// The frame for pointing at the screen is to be drawn now, as the key would: the first window comes forward to be drawn on, and the settings window stays where it is.
    PointAtScreen,
    /// The settings are to be put away: the window's own button, Escape, the key that puts a window away or the key that opened it (the window), or the sheet of Customize's.
    Close,
    /// The computer of this name, which is open, is let go of and taken up again, to use the Cursio that was just put on it.
    ReconnectMachine(String),
    /// A tab is to be opened that runs this line (the chat with an agent, or its sign-in), in the first window, which comes forward; the settings window stays open.
    StartChat(String),
    /// A tab is to be opened with this line typed into its shell and not run (how to install an agent, or the ssh login of a Computer that only a person can make), in the first window,
    /// which comes forward; the settings window stays open.
    TypeInNewTab(String),
    /// The dialog that brings another terminal's settings along is asked for, over the first window, which comes forward.
    Import,
    /// Something is to be done to a plugin, or a plugin asked for: the window does it (the chat of New plugin... is in the first window, which comes forward).
    Plugin(plugins_page::PluginDo),
    /// A setting was changed for ONE project (`This project` of a page): it is written in that project's table, `folder` as the file names
    /// it, and is in effect where that folder is. `pick` is a setting that a project may say (`config::project::ALLOWED`).
    PickForProject { folder: String, pick: Pick },
    /// A project's own setting is to go back to the general one (`Reset to general`): the key is taken out of the project's table.
    ResetForProject { folder: String, key: config::project::Key },
    /// The list of the buttons of the top bar, or of a pane's head, is asked for in the first window, which comes forward; the settings window stays open
    /// (the row `Buttons` of Appearance, `build127_calm_chrome_rex_model`).
    CustomizeButtons(crate::chrome_buttons::Place),
    /// The About page's `Check now` was pressed: the window looks for a newer Cursio at once and answers in ONE sentence
    /// (`SettingsView::update_checked`; `build135_updates_download`, t1).
    CheckForUpdates,
    /// `Update` on the row of an agent of the Agents page was pressed: the window does what the notice's `Update` does for the agent whose card has
    /// this key (it types the card's update line into a new tab and follows the tab, `workspace/agent_update.rs`); the settings window stays open and the first window, where the tab
    /// is, comes to the front (`build139_agent_update_follows`).
    UpdateAgent(&'static str),
    /// A folder or a file that a row of Customize points at is to be shown in this Mac's window, which comes to the front (`Open file`, `Open folder`;
    /// `build172_customize_one_place`); the settings window stays open.
    OpenPath(std::path::PathBuf),
    /// A door of the sheet of Customize that leads to a page of the settings (`Place`): the sheet is put away and the settings window is opened, or brought forward, on that page.
    Show(Place),
    /// The settings' own door to Customize was pressed (the button at the head of the Agents page): the sheet opens over the first window, and the settings window stays where it is.
    OpenCustomize,
    /// The sheet that edits a colour scheme is asked for (`Edit...` is `new: false`; `new: true` starts a copy of the look in use, which no row asks for since his A1163d took the
    /// second button out: a new scheme starts with `NewLook`): it opens over the first window, which is the preview
    /// (`build185_rex_theme_editor`), and the settings window stays open beside it.
    EditLook { new: bool },
    /// A kind of link that opens another program was taken off the list of the trusted ones (`Trusted links` of the Terminal page, `links::apps`): the
    /// window writes its layout file with the list as it is now (build186, l1).
    TrustedLinksChanged,
    /// The switch of the days of the Used block of the Subscriptions page was pressed: the window keeps the choice with its layout (`true` is the last 30 days).
    UsageMonth(bool),
    /// The sheet `Leave` asked its own question and was told yes: the window does what `Quit and End All Panes` does (`Shell::quit_and_end`), and asks nothing more, because the yes was the answer.
    /// The window ends the panes a moment later, so that what the page says is drawn first.
    QuitAndEnd,
    /// The pointer or the keys are on a look in the rows of the theme (`Some`), or have left them all (`None`): the window wears the look while they are there and
    /// is put back when they leave, as the picker of looks does. Nothing is written; a press on the look is a `Pick`.
    TryLook(Option<ThemeChoice>),
    /// The page of an agent asks for that agent's own settings sheet (`Open omp's settings`): the sheet opens over the Thread of it that is in front, and where none is the Thread
    /// starts with this line, whose `/settings` is the same sheet. The settings window stays open and the first window comes to the front.
    OpenAgentSheet(crate::vendors::VendorId, String),
    /// A line of what an agent has was pressed on its page: Customize opens over the first window on that kind, narrowed to that agent (`Shell::open_customize`
    /// with both named), so that the rows it shows are the ones that the line counted; the settings window stays.
    OpenCustomizeFor(crate::vendors::customize::Kind, crate::vendors::VendorId),
    /// `Send a test` of the Notifications page was pressed: the window tells one notification of its own now, with the tone, as the volume and the switches say it
    /// (`Shell::test_notification`). Nothing is written.
    TestNotification,
    /// The Play button beside the sound of a state on the Notifications page was pressed (b3507): the window plays that sound once, at the volume it has, whatever the switches of
    /// the grid say. Nothing is written; a word taken from the list of the row is a `Pick`.
    PlayTone(crate::config::SoundTone),
    /// The `+ New` at the head of a mode's strip of looks was pressed: the sheet that edits a colour scheme is asked for, starting a copy of Cursio's own look of that mode (not of the
    /// look in use, which may be of the other mode); it opens over the first window, which is the preview, and the settings window stays open beside it.
    NewLook(crate::theme::Appearance),
    /// `Choose...` of the row `Thread background`, or of the row `Scene` of a plugin that gives scenes, was pressed: the card that chooses what stands behind the Threads is asked for: it is
    /// over the first window, and the settings window stays open and has the keyboard back when the card is put away (`Shell::open_scene_card_from_settings`; A1145).
    ChooseScene,
    /// `Forget` on a line of `Allowed` on the page of an agent was pressed: the Thread in front is asked about that kind of call again (the key is the one that `Always allow` kept it by);
    /// nothing is sent to the agent, whose own rules are its own.
    ForgetAllowed(String),
    /// `Update all` of the Updates page: the agents that have an `Update` go one after the other, as the same button of the window's list sends them. Cursio's own row is not part of it.
    UpdateAll,
    /// `Open Thread` under an automation whose last run failed: the window shows that run's panes as a tab, as the history of the bar does (`Shell::open_run`); the first window
    /// comes forward and the settings window stays open.
    OpenRun(u64),
    /// A button of the row of Cursio on the Updates page asked for what a button of the window's own card does (`Restart`, `Later`, and `Retry` after a stop): the window does it as the card's button does it
    /// (`Workspace::update_from_settings`). Where `Restart` meets a build that speaks another language the first window comes forward, for the card that asks is there.
    UpdateFromWindow(crate::workspace::update_told::Act),
    /// `Reset window sizes` on the Diagnostics page was pressed twice: the windows and the panels go back to the sizes they begin with (`Shell::reset_window_sizes`).
    ResetWindowSizes,
    /// `Forget saved answers` was pressed twice: the yes that was kept for a kind of link and for a key that runs a program is taken back (`Workspace::forget_saved_answers`).
    ForgetSavedAnswers,
    /// The page of the updates was opened with no answer on it (`Offline`, or `Last checked: Not yet`): the window looks again by itself, and says nothing of it but to this page
    /// (`SettingsView::look_again_on_open`).
    LookAgain,
    /// `Set up in a Terminal tab` on the strip of the Computer called `name`: the ssh `line` is typed and not run into a new tab of the first window, which comes forward, as
    /// `TypeInNewTab` does, and the tab is followed: when the command that is run there ends, the window tells the page (`SettingsView::computer_set_up_ended`) and the Computer is asked again.
    SetUpComputer { name: String, line: String },
    /// The page of the updates was opened (or the window with it came to the front): the window reads again the versions of the agents whose program is another file than the one that their kept
    /// version was read from, whatever the page says of the last look at the feed (`SettingsView::look_again_on_open`, `Workspace::read_versions_again`).
    ReadVersionsAgain,
    /// The row `Session server` of the page `Updates` asked its own question and was told yes: the same end as `QuitAndEnd`, and where the window can open Cursio again it does, once the panes ended
    /// (`Shell::reopen`; the question and the button say whether it can, `SettingsView::set_opens_again`).
    EndAndOpenAgain,
    /// An Undo of a change that this visit made (`changed.rs`): the changes that put the setting back. The window writes them by the save that every change goes through, and tells the settings
    /// window of them as of any other (`Shell::write_changes`).
    Restore(Vec<crate::config_edit::Change>),
    /// The first steps are to be opened again over the first window, which comes forward (`General`, `Add another agent`): the same three steps as the first run, with every pane and
    /// everything that was set up before left as it is until the review is confirmed. The settings window stays open.
    OpenSetup,
    /// A theme file of VS Code was chosen on `Import theme`: its colours are made into a look and put in the sheet that edits a colour scheme, over the first window, with what the file said that
    /// a look has no place for. The window wears the colours while the sheet is open; nothing is written until the person saves it (`Shell::open_theme_review`).
    ReviewLook(Box<crate::import::vscode::Reading>),
    /// `Set up in a Terminal tab` on the row of ONE forward of the Computer called `name` that was refused a login (the one that listens on `local` here and goes to `remote` there): the same tab as
    /// `SetUpComputer` types, with the same line, and the end of its command asks that forward to try now and nothing else (`forward::retry_after_sign_in`): the Computer is not asked again
    /// and nothing of its other forwards, its files or its Thread is told.
    SetUpForward { name: String, line: String, local: u16, remote: u16 },
}

/// Where a door of the sheet of Customize leads in the settings themselves (`SettingsEvent::Show`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    /// The Tools page, where Cursio's own tools are given to the agents.
    Tools,
    /// The Agents page, where the agents are set up and taught about Cursio.
    Teach,
    /// The page of Cursio's own plugins.
    Plugins,
}

impl EventEmitter<SettingsEvent> for SettingsView {}

/// The sizes the text can be, and the steps between.
pub const TEXT_SIZES: (f32, f32) = (9.0, 32.0);
/// The seconds an answer can wait to be taken back.
pub const UNDO_SECONDS: (f32, f32) = (0.0, 5.0);
const UNDO_STEP: f32 = 0.5;
/// The seconds a command runs, or an agent is quiet, before it is told, and
/// the steps between.
const QUIET_SECONDS: (u64, u64) = (0, 300);
const QUIET_STEP: u64 = 5;
/// The languages that dictation is offered in; any other is in the file. A language is named in its own letters in every language of the window (English, Russian),
/// and their codes are the system's: `Auto` and `System` are words of the window's, asked for where the choices are made (`tr!(*label)`). `Auto` is `auto`, which goes by the
/// keyboard in use (`voice::language_for`); it stands first, and `System`, the language the Mac itself speaks, is the next, before the languages that are named.
const LANGUAGES: [(&str, &str); 4] =
    [(tr_const!("Auto"), crate::voice::AUTO), (tr_const!("System"), ""), ("English", "en-US"), ("\u{420}\u{443}\u{441}\u{441}\u{43a}\u{438}\u{439}", "ru-RU")];

/// The languages that dictation is offered in, as words and what is written for each, with the one that the file names where it is none of them: the row of the Dictation page and the gear of a
/// call choose from this one list (`voice_options` is the voices').
pub(crate) fn language_options(current: &str) -> Vec<(SharedString, String)> {
    let mut options: Vec<(SharedString, String)> = LANGUAGES.iter().map(|(label, code)| (SharedString::from(tr!(*label)), code.to_string())).collect();
    // A language that was written in the file is shown as it is.
    if !options.iter().any(|(_, code)| code == current) {
        options.push((SharedString::from(current.to_string()), current.to_string()));
    }
    options
}

pub(crate) use speech_rows::options_of as voice_options;

/// What the row `Language` of Dictation says under its title, and the words that find it (a person looks for `keyboard` and `detect` as for `auto`).
const LANGUAGE_DETAIL: &str = tr_const!("Auto goes by the keyboard; another language is set in config.toml");
const LANGUAGE_WORDS: &str = "speech english russian auto automatic detect keyboard layout system language";
/// The row `Microphone`: the Mac chooses the microphone in its Sound settings, and the row is the way to that pane.
const INPUT_DETAIL: &str = tr_const!("Dictation uses the input chosen in Sound settings");
const INPUT_WORDS: &str = "microphone input device sound audio headset speak order choose";

/// How many lines a pane may keep to scroll back through: the steps of the
/// setting (the file may say any number up to the most).
const SCROLLBACK_STEPS: [usize; 7] = [1_000, 2_000, 5_000, 10_000, 20_000, 50_000, 100_000];

/// A number of lines, as the setting shows it: `10k`.
fn lines_shown(lines: usize) -> String {
    if lines >= 1000 && lines.is_multiple_of(1000) { format!("{}k", lines / 1000) } else { crate::diff::thousands(lines) }
}

/// The card of the list of pages in the settings window: 216, inside the 200 to 240 that Rex Beta holds the divider of its settings window between (`settings_keys/001.c:243152`), so
/// that the page keeps the 480 that Rex gives its detail at the narrowest layout beside a list (`NARROW`, 760: 760 less this card and the three margins is 520).
const SIDEBAR: f32 = 216.0;
/// The room between the settings window's edge and the cards in it, and between the two cards: the gutter that the first window has between its own panels.
pub(crate) const MARGIN: f32 = 8.0;
/// The row at the head of the list's card in which the window's own three buttons stand (a Mac's; the card's search is under it).
pub(crate) const LIGHTS_ROW: f32 = 36.0;
/// How far from the window's left edge the first of the window's own buttons stands, in real points: the margin and the room of a capsule's end inside the card.
pub(crate) const LIGHTS_LEFT: f32 = MARGIN + 12.0;
/// How far down the middle of the window's own buttons is: the middle of the row that the list's card keeps for them.
pub(crate) const LIGHTS_MIDDLE: f32 = MARGIN + LIGHTS_ROW / 2.0;
/// The room that the window's own buttons take at the left of the strip of a narrow window, where the search shares their row: three buttons and the room round them.
const LIGHTS_RESERVE: f32 = 80.0;
/// The least that the settings window is made at: the smallest that the first window works at, because the layouts for a narrow window (`NARROW`) and a low one (`COMPACT`) are
/// rules of the window's widths and heights, and they are reached from here. Rex's own 200 and 480 are what the wide layout keeps (`SIDEBAR`, `NARROW`).
pub(crate) const MIN_WIDTH: f32 = 560.0;
pub(crate) const MIN_HEIGHT: f32 = 360.0;
/// How much of the width the card of the sheet of Customize takes of its window, and how much of the screen's width the settings window opens with (up to `OPEN_ACROSS`).
const SHARE_ACROSS: f32 = 0.94;
/// Down it takes 92 %: the list of pages and the file under it want 678 points, and the window that a person starts with (760 high) left the page 669.
const SHARE_DOWN: f32 = 0.92;
/// The most that the card of the sheet is wide. Beyond it the sheet stops growing: a row's words are a line of about a hundred letters there, and a wider sheet over a big window
/// would be a wall.
const MOST_ACROSS: f32 = 1040.0;
/// The most that the card of the sheet is high: the shape that Rex's window opens in, 740 across and 520 down, at the width of `MOST_ACROSS` (730.8, to a whole point).
const MOST_DOWN: f32 = 731.0;
/// The most that the settings window opens wide: 860, which leaves the page 620 beside the list (a row's words are a line of about eighty letters) and, on a screen of 1440, room at both
/// sides of it for the window it changes (Rex's own opens 740 wide, `0x100021714`; ours has nineteen pages where Rex has nine and a row of ours says more). A person drags the edge for more.
const OPEN_ACROSS: f32 = 860.0;
/// The most that it opens high: 756, the height at which the list of pages shows all nineteen of them, the last (`About`) whole, and the way to the file under them (at 731 the last page was
/// half under the fade at the foot of the list, and a script pressed it where the way to the file stood). A screen that is lower than 756 over 0.92 gives the window less, and the list scrolls.
const OPEN_DOWN: f32 = 756.0;

/// How big the settings window opens on a screen (its visible room) of this size: most of it, up to `OPEN_ACROSS` by `OPEN_DOWN`, in whole points, and never under the least that it works at.
pub(crate) fn opening_size(room_wide: f32, room_high: f32) -> (f32, f32) {
    ((room_wide * SHARE_ACROSS).min(OPEN_ACROSS).round().max(MIN_WIDTH), (room_high * SHARE_DOWN).min(OPEN_DOWN).round().max(MIN_HEIGHT))
}
/// The row under the field of the programs, where a refused name is told.
const NOTE_HEIGHT: f32 = 16.0;
/// The height of a row's title line, which its control is centred on.
const TITLE_LINE: f32 = 22.0;
/// The height of one line of the words under a row's title (`row_line`): a row's words that stand as tall as two of these are two lines.
const DETAIL_LINE: f32 = 17.0;
/// The least the words of a row are given in a narrow window: a control that would leave them less goes under them, on a line of its
/// own (`row_line`). Under it a title broke letter by letter down the page, and `Show Cursio` was `Show` and `Cursio` in 40 points.
const ROW_WORDS_LEAST: f32 = 120.0;
/// Under this width of the window the pages are a strip over the page, not a list beside it.
const NARROW: f32 = 760.0;
/// How wide the line of one row is in a settings window that is not narrow (the pages are a list beside the page): the window less the three margins, the list's card, the page's room at both
/// sides (`controls::XL`) and the row's own (`controls::MD`).
fn row_line_width(window_width: f32) -> f32 {
    window_width - SIDEBAR - 3.0 * MARGIN - 2.0 * controls::XL - 2.0 * controls::MD
}
/// How wide the room of a page's rows is in a window `across` points wide: the page (the window less the list of pages beside it, or less its margins where the pages are a strip over it)
/// with the room at both its sides taken off, and no wider than the column of a page (`calm::PAGE_MOST`). The chips of a flow wrap in it.
fn page_room(across: f32, narrow: bool) -> f32 {
    let page = if narrow { across - 2.0 * MARGIN } else { across - SIDEBAR - 3.0 * MARGIN };
    (page - 2.0 * controls::XL).min(calm::PAGE_MOST)
}
impl SettingsView {
    /// How wide the line of a row is in the window as the last frame drew it, in points: the room of the page (`page_room`) with the room of the row at both its sides taken off.
    fn row_room(&self) -> f32 {
        self.page_line.get() - 2.0 * controls::MD
    }
}
/// Under this width of a row's line a control that is wide goes under the words of its row, as it does in a narrow window, and does not stand beside them: in the window as it opens (860, a line of
/// 540) the three words of `Show app icon` left their own words 164 points and the five pictures of `App icon artwork` left them 14, and a title broke letter by letter down the page.
const ROWS_STACK_BELOW: f32 = 640.0;
/// Under this height of the window, a strip of pages is two lines and not three or four: the pages are one row that scrolls and
/// the way to the file is beside the search, so that the page keeps most of the height (the smallest window is 560 x 360).
const COMPACT: f32 = 500.0;
/// How high that strip is: the search row, the row of pages, and the room round and between them (the strip takes what its rows need; the test of the smallest window counts the page's room
/// from this).
#[cfg(test)]
const COMPACT_STRIP: f32 = 76.0;

/// How the card sits in a window of this size, in points.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Shape {
    /// The pages are a strip over the page, and not a list beside it.
    narrow: bool,
    /// The strip is of two lines, the room over the card is less and the head of the page is lower.
    compact: bool,
    /// How wide the card is: the window's share of it, up to `MOST_ACROSS`.
    across: f32,
    /// The height of the card, the room over it, and the height of the head of the page where it has no lead.
    card: f32,
    top: f32,
    head: f32,
    /// The head has room for the page's lead under its title: the window leaves the page its three rows with it (`rhythm::lead_fits`).
    lead: bool,
}

/// The words of the head of a page: its title, what is said beside the title (the count of a search), and the lead that stands under it where the window has room.
struct HeadWords<'a> {
    title: &'static str,
    about: &'a str,
    lead: Option<&'static str>,
}

/// The card of the sheet of Customize in a window of `width` x `height` points: most of the window up to `MOST_DOWN` high, and in a low and narrow one all of the window but a margin.
/// It stands in the middle of the window. (The settings window is not a card: `window_shape`.)
fn card_shape(width: f32, height: f32) -> Shape {
    let narrow = width < NARROW;
    let compact = narrow && height < COMPACT;
    // Whole points, and the room over the card too: a card that stands at half a point puts every row in it at half a point, and the boxes that a script or a test reads are rounded to a
    // whole point one by one, so two rows that touch are read a point apart (a head and the word under it, a row and the next).
    let across = (width * SHARE_ACROSS).min(MOST_ACROSS).round();
    let card = (if compact { height - 2.0 * 12.0 } else { height * SHARE_DOWN }).min(MOST_DOWN).round();
    let top = if compact { 12.0 } else { ((height - card) / 2.0).floor().max(24.0) };
    let head = if compact { 40.0 } else { 56.0 };
    Shape { narrow, compact, across, card, top, head, lead: !compact && rhythm::lead_fits(card, narrow, head) }
}

/// The settings window of `width` x `height` points: it is the window, so what the card was is the window less its margins. Under `NARROW` the pages are a strip over the page and under
/// `COMPACT` high the strip is two lines: the same rules of the window's widths as the card had. Where the strip stands over the page the margin between the two is no room of the
/// page's either, so the `card` that the lead is weighed against (`rhythm::lead_fits`) has it taken off.
fn window_shape(width: f32, height: f32) -> Shape {
    let narrow = width < NARROW;
    let compact = narrow && height < COMPACT;
    let head = if compact { 40.0 } else { 56.0 };
    let card = (height - 2.0 * MARGIN - if narrow { MARGIN } else { 0.0 }).round();
    Shape { narrow, compact, across: width, card, top: 0.0, head, lead: !compact && rhythm::lead_fits(card, narrow, head) }
}
/// The step of the line height.
const LINE_STEP: f32 = 0.05;

/// The families the field of fallbacks starts with: what the config names, or what Cursio asks for when it names none.
fn fallback_names(font: &config::FontConfig) -> Vec<String> {
    font.fallback.clone().unwrap_or_else(|| crate::termfont::DEFAULT_FALLBACKS.iter().map(|name| name.to_string()).collect())
}

/// The family of the system's own Terminal, where the list has it, goes to the front: SF Mono on a Mac, Cascadia Mono on Windows (the first of this
/// machine's list in `os_fonts`). A list is only made of what the machine has, so this offers nothing that it lacks.
fn own_mono_first(names: &mut Vec<String>) {
    let Some(own) = crate::os_fonts::fonts().mono.first() else { return };
    if let Some(at) = names.iter().position(|name| name.eq_ignore_ascii_case(own)) {
        let own = names.remove(at);
        names.insert(0, own);
    }
}

/// The fonts that are offered for the panes: the ones of this list that are
/// installed (a few that programmers use), at most four, and the one that is
/// set whatever it is, so that what is in use can be seen and kept.
fn fonts_to_choose(set: &str, installed: &[String]) -> Vec<(SharedString, String)> {
    // The families of this machine's own list are first (SF Mono and Menlo on a Mac, Cascadia Mono and Consolas on Windows): the first of them is the family
    // of the system's own Terminal. Then the ones that programmers use. As every one of these, each is only offered where the machine has it.
    const REST: [&str; 8] = ["Monaco", "JetBrains Mono", "Fira Code", "Hack", "Source Code Pro", "IBM Plex Mono", "Geist Mono", "Courier New"];
    let known: Vec<&str> = crate::os_fonts::fonts().mono.iter().copied().chain(REST).collect();
    let has = |name: &str| installed.iter().any(|font| font.eq_ignore_ascii_case(name));
    let mut chosen: Vec<String> = Vec::new();
    if !set.trim().is_empty() {
        chosen.push(set.trim().to_string());
    }
    for &name in &known {
        if chosen.len() >= 4 {
            break;
        }
        if has(name) && !chosen.iter().any(|one| one.eq_ignore_ascii_case(name)) {
            chosen.push(name.to_string());
        }
    }
    chosen.sort_by_key(|name| known.iter().position(|one| one.eq_ignore_ascii_case(name)).unwrap_or(usize::MAX));
    chosen.into_iter().map(|name| (SharedString::from(name.clone()), name)).collect()
}

/// The pages of the settings, in the order they are listed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    /// What belongs to no one thing and is the first that a person looks for: what Cursio does when it starts and what a new tab is (`general_page.rs`).
    /// It is the first page of the list, and the settings open on it. (The place that a person kept, `last_page_idx`, is a value of the running program
    /// only, so a page put before the others loses nobody's place.)
    General,
    Appearance,
    Terminal,
    Projects,
    Shortcuts,
    Dictation,
    Notifications,
    Agents,
    Tools,
    Computers,
    /// What the agents on this Mac can use, in one place (`customize.rs`). It stands where the Library page stood, so that the pages after it did not
    /// move among themselves when it came; the library's own things are its rows and its doors.
    Customize,
    Schedules,
    Plugins,
    /// The rail that shows the agents at an edge of the window: it had a section of the Agents page, and has a page of its own.
    Rail,
    /// What each agent says of its plan, and what the agents used (`subscriptions_page.rs`): the card of the line under the field of a Thread, as a page. It stands after the
    /// Rail in the list; the pages after it moved one slot, and the place that a person kept (`last_page_idx`) is a value of the running program only.
    Subscriptions,
    /// Which version runs, whether a newer one is out, and the switch of the daily look for one (`about_page.rs`). It is the last page of the list, and a page that comes later is put
    /// before it (Diagnostics was: the slot of About moved by one, and a place that a person kept, `last_page_idx`, is a value of the running program only, so nobody's place was lost).
    About,
    /// What `cursio doctor` and `cursio plugin doctor` say, in the window (`diagnostics_page.rs`, b2609): how each agent stands, the session server, the logs and the plugins, and
    /// one button that copies it all for an issue. It was the last variant of the enum when it came, so that no page moved among the others (the page of macOS permissions came after it), and the list puts it just before About,
    /// which stays the last row of the list (`Page::ALL`).
    Diagnostics,
    /// What Cursio asks macOS for, whether it has it and what works because of it, with a button for each that opens the pane of System Settings (`permissions_page.rs`).
    /// It is a Mac's page: a Windows window does not list it (`listed`). It stands after Computers in the list, in the group of the integrations; it is the last of the
    /// enum, after Diagnostics, so that no page moved its place in it.
    Permissions,
    /// Every account of each agent that has one, in the order the rotation tries them, with a bar for each window it was told and a way to sign in to it again
    /// (`accounts_page.rs`, b2756). A look at what the Agents page and the engine already do: nothing is moved here. It is the last of the enum, after the page of the places, so that
    /// no page moved its place in it; the list has it right after the page of the plans, in the group of the agents.
    Accounts,
    /// What a Windows PC needs before a Mac can open tabs and agents on it as a Computer: four steps, each checked while the page is open, with the commands to copy where one is not right
    /// (`pc_setup_page.rs`, b2449). It is the last of the enum, after the page of the accounts, so that no page moved its place in it; the list has it right after the page of the Computers, and
    /// only on a Windows PC, which is the computer that it is about.
    PcSetup,
    /// Everything that can be brought up to date, in one shape: Cursio, each agent that was found, and the session server where it runs another build, each with the version that runs, one word
    /// for how it stands and the one button that goes with it (`updates_page.rs`). It is the last of the enum, after the page of the PC's setup, so that no page moved its place in it; the list has
    /// it right before About.
    Updates,
}

impl Page {
    /// All of them, in the order the list shows them: the pages of a group are side by side (see `group`).
    const ALL: [Page; 21] = [
        Page::General,
        Page::Appearance,
        Page::Notifications,
        Page::Shortcuts,
        Page::Dictation,
        Page::Projects,
        Page::Terminal,
        Page::Agents,
        Page::Rail,
        Page::Subscriptions,
        Page::Accounts,
        Page::Customize,
        Page::Tools,
        Page::Computers,
        Page::PcSetup,
        Page::Permissions,
        Page::Schedules,
        Page::Plugins,
        Page::Updates,
        Page::Diagnostics,
        Page::About,
    ];

    /// Whether the list of pages has a row for it. Customize has none: it is a sheet of its own (`Shell::open_customize`). The page stays in its
    /// slot of `ALL`, so that the slots of the other pages are not moved by it, and `page-library` is what an old script presses to get to it.
    fn listed(self) -> bool {
        match self {
            Page::Customize => false,
            // The plans are on the Accounts page, beside each agent's accounts; the page of them is no row of the list and no entry of the search.
            Page::Subscriptions => false,
            // The accounts are a part of the card of each agent now (`agent_card`): the page of them is no row of the list and no entry of the search, and a door that opened it opens the page of the agents.
            Page::Accounts => false,
            Page::PcSetup => mac_only::windows_here() || crate::pc_setup::stood_in(),
            _ => true,
        }
    }

    /// The pages that have a row in the list, in its order (`calm::LIST`): the nine entries, then the pages behind `Advanced`.
    fn listed_pages() -> Vec<Page> {
        calm::LIST.into_iter().filter(|page| page.listed()).collect()
    }

    /// The picture of the page in the list: one line icon of the set (`assets`), drawn at `controls::ICON` in the ink of its row's words, so
    /// that a page is found by its sign before its name is read. The bar's gear is the door into the settings, so the page of what belongs to
    /// no one thing takes the sliders and not the gear. Customize has no row (it is a sheet), so its picture is never drawn: it is the one that
    /// its Skills wear in the sheet.
    fn icon(self) -> &'static str {
        match self {
            Page::General => assets::SLIDERS_HORIZONTAL,
            Page::Appearance => assets::PALETTE,
            Page::Terminal => assets::TERMINAL,
            Page::Projects => assets::FOLDER,
            Page::Shortcuts => assets::KEYBOARD,
            Page::Dictation => assets::MIC,
            Page::Notifications => assets::BELL,
            Page::Agents => assets::BOT,
            Page::Tools => assets::WRENCH,
            Page::Computers => assets::LAPTOP,
            Page::Customize => assets::ZAP,
            Page::Schedules => assets::CALENDAR_CLOCK,
            Page::Plugins => assets::PLUG,
            Page::Rail => assets::PANEL_LEFT,
            // The sparkle of a plan's own features (the bolt is Customize's, which a test says no listed page wears): a picture that no other page and no line of the bar's menu has.
            Page::Subscriptions => assets::SPARKLES,
            Page::About => assets::INFORMATION_CIRCLE,
            // The eye: the page looks at this computer and tells what it sees (no other page wears it).
            Page::Diagnostics => assets::EYE,
            // The padlock: what macOS lets a program do is a leave that it gives (the glyph of a locked project is the same one, in another list).
            Page::Permissions => assets::LOCK,
            // The two arrows that change places: the account that is in use changes to the next one (the line `Move to` of a tab's menu wears the same, which is another list).
            Page::Accounts => assets::SWAP,
            // The numbered list: the page is four steps in a row (no other page wears it).
            Page::PcSetup => assets::LIST_ORDERED,
            // The arrow down that marks an update everywhere else (the chip of the window, the line of the bar's menu): no other page wears it.
            Page::Updates => assets::ARROW_DOWN,
        }
    }

    fn title(self) -> &'static str {
        match self {
            Page::General => tr!("General"),
            Page::Appearance => tr!("Appearance"),
            Page::Terminal => tr!("Terminal"),
            Page::Projects => tr!("Projects"),
            Page::Shortcuts => tr!("Keyboard"),
            Page::Dictation => tr!("Voice and dictation"),
            Page::Notifications => tr!("Notifications"),
            Page::Agents => tr!("Agents"),
            Page::Tools => tr!("Tools"),
            Page::Computers => tr!("Computers"),
            Page::Customize => tr!("Customize"),
            Page::Schedules => tr!("Automations"),
            // Cursio's own, as the lead of the page says: what each agent installs for itself is in Customize (`build172`, C7).
            Page::Plugins => tr!("Cursio plugins"),
            Page::Rail => tr!("Rail"),
            // What the page says, in the words of a person who has never met a plan's limit (fix417, his A852: he did not know what `Subscriptions` was for). Its name for scripts is still `subscriptions`.
            Page::Subscriptions => tr!("Usage and limits"),
            Page::About => tr!("About"),
            Page::Diagnostics => tr!("Diagnostics"),
            Page::Permissions => tr!("macOS permissions"),
            Page::Accounts => tr!("Accounts"),
            Page::PcSetup => tr!("Set up this PC"),
            Page::Updates => tr!("Updates"),
        }
    }

    /// The name that tests and scripts know it by: its title, except that the page of the automations keeps the name it had when it was
    /// called Schedules (the dump says `page: schedules` and the controls are `page-schedules`), and the Keyboard page the one it had as Shortcuts.
    fn name(self) -> String {
        match self {
            Page::Schedules => "schedules".to_string(),
            // The Keyboard page keeps the name it had as the Shortcuts page: the scripts click `page-shortcuts`.
            Page::Shortcuts => "shortcuts".to_string(),
            // The Plugins page keeps its name too, now that its title says whose plugins they are: `page-plugins`, `page: plugins`.
            Page::Plugins => "plugins".to_string(),
            // The Usage and limits page keeps the name it had as the Subscriptions page: `page-subscriptions`, `page: subscriptions`.
            Page::Subscriptions => "subscriptions".to_string(),
            // `page-permissions`, `page: permissions`: the name does not carry the `macOS` of the title, and does not change with the language.
            Page::Permissions => "permissions".to_string(),
            // The others are named as their English titles are, in lower case. Written out, because the title is asked for through the language layer: a name made of it
            // would be Russian in a Russian window, and `page-general` and `page: general` do not change with the language (`tests/pages.rs` holds each to its title).
            Page::General => "general".to_string(),
            Page::Appearance => "appearance".to_string(),
            Page::Terminal => "terminal".to_string(),
            Page::Projects => "projects".to_string(),
            Page::Dictation => "dictation".to_string(),
            Page::Notifications => "notifications".to_string(),
            Page::Agents => "agents".to_string(),
            Page::Tools => "tools".to_string(),
            Page::Computers => "computers".to_string(),
            Page::Customize => "customize".to_string(),
            Page::Rail => "rail".to_string(),
            Page::About => "about".to_string(),
            Page::Diagnostics => "diagnostics".to_string(),
            Page::Accounts => "accounts".to_string(),
            Page::PcSetup => "set-up-this-pc".to_string(),
            Page::Updates => "updates".to_string(),
        }
    }
}

/// One thing on a page, which a search looks through. What finds a block, a card or a row beyond its title (`words`, the detail of a `Within`, whether a row is listed) is read by the tests that
/// list a page (`searchable`) and by no shipped build, which searches the table of its page (`*_searchable`) that those tests hold to the page, so it is built for the tests alone.
enum Item {
    /// A word over what follows, inside a page.
    Heading(&'static str),
    /// A setting: what it is, what it does, and the control that changes it.
    Row(Row),
    /// Something that is more than a row: a list that grows, a form. `label` is what a search lists it as.
    Block { label: &'static str, #[cfg(test)] words: &'static str, body: AnyElement },
    /// A line about what is wrong.
    Trouble(SharedString),
    /// What the heading before it is about, in a quiet line under the heading. (Not looked through by a search.)
    About(&'static str),
    /// Settings that are seldom wanted, behind a line of their own that opens them.
    Advanced(Advanced),
    /// The rows after this are a card of their own, with no word over it: a thing that is on its own (an action, not a setting).
    Break,
    /// A row that points to a setting on another page, in the place the setting was (`SettingsView::pointer`). It is laid out as a row
    /// and not looked through by a search: the setting is found where it is.
    Pointer(Row),
    /// A block that is a card itself (the three of the Library): it stands as a group of rows does, 16 from the card over it, and
    /// is not wrapped in a second box. `label` is what a search lists it as.
    Card { label: &'static str, #[cfg(test)] words: &'static str, body: AnyElement },
    /// The banner at the top of a page (`banner.rs`, b3525): a title, the words under it and what mends it at its end, 8 under what is over it. It is a thing of the page as a whole and
    /// is not looked through by a search.
    Banner(banner::Banner),
    /// A setting that a block of the same page draws inside itself (b5001: the switch of the extended palette for each mode, in the card of that mode's strip, under the looks): the page lays out
    /// nothing for it, and a search and the doors of the palette list it by its title as they list a row. A search that goes to it takes the page to that block, which lights the row where it draws it.
    Within { title: &'static str, #[cfg(test)] detail: String, #[cfg(test)] words: &'static str },
}

/// What a press does that is not the press on a control itself: the row of a switch hears the press on its words as a press on the switch.
type Flip = Rc<dyn Fn(&ClickEvent, &mut Window, &mut gpui_kit::App)>;

/// What a row tells the page when the pointer comes onto it (`true`) and when it leaves it (`false`): the keys page draws the `+` of a command
/// only for the row that is pointed at (`keyboard_page.rs`).
type Pointed = Rc<dyn Fn(bool, &mut Window, &mut gpui_kit::App)>;

struct Row {
    title: &'static str,
    detail: Option<(SharedString, Hsla)>,
    /// More words that find it, which it does not say (a row that declares none is found by its label and what it says). Read by the tests that list a page alone (`searchable`).
    #[cfg(test)]
    words: &'static str,
    control: AnyElement,
    /// How the control stands against the words, and so how tall the row is.
    fit: RowFit,
    /// What a press on the row's words does when its control is a switch: it puts the switch at its other end (`Switched`).
    flip: Option<Flip>,
    /// Whether a project may say this setting for itself, and the mark beside the title where it does (`project_scope`).
    differs: project_scope::Differs,
    /// What the row does when the pointer comes onto it and leaves it, for a row that draws a control only for the pointed row (`Pointed`).
    pointed: Option<Pointed>,
    /// The name of the box of the words under the title (`probe::named`), for the test or script that looks for that one line: only the row that asks
    /// has one (the About page's `Version` row, `about-update-by-hand`).
    detail_name: Option<&'static str>,
    /// The room the words under the title need before the control may stand beside them, where that is more than `ROW_WORDS_LEAST`: in a narrow window the control goes under the words when it
    /// would leave them less (`row_line`). A row whose words were cut for a column of their own says it (`words_room`).
    words_least: Option<f32>,
    /// Whether a search lists the row. A row says no where a page has so many rows that a search which listed them all would bury what every word finds now: the commands of the Keyboard page
    /// that the table writes no row for (`keymap/commands.rs`) are on the page for a person who goes to one, and the palette's `Change keybinding...` takes them to it.
    #[cfg(test)]
    searched: bool,
    /// Whether the words of the row are said when its title is rested on and not drawn under it: what a setting does is read once, and a page that says it under every title is a wall of
    /// text. The words are still what a search lists the row by. A row whose words are a state (`Update downloaded`, a warning in a warm ink) is not one of these.
    tipped: bool,
    /// Whether the row is drawn in the calm shape (`calm.rs`): 36 high, 44 with a hint, the hint on one line and cut where it is long.
    calm: bool,
    /// The room that a line which is lit as a whole leaves round its fill (`design::Lit::room`): the row's own side padding is that much less, so that its words stay where the card's padding
    /// puts them. 0 for a row that is not lit as a whole.
    room: f32,
}

/// The row, with the box of the words under its title named `name` (`Row::detail_name`): for the test that says how many lines those words are (his A1013d: a row is not a wall of text).
/// Any other item is as it was.
fn words_named(item: Item, name: &'static str) -> Item {
    match item {
        Item::Row(row) => Item::Row(Row { detail_name: Some(name), ..row }),
        other => other,
    }
}

/// The row, with the room its words need before its control may stand beside them (`Row::words_least`): the words under a title are two lines at most (his A1013d), and a control that is wider than the
/// column it leaves them makes them more. Any other item is as it was.
fn words_room(item: Item, least: f32) -> Item {
    match item {
        Item::Row(row) => Item::Row(Row { words_least: Some(least), ..row }),
        other => other,
    }
}

/// The row, with its words drawn under its title though they are in the quiet ink (`Row::tipped`): where they are the only place that tells a value or a state. Any other item is as it was.
fn drawn(item: Item) -> Item {
    match item {
        Item::Row(row) => Item::Row(Row { tipped: false, ..row }),
        other => other,
    }
}

/// How the control of a row stands against its words.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RowFit {
    /// On the title's line, whatever the words under it come to; with no words, the middle of the row.
    Line,
    /// Taller than a line (a picture to choose by): the row is as tall as it and the words are centred on it.
    Tall,
    /// A line to type: the control is the width of the row and stands under the words, at every width of the window (`form::field_row`).
    Field,
}

/// How big the library's switch is drawn, in points.
const SWITCH: (f32, f32) = (36.0, 20.0);

/// A switch of the settings: drawn `SWITCH` and found in a box of `HIT` points high (`controls::hit_box`), whose press is the switch's own,
/// and with what puts it at its other end, which the row it is the control of makes the press on its words (`SettingsView::row_told`).
/// It is the element of the switch to whatever takes it as one.
struct Switched {
    el: Stateful<Div>,
    flip: Flip,
}

impl IntoElement for Switched {
    type Element = Stateful<Div>;

    fn into_element(self) -> Self::Element {
        self.el
    }
}

/// Settings that are seldom wanted: they sit behind one line of their own so that the page stays short, and the line opens
/// them. A search looks through them as if nothing were hidden, and going to one of what it found opens the group it is in.
struct Advanced {
    /// What the group is known by to the scripts (`settings-advanced-{id}`) and in `SettingsView::expanded_advanced`.
    id: &'static str,
    /// Whether the group is open now, which the line says with its chevron.
    open: bool,
    /// The line that opens and closes it.
    header: AnyElement,
    /// What is in it: rows and blocks.
    items: Vec<Item>,
}

/// What the search is given of a page: the title, what it says, the words that find it, and the group of advanced settings it
/// is hidden in (none for what is on the page itself). A group is looked into, so that nothing in it is missed.
#[cfg(test)]
fn searchable(items: &[Item], group: Option<&'static str>, into: &mut Vec<(&'static str, String, &'static str, Option<&'static str>)>) {
    for item in items {
        match item {
            Item::Row(row) if !row.searched => {}
            Item::Row(row) => {
                into.push((row.title, row.detail.as_ref().map(|(detail, _)| detail.to_string()).unwrap_or_default(), row.words, group))
            }
            // A block with no label is a part of a page that a search does not list (the strip of the agents' marks, where the window is narrow).
            Item::Block { label, words, .. } | Item::Card { label, words, .. } if !label.is_empty() => into.push((*label, String::new(), *words, group)),
            Item::Block { .. } | Item::Card { .. } => {}
            Item::Within { title, detail, words } => into.push((*title, detail.clone(), *words, group)),
            Item::Advanced(inner) => searchable(&inner.items, Some(inner.id), into),
            Item::Heading(_) | Item::Trouble(_) | Item::About(_) | Item::Break | Item::Pointer(_) | Item::Banner(_) => {}
        }
    }
}

/// The fold of the Agents page, called More (what agents are told and may do, Undo, what a Thread shows, the programs that are followed, and the ones the palette starts). The folds of the Terminal
/// page are `terminal_folds`.
const ADVANCED_AGENTS: &str = "agents";
/// The fold of the page of ONE agent, also called More (what that agent has, may do and is given, its file and models, its program): closed whenever another agent is picked, and open on a
/// search hit that is behind it (`agent_page_for_row`).
const ADVANCED_AGENT: &str = "agent";
/// The fold inside it that holds the typed model id and the models that the lists leave out (`agent_page::more`): its name to the scripts is `settings-advanced-agent-models`, and the page of an
/// agent opens it where a model is left out (a model id that is saved is said by the row `Model` above it).
const ADVANCED_AGENT_MODELS: &str = "agent-models";
/// The fold inside it that holds the field of the program line of an agent that is here: `settings-advanced-agent-program`, open where a line is saved. The page of an agent that is not here has
/// the field in sight, for it is how a program that is off the `PATH` is told.
const ADVANCED_AGENT_PROGRAM: &str = "agent-program";
/// The fold inside it that lists the rules of the agent's own settings file one by one (`agent_page::allowed`): `settings-advanced-agent-rules`, shut whenever another agent's page is begun, for it is
/// a list that a person looks into and not a setting that was made.
const ADVANCED_AGENT_RULES: &str = "agent-rules";

/// The groups of a page that hold something that was set, as the config says it: they are open whenever the page is opened, so
/// that what a person chose is never behind a line they have to find. This is the one rule of every fold of the pages (`Advanced` and
/// `More` alike): a page names its fold here, and says in a function beside its rows whether any row in it is not as it starts. The person's
/// own press wins after that (`toggle_advanced`): what they shut stays shut until the page is opened again. `limits_on` is what the page
/// read of Claude Code's limits, which are not in the config (`Tools`).
fn advanced_set(page: Page, config: &Config, limits_on: bool) -> Vec<&'static str> {
    match page {
        Page::Terminal => terminal_folds::folds_set(config),
        Page::Appearance => appearance_folds::folds_set(config),
        Page::Shortcuts => keyboard_page::folds_set(config),
        Page::General => {
            let mut open = Vec::new();
            if long_pages::general_privacy_is_set(config) {
                open.push(general_page::PRIVACY_ID);
            }
            if long_pages::general_more_is_set(config) {
                open.push(general_page::MORE_ID);
            }
            open
        }
        Page::Dictation if long_pages::dictation_more_is_set(config) => vec![dictation_page::MORE_ID],
        Page::Rail if long_pages::rail_more_is_set(config) => vec![rail_page::MORE_ID],
        Page::Notifications => long_pages::notifications_folds_set(config),
        Page::Agents if catalogue_page::more::more_is_set(config) => vec![ADVANCED_AGENTS],
        Page::Tools if tools_page::more_is_set(limits_on) => vec![tools_page::ADVANCED_TOOLS],
        Page::Computers if SettingsView::computers_more_is_set(config) => vec![computers::MORE_ID],
        Page::Projects => {
            let mut open = Vec::new();
            if SettingsView::projects_more_is_set(config) {
                open.push(roots::MORE_ID);
            }
            if editor_kinds_row::kinds_are_set(config) {
                open.push(editor_kinds_row::ADVANCED_KINDS);
            }
            open
        }
        _ => Vec::new(),
    }
}

/// Opens a group of advanced settings that is shut, and shuts one that is open; whether it is open now.
fn flip_advanced(open: &mut HashSet<&'static str>, id: &'static str) -> bool {
    if open.remove(id) {
        false
    } else {
        open.insert(id);
        true
    }
}

/// What the last thing laid out on a page was, which says how much room the next one has over it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Laid {
    Nothing,
    /// A word over a group of rows: the rows are close under it.
    Heading,
    /// A group of rows, or a block that stands as one.
    Card,
}

/// The room over a thing on a page, from what is over it: none at the top, a step of the scale under a label (`rhythm::LABEL_TO_CARD`), and a
/// step of the scale between one card and the next (a wider one before a label, which starts another section: `rhythm::ROOM_OVER_LABEL`). The
/// cards have a line of their own (`controls::settings_card`), but it is room that tells a section from the one that follows.
fn room_over(before: Laid, next: Laid) -> f32 {
    match (before, next) {
        (Laid::Nothing, _) => 0.0,
        (Laid::Heading, _) => rhythm::LABEL_TO_CARD,
        (Laid::Card, Laid::Heading) => rhythm::ROOM_OVER_LABEL,
        (Laid::Card, _) => controls::LG,
    }
}

/// What one agent has of Cursio's tools: whether it is on this Mac, and what
/// its own list says (for an agent whose list Cursio does not change it says nothing: its row says why).
struct ToolEntry {
    agent: welcome::Agent,
    here: bool,
    standing: mcp_setup::Standing,
}

/// What every agent has of Cursio's tools, as it is now: a row for every card, the ones on this Mac first (`tools_page::rows_of`).
fn read_tools() -> Vec<ToolEntry> {
    let exe = std::env::current_exe().unwrap_or_default();
    // Read on the thread that draws the page: a folder of the PATH that does not answer within a moment is left out of this look (`agents::search_dirs_within`).
    let dirs = crate::agents::search_dirs_within();
    tools_page::rows_of(
        mcp_setup::every_card(),
        |vendor| crate::agents::find(vendor.spec().tui_binary, &dirs).is_some(),
        |agent| mcp_setup::standing(mcp_setup::listed(agent), &exe),
    )
}

/// What the Tools page says when the system cannot tell where Cursio's own program is, and so no agent can be given the program that serves
/// its tools: the cause in plain words, and the one thing a person can do (no setting names the path: the program is what the system started).
pub(crate) fn lost_program_words(error: &std::io::Error) -> String {
    tr_f!("Cursio cannot tell where its own program is: {}. Open Cursio again from its app and try again", crate::io_words::why(error))
}

/// How far the steps of reaching a computer have come: a mark and a few words
/// for each. What went wrong is not said here but in the strip under the computer's line.
struct Steps {
    marks: [Mark; 3],
    words: [&'static str; 3],
}

/// How far one of the steps of connecting to a computer has come.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mark {
    Todo,
    Now,
    Done,
    /// It is not so, and it can be made so with a click.
    Missing,
    Failed,
}

/// What is known of a computer of the list. Nothing is, until it is asked:
/// adding one, or pressing Try.
#[derive(Clone, Debug, PartialEq)]
enum Standing {
    Trying,
    Installing,
    /// It answers; and where Cursio was just put on it, if that was done.
    Reached(Option<String>),
    /// It does not, and why, as `remote::reach` says it.
    Failed(String),
}

/// What is known of the agents on a computer: how each stands with Cursio
/// there. Nothing is, until the list is opened.
#[derive(Clone, Debug, PartialEq)]
enum There {
    Looking,
    Seen(Vec<welcome::Entry>),
    /// It could not say, and why.
    Unsaid(String),
    /// It answered, and the answer has nothing of the agents in it: Cursio there is older and does not know the question (`older`), or it knew it and said nothing.
    Mute { older: bool },
}

/// What a computer's answer to `cursio hooks look` says of its agents, as the window keeps it.
fn there_after(told: std::io::Result<remote::Executed>) -> There {
    match told {
        Ok(done) if done.code == 0 => {
            let entries = welcome::parse_lines(&done.stdout);
            if entries.is_empty() {
                There::Mute { older: false }
            } else {
                There::Seen(entries)
            }
        }
        Ok(_) => There::Mute { older: true },
        Err(error) => There::Unsaid(crate::io_words::why(&error)),
    }
}

/// What `cursio hooks install|uninstall AGENT` said on a computer, as lines, and whether it went wrong: its own lines, and when it did not end well what it said besides on its error output.
fn said_of_change(told: std::io::Result<remote::Executed>) -> (Vec<String>, bool) {
    match told {
        Ok(done) => {
            let mut lines: Vec<String> = done.stdout.lines().map(str::trim).filter(|line| !line.is_empty()).map(str::to_string).collect();
            if done.code != 0 {
                lines.extend(done.stderr.lines().map(str::trim).filter(|line| !line.is_empty()).map(str::to_string));
            }
            (lines, done.code != 0)
        }
        Err(error) => (vec![crate::io_words::why(&error)], true),
    }
}

/// A row that goes with what is searched for: where it is, what it says, and the letters of its name that were looked for.
struct Found {
    page: Page,
    title: &'static str,
    detail: SharedString,
    marks: Vec<std::ops::Range<usize>>,
    /// The group of advanced settings it is in, which is opened when it is gone to.
    group: Option<&'static str>,
    /// The card it stands in, when it was found by something else than its title and the title is a bare word (`result_cards`).
    card: Option<&'static str>,
    /// What a line of a filter of the search does besides going to its row (`search_filters.rs`): none for a row that a search found.
    aim: Option<search_filters::Aim>,
}

/// The row that a search took the person to, lit for a moment so that it is seen among the others.
struct Flash {
    page: Page,
    title: &'static str,
    epoch: usize,
    /// How many times the page was scrolled to it already: twice, and the person's own scrolling is let be after. A scroll goes by
    /// where the page stands in the window, which a page that is drawn for the first time does not know: the second is the right one.
    /// Where the rows over it change their height after that, the count starts again (`lit_row_moved`).
    scrolled: std::cell::Cell<u8>,
    /// Where the row that is lit stood in the frame before (`lit_row`): the mark inside its light writes it as the frame is laid out, the
    /// next render takes it, and the page is taken to the row itself where the head of its group does not show it.
    stand: Rc<std::cell::Cell<Option<lit_row::Stand>>>,
}

impl Flash {
    /// A search that went to the row `title` of `page`: the light's `epoch` is how the light tells this time from the one before.
    fn new(page: Page, title: &'static str, epoch: usize) -> Flash {
        Flash { page, title, epoch, scrolled: std::cell::Cell::new(0), stand: Rc::new(std::cell::Cell::new(None)) }
    }
}

/// How many frames in a row the page is scrolled to the row that a search went to.
const SCROLLS: u8 = 2;

/// How long the row that was gone to stays lit.
const FLASH: std::time::Duration = std::time::Duration::from_millis(1800);

/// The page that was open last, kept for the next time the settings are opened (and, in a file, the next time Cursio is).
#[cfg(not(test))]
static LAST_PAGE: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

#[cfg(test)]
std::thread_local! {
    static LAST_PAGE: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

fn last_page_idx() -> usize {
    #[cfg(not(test))]
    {
        LAST_PAGE.load(std::sync::atomic::Ordering::Relaxed)
    }
    #[cfg(test)]
    {
        LAST_PAGE.with(std::cell::Cell::get)
    }
}

pub(crate) fn set_last_page_idx(idx: usize) {
    #[cfg(not(test))]
    LAST_PAGE.store(idx, std::sync::atomic::Ordering::Relaxed);
    #[cfg(test)]
    LAST_PAGE.with(|slot| slot.set(idx));
}

/// The page that the settings open on: the one that was open last. A person who last had the Library open (the slot of Customize) is taken to the Agents page, which has the door to
/// Customize.
fn opening_page() -> Page {
    match Page::ALL[last_page_idx().min(Page::ALL.len() - 1)] {
        Page::Customize => Page::Agents,
        page => page,
    }
}

/// Settings open on About the next time they open: the palette's `About Cursio`, which stands in for the Mac's About panel in a window with no
/// menu bar (`build177`, t4). Settings that are open already stay on the page they are on.
pub(crate) fn open_on_about() {
    set_last_page_idx(Page::ALL.iter().position(|page| *page == Page::About).unwrap_or(0));
}

#[cfg(all(test, feature = "offscreen"))]
thread_local! {
    /// Whether a row says where its control stands (`settings-control-NAME`). Only the tests of the kit's row rule ask, and give it back when
    /// they end: the tests that read every named box of a page (a count, a hit's size) do not know these boxes and are not to be told them.
    static PROBE_CONTROLS: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Whether the rows are asked to say where their control stands (`PROBE_CONTROLS`): never outside a test.
fn probing_controls() -> bool {
    #[cfg(all(test, feature = "offscreen"))]
    {
        PROBE_CONTROLS.with(std::cell::Cell::get)
    }
    #[cfg(not(all(test, feature = "offscreen")))]
    {
        false
    }
}

#[cfg(all(test, feature = "offscreen"))]
thread_local! {
    /// What the controls built for a page would pick, as the window test of the rule "a setting has one control" reads them: a switch says
    /// what it picks on and off, a row of choices one pick for each, a stepper its two. (A key or a field of text is not here: those the
    /// test knows by their titles.)
    static BUILT: std::cell::RefCell<Vec<Pick>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// A control was built that picks this (`BUILT`).
#[cfg(all(test, feature = "offscreen"))]
fn built(pick: Pick) {
    BUILT.with(|built| built.borrow_mut().push(pick));
}

#[cfg(all(test, feature = "offscreen"))]
thread_local! {
    /// The on and off controls built for a page, as the window test of the palette's `set ` commands reads them (`switches`): the name that a
    /// script clicks, what each of its two states picks, and the state it was drawn in. A switch is one; so is a choice of On and Off that is
    /// drawn as words.
    static BUILT_SWITCHES: std::cell::RefCell<Vec<(String, Pick, Pick, bool)>> = const { std::cell::RefCell::new(Vec::new()) };
}

#[cfg(all(test, feature = "offscreen"))]
thread_local! {
    /// The choices that a page builds with `choices`, as the kit's rule of the kinds at rest reads them (`settings_kit_rules`): the name of
    /// the row, how many words it has, and whether it was made a select (`controls::choice_shape`) and not a track.
    static BUILT_CHOICES: std::cell::RefCell<Vec<(String, usize, bool)>> = const { std::cell::RefCell::new(Vec::new()) };
}

#[cfg(all(test, feature = "offscreen"))]
thread_local! {
    /// The words of each choice that a page builds with `choices`, as the window test of the labels in Russian reads them (`choice_labels_russian`): the name of the row and the label of each word, as the
    /// window would draw it.
    static BUILT_LABELS: std::cell::RefCell<Vec<(String, Vec<String>)>> = const { std::cell::RefCell::new(Vec::new()) };
}

#[cfg(all(test, feature = "offscreen"))]
thread_local! {
    /// The line that a word of a choice tells when it is rested on, as a page handed it to `choices_tipped`: the name of the row and the line, which the same window test holds up to the table.
    static BUILT_TIPS: std::cell::RefCell<Vec<(String, &'static str)>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// The choices of three words that fit a line (`controls::choice_shape`) and are a chip and a list all the same, as they were before the shape was decided from the words: the sentence under their title is
/// long, and a track of their words took its room. The one thing here that a page still names by hand; it goes when a census of the drawn rows has measured which threes are wide.
const LISTED_THREES: &[&str] = &["diff-colours", "update-automation", "voice-speech-voice"];

/// The choices that have no small Reset (b3476): a step of `update-automation` writes up to three keys, one of them a plain switch that is on until the file says otherwise (`install_updates`), and the
/// weighing of a pick (`row_reset::weigh`) calls such a row moved while it stands at its default. The list has its own default step, one press away.
const NO_RESET: &[&str] = &["update-automation"];

pub struct SettingsView {
    focus: FocusHandle,
    /// What the file says now: what the controls show.
    config: Config,
    /// The theme that is in use, which the keyboard may have chosen: it is
    /// what the controls show, rather than what the file says.
    chosen: ThemeChoice,
    theme: Theme,
    /// The look of the rows of the theme that the window wears only to show it, while the pointer or the keys are on it (`try_look`).
    tried_look: Option<ThemeChoice>,
    /// How many times the file panel of `Import theme` was asked for: an answer that comes for a press that is not the last one is not taken up (`choose_theme_file`).
    import_asked: u64,
    /// What went wrong with the last change, if something did.
    problem: Option<String>,
    program: Entity<Field>,
    /// A program that was typed is not a name that can be followed.
    bad_name: bool,
    /// The file the commands that were run are read from, as it is typed.
    history_file: Entity<Field>,
    /// The families that are typed for the font to draw what it lacks from.
    fallback: Entity<Field>,
    /// The installed families that are monospace, once they were measured (nothing while they are).
    mono: Option<Vec<String>>,
    mono_looking: Option<Task<()>>,
    /// The folder that is typed to look for projects in, and why it was not taken.
    root_field: Entity<Field>,
    root_note: Option<String>,
    /// The projects that are in the folders that the config names, once they
    /// were looked for (nothing while they are).
    roots_found: Option<Vec<std::path::PathBuf>>,
    roots_looking: Option<Task<()>>,
    /// Which of those folders were not folders when they were looked for. The disk is asked where the projects are looked for and
    /// never where the page is drawn: a folder on a volume that does not answer would hold the window at every frame.
    roots_missing: Vec<std::path::PathBuf>,
    /// Whether the Projects page shows the field of a typed path: it waits behind the quiet button `Type a path…` (`roots.rs`).
    roots_typing: bool,
    /// What a program of the palette is called, and what starts it.
    agent_name: Entity<Field>,
    agent_command: Entity<Field>,
    /// Why what was typed for the palette was not taken.
    agent_note: Option<String>,
    /// What another computer is called, and where ssh goes to reach it.
    machine_name: Entity<Field>,
    machine_host: Entity<Field>,
    /// What is done to the computers besides listing them: updating Cursio there, ports, files.
    computers: computers::Extras,
    /// What the schedules did, and what was done to them from the page.
    schedules: schedules::Extras,
    /// The Browser section of the Tools page.
    browser: browser_card::Extras,
    /// Why what was typed for a computer was not taken.
    machine_note: Option<String>,
    /// How the computers that were asked stand, by name.
    standing: HashMap<String, Standing>,
    /// Which build of Cursio is on each computer that answered, against this one.
    builds: HashMap<String, remote::Build>,
    /// The computer that was just added: the steps of reaching it are shown.
    connecting: Option<String>,
    /// The names that the user's ssh config gives to computers.
    ssh_hosts: Vec<crate::machines::SshHost>,
    /// The computer whose agents are listed under it, what is known of the
    /// agents of each computer that was asked, and what was said of a click
    /// that set one up there (which agent, the words, and whether it went wrong).
    agents_there: Option<String>,
    there: HashMap<String, There>,
    there_said: HashMap<String, (welcome::Agent, Vec<String>, bool)>,
    /// The agent that is being set up on a computer, or taken out.
    there_busy: Option<(String, welcome::Agent)>,
    /// The page that is open.
    page: Page,
    /// What is looked for in every page, and where it is typed.
    search: Entity<Field>,
    _search_changes: Subscription,
    /// What narrows the list `Your schemes` of the Appearance page (b3509), and the listening to it.
    own_filter: Entity<Field>,
    _own_filter_changes: Subscription,
    /// Where the body is scrolled to: what is asked of a computer is at its
    /// end, and is shown there.
    scroll: ScrollHandle,
    /// The strip of Light looks and the strip of Dark looks on the Appearance page: each has its scroll, its glide and the look it was last taken to (`theme_carousel.rs`).
    carousel_light: theme_carousel::Carousel,
    carousel_dark: theme_carousel::Carousel,
    /// What the list of pages (at the left, in a window that is wide enough for it) is scrolled by: it scrolls when the window is too
    /// low for all of it, and is taken to the page that is open (P3-17 of the third audit).
    pages_scroll: ScrollHandle,
    /// Whether the line `Advanced` of the list of pages is open: it shows the pages behind it. It opens with a page that is behind it (`go`) and while a search found something there.
    pages_advanced: bool,
    /// Set when the page that is open has changed (and when the window is new): the next frame brings it into view in the list.
    pages_follow: std::cell::Cell<bool>,
    /// The shortcut that is being recorded: the keys pressed next are it.
    recording: Option<Shortcut>,
    /// Why what was pressed is not a shortcut.
    refused: Option<String>,
    /// The Keyboard page's own state: the key of a command that is being recorded, the question of a conflict, the notes under rows.
    keys_page: keyboard_page::KeysPage,
    /// What the system said about the shortcuts that are set.
    trouble: Vec<String>,
    /// Whether macOS lets Cursio listen.
    access: Access,
    /// What macOS has let Cursio do of the screen (Screen Recording, Accessibility): read when the Tools page opens or its level changes
    /// and when the window comes back to the front, and told under the row `Also the screen` while something is missing.
    screen_access: crate::screen::Access,
    /// What stands behind a no of macOS to the screen, as far as a new program of the same code is told it (`screen_behind`): read with `screen_access`, and never taken for a yes.
    screen_behind: screen_behind::Behind,
    /// The look that tells it, as this window runs it: one at a time, and what a look that began before the window came back to the front finds is let go.
    screen_look: screen_behind::Asking,
    /// What macOS has let Cursio do of all four things that the page `macOS permissions` tells, as the page last read it: when it opened, when the window came back to
    /// the front, after a press of a button (`permissions_page.rs`).
    permissions: permissions_page::Standings,
    /// What that page asks the Mac and has done: the Mac itself, or a stand-in in a test.
    permissions_system: Box<dyn permissions_page::System>,
    /// What the events card of the Notifications page keeps while it is open: what the Mac said of a Focus, the hold of its Play buttons and the event whose Play was pressed while it was quiet.
    events: notify_events::Live,
    /// The test of Dictation that the page of Dictation holds while it is open: its own phase, words and levels, and the microphone that it opened (`dictation_test.rs`). It is told to nobody.
    voice_test: dictation_test::Live,
    /// The voice that reads a reply, as the page of Dictation holds it while it is open: the installed voices, the sample that is being said and what a `Try` could not do (`speech_rows.rs`).
    speech: speech_rows::Live,
    /// The recognizer on this computer and its model, as the page of Dictation holds them while it is open: what the disk and the computer said, the download that goes on and how the last one ended (`speech_local.rs`).
    local_speech: speech_local::State,
    /// What the page of the permissions asked macOS for while this window lives: each is asked once (macOS shows its question the first time), and a press after that only opens the pane.
    permissions_asked: Vec<permissions_page::Permission>,
    _screen_back: Subscription,
    /// What gives the keyboard back when the control that had it is taken out of the page (`SettingsView::keyboard_lost`).
    _keyboard_lost: Subscription,
    /// What each agent has of Cursio's tools.
    tools: Vec<ToolEntry>,
    /// The agent whose tools are being put on its list, or taken off it.
    tools_busy: Option<mcp_setup::Agent>,
    /// What was done for an agent, in a few words, and whether it went wrong:
    /// until the page is left.
    tools_said: Vec<(mcp_setup::Agent, String, bool)>,
    /// What the Tools page remembers: its tab, the agent chosen on the first tab, and what each agent's own permission rules came to (`tools_page::tabs`).
    tools_memory: tools_page::tabs::Memory,
    /// Whether the agents that are not installed are listed on the Tools page, or stand behind its one line `Not installed: N`: the Agents page's list is folded the same way.
    tools_missing_shown: bool,
    /// Whether Claude Code's status line is Cursio's, which is how Cursio is told its limits, and whether that is
    /// being changed; what went wrong when it was, until the page is left.
    claude_limits: bool,
    limits_busy: bool,
    limits_said: Option<String>,
    /// What macOS (`SMAppService.mainApp`, or the test seam) says about opening Cursio at login.
    login_item: login_item::LoginItemStatus,
    /// The change of the login item that the system has not answered yet, and why it refused the last one (`login_item::change`).
    login_item_change: login_item::Change,
    login_item_said: Option<String>,
    /// How long the system has been asked: a change that it is slow to answer says so under the title (`login_item_item`).
    login_item_slow: Option<crate::controls::SlowWatch>,
    /// How the `cursio` command stands on the person's PATH, for the "Command line" row of the Terminal page (`command_row`).
    command_line: command_row::CommandLine,
    /// The rows that the search showed in the last frame, in the order they were shown, and the one the keyboard is on.
    results_shown: Vec<(Page, &'static str, Option<&'static str>)>,
    /// What each of them does besides going to its row, in the same order (`search_filters.rs`).
    results_aim: Vec<Option<search_filters::Aim>>,
    /// The list that the filter typed in the search gives, made where an event comes in and never in a frame.
    filters: search_filters::Looked,
    /// The offer of the link of a found row (`row_link.rs`): which row, by its place in `results_shown`, and where the right button was pressed. One at most.
    result_menu: Option<(usize, gpui_kit::Point<gpui_kit::Pixels>)>,
    /// The number that is pulled sideways now, if one is (`number_drag.rs`).
    pulled: Option<number_drag::Pulled>,
    cursor: usize,
    /// How many rows each page has of what is searched for, as the list of pages tells it.
    counts: [usize; Page::ALL.len()],
    /// The Subscriptions page: the choices of its Used block, where it reads from and what it read (`subscriptions_page.rs`).
    subs: subscriptions_page::Subs,
    /// The Accounts page: what was read of the accounts, the read in flight and the timer that reads again while the page is open (`accounts_page.rs`).
    accounts_page: accounts_page::Seen,
    /// The page `Set up this PC`: what the last look at the PC found, the look that is out and the timer that looks again while the page is open (`pc_setup_page.rs`).
    pc_setup: pc_setup_page::PcSetup,
    /// The row that was gone to, while it is lit, and the place it was laid out at (to scroll to it once).
    flash: Option<Flash>,
    flash_epoch: usize,
    flash_at: std::cell::Cell<Option<usize>>,
    /// The control that a door put the keyboard in, until the page is taken to it (`lit_row::Bring`).
    bring: Option<bring::Bring>,
    /// Whether the window is narrow (the pages are a strip over the page): the rows of a page then put a control that has no room
    /// beside the title under it (`row_line`). Said by the frame before the rows are laid out.
    rows_wrap: std::cell::Cell<bool>,
    /// Whether the rows of the page stand in a column that is short for them: the page of a settings window that is not wide enough for a row's words and a wide control side by side
    /// (`ROWS_STACK_BELOW`). The window is not narrow and the body is a column all the same, so a row puts a control that has no room beside the title under it, as it does in a narrow window.
    /// Said by the frame before the rows are laid out, as `rows_wrap` is.
    rows_in_column: std::cell::Cell<bool>,
    /// How wide the room of a page's rows is in the window as the last frame drew it, in points (`page_room`): what the chips of a flow and the cards of a row of pictures wrap in, and
    /// are made to fill evenly (`controls::choice_shape::balanced_line`). Said by the frame before the rows are laid out, as `rows_wrap` is.
    page_line: std::cell::Cell<f32>,
    /// Whether the window is the compact card (narrow and low): its pages keep most of the height, so the choice of `This project` is not
    /// drawn and the pages show the general settings (`project_scope.rs`). Said by the frame, as `rows_wrap` is.
    scope_hidden: std::cell::Cell<bool>,
    /// Whether the head of this frame says the page's lead under its title (not while a search runs, not on the sheet, not in a window too low
    /// to leave the page its three rows): a body that opens with the same sentence does not say it again (`page_leads::after_lead`). Said by the
    /// frame before the rows are laid out, as `rows_wrap` is.
    lead_shown: std::cell::Cell<bool>,
    _flash_task: Option<Task<()>>,
    /// The timer that looks at the readout of the row `Tab list` while it is on the screen, and the line it last drew (fix434, his A980b, `terminal_page.rs`).
    swipe_tick: Option<Task<()>>,
    swipe_seen: String,
    /// The groups of advanced settings that are open, by their ids: the line of each opens and closes it, a page that holds
    /// something that was set opens its group, and going to what a search found in a group opens it.
    expanded_advanced: HashSet<&'static str>,
    /// The fold whose line was pressed last and how many presses of a fold there have been: its chevron turns for the time of a turn (`calm::fold_chevron`) and no other does, so a page that
    /// opens with a fold open draws it still.
    fold_turned: (&'static str, u32),
    /// The keys of the config that the file leaves out and the program decides (`row_reset::absent_keys`), read again whenever the config is: a row of them has no Reset until its line is written.
    absent: HashSet<String>,
    /// The Library page: what the library holds, its form, and the change that is being looked at.
    library: library_page::LibraryPage,
    /// The Customize page: what was read of the agents' files, which pill, agent and places are shown, and the row that is open.
    customize: customize::CustomizePage,
    /// The sheet of Customize: this view with no pages beside it (`Shell::open_customize`). Escape closes it, and what a door of the page opens
    /// that is a page of the settings is the window's to open (`SettingsEvent::Show`).
    sheet: bool,
    /// The Plugins page: what the window last said of the plugins, which cards are open, and the card that asks before one is turned on.
    plugins: plugins_page::PluginsPage,
    /// The Chat agents list of the Agents page: how each agent stands, and the form of one of your own.
    catalogue: catalogue_page::CataloguePage,
    /// The Set up switches of the list of agents: where a change goes, what is being changed, and what the last one said.
    setup: agents_page::SetUp,
    /// The stops of the Tab key that Cursio draws itself, and where the keyboard is (`keys.rs`).
    stops: keys::Stops,
    /// The About page: the version that runs and the newer one that the check found, read when the window opens and when the page is.
    about: about_page::About,
    /// The sheet of `Take Cursio out of all my agents` or of `Remove Cursio from this Mac…` while one is open (`leave.rs`).
    leave: leave::Leave,
    /// The sheet of `Set up agents` while it is open (`bring_in_sheet.rs`).
    bring_in: bring_in_sheet::BringIn,
    /// The sheet of `Move settings` while it is open (`transfer_sheet.rs`).
    transfer: transfer_sheet::Transfer,
    /// The sheet that a Thread theme file comes to while it is open (`thread_theme_sheet.rs`).
    thread_theme: thread_theme_sheet::ThreadTheme,
    /// The Diagnostics page: what the last look at this computer found, and the plugins as the plugin doctor tells them (`diagnostics_page.rs`).
    diagnostics: diagnostics_page::Diagnostics,
    /// The project of the front tab, for the pages with a setting that a project may say for itself (`project_scope`), and which of the
    /// two the person chose: all projects, or this one.
    front: Option<project_scope::Front>,
    scope: project_scope::Scope,
    /// The fields of the selection's two colours on the Terminal page (`selection_rows`).
    selection: selection_rows::Fields,
    /// The fields of the blocks that stand beside the rows of a page: the prefix of the branch of a new Task (`row_fields`).
    fields: row_fields::Fields,
    /// The places that were visited, to walk back and forward over (`visits.rs`): the two buttons at the left of the head, ⌘[ and ⌘].
    visits: visits::Visits,
    /// The row that a key took the keyboard to (`arrival.rs`).
    arrival: arrival::Arrival,
    /// What this visit has changed, and how it is shown and taken back (`changed.rs`). Never kept for the next opening.
    changed: changed::Visit,
    /// The field of the Terminal page's block `Terminal command` (`terminal_command_row.rs`, the key `terminal_command`).
    terminal_command: Entity<Field>,
    /// The field of the Computers page's block `Name this Mac` (`this_mac_name_row.rs`, the key `this_mac_name`).
    this_mac_name: Entity<Field>,
    /// The fields of the rows `New Worktree command` and `Removal command` of the Projects page (`worktree_command_rows.rs`).
    worktree_commands: worktree_command_rows::WorktreeCommands,
    /// The fold `Your projects` of the Projects page (`your_projects.rs`): the projects the window lists, and the one that its form is about.
    yours: your_projects::Yours,
    /// The field of the Keyboard page's row `Filter` (`keyboard_page::narrowed`): what is typed narrows the list of commands, and none of it is written. The page is drawn again at each
    /// letter.
    keys_filter: Entity<Field>,
    _keys_filter_changes: Subscription,
    send_words: Entity<Field>,
    /// The list of corrected words on the Dictation page (`voice_terms_page.rs`): its search, the two fields of the line that is open and the way back from the last change.
    voice_terms: voice_terms_page::Terms,
    voice_models: voice_models::Models,
    voice_health: voice_health::VoiceHealthState,
    voice_runtime_watch: Option<gpui_kit::Task<()>>,
    screen_doctor: screen_doctor::ScreenDoctor,
    subscription_watch: std::cell::OnceCell<Task<()>>,
    subscription_review: Option<crate::codex_bridge::presets::Review>,
    #[cfg(target_os = "macos")]
    voice_download: voice_download::Downloads,
    /// The text area of the block `Custom instructions` of the fold `More` on the Agents page (`instructions_row.rs`, the key `custom_instructions`), and what listens to it.
    instructions: Entity<gpui_kit::component::input::TextareaState>,
    _instructions_listening: Subscription,
    /// The pause that what is typed in the three text areas is written to a draft after (`typed_kept.rs`).
    typed_kept: typed_kept::Keeper,
    /// The Reset of a text area that was pressed once and has asked `Sure? Reset it` (`reset_sure.rs`): the press after it does the work.
    reset_asked: Option<&'static str>,
    /// The two text areas of the block `Commit and pull request asks` of the same fold (`ask_words.rs`, the keys `git_commit` and `git_pull_request` of `[prompts]`), and what listens to them.
    asks: ask_words::Asks,
    /// The editor that a door to the editor started last, as the window that opened the settings knows it (`set_last_editor`): the Editor row says
    /// that Auto takes it first (`editor_row.rs`).
    last_editor: Option<crate::editor::Editor>,
    /// Whether the Editor row of a Mac with one editor was asked for the choice (`Choose another...`).
    editor_more: bool,
    /// The sample at the head of the Terminal page: where its cursor is, what the last frame of it drew, and the timer of its blink (`terminal_sample.rs`).
    trail_demo: terminal_sample::Preview,
    /// The tab of the Terminal page that is open (`terminal_tabs.rs`).
    terminal_tabs: terminal_tabs::Tabs,
    /// Whether the window moves less now, as the app has it (`cx.reduce_motion()`: the system's word with the file's `reduce_motion` over it), read when the settings open and each time the file is
    /// taken up. The row `Animation style` says that animation is disabled by it (`terminal_page::animation_style_words`), and the search's table is made without a `cx`, so it is kept here.
    motion_less: bool,
    /// The look that the window the settings are in was last dressed for (`dress_the_window`), so that it is dressed once for each look.
    dressed: std::cell::Cell<Option<(crate::theme::Appearance, [u32; 4])>>,
    /// Where the window's rail stands now, as the window last told the page (`set_rail_place`): the edge and how far down it, from 0 at the top to 1 at the foot. None until told.
    rail_place: Option<(RailSide, f64)>,
}

impl SettingsView {
    pub fn new(config: &Config, theme: Theme, chosen: ThemeChoice, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let program = cx.new(|cx| Field::new(tr!("A program, like my-agent"), theme, 13.0, window, cx));
        let history_file = cx.new(|cx| {
            let mut field = Field::new(tr!("For example: ~/.cache/zsh/history"), theme, 13.0, window, cx);
            field.preset(&config.terminal.history_file, window, cx);
            field
        });
        let fallback = cx.new(|cx| {
            let mut field = Field::new(tr!("Symbols Nerd Font Mono, \u{2026}"), theme, 13.0, window, cx);
            field.preset(&crate::termfont::list_text(&fallback_names(&config.font)), window, cx);
            field
        });
        let root_field = cx.new(|cx| Field::new(tr!("A folder, like ~/code"), theme, 13.0, window, cx));
        let agent_name = cx.new(|cx| Field::new(tr!("A name, like My agent"), theme, 13.0, window, cx));
        let agent_command = cx.new(|cx| Field::new(tr!("What starts it, like my-agent --fast"), theme, 13.0, window, cx));
        let machine_name = cx.new(|cx| Field::new(tr!("Name"), theme, 13.0, window, cx));
        let machine_host = cx.new(|cx| Field::new(tr!(page_words::MACHINE_HOST_HINT), theme, 13.0, window, cx));
        let search = cx.new(|cx| Field::new(tr!("Search Settings"), theme, 13.0, window, cx));
        // What was found is a list under the line: its ends and its pages are asked for from the line (`Field::list_keys`), and the arrows are heard in `key_down`.
        let this = cx.weak_entity();
        search.update(cx, |field, _| field.list_keys(move |key, _, cx| this.update(cx, |this, cx| this.result_list_key(key, cx)).unwrap_or(false)));
        let terminal_command = cx.new(|cx| {
            let mut field = Field::new(tr!("A program, like fish or tmux"), theme, 13.0, window, cx);
            field.preset(&config.terminal_command, window, cx);
            field
        });
        let this_mac_name = cx.new(|cx| {
            // The grey hint is what the person's own settings call this computer, as Rex Beta's label field shows it: the name a person would give it first, and not what the network calls it (that
            // may be an address).
            let mut field = Field::new(crate::osc::this_mac_as_named(), theme, 13.0, window, cx);
            field.preset(&config.this_mac_name, window, cx);
            field
        });
        let worktree_commands = worktree_command_rows::WorktreeCommands::new(config, theme, window, cx);
        let keys_filter = cx.new(|cx| Field::new(tr!("Find a command or shortcut"), theme, 13.0, window, cx));
        let keys_filter_changes = cx.subscribe(&keys_filter, |_, _, _: &FieldEvent, cx| cx.notify());
        let send_words = cx.new(|cx| {
            let mut field = Field::new(tr!("e.g., send, submit"), theme, 13.0, window, cx);
            field.preset(&crate::dictation::words_line(&config.voice.send_words), window, cx);
            field
        });
        let voice_terms = voice_terms_page::Terms::new(theme, window, cx);
        #[cfg(target_os = "macos")]
        let voice_download = voice_download::Downloads::new(theme, window, cx);
        let (instructions, instructions_listening) = instructions_row::new_field(config, window, cx);
        let asks = ask_words::Asks::new(config, window, cx);
        let library = library_page::LibraryPage::new(theme, window, cx);
        let customize = customize::CustomizePage::new(theme, window, cx);
        let catalogue = catalogue_page::CataloguePage::new(config, theme, window, cx);
        let search_changes = cx.subscribe(&search, |this, _, _: &FieldEvent, cx| {
            // What was typed is a new search: the keyboard is on its best row again.
            this.cursor = 0;
            this.filters_look(false, cx);
            cx.notify();
        });
        let own_filter = cx.new(|cx| Field::new(tr!(own_themes::FILTER_HINT), theme, 13.0, window, cx));
        let own_filter_changes = cx.subscribe(&own_filter, |_, _, _: &FieldEvent, cx| cx.notify());
        let computers = computers::Extras::new(theme, window, cx);
        computers.agent.preset(&config.ssh_agent_path, window, cx);
        let schedules = schedules::Extras::new(theme, window, cx);
        let initial_page = agent_card::landing(opening_page());
        // Coming back from System Settings, where the screen was switched on, is a reason to ask macOS again, and coming back from a terminal, where an adapter or an
        // extension may have been put in, is a reason for the Agents page to read its files again.
        let screen_back = cx.observe_window_activation(window, |this, window, cx| {
            if window.is_window_active() {
                // What a new program of the same code said of the screen is not trusted: the person may have been in System Settings, and the reads below ask it again.
                this.forget_behind_the_no();
                this.read_screen_access(cx);
                // The permissions and the row of Dictation that says what macOS said of the microphone: the person may have been in System Settings, switching it on.
                this.refresh_access(cx);
                // What macOS says of the microphone, and which one it listens to, may have moved while the window was away: a test that goes on is held to it.
                this.test_look(cx);
                // The model on the disk and the room that is left may have changed while the window was away.
                this.local_look(cx);
                this.catalogue_back(cx);
                // Back in front, possibly after a sleep with no network: a page of the updates that has no answer asks the window to look again.
                this.look_again_if_here(cx);
            }
        });
        // A button that goes with its own press (a Reset with nothing left to put back, an answer that has been given) takes the keyboard with it, and a window that has none reaches no key of its own.
        let keyboard_lost = cx.on_focus_lost(window, |this, window, cx| this.keyboard_lost(window, cx));
        let selection = selection_rows::Fields::new(config, theme, window, cx);
        let fields = row_fields::Fields::new(config, theme, window, cx);
        let view = SettingsView {
            focus: cx.focus_handle(),
            config: config.clone(),
            chosen,
            theme,
            tried_look: None,
            import_asked: 0,
            problem: None,
            program,
            bad_name: false,
            history_file,
            fallback,
            mono: None,
            mono_looking: None,
            root_field,
            root_note: None,
            roots_found: None,
            roots_looking: None,
            roots_missing: Vec::new(),
            roots_typing: false,
            agent_name,
            agent_command,
            agent_note: None,
            machine_name,
            machine_host,
            computers,
            schedules,
            browser: browser_card::Extras::new(),
            machine_note: None,
            standing: HashMap::new(),
            builds: HashMap::new(),
            connecting: None,
            ssh_hosts: crate::machines::ssh_hosts_kept(),
            agents_there: None,
            there: HashMap::new(),
            there_said: HashMap::new(),
            there_busy: None,
            page: initial_page,
            search,
            _search_changes: search_changes,
            own_filter,
            _own_filter_changes: own_filter_changes,
            scroll: ScrollHandle::new(),
            carousel_light: theme_carousel::Carousel::new(),
            carousel_dark: theme_carousel::Carousel::new(),
            pages_scroll: ScrollHandle::new(),
            pages_advanced: initial_page.cluster() == calm::Cluster::Advanced,
            pages_follow: std::cell::Cell::new(true),
            recording: None,
            refused: None,
            keys_page: keyboard_page::KeysPage::default(),
            trouble: Vec::new(),
            access: speech::access(),
            screen_access: if initial_page == Page::Tools && config.tools.set == config::ToolsSet::Screen {
                crate::screen::access()
            } else {
                crate::screen::Access::ALL
            },
            screen_behind: screen_behind::Behind::default(),
            screen_look: screen_behind::Asking::default(),
            permissions: if initial_page == Page::Permissions { permissions_page::Standings::read(&mut permissions_page::Mac) } else { permissions_page::Standings::unread() },
            permissions_system: permissions_page::this_system(),
            events: notify_events::Live::default(),
            voice_test: dictation_test::Live::default(),
            speech: speech_rows::Live::default(),
            local_speech: speech_local::State::default(),
            permissions_asked: Vec::new(),
            _screen_back: screen_back,
            _keyboard_lost: keyboard_lost,
            tools: if initial_page == Page::Tools { read_tools() } else { Vec::new() },
            tools_busy: None,
            tools_said: Vec::new(),
            tools_memory: tools_page::tabs::Memory::default(),
            tools_missing_shown: false,
            claude_limits: initial_page == Page::Tools && tools_page::limits_now(),
            limits_busy: false,
            limits_said: None,
            login_item: login_item::status_within(login_item::LoginItemStatus::NotRegistered),
            login_item_change: login_item::Change::default(),
            login_item_said: None,
            login_item_slow: None,
            command_line: Default::default(),
            results_shown: Vec::new(),
            results_aim: Vec::new(),
            filters: Default::default(),
            result_menu: None,
            pulled: None,
            cursor: 0,
            counts: [0; Page::ALL.len()],
            subs: Default::default(),
            accounts_page: Default::default(),
            pc_setup: Default::default(),
            flash: None,
            flash_epoch: 0,
            flash_at: std::cell::Cell::new(None),
            bring: None,
            rows_wrap: std::cell::Cell::new(false),
            rows_in_column: std::cell::Cell::new(false),
            page_line: std::cell::Cell::new(controls::choice_shape::FLOW_LINE),
            scope_hidden: std::cell::Cell::new(false),
            lead_shown: std::cell::Cell::new(false),
            _flash_task: None,
            swipe_tick: None,
            swipe_seen: String::new(),
            expanded_advanced: HashSet::new(),
            fold_turned: ("", 0),
            absent: row_reset::absent_keys(config),
            library,
            customize,
            sheet: false,
            catalogue,
            setup: Default::default(),
            plugins: Default::default(),
            stops: Default::default(),
            about: about_page::About::read(config),
            leave: Default::default(),
            bring_in: Default::default(),
            transfer: Default::default(),
            thread_theme: Default::default(),
            diagnostics: Default::default(),
            front: None,
            scope: project_scope::Scope::All,
            selection,
            fields,
            visits: visits::Visits::new(initial_page),
            arrival: arrival::Arrival::default(),
            changed: changed::Visit::default(),
            terminal_command,
            this_mac_name,
            worktree_commands,
            yours: your_projects::Yours::default(),
            keys_filter,
            _keys_filter_changes: keys_filter_changes,
            send_words,
            voice_terms,
            voice_health: Default::default(),
            voice_runtime_watch: None,
            screen_doctor: Default::default(),
            voice_models: voice_models::Models::new(config, theme, window, cx),
            subscription_watch: Default::default(),
            subscription_review: None,
            #[cfg(target_os = "macos")]
            voice_download,
            instructions,
            _instructions_listening: instructions_listening,
            typed_kept: Default::default(),
            reset_asked: None,
            asks,
            last_editor: None,
            editor_more: false,
            trail_demo: Default::default(),
            terminal_tabs: Default::default(),
            motion_less: cx.reduce_motion(),
            dressed: std::cell::Cell::new(None),
            rail_place: None,
        };
        window.focus(&view.focus, cx);
        let mut view = view;
        view.open_what_is_set(view.page);
        view.sync_voice_health(cx);
        if view.page == Page::Schedules {
            view.look_at_schedules(cx);
        }
        // The page of the agents may be the one that opens first: its list is read, and what a sign-in left is asked again.
        if view.page == Page::Agents {
            view.catalogue_open(cx);
        }
        if view.page == Page::Computers {
            view.sync_meters_polling(cx);
        }
        // The card of an agent that has accounts may be the one that opens first: the accounts are read at once.
        view.sync_accounts_polling(cx);
        // The page of this PC may be the one that opens first: the PC is looked at at once.
        if view.page == Page::PcSetup {
            view.sync_pc_setup_polling(cx);
        }
        // The page of the diagnostics may be the one that opens first: the computer is looked at at once.
        if view.page == Page::Diagnostics {
            view.diagnostics_look(cx);
        }
        if view.page == Page::Customize {
            view.library_refresh(cx);
        }
        // The page of the tools may be the one that opens first: the agent that is chosen has its own rules read at once.
        if view.page == Page::Tools {
            view.tools_rules_ask(cx);
        }
        view.look_at_ssh_hosts(cx);
        view
    }

    /// ssh's own names are read out of the way of the window (their files are in the home, which may be on a volume that does not
    /// answer), and are shown when they have been read: until then, what was read last.
    fn look_at_ssh_hosts(&mut self, cx: &mut Context<Self>) {
        // A test that is given names (`machines::set_test_ssh_hosts`: none unless it says some) has nothing to read: the files of this Mac are not
        // looked at, and no read of them can land in the middle of a measure.
        #[cfg(test)]
        if let Some(hosts) = crate::machines::test_ssh_hosts() {
            if self.ssh_hosts != hosts {
                self.ssh_hosts = hosts;
                cx.notify();
            }
            return;
        }
        cx.spawn(async move |this, cx| {
            let found = cx.background_executor().spawn(async { crate::machines::read_ssh_hosts() }).await;
            let _ = this.update(cx, |this, cx| {
                if this.ssh_hosts != found {
                    this.ssh_hosts = found;
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// The file says this now.
    pub fn show(&mut self, config: &Config, chosen: ThemeChoice, cx: &mut Context<Self>) {
        let roots_changed = self.config.project_roots != config.project_roots;
        // What the agent answers depends on which one ssh is given and on the computers (their ssh arguments): either changing asks again.
        let agent_changed = (self.config.ssh_agent, &self.config.ssh_agent_path, &self.config.machines) != (config.ssh_agent, &config.ssh_agent_path, &config.machines);
        let before = self.groups_set(self.page);
        let voice_before = (self.config.voice.language.clone(), self.config.voice.on_device);
        let preview_changed = self.config.voice.speech_service_enabled != config.voice.speech_service_enabled
            || crate::voice::sample::selection_for(&self.config.voice, cfg!(target_os = "macos"))
                != crate::voice::sample::selection_for(&config.voice, cfg!(target_os = "macos"));
        let machines_before = if agent_changed { self.config.machines.clone() } else { Vec::new() };
        let look_changed = self.config.check_updates() != config.check_updates();
        self.config = config.clone();
        self.changes_seen();
        if look_changed {
            // The window lets go of what it found when the look is turned off and asks nothing when it is turned on again (`Workspace::update_switched`): the versions that this page held
            // from before are not the file's word any more, so the number on `Updates` and its rows are read again and not brought back.
            self.about = self.about.read_again(&self.config);
        }
        // What the test of Dictation hears in is what the file says now: a test that went on in the old one is over.
        if voice_before != (config.voice.language.clone(), config.voice.on_device) {
            self.test_leave(dictation_test::Leave::Setting, cx);
        }
        // A failed preview belongs to the old model as much as a playing one does.
        if preview_changed {
            self.speech_leave(cx);
        }
        // Words that the file says now are not owed to a draft any more.
        self.typed_kept_later(cx);
        self.absent = row_reset::absent_keys(config);
        // The strip that says `This project` names the projects as the file now does, and a project that the file has taken out is not the one that is chosen any more.
        self.refresh_choices();
        // A list of a filter of the search is the file as it is now.
        self.filters_look(true, cx);
        // The window that took up the file has put its word for Reduce motion over the system's already (`Shell::apply_config`), so this is what the app does now.
        self.motion_less = cx.reduce_motion();
        for group in self.groups_set(self.page) {
            if !before.contains(&group) {
                self.expanded_advanced.insert(group);
            }
        }
        self.catalogue_refresh();
        self.browser.look_again();
        self.chosen = chosen;
        self.problem = None;
        // The file that the window is told of was written: a Save of the form of an Automation that waited for it is done.
        self.schedules.form.forget_unsaved();
        self.look_at_ssh_hosts(cx);
        if agent_changed {
            // A computer that the file now points somewhere else is not the one that was asked: what was known of it, and what is on its way to it, goes.
            self.computers_retargeted(&machines_before, cx);
            self.the_agent_may_have_changed(cx);
        }
        if roots_changed {
            self.look_in_roots(cx);
        }
        if self.page == Page::Schedules {
            self.look_at_schedules(cx);
        }
        // The level may be `Also the screen` now: macOS is asked what it has let Cursio do.
        self.read_screen_access(cx);
        cx.notify();
    }

    /// The page of the other computers, with the keyboard in the field for
    /// where ssh goes to one that is to be added.
    pub fn show_machines(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.go(Page::Computers, window, cx);
        self.connecting = None;
        // The door is asked to add one: the form stands open in place of the button.
        self.computers.adding = true;
        let focus = self.machine_host.read(cx).focus.clone();
        window.focus(&focus, cx);
        // The field is under the list of computers: the page is taken to it where the list is long.
        self.bring_into_sight(Page::Computers, "machine-host");
        cx.notify();
    }

    /// Usage and limits (the palette's row, the `...` menu's line): the page of the agents, taken to the first of the three settings of the plans. They stand at the end of the plan part of the card of an agent
    /// that tells a plan, and the door lands on that card: the agent of the Thread in front where it has one, else the agent shown last, else the first that has one. Where no agent has a plan part they
    /// stand in the fold More of the list of the agents (the fold opens).
    pub fn show_subscriptions(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.show_setting_row(Page::Agents, subscriptions_page::SHOW_LEFT, None, window, cx);
    }

    /// The page of the tools that agents are given.
    pub fn show_tools(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.go(Page::Tools, window, cx);
        cx.notify();
    }

    pub fn show_notifications(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.go(Page::Notifications, window, cx);
        cx.notify();
    }

    /// The Diagnostics page: what `cursio doctor` says of the agents, the session server, the logs and the plugins (the key `cmd-shift-,` and the palette's row).
    pub fn show_diagnostics(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.go(Page::Diagnostics, window, cx);
        cx.notify();
    }

    /// The page `macOS permissions` (the line of the first card that says what macOS may ask for opens it).
    pub fn show_permissions(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.go(Page::Permissions, window, cx);
        cx.notify();
    }

    /// A row of any page, taken to and lit: what a line of the palette that is a row of the settings does (`rows`, b3180). The row is looked for among what the page lists now, by the title that
    /// the window says it in, so that the one that is lit is the one the page draws; the group of advanced settings that holds it is opened with it (the group that the page says now, or the one the
    /// door had). A row that the page does not list now (a page that draws it only in some state) leaves the page open and lights nothing.
    pub fn show_setting_row(&mut self, page: Page, title: &'static str, group: Option<&'static str>, window: &mut Window, cx: &mut Context<Self>) {
        let (said, system) = (tr!(title), tr!(crate::os_words::system_words(title)));
        let live = self.searchable_of(page).into_iter().find(|(shown, ..)| *shown == said || *shown == system).map(|(shown, _, _, live)| (shown, live));
        match live {
            Some((shown, live)) => {
                self.show_row(page, shown, window, cx);
                self.expanded_advanced.extend(live.or(group));
            }
            None => {
                self.go(page, window, cx);
                window.focus(&self.focus, cx);
                cx.notify();
            }
        }
    }

    /// A page open at one of its rows, which is lit for a moment where it is, as `open_result` does for a row that was picked from what a search
    /// found: the doors of the palette's commands that change one setting.
    fn show_row(&mut self, page: Page, title: &'static str, window: &mut Window, cx: &mut Context<Self>) {
        self.go_to_row(page, title, None, "", window, cx);
    }

    /// THE way to a row, the one that what a search found, a line of the palette and a link all take: the page opens with the row as a part of the place (Back comes to where the person was,
    /// Forward to the row), the part of the page that holds it stands (Agents is more than one page: the one that has the row is the one that stands when it is lit; the computer whose
    /// row has what was typed behind it is open; the group of advanced settings is open) and the row is lit where it stands. `typed` is what was typed in the search, in lower case: it says
    /// whether the row that holds the hit is to be open.
    fn go_to_row(&mut self, page: Page, title: &'static str, group: Option<&'static str>, typed: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.go_to(page, visits::Way::Row(title), window, cx);
        self.open_the_computer_behind(page, title, typed);
        if page == Page::Agents {
            self.agent_page_for_row(title, window, cx);
        }
        if page == Page::Terminal {
            self.show_terminal_tab_of(title, group);
        }
        // Tools is two tabs: the tab that has the row is the one that stands when it is lit.
        if page == Page::Tools {
            self.tools_tab_for_row(title);
        }
        self.expanded_advanced.extend(group);
        self.light_row(page, title, window, cx);
    }

    /// The page of the schedules (the bar's popover goes here for what it cannot do): with the empty form open (`NEW_FORM`), or the form
    /// of a template when one is named, by its place in `schedule_form::TEMPLATES`.
    pub fn show_schedules(&mut self, template: Option<usize>, window: &mut Window, cx: &mut Context<Self>) {
        self.go(Page::Schedules, window, cx);
        match template {
            Some(NEW_FORM) => self.schedule_new(window, cx),
            Some(ix) => self.schedule_from_template(ix, window, cx),
            None => {}
        }
        // The form that was asked for is in sight, under the list of the automations that there are.
        if template.is_some() {
            self.bring_into_sight(Page::Schedules, "schedule-form-name");
        }
        cx.notify();
    }

    /// Opens a page, and puts what was searched for away.
    fn go(&mut self, page: Page, window: &mut Window, cx: &mut Context<Self>) {
        self.go_to(page, visits::Way::Page, window, cx);
    }

    /// `go` for a way of coming that the walk over the places knows (`visits.rs`): a row of the page that a search or a door named (it is a part of the place), or Back and Forward, which
    /// put the place back as it was left once the page is open.
    fn go_to(&mut self, page: Page, way: visits::Way, window: &mut Window, cx: &mut Context<Self>) {
        // The Accounts page and the Subscriptions page are parts of the cards on the page of the agents: a door that opens one of them (a palette row, the line of the `...` menu, a script) opens that page.
        let page = agent_card::landing(page);
        // The strips of looks are the Appearance page's: a look that was only being tried on the window does not stay on it when the page goes.
        if page != self.page && self.tried_look.is_some() {
            self.try_look(None, cx);
        }
        // How the place stands is written down before anything of it is put away: the search, the line the keyboard is on, the scroll. A walk has written it before it moved.
        if !matches!(way, visits::Way::Walk(_)) {
            self.keep_place(cx);
        }
        // The keyboard was brought to a row of the page that is left; a jump that a key made brings it to its row again after this (`light_row`).
        let was_on_the_row = self.arrival.has_keyboard(window);
        self.arrival.leave();
        if self.recording.is_some() {
            self.stop_recording(cx);
        }
        self.keys_stop(cx);
        // A row that is gone from under the pointer cannot say that the pointer left it.
        self.keys_page.pointed = None;
        self.test_page_changes(page, cx);
        self.page = page;
        self.sync_voice_health(cx);
        // A page behind the line `Advanced` is shown with its line open.
        self.pages_advanced = calm::fold_open_for(page, self.pages_advanced);
        // A page that Back or Forward walked to is the one the list stands on, so it is no new visit.
        match &way {
            visits::Way::Page => {
                self.visits.arrive(page, None);
            }
            visits::Way::Row(title) => {
                self.visits.arrive(page, Some(*title));
            }
            visits::Way::Walk(_) => {}
        }
        self.pages_follow.set(true);
        if page.listed() && !self.sheet {
            set_last_page_idx(Page::ALL.iter().position(|known| *known == page).unwrap_or(0));
        }
        // The row `Open Cursio at login` is on General since build242, and the Mac is asked again each time that page is entered.
        // A change that the system has not answered is not asked about again: its answer is what the row shows when it comes.
        if page == Page::General && self.login_item_change.pending().is_none() {
            self.login_item = login_item::status_within(self.login_item);
            self.login_item_said = None;
        }
        if page == Page::Terminal {
            self.command_line.show_again();
            self.open_first_groups();
        }
        // The Projects page opens the line of the project that `This project` names, where that is chosen.
        self.follow_on_projects();
        if matches!(page, Page::General | Page::About | Page::Agents | Page::Updates) {
            // The check may have found a newer version since the window opened (of Cursio, which the line on General and the Updates page tell, and of the agents, which
            // the Updates page and the Agents page tell).
            self.about = self.about.read_again(&self.config);
        }
        if page == Page::Updates {
            // A failed first look is not what the page keeps saying: with no answer to show it asks the window to look again as it opens.
            self.look_again_if_here(cx);
        }
        if page == Page::Projects {
            self.root_note = None;
            self.look_in_roots(cx);
        }
        if page == Page::Agents {
            self.catalogue_open(cx);
        }
        if page == Page::Schedules {
            self.look_at_schedules(cx);
        }
        if page == Page::Agents {
            self.subs_read(cx);
        }
        if page == Page::Diagnostics {
            // The row `Config file` says `Copy path` again each time the page is opened.
            self.about.path_copied = false;
            self.diagnostics_look(cx);
            self.live_resume(cx);
        }
        if page == Page::Tools && self.tools_busy.is_none() {
            // What an agent has of the tools may have been changed from outside.
            self.tools = read_tools();
            self.tools_said.clear();
            // What the agents' own rules say may have been changed from outside as well: they are read again, for the agent that is chosen.
            self.tools_memory.rules.clear();
            self.tools_memory.reads.clear();
            self.tools_rules_ask(cx);
        }
        if page == Page::Tools && !self.limits_busy {
            self.claude_limits = tools_page::limits_now();
            self.limits_said = None;
        }
        self.read_screen_access(cx);
        self.read_permissions(cx);
        if page == Page::Customize {
            self.customize_open(cx);
        }
        self.sync_meters_polling(cx);
        // The page of the accounts reads them at once and again while it is open; any other page lets the timer go.
        self.sync_accounts_polling(cx);
        // The page of this PC looks at it at once and again while it is open; any other page lets the timer go.
        self.sync_pc_setup_polling(cx);
        self.open_what_is_set(page);
        // The box of that row is not drawn on the page that comes: the keyboard goes back to the window, so that its keys (⌘[ and ⌘] among them) go on reaching it. A walk to results moves it on.
        if was_on_the_row {
            window.focus(&self.focus, cx);
        }
        if matches!(way, visits::Way::Walk(_)) {
            // A walk puts the search back as it was left (`restore_place`): the words that are put away here are no new search, so nothing is announced that would send the keyboard back to the first result.
            self.search.update(cx, |field, cx| field.preset("", window, cx));
            self.cursor = 0;
        } else {
            self.search.update(cx, |field, cx| field.clear(window, cx));
        }
        self.scroll.set_offset(point(px(0.0), px(0.0)));
        // A place that the walk came to is put back as it was left: its part of the page, its search, the row that was gone to, how far it was scrolled.
        if let visits::Way::Walk(place) = &way {
            self.restore_place(place, window, cx);
        }
        cx.notify();
    }

    /// What a person set is not left behind a line they have to find: the groups of advanced settings of this page that hold
    /// something are open when the page is.
    fn open_what_is_set(&mut self, page: Page) {
        let groups = self.groups_set(page);
        self.expanded_advanced.extend(groups);
    }

    /// The line of a group of advanced settings was clicked. What was typed in a group that is shut is not on the screen any
    /// more, so the keyboard goes back to the window.
    fn toggle_advanced(&mut self, id: &'static str, window: &mut Window, cx: &mut Context<Self>) {
        if !flip_advanced(&mut self.expanded_advanced, id) {
            window.focus(&self.focus, cx);
        }
        self.fold_turned = (id, self.fold_turned.1.wrapping_add(1));
        cx.notify();
    }

    /// Settings that are seldom wanted, behind a line that opens them: it says what is in the group, and has the chevron that
    /// shows whether it is open. `id` is its name to the scripts, as `settings-advanced-{id}`. It stands under a title of its own (the Agents page's group is called More).
    fn advanced_titled(&self, id: &'static str, title: &'static str, about: &'static str, items: Vec<Item>, cx: &mut Context<Self>) -> Item {
        let theme = self.theme;
        let open = self.expanded_advanced.contains(id);
        let header = named(
            div()
                .id(SharedString::from(format!("settings-advanced-{id}")))
                .relative()
                .w_full()
                .flex_none()
                .min_h(px(crate::scale::row_height(crate::scale::Row::Setting)))
                .px(px(controls::MD))
                .py(px(crate::scale::row_pad(crate::scale::Row::Setting)))
                .flex()
                .items_center()
                .gap(px(controls::XL))
                .when(open, |line| line.shaped_top(Form::Panel))
                .when(!open, |line| line.shaped(Form::Panel))
                .cursor_pointer()
                .lit_shaped(&theme, Lit::Row)
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| this.toggle_advanced(id, window, cx)))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .gap(px(2.0))
                        .child(
                            div()
                                .text_size(px(controls::SETTING_TITLE))
                                .line_height(px(TITLE_LINE))
                                .font_weight(crate::theme::medium())
                                .text_color(theme.text)
                                .child(title),
                        )
                        .child(div().text_size(px(12.0)).line_height(px(17.0)).text_color(theme.text_dim).child(about)),
                )
                .child(self.fold_chevron(id, open)),
            move || format!("settings-advanced-{id}"),
        );
        Item::Advanced(Advanced { id, open, header: header.into_any_element(), items })
    }

    /// Types into the search, as an input method would: the settings' own, or in the sheet of Customize (which draws none of it) the search of
    /// its page.
    pub fn type_search(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        if self.sheet {
            self.customize_type_search(text, window, cx);
            return;
        }
        self.search.update(cx, |field, cx| field.type_text(text, window, cx));
    }

    /// What macOS said about the microphone may have changed.
    pub fn refresh_access(&mut self, cx: &mut Context<Self>) {
        let access = self.permissions_system.microphone();
        if access != self.access {
            self.access = access;
            cx.notify();
        }
        // The page `macOS permissions` tells the microphone too: the system's answer to its question is news to it.
        self.read_permissions(cx);
    }

    /// A change could not be made; this says why.
    pub fn fail(&mut self, problem: String, cx: &mut Context<Self>) {
        self.changed_failed(&problem, cx);
        self.voice_terms_refused();
        self.problem = Some(problem);
        cx.notify();
    }

    /// Which scheme the sheet is drawn in: the shell asks it to tell a window that wears the colours of a scheme sheet that is put away from one that wears another look,
    /// and the tests of the shell say with it that a sheet that is open turns with the Mac.
    pub(crate) fn wears(&self) -> &'static str {
        self.theme.scheme
    }

    /// The whole theme the window is drawn in, for the tests of the shell, which tell a look that is kept from one that was changed by a setting.
    #[cfg(all(test, feature = "offscreen"))]
    pub(crate) fn theme_for_test(&self) -> Theme {
        self.theme
    }

    pub fn set_theme(&mut self, theme: Theme, cx: &mut Context<Self>) {
        if self.theme != theme {
            self.theme = theme;
            for field in self.every_field() {
                field.update(cx, |field, cx| field.set_theme(theme, cx));
            }
            cx.notify();
        }
    }

    /// Types into the field of the programs, as an input method would.
    pub fn type_text(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        // A field is typed in where it is seen: its group is open, on the page for every agent that has it.
        self.agent_page_pick_everyone(window, cx);
        self.expanded_advanced.insert(ADVANCED_AGENTS);
        cx.notify();
        self.program.update(cx, |field, cx| field.type_text(text, window, cx));
    }

    /// Types into the fields of the palette's programs: the name, or what
    /// starts it.
    pub fn type_agent(&mut self, command: bool, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.agent_page_pick_everyone(window, cx);
        self.expanded_advanced.insert(ADVANCED_AGENTS);
        cx.notify();
        let field = if command { &self.agent_command } else { &self.agent_name };
        field.update(cx, |field, cx| field.type_text(text, window, cx));
    }

    /// Types into the fields of another computer: its name, or where ssh goes.
    pub fn type_machine(&mut self, host: bool, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        // What is typed is typed in the form, so the form is open.
        self.computers.adding = true;
        let field = if host { &self.machine_host } else { &self.machine_name };
        field.update(cx, |field, cx| field.type_text(text, window, cx));
        // A name that is typed is a name that is shown: the field stands under the address only where there is a name in it.
        if !host && !text.is_empty() {
            self.computers.name_open = true;
            cx.notify();
        }
    }

    /// Types into the field of the history file.
    pub fn type_history(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.expanded_advanced.insert(terminal_folds::HISTORY_ID);
        self.show_terminal_tab_of_fold(terminal_folds::HISTORY_ID);
        cx.notify();
        self.history_file.update(cx, |field, cx| field.type_text(text, window, cx));
    }

    /// Puts text in the field of the folder that projects are looked for in,
    /// in place of what was there.
    pub fn type_root(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        // A field is typed in where it is seen: it waits behind `Type a path…` until something is typed.
        self.roots_typing = true;
        cx.notify();
        self.root_field.update(cx, |field, cx| {
            field.clear(window, cx);
            field.type_text(text, window, cx);
        });
    }

    /// What the system said about the shortcuts that are set.
    pub fn set_trouble(&mut self, trouble: Vec<String>, cx: &mut Context<Self>) {
        if self.trouble != trouble {
            self.trouble = trouble;
            cx.notify();
        }
    }

    /// The settings take the keyboard on themselves. The sheet of Customize takes it in its own search, which is the one field it draws: the first
    /// letters are taken and Escape with the field empty puts the sheet away (`customize_escape`), as `/` already did (fix261).
    pub fn take_keyboard(&self, window: &mut Window, cx: &mut gpui_kit::App) {
        let focus = if self.sheet { self.customize_search_focus(cx) } else { self.focus.clone() };
        window.focus(&focus, cx);
    }

    /// Makes this view the sheet of Customize (`Shell::open_customize`): the one page, on a pill and narrowed to an agent where they are asked for,
    /// with the keyboard in its search.
    pub fn show_customize(&mut self, sort: Option<crate::vendors::customize::Kind>, agent: Option<crate::vendors::VendorId>, window: &mut Window, cx: &mut Context<Self>) {
        self.sheet = true;
        self.go(Page::Customize, window, cx);
        self.customize_show(sort.map(|sort| sort.slug()), agent.map(|id| id.spec().key), cx);
        self.take_keyboard(window, cx);
    }

    /// Whether this view is the sheet of Customize and not the settings, for the tests (the shell knows its sheet by the field that holds it, `Shell::customize`).
    #[cfg(test)]
    pub fn is_sheet(&self) -> bool {
        self.sheet
    }

    /// Whether the keyboard is in the settings, in a field of them or on the sheet itself: the key that opens them closes them only then.
    pub fn has_keyboard(&self, window: &Window, cx: &gpui_kit::App) -> bool {
        self.focus.contains_focused(window, cx)
    }

    /// What the settings say, for tests.
    pub fn describe(&self, cx: &gpui_kit::App) -> String {
        let config = &self.config;
        let searched = self.search.read(cx).text().to_string();
        format!(
            // words-allow: The dump of the settings window that scripts read (describe): its lines are names, and "machines:" is the name a script looks for
            "settings: open\n  page: {}{}\n  theme: {:?}\n  text size: {}\n  font: {}\n  copy on select: {}\n  option as meta: {}\n  visual bell: {}\n  notifications: {}\n  rail: {:?} on the {:?}, undo {} s\n  agents started outside Cursio: {}\n  agents: {}\n  shortcuts: window {}, dictation {}, agents {}; menu bar icon {}{}\n  dictation: {}, key {:?}, send {}, on this Mac {}, language {}\n  microphone: {}\n  notify: bell {}, programs {}, finished after {} s, quiet for {} s, buttons {}, limit reset {}\n  palette: {}\n  region: key {}, talk {}\n  machines: {}\n  commands: suggest {}, history at once {}, history file {:?}\n  tab menu: {}\n{}{}",
            self.page.name(),
            if searched.is_empty() { String::new() } else { format!("\n  search: {searched:?}") },
            self.chosen,
            config.font.size,
            config.font.family,
            config.terminal.copy_on_select,
            config.terminal.option_as_meta,
            config.terminal.visual_bell,
            config.notifications.enabled,
            config.rail.show,
            config.rail.side,
            config.rail.undo,
            if config.rail.outside { "shown" } else { "hidden" },
            config.agent_programs.join(", "),
            describe_key(config.hotkey.enabled, &config.hotkey.key),
            describe_key(config.voice.enabled, &config.voice.key),
            describe_key(!config.rail.key.trim().is_empty(), &config.rail.key),
            if config.menubar.icon { "on" } else { "off" },
            match self.recording {
                Some(which) => format!("; recording {which:?}{}", self.refused.as_ref().map(|why| format!(" (refused: {why})")).unwrap_or_default()),
                None => String::new(),
            },
            if config.voice.enabled { "on" } else { "off" },
            config.voice.mode,
            config.voice.send,
            config.voice.on_device,
            if config.voice.language.is_empty() { "system" } else { &config.voice.language },
            match &self.access {
                Access::Ready => "allowed".to_string(),
                Access::Undecided => "not asked yet".to_string(),
                Access::Refused(why) => format!("refused: {why}"),
            },
            config.notifications.bell,
            config.notifications.programs,
            config.notifications.finished_after,
            config.notifications.agent_idle,
            config.notifications.banner_buttons,
            config.notifications.limit_reset,
            if config.agents.is_empty() {
                "none".to_string()
            } else {
                config.agents.iter().map(|one| format!("{} = {}", one.name, one.command)).collect::<Vec<_>>().join("; ")
            },
            describe_key(config.region.enabled, &config.region.key),
            config.region.talk,
            self.describe_machines(),
            config.terminal.suggest,
            config.terminal.history_at_once,
            config.terminal.history_file,
            config.terminal.tab_menu,
            self.problem.as_ref().map(|problem| format!("  problem: {problem}\n")).unwrap_or_default(),
            self.agent_note.as_ref().map(|note| format!("  palette note: {note}\n")).unwrap_or_default(),
        ) + &self.machine_note.as_ref().map(|note| format!("  machine note: {note}\n")).unwrap_or_default()
            + &self.describe_form(cx)
            + &self.describe_font()
            + &self.describe_terminal_marks()
            + &self.describe_quick_entry()
            + &self.describe_computers()
            + &self.library_describe(cx)
            + &self.customize_describe(cx)
            + &self.plugins_describe(cx)
            + &self.describe_schedules(cx)
            + &self.describe_browser()
            + &self.browser_search_describe()
            + &self.browser_zoom_describe()
            + &self.catalogue_describe(cx)
            + &self.teach_describe()
            + &self.agents_describe()
            + &self.leave_describe()
            + &self.bring_in_describe()
            + &self.transfer_describe()
            + &self.thread_theme_describe()
            + &self.editor_describe()
            + &self.tools_describe()
            + &self.permissions_describe()
            + &self.test_describe()
            + &self.login_item_describe()
            + &self.command_line_describe()
            + &self.describe_keyboard()
            + &self.quick_terminal_describe()
            + &self.keys_describe()
            + &self.describe_cursor(cx)
            + &self.describe_scope()
            + &self.describe_scrolling()
            + &self.describe_rail_and_tabs()
            + &self.describe_remote_echo()
            + &self.describe_cells()
            + &self.describe_room()
            + &self.describe_scrollbar()
            + &self.describe_ground()
            + &self.describe_selection()
            + &self.describe_panes()
            + &self.describe_sheet()
            + &self.describe_grid()
            + &self.describe_interface_style()
            + &self.describe_tabs_hide()
            + &self.describe_terminal_tab()
            + &self.describe_tabs_place()
            + &self.describe_tabs_side()
            + &self.describe_chrome_away()
            + &self.describe_model_rows()
            + &self.describe_links()
            + &self.describe_own_themes(cx)
            + &self.subscriptions_describe()
            + &self.diagnostics_describe()
            + &self.accounts_page_describe()
            + &self.pc_setup_describe()
            + &self.changed_describe()
    }

    /// What the font section says, for tests: what is chosen, and what that comes to.
    fn describe_font(&self) -> String {
        let font = &self.config.font;
        let installed = self.installed_names();
        format!(
            "  terminal font: {} {} pt, line height {:.2}, ligatures {} ({}), stroke weight {}, style {}, bold and italic {}, fallback [{}], monospace {}\n",
            font.family,
            font.size,
            font.line_height,
            if crate::termfont::ligatures_on(font) { "on" } else { "off" },
            if font.ligatures.is_some() { "set" } else { "by the family" },
            font.stroke().word(),
            if font.style.is_empty() { "by the weight" } else { font.style.as_str() },
            font.faces().0.word(),
            crate::termfont::fallbacks(font, &installed).join(", "),
            self.mono.as_ref().map_or("not measured".to_string(), |list| format!("{} families", list.len())),
        )
    }

    /// What the rows of a pane's marks say, for tests: what its shell is made to say, what the pane makes of it, what a program may put
    /// on the clipboard, whether a command that ends says how, and whether agents are carried on after a restart (one setting, and
    /// the one control for it is on the Agents page).
    fn describe_terminal_marks(&self) -> String {
        let (config, terminal) = (&self.config, &self.config.terminal);
        let word = |on: bool| if on { "on" } else { "off" };
        format!(
            "  pane marks: shell says where commands are {}, marks {}, folds prompts {}, programs copy {}; command end says how {}; carry on agents {}\n",
            word(terminal.shell_integration),
            word(terminal.command_blocks),
            word(terminal.transient_prompts),
            word(config.clipboard_osc52 == config::ClipboardOsc52::Write),
            word(terminal.notify_commands),
            word(config.resume_agents()),
        )
    }

    /// What the bar's two settings say, for tests: its key and what a click on the menu bar icon opens.
    fn describe_quick_entry(&self) -> String {
        let click = match self.config.menubar_click {
            config::MenubarClick::Bar => "bar",
            config::MenubarClick::Menu => "menu",
        };
        format!(
            "  quick entry: key {}, click {click}\n",
            describe_key(!self.config.quick_entry.key.trim().is_empty(), &self.config.quick_entry.key)
        )
    }

    /// What is typed for a computer, and how far reaching the one that was
    /// just added has come, for tests.
    #[inline(never)]
    fn describe_form(&self, cx: &gpui_kit::App) -> String {
        let (name, host) = (self.machine_name.read(cx).text(), self.machine_host.read(cx).text());
        let mut out = String::new();
        if !name.is_empty() || !host.is_empty() {
            out.push_str(&format!("  machine form: name {name:?}, host {host:?}\n"));
        }
        // How far the asking of the computer in the form has come (the form keeps what was typed where it did not answer).
        if let Some(one) = self.candidate_shown(cx) {
            out.push_str(&format!("  machine asked: {:?} is {:?}\n", one.machine.host, one.phase));
        }
        if let Some(lines) = self.describe_computer_lines() {
            out.push_str(&format!("  computer lines: {lines}\n"));
        }
        if let Some((name, steps)) =
            self.connecting.as_deref().and_then(|name| Some((name, self.progress(name)?)))
        {
            let marks: Vec<String> = steps.marks.iter().map(|mark| format!("{mark:?}").to_lowercase()).collect();
            out.push_str(&format!("  connecting: {name}, steps {}\n", marks.join(" ")));
        }
        out.push_str(&format!("  scrollback: {}\n", self.config.terminal.scrollback));
        out.push_str(&format!("  interface: {}%, {}\n", self.config.ui_scale.0, self.config.density.word()));
        out.push_str(&format!("  tabs layout: {:?}\n", self.config.tabs));
        out.push_str(&format!("  keep awake: {}\n", self.config.keep_awake.word()));
        out.push_str(&format!("  language: {}\n", self.config.language.word()));
        // Where Cursio's icon is (`Show app icon`, b3176): the one word that the two keys of `[menubar]` come to.
        out.push_str(&format!("  app icon: {}\n", self.config.menubar.app_icon().word()));
        out.push_str(&format!("  app icon art: {}\n", self.config.app_icon_art.word()));
        out.push_str(&format!("  theme pair: light {}, dark {}\n", self.config.theme_light.word(), self.config.theme_dark.word()));
        // Where each strip of looks stands on the Appearance page (b3478): the page in view, how many there are, and the look in use.
        out.push_str(&self.carousel_lines(cx));
        out.push_str(&self.visits.told());
        out.push_str(&format!("  terminal command: {:?}\n", self.config.terminal_command));
        out.push_str(&format!("  this mac name: {:?} (shown as {})\n", self.config.this_mac_name, self.this_mac_shown()));
        if let Some(line) = self.describe_ssh_agent(cx) {
            out.push_str(&line);
        }
        out.push_str(&format!("  voice send words: {:?}\n", self.config.voice.send_words));
        for (name, port, model) in [
            ("conversation", self.config.voice.conversation_port, &self.config.voice.conversation_model),
            ("window", self.config.voice.window_port, &self.config.voice.window_model),
        ] {
            out.push_str(&format!("  voice {name}: port={port} model_bytes={}\n", model.len()));
        }
        out.push_str(&self.voice_terms_describe(cx));
        // How long the person's instructions are in the file, never the words: a dump is read by scripts and pasted into reports.
        out.push_str(&format!("  custom instructions: {} letters\n", config::instructions_of(&self.config.custom_instructions).chars().count()));
        out.push_str(&format!("  pane style: {}\n", self.config.pane_style.word()));
        out.push_str(&format!("  text contrast: {}\n", self.config.text_contrast.word()));
        out.push_str(&format!("  tint with theme: {}\n", if self.config.tint_with_theme { "on" } else { "off" }));
        out.push_str(&format!("  text smoothing: {}\n", self.config.font_smoothing.word()));
        out.push_str(&format!("  reduce motion: {}\n", self.config.reduce_motion.word()));
        out.push_str(&format!("  animation style: {}\n", self.config.animation_style.word()));
        out.push_str(&format!("  diff colours: {}\n", self.config.diff_colours.word()));
        out.push_str(&format!("  glass amount: {}\n", self.config.glass_amount.shown()));
        out.push_str(&format!("  interface font: {}\n", if self.config.ui_font.trim().is_empty() { "system" } else { self.config.ui_font.trim() }));
        out.push_str(&format!("  list buttons: {}\n", self.config.list_buttons.word()));
        out.push_str(&format!("  sound volume: {}\n", self.config.notifications.sound_volume.word()));
        let tones = crate::config::grid::STATES.map(|state| format!("{} {}", state.word(), self.config.notifications.tone_of(state).word()));
        out.push_str(&format!("  sound tones: {}\n", tones.join(", ")));
        out.push_str(&format!("  notice position: {}\n", self.config.notifications.position.word()));
        // The word that the file has, and where it is a scene's key that the list holds no entry for (its plugin is off) that the Thread draws the first entry instead.
        let setting = &self.config.thread_background;
        // Both are lines of a dump for the scripts (they end with a newline), so the words table does not take either for a text of the window.
        if crate::chat_ui::backdrops::find(setting.word()).is_some() {
            out.push_str(&format!("  thread background: {}\n", setting.word()));
        } else {
            out.push_str(&format!("  thread background: {} (not in the list)\n", setting.word()));
        }
        // What the window read of each scene that a plugin gives (b2698), in the order of the list: the data that the picture pass will draw from, told here so that a script can see it came from the folder.
        for entry in crate::chat_ui::backdrops::all() {
            if let crate::chat_ui::backdrops::Draw::Scene(scene) = &entry.draw {
                out.push_str(&format!("  thread scene: {}\n", scene.dump_line()));
            }
        }
        // The row of the steps (b2700): the step that the Thread follows by, and the steps the plugin of the chosen scene offers, on a line of their own, there while the row is.
        if let Some(line) = self.scene_follow_account() {
            out.push_str(&line);
        }
        if !self.expanded_advanced.is_empty() {
            let mut open: Vec<&str> = self.expanded_advanced.iter().copied().collect();
            open.sort_unstable();
            out.push_str(&format!("  advanced open: {}\n", open.join(", ")));
        }
        if !self.results_shown.is_empty() {
            let shown: Vec<String> =
                self.results_shown.iter().map(|(page, title, _)| format!("{}/{title}", page.name())).collect();
            out.push_str(&format!("  results: {} (the keyboard is on {})\n", shown.join("; "), self.cursor));
            let counts: Vec<String> = Page::ALL
                .iter()
                .zip(self.counts)
                .filter(|(_, count)| *count > 0)
                .map(|(page, count)| format!("{} {count}", page.name()))
                .collect();
            out.push_str(&format!("  counts: {}\n", counts.join(", ")));
        }
        if let Some(flash) = &self.flash {
            out.push_str(&format!("  lit: {} on {}\n", flash.title, flash.page.name()));
        }
        if self.page == Page::Projects {
            out.push_str(&self.projects_describe());
            out.push_str(&self.worktree_folder_describe());
            out.push_str(&self.show_ignored_describe());
            out.push_str(&self.branch_prefix_describe(cx));
            out.push_str(&self.merge_line_describe());
        }
        if !self.config.project_roots.is_empty() {
            out.push_str(&format!("  project roots: {}\n", self.config.project_roots.join(", ")));
        }
        if !self.config.project_roots.is_empty()
            && let Some(found) = &self.roots_found
        {
            let names: Vec<String> = found.iter().map(|project| self.config.project_label(project)).collect();
            out.push_str(&format!("  projects found: {}\n", names.join(", ")));
        }
        if let Some(note) = &self.root_note {
            out.push_str(&format!("  root note: {note}\n"));
        }
        for machine in &self.config.machines {
            match self.builds.get(machine.name.trim()) {
                Some(remote::Build::Same) => out.push_str(&format!("  build there: {}: same\n", machine.name)),
                Some(remote::Build::Other(id)) => out.push_str(&format!("  build there: {}: other {id}\n", machine.name)),
                Some(remote::Build::Older) => out.push_str(&format!("  build there: {}: older\n", machine.name)),
                None => {}
            }
        }
        if let Some(name) = self.agents_there.as_deref() {
            match self.there.get(name) {
                None | Some(There::Looking) => out.push_str(&format!("  agents there: {name}: looking\n")),
                Some(There::Unsaid(why)) => out.push_str(&format!("  agents there: {name}: unsaid: {why}\n")),
                Some(There::Mute { older }) => out.push_str(&format!("  agents there: {name}: {}\n", if *older { "older" } else { "mute" })),
                Some(There::Seen(entries)) => {
                    let list: Vec<String> = entries
                        .iter()
                        .map(|entry| {
                            let how = match &entry.standing {
                                welcome::Standing::Absent => "absent".to_string(),
                                welcome::Standing::Open => "not set up".to_string(),
                                welcome::Standing::Some(have, all) => format!("partly {have} of {all}"),
                                welcome::Standing::Untrusted => "untrusted".to_string(),
                                welcome::Standing::Old => "old".to_string(),
                                welcome::Standing::Done => "set up".to_string(),
                                welcome::Standing::Itself => "needs nothing".to_string(),
                                welcome::Standing::Trouble(problem) => format!("trouble {problem}"),
                            };
                            format!("{} {how}", entry.agent.title())
                        })
                        .collect();
                    out.push_str(&format!("  agents there: {name}: {}\n", list.join(", ")));
                }
            }
            if let Some((agent, lines, bad)) = self.there_said.get(name) {
                for line in lines {
                    out.push_str(&format!("  agents there said ({}{}): {line}\n", agent.title(), if *bad { ", trouble" } else { "" }));
                }
            }
        }
        out
    }

    /// The computers of the list, and how each one stands, for tests.
    fn describe_machines(&self) -> String {
        if self.config.machines.is_empty() {
            return "none".to_string();
        }
        self.config
            .machines
            .iter()
            .map(|machine| {
                let how = match self.standing.get(machine.name.trim()) {
                    None => "not asked".to_string(),
                    Some(Standing::Trying) => "asking".to_string(),
                    Some(Standing::Installing) => "installing".to_string(),
                    Some(Standing::Reached(None)) => "reached".to_string(),
                    Some(Standing::Reached(Some(put))) => format!("reached, cursio put at {put}"),
                    Some(Standing::Failed(why)) => format!(
                        "failed{}: {}",
                        if remote::is_missing(why) { " (cursio can be installed)" } else { "" },
                        why.lines().next().unwrap_or("")
                    ),
                };
                format!("{} = {} ({how}{})", machine.name, machine.host, if machine.watch { ", watched" } else { "" })
            })
            .collect::<Vec<_>>()
            .join("; ")
    }

    fn pick(&mut self, pick: Pick, cx: &mut Context<Self>) {
        self.problem = None;
        // A choice that is no Save of the form of an Automation leaves no Save to be put back where the write of another fails.
        if !matches!(pick, Pick::AddSchedule(_) | Pick::UpdateSchedule { .. } | Pick::UpdateScheduleFrom { .. }) {
            self.schedules.form.forget_unsaved();
        }
        // A look that is picked is kept by the window, which wears it: what was only tried is no more, so Escape does not come to take it off.
        if matches!(pick, Pick::Theme(_) | Pick::ThemeLight(_) | Pick::ThemeDark(_)) {
            self.tried_look = None;
        }
        // An agent that this pick puts on has its adapter put on this computer now, so that its first Thread does not wait for npm (`adapters::ahead`).
        let put_on = agents_page::switch_on::put_on_by(&pick, &self.config);
        self.put_adapters_on(put_on, cx);
        // A change of the page is another answer than the one that `Restore` of the Keyboard page waits for.
        self.keys_page.restore_asked = false;
        if self.recording.is_some() {
            self.stop_recording(cx);
        }
        // A look of the cursor's trail that is picked is seen at work at once: the cursor of the sample hops, in the look that was picked.
        if let Pick::CursorTrailStyle(style) = &pick {
            self.trail_demo.hop(crate::cursor_kit::clock(cx), *style);
            cx.notify();
        }
        // Where `This project` is chosen a setting that a project may say is the project's own, written in its table.
        if let Some(event) = self.project_event(&pick) {
            cx.emit(event);
            return;
        }
        // A word of `Animation style` also lets go of an older `reduce_motion = "on"`, which no row of the page turns off (`terminal_page::frees_motion`).
        let and_then = terminal_page::frees_motion(&pick, &self.config);
        cx.emit(SettingsEvent::Pick(pick));
        if let Some(pick) = and_then {
            cx.emit(SettingsEvent::Pick(pick));
        }
    }

    // ---- recording a shortcut ------------------------------------------------

    /// What the next keys pressed are to be, or not any more.
    fn record(&mut self, which: Shortcut, window: &mut Window, cx: &mut Context<Self>) {
        if self.recording == Some(which) {
            self.stop_recording(cx);
            return;
        }
        // One recording at a time: a command's key of the Keyboard page is left.
        self.keys_stop(cx);
        let begun = self.recording.is_none();
        self.recording = Some(which);
        self.refused = None;
        // The keys are for this panel: not for a field that is typed in.
        window.focus(&self.focus, cx);
        if begun {
            cx.emit(SettingsEvent::Recording(true));
        }
        cx.notify();
    }

    fn stop_recording(&mut self, cx: &mut Context<Self>) {
        if self.recording.take().is_some() {
            self.refused = None;
            cx.emit(SettingsEvent::Recording(false));
            cx.notify();
        }
    }

    /// What another shortcut that is set already is, when it is this one: by the name its row has.
    fn used_by(&self, which: Shortcut, spec: &str) -> Option<&'static str> {
        let asked = hotkey::parse(spec).ok()?;
        let config = &self.config;
        [
            (Shortcut::Window, config.hotkey.enabled, &config.hotkey.key),
            // A PC holds no key for talking and shows none (`mac_only::ABSENT`), so a key of dictation there is nobody's.
            (Shortcut::Dictation, config.voice.enabled && !mac_only::windows_here(), &config.voice.key),
            (Shortcut::Agents, !config.rail.key.trim().is_empty(), &config.rail.key),
            (Shortcut::Region, config.region.enabled, &config.region.key),
            (Shortcut::NextWaiting, !config.next_waiting.trim().is_empty(), &config.next_waiting),
            (Shortcut::QuickEntry, !config.quick_entry.key.trim().is_empty(), &config.quick_entry.key),
            // The system is asked for the key of the capture only while it is on, so only then is the key somebody's (`Shell::register_shortcuts`).
            (Shortcut::Capture, config.capture.enabled && !config.capture.key.trim().is_empty(), &config.capture.key),
            // The key of the Quick Terminal is the system's only while the panel is on, as the capture's is.
            (Shortcut::QuickTerminal, config.quick_terminal.enabled && !config.quick_terminal.key.trim().is_empty(), &config.quick_terminal.key),
        ]
        .into_iter()
        .find(|(other, on, key)| *other != which && *on && hotkey::parse(key).ok() == Some(asked))
        .map(|(other, ..)| shortcut_name(other))
    }

    /// A key was pressed while a shortcut is being recorded.
    fn record_key(&mut self, which: Shortcut, event: &KeyDownEvent, cx: &mut Context<Self>) {
        let stroke = &event.keystroke;
        let held = &stroke.modifiers;
        let bare = !held.control && !held.alt && !held.shift && !held.platform;
        match stroke.key.as_str() {
            "escape" if bare => self.stop_recording(cx),
            "backspace" | "delete" if bare => {
                self.stop_recording(cx);
                self.pick(Pick::Shortcut(which, None), cx);
            }
            key => match hotkey::spec_for_pressed(key, held.control, held.alt, held.shift, held.platform) {
                Err(why) => {
                    self.refused = Some(why);
                    cx.notify();
                }
                Ok(spec) => {
                    if let Some(other) = self.used_by(which, &spec) {
                        self.refused = Some(tr_f!("{other} uses that already", other = other));
                        cx.notify();
                        return;
                    }
                    self.stop_recording(cx);
                    self.pick(Pick::Shortcut(which, Some(spec)), cx);
                }
            },
        }
    }

    /// Adds what is typed in the field to the programs that are followed.
    fn add_program(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let typed = self.program.read(cx).text().trim().to_string();
        if typed.is_empty() {
            return;
        }
        if !agent_sense::teachable(&typed) {
            self.bad_name = true;
            cx.notify();
            return;
        }
        self.bad_name = false;
        self.program.update(cx, |field, cx| field.clear(window, cx));
        window.focus(&self.focus, cx);
        self.pick(Pick::Track(typed), cx);
    }

    /// Adds the name and what starts it to the programs of the palette.
    fn add_agent(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let name = self.agent_name.read(cx).text().trim().to_string();
        let command = self.agent_command.read(cx).text().trim().to_string();
        if name.is_empty() && command.is_empty() {
            return;
        }
        if name.is_empty() || command.is_empty() {
            self.agent_note = Some(tr!("A name, and what starts it: both are needed").to_string());
            cx.notify();
            return;
        }
        if self.config.agents.iter().any(|one| one.name.trim().eq_ignore_ascii_case(&name)) {
            self.agent_note = Some(tr!("There is one with that name already").to_string());
            cx.notify();
            return;
        }
        self.agent_note = None;
        for field in [&self.agent_name, &self.agent_command] {
            field.update(cx, |field, cx| field.clear(window, cx));
        }
        window.focus(&self.focus, cx);
        self.pick(Pick::AddAgent { name, command }, cx);
    }

    /// Adds what is typed in the fields to the other computers, and asks the computer at once whether it answers. Where ssh goes is
    /// the one thing that is needed: a name that was not given is made from it (`computers::machine_to_add`).
    fn add_machine(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // A computer that is being asked is not asked twice.
        if self.candidate_shown(cx).is_some_and(|one| one.phase == computers_check::Phase::Asking) {
            return;
        }
        let typed = self.machine_name.read(cx).text().trim().to_string();
        let host = self.machine_host.read(cx).text().trim().to_string();
        if typed.is_empty() && host.is_empty() {
            return;
        }
        let (name, host) = match computers::machine_to_add(&typed, &host, &self.config.machines) {
            Ok(one) => one,
            Err(refused) => {
                if refused.name_made {
                    // The name that was made from the address is the one that is taken, so it is put in the box of the name, selected and with the keyboard: the line under the box says "that name",
                    // and a box that stood empty named nothing the person could see or change.
                    let made = computers::name_from_host(&host);
                    self.computers.name_open = true;
                    self.machine_name.update(cx, |field, cx| {
                        field.clear(window, cx);
                        field.type_text(&made, window, cx);
                        field.select_all(window, cx);
                    });
                    let focus = self.machine_name.read(cx).focus.clone();
                    window.focus(&focus, cx);
                }
                self.machine_note = Some(refused.note);
                cx.notify();
                return;
            }
        };
        // The computer is asked before it is saved (`computers_check`): what was typed stays where it is until it answers.
        self.ask_before_adding(MachineConfig { name, host, command: None, ssh_args: Vec::new(), watch: false }, window, cx);
    }

    /// A name of the ssh config was pointed at: it is where ssh goes, and the name of the computer is made from it.
    fn suggest_machine(&mut self, alias: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.machine_name.update(cx, |field, cx| field.clear(window, cx));
        self.machine_host.update(cx, |field, cx| {
            field.clear(window, cx);
            field.type_text(alias, window, cx);
        });
        self.machine_note = None;
        cx.notify();
    }

    /// The computer is taken off the list, and what was known of it goes.
    fn forget_machine(&mut self, name: String, cx: &mut Context<Self>) {
        self.let_go_known(name.trim());
        self.computers.forget(name.trim());
        self.pick(Pick::ForgetMachine(name), cx);
    }

    fn machine_named(&self, name: &str) -> Option<MachineConfig> {
        self.config.machines.iter().find(|machine| machine.name.trim() == name).cloned()
    }

    fn asking(&self, name: &str) -> bool {
        matches!(self.standing.get(name), Some(Standing::Trying | Standing::Installing))
    }

    /// The Try button: does the computer answer?
    fn try_machine(&mut self, name: &str, cx: &mut Context<Self>) {
        if self.asking(name) {
            return;
        }
        if let Some(machine) = self.machine_named(name) {
            self.reach(machine, None, cx);
        }
    }

    /// The Install button: Cursio is copied to the computer, which is then
    /// asked again. A Windows computer has no `sh` to run the line of `remote::install`: it is put Cursio on by the door that asks and updates it in
    /// PowerShell (`update_machine`), which sends the program for Windows that the app carries in its `remote` folder.
    fn install_machine(&mut self, name: &str, cx: &mut Context<Self>) {
        if self.asking(name) {
            return;
        }
        let Some(machine) = self.machine_named(name) else { return };
        if crate::remote_update::is_windows_computer(&machine) {
            self.update_machine(name, false, cx);
            return;
        }
        let ticket = self.begin_install(&machine);
        cx.notify();
        cx.spawn(async move |this, cx| {
            let done = cx.background_executor().spawn(async move { remote::install(&machine) }).await;
            let _ = this.update(cx, |this, cx| this.installed(ticket, done, cx));
        })
        .detach();
    }

    /// Cursio is being put on `machine`: its line says so, and the errand has the number that what it comes to is brought back with (`installed`).
    fn begin_install(&mut self, machine: &MachineConfig) -> u64 {
        let name = machine.name.trim().to_string();
        let ticket = self.computers.checks.begin(computers_check::Errand::Install, &name, computers_check::Target::of(machine), None);
        self.standing.insert(name, Standing::Installing);
        ticket
    }

    /// What putting Cursio on a computer came to: the computer is asked again, or its line says why it was not done. It is taken only for the computer that the errand of `ticket` was sent to
    /// (`errand_landed`), and not for another host that has the name now: a computer that was taken off the list or pointed elsewhere while Cursio was being put on it is not told that it was, and is
    /// not asked again because of it.
    fn installed(&mut self, ticket: u64, done: Result<String, String>, cx: &mut Context<Self>) {
        let Some(machine) = self.errand_landed(ticket) else { return };
        let name = machine.name.trim().to_string();
        if self.standing.get(&name) != Some(&Standing::Installing) {
            return;
        }
        match done {
            Ok(put) => self.reach(machine, Some(put), cx),
            Err(why) => {
                self.standing.insert(name, Standing::Failed(why));
                cx.notify();
            }
        }
    }

    /// The Agents button: how the agents there stand is listed under the
    /// computer, or put away again.
    fn toggle_agents_there(&mut self, name: &str, cx: &mut Context<Self>) {
        if self.agents_there.as_deref() == Some(name) {
            self.agents_there = None;
            cx.notify();
            return;
        }
        self.agents_there = Some(name.to_string());
        self.look_there(name, cx);
    }

    /// Asks Cursio on the computer how each agent stands there (`cursio hooks
    /// look`, which changes nothing). An older Cursio does not know that, and
    /// is told to be brought up to date.
    fn look_there(&mut self, name: &str, cx: &mut Context<Self>) {
        let Some(machine) = self.machine_named(name) else { return };
        if self.there.get(name) == Some(&There::Looking) {
            return;
        }
        let ticket = self.begin_look(&machine);
        cx.notify();
        cx.spawn(async move |this, cx| {
            let told = cx
                .background_executor()
                .spawn(async move { remote::exec(&machine, &["hooks".to_string(), "look".to_string()], false) })
                .await;
            let now = there_after(told);
            let _ = this.update(cx, |this, cx| this.looked(ticket, now, cx));
        })
        .detach();
    }

    /// The agents of `machine` are being asked about: the list under it says so, and the errand has the number that what is said is brought back with (`looked`).
    fn begin_look(&mut self, machine: &MachineConfig) -> u64 {
        let name = machine.name.trim().to_string();
        let ticket = self.computers.checks.begin(computers_check::Errand::Look, &name, computers_check::Target::of(machine), None);
        self.there.insert(name, There::Looking);
        ticket
    }

    /// What a computer said of its agents. It is kept for the computer that the errand of `ticket` was sent to and for no other that has the name now: one that was taken off the list while it was
    /// asked, or pointed at another host, has nothing of what the old one said, and the one that is asked for itself is not shown what came from the other.
    fn looked(&mut self, ticket: u64, now: There, cx: &mut Context<Self>) {
        let Some(machine) = self.errand_landed(ticket) else { return };
        self.there.insert(machine.name.trim().to_string(), now);
        cx.notify();
    }

    /// Sets an agent up on the computer, or takes what was set up out: Cursio
    /// there does it to the settings of the agent, and says what it did. Only a
    /// click gets here. The computer is looked at again after.
    fn change_there(&mut self, name: &str, agent: welcome::Agent, take_out: bool, cx: &mut Context<Self>) {
        if self.there_busy.is_some() {
            return;
        }
        let Some(machine) = self.machine_named(name) else { return };
        let ticket = self.begin_change(&machine, agent);
        cx.notify();
        cx.spawn(async move |this, cx| {
            let verb = if take_out { "uninstall" } else { "install" };
            let told = cx
                .background_executor()
                .spawn(async move {
                    remote::exec(&machine, &["hooks".to_string(), verb.to_string(), agent.word().to_string()], false)
                })
                .await;
            let (lines, bad) = said_of_change(told);
            let _ = this.update(cx, |this, cx| {
                if let Some(name) = this.changed(ticket, agent, take_out, lines, bad) {
                    this.look_there(&name, cx);
                }
            });
        })
        .detach();
    }

    /// An agent is being set up on `machine`, or taken out: the agent shows as busy there, and the errand has the number that what Cursio there says is brought back with (`changed`).
    fn begin_change(&mut self, machine: &MachineConfig, agent: welcome::Agent) -> u64 {
        let name = machine.name.trim().to_string();
        let ticket = self.computers.checks.begin(computers_check::Errand::Change, &name, computers_check::Target::of(machine), None);
        self.there_busy = Some((name.clone(), agent));
        self.there_said.remove(&name);
        ticket
    }

    /// What Cursio on a computer said of setting an agent up there, or taking it out (`lines`, and whether it went `bad`). It is kept for the computer that the errand of `ticket` was sent to, and the
    /// computer that it names is given back, to be looked at again: how the agents stand now is what that computer says, not what was hoped. For another host that has the name now it is nothing, and
    /// nothing is asked of that host because of it. The agent is no longer busy once the errand has ended, but a mark that is another errand's is left (a computer that was let go has no mark: `let_go_known`).
    fn changed(&mut self, ticket: u64, agent: welcome::Agent, take_out: bool, mut lines: Vec<String>, bad: bool) -> Option<String> {
        let (name, asked) = self.computers.checks.take(ticket)?;
        if self.there_busy.as_ref().is_some_and(|(busy, _)| *busy == name) {
            self.there_busy = None;
        }
        computers_check::still_there(&name, &asked, &self.config.machines)?;
        // What could not be done comes first, over the lines that say why, as on this Mac's own page (`agents_page::setup_failed`).
        if bad {
            lines.insert(0, agents_page::setup_failed(agent, take_out, Some(name.as_str())));
        }
        self.there_said.insert(name.clone(), (agent, lines, bad));
        self.there.remove(&name);
        Some(name)
    }

    /// Has Claude Code's status line tell Cursio its limits, or stops that (`cursio hooks install|uninstall claude
    /// --usage`). It is a file of Claude Code's that is changed, so the window does not wait for it.
    fn change_limits(&mut self, on: bool, cx: &mut Context<Self>) {
        if self.limits_busy {
            return;
        }
        self.limits_busy = true;
        self.limits_said = None;
        // The switch is where it was asked to be at once; what it came to is read when it is done.
        self.claude_limits = on;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let (_, problem) = cx
                .background_executor()
                .spawn(async move { crate::install::usage_change(if on { "install" } else { "uninstall" }) })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.claude_limits = crate::install::usage_on();
                this.limits_busy = false;
                this.limits_said = problem;
                cx.notify();
            });
        })
        .detach();
    }

    /// Gives an agent Cursio's tools, as they are chosen above, or takes them
    /// away. The agent's own command may take a while: the window does not wait.
    fn change_tools(&mut self, agent: mcp_setup::Agent, remove: bool, cx: &mut Context<Self>) {
        if self.tools_busy.is_some() {
            return;
        }
        self.tools_busy = Some(agent);
        self.tools_said.retain(|(said_of, ..)| *said_of != agent);
        cx.notify();
        let serve = self.config.tools.set.options().words();
        cx.spawn(async move |this, cx| {
            let lines = cx
                .background_executor()
                .spawn(async move {
                    match std::env::current_exe() {
                        Ok(exe) => mcp_setup::change_one(agent, remove, false, false, &serve, &exe),
                        Err(error) => vec![mcp_setup::Line::failed(lost_program_words(&error))],
                    }
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.tools = read_tools();
                this.tools_busy = None;
                // What went wrong is told as it was; what went right in a few words, once the list that was read again says so.
                let after = this.tools.iter().find(|entry| entry.give() == Some(agent)).map(|entry| &entry.standing);
                let said = tools_page::tools_verdict(remove, &lines, after);
                // What was said is kept under the agent it is about, and is drawn under that agent's line and no other's: the chooser is where the person left it.
                this.tools_said.push((agent, said.0, said.1));
                cx.notify();
            });
        })
        .detach();
    }

    fn key_down(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        // A sheet that takes Cursio out (`leave.rs`) has every key while it is open: Escape puts it away where it may be, and the page behind it hears none.
        if self.leave_key(event, window, cx) || self.bring_in_key(event, window, cx) || self.transfer_key(event, window, cx) || self.thread_theme_key(event, window, cx) {
            cx.stop_propagation();
            return;
        }
        if event.keystroke.key == "escape" && self.cancel_number_pull(window, cx) {
            cx.stop_propagation();
            return;
        }
        // A look that the keys or the pointer only try on the window is put back first, and that Escape is all it does: the settings stay.
        if event.keystroke.key == "escape" && self.tried_look.is_some() {
            self.try_look(None, cx);
            cx.stop_propagation();
            return;
        }
        if let Some(which) = self.recording {
            self.record_key(which, event, cx);
            cx.stop_propagation();
            return;
        }
        let in_program = self.program.read(cx).focus.is_focused(window);
        let in_name = self.agent_name.read(cx).focus.is_focused(window);
        let in_command = self.agent_command.read(cx).focus.is_focused(window);
        let in_machine = self.machine_name.read(cx).focus.is_focused(window);
        let in_host = self.machine_host.read(cx).focus.is_focused(window);
        let in_search = self.search.read(cx).focus.is_focused(window);
        let in_history = self.history_file.read(cx).focus.is_focused(window);
        let in_terminal_command = self.terminal_command.read(cx).focus.is_focused(window);
        let in_this_mac_name = self.this_mac_name.read(cx).focus.is_focused(window);
        let in_worktree_commands = self.worktree_commands_has_keyboard(window, cx);
        let in_keys_filter = self.keys_filter.read(cx).focus.is_focused(window);
        let in_send_words = self.send_words.read(cx).focus.is_focused(window);
        let in_voice_terms = self.voice_terms.has_keyboard(window, cx);
        let in_instructions = self.in_custom_instructions(window, cx);
        let in_asks = self.in_ask_words(window, cx);
        let in_fallback = self.fallback.read(cx).focus.is_focused(window);
        let in_root = self.root_field.read(cx).focus.is_focused(window);
        let in_selection = self.selection.has_keyboard(window, cx);
        let in_fields = self.fields.has_keyboard(window, cx) || self.voice_models.has_keyboard(window, cx);
        #[cfg(target_os = "macos")]
        let in_fields = in_fields || self.voice_download.has_keyboard(window, cx);
        let in_library = self.library_has_keyboard(window, cx);
        let in_customize = self.customize_has_keyboard(window, cx);
        let in_catalogue = self.catalogue_has_keyboard(window, cx);
        let in_schedule = self.schedule_has_keyboard(window, cx);
        let in_field = in_program || in_name || in_command || in_machine || in_host || in_search || in_history || in_terminal_command || in_this_mac_name || in_worktree_commands || in_send_words || in_instructions || in_asks || in_root || in_fallback
            || in_keys_filter
            || in_voice_terms
            || in_selection
            || in_fields
            || in_library
            || in_customize
            || in_catalogue
            || in_schedule
            || self.computers.is_typing(window, cx);
        if event.keystroke.key == "escape" && self.result_menu.take().is_some() {
            cx.notify();
            cx.stop_propagation();
            return;
        }
        if self.computers_key(event, window, cx) {
            cx.stop_propagation();
            return;
        }
        let held = &event.keystroke.modifiers;
        let bare = !held.control && !held.alt && !held.shift && !held.platform;
        match event.keystroke.key.as_str() {
            "escape" => {
                if in_program && !self.program.read(cx).text().is_empty() {
                    self.bad_name = false;
                    self.program.update(cx, |field, cx| field.erase(window, cx));
                } else if in_name && !self.agent_name.read(cx).text().is_empty() {
                    self.agent_note = None;
                    self.agent_name.update(cx, |field, cx| field.erase(window, cx));
                } else if in_command && !self.agent_command.read(cx).text().is_empty() {
                    self.agent_note = None;
                    self.agent_command.update(cx, |field, cx| field.erase(window, cx));
                } else if in_machine && !self.machine_name.read(cx).text().is_empty() {
                    self.machine_note = None;
                    self.machine_name.update(cx, |field, cx| field.erase(window, cx));
                } else if in_host && !self.machine_host.read(cx).text().is_empty() {
                    self.machine_note = None;
                    self.machine_host.update(cx, |field, cx| field.erase(window, cx));
                } else if (in_host || in_machine) && self.computers.adding {
                    // An empty form is put away, as the form of an account is.
                    self.machine_form_close(window, cx);
                } else if in_root && !self.root_field.read(cx).text().is_empty() {
                    self.root_note = None;
                    self.root_field.update(cx, |field, cx| field.erase(window, cx));
                } else if in_keys_filter && !self.keys_filter.read(cx).text().is_empty() {
                    // The filter is emptied first: the whole list is back, and the keyboard stays in the box. An empty one is as the box of the search is: Escape is the settings' own.
                    self.keys_filter.update(cx, |field, cx| field.clear(window, cx));
                } else if escape_defocuses_field(in_history || in_terminal_command || in_this_mac_name || in_worktree_commands || in_send_words || in_voice_terms || in_instructions || in_asks, in_fallback || in_selection || in_fields) {
                    window.focus(&self.focus, cx);
                } else if in_library && self.library_escape(window, cx) {
                    // The field of the library's form was emptied.
                } else if in_schedule {
                    // The field of the schedule's form was emptied, or the form was put away: not the settings.
                    self.schedule_escape(window, cx);
                } else if in_catalogue && self.catalogue_escape(window, cx) {
                    // The field of the form of an agent of your own was emptied.
                } else if !self.search.read(cx).text().is_empty() {
                    // What was searched for goes first; the page that was
                    // open is back, and the keyboard with it.
                    self.search.update(cx, |field, cx| field.clear(window, cx));
                    window.focus(&self.focus, cx);
                } else if self.changed_escape(cx) {
                    // The tray of this visit's changes, or what an Undo said, was put away.
                } else if self.customize_escape(window, cx) {
                    // Something of the Customize page was put away: the words in its search, the menu of places, the form, the open row.
                } else {
                    // The window goes, unless the form of an Automation holds words that no Save has kept: that asks first.
                    self.schedule_way_out(true, cx);
                }
                cx.stop_propagation();
            }
            "enter" if in_program => {
                self.add_program(window, cx);
                cx.stop_propagation();
            }
            "enter" if in_history => {
                self.use_history_file(window, cx);
                cx.stop_propagation();
            }
            "enter" if in_terminal_command => {
                self.use_terminal_command(window, cx);
                cx.stop_propagation();
            }
            "enter" if in_this_mac_name => {
                self.use_this_mac_name(window, cx);
                cx.stop_propagation();
            }
            "enter" if in_worktree_commands => {
                self.worktree_commands_submit(window, cx);
                cx.stop_propagation();
            }
            "enter" if in_send_words => {
                self.use_send_words(window, cx);
                cx.stop_propagation();
            }
            "enter" if in_voice_terms => {
                // The search has no use for Return; the two fields of a line that is open keep what they say.
                if self.voice_terms.editing(window, cx) {
                    self.use_voice_term(window, cx);
                }
                cx.stop_propagation();
            }
            "enter" if in_fallback => {
                self.use_fallback(window, cx);
                cx.stop_propagation();
            }
            "enter" if in_selection => {
                self.use_selection(window, cx);
                cx.stop_propagation();
            }
            "enter" if in_fields => {
                self.fields_enter(window, cx);
                cx.stop_propagation();
            }
            "enter" if in_root => {
                self.add_root(window, cx);
                cx.stop_propagation();
            }
            "enter" if in_library => {
                self.library_add(window, cx);
                cx.stop_propagation();
            }
            "enter" if in_catalogue => {
                self.catalogue_submit(window, cx);
                cx.stop_propagation();
            }
            "enter" if in_schedule => {
                self.schedule_submit(window, cx);
                cx.stop_propagation();
            }
            // From the name to what starts it, and from there it is done.
            "enter" if in_name => {
                if self.agent_name.read(cx).text().trim().is_empty() {
                    self.agent_note = Some(tr!("A name, and what starts it: both are needed").to_string());
                    cx.notify();
                } else {
                    let focus = self.agent_command.read(cx).focus.clone();
                    window.focus(&focus, cx);
                }
                cx.stop_propagation();
            }
            "enter" if in_command => {
                self.add_agent(window, cx);
                cx.stop_propagation();
            }
            // The same for another computer, except that its name is not needed: it is made from where ssh goes (`computers::machine_to_add`),
            // so an empty name box is passed over and is never refused (it was, with "both are needed", which is false of the name). The name stands under the address and comes last, so where
            // the address is typed Return in it is the end of the form; where it is not, the keyboard goes to the address first.
            "enter" if in_machine => {
                if self.machine_host.read(cx).text().trim().is_empty() {
                    let focus = self.machine_host.read(cx).focus.clone();
                    window.focus(&focus, cx);
                } else {
                    self.add_machine(window, cx);
                }
                cx.stop_propagation();
            }
            "enter" if in_host => {
                self.add_machine(window, cx);
                cx.stop_propagation();
            }
            // The two fields of a form: Tab goes to the other, and Shift-Tab back. The box of a computer's name is there only where it is open: the address has no other to go to before then.
            "tab" if in_name || in_command || in_machine || (in_host && self.computers.name_open) => {
                let to = if in_name {
                    &self.agent_command
                } else if in_command {
                    &self.agent_name
                } else if in_machine {
                    &self.machine_host
                } else {
                    &self.machine_name
                };
                let focus = to.read(cx).focus.clone();
                window.focus(&focus, cx);
                cx.stop_propagation();
            }
            "tab" if in_library => {
                self.library_tab(held.shift, window, cx);
                cx.stop_propagation();
            }
            "tab" if in_catalogue => {
                self.catalogue_tab(held.shift, window, cx);
                cx.stop_propagation();
            }
            "tab" if in_schedule => {
                self.schedule_tab(held.shift, window, cx);
                cx.stop_propagation();
            }
            // What was found: the arrows move through it and Return goes to the row; with nothing found it has nothing to say.
            "enter" if in_search => {
                // A jump that a key made brings the keyboard to the row it lands on (`arrival.rs`).
                self.arrival.armed = true;
                self.open_result(self.cursor, window, cx);
                self.arrival.armed = false;
                cx.stop_propagation();
            }
            "down" | "up" if in_search && !self.results_shown.is_empty() => {
                self.move_result(&event.keystroke.key, event.is_held, cx);
                cx.stop_propagation();
            }
            // Back and Forward over the pages that were visited, as the keys of a browser's history are (`visits.rs`). Only the bare keys, and
            // not while a field has the keyboard: a field keeps its keys, except the search, which is where Back leaves a person who looks at results (these are no keys of a line of
            // text). In the main window these two keys are Previous and Next pane; this window has none of those, so nothing is taken from anyone.
            key if (!in_field || in_search) && visits::walk_of(crate::keymap::windows::windows_keys(), key, held).is_some() => {
                if let Some(walk) = visits::walk_of(crate::keymap::windows::windows_keys(), key, held) {
                    self.walk_by_key(walk, window, cx);
                }
                cx.stop_propagation();
            }
            // Looking for something: a slash, as in a browser, or Cmd-F (Ctrl-F on a PC).
            "/" if bare && !in_field => self.focus_search(window, cx),
            "f" if crate::keymap::windows::secondary(held) && !crate::keymap::windows::other_than_secondary(held) && !held.alt => self.focus_search(window, cx),
            // The pages, one after the other, with the arrows, while the window itself has the keyboard: a control that has it
            // (a switch, a row of choices) is not turned away from its page by them.
            "down" | "up" if bare && !in_field && self.focus.is_focused(window) && self.search.read(cx).text().is_empty() => {
                let open = self.pages_advanced || self.page.cluster() == calm::Cluster::Advanced;
                if let Some((to, opened)) = calm::walk(self.page, event.keystroke.key.as_str(), open, event.is_held) {
                    self.pages_advanced = opened || self.pages_advanced;
                    self.go(to, window, cx);
                }
                cx.stop_propagation();
            }
            _ => {}
        }
    }

    fn focus_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // The sheet of Customize draws none of the settings' own search: the keyboard goes to the page's, never to a field that is not on the
        // screen (it was lost there: a letter went nowhere and Escape no longer put the sheet away).
        let focus = if self.sheet { self.customize_search_focus(cx) } else { self.search.read(cx).focus.clone() };
        window.focus(&focus, cx);
        cx.notify();
        cx.stop_propagation();
    }

    // ---- the controls ------------------------------------------------------

    fn switch(&self, id: &'static str, on: bool, pick: fn(bool) -> Pick, cx: &mut Context<Self>) -> Switched {
        self.switch_for(id, id.to_string(), on, pick, cx)
    }

    /// A switch among many of its kind: what is named in the harness is `name`.
    fn switch_for(
        &self,
        id: impl Into<ElementId>,
        name: String,
        on: bool,
        pick: impl Fn(bool) -> Pick + 'static,
        cx: &mut Context<Self>,
    ) -> Switched {
        #[cfg(all(test, feature = "offscreen"))]
        {
            built(pick(true));
            built(pick(false));
            BUILT_SWITCHES.with(|switches| switches.borrow_mut().push((name.clone(), pick(true), pick(false), on)));
        }
        self.switched(id.into(), name, on, move |this: &mut Self, now: bool, cx: &mut Context<Self>| this.pick(pick(now), cx), cx)
    }

    /// The switch of Claude Code's limits: not a setting of Cursio's (it is not in the config), so it has its own
    /// listener instead of a `Pick`.
    fn limits_switch(&self, cx: &mut Context<Self>) -> Switched {
        let on = self.claude_limits;
        self.switched("claude-limits".into(), "claude-limits".to_string(), on, |this: &mut Self, now: bool, cx: &mut Context<Self>| this.change_limits(now, cx), cx)
    }

    /// The library's switch in its box: it glides to its other end by itself, takes the keyboard (Tab to it, Space flips it) and
    /// shows where the keyboard is. The box round it is a place of ours that holds the keyboard when the switch does (it is not a stop
    /// itself), so that a script can be told who has it. The box is `HIT` high, which the switch is not, so a press on its points above
    /// and below the switch flips it too; a press on the switch is the library's and is not heard a second time by the box or by the
    /// row. `change` is told what the switch is to be.
    fn switched(
        &self,
        id: ElementId,
        name: String,
        on: bool,
        change: impl Fn(&mut Self, bool, &mut Context<Self>) + 'static,
        cx: &mut Context<Self>,
    ) -> Switched {
        self.switched_inner(id, name, on, Rc::new(change), cx)
    }

    #[inline(never)]
    fn switched_inner(
        &self,
        id: ElementId,
        name: String,
        on: bool,
        change: Rc<dyn Fn(&mut Self, bool, &mut Context<Self>)>,
        cx: &mut Context<Self>,
    ) -> Switched {
        let stop = self.stop(&name, cx);
        let flip: Flip = {
            let change = change.clone();
            Rc::new(cx.listener(move |this, _: &ClickEvent, _, cx| {
                cx.stop_propagation();
                change(this, !on, cx);
            }))
        };
        let own = cx.listener(move |this, flipped: &bool, _, cx| {
            cx.stop_propagation();
            change(this, *flipped, cx);
        });
        let around = flip.clone();
        let el = named(
            // A flex box, so that the mark of its name (which is out of the flow) is at its start, and not after the switch.
            controls::hit_box(id.clone(), SWITCH)
                .track_focus(&stop)
                .cursor_pointer()
                .on_click(move |event: &ClickEvent, window, cx| around(event, window, cx))
                .child(Switch::new((id, "switch")).checked(on).on_click(own)),
            move || name.clone(),
        );
        Switched { el, flip }
    }

    /// Choices of which one is the one, as words in a pill.
    fn segments<T: Copy + PartialEq + 'static>(
        &self,
        id: &'static str,
        options: &[(&'static str, T)],
        current: T,
        pick: fn(T) -> Pick,
        cx: &mut Context<Self>,
    ) -> Div {
        let options = options.iter().map(|(label, value)| (SharedString::from(*label), *value)).collect();
        self.choices(id, options, current, pick, cx)
    }

    /// `segments` for words that are told in the language of the window: `options` has the English of each (a text that `tr_const!` keeps), and the word is shown as the table tells it and named by that
    /// English, as every name is (`probe::slug`). `source` finds the English of a word that is told, and none for a word that two English words are told by (`None` and `No` are one Russian word), which
    /// would be named by its place in the row in a Russian window and by its English in an English one: and a script presses by the name.
    fn segments_said<T: Copy + PartialEq + 'static>(
        &self,
        id: &'static str,
        options: &[(&'static str, T)],
        current: T,
        pick: fn(T) -> Pick,
        cx: &mut Context<Self>,
    ) -> Div {
        let english: Vec<&'static str> = options.iter().map(|(label, _)| *label).collect();
        let options = options.iter().map(|(label, value)| (SharedString::from(tr!(*label)), *value)).collect();
        self.choices_tipped(id, options, current, pick, None, &[], &english, cx)
    }

    /// `segments_said` for a track whose words are not the ones its names were made of: each option has the English that the window says, the English that names it (`ID-NAME`, which does not change
    /// when a word does) and its value.
    fn segments_said_as<T: Copy + PartialEq + 'static>(
        &self,
        id: &'static str,
        options: &[(&'static str, &'static str, T)],
        current: T,
        pick: fn(T) -> Pick,
        cx: &mut Context<Self>,
    ) -> Div {
        let named: Vec<&'static str> = options.iter().map(|(_, name, _)| *name).collect();
        let options = options.iter().map(|(label, _, value)| (SharedString::from(tr!(*label)), *value)).collect();
        self.choices_tipped(id, options, current, pick, None, &[], &named, cx)
    }

    /// `segments`, and `tips` say what a word of the track tells when it is rested on: the place of the word and the one line (`widgets::tip`).
    fn segments_tipped<T: Copy + PartialEq + 'static>(
        &self,
        id: &'static str,
        options: &[(&'static str, T)],
        current: T,
        pick: fn(T) -> Pick,
        tips: &[(usize, &'static str)],
        cx: &mut Context<Self>,
    ) -> Div {
        let options = options.iter().map(|(label, value)| (SharedString::from(*label), *value)).collect();
        self.choices_tipped(id, options, current, pick, None, tips, &[], cx)
    }

    /// The same, for choices that are not known beforehand.
    fn choices<T: Clone + PartialEq + 'static>(
        &self,
        id: &'static str,
        options: Vec<(SharedString, T)>,
        current: T,
        pick: fn(T) -> Pick,
        cx: &mut Context<Self>,
    ) -> Div {
        self.choices_led(id, options, current, pick, None, cx)
    }

    /// `choices` with a box before each word of the list and on the chip for the word that is chosen: `lead` says what stands in the box of the word at an index (`controls::Select::leading`), which is the
    /// preview of a scene (`scene_rows.rs`). Only a list has room for it, so a choice of fewer than `controls::SELECT_FROM` words is a track and has no boxes.
    fn choices_led<T: Clone + PartialEq + 'static>(
        &self,
        id: &'static str,
        options: Vec<(SharedString, T)>,
        current: T,
        pick: fn(T) -> Pick,
        lead: Option<Rc<dyn Fn(usize) -> AnyElement>>,
        cx: &mut Context<Self>,
    ) -> Div {
        self.choices_tipped(id, options, current, pick, lead, &[], &[], cx)
    }

    /// `choices_led`, and `tips` say what a word of a track tells when it is rested on (the place of the word and the one line). A list has no tips: its words are rows. `english` has the English that
    /// each word of a track is named by, where the caller knows it (`segments_said`): none, and the name is made of the word as it stands (`i18n::source`).
    #[allow(clippy::too_many_arguments)]
    fn choices_tipped<T: Clone + PartialEq + 'static>(
        &self,
        id: &'static str,
        options: Vec<(SharedString, T)>,
        current: T,
        pick: fn(T) -> Pick,
        lead: Option<Rc<dyn Fn(usize) -> AnyElement>>,
        tips: &[(usize, &'static str)],
        english: &[&str],
        cx: &mut Context<Self>,
    ) -> Div {
        // The library's row of choices: the chosen one is raised, and the raising glides
        // from one to the next.
        let chosen = options.iter().position(|(_, value)| *value == current);
        let values: Vec<T> = options.iter().map(|(_, value)| value.clone()).collect();
        // The small Reset of a row that is not at its default (b3476); a choice of On and Off is a switch drawn as words, and a switch is its own way back.
        let reset = if chosen.is_none() || (&current as &dyn Any).is::<bool>() || NO_RESET.contains(&id) || id.starts_with(small_job_model::ID) { None } else { row_reset::of_choice(&values, &current, pick) };
        #[cfg(all(test, feature = "offscreen"))]
        {
            values.iter().for_each(|value| built(pick(value.clone())));
            // A choice of On and Off is a switch drawn as words: it is held to the table of switches as a switch is.
            let (mut on, mut off) = (None, None);
            for value in &values {
                match (value as &dyn Any).downcast_ref::<bool>() {
                    Some(true) => on = Some(pick(value.clone())),
                    Some(false) => off = Some(pick(value.clone())),
                    None => {}
                }
            }
            if let (Some(on), Some(off)) = (on, off) {
                let drawn = (&current as &dyn Any).downcast_ref::<bool>().copied().unwrap_or_default();
                BUILT_SWITCHES.with(|switches| switches.borrow_mut().push((id.to_string(), on, off, drawn)));
            }
        }
        let labels = options.into_iter().map(|(label, _)| label).collect();
        let pick = Rc::new(move |at: usize| values.get(at).map(|value| pick(value.clone())));
        self.choice_control(id, labels, chosen, pick, reset, lead, tips, english, cx)
    }

    // Only the conversion of an index to a Pick depends on the setting's value type.
    #[allow(clippy::too_many_arguments)]
    #[inline(never)]
    fn choice_control(
        &self,
        id: &'static str,
        labels: Vec<SharedString>,
        chosen: Option<usize>,
        pick: Rc<dyn Fn(usize) -> Option<Pick>>,
        reset: Option<Pick>,
        lead: Option<Rc<dyn Fn(usize) -> AnyElement>>,
        tips: &[(usize, &'static str)],
        english: &[&str],
        cx: &mut Context<Self>,
    ) -> Div {
        // What the choice is drawn with is told by how many words it has and how wide they are (`controls::choice_shape`): a track for up to three short ones, else a chip and a list under it
        // (`controls::select`), so that the row keeps the pitch of its sentence. The words of the list keep the names they had in the track (`ID-WORD`).
        let listed = controls::choice_shape::shape_for(cx, controls::choice_shape::Asks::Value, &labels) == controls::choice_shape::Shape::Select || LISTED_THREES.contains(&id);
        #[cfg(all(test, feature = "offscreen"))]
        {
            BUILT_CHOICES.with(|built| built.borrow_mut().push((id.to_string(), labels.len(), listed)));
            BUILT_LABELS.with(|built| built.borrow_mut().push((id.to_string(), labels.iter().map(|label| label.to_string()).collect())));
            // A list has no tips (its words are rows), so only a track's are told.
            if !listed {
                BUILT_TIPS.with(|built| built.borrow_mut().extend(tips.iter().map(|(_, words)| (id.to_string(), *words))));
            }
        }
        // A click on a listed or segmented choice records the same pair of labels.
        let this = cx.entity();
        let shown = labels.clone();
        let clicked = pick.clone();
        let on_pick = move |at: usize, _: &mut Window, cx: &mut gpui_kit::App| {
            if let Some(pick) = clicked(at) {
                let said = (chosen.and_then(|was| shown.get(was).cloned()), shown.get(at).cloned());
                this.update(cx, |this, cx| match said {
                    (was, Some(now)) => this.pick_said(pick, was, now, cx),
                    (_, None) => this.pick(pick, cx),
                });
            }
        };
        if listed {
            let select = controls::select(id, labels, chosen, self.theme, on_pick).within(self.scroll.bounds()).stop(self.stop(id, cx));
            let select = match lead {
                Some(lead) => select.leading(move |at| lead(at)),
                None => select,
            };
            return self.with_reset(id, div().flex_none().child(select), reset, cx);
        }
        let theme = self.theme;
        let words: Vec<controls::Word> = labels
            .iter()
            .cloned()
            .enumerate()
            .map(|(ix, label)| {
                // The name is made of the English of the label: in a Russian window the word is another, and a word with no Latin letters has none for a name (`i18n::source`).
                let named: &str = match english.get(ix) {
                    Some(english) => english,
                    None => crate::i18n::source(&label),
                };
                let slug = probe::slug(named, || ix.to_string());
                // A word that has a tip tells it when it is rested on.
                controls::Word { label, probe: format!("{id}-{slug}"), tip: tips.iter().find(|(at, _)| *at == ix).map(|(_, words)| *words) }
            })
            .collect();
        // One stop of the Tab key for the whole row: the arrows choose inside it.
        let bar = controls::words_track(id, words, chosen, theme, on_pick);
        let track = div().flex_none().child(self.stop_of(
            id,
            Form::Control.corner(),
            move |this, event, _, cx| {
                let Some(to) = keys::choice_key(event.keystroke.key.as_str(), chosen.unwrap_or(0), labels.len(), event.is_held) else {
                    return false;
                };
                if let Some(asked) = (Some(to) != chosen).then(|| pick(to)).flatten() {
                    match labels.get(to).cloned() {
                        Some(now) => this.pick_said(asked, chosen.and_then(|was| labels.get(was).cloned()), now, cx),
                        None => this.pick(asked, cx),
                    }
                }
                true
            },
            bar,
            cx,
        ));
        self.with_reset(id, track, reset, cx)
    }

    /// A number that goes up and down by a step. `now` is the pick that would write the number that is shown (none for a number that is not one key's own): the small Reset of the row is
    /// there while that is not the default (b3476).
    fn stepper(
        &self,
        id: &'static str,
        shown: String,
        now: Option<Pick>,
        down: Option<Pick>,
        up: Option<Pick>,
        cx: &mut Context<Self>,
    ) -> Div {
        self.stepper_walk(id, shown, now, down, up, None, cx)
    }

    /// `stepper`, and its number can be pressed and pulled sideways when the row says how it walks (`number_drag.rs`): it needs `now`, which Escape puts back.
    #[allow(clippy::too_many_arguments)]
    fn stepper_walk(
        &self,
        id: &'static str,
        shown: String,
        now: Option<Pick>,
        down: Option<Pick>,
        up: Option<Pick>,
        walk: Option<number_drag::Walk>,
        cx: &mut Context<Self>,
    ) -> Div {
        #[cfg(all(test, feature = "offscreen"))]
        down.iter().chain(up.iter()).for_each(|pick| built(pick.clone()));
        let reset = now.as_ref().and_then(row_reset::of_number);
        let theme = self.theme;
        let button = |which: usize, icon: &'static str, pick: Option<Pick>, cx: &mut Context<Self>| {
            named(
                controls::icon_button((id, which), icon, theme).on(Tone::Card)
                    .disabled(pick.is_none())
                    .when_some(pick, |button, pick| {
                        button.on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.pick(pick.clone(), cx)))
                    }),
                move || format!("{id}-{}", if which == 0 { "down" } else { "up" }),
            )
        };
        let number = div()
            .w(px(54.0))
            .flex()
            .justify_center()
            .text_size(px(13.0))
            .font_weight(crate::theme::medium())
            .text_color(theme.text)
            .child(SharedString::from(shown));
        let number = match walk.zip(now.clone()) {
            Some((walk, before)) => self.pullable(id, number, walk, before, cx).into_any_element(),
            None => number.into_any_element(),
        };
        // One stop of the Tab key for the whole stepper: the arrows go up and down inside it.
        let (down_key, up_key) = (down.clone(), up.clone());
        let inner = div()
            .flex_none()
            .flex()
            .items_center()
            .gap(px(controls::XS))
            .child(button(0, assets::MINUS, down, cx))
            .child(number)
            .child(button(1, assets::PLUS, up, cx));
        let stepper = div().flex_none().child(self.stop_of(
            id,
            Form::Control.corner(),
            move |this, event, _, cx| {
                let Some(goes_up) = keys::step_key(event.keystroke.key.as_str()) else { return false };
                if let Some(pick) = if goes_up { up_key.clone() } else { down_key.clone() } {
                    this.pick(pick, cx);
                }
                true
            },
            inner,
            cx,
        ));
        self.with_reset(id, stepper, reset, cx)
    }

    /// A setting: its name, what it does in words that can be read, and the control that changes it. The words are in the quiet ink, so they are said when the name is rested on
    /// (`Row::tipped`) and never drawn under it: the row is one line, and a search still lists it by them and by `words`. Pass none (`""`) where the name says it all.
    fn row(&self, title: &'static str, detail: &'static str, words: &'static str, control: impl IntoElement + 'static) -> Item {
        let told = (!detail.is_empty()).then(|| (SharedString::from(detail), self.theme.text_dim));
        self.row_told(title, told, words, control)
    }

    /// A row whose words under the title may be of another colour, and not
    /// known beforehand. Words in the quiet ink say what the row does and are tipped (`Row::tipped`); words in any other ink (a fault, a state, the keys being typed) are drawn.
    fn row_told(
        &self,
        title: &'static str,
        detail: Option<(SharedString, Hsla)>,
        _words: &'static str,
        control: impl IntoElement + 'static,
    ) -> Item {
        // A switch is told by its type: its row is pressed anywhere to flip it, as the row of a checkbox is.
        let flip = (&control as &dyn Any).downcast_ref::<Switched>().map(|switched| switched.flip.clone());
        self.row_control(title, detail, _words, control.into_any_element(), flip)
    }

    #[inline(never)]
    fn row_control(&self, title: &'static str, detail: Option<(SharedString, Hsla)>, _words: &'static str, control: AnyElement, flip: Option<Flip>) -> Item {
        let tipped = detail.as_ref().is_some_and(|(_, color)| *color == self.theme.text_dim);
        Item::Row(Row {
            title,
            detail,
            #[cfg(test)]
            words: _words,
            control,
            fit: RowFit::Line,
            flip,
            differs: project_scope::Differs::Never,
            pointed: None,
            detail_name: None,
            words_least: None,
            #[cfg(test)]
            searched: true,
            tipped,
            calm: false,
            room: 0.0,
        })
    }

    /// A row whose control is taller than a line: cards with a picture on each. Its words are in the middle of it.
    fn row_tall(&self, title: &'static str, detail: &'static str, words: &'static str, control: impl IntoElement + 'static) -> Item {
        let told = (!detail.is_empty()).then(|| (SharedString::from(detail), self.theme.text_dim));
        match self.row_told(title, told, words, control) {
            Item::Row(row) => Item::Row(Row { fit: RowFit::Tall, ..row }),
            other => other,
        }
    }

    /// The row of a setting that only a Mac can keep (`mac_only`): as it always was where the system is a Mac or Linux, and on Windows the same
    /// row (its title, the words under it, what the search is matched against) with one quiet line where the control stood. The control is made
    /// only where it is shown, so that a control that is not there leaves nothing of the Tab key behind it.
    fn row_mac_only<C: IntoElement + 'static>(
        &self,
        which: mac_only::MacOnly,
        detail: Option<(SharedString, Hsla)>,
        words: &'static str,
        control: impl FnOnce() -> C,
    ) -> Item {
        match which.line(mac_only::windows_here()) {
            Some(line) => self.row_told(which.title(), detail, words, self.quiet_line(which, line)),
            None => self.row_told(which.title(), detail, words, control()),
        }
    }

    /// What stands where the control of a setting that only a Mac keeps would: one line in the ink of the notes under a row, named for a script
    /// that looks at the window by the setting it is the line of. The line is no control and nothing presses it, but it stands where the control of
    /// its row would, so it has the box of one (`controls::HIT` high, its words in the middle): the row is as tall as it is with the control, and the
    /// box is held to the rule of 24 points like every named box of the page, which a line of 19.5 points was not.
    fn quiet_line(&self, which: mac_only::MacOnly, line: &'static str) -> AnyElement {
        let words = div().flex_none().h(px(controls::HIT)).flex().items_center().text_size(px(12.0)).text_color(self.theme.text_dim).child(line);
        named(words, move || format!("not-on-windows-{}", which.word())).into_any_element()
    }

    /// The wash that says which row a search went to: the tone of what is pressed on the page, which fades away where motion is
    /// wanted and stays while the row is lit where it is not. `bleed` is how far it goes beyond what it is behind, and `corner`
    /// how round its corners are.
    fn wash(&self, bleed: f32, corner: crate::design::Corner) -> AnyElement {
        let epoch = self.flash.as_ref().map_or(self.flash_epoch, |flash| flash.epoch);
        let tone = design::pressed(&self.theme, Tone::Raised);
        let wash = div().absolute().top(px(-bleed)).bottom(px(-bleed)).left(px(-bleed)).right(px(-bleed)).rounded_by(corner).bg(tone);
        let wash = wash.children(self.lit_mark(bleed));
        widgets::eased(widgets::moves(), wash, ("settings-flash", epoch), FLASH, move |wash: Div, done| {
            wash.bg(design::fade(tone, widgets::Motion::clear(done, FLASH, widgets::Motion::FAST, widgets::Motion::SLOW)))
        })
        .into_any_element()
    }

    /// Whether the search went to this row or block a moment ago, so that it is lit (and the page is scrolled to what holds it,
    /// once: `at` is where that is laid out).
    fn lit_at(&self, title: &'static str, at: usize) -> bool {
        if self.library_bring(title, at) {
            return false;
        }
        let Some(flash) = self.flash.as_ref().filter(|flash| flash.page == self.page && flash.title == title) else { return false };
        if flash.scrolled.get() < SCROLLS {
            self.flash_at.set(Some(at));
        }
        true
    }

    /// One setting, laid out as a row of its group: its name and what it does at the left, its control at the right.
    fn row_line(&self, row: Row, lit: bool) -> AnyElement {
        // A row of the calm shape (`calm.rs`) is drawn there: one line of words and one control, the same wherever a page puts it.
        if row.calm {
            return self.calm_line(row, lit);
        }
        let theme = self.theme;
        // With words under the title the control stands on the title's line, whatever the words come to;
        // with none, or when the control is a tall one, it is the middle of the row.
        let told = row.detail.is_some() && !row.tipped && row.fit == RowFit::Line;
        // A row whose words are tipped says them when its title is rested on, and draws nothing under it.
        let tip_words = if row.tipped { row.detail.as_ref().map(|(detail, _)| detail.to_string()) } else { None };
        let tall = row.fit == RowFit::Tall;
        // The words keep their room in a narrow window and in the column beside the list of agents: the control goes under them there when it would leave them less.
        let wrap = self.rows_wrap.get() || self.rows_in_column.get();
        let words_least = row.words_least.unwrap_or(ROW_WORDS_LEAST);
        let (title, flip, pointed, detail_name) = (row.title, row.flip.clone(), row.pointed.clone(), row.detail_name);
        // Where `This project` is chosen: the row of a setting that no project may say is dimmed and says so, and the row of one that the
        // project says itself carries the mark that takes it away (`project_scope`). Everywhere else the row is drawn as it always was.
        let (dim, mark) = match row.differs {
            project_scope::Differs::Never => (self.in_project(), None),
            project_scope::Differs::May => (false, None),
            project_scope::Differs::Does(mark) => (false, Some(mark)),
        };
        // The words of a dimmed row are drawn in the inks of `project_scope::dimmed`, each at its own part of the ink, and the control is faded.
        let look = dim.then(|| project_scope::dimmed(&theme, row.detail.as_ref().map_or(theme.text_dim, |(_, color)| *color)));
        let line = div()
            .w_full()
            .flex_none()
            .relative()
            .when(lit, |line| line.child(self.wash(0.0, Form::Control.corner())))
            .min_h(px(crate::scale::row_height(crate::scale::Row::Setting)))
            .px(px(controls::MD))
            .py(px(if row.fit == RowFit::Tall { controls::MD } else { crate::scale::row_pad(crate::scale::Row::Setting) }))
            .flex()
            .when(told, |line| line.items_start())
            .when(!told, |line| line.items_center())
            .gap(px(controls::XL))
            // In a narrow window the control goes under the words when it would leave them less than they need.
            .when(wrap, |line| line.flex_wrap().gap_y(px(controls::SM)))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .when(wrap, |words| words.min_w(px(words_least)))
                    .flex()
                    .flex_col()
                    .gap(px(2.0))
                    .child({
                        let title_box = named(
                            div()
                                .text_size(px(controls::SETTING_TITLE))
                                .line_height(px(TITLE_LINE))
                                .font_weight(crate::theme::medium())
                                .text_color(look.map_or(theme.text, |look| look.title.0))
                                .when_some(look.filter(|look| look.title.1 < 1.0), |title, look| title.opacity(look.title.1))
                                .child(row.title),
                            // The title's own box, for the scripts that read what a page's type comes to: `settings-row-NAME`. The name is made of the English of the title: in a Russian window the
                            // title is another word, and a word with no Latin letters has no name (`i18n::source`).
                            || format!("settings-row-{}", probe::slug(crate::i18n::source(row.title), || "row".to_string())),
                        );
                        let title_box = match tip_words {
                            Some(words) => title_box
                                .id(SharedString::from(format!("settings-tip-{title}")))
                                .tooltip(widgets::tip_of(words, None, theme))
                                .into_any_element(),
                            None => title_box.into_any_element(),
                        };
                        // A row with something to say beside its title has a line for both; any other keeps the title as the column's own.
                        if dim || mark.is_some() {
                            div()
                                .flex()
                                .flex_wrap()
                                .items_center()
                                .gap_x(px(controls::SM))
                                .child(title_box)
                                .when(dim, |head| {
                                    head.child(named(
                                        div()
                                            .text_size(px(11.5))
                                            .text_color(look.map_or(theme.text_faint, |look| look.note.0))
                                            .when_some(look.filter(|look| look.note.1 < 1.0), |note, look| note.opacity(look.note.1))
                                            .child(tr!(project_scope::SAME_FOR_EVERY_PROJECT)),
                                        move || format!("settings-same-{}", probe::slug(crate::i18n::source(title), || "row".to_string())),
                                    ))
                                })
                                .children(mark)
                                .into_any_element()
                        } else {
                            title_box.into_any_element()
                        }
                    })
                    .when_some(row.detail.filter(|_| !row.tipped), |column, (detail, color)| {
                        let words = div()
                            .text_size(px(12.0))
                            .line_height(px(DETAIL_LINE))
                            .text_color(look.map_or(color, |look| look.detail.0))
                            .when_some(look.filter(|look| look.detail.1 < 1.0), |words, look| words.opacity(look.detail.1))
                            .child(detail);
                        // A row may name the box of its words, for the test or script that looks for that one line (`Row::detail_name`).
                        match detail_name {
                            Some(name) => column.child(named(words, move || name.to_string())),
                            None => column.child(words),
                        }
                    }),
            )
            .child(
                div()
                    .flex_none()
                    // A tall control (the pictures of the theme and of the tabs) is never wider than the line it is on: its own track wraps
                    // (`controls::picture_track`) where its pictures do not all fit side by side.
                    .when(tall, |control| control.max_w_full().min_w_0())
                    .flex()
                    .items_center()
                    .when(told, |control| control.h(px(TITLE_LINE)))
                    .when_some(look, |control, look| control.opacity(look.control))
                    .child(row.control)
                    // The control's own box, for the tests of the kit's row rule (`window_tests/row_kit.rs`): only a row of one line, the rest
                    // (a picture tile, chips that wrap) is not of that kind, and only while such a test asks (`probing_controls`).
                    .when(row.fit == RowFit::Line && probing_controls(), |control| {
                        named(control, move || format!("settings-control-{}", probe::slug(crate::i18n::source(title), || "row".to_string())))
                    }),
            );
        // The row of a switch is the switch's to the last point: a press on the words flips it too, and the pointer says so.
        match flip {
            Some(flip) => line
                .id(SharedString::from(format!("settings-row-{title}")))
                .cursor_pointer()
                .on_click(move |event: &ClickEvent, window, cx| flip(event, window, cx))
                .into_any_element(),
            None => match pointed {
                // A row that is told when the pointer is on it needs an id to be hovered at all; the keys page draws its `+` by it.
                Some(pointed) => line
                    .id(SharedString::from(format!("settings-pointed-{title}")))
                    .on_hover(move |on: &bool, window, cx| pointed(*on, window, cx))
                    .into_any_element(),
                None => line.into_any_element(),
            },
        }
    }

    /// The rows of a group, in the order they are said, with nothing between one and the next but the room a row has of its own.
    /// `lit_in` is where the page is to be scrolled to if the search went to one of them. `listed` is for a card that is a list of its own to a reader (`reader::item`), whose rows are
    /// its items; the fold of an agent's page is not one.
    fn fill_card(&self, card: Div, items: Vec<Item>, lit_in: usize, listed: bool) -> Div {
        let mut card = card;
        // What a reader counts in the list: the rows and the blocks that this card lays out (a setting that a block draws inside itself has no place of its own).
        let of = if listed && self.stops.reading.get() { items.iter().filter(|item| matches!(item, Item::Row(_) | Item::Pointer(_) | Item::Block { .. })).count() } else { 0 };
        // How many things the card has so far: the calm rows are cut from the one above by a line of 1 point.
        let mut placed = 0usize;
        for item in items {
            let piece = match item {
                Item::Row(row) => {
                    let lit = self.lit_at(row.title, lit_in);
                    let calm = row.calm;
                    let title = row.title;
                    // The row that a key took the keyboard to stands in the box that has it (`arrival.rs`); every other row is as it was.
                    let line = self.anchored(self.page, title, self.row_line(row, lit));
                    if calm && placed > 0 {
                        div().w_full().flex_none().relative().child(calm::rule(&self.theme)).child(line).into_any_element()
                    } else {
                        line
                    }
                }
                // A pointer is no setting: where `This project` is chosen it is not dimmed as the rows of the settings it does not point to are.
                Item::Pointer(row) => self.row_line(Row { differs: project_scope::Differs::May, ..row }, false).into_any_element(),
                // A form or a list inside a group has the room of a row over it and under it. Its wells and its words are laid
                // out as the rows' are: a well's edge is where a lit row's is, and the words in it are where a row's words are.
                Item::Block { label, body, .. } => {
                    let lit = self.lit_at(label, lit_in);
                    div()
                        .w_full()
                        .flex_none()
                        .relative()
                        .py(px(controls::MD))
                        .when(lit, |block| block.child(self.wash(0.0, Form::Control.corner())))
                        .child(body)
                        .into_any_element()
                }
                // A setting that a block of the fold draws inside itself: nothing stands for it here, and a search that went to it takes the page to the fold, where the block lights the setting.
                Item::Within { title, .. } => {
                    self.lit_at(title, lit_in);
                    continue;
                }
                _ => continue,
            };
            let piece = if of > 0 { reader::item(piece, SharedString::from(format!("settings-item-{lit_in}-{placed}")), placed, of) } else { piece };
            placed += 1;
            card = card.child(piece);
        }
        card
    }

    /// A card that is a block of its own as the page lays it out: `room` over it, and where a search went to it, lit round the card's own corners. `at` is its place among the things laid out.
    fn laid_card(&self, label: &'static str, body: AnyElement, room: f32, at: usize) -> AnyElement {
        let lit = self.lit_at(label, at);
        div()
            .w_full()
            .flex_none()
            .relative()
            .mt(px(room))
            .when(lit, |block| block.child(self.wash(controls::SM, Form::Panel.around(controls::SM))))
            .child(body)
            .into_any_element()
    }

    /// What is on a page, as it is laid out: the rows that follow one another are one group and a card (`controls::settings_card`),
    /// a heading is a word over the group that follows it, and a block stands as it is made (a block that is a card, a list or a
    /// form is not wrapped in a second one), while a group of advanced settings is a card of its own. Between one thing and the
    /// next there is the room `room_over` gives.
    fn lay_out(&self, items: Vec<Item>) -> Vec<AnyElement> {
        let theme = self.theme;
        let mut laid: Vec<AnyElement> = Vec::new();
        let mut last = Laid::Nothing;
        // How many cards of rows the page has so far: each is known to the scripts as `settings-card-N`.
        let mut cards = 0;
        // The rows of the group that is being filled.
        let mut rows: Vec<Item> = Vec::new();
        // What a reader is given beside the page (`reader.rs`), while one reads: the words of the last heading, and the place after it, name the list that stands there.
        let reading = self.stops.reading.get();
        let mut group = "";
        let mut heading_at = usize::MAX;
        let mut items = items.into_iter().peekable();
        loop {
            let next = items.next();
            // A group is closed by whatever is not a row: it is laid out when it is known to be whole.
            if !matches!(next, Some(Item::Row(_) | Item::Pointer(_))) && !rows.is_empty() {
                let at = laid.len();
                let card = controls::settings_card(&theme).mt(px(room_over(last, Laid::Card)));
                let card = self.fill_card(card, std::mem::take(&mut rows), at, true);
                let card = named(card, || format!("settings-card-{cards}")).into_any_element();
                // The words over the card name it; a card that something stands between them and is not named by them.
                let name = if heading_at == at { group } else { "" };
                laid.push(if reading { reader::list(card, SharedString::from(format!("settings-list-{cards}")), name) } else { card });
                cards += 1;
                last = Laid::Card;
            }
            let Some(item) = next else { break };
            match item {
                Item::Row(_) | Item::Pointer(_) => rows.push(item),
                // The card that was being filled is closed already, and the next row opens one.
                Item::Break => {}
                Item::Heading(title) => {
                    let about = match items.peek() {
                        Some(Item::About(about)) => {
                            let about = *about;
                            items.next();
                            about
                        }
                        _ => "",
                    };
                    // The name of a section is one drawing on every page: small, quiet, outside its card, with the line of what the section is for under it where the page has one.
                    let words = rhythm::group_label(title, about, &theme).mt(px(room_over(last, Laid::Heading))).into_any_element();
                    let at = laid.len();
                    laid.push(if reading { reader::heading(words, SharedString::from(format!("settings-heading-{at}")), title, reader::GROUP_LEVEL) } else { words });
                    group = title;
                    heading_at = laid.len();
                    last = Laid::Heading;
                }
                // A line about a heading that there is none before: it is read as a block of words. Where the head of the page has said its
                // first sentence already (the page's lead), what is drawn is what follows it, and a line that was only the lead is not drawn.
                Item::About(about) => {
                    let about = if self.lead_shown.get() { page_leads::after_lead(self.page, about) } else { about };
                    if !about.is_empty() {
                        laid.push(self.lead(about).mt(px(room_over(last, Laid::Card))).into_any_element());
                        last = Laid::Card;
                    }
                }
                Item::Block { label, body, .. } => {
                    // A block has a word over it of its own, so it is a section: the room of a heading, unless a heading is
                    // what it follows.
                    let lit = self.lit_at(label, laid.len());
                    laid.push(
                        div()
                            .w_full()
                            .flex_none()
                            .relative()
                            .mt(px(room_over(last, if last == Laid::Card { Laid::Heading } else { Laid::Card })))
                            .when(lit, |block| block.child(self.wash(controls::SM, Form::Control.corner())))
                            .child(body)
                            .into_any_element(),
                    );
                    last = Laid::Card;
                }
                // A block that is a card itself: the room of a card over it, and what a search lit is lit round the card's own corners.
                Item::Card { label, body, .. } => {
                    laid.push(self.laid_card(label, body, room_over(last, Laid::Card), laid.len()));
                    last = Laid::Card;
                }
                Item::Trouble(line) => {
                    laid.push(
                        div()
                            .flex_none()
                            .mt(px(controls::SM))
                            .text_size(px(12.0))
                            .text_color(theme.danger)
                            .child(line)
                            .into_any_element(),
                    );
                    last = Laid::Card;
                }
                // The banner has its 8 of room over it itself (`banner.rs`); what follows it is a heading or a card, which has its own over it.
                Item::Banner(banner) => {
                    laid.push(self.banner(banner));
                    last = Laid::Card;
                }
                // A setting that the block before it draws inside itself: nothing stands for it here, and a search that went to it takes the page to that block (`lit_at` aims at the last thing laid out).
                Item::Within { title, .. } => {
                    self.lit_at(title, laid.len().saturating_sub(1));
                }
                Item::Advanced(group) => {
                    let at = laid.len();
                    // A card that the fold holds (the live cards of Diagnostics) is a card of its own, plate and all: it stands under the fold's plate while the fold is open, and not in it, where it
                    // would be a plate inside a plate.
                    let (apart, inside): (Vec<Item>, Vec<Item>) = group.items.into_iter().partition(|inner| matches!(inner, Item::Card { .. }));
                    // The fold of one agent's page stands in the column that the frames of that page stand in (`COLUMN_MOST`), and not the width of the window: its controls end where theirs do.
                    // The fold is ONE plate with its card: its line reaches the card's own edge (no room round it, its corners the card's), so that the tone it takes under the pointer
                    // and the tone it takes while pressed fill the whole plate and no second, smaller plate stands inside the card with a band of the card's own tone under it.
                    let card = controls::settings_card(&theme).py_0().mt(px(room_over(last, Laid::Card))).when(group.id == ADVANCED_AGENT, |card| card.max_w(px(catalogue_page::agent_page::COLUMN_MOST))).child(group.header);
                    let card = if group.open {
                        card.child(self.fill_card(div().w_full().flex().flex_col().pb(px(controls::XS)), inside, at, false))
                    } else {
                        card
                    };
                    laid.push(named(card, || format!("settings-card-{cards}")).into_any_element());
                    cards += 1;
                    last = Laid::Card;
                    if group.open {
                        for item in apart {
                            if let Item::Card { label, body, .. } = item {
                                laid.push(self.laid_card(label, body, room_over(last, Laid::Card), laid.len()));
                                last = Laid::Card;
                            }
                        }
                    }
                }
            }
        }
        laid
    }

    /// A line to type in. A click in it puts the keyboard there, and the
    /// keyboard being there is seen.
    fn text_box(
        &self,
        id: &'static str,
        field: &Entity<Field>,
        refused: bool,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        self.form_well(id, field, refused, Vec::new(), window, cx)
    }

    /// A row under a field, of its own, so that nothing moves when what was
    /// typed is refused.
    fn note_under_field(&self, note: Option<SharedString>) -> Div {
        div()
            .h(px(NOTE_HEIGHT))
            .px(px(controls::MD))
            .text_size(px(12.0))
            .text_color(self.theme.danger)
            .when_some(note, |row, note| row.child(note))
    }

    /// The head of a page, the title bar of the settings window: the arrows (back and forward) and the title on the title row, and under the title the page's lead where the window
    /// leaves room for it (`rhythm`). Without a lead the head is the 56 (40 in the compact window) high, the title centred in it, so a search and the sheet of Customize draw what they
    /// drew. The window takes itself by the head, as it does by the bar of the first window; the sheet of Customize has the close sign, which stands over the end of the row and
    /// takes no room of it (the window has the system's own button).
    fn page_head(&self, shape: Shape, words: HeadWords<'_>, visit_buttons: Vec<AnyElement>, extra: f32, cx: &mut Context<Self>) -> Div {
        let HeadWords { title, about, lead } = words;
        let theme = self.theme;
        let pad = (shape.head - rhythm::TITLE_ROW) / 2.0;
        // The two arrows stand in one capsule, the one the first window's bar has for the same two steps (`workspace::nav_buttons`), centred on the title's row and as thick as a plate is
        // (`rhythm::PLATE`), its two discs side by side. A press on it is no press on the place under the head that moves the window: the move would take the press away from the button.
        let arrows = (!visit_buttons.is_empty()).then(|| {
            div().flex_none().h(px(rhythm::TITLE_ROW)).flex().items_center().child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .plate(&theme)
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .children(visit_buttons),
            )
        });
        let about = SharedString::from(about.to_string());
        let sheet = self.sheet;
        div()
            .flex_none()
            .relative()
            // The room that a window wider than the cap leaves (`extra`) is the head's padding, as it is the body's, so that the arrows, the title and the cards stand in one column.
            .pl(px(controls::XL + controls::MD + extra))
            .pr(px(controls::MD + extra))
            .py(px(pad))
            .flex()
            .gap(px(controls::SM))
            .children(if sheet { None } else { crate::caption::drag_under_row() })
            .children(arrows)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .h(px(rhythm::TITLE_ROW))
                            .flex()
                            .items_center()
                            .gap(px(controls::SM))
                            // The close sign of the sheet stands over the end of this row: the title and the count of a search never run under it.
                            .when(sheet, |row| row.pr(px(controls::ICON_BUTTON + controls::SM)))
                            .child({
                                let words = named(
                                    div().flex_none().text_size(px(18.0)).font_weight(gpui_kit::FontWeight::SEMIBOLD).text_color(theme.text).child(title),
                                    || "settings-title".to_string(),
                                );
                                // To a reader it is the one heading of the first level.
                                if self.stops.reading.get() { reader::page_title(words, title) } else { words.into_any_element() }
                            })
                            .when(!about.is_empty(), |row| {
                                row.child(
                                    div()
                                        .min_w_0()
                                        .overflow_hidden()
                                        .whitespace_nowrap()
                                        .text_ellipsis()
                                        .text_size(px(12.5))
                                        .text_color(theme.text_dim)
                                        .child(about),
                                )
                            }),
                    )
                    .when_some(lead, |column, lead| {
                        column.child(named(
                            div()
                                .mt(px(rhythm::LEAD_GAP))
                                .mb(px(rhythm::LEAD_FOOT))
                                // The lead ends where the cards do: the body keeps `XL` at its sides and the head `MD`.
                                .pr(px(controls::XL - controls::MD))
                                .text_size(px(rhythm::LEAD_SIZE))
                                .line_height(px(rhythm::LEAD_LINE))
                                .text_color(theme.text_dim)
                                // One line: a lead is at most ten words (`page_leads`), and one that a language made longer is cut and not wrapped.
                                .overflow_hidden()
                                .whitespace_nowrap()
                                .text_ellipsis()
                                .child(lead),
                            || "settings-lead".to_string(),
                        ))
                    }),
            )
            .when(sheet, |head| {
                head.child(div().absolute().top(px(pad)).right(px(controls::MD)).h(px(rhythm::TITLE_ROW)).flex().items_center().child(named(
                    controls::icon_button("settings-close", assets::CLOSE, theme)
                        .on_click(cx.listener(|_, _: &ClickEvent, _, cx| cx.emit(SettingsEvent::Close))),
                    || "settings-close".to_string(),
                )))
            })
    }

    /// What a section is for, in words that are read once.
    fn lead(&self, about: &'static str) -> Div {
        div().flex_none().px(px(controls::MD)).text_size(px(12.0)).line_height(px(17.0)).text_color(self.theme.text_dim).child(about)
    }

    /// What a block says of itself, over its form: the word over it, and what it is for.
    fn block_title(&self, title: &'static str, about: &'static str) -> Div {
        rhythm::group_label(title, about, &self.theme)
    }

    /// What was added, as a list: one group and a card, the rows one under the other with the room a row has of its own. The
    /// lists of computers, of folders, of programs and of agents are all this.
    fn list_card(&self, rows: Vec<Div>) -> Div {
        controls::settings_card(&self.theme).children(rows)
    }

    /// The one row of a list that has nothing in it (or nothing left): what is missing, in the quiet ink and in the size of a row's name, where a plate with a title and a sentence stood. The row is
    /// known as `name` and its words as `name-title`.
    #[inline(never)]
    fn empty_line(&self, words: &'static str, name: &'static str) -> Div {
        let words = div().text_size(px(calm::NAME_SIZE)).line_height(px(calm::NAME_LINE)).text_color(self.theme.text_dim).child(words);
        div().child(named(self.list_row().child(named(words, move || format!("{name}-title"))), move || name.to_string()))
    }

    /// One line of such a list: room to read it, and what can be done with it at the right. Its corners are round for the wash
    /// of a search that went to it.
    fn list_row(&self) -> Div {
        div()
            .flex_none()
            .min_h(px(crate::scale::row_height(crate::scale::Row::Listed)))
            .px(px(controls::MD))
            .py(px(crate::scale::row_pad(crate::scale::Row::Listed)))
            .shaped(Form::Control)
            .flex()
            .items_center()
            .gap(px(controls::MD))
    }

    /// A row of a list that opens under itself when it is pressed: the room of `list_row`, with the press given to the whole height
    /// of the line (`press_area`) and not to the words in it. What is beside the press (a switch, a button) is a second child of the
    /// row and does not open it.
    fn list_row_to_press(&self) -> Div {
        div()
            .flex_none()
            .min_h(px(crate::scale::row_height(crate::scale::Row::Listed)))
            .px(px(controls::MD))
            .shaped(Form::Control)
            .flex()
            .items_stretch()
            .gap(px(controls::MD))
    }

    /// The part of such a row that is pressed: the words of the line, centred on it, with the room over and under them that a list
    /// row has.
    fn press_area(&self) -> Div {
        div()
            .flex_1()
            .min_w_0()
            .py(px(crate::scale::row_pad(crate::scale::Row::Listed)))
            .flex()
            .items_center()
            .gap(px(controls::MD))
            .cursor_pointer()
    }

    /// The programs that Cursio follows like the agents it knows: the row with its field and `Add` inside it, and under it the programs that were added, each with the sign that takes it out. What is
    /// wrong with a name is the line under the row's name, in its place.
    fn programs_items(&self, window: &Window, cx: &mut Context<Self>) -> Vec<Item> {
        let theme = self.theme;
        let listed = &self.config.agent_programs;
        let chips: Vec<_> = listed
            .iter()
            .enumerate()
            .map(|(ix, program)| {
                let forget = program.clone();
                div()
                    .flex_none()
                    .h(px(28.0))
                    .pl(px(11.0))
                    .pr(px(4.0))
                    .flex()
                    .items_center()
                    .gap(px(4.0))
                    .shaped(Form::Control)
                    .tone(&theme, Tone::Sunken)
                    .text_size(px(12.5))
                    .text_color(theme.text)
                    .child(SharedString::from(program.clone()))
                    .child(named(
                        controls::icon_button(("forget-agent", ix), assets::CLOSE, theme).on(Tone::Card).on_click(cx.listener(
                            move |this, _: &ClickEvent, _, cx| this.pick(Pick::Forget(forget.clone()), cx),
                        )),
                        move || format!("forget-agent-{ix}"),
                    ))
            })
            .collect();
        let ready = !self.program.read(cx).text().trim().is_empty();
        let acts = vec![self.form_act("add-program", tr!("Add"), form::Act::Use, ready, Self::add_program, cx)];
        let well = self.form_well("program-field", &self.program, self.bad_name, acts, window, cx);
        let hint = if self.bad_name {
            (tr!("That is not the name of a program: letters, digits and - _ . + only.").to_string(), theme.danger)
        } else {
            (tr!("Cursio watches these like the agents it knows").to_string(), theme.text_dim)
        };
        let mut items = vec![self.field_row(tr!(catalogue_page::more::PROGRAMS), Some(hint), catalogue_page::more::PROGRAMS_WORDS, well)];
        if !listed.is_empty() {
            items.push(self.status_foot(vec![div().w_full().flex().flex_wrap().gap(px(6.0)).children(chips)]));
        }
        items
    }

    /// The programs that the palette starts, which the user named: under their title the ones that were added, a line for each, and the two rows that add one, the name and what starts it, with `Add`
    /// inside the second. What is wrong with what was typed is the line under the name of that row.
    fn palette_items(&self, window: &Window, cx: &mut Context<Self>) -> Vec<Item> {
        let theme = self.theme;
        let mono = SharedString::from(self.config.font.family.clone());
        let listed: Vec<_> = self
            .config
            .agents
            .iter()
            .enumerate()
            .map(|(ix, one)| {
                let forget = one.name.clone();
                self.list_row()
                    .child(
                        div()
                            .w(px(150.0))
                            .flex_none()
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .text_size(px(13.0))
                            .font_weight(crate::theme::medium())
                            .text_color(theme.text)
                            .child(SharedString::from(one.name.clone())),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .font_family(mono.clone())
                            .text_size(px(12.0))
                            .text_color(theme.text_dim)
                            .child(SharedString::from(one.command.clone())),
                    )
                    .child(named(
                        controls::icon_button(("forget-palette", ix), assets::CLOSE, theme).on(Tone::Card).on_click(cx.listener(
                            move |this, _: &ClickEvent, _, cx| this.pick(Pick::ForgetAgent(forget.clone()), cx),
                        )),
                        move || format!("forget-palette-{ix}"),
                    ))
            })
            .collect();
        let ready = !self.agent_name.read(cx).text().trim().is_empty() && !self.agent_command.read(cx).text().trim().is_empty();
        let acts = vec![self.form_act("add-agent", tr!("Add"), form::Act::Use, ready, Self::add_agent, cx)];
        let name = self.form_well("agent-name", &self.agent_name, false, Vec::new(), window, cx);
        let command = self.form_well("agent-command", &self.agent_command, self.agent_note.is_some(), acts, window, cx);
        let fault = self.agent_note.clone().map(|note| (note, theme.danger));
        let mut items = vec![calm::part_head(tr!(catalogue_page::more::PALETTE_AGENTS), catalogue_page::more::PALETTE_AGENTS_WORDS, &theme)];
        if !listed.is_empty() {
            items.push(self.lines_foot(listed));
        }
        items.push(form::of_form(self.field_row(tr!("Name"), None, catalogue_page::more::PALETTE_AGENTS_WORDS, name)));
        items.push(form::of_form(self.field_row(tr!("Command"), fault, catalogue_page::more::PALETTE_AGENTS_WORDS, command)));
        items
    }

    /// The keys of a shortcut that works from anywhere: a click, and the next
    /// keys pressed are the shortcut.
    fn shortcut(&self, which: Shortcut, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let config = &self.config;
        let (spec, on, id) = match which {
            Shortcut::Window => (config.hotkey.key.as_str(), config.hotkey.enabled, 0usize),
            Shortcut::Dictation => (config.voice.key.as_str(), config.voice.enabled, 1),
            Shortcut::Agents => (config.rail.key.as_str(), !config.rail.key.trim().is_empty(), 2),
            Shortcut::Region => (config.region.key.as_str(), config.region.enabled, 3),
            Shortcut::NextWaiting => (config.next_waiting.as_str(), !config.next_waiting.trim().is_empty(), 4),
            Shortcut::QuickEntry => (config.quick_entry.key.as_str(), !config.quick_entry.key.trim().is_empty(), 5),
            Shortcut::Capture => (config.capture.key.as_str(), !config.capture.key.trim().is_empty(), 6),
            Shortcut::QuickTerminal => (config.quick_terminal.key.as_str(), !config.quick_terminal.key.trim().is_empty(), 7),
        };
        let recording = self.recording == Some(which);
        let valid = hotkey::parse(spec).is_ok();
        let shown = shortcut_shown(recording, on, spec);
        // The key box and its cross are stops of the Tab key, in the order they are drawn: Enter or Space on the box begins recording the
        // key, as a click does (Esc then leaves it as it is, `record_key`), and on the cross turns the key off.
        let well = named(
            controls::key_well(("shortcut", id), &theme, recording, on, valid, shown)
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| this.record(which, window, cx))),
            move || format!("shortcut-{id}"),
        );
        let well = self.stop_of(
            &format!("shortcut-{id}"),
            Form::Control.corner(),
            move |this, event, window, cx| {
                if !matches!(event.keystroke.key.as_str(), "enter" | "space") {
                    return false;
                }
                this.record(which, window, cx);
                true
            },
            well,
            cx,
        );
        div()
            .flex_none()
            .flex()
            .items_center()
            .gap(px(6.0))
            .child(well)
            .child(if on && !recording && which != Shortcut::Dictation {
                let cross = named(
                    controls::icon_button(("shortcut-off", id), assets::CLOSE, theme).on(Tone::Card).on_click(cx.listener(
                        move |this, _: &ClickEvent, _, cx| this.pick(Pick::Shortcut(which, None), cx),
                    )),
                    move || format!("shortcut-off-{id}"),
                );
                self.stop_of(
                    &format!("shortcut-off-{id}"),
                    Form::Chip.corner(),
                    move |this, event, _, cx| {
                        if !matches!(event.keystroke.key.as_str(), "enter" | "space") {
                            return false;
                        }
                        this.pick(Pick::Shortcut(which, None), cx);
                        true
                    },
                    cross,
                    cx,
                )
                .into_any_element()
            } else {
                // The room of the button is kept where there is none, so that every key well ends at one edge.
                div().w(px(controls::ICON_BUTTON)).h(px(controls::ICON_BUTTON)).flex_none().into_any_element()
            })
    }

    /// A line that says a setting is set on another page, and takes you there: the title the setting has, where it is, and a
    /// quiet button. A search does not list it: the setting is found where it is.
    fn pointer(
        &self,
        title: &'static str,
        about: &'static str,
        id: &'static str,
        label: &'static str,
        page: Page,
        cx: &mut Context<Self>,
    ) -> Item {
        let link = named(
            widgets::button(id, label, Kind::Quiet, self.theme).on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                this.go(page, window, cx);
                if page == Page::Agents {
                    this.agent_page_for_row(title, window, cx);
                }
                // The row is where the pointer says it is: if it is in a fold of that page (the table of the search says which), the
                // fold is open (the calm Agents page keeps "Resume agents" in More).
                let fold = this.searchable_of(page).into_iter().find(|(row, ..)| *row == title).and_then(|(.., group)| group);
                this.expanded_advanced.extend(fold);
                window.focus(&this.focus, cx);
            })),
            move || id.to_string(),
        );
        let Item::Row(row) = self.row(title, about, "", link) else { unreachable!("a row is a row") };
        Item::Pointer(row)
    }

    /// The row about what macOS lets Cursio listen to, when it does not yet:
    /// what it says, and a button to be asked now if it has not been asked.
    fn access_row(&self, cx: &mut Context<Self>) -> Option<Item> {
        match &self.access {
            Access::Ready => None,
            Access::Undecided => Some(self.row(
                tr!("Microphone and speech"),
                tr!("macOS has not been asked yet: it asks the first time you dictate, or now"),
                "permission allow access",
                named(
                    widgets::button("allow-voice", tr!("Allow\u{2026}"), Kind::Primary, self.theme)
                        .on_click(cx.listener(|_, _: &ClickEvent, _, cx| cx.emit(SettingsEvent::AllowVoice))),
                    || "allow-voice".to_string(),
                ),
            )),
            Access::Refused(why) => Some(self.row_told(
                tr!("Microphone and speech"),
                Some((SharedString::from(why.clone()), self.theme.danger)),
                "permission denied access",
                div(),
            )),
        }
    }

    /// The words under the title of a shortcut's row: what it does, or while
    /// it is recorded, what to press, or why that cannot be.
    fn shortcut_detail(&self, which: Shortcut, does: &'static str) -> Option<(SharedString, Hsla)> {
        if self.recording == Some(which) {
            return Some(match &self.refused {
                Some(why) => (SharedString::from(why.clone()), self.theme.danger),
                None => (
                    SharedString::from(
                        tr!("Press the keys you want. Esc leaves it as it is, Backspace turns it off").to_string(),
                    ),
                    self.theme.text,
                ),
            });
        }
        // A row whose title says it all has no words under it, until its key is being recorded.
        (!does.is_empty()).then(|| (SharedString::from(does), self.theme.text_dim))
    }

    // ---- the pages ------------------------------------------------------------

    /// What is on a page: on Windows, without the rows that only a Mac has (`mac_only::ABSENT`), which the search is not given either (`searchable_of`).
    fn items(&self, page: Page, window: &Window, cx: &mut Context<Self>) -> Vec<Item> {
        let items = match page {
            Page::General => self.general_items(cx),
            Page::Appearance => self.appearance_items(window, cx),
            Page::Terminal => self.terminal_items(window, cx),
            Page::Projects => self.project_items(window, cx),
            Page::Shortcuts => self.shortcut_items(window, cx),
            Page::Dictation => self.dictation_items(window, cx),
            Page::Notifications => self.notification_items(cx),
            Page::Agents => self.agent_items(window, cx),
            Page::Tools => self.tool_items(cx),
            Page::Computers => self.computers_items(window, cx),
            Page::Customize => self.customize_items(window, cx),
            Page::Schedules => self.schedule_items(window, cx),
            Page::Plugins => self.plugins_items(window, cx),
            Page::Rail => self.rail_items(cx),
            // The pages that are parts of the cards of the agents list nothing of their own, and none of them is ever the page that stands (`go` takes a door to them to the page of the agents).
            Page::Subscriptions | Page::Accounts => Vec::new(),
            Page::About => self.about_items(cx),
            Page::Diagnostics => self.diagnostics_items(window, cx),
            Page::Permissions => self.permissions_items(cx),
            Page::PcSetup => self.pc_setup_items(cx),
            Page::Updates => self.updates_items(window, cx),
        };
        mac_only::left_out(mac_only::hides_rows(), page, items)
    }

    // ---- where projects are looked for ----------------------------------------

    /// Looks for the projects that are in the folders the config names, out of
    /// the way of the window, to say how many there are, and which.
    fn look_in_roots(&mut self, cx: &mut Context<Self>) {
        let home = crate::procinfo::home();
        let roots: Vec<std::path::PathBuf> =
            self.config.project_roots.iter().filter_map(|root| projects::expand_root(root, home.as_deref())).collect();
        if roots.is_empty() {
            self.roots_found = Some(Vec::new());
            self.roots_missing.clear();
            self.roots_looking = None;
            cx.notify();
            return;
        }
        self.roots_found = None;
        self.roots_looking = Some(cx.spawn(async move |this, cx| {
            let (found, missing) = cx
                .background_executor()
                .spawn(async move {
                    let missing = missing_folders(&roots);
                    (projects::scan(&roots, home.as_deref()), missing)
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.roots_found = Some(found);
                this.roots_missing = missing;
                this.roots_looking = None;
                cx.notify();
            });
        }));
        cx.notify();
    }

    /// The folder that was typed is one to look for projects in.
    fn add_root(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let typed = self.root_field.read(cx).text().trim().to_string();
        if typed.is_empty() {
            self.root_note = Some(tr!("A folder, like ~/code").to_string());
            cx.notify();
            return;
        }
        self.add_root_named(typed, window, cx);
    }

    fn add_root_named(&mut self, typed: String, window: &mut Window, cx: &mut Context<Self>) {
        let root = typed.trim().trim_end_matches(crate::os_paths::separators()).to_string();
        let home = roots::home();
        let note = match projects::expand_root(&root, home.as_deref()) {
            _ if root == "~" => Some(tr!("That is the whole home folder: name a folder in it, like ~/code").to_string()),
            None => Some(say_it_from_words()),
            Some(folder) if !typed_paths::folder_is_there(&folder) => Some(tr_f!("{root} is not a folder here", root = root)),
            Some(_) if self.config.project_roots.iter().any(|one| one == &root) => Some(tr_f!("{root} is looked in already", root = root)),
            Some(_) => None,
        };
        self.root_note = note;
        if self.root_note.is_some() {
            cx.notify();
            return;
        }
        self.root_field.update(cx, |field, cx| field.clear(window, cx));
        window.focus(&self.focus, cx);
        self.pick(Pick::AddProjectRoot(root), cx);
    }

    /// A folder is not looked in any more.
    fn forget_root(&mut self, root: String, cx: &mut Context<Self>) {
        self.root_note = None;
        self.pick(Pick::ForgetProjectRoot(root), cx);
    }

    /// The row of pointing at the screen: its key.
    fn region_key_row(&self, cx: &mut Context<Self>) -> Item {
        self.row_mac_only(
            mac_only::MacOnly::RegionKey,
            self.shortcut_detail(Shortcut::Region, tr!("Draw a frame; the picture goes to the agent")),
            "hotkey global region screenshot picture capture frame point at the screen",
            || self.shortcut(Shortcut::Region, cx),
        )
    }

    /// Talking after the picture goes with the key above it, which is a Mac's alone: where the key has a line in place of its control, so has no switch under it. It is drawn
    /// while the key is on (`calm::dependents`).
    fn region_talk_row(&self, cx: &mut Context<Self>) -> Vec<Item> {
        calm::dependents(self.config.region.enabled && !mac_only::windows_here(), || {
            vec![self.row(tr!(keyboard_page::TALK_TITLE), tr!(keyboard_page::TALK_ABOUT), "voice microphone region screenshot", self.switch("region-talk", self.config.region.talk, Pick::RegionTalk, cx))]
        })
    }

    /// The switch of a PC's Shortcuts page that puts the three keys that work from any app back (Show Cursio, Answer agents, Quick Entry): none is set at the start on Windows,
    /// where `Ctrl+Alt` with a letter is what AltGr types on some keyboards (`config::SHOW_KEY`, b1929). It is on while any one of the three is set, and a press on it sets the
    /// three or takes the three away (`Pick::PcKeys`). A Mac has the keys from the start and has no such row.
    fn pc_keys_row(&self, cx: &mut Context<Self>) -> Option<Item> {
        if !mac_only::windows_here() {
            return None;
        }
        let config = &self.config;
        let on = config.hotkey.enabled || !config.rail.key.trim().is_empty() || !config.quick_entry.key.trim().is_empty();
        Some(self.row(
            tr!("Global keys"),
            tr!(PC_KEYS_ABOUT),
            PC_KEYS_WORDS,
            self.switch("keys-from-any-app", on, Pick::PcKeys, cx),
        ))
    }

    fn shortcut_items(&self, window: &Window, cx: &mut Context<Self>) -> Vec<Item> {
        let note = |words: &'static str| Some((SharedString::from(words), self.theme.text_dim));
        // The three keys that work from any app have their controls on a PC too since `build300_win_long_tail_window_place` (item 2: `hotkey/win32.rs`), so their rows are
        // not a Mac's alone (`mac_only`) and are titled as their shortcuts are named, which is also how the page says that a program already holds one (`Shell::problems`).
        let show = self.row_told(
            shortcut_name(Shortcut::Window),
            self.shortcut_detail(Shortcut::Window, tr!("Works from any app. Press it again to hide Cursio")),
            "hotkey global summon window",
            self.shortcut(Shortcut::Window, cx),
        );
        // The fourth key is the bar's: Windows brings it too (`shell/place.rs`, `quick.rs`), so its row has its well on a PC as on a Mac.
        let entry = self.row_told(
            shortcut_name(Shortcut::QuickEntry),
            self.shortcut_detail(Shortcut::QuickEntry, tr!("A field over every window: words, a file or a picture to an agent")),
            "hotkey global quick entry bar prompt field send agent",
            self.shortcut(Shortcut::QuickEntry, cx),
        );
        let answer = self.row_told(
            shortcut_name(Shortcut::Agents),
            self.shortcut_detail(Shortcut::Agents, tr!(ANSWER_AGENTS_SAYS)),
            "hotkey global rail inbox card waiting",
            self.shortcut(Shortcut::Agents, cx),
        );
        // The other key that goes to the agent that waits stands under this one, each saying what it does that the other does not: the card here, the tab there.
        let next = self.row_told(
            shortcut_name(Shortcut::NextWaiting),
            self.shortcut_detail(Shortcut::NextWaiting, tr!(NEXT_WAITING_SAYS)),
            "hotkey global rail jump next waiting agent asks finished failed longest cycle",
            self.shortcut(Shortcut::NextWaiting, cx),
        );
        // The first card is the keys that work from any app: a name says what most of them do, and the three whose name does not carry it say it in a line.
        let mut items = vec![Item::Heading(tr!(keyboard_page::FIRST_CARD))];
        // On a PC the page begins with the one switch that puts the three keys back (`pc_keys_row`), above the rows of the keys it sets.
        items.extend(calm::calmed_all(self.pc_keys_row(cx).into_iter().chain([show]).collect()));
        items.extend(calm::drawn(vec![entry, answer, next]));
        items.extend(calm::calmed_all(vec![self.region_key_row(cx), self.quick_terminal_switch(cx)]));
        // What the system said of the keys that work from anywhere comes before the long list under them.
        items.extend(self.trouble.iter().map(|line| Item::Trouble(SharedString::from(line.clone()))));
        // The rows of the panel stand under its switch in a fold of their own while it is on, and that fold opens when the switch is turned on (`keyboard_page::folds_set`).
        let panel = self.quick_terminal_rest(cx);
        if !panel.is_empty() && !mac_only::hides_rows() {
            items.push(self.calm_fold(calm::MoreFold { id: keyboard_page::QUICK_ID }, tr_const!("Options"), calm::calmed_all(panel), cx));
        }
        let mut commands_items = vec![Item::Heading(tr!(keyboard_page::COMMANDS_HEAD))];
        // The box is the first thing under the head: it narrows the commands under it, and an empty box is the whole list.
        commands_items.push(self.keys_filter_item(window, cx));
        commands_items.extend(self.keyboard_items(cx));
        // What is seldom wanted stands behind `More`: the click on the icon of the menu bar, talking after the picture, the way to the key of dictation, the prefix and the switches of the
        // sequences and of the palette, the presets, and the line that puts every key back (drawn once a key has been changed: before that there is nothing for it to do).
        let mut more = Vec::new();
        // What a click on the icon in the menu bar opens: a row only where there is such an icon (`Show app icon: Dock only` takes it away, and a choice on the row could never act).
        if general_page::menu_bar_click_applies(&self.config) {
            more.push(self.row_mac_only(
                mac_only::MacOnly::MenuBarClick,
                note(tr!(crate::os_words::system_words(tr_const!("Left click: quick entry bar or menu. Right click: menu. Option: show or hide the window")))),
                "menu bar icon click left right quick entry bar menu status item",
                || {
                    self.segments(
                        "menubar-click",
                        &[(tr!("Quick entry"), config::MenubarClick::Bar), (tr!("Menu"), config::MenubarClick::Menu)],
                        self.config.menubar_click,
                        Pick::MenubarClick,
                        cx,
                    )
                },
            ));
        }
        more.extend(self.region_talk_row(cx));
        // The key of dictation is set where dictation is (it is one setting, on one page): here is the way to it. A PC has the page (a spoken conversation is heard through it, `pc_voice`) and no key of
        // it to be sent to: nothing of the system reaches a conversation by a key there (`hotkey::holds_the_talk_key`).
        if !mac_only::hides_rows() {
            more.push(self.pointer(
                shortcut_name(Shortcut::Dictation),
                tr!("Set on the Dictation page"),
                "link-dictation-key",
                tr!("Open Dictation"),
                Page::Dictation,
                cx,
            ));
        }
        let mut more = calm::calmed_all(more);
        more.extend(self.keys_more_rows(cx));
        // `More` stands above the long list, so that the prefix, the presets and the line that puts every key back are not a hundred rows down.
        items.push(self.calm_more(calm::MoreFold { id: keyboard_page::MORE_ID }, more, cx));
        items.extend(commands_items);
        // The default keys that an update changed wait for an answer in a quiet strip, below the one for a fault (`shortcut_change.rs`).
        items.splice(0..0, self.shortcut_change_banner(cx));
        // What the file got wrong in its keys is said once, in a banner that opens the page, above its first row (b3525).
        items.splice(0..0, self.keys_problems_banner(cx));
        calm::drawn_named(items, &keyboard_page::DRAWN_ROWS)
    }


    fn agent_items(&self, window: &Window, cx: &mut Context<Self>) -> Vec<Item> {
        // The page that stands (`agent_page`): the one for every agent, with the fold More of what no agent owns at its end, or the page of one agent, with its own fold. The one door to
        // Customize is under the page's list of agents.
        self.catalogue_items(window, cx)
    }

    /// The searchable entries of a page (`(title, detail, words, group)`) without building any widget tree or control. On Windows the rows that only a Mac
    /// has are not in it (`mac_only::ABSENT`): their words go with them, so that a search finds nothing of them, as the page draws none. Nor is a row that hangs on
    /// a setting that stands the other way (`hung::HUNG`): the page does not draw it then.
    pub(super) fn searchable_of(&self, page: Page) -> Vec<(&'static str, String, &'static str, Option<&'static str>)> {
        let windows = mac_only::hides_rows();
        let mut rows = self.searchable_plan(page);
        rows.retain(|(title, ..)| !mac_only::absent_on(windows, page, title) && hung::drawn(&self.config, page, title));
        rows
    }

    /// Every row of a page as a Mac has it: the plan that `searchable_of` takes the rows of Windows from.
    fn searchable_plan(&self, page: Page) -> Vec<(&'static str, String, &'static str, Option<&'static str>)> {
        let shortcut_detail =
            |which: Shortcut, does: &'static str| self.shortcut_detail(which, does).map(|(text, _)| text.to_string()).unwrap_or_default();
        match page {
            // The rows of the page, in the order the page draws them (`general_page.rs`); their words are those of the rows.
            Page::General => {
                // The line that points to the Updates page opens the page and is no setting, so a search does not list it; the rows that follow it are the page's own.
                let mut rows = Vec::new();
                let (sure, more) = (Some(general_page::PRIVACY_ID), Some(general_page::MORE_ID));
                rows.extend([
                    (
                        tr!("Open at login"),
                        self.login_item_detail(),
                        login_item::login_item_words(),
                        None,
                    ),
                    (page_words::keep_awake(), page_words::keep_awake_about().to_string(), page_words::KEEP_AWAKE_WORDS, None),
                    (tr!("Window on launch"), tr!(general_page::LAUNCH_ABOUT).to_string(), general_page::LAUNCH_WORDS, None),
                    (tr!("New tab opens"), new_tab_row::other_key(self.config.new_tab()).to_string(), new_tab_row::NEW_TAB_WORDS, None),
                    (tr!(page_words::LANGUAGE), tr!(page_words::LANGUAGE_ABOUT).to_string(), page_words::LANGUAGE_WORDS, None),
                    {
                        // The row of the icon, in the words of the system: `Show app icon` on a Mac, the `Tray icon` on a PC (`general_page::icon_row_words`).
                        let (title, about, words) = general_page::icon_row_words();
                        (title, about.to_string(), words, None)
                    },
                ]);
                // The three questions, behind a fold (`ask_first.rs`), and the mask for a screen share after them in the same fold, as the page has them; then the rows of `More`.
                rows.extend(ask_first::planned().into_iter().map(|(title, about, words, _)| (title, about, words, sure)));
                rows.push((tr!("Hide private info"), tr!(general_page::HIDE_PRIVATE_ABOUT).to_string(), general_page::HIDE_PRIVATE_WORDS, sure));
                rows.extend([
                    (tr!("Trackpad gestures"), tr!(general_page::GESTURES_ABOUT).to_string(), general_page::GESTURES_WORDS, more),
                    (tr!("App icon artwork"), general_page::app_icon_art_about().to_string(), general_page::APP_ICON_ART_WORDS, more),
                    // The row that opens the first steps again, last in `More` (the line that points to `Resume agents` after it is a pointer, and no setting, so a search does not list it).
                    (tr!("Add another agent"), tr!(general_page::SETUP_ABOUT).to_string(), general_page::SETUP_WORDS, more),
                    (tr!(transfer_sheet::TITLE), tr!(transfer_sheet::ABOUT).to_string(), transfer_sheet::WORDS, more),
                ]);
                rows
            }
            Page::Appearance => {
                let mut rows = vec![
                (tr!("Theme"), page_words::auto_follows().to_string(), "dark light colours colors appearance auto system mode follows when Cursio opens", None),
                // The one row that says where the tabs stand stands under `Theme`, where the row `Tabs` stood (the page's order, `terminal_page.rs`; his A1163d).
                (
                    tr!("Tab position"),
                    terminal_page::tabs_side_words(crate::config::TabsPlace::of(&self.config)).to_string(),
                    terminal_page::TABS_SIDE_WORDS,
                    None,
                ),
                (
                    tr!("Interface size"),
                    tr!(terminal_page::INTERFACE_SIZE_ABOUT).to_string(),
                    "ui scale zoom interface size bigger smaller chrome magnify percent display retina text of the panes has its own size",
                    None,
                ),
                (tr!("Compact layout"), tr!(terminal_page::COMPACT_ABOUT).to_string(), terminal_page::COMPACT_WORDS, None),
                // The last row of the card, right after `Compact layout` (the page's order, `terminal_page.rs`).
                (tr!("Interface font"), tr!(terminal_page::INTERFACE_FONT.0).to_string(), terminal_page::INTERFACE_FONT.1, None),
                (tr!("Agent icons"), tr!(terminal_page::AGENT_ICONS_ABOUT).to_string(), terminal_page::AGENT_ICONS_WORDS, None),
                (tr!(rail_page::COLOUR_ROW.0), tr!(rail_page::COLOUR_ROW.1).to_string(), rail_page::COLOUR_ROW.2, None),
                (tr!(rail_page::SHELL_ROW.0), tr!(rail_page::SHELL_ROW.1).to_string(), rail_page::SHELL_ROW.2, None),
                (tr!("File icons"), tr!(terminal_page::FILE_ICONS_ABOUT).to_string(), terminal_page::FILE_ICONS_WORDS, None),
                // The colour of the pictures on the tab icons, right after them (b3324).
                (tr!("Tab icon tint"), tr!(terminal_page::TAB_ICON_TINT_ABOUT).to_string(), terminal_page::TAB_ICON_TINT_WORDS, None),
                // How many pane icons a tab shows, the last row of the card (b3483).
                (tr!("Tab icon count"), tr!(terminal_page::TAB_ICON_COUNT_ABOUT).to_string(), terminal_page::TAB_ICON_COUNT_WORDS, None),
                (
                    tr!("Tab details"),
                    String::new(),
                    "tab details facts branch git dirty files changed ports localhost server last message agent said sidebar overview card",
                    None,
                ),
                // The row `Tab list` stands right after `Tab details`, then `Model under Threads` and the tall `Window style` row after it (the page's order, `terminal_page.rs`). It took the place of the rows
                // `Sidebar swipe` and `Auto-hide the tab list` (his A980b), and its words are those of both.
                (
                    tr!("Tab list"),
                    terminal_page::tab_list_sentence(crate::config::TabsPlace::of(&self.config), self.config.tabs_hide),
                    terminal_page::tab_list_keywords(),
                    None,
                ),
                // The row `Resize with list` stands right after `Tab list` (his A1046a; the page's order, `terminal_page.rs`).
                (
                    tr!("Resize with list"),
                    terminal_page::window_follows_list_about().to_string(),
                    terminal_page::WINDOW_FOLLOWS_LIST_WORDS,
                    None,
                ),
                // The row `Wheel switches tabs` stands right after `Resize with list` (b1850, B3; the page's order, `terminal_page.rs`).
                (tr!("Wheel switches tabs"), terminal_page::tabs_wheel_about().to_string(), terminal_page::TABS_WHEEL_WORDS, None),
                // The row `Back and forward` stands right after `Wheel switches tabs` (b4145; the page's order, `terminal_page.rs`).
                (tr!("Back and forward"), tr!(terminal_page::NAV_BUTTONS_ABOUT).to_string(), terminal_page::NAV_BUTTONS_WORDS, None),
                (tr!("Model under Threads"), tr!(terminal_page::MODEL_ROWS_ABOUT).to_string(), terminal_page::MODEL_ROWS_WORDS, None),
                // The row `Project order` stands right after `Model under Threads` (the page's order, `terminal_page.rs`).
                (tr!("Project order"), tr!(terminal_page::PROJECT_ORDER_ABOUT).to_string(), terminal_page::PROJECT_ORDER_WORDS, None),
                // The row after `Model under Threads` (the page's order, `terminal_page.rs`).
                (tr!("Button order"), tr!(terminal_page::LIST_BUTTONS_ABOUT).to_string(), terminal_page::LIST_BUTTONS_WORDS, None),
                // The last row of the card (b3485; the page's order, `terminal_page.rs`): a search for what a person who wants bigger or smaller titles would type finds it.
                (tr!("Sidebar text size"), tr!(terminal_page::SIDEBAR_TEXT_ABOUT).to_string(), terminal_page::SIDEBAR_TEXT_WORDS, None),
                (tr!("Interface style"), tr!(style_cards::ABOUT).to_string(), terminal_page::INTERFACE_STYLE_WORDS, None),
                // Right under `Interface style` (the page's order, `terminal_page.rs`).
                (tr!("Glass amount"), terminal_page::glass_amount_about().to_string(), terminal_page::GLASS_AMOUNT_WORDS, None),
                (tr!("Buttons"), tr!(terminal_page::BUTTONS_ABOUT).to_string(), terminal_page::BUTTONS_WORDS, None),
                // After `Buttons`, which opens its lists over the window the same way, and before the import (the page's order, `terminal_page.rs`).
                (tr!("Scheme editor"), tr!(scheme_editor_row::ABOUT).to_string(), scheme_editor_row::WORDS, None),
                // After the scheme editor and before the import (the page's order, `terminal_page.rs`).
                (tr!("Thread background"), self.thread_background_about(), terminal_page::THREAD_BACKGROUND_WORDS, None),
                // After the background of an empty Thread and before `Text contrast` (the page's order, `terminal_page.rs`).
                (tr!("Pane glass"), terminal_page::pane_glass_about().to_string(), terminal_page::PANE_GLASS_WORDS, None),
                // After `Thread background` and before the import (the page's order, `terminal_page.rs`).
                (tr!("Text contrast"), terminal_page::text_contrast_about().to_string(), terminal_page::TEXT_CONTRAST_WORDS, None),
                // After `Text contrast` and before the import (the page's order, `terminal_page.rs`).
                (tr!("Tint bars"), tr!(terminal_page::TINT_WITH_THEME_ABOUT).to_string(), terminal_page::TINT_WITH_THEME_WORDS, None),
                // After `Text contrast` and before the import (the page's order, `terminal_page.rs`).
                (tr!("Animation style"), terminal_page::animation_style_words(&self.config, self.motion_less), terminal_page::ANIMATION_STYLE_WORDS, None),
                // After `Animation style` and before the import (the page's order, `terminal_page.rs`).
                (tr!("Diff colors"), terminal_page::diff_colours_about().to_string(), terminal_page::DIFF_COLOURS_WORDS, None),
                // The card `Toolbar and pane heads`, after `Window style` and before the block of the looks (the page's order, `terminal_page.rs`).
                (tr!("Toolbar"), terminal_page::toolbar_words(self.config.chrome_shows()).to_string(), terminal_page::TOOLBAR_WORDS, None),
                (tr!("Pane head"), tr!(terminal_page::PANE_HEAD_ABOUT).to_string(), terminal_page::PANE_HEAD_WORDS, None),
                // The block of the looks, one strip for each mode (`theme_pair.rs`): after the last row of the look's own and before the list of the person's own looks (the page's order, `terminal_page.rs`).
                (tr!("Color schemes"), String::new(), theme_carousel::WORDS, None),
                // The one switch of the extended palette stands right after the block (the page's order, `terminal_page.rs`).
                (tr!("Extended palette"), tr!(terminal_page::EXTENDED_PALETTE.0).to_string(), terminal_page::EXTENDED_PALETTE.1, None),
                // The list of the looks a person made or brought: after the rows of the window's look and before the import (the page's order, `terminal_page.rs`). It is a block of the page, which
                // keeps its sentence inside the block and gives the search no line of its own, as the import below does not.
                (tr!("Your schemes"), String::new(), own_themes::WORDS, None),
                // Before `Import settings`, in the card `Import` (the page's order, `terminal_page.rs`).
                (tr!("Import theme"), tr!(theme_import::ABOUT).to_string(), theme_import::WORDS, None),
                (tr!("Import settings"), tr!(terminal_page::IMPORT_SETTINGS_ABOUT).to_string(), terminal_page::IMPORT_SETTINGS_WORDS, None),
                ];
                // The row `Text smoothing` is a Mac's, after `Text contrast` (the page's order, `terminal_page.rs`).
                if cfg!(target_os = "macos") {
                    let at = rows.iter().position(|(title, ..)| *title == tr!("Text contrast")).map_or(rows.len(), |row| row + 1);
                    rows.insert(at, (tr!("Text smoothing"), tr!(terminal_page::TEXT_SMOOTHING_ABOUT).to_string(), terminal_page::TEXT_SMOOTHING_WORDS, None));
                }
                // The card `Tab behaviour` (his A1163d: six rows that stood on the Rail page) stands after `Tab icon count`, the last row of the card of the icons (the page's order, `terminal_page.rs`).
                let at = rows.iter().position(|(title, ..)| *title == tr!("Tab icon count")).map_or(rows.len(), |row| row + 1);
                let behaviour = [
                    rail_page::IDLE_ROW,
                    rail_page::EACH_ROW,
                    // What a tab says of how its agent stands, the dot and the words as one choice (b3179, b3318): the page puts it in its first card (`FIRST_CARD_ROWS`).
                    (tr!("Tab status"), tr!(terminal_page::TAB_STATUS_ABOUT), terminal_page::TAB_STATUS_WORDS),
                    rail_page::FILL_ROW,
                    rail_page::numbers_row(),
                    rail_page::BOUNCE_ROW,
                ];
                rows.splice(at..at, Self::pack_searchable(&behaviour));
                // The row `Scene parallax` stands right under `Empty Thread background` while the background is the scene of a plugin that offers steps (`scene_rows.rs`).
                let at = rows.iter().position(|(title, ..)| *title == tr!("Thread background")).map_or(rows.len(), |row| row + 1);
                rows.splice(at..at, self.scene_follow_searchable());
                // The page puts seven rows first and the rest in the folds of `appearance_folds.rs`: the table follows.
                appearance_folds::plan(rows, &terminal_page::FIRST_CARD_ROWS)
            }
            Page::Notifications => {
                let mut entries = vec![
                    (tr!("Banners"), tr!("All banners at once, while you are elsewhere").to_string(), "notifications alerts banner", None),
                    (tr!("Dock badge"), tr!(crate::os_words::system_words(tr_const!("The number on the Dock icon, for the states ticked under Badge"))).to_string(), "badge dock icon count number red asks waiting not in front", None),
                    (tr!("Sound volume"), notify_grid::sound_volume_about().to_string(), notify_grid::SOUND_VOLUME_WORDS, None),
                    (tr!("Mute in Focus"), tr!(page_words::FOCUS_MUTE_ABOUT).to_string(), page_words::FOCUS_MUTE_WORDS, None),
                    (tr!("Notification position"), notify_grid::notice_position_about().to_string(), notify_grid::NOTICE_POSITION_WORDS, None),
                    (
                        tr!("Test notification"),
                        notify_grid::test_notification_about(self.config.notifications.enabled).to_string(),
                        notify_grid::TEST_NOTIFICATION_WORDS,
                        None,
                    ),
                    notify_grid::searchable(),
                ];
                // The line that says macOS has refused banners stands under Banners while it does (`banners_refused_row`).
                entries.splice(1..1, self.banners_refused_searchable());
                // Under Banners that are off nothing of theirs stands (`calm::dependents`); the flash of a pane needs no banner and so stands in either case.
                let (banners, fold) = (self.config.notifications.enabled, Some(notifications_page::TERMINAL_ID));
                if banners {
                    entries.push((tr!("Bell banner"), tr!("A program\u{2019}s bell, while you are elsewhere").to_string(), "beep sound", fold));
                }
                entries.push((tr!("Bell flash"), tr!(page_words::VISUAL_BELL_ABOUT).to_string(), page_words::VISUAL_BELL_WORDS, fold));
                if banners {
                    entries.extend([
                        (tr!("Messages from programs"), tr!("A program\u{2019}s own notifications, while you are elsewhere").to_string(), "osc escape sequence", fold),
                        (tr!("Long commands"), tr!("Tells you if it ran this long").to_string(), "finished long running command", fold),
                        (
                            tr!("Exit code banner"),
                            tr!("Adds the exit code, in shells that say where commands are").to_string(),
                            "notify notification tell exit status code failed failure worked command banner shell marks terminal background",
                            fold,
                        ),
                    ]);
                }
                let fold = Some(notifications_page::AGENTS_ID);
                if banners {
                    entries.extend([
                        (tr!("Agent goes quiet"), tr!("Done or waiting, after this long").to_string(), "idle waiting silent", fold),
                        (tr!("Buttons on banners"), tr!(page_words::BANNER_BUTTONS_ABOUT).to_string(), page_words::BANNER_BUTTONS_WORDS, fold),
                        (tr!("Limit reset banner"), tr!(page_words::LIMIT_RESET_ABOUT).to_string(), page_words::LIMIT_RESET_WORDS, fold),
                    ]);
                }
                entries.push((tr!("Continue after reset"), tr!(page_words::LIMIT_GO_ON_ABOUT).to_string(), page_words::LIMIT_GO_ON_WORDS, fold));
                entries.push((tr!(page_words::LIMIT_NEAR), tr!(page_words::LIMIT_NEAR_ABOUT).to_string(), page_words::LIMIT_NEAR_WORDS, fold));
                entries
            }
            Page::Shortcuts => {
                // The first card, in the order the page draws it: the keys that work from any app and the switch of the Quick Terminal.
                let mut entries = vec![(
                    shortcut_name(Shortcut::Window),
                    shortcut_detail(Shortcut::Window, tr!("Works from any app. Press it again to hide Cursio")),
                    "hotkey global summon window",
                    None,
                )];
                // The switch that a PC's page begins with (`pc_keys_row`) is found as the rows are.
                if mac_only::windows_here() {
                    entries.insert(0, (tr!("Global keys"), tr!(PC_KEYS_ABOUT).to_string(), PC_KEYS_WORDS, None));
                }
                entries.extend([
                    (
                        shortcut_name(Shortcut::QuickEntry),
                        shortcut_detail(Shortcut::QuickEntry, tr!("A field over every window: words, a file or a picture to an agent")),
                        "hotkey global quick entry bar prompt field send agent",
                        None,
                    ),
                    (
                        shortcut_name(Shortcut::Agents),
                        shortcut_detail(Shortcut::Agents, tr!(ANSWER_AGENTS_SAYS)),
                        "hotkey global rail inbox card waiting",
                        None,
                    ),
                    (
                        shortcut_name(Shortcut::NextWaiting),
                        shortcut_detail(Shortcut::NextWaiting, tr!(NEXT_WAITING_SAYS)),
                        "hotkey global rail jump next waiting agent asks finished failed longest cycle",
                        None,
                    ),
                    (
                        shortcut_name(Shortcut::Region),
                        shortcut_detail(Shortcut::Region, tr!("Draw a frame; the picture goes to the agent")),
                        "hotkey global region screenshot picture capture frame point at the screen",
                        None,
                    ),
                    self.quick_terminal_switch_searchable(),
                ]);
                // The panel's rows are in their own fold, under its switch, while it is on; then what is behind `More`, and last the box and the commands.
                entries.extend(self.quick_terminal_rest_searchable());
                let more = Some(keyboard_page::MORE_ID);
                // Where the page draws no row for the click on the menu bar icon (`Show app icon: Dock only`) the search finds none either.
                if general_page::menu_bar_click_applies(&self.config) {
                    entries.push((
                        tr!("Menu bar click"),
                        tr!(crate::os_words::system_words(tr_const!("Left click: quick entry bar or menu. Right click: menu. Option: show or hide the window"))).to_string(),
                        "menu bar icon click left right quick entry bar menu status item",
                        more,
                    ));
                }
                if self.config.region.enabled && !mac_only::windows_here() {
                    entries.push((tr!(keyboard_page::TALK_TITLE), tr!(keyboard_page::TALK_ABOUT).to_string(), "voice microphone region screenshot", more));
                }
                entries.extend(keyboard_page::more_entries(&self.config));
                entries.extend(keyboard_page::entries());
                entries.extend(keyboard_page::extra_entries(&self.config.keys));
                entries
            }
            Page::Dictation => {
                let mut entries = vec![(tr!("Dictation"), tr!(dictation_page::main_about()).to_string(), "voice talk microphone speech", None)];
                // Under a switch that is off nothing stands (`calm::dependents`); the rows that only typed dictation reads are not found on Windows (`mac_only::ABSENT`, taken out below).
                if !self.config.voice.enabled {
                    if cfg!(target_os = "macos") { entries.push((tr!(voice_terms_page::PIPER_TITLE), String::new(), voice_terms_page::ENGINE_WORDS, None)); entries.push((tr!(voice_terms_page::PLAN_TITLE), String::new(), voice_terms_page::ENGINE_WORDS, None)); }
                    if cfg!(any(target_os = "macos", windows)) { entries.push((tr!(voice_terms_page::SERVICE_TITLE), String::new(), voice_terms_page::ENGINE_WORDS, None)); }
                    entries.push((tr!(voice_terms_page::ENGINE_TITLE), String::new(), voice_terms_page::ENGINE_WORDS, None));
                    entries.push((tr!(dictation_page::LANGUAGE_TITLE), tr!(LANGUAGE_DETAIL).to_string(), LANGUAGE_WORDS, None));
                    entries.push((tr!(speech_rows::VOICE_TITLE), tr!(speech_rows::voice_about()).to_string(), speech_rows::VOICE_WORDS, None));
                    entries.push((tr!(speech_rows::SPEED_TITLE), tr!(speech_rows::SPEED_ABOUT).to_string(), speech_rows::SPEED_WORDS, None));
                }
                if self.config.voice.enabled {
                    entries.push((
                        shortcut_name(Shortcut::Dictation),
                        shortcut_detail(Shortcut::Dictation, ""),
                        "hotkey global voice talk microphone speech",
                        None,
                    ));
                    match &self.access {
                        Access::Ready => {}
                        Access::Undecided => entries.push((
                            tr!("Microphone and speech"),
                            tr!("macOS has not been asked yet: it asks the first time you dictate, or now").to_string(),
                            "permission allow access",
                            None,
                        )),
                        Access::Refused(why) => {
                            entries.push((tr!("Microphone and speech"), why.clone(), "permission denied access", None));
                        }
                    }
                    if cfg!(target_os = "macos") { entries.push((tr!(voice_terms_page::PIPER_TITLE), String::new(), voice_terms_page::ENGINE_WORDS, None)); entries.push((tr!(voice_terms_page::PLAN_TITLE), String::new(), voice_terms_page::ENGINE_WORDS, None)); }
                    if cfg!(any(target_os = "macos", windows)) { entries.push((tr!(voice_terms_page::SERVICE_TITLE), String::new(), voice_terms_page::ENGINE_WORDS, None)); }
                    entries.push((tr!(voice_terms_page::ENGINE_TITLE), String::new(), voice_terms_page::ENGINE_WORDS, None));
                    entries.extend([
                        (tr!(dictation_page::LANGUAGE_TITLE), tr!(LANGUAGE_DETAIL).to_string(), LANGUAGE_WORDS, None),
                        (tr!(dictation_page::MICROPHONE_TITLE), tr!(INPUT_DETAIL).to_string(), INPUT_WORDS, None),
                        (tr!(speech_rows::VOICE_TITLE), tr!(speech_rows::voice_about()).to_string(), speech_rows::VOICE_WORDS, None),
                        (tr!(speech_rows::SPEED_TITLE), tr!(speech_rows::SPEED_ABOUT).to_string(), speech_rows::SPEED_WORDS, None),
                    ]);
                    // The recognizer on this computer has rows only where it is offered, chosen or has a model on the disk.
                    if self.local_speech_shown() {
                        entries.extend(speech_local::searchable());
                    }
                    // The card that tries the voice stands under the microphone, before the fold.
                    if dictation_test::offered() {
                        entries.push(dictation_test::searchable());
                    }
                    entries.extend([
                        (tr!(dictation_page::KEY_MODE_TITLE), String::new(), dictation_page::KEY_MODE_WORDS, Some(dictation_page::MORE_ID)),
                        (tr!(dictation_page::SEND_TITLE), tr!(page_words::SENDS_DICTATED).to_string(), dictation_page::SEND_WORDS, Some(dictation_page::MORE_ID)),
                        (
                            tr!(dictation_page::CALL_MODE_TITLE),
                            tr!(dictation_page::call_mode_about()).to_string(),
                            dictation_page::CALL_MODE_WORDS,
                            Some(dictation_page::MORE_ID),
                        ),
                        (
                            tr!(dictation_page::device_title()),
                            tr!(dictation_page::device_about()).to_string(),
                            dictation_page::DEVICE_WORDS,
                            Some(dictation_page::MORE_ID),
                        ),
                        (tr!(send_words_row::SEND_WORDS_TITLE), self.send_words_line(), send_words_row::SEND_WORDS_WORDS, Some(dictation_page::MORE_ID)),
                        (tr!(voice_terms_page::TERMS_TITLE), String::new(), voice_terms_page::TERMS_WORDS, Some(dictation_page::MORE_ID)),
                    ]);
                    // Drawn where a recognizer on this computer is there to hear the sound again (`dictation_more`).
                    if self.local_speech_shown() {
                        entries.push((tr!(dictation_page::KEEP_TITLE), tr!(dictation_page::KEEP_ABOUT).to_string(), dictation_page::KEEP_WORDS, Some(dictation_page::MORE_ID)));
                    }
                }
                if cfg!(any(target_os = "macos", windows)) {
                    entries.extend([tr!(voice_models::CONVERSATION), tr!(voice_models::QUESTIONS), tr!(voice_models::WINDOW), tr!(voice_models::BUTTONS)]
                        .map(|title| (title, String::new(), voice_models::WORDS, None)));
                }
                entries
            }
            Page::Projects => self.projects_searchable(),
            Page::Terminal => terminal_folds::plan(
                vec![
                // The sample under the tabs: it is on the page before any group (`terminal_sample.rs`).
                (
                    tr!("Terminal sample"),
                    String::new(),
                    "terminal sample preview font text numbers cursor shape blink trail selection colors theme press click try pane",
                    None,
                ),
                terminal_folds::group(tr!("Copy and paste")),
                (
                    tr!("Copy on select"),
                    tr!("Copies selected text to the clipboard when you let go of the mouse").to_string(),
                    "clipboard mouse selected text is copied as soon as you let go",
                    None,
                ),
                (tr!("Flash copied text"), tr!(terminal_page::COPY_FLASH.0).to_string(), terminal_page::COPY_FLASH.1, None),
                (
                    tr!("Confirm multi-line paste"),
                    tr!("Confirms multi-line pastes when bracketed paste is off").to_string(),
                    "paste confirm multiline multiple lines warning bracketed paste shell safety ask before pasting several",
                    None,
                ),
                (
                    tr!("Let programs copy"),
                    tr!(crate::os_words::system_words(tr_const!("tmux and vim over ssh copy to this Mac, only while you are in their pane"))).to_string(),
                    "clipboard osc 52 paste copy program programs tmux vim ssh remote write off allow escape sequence",
                    None,
                ),
                (tr!("Web links"), tr!("Where a click on a web link in a pane opens it").to_string(), trusted_links::WEB_LINKS_WORDS, None),
                (tr!("App links"), tr!(trusted_links::APP_LINKS.0).to_string(), trusted_links::APP_LINKS.1, None),
                terminal_folds::group(tr!("Trusted links")),
                (tr!("Trusted links"), String::new(), trusted_links::TRUSTED_LINKS_WORDS, None),
                terminal_folds::group(tr!("Keyboard")),
                (tr!(crate::os_words::system_words(tr_const!("Option as Meta"))), tr!(terminal_page::OPTION_KEY.0).to_string(), terminal_page::OPTION_KEY.1, None),
                (tr!("Secure Keyboard Entry"), terminal_page::secure_about().to_string(), terminal_page::SECURE_WORDS, None),
                (tr!(crate::os_words::system_words(tr_const!("Option-click moves cursor"))), tr!(terminal_page::ALT_CLICK.0).to_string(), terminal_page::ALT_CLICK.1, None),
                terminal_folds::group(tr!("Display")),
                (tr!("Prefer generated titles"), tr!(terminal_page::TAB_TITLE.0).to_string(), terminal_page::TAB_TITLE.1, None),
                (
                    tr!("Fix low contrast"),
                    tr!("Lifts text that blends into its background").to_string(),
                    "contrast readable illegible dim dark colour color floor minimum contrast make hard read colors",
                    None,
                ),
                (tr!("Force theme palette"), tr!(terminal_page::FORCE_PALETTE.0).to_string(), terminal_page::FORCE_PALETTE.1, None),
                (tr!("Padding"), tr!(terminal_page::PADDING.0).to_string(), terminal_page::PADDING.1, None),
                terminal_folds::group(tr!("Scrolling")),
                (tr!("Smooth scrolling"), tr!(terminal_page::SMOOTH_SCROLL.0).to_string(), terminal_page::SMOOTH_SCROLL.1, None),
                (tr!("Overscroll"), tr!(terminal_page::OVERSCROLL.0).to_string(), terminal_page::OVERSCROLL.1, None),
                (tr!("Scroll speed"), terminal_page::scroll_speed_words().0.to_string(), terminal_page::scroll_speed_words().1, None),
                (tr!("Scrollbar"), tr!(terminal_page::SCROLLBAR.0).to_string(), terminal_page::SCROLLBAR.1, None),
                (
                    tr!("Scrollback lines"),
                    tr!("From the next start").to_string(),
                    "history lines buffer scroll back memory output each pane keeps more lines use more memory",
                    None,
                ),
                terminal_folds::group(tr!("Commands")),
                (tr!(terminal_command_row::TERMINAL_COMMAND_TITLE), self.terminal_command_words(), terminal_command_row::TERMINAL_COMMAND_WORDS, None),
                (
                    tr!(command_row::COMMAND_LINE_TITLE),
                    self.command_line.view().detail,
                    command_row::COMMAND_LINE_WORDS,
                    None,
                ),
                (
                    tr!("Command suggestions"),
                    crate::keymap::typeahead_keys::about().to_string(),
                    "suggest autosuggest complete history inline grey gray continue warp fish show rest of a command",
                    None,
                ),
                (
                    tr!("Completion menu"),
                    tr!("Press Tab at a prompt to choose from a list").to_string(),
                    "tab complete completion menu list flags subcommands options folders warp zsh fish arrows enter escape",
                    None,
                ),
                (
                    tr!("Shell integration"),
                    tr!("Marks and jumping between prompts need it; applies to new panes").to_string(),
                    "shell integration prompts commands start end zsh bash fish startup file osc 133 cmd up down jump between prompts running shell keeps let shells say where",
                    None,
                ),
                (
                    tr!("Mark each command"),
                    tr!("A tick in the margin shows how it ended; Copy and more on hover").to_string(),
                    "command blocks marks margin tick strip each command exit status copy command copy output select output fix with agent rerun gutter",
                    None,
                ),
                (
                    tr!("Fold old prompts"),
                    tr!("A prompt of several lines shrinks to one once its command has run").to_string(),
                    "transient prompts fold collapse compact old prompt one line multi line starship powerlevel10k pure history header",
                    None,
                ),
                (tr!("Instant remote echo"), tr!(terminal_page::REMOTE_ECHO.0).to_string(), terminal_page::REMOTE_ECHO.1, None),
                terminal_folds::group(tr!("Terminal font")),
                (
                    tr!("Font"),
                    String::new(),
                    "font family typeface monospace menlo monaco mono jetbrains fira courier terminal every pane",
                    None,
                ),
                (tr!("Font size"), String::new(), "font size zoom bigger smaller terminal text what every pane uses", None),
                (
                    tr!("Line height"),
                    tr!("1.00 is the default; box lines still join").to_string(),
                    "font line height spacing leading gap rows terminal one line to the next",
                    None,
                ),
                (
                    tr!("Ligatures"),
                    tr!("Joins -> => != where the font has them").to_string(),
                    "font ligatures ligature arrows programming code calt terminal forms jetbrains mono fira code cascadia never across a change of colour color nor at the cursor",
                    None,
                ),
                terminal_folds::group(tr!("Spacing and weight")),
                (tr!("Font style"), tr!(terminal_page::FONT_STYLE.0).to_string(), terminal_page::FONT_STYLE.1, None),
                (tr!("Stroke weight"), tr!(terminal_page::STROKE_WEIGHT.0).to_string(), terminal_page::STROKE_WEIGHT.1, None),
                (tr!("Cell width"), tr!(terminal_page::CELL_WIDTH.0).to_string(), terminal_page::CELL_WIDTH.1, None),
                // After `Cell width` (the page's order, `terminal_page.rs`).
                (tr!("Bold and italic"), tr!(terminal_page::BOLD_ITALIC.0).to_string(), terminal_page::BOLD_ITALIC.1, None),
                (
                    tr!("Fallback fonts"),
                    tr!(terminal_page::FALLBACK_ABOUT).to_string(),
                    "font fallback symbols nerd powerline icons emoji missing glyph tofu terminal",
                    None,
                ),
                // The card under the font (the page's order, `terminal_page.rs`).
                terminal_folds::group(tr!("Code")),
                (tr!("Code font"), tr!(terminal_page::CODE_FONT.0).to_string(), terminal_page::CODE_FONT.1, None),
                (tr!("Code size"), tr!(terminal_page::CODE_SIZE.0).to_string(), terminal_page::CODE_SIZE.1, None),
                terminal_folds::group(tr!("Cursor")),
                (tr!("Cursor"), tr!(terminal_page::CURSOR_SHAPE.0).to_string(), terminal_page::CURSOR_SHAPE.1, None),
                (tr!("Blink"), tr!(terminal_page::CURSOR_BLINK.0).to_string(), terminal_page::CURSOR_BLINK.1, None),
                (tr!("Blink interval"), tr!(terminal_page::CURSOR_BLINK_INTERVAL.0).to_string(), terminal_page::CURSOR_BLINK_INTERVAL.1, None),
                (tr!("Fade"), tr!(terminal_page::CURSOR_FADE.0).to_string(), terminal_page::CURSOR_FADE.1, None),
                (tr!("Cursor trail"), tr!(terminal_page::CURSOR_TRAIL.0).to_string(), terminal_page::CURSOR_TRAIL.1, None),
                (tr!("Trail style"), tr!(terminal_page::TRAIL_STYLE.0).to_string(), terminal_page::TRAIL_STYLE.1, None),
                (tr!("Cursor glow"), tr!(terminal_page::CURSOR_GLOW.0).to_string(), terminal_page::CURSOR_GLOW.1, None),
                (tr!("Smooth cursor movement"), tr!(terminal_page::CURSOR_GLIDE.0).to_string(), terminal_page::CURSOR_GLIDE.1, None),
                terminal_folds::group(tr!("Pane colors")),
                (tr!("Match program background"), tr!(terminal_page::MATCH_BACKGROUND.0).to_string(), terminal_page::MATCH_BACKGROUND.1, None),
                (tr!("Match the head"), tr!(terminal_page::MATCH_HEAD.0).to_string(), terminal_page::MATCH_HEAD.1, None),
                (tr!("Padding color"), tr!(terminal_page::PADDING_COLOUR.0).to_string(), terminal_page::PADDING_COLOUR.1, None),
                (tr!("Use Display P3"), tr!(terminal_page::DISPLAY_P3.0).to_string(), terminal_page::DISPLAY_P3.1, None),
                terminal_folds::group(tr!("Selection")),
                (tr!("Round selection corners"), tr!(selection_rows::SELECTION_ROUND.0).to_string(), selection_rows::SELECTION_ROUND.1, None),
                (tr!("Reversed selection"), tr!(selection_rows::SELECTION_REVERSE_ABOUT).to_string(), selection_rows::SELECTION_REVERSE_WORDS, None),
                (tr!("Selection colors"), String::new(), selection_rows::SELECTION_COLOURS_WORDS, None),
                terminal_folds::group(tr!("Panes")),
                (tr!("Keep panes even"), tr!(pane_rows::AUTOBALANCE.0).to_string(), pane_rows::AUTOBALANCE.1, None),
                (tr!("Buttons at rest"), tr!(pane_rows::PANE_BUTTONS_REST_ABOUT).to_string(), pane_rows::PANE_BUTTONS_REST_WORDS, None),
                (tr!("Fade inactive panes"), tr!(pane_rows::FADE.0).to_string(), pane_rows::FADE.1, None),
                (tr!("Put-away windows"), tr!(pane_rows::PUT_AWAY.0).to_string(), pane_rows::PUT_AWAY.1, None),
                terminal_folds::group(tr!("Active pane")),
                (tr!("Highlight active pane"), tr!(pane_rows::BORDER_ON_ABOUT).to_string(), pane_rows::BORDER_ON_WORDS, None),
                (tr!("Focus follows mouse"), tr!(pane_rows::FOCUS_MOUSE.0).to_string(), pane_rows::FOCUS_MOUSE.1, None),
                terminal_folds::group(tr!("Pane surface")),
                (tr!("Panes stand on"), tr!(sheet_rows::SURFACE.0).to_string(), sheet_rows::SURFACE.1, None),
                (tr!("Sheet lines"), tr!(sheet_rows::LINES.0).to_string(), sheet_rows::LINES.1, None),
                terminal_folds::group(tr!("History")),
                (
                    tr!("Save pane history"),
                    tr!("Restores the last 5,000 lines after a restart; off deletes them").to_string(),
                    "scrollback history save disk persist restore restart crash lines private colours colors folder only you can read keep each",
                    None,
                ),
                (tr!("Record agent panes"), tr!(terminal_page::PANE_TAPE.0).to_string(), terminal_page::PANE_TAPE.1, None),
                (tr!("Show recent paths"), tr!(terminal_page::RECENT_PATHS.0).to_string(), terminal_page::RECENT_PATHS.1, None),
                (tr!("History file"), tr!(terminal_page::HISTORY_FILE_ABOUT).to_string(), "history file histfile path commands where zsh bash fish", None),
                ],
            ),
            // The page of the agents is four tabs, and a search looks through all of them in the order of the tabs (`agents_entries`): a hit goes to the tab that holds it.
            Page::Agents => self.agents_searchable(),
            Page::Rail => {
                // The five rows behind `Advanced` are found as the rows they are, and a search that goes to one opens the fold.
                let more = Some(rail_page::MORE_ID);
                let row = |(title, detail, words): (&'static str, &'static str, &'static str), group| (tr!(title), tr!(detail).to_string(), words, group);
                vec![
                    row(rail_page::SHOW_ROW, None),
                    row(rail_page::SIDE_ROW, None),
                    (tr!(rail_page::OUTSIDE_TITLE), rail_page::outside_about().to_string(), rail_page::OUTSIDE_WORDS, None),
                    row(rail_page::POSITION_ROW, more),
                    row(rail_page::UNDO_ROW, more),
                    row(rail_page::TILE_KEYS_ROW, more),
                    row(rail_page::HAPTICS_ROW, more),
                    row(rail_page::PEEKS_ROW, more),
                ]
            }
            Page::Customize => self.customize_searchable(),
            Page::Tools => self.tools_searchable(),
            Page::Computers => {
                let words = page_words::COMPUTERS_WORDS;
                let more = Some(computers::MORE_ID);
                let mut rows = vec![
                    (tr!("Your computers"), String::new(), words, None),
                    (tr!("Add a computer"), String::new(), words, None),
                    (page_words::name_this_computer(), self.this_mac_name_words(), this_mac_name_row::THIS_MAC_NAME_WORDS, more),
                ];
                // The row `Only online` stands once the list has a computer (`computers_items`): the table has it under the same condition.
                if !self.config.machines.is_empty() {
                    rows.push((tr!("Only online"), computers::only_online_about().to_string(), computers::ONLY_ONLINE_WORDS, more));
                }
                // The block of the agent stands with no computer too, after that row where there is one (`computers_items`).
                rows.push((tr!("SSH agent"), tr!("Where ssh finds your keys").to_string(), ssh_agent_block::SSH_AGENT_WORDS, more));
                rows
            }
            Page::Schedules => self.schedules_searchable(),
            Page::Plugins => {
                if !self.plugins.known {
                    return vec![(
                        tr!("Plugins"),
                        String::new(),
                        "plugins plugin small programs commands chips tabs extensions older server app quit end sessions",
                        None,
                    )];
                }
                let mut entries = Vec::new();
                if self.plugins.asking.as_ref().is_some_and(|asking| self.plugins.list.iter().any(|plugin| &plugin.id == asking)) {
                    entries.push((tr!("Turn on a plugin"), String::new(), "plugins turn on enable trust approve code runs account", None));
                }
                if self.plugins.removing.as_ref().is_some_and(|removing| self.plugins.list.iter().any(|plugin| &plugin.id == removing)) {
                    entries.push((
                        tr!("Remove a plugin"),
                        String::new(),
                        "plugins remove delete uninstall take away folder approval settings data",
                        None,
                    ));
                }
                if self.plugins.list.is_empty() {
                    entries.push((tr!("No plugins yet"), String::new(), "plugins none empty folder config cursio plugins new", None));
                } else {
                    entries.push((tr!(plugins_list::INSTALLED_TITLE), String::new(), plugins_list::INSTALLED_WORDS, None));
                }
                entries.push((tr!("Add a plugin"), tr!(plugins_get::ADD_HINT).to_string(), plugins_get::GET_WORDS, None));
                entries.push((tr!("Write one"), tr!("An agent writes it for you").to_string(), plugins_list::NEW_WORDS, None));
                if !self.plugins.catalog_entries.is_empty() {
                    entries.push((tr!(plugins_list::CATALOGUE_TITLE), String::new(), plugins_list::CATALOGUE_WORDS, None));
                }
                let more = Some(plugins_page::MORE_ID);
                entries.push((tr!("Reload all"), tr!("Reads every plugin from its folder again").to_string(), plugins_list::RELOAD_WORDS, more));
                entries.push((tr!("Check for updates"), tr!("Looks at where each plugin came from").to_string(), plugins_list::CHECK_WORDS, more));
                entries.push((tr!("For plugin authors"), tr!("How a plugin is written and what it may fill").to_string(), plugins_list::AUTHORS_WORDS, more));
                entries
            }
            // The pages that are parts of the cards of the agents have no rows of their own: what they held is found on the page of the agents.
            Page::Subscriptions | Page::Accounts => Vec::new(),
            Page::About => self.about_searchable(),
            Page::Diagnostics => self.diagnostics_searchable(),
            Page::Permissions => self.permissions_searchable(),
            Page::PcSetup => self.pc_setup_searchable(),
            Page::Updates => self.updates_searchable(),
        }
    }

    /// The rows of every page that go with what is typed, grouped under the pages, the page of the best row first and the best
    /// first in each. A row that two pages have is told once. A block (a list, a form) is looked for by what it is called.
    fn found_rows(&self, query: &str) -> Vec<Found> {
        struct Known {
            page: Page,
            title: &'static str,
            detail: String,
            /// What the row keeps for being found: its own words and the synonyms of its line in `rows.tsv`.
            keywords: String,
            group: Option<&'static str>,
        }
        let mut known: Vec<Known> = Vec::new();
        // The Accounts page and the page of the plans are not looked through: what they held is found on the page of the agents, where the card of each agent has it.
        for page in Page::ALL.into_iter().filter(|page| agent_card::landing(*page) == *page) {
            for (title, detail, words, group) in self.searchable_of(page) {
                if !known.iter().any(|other| other.title == title) {
                    let keywords = format!("{words} {}", rows::synonyms_of(page, title)).trim().to_string();
                    known.push(Known { page, title, detail, keywords, group });
                }
            }
        }
        let entries: Vec<settings_search::Entry> = known
            .iter()
            .map(|one| settings_search::Entry { page: one.page.title(), label: one.title, detail: &one.detail, keywords: &one.keywords })
            .collect();
        let found: Vec<Found> = settings_search::rank(query, &entries)
            .into_iter()
            .map(|hit| {
                let one = &known[hit.index];
                Found {
                    page: one.page,
                    title: one.title,
                    detail: SharedString::from(one.detail.clone()),
                    card: if hit.marks.is_empty() { result_cards::card_of(one.page, one.title) } else { None },
                    marks: hit.marks,
                    group: one.group,
                    aim: None,
                }
            })
            .collect();
        // Under the names of the pages, the page of the best hit first and the best first within each: what a person looks for is
        // under the first name, and not under whichever page stands highest in the list.
        let ranked = settings_search::best_page_first(found, |hit| hit.page);
        // A page that is called what was typed (from three letters) comes before all of them: "terminal" is the Terminal page, and
        // then the rows of other pages that say the word (P3-12 of the third audit).
        let typed = query.trim().to_lowercase();
        let called = (typed.chars().count() >= 3)
            .then(|| Page::ALL.into_iter().filter(|page| agent_card::landing(*page) == *page).find(|page| page.title().to_lowercase().starts_with(&typed)))
            .flatten();
        let rows: Vec<Found> = match called {
            Some(called) => {
                let (named, rest): (Vec<Found>, Vec<Found>) = ranked.into_iter().partition(|hit| hit.page == called);
                named.into_iter().chain(rest).collect()
            }
            None => ranked,
        };
        // The commands that differ in a number or a direction (`Go to tab 1` to `Go to tab 9`) are one result, so that a word that many of them have is not a wall of them.
        let rows = keyboard_page::one_result_for_each_family(rows);
        // The Keyboard page has a row for each command, so a word that many commands share (`tab`, `pane`) would list them before any setting: its rows stand after the other pages' unless what
        // was typed is the page's own name or the whole title of one of its commands.
        let meant = called == Some(Page::Shortcuts) || keyboard_page::is_meant(&typed, rows.iter().filter(|hit| hit.page == Page::Shortcuts).map(|hit| hit.title));
        let mut rows = settings_search::page_after_the_rest(rows, |hit| hit.page, &Page::Shortcuts, meant);
        // A page that no row of its own was found on but whose lead says the word comes last, as the page's name over its lead: what a person
        // types for what a page is for finds the page, and no row that stood before is moved (`page_leads::found_by_lead`).
        let by_lead = page_leads::found_by_lead(query, |page| rows.iter().any(|hit| hit.page == page));
        rows.extend(by_lead);
        rows
    }

    /// What was found, as lines to pick from: one line for each row, its name with the letters that were looked for written stronger, at the end of the line, quietly, the
    /// name of its page, and under the name the one line that the row says under it on its page, where it says one. The one the keyboard is on is lit. A page that was found by what
    /// it is for (not by a row) says its lead where a row's page would stand.
    #[inline(never)]
    fn result_rows(&self, found: &[Found], cx: &mut Context<Self>) -> Vec<AnyElement> {
        let theme = self.theme;
        let mut out = Vec::new();
        // One pitch for the whole list: a list where some hits say a line under their name and some say none is ragged, so every hit stands in the tall row as soon as one says a line.
        let tall = found.iter().any(|hit| hit.title != hit.page.title() && !hit.detail.trim().is_empty());
        for (n, hit) in found.iter().enumerate() {
            let chosen = n == self.cursor;
            let title = hit.title;
            // The letters are marked by their place among the characters; the text takes places among the bytes.
            let at: Vec<usize> = hit.title.char_indices().map(|(at, _)| at).chain(Some(hit.title.len())).collect();
            let strong = HighlightStyle {
                font_weight: Some(gpui_kit::FontWeight::BOLD),
                ..Default::default()
            };
            let marks: Vec<_> = hit
                .marks
                .iter()
                .filter(|mark| mark.end < at.len())
                .map(|mark| (at[mark.start]..at[mark.end], strong))
                .collect();
            let menu_at = self.result_menu.filter(|(open, _)| *open == n).map(|(_, at)| at);
            // The page's own line: its name is what was found, so the quiet words at the end are what it is for.
            let by_lead = hit.title == hit.page.title();
            let quiet = if by_lead { hit.detail.clone() } else { SharedString::from(hit.page.title()) };
            // What the row says under its name is said under it here too, in one line, so that a person sees why it was found and which of two like rows is meant; a page that was found
            // by what it is for has said its words already, at the end of its line.
            let under = (!by_lead).then(|| hit.detail.trim()).filter(|words| !words.is_empty()).map(|words| SharedString::from(words.to_string()));
            let line = div()
                .id(("settings-result", n))
                .w_full()
                .flex_none()
                .h(px(calm::row_height(tall)))
                .px(px(controls::MD))
                .shaped(Form::Control)
                .flex()
                .flex_col()
                .justify_center()
                .gap(px(1.0))
                .cursor_pointer()
                .when(chosen, |line| line.bg(controls::active_fill(&theme)))
                .when(!chosen, |line| controls::fade_fill(line, controls::hover_fill(&theme)))
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| this.open_result(n, window, cx)))
                // The right button offers the link of the row (`row_link.rs`).
                .on_mouse_down(
                    MouseButton::Right,
                    cx.listener(move |this, event: &MouseDownEvent, _, cx| {
                        this.result_menu = Some((n, event.position));
                        cx.notify();
                    }),
                )
                .child(
                    div()
                        .w_full()
                        .flex()
                        .items_center()
                        .gap(px(controls::MD))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .flex()
                                .items_center()
                                .gap(px(controls::SM))
                                .child(
                                    div()
                                        .min_w_0()
                                        .overflow_hidden()
                                        .whitespace_nowrap()
                                        .text_ellipsis()
                                        .text_size(px(calm::NAME_SIZE))
                                        .line_height(px(calm::NAME_LINE))
                                        .font_weight(crate::theme::medium())
                                        .text_color(theme.text)
                                        .child(StyledText::new(SharedString::from(title)).with_highlights(marks)),
                                )
                                // A bare word that was found through its card says which card: the other "Size" is not this one.
                                .when_some(hit.card, |title_line, card| {
                                    title_line.child(named(
                                        div().min_w_0().truncate().text_size(px(11.5)).text_color(theme.text_faint).child(card),
                                        move || format!("settings-result-{n}-card"),
                                    ))
                                }),
                        )
                        .child(named(
                            div()
                                .min_w_0()
                                .max_w(px(if by_lead { 320.0 } else { 140.0 }))
                                .overflow_hidden()
                                .whitespace_nowrap()
                                .text_ellipsis()
                                .text_size(px(calm::HINT_SIZE))
                                .line_height(px(calm::HINT_LINE))
                                .text_color(theme.text_faint)
                                .child(quiet),
                            move || format!("settings-result-{n}-page"),
                        )),
                )
                .when_some(under, |line, words| {
                    line.child(named(
                        div()
                            .w_full()
                            .min_w_0()
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .text_size(px(calm::HINT_SIZE))
                            .line_height(px(calm::HINT_LINE))
                            .text_color(theme.text_dim)
                            .child(words),
                        move || format!("settings-result-{n}-line"),
                    ))
                })
                .when_some(menu_at, |line, at| line.child(self.result_menu_layer(n, at, cx)));
            out.push(named(line, move || format!("settings-result-{n}")).into_any_element());
        }
        out
    }

    /// Goes to the row that was picked in the list of what was found: its page opens, the search is put away, and the row is
    /// lit for a moment where it is.
    fn open_result(&mut self, at: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(&(page, title, group)) = self.results_shown.get(at) else { return };
        // A line of a filter of the search is seen as its own project, or as all of them: a project that is gone from the window's list is not replaced by another one.
        if !self.arrive_as_found(at, cx) {
            return;
        }
        // A family of commands that was found as one goes to the first of them.
        let title = if page == Page::Shortcuts { keyboard_page::first_of_family(title).unwrap_or(title) } else { title };
        // What was typed, before the page puts the search away: it says whether the row that holds the hit is to be open. What was found in a group of advanced settings is shown there,
        // so the group is open.
        let typed = self.search.read(cx).text().to_lowercase();
        self.go_to_row(page, title, group, &typed, window, cx);
    }

    /// The row called `title` of `page`, which is open, is lit for a moment where it stands (a search that was gone to, a door of the palette and a link all end here), and the keyboard is the
    /// window's, or the row's where a key made the jump (`arrive_by_key`).
    fn light_row(&mut self, page: Page, title: &'static str, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.focus, cx);
        self.arrive_by_key(page, title, cx);
        self.flash_row(page, title, false, cx);
    }

    /// The row is lit now, and for `FLASH` after it. A row that the walk over the places put back (`still`) is lit where the person left the page: the page is not taken to it again.
    pub(super) fn flash_row(&mut self, page: Page, title: &'static str, still: bool, cx: &mut Context<Self>) {
        self.flash_epoch = self.flash_epoch.wrapping_add(1);
        let epoch = self.flash_epoch;
        let flash = Flash::new(page, title, epoch);
        if still {
            flash.scrolled.set(SCROLLS);
        }
        self.flash = Some(flash);
        self._flash_task = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(FLASH).await;
            let _ = this.update(cx, |this, cx| {
                this.flash = None;
                // What a reader was told of the row goes with its light, so that the same row found again is announced again.
                this.arrival.told = None;
                cx.notify();
            });
        }));
        cx.notify();
    }

    /// The keyboard goes to an end of what was found, or a page on, from the line that it was looked for in. Not used where nothing was found: the key is the line's then.
    fn result_list_key(&mut self, key: &'static str, cx: &mut Context<Self>) -> bool {
        if self.results_shown.is_empty() {
            return false;
        }
        self.cursor = controls::step(self.cursor, key, self.results_shown.len(), controls::PAGE);
        // The lines that were found are the children of the body, in order: the one that is lit is brought into sight, where a jump to an end would leave it out of it.
        self.scroll.scroll_to_item(self.cursor);
        cx.notify();
        true
    }

    /// The keyboard goes to the next or the previous line of what was found, round the ends as an arrow does everywhere (`controls::walk`: a held key stops at the end), and the line that
    /// it comes to is brought into sight, as it is for the keys of the ends and the pages (`result_list_key`).
    fn move_result(&mut self, key: &str, held: bool, cx: &mut Context<Self>) {
        let Some(to) = controls::walk(key, self.cursor, self.results_shown.len(), held) else { return };
        self.cursor = to;
        self.scroll.scroll_to_item(self.cursor);
        cx.notify();
    }

    /// The list of the settings window: what is looked for, the pages, and the file, in a card of its own at the left of the page, with the window's own buttons in the row at its head
    /// (a Mac's; the card keeps the row on every system, and it moves the window). The card is the window's panel (see-through where the look is Glass, as the first window's panels
    /// are), the page that is open is lit on it, and a group of pages has its name over its first page (`group_head`). When the window is narrow the card is a strip over the page
    /// instead, with the pages as chips that wrap, and no names; its first row keeps the room for the buttons at the left of the search.
    fn sidebar(&self, shape: Shape, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let searching = !self.search.read(cx).text().is_empty();
        let focused = self.search.read(cx).focus.is_focused(window);
        let focus = self.search.read(cx).focus.clone();
        let on = Tone::Panel;
        let panel = design::fill(&theme, on);
        let state = if focused { controls::FieldState::Focused } else { controls::FieldState::Rest };
        let search = named(
            controls::field_well(&theme, state)
                .id("search")
                .flex_none()
                .cursor_text()
                .on_mouse_down(MouseButton::Left, move |_: &MouseDownEvent, window, cx| {
                    window.focus(&focus, cx);
                    cx.stop_propagation();
                })
                .child(glyph(assets::SEARCH, controls::ICON, theme.text_dim))
                .child(div().flex_1().min_w_0().child(self.search.clone()))
                .when(searching, |row| {
                    row.child(named(
                        controls::small_button("search-clear", assets::CLOSE, theme).on(Tone::Sunken).on_click(cx.listener(
                            |this, _: &ClickEvent, window, cx| {
                                this.search.update(cx, |field, cx| field.clear(window, cx));
                                window.focus(&this.focus, cx);
                            },
                        )),
                        || "search-clear".to_string(),
                    ))
                }),
            || "search".to_string(),
        );
        let search = named(search, || "settings-search".to_string());
        // The wide list has the way to the file and the way to the docs in one row: a second row would take the last page of the list out of the biggest card.
        let shared = !shape.narrow;
        let open_config = self.config_link("open-config", on, shared, shared.then(|| rail_label::foot_words(window, tr!(keys::FILE_LINK))), cx);
        let open_docs = self.docs_link("open-docs", on, shared, cx);
        // The pages are one stop of the Tab key, whichever way they are laid out: the arrows go from one to the next inside it,
        // and the ring is on the page that is lit while the keyboard is there.
        let group = self.stop("pages", cx);
        let group_ring = self.ringed(&group);
        // The fold of the list is open when it was opened (or a page behind it was gone to), and while a search found something behind it.
        let behind_found = |counts: &[usize; Page::ALL.len()]| -> usize {
            Page::ALL.iter().enumerate().filter(|(_, page)| page.listed() && page.cluster() == calm::Cluster::Advanced).map(|(ix, _)| counts[ix]).sum()
        };
        let behind = if searching { behind_found(&self.counts) } else { 0 };
        let fold_open = self.pages_advanced || behind > 0;
        // What waits behind the fold is counted on the pages that it holds, and so on the fold's own line while it is shut: nowhere else says the number again.
        let fold_looks = if searching || fold_open { 0 } else { self.looks_behind_fold() };
        let toggle_fold = || {
            cx.listener(|this, _: &ClickEvent, window, cx| {
                this.pages_advanced = !this.pages_advanced;
                window.focus(&this.focus, cx);
                cx.notify();
            })
        };
        if shape.narrow {
            let mut chips: Vec<AnyElement> = Vec::new();
            for child in calm::children(fold_open) {
                match child {
                    calm::Child::Gap => {}
                    calm::Child::Fold => chips.push(
                        div()
                            .relative()
                            .flex_none()
                            .child(named(
                                controls::chip(
                                    "page-chip-advanced",
                                    if behind > 0 { format!("{} {behind}", tr!("Advanced")) } else { tr!("Advanced").to_string() },
                                    theme,
                                )
                                .on(on)
                                .selected(fold_open)
                                .when(fold_looks > 0, |chip| chip.child(named(count_badge::badge(fold_looks, &theme), || "page-advanced-badge".to_string())))
                                .on_click(toggle_fold()),
                                || "page-advanced".to_string(),
                            ))
                            .into_any_element(),
                    ),
                    calm::Child::Page(page) => {
                        let ix = Page::ALL.iter().position(|known| *known == page).unwrap_or(0);
                        let lit = page == self.page && !searching;
                        let looks = if searching { 0 } else { self.looks_wanted(page) };
                        let nothing_found = searching && self.counts[ix] == 0;
                        chips.push(
                            div()
                                .relative()
                                .flex_none()
                                .child(named(
                                    controls::chip(("page-chip", ix), chip_words(page.title(), searching, self.counts[ix]), theme)
                                        .on(on)
                                        .selected(lit)
                                        // A page with nothing found says it by its faint name alone, as the wide list does.
                                        .when(nothing_found, |chip| chip.tint(theme.text_faint))
                                        .when(looks > 0, |chip| chip.child(named(count_badge::badge(looks, &theme), move || format!("page-{}-badge", page.name()))))
                                        .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                                            this.go(page, window, cx);
                                            window.focus(&this.focus, cx);
                                        })),
                                    move || format!("page-{}", page.name()),
                                ))
                                .when(group_ring && lit, |chip| chip.child(keys::ring_over(&theme, Form::Chip.corner())))
                                .into_any_element(),
                        );
                    }
                }
            }
            // The first row of the strip is the one that the window's own buttons stand in the middle of (`LIGHTS_MIDDLE`): the room for them is at its left, and the search shares it
            // with the way to the file in a low window. The row over it is the top padding that puts its middle there.
            let reserve = if cfg!(target_os = "macos") { LIGHTS_RESERVE - controls::MD } else { 0.0 };
            let top = (LIGHTS_MIDDLE - MARGIN - crate::design::rhythm::CONTROL / 2.0).max(controls::XS);
            let first = |row: Div| {
                row.flex_none()
                    .flex()
                    .items_center()
                    .gap(px(controls::SM))
                    .child(div().w(px(reserve)).h(px(crate::design::rhythm::CONTROL)).flex_none())
            };
            // In a low window the strip is two lines: the search row with the way to the file beside it, and the pages in one row
            // that scrolls (a wheel or a trackpad moves it; the page that is open is brought into view).
            if shape.compact {
                return div()
                    .w_full()
                    .flex_none()
                    .flex()
                    .flex_col()
                    .gap(px(controls::SM))
                    .px(px(controls::SM))
                    .pt(px(top))
                    .pb(px(controls::SM))
                    .shaped(Form::Panel)
                    .bg(panel)
                    .children(crate::caption::drag_under_row())
                    .child(first(div().relative()).child(search.flex_1().min_w_0()).child(open_config))
                    .child(
                        div()
                            .id("settings-chips")
                            .w_full()
                            .flex_none()
                            .flex()
                            .items_center()
                            .gap(px(controls::XS))
                            .overflow_x_scroll()
                            .track_scroll(&self.stops.chips)
                            .track_focus(&group.tab_stop(true))
                            .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| this.pages_key(event, window, cx)))
                            .children(chips),
                    );
            }
            return div()
                .w_full()
                .flex_none()
                .flex()
                .flex_col()
                .gap(px(controls::SM))
                .px(px(controls::MD))
                .pt(px(top))
                .pb(px(controls::MD))
                .shaped(Form::Panel)
                .bg(panel)
                .children(crate::caption::drag_under_row())
                .child(first(div().relative()).child(search.flex_1().min_w_0()))
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap(px(controls::XS))
                        .track_focus(&group.tab_stop(true))
                        .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| this.pages_key(event, window, cx)))
                        .children(chips),
                )
                // Under the pages and not among them: it opens a file, and in the row of the pages it was read as one more page. The way to the docs is beside it.
                .child(div().flex_none().flex().items_center().gap(px(controls::XS)).child(open_config).child(open_docs));
        }
        if self.pages_follow.replace(false) {
            self.pages_scroll.scroll_to_item(calm::child_of(self.page, fold_open));
        }
        // A page is a row of its own: the one that is open is lit as a row of a list is, the one that is pointed at a little less.
        // While a search runs each says how many of its settings were found, and a page with none is the faintest. The nine entries stand in two
        // clusters with a gap between, and the rest of the pages are behind the line `Advanced`.
        let pages = calm::children(fold_open).into_iter().map(|child| match child {
            calm::Child::Gap => div().h(px(CLUSTER_GAP)).flex_none().into_any_element(),
            calm::Child::Fold => {
                named(
                    div()
                        .id("page-advanced")
                        .relative()
                        .w_full()
                        .h(px(PAGE_ROW))
                        .flex_none()
                        .px(px(controls::MD))
                        .flex()
                        .items_center()
                        .gap(px(controls::SM))
                        .shaped(Form::of_height(PAGE_ROW))
                        .cursor_pointer()
                        .text_size(px(13.0))
                        .text_color(theme.text_dim)
                        .lit_shaped(&theme, Lit::Row)
                        .on_click(toggle_fold())
                        // The chevron stands where the icon of a page does, so the word is under the names of the pages.
                        .child(div().size(px(controls::ICON)).flex_none().flex().items_center().justify_center().child(glyph(
                            if fold_open { assets::CHEVRON_DOWN } else { assets::CHEVRON_RIGHT },
                            controls::ICON_SMALL,
                            theme.text_faint,
                        )))
                        .child(div().min_w_0().overflow_hidden().whitespace_nowrap().child(tr!("Advanced")))
                        .when(fold_looks > 0, |row| row.child(named(count_badge::badge(fold_looks, &theme).ml_auto(), || "page-advanced-badge".to_string())))
                        .when(searching && behind > 0, |row| {
                            row.child(div().ml_auto().text_size(px(11.5)).text_color(theme.text_dim).child(SharedString::from(behind.to_string())))
                        }),
                    || "page-advanced".to_string(),
                )
                .into_any_element()
            }
            calm::Child::Page(page) => {
                let ix = Page::ALL.iter().position(|known| *known == page).unwrap_or(0);
                let active = page == self.page && !searching;
                let count = self.counts[ix];
                let none = searching && count == 0;
                // The sign and the words are one ink: quiet at rest, the text's own colour when the page is lit, the faintest for a page with nothing found.
                let ink = if active {
                    theme.text
                } else if none {
                    theme.text_faint
                } else {
                    theme.text_dim
                };
                let looks = if searching { 0 } else { self.looks_wanted(page) };
                named(
                    div()
                        .id(("page-item", ix))
                        .relative()
                        .w_full()
                        .h(px(PAGE_ROW))
                        .flex_none()
                        .px(px(controls::MD))
                        .flex()
                        .items_center()
                        .gap(px(controls::SM))
                        // A row of 24 points is a Chip's: the corner of a Control on this height was nearly a capsule, and the tile in it, two points in from its end, ran against that curve.
                        .shaped(Form::of_height(PAGE_ROW))
                        .cursor_pointer()
                        .text_size(px(13.0))
                        .text_color(ink)
                        .when(active, |row| row.bg(design::selected_row(&theme, on)))
                        .when(!active, |row| row.lit_shaped(&theme, Lit::Row))
                        .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                            this.go(page, window, cx);
                            window.focus(&this.focus, cx);
                        }))
                        .child(self.page_icon(page, ink, active, none))
                        .child(named(
                            div().min_w_0().overflow_hidden().whitespace_nowrap().child(SharedString::from(rail_label::shown(window, page.title(), looks > 0, searching && count > 0))),
                            move || format!("page-{}-label", page.name()),
                        ))
                        .when(looks > 0, |row| row.child(named(count_badge::badge(looks, &theme).ml_auto(), move || format!("page-{}-badge", page.name()))))
                        .when(group_ring && active, |row| row.child(keys::ring_over(&theme, Form::of_height(PAGE_ROW).corner())))
                        // A page with nothing found says it by its dimmed row alone: no column of zeros, and its name keeps the room that the number would take.
                        .when(searching && count > 0, |row| {
                            row.child(
                                div()
                                    .absolute()
                                    .top_0()
                                    .bottom_0()
                                    .right(px(controls::MD))
                                    .flex()
                                    .items_center()
                                    .text_size(px(11.5))
                                    .text_color(theme.text_dim)
                                    .child(SharedString::from(count.to_string())),
                            )
                        }),
                    move || format!("page-{}", page.name()),
                )
                .into_any_element()
            }
        });
        // The pages scroll when the window is too low for them, so that the file below them is never pushed out; the one that is open is brought into view when it changes, and the
        // fades at the edges say that there are more. Over a glass card a fade would be see-through too and show as a band, so the card says it with its scroll bar alone.
        let list = div()
            .id("settings-pages")
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .gap(px(PAGE_GAP))
            .overflow_y_scroll()
            .track_scroll(&self.pages_scroll)
            .track_focus(&group.tab_stop(true))
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| this.pages_key(event, window, cx)))
            .children(pages);
        let scrolled = widgets::scrolling(list, &self.pages_scroll).when(!theme.glass, |list| list.child(page_list_fades(self.pages_scroll.clone(), panel)));
        div()
            .w(px(SIDEBAR))
            .h_full()
            .flex_none()
            .flex()
            .flex_col()
            .shaped(Form::Panel)
            .bg(panel)
            .overflow_hidden()
            // The row that the window's own buttons stand in (a Mac's) and that takes the window by a press, as the bar of the first window does.
            .child(crate::caption::drags_the_window(div().w_full().h(px(LIGHTS_ROW)).flex_none()))
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .gap(px(controls::XS))
                    .px(px(controls::MD))
                    .pb(px(controls::MD))
                    // The search is the first thing under the window's buttons, as Rex's `Search Settings` is. How the server stands is no line over every page: it is a row of About
                    // (`about_server_row`) and of Diagnostics.
                    .child(search)
                    .child(div().h(px(controls::XS)).flex_none())
                    .child(scrolled)
                    .child(div().flex_none().flex().items_center().gap(px(controls::XS)).child(open_config).child(open_docs)),
            )
    }
}

/// What the chip of a page says in the strip of a narrow window: the page's name, and while a search runs how many of its settings were found. A page with nothing found has the name alone (the
/// wide list says it by dimming the row, with no column of zeros), and so has every page while nothing is searched.
fn chip_words(title: &str, searching: bool, found: usize) -> String {
    if searching && found > 0 { format!("{title} {found}") } else { title.to_string() }
}

/// Whether there is more of the list of pages above and below what it shows, from where it stands: how far it was taken up (an offset is
/// never above 0) and how far it can go.
fn page_list_edges(offset: f32, most: f32) -> (bool, bool) {
    let at = -offset;
    (at > 1.0, most - at > 1.0)
}

/// Fades over the top and the foot of the list of pages where it goes on, from nothing to the sidebar's own colour, so that the last row
/// that fits is seen to go on and not to end there (P3-17 of the third audit: a low window's list hid six pages with no sign). They are
/// painted after the list is laid out, in the frame that laid it out: what a view reads of a scroll when it is built is the last frame's.
fn page_list_fades(scroll: ScrollHandle, ground: Hsla) -> AnyElement {
    gpui_kit::canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let (above, below) = page_list_edges(f32::from(scroll.offset().y), f32::from(scroll.max_offset().y));
            let clear = Hsla { a: 0.0, ..ground };
            let band = gpui_kit::size(bounds.size.width, px(PAGE_LIST_FADE).min(bounds.size.height));
            let fade = |from: Hsla, to: Hsla| {
                gpui_kit::linear_gradient(180.0, gpui_kit::linear_color_stop(from, 0.0), gpui_kit::linear_color_stop(to, 1.0))
            };
            if above {
                window.paint_quad(gpui_kit::fill(gpui_kit::Bounds::new(bounds.origin, band), fade(ground, clear)));
            }
            if below {
                let origin = gpui_kit::point(bounds.origin.x, bounds.bottom() - band.height);
                window.paint_quad(gpui_kit::fill(gpui_kit::Bounds::new(origin, band), fade(clear, ground)));
            }
        },
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
    .into_any_element()
}

/// How tall the fade at the edge of the list of pages is: a little under one row, so that the row it cuts still reads.
const PAGE_LIST_FADE: f32 = 24.0;

/// How tall a row of the list of pages is and how far one is from the next: a hand tall (`controls::HIT` is 24) and tighter than the lists of the window (`controls::ROW`, 32), so that the
/// nine entries, the line `Advanced` and the way to the file stand in the window as it opens with no scroll; the list scrolls in a lower window and while the fold is open.
const PAGE_ROW: f32 = 24.0;
const PAGE_GAP: f32 = 2.0;
/// The room between the two clusters of the nine entries, and between them and the line `Advanced`: no name, only room.
const CLUSTER_GAP: f32 = 8.0;

/// What a PC's switch of the three keys that work from any app says under its title, and what a search for it is shown (`SettingsView::pc_keys_row`).
const PC_KEYS_ABOUT: &str = tr_const!("Ctrl+Alt+C shows Cursio, Ctrl+Alt+I answers agents and Ctrl+Alt+Q opens quick entry. They start off: on some keyboards AltGr types a letter, and Windows reads it as Ctrl+Alt");

/// What the search finds that switch by.
const PC_KEYS_WORDS: &str = "hotkey global keys any app altgr ctrl alt summon answer quick entry";

/// What the two rows of the keys that go to the agent that waits say under their titles, so that each says what it does that the other does not: the first opens the card of the rail, over
/// whatever is in front and ready for the number keys, and the same key puts it away (`Shell::open_inbox`); the second takes the window to the tab of the next ask and goes on to the one after
/// at each press (`Shell::go_to_next_waiting`). Both are keys of the person's own: only their words say it.
const ANSWER_AGENTS_SAYS: &str = tr_const!("Opens the card of the agent that waits most, ready to answer");
const NEXT_WAITING_SAYS: &str = tr_const!("Goes to the tab of that agent; press again for the next one");

/// What a shortcut is called: the title of its row, and what the message says when another shortcut has its keys. One list, so
/// that the two never differ.
fn shortcut_name(which: Shortcut) -> &'static str {
    match which {
        Shortcut::Window => tr!("Show Cursio"),
        Shortcut::Dictation => tr!("Dictation key"),
        Shortcut::Agents => tr!("Answer waiting agents"),
        Shortcut::Region => tr!("Point at screen"),
        Shortcut::NextWaiting => tr!("Next waiting agent"),
        Shortcut::QuickEntry => tr!("Quick entry"),
        Shortcut::Capture => tr!("Capture the window in front"),
        Shortcut::QuickTerminal => tr!("Show quick terminal"),
    }
}

/// A number of seconds, or that it is off.
fn seconds_shown(seconds: u64) -> String {
    if seconds == 0 { tr!("Off").to_string() } else { crate::elapsed::took_secs(seconds) }
}

/// The step below a number of seconds, on the steps of the stepper, when there
/// is one.
fn shorter(seconds: u64) -> Option<u64> {
    (seconds > QUIET_SECONDS.0).then(|| (seconds - 1) / QUIET_STEP * QUIET_STEP)
}

/// The step above it, when there is one.
fn longer(seconds: u64) -> Option<u64> {
    let next = (seconds / QUIET_STEP + 1) * QUIET_STEP;
    (next <= QUIET_SECONDS.1).then_some(next)
}

/// A shortcut as a person reads it, or that it is off.
pub(crate) fn describe_key(on: bool, spec: &str) -> String {
    if !on {
        return "off".to_string();
    }
    match hotkey::parse(spec) {
        Ok(key) => key.describe(),
        Err(_) => format!("{spec:?} (not valid)"),
    }
}

/// What the well of a shortcut holds: what to do while it is recorded, the keys while it is on, and `Not set` in the faint ink of an empty field while it is off. A well with nothing in
/// it (build170 p4) stood beside wells with keys in them and read as a field left unfilled; the word says that no key is chosen yet, and the well is still the one place to record one.
fn shortcut_shown(recording: bool, on: bool, spec: &str) -> String {
    if recording {
        tr!("Press the keys\u{2026}").to_string()
    } else if !on {
        tr!("Not set").to_string()
    } else if hotkey::parse(spec).is_err() {
        // The dump says it in English (`describe_key`, which the scripts read); a person is told in the window's language, with the spec put in first.
        tr_f!("{keys} (not valid)", keys = format!("{spec:?}"))
    } else {
        describe_key(true, spec)
    }
}

impl Focusable for SettingsView {
    fn focus_handle(&self, _: &gpui_kit::App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for SettingsView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        crate::frame_log::count("settings");
        probe::forget();
        let theme = self.theme;
        self.voice_models.sync(&self.config.voice, window, cx);
        self.note_keyboard(window, cx);
        self.arrival_ring(window);
        self.take_up_scope_on_projects(window, cx);
        // What holds the panes, and how that server stands with turning into this build, as the window's session says it now (`About::read_server_again`); a wait that is on has a timer that draws it again when it ends.
        let wait_left = self.about.read_server_again();
        self.watch_the_server_wait(wait_left, cx);
        if !self.sheet {
            self.dress_the_window(window);
        }
        let viewport = crate::scale::viewport(window);
        let (across, down) = (f32::from(viewport.width), f32::from(viewport.height));
        let shape = if self.sheet { card_shape(across, down) } else { window_shape(across, down) };
        self.rows_wrap.set(shape.narrow);
        self.scope_hidden.set(shape.compact);
        if self.page == Page::Terminal {
            self.look_for_monospace(cx);
            self.look_at_command_line(cx);
        }

        self.plugins_prepare(window, cx);
        self.customize_prepare(window, cx);
        self.agent_examples_prepare(window, cx);
        self.thread_theme_arrive(window, cx);
        let query = self.search.read(cx).text().trim().to_string();
        let searching = !query.is_empty();
        self.rows_in_column.set(!shape.narrow && !self.sheet && row_line_width(across) < ROWS_STACK_BELOW);
        self.page_line.set(page_room(across, shape.narrow));
        // The readout of the row `Tab list` is looked at only while it is on the screen (fix434).
        self.swipe_readout_watch(cx);
        // The blink of the sample at the head of the Terminal page is timed only while the sample is on the screen.
        self.sample_watch(cx);
        // The page's lead stands under its title while the page is shown: not over the results of a search, not on the sheet of Customize (its
        // body opens with a line of its own), and not in a window too low to leave the page its three rows (`Shape::lead`).
        let lead = (!searching && !self.sheet && shape.lead).then(|| page_leads::lead_of(self.page)).filter(|lead| !lead.is_empty());
        self.lead_shown.set(lead.is_some());
        let found = if searching { self.found_for(&query) } else { Vec::new() };
        let shown: Vec<_> = found.iter().map(|hit| (hit.page, hit.title, hit.group)).collect();
        self.results_aim = found.iter().map(|hit| hit.aim.clone()).collect();
        // The offer of a link belongs to one of the rows that were found: when other rows are found, it goes.
        if shown != self.results_shown {
            self.result_menu = None;
        }
        self.results_shown = shown;
        self.cursor = self.cursor.min(found.len().saturating_sub(1));
        self.counts = Page::ALL.map(|page| found.iter().filter(|hit| hit.page == page).count());
        let items = if searching { Vec::new() } else { self.in_view(self.items(self.page, window, cx)) };
        // The column of a page is no wider than `calm::PAGE_MOST` (the sheet of Customize has its own card): a wider window leaves the room at both sides, so that a name and its
        // control are never a hand apart. The room goes into the body's padding, which keeps the whole window the page's to scroll, and into that of every strip that stands outside the
        // scroller (the head, the choice of project, the foot of a form, what went wrong), so that they stand in the column of the rows.
        let page_width = if shape.narrow { across - 2.0 * MARGIN } else { across - SIDEBAR - 3.0 * MARGIN };
        let extra = calm::side_room(page_width, self.sheet);
        let scope = (!searching && self.shows_scope()).then(|| self.scope_strip(extra, cx));
        // The four tabs of Agents stand under the head and over the choice of project, outside the scroller, so that they are in reach from anywhere on a long tab.
        let tabs = (!searching && self.page == Page::Agents).then(|| self.agents_tab_strip(extra, cx));
        let none_found = searching && found.is_empty();
        // The head says which page this is, and while a search runs how much it found: nothing more. (What was looked for is in
        // the field, and a search that found nothing says so below, where the results would be.)
        let (title, about) = if searching {
            let about = if found.is_empty() { String::new() } else { tr_f!("{} found", found.len()) };
            (tr!("Search"), about)
        } else {
            (self.page.title(), String::new())
        };
        // The sheet is not see-through, whatever the window is: the page is the whole of its Raised.
        let raised = Hsla { a: 1.0, ..design::fill(&theme, Tone::Raised) };

        let narrow = shape.narrow;
        // The sheet of Customize has no pages beside it and nothing to go back or forward through.
        let sidebar = (!self.sheet).then(|| self.sidebar(shape, window, cx));
        let visit_buttons: Vec<AnyElement> = if self.sheet { Vec::new() } else { self.visit_buttons(cx).into_iter().collect() };
        let in_rows = narrow && !self.sheet;
        if shape.compact {
            // The row of pages scrolls: the one that is open is brought into view when it changes, and asked for once more in the frame after
            // the row first stands (a window that came down to this size with a late page open: the first request is spent for nothing).
            let at = Page::ALL.iter().position(|page| *page == self.page);
            let frames = self.stops.chips_frames.get();
            self.stops.chips_frames.set(frames.saturating_add(1));
            if self.stops.chips_at.get() != at || frames < 2 {
                if let Some(ix) = at {
                    self.stops.chips.scroll_to_item(ix);
                }
                self.stops.chips_at.set(at);
            }
        } else {
            self.stops.chips_frames.set(0);
        }
        // A search that found nothing says so in one line, where the results would be. To a reader it is a status, told once it has stood for half a second (`reader.rs`).
        let nothing = none_found.then(|| {
            let words = search_filters::nothing_said(&query);
            let line = named(
                div()
                    .w_full()
                    .px(px(controls::MD))
                    .py(px(controls::MD))
                    .text_size(px(calm::NAME_SIZE))
                    .line_height(px(calm::NAME_LINE))
                    .text_color(theme.text_dim)
                    .child(SharedString::from(words.clone())),
                || "state-settings-search".to_string(),
            )
            .into_any_element();
            if self.stops.reading.get() { reader::empty_status(&self.stops.quiet, line, "settings-search-status", &words, cx) } else { line }
        });
        if !none_found && self.stops.reading.get() {
            self.stops.quiet.settle(None, crate::widgets::now());
        }
        // The name of the body is on what holds the scroller and not on the scroller: a probe is a child that fills its parent, and
        // inside a scroller it made every page 36 points taller than the window (the padding above and below) in a scripted run.
        let body = div()
            .id("settings-body")
            .track_scroll(&self.scroll)
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .px(px(controls::XL + extra))
            .pt(px(rhythm::BODY_TOP))
            .pb(px(rhythm::BODY_FOOT))
            .flex()
            .flex_col()
            .children(if searching { self.result_rows(&found, cx) } else { self.lay_out(items) })
            .children(nothing);

        // Where the row stood in the frame before. It is taken in every frame, so that the light of this one writes it afresh.
        let stood = self.flash.as_ref().and_then(|flash| flash.stand.take());
        if let Some(at) = self.flash_at.take() {
            self.scroll_to_lit(at, stood);
            if let Some(flash) = &self.flash {
                flash.scrolled.set(flash.scrolled.get() + 1);
                // The next frame scrolls once more, now that the window knows where the page stands.
                if flash.scrolled.get() < SCROLLS {
                    cx.notify();
                }
            }
        }

        // A control that a door put the keyboard in: the page is taken to it once it is drawn, if it is not in sight.
        self.follow_bring(cx);
        // The row that a key took the person to has the keyboard once a frame has drawn it.
        self.arrival_follow(window, cx);

        let head = self.page_head(shape, HeadWords { title, about: &about, lead }, visit_buttons, extra, cx);

        // The page: the head, the choice of scope that stands under it, the line that says what went wrong, the body with its own scroll, and what stands under the body.
        let column = div()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .when(!in_rows, |column| column.h_full())
            .shaped(Form::Panel)
            .overflow_hidden()
            .flex()
            .flex_col()
            .bg(raised)
            .child(head)
            .children(tabs)
            // The choice of `All projects` and `This project` stands under the head and does not scroll away with the rows.
            .children(scope)
            // What went wrong takes the red of a refused field and stands under the head, above the rows, where the eye is when a switch is turned: at the foot of the page it covered the
            // last row. It takes its own room, so the rows stay under it, and it stands in the page's column in a window wider than the cap.
            .when_some(self.problem.clone(), |column, problem| {
                column.child(named(
                    div()
                        .flex_none()
                        .mx(px(controls::XL + extra))
                        .mb(px(controls::MD))
                        .px(px(controls::MD))
                        .py(px(controls::SM))
                        .max_h(px(90.0))
                        .overflow_hidden()
                        .shaped(Form::Control)
                        .bg(design::refused(&theme))
                        .text_size(px(12.0))
                        .text_color(theme.danger)
                        .child(SharedString::from(problem)),
                    || "settings-problem".to_string(),
                ))
            })
            .child(named(widgets::scrolling(body, &self.scroll).child(head_edge::head_edge(self.scroll.clone(), &theme, true)), || "settings-body".to_string()))
            // The foot of the form of an Automation does not scroll away: Save and Cancel stay in sight under a long form (build171, f1).
            .children(if self.page == Page::Schedules && !searching { self.schedule_foot(extra, cx) } else { None })
            // What this visit has changed, with Undo: nothing while it has changed nothing (`changed.rs`).
            .children(self.changed_strip(extra, cx))
            // What a reader is told when a key took the person to a row (`arrival.rs`): no box of the window, nothing for anyone who has no reader.
            .children(self.arrival_status());
        if self.sheet {
            return self.sheet_over_the_window(column, shape, cx).into_any_element();
        }
        // Tab walks the controls of the settings, round from the last to the first, and never the ones of the window behind. The window is two cards on its own ground: the list of the
        // pages (a strip over the page where the window is narrow) and the page. The ways out are the window's own button, Escape and the key that opened the settings
        // (`Shell::open_settings`); a press anywhere else closes nothing (a click that missed a control must not take the page away with its place, its search and its folds).
        let content = div()
            .id("settings")
            .focus_trap("settings-trap", &self.focus)
            .key_context("Settings")
            .relative()
            .size_full()
            .flex()
            .when(in_rows, |window| window.flex_col())
            .p(px(MARGIN))
            .gap(px(MARGIN))
            .bg(design::fill(&theme, Tone::Ground))
            .track_focus(&self.focus)
            // A press in the window takes the keyboard back from what it was in (a field, a list of pages), as a press inside the card of the sheet does: a click on a name or on the
            // ground is a click on the page, and the keys that follow are the page's. What it points at has taken its own press first.
            .on_mouse_down(MouseButton::Left, cx.listener(|this, _: &MouseDownEvent, window, cx| window.focus(&this.focus, cx)))
            // The first listener of the window, for the keys that are held down and let go of (`key_repeat.rs`).
            .capture_key_down(|event, window, cx| {
                // A key that goes down anew here is no pane's, whatever is written down of an earlier press of the key that was let go of elsewhere (`view/taken_presses.rs`).
                crate::view::press_arrived(event);
                crate::key_repeat::heard(event, window, cx)
            })
            .capture_key_up(|event, window, _| crate::key_repeat::released(window, &event.keystroke))
            // A key that a pane's program saw pressed, let go of here after the keyboard left the pane for this window, is let go of to that pane and to no other. A key that no pane heard is no pane's,
            // so what is typed here is told to no program (`view/taken_presses.rs`).
            .capture_key_up(|event, window, cx| crate::view::hand_over_release(&event.keystroke, window, cx))
            // While a shortcut is recorded every key is for it, and no
            // action of the app takes the key before it is seen.
            .capture_key_down(cx.listener(|this, event: &KeyDownEvent, _, cx| {
                if let Some(which) = this.recording {
                    this.record_key(which, event, cx);
                    cx.stop_propagation();
                }
            }))
            .on_key_down(cx.listener(Self::key_down))
            // The keys of a window that is not the first: the one that puts a window away puts this one away (the pane's own key, ⌘W, and the window's, ⇧⌘W), as does the key that
            // opened it (`Shell::open_settings` raises the window when the press is made elsewhere); the system's own three are the window's.
            .on_action(cx.listener(|this, _: &crate::actions::ClosePane, _, cx| this.schedule_way_out(false, cx)))
            .on_action(cx.listener(|this, _: &crate::actions::CloseWindow, _, cx| this.schedule_way_out(false, cx)))
            .on_action(cx.listener(|this, _: &crate::actions::OpenSettings, _, cx| this.schedule_way_out(false, cx)))
            // The key of the Diagnostics page says where to go and does not put the window away: it is pressed here, in a window that is not the first, so the first window's own handler is not on the path.
            .on_action(cx.listener(|this, _: &crate::actions::OpenDiagnostics, window, cx| {
                this.show_diagnostics(window, cx);
                this.take_keyboard(window, cx);
            }))
            .on_action(|_: &crate::actions::Minimize, window, _| window.minimize_window())
            .on_action(|_: &crate::actions::Zoom, window, _| crate::caption::zoom(window))
            .children(sidebar)
            // The old name of the page that Customize replaced, for the scripts that press it: it opens Customize on Skills. It is one
            // point wide and high and has no look, so that a person never meets it.
            .child(named(
                div().id("page-library").absolute().top_0().left_0().size(px(1.0)).on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                    this.go(Page::Customize, window, cx);
                    this.customize_show(Some("skills"), None, cx);
                })),
                || "page-library".to_string(),
            ))
            .child(column)
            // The sheet that takes Cursio out, over the whole window, when one is open, and the sheet that brings it in.
            .children(self.leave_overlay(cx))
            .children(self.bring_in_overlay(cx))
            .children(self.transfer_overlay(cx))
            .children(self.thread_theme_overlay(cx))
            // The window's own box, for the tests and the scripts that read how big it is.
            .children(probe::mark(|| "settings-card".to_string()));
        crate::caption::wrap(content, theme, true, window).into_any_element()
    }
}

impl SettingsView {
    /// The sheet of Customize, over the window it edits: the card with the page in it, on the scrim that takes the press and the keyboard back to it.
    fn sheet_over_the_window(&self, column: Div, shape: Shape, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme;
        div()
            .id("settings")
            .focus_trap("settings-trap", &self.focus)
            .key_context("Settings")
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .occlude()
            .flex()
            .justify_center()
            .items_start()
            .pt(px(shape.top))
            .bg(theme.scrim)
            .track_focus(&self.focus)
            // While a shortcut is recorded every key is for it, and no
            // action of the app takes the key before it is seen.
            .capture_key_down(cx.listener(|this, event: &KeyDownEvent, _, cx| {
                if let Some(which) = this.recording {
                    this.record_key(which, event, cx);
                    cx.stop_propagation();
                }
            }))
            .on_key_down(cx.listener(Self::key_down))
            // A press on the margin round the card closes nothing: a click that missed a control must not take the sheet away. The ways out are the button at the head, Escape and the key that
            // opened it; the scrim still takes the press (`occlude`), so it never reaches the window behind, and it takes the keyboard back to the sheet, as a press inside the card does.
            // The top strip moves or zooms the window.
            .child(
                div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .right_0()
                    .h(px(28.0))
                    .on_mouse_down(MouseButton::Left, |event: &MouseDownEvent, window, cx| {
                        cx.stop_propagation();
                        crate::workspace::drag_window(event, window, cx);
                    }),
            )
            .child(widgets::arrive(
                widgets::card(theme)
                    .relative()
                    .shaped(Form::Panel)
                    .flex_row()
                    .w(px(shape.across))
                    .h(px(shape.card))
                    // A click inside is not a click on the scrim; it takes the
                    // keyboard back from the field.
                    .on_mouse_down(MouseButton::Left, cx.listener(|this, _: &MouseDownEvent, window, cx| {
                        window.focus(&this.focus, cx);
                        cx.stop_propagation();
                    }))
                    .child(column)
                    // The card's own box, for the tests and the scripts that read how big the sheet is.
                    .children(probe::mark(|| "settings-card".to_string())),
                "settings-card",
            ))
    }

    /// Dresses the window the settings are in for the look that they are drawn in: the system's light or dark and the tint of the glass behind the window (the first window does it
    /// when its look changes, `Workspace::dress_again`), once for each look that is shown.
    fn dress_the_window(&self, window: &Window) {
        let theme = self.theme;
        let wanted = (theme.appearance, theme.tint.map(f32::to_bits));
        if self.dressed.replace(Some(wanted)) == Some(wanted) {
            return;
        }
        #[cfg(target_os = "macos")]
        crate::macos::set_appearance(window, theme.appearance, theme.tint);
        let _ = window;
    }
}

/// What a person is told who typed a folder that is said from nowhere (`projects`, not `~/projects` and not a whole path): how to say it, with a folder at the root of the disk as the
/// system the window runs on writes one (a disk of Windows has a letter, and a folder in it a backslash: `C:\Work\git`).
fn say_it_from_words() -> String {
    let at_the_root = if crate::keymap::windows::windows_keys() { "C:\\Work\\git" } else { "/srv/git" };
    tr_f!("Say it from the home folder (~/code) or from the root of the disk ({at_the_root})", at_the_root = at_the_root)
}

/// Which of the folders are not folders. It asks the disk of each, so it is for a thread that is not the window's.
fn missing_folders(folders: &[std::path::PathBuf]) -> Vec<std::path::PathBuf> {
    folders.iter().filter(|folder| !folder.is_dir()).cloned().collect()
}

/// What the scan of the folders named in the settings found, in a line: a few names, and how many more. `None` when no folder is
/// named, and `Looking for git repositories...` while the scan has not answered. The scan finds git repositories only: a folder that was opened is a
/// project too, but it is not found by looking, and so the line never says what a project is.
fn roots_found_line(found: Option<&[std::path::PathBuf]>, any_named: bool, label: &dyn Fn(&std::path::Path) -> String) -> Option<String> {
    match (found, any_named) {
        (_, false) => None,
        (None, true) => Some(tr!("Looking for git repositories\u{2026}").to_string()),
        (Some([]), true) => Some(tr!("No git repository found in these folders").to_string()),
        (Some(found), true) => {
            let names: Vec<String> = found.iter().take(8).map(|project| label(project)).collect();
            let more = found.len().saturating_sub(names.len());
            let list = names.join(", ");
            Some(if more > 0 { tr_f!("Found {}: {} and {more} more", found.len(), list, more = more) } else { tr_f!("Found {}: {}", found.len(), list) })
        }
    }
}

/// How many of the projects that a scan found are in `folder`, a folder that was named in the settings: the person typed it, and the scan read the projects from the disk, so the
/// spellings that Windows reads alike are one place (`os_fs::is_within`).
fn projects_in(found: &[std::path::PathBuf], folder: &std::path::Path) -> usize {
    found.iter().filter(|project| crate::os_fs::is_within(project, folder)).count()
}

/// Whether pressing Escape in Settings should first release keyboard focus from a value field (`history_file` or `fallback`)
/// while keeping its text, before a second Escape closes the Settings window.
fn escape_defocuses_field(in_history: bool, in_fallback: bool) -> bool {
    in_history || in_fallback
}

#[cfg(test)]
mod tests;
