//! The look of the window: which scheme it is in, the glass behind it, and the picker that tries schemes on.

use super::*;
use crate::theme::{self, schemes};
use gpui_kit::WindowBackgroundAppearance;

/// What the window knows of its look beyond the colours of `Workspace::theme`.
pub(super) struct Look {
    /// The scheme each family was last in, dark first: where the key that switches light and dark goes to.
    remembered: [&'static str; 2],
    /// While the picker is trying a scheme on: the one that was in use, which Escape puts back.
    before: Option<&'static str>,
    /// The setting `glass`. Whether a window can be glass at all is `theme::glass_supported`.
    pub(super) glass: bool,
    /// How long the last change of scheme took to put on the window.
    pub(super) took: Duration,
}

impl Look {
    pub(super) fn new(scheme: &Scheme, glass: bool) -> Look {
        let mut look = Look {
            remembered: [schemes::CURSIO_DARK, schemes::CURSIO_LIGHT],
            before: None,
            glass,
            took: Duration::ZERO,
        };
        look.remember(scheme);
        look
    }

    fn slot(family: Appearance) -> usize {
        match family {
            Appearance::Dark => 0,
            Appearance::Light => 1,
        }
    }

    /// What the picker was trying on is what is in use now: nothing is to be put back.
    pub(super) fn settle(&mut self) {
        self.before = None;
    }

    /// The scheme is kept: the next time its family is asked for, it is the one that comes.
    pub(super) fn remember(&mut self, scheme: &Scheme) {
        self.remembered[Self::slot(scheme.family)] = scheme.id;
    }

    /// The scheme a family goes to: the one it was last in, or Cursio's own.
    pub(super) fn scheme_of(&self, family: Appearance) -> &'static Scheme {
        schemes::find(self.remembered[Self::slot(family)]).unwrap_or_else(|| schemes::default_for(family))
    }

    /// Whether the glass is really on: it is asked for, and this build of Cursio can do it.
    pub(super) fn glassy(&self) -> bool {
        self.glass && theme::glass_supported()
    }

    /// A scheme as the window shows it, with the glass when that is on.
    pub(super) fn dress(&self, scheme: &Scheme) -> Theme {
        let theme = Theme::from_scheme(scheme);
        if self.glassy() { theme.glassy() } else { theme }
    }
}

impl Workspace {
    /// Puts the whole window in another scheme at once: the text of every pane, the conversations, the palette, the
    /// widgets of the library and the glass behind. Nothing is written, which is what lets the picker call it at
    /// every step: it moves colours and asks for one redraw.
    pub(super) fn set_scheme(&mut self, scheme: &Scheme, window: &mut Window, cx: &mut Context<Self>) {
        let began = Instant::now();
        self.theme = self.look.dress(scheme);
        let theme = self.theme;
        for pane in self.panes.values() {
            pane.view.update(cx, |view, cx| view.set_theme(theme, cx));
            if let Some(chat) = &pane.chat {
                chat.update(cx, |chat, cx| chat.set_theme(theme, cx));
            }
        }
        self.session.set_palette(&theme.term);
        if let Some(palette) = &self.palette {
            palette.update(cx, |palette, cx| palette.set_theme(theme, cx));
        }
        if let Some(field) = &self.files.search {
            field.update(cx, |field, cx| field.set_theme(theme, cx));
        }
        if let Some(field) = self.files.card.field() {
            field.update(cx, |field, cx| field.set_theme(theme, cx));
        }
        if let Some(field) = self.files.card.filter_field() {
            field.update(cx, |field, cx| field.set_theme(theme, cx));
        }
        self.task_dress(cx);
        theme::apply_component_theme(&theme, cx);
        crate::controls::tune(cx);
        #[cfg(target_os = "macos")]
        crate::macos::set_appearance(window, theme.appearance, theme.tint);
        #[cfg(not(target_os = "macos"))]
        let _ = window;
        cx.notify();
        self.look.took = began.elapsed();
    }

    /// A scheme was chosen: it is kept, and the other machines and the file follow.
    pub(super) fn keep_scheme(&mut self, id: &'static str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(scheme) = schemes::find(id) else {
            return;
        };
        self.look.settle();
        if self.theme.scheme != scheme.id {
            self.set_scheme(scheme, window, cx);
        }
        self.look.remember(scheme);
        self.appearance_chosen = true;
        self.touch(cx);
        // The file is written from where all the machines are known; each takes it up from there.
        cx.emit(WorkspaceEvent::Setting(Pick::Theme(ThemeChoice::from_word(scheme.id))));
    }

    /// Opens the picker of schemes, on the one in use.
    pub fn open_themes(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.palette.is_some() {
            self.close_palette(window, cx);
        }
        let entries = schemes::all().iter().map(Entry::scheme).collect();
        let (current, theme) = (self.look.before.unwrap_or(self.theme.scheme), self.theme);
        let palette = cx.new(|cx| Palette::themes(entries, current, theme, window, cx));
        self.show_palette(palette, window, cx);
    }

    /// The picker moved onto a scheme: the window shows it. Nothing is saved until it is chosen.
    pub(super) fn preview_scheme(&mut self, id: &'static str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(scheme) = schemes::find(id) else {
            return;
        };
        self.look.before.get_or_insert(self.theme.scheme);
        if self.theme.scheme != scheme.id {
            self.set_scheme(scheme, window, cx);
        }
    }

    /// The picker was left without a choice: the scheme that was in use comes back.
    pub(super) fn end_preview(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(before) = self.look.before.take() else {
            return;
        };
        if self.theme.scheme != before
            && let Some(scheme) = schemes::find(before)
        {
            self.set_scheme(scheme, window, cx);
        }
    }

    /// What is saved as the look: the scheme that is in use, and not one the picker is only trying.
    pub(super) fn kept_scheme(&self) -> &'static str {
        self.look.before.unwrap_or(self.theme.scheme)
    }

    /// The window lets the desktop show through, or stops. The setting is the same wherever it came from.
    pub fn set_glass(&mut self, on: bool, window: &mut Window, cx: &mut Context<Self>) {
        if self.look.glass == on {
            return;
        }
        self.look.glass = on;
        if theme::glass_supported() {
            window.set_background_appearance(if on {
                WindowBackgroundAppearance::Blurred
            } else {
                WindowBackgroundAppearance::Transparent
            });
        }
        let scheme = schemes::find(self.theme.scheme).unwrap_or_else(|| schemes::default_for(self.theme.appearance));
        self.set_scheme(scheme, window, cx);
    }

    /// The palette command: the other of the two, saved like the switch of the settings.
    pub(super) fn toggle_glass(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let on = !self.look.glass;
        self.set_glass(on, window, cx);
        cx.emit(WorkspaceEvent::Setting(Pick::Glass(on)));
    }

    /// What `describe` says of the look, for tests: the scheme, the colour programs are told is the background, the
    /// glass, what the last change of scheme cost, and how big and how dense the interface is.
    pub(super) fn look_report(&self) -> String {
        let bg = self.theme.term.bg;
        let how_big = format!("interface: {}%, {}\n", crate::scale::percent(), crate::scale::density().word());
        format!(
            "look: {} ({}), terminal background #{:02x}{:02x}{:02x}, glass {}, last change {} us\n",
            self.theme.scheme,
            self.theme.appearance.name(),
            bg.r,
            bg.g,
            bg.b,
            match (self.look.glass, theme::glass_supported()) {
                (true, true) => "on",
                (true, false) => "asked for, which this build cannot show",
                (false, _) => "off",
            },
            self.look.took.as_micros(),
        ) + &how_big
    }
}
