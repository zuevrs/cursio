//! The Appearance and Terminal pages of the settings: colour scheme, window chrome, tab facts, terminal behaviour,
//! monospace font discovery, fallback font list, live terminal font preview, and shell history file location.

use super::*;
use crate::workspace::sidebar_swipe::{Heard, Verdict, last_heard};
use crate::design::{Form, Shaped};

/// What each of the cursor's rows says under its title, and the words a search for it goes by: the page and its search read the same ones.
pub(super) const CURSOR_SHAPE: (&str, &str) = (
    tr_const!("Auto is what the program asks for"),
    "cursor shape block rounded soft corners bar beam underline caret terminal pane auto program asks stays whatever it asks outline without the keyboard",
);
pub(super) const CURSOR_BLINK: (&str, &str) = (
    tr_const!("Auto blinks when the program asks for it"),
    "cursor blink blinking flash steady caret terminal pane off on auto program asks reduced motion in the pane that has the keyboard",
);
pub(super) const CURSOR_BLINK_INTERVAL: (&str, &str) = (
    tr_const!("How long the cursor is lit, and then dark, in milliseconds; about half a second is the usual"),
    "cursor blink interval speed slow normal fast custom rate pace pulse time between blinks milliseconds ms delay caret terminal pane",
);
/// How far a press of the interval's buttons moves it, in milliseconds.
const BLINK_STEP: u32 = 50;
pub(super) const CURSOR_FADE: (&str, &str) = (
    tr_const!("A blinking cursor fades in and out and does not switch"),
    "cursor fade fades smooth soft blink blinking opacity ease terminal pane in out switch",
);
/// The fade's line while the blink is off: the fade does nothing then.
const CURSOR_FADE_IDLE: &str = tr_const!("Does nothing while Blink is off");
/// What the cursor trail's row says under its title, and the words a search for it goes by (`build186`, l3).
pub(super) const CURSOR_TRAIL: (&str, &str) = (
    tr_const!("A cursor that jumps leaves a short trail of fading cells; not where the system is asked for less motion"),
    "cursor trail jump jumps leaves fading cells follow glow streak motion animation reduce terminal pane caret",
);
/// What the cursor glow's row says under its title, and the words a search for it goes by (b2511).
pub(super) const CURSOR_GLOW: (&str, &str) = (
    tr_const!("A soft light behind the cursor, brighter for a moment when a pane gets the keyboard"),
    "cursor glow light halo shine bloom flash arrive focus keyboard motion animation reduce terminal pane caret",
);
/// What the row of the trail's look says under its title, and the words a search for it goes by (b3458): the cells that a trail always was, and the named looks that are drawn as shapes. The sentence is one
/// line with no full stop, as the rows beside it have.
pub(super) const TRAIL_STYLE: (&str, &str) = (
    tr_const!("The look of the cursor trail; the sample under the rows plays the one chosen"),
    "trail style look cursor shader shaders effect effects warp sweep comet blaze tapered rainbow gradient frozen cells streak animation preview sample terminal pane caret",
);

/// What the copy flash's row says under its title, and the words a search for it goes by.
pub(super) const COPY_FLASH: (&str, &str) = (
    tr_const!("The cells you copied light up for a moment; not where the system is asked for less motion"),
    "copy flash shine glow highlight copied text selection fade animation motion reduce flash terminal pane",
);

/// What the Weight row says under its title: that a family without the weight asked for draws regular, or, for a family that has one weight only, that there is nothing to choose.
pub(super) fn weight_words(fixed: bool) -> &'static str {
    if fixed { tr!("Fixed by the font") } else { tr!("A family without that weight is drawn regular") }
}

/// The words a search for the Weight row goes by: the row's own and the ones of the line it says when the family has one weight only (`weight_words`). Which of the two lines the row says is told by the
/// text system, which the table of the search is made without, so both are held here and a word of either finds the row.
pub(super) const WEIGHT_WORDS: &str = "font weight light medium regular thin heavy terminal fixed by the font";

/// What the row of the tape of agent panes says under its title, and the words a search for it goes by.
pub(super) const PANE_TAPE: (&str, &str) = (
    tr_const!("Keeps the last hour of what an agent\u{2019}s pane printed, up to 64 MB each, so the screen of ten minutes ago can be read back; off deletes the tapes"),
    "tape record replay agent panes output hour read at minutes ago screen past what happened history private only you can read",
);

/// What the row of the recently used paths says under its title, and the words a search for it goes by.
pub(super) const RECENT_PATHS: (&str, &str) = (
    tr_const!("Insert recent path also lists the paths of the commands you ran, not only the folders of your panes"),
    "recent recently used paths insert path folders files commands history list palette cd vim",
);

/// What the three rows of a pane's size being dragged say under their titles, and the words a search for each goes by (`resize_look`).
pub(super) const RESIZE_ANCHOR: (&str, &str) = (
    tr_const!("The last line stays against the lower edge while a pane's height changes, and the history comes in at the top"),
    "resize resizing anchor anchors bottom last line lower edge pane height divider drag history jump smooth terminal resize-anchors-bottom",
);
pub(super) const RESIZE_SLIDE: (&str, &str) = (
    tr_const!("Lines glide to their new places where a change of height moves them, instead of jumping"),
    "resize resizing slide slides rows lines glide animate animation motion smooth jump divider drag height terminal resize-slides-rows",
);
pub(super) const RESIZE_REWRAP: (&str, &str) = (
    tr_const!("What the text does when a pane's width changes: wrap at once, or dissolve into its new lines while you drag"),
    "resize resizing rewrap re-wrap wrap reflow width fade cross-fade crossfade dissolve transition divider drag window edge smooth text terminal resize-rewrap",
);

/// What the row of the tab titles says under its title, and the words a search for it goes by.
pub(super) const TAB_TITLE: (&str, &str) = (
    tr_const!("Show the running program and its folder instead of the titles that programs set"),
    "tab title names generated shell program title osc heading pane head name tabs folder directory ssh vim automatic prefer generated titles",
);

/// What the row of the forced palette says under its title, and the words a search for it goes by (Rex: "Force theme palette for text").
pub(super) const FORCE_PALETTE: (&str, &str) = (
    tr_const!("Maps 24-bit and 256-colour text to the nearest of the theme\u{2019}s 16 colours, then corrects contrast"),
    "force theme palette colors colours text map nearest ansi 16 sixteen rgb truecolor 24-bit 256 extended oklab program programs contrast scheme",
);
/// What the minimum contrast's line says while the forced palette is on: it is included then, whatever its own switch says.
const MIN_CONTRAST_INCLUDED: &str = tr_const!("Included automatically while Force theme palette for text is on");

/// What the Option row says under its title, and the words a search for it goes by (the page and its search read the same ones). The sentence
/// of Auto, which is what the row has been since b1423, says what it leaves to the layout (`OptionKey::Auto`: a key whose character under Option is
/// a plain sign, as the German `@`, `|` and `[`, is typed and is not sent as Alt) and does not name the key, which a Mac calls Option and a PC Alt (only
/// the title goes through `os_words::system_words`). The last sentence is its scope: the window hands the choice to every Terminal pane it has, and
/// to the panes of each Computer too, since the key is turned into bytes here and not on the computer (`workspace::settings::apply_config`,
/// `Shell::apply_config`); Rex says the same of its own.
pub(super) const OPTION_KEY: (&str, &str) = (
    tr_const!("Alt sends Escape before the key; Special types the layout\u{2019}s characters. Auto sends Alt, except where the layout types a plain sign, as the German @, | and [. Applies to every Terminal, also on another computer"),
    "alt escape keyboard shells expect meta option special characters accents left right side one auto layout sign",
);

/// What the row of the click that moves the cursor says under its title, and the words a search for it goes by (`alt_click_moves_cursor`, b3631). The sentence names no key, which a Mac calls
/// Option and a PC Alt (only the title goes through `os_words::system_words`), and says where the click does nothing, so that a click that seems to be ignored is explained.
pub(super) const ALT_CLICK: (&str, &str) = (
    tr_const!("Moves the cursor of the line you are typing to where you click, with the arrow keys. Only at a shell prompt, not in a program that has its own screen or takes the mouse"),
    "option alt click cursor move moves reposition position prompt line typing arrow keys shell mouse caret edit command line readline zsh bash fish",
);

/// What each of the scrolling rows says under its title, and the words a search for it goes by (as the cursor's: the page and its search read the same).
pub(super) const SMOOTH_SCROLL: (&str, &str) = (
    tr_const!("Moves the text by the pixel and glides the steps of a wheel"),
    "smooth scrolling scroll pixel pixels trackpad wheel glide ease animation motion terminal pane rows whole lines reduce motion",
);
pub(super) const OVERSCROLL: (&str, &str) = (
    tr_const!("Gives a little at the ends of the history and springs back"),
    "overscroll rubber band bounce pull spring elastic end top bottom history live screen momentum inertia trackpad terminal pane",
);
/// What the row of the scroll speed says under its title, as a Mac says it and as a PC does (its key is Alt: `os_words::system_words`), and the words a search for it goes by.
pub(super) fn scroll_speed_words() -> (&'static str, &'static str) {
    (
        tr!(crate::os_words::system_words(tr_const!("Multiplies wheel and trackpad; Option on a wheel is five times faster"))),
        "scroll speed faster slower fast slow slowest fastest wheel trackpad mouse multiplier option alt five times terminal pane",
    )
}
/// What the row of the echo at once says under its title, and the words a search for it goes by (the page and its search read the same).
/// It does not answer to `prompt` or `password`: a search for those finds the rows that are about prompts and passwords, and
/// `perf_window_tests` pins what a search for `prompt` gives.
pub(super) const REMOTE_ECHO: (&str, &str) = (
    tr_const!("Shows what you type at once when a computer is slow to answer"),
    "echo at once remote computer ssh slow link latency lag typing dim underlined predictive local echo mosh pane letters",
);
/// What the rows of the pane's ground say under their titles, and the words a search for them goes by (the page and its search read the same).
pub(super) const MATCH_BACKGROUND: (&str, &str) = (
    tr_const!("The band round a program's screen and the head take its colour"),
    "match program background colour color editor vim neovim helix emacs band padding border edge pane head whole screen alternate screen paints one colour theme",
);
/// The head's own switch (b3174): it says under its title what it is for, and while the first switch is off it says that it does nothing.
pub(super) const MATCH_HEAD: (&str, &str) = (
    tr_const!("The head wears it too; off keeps the head's own colour"),
    "match program head header title bar pane colour color editor vim neovim helix band padding follow own keep",
);
const MATCH_HEAD_IDLE: &str = tr_const!("Does nothing while Match the program's background is off");
pub(super) const PADDING_COLOUR: (&str, &str) = (
    tr_const!("Edge cells' colours run on into it; Extend always leaves none out"),
    "padding colour color band border edge extend always background carried cells status line panel pane terminal round screen lone single cell mark checks ghostty",
);
/// The two rows of the extended palette (`extended_palette_dark` and `extended_palette_light`, b3499; the one switch of build118 t3 is the word of both until a file says
/// one of them): what each says under its title, and the words a search for it goes by.
pub(super) const EXTENDED_PALETTE_DARK: (&str, &str) = (
    tr_const!("Colours 16 to 255 come from the look in dark themes, not from xterm"),
    "extended palette 256 colours colors cube grey gray greys ramp ansi xterm generate generated palette-generate harmonious oklab look theme scheme programs bat fzf vim neovim btop dark night",
);
pub(super) const EXTENDED_PALETTE_LIGHT: (&str, &str) = (
    tr_const!("Colours 16 to 255 come from the look in light themes, not from xterm"),
    "extended palette 256 colours colors cube grey gray greys ramp ansi xterm generate generated palette-generate harmonious oklab look theme scheme programs bat fzf vim neovim btop light day paper",
);
/// The row `Use Display P3` (`display_p3`, b3498): what it says under its title, and the words a search for it goes by. A Mac's alone: a Windows page leaves the row out (`mac_only::ABSENT`).
pub(super) const DISPLAY_P3: (&str, &str) = (
    tr_const!("Vivid wide-gamut colours; off matches them as sRGB"),
    "display p3 use wide gamut colour color space colorspace srgb profile vivid saturated screen monitor matched match true colour truecolor mac rex",
);
/// The overscroll's line while smooth scrolling is off: a pane that moves by whole rows has nothing to pull.
const OVERSCROLL_IDLE: &str = tr_const!("Does nothing while Smooth scrolling is off");

/// The five steps of `scroll_speed` with the names that the row shows (`config::SCROLL_SPEED_STEPS`).
const SCROLL_SPEED_CHOICES: [(&str, f32); 5] = config::SCROLL_SPEED_STEPS;

/// What the two font rows that change how a glyph sits in its cell say under their titles, and the words a search for them goes by.
pub(super) const CELL_WIDTH: (&str, &str) = (
    tr_const!("100% is the font\u{2019}s own width; the text stays in the middle of its cell"),
    "font cell width character width letter spacing tracking wider narrower looser tighter columns grid terminal monospace percent points adjust-cell-width ghostty",
);
pub(super) const THICKEN: (&str, &str) = (
    tr_const!("Adds a second stroke: light is a quarter pixel, strong is half"),
    "font thicken thicker bolder heavier stroke embolden weight thin text fat retina screen light strong off font-thicken ghostty",
);
/// What the row `Thinner text` says under its title (`font.thin`), and what the search matches it against: the other way from `Thicker text`, a lighter weight of the family where it has one. The sentence
/// is one line with no full stop, as the rows beside it have.
pub(super) const THIN: (&str, &str) = (
    tr_const!("Light and strong draw a lighter weight, where the font has one"),
    "font thin thinner lighter thin strokes smoothing antialiasing anti-aliasing text weight fine hairline retina screen light strong off font-thin iterm",
);
/// What the row `Force bold and italic styles` says under its title (`font.force_styles`), and what the search matches it against: a family that has no bold or no italic face gets them drawn by hand.
pub(super) const FORCE_STYLES: (&str, &str) = (
    tr_const!("A family with no bold or italic gets them drawn by hand"),
    "font force bold italic styles faux fake synthetic synthesize synthesise missing face oblique embolden fatten lean slant terminal rex font-force-styles",
);
/// What the row `Font style` says under its title (`font.style`), and what the search matches it against: a face of the family by its name, which wins over the weight row.
pub(super) const FONT_STYLE: (&str, &str) = (
    tr_const!("A face of the family by name; it wins over the weight"),
    "font style face italic oblique slant lean regular book light medium bold named typeface terminal weight font-style rex",
);

#[cfg(test)]
std::thread_local! {
    /// The faces a test says the family has: the real ones are what this machine has, which no test may count on.
    pub(super) static FACES_TEST: std::cell::RefCell<Option<Vec<crate::font_face::Face>>> = const { std::cell::RefCell::new(None) };
}
/// The faces that a test says the family has, where one does; the window that is not a test never has any.
#[cfg(test)]
fn faces_a_test_says() -> Option<Vec<crate::font_face::Face>> {
    FACES_TEST.with(|faces| faces.borrow().clone())
}
#[cfg(not(test))]
fn faces_a_test_says() -> Option<Vec<crate::font_face::Face>> {
    None
}

/// What the row `Bold and italic` says under its title (`font.bold_italic`, b3496), and what the search matches it against: which of the two faces a program's text is drawn in. The sentence is one line with no
/// full stop, as the rows beside it have.
pub(super) const BOLD_ITALIC: (&str, &str) = (
    tr_const!("Which faces bold and italic text is drawn in; one that is left out is drawn regular"),
    "font bold italic faces face oblique slanted slant heavy emphasis style render draw program text regular plain both neither font-bold-italic",
);
/// What the two rows of the code say under their titles (`font.code_family`, `font.code_size`), and what the search matches them against: the code of a Thread, its diffs and the files that are
/// previewed, which are set in the panes' font and at the size they have always had until a person says otherwise. Each sentence is one line with no full stop, as the rows beside them have.
pub(super) const CODE_FONT: (&str, &str) = (
    tr_const!("Code in a Thread, diffs and file previews; the panes\u{2019} font unless set"),
    "code font family typeface monospace thread threads diff diffs preview previews file files block blocks listing different from the terminal font jetbrains fira",
);
pub(super) const CODE_SIZE: (&str, &str) = (
    tr_const!("A share of the usual size; 100% changes nothing"),
    "code size bigger smaller larger text zoom percent thread threads diff diffs preview previews file files block blocks",
);
/// What the row `Interface font` says under its title (`ui_font`), and what the search matches it against: the words of the window (the menus, the lists, the settings and the tabs), whose family the
/// system chooses until a person names one. The sentence is one line with no full stop, as the rows beside it have.
pub(super) const INTERFACE_FONT: (&str, &str) = (
    tr_const!("The words of the window, not the panes"),
    "interface window ui font family typeface text words menus lists labels sans serif system segoe inter roboto helvetica different from the terminal font",
);
/// How far a press on the code size's arrows moves it, in per cent.
const CODE_STEP: f32 = 10.0;
/// How far a press on the cell width's arrows moves it, in per cent.
const CELL_STEP: f32 = 5.0;

/// What the two rows of the room round a pane's text say under their titles (b3174: the sides and the bottom are two numbers), and the words a
/// search for them goes by.
pub(super) const PADDING_X: (&str, &str) = (
    tr_const!("The room at the two sides of the text of a pane; 10 is the usual"),
    "padding horizontal pane margin room space border gutter edge inset around the text terminal panes sides left right x how close the text is to the edge reset",
);
pub(super) const PADDING_Y: (&str, &str) = (
    tr_const!("The room under the last row of the text; 6 is the usual"),
    "padding vertical pane margin room space border gutter edge inset around the text terminal panes bottom under last row y how close the text is to the edge reset",
);
/// How far a press on the padding's arrows moves it, in points.
const PADDING_STEP: f32 = 2.0;

/// What the Scrollbar row says under its title, and the words a search for it goes by.
pub(super) const SCROLLBAR: (&str, &str) = (
    tr_const!("Automatic shows it while the history moves"),
    "scrollbar scroll bar thumb history track always never hide show automatic fade overlay terminal pane scrolling",
);

/// What the card of the output lenses says ONCE, under its heading, for its three rows: the door of a lens is its command in the palette, a lens starts only when it is asked for,
/// and off hides the door and does nothing more. The three rows said it one by one, the same sentence under each title (his A1163d, "the same thing twice"); they have their titles only now.
pub(super) const LENSES_ABOUT: &str = tr_const!("Each lens has a command in the palette and starts only when asked; off only takes the command away");
/// The words a search for each of the three rows of the output lenses goes by. The card's line is not searched, so the words of the sentence it replaced (palette, command, hide, show) stay with each row.
pub(super) const LENS_JSON: &str = "output lens json format formatting pretty print raw object array api response command block more list line palette command hide show terminal";
pub(super) const LENS_FRAMES: &str = "output lens stack trace stacktrace frames fold unfold panic exception error backtrace library runtime command block more list line palette command hide show terminal";
pub(super) const LENS_LONG: &str = "output lens long output fold unfold flood lines screens command block more list line palette command hide show terminal";
/// What the search is matched against for the row `Interface style`, beside its title: the page's row and the search's table share it.
pub(super) const INTERFACE_STYLE_WORDS: &str = "interface style glass classic translucent window blur transparent frosted vibrancy desktop see through contrast text solid look panels sidebar controls";
/// What the search is matched against for the row `Tab list` (`tabs_hide`), beside its title. The row took the place of two, `Sidebar swipe` (build118 t4) and `Auto-hide the tab list` (build124 t2, fix434), so the
/// words of BOTH stay (`window_tests/sidebar_swipe_row.rs` holds the two old lists and asks for each word): a person who looks for the swipe, the trackpad, `hide` or the Dock finds the row where they went.
/// These are a Mac's words: they name the View menu, whose line `Show or Hide Tab List` brings the tabs back (`app.rs`). A PC has no such menu, so it is given `TAB_LIST_WORDS_PC`.
pub(super) const TAB_LIST_WORDS: &str = "tab list always shown hidden at the edge sidebar swipe gesture two fingers trackpad horizontal scroll left right edge vertical tabs show hide put away bring back open close toggle option alt always off natural scrolling direction heard last swipe works hide the tab list auto-hide autohide auto hide side column hot edge drawer hover pointer mouse reveal comes back slide room space panes wide never bar names front tab dock taskbar on hover strip top bottom foot hidden reveal the tabs palette view menu f6 never locked out key brings";
/// The same words for a PC, without the View menu. A search is matched word by word, so with `menu` here and `bar` among the old words a search for the `menu bar` found this row, which a PC has no menu bar
/// for (`window_tests/hidden_rows.rs`: nothing on a PC is found by it).
const TAB_LIST_WORDS_PC: &str = "tab list always shown hidden at the edge sidebar swipe gesture two fingers trackpad horizontal scroll left right edge vertical tabs show hide put away bring back open close toggle option alt always off natural scrolling direction heard last swipe works hide the tab list auto-hide autohide auto hide side column hot edge drawer hover pointer mouse reveal comes back slide room space panes wide never bar names front tab dock taskbar on hover strip top bottom foot hidden reveal the tabs palette f6 never locked out key brings";

/// The column that the sentences of the row `Tab list` were cut for: two lines of them in 202 points (`tab_list_words`). The row's track has three choices and is 222 points wide, so beside it a window 480 points
/// wide left the sentence 133 and it was three lines; the track goes under the sentence there (`Row::words_least`), as the control of any row does when it would leave the words less.
const TAB_LIST_WORDS_LEAST: f32 = 202.0;

/// The keywords that find the row `Tab list`, in those of the system that the page is drawn for.
pub(super) fn tab_list_keywords() -> &'static str {
    if mac_only::windows_here() { TAB_LIST_WORDS_PC } else { TAB_LIST_WORDS }
}

/// What the row says under its title (his A980b): what `On hover` does at the place the tabs stand at (`TabsPlace`, his A1039f): the list slides out when the pointer touches its edge or when the
/// fingers swipe in from it (the swipe is on whenever the list hides, `workspace::sidebar_swipe`), and the strip along the top comes back into the bar's row, the one along the bottom comes up over the panes, when the
/// pointer touches their edge (`workspace::strip_hide`). The strip has no swipe. It is two lines at most in the column the two choices leave it, and does not begin with the words of the choice that stands
/// beside it (his A1013d). The two choices have the short words `Always` and `On hover` since his A1039f, so the track sits beside the sentence in a window 480 points wide (the old words put it under the
/// sentence there) and the column is 202 points: the sentences of the list are cut to hold in two lines of it, as the kit measured them. The page and the index of its search both read this one function.
/// The two sentences of the list end with what keeps the drawer open (his A1179a): the list that hides comes over the panes when it is asked for and goes again, and the pin in its head (`keep_toggle`)
/// is the one way to make it stay, which a person who read only the choice's name had no way to learn. The strip along the top or the bottom has no pin, so its two sentences say nothing of one.
pub(super) fn tab_list_words(place: config::TabsPlace) -> &'static str {
    match place {
        config::TabsPlace::Left => tr!("Slides out at the left edge or on a swipe right; its pin keeps it open"),
        config::TabsPlace::Right => tr!("Slides out at the right edge or on a swipe left; its pin keeps it open"),
        config::TabsPlace::Top => tr!("The whole bar comes back when the pointer touches the top edge"),
        config::TabsPlace::Bottom => tr!("The whole bar comes up when the pointer touches the bottom edge"),
    }
}
/// What the row says while the choice is `Hidden` (his A1046b): the pointer brings nothing then, so the line says how the tabs come back, which is `Reveal the tabs` in the palette and, where the tabs stand in the list, the key
/// that walks the areas of the window (F6, `workspace/focus_areas.rs`: the list is an area of its own while it hides, and the key brings its drawer), as the person's own keymap has it. A person who chose it is never locked
/// out, and the line is one of the page's sentences: no full stop, two lines at most in the column the three choices leave it.
pub(super) fn hidden_words(place: config::TabsPlace) -> String {
    let command = tr!("Reveal the tabs");
    let in_the_list = matches!(place, config::TabsPlace::Left | config::TabsPlace::Right);
    match crate::keymap::live::hint("focus-next-area").filter(|_| in_the_list) {
        Some(key) => tr_f!("Comes back with {key} or {command} in the palette", key = key, command = command),
        // With the tabs along the top the whole bar hides (his A1144d), and since his A1163a so does the bar at the foot with its tabs: the line says so for both.
        None if matches!(place, config::TabsPlace::Top | config::TabsPlace::Bottom) => tr_f!("The whole bar comes back with {command} in the palette", command = command),
        None => tr_f!("Comes back with {command} in the palette", command = command),
    }
}
/// The sentence of the row `Tab list` for the choice that stands: what `On hover` does while the choice is `Always` or `On hover`, how the tabs come back while it is `Hidden`. The page and the index of its search both read it.
pub(super) fn tab_list_sentence(place: config::TabsPlace, hide: config::TabsHide) -> String {
    match hide {
        config::TabsHide::Hidden => hidden_words(place),
        config::TabsHide::Never | config::TabsHide::Auto => tab_list_words(place).to_string(),
    }
}
/// What the row `Resize the window with the tab list` says under its title (his A1046a), and what the search matches it against: the page's row and the search's table share them. The line says what the switch
/// does in the page's one sentence: no full stop, no more than 72 letters.
pub(super) fn window_follows_list_about() -> &'static str {
    tr!("The window is narrower by the width of the list while the list is away")
}
pub(super) const WINDOW_FOLLOWS_LIST_WORDS: &str =
    "resize the window with the tab list window width follows list narrower wider put away bring back hide show sidebar side column panes keep width size screen full screen maximised grow shrink";
/// What the row `Switch tabs with the wheel` says under its title (b1850, B3), and what the search matches it against: the page's row and the search's table share them. The line says what
/// the switch does in the page's one sentence: no full stop, no more than 72 letters.
pub(super) fn tabs_wheel_about() -> &'static str {
    tr!("A turn of the wheel over the list goes to the next tab")
}
pub(super) const TABS_WHEEL_WORDS: &str =
    "switch tabs with the wheel scroll mouse trackpad notch walk next previous tab list sidebar side column up down turn change";
/// What the row `Show back and forward buttons` says under its title (`nav_buttons`, b4145), and what the search matches it against: the page's row and the search's table share them. The line says
/// what the two halves do, in the page's one sentence (no full stop, no more than 72 letters); the words are what a person looks for the chevrons by.
pub(super) const NAV_BUTTONS_ABOUT: &str = tr_const!("Two chevrons that go back and forward through the places you were at");
pub(super) const NAV_BUTTONS_WORDS: &str =
    "show back and forward buttons chevrons arrows capsule previous next history places navigate tab bar list sidebar head top hold steps count undo return";
/// What the row `Pane glass` says under its title (`pane_glass`), and what the search matches it against: the page's row and the search's table share them. The line says what the switch does
/// in the page's one sentence: no full stop, no more than 72 letters; where this computer cannot draw the layer it says why instead (the row stays, so that a person who looks for it finds the reason).
pub(super) fn pane_glass_about() -> &'static str {
    if crate::workspace::pane_glass::supported() {
        tr!("Each pane stands on a layer of glass of its own, in the Glass look")
    } else {
        tr!("Needs macOS 26: this computer has no liquid glass")
    }
}
pub(super) const PANE_GLASS_WORDS: &str = "pane glass layer each pane card own surface tinted blur liquid glass translucent desktop see through panes cards macos 26 interface style glass look";
/// A size in points as a stepper says it (`12 pt`): the number is made first and whole, since a hole of the table cannot carry a format spec, and the unit stands in the one
/// sentence that the table holds.
pub(super) fn points_shown(points: f32) -> String {
    tr_f!("{points} pt", points = format!("{points:.0}"))
}
/// How often the window looks at the readout of the row `Tab list` while it is on the screen.
const SWIPE_LOOK: std::time::Duration = std::time::Duration::from_millis(500);
/// The words of the readout under the sentence: how long since the last gesture that went sideways (the seconds while they are few, then the window's one way of saying how long since, `elapsed`).
fn heard_since(secs: u64) -> String {
    match secs {
        0 => crate::elapsed::ago(0),
        1..=59 => format!("{} {}", crate::elapsed::span(secs), tr!("ago")),
        _ => crate::elapsed::ago(secs),
    }
}
/// What the readout says of the last gesture that went sideways: when it was, how far and which way the fingers went, where they came down, and what became of it. `side` is the edge the list stands at.
/// With none heard there is no readout at all (`swipe_readout`). `now` is the motion clock, so a test says what time it is.
pub(super) fn swipe_heard_words(heard: Heard, now: std::time::Instant, side: config::TabsSide) -> String {
    let age = heard_since(now.saturating_duration_since(heard.at).as_secs());
    // Points, whole; the fingers' way as they went (right is positive), never the mirror's.
    let (points, from, within) = (heard.along.abs().round() as u32, heard.from.round() as u32, heard.within.round() as u32);
    let way = if heard.along >= 0.0 { tr!("right") } else { tr!("left") };
    let needed = crate::sidebar::swipe::TRAVEL.round() as u32;
    // Which way the fingers had to go for what the list was: into the window from the edge for a list that was away, out of it for one that was shown.
    let must = if (side == config::TabsSide::Left) != heard.shown { tr!("right") } else { tr!("left") };
    let what = match heard.verdict {
        Verdict::Shown => tr_f!("{points} pt to the {way} at {from} pt from the edge: the list was shown", points = points, way = way, from = from),
        Verdict::PutAway => tr_f!("{points} pt to the {way} at {from} pt from the edge: the list was put away", points = points, way = way, from = from),
        Verdict::TooShort => tr_f!("{points} pt, too short ({needed} needed)", points = points, needed = needed),
        Verdict::NotLevel => tr_f!("{points} pt, but too much up or down: keep the fingers level", points = points),
        Verdict::WrongWay if heard.shown => {
            tr_f!("{points} pt to the {way}, the wrong way: swipe to the {must} to put the list away", points = points, way = way, must = must)
        }
        Verdict::WrongWay => tr_f!("{points} pt to the {way}, the wrong way: swipe to the {must} to show the list", points = points, way = way, must = must),
        Verdict::FarFromEdge => {
            tr_f!("the pointer was {from} pt from the edge, and a swipe must begin within {within} pt of it", from = from, within = within)
        }
        Verdict::NoOption => tr_f!("{points} pt, but {key} was not held", points = points, key = crate::os_words::alt_key()),
        Verdict::InTheWay => tr_f!("{points} pt, but a sheet, a menu or a program that has the mouse was in the way", points = points),
        Verdict::TooNarrow => tr_f!("{points} pt, but the window is too narrow for the list", points = points),
        Verdict::Wheel => tr!("a mouse wheel, which never swipes").to_string(),
    };
    tr_f!("Heard {age}: {what}", age = age, what = what)
}
/// What the search is matched against for the row `Tab position` (`TabsPlace`: `tabs`, `strip_at` and `tabs_side`; it was `Tab list side`, `tabs_side`, build187), beside its title. It is the one row that says where the
/// tabs stand, so it keeps the words of the two rows it took the place of: `Tab list side`, and `Tabs` (Horizontal | Vertical, which a place writes as the layout it belongs to).
pub(super) const TABS_SIDE_WORDS: &str =
    "tab position list side left right sidebar side column vertical tabs mirror flip move put place position where edge window other side of the window traffic lights drawer swipe top bottom strip horizontal foot under below along layout agents every tab says how its agent is";
/// What the row says under its title: which edge, that the panel of Files and Changes goes to the other one (build314, his A914e: each edge has ONE sidebar), and for the strip, where it stands.
pub(super) fn tabs_side_words(place: config::TabsPlace) -> &'static str {
    match place {
        config::TabsPlace::Left | config::TabsPlace::Right => tr!("The edge the list stands at; Files and Changes go to the other"),
        config::TabsPlace::Top => tr!("A strip of tabs in the bar along the top"),
        config::TabsPlace::Bottom => tr!("The bar and its tabs under the panes, along the bottom"),
    }
}
/// What the search is matched against for the row `Bar when the list is away` (`chrome_when_list_away`, design40), beside its title.
pub(super) const CHROME_AWAY_WORDS: &str =
    "bar when the list is away top buttons chrome window lights traffic hover pointer mouse over hide show always quiet pill corner tab list put away hidden vertical tabs one row reveal appear rex";
/// What the row says under its title: what the window does with its top buttons while the list is away. It has the one sentence: the row is drawn only where there is a list to put away.
pub(super) fn chrome_away_words() -> &'static str {
    tr!("Top buttons stay drawn, or come with the pointer and the list moves down")
}
/// Whether the row `Bar when the list is away` is for this window (his A1144d, `pack_top_bar_like_rex_1127`: «настройки я переключал»): only with the tabs in a list at the side. With the tabs along the top there is no
/// list to put away, a choice on the row could never do anything, and a row that can never act is not drawn and not found by the search. The page and the table of the search ask this one answer.
pub(super) fn chrome_away_applies(config: &Config) -> bool {
    config.tabs == config::TabsLayout::Vertical
}
/// What the search is matched against for the row `Model under Threads` (`list_rows`, build138 t3), beside its title.
pub(super) const MODEL_ROWS_WORDS: &str =
    "model under threads thread rows list second line agent name claude codex sonnet opus haiku vertical tabs sessions panel show hide quiet one more line";
/// What the row says under its title: where the line stands.
pub(super) const MODEL_ROWS_ABOUT: &str = tr_const!("The agent and its model under the name, in the tab list and in Sessions");
/// What the search is matched against for the row `Button order` (`list_buttons`), beside its title.
pub(super) const LIST_BUTTONS_WORDS: &str =
    "button order buttons list head foot sidebar tabs vertical turn round reverse reversed standard mirror swap flip search hide funnel plus new tab menu left right";
/// What the row says under its title: what moves.
pub(super) const LIST_BUTTONS_ABOUT: &str = tr_const!("Turns round the buttons at the head and foot of the list");
/// What the search is matched against for the row `Sidebar text size` (`sidebar_text_size`), beside its title.
pub(super) const SIDEBAR_TEXT_WORDS: &str =
    "sidebar text size font size titles tab list sessions rows bigger smaller larger small large system default points pt scale zoom accessibility readable";
/// What the row says under its title: what it sizes, and what its first stop follows.
pub(super) const SIDEBAR_TEXT_ABOUT: &str = tr_const!("Tab and session titles; System follows the system\u{2019}s sidebar size");
/// What the row `Project order` says under its title (`project_order`), and what the search matches it against: the order that the projects stand in in the tab list, beside `Model under Threads`, for both are about the list.
pub(super) const PROJECT_ORDER_ABOUT: &str = tr_const!("Which project the tab list shows first: by hand, last used or newest");
pub(super) const PROJECT_ORDER_WORDS: &str =
    "project order projects tab list sidebar sort sorted recent last used newest created oldest folder by hand drag heading first vertical tabs";

/// The line under `Menu bar icon`, in the words of the system (`os_words::system_words`): the Mac's Option-click on the icon, which shows or hides the window at once (`statusbar.rs`),
/// and on a PC, where the icon stands in the tray (`tray.rs`, `build300_win_long_tail_window_place`), what the icon does there. The page and the index of its search both read this, so
/// that a row is not found by one line and shown with another.
pub(super) fn menu_bar_about() -> &'static str {
    tr!(crate::os_words::system_words(tr_const!("\u{2325}-click shows or hides the window")))
}
/// The title of the row of the icon of the program, in the words of the system: the Mac's menu bar has it, and a PC keeps it in the tray (`Tray icon`). The page and the index of its
/// search both read this, as they read `menu_bar_about`.
pub(super) fn menu_bar_title() -> &'static str {
    tr!(crate::os_words::system_words(tr_const!("Menu bar icon")))
}
/// The words that find the row of the icon of the program, in the words of the system: a PC says the notification area where a Mac says the menu bar.
pub(super) fn menu_bar_words() -> &'static str {
    crate::os_words::system_words("tray status bar menu list")
}
/// The line under `Secure Keyboard Entry`, in the words of the system (`os_words::system_words`): the other programs are those of the computer the window is on, which a PC
/// calls a PC. The page and the index of its search both read this, so that a row is not found by one line and shown with another.
pub(super) fn secure_about() -> &'static str {
    tr!(crate::os_words::system_words(tr_const!("Other programs on this Mac cannot read what you type in Cursio")))
}
/// The word of the file that a press on the switch of the row `Model under Threads` writes: on is `with_model`, off is `title`.
fn model_rows_pick(on: bool) -> Pick {
    Pick::ListRows(config::ListRows::from_switch(on))
}
/// What the row `Buttons` says under its title, and what the search matches it against: the page's row and the search's table share them.
pub(super) const BUTTONS_ABOUT: &str = tr_const!("Which buttons the top bar and a pane\u{2019}s head show");
pub(super) const BUTTONS_WORDS: &str = "buttons top bar head pane hide show customize customise toolbar icons calm quiet clutter tab buttons pane buttons split float zoom find board new task";
/// What the rows `Density` and `Pane style` say under their titles, one line each (build170 p1): what the compact choice changes.
pub(super) const DENSITY_ABOUT: &str = tr_const!("Compact makes list and palette rows lower");
pub(super) const PANE_STYLE_ABOUT: &str = tr_const!("Compact: a lower pane head and less room");
pub(super) const PANE_STYLE_WORDS: &str = "pane style compact comfortable head header title bar tight spacing dense roomy panes padding lower smaller";
/// What the row `Text contrast` says under its title (`text_contrast`, b2025), one short line as the rows beside it have, and what the search matches it against: the page's
/// row and the search's table share them. The text of a pane is not this row's: it has its own switch, `Make hard-to-read colours readable`, on the Terminal page.
pub(super) fn text_contrast_about() -> &'static str {
    tr!("Higher makes the window\u{2019}s words stand out")
}
/// What the row `Pane head` says under its title (`pane_head`), and what the search matches it against: the page's row and the search's table share them. The line says what the
/// one choice that is not plain does (Hidden still draws the head of a pane that needs the person), in the page's one sentence: no full stop, no more than 72 letters.
pub(super) const PANE_HEAD_ABOUT: &str = tr_const!("Hidden: only a pane that needs you keeps its head");
pub(super) const PANE_HEAD_WORDS: &str = "pane head header title bar strip tile name buttons show hide hidden hover always reveal draw bring back visibility";
pub(super) const TEXT_CONTRAST_WORDS: &str = "text contrast higher normal words ink brighter darker legible readable faint dim grey gray washed out low vision accessibility";
/// What the row `Tint with theme` says under its title (`tint_with_theme`, b3480), one sentence with no full stop as the rows beside it have, and what the search matches it against: the
/// page's row and the search's table share them. What it says is what OFF does, since on is how the window always was.
pub(super) const TINT_WITH_THEME_ABOUT: &str = tr_const!("Off keeps the list and bars neutral under a coloured pane");
pub(super) const TINT_WITH_THEME_WORDS: &str = "tint with theme colour color colours colors look scheme neutral chrome window surfaces sidebar list bars ground background terminal only panes cursio own grey gray";
/// What the row `Text smoothing` says under its title (`font_smoothing`, b2899), one sentence with no full stop, and what the search matches it against: the page's row and the search's table share
/// them. It is a Mac's row, and the sentence says when it applies.
pub(super) const TEXT_SMOOTHING_ABOUT: &str = tr_const!("Thinner draws pale text lighter on a dark look, from the next start");
pub(super) const TEXT_SMOOTHING_WORDS: &str =
    "text smoothing font smoothing antialiased antialiasing system thinner thin lighter weight bold bolder heavy thick stroke strokes dark look pale light text blurry crisp mac macos retina applefontsmoothing cursor";
/// What the row `Reduce motion` says under its title (`reduce_motion`, a key that the file had before the page had a row for it), one short line as the rows beside it have: what On does to
/// the tabs and the panels, and that Automatic is the system's own word. The page's row and the search's table share them.
pub(super) fn reduce_motion_about() -> &'static str {
    tr!("On changes tabs and panels at once")
}
/// What the row `Animation style` says under its title (`animation_style`): what the two words that are not Snappy do, in the page's one short sentence with no full stop. The row and the search's
/// table share it. It is about the panes, the line round the pane in front and the list of tabs; Reduce motion is stronger.
pub(super) const ANIMATION_STYLE_ABOUT: &str = tr_const!("Natural swings a little; Off moves panes and the list at once");
/// The second line of the row `Animation style` while nothing moves (b3447, the way Rex Beta says it): a person who picks Natural and sees no swing is told why. It has no full stop, as the
/// page's other sentences have none.
pub(super) const ANIMATION_DISABLED: &str = tr_const!("Animation is currently disabled");
pub(super) const ANIMATION_STYLE_WORDS: &str = "animation style snappy natural off bounce spring overshoot swing motion panes pane line border sidebar list tabs glide slide speed quick slow instant none";
pub(super) const REDUCE_MOTION_WORDS: &str = "reduce motion animations animation animate tabs panels panes glide gliding slide hop fade movement less motion still instant off on automatic system accessibility";
/// Whether the panes, the line round the pane in front and the list of tabs stand still now: the style is Off, or the window moves less (`access::motion_reduced`: the file's word for Reduce motion over what the
/// system asks for). Reduce motion is stronger than the style, so a style that moves is disabled all the same where the window moves less.
pub(super) fn animation_disabled(style: config::AnimationStyle, reduce: config::ReduceMotion, system_asks_for_less: bool) -> bool {
    style == config::AnimationStyle::Off || crate::access::motion_reduced(reduce, system_asks_for_less)
}
/// What the row `Animation style` says under its title: the sentence it always said and, while the animation is disabled, a second line that says so. The row and the search's table share it, so
/// that a search finds the row by the words the row has; `motion_less` is what the window was told of motion when it opened and when the file was taken up (`SettingsView::motion_less`).
pub(super) fn animation_style_words(config: &Config, motion_less: bool) -> String {
    let about = tr!(ANIMATION_STYLE_ABOUT);
    if animation_disabled(config.animation_style, config.reduce_motion, motion_less) {
        format!("{about}\n{}", tr!(ANIMATION_DISABLED))
    } else {
        about.to_string()
    }
}
/// What the row `Diff colours` says under its title (`diff_colours`), one short line as the rows beside it have: what the two other choices are for. The page's row and the search's table
/// share them, and the words are those a person who cannot tell a green from a red, or wants the marks louder, looks for them by.
pub(super) fn diff_colours_about() -> &'static str {
    tr!("Colours of added and removed lines")
}
/// What the row `Glass amount` says under its title (`glass_amount`), one short line: which way the plus goes, since the number alone does not say. The page's row and the search's table share
/// it, and the words are those a person who finds the Glass too clear or too solid looks for it by.
pub(super) fn glass_amount_about() -> &'static str {
    tr!("Plus lets more of the desktop through")
}
pub(super) const GLASS_AMOUNT_WORDS: &str =
    "glass amount transparency transparent translucent translucency see through show through blur blurred frosted clear solid opaque desktop wallpaper behind acrylic vibrancy more less plus minus level opacity";
pub(super) const DIFF_COLOURS_WORDS: &str =
    "diff colours colors changes added removed deleted green red plus minus colour blind colourblind colorblind deuteranopia protanopia tritanopia red green blue orange high contrast accessibility lines review";
/// What the row `Thread background` says under its title, and what the search matches it against (`design30_thread_glyph_field`, b2636): the page's row and the
/// search's table share them. The line says what the row is for, in the page's one sentence: no full stop, no more than 72 letters; it names the scene behind the whole Thread because a scene
/// stays behind it (A1145), and says where the field of letters stays: the window's word for a conversation is Thread. The words are those of the five choices (the field of glyphs, Plain, Aurora, Dot grid and Dusk), those a
/// person looks for a scene or a backdrop by, and the title that the row had before (`empty thread background`).
pub(super) const THREAD_BACKGROUND_ABOUT: &str = tr_const!("The scene behind the whole Thread; letters are for an empty one only");
pub(super) const THREAD_BACKGROUND_WORDS: &str = "thread background empty thread background scene scenes conversation glyphs letters characters field texture pattern ripple rings matrix new thread room backdrop wallpaper animation motion off plain none aurora colour color lights soft drift dot dots grid pointer mouse dusk gradient sunset violet warm";
/// What the row `File icons` says under its title, and what the search matches it against (`build148`): the page's row and the search's table share them.
pub(super) const FILE_ICONS_ABOUT: &str = tr_const!("Colour tints the icon of a file by its type and puts one before each name in Changes");
pub(super) const FILE_ICONS_WORDS: &str = "file icons calm colour color tint type language extension rust python markdown json folder files tree changes list glyph quiet grey gray";
/// What the row `Show activity in tabs` says under its title, and what the search matches it against (b3179, Rex Beta's `Show activity in tabs`): the page's row and the search's table share them. The line says
/// what the switch takes away, in the page's one sentence (no full stop, no more than 72 letters); the words are what a person looks for the dot on a tab by.
pub(super) const TAB_STATUS_ABOUT: &str = tr_const!("The dot and the turning dots on a tab that say how its agent is");
pub(super) const TAB_STATUS_WORDS: &str = "show activity in tabs tab status dot dots working turning loader spinner mark marks hide asks failed finished agent state strip list sidebar";
/// What the row `Tab icon tint` says under its title, and what the search matches it against (b3324, Rex Beta's tint source): the page's row and the search's table share them. The line says what the choice is about, in the
/// page's one sentence (no full stop, no more than 72 letters); the words are what a person looks for the colour of a tab's picture by.
pub(super) const TAB_ICON_TINT_ABOUT: &str = tr_const!("Which colour the pictures on the tab icons are drawn in");
pub(super) const TAB_ICON_TINT_WORDS: &str = "tab icon tint source colour color accent terminal text off picture glyph logo strip list overview pinned chip look theme";
/// What the row `Tab icon count` says under its title, and what the search matches it against (b3483, Rex Beta's `Tab Icon Count`): the page's row and the search's table share them. The line says what the number
/// counts, in the page's one sentence (no full stop, no more than 72 letters); the words are what a person looks for the pile of cards on a tab by.
pub(super) const TAB_ICON_COUNT_ABOUT: &str = tr_const!("How many pane icons a tab shows at the most");
pub(super) const TAB_ICON_COUNT_WORDS: &str =
    "tab icon count how many icons pane icons panes in a tab stack pile cards card show shows most least one two three four five strip list sidebar vertical horizontal pinned chip overview plus more rest";
/// What the row `Agent icons` says under its title, and what the search matches it against (`build201_tabs_calm` t2, A667: he looked for the stack of cards and found no setting; A681 of 2026-11-09 made
/// it two looks, Plain and Colour, and the stack is in both, so there is no switch for it and the line says what each look is, in the page's one sentence: no full stop, no more than 72 letters). The
/// page's row and the search's table share both, and the words are the ones a person looks for the stack by (`stack`, `stacked`, `pile`, `cards`, `tabs`, `more`) as well as what the row has always
/// been found by (`brand`, `tile` and `raised` too: they are the old words of the file, which `colour` reads).
pub(super) const AGENT_ICONS_ABOUT: &str = tr_const!("Plain: one quiet style. Colour: each agent in its own colours");
pub(super) const AGENT_ICONS_WORDS: &str =
    "agent icons logo marks plain colour color brand disc tile raised card cards stack stacked pile tabs several panes more multicolour original own colours quiet calm a colour or picture chosen for a tab";
/// The looks of the row `Agent icons` as it names them, each with the word of the file that it stands for (the table that the row is drawn from). The old words `brand`, `tile` and `cards` are
/// read as `colour` by the file (`config.rs`), so a window that has one of them shows `Colour` lit.
pub(super) const AGENT_ICON_LOOKS: [(&str, config::AgentIcons); 2] = [(tr_const!("Plain"), config::AgentIcons::Plain), (tr_const!("Colour"), config::AgentIcons::Colour)];
/// The word over the first card of the page, whose rows (the theme, its colours and the tabs) have no name of their own the way the groups under them
/// have (`design51`, his A835: "everything neatly divided and described").
pub(super) const FIRST_CARD: &str = tr_const!("Theme and tabs");
/// What the row `Interface size` says under its title: it was a row of the page with nothing under it (`design51`).
/// One sentence, no full stop, and short enough to stand on ONE line in the words' column of the row (418 points, where the app opens),
/// so that a row keeps the 59 that a row with a line has; the page's row and the search's table share it.
pub(super) const INTERFACE_SIZE_ABOUT: &str = tr_const!("Scales the whole window; panes keep their own text size");

impl SettingsView {
    /// The line with the mark of a note under a card, as the Thread's line about its cache is drawn (`chat_ui/cache_hint.rs`): the circled `i` in the faint ink and one sentence in the card's quiet one,
    /// which wraps under the mark where the window is narrow. It has no name for the scripts: it is not a control, and a name this small would be a control under the size of a press.
    pub(super) fn note_line(&self, words: &'static str) -> Div {
        use crate::controls::card_kit::{NOTE, NOTE_LINE};
        let theme = self.theme;
        div()
            .w_full()
            .flex_none()
            .mt(px(controls::SM))
            .px(px(controls::MD))
            .flex()
            .items_start()
            .gap(px(controls::SM))
            .child(div().flex_none().h(px(NOTE_LINE)).flex().items_center().child(glyph(assets::INFORMATION_CIRCLE, controls::ICON_SMALL, theme.text_faint)))
            .child(div().flex_1().min_w_0().text_size(px(NOTE)).line_height(px(NOTE_LINE)).text_color(theme.text_dim).child(words))
    }

    pub(super) fn appearance_items(&self, window: &Window, cx: &mut Context<Self>) -> Vec<Item> {
        let config = &self.config;
        // The two styles are two cards, a live miniature of the window in each, with one line under them (`style_cards.rs`).
        let interface_style = self.style_cards(cx);
        let agent_icons = self.segments("agent-icons", &AGENT_ICON_LOOKS.map(|(label, look)| (tr!(label), look)), config.agent_icons, Pick::AgentIcons, cx);
        // When an icon of a tab shows its colour, where `Agent icons` says how colourful it is.
        let tab_icon_colour = self.segments(
            "tab-icon-colour",
            &[
                (tr!("Always"), config::TabIconColour::Always),
                (tr!("Active panes"), config::TabIconColour::ActivePanes),
                (tr!("Active tabs"), config::TabIconColour::ActiveTabs),
                (tr!("Never"), config::TabIconColour::Never),
            ],
            config.tab_icon_colour,
            Pick::TabIconColour,
            cx,
        );
        // How a pane that has no agent in it is drawn on its tab: as its program, as one quiet prompt, as its program in the accent of the look (b3173), or in the text colour of the Terminal (b3482).
        // Four words are a chip and a list under it (`controls::SELECT_FROM`), as `Tab icon colour` is.
        let shell_icons = self.segments(
            "shell-icons",
            &[
                (tr!("Drawn"), config::ShellIcons::Drawn),
                (tr!("Plain"), config::ShellIcons::Plain),
                (tr!("Themed"), config::ShellIcons::Themed),
                (tr!("Ink"), config::ShellIcons::Ink),
            ],
            config.shell_icons,
            Pick::ShellIcons,
            cx,
        );
        // How the icons of the files are drawn in the Files tree and in the Changes list: the quiet grey they have, or a tint for each type.
        let file_icons = self.segments(
            "settings-file-icons",
            &[(tr!("Calm"), config::FileIcons::Calm), (tr!("Colour"), config::FileIcons::Colour)],
            config.file_icons,
            Pick::FileIcons,
            cx,
        );
        // Whether a tab draws the mark of how its agent stands (`tab_status`, b3179): on until the file says otherwise.
        let tab_status = self.switch("tab-status", config.tab_status, Pick::TabStatus, cx);
        // Which colour the pictures on the tab icons are drawn in, where an icon shows its colour (`tab_icon_tint`, b3324): as they were, the accent of the look, or the text colour of the Terminal.
        let tab_icon_tint = self.segments(
            "tab-icon-tint",
            &[(tr!("Off"), config::TabIconTint::Off), (tr!("Accent"), config::TabIconTint::Accent), (tr!("Terminal"), config::TabIconTint::Terminal)],
            config.tab_icon_tint,
            Pick::TabIconTint,
            cx,
        );
        // How many pane icons a tab shows at the most (`tab_icon_count`, b3483): a step down and a step up, with `3`, the stack a tab has always had, to begin with.
        let tab_icon_count = self.stepper_walk(
            "tab-icon-count",
            config.tab_icon_count.shown(),
            Some(Pick::TabIconCount(config.tab_icon_count.0)),
            (config.tab_icon_count.0 > config::TabIconCount::LEAST).then(|| Pick::TabIconCount(config.tab_icon_count.stepped(false).0)),
            (config.tab_icon_count.0 < config::TabIconCount::MOST).then(|| Pick::TabIconCount(config.tab_icon_count.stepped(true).0)),
            Some(number_drag::Walk::new(f64::from(config.tab_icon_count.0), number_drag::Step::whole(1.0), (f64::from(config::TabIconCount::LEAST), f64::from(config::TabIconCount::MOST)), |count| Pick::TabIconCount(count as i32))),
            cx,
        );
        // What stands behind the room of an empty Thread: the field of letters that moves while the person is there, the plain ground, or a picture of code (`backdrops::all` is the one
        // list the choices are made from, so a background that is added to it is one more word of the chip: five are a chip and a list under it, `controls::select`). A scene whose plugin
        // is off is not in the list, and the chip shows what the Thread draws instead, while the file keeps the key it has (`backdrops::shown`).
        // Where a plugin gives a scene each name of the list has a preview before it (`scene_rows.rs`).
        let thread_background = self.thread_background_control("thread-background".to_string(), cx);
        // Whether each pane's card stands on a layer of glass of its own (`pane_glass`): a switch, off until the file says on.
        let pane_glass = self.switch("pane-glass", config.pane_glass, Pick::PaneGlass, cx);
        // How far the words of the window stand from what is behind them (`text_contrast`, b2025): every look as it is, or its three steps of words taken further towards white (a dark look) or black.
        let text_contrast = self.segments(
            "text-contrast",
            &[(tr!("Normal"), config::TextContrast::Normal), (tr!("Higher"), config::TextContrast::Higher)],
            config.text_contrast,
            Pick::TextContrast,
            cx,
        );
        // Whether the colours of the look go on the surfaces of the window itself or stay Cursio's own under the panes that wear it (`tint_with_theme`, b3480).
        let tint_with_theme = self.switch("tint-with-theme", config.tint_with_theme, Pick::TintWithTheme, cx);
        // How a Mac draws pale text on a dark look (`font_smoothing`, b2899): the Mac's own smoothing, or the weight of the font. Read once, when Cursio starts.
        let text_smoothing = self.segments(
            "text-smoothing",
            &[(tr!("System"), config::FontSmoothing::System), (tr!("Thinner"), config::FontSmoothing::Antialiased)],
            config.font_smoothing,
            Pick::FontSmoothing,
            cx,
        );
        // Whether the tabs, the panels and the rest glide or change at once (`reduce_motion`): the system's own word, or On and Off over it.
        let reduce_motion = self.segments(
            "reduce-motion",
            &[(tr!("Automatic"), config::ReduceMotion::Auto), (tr!("On"), config::ReduceMotion::On), (tr!("Off"), config::ReduceMotion::Off)],
            config.reduce_motion,
            Pick::ReduceMotion,
            cx,
        );
        // How the panes, the line round the pane in front and the list of tabs move (`animation_style`): quick and without a swing, a little slower with a slight swing, or not at all.
        let animation_style = self.segments(
            "animation-style",
            &[
                (tr!("Snappy"), config::AnimationStyle::Snappy),
                (tr!("Natural"), config::AnimationStyle::Natural),
                (tr!("Off"), config::AnimationStyle::Off),
            ],
            config.animation_style,
            Pick::AnimationStyle,
            cx,
        );
        // The colours that an added line and a removed line are drawn in (`diff_colours`): the green and the red of the look, a pair that stays two colours without them, or marks that read further.
        let diff_colours = self.segments(
            "diff-colours",
            &[
                (tr!("Standard"), config::DiffColours::Standard),
                (tr!("Colour-blind"), config::DiffColours::ColourBlind),
                (tr!("High contrast"), config::DiffColours::HighContrast),
            ],
            config.diff_colours,
            Pick::DiffColours,
            cx,
        );
        // How much of the desktop shows through the Glass (`glass_amount`): a step down and a step up, with `0` the Glass as it was between them.
        let glass_amount = self.stepper_walk(
            "glass-amount",
            config.glass_amount.shown(),
            Some(Pick::GlassAmount(config.glass_amount.0)),
            (config.glass_amount.0 > config::GlassAmount::LEAST).then(|| Pick::GlassAmount(config.glass_amount.stepped(false).0)),
            (config.glass_amount.0 < config::GlassAmount::MOST).then(|| Pick::GlassAmount(config.glass_amount.stepped(true).0)),
            Some(number_drag::Walk::new(f64::from(config.glass_amount.0), number_drag::Step::whole(1.0), (f64::from(config::GlassAmount::LEAST), f64::from(config::GlassAmount::MOST)), |steps| Pick::GlassAmount(steps as i32))),
            cx,
        );
        // When the head of a pane is drawn (`pane_head`): always, with the pointer as it always was, or not at all while its pane asks nothing.
        let pane_head = self.segments(
            "pane-head",
            &[(tr!("Always"), config::PaneHeadShows::Always), (tr!("On hover"), config::PaneHeadShows::Hover), (tr!("Hidden"), config::PaneHeadShows::Hidden)],
            config.pane_head,
            Pick::PaneHead,
            cx,
        );
        let ui_scale = self.stepper_walk(
            "ui-scale",
            format!("{}%", config.ui_scale.0),
            Some(Pick::UiScale(config.ui_scale.0)),
            (config.ui_scale.0 > config::UiScale::LEAST).then(|| Pick::UiScale(config.ui_scale.stepped(false).0)),
            (config.ui_scale.0 < config::UiScale::MOST).then(|| Pick::UiScale(config.ui_scale.stepped(true).0)),
            Some(number_drag::Walk::new(f64::from(config.ui_scale.0), number_drag::Step::whole(f64::from(config::UiScale::STEP)), (f64::from(config::UiScale::LEAST), f64::from(config::UiScale::MOST)), |percent| Pick::UiScale(percent as u32))),
            cx,
        );
        // How big the text of the sidebar's rows is (`sidebar_text_size`): a step down and a step up. It begins at the system's size, which is followed until a step leaves it, and a step
        // back onto it follows the system again (`sidebar_text::stepped`).
        let system_size = crate::sidebar_text::system();
        let sidebar_text = self.stepper(
            "sidebar-text-size",
            match config.sidebar_text_size {
                None => tr!("System").to_string(),
                Some(_) => points_shown(crate::sidebar_text::title(config.sidebar_text_size, system_size)),
            },
            Some(Pick::SidebarTextSize(config.sidebar_text_size)),
            crate::sidebar_text::stepped(config.sidebar_text_size, system_size, false).map(Pick::SidebarTextSize),
            crate::sidebar_text::stepped(config.sidebar_text_size, system_size, true).map(Pick::SidebarTextSize),
            cx,
        );
        let density = self.segments(
            "density",
            &[(tr!("Comfortable"), config::Density::Comfortable), (tr!("Compact"), config::Density::Compact)],
            config.density,
            Pick::Density,
            cx,
        );
        let pane_style = self.segments(
            "pane-style",
            &[(tr!("Comfortable"), config::PaneStyle::Comfortable), (tr!("Compact"), config::PaneStyle::Compact)],
            config.pane_style,
            Pick::PaneStyle,
            cx,
        );
        // The family that the words of the window are drawn in (`ui_font`): the system's own, or one of the families of this machine's short list that are installed.
        let interface_font = self.interface_font_select(cx);
        let buttons = div().flex().items_center().gap(px(controls::SM)).children(
            [("customize-bar-buttons", tr!("Top bar\u{2026}"), crate::chrome_buttons::Place::Bar), ("customize-pane-buttons", tr!("Pane head\u{2026}"), crate::chrome_buttons::Place::Pane)]
                .map(|(name, label, place)| {
                    named(
                        widgets::button(name, label, Kind::Secondary, self.theme)
                            .on_click(cx.listener(move |_, _: &ClickEvent, _, cx| cx.emit(SettingsEvent::CustomizeButtons(place)))),
                        move || name.to_string(),
                    )
                }),
        );
        // How the list of the vertical tabs is shown (`tabs_hide`, his A980b): in the layout beside the panes, or hidden at the edge, where the pointer and a swipe of two fingers bring it out. It is the one choice for what
        // were two rows, the swipe and the auto-hide, that overlapped and that he could not tell apart (A914d, A914f, A979g); the swipe has no setting of its own on this page.
        // The same words for the list and for the strip (his A1039f): the tabs are always drawn, or only while the pointer is at the edge they stand at; and since his A1046b a third, `Hidden`, which takes the
        // pointer out of it: the tabs come only when a hand asks (`workspace/tabs_hidden.rs`), and the row's sentence says how while it is chosen (`hidden_words`).
        let tab_list = self.segments(
            "tabs-hide",
            &[(tr!("Always"), config::TabsHide::Never), (tr!("On hover"), config::TabsHide::Auto), (tr!("Hidden"), config::TabsHide::Hidden)],
            config.tabs_hide,
            Pick::TabsHide,
            cx,
        );
        let window_follows_list = self.switch("window-follows-list", config.window_follows_list, Pick::WindowFollowsList, cx);
        let tabs_wheel = self.switch("tabs-wheel", config.tabs_wheel, Pick::TabsWheel, cx);
        let nav_buttons = self.switch("nav-buttons", config.nav_buttons, Pick::NavButtons, cx);
        // What the window does with its top buttons while the list is put away (`chrome_when_list_away`, design40): drawn as they were, or only under the pointer. Made only where the row is drawn (`chrome_away_applies`).
        let chrome_away = chrome_away_applies(config).then(|| {
            self.segments(
                "chrome-when-list-away",
                &[(tr!("Always"), config::ChromeWhenListAway::Always), (tr!("On hover"), config::ChromeWhenListAway::Hover)],
                config.chrome_when_list_away(),
                Pick::ChromeWhenListAway,
                cx,
            )
        });
        let model_rows = self.switch("model-under-threads", config.list_rows.shows_model(), model_rows_pick, cx);
        // The order of the buttons in the head and in the foot of the list (`list_buttons`): as they have always stood, or turned round.
        let list_buttons = self.segments(
            "list-buttons",
            &[(tr!("Standard"), config::ListButtons::Standard), (tr!("Reversed"), config::ListButtons::Reversed)],
            config.list_buttons,
            Pick::ListButtons,
            cx,
        );
        // The order that the projects stand in in the tab list (`project_order`): by hand as it has always been, the project worked in last first, or the newest folder first.
        let project_order = self.segments(
            "project-order",
            &[(tr!("By hand"), config::ProjectOrder::Hand), (tr!("Recent"), config::ProjectOrder::Recent), (tr!("Created"), config::ProjectOrder::Created)],
            config.project_order,
            Pick::ProjectOrder,
            cx,
        );
        // What a tab says of itself: one switch for each fact, saved as the list `tab_facts`.
        let shown = config.tab_facts;
        let details = div().flex().items_center().gap(px(controls::LG)).children(
            [("branch", tr!("Branch"), crate::facts::Fact::Branch), ("ports", tr!("Ports"), crate::facts::Fact::Ports), ("last", tr!("Last message"), crate::facts::Fact::Last)]
                .into_iter()
                .enumerate()
                .map(|(at, (word, label, fact))| {
                    div()
                        .flex()
                        .items_center()
                        .gap(px(controls::SM))
                        .child(div().text_size(px(12.5)).text_color(self.theme.text_dim).child(label))
                        .child(self.switch_for(("tab-facts", at), format!("tab-facts-{word}"), shown.has(fact), move |on| Pick::TabFacts(shown.with(fact, on)), cx))
                })
                .collect::<Vec<_>>(),
        );
        let activity_idle = self.switch("activity-idle", config.activity_idle, Pick::ActivityIdle, cx);
        let activity_each = self.switch("activity-each-process", config.activity_each_process, Pick::ActivityEachProcess, cx);
        let tabs_fill = self.switch("tabs-fill", config.tabs_fill, Pick::TabsFill, cx);
        let tab_numbers = self.switch("tab-numbers", config.tab_numbers, Pick::TabNumbers, cx);
        let tab_bounce = self.switch("tab-bounce", config.tab_bounce, Pick::TabBounce, cx);
        let tab_words = self.switch("tab-words", config.tab_words(), Pick::TabWords, cx);
        let numbers = super::rail_page::numbers_row();
        let mut items = vec![
            Item::Heading(tr!(FIRST_CARD)),
            self.row_tall(
                tr!("Theme"),
                page_words::auto_follows(),
                "dark light colours appearance auto system mode follows when Cursio opens",
                self.theme_presets(cx),
            ),
            // Where the tabs stand (his A1039f, A1163d): ONE choice of four places, a strip along the top or the bottom, or the list at the left or the right edge (`TabsPlace`), drawn as a small window for each with its
            // word under it (`tab_position_presets`: four words were a list under a chip, `controls::SELECT_FROM`, and the cards keep the names of the words, `tabs-side-top` ...). It stands where the row `Tabs`
            // (Horizontal | Vertical) stood, under `Theme`: a place writes the layout it belongs to, so that row said the same thing again, and the rows below it are where they were.
            self.row_tall(tr!("Tab position"), tabs_side_words(config::TabsPlace::of(config)), TABS_SIDE_WORDS, self.tab_position_presets(cx)),
            Item::Heading(tr!("Size and text")),
            self.row(
                tr!("Interface size"),
                tr!(INTERFACE_SIZE_ABOUT),
                "ui scale zoom interface size bigger smaller chrome magnify percent display retina text of the panes has its own size",
                ui_scale,
            ),
            self.row(
                tr!("Density"),
                tr!(DENSITY_ABOUT),
                "density compact comfortable tight rows spacing dense roomy lists sessions files changes tabs palette",
                density,
            ),
            // Beside Density, and like it a choice of two: how tall the head of a pane is. Below the controls that the scripts click unscrolled.
            self.row(tr!("Pane style"), tr!(PANE_STYLE_ABOUT), PANE_STYLE_WORDS, pane_style),
            // The family of the words of the window (`ui_font`), the last row of the card: the text of the card is what these rows are about, and a row above Density would push the controls that the scripts click
            // without scrolling down the page. It is a list under a chip, as every choice of more than three words is.
            self.row(tr!("Interface font"), tr!(INTERFACE_FONT.0), INTERFACE_FONT.1, interface_font),
            // What was one card of twelve rows (`Tabs and menu bar`) is two, each under the word that says what its rows are for (build170 p1): the
            // icons and the list of the tabs. What happens when Cursio starts is the first card of General (build242). Light and Dark go before the
            // icons while Auto is the theme.
            Item::Heading(tr!("Icons")),
            // One small picture of a tab's marks between the heading and the rows that choose them: it follows them as they change (b3327).
            Item::Block { label: "", words: "", body: self.tab_icons_preview() },
            self.row(tr!("Agent icons"), tr!(AGENT_ICONS_ABOUT), AGENT_ICONS_WORDS, agent_icons),
            self.row(super::rail_page::COLOUR_ROW.0, super::rail_page::COLOUR_ROW.1, super::rail_page::COLOUR_ROW.2, tab_icon_colour),
            self.row(super::rail_page::SHELL_ROW.0, super::rail_page::SHELL_ROW.1, super::rail_page::SHELL_ROW.2, shell_icons),
            // The icons of the other two lists stand beside the icons of the tabs: Calm is what they always were (build148).
            self.row(tr!("File icons"), tr!(FILE_ICONS_ABOUT), FILE_ICONS_WORDS, file_icons),
            // The marks on the tabs go after the icons they are drawn at the corner of (b3179).
            self.row(tr!("Show activity in tabs"), tr!(TAB_STATUS_ABOUT), TAB_STATUS_WORDS, tab_status),
            // The colour of the pictures on the tab icons, after the marks on them (b3324).
            self.row(tr!("Tab icon tint"), tr!(TAB_ICON_TINT_ABOUT), TAB_ICON_TINT_WORDS, tab_icon_tint),
            // How many pane icons a tab shows, the last row of the card of the icons: what the pile of cards is made of, after the colour of the pictures on them (b3483).
            self.row(tr!("Tab icon count"), tr!(TAB_ICON_COUNT_ABOUT), TAB_ICON_COUNT_WORDS, tab_icon_count),
            // What counts as activity in the list and how a tab shows it (his A1163d): six rows that stood on the Rail page, which is for the rail's own answers, and are about tabs. They stand right after the card of
            // the icons, whose strip of sample tabs follows four of them (the words, the fill, the numbers and the hop), and before the rows of the list, which no script clicks without scrolling. The page draws the strip once.
            Item::Heading(tr!("Tab behaviour")),
            Item::About(tr!("The first two say what counts as activity in the funnel at the foot of the list; the rest say how a tab shows itself.")),
            self.row(tr!(super::rail_page::IDLE_ROW.0), tr!(super::rail_page::IDLE_ROW.1), super::rail_page::IDLE_ROW.2, activity_idle),
            self.row(tr!(super::rail_page::EACH_ROW.0), tr!(super::rail_page::EACH_ROW.1), super::rail_page::EACH_ROW.2, activity_each),
            self.row(tr!(super::rail_page::FILL_ROW.0), tr!(super::rail_page::FILL_ROW.1), super::rail_page::FILL_ROW.2, tabs_fill),
            self.row(numbers.0, numbers.1, numbers.2, tab_numbers),
            self.row(tr!(super::rail_page::BOUNCE_ROW.0), tr!(super::rail_page::BOUNCE_ROW.1), super::rail_page::BOUNCE_ROW.2, tab_bounce),
            self.row(tr!(super::rail_page::WORDS_TITLE), tr!(super::rail_page::WORDS_ABOUT), super::rail_page::WORDS_WORDS, tab_words),
            Item::Heading(tr!("Tab list")),
            self.row(
                tr!("Tab details"),
                "",
                "tab details facts branch git dirty files changed ports localhost server last message agent said sidebar overview card",
                details,
            ),
            // How the list is shown, in the place of the two rows that were here (his A980b: `Sidebar swipe` and `Auto-hide the tab list`): after what a tab says of itself. The place the tabs stand at is the row `Tab position`
            // of the first card, under `Theme`. With the list at the side it may be hidden at the edge (`tabs_hide`); with the tabs along the top the row says it has nothing to hide. While it is hidden at the edge, a second line under its
            // sentence says what the last gesture the window heard came to, once there was one (fix434, `swipe_readout`). Its words keep the names of both old rows, so a search for `swipe` or for `hide` finds it.
            self.tab_list_row(tab_list),
            // Whether the window's width follows the list's (`window_follows_list`, his A1046a): right after the row of the list, whose words it is about. Off unless the person turns it on.
            self.row(tr!("Resize the window with the tab list"), window_follows_list_about(), WINDOW_FOLLOWS_LIST_WORDS, window_follows_list),
            // Whether a scroll over the list walks the tabs (`tabs_wheel`, b1850 B3): with the rows about the list. Off unless the person turns it on.
            self.row(tr!("Switch tabs with the wheel"), tabs_wheel_about(), TABS_WHEEL_WORDS, tabs_wheel),
            // Whether the capsule of Back and Forward is drawn (`nav_buttons`, b4145): right after the wheel's row, for both are about walking from tab to tab. Off unless the person turns it on.
            self.row(tr!("Show back and forward buttons"), tr!(NAV_BUTTONS_ABOUT), NAV_BUTTONS_WORDS, nav_buttons),
            // The line under a Thread's name, in the tab list and in Sessions: after the rows about the list (`list_rows`).
            self.row(tr!("Model under Threads"), tr!(MODEL_ROWS_ABOUT), MODEL_ROWS_WORDS, model_rows),
            // How the projects stand in that list: right after the row about what its rows say, for both are about the list (`project_order`).
            self.row(tr!("Project order"), tr!(PROJECT_ORDER_ABOUT), PROJECT_ORDER_WORDS, project_order),
            // The order of the buttons at the head and at the foot of the list (`list_buttons`): after the rows about what the list shows and where it stands.
            self.row(tr!("Button order"), tr!(LIST_BUTTONS_ABOUT), LIST_BUTTONS_WORDS, list_buttons),
            // How big the text of the rows is (`sidebar_text_size`): after the rows about what the list shows and where it stands, so no row that a script clicks without scrolling moves.
            self.row(tr!("Sidebar text size"), tr!(SIDEBAR_TEXT_ABOUT), SIDEBAR_TEXT_WORDS, sidebar_text),
            // The two interface styles, a picture of each (build119): a tall row that stands AFTER every row that a script clicks without scrolling
            // in a window 700 high (`what_the_scripts_click_on_the_appearance_page_is_where_they_look_for_it`), as the row `Pane style` does.
            Item::Heading(tr!("Window style")),
            self.row_chips(tr!("Interface style"), "", INTERFACE_STYLE_WORDS, interface_style),
            // How much of the desktop shows through the Glass (`glass_amount`): under the two cards that say what the Glass is, before the rows that open lists (a row above the cards would push
            // them down a page that the scripts of the suite read).
            self.row(tr!("Glass amount"), glass_amount_about(), GLASS_AMOUNT_WORDS, glass_amount),
            // Two buttons, one for each list of Customize View; each puts the settings away and opens its list over the window.
            self.row(tr!("Buttons"), tr!(BUTTONS_ABOUT), BUTTONS_WORDS, buttons),
            // The editor of a colour scheme opens over the window the same way, the settings put away to let the window be its preview
            // (`build185_rex_theme_editor`): it stands beside `Buttons`, after every row that a script clicks without scrolling.
            self.scheme_editor_item(cx),
            // What an empty Thread has behind its room (`design30_thread_glyph_field`): after every row that a script clicks without scrolling, as the
            // rows of this group are. Its control is a picture (the one that stands, `Choose...` opens the card of `chat_ui::scene_card`), so the row is a tall one.
            self.thread_background_row(thread_background),
            // Whether each pane has a layer of glass of its own under its card (`pane_glass`): with the rows of this group that a script does not click without scrolling, before the last row of the look's own.
            self.row(tr!("Pane glass"), pane_glass_about(), PANE_GLASS_WORDS, pane_glass),
            // How far the words of the window stand from what is behind them (b2025): the last row of the look's own, after every row that a script clicks without scrolling (a row
            // above `Light` or `Interface style` would push them down) and before the import.
            self.row(tr!("Text contrast"), text_contrast_about(), TEXT_CONTRAST_WORDS, text_contrast),
            // Beside the contrast of the words, which it is a neighbour of (what the look does to the window), and before the import.
            self.row(tr!("Tint with theme"), tr!(TINT_WITH_THEME_ABOUT), TINT_WITH_THEME_WORDS, tint_with_theme),
            // How much the window moves (`reduce_motion`, a key that only the file had): beside the other row that is for a person who finds the window hard on the eyes, after the rows that a script clicks.
            self.row(tr!("Reduce motion"), reduce_motion_about(), REDUCE_MOTION_WORDS, reduce_motion),
            // How the panes, the line round the pane in front and the list of tabs move, under the row that says whether things move at all.
            self.row_told(tr!("Animation style"), Some((animation_style_words(config, self.motion_less).into(), self.theme.text_dim)), ANIMATION_STYLE_WORDS, animation_style),
            // What a line that was added and a line that was taken away are drawn in (`diff_colours`): beside the other rows for a person who has trouble with the window's colours, after the rows that a script clicks.
            self.row(tr!("Diff colours"), diff_colours_about(), DIFF_COLOURS_WORDS, diff_colours),
            // When the head of a pane is drawn (`pane_head`): after the rows that a script clicks without scrolling and before the import, as `Text contrast` stands.
            self.row(tr!("Pane head"), tr!(PANE_HEAD_ABOUT), PANE_HEAD_WORDS, pane_head),
            // The looks, one strip for each mode under `Light Mode` and `Dark Mode` (`theme_pair.rs`): the last of what is about the window's look, after every row that a script clicks without
            // scrolling and before the list of the person's own looks and the import, so that nothing the scripts of the suite click has moved down.
            self.themes_block(cx),
            // The two ways to bring a look or a whole terminal's settings in: a card of their own, last (b3521 put the row `Import theme` before the old one, under a head, so
            // that the card is two rows under a word and no longer an act alone with none).
            Item::Heading(tr!("Import")),
            self.theme_import_item(cx),
            self.row(
                tr!("Import from another terminal"),
                "",
                "import migrate move bring ghostty wezterm iterm iterm2 alacritty terminal.app settings colours colors theme another terminal scrollback option key config is copied first",
                named(
                    widgets::button("import-terminal", tr!("Import\u{2026}"), Kind::Secondary, self.theme)
                        .on_click(cx.listener(|_, _: &ClickEvent, _, cx| cx.emit(SettingsEvent::Import))),
                    || "import-terminal".to_string(),
                ),
            ),
        ];
        // What the window's top buttons do while the list is put away: after the rows about the list, as they all are (design40), before `Model under Threads`. With the tabs along the top there is no list to put away and no row.
        if let Some(chrome_away) = chrome_away {
            let at = items.iter().position(|item| matches!(item, Item::Row(row) if row.title == tr!("Model under Threads"))).unwrap_or(items.len());
            items.insert(at, self.row(tr!("Bar when the list is away"), chrome_away_words(), CHROME_AWAY_WORDS, chrome_away));
        }
        // A Mac's row (`font_smoothing`, b2899), after `Text contrast`, which it is a neighbour of. Another system has no such setting, so it has no row.
        if cfg!(target_os = "macos") {
            let at = items.iter().position(|item| matches!(item, Item::Row(row) if row.title == tr!("Text contrast"))).map_or(items.len(), |row| row + 1);
            items.insert(at, self.row(tr!("Text smoothing"), tr!(TEXT_SMOOTHING_ABOUT), TEXT_SMOOTHING_WORDS, text_smoothing));
        }
        // While the background is the scene of a plugin that offers steps for how far its layers follow the pointer, the row of the steps stands right under the row of the background (`scene_rows.rs`).
        let follow = self.scene_follow_items(cx);
        if !follow.is_empty() {
            let at = items.iter().position(|item| matches!(item, Item::Row(row) if row.title == tr!("Thread background"))).map_or(items.len(), |row| row + 1);
            items.splice(at..at, follow);
        }
        // The looks of a person's own with the field that narrows them (b3509): the last of what is about the look, in the card of the rows before it and with the import still a group of its own after.
        // Mended to the new fact (b3521, the stacked landing of 2026-11-24, rule 8): the import card begins at its head `Import` now and no `Break` stands before it, so the list was put at the end of the
        // page, under the import, and the table of the search (which says it comes before the import) and the page disagreed.
        let import = tr!("Import");
        let at = items.iter().position(|item| matches!(item, Item::Heading(heading) if *heading == import)).unwrap_or(items.len());
        items.insert(at, self.own_themes_item(window, cx));
        items
    }

    /// The row `Tab list` (his A980b): the sentence that says what `Hidden at the edge` does, in the fingers' own way, and under it, once a swipe was heard with the list hidden at the edge, the line that says what the last
    /// gesture the window heard came to, so that a person who swipes can see whether it worked (fix434). The sentence is the one the search reads too (`tab_list_words`).
    fn tab_list_row(&self, control: impl IntoElement + 'static) -> Item {
        let config = &self.config;
        let says = tab_list_sentence(config::TabsPlace::of(config), config.tabs_hide);
        let says = match self.swipe_readout() {
            Some(heard) => format!("{says}\n{heard}"),
            None => says,
        };
        words_room(words_named(self.row_told(tr!("Tab list"), Some((says.into(), self.theme.text_dim)), tab_list_keywords(), control), "settings-words-tab-list"), TAB_LIST_WORDS_LEAST)
    }

    /// Whether this page waits for a swipe: the list is hidden at the edge, where the swipe is on whatever the file's `sidebar_swipe` says (`Workspace::swipe_mode`), and the tabs are in the list, so there is one
    /// for it to bring (`swipe_ears`). With the list always shown, or the tabs along the top, the row says only what it does.
    fn swipe_listens(&self) -> bool {
        self.config.trackpad_gestures && self.config.tabs_hide.hides() && self.config.tabs == config::TabsLayout::Vertical
    }

    /// What the last gesture the window heard came to, in words (`swipe_heard_words`): only while the row listens (`swipe_listens`) and only once a gesture was heard; with none heard there is no line. A gesture that was
    /// refused for want of Option is not told: it was heard under the old key, and this choice asks for no key.
    pub(super) fn swipe_readout(&self) -> Option<String> {
        if !self.swipe_listens() {
            return None;
        }
        let heard = last_heard().filter(|heard| heard.verdict != Verdict::NoOption)?;
        Some(swipe_heard_words(heard, crate::widgets::now(), self.config.tabs_side))
    }

    /// Whether the readout can be on the screen: the Appearance page, with no search over it and not the sheet of Customize, and a row that listens for the swipe (it has no line until one was heard).
    fn swipe_readout_shown(&self, cx: &gpui_kit::App) -> bool {
        self.page == Page::Appearance && !self.sheet && self.search.read(cx).text().trim().is_empty() && self.swipe_listens()
    }

    /// Asked once for every frame that is drawn: while the readout is on the screen this window looks at it twice a second and draws a frame only when the line has changed (its age
    /// moves a second at a time, and a gesture of the window beside this one changes it). The record holds no handle of a window to tell this one, so this one looks. Nothing is
    /// asked for while the page is not shown, and the timer ends by itself the first time it finds that it is not.
    pub(super) fn swipe_readout_watch(&mut self, cx: &mut Context<Self>) {
        if !self.swipe_readout_shown(cx) {
            self.swipe_tick = None;
            return;
        }
        if self.swipe_tick.is_some() {
            return;
        }
        self.swipe_tick = Some(cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(SWIPE_LOOK).await;
                let Ok(go_on) = this.update(cx, |this, cx| {
                    if !this.swipe_readout_shown(cx) {
                        this.swipe_tick = None;
                        return false;
                    }
                    let now = this.swipe_readout().unwrap_or_default();
                    if now != this.swipe_seen {
                        this.swipe_seen = now;
                        cx.notify();
                    }
                    true
                }) else {
                    return;
                };
                if !go_on {
                    return;
                }
            }
        }));
    }

    /// What the row `Model under Threads` says, for a script: the word the file has.
    pub(super) fn describe_model_rows(&self) -> String {
        format!("  list rows: {}\n", self.config.list_rows.word())
    }

    /// What the row `Tab position` says, for a script: where the tabs stand now, the word of the one choice (`TabsPlace`).
    pub(super) fn describe_tabs_place(&self) -> String {
        let word = match config::TabsPlace::of(&self.config) {
            config::TabsPlace::Top => "top",
            config::TabsPlace::Bottom => "bottom",
            config::TabsPlace::Left => "left",
            config::TabsPlace::Right => "right",
        };
        format!("  tabs place: {word}\n")
    }

    /// What the key `tabs_side` says, for a script: the word the file has and, with the tabs along the top, that there is no list to put on a side.
    pub(super) fn describe_tabs_side(&self) -> String {
        let idle = if self.config.tabs == config::TabsLayout::Vertical { "" } else { " (the tabs are along the top: no list to put on a side)" };
        format!("  tabs side: {}{idle}\n", self.config.tabs_side.word())
    }

    /// What the row `Bar when the list is away` says, for a script: the word the window has (the file's, or what it does until the file says) and, with the tabs along the top, that
    /// there is no list to put away.
    pub(super) fn describe_chrome_away(&self) -> String {
        let idle = if self.config.tabs == config::TabsLayout::Vertical { "" } else { " (the tabs are along the top: no list to put away)" };
        format!("  chrome when list away: {}{idle}\n", self.config.chrome_when_list_away().word())
    }

    /// What the row `Tab list` says, for a script: the word the file has for `tabs_hide` (it hides the strip along the top or the bottom as it hides the list: his A1039f); and, while the list is hidden at the edge and a
    /// swipe was heard, the line that says what the last gesture came to.
    pub(super) fn describe_tabs_hide(&self) -> String {
        let idle = "";
        let heard = self.swipe_readout().map(|heard| format!("  tabs hide heard: {heard}\n")).unwrap_or_default();
        format!("  tabs hide: {}{idle}\n{heard}", self.config.tabs_hide.word())
    }

    pub(super) fn terminal_items(&self, window: &Window, cx: &mut Context<Self>) -> Vec<Item> {
        let config = &self.config;
        let copy = self.switch("copy-on-select", config.terminal.copy_on_select, Pick::CopyOnSelect, cx);
        let copy_flash = self.switch("copy-flash", config.terminal.copy_flash, Pick::CopyFlash, cx);
        let generated = self.switch(
            "tab-title-generated",
            config.terminal.tab_title == config::TabTitle::Generated,
            |on| Pick::TabTitle(if on { config::TabTitle::Generated } else { config::TabTitle::Shell }),
            cx,
        );
        let force_palette = self.switch("force-palette", config.terminal.force_palette, Pick::ForcePalette, cx);
        let paste_confirm = self.switch("paste-confirm", config.terminal.paste_confirm, Pick::PasteConfirm, cx);
        let min_contrast = self.switch(
            "terminal-min-contrast",
            config.terminal.terminal_min_contrast,
            Pick::TerminalMinContrast,
            cx,
        );
        // While the palette is forced the contrast is included by itself: its switch has the look of what does nothing then, and still turns.
        let min_contrast = if config.terminal.force_palette {
            Switched { el: min_contrast.el.opacity(controls::DISABLED), flip: min_contrast.flip }
        } else {
            min_contrast
        };
        // Which Option key is Alt: both (Alt), neither (Special), only the left or only the right, or Alt except where the layout puts a plain
        // sign under Option (Auto). The first two are the On and Off that the row had; the file still says them as `true` and `false`.
        let meta = self.segments(
            "option-as-meta",
            &[
                (tr!("Alt"), config::OptionKey::Alt),
                (tr!("Special"), config::OptionKey::Special),
                (tr!("Left"), config::OptionKey::Left),
                (tr!("Right"), config::OptionKey::Right),
                (tr!("Auto"), config::OptionKey::Auto),
            ],
            config.terminal.option(),
            Pick::OptionKey,
            cx,
        );
        let alt_click = self.switch("alt-click-moves-cursor", config.terminal.alt_click_moves_cursor, Pick::AltClickMovesCursor, cx);
        let secure = self.switch("secure-keyboard-entry", config.secure_keyboard_entry, Pick::SecureKeyboardEntry, cx);
        let secure_auto = self.switch("auto-secure-input", config.auto_secure_input, Pick::AutoSecureInput, cx);
        let bell = self.switch("visual-bell", config.terminal.visual_bell, Pick::VisualBell, cx);
        let suggest = self.switch("suggest", config.terminal.suggest, Pick::Suggest, cx);
        let tab_menu = self.switch("tab-menu", config.terminal.tab_menu, Pick::TabMenu, cx);
        let at_once = self.switch("history-at-once", config.terminal.history_at_once, Pick::HistoryAtOnce, cx);
        let kept = self.switch("scrollback-saved", config.terminal.scrollback_saved > 0, Pick::ScrollbackSaved, cx);
        let taped = self.switch("pane-tape", config.terminal.pane_tape, Pick::PaneTape, cx);
        let recents = self.switch("recent-paths", config.terminal.recent_paths, Pick::RecentPaths, cx);
        // The four that the file alone had: what a pane's shell is made to say, what the pane makes of it, and what a program may put on the
        // clipboard. "On" for the clipboard is `write`, the one thing a program is let do.
        let shell_says = self.switch("shell-integration", config.terminal.shell_integration, Pick::ShellIntegration, cx);
        let marks = self.switch("command-blocks", config.terminal.command_blocks, Pick::CommandBlocks, cx);
        let folded = self.switch("transient-prompts", config.terminal.transient_prompts, Pick::TransientPrompts, cx);
        let bar = self.segments(
            "terminal-scrollbar",
            &[
                (tr!("Automatic"), config::ScrollbarSetting::Automatic),
                (tr!("Always"), config::ScrollbarSetting::Always),
                (tr!("Never"), config::ScrollbarSetting::Never),
            ],
            config.terminal.scrollbar,
            Pick::TerminalScrollbar,
            cx,
        );
        let app_links = self.segments(
            "terminal-app-links",
            &[(tr!("Ask first"), config::AppLinks::Ask), (tr!("Always"), config::AppLinks::Always), (tr!("Never"), config::AppLinks::Never)],
            config.terminal.app_links,
            Pick::AppLinks,
            cx,
        );
        let web_links = self.segments(
            "terminal-web-links",
            &[(tr!("System"), config::WebLinks::System), ("Cursio", config::WebLinks::Cursio)],
            config.terminal.web_links,
            Pick::WebLinks,
            cx,
        );
        let lens_json = self.switch("lens-json", config.terminal.lens_json, Pick::LensJson, cx);
        let lens_frames = self.switch("lens-stacktrace", config.terminal.lens_stacktrace, Pick::LensStacktrace, cx);
        let lens_long = self.switch("lens-long", config.terminal.lens_long, Pick::LensLong, cx);
        let programs_copy = self.switch_for(
            "clipboard-osc52",
            "clipboard-osc52".to_string(),
            config.clipboard_osc52 == config::ClipboardOsc52::Write,
            |on| Pick::ClipboardOsc52(if on { config::ClipboardOsc52::Write } else { config::ClipboardOsc52::Off }),
            cx,
        );
        // The overscroll is the smooth scroll's: a pane that moves by whole rows has nothing to pull. Its switch has the look of what does
        // nothing then, and still turns, so that the choice can be made first and the smooth scroll after it (the cursor's fade does the same).
        let smooth = self.switch("smooth-scroll", config.terminal.smooth_scroll, Pick::SmoothScroll, cx);
        let pulled = self.switch("overscroll", config.terminal.overscroll, Pick::Overscroll, cx);
        let pulled = if self.overscroll_matters() { pulled } else { Switched { el: pulled.el.opacity(controls::DISABLED), flip: pulled.flip } };
        let echo = self.switch("remote-echo", config.terminal.remote_echo, Pick::RemoteEcho, cx);
        // What a pane does while its size is dragged: the last line held at the lower edge, the lines that glide, and what a change of width does to the text.
        // `Smooth resizing` is a way of resizing and stands first in the card of the others (it was in the card of the panes, beside `Terminal anchoring`).
        let smooth_resize = self.switch("smooth-resize", config.terminal.smooth_resize, Pick::SmoothResize, cx);
        let anchored = self.switch("resize-anchors", config.terminal.resize_anchors_bottom, Pick::ResizeAnchorsBottom, cx);
        let slides = self.switch("resize-slides", config.terminal.resize_slides_rows, Pick::ResizeSlidesRows, cx);
        let rewrap = self.segments(
            "resize-rewrap",
            &[(tr!("Off"), config::ResizeRewrap::Off), (tr!("Cross-fade"), config::ResizeRewrap::CrossFade)],
            config.terminal.resize_rewrap,
            Pick::ResizeRewrap,
            cx,
        );
        let speed = self.segments(
            "scroll-speed",
            &SCROLL_SPEED_CHOICES,
            config::scroll_speed_step(config.terminal.scroll_speed),
            Pick::ScrollSpeed,
            cx,
        );
        let now = config.terminal.scrollback;
        let scrollback = self.stepper_walk(
            "scrollback",
            lines_shown(now),
            Some(Pick::Scrollback(now)),
            SCROLLBACK_STEPS.iter().rev().find(|steps| **steps < now).map(|steps| Pick::Scrollback(*steps)),
            SCROLLBACK_STEPS.iter().find(|steps| **steps > now).map(|steps| Pick::Scrollback(*steps)),
            number_drag::Walk::along(SCROLLBACK_STEPS.iter().map(|lines| *lines as f64).collect(), now as f64, |lines| Pick::Scrollback(lines as usize)),
            cx,
        );
        // The room round the text, in whole points, as two numbers: at the sides and under the last row. The arrows move each by two and stop at
        // the ends of what a pane may have.
        let (room_least, room_most) = config::PADDING_RANGE;
        let room_x = config.terminal.room_x().round();
        let room_x_stepper = named(
            self.stepper_walk(
                "terminal-padding-x",
                points_shown(room_x),
                Some(Pick::TerminalPaddingX(room_x)),
                (room_x > room_least + 0.001).then(|| Pick::TerminalPaddingX((room_x - PADDING_STEP).max(room_least))),
                (room_x < room_most - 0.001).then(|| Pick::TerminalPaddingX((room_x + PADDING_STEP).min(room_most))),
                Some(number_drag::Walk::new(f64::from(room_x), number_drag::Step::whole(f64::from(PADDING_STEP)), (f64::from(room_least), f64::from(room_most)), |points| Pick::TerminalPaddingX(points as f32))),
                cx,
            ),
            || "terminal-padding-x".to_string(),
        );
        let room_y = config.terminal.room_y().round();
        let room_y_stepper = named(
            self.stepper_walk(
                "terminal-padding-y",
                points_shown(room_y),
                Some(Pick::TerminalPaddingY(room_y)),
                (room_y > room_least + 0.001).then(|| Pick::TerminalPaddingY((room_y - PADDING_STEP).max(room_least))),
                (room_y < room_most - 0.001).then(|| Pick::TerminalPaddingY((room_y + PADDING_STEP).min(room_most))),
                Some(number_drag::Walk::new(f64::from(room_y), number_drag::Step::whole(f64::from(PADDING_STEP)), (f64::from(room_least), f64::from(room_most)), |points| Pick::TerminalPaddingY(points as f32))),
                cx,
            ),
            || "terminal-padding-y".to_string(),
        );
        // The way back to the usual room is there while the room is not the usual one: it takes the two keys and the older one out of the file.
        let room_reset = config.terminal.room_is_changed().then(|| {
            named(
                widgets::button("terminal-padding-reset", tr!("Reset padding"), Kind::Quiet, self.theme)
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.pick(Pick::TerminalPaddingReset, cx))),
                || "terminal-padding-reset".to_string(),
            )
        });
        let room_y_control = div().flex_none().flex().items_center().gap(px(controls::SM)).children(room_reset).child(room_y_stepper);
        vec![
            Item::Heading(tr!("Copy and paste")),
            self.row(
                tr!("Copy on select"),
                tr!("Copies selected text to the clipboard when you let go of the mouse"),
                "clipboard mouse selected text is copied as soon as you let go",
                copy,
            ),
            self.row(tr!("Flash copied text"), tr!(COPY_FLASH.0), COPY_FLASH.1, copy_flash),
            self.row(
                tr!("Ask before pasting several lines"),
                tr!("Confirms multi-line pastes when bracketed paste is off"),
                "paste confirm multiline multiple lines warning bracketed paste shell safety",
                paste_confirm,
            ),
            self.row(
                tr!("Let programs copy to the clipboard"),
                tr!(crate::os_words::system_words(tr_const!("tmux and vim over ssh copy to this Mac, only while you are in their pane"))),
                "clipboard osc 52 paste copy program programs tmux vim ssh remote write off allow escape sequence",
                programs_copy,
            ),
            self.row(tr!("Open web links in"), tr!("Where a click on a web link in a pane opens it"), super::trusted_links::WEB_LINKS_WORDS, web_links),
            // What a program's link may do on this Mac stands with what a program may copy to it: a card of its own over one row is not a card
            // (`terminal_calm.rs`), so the row is the last of this one and the kinds that were said Always for (`trusted_links.rs`) follow it.
            self.row(tr!("Links that open apps"), super::trusted_links::APP_LINKS.0, super::trusted_links::APP_LINKS.1, app_links),
            Item::Block {
                label: tr!("Trusted links"),
                words: super::trusted_links::TRUSTED_LINKS_WORDS,
                body: self.trusted_links_block(cx).into_any_element(),
            },
            Item::Heading(tr!("Keyboard")),
            self.row(tr!(crate::os_words::system_words(tr_const!("Option as Meta"))), tr!(OPTION_KEY.0), OPTION_KEY.1, meta),
            // The call that keeps other programs from reading the keys is the Mac's alone (`secure_input.rs`): on Windows the two rows keep their titles and say that they are not
            // here, in place of switches that do nothing (`mac_only`).
            self.row_mac_only(
                mac_only::MacOnly::SecureKeyboardEntry,
                Some((SharedString::from(secure_about()), self.theme.text_dim)),
                "secure keyboard entry input password privacy keylogger event tap protect typing always lock",
                || secure,
            ),
            self.row_mac_only(
                mac_only::MacOnly::PasswordPrompts,
                Some((SharedString::from(tr!("Secure Keyboard Entry comes on at a password prompt, but not inside tmux")), self.theme.text_dim)),
                "password prompt sudo ssh passphrase automatic secure keyboard entry protect echo off tmux screen multiplexer limit",
                || secure_auto,
            ),
            // The click is a Mac's Option and a PC's Alt like the key above it, and stands after the two rows that must follow Option as Meta (`secure_input_rows`).
            self.row(tr!(crate::os_words::system_words(tr_const!("Option-click moves the cursor"))), tr!(ALT_CLICK.0), ALT_CLICK.1, alt_click),
            Item::Heading(tr!("Display")),
            self.row(tr!("Prefer generated titles"), tr!(TAB_TITLE.0), TAB_TITLE.1, generated),
            self.row(
                tr!("Make hard-to-read colours readable"),
                self.min_contrast_words(),
                "contrast readable illegible dim dark colour color floor minimum contrast",
                min_contrast,
            ),
            self.row(tr!("Force theme palette for text"), tr!(FORCE_PALETTE.0), FORCE_PALETTE.1, force_palette),
            self.row(tr!("Visual bell"), "", "flash beep sound the pane flashes when a program rings the bell", bell),
            self.row(tr!("Horizontal padding"), tr!(PADDING_X.0), PADDING_X.1, room_x_stepper),
            self.row(tr!("Vertical padding"), tr!(PADDING_Y.0), PADDING_Y.1, room_y_control),
            Item::Heading(tr!("Scrolling")),
            self.row(tr!("Smooth scrolling"), tr!(SMOOTH_SCROLL.0), SMOOTH_SCROLL.1, smooth),
            self.row(tr!("Overscroll"), self.overscroll_words(), OVERSCROLL.1, pulled),
            self.row(tr!("Scroll speed"), scroll_speed_words().0, scroll_speed_words().1, speed),
            self.row(tr!("Scrollbar"), tr!(SCROLLBAR.0), SCROLLBAR.1, bar),
            self.row(
                tr!("Scrollback lines"),
                tr!("From the next start"),
                "history lines buffer scroll back memory output each pane keeps more lines use more memory",
                scrollback,
            ),
            Item::Heading(tr!("Resizing")),
            self.row(tr!("Smooth resizing"), tr!(pane_rows::SMOOTH_RESIZE.0), pane_rows::SMOOTH_RESIZE.1, smooth_resize),
            self.row(tr!("Anchor the last line while resizing"), tr!(RESIZE_ANCHOR.0), RESIZE_ANCHOR.1, anchored),
            self.row(tr!("Slide lines while resizing"), tr!(RESIZE_SLIDE.0), RESIZE_SLIDE.1, slides),
            self.row(tr!("Re-wrap while resizing"), tr!(RESIZE_REWRAP.0), RESIZE_REWRAP.1, rewrap),
            Item::Heading(tr!("Commands")),
            // The `cursio` command on the PATH, which a terminal outside Cursio and the panes inside it run (`command_row`).
            self.command_line_item(cx),
            self.row(
                tr!("Show the rest of a command"),
                crate::typeahead::words::about(),
                "suggest autosuggest complete history inline grey continue warp fish",
                suggest,
            ),
            self.row(
                tr!("Tab menu"),
                tr!("Tab at a prompt lists completions"),
                "tab complete completion menu list flags subcommands options folders warp zsh fish arrows enter escape",
                tab_menu,
            ),
            self.row(
                tr!("Save each command at once"),
                tr!("zsh, in new panes"),
                "history zsh inc_append_history write save file",
                at_once,
            ),
            self.row(
                tr!("Let shells say where commands are"),
                tr!("Marks and jumping between prompts need it; applies to new panes"),
                "shell integration prompts commands start end zsh bash fish startup file osc 133 cmd up down jump between prompts running shell keeps",
                shell_says,
            ),
            self.row(
                tr!("Mark each command"),
                tr!("A tick in the margin shows how it ended; Copy and more on hover"),
                "command blocks marks margin tick strip each command exit status copy command copy output select output fix with agent rerun gutter",
                marks,
            ),
            self.row(
                tr!("Fold old prompts"),
                tr!("A prompt of several lines shrinks to one once its command has run"),
                "transient prompts fold collapse compact old prompt one line multi line starship powerlevel10k pure history header",
                folded,
            ),
            self.row(tr!("Echo at once on remote panes"), tr!(REMOTE_ECHO.0), REMOTE_ECHO.1, echo),
            Item::Heading(tr!("Output lenses")),
            Item::About(tr!(LENSES_ABOUT)),
            self.row(tr!("Format JSON"), "", LENS_JSON, lens_json),
            self.row(tr!("Fold stack frames"), "", LENS_FRAMES, lens_frames),
            self.row(tr!("Fold long output"), "", LENS_LONG, lens_long),
            // A command that ends is told of where the notifications are set: the time it has to run and how it is told are there, once.
            self.pointer(
                tr!("When a command ends"),
                tr!("Set on the Notifications page"),
                "link-command-ends",
                tr!("Open Notifications"),
                Page::Notifications,
                cx,
            ),
            self.advanced(
                ADVANCED_TERMINAL,
                tr!("Where the shell keeps its history"),
                vec![Item::Block {
                    label: tr!("History file"),
                    words: "history file histfile path commands where zsh bash fish",
                    body: self.history_file_block(window, cx).into_any_element(),
                }],
                cx,
            ),
        ]
        .into_iter()
        .chain(self.font_items(window, cx))
        .chain(self.cursor_items(cx))
        .chain(self.ground_items(cx))
        .chain(self.selection_items(window, cx))
        .chain(self.pane_items(cx))
        .chain(self.sheet_items(cx))
        .chain([
            Item::Heading(tr!("History on disk")),
            self.row(
                tr!("Keep each pane\u{2019}s history on disk"),
                tr!("Restores the last 5,000 lines after a restart; off deletes them"),
                "scrollback history save disk persist restore restart crash lines private colours folder only you can read",
                kept,
            ),
            self.row(tr!("Keep a tape of each agent pane"), tr!(PANE_TAPE.0), PANE_TAPE.1, taped),
            // The record that the paths come from is the one that the commands of this page keep; the switch is about what is listed of it.
            self.row(tr!("Show recently used paths"), tr!(RECENT_PATHS.0), RECENT_PATHS.1, recents),
            // Agents are carried on where agents are set: this page is about what a pane keeps, and says where the rest is.
            self.pointer(
                tr!("Carry on agents after a restart"),
                tr!("Set on the Agents page"),
                "link-carry-on-agents",
                tr!("Open Agents"),
                Page::Agents,
                cx,
            ),
            // What a new Terminal pane runs: the block is at the foot, under its own heading, so that nothing above it moves (`terminal_command_row.rs`).
            Item::Heading(tr!("New Terminal pane")),
            Item::Block {
                label: tr!("Terminal command"),
                words: super::terminal_command_row::TERMINAL_COMMAND_WORDS,
                body: self.terminal_command_block(window, cx).into_any_element(),
            },
        ])
        .collect()
    }

    /// The part of the Terminal page that is about the cursor (`cursor_kit`): what shape it is, whether it blinks and whether the blink fades.
    fn cursor_items(&self, cx: &mut Context<Self>) -> Vec<Item> {
        let terminal = &self.config.terminal;
        let shape = self.segments(
            "cursor-shape",
            &[
                (tr!("Auto"), config::CursorShapeSetting::Auto),
                (tr!("Block"), config::CursorShapeSetting::Block),
                (tr!("Rounded"), config::CursorShapeSetting::Rounded),
                (tr!("Bar"), config::CursorShapeSetting::Bar),
                (tr!("Underline"), config::CursorShapeSetting::Underline),
            ],
            terminal.cursor_shape,
            Pick::CursorShape,
            cx,
        );
        let blink = self.segments(
            "cursor-blink",
            &[(tr!("Off"), config::CursorBlink::Off), (tr!("On"), config::CursorBlink::On), (tr!("Auto"), config::CursorBlink::Auto)],
            terminal.cursor_blink,
            Pick::CursorBlink,
            cx,
        );
        // ONE row says how long the cursor is lit, and then dark (his A1163d: a row of four speeds said the same thing). The number shown is the time that blinks now (800 for a file that says `slow`, 530 for one that
        // says nothing), and a press moves it by 50 ms from there and writes the time alone, taking the older word of the speed out of the file: what is shown is what the cursor does, and a press always does
        // something. The Reset is the row's own (the weighing of a pick gives none to one that takes a key out): it is there while the time is not the usual one or the file still has a word of the speed.
        let shown = terminal.blink_half_ms();
        let (least, most) = config::BLINK_INTERVALS;
        let stepped = self.stepper(
            "cursor-blink-interval",
            crate::elapsed::millis(shown),
            None,
            (shown > least).then(|| Pick::CursorBlinkInterval(shown.saturating_sub(BLINK_STEP).max(least))),
            (shown < most).then(|| Pick::CursorBlinkInterval((shown + BLINK_STEP).min(most))),
            cx,
        );
        let moved = shown != config::BLINK_USUAL_MS || terminal.cursor_blink_speed != config::CursorBlinkSpeed::Custom;
        let reset = moved.then(|| Pick::ResetRow(vec![("terminal", "cursor_blink_interval"), ("terminal", "cursor_blink_speed")]));
        let interval = named(self.with_reset("cursor-blink-interval", stepped, reset, cx), || "cursor-blink-interval".to_string());
        // The fade does nothing while the cursor does not blink, and its switch has the look of what cannot be used then. It still turns, so
        // that the choice can be made first and the blink after it.
        let fade_matters = self.fade_matters();
        let fade = self.switch("cursor-fade", terminal.cursor_fade, Pick::CursorFade, cx);
        let fade = if fade_matters { fade } else { Switched { el: fade.el.opacity(controls::DISABLED), flip: fade.flip } };
        // The trail is its own switch and needs no blink: it is for a cursor that jumps (`build186`, l3).
        let trail = self.switch("cursor-trail", terminal.cursor_trail, Pick::CursorTrail, cx);
        // The glow is its own switch too, and needs no blink: it is the light behind a cursor that is drawn solid (b2511).
        let glow = self.switch("cursor-glow", terminal.cursor_glow, Pick::CursorGlow, cx);
        // The look of the trail: the cells it always was, or a named one (`cursor_trail_style`). It can be chosen while the switch is off, and the sample under the rows shows it either way.
        let style = self.segments(
            "cursor-trail-style",
            &[
                (tr!("Cells"), config::TrailStyle::Cells),
                (tr!("Warp"), config::TrailStyle::Warp),
                (tr!("Sweep"), config::TrailStyle::Sweep),
                (tr!("Comet"), config::TrailStyle::Comet),
                (tr!("Blaze"), config::TrailStyle::Blaze),
                (tr!("Blaze tapered"), config::TrailStyle::BlazeTapered),
                (tr!("Blaze no trail"), config::TrailStyle::BlazeNoTrail),
                (tr!("Rainbow"), config::TrailStyle::Rainbow),
                (tr!("Gradient"), config::TrailStyle::Gradient),
                (tr!("Frozen"), config::TrailStyle::Frozen),
            ],
            terminal.cursor_trail_style,
            Pick::CursorTrailStyle,
            cx,
        );
        vec![
            Item::Heading(tr!("Cursor")),
            self.row(tr!("Shape"), tr!(CURSOR_SHAPE.0), CURSOR_SHAPE.1, shape),
            self.row(tr!("Blink"), tr!(CURSOR_BLINK.0), CURSOR_BLINK.1, blink),
            self.row(tr!("Blink interval"), tr!(CURSOR_BLINK_INTERVAL.0), CURSOR_BLINK_INTERVAL.1, interval),
            self.row(tr!("Fade"), self.fade_words(), CURSOR_FADE.1, fade),
            self.row(tr!("Cursor trail"), tr!(CURSOR_TRAIL.0), CURSOR_TRAIL.1, trail),
            words_named(self.row(tr!("Trail style"), tr!(TRAIL_STYLE.0), TRAIL_STYLE.1, style), "settings-words-cursor-trail-style"),
            words_named(self.row(tr!("Cursor glow"), tr!(CURSOR_GLOW.0), CURSOR_GLOW.1, glow), "settings-words-cursor-glow"),
            // The sample takes the card's last place and not the place under the look: a card has eight rows at the most, and the Block ends it.
            Item::Block { label: tr!("Cursor preview"), words: "cursor preview sample trail style shape try press click terminal pane", body: self.trail_preview(cx) },
        ]
    }

    /// The part of the Terminal page that is about what lies round the cells of a pane (`ground`): for now whether the pane takes the colour of
    /// a program that paints its whole screen in one.
    fn ground_items(&self, cx: &mut Context<Self>) -> Vec<Item> {
        let matched = self.switch("match-program-background", self.config.terminal.match_program_background, Pick::MatchProgramBackground, cx);
        // The head's own switch is the band's: while the pane does not follow its program at all it has nothing to wear, so its switch has the look of
        // what does nothing and still turns, so that the choice can be made first and the other after it (the overscroll and the cursor's fade do the same).
        let head = self.switch("match-program-head", self.config.terminal.match_program_head, Pick::MatchProgramHead, cx);
        let head_matters = self.config.terminal.match_program_background;
        let head = if head_matters { head } else { Switched { el: head.el.opacity(controls::DISABLED), flip: head.flip } };
        // One switch for each family of looks (b3499); a file that has only `extended_palette` shows both on or both off.
        let extended_dark = self.switch("extended-palette-dark", self.config.terminal.extended_palette_for(true), Pick::ExtendedPaletteDark, cx);
        let extended_light = self.switch("extended-palette-light", self.config.terminal.extended_palette_for(false), Pick::ExtendedPaletteLight, cx);
        let p3 = self.switch("display-p3", self.config.terminal.display_p3, Pick::DisplayP3, cx);
        let padding = self.segments(
            "padding-colour",
            &[
                (tr!("Background"), config::PaddingColour::Background),
                (tr!("Extend"), config::PaddingColour::Extend),
                (tr!("Extend always"), config::PaddingColour::ExtendAlways),
            ],
            self.config.terminal.padding_colour,
            Pick::PaddingColour,
            cx,
        );
        vec![
            Item::Heading(tr!("Pane colours")),
            self.row(tr!("Match the program's background"), tr!(MATCH_BACKGROUND.0), MATCH_BACKGROUND.1, matched),
            self.row(tr!("Match the head"), self.match_head_words(), MATCH_HEAD.1, head),
            self.row(tr!("Padding colour"), tr!(PADDING_COLOUR.0), PADDING_COLOUR.1, padding),
            self.row(tr!("Extended palette in dark themes"), tr!(EXTENDED_PALETTE_DARK.0), EXTENDED_PALETTE_DARK.1, extended_dark),
            self.row(tr!("Extended palette in light themes"), tr!(EXTENDED_PALETTE_LIGHT.0), EXTENDED_PALETTE_LIGHT.1, extended_light),
            self.row(tr!("Use Display P3"), tr!(DISPLAY_P3.0), DISPLAY_P3.1, p3),
        ]
    }

    /// What the head's row says under its title: what it is for, or that it does nothing while the pane does not match its program (the search table
    /// says the same).
    pub(super) fn match_head_words(&self) -> &'static str {
        if self.config.terminal.match_program_background { tr!(MATCH_HEAD.0) } else { tr!(MATCH_HEAD_IDLE) }
    }

    /// What the rows of the pane's ground say, for tests and scripts.
    pub(super) fn describe_ground(&self) -> String {
        let terminal = &self.config.terminal;
        format!(
            "  pane ground: match the program's background {}, head {}, padding colour {}, extended palette dark {} light {}, display p3 {}\n",
            if terminal.match_program_background { "on" } else { "off" },
            if terminal.match_program_head { "on" } else { "off" },
            terminal.padding_colour.word(),
            if terminal.extended_palette_for(true) { "on" } else { "off" },
            if terminal.extended_palette_for(false) { "on" } else { "off" },
            if terminal.display_p3 { "on" } else { "off" }
        )
    }

    /// What the minimum contrast's row says under its title: what it does, or that it is included while the forced palette is on (the search table
    /// says the same).
    pub(super) fn min_contrast_words(&self) -> &'static str {
        if self.config.terminal.force_palette { tr!(MIN_CONTRAST_INCLUDED) } else { tr!("Lifts text that blends into its background") }
    }

    /// What the fade row says under its title: what it does, or that it does nothing while the blink is off (the search table says the same).
    pub(super) fn fade_words(&self) -> &'static str {
        if self.fade_matters() { tr!(CURSOR_FADE.0) } else { tr!(CURSOR_FADE_IDLE) }
    }

    /// Whether the fade can show: it is the blink's, and a cursor that never blinks has none.
    fn fade_matters(&self) -> bool {
        self.config.terminal.cursor_blink != config::CursorBlink::Off
    }

    /// What the cursor rows say, for tests and scripts: what is chosen, and whether the fade row has the look of what does nothing. The trail is
    /// said last, so that every older reading of the line (`fade on`, `(dimmed: the blink is off)`) is still in it as it was (`build186`, l4); the glow follows it for the same reason (b2511), and the look
    /// of the trail and where the cursor of the sample is, and whether a trail runs in it, follow the glow (b3458).
    pub(super) fn describe_cursor(&self, cx: &gpui_kit::App) -> String {
        let terminal = &self.config.terminal;
        format!(
            "  cursor: shape {}, blink {}, fade {}{}, trail {}, glow {}, style {}, preview {}:{} {}\n",
            terminal.cursor_shape.word(),
            terminal.cursor_blink.word(),
            if terminal.cursor_fade { "on" } else { "off" },
            if self.fade_matters() { "" } else { " (dimmed: the blink is off)" },
            if terminal.cursor_trail { "on" } else { "off" },
            if terminal.cursor_glow { "on" } else { "off" },
            terminal.cursor_trail_style.word(),
            self.trail_demo.at().0,
            self.trail_demo.at().1,
            if self.trail_demo.running(crate::cursor_kit::clock(cx)) { "running" } else { "idle" },
        )
    }

    /// What the overscroll row says under its title: what it does, or that it does nothing while smooth scrolling is off (the search table says the same).
    pub(super) fn overscroll_words(&self) -> &'static str {
        if self.overscroll_matters() { tr!(OVERSCROLL.0) } else { tr!(OVERSCROLL_IDLE) }
    }

    /// Whether the overscroll can show: a pane that moves by whole rows is never pulled.
    fn overscroll_matters(&self) -> bool {
        self.config.terminal.smooth_scroll
    }

    /// Whether the family that the panes are drawn in has one weight only, as the text system tells it (`termfont::has_weights`): then the Weight row has nothing
    /// to choose, is off, and says that the font fixes it.
    pub(super) fn weight_is_fixed(&self, cx: &gpui_kit::App) -> bool {
        let family = SharedString::from(self.config.font.family.clone());
        !crate::termfont::has_weights(cx.text_system(), &family)
    }

    /// What the font rows that change the cell say, for tests and scripts: the width as the file has it and the share it is shown as, and the
    /// thickness of the text.
    pub(super) fn describe_cells(&self) -> String {
        let font = &self.config.font;
        format!(
            "  cell: width {} ({:.0}%), thicker text {}\n  thinner text: {}\n  bold and italic: {}\n  code: font {}, size {:.0}%\n",
            font.cell_width.word(),
            font.cell_width.approx_percent(font.size).round(),
            font.thicken.word(),
            font.thin.word(),
            font.bold_italic.word(),
            if font.code_family.trim().is_empty() { "same as the panes" } else { font.code_family.trim() },
            font.code_size,
        )
    }

    /// What the rows about the room of a pane say, for tests and scripts.
    pub(super) fn describe_room(&self) -> String {
        format!("  pane room: padding {:.0} pt, vertical {:.0} pt\n", self.config.terminal.room_x().round(), self.config.terminal.room_y().round())
    }

    /// What the three rows about a pane whose size is dragged say, for tests and scripts.
    pub(super) fn describe_resize(&self) -> String {
        let terminal = &self.config.terminal;
        let word = |on: bool| if on { "on" } else { "off" };
        format!(
            "  pane resize: last line held {}, lines slide {}, re-wrap {}\n",
            word(terminal.resize_anchors_bottom),
            word(terminal.resize_slides_rows),
            terminal.resize_rewrap.word()
        )
    }

    /// What the Scrollbar row says, for tests and scripts.
    pub(super) fn describe_scrollbar(&self) -> String {
        format!("  scrollbar: {}\n", self.config.terminal.scrollbar.word())
    }

    /// What the three rows of the output lenses say, for tests and scripts: whether each lens has its door.
    pub(super) fn describe_lenses(&self) -> String {
        let doors = config::LensDoors::of(&self.config.terminal);
        let word = |on: bool| if on { "on" } else { "off" };
        format!("  output lenses: json {}, stack frames {}, long output {}\n", word(doors.json), word(doors.stacktrace), word(doors.long))
    }

    /// What the row of the echo at once says, for tests and scripts.
    pub(super) fn describe_remote_echo(&self) -> String {
        format!("  echo at once on remote panes: {}\n", if self.config.terminal.remote_echo { "on" } else { "off" })
    }

    /// What the scrolling rows say, for tests and scripts: what is chosen, and whether the overscroll row has the look of what does nothing.
    pub(super) fn describe_scrolling(&self) -> String {
        let terminal = &self.config.terminal;
        let named = SCROLL_SPEED_CHOICES.iter().find(|(_, step)| *step == config::scroll_speed_step(terminal.scroll_speed));
        format!(
            "  scrolling: smooth {}, overscroll {}{}, speed {} ({})\n",
            if terminal.smooth_scroll { "on" } else { "off" },
            if terminal.overscroll { "on" } else { "off" },
            if self.overscroll_matters() { "" } else { " (dimmed: smooth scrolling is off)" },
            named.map_or("?", |(name, _)| *name),
            terminal.scroll_speed,
        )
    }

    /// The installed families, as the system lists them (asked once).
    pub(super) fn installed_names(&self) -> Vec<String> {
        crate::termfont::INSTALLED.get().cloned().unwrap_or_default()
    }

    /// Measures which of the installed families are monospace, out of the way of the window, the first time the
    /// page is shown.
    pub(super) fn look_for_monospace(&mut self, cx: &mut Context<Self>) {
        if self.mono.is_some() || self.mono_looking.is_some() {
            return;
        }
        let text_system = cx.text_system().clone();
        self.mono_looking = Some(cx.spawn(async move |this, cx| {
            let found = cx.background_executor().spawn(async move { crate::termfont::discover_monospace(&text_system) }).await;
            this.update(cx, |this, cx| {
                this.mono = Some(found);
                this.mono_looking = None;
                cx.notify();
            })
            .ok();
        }));
    }

    /// The families the picker offers: the monospace ones the system has once they are measured (the few that
    /// programmers use until then), and the one that is set whatever it is.
    fn families_to_choose(&self) -> Vec<String> {
        let set = self.config.font.family.trim();
        let mut names: Vec<String> = match &self.mono {
            Some(found) => found.clone(),
            None => fonts_to_choose(set, &[]).into_iter().map(|(_, name)| name).collect(),
        };
        if !set.is_empty() && !names.iter().any(|name| name.eq_ignore_ascii_case(set)) {
            names.insert(0, set.to_string());
        }
        own_mono_first(&mut names);
        names
    }

    /// The part of the Terminal page that is about the font: what the panes are drawn in, how large and how tall,
    /// ligatures, what fills in for a glyph the font lacks, and a preview that is drawn as the panes are.
    fn font_items(&self, window: &Window, cx: &mut Context<Self>) -> Vec<Item> {
        let font = &self.config.font;
        let theme = self.theme;
        let families = self.families_to_choose();
        let measuring = self.mono.is_none();
        let chips = families.iter().enumerate().map(|(ix, family)| {
            let chosen = family.eq_ignore_ascii_case(&font.family);
            let slug = probe::slug(family, || ix.to_string());
            let pick = Pick::FontFamily(family.clone());
            named(
                widgets::chip(("font-family", ix), family.clone(), chosen, theme)
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.pick(pick.clone(), cx))),
                move || format!("font-family-{slug}"),
            )
        });
        let picker = named(
            div()
                .relative()
                .flex()
                .flex_wrap()
                .justify_end()
                .gap(px(6.0))
                .max_w(px(420.0))
                .children(chips)
                .when(measuring, |list| {
                    list.child(div().h(px(26.0)).flex().items_center().text_size(px(12.0)).text_color(theme.text_dim).child(tr!("Looking for more\u{2026}")))
                }),
            || "font-family".to_string(),
        );

        let size = font.size;
        let size_stepper = named(
            self.stepper_walk(
                "font-size",
                points_shown(size),
                Some(Pick::FontSize(size)),
                (size - 1.0 >= TEXT_SIZES.0).then_some(Pick::FontSize(size - 1.0)),
                (size + 1.0 <= TEXT_SIZES.1).then_some(Pick::FontSize(size + 1.0)),
                Some(number_drag::Walk::new(f64::from(size), number_drag::Step::tenth(1.0), (f64::from(TEXT_SIZES.0), f64::from(TEXT_SIZES.1)), |points| Pick::FontSize(points as f32))),
                cx,
            ),
            || "font-size".to_string(),
        );
        let line = font.line_height;
        let (lowest, highest) = config::LINE_HEIGHTS;
        let tidy = |value: f32| (value * 100.0).round() / 100.0;
        let line_stepper = named(
            self.stepper_walk(
                "font-line-height",
                format!("{line:.2}"),
                Some(Pick::FontLineHeight(line)),
                (line - LINE_STEP >= lowest - 0.001).then(|| Pick::FontLineHeight(tidy((line - LINE_STEP).max(lowest)))),
                (line + LINE_STEP <= highest + 0.001).then(|| Pick::FontLineHeight(tidy((line + LINE_STEP).min(highest)))),
                Some(number_drag::Walk::new(f64::from(line), number_drag::Step::down_to(f64::from(LINE_STEP), 0.01), (f64::from(lowest), f64::from(highest)), move |height| Pick::FontLineHeight(tidy(height as f32)))),
                cx,
            ),
            || "font-line-height".to_string(),
        );
        let ligatures = self.switch("font-ligatures", crate::termfont::ligatures_on(font), Pick::FontLigatures, cx);
        // The three words are the steps; a file that says a number of its own (350) gets a fourth, `Custom 350`, while it says so.
        let mut weights: Vec<(SharedString, config::FontWeight)> = vec![
            (tr!("Light").into(), config::FontWeight::Light),
            (tr!("Regular").into(), config::FontWeight::Regular),
            (tr!("Medium").into(), config::FontWeight::Medium),
        ];
        if let config::FontWeight::Custom(number) = font.weight {
            weights.push((tr_f!("Custom {number}", number = number).into(), font.weight));
        }
        let weight = self.choices("font-weight", weights, font.weight, Pick::FontWeight, cx);
        let faces = self.faces_of_family(cx);
        let style = self.style_select(&faces, cx);
        let forced = self.switch("font-force-styles", font.force_styles, Pick::FontForceStyles, cx);
        // A family that has one weight only has nothing to choose here: the control is off (dim, and a press does not reach it), and the line says why.
        let fixed = self.weight_is_fixed(cx);
        let weight = if fixed {
            named(
                div().relative().opacity(controls::DISABLED).child(weight).child(div().absolute().top_0().left_0().size_full().occlude()),
                || "font-weight-fixed".to_string(),
            )
        } else {
            weight
        };
        // The cell's width is shown in per cent, also when the file says points (the nearest share at this size); a press writes per cent.
        let (least, most) = config::CELL_WIDTH_PERCENT;
        let share = font.cell_width.approx_percent(font.size).round();
        // A press goes to the next multiple of 5 above or below the share that is shown, and never past the ends of what a cell may be.
        let wider = ((share / CELL_STEP).floor() + 1.0) * CELL_STEP;
        let narrower = ((share / CELL_STEP).ceil() - 1.0) * CELL_STEP;
        let width_stepper = named(
            self.stepper(
                "font-cell-width",
                format!("{share:.0}%"),
                Some(Pick::FontCellWidth(font.cell_width)),
                (share > least + 0.001).then(|| Pick::FontCellWidth(config::CellWidth::Percent(narrower.max(least)))),
                (share < most - 0.001).then(|| Pick::FontCellWidth(config::CellWidth::Percent(wider.min(most)))),
                cx,
            ),
            || "font-cell-width".to_string(),
        );
        let thicken = self.segments(
            "font-thicken",
            &[(tr!("Off"), config::Thicken::Off), (tr!("Light"), config::Thicken::Light), (tr!("Strong"), config::Thicken::Strong)],
            font.thicken,
            Pick::FontThicken,
            cx,
        );
        // The other way: the text drawn one or two weights lighter than the weight row says (`font.thin`).
        let thin = self.segments(
            "font-thin",
            &[(tr!("Off"), config::Thin::Off), (tr!("Light"), config::Thin::Light), (tr!("Strong"), config::Thin::Strong)],
            font.thin,
            Pick::FontThin,
            cx,
        );
        // Which of the two faces a program's text is drawn in (`font.bold_italic`).
        let bold_italic = self.segments(
            "font-bold-italic",
            &[
                (tr!("Both"), config::BoldItalic::Both),
                (tr!("Bold only"), config::BoldItalic::Bold),
                (tr!("Italic only"), config::BoldItalic::Italic),
                (tr!("Neither"), config::BoldItalic::Neither),
            ],
            font.bold_italic,
            Pick::FontBoldItalic,
            cx,
        );
        // The code of a Thread, its diffs and the files that are previewed, in a card of their own under the font: a list of families, and a size as a share of the usual one.
        let code_font = self.code_font_select(&families, cx);
        let code_percent = font.code_size.round();
        let (least_code, most_code) = config::CODE_SIZES;
        let code_stepper = named(
            self.stepper_walk(
                "code-size",
                format!("{code_percent:.0}%"),
                Some(Pick::FontCodeSize(font.code_size)),
                (code_percent - CODE_STEP >= least_code - 0.001).then(|| Pick::FontCodeSize((code_percent - CODE_STEP).max(least_code))),
                (code_percent + CODE_STEP <= most_code + 0.001).then(|| Pick::FontCodeSize((code_percent + CODE_STEP).min(most_code))),
                Some(number_drag::Walk::new(f64::from(code_percent), number_drag::Step::whole(f64::from(CODE_STEP)), (f64::from(least_code), f64::from(most_code)), |percent| Pick::FontCodeSize(percent as f32))),
                cx,
            ),
            || "code-size".to_string(),
        );
        vec![
            Item::Heading(tr!("Terminal font")),
            self.row(
                tr!("Family"),
                "",
                "font family typeface monospace menlo monaco mono jetbrains fira courier terminal every pane",
                picker,
            ),
            self.row(tr!("Size"), "", "font size zoom bigger smaller terminal text what every pane uses", size_stepper),
            self.row(
                tr!("Line height"),
                tr!("1.00 is the default; box lines still join"),
                "font line height spacing leading gap rows terminal one line to the next",
                line_stepper,
            ),
            self.row(
                tr!("Ligatures"),
                tr!("Joins -> => != where the font has them"),
                "font ligatures ligature arrows programming code calt terminal forms jetbrains mono fira code cascadia never across a change of colour nor at the cursor",
                ligatures,
            ),
            self.row(tr!("Weight"), weight_words(fixed), WEIGHT_WORDS, weight),
            // The font is two cards, the first of the five rows that the result cards keep bare (`result_cards::BARE_ROWS`) and the second of what follows them, each under a head and of no more rows than the rule of the kit allows.
            Item::Heading(tr!("Spacing and weight")),
            self.row(tr!("Font style"), tr!(FONT_STYLE.0), FONT_STYLE.1, style),
            self.row(tr!("Cell width"), tr!(CELL_WIDTH.0), CELL_WIDTH.1, width_stepper),
            self.row(tr!("Thicker text"), tr!(THICKEN.0), THICKEN.1, thicken),
            // The other way, right after it: the text drawn lighter than its weight (`font.thin`).
            self.row(tr!("Thinner text"), tr!(THIN.0), THIN.1, thin),
            self.row(tr!("Force bold and italic styles"), tr!(FORCE_STYLES.0), FORCE_STYLES.1, forced),
            // The faces of the text, after the weight's rows: which of the bold and italic a program's text is drawn in (`font.bold_italic`).
            self.row(tr!("Bold and italic"), tr!(BOLD_ITALIC.0), BOLD_ITALIC.1, bold_italic),
            Item::Block {
                label: tr!("Fallback fonts"),
                words: "font fallback symbols nerd powerline icons emoji missing glyph tofu terminal",
                body: self.fallback_block(window, cx).into_any_element(),
            },
            Item::Block { label: tr!("Font preview"), words: "font preview sample terminal", body: self.font_preview().into_any_element() },
            Item::Heading(tr!("Code, diffs and previews")),
            self.row(tr!("Code font"), tr!(CODE_FONT.0), CODE_FONT.1, code_font),
            self.row(tr!("Code size"), tr!(CODE_SIZE.0), CODE_SIZE.1, code_stepper),
        ]
    }

    /// The faces that the family of the panes has, as the text system tells them apart (`font_face::faces_by`): what the row `Font style` offers.
    fn faces_of_family(&self, cx: &gpui_kit::App) -> Vec<crate::font_face::Face> {
        if let Some(faces) = faces_a_test_says() {
            return faces;
        }
        let family = SharedString::from(self.config.font.family.clone());
        let system = cx.text_system();
        crate::font_face::faces_by(|weight, italic| {
            let mut face = gpui_kit::font(family.clone());
            face.weight = gpui_kit::FontWeight(f32::from(weight));
            if italic {
                face = face.italic();
            }
            system.resolve_font(&face)
        })
    }

    /// The choice of the face that the text of the panes is set in (`font.style`): the words that say the weight row decides come first, then the faces that the family has, and the one that the file
    /// names when the family has no such face. The chip is `select-font-style` and each row of its list `font-style-WORD`.
    fn style_select(&self, faces: &[crate::font_face::Face], cx: &mut Context<Self>) -> AnyElement {
        let named = self.config.font.style.trim().to_string();
        let mut names: Vec<(String, String)> = faces.iter().map(|face| (face_label(*face), crate::font_face::name_of(*face))).collect();
        if !named.is_empty() && !names.iter().any(|(_, value)| *value == named) {
            names.push((named.clone(), named.clone()));
        }
        let lit = if named.is_empty() { 0 } else { 1 + names.iter().position(|(_, value)| *value == named).unwrap_or(0) };
        let labels: Vec<SharedString> =
            std::iter::once(SharedString::from(tr!("By the weight"))).chain(names.iter().map(|(label, _)| SharedString::from(label.clone()))).collect();
        let picks: Vec<Pick> = std::iter::once(Pick::FontStyle(String::new())).chain(names.iter().map(|(_, value)| Pick::FontStyle(value.clone()))).collect();
        let this = cx.entity();
        let on_pick = move |at: usize, _: &mut Window, cx: &mut gpui_kit::App| {
            if let Some(pick) = picks.get(at) {
                let pick = pick.clone();
                this.update(cx, |this, cx| this.pick(pick, cx));
            }
        };
        let select = controls::select("font-style", labels, Some(lit), self.theme, on_pick).within(self.scroll.bounds()).stop(self.stop("font-style", cx));
        div().flex_none().child(select).into_any_element()
    }

    /// The choice of the family that code is set in (`font.code_family`): the words that say it is the panes' own come first, then the families of the Family row, and the one that the file names when it is
    /// not among them. The chip is `select-code-font` and each row of its list `code-font-WORD`.
    fn code_font_select(&self, families: &[String], cx: &mut Context<Self>) -> AnyElement {
        let named = self.config.font.code_family.trim().to_string();
        let mut names: Vec<String> = families.to_vec();
        if !named.is_empty() && !names.iter().any(|name| name.eq_ignore_ascii_case(&named)) {
            names.insert(0, named.clone());
        }
        let lit = if named.is_empty() { 0 } else { 1 + names.iter().position(|name| name.eq_ignore_ascii_case(&named)).unwrap_or(0) };
        let labels: Vec<SharedString> =
            std::iter::once(SharedString::from(tr!("Same as the panes"))).chain(names.iter().map(|name| SharedString::from(name.clone()))).collect();
        let picks: Vec<Pick> = std::iter::once(Pick::FontCodeFamily(String::new())).chain(names.iter().map(|name| Pick::FontCodeFamily(name.clone()))).collect();
        let this = cx.entity();
        let on_pick = move |at: usize, _: &mut Window, cx: &mut gpui_kit::App| {
            if let Some(pick) = picks.get(at) {
                let pick = pick.clone();
                this.update(cx, |this, cx| this.pick(pick, cx));
            }
        };
        let select = controls::select("code-font", labels, Some(lit), self.theme, on_pick).within(self.scroll.bounds()).stop(self.stop("code-font", cx));
        div().flex_none().child(select).into_any_element()
    }

    /// The choice of the family that the words of the window are drawn in (`ui_font`): the system's own first, then the families of this machine's short list (`os_fonts::window_choices`) that are installed, and the
    /// one that the file names when it is not among them. The list is short on purpose: a family of letters that are no words (a font of signs) would make the window, and this list, unreadable. The chip is
    /// `select-interface-font` and each row of its list `interface-font-WORD`.
    fn interface_font_select(&self, cx: &mut Context<Self>) -> AnyElement {
        let named = self.config.ui_font.trim().to_string();
        let mut names = crate::os_fonts::window_choices(crate::os_fonts::here(), &self.installed_names());
        if !named.is_empty() && !names.iter().any(|name| name.eq_ignore_ascii_case(&named)) {
            names.insert(0, named.clone());
        }
        let lit = if named.is_empty() { 0 } else { 1 + names.iter().position(|name| name.eq_ignore_ascii_case(&named)).unwrap_or(0) };
        let labels: Vec<SharedString> = std::iter::once(SharedString::from(tr!("System"))).chain(names.iter().map(|name| SharedString::from(name.clone()))).collect();
        let picks: Vec<Pick> = std::iter::once(Pick::UiFont(String::new())).chain(names.iter().map(|name| Pick::UiFont(name.clone()))).collect();
        let this = cx.entity();
        let on_pick = move |at: usize, _: &mut Window, cx: &mut gpui_kit::App| {
            if let Some(pick) = picks.get(at) {
                let pick = pick.clone();
                this.update(cx, |this, cx| this.pick(pick, cx));
            }
        };
        let select = controls::select("interface-font", labels, Some(lit), self.theme, on_pick).within(self.scroll.bounds()).stop(self.stop("interface-font", cx));
        div().flex_none().child(select).into_any_element()
    }

    /// The field of the families that fill in for a glyph the font lacks, and which of them are installed.
    fn fallback_block(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let installed = self.installed_names();
        let typed = self.fallback.read(cx).text().to_string();
        let marks = crate::termfont::checked(&typed, &installed).into_iter().enumerate().map(|(ix, (name, there))| {
            let (mark, color) = if there { (assets::CHECK, theme.ok) } else { (assets::CLOSE, theme.text_dim) };
            let slug = probe::slug(&name, || ix.to_string());
            named(
                div()
                    .flex()
                    .items_center()
                    .gap(px(controls::XS))
                    .text_size(px(12.0))
                    .child(glyph(mark, controls::ICON, color))
                    .child(div().text_color(if there { theme.text } else { theme.text_dim }).child(SharedString::from(if there { name } else { tr_f!("{name} (not installed)", name = name) }))),
                move || format!("font-fallback-{}-{slug}", if there { "yes" } else { "no" }),
            )
        });
        let field = self.text_box("font-fallback-field", &self.fallback, false, window, cx).flex_1();
        div()
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(controls::SM))
            .child(self.block_title(
                tr!("Fallback fonts"),
                tr!("Drawn in place of a glyph the font lacks, like Nerd Font symbols"),
            ))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(controls::SM))
                    .child(field)
                    .child(named(
                        widgets::button("font-fallback-use", tr!("Use"), Kind::Secondary, theme)
                            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.use_fallback(window, cx))),
                        || "font-fallback-use".to_string(),
                    ))
                    .child(named(
                        widgets::button("font-fallback-reset", tr!("Reset"), Kind::Quiet, theme)
                            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.reset_fallback(window, cx))),
                        || "font-fallback-reset".to_string(),
                    )),
            )
            .child(div().flex().flex_wrap().gap_x(px(controls::LG)).gap_y(px(controls::XS)).px(px(controls::MD)).children(marks))
    }

    /// The families that were typed are the ones that fill in.
    pub(super) fn use_fallback(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let typed = self.fallback.read(cx).text().to_string();
        window.focus(&self.focus, cx);
        self.pick(Pick::FontFallback(crate::termfont::parse_list(&typed)), cx);
    }

    /// Back to the families that Cursio asks for when nothing is said.
    fn reset_fallback(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let names: Vec<String> = crate::termfont::DEFAULT_FALLBACKS.iter().map(|name| name.to_string()).collect();
        self.fallback.update(cx, |field, cx| field.preset(&crate::termfont::list_text(&names), window, cx));
        window.focus(&self.focus, cx);
        self.pick(Pick::FontFallback(names), cx);
    }

    /// The sample strings, in what is chosen: the family, the size, the height of a line, ligatures, the weight and
    /// the families that fill in. They are drawn by the same font system as the panes, though not on a grid.
    fn font_preview(&self) -> Div {
        let font = &self.config.font;
        let theme = self.theme;
        let installed = self.installed_names();
        let look = crate::termfont::Look::of(font, &installed);
        let size = font.size;
        let line = (size * crate::termfont::BASE_LINE * font.line_height).round();
        let features = gpui_kit::FontFeatures(std::sync::Arc::new(
            if look.ligatures { crate::termfont::LIGATURES_ON.to_vec() } else { crate::termfont::LIGATURES_OFF.to_vec() }
                .into_iter()
                .map(|(tag, value)| (tag.to_string(), value))
                .collect(),
        ));
        // The number the panes ask the text system for (300, 400 and 500 for the three words, as `gpui_kit::FontWeight::LIGHT`, `NORMAL` and `MEDIUM` are).
        // The preview is what a pane draws, so it takes the weight the pane is drawn at, `thin` taken off it.
        let weight = gpui_kit::FontWeight(f32::from(look.weight.number()));
        // The panes' own text is not scaled (a pane is drawn at the size the person chose for it, whatever the size of the
        // interface), so the sample of it is not either: its lengths are real ones, `scale::raw`, and not `px`.
        let sample = |text: &'static str| div().h(crate::scale::raw(line)).flex().items_center().whitespace_nowrap().child(text);
        let mut body = div()
            .id("font-preview-text")
            .flex_none()
            .flex()
            .flex_col()
            .p(px(controls::MD))
            .shaped(Form::Control)
            .bg(crate::theme::to_hsla(theme.term.bg))
            .text_color(crate::theme::to_hsla(theme.term.fg))
            .font_family(SharedString::from(font.family.clone()))
            .font_features(features)
            .font_weight(weight)
            .when(look.italic, |body| body.italic())
            .text_size(crate::scale::raw(size))
            .overflow_hidden()
            .child(sample("The quick brown fox -> => != == === >= <= :: |> <| ... www"))
            .child(sample("\u{e0b0} \u{e0a0} \u{f015} \u{f121}  symbols of the Nerd Fonts"))
            .child(sample("\u{1f600} \u{1f469}\u{200d}\u{1f4bb} \u{1f1f7}\u{1f1fa} \u{2705} \u{26a1} \u{2764}\u{fe0f}"))
            .child(sample("\u{65e5}\u{672c}\u{8a9e} \u{d55c}\u{ad6d}\u{c5b4} \u{4e2d}\u{6587} abc"))
            .child(sample("\u{251c}\u{2500}\u{2500} \u{2514}\u{2500}\u{2500}  e\u{301} n\u{303} a\u{308}"))
            .child(
                div()
                    .h(crate::scale::raw(line))
                    .flex()
                    .items_center()
                    .gap(crate::scale::raw(size * 0.6))
                    // The two words are drawn in the faces that the setting leaves them (`font.bold_italic`): what a pane does with the text that asks for them.
                    .child(if look.draws_bold { div().font_weight(gpui_kit::FontWeight::BOLD) } else { div() }.child("bold"))
                    .child(if look.draws_italic { div().italic() } else { div() }.child("italic"))
                    .child(div().underline().child("underline"))
                    .child(div().line_through().child("strike")),
            );
        if !look.fallbacks.is_empty() {
            body.text_style().font_fallbacks = Some(gpui_kit::FontFallbacks::from_fonts(look.fallbacks.clone()));
        }
        div()
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(controls::SM))
            .child(self.block_title(tr!("Preview"), ""))
            .child(named(body, || "font-preview".to_string()))
    }

    /// Where the commands that were run are read from, and a way to say so
    /// when it is not where the shell keeps them.
    fn history_file_block(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let env = crate::history::Env::current();
        let kind = crate::history::Kind::of(&crate::pty::shell_name()).unwrap_or(crate::history::Kind::Zsh);
        let reading = match crate::history::locate(kind, &env, &self.config.terminal.history_file) {
            Some((path, crate::history::Origin::Named)) => {
                tr_f!("Reading {}, as you said.", crate::history::shown(&path, &env))
            }
            Some((path, crate::history::Origin::Startup(from))) => tr_f!(
                "Reading {}, which {} says.",
                crate::history::shown(&path, &env),
                crate::history::shown(&from, &env)
            ),
            Some((path, crate::history::Origin::Usual)) => {
                tr_f!("Reading {}, where {} keeps it.", crate::history::shown(&path, &env), kind.name())
            }
            None => tr!("There is no home folder to look in.").to_string(),
        };
        let field = self.text_box("history-file-field", &self.history_file, false, window, cx).flex_1();
        div()
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(controls::SM))
            .child(self.block_title(
                tr!("History file"),
                tr!("Where your shell keeps its history, if Cursio does not find it"),
            ))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(controls::SM))
                    .child(field)
                    .child(named(
                        widgets::button("history-file-use", tr!("Use"), Kind::Secondary, theme)
                            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.use_history_file(window, cx))),
                        || "history-file-use".to_string(),
                    ))
                    .child(named(
                        widgets::button("history-file-clear", tr!("Reset"), Kind::Quiet, theme)
                            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.clear_history_file(window, cx))),
                        || "history-file-clear".to_string(),
                    )),
            )
            .child(div().px(px(controls::MD)).text_size(px(12.0)).text_color(theme.text_dim).child(SharedString::from(reading)))
    }

    /// The file that was typed is the one the commands are read from.
    pub(super) fn use_history_file(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let typed = self.history_file.read(cx).text().trim().to_string();
        window.focus(&self.focus, cx);
        self.pick(Pick::HistoryFile(typed), cx);
    }

    /// Back to where the shell keeps it.
    fn clear_history_file(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.history_file.update(cx, |field, cx| field.clear(window, cx));
        window.focus(&self.focus, cx);
        self.pick(Pick::HistoryFile(String::new()), cx);
    }
}

/// A face as the list of the row `Font style` says it, in the words of the window: `Regular`, `Italic`, `Light`, `Light Italic` ...
fn face_label(face: crate::font_face::Face) -> String {
    let number = face.weight.number();
    let word = match (number + 50) / 100 {
        1 => tr!("Thin"),
        2 => tr!("Extra Light"),
        3 => tr!("Light"),
        4 => tr!("Regular"),
        5 => tr!("Medium"),
        6 => tr!("Semibold"),
        7 => tr!("Bold"),
        8 => tr!("Extra Bold"),
        _ => tr!("Black"),
    };
    match (face.italic, (number + 50) / 100) {
        (false, _) => word.to_string(),
        (true, 4) => tr!("Italic").to_string(),
        (true, _) => tr_f!("{weight} Italic", weight = word),
    }
}
