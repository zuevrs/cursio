use gpui_kit::{Action, actions};

actions!(
    cursio,
    [
        // Inside one terminal.
        CopySelection,
        PasteClipboard,
        SelectAllText,
        ClearScreen,
        // The workspace.
        NewTab,
        CloseTab,
        RenameTab,
        ClosePane,
        SplitRight,
        SplitDown,
        NextTab,
        PreviousTab,
        // The agents used last, as a list that Control-Tab opens (`workspace/recent_agents`): forward from the one used before this one, and back from the one used longest ago.
        OpenRecentAgents,
        OpenLeastRecentAgents,
        // Every tab at once, as pictures.
        ShowAllTabs,
        FocusNextPane,
        FocusPreviousPane,
        FocusPaneLeft,
        FocusPaneRight,
        FocusPaneUp,
        FocusPaneDown,
        EqualizePanes,
        // A pane put away as a card in the pile, and the cards fanned over the panes (`workspace/park`).
        ParkPane,
        ParkedPanes,
        // The tab in front moved one place along the strip (`move_tab`: a pinned tab stays among the pinned).
        MoveTabLeft,
        MoveTabRight,
        // The tab in front moved one row up or down in the list at the side, inside its project; along the top, left and right (`build96`, t5).
        MoveTabUp,
        MoveTabDown,
        ToggleAppearance,
        IncreaseFontSize,
        DecreaseFontSize,
        ResetFontSize,
        // The size of the whole interface, not of the text of the panes.
        IncreaseUiScale,
        DecreaseUiScale,
        ResetUiScale,
        TogglePalette,
        NextAttention,
        // The agents of the window one by one in the order of the tabs (b3590).
        NextAgent,
        PreviousAgent,
        // The funnel of the tab list: only what the agents do, or every tab (b2515).
        ToggleActivityFilter,
        NextMachine,
        PreviousMachine,
        OpenSettings,
        // The sheet of what the agents on this Mac can use, in one place (`Customize`, build172).
        OpenCustomize,
        OpenWelcome,
        About,
        OpenFind,
        FindNext,
        FindPrevious,
        OpenHistory,
        ToggleFiles,
        FindFile,
        OpenProjects,
        AskAgent,
        OpenTabs,
        OpenSessions,
        // The list of the notices (`workspace/notices_list.rs`, build240).
        OpenNotices,
        // The composer of a conversation, while it offers commands or files.
        OfferUp,
        OfferDown,
        OfferAccept,
        OfferClose,
        // The prompts that were typed in omp's sessions, from the field of a Thread of omp (`ctrl+r`).
        OpenPromptHistory,
        // The application.
        Minimize,
        Zoom,
        Quit,
        QuitAndEndSessions,
        // Inside one terminal, for a shell that says where its prompts are.
        PreviousPrompt,
        NextPrompt,
        SelectLastOutput,
        CopyLastOutput,
        // The output of the block the pointer is on.
        SelectBlockOutput,
        // Tabs: pinned to the start of the row, and brought back when closed.
        PinTab,
        ReopenClosedTab,
        // The pane that has the keyboard fills the tab, or goes back among the others.
        ZoomPane,
        // Shell and View menus.
        NewThread,
        ToggleSessions,
        ToggleTabLayout,
        ToggleTabList,
        // The View menu's Customize View: the same menu as the right press on the bar's empty place.
        CustomizeView,
        // Application and Help menus.
        Hide,
        HideOthers,
        ShowAll,
        OpenConfigFile,
        // The Help menu's Cursio Guide: the guide that the palette's `Open the guide` opens, as a line of the menu (`guide.rs`).
        OpenGuide,
        // The three panels and the right-click menu of what has the keyboard.
        FocusSessions,
        FocusFiles,
        FocusChanges,
        ContextMenu,
        // The paste of the Thread's field that is never a chip: Shift and Command and V.
        PasteAsText,
        // The divider of the pane that has the keyboard, a step the way of the arrow (`⌃⌘`), and the pane itself against the one that lies
        // that way (`⌥⇧⌘`): `workspace/pane_keys.rs`.
        ResizePaneLeft,
        ResizePaneRight,
        ResizePaneUp,
        ResizePaneDown,
        MovePaneLeft,
        MovePaneRight,
        MovePaneUp,
        MovePaneDown,
        // The Cursio menu's check item: Secure Keyboard Entry on or off (`secure_keyboard_entry`).
        ToggleSecureKeyboardEntry,
        // The Help menu's Release Notes: the page of the version that runs.
        ReleaseNotes,
        // The Shell menu's New Terminal: a tab with a plain shell, whatever `new_tab` says New Tab opens.
        NewTerminal,
        // The pane that has the keyboard pops out of the split as a float over the others, or a float goes back into it (`workspace/float`).
        PopOutPane,
        // A question beside the Thread that has the keyboard, in a fork of it that only reads (`chat_ui/side`).
        AskOnTheSide,
        // The next file of the Changes list that is not viewed, opened (`build49_review_remembers`).
        NextUnviewed,
        // Back to the place before this one (a tab, a file) and forward again, as a browser's arrows (`workspace/nav_history.rs`, `build99`).
        GoBack,
        GoForward,
        // F6 and Shift-F6: the keyboard goes to the next or the previous area of the window (`workspace/focus_areas.rs`, `build99`).
        FocusNextArea,
        FocusPreviousArea,
        // The Help menu's Copy Version Info: one line with the version, the build, the system and the chip, on the clipboard (`version_info.rs`).
        CopyVersionInfo,
        // ⌘L in the change that is looked at over the panes and in the file that is read in the panel: the act of their button `Add to prompt`, as a key only (`keymap::PEEK_CONTEXT`, b509).
        AddToPrompt,
        // The Shell menu's Split Best Fit: Split Right or Split Down, whichever the shape of the pane that has the keyboard asks for (`build132`, b648).
        SplitBestFit,
        // The head's switch between a Thread and the agent's own screen, as a key (`build133` t5; `workspace/forms.rs`: `switch_form_focused`).
        SwitchForm,
        // The Cursio menu's Check for Updates...: the look for a newer Cursio at once (`workspace/update_now.rs`, `build135_updates_download`, t1).
        CheckForUpdates,
        // A `[keys]` entry `key-mode-leave`: the key mode that is on is turned off (`keymap::modes`, `keymap::listen`; k2 of `build184`).
        KeyModeLeave,
        // The list of the recent paths (`build186`, l2). It has no default key: it is the key a person gives it on the Keyboard page.
        InsertRecentPath,
        // The list of the folders to go to: Command-G where the shell of the pane waits for a command (the key context `Prompt`), and the palette's row anywhere.
        GoToRecentDirectory,
        // The keys between the person's own messages in a Thread, with the keyboard on the Thread and not in its field (`chat_ui/prompt_walk.rs`).
        ThreadPreviousPrompt,
        ThreadNextPrompt,
        // The keys that page a Thread, with the keyboard on the Thread and not in its field (`chat_ui/page_keys.rs`): a page up, a page down, to the start, to the end.
        ThreadPageUp,
        ThreadPageDown,
        ThreadStart,
        ThreadEnd,
        // The View menu's Enter Full Screen and Exit Full Screen: the window goes to full screen and back (`palette::Command::ToggleFullScreen`). Its key is Control-Command-F (`keymap/table.rs`).
        ToggleFullScreen,
        // Command-Z within seven seconds of a press of Archive in the Sessions list: the newest archive that is still in the fold is taken back (`workspace/card/session_archive_history.rs`, b3724).
        // Where no archive waits for it the key goes on to the pane or the field that has the keyboard.
        UndoArchive,
        // The files that the screen of the pane that has the keyboard names, in the system's Quick Look panel; a second press puts the panel away (`quicklook.rs`, b3544).
        QuickLook,
        // The links that the screen of the pane that has the keyboard shows, as a list to open one from: a web address, a link a program marked, a path of a file that is there (`links/screen.rs`, b3628).
        OpenScreenLink,
        // The settings, open on the Diagnostics page whichever page they were on: Rex Beta's `cmd+shift+,` (`client.diagnostics`, "opens Diagnostics"). The shell's root hears it
        // (`Shell::open_diagnostics`), so it works in the window with no tab too.
        OpenDiagnostics,
        // Search the text of the files of the project: the one search, narrowed to the lines that the files say.
        SearchInFiles,
        // The Edit menu's Next Search Result and Previous Search Result: one line after another of what the search of the files found (`workspace/text_hits.rs`). Their keys are F4 and Shift-F4.
        NextSearchResult,
        PreviousSearchResult,
        // The View menu's Show Thread Pictures: the pictures of the Thread in front, side by side in one sheet (`chat_ui/gallery.rs`). Its key is Shift-Command-'.
        OpenGallery,
        // The keys of the lines that wait for their turn, with the keyboard among them (`chat_ui/view_strips/queue_walk.rs`, `app/queue_keys.rs`): the arrows between the lines and the keys that act on
        // the one that is lit.
        QueueRowUp,
        QueueRowDown,
        QueueRowExit,
        QueueRowEdit,
        QueueRowRemove,
        QueueRowSend,
        // Shift-Up and Shift-Down with the keyboard on a line: it goes one place up or down among those that wait, as `Move up` and `Move down` in its menu take it.
        QueueRowMoveUp,
        QueueRowMoveDown,
        // `x`, `c` and `u` with the keyboard on a line: it is picked to be combined with the lines next to it (or put out of the pick), the picked lines are combined into one, a combination is split into the
        // messages it was made of (`chat_ui/view_strips/queue_join.rs`).
        QueueRowPick,
        QueueRowCombine,
        QueueRowSplit,
        // The Shell menu's Split Left and Split Up: the pane that has the keyboard is split as Split Right and Split Down split it, and the new pane takes the place to its LEFT or ABOVE it
        // (`workspace/tab_ops.rs`: `split_before`). Split Left has Command-Shift-Left; Split Up has no key of its own (`keymap/table.rs`).
        SplitLeft,
        SplitUp,
        // Zen mode: the window keeps one view and puts the chrome away, and the same key leaves it (`palette::Command::ZenMode`, `workspace/zen.rs`).
        ZenMode,
        // The Terminal pane that has the keyboard goes into copy mode, or out of it (`palette::Command::CopyMode`, `copy_mode`): its keys move a cursor over what the pane keeps, and the
        // program hears none of them. Its key is Command-Shift-E (Alt-Shift-E on Windows, `keymap/table.rs`).
        EnterCopyMode,
        // The session of the pane that has the keyboard goes into the fold at the foot of the Sessions list (`palette::Command::ArchiveSession`, b3700). Its key is Shift-Command-E in a Thread pane (`keymap/table.rs`; the Terminal's is Copy mode).
        ArchiveSession,
        // Close window (b3536): the whole window goes, with its tabs, as its red button does (`shell.rs`: `close_window`). Its key is Shift-Command-W (`keymap/table.rs`).
        CloseWindow,
        // The panel of the files and the changes fills the window, and back (b3556): Cursor's `enterEditorPanelFullscreen` and `exitEditorPanelFullscreen`. Its key is Shift-Command-M (`keymap/table.rs`).
        ToggleFilesFill,
        // Copy link to this Thread (b3588): the link of the agent and its session goes on the clipboard (`deeplink::thread_link`). Its key is Shift-Command-C in a Thread (`keymap/table.rs`).
        CopyThreadLink,
        // What the window hides at the top (the list's drawer, the strip of tabs, the top buttons) comes for a few seconds (`palette::Command::GlanceAtBar`, `workspace/glance.rs`). Its key is Option-Command-B.
        GlanceAtBar,
        // The head of every pane of the tab in front is drawn whole for a few seconds (`palette::Command::GlanceAtHeads`, `workspace/glance.rs`). Its key is Option-Command-Shift-T.
        GlanceAtHeads,
        // The update that waits is installed as soon as no agent of the window is at work (`palette::Command::InstallUpdateWhenIdle`, b3538; Rex's `client.update.accept_when_idle`). Its key is Option-Shift-Command-U (`keymap/table.rs`).
        InstallUpdateWhenIdle,
        // Option-Command-. (`workspace/actions.rs`: `open_branch_picker`): the Changes panel is shown and the list of branches opens in it, with the keyboard in its field.
        OpenBranchPicker,
        // Control-G (`workspace/card/preview/go_to.rs`): the bar that asks for a line of the file that is looked at opens under its head, with the keyboard in its field.
        GoToLine,
        // The Window menu's four ways back to a pane that had the keyboard: Go to Recent Pane and Focus Back in Window reach every tab, Go to Recent Pane in Tab and Focus Back in Tab
        // the panes of the tab in front (`workspace/pane_trail.rs`). Their keys are Control-Command-R, Shift-Control-Command-R, Control-Command-B and Shift-Control-Command-B (`keymap/table.rs`).
        GoToRecentPane,
        GoToRecentPaneInTab,
        FocusBackInWindow,
        FocusBackInTab,
        // The keys of the window as one page to read (b3579): the palette's own list of every command that has a key. Its key is Control-Shift-/ (`keymap/table.rs`).
        ShowKeyboardShortcuts,
        // The tabs by when they were in front, newest first (b3647, Cursor's `Ctrl+Tab`): the list opens on the tab before this one, and the same key again, with its modifier still held, goes on down
        // it; the tab that is lit comes to the front when the modifier is let go of (`workspace/recent_tabs.rs`). It has no chord of its own: Control-Tab is Next tab here, as in Rex Beta.
        RecentTabs,
        // The same list from its other end, oldest first (b3648, Cursor's `Ctrl+Shift+Tab`): it opens with the tab that has been out of front the longest lit, and its key goes UP the list. It has no chord of its own either.
        RecentTabsOldest,
        // Go to recent tab (b3540, Rex Beta's `client.tab.recent.in_session`): the tab that was in front before this one comes to the front, and a second press goes back,
        // so that two presses toggle between the last two tabs. The palette's `Go to recent tab` did this with no key (`workspace/goto.rs`); it has none still, for Rex Beta's Command-apostrophe
        // is the key of the 4 on a French keyboard (`keymap/table.rs`).
        GoToRecentTab,
        // The Shell menu's New Thread on Computer: the list of the computers that a Thread can be started on, and a pick starts it in that computer's window (b3539,
        // `workspace/palette.rs`: `open_thread_hosts`). It has Option-Shift-Command-N (`keymap/table.rs`).
        NewThreadOnComputer,
        // The page of the Browser is asked for again, with nothing of it taken from the cache (`palette::Command::HardReload`, `workspace/actions.rs`: `on_hard_reload`; b3811).
        // Its key is Shift-Command-R while a Browser pane has the keyboard, in a key context of its own (`keymap/table.rs`).
        HardReload,
        // Shift-Tab in the field of the Thread: the agent is asked for the next mode of its list (`chat_ui/key_steps.rs`, b3576).
        CycleMode,
        // Shift-Command-Z straight after an undo of an archive (`workspace/card/session_redo.rs`, b3604): the archive that was taken back last is put away again. Where no undo waits for it
        // the key goes on to the pane or the field that has the keyboard, as Command-Z does (`UndoArchive`).
        RedoArchive,
        // The Help menu's Copy Recent Events (b2577): a short text of what lately happened to the window (where the keyboard was, the keys that reached it, what the agents did), on the clipboard (`diary.rs`).
        CopyDiagnostics,
        // A line of the menu on the app's icon that only names the lines under it (`dock_menu`, b2579): nothing in the program hears it, so the system draws the line dim and it cannot be pressed.
        DockHeading,
        // Option-Shift-Tab in the field of the Thread: the keyboard goes back to the stop before the field, the chips over it and then the strip of the person's messages, whichever the agent is and
        // whether it lists modes or none (`chat_ui/key_steps.rs`; the row `chat-field-back`). Shift-Tab is the key of the agent's mode where it lists one (`CycleMode`).
        ChatFieldBack,
        // Mark as Unread on the pane that has the keyboard, whatever it is: a Terminal, a Browser or a Thread (`palette::Command::MarkAsUnread`, `workspace/unread_marks.rs`). Its key is Option-Command-U (`keymap/table.rs`).
        MarkAsUnread,
        // The remark key of a trial window (`remarks.rs`, `remark_ui.rs`): bound only where `CURSIO_HOME` is set, and in no table, menu or page.
        OpenRemark,
        // Control-S in the field of a Thread, whatever its agent: the draft is put aside in one slot and comes back once the next message is sent (`chat_ui/draft_stash.rs`).
        StashDraft,
        // Option-P, Option-T and Option-O in the field of a Thread: the next model, the next level of how much it thinks, and fast mode on or off, each asked of the agent as the menu of the model asks
        // it (`chat_ui/key_steps.rs`; the rows `thread-next-model`, `thread-next-thinking` and `thread-switch-fast` of the keymap).
        ThreadNextModel,
        ThreadNextThinking,
        ThreadSwitchFast,
        // Control-G in the field of a Thread, Claude Code's own key for the same: the draft goes to the person's editor, `$VISUAL` else `$EDITOR` of their shell, and what it leaves comes back
        // into the field (`chat_ui/view_editor.rs`, `workspace/draft_edit.rs`). It does nothing, and the key goes on, where the Thread is being edited in another way.
        EditDraft,
        // The Edit menu's Stop the Agent (`palette::Command::StopAgent`, `workspace/stop_door.rs`): the Thread in front is stopped as the Stop button at its field stops it. It has no key of its own, and the window
        // hears it only while there is something to stop, so the line is dim the rest of the time.
        StopAgent,
    ]
);

/// Switch to the tab at this position, counting from zero.
#[derive(Clone, PartialEq, Action)]
#[action(namespace = cursio, no_json)]
pub struct SelectTab(pub usize);

/// A `[keys]` entry that types a key (`send-ctrl-u`): the key, in the words of `cursio keys`, typed into the Terminal pane that has the keyboard
/// (`keymap::send`, `view.rs`; `build132`, b648).
#[derive(Clone, PartialEq, Action)]
#[action(namespace = cursio, no_json)]
pub struct SendKey(pub String);

/// A `[keys]` entry `key-mode:NAME` (and the palette's line `Key mode: NAME`): the key mode of that name is turned on (`keymap::modes`,
/// `keymap::listen`; k2 of `build184`).
#[derive(Clone, PartialEq, Action)]
#[action(namespace = cursio, no_json)]
pub struct EnterKeyMode(pub String);

/// A key of `[[key_run]]` (`keymap::scripts`): runs the program of the entry at this place in the file's list, after one question when its line has
/// not been said yes to (`workspace/key_run.rs`; k3 of `build184`).
#[derive(Clone, PartialEq, Action)]
#[action(namespace = cursio, no_json)]
pub struct RunKeyScript(pub usize);

/// A line of the View menu's submenu `Tabs`: where the tabs stand (`config::TabsPlace`, the choice that Settings, Appearance has as `Tab position`).
#[derive(Clone, PartialEq, Action)]
#[action(namespace = cursio, no_json)]
pub struct PlaceTabs(pub crate::config::TabsPlace);

/// A line of the View menu's submenu `Pane Style`: how roomy the head of a pane is (`config::PaneStyle`).
#[derive(Clone, PartialEq, Action)]
#[action(namespace = cursio, no_json)]
pub struct StylePanes(pub crate::config::PaneStyle);

/// A line of the View menu's submenu `Interface Style`: Glass or Classic (`config::InterfaceStyle`).
#[derive(Clone, PartialEq, Action)]
#[action(namespace = cursio, no_json)]
pub struct StyleInterface(pub crate::config::InterfaceStyle);

/// A line of the View menu's submenu `Color Scheme`: the id of a scheme of the picker (`theme::schemes`).
#[derive(Clone, PartialEq, Action)]
#[action(namespace = cursio, no_json)]
pub struct PickScheme(pub String);

/// A key of `[[key_commands]]` (`keymap::run_commands`): runs the commands of the entry at this place in the file's list, one after another
/// (`workspace/key_commands.rs`; b3659).
#[derive(Clone, PartialEq, Action)]
#[action(namespace = cursio, no_json)]
pub struct RunKeyCommands(pub usize);
/// The key of a command of the palette that the table of keys has no row written for (`keymap::commands`): the window runs the command as its row of the palette
/// would (`workspace/actions.rs`).
#[derive(Clone, PartialEq, Action)]
#[action(namespace = cursio, no_json)]
pub struct RunCommand(pub crate::palette::Command);

/// A line of the menu on the app's icon (`dock_menu`, b2579), with what it does as `dock_menu::Act::word` wrote it. The Dock draws a line only where something hears its action, and no
/// window need be in front when it is pressed, so the program hears it as a whole (`app.rs`) and not in a window.
#[derive(Clone, PartialEq, Action)]
#[action(namespace = cursio, no_json)]
pub struct DockPick(pub String);
