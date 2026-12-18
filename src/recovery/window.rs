//! The window of the offer (`recovery`): the one sentence that a place that failed says, with the reason under it and the buttons that mend it (`controls::StateBlock`), in the look of the window of
//! Cursio. It is the only thing that this process does: it ends with what the person chose (`Chosen::code`), and the start that made it goes on from there.

use super::choice::{Chosen, Facts};
use crate::controls::{Room, StateBlock, Way, Why};
use crate::theme::{self, Appearance, SchemeIn, Theme};
use crate::{backdrop, controls, harness};
use gpui_kit::{
    AppContext as _, Bounds, Context, IntoElement, ParentElement as _, Render, Styled as _, Window, WindowAppearance, WindowBounds, div, px, size,
};

/// How big the window opens: a card of a few lines and two buttons.
const WIDTH: f32 = 560.0;
const HEIGHT: f32 = 360.0;

/// What the view says and offers, from what the offer is about. The words are the window's own; the first button is always there, and the second only where a build was verified.
pub(crate) struct Words {
    pub(crate) title: String,
    pub(crate) why: String,
    pub(crate) hint: String,
    pub(crate) safe: &'static str,
    pub(crate) back: Option<&'static str>,
}

/// What the offer says for these facts.
pub(crate) fn words(facts: &Facts) -> Words {
    let why = match &facts.note {
        Some(note) => tr_f!("That did not work: {why}.", why = note.trim_end_matches('.')),
        None => tr!("A plugin, or the tabs that were put back, may be the cause. Nothing that you saved has been changed.").to_string(),
    };
    let hint = match &facts.back {
        Some(version) => tr_f!("Cursio {version} is kept on this computer and can read what you saved. Close this window to start as usual.", version = version),
        None => tr!("Close this window to start as usual.").to_string(),
    };
    Words {
        title: tr!("Cursio did not finish starting the last times").to_string(),
        why,
        hint,
        safe: tr!("Start without plugins or tabs"),
        back: facts.back.is_some().then(|| tr!("Go back to the earlier version")),
    }
}

struct Offer {
    facts: Facts,
    theme: Theme,
}

impl Render for Offer {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme;
        let said = words(&self.facts);
        let safe = Way::new("recovery-safe", said.safe, |_, _, _| std::process::exit(Chosen::Safe.code()));
        let mut block = StateBlock::failed(Room::Page, said.title, Why::plain(said.why), safe, &theme).hint(said.hint).named("recovery");
        if let Some(label) = said.back {
            block = block.also("recovery-back", label, |_, _, _| std::process::exit(Chosen::Back.code()));
        }
        div().size_full().bg(theme.ground).flex().items_center().justify_center().child(block)
    }
}

/// The window of the offer, until the person chooses. A close of the window is `Chosen::Start`; where the window cannot be made the process ends with that too, so that a person is never kept
/// out of Cursio by the card that was to help them.
pub(crate) fn run(facts: Facts) {
    let (config, _) = crate::app::loaded_config();
    let application = harness::application(false).with_assets(crate::assets::Assets);
    application.run(move |cx| {
        gpui_kit::init(cx);
        let system = match cx.window_appearance() {
            WindowAppearance::Dark | WindowAppearance::VibrantDark => Appearance::Dark,
            _ => Appearance::Light,
        };
        let scheme = config.theme.scheme_in(system, config.theme_pair());
        let look = Theme::from_scheme(scheme);
        let behind = backdrop::chosen(config.interface_style);
        theme::set_window_font(&config.ui_font, cx);
        theme::apply_component_theme(&look.on(behind.backdrop()), cx);
        controls::tune(cx);
        let bounds = Bounds::centered(None, size(px(WIDTH), px(HEIGHT)), cx);
        let mut options = crate::app::window_options(&config, WindowBounds::Windowed(bounds), None, true, true);
        // The system moves this window by its bar: the card has no bar of its own to move it by.
        options.app_owns_titlebar_drag = false;
        let opened = theme::open_window(options, cx, |window, cx| {
            #[cfg(target_os = "macos")]
            crate::macos::prepare_window(window, scheme.family, look.tint);
            #[cfg(windows)]
            backdrop::wear(window, behind, scheme.family == Appearance::Dark, look.tint);
            let _ = &window;
            cx.new(|_| Offer { facts, theme: look })
        });
        if let Err(error) = opened {
            eprintln!("cursio: the offer could not be shown: {error}");
            std::process::exit(Chosen::Start.code());
        }
        cx.on_window_closed(|_, _| std::process::exit(Chosen::Start.code())).detach();
        cx.activate(true);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_offer_says_what_may_be_the_cause_and_that_nothing_saved_was_changed() {
        let said = words(&Facts { failed: 2, back: None, note: None });
        assert!(said.why.contains("Nothing that you saved has been changed"), "{}", said.why);
        assert_eq!(said.back, None, "no way back without a build that was verified");
        assert!(said.hint.contains("Close this window to start as usual"), "{}", said.hint);
    }

    #[test]
    fn a_verified_build_is_a_second_button_and_is_named_with_its_version_in_the_line_under() {
        let said = words(&Facts { failed: 3, back: Some("0.1.0-alpha.12".into()), note: None });
        assert!(said.back.is_some());
        assert!(said.hint.contains("0.1.0-alpha.12"), "{}", said.hint);
        assert!(said.hint.contains("Close this window to start as usual"), "{}", said.hint);
    }

    #[test]
    fn what_the_last_choice_came_to_is_said_in_place_of_the_cause() {
        let said = words(&Facts { failed: 2, back: None, note: Some("the old Cursio could not be put back.".into()) });
        assert!(said.why.starts_with("That did not work: the old Cursio could not be put back"), "{}", said.why);
        assert!(!said.why.ends_with(".."), "{}", said.why);
    }
}
