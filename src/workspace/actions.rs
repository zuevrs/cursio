use super::*;

/// How long `end_panes` waits for the server to be gone before it gives up and says so. The server saves every pane and gives the programs a quarter of a second before it kills
/// them: a quiet one is gone in about a second, one with a great deal to write in a few.
const SERVER_ENDS_WITHIN: Duration = Duration::from_secs(10);

impl Workspace {
    // ---- actions ---------------------------------------------------------

    /// Everything the menus, the keys and the palette can ask for.
    pub(super) fn run_command(&mut self, command: Command, window: &mut Window, cx: &mut Context<Self>) {
        // Find and the size of what is read are the person's own page's while it has the keyboard (`browser_view/native_pane.rs`).
        if self.native_command(&command, window, cx) {
            return;
        }
        // What shows a panel or the list of the tabs ends Zen mode first, so that what it does is seen and not done behind the window's back (`zen.rs`).
        if self.zen_on() && super::zen::brings_chrome_back(command) {
            self.leave_zen(window, cx);
        }
        // Find in a file that is read in the panel is the file's while the keyboard is in it (`card/preview/find.rs`).
        if self.preview_command(&command, window, cx) {
            return;
        }
        // What is this Mac's own does nothing in the window of another computer, whose row is there for the word to find (`Command::this_macs_own`): the press says why and starts nothing. Joining a
        // session says where the sessions of that computer are joined, in words of its own (`open_join`).
        if self.machine.is_some() && command.this_macs_own() && command != Command::JoinSession {
            self.say_plain_here(crate::reasons::Reason::ThisMacOnly.at(crate::reasons::Spot::Notice).to_string(), cx);
            return;
        }
        match command {
            // A Thread, or a plain shell where `new_tab` says so; New Terminal is the shell whatever it says (`agent_switch.rs`).
            Command::NewTab => self.open_new_tab(window, cx),
            Command::NewTerminal => self.new_terminal_tab(window, cx),
            // The browser as a tab, as the Terminal is a shell as one (`browser_view/pane.rs`).
            Command::NewBrowserTab => self.new_browser_tab(window, cx),
            Command::SplitRight => self.split(Axis::Columns, window, cx),
            Command::SplitDown => self.split(Axis::Rows, window, cx),
            Command::SplitBestFit => self.split_best_fit(window, cx),
            Command::SplitLeft => self.split_before(Axis::Columns, window, cx),
            Command::SplitUp => self.split_before(Axis::Rows, window, cx),
            // The arrows of the pane that has the keyboard, asked for by words: the same acts as the keys (`pane_keys.rs`, `tab_ops::move_focus`).
            Command::FocusPaneLeft => self.move_focus(crate::layout::Direction::Left, window, cx),
            Command::FocusPaneRight => self.move_focus(crate::layout::Direction::Right, window, cx),
            Command::FocusPaneUp => self.move_focus(crate::layout::Direction::Up, window, cx),
            Command::FocusPaneDown => self.move_focus(crate::layout::Direction::Down, window, cx),
            Command::ResizePaneLeft => self.resize_by_key(crate::layout::Direction::Left, cx),
            Command::ResizePaneRight => self.resize_by_key(crate::layout::Direction::Right, cx),
            Command::ResizePaneUp => self.resize_by_key(crate::layout::Direction::Up, cx),
            Command::ResizePaneDown => self.resize_by_key(crate::layout::Direction::Down, cx),
            Command::MovePaneLeft => self.move_by_key(crate::layout::Direction::Left, window, cx),
            Command::MovePaneRight => self.move_by_key(crate::layout::Direction::Right, window, cx),
            Command::MovePaneUp => self.move_by_key(crate::layout::Direction::Up, window, cx),
            Command::MovePaneDown => self.move_by_key(crate::layout::Direction::Down, window, cx),
            // The panes that had the keyboard, newest first (`pane_trail.rs`).
            Command::GoToRecentPane => self.go_to_recent_pane(false, window, cx),
            Command::GoToRecentPaneInTab => self.go_to_recent_pane(true, window, cx),
            Command::FocusBackInWindow => self.focus_back(false, window, cx),
            Command::FocusBackInTab => self.focus_back(true, window, cx),
            // The pane in front is asked for a name, in a card under its head (`pane_names.rs`).
            Command::RenamePane => {
                if let Some(id) = self.tabs.get(self.active).map(|tab| tab.focused) {
                    self.start_pane_rename(id, window, cx);
                }
            }
            // The terminal of the pane in front is made new (`pane_reset.rs`).
            Command::ResetTerminal => {
                if let Some(id) = self.tabs.get(self.active).map(|tab| tab.focused) {
                    self.reset_pane_terminal(id, cx);
                }
            }
            // The page of the Browser is asked of the server again, with nothing of it taken from the cache (the person's own pages are asked through the web view, `browser_send`).
            Command::HardReload => self.browser_send(crate::browser::Cmd::HardReload),
            Command::ClosePane => {
                if self.front_is_chosen() {
                    // Tabs were chosen and the one in front is among them: the key is for the lot (`tab_select.rs`).
                    self.request_close_chosen(false, window, cx);
                } else if let Some(tab) = self.tabs.get(self.active) {
                    let id = tab.focused;
                    self.request_close_pane(id, false, window, cx);
                }
            }
            Command::CloseTab => {
                if self.front_is_chosen() {
                    self.request_close_chosen(false, window, cx);
                } else {
                    self.request_close_tab(self.active, window, cx);
                }
            }
            Command::RenameTab => self.start_rename(self.active, window, cx),
            Command::GroupTabs => self.group_tabs(cx),
            Command::FoldProject => self.fold_front_project(window, cx),
            Command::UnfoldProjects => self.unfold_all(cx),
            Command::FoldAllProjects => self.fold_all_projects(window, cx),
            // The key pins the tab in front, or unpins it when it is; the palette lists the one that fits.
            Command::PinTab => {
                if let Some(tab) = self.tabs.get(self.active) {
                    let (id, pinned) = (tab.id, tab.pinned);
                    self.set_pinned(id, !pinned, cx);
                }
            }
            Command::UnpinTab => {
                if let Some(id) = self.tabs.get(self.active).map(|tab| tab.id) {
                    self.set_pinned(id, false, cx);
                }
            }
            // The pane that has the keyboard rings as an unread one, and the file keeps the mark (`unread_marks.rs`, his b4146).
            Command::MarkAsUnread => self.mark_front_unread(cx),
            // The row mutes the tab in front, or lets it speak again when it is muted (b4152). `set_tab_muted` is the one function that the line of the tab's menu runs as well.
            Command::MuteTab => {
                if let Some(tab) = self.tabs.get(self.active) {
                    let (id, muted) = (tab.id, self.muted.is(tab.id));
                    self.set_tab_muted(id, !muted, cx);
                }
            }
            Command::KeepWithProject => self.keep_front_tab(cx),
            Command::LetGoOfProject => self.let_go_front_tab(cx),
            Command::MoveTabToProject => self.move_front_tab_to_project(window, cx),
            // The pane that has the keyboard, to another tab picked by its name or to a new tab that a typed name makes (`pane_to_tab.rs`).
            Command::MovePaneToTab => self.open_move_front_pane_to_tab(window, cx),
            // The layouts of the project in front, and two panes of different tabs side by side for a while (`layouts.rs`, `compare_panes.rs`).
            Command::Layouts => self.open_layouts(window, cx),
            Command::DeleteLayout => self.open_delete_layout(window, cx),
            Command::CompareWith => self.open_compare_front(window, cx),
            Command::MoveTabToPreviousProject => self.move_front_tab_beside(super::tab_to_project::Beside::Before, cx),
            Command::MoveTabToNextProject => self.move_front_tab_beside(super::tab_to_project::Beside::After, cx),
            Command::CloseOtherTabs | Command::CloseTabsToTheRight => {
                if let Some(id) = self.tabs.get(self.active).map(|tab| tab.id) {
                    self.close_tabs_but(id, command == Command::CloseTabsToTheRight, window, cx);
                }
            }
            Command::ReopenClosedTab => self.reopen_closed_tab(0, window, cx),
            Command::ReopenClosedTabs => self.open_closed_tabs(window, cx),
            Command::CloseProjectTabs => self.close_project_tabs(window, cx),
            Command::LockProjectTabs => self.lock_front_project(true, cx),
            Command::UnlockProjectTabs => self.lock_front_project(false, cx),
            Command::GoToTab => self.open_tabs(window, cx),
            Command::GoToPane => self.open_pane_navigator(window, cx),
            Command::GoToRecentTab => self.go_to_recent_tab(window, cx),
            // The tabs by when they were in front, opened from the palette: nothing is held, so the list is one like the others (`recent_tabs.rs`).
            Command::RecentTabs => self.open_recent_tabs(recent_tabs::Order::Newest, recent_tabs::Hold::default(), window, cx),
            Command::RecentTabsOldest => self.open_recent_tabs(recent_tabs::Order::Oldest, recent_tabs::Hold::default(), window, cx),
            Command::GoToSession => self.open_narrowed(crate::palette::goto::Narrow::Agents, window, cx),
            Command::SearchInFiles => self.search_in_files(window, cx),
            Command::NextSearchResult => self.step_search_result(true, window, cx),
            Command::PreviousSearchResult => self.step_search_result(false, window, cx),
            Command::OpenGallery => self.open_gallery(window, cx),
            Command::AskAgent => self.ask_agent(window, cx),
            Command::QuoteTerminal => self.quote_terminal(window, cx),
            Command::ExplainShortcut => self.explain_a_shortcut(window, cx),
            Command::ShowWhileAway => cx.emit(WorkspaceEvent::WhileAway),
            Command::MarkAgent => {
                if let Some(tab) = self.tabs.get(self.active) {
                    let id = tab.focused;
                    self.open_mark_menu(id, BAR_LEFT + 150.0, window, cx);
                }
            }
            Command::NextAttention => self.next_attention(window, cx),
            Command::NextAgent => self.step_agent(1, window, cx),
            Command::PreviousAgent => self.step_agent(-1, window, cx),
            Command::AnswerAgents => cx.emit(WorkspaceEvent::Inbox),
            Command::PointAtScreen => cx.emit(WorkspaceEvent::PointAtScreen),
            Command::QuickEntry => cx.emit(WorkspaceEvent::QuickEntry),
            Command::NextTab => self.step_tab(1, window, cx),
            Command::PreviousTab => self.step_tab(-1, window, cx),
            Command::NextPane => self.step_pane(1, window, cx),
            Command::PreviousPane => self.step_pane(-1, window, cx),
            Command::EqualizePanes => {
                if let Some(tab) = self.tabs.get_mut(self.active) {
                    // Every pane an even share, not every split a half (as Rex Beta shares them): a row of three is a third each.
                    tab.root.balance();
                    self.touch(cx);
                    cx.notify();
                }
            }
            Command::ToggleAppearance => {
                let appearance = self.theme.appearance.toggled();
                self.apply_theme(appearance, window, cx);
            }
            Command::ChangeTheme => self.open_themes(window, cx),
            // One theme file: the system's file panel, and what it answers is read for its colours and worn (`theme_file_import.rs`, b5145). The whole other terminal's dialog is its own row.
            Command::ImportThemeFile => self.import_theme_file(cx),
            Command::ImportFromTerminal => cx.emit(WorkspaceEvent::ImportFromTerminal),
            Command::ChangeLightTheme => self.open_themes_for(crate::theme::Appearance::Light, window, cx),
            Command::ChangeDarkTheme => self.open_themes_for(crate::theme::Appearance::Dark, window, cx),
            Command::ToggleGlass => self.toggle_glass(window, cx),
            Command::ToggleActivityIdle => self.toggle_activity_idle(cx),
            Command::ToggleEachProcess => self.toggle_each_process(cx),
            Command::GroupActivityBySession => self.group_activity(crate::config::EyeGroup::Session, cx),
            Command::GroupActivityByNeed => self.group_activity(crate::config::EyeGroup::NeedsYou, cx),
            Command::ToggleListModel => self.toggle_list_model(cx),
            Command::ToggleFileIcons => self.toggle_file_icons(cx),
            // The other of the two, saved like the switch `Only online` of Settings, Computers (`computers_only_online`, his A1046c).
            Command::ToggleOnlyOnline => cx.emit(WorkspaceEvent::Setting(Pick::ComputersOnlyOnline(!self.config.computers_only_online))),
            // The marks on the tabs go off or come back, saved like the switch `Activity in tabs` of Settings, Appearance (`tab_status`, b3179).
            Command::ToggleTabStatus => cx.emit(WorkspaceEvent::Setting(Pick::TabStatus(!self.config.tab_status))),
            // The capsule of Back and Forward comes or goes, saved like the switch `Back and forward` of Settings, Appearance (`nav_buttons`, b4145).
            Command::NavButtons => cx.emit(WorkspaceEvent::Setting(Pick::NavButtons(!self.config.nav_buttons))),
            // The tabs that are `hidden` come by hand (`tabs_hidden.rs`, his A1046b).
            Command::RevealTabs => self.reveal_the_tabs(cx),
            // The files that the Terminal in front names, in the system's panel (`quick_look.rs`, b3544).
            Command::QuickLook => self.quick_look(window, cx),
            // The links that the Terminal in front shows, as a list (`screen_link_list.rs`, b3628).
            Command::OpenScreenLink => self.open_screen_links(window, cx),
            // The session of the pane that has the keyboard, into the fold of the Sessions list and out of it (`card/session_rows.rs`, b3700).
            Command::ArchiveSession => self.archive_open_session(true, cx),
            Command::UnarchiveSession => self.archive_open_session(false, cx),
            // The archive that an undo took back last is put away again (`card/session_redo.rs`, b3604).
            Command::Redo => {
                self.redo_last_archive(cx);
            }
            // What the window hides at the top comes for a few seconds (`glance.rs`).
            Command::GlanceAtBar => self.glance_at_the_bar(cx),
            // The heads of the panes come for a few seconds (`glance.rs`).
            Command::GlanceAtHeads => self.glance_at_the_heads(cx),
            // The update that waits is installed once no agent of the window is at work (`update_window.rs`, b3538).
            Command::InstallUpdateWhenIdle => self.install_update_when_idle(cx),
            Command::ToggleActivity => self.toggle_activity(cx),
            Command::ChangeInterfaceStyle => self.open_styles(window, cx),
            Command::Bigger => self.apply_font_size(self.font_size + FONT_STEP, cx),
            Command::Smaller => self.apply_font_size(self.font_size - FONT_STEP, cx),
            Command::ActualSize => self.apply_font_size(self.default_font_size, cx),
            Command::ClearScreen => {
                if let Some(pane) = self.focused_pane() {
                    pane.terminal.read(cx).clear_screen();
                }
            }
            Command::Find => self.open_find(window, cx),
            Command::FindNext => self.find_step(true, window, cx),
            Command::FindPrevious => self.find_step(false, window, cx),
            Command::History => self.open_history(window, cx),
            Command::Files => self.toggle_files(window, cx),
            Command::Sessions => self.focus_sessions_panel(window, cx),
            Command::ArchivedSessions => self.open_archived_sessions(window, cx),
            Command::Changes => self.focus_changes_panel(window, cx),
            Command::FindFile => self.find_file(window, cx),
            Command::Projects => self.open_projects(window, cx),
            Command::OpenSettings => cx.emit(WorkspaceEvent::Settings),
            Command::OpenWelcome => cx.emit(WorkspaceEvent::Welcome),
            Command::AddComputer => cx.emit(WorkspaceEvent::AddComputer),
            Command::ToolsForAgents => cx.emit(WorkspaceEvent::Tools),
            Command::BringInAgents => cx.emit(WorkspaceEvent::BringInAgents),
            Command::TakeCursioOut => cx.emit(WorkspaceEvent::TakeCursioOut),
            Command::Quit => cx.emit(WorkspaceEvent::Quit),
            Command::QuitAndEnd => cx.emit(WorkspaceEvent::QuitAndEnd),
            Command::ShowAllTabs => self.toggle_overview(window, cx),
            // Written in the config, as the settings do it: every machine takes it up.
            Command::VerticalTabs => {
                // A list that a swipe put away is what comes back: the file already says vertical, and nothing is written for it.
                if !self.bring_back_the_list(cx) {
                    cx.emit(WorkspaceEvent::RailPick(Pick::Tabs(crate::config::TabsLayout::Vertical)));
                }
            }
            Command::HorizontalTabs => cx.emit(WorkspaceEvent::RailPick(Pick::Tabs(crate::config::TabsLayout::Horizontal))),
            Command::NewTask => self.new_task_thread(window, cx),
            Command::ArchiveTask => self.open_archive_task(window, cx),
            Command::ClearBuildOutput => self.clear_build_here(cx),
            Command::RunTask => self.run_task_command(crate::worktree::run::Action::Run, window, cx),
            Command::TestTask => self.run_task_command(crate::worktree::run::Action::Test, window, cx),
            Command::BuildTask => self.run_task_command(crate::worktree::run::Action::Build, window, cx),
            Command::StopTaskRun => self.stop_task_command(cx),
            Command::CleanUpBranches => self.open_cleanup_branches(window, cx),
            Command::SessionNote => self.session_note_command(window, cx),
            Command::ShowMoreLines => self.peek_show_more_command(window, cx),
            Command::OpenFileAtRevision => self.open_file_at_revision(window, cx),
            Command::GoBack => self.nav_go(false, window, cx),
            Command::GoForward => self.nav_go(true, window, cx),
            Command::NextArea => self.move_to_area(1, window, cx),
            Command::PreviousArea => self.move_to_area(-1, window, cx),
            Command::ChangeKeybinding => self.open_keybinding_picker(window, cx),
            Command::CopyVersionInfo => self.copy_version_info(cx),
            Command::CopyDiagnostics => self.copy_diagnostics(window, cx),
            Command::ToggleReplayBar => self.toggle_replay(cx),
            // The card that chooses what stands behind the Threads comes over the window; the shell holds it, as it holds the settings (`shell/scene.rs`).
            Command::ChooseScene => cx.emit(WorkspaceEvent::Scene),
            // The Quick Terminal's panel is the shell's, as the settings window is: the window passes the word on, and what it changes in the file goes the way a press in Settings does.
            Command::ShowQuickTerminal => cx.emit(WorkspaceEvent::QuickTerminal),
            Command::KeepQuickTerminalOnTop => cx.emit(WorkspaceEvent::Setting(Pick::QuickHideOnBlur(!self.config.quick_terminal.hide_on_blur))),
            Command::CopySettingsPath => self.copy_settings_path(cx),
            Command::CheckForUpdates => self.check_for_updates_now(cx),
            Command::ImportThread => self.import_thread(window, cx),
            Command::ExportThread => {
                if let Some(id) = self.tabs.get(self.active).map(|tab| tab.focused) {
                    self.export_thread(id, window, cx);
                }
            }
            // The head of the pane that has the keyboard is drawn whole, or put back (`pane_head_shows.rs`).
            Command::RevealPaneHead => self.reveal_pane_head(cx),
            Command::ExportThreadMarkdown => {
                if let Some(id) = self.tabs.get(self.active).map(|tab| tab.focused) {
                    self.export_thread_markdown(id, window, cx);
                }
            }
            // Every other pane of the tab goes, with the asks that closing a pane has, and the pane that has the keyboard stays (`tab_ops::close_other_panes`, b1618).
            Command::CloseOtherPanes => {
                if let Some(id) = self.tabs.get(self.active).map(|tab| tab.focused) {
                    self.close_other_panes(id, window, cx);
                }
            }
            Command::OpenBranchPicker => self.open_branch_picker(window, cx),
            // The bar that asks for a line of the file that is looked at (`card/preview/go_to.rs`); a file with no lines leaves the key alone.
            Command::GoToLine => {
                self.preview_go_to_open(window, cx);
            }
            // The column beside the lines of the file that is looked at, that says who wrote each of them (`card/preview/blame.rs`).
            Command::ToggleGitBlame => self.preview_blame_toggle(cx),
            // The link to the file that is looked at, on the page of the host of the remote (`card/preview/remote_link.rs`).
            Command::CopyRemoteLink => self.preview_copy_remote(cx),
            Command::ChangeLineHeight => self.ask_line_height(window, cx),
            Command::ChangeFontWeight
            | Command::ChangeSoundVolume
            | Command::ChangeNoticePosition
            | Command::ChangeFontStyle
            | Command::SetUpdateChannel
            | Command::SetUpdateAutomation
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
            | Command::ChangePaddingFill => self.open_values(command, window, cx),
            // The look of the terminal that is typed or found out of the way of the window (`terminal_look.rs`, b5132 to b5141).
            Command::ChangeSelectionBackground => self.ask_selection_colour(terminal_look::SelectionPart::Background, window, cx),
            Command::ChangeSelectionForeground => self.ask_selection_colour(terminal_look::SelectionPart::Foreground, window, cx),
            Command::ChangeTerminalFont => self.open_font_families(window, cx),
            Command::ChangeFontSize => self.ask_font_size(window, cx),
            Command::ChangeCharacterSpacing => self.ask_character_spacing(window, cx),
            Command::ChangeHorizontalPadding => self.ask_padding(terminal_look::PaddingSide::Horizontal, window, cx),
            Command::ChangeVerticalPadding => self.ask_padding(terminal_look::PaddingSide::Vertical, window, cx),
            Command::ChangeCursorBlinkInterval => self.ask_blink_interval(window, cx),
            Command::FocusFilter => self.focus_filter(window, cx),
            Command::RefreshSessions => self.refresh_sessions(cx),
            Command::CopyDebugInfo => self.copy_debug_info(cx),
            Command::Commit => self.ship_goto_message(window, cx),
            Command::Push => {
                self.card_open(card::View::Changes, window, cx);
                self.ship_push(window, cx);
            }
            Command::CreatePullRequest => {
                self.card_open(card::View::Changes, window, cx);
                self.ship_open_sheet(window, cx);
            }
            Command::StageAll => {
                self.card_open(card::View::Changes, window, cx);
                self.ship_stage_all(window, cx);
            }
            Command::NextWaiting => cx.emit(WorkspaceEvent::NextWaiting),
            Command::RailOverFullScreen => cx.emit(WorkspaceEvent::RailOverFullScreen),
            // The size of the interface is written in the config as the settings do it: every window takes it up. The text of
            // the panes is Bigger and Smaller, above.
            Command::ZoomInterfaceIn => cx.emit(WorkspaceEvent::Setting(Pick::UiScale(
                crate::config::UiScale(crate::scale::percent()).stepped(true).0,
            ))),
            Command::ZoomInterfaceOut => cx.emit(WorkspaceEvent::Setting(Pick::UiScale(
                crate::config::UiScale(crate::scale::percent()).stepped(false).0,
            ))),
            Command::ZoomInterfaceReset => cx.emit(WorkspaceEvent::Setting(Pick::UiScale(crate::config::UiScale::WHOLE))),
            Command::ToggleDensity => {
                let to = match crate::scale::density() {
                    crate::config::Density::Comfortable => crate::config::Density::Compact,
                    crate::config::Density::Compact => crate::config::Density::Comfortable,
                };
                cx.emit(WorkspaceEvent::Setting(Pick::Density(to)));
            }
            Command::TogglePaneStyle => {
                let to = match crate::design::pane_style() {
                    crate::config::PaneStyle::Comfortable => crate::config::PaneStyle::Compact,
                    crate::config::PaneStyle::Compact => crate::config::PaneStyle::Comfortable,
                };
                cx.emit(WorkspaceEvent::Setting(Pick::PaneStyle(to)));
            }
            // The file's word is what changes the window (the shell writes it, and `set_extended_palettes` follows), as it is for the pane's head. It is the word of the family of the
            // look in use that is turned (b3499): the other family's switch is Settings' to turn.
            Command::ToggleExtendedPalette => {
                let to = !self.look.extended_in(self.theme.appearance);
                cx.emit(WorkspaceEvent::Setting(match self.theme.appearance {
                    Appearance::Dark => Pick::ExtendedPaletteDark(to),
                    Appearance::Light => Pick::ExtendedPaletteLight(to),
                }));
            }
            // One word of the file each, the same the row of Settings writes (`tabs_hide`); `tabs` is not what they change.
            Command::HideTabListUntilNeeded => cx.emit(WorkspaceEvent::Setting(Pick::TabsHide(crate::config::TabsHide::Auto))),
            Command::AlwaysShowTabList => cx.emit(WorkspaceEvent::Setting(Pick::TabsHide(crate::config::TabsHide::Never))),
            // The other side than the one it stands on: the same word of the file that the choice `Tab list side` of Settings writes (`tabs_side`, build187).
            Command::TabsSide => cx.emit(WorkspaceEvent::Setting(Pick::TabsSide(self.config.tabs_side.other()))),
            Command::TabsStripAt => cx.emit(WorkspaceEvent::Setting(Pick::StripAt(self.config.strip_at.other()))),
            // One word of the file each, the same the row `Toolbar` of Settings writes (`chrome`).
            Command::ToolbarOnHover => cx.emit(WorkspaceEvent::Setting(Pick::Chrome(crate::config::ChromeShows::Hover))),
            Command::ToolbarAlways => cx.emit(WorkspaceEvent::Setting(Pick::Chrome(crate::config::ChromeShows::Always))),
            Command::ToolbarHidden => cx.emit(WorkspaceEvent::Setting(Pick::Chrome(crate::config::ChromeShows::Hidden))),
            // The row that is `hidden` comes by hand for a few seconds: the glance at the bar, which brings what the window keeps away at the top (`glance.rs`).
            Command::RevealToolbar => self.reveal_the_toolbar(cx),
            // The whole tabs put away or brought back, the list at either side and the bar along the top or the foot alike (his A1212c), is the window's own memory, as a swipe's (`sidebar_swipe.rs`):
            // nothing is written.
            Command::HideTabList => self.put_the_tabs_away(cx),
            Command::ShowTabList => {
                self.bring_back_the_tabs(cx);
            }
            // The door that the calm top bar leaves to the palette and the menus (`chrome_buttons`): the menu of Customize View.
            Command::CustomizeView => self.open_customize_default(window, cx),
            // What the foot line, the agents and the commands told, kept in a list over the panes (`notices_list.rs`).
            Command::Notices => self.toggle_notices(window, cx),
            // The blocks of a shell that says where its commands are: the pane in front does it, and the window says why when there was nothing to take (a
            // Thread has no screen of a shell in view, so the command is not sent behind it).
            Command::PreviousPrompt
            | Command::NextPrompt
            | Command::SelectLastOutput
            | Command::CopyLastOutput
            | Command::SelectBlockOutput => {
                let front = self.focused_pane().map(|pane| (pane.view.clone(), pane.terminal.clone(), pane.shows_chat()));
                if let Some((view, terminal, thread)) = front {
                    let taken = !thread && view.update(cx, |view, cx| view.block_command(command, cx));
                    if !taken {
                        let marked = terminal.read(cx).marks_prompts();
                        self.say_plain_here(block_nothing::words(command, marked, thread).to_string(), cx);
                    }
                }
            }
            // The fold of a long output: the pane in front does it, and the window says so when the pane has none.
            Command::FoldLongOutput => {
                let folded = self.focused_pane().map(|pane| pane.view.clone()).is_some_and(|view| view.update(cx, |view, cx| view.fold_long_output(cx)));
                if !folded {
                    self.say_plain_here(tr!("No long output here").to_string(), cx);
                }
            }
            // Copy mode: the Terminal pane in front goes into it or out of it, and the window says so when the pane in front is a Thread, which has no screen to go over.
            Command::CopyMode => {
                let went = self
                    .focused_pane()
                    .filter(|pane| !pane.shows_chat())
                    .map(|pane| pane.view.clone())
                    .is_some_and(|view| view.update(cx, |view, cx| view.toggle_copy_mode(cx)));
                if !went {
                    self.say_plain_here(tr!("Copy mode is for a terminal").to_string(), cx);
                }
            }
            // The ten lines of the palette for copy mode (b4267, `copy_mode::PaletteLine`): the Terminal pane in front does what the key of each does, and the window says so when the pane in front has no screen to go over.
            Command::CopyModeEnter
            | Command::CopyModeExit
            | Command::CopyModeMove
            | Command::CopyModeSearch
            | Command::CopyModeFind
            | Command::CopyModeRepeatFind
            | Command::CopyModeSelect
            | Command::CopyModeSwapEnds
            | Command::CopyModeCount
            | Command::CopyModeCopy => {
                let went = command.copy_mode_line().is_some_and(|line| {
                    self.focused_pane()
                        .filter(|pane| !pane.shows_chat() && pane.browser.is_none())
                        .map(|pane| pane.view.clone())
                        .is_some_and(|view| view.update(cx, |view, cx| view.copy_mode_line(line, cx)))
                });
                if !went {
                    self.say_plain_here(tr!("Copy mode is for a terminal").to_string(), cx);
                }
            }
            // The tree and the table of a command of a program that prints one, and the JSON and the stack trace of a command that printed one: the pane in front
            // does it, and the window says so when the pane has none.
            Command::TreeLens => self.use_command_lens(crate::blocks::OutputLens::Tree, tr!("No tree here"), cx),
            Command::ListingLens => self.use_command_lens(crate::blocks::OutputLens::Listing, tr!("No listing here"), cx),
            Command::JsonLens => self.use_command_lens(crate::blocks::OutputLens::Json, tr!("No JSON here"), cx),
            Command::StacktraceLens => self.use_command_lens(crate::blocks::OutputLens::Stacktrace, tr!("No stack trace here"), cx),
            Command::ReportProblem => self.report_problem(cx),
            Command::ForwardPort => self.computer_do(crate::settings_ui::Computing::Forward, cx),
            Command::UpdateThere => self.computer_do(crate::settings_ui::Computing::Update, cx),
            Command::SendFile => self.computer_do(crate::settings_ui::Computing::Send, cx),
            Command::FetchFile => self.computer_do(crate::settings_ui::Computing::Fetch, cx),
            Command::ClosePortForward => self.open_port_forwards(false, window, cx),
            Command::KeepPortForward => self.open_port_forwards(true, window, cx),
            Command::CloseAllPortForwards => self.close_all_port_forwards(cx),
            Command::InsertPrompt => self.open_prompts(window, cx),
            Command::InsertRecentPath => self.open_recent_paths(window, cx),
            Command::GoToDirectory => self.open_folders_to_go_to(window, cx),
            Command::GoToFolderInNewTab => self.open_folders_by_path(window, cx),
            Command::FilesFill => self.toggle_files_fill(window, cx),
            Command::CopyThreadLink => self.copy_thread_link(cx),
            // The agent in front goes out into a window of its own (`agent_window.rs`).
            Command::MoveToWindow => self.move_front_to_window(window, cx),
            Command::GoToRecentDirectory => self.open_recent_directories(window, cx),
            Command::ShowKeyboardShortcuts => self.open_key_help(window, cx),
            Command::SaveSelectionAsPrompt => self.save_selection_as_prompt(window, cx),
            // The line `Automations` of the window's menu, for the window that has no such menu in sight (`one_row::window_door_is_drawn`).
            Command::ShowAutomations => self.toggle_schedules(window, cx),
            Command::RunSchedule => self.open_schedules(window, cx),
            Command::JoinSession => self.open_join(window, cx),
            Command::ShowScheduleRuns => cx.emit(WorkspaceEvent::ScheduleRuns),
            // The Automations page with the empty form open: the same door as the bar's `New automation`.
            Command::NewStandingAgent => cx.emit(WorkspaceEvent::Schedules(Some(crate::settings_ui::NEW_FORM))),
            Command::NewAssistant => self.open_assistant_sheet(None, window, cx),
            Command::TalkToAssistant => self.open_assistant_list(window, cx),
            // The key zooms the pane that has the keyboard, or puts the zoomed one back; the palette lists the one that fits.
            Command::ZoomPane | Command::UnzoomPane => {
                if let Some(id) = self.tabs.get(self.active).map(|tab| tab.focused) {
                    self.toggle_zoom(id, window, cx);
                }
            }
            Command::BreakPaneOut => {
                if let Some(id) = self.tabs.get(self.active).map(|tab| tab.focused) {
                    self.break_pane_out(id, window, cx);
                }
            }
            Command::UndoLastTurn => self.undo_last_turn(window, cx),
            Command::StopAgent => self.stop_the_agent(cx),
            Command::ChangeModel => self.open_the_model_menu(cx),
            Command::ResumeAtReset => self.resume_when_the_limit_resets(cx),
            Command::CompactContext => self.compact_the_context(cx),
            Command::RestartAgent => self.restart_the_agent(cx),
            // The sheet is the shell's: it is told which pane has the keyboard and reads that pane's Thread itself.
            Command::ConnectionHelp => {
                let pane = self.tabs.get(self.active).map(|tab| tab.focused);
                cx.emit(WorkspaceEvent::ConnectionHelp { pane });
            }
            // The buttons of a card of the Board, each pressed as its own click presses it, for the card that the keys of the Board are on (`overview/acts_by_name.rs`).
            Command::BoardFixCi | Command::BoardMerge | Command::BoardBringBack => self.board_act_by_name(command, window, cx),
            // The keys between the person's messages are the Thread's own (with the keyboard on it); these are their doors in the palette, for the Thread in front.
            Command::ThreadPreviousPrompt | Command::ThreadNextPrompt => {
                let way = if command == Command::ThreadNextPrompt { crate::chat_ui::Toward::Next } else { crate::chat_ui::Toward::Previous };
                if let Some(chat) = self.focused_pane().filter(|pane| pane.shows_chat()).and_then(|pane| pane.chat.clone()) {
                    chat.update(cx, |chat, cx| chat.walk_prompts(way, cx));
                }
            }
            Command::HandOff => self.open_front_hand_off_door(window, cx),
            Command::NewChat => self.new_chat(window, cx),
            Command::NewChatWith => self.open_chat_agents(window, cx),
            Command::NewThreadOnComputer => self.open_thread_hosts(window, cx),
            Command::NewManager => self.new_manager(window, cx),
            Command::ContinueAllStopped => self.continue_all_stopped(cx),
            Command::ContinueAllCut => self.continue_all_cut(cx),
            Command::AddChatAgent => cx.emit(WorkspaceEvent::ChatAgents),
            Command::TeachAgents => cx.emit(WorkspaceEvent::TeachAgents),
            Command::OpenPlugins => cx.emit(WorkspaceEvent::OpenPlugins),
            Command::OpenDiagnostics => cx.emit(WorkspaceEvent::OpenDiagnostics),
            Command::OpenPermissions => cx.emit(WorkspaceEvent::OpenPermissions),
            Command::NextProject => self.go_to_project_beside(super::tab_to_project::Beside::After, window, cx),
            Command::PreviousProject => self.go_to_project_beside(super::tab_to_project::Beside::Before, window, cx),
            Command::GoToRecentProject => self.go_to_recent_project(window, cx),
            Command::BackInProject => self.nav_go_in_project(window, cx),
            Command::GoToRecentTabInProject => self.go_to_recent_tab_in_project(window, cx),
            Command::FocusBackInProject => self.focus_back_in_project(window, cx),
            Command::RenameProject => self.ask_project_name(window, cx),
            Command::OpenSubscriptions => cx.emit(WorkspaceEvent::Subscriptions),
            Command::OpenCustomize => cx.emit(WorkspaceEvent::Customize(None, None)),
            Command::CustomizeSkills => cx.emit(WorkspaceEvent::Customize(Some(crate::vendors::customize::Kind::Skills), None)),
            Command::CustomizeServers => cx.emit(WorkspaceEvent::Customize(Some(crate::vendors::customize::Kind::Servers), None)),
            Command::CustomizeRules => cx.emit(WorkspaceEvent::Customize(Some(crate::vendors::customize::Kind::Rules), None)),
            Command::CustomizeHooks => cx.emit(WorkspaceEvent::Customize(Some(crate::vendors::customize::Kind::Hooks), None)),
            Command::OpenInCursor => self.open_in_editor_door(crate::editor::Which::Is(crate::editor::Editor::Cursor), cx),
            Command::OpenInZed => self.open_in_editor_door(crate::editor::Which::Is(crate::editor::Editor::Zed), cx),
            Command::OpenInVsCode => self.open_in_editor_door(crate::editor::Which::Is(crate::editor::Editor::VsCode), cx),
            Command::OpenInEditor => self.open_in_editor_door(crate::editor::Which::Chosen, cx),
            Command::TogglePromptBar => {
                if let Some(view) = self.focused_pane().filter(|p| !p.shows_chat()).map(|p| p.view.clone()) {
                    view.update(cx, |view, cx| view.toggle_prompt_bar(window, cx));
                }
            }
            Command::DesignGallery => self.show_gallery(!self.gallery, cx),
            Command::CopySessionId => {
                if let Some((id, session_id)) = self.tabs.get(self.active).and_then(|tab| {
                    let id = tab.focused;
                    let pane = self.panes.get(&id)?;
                    let session_id = super::pane_view::pane_session_id(pane.shows_chat(), pane.terminal.read(cx))?;
                    Some((id, session_id))
                }) {
                    cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string(session_id));
                    self.say(id, tr!("Session ID copied").to_string(), false, cx);
                    cx.emit(WorkspaceEvent::Tell(tr!("Session ID copied").to_string()));
                }
            }
            Command::CopyPaneNumber => {
                if let Some(id) = self.tabs.get(self.active).map(|tab| tab.focused) {
                    self.copy_pane_number(id, cx);
                }
            }
            Command::SleepThread => {
                if let Some(id) = self.tabs.get(self.active).map(|tab| tab.focused) {
                    self.sleep_thread(id, window, cx);
                }
            }
            Command::SleepIdleTabs => self.sleep_idle_tabs(window, cx),
            // What is done to the manager mark of the pane in front (see `managers`); the palette lists the one that fits.
            Command::MakeManager | Command::UnmakeManager | Command::BriefManager => {
                if let Some(id) = self.tabs.get(self.active).map(|tab| tab.focused) {
                    match command {
                        Command::MakeManager => self.mark_manager(id, true, cx),
                        Command::UnmakeManager => self.mark_manager(id, false, cx),
                        _ => self.brief_manager(id, window, cx),
                    }
                }
            }
            Command::ResumeLastSessionAgents => self.resume_last_session_agents(window, cx),
            // The quick asks about git, and the hand-off of an issue or a pull request (see `git_asks`).
            Command::AskCommit
            | Command::AskCommitPush
            | Command::AskPullRequest
            | Command::AskReview
            | Command::AskFixComments
            | Command::AskConflicts
            | Command::HandOffIssue
            | Command::HandOffIssueHere => self.run_git_command(command, window, cx),
            Command::OpenFolder => self.open_folder(window, cx),
            Command::OpenRepository => self.open_repository(window, cx),
            Command::InstallCommandLine => self.install_command_line(cx),
            Command::OpenScrollbackInEditor => self.open_scrollback_door(cx),
            Command::OpenGuide => crate::guide::open(cx),
            Command::ParkPane => self.park_focused(window, cx),
            Command::ParkedPanes => self.toggle_hand(window, cx),
            Command::MoveTabLeft => self.move_front_tab(-1, cx),
            Command::MoveTabRight => self.move_front_tab(1, cx),
            Command::MoveTabUp => self.move_front_row(-1, window, cx),
            Command::MoveTabDown => self.move_front_row(1, window, cx),
            // The shell writes the key, as it does for a switch of Settings, and takes it up at once.
            Command::ToggleSecureKeyboardEntry => cx.emit(WorkspaceEvent::Setting(Pick::SecureKeyboardEntry(!self.config.secure_keyboard_entry))),
            Command::ReleaseNotes => self.open_release_notes(cx),
            // The key, the head's button, the line of the menu and the palette are one hand (`float`): the pane pops out or goes back.
            Command::PopOutPane | Command::ReturnPaneToSplit => self.toggle_float_focused(window, cx),
            // A float is put away into the strip along the foot of the tab, and a chip of it brings it back (`float/minimize.rs`).
            Command::MinimizeFloatingPane => self.minimize_focused_float(window, cx),
            // A new shell floats over the pane under the keyboard, in the next free corner (`float/fresh.rs`).
            Command::NewFloatingPane => {
                self.new_floating_pane(window, cx);
            }
            // The float with the keyboard goes one corner clockwise, and the float that stood there takes the corner it leaves (`float/mod.rs`).
            Command::MoveFloatingPaneToNextCorner => {
                self.move_focused_float(cx);
            }
            // A toggle (b2272): every float that is drawn is put away, and while none is drawn the press brings back the floats it put away.
            Command::MinimizeAllFloatingPanes => {
                self.toggle_all_floats(window, cx);
            }
            Command::RestartShell => {
                self.restart_shell_focused(window, cx);
            }
            Command::AskOnTheSide => self.ask_on_the_side_in_front(window, cx),
            Command::NextUnviewed => self.viewed_walk(window, cx),
            Command::PreviousFile => self.viewed_back(window, cx),
            Command::MarkAllViewed => self.viewed_mark_all(cx),
            Command::ClearViewed => self.viewed_clear(cx),
            Command::ContinueFromSummary => self.carry_on_here(window, cx),
            // The lines of the Mac's menu bar that a window with none has no other door to (`build177`, t4): each does what its line does.
            Command::About => {
                crate::settings_ui::open_on_about();
                cx.emit(WorkspaceEvent::Settings);
            }
            Command::Minimize => window.minimize_window(),
            Command::ZoomWindow => crate::caption::zoom(window),
            // The shell steps through the computers, as it does for the two lines of the menu.
            Command::NextComputer => window.dispatch_action(Box::new(NextMachine), cx),
            Command::PreviousComputer => window.dispatch_action(Box::new(PreviousMachine), cx),
            Command::OpenConfigFile => {
                if let Err(error) = crate::config::open_settings() {
                    cx.emit(WorkspaceEvent::TellError(tr_f!("The settings file could not be opened: {}", crate::io_words::why(&error))));
                }
            }
            Command::OpenSshConfig => {
                if let Err(error) = crate::ssh_agent::open_config() {
                    cx.emit(WorkspaceEvent::TellError(tr_f!("The ssh configuration could not be opened: {}", crate::io_words::why(&error))));
                }
            }
            Command::ToggleFullScreen => window.toggle_fullscreen(),
            Command::ZenMode => self.toggle_zen(window, cx),
            // The shell closes the window, as it does for the key and the Shell menu's line (`Shell::close_window`).
            Command::CloseWindow => window.dispatch_action(Box::new(CloseWindow), cx),
        }
    }

    /// The lens of a program (a tree, a table) on the block that the pane in front has of one, or off again; where the pane has none the window
    /// says `none` quietly in the pane's corner, and it is no trouble.
    fn use_command_lens(&mut self, lens: crate::blocks::OutputLens, none: &str, cx: &mut Context<Self>) {
        let done = self.focused_pane().map(|pane| pane.view.clone()).is_some_and(|view| view.update(cx, |view, cx| view.use_lens(lens, cx)));
        if !done {
            self.say_plain_here(none.to_string(), cx);
        }
    }

    /// The design gallery over the window, or not (`Command::DesignGallery`, and the script step `gallery`).
    pub fn show_gallery(&mut self, on: bool, cx: &mut Context<Self>) {
        self.gallery = on;
        if !on {
            // What a script knows of the sheet's controls is not to be believed once it is away.
            crate::probe::forget_named("gallery-");
            crate::probe::forget_named("tooltip");
        }
        cx.notify();
    }

    /// What is done to the computer that this tab is on is done where the computers are: in the settings.
    pub(super) fn computer_do(&mut self, what: crate::settings_ui::Computing, cx: &mut Context<Self>) {
        if let Some(machine) = self.machine.clone() {
            cx.emit(WorkspaceEvent::ComputerDo(machine, what));
        }
    }

    /// A key that a person gave a command of the palette that the table of keys writes no row for (`keymap/commands.rs`): the command runs as its row of the palette would. The window
    /// with no tab does not hear it: what a command does with no tab to act on is the palette's to say there.
    pub(super) fn on_run_command(&mut self, action: &RunCommand, window: &mut Window, cx: &mut Context<Self>) {
        self.run_command(action.0, window, cx);
    }

    pub(super) fn on_new_tab(&mut self, _: &NewTab, window: &mut Window, cx: &mut Context<Self>) {
        self.run_command(Command::NewTab, window, cx);
    }

    pub(super) fn on_new_terminal(&mut self, _: &NewTerminal, window: &mut Window, cx: &mut Context<Self>) {
        self.run_command(Command::NewTerminal, window, cx);
    }

    pub(super) fn on_close_tab(&mut self, _: &CloseTab, window: &mut Window, cx: &mut Context<Self>) {
        self.run_command(Command::CloseTab, window, cx);
    }

    pub(super) fn on_pin_tab(&mut self, _: &PinTab, window: &mut Window, cx: &mut Context<Self>) {
        self.run_command(Command::PinTab, window, cx);
    }

    pub(super) fn on_reopen_closed_tab(&mut self, _: &ReopenClosedTab, window: &mut Window, cx: &mut Context<Self>) {
        self.run_command(Command::ReopenClosedTab, window, cx);
    }

    pub(super) fn on_rename_tab(&mut self, _: &RenameTab, window: &mut Window, cx: &mut Context<Self>) {
        self.run_command(Command::RenameTab, window, cx);
    }

    /// Shift-Command-R while a Browser pane has the keyboard (the key context `Browser`, bound deeper than Rename tab's own use of the chord) or the palette's `Hard reload`.
    pub(super) fn on_hard_reload(&mut self, _: &HardReload, window: &mut Window, cx: &mut Context<Self>) {
        self.run_command(Command::HardReload, window, cx);
    }

    pub(super) fn on_close_pane(&mut self, _: &ClosePane, window: &mut Window, cx: &mut Context<Self>) {
        self.run_command(Command::ClosePane, window, cx);
    }

    pub(super) fn on_split_right(&mut self, _: &SplitRight, window: &mut Window, cx: &mut Context<Self>) {
        self.run_command(Command::SplitRight, window, cx);
    }

    pub(super) fn on_split_down(&mut self, _: &SplitDown, window: &mut Window, cx: &mut Context<Self>) {
        self.run_command(Command::SplitDown, window, cx);
    }

    pub(super) fn on_split_best_fit(&mut self, _: &SplitBestFit, window: &mut Window, cx: &mut Context<Self>) {
        self.run_command(Command::SplitBestFit, window, cx);
    }

    pub(super) fn on_split_left(&mut self, _: &SplitLeft, window: &mut Window, cx: &mut Context<Self>) {
        self.run_command(Command::SplitLeft, window, cx);
    }

    pub(super) fn on_split_up(&mut self, _: &SplitUp, window: &mut Window, cx: &mut Context<Self>) {
        self.run_command(Command::SplitUp, window, cx);
    }

    pub(super) fn on_next_attention(&mut self, _: &NextAttention, window: &mut Window, cx: &mut Context<Self>) {
        self.run_command(Command::NextAttention, window, cx);
    }

    /// The key of the funnel of the tab list (b2515): it turns the filter over as the palette's row does, where the tabs stand in the list at the side; with the tabs along the top there is no
    /// funnel and the key stays in the file, as the row of the palette is not offered there.
    pub(super) fn on_toggle_activity_filter(&mut self, _: &ToggleActivityFilter, window: &mut Window, cx: &mut Context<Self>) {
        if self.vertical() {
            self.run_command(Command::ToggleActivity, window, cx);
        }
    }

    pub(super) fn on_next_tab(&mut self, _: &NextTab, window: &mut Window, cx: &mut Context<Self>) {
        self.run_command(Command::NextTab, window, cx);
    }

    pub(super) fn on_previous_tab(&mut self, _: &PreviousTab, window: &mut Window, cx: &mut Context<Self>) {
        self.run_command(Command::PreviousTab, window, cx);
    }

    pub(super) fn on_select_tab(&mut self, action: &SelectTab, window: &mut Window, cx: &mut Context<Self>) {
        // With another computer beside this one the list counts every computer's rows, as they are drawn (b900).
        if let Some(stops) = self.listed_stops(window, cx) {
            if let Some(stop) = tabs::tab_for_key(&stops, action.0) {
                self.go_to_stop(stop, window, cx);
            }
            return;
        }
        // The tabs are numbered as they are seen: those folded away have no number. The last tab
        // answers to the highest number, as in browsers. In the sidebar they are counted down the list.
        let shown: Vec<usize> = self
            .listed_tabs(window, cx)
            .unwrap_or_else(|| (0..self.tabs.len()).filter(|ix| !self.tab_folded(*ix)).collect());
        // The numbers that `tab_numbers` shows while Cmd is held are told by the same rule (`tabs::key_numbers`).
        if let Some(ix) = tabs::tab_for_key(&shown, action.0) {
            self.select_tab_at(ix, window, cx);
        }
    }

    pub(super) fn on_next_pane(&mut self, _: &FocusNextPane, window: &mut Window, cx: &mut Context<Self>) {
        if self.page_walks(PaneStep::Next, window, cx) {
            return;
        }
        self.run_command(Command::NextPane, window, cx);
    }

    pub(super) fn on_previous_pane(
        &mut self,
        _: &FocusPreviousPane,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.page_walks(PaneStep::Previous, window, cx) {
            return;
        }
        self.run_command(Command::PreviousPane, window, cx);
    }

    /// A move between the panes that is a step of the page's history while the browser's page or address has the keyboard (`browser_view::history_of`): the step is sent and
    /// the move is not made. On a Mac that is `⌘]` and `⌘[` (the next and the previous pane), on a PC Alt with the right and the left arrow.
    pub(super) fn page_walks(&mut self, step: PaneStep, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(walk) = history_of(crate::keymap::windows::windows_keys(), step) else { return false };
        if self.browser_shown() && (self.browser_has_keyboard(window) || self.browser_address_has_keyboard(window, cx)) {
            self.browser_send(walk.cmd());
            return true;
        }
        false
    }

    pub(super) fn on_equalize(&mut self, _: &EqualizePanes, window: &mut Window, cx: &mut Context<Self>) {
        self.run_command(Command::EqualizePanes, window, cx);
    }

    pub(super) fn on_toggle_appearance(
        &mut self,
        _: &ToggleAppearance,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.run_command(Command::ToggleAppearance, window, cx);
    }

    pub(super) fn on_bigger(&mut self, _: &IncreaseFontSize, window: &mut Window, cx: &mut Context<Self>) {
        self.run_command(Command::Bigger, window, cx);
    }

    pub(super) fn on_smaller(&mut self, _: &DecreaseFontSize, window: &mut Window, cx: &mut Context<Self>) {
        self.run_command(Command::Smaller, window, cx);
    }

    pub(super) fn on_reset_size(&mut self, _: &ResetFontSize, window: &mut Window, cx: &mut Context<Self>) {
        self.run_command(Command::ActualSize, window, cx);
    }

    pub(super) fn on_zoom_interface_in(&mut self, _: &IncreaseUiScale, window: &mut Window, cx: &mut Context<Self>) {
        self.run_command(Command::ZoomInterfaceIn, window, cx);
    }

    pub(super) fn on_zoom_interface_out(&mut self, _: &DecreaseUiScale, window: &mut Window, cx: &mut Context<Self>) {
        self.run_command(Command::ZoomInterfaceOut, window, cx);
    }

    pub(super) fn on_zoom_interface_reset(&mut self, _: &ResetUiScale, window: &mut Window, cx: &mut Context<Self>) {
        self.run_command(Command::ZoomInterfaceReset, window, cx);
    }

    pub(super) fn on_open_settings(&mut self, _: &OpenSettings, window: &mut Window, cx: &mut Context<Self>) {
        self.run_command(Command::OpenSettings, window, cx);
    }

    pub(super) fn on_open_customize(&mut self, _: &OpenCustomize, window: &mut Window, cx: &mut Context<Self>) {
        self.run_command(Command::OpenCustomize, window, cx);
    }

    pub(super) fn on_open_welcome(&mut self, _: &OpenWelcome, window: &mut Window, cx: &mut Context<Self>) {
        self.run_command(Command::OpenWelcome, window, cx);
    }

    pub(super) fn on_open_find(&mut self, _: &OpenFind, window: &mut Window, cx: &mut Context<Self>) {
        self.run_command(Command::Find, window, cx);
    }

    pub(super) fn on_find_next(&mut self, _: &FindNext, window: &mut Window, cx: &mut Context<Self>) {
        self.run_command(Command::FindNext, window, cx);
    }

    pub(super) fn on_find_previous(&mut self, _: &FindPrevious, window: &mut Window, cx: &mut Context<Self>) {
        // With no find open Shift-Command-G lists the folders to go to, where a shell stands at its prompt (b3545, Rex Beta's `pane.go_to_directory`): a find that is open is stepped as it was,
        // and the palette's own `Find previous` row is a find's still.
        if self.folders_in_place_of_find(cx) {
            self.open_folders_to_go_to(window, cx);
            return;
        }
        self.run_command(Command::FindPrevious, window, cx);
    }

    pub(super) fn on_ask_agent(&mut self, _: &AskAgent, window: &mut Window, cx: &mut Context<Self>) {
        self.run_command(Command::AskAgent, window, cx);
    }

    pub(super) fn on_ask_on_the_side(&mut self, _: &AskOnTheSide, window: &mut Window, cx: &mut Context<Self>) {
        self.run_command(Command::AskOnTheSide, window, cx);
    }

    pub(super) fn on_insert_recent_path(&mut self, _: &InsertRecentPath, window: &mut Window, cx: &mut Context<Self>) {
        self.run_command(Command::InsertRecentPath, window, cx);
    }

    pub(super) fn on_go_to_recent_directory(&mut self, _: &GoToRecentDirectory, window: &mut Window, cx: &mut Context<Self>) {
        self.run_command(Command::GoToRecentDirectory, window, cx);
    }

    pub(super) fn on_open_history(&mut self, _: &OpenHistory, window: &mut Window, cx: &mut Context<Self>) {
        if self.browser_shown() && (self.browser_has_keyboard(window) || self.browser_address_has_keyboard(window, cx)) {
            self.browser_send(crate::browser::Cmd::Reload);
            return;
        }
        self.run_command(Command::History, window, cx);
    }

    pub(super) fn on_toggle_files(&mut self, _: &ToggleFiles, window: &mut Window, cx: &mut Context<Self>) {
        self.run_command(Command::Files, window, cx);
    }

    pub(super) fn on_toggle_files_fill(&mut self, _: &ToggleFilesFill, window: &mut Window, cx: &mut Context<Self>) {
        self.run_command(Command::FilesFill, window, cx);
    }

    pub(super) fn on_copy_thread_link(&mut self, _: &CopyThreadLink, window: &mut Window, cx: &mut Context<Self>) {
        self.run_command(Command::CopyThreadLink, window, cx);
    }

    pub(super) fn on_show_keyboard_shortcuts(&mut self, _: &ShowKeyboardShortcuts, window: &mut Window, cx: &mut Context<Self>) {
        self.run_command(Command::ShowKeyboardShortcuts, window, cx);
    }

    pub(super) fn on_focus_sessions(&mut self, _: &FocusSessions, window: &mut Window, cx: &mut Context<Self>) {
        self.focus_sessions_panel(window, cx);
    }

    pub(super) fn on_focus_files(&mut self, _: &FocusFiles, window: &mut Window, cx: &mut Context<Self>) {
        self.focus_files_panel(window, cx);
    }

    /// Command-Z within seven seconds of a press of Archive (b3724): the newest archive that is still in the fold is taken back. A press that no
    /// archive waits for is let go on to what has the keyboard (a pane, the field of a Thread), so that the key is theirs again after the seven seconds.
    pub(super) fn on_undo_archive(&mut self, _: &UndoArchive, _: &mut Window, cx: &mut Context<Self>) {
        if !self.undo_last_archive(cx) {
            cx.propagate();
        }
    }

    /// Shift-Command-Z straight after an undo of an archive (b3604): the archive that was taken back last is put away again. A press that no undo waits for is let go on to what has the keyboard
    /// (a pane, the field of a Thread, which has a Redo of its own in a deeper context), as Command-Z is.
    pub(super) fn on_redo_archive(&mut self, _: &RedoArchive, _: &mut Window, cx: &mut Context<Self>) {
        if !self.redo_last_archive(cx) {
            cx.propagate();
        }
    }

    pub(super) fn on_focus_changes(&mut self, _: &FocusChanges, window: &mut Window, cx: &mut Context<Self>) {
        self.focus_changes_panel(window, cx);
    }

    pub(super) fn on_open_branch_picker(&mut self, _: &OpenBranchPicker, window: &mut Window, cx: &mut Context<Self>) {
        self.run_command(Command::OpenBranchPicker, window, cx);
    }

    pub(super) fn on_go_to_line(&mut self, _: &GoToLine, window: &mut Window, cx: &mut Context<Self>) {
        self.run_command(Command::GoToLine, window, cx);
    }

    pub(super) fn on_next_unviewed(&mut self, _: &NextUnviewed, window: &mut Window, cx: &mut Context<Self>) {
        self.viewed_walk(window, cx);
    }

    pub(super) fn on_context_menu(&mut self, _: &ContextMenu, window: &mut Window, cx: &mut Context<Self>) {
        self.open_focused_context_menu(window, cx);
    }

    pub(super) fn on_open_projects(&mut self, _: &OpenProjects, window: &mut Window, cx: &mut Context<Self>) {
        self.run_command(Command::Projects, window, cx);
    }

    pub(super) fn on_open_tabs(&mut self, _: &OpenTabs, window: &mut Window, cx: &mut Context<Self>) {
        self.run_command(Command::GoToTab, window, cx);
    }

    pub(super) fn on_open_sessions(&mut self, _: &OpenSessions, window: &mut Window, cx: &mut Context<Self>) {
        self.run_command(Command::GoToSession, window, cx);
    }

    pub(super) fn on_open_notices(&mut self, _: &OpenNotices, window: &mut Window, cx: &mut Context<Self>) {
        self.run_command(Command::Notices, window, cx);
    }

    pub(super) fn on_find_file(&mut self, _: &FindFile, window: &mut Window, cx: &mut Context<Self>) {
        self.run_command(Command::FindFile, window, cx);
    }

    pub(super) fn on_search_in_files(&mut self, _: &SearchInFiles, window: &mut Window, cx: &mut Context<Self>) {
        self.run_command(Command::SearchInFiles, window, cx);
    }

    pub(super) fn on_next_search_result(&mut self, _: &NextSearchResult, window: &mut Window, cx: &mut Context<Self>) {
        self.run_command(Command::NextSearchResult, window, cx);
    }

    pub(super) fn on_previous_search_result(&mut self, _: &PreviousSearchResult, window: &mut Window, cx: &mut Context<Self>) {
        self.run_command(Command::PreviousSearchResult, window, cx);
    }

    pub(super) fn on_open_gallery(&mut self, _: &OpenGallery, window: &mut Window, cx: &mut Context<Self>) {
        self.run_command(Command::OpenGallery, window, cx);
    }

    /// Opens the bar for finding text in the focused pane. A pane that shows a Thread is searched by the Thread's own bar: the terminal
    /// behind it is not drawn, and a bar that opened there would take the keyboard to a place that is not on the screen (the palette's Find,
    /// and the key with the keyboard outside the Thread, came here).
    fn open_find(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // A Markdown file that is set as a page is in front of the change and has a bar of its own (`card/preview/page_find.rs`); a file shown as its lines leaves the key to what is behind.
        if self.page_find_open(window, cx) {
            return;
        }
        // A change that is looked at in the panel has a bar of its own (b3573); one that cannot be searched, or is not in front, leaves the key to the pane.
        if self.peek_find_open(window, cx) {
            return;
        }
        if let Some(chat) = self.focused_pane().filter(|pane| pane.shows_chat()).and_then(|pane| pane.chat.clone()) {
            chat.update(cx, |chat, cx| chat.find_by_key(window, cx));
            return;
        }
        let Some(view) = self.focused_pane().map(|pane| pane.view.clone()) else {
            return;
        };
        let remembered = self.last_find.clone();
        view.update(cx, |view, cx| view.open_find(&remembered, window, cx));
    }

    /// The next match in the focused pane, toward older text or newer; with
    /// no find bar open, it opens.
    fn find_step(&mut self, older: bool, window: &mut Window, cx: &mut Context<Self>) {
        // The next match of a Markdown page, or of a change that is looked at in the panel, goes down it (the key that says `older` goes forward in it).
        if self.page_find_step(older, window, cx) || self.peek_find_step(older, window, cx) {
            return;
        }
        if let Some(chat) = self.focused_pane().filter(|pane| pane.shows_chat()).and_then(|pane| pane.chat.clone()) {
            chat.update(cx, |chat, cx| chat.find_step_by_key(older, window, cx));
            return;
        }
        let Some(view) = self.focused_pane().map(|pane| pane.view.clone()) else {
            return;
        };
        if !view.update(cx, |view, cx| view.find_step(older, cx)) {
            self.open_find(window, cx);
        }
    }

    pub(super) fn on_minimize(&mut self, _: &Minimize, window: &mut Window, _: &mut Context<Self>) {
        window.minimize_window();
    }

    pub(super) fn on_zoom(&mut self, _: &Zoom, window: &mut Window, _: &mut Context<Self>) {
        crate::caption::zoom(window);
    }

    /// The View menu's `Enter Full Screen` or `Exit Full Screen`: the window goes to full screen, or back, as the palette's row does (`Command::ToggleFullScreen`).
    pub(super) fn on_toggle_full_screen(&mut self, _: &ToggleFullScreen, window: &mut Window, _: &mut Context<Self>) {
        window.toggle_fullscreen();
    }

    /// What this frame found of the window: whether it fills the screen. The palette's row says `Exit full screen` while it does, and the View menu's line says
    /// `Exit Full Screen`. The menu is the application's and has one state for all its windows, so it is built again when THIS window changes (`app::show_full_screen`):
    /// with two windows in two states it shows the one that changed last.
    pub(super) fn note_full_screen(&self, window: &Window, cx: &mut Context<Self>) {
        let now = window.is_fullscreen();
        if self.full_screen.replace(now) != now {
            cx.defer(move |cx| crate::app::show_full_screen(now, cx));
        }
    }

    pub(super) fn on_new_thread(&mut self, _: &NewThread, window: &mut Window, cx: &mut Context<Self>) {
        self.run_command(Command::NewChat, window, cx);
    }

    /// Option-Shift-Command-N and the Shell menu's New Thread on Computer: the list of the computers that a Thread can be started on (b3539).
    pub(super) fn on_new_thread_on_computer(&mut self, _: &NewThreadOnComputer, window: &mut Window, cx: &mut Context<Self>) {
        self.run_command(Command::NewThreadOnComputer, window, cx);
    }

    pub(super) fn on_toggle_sessions(&mut self, _: &ToggleSessions, window: &mut Window, cx: &mut Context<Self>) {
        self.toggle_sessions(window, cx);
    }

    pub(super) fn on_toggle_tab_layout(&mut self, _: &ToggleTabLayout, window: &mut Window, cx: &mut Context<Self>) {
        let command = if self.vertical() && !self.sidebar.away { Command::HorizontalTabs } else { Command::VerticalTabs };
        self.run_command(command, window, cx);
    }

    /// The View menu's `Show or Hide Tab List`, the one key of the tabs wherever they stand (his A1212c): the tabs that hide by the setting (`tabs_hide`) have their drawer or their strip in or out, and the tabs
    /// that stand (`Always`) are put away by the commands of the palette and brought back by them, the list at either side and the bar along the top or the foot alike.
    pub(super) fn on_toggle_tab_list(&mut self, _: &ToggleTabList, window: &mut Window, cx: &mut Context<Self>) {
        // Zen mode keeps the list away: what asks for it ends Zen and leaves the list as the person had it (`zen.rs`).
        if self.zen_on() {
            self.leave_zen(window, cx);
            return;
        }
        // The strip that hides (`tabs_hide`, with the tabs along the top) is brought or put away by the same key; a bar that a hand put away is not that: the key lays it back.
        if self.strip_hides() && !self.sidebar.hiding.strip.away {
            self.toggle_the_strip(cx);
            return;
        }
        if self.tabs_hide_on() && !self.sidebar.away {
            self.toggle_the_drawer(cx);
            return;
        }
        let command = if self.tabs_are_away() { Command::ShowTabList } else { Command::HideTabList };
        self.run_command(command, window, cx);
    }

    /// Ends the programs this window's server runs, and the app with them. A server that did not end is not quit on as if it had: the window stays, the panes are still there, and the words say so
    /// (the caller puts them where they are read, `Shell::quit_and_end`). A person who was told that the panes ended, and opened the app again, found the old server with them.
    pub fn quit_and_end(&mut self, cx: &mut Context<Self>) -> Result<(), String> {
        if let Err(words) = self.end_panes() {
            log::warn!("{words}");
            return Err(words);
        }
        cx.quit();
        Ok(())
    }

    /// Ends the programs this window's server runs, and forgets the layout that they were in. The update from the window does the same before it starts a
    /// build that speaks another language than the server did (`update_window.rs`). The server is waited for until its key file is gone
    /// (`Session::shutdown_and_wait`), not for a fixed time that a server with much to save outlasts. Where it does not end in `SERVER_ENDS_WITHIN` the words say so, and the
    /// layout is kept: the panes are still there to come back to.
    pub(super) fn end_panes(&mut self) -> Result<(), String> {
        let ended = self.session.shutdown_and_wait(&crate::config::socket_path(), SERVER_ENDS_WITHIN);
        if ended.is_ok() && self.persist {
            // A layout that was handed over to be written (`save_soon`) would be written after the file is gone, and come back.
            State::wait_for_saves();
            // Nothing is left for a layout to come back to.
            let _ = std::fs::remove_file(crate::config::state_path_for(self.machine.as_deref()));
            self.persist = false;
        }
        ended
    }

    /// What the rows `Server` and `Session server` of Settings say of the server that holds this window's panes, as a read that is made again each time it is asked: what holds them (`Session::holder`), how that
    /// server stands with turning into this window's build in place (`Session::turn_waiting`, and with it what is left of the wait for a server that said nothing), and whether it says that it can (`Session::server_turns`).
    /// A copy that was made when the Settings window was would say `turning` for as long as the window lives, for the wait for a server that said nothing runs out while the page is open.
    pub fn server_reader(&self) -> impl Fn() -> (crate::session::Holder, crate::session::Turn, bool, Option<std::time::Duration>) + 'static {
        let session = self.session.clone();
        move || {
            let (turn, wait_left) = session.turn_waiting();
            (session.holder(), turn, session.server_turns(), wait_left)
        }
    }
}
