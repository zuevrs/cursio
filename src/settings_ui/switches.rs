//! The switches of the Terminal and the Notifications pages as data: what the palette turns into `Enable X` and `Disable X` (`set bell`,
//! `build106`, t3).
//!
//! Each switch of the two pages has a row here: the name the page gives its control (`told-bell`), how to read it from the settings,
//! what sets it, the words that the palette says it with, and what must be on for it to do anything. The sixteen cells of the notification
//! grid are not written out: they come from the grid's own table (`config::grid`), so a cell that the grid gains is a command at once.
//!
//! The palette is made from this list, and a test holds it to what the pages build (`window_tests/switch_commands.rs`): every switch that
//! either page draws is here, and every row here is drawn by a page, so a switch that a later pack adds to a page and does not put here
//! turns that test red and says which one it is. Nothing else lists the switches.

use super::{Page, Pick};
use crate::config::grid::{self, State, Way};
use crate::config::{self, Config};

/// What stands in the way of a switch while another is off: the words that say so, and the way to read the other one.
pub struct Needs {
    pub on: fn(&Config) -> bool,
    pub words: &'static str,
}

/// Who makes the command of a switch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hand {
    /// The palette makes it from this row.
    Made,
    /// A command written by hand is the switch's (the variant of `palette::Command` that is named), and the palette does not make a second.
    Own(&'static str),
}

/// A switch of a page.
pub struct Switch {
    /// The name that the page gives the control, which a script clicks: the key of the command.
    pub id: &'static str,
    pub page: Page,
    /// What follows `Enable` and `Disable` in the palette.
    pub named: &'static str,
    /// More words that find it, besides its name.
    pub words: &'static str,
    /// Whether it is on, as the general settings have it.
    pub on: fn(&Config) -> bool,
    /// What sets it.
    pub pick: fn(bool) -> Pick,
    pub needs: Option<Needs>,
    pub hand: Hand,
}

/// Banners are what the rows of what a notification says hang under: the page does not show them while they are off.
const BANNERS: Needs = Needs { on: |config| config.notifications.enabled, words: tr_const!("Banners are off") };

/// The switches of the two pages, the Terminal page first and each page in the order it draws them.
pub const SWITCHES: &[Switch] = &[
    Switch {
        id: "copy-on-select",
        page: Page::Terminal,
        named: tr_const!("copy on select"),
        words: "clipboard mouse selected text",
        on: |config| config.terminal.copy_on_select,
        pick: Pick::CopyOnSelect,
        needs: None,
        hand: Hand::Made,
    },
    Switch {
        id: "copy-flash",
        page: Page::Terminal,
        named: tr_const!("flash of copied text"),
        words: "copy flash shine glow highlight animation motion",
        on: |config| config.terminal.copy_flash,
        pick: Pick::CopyFlash,
        needs: None,
        hand: Hand::Made,
    },
    Switch {
        id: "tab-title-generated",
        page: Page::Terminal,
        named: tr_const!("generated titles"),
        words: "tab title names program folder heading ssh vim prefer",
        on: |config| config.terminal.tab_title == config::TabTitle::Generated,
        pick: |on| Pick::TabTitle(if on { config::TabTitle::Generated } else { config::TabTitle::Shell }),
        needs: None,
        hand: Hand::Made,
    },
    Switch {
        id: "paste-confirm",
        page: Page::Terminal,
        named: tr_const!("paste confirmation"),
        words: "ask before pasting several lines multiline warning shell safety",
        on: |config| config.terminal.paste_confirm,
        pick: Pick::PasteConfirm,
        needs: None,
        hand: Hand::Made,
    },
    Switch {
        id: "terminal-min-contrast",
        page: Page::Terminal,
        named: tr_const!("minimum contrast"),
        words: "readable colours colors dim dark illegible floor",
        on: |config| config.terminal.terminal_min_contrast,
        pick: Pick::TerminalMinContrast,
        needs: Some(super::hung::PALETTE_IS_FORCED),
        hand: Hand::Made,
    },
    Switch {
        id: "force-palette",
        page: Page::Terminal,
        named: tr_const!("forced theme palette for text"),
        words: "force theme colors colours nearest ansi 16 truecolor 256 oklab contrast scheme",
        on: |config| config.terminal.force_palette,
        pick: Pick::ForcePalette,
        needs: None,
        hand: Hand::Made,
    },
    Switch {
        id: "clipboard-osc52",
        page: Page::Terminal,
        named: tr_const!("copying to the clipboard by programs"),
        words: "osc 52 osc52 tmux vim ssh remote write escape sequence",
        on: |config| config.clipboard_osc52 == config::ClipboardOsc52::Write,
        pick: |on| Pick::ClipboardOsc52(if on { config::ClipboardOsc52::Write } else { config::ClipboardOsc52::Off }),
        needs: None,
        hand: Hand::Made,
    },
    Switch {
        id: "secure-keyboard-entry",
        page: Page::Terminal,
        named: tr_const!("secure keyboard entry"),
        words: "password privacy keylogger event tap",
        on: |config| config.secure_keyboard_entry,
        pick: Pick::SecureKeyboardEntry,
        needs: None,
        hand: Hand::Own("ToggleSecureKeyboardEntry"),
    },
    Switch {
        id: "auto-secure-input",
        page: Page::Terminal,
        named: tr_const!("protection of password prompts"),
        words: "secure keyboard entry sudo ssh passphrase tmux",
        on: |config| config.auto_secure_input,
        pick: Pick::AutoSecureInput,
        needs: None,
        hand: Hand::Made,
    },
    Switch {
        id: "smooth-scroll",
        page: Page::Terminal,
        named: tr_const!("smooth scrolling"),
        words: "scroll pixels rows",
        on: |config| config.terminal.smooth_scroll,
        pick: Pick::SmoothScroll,
        needs: None,
        hand: Hand::Made,
    },
    Switch {
        id: "overscroll",
        page: Page::Terminal,
        named: tr_const!("overscroll"),
        words: "pull bounce scroll edge",
        on: |config| config.terminal.overscroll,
        pick: Pick::Overscroll,
        needs: Some(super::hung::SCROLLING_IS_NOT_SMOOTH),
        hand: Hand::Made,
    },
    Switch {
        id: "remote-echo",
        page: Page::Terminal,
        named: tr_const!("echo at once on remote panes"),
        words: "computers ssh typing latency",
        on: |config| config.terminal.remote_echo,
        pick: Pick::RemoteEcho,
        needs: None,
        hand: Hand::Made,
    },
    Switch {
        id: "suggest",
        page: Page::Terminal,
        named: tr_const!("command suggestions"),
        words: "autosuggest complete history inline grey gray rest of a command",
        on: |config| config.terminal.suggest,
        pick: Pick::Suggest,
        needs: None,
        hand: Hand::Made,
    },
    Switch {
        id: "tab-menu",
        page: Page::Terminal,
        named: tr_const!("tab menu"),
        words: "complete completion list flags subcommands",
        on: |config| config.terminal.tab_menu,
        pick: Pick::TabMenu,
        needs: None,
        hand: Hand::Made,
    },
    Switch {
        id: "history-at-once",
        page: Page::Terminal,
        named: tr_const!("saving each command at once"),
        words: "history zsh write file",
        on: |config| config.terminal.history_at_once,
        pick: Pick::HistoryAtOnce,
        needs: None,
        hand: Hand::Made,
    },
    Switch {
        id: "shell-integration",
        page: Page::Terminal,
        named: tr_const!("shell integration"),
        words: "shells say where commands are prompts osc 133 marks",
        on: |config| config.terminal.shell_integration,
        pick: Pick::ShellIntegration,
        needs: None,
        hand: Hand::Made,
    },
    Switch {
        id: "command-blocks",
        page: Page::Terminal,
        named: tr_const!("command marks"),
        words: "mark each command blocks margin tick exit status",
        on: |config| config.terminal.command_blocks,
        pick: Pick::CommandBlocks,
        needs: None,
        hand: Hand::Made,
    },
    Switch {
        id: "transient-prompts",
        page: Page::Terminal,
        named: tr_const!("folding of old prompts"),
        words: "fold transient prompts collapse starship powerlevel10k",
        on: |config| config.terminal.transient_prompts,
        pick: Pick::TransientPrompts,
        needs: None,
        hand: Hand::Made,
    },
    Switch {
        id: "lens-json",
        page: Page::Terminal,
        named: tr_const!("JSON formatting"),
        words: "output lens format pretty print raw object api response command block more",
        on: |config| config.terminal.lens_json,
        pick: Pick::LensJson,
        needs: None,
        hand: Hand::Made,
    },
    Switch {
        id: "lens-stacktrace",
        page: Page::Terminal,
        named: tr_const!("folding of stack frames"),
        words: "output lens stack trace stacktrace fold panic exception backtrace command block more",
        on: |config| config.terminal.lens_stacktrace,
        pick: Pick::LensStacktrace,
        needs: None,
        hand: Hand::Made,
    },
    Switch {
        id: "lens-long",
        page: Page::Terminal,
        named: tr_const!("folding of long output"),
        words: "output lens long flood lines screens fold unfold command block more",
        on: |config| config.terminal.lens_long,
        pick: Pick::LensLong,
        needs: None,
        hand: Hand::Made,
    },
    Switch {
        id: "cursor-fade",
        page: Page::Terminal,
        named: tr_const!("cursor fade"),
        words: "blink cursor",
        on: |config| config.terminal.cursor_fade,
        pick: Pick::CursorFade,
        needs: Some(super::hung::CURSOR_DOES_NOT_BLINK),
        hand: Hand::Made,
    },
    Switch {
        id: "cursor-trail",
        page: Page::Terminal,
        named: tr_const!("cursor trail"),
        words: "cursor jump trail fade glow motion",
        on: |config| config.terminal.cursor_trail,
        pick: Pick::CursorTrail,
        needs: None,
        hand: Hand::Made,
    },
    Switch {
        id: "cursor-glow",
        page: Page::Terminal,
        named: tr_const!("cursor glow"),
        words: "cursor glow light halo shine flash",
        on: |config| config.terminal.cursor_glow,
        pick: Pick::CursorGlow,
        needs: None,
        hand: Hand::Made,
    },
    Switch {
        id: "cursor-glide",
        page: Page::Terminal,
        named: tr_const!("smooth cursor movement"),
        words: "cursor glide smooth move movement animation motion jump caret typing",
        on: |config| config.terminal.cursor_glide,
        pick: Pick::CursorGlide,
        needs: None,
        hand: Hand::Made,
    },
    Switch {
        id: "font-ligatures",
        page: Page::Terminal,
        named: tr_const!("font ligatures"),
        words: "ligature arrows programming code font",
        on: |config| crate::termfont::ligatures_on(&config.font),
        pick: Pick::FontLigatures,
        needs: None,
        hand: Hand::Made,
    },
    Switch {
        id: "scrollback-saved",
        page: Page::Terminal,
        named: tr_const!("history on disk"),
        words: "keep each pane history scrollback save restore restart",
        on: |config| config.terminal.scrollback_saved > 0,
        pick: Pick::ScrollbackSaved,
        needs: None,
        hand: Hand::Made,
    },
    Switch {
        id: "pane-tape",
        page: Page::Terminal,
        named: tr_const!("tape of agent panes"),
        words: "keep tape record replay agent panes output hour read at minutes ago screen past what happened",
        on: |config| config.terminal.pane_tape,
        pick: Pick::PaneTape,
        needs: None,
        hand: Hand::Made,
    },
    Switch {
        id: "recent-paths",
        page: Page::Terminal,
        named: tr_const!("recently used paths"),
        words: "insert recent path paths folders files commands history list",
        on: |config| config.terminal.recent_paths,
        pick: Pick::RecentPaths,
        needs: None,
        hand: Hand::Made,
    },
    Switch {
        id: "resize-anchors",
        page: Page::Terminal,
        named: tr_const!("last line anchoring while resizing"),
        words: "resize resizing anchor anchors bottom last line lower edge pane height divider drag history jump smooth",
        on: |config| config.terminal.resize_anchors_bottom,
        pick: Pick::ResizeAnchorsBottom,
        needs: None,
        hand: Hand::Made,
    },
    Switch {
        id: "resize-slides",
        page: Page::Terminal,
        named: tr_const!("line sliding while resizing"),
        words: "resize resizing slide slides rows lines glide animate animation motion smooth jump divider drag height",
        on: |config| config.terminal.resize_slides_rows,
        pick: Pick::ResizeSlidesRows,
        needs: None,
        hand: Hand::Made,
    },
    Switch {
        id: "match-program-background",
        page: Page::Terminal,
        named: tr_const!("matching of the program's background"),
        words: "colour color editor vim neovim helix band padding pane head alternate screen",
        on: |config| config.terminal.match_program_background,
        pick: Pick::MatchProgramBackground,
        needs: None,
        hand: Hand::Made,
    },
    Switch {
        id: "match-program-head",
        page: Page::Terminal,
        named: tr_const!("matching of the program's background by the head"),
        words: "colour color editor vim neovim helix head header title band padding pane follow own keep",
        on: |config| config.terminal.match_program_head,
        pick: Pick::MatchProgramHead,
        needs: Some(super::hung::PANE_KEEPS_ITS_COLORS),
        hand: Hand::Made,
    },
    // One switch for each family of looks (b3499), on the Appearance page since b5001: each stands in the card of its mode's strip (`theme_pair.rs`). The palette's own `Enable extended palette` turns the one of the look in use, so both leave their command to it. Each is named in the words
    // of its row's title ("Extended dark palette", as `rows_of_switches.tsv` binds them): that is what makes `rows::covered_by_a_switch` take the row's door away, and a door left standing is the first line for
    // "extended palette" in the palette, before the command, and a press on it only opens Settings (found by `schemes_swipe_walk_gui`).
    Switch {
        id: "extended-palette-dark",
        page: Page::Appearance,
        named: tr_const!("extended palette in dark themes"),
        words: "256 colours colors cube grey gray ramp ansi xterm oklab look theme scheme dark",
        on: |config| config.terminal.extended_palette_for(true),
        pick: Pick::ExtendedPaletteDark,
        needs: None,
        hand: Hand::Own("ToggleExtendedPalette"),
    },
    Switch {
        id: "extended-palette-light",
        page: Page::Appearance,
        named: tr_const!("extended palette in light themes"),
        words: "256 colours colors cube grey gray ramp ansi xterm oklab look theme scheme light",
        on: |config| config.terminal.extended_palette_for(false),
        pick: Pick::ExtendedPaletteLight,
        needs: None,
        hand: Hand::Own("ToggleExtendedPalette"),
    },
    Switch {
        id: "display-p3",
        page: Page::Terminal,
        named: tr_const!("Display P3"),
        words: "wide gamut colour color space srgb vivid saturated screen monitor display p3 profile",
        on: |config| config.terminal.display_p3,
        pick: Pick::DisplayP3,
        needs: None,
        hand: Hand::Made,
    },
    Switch {
        id: "smooth-resize",
        page: Page::Terminal,
        named: tr_const!("smooth resizing"),
        words: "resize resizing reflow text drag divider window edge program told size once redraw settle smooth terminal pane",
        on: |config| config.terminal.smooth_resize,
        pick: Pick::SmoothResize,
        needs: None,
        hand: Hand::Made,
    },
    Switch {
        id: "alt-click-moves-cursor",
        page: Page::Terminal,
        named: tr_const!("moving the cursor by a click"),
        words: "option alt click cursor move reposition place position prompt line typing arrow keys shell mouse caret",
        on: |config| config.terminal.alt_click_moves_cursor,
        pick: Pick::AltClickMovesCursor,
        needs: None,
        hand: Hand::Made,
    },
    Switch {
        id: "selection-round",
        page: Page::Terminal,
        named: tr_const!("round selection corners"),
        words: "selection rounded highlight selected text square outline",
        on: |config| config.terminal.selection_round,
        pick: Pick::SelectionRound,
        needs: None,
        hand: Hand::Made,
    },
    Switch {
        id: "selection-reverse",
        page: Page::Terminal,
        named: tr_const!("reversed selection"),
        words: "selection reverse reversed invert swap colours colors cell text fill highlight selected",
        on: |config| config.terminal.selection_reverse,
        pick: Pick::SelectionReverse,
        needs: None,
        hand: Hand::Made,
    },
    Switch {
        id: "autobalance-panes",
        page: Page::Terminal,
        named: tr_const!("keeping panes even"),
        words: "autobalance balance equalize same size split resize open close divider",
        on: |config| config.autobalance_panes,
        pick: Pick::AutobalancePanes,
        needs: None,
        hand: Hand::Made,
    },
    Switch {
        id: "fade-window-inactive",
        page: Page::Terminal,
        named: tr_const!("fade when the window is in the back"),
        words: "fade inactive background unfocused behind other app away dim panes",
        on: |config| config.fade_window_inactive,
        pick: Pick::FadeWindowInactive,
        needs: None,
        hand: Hand::Made,
    },
    Switch {
        id: "focus-border-sheen",
        page: Page::Terminal,
        named: tr_const!("rim light on the line"),
        words: "rim light sheen gradient shine glow bright lighter edge line focus border highlight pane front corner",
        on: |config| config.focus_border_sheen,
        pick: Pick::FocusBorderSheen,
        needs: Some(super::hung::LINE_IS_OFF),
        hand: Hand::Made,
    },
    Switch {
        id: "pane-buttons-at-rest",
        page: Page::Terminal,
        named: tr_const!("pane buttons at rest"),
        words: "pane head header buttons tools rest faint dim visible always show hover clear split zoom close menu",
        on: |config| config.pane_buttons_at_rest,
        pick: Pick::PaneButtonsAtRest,
        needs: Some(super::hung::HEAD_IS_NOT_ON_HOVER),
        hand: Hand::Made,
    },
    Switch {
        id: "focus-border",
        page: Page::Terminal,
        named: tr_const!("highlighting the pane in front"),
        words: "highlight active pane outline line border keyboard front focus",
        on: |config| config.focus_border,
        pick: Pick::FocusBorder,
        needs: None,
        hand: Hand::Made,
    },
    Switch {
        id: "focus-follows-mouse",
        page: Page::Terminal,
        named: tr_const!("focus follows mouse"),
        words: "pointer hover cursor over pane keyboard click sloppy focus",
        on: |config| config.focus_follows_mouse,
        pick: Pick::FocusFollowsMouse,
        needs: None,
        hand: Hand::Made,
    },
    Switch {
        id: "notifications",
        page: Page::Notifications,
        named: tr_const!("banners"),
        words: "notifications alerts banner",
        on: |config| config.notifications.enabled,
        pick: Pick::Notifications,
        needs: None,
        hand: Hand::Made,
    },
    Switch {
        id: "dock-badge",
        page: Page::Notifications,
        named: tr_const!("dock badge"),
        words: "number icon count red asks waiting",
        on: |config| config.dock_badge(),
        pick: Pick::DockBadge,
        needs: None,
        hand: Hand::Made,
    },
    Switch {
        id: "told-bell",
        page: Page::Notifications,
        named: tr_const!("notifications of the bell"),
        words: "bell beep sound program rang",
        on: |config| config.notifications.bell,
        pick: Pick::NotifyBell,
        needs: Some(BANNERS),
        hand: Hand::Made,
    },
    // The flash of a pane stands beside the bell's banner on the Notifications page and needs no banner (his A1163d: a row of the Terminal page until then).
    Switch {
        id: "visual-bell",
        page: Page::Notifications,
        named: tr_const!("visual bell"),
        words: "flash beep pane",
        on: |config| config.terminal.visual_bell,
        pick: Pick::VisualBell,
        needs: None,
        hand: Hand::Made,
    },
    Switch {
        id: "told-programs",
        page: Page::Notifications,
        named: tr_const!("messages from programs"),
        words: "notices osc escape sequence notifications",
        on: |config| config.notifications.programs,
        pick: Pick::NotifyPrograms,
        needs: Some(BANNERS),
        hand: Hand::Made,
    },
    Switch {
        id: "notify-commands",
        page: Page::Notifications,
        named: tr_const!("exit code in banners"),
        words: "say how it ended command failed worked status",
        on: |config| config.terminal.notify_commands,
        pick: Pick::NotifyCommands,
        needs: Some(BANNERS),
        hand: Hand::Made,
    },
    Switch {
        id: "told-buttons",
        page: Page::Notifications,
        named: tr_const!("buttons on banners"),
        words: "allow deny open answer",
        on: |config| config.notifications.banner_buttons,
        pick: Pick::NotifyButtons,
        needs: Some(BANNERS),
        hand: Hand::Made,
    },
    Switch {
        id: "told-limit-reset",
        page: Page::Notifications,
        named: tr_const!("limit reset notifications"),
        words: "tell me when a limit resets continue thread",
        on: |config| config.notifications.limit_reset,
        pick: Pick::NotifyLimitReset,
        needs: Some(BANNERS),
        hand: Hand::Made,
    },
    Switch {
        id: "told-focus-mute",
        page: Page::Notifications,
        named: tr_const!("quiet in a focus"),
        words: "focus do not disturb dnd sleep work mute sound tone chime",
        on: |config| config.notifications.focus_mute,
        pick: Pick::NotifyFocusMute,
        needs: None,
        hand: Hand::Made,
    },
    Switch {
        id: "settings-limit-go-on",
        page: Page::Notifications,
        named: tr_const!("continue when a limit resets"),
        words: "limit reset continue thread by itself automatically overnight",
        on: |config| config.limit_go_on,
        pick: Pick::LimitGoOn,
        needs: None,
        hand: Hand::Made,
    },
    Switch {
        id: "settings-limit-near",
        page: Page::Notifications,
        named: tr_const!("warn when a limit is near"),
        words: "limit near almost close warn warning plan usage thread line",
        on: |config| config.limit_near,
        pick: Pick::LimitNear,
        needs: None,
        hand: Hand::Made,
    },
];

/// The name that a cell of the grid has on the page and in a script: `notify-grid-needs-banner`.
pub fn cell_id(state: State, way: Way) -> String {
    format!("notify-grid-{}-{}", state.word(), way.word())
}

/// Where a switch comes from: a row of the table, or a cell of the grid.
#[derive(Clone, Copy)]
enum Source {
    Row(&'static Switch),
    Cell(State, Way),
}

fn sources() -> impl Iterator<Item = Source> {
    SWITCHES.iter().map(Source::Row).chain(grid::STATES.into_iter().flat_map(|state| grid::WAYS.into_iter().map(move |way| Source::Cell(state, way))))
}

impl Source {
    fn id(self) -> String {
        match self {
            Source::Row(row) => row.id.to_string(),
            Source::Cell(state, way) => cell_id(state, way),
        }
    }

    fn on(self, config: &Config) -> bool {
        match self {
            Source::Row(row) => (row.on)(config),
            Source::Cell(state, way) => config.notifications.cell(state, way, config.dock_badge_counts()),
        }
    }

    fn pick(self, on: bool) -> Pick {
        match self {
            Source::Row(row) => (row.pick)(on),
            Source::Cell(state, way) => Pick::NotifyCell(state, way, on),
        }
    }

    fn named(self) -> String {
        match self {
            Source::Row(row) => tr!(row.named).to_string(),
            Source::Cell(state, way) => format!("{} {}", state.title().to_lowercase(), way.word()),
        }
    }

    fn words(self) -> String {
        match self {
            Source::Row(row) => row.words.to_string(),
            Source::Cell(state, way) => format!("notification grid {} {} told", state.title().to_lowercase(), way.title().to_lowercase()),
        }
    }

    fn needs(self) -> Option<&'static Needs> {
        match self {
            Source::Row(row) => row.needs.as_ref(),
            Source::Cell(..) => None,
        }
    }

    fn page(self) -> Page {
        match self {
            Source::Row(row) => row.page,
            Source::Cell(..) => Page::Notifications,
        }
    }

    fn hand(self) -> Hand {
        match self {
            Source::Row(row) => row.hand,
            Source::Cell(..) => Hand::Made,
        }
    }
}

/// A switch as the palette lists it, for the settings as they are now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fact {
    /// The name of the switch on its page: what the command is kept under and what a script clicks (`palette-set-told-bell`).
    pub id: String,
    /// `Enable bell` while it is off and `Disable bell` while it is on: what a press goes to.
    pub title: String,
    /// What a press goes to.
    pub to: bool,
    /// The words that find it besides its title.
    pub words: String,
    /// The page the switch is on, as the page is called in the settings (`Terminal`): said under its title.
    pub page: &'static str,
    /// Why nothing can be done now: another switch that it hangs under is off. The command says so and does nothing.
    pub blocked: Option<&'static str>,
}

/// What the palette says it will do: `Enable` for a switch that is off, `Disable` for one that is on.
pub fn title_of(named: &str, on: bool) -> String {
    format!("{} {}", if on { tr!("Disable") } else { tr!("Enable") }, named)
}

/// The commands of the switches that the palette makes, for these settings: one for each switch, by the state it is in. A switch that has a
/// command of its own written by hand (`Hand::Own`) is not here.
pub fn facts(config: &Config) -> Vec<Fact> {
    facts_as(crate::os_words::windows_words(), config)
}

/// `facts` for a system that is Windows (`windows`) or is not, so that one test says both. On Windows a switch that only a Mac has (the protection of
/// password prompts) is not made a command: it would change nothing there (`mac_only::switch_is_a_macs`). The number on the Dock icon is not one of them
/// any more: Windows lays it over the button on the taskbar (`build209_win_notifications_taskbar`).
pub fn facts_as(windows: bool, config: &Config) -> Vec<Fact> {
    sources()
        .filter(|source| source.hand() == Hand::Made)
        .filter(|source| !(windows && super::mac_only::switch_is_a_macs(&source.id())))
        .map(|source| {
            let on = source.on(config);
            Fact {
                id: source.id(),
                title: title_of(&source.named(), on),
                to: !on,
                words: format!("set enable disable turn on off toggle switch setting {} {}", source.named(), source.words()),
                page: source.page().title(),
                blocked: source.needs().filter(|needs| !(needs.on)(config)).map(|needs| tr!(needs.words)),
            }
        })
        .collect()
}

/// What sets the switch called `id` to `on`, when there is such a switch (one that the palette makes a command of, or one that has a command
/// of its own: the page's name for it either way).
pub fn pick_for(id: &str, on: bool) -> Option<Pick> {
    sources().find(|source| source.id() == id).map(|source| source.pick(on))
}

/// Whether the switch called `id` is on in these settings (the tests hold the table to what the pages draw).
#[cfg(test)]
pub fn is_on(id: &str, config: &Config) -> Option<bool> {
    sources().find(|source| source.id() == id).map(|source| source.on(config))
}

/// Why a press of the switch called `id` changes nothing now: the switch it hangs under is off (the page does not draw it then).
pub fn blocked(id: &str, config: &Config) -> Option<&'static str> {
    let source = sources().find(|source| source.id() == id)?;
    source.needs().filter(|needs| !(needs.on)(config)).map(|needs| tr!(needs.words))
}

/// Every name that the table and the grid know, for the tests.
#[cfg(test)]
pub fn ids() -> Vec<String> {
    sources().map(Source::id).collect()
}

/// The commands written by hand that stand for a switch of the table, as the names of the `palette::Command` variants (for the tests).
#[cfg(test)]
pub fn own_commands() -> Vec<(&'static str, &'static str)> {
    SWITCHES
        .iter()
        .filter_map(|row| match row.hand {
            Hand::Own(command) => Some((row.id, command)),
            Hand::Made => None,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn every_switch_has_a_name_of_its_own_and_the_grid_adds_sixteen() {
        let ids = ids();
        let unique: HashSet<&String> = ids.iter().collect();
        assert_eq!(unique.len(), ids.len(), "two switches of one name: {ids:?}");
        assert_eq!(ids.len(), SWITCHES.len() + 16, "the table and the sixteen cells of the grid");
        for id in &ids {
            assert!(!id.contains(' ') && id == &id.to_lowercase(), "{id:?} is a name that a script can click");
        }
    }

    #[test]
    fn a_switch_that_is_on_offers_disable_and_one_that_is_off_offers_enable() {
        let config = Config::default();
        for fact in facts(&config) {
            let on = is_on(&fact.id, &config).unwrap();
            assert_eq!(fact.to, !on, "{}", fact.id);
            assert!(fact.title.starts_with(if on { "Disable " } else { "Enable " }), "{}: {}", fact.id, fact.title);
            assert!(!fact.title.starts_with("Toggle"), "a title says where a press goes, not that it flips: {}", fact.title);
        }
    }

    #[test]
    fn a_pick_goes_to_the_state_it_is_told_and_changes_the_one_key_it_names() {
        let config = Config::default();
        for fact in facts(&config) {
            let pick = pick_for(&fact.id, fact.to).unwrap_or_else(|| panic!("no pick for {}", fact.id));
            assert_ne!(pick, pick_for(&fact.id, !fact.to).unwrap(), "{}: the two ways are two picks", fact.id);
            let changes = pick.changes();
            // One key is set; a switch whose key had an older name (`terminal-min-contrast`) clears that name in the same table too, so that the file never says it twice.
            let sets: Vec<_> = changes.iter().filter_map(|change| match change { crate::config_edit::Change::Set { table, .. } => Some(*table), _ => None }).collect();
            assert_eq!(sets.len(), 1, "{}: one key is set: {changes:?}", fact.id);
            assert!(
                changes.iter().all(|change| match change {
                    crate::config_edit::Change::Set { .. } => true,
                    crate::config_edit::Change::Unset { table, .. } => *table == sets[0],
                    _ => false,
                }),
                "{}: no other key is touched: {changes:?}",
                fact.id
            );
        }
        assert_eq!(pick_for("no-such-switch", true), None);
    }

    #[test]
    fn a_pick_written_to_a_file_is_read_back_as_the_state_it_went_to() {
        let config = Config::default();
        for fact in facts(&config) {
            let pick = pick_for(&fact.id, fact.to).unwrap();
            let written = crate::config_edit::apply("", &pick.changes()).unwrap_or_else(|why| panic!("{}: {why:?}", fact.id));
            let read = Config::parse(&written).unwrap_or_else(|why| panic!("{}: {why:?}\n{written}", fact.id));
            assert_eq!(is_on(&fact.id, &read), Some(fact.to), "{}: {written:?}", fact.id);
            // And the way back: a switch that was turned to the other state and is turned to what it was is read back as that, so a pick of the way back that names the wrong word fails here.
            let back = pick_for(&fact.id, !fact.to).unwrap();
            let rewritten = crate::config_edit::apply(&written, &back.changes()).unwrap_or_else(|why| panic!("{}: back: {why:?}", fact.id));
            let read_back = Config::parse(&rewritten).unwrap_or_else(|why| panic!("{}: back: {why:?}\n{rewritten}", fact.id));
            assert_eq!(is_on(&fact.id, &read_back), Some(!fact.to), "{}: back: {rewritten:?}", fact.id);
        }
    }

    // Mended to the new fact (a row that waits on another setting is not drawn, `hung.rs`): the switches that hang under the banners are no longer the only ones that say what stands in their way, so the
    // test says it of each master: what is blocked is what hangs on a setting that stands the other way, and nothing else.
    #[test]
    fn what_hangs_on_another_setting_says_so_while_that_setting_stands_the_other_way_and_nothing_else_does() {
        let start = Config::default();
        let banners_off = Config::parse("[notifications]\nenabled = false\n").unwrap();
        let blocked_in = |config: &Config| -> Vec<String> {
            let mut ids: Vec<String> = facts(config).into_iter().filter(|fact| fact.blocked.is_some()).map(|fact| fact.id).collect();
            ids.sort();
            ids
        };
        let hanging_on = |words: &str| -> Vec<&str> {
            SWITCHES.iter().filter(|row| row.needs.as_ref().is_some_and(|needs| needs.words == words)).map(|row| row.id).collect()
        };
        let under_banners = hanging_on(BANNERS.words);
        assert!(under_banners.contains(&"told-bell") && !under_banners.contains(&"notifications"), "Banners is the one they hang under");
        // At the start the banners are on, and three masters of the Terminal page are off (smooth scrolling, the blink and the program's background), so only what hangs on those is blocked.
        let at_start = ["cursor-fade", "match-program-head", "overscroll"];
        assert_eq!(blocked_in(&start), at_start);
        // With the banners off what hangs under them is blocked too, and still nothing else.
        let mut both: Vec<String> = at_start.iter().copied().chain(under_banners.iter().copied()).map(str::to_string).collect();
        both.sort();
        assert_eq!(blocked_in(&banners_off), both);
        let note = facts(&banners_off).into_iter().find(|fact| fact.id == "told-bell").and_then(|fact| fact.blocked);
        assert_eq!(note, Some("Banners are off"));
        // The master that stands the other way says so for each of the six that a row of the table hangs a switch on.
        let palette_forced = Config::parse("[terminal]\nforce_palette = true\n").unwrap();
        assert!(blocked("terminal-min-contrast", &palette_forced).is_some() && blocked("terminal-min-contrast", &start).is_none());
        let line_off = Config::parse("focus_border = false\n").unwrap();
        assert!(blocked("focus-border-sheen", &line_off).is_some() && blocked("focus-border-sheen", &start).is_none());
        let head_always = Config::parse("pane_head = \"always\"\n").unwrap();
        assert!(blocked("pane-buttons-at-rest", &head_always).is_some() && blocked("pane-buttons-at-rest", &start).is_none());
    }

    #[test]
    fn a_switch_with_a_command_of_its_own_is_not_made_twice() {
        let config = Config::default();
        let made: Vec<String> = facts(&config).into_iter().map(|fact| fact.id).collect();
        for (id, command) in own_commands() {
            assert!(!made.iter().any(|made| made == id), "{id} has {command}, and the palette makes no second");
            assert!(pick_for(id, true).is_some(), "{id} still has its pick, for the command that is its own");
        }
        // Mended to the NEW fact (fix163, t1): build118 t3 wrote `Enable extended palette` by hand after this test was, so the table leaves that switch to
        // its command as it leaves the secure keyboard entry to its own (a second command of the same title would be two rows of one name).
        // Mended to the NEW fact (b3499): the switch is one for each family of looks and the command, the one command, turns the switch of the look in use.
        assert_eq!(
            own_commands(),
            [("secure-keyboard-entry", "ToggleSecureKeyboardEntry"), ("extended-palette-dark", "ToggleExtendedPalette"), ("extended-palette-light", "ToggleExtendedPalette")]
        );
    }

    #[test]
    fn the_cells_of_the_grid_are_commands_by_the_words_of_their_row_and_column() {
        let config = Config::default();
        let facts = facts(&config);
        let cell = |state: State, way: Way| facts.iter().find(|fact| fact.id == cell_id(state, way)).unwrap();
        assert_eq!(cell(State::Needs, Way::Banner).title, "Disable needs you banner", "on by default");
        assert_eq!(cell(State::Done, Way::Sound).title, "Enable done sound", "off by default");
        assert_eq!(cell(State::Working, Way::Mark).title, "Disable working mark");
        assert_eq!(cell(State::Error, Way::Badge).title, "Enable error badge");
        assert!(cell(State::Done, Way::Sound).to);
        assert_eq!(pick_for("notify-grid-done-sound", true), Some(Pick::NotifyCell(State::Done, Way::Sound, true)));
    }

    #[test]
    fn a_title_is_what_the_switch_is_named_with_the_word_for_where_a_press_goes() {
        assert_eq!(title_of("bell", false), "Enable bell");
        assert_eq!(title_of("bell", true), "Disable bell");
    }
}
