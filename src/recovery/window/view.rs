//! The card of the offer drawn in a window of Cursio (`super::words` is what it says): the process of the offer does nothing else, and it ends with what the person chose (`Chosen::code`).

use super::words;
use crate::controls::{Room, StateBlock, Way, Why};
use crate::recovery::choice::{Chosen, Facts};
use crate::theme::{self, Appearance, SchemeIn, Theme};
use crate::{backdrop, controls, harness};
use gpui_kit::{
    AppContext as _, Bounds, Context, IntoElement, ParentElement as _, Render, Styled as _, Window, WindowAppearance, WindowBounds, div, px, size,
};

/// How big the window opens: a card of a few lines and two buttons.
const WIDTH: f32 = 560.0;
const HEIGHT: f32 = 360.0;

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
