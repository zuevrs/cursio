//! The rows of the Terminal page that are about the panes of a tab (`build107_rex_p1a_panes_focus_and_fade`): how they share the room (t1), how the ones that
//! are not in front look (t2), the line round the one that is (t3) and what gives a pane the keyboard (t4). The page and its search read the same words, as the
//! cursor's and the scrolling's rows do (`terminal_page.rs`).

use super::*;
use crate::config::{FADE_STEPS, FadeInactive, FocusBorderAnimation, FocusBorderColor, FocusBorderStrength, GridAnchor, PutAwayAt, fade_step, line_opacity_of, line_opacity_step};

/// What the row of autobalance says under its title, and the words a search for it goes by.
pub(super) const AUTOBALANCE: (&str, &str) = (
    tr_const!("Evens out a tab's panes whenever one opens or closes, but for a divider that you dragged: it stays where you put it"),
    "autobalance auto balance equalize even same size equal split pane panes resize open close new automatic share width height divider drag",
);

/// The row of the fade of the panes that do not have the keyboard.
pub(super) const FADE: (&str, &str) = (
    tr_const!("Draws the panes that do not have the keyboard less clear: Surface is the frame and head, Content is what is in the pane"),
    "fade inactive panes dim dimmed dull surface content both frame head background text screen terminal thread unfocused focus front back less clear",
);

/// The row of how much the fade takes away.
pub(super) const FADE_AMOUNT: (&str, &str) = (
    tr_const!("How much of a faded pane is taken away; it does nothing while no pane is set to fade"),
    "fade amount strength light medium strong opacity dim how much",
);

/// The row of the fade of every pane while the window is not in front.
pub(super) const FADE_WINDOW: (&str, &str) = (
    tr_const!("Draws every pane less clear while another window or app is in front"),
    "fade window inactive background unfocused behind other app away all panes dim",
);

/// The row `Put-away windows` (`put_away_at`, b4149): which corner of the panes the strip of the floating windows that are put away stands in, what it says under its title and the words a search for it goes by.
pub(super) const PUT_AWAY: (&str, &str) = (
    tr_const!("The strip of the windows that are put away stands at this corner"),
    "put away windows floating minimized minimised hidden strip capsules chips taskbar corner bottom top left right panes where",
);

/// The switch that draws the line round the pane that has the keyboard, or leaves it out, and the words a search for it goes by.
pub(super) const BORDER_ON_ABOUT: &str = tr_const!("Draws a line round the pane that has the keyboard; off, every pane looks alike");
pub(super) const BORDER_ON_WORDS: &str = "focus border highlight active pane edge edges outline line on off show hide switch keyboard front";

/// The arrows that say how much of its colour that line is drawn with.
pub(super) const BORDER_OPACITY_ABOUT: &str = tr_const!("How much of its colour the line is drawn with, from 10% to 100%");
pub(super) const BORDER_OPACITY_WORDS: &str = "focus border highlight opacity transparency transparent faint fainter strength alpha percent line pane edge";

/// The rows of the line round the pane that has the keyboard: its colour from the theme, a colour of the palette, how thick it is, and how it moves.
pub(super) const BORDER_COLOUR: (&str, &str) = (
    tr_const!("The colour of the line round the pane that has the keyboard: the theme's own, its accent, or its text colour"),
    "focus border highlight active pane edge outline line colour color accent text default theme keyboard front",
);
pub(super) const BORDER_PALETTE: (&str, &str) = (
    tr_const!("Or a colour of the terminal's palette instead"),
    "focus border highlight active pane edge outline line colour color palette red green yellow blue magenta cyan hue",
);
pub(super) const BORDER_STRENGTH: (&str, &str) = (
    tr_const!("How thick that line is: one, two or three points"),
    "focus border highlight active pane edge outline line strength thickness width thin normal strong thick",
);
/// The last words are Rex's "Animations are disabled by the Reduce Motion option in System Settings": the line is at the new pane at once wherever
/// the window moves less (`focus_border.rs`, `widgets::moves`), and a person who chose Fade or Glide and sees nothing move is told why. The words
/// of the search have `reduce motion`.
pub(super) const BORDER_ANIMATION: (&str, &str) = (
    tr_const!("How that line goes from one pane to the next: Fade crosses over, Glide slides, None moves it at once, and so does Reduce motion in System Settings"),
    "focus border highlight active pane edge outline line animate animation motion fade glide slide move none reduce motion system settings accessibility",
);

/// What the row `Movement of the line` says under its title, as the system that the window runs on says it: the last words are the system's own switch for less motion, which a
/// Mac keeps in System Settings under Reduce motion and Windows does not call that. The row and the search's copy of it read it from here.
pub(super) fn border_animation_about() -> &'static str {
    border_animation_about_as(super::mac_only::windows_here())
}

/// `border_animation_about` for a system that is Windows (`windows`) or is not: the system is a parameter so that one test says both.
pub(super) fn border_animation_about_as(windows: bool) -> &'static str {
    if windows {
        tr!("How that line goes from one pane to the next: Fade crosses over, Glide slides, None moves it at once, and so does the setting of the system for less motion")
    } else {
        tr!(BORDER_ANIMATION.0)
    }
}

/// What the row `Rim light on the line` says under its title (`focus_border_sheen`, b3448), one sentence with no full stop as the rows beside it have, and what the search matches it
/// against: the page's row and the search's table share them.
pub(super) const BORDER_SHEEN_ABOUT: &str = tr_const!("The line is lighter at the bottom right, as light lies on a rim");
pub(super) const BORDER_SHEEN_WORDS: &str = "focus border highlight active pane edge outline line sheen rim light gradient shine glow bright lighter corner";

/// What the row `Pane buttons at rest` says under its title (`pane_buttons_at_rest`, b3452), one sentence with no full stop as the rows beside it have, and what the search matches it
/// against: the page's row and the search's table share them. What it says is what ON does, since off is how the window always was.
pub(super) const PANE_BUTTONS_REST_ABOUT: &str = tr_const!("On keeps them in sight, faint, until the pointer comes");
pub(super) const PANE_BUTTONS_REST_WORDS: &str = "pane head header buttons tools rest faint dim visible always show hover clear split zoom close menu icons opacity";

/// The row of focus that follows the pointer.
pub(super) const FOCUS_MOUSE: (&str, &str) = (
    tr_const!("A pane gets the keyboard when the pointer moves over it, without a click"),
    "focus follows mouse pointer hover cursor over pane keyboard click without sloppy focus move",
);

/// The row `Smooth resizing` (`smooth_resize`, b3500): what it says under its title, and the words a search for it goes by.
pub(super) const SMOOTH_RESIZE: (&str, &str) = (
    tr_const!("The text follows a drag at once; the program is told when it stops"),
    "smooth resizing resize reflow text follow drag divider window edge program told size once stops redraw flicker settle winch terminal pane smoothly",
);

/// The row `Terminal anchoring` (`grid_anchor`, b3505): what it says under its title, and the words a search for it goes by.
pub(super) const GRID_ANCHOR: (&str, &str) = (
    tr_const!("Experimental: where the spare height of a pane goes, under the last row or above the first"),
    "terminal anchoring anchor grid pin text top bottom pane spare height row foot experimental experiment resize",
);

impl SettingsView {
    /// The part of the Terminal page that is about the panes of a tab.
    pub(super) fn pane_items(&self, cx: &mut Context<Self>) -> Vec<Item> {
        let autobalance = self.switch("autobalance-panes", self.config.autobalance_panes, Pick::AutobalancePanes, cx);
        let fade = self.segments(
            "fade-inactive",
            &[(tr!("None"), FadeInactive::None), (tr!("Surface"), FadeInactive::Surface), (tr!("Content"), FadeInactive::Content), (tr!("Both"), FadeInactive::Both)],
            self.config.fade_inactive,
            Pick::FadeInactive,
            cx,
        );
        // The amount does nothing while no pane is set to fade, and its choice has the look of what cannot be used then. It still works, so that the amount
        // can be chosen first and the fade after it.
        let amount = self.segments("fade-amount", &FADE_STEPS, fade_step(self.config.fade_amount), Pick::FadeAmount, cx);
        let amount = if self.fade_matters_for_panes() { amount } else { amount.opacity(controls::DISABLED) };
        let window = self.switch("fade-window-inactive", self.config.fade_window_inactive, Pick::FadeWindowInactive, cx);
        // One key holds the colour, and two rows choose it: the theme's own colours, and the palette's. Whichever is the choice is lit in its row and
        // none is lit in the other. Both rows are the one table of `FocusBorderColor`, cut by whether a choice names a slot of the scheme's palette.
        let colours = |palette: bool| -> Vec<(&'static str, FocusBorderColor)> {
            FocusBorderColor::ALL.iter().filter(|colour| colour.palette_slot().is_some() == palette).map(|colour| (colour.label(), *colour)).collect()
        };
        let colour = self.segments("focus-border-colour", &colours(false), self.config.focus_border_color, Pick::FocusBorderColor, cx);
        let palette = self.segments("focus-border-palette", &colours(true), self.config.focus_border_color, Pick::FocusBorderColor, cx);
        let line_on = self.config.focus_border;
        let line_switch = self.switch("focus-border", line_on, Pick::FocusBorder, cx);
        // The opacity goes by a tenth, from the tenth that is nearest to what the file says (it may say any number of the range); an arrow that has nowhere to go is dimmed.
        let said = self.config.focus_border_opacity;
        let opacity = self.stepper_walk(
            "focus-border-opacity",
            format!("{}%", (line_opacity_of(said) * 100.0).round() as u32),
            Some(Pick::FocusBorderOpacity(said)),
            line_opacity_step(said, false).map(Pick::FocusBorderOpacity),
            line_opacity_step(said, true).map(Pick::FocusBorderOpacity),
            Some(number_drag::Walk::new((line_opacity_of(said) * 10.0).round() as f64, number_drag::Step::whole(1.0), (1.0, 10.0), |tenths| Pick::FocusBorderOpacity(tenths as f32 / 10.0))),
            cx,
        );
        let strength = self.segments(
            "focus-border-strength",
            &FocusBorderStrength::ALL.map(|strength| (strength.label(), strength)),
            self.config.focus_border_strength,
            Pick::FocusBorderStrength,
            cx,
        );
        let animation = self.segments(
            "focus-border-animation",
            &FocusBorderAnimation::ALL.map(|animation| (animation.label(), animation)),
            self.config.focus_border_animation,
            Pick::FocusBorderAnimation,
            cx,
        );
        let sheen = self.switch("focus-border-sheen", self.config.focus_border_sheen, Pick::FocusBorderSheen, cx);
        let rest = self.switch("pane-buttons-at-rest", self.config.pane_buttons_at_rest, Pick::PaneButtonsAtRest, cx);
        // What is said of the line has the look of what cannot be used while it is off; it still works, so that the colour can be chosen first and the line turned on after it.
        let dim = |control: Div| if line_on { control } else { control.opacity(controls::DISABLED) };
        let (colour, palette, strength, animation, opacity) = (dim(colour), dim(palette), dim(strength), dim(animation), dim(opacity));
        let follows = self.switch("focus-follows-mouse", self.config.focus_follows_mouse, Pick::FocusFollowsMouse, cx);
        let smooth = self.switch("smooth-resize", self.config.terminal.smooth_resize, Pick::SmoothResize, cx);
        let anchor = self.segments(
            "terminal-anchor",
            &[(tr!("Top"), GridAnchor::Top), (tr!("Bottom"), GridAnchor::Bottom)],
            self.config.terminal.grid_anchor,
            Pick::GridAnchor,
            cx,
        );
        // The corner of the strip of the windows that are put away (`put_away_at`): four words, so a list under a chip, as every choice of more than three words is.
        let put_away = self.segments(
            "put-away-at",
            &[(tr!("Bottom left"), PutAwayAt::BottomLeft), (tr!("Top left"), PutAwayAt::TopLeft), (tr!("Top right"), PutAwayAt::TopRight), (tr!("Bottom right"), PutAwayAt::BottomRight)],
            self.config.put_away_at,
            Pick::PutAwayAt,
            cx,
        );
        vec![
            Item::Heading(tr!("Panes")),
            self.row(tr!("Keep panes even"), tr!(AUTOBALANCE.0), AUTOBALANCE.1, autobalance),
            self.row(tr!("Pane buttons at rest"), tr!(PANE_BUTTONS_REST_ABOUT), PANE_BUTTONS_REST_WORDS, rest),
            self.row(tr!("Smooth resizing"), tr!(SMOOTH_RESIZE.0), SMOOTH_RESIZE.1, smooth),
            self.row(tr!("Terminal anchoring"), tr!(GRID_ANCHOR.0), GRID_ANCHOR.1, anchor),
            self.row(tr!("Fade panes that are not in front"), tr!(FADE.0), FADE.1, fade),
            self.row(tr!("Amount of the fade"), tr!(FADE_AMOUNT.0), FADE_AMOUNT.1, amount),
            self.row(tr!("Fade panes when the window is in the back"), tr!(FADE_WINDOW.0), FADE_WINDOW.1, window),
            // Where the strip of the floating windows that are put away stands (`put_away_at`, b4149): the last row of the card, so that nothing above it moves.
            self.row(tr!("Put-away windows"), tr!(PUT_AWAY.0), PUT_AWAY.1, put_away),
            Item::Heading(tr!("Pane in front")),
            self.row(tr!("Highlight the pane in front"), tr!(BORDER_ON_ABOUT), BORDER_ON_WORDS, line_switch),
            self.row(tr!("Line round the pane in front"), tr!(BORDER_COLOUR.0), BORDER_COLOUR.1, colour),
            self.row(tr!("Palette colour for the line"), tr!(BORDER_PALETTE.0), BORDER_PALETTE.1, palette),
            self.row(tr!("Strength of the line"), tr!(BORDER_STRENGTH.0), BORDER_STRENGTH.1, strength),
            self.row(tr!("Opacity of the line"), tr!(BORDER_OPACITY_ABOUT), BORDER_OPACITY_WORDS, opacity),
            self.row(tr!("Movement of the line"), border_animation_about(), BORDER_ANIMATION.1, animation),
            self.row(tr!("Rim light on the line"), tr!(BORDER_SHEEN_ABOUT), BORDER_SHEEN_WORDS, sheen),
            self.row(tr!("Focus follows mouse"), tr!(FOCUS_MOUSE.0), FOCUS_MOUSE.1, follows),
        ]
    }

    /// Whether the amount can show: it is the fade's, and nothing fades while the panes are set to `none` and the window's fade is off.
    fn fade_matters_for_panes(&self) -> bool {
        self.config.fade_inactive != FadeInactive::None || self.config.fade_window_inactive
    }

    /// What the rows of the panes say, for tests and scripts: what is chosen, and whether the amount has the look of what does nothing.
    pub(super) fn describe_panes(&self) -> String {
        let on = |yes: bool| if yes { "on" } else { "off" };
        format!(
            "  panes: autobalance {}, fade {} amount {:.1}{} window {}, line {} {} {}, focus follows mouse {}, smooth resizing {}, anchor {}\n",
            on(self.config.autobalance_panes),
            self.config.fade_inactive.word(),
            fade_step(self.config.fade_amount),
            if self.fade_matters_for_panes() { "" } else { " (dimmed: nothing fades)" },
            on(self.config.fade_window_inactive),
            self.config.focus_border_color.word(),
            self.config.focus_border_strength.word(),
            self.config.focus_border_animation.word(),
            on(self.config.focus_follows_mouse),
            on(self.config.terminal.smooth_resize),
            self.config.terminal.grid_anchor.word(),
        ) + &format!(
            "  focus line: {}, opacity {}%\n",
            on(self.config.focus_border),
            (line_opacity_of(self.config.focus_border_opacity) * 100.0).round() as u32
        )
    }
}
