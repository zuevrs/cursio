//! The rows of the Terminal page that are about the panes of a tab (`build107_rex_p1a_panes_focus_and_fade`): how they share the room (t1), how the ones that
//! are not in front look (t2), the line round the one that is (t3) and what gives a pane the keyboard (t4). The page and its search read the same words, as the
//! cursor's and the scrolling's rows do (`terminal_page.rs`).

use super::*;
use crate::config::{FADE_STEPS, FADE_WORDS, FadeInactive, FocusBorderAnimation, FocusBorderColor, FocusBorderStrength, PutAwayAt, fade_step, line_opacity_of, line_opacity_step};

/// What the row of autobalance says under its title, and the words a search for it goes by.
pub(super) const AUTOBALANCE: (&str, &str) = (
    tr_const!("Evens out a tab's panes when one opens or closes; a divider you dragged stays put"),
    "autobalance auto balance equalize even same size equal split pane panes resize open close new automatic share width height divider drag",
);

/// The row of the fade of the panes that do not have the keyboard: what part of a pane fades, how much, and whether every pane fades while the window is behind another. What it says under its
/// title and the words a search for it goes by: the amount and the window's switch are controls of this row, so the search finds the row by their words too.
pub(super) const FADE: (&str, &str) = (
    tr_const!("Dims panes without the keyboard: Surface is frame and head, Content is what is inside"),
    "fade inactive panes dim dimmed dull surface content both frame head background text screen terminal thread unfocused focus front back less clear not \
     amount strength light medium strong opacity how much window behind other app away all",
);

/// What the amount of the fade and the switch of the window's fade say when their words are rested on.
pub(super) const FADE_AMOUNT: &str = tr_const!("How much of a faded pane is taken away");
pub(super) const FADE_WINDOW: &str = tr_const!("Draws every pane less clear while another window or app is in front");

/// The row `Put-away windows` (`put_away_at`, b4149): which corner of the panes the strip of the floating windows that are put away stands in, what it says under its title and the words a search for it goes by.
pub(super) const PUT_AWAY: (&str, &str) = (
    tr_const!("The strip of the windows that are put away stands at this corner"),
    "put away windows floating minimized minimised hidden strip capsules chips taskbar corner bottom top left right panes where",
);

/// The row of the line round the pane that has the keyboard: what it says under its title and the words a search for it goes by. The colour is the row's own control (the theme's three and the six
/// hues of the palette, and `Off` before them); the thickness, the opacity and the movement are the controls that stand beside it while the line is on, so the search finds the row by their words too.
pub(super) const BORDER_ON_ABOUT: &str = tr_const!("Draws a line round the pane that has the keyboard; off, every pane looks alike");
pub(super) const BORDER_ON_WORDS: &str = "focus border highlight active pane edge edges outline line on off show hide switch keyboard front colour color accent text default theme palette red green \
     yellow blue magenta cyan hue round thickness strength width thin normal strong thick opacity transparency transparent faint fainter alpha percent animate animation motion fade glide slide \
     move none reduce motion system settings accessibility";

/// What the words of the line's thickness and opacity say when they are rested on.
pub(super) const BORDER_OPACITY_ABOUT: &str = tr_const!("How much of its color the line is drawn with, from 10% to 100%");
pub(super) const BORDER_STRENGTH: &str = tr_const!("How thick that line is: one, two or three points");

/// The last words are Rex's "Animations are disabled by the Reduce Motion option in System Settings": the line is at the new pane at once wherever
/// the window moves less (`focus_border.rs`, `widgets::moves`), and a person who chose Fade or Glide and sees nothing move is told why.
pub(super) const BORDER_ANIMATION: &str = tr_const!("Fade crosses over, Glide slides, None jumps; so does Reduce motion in System Settings");

/// What the row `Highlight movement` says under its title, as the system that the window runs on says it: the last words are the system's own switch for less motion, which a
/// Mac keeps in System Settings under Reduce motion and Windows does not call that. The row and the search's copy of it read it from here.
pub(super) fn border_animation_about() -> &'static str {
    border_animation_about_as(super::mac_only::windows_here())
}

/// `border_animation_about` for a system that is Windows (`windows`) or is not: the system is a parameter so that one test says both.
pub(super) fn border_animation_about_as(windows: bool) -> &'static str {
    if windows {
        tr!("Fade crosses over, Glide slides, None jumps; so does the system's less-motion setting")
    } else {
        tr!(BORDER_ANIMATION)
    }
}

/// What the row `Buttons at rest` says under its title (`pane_buttons_at_rest`, b3452), one sentence with no full stop as the rows beside it have, and what the search matches it
/// against: the page's row and the search's table share them. What it says is what ON does, since off is how the window always was.
pub(super) const PANE_BUTTONS_REST_ABOUT: &str = tr_const!("On keeps them in sight, faint, until the pointer comes");
pub(super) const PANE_BUTTONS_REST_WORDS: &str = "pane head header buttons tools rest faint dim visible always show hover clear split zoom close menu icons opacity";

/// The row of focus that follows the pointer.
pub(super) const FOCUS_MOUSE: (&str, &str) = (
    tr_const!("A pane gets the keyboard when the pointer moves over it, without a click"),
    "focus follows mouse pointer hover cursor over pane keyboard click without sloppy focus move",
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
        // Each step says its word from the table and is pressed by the name it always had (`fade-amount-light`).
        let steps: Vec<(&'static str, &'static str, f32)> = FADE_STEPS.iter().zip(FADE_WORDS).map(|((name, amount), word)| (word, *name, *amount)).collect();
        let amount = self.segments_said_as("fade-amount", &steps, fade_step(self.config.fade_amount), Pick::FadeAmount, cx);
        let window = self.switch("fade-window-inactive", self.config.fade_window_inactive, Pick::FadeWindowInactive, cx);
        // ONE row for the fade: what fades, how much (not while nothing fades, `hung.rs`), and whether every pane fades while the window is behind another.
        let fading = self.control_lines(vec![
            [Some(fade.into_any_element()), hung::something_fades(&self.config).then(|| self.captioned(tr!("Amount"), Some(tr!(FADE_AMOUNT)), amount))].into_iter().flatten().collect(),
            vec![self.captioned(tr!("In background"), Some(tr!(FADE_WINDOW)), window)],
        ]);
        // ONE row for the line round the pane in front. Its first control is a list of what the line is drawn in, with `Off` before the nine colours (`Pick::FocusLine`: off writes `focus_border`
        // alone, so the colour that was chosen is there when the line is turned on again); the thickness, the opacity and the movement are not drawn while the line is off (`hung::line_is_drawn`).
        let line_on = self.config.focus_border;
        let line_looks: Vec<(&'static str, Option<FocusBorderColor>)> =
            std::iter::once((tr_const!("Off"), None)).chain(FocusBorderColor::ALL.map(|colour| (colour.label(), Some(colour)))).collect();
        let colour = self.segments_said("focus-border-colour", &line_looks, line_on.then_some(self.config.focus_border_color), Pick::FocusLine, cx);
        merged::stands_for_switch("focus-border", Pick::FocusBorder(true), Pick::FocusBorder(false), line_on);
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
        let strength = self.segments_said(
            "focus-border-strength",
            &FocusBorderStrength::ALL.map(|strength| (strength.label(), strength)),
            self.config.focus_border_strength,
            Pick::FocusBorderStrength,
            cx,
        );
        let animation = self.segments_said(
            "focus-border-animation",
            &FocusBorderAnimation::ALL.map(|animation| (animation.label(), animation)),
            self.config.focus_border_animation,
            Pick::FocusBorderAnimation,
            cx,
        );
        // One control to a line, so that the row has the same shape in every language (a Russian word is wider than an English one) and its title stays at the left of the stack. While the line is off the list is
        // the row's only control and stands alone at the right edge, as the control of any row does: a word `Color` before a list that says `Off` would name a colour that is not there.
        let highlight = if line_on {
            self.control_stack(vec![
                vec![self.stacked(tr!("Color"), None, colour)],
                vec![self.stacked(tr!("Thickness"), Some(tr!(BORDER_STRENGTH)), strength)],
                vec![self.stacked(tr!("Opacity"), Some(tr!(BORDER_OPACITY_ABOUT)), opacity)],
                vec![self.stacked(tr!("Movement"), Some(border_animation_about()), animation)],
            ])
        } else {
            self.control_lines(vec![vec![colour.into_any_element()]])
        };
        let rest = self.switch("pane-buttons-at-rest", self.config.pane_buttons_at_rest, Pick::PaneButtonsAtRest, cx);
        let follows = self.switch("focus-follows-mouse", self.config.focus_follows_mouse, Pick::FocusFollowsMouse, cx);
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
            self.row(tr!("Buttons at rest"), tr!(PANE_BUTTONS_REST_ABOUT), PANE_BUTTONS_REST_WORDS, rest),
            self.row_tall(tr!("Fade inactive panes"), tr!(FADE.0), FADE.1, fading),
            // Where the strip of the floating windows that are put away stands (`put_away_at`, b4149): the last row of the card, so that nothing above it moves.
            self.row(tr!("Put-away windows"), tr!(PUT_AWAY.0), PUT_AWAY.1, put_away),
            Item::Heading(tr!("Active pane")),
            self.row_tall(tr!("Highlight active pane"), tr!(BORDER_ON_ABOUT), BORDER_ON_WORDS, highlight),
            self.row(tr!("Focus follows mouse"), tr!(FOCUS_MOUSE.0), FOCUS_MOUSE.1, follows),
        ]
    }

    /// What the rows of the panes say, for tests and scripts: what is chosen.
    pub(super) fn describe_panes(&self) -> String {
        let on = |yes: bool| if yes { "on" } else { "off" };
        format!(
            "  panes: autobalance {}, fade {} amount {:.1} window {}, line {} {} {}, focus follows mouse {}\n",
            on(self.config.autobalance_panes),
            self.config.fade_inactive.word(),
            fade_step(self.config.fade_amount),
            on(self.config.fade_window_inactive),
            self.config.focus_border_color.word(),
            self.config.focus_border_strength.word(),
            self.config.focus_border_animation.word(),
            on(self.config.focus_follows_mouse),
        ) + &format!(
            "  focus line: {}, opacity {}%\n",
            on(self.config.focus_border),
            (line_opacity_of(self.config.focus_border_opacity) * 100.0).round() as u32
        )
    }
}
