//! The look of the window: which scheme it is in, the glass behind it, and the picker that tries schemes on.

use super::*;
use crate::backdrop::Backdrop;
use crate::config::InterfaceStyle;
use crate::theme::{self, SchemeIn, SchemeOf, schemes};
use gpui_kit::WindowBackgroundAppearance;

/// What the window knows of its look beyond the colours of `Workspace::theme`.
pub(super) struct Look {
    /// The scheme each family was last in, dark first: where the key that switches light and dark goes to.
    remembered: [&'static str; 2],
    /// While the picker is trying a scheme on: the one that was in use, which Escape puts back.
    before: Option<&'static str>,
    /// While the editor of a scheme is trying colours on: those colours. They are in no list of looks, so a window that is dressed again by the id it wears would find
    /// nothing under it and fall back to Cursio's own look (`Workspace::worn_scheme`). Set only together with `before`, and gone with it.
    tried: Option<Scheme>,
    /// While the window tries colours on, picker or editor: the library's one theme is kept for it (`theme::hold_library`). Set with `before` and gone with it, and with the window.
    library: Option<theme::LibraryHold>,
    /// While the look that is tried is one that the settings point at (`Workspace::try_choice`): the settings window is dressed in it as well, so the library may be in its colours for both.
    /// What the picker or the editor tries on is shown in this window alone. Set with `before` and gone with it.
    in_settings: bool,
    /// Whether the window is asked to be Glass: the setting `interface_style` (and `glass`, which is kept equal to it). Whether a window can
    /// be glass at all is `theme::glass_supported`, and whether it is, with the system's Reduce transparency, `glassy`.
    pub(super) glass: bool,
    /// The settings `terminal.extended_palette`, `extended_palette_dark` and `extended_palette_light` as `TerminalConfig::extended_palette_for` says them (build118 t3, b3499): whether
    /// the terminals' colours 16 to 255 are made from the scheme the window wears, for a scheme of the dark family (first) and of the light one (second).
    extended_palette: [bool; 2],
    /// The setting `terminal.display_p3`: on, the window's colours are shown in the screen's own gamut (Display P3 on a Mac), as they always were; off, the Mac is told to match
    /// them as sRGB (`macos::set_display_p3`). It is no colour of the `Theme`: it is how the window's pixels are matched to the screen.
    pub(super) display_p3: bool,
    /// The setting `text_contrast`: how far the words of the window stand from what is behind them (`Theme::with_text_contrast`; b2025).
    pub(super) text_contrast: crate::config::TextContrast,
    /// The setting `tint_with_theme`: whether the colours of the look go on the surfaces of the window itself, or those stay Cursio's own under the panes
    /// that wear the look (`Theme::with_neutral_chrome`; b3480).
    pub(super) tint_with_theme: bool,
    /// The setting `diff_colours`: the colours that a change is drawn in (`Theme::with_diff_colours`).
    pub(super) diff_colours: crate::config::DiffColours,
    /// The setting `glass_amount`: how much of the desktop shows through the Glass, in steps from the glass as it is (`Strength::moved`). It is read only while the window is glass.
    pub(super) glass_amount: crate::config::GlassAmount,
    /// How long the last change of scheme took to put on the window.
    pub(super) took: Duration,
    /// The list of looks as the window last looked at it (when it was made, and at each `relook`): a look that this has and the list has not
    /// now is one whose file was taken away, and its name is what the window says it by, since the list no longer has it.
    pub(super) known: &'static [Scheme],
}

impl Look {
    pub(super) fn new(scheme: &Scheme, glass: bool) -> Look {
        let mut look = Look {
            remembered: [schemes::CURSIO_DARK, schemes::CURSIO_LIGHT],
            before: None,
            tried: None,
            library: None,
            in_settings: false,
            glass,
            extended_palette: [false, false],
            display_p3: true,
            text_contrast: crate::config::TextContrast::Normal,
            tint_with_theme: true,
            diff_colours: crate::config::DiffColours::Standard,
            glass_amount: crate::config::GlassAmount::default(),
            took: Duration::ZERO,
            known: schemes::all(),
        };
        look.remember(scheme);
        look
    }

    /// The setting `extended_palette` for each family of looks as a window is made (`dark` and `light` are what `extended_palette_for` says): it is dressed in them from its first frame.
    pub(super) fn with_extended_palettes(mut self, dark: bool, light: bool) -> Look {
        self.extended_palette = [dark, light];
        self
    }

    /// Whether the terminals' colours 16 to 255 are made from the look for a scheme of this family.
    pub(super) fn extended_in(&self, family: Appearance) -> bool {
        self.extended_palette[Self::slot(family)]
    }

    /// The setting `display_p3` as a window is made. The window's layer is told in `app.rs` as the window opens, so this only keeps what that said.
    pub(super) fn with_display_p3(mut self, on: bool) -> Look {
        self.display_p3 = on;
        self
    }

    /// The setting `text_contrast` as a window is made: it is dressed in it from its first frame.
    pub(super) fn with_text_contrast(mut self, contrast: crate::config::TextContrast) -> Look {
        self.text_contrast = contrast;
        self
    }

    /// The setting `tint_with_theme` as a window is made: it is dressed in it from its first frame.
    pub(super) fn with_tint_with_theme(mut self, on: bool) -> Look {
        self.tint_with_theme = on;
        self
    }

    /// The setting `diff_colours` as a window is made: it is dressed in it from its first frame.
    pub(super) fn with_diff_colours(mut self, choice: crate::config::DiffColours) -> Look {
        self.diff_colours = choice;
        self
    }

    /// The setting `glass_amount` as a window is made: it is dressed in it from its first frame.
    pub(super) fn with_glass_amount(mut self, amount: crate::config::GlassAmount) -> Look {
        self.glass_amount = amount;
        self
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
        self.tried = None;
        self.library = None;
        self.in_settings = false;
    }

    /// Whether the picker is trying a scheme on now: the window wears what is only tried, and Escape puts the first back.
    pub(super) fn trying_on(&self) -> bool {
        self.before.is_some()
    }

    /// The scheme the picker began with, while it tries others on: where a row that is no look sends the window back to.
    pub(super) fn before_scheme(&self) -> Option<&'static Scheme> {
        self.before.and_then(schemes::find)
    }

    /// The id of the scheme the picker began with, while it tries others on, whether or not the list still has it.
    pub(super) fn began_with(&self) -> Option<&'static str> {
        self.before
    }

    /// The picker is about to wear a scheme while the window wears `worn`: that one is kept, the first time only, so that moving
    /// over any number of schemes still has one place to go back to.
    pub(super) fn try_on(&mut self, worn: &'static str) {
        self.before.get_or_insert(worn);
    }

    /// The editor of a scheme is about to wear `colours` while the window wears `worn`: the way back is kept as `try_on` keeps it, and so are the colours, which no list of
    /// looks has, for a window that is dressed again while they are on it.
    pub(super) fn try_colours_on(&mut self, worn: &'static str, colours: &Scheme) {
        self.try_on(worn);
        self.in_settings = false;
        self.tried = Some(*colours);
    }

    /// The window is about to wear what it only tries on, as the picker or the editor asks: the library's one theme is kept for it until it stops (`settle`, `put_back`), whatever
    /// another window is dressed in meanwhile. `worn` is what the window wears as it takes the library up, for the day another window that tries colours on lets go of it. It is told once, at
    /// the first take-up: the looks that the picker moves on to afterwards are not what the window goes back to, and where they are painted on the library `set_scheme` tells it.
    pub(super) fn hold_library(&mut self, window: gpui_kit::EntityId, worn: &Theme, cx: &mut gpui_kit::App) {
        let first = self.library.is_none();
        self.library = Some(theme::hold_library(window, cx));
        if first {
            theme::library_wears(window, worn, cx);
        }
    }

    /// The colours that the editor is trying on, when the window wears them (`worn` is the id of what it wears): the id is asked, so that colours that were tried and have
    /// been put over since by another look are never taken for the look that is on the window.
    pub(super) fn colours_worn(&self, worn: &str) -> Option<Scheme> {
        self.tried.filter(|tried| tried.id == worn)
    }

    /// The picker was left without a choice (`worn` is what the window wears now): the scheme it began with, when the window is
    /// in another one. Nothing when none was tried on, or when the window is back in the first one.
    pub(super) fn put_back(&mut self, worn: &str) -> Option<&'static Scheme> {
        let before = self.before.take()?;
        self.tried = None;
        self.library = None;
        self.in_settings = false;
        if worn == before { None } else { schemes::find(before) }
    }

    /// The scheme that is the window's own, and so what is saved: the one the picker began with while it tries others on, else
    /// the one worn.
    pub(super) fn kept(&self, worn: &'static str) -> &'static str {
        self.before.unwrap_or(worn)
    }

    /// The family of the scheme that is the window's own (`kept`): the one the picker or the editor began with while it only tries others on, else the family `worn` says, which is
    /// that of what the window wears. A scheme that the list no longer has says nothing of its family, and what is worn stands in for it.
    pub(super) fn kept_family(&self, worn: Appearance) -> Appearance {
        self.before.and_then(schemes::find).map_or(worn, |scheme| scheme.family)
    }

    /// The scheme is kept: the next time its family is asked for, it is the one that comes.
    pub(super) fn remember(&mut self, scheme: &Scheme) {
        self.remembered[Self::slot(scheme.family)] = scheme.id;
    }

    /// The scheme a family goes to: the one it was last in, or Cursio's own.
    pub(super) fn scheme_of(&self, family: Appearance) -> &'static Scheme {
        schemes::find(self.remembered[Self::slot(family)]).unwrap_or_else(|| schemes::default_for(family))
    }

    /// Whether the glass is really on: it is asked for, this build of Cursio can do it, and the system has not asked for Reduce
    /// transparency (`access::glass_on`).
    pub(super) fn glassy(&self) -> bool {
        crate::access::glass_on(self.glass)
    }

    /// How much the glass lets through when the window is glass: the one that ships moved by the amount of the setting (`glass_amount`), and at `0` that glass itself. What the window is asked
    /// for, whether or not it can wear it (`glassy`): a window that cannot keeps the amount for when it can.
    pub(super) fn strength(&self) -> crate::glass_style::Strength {
        crate::glass_style::strength().moved(self.glass_amount.0)
    }

    /// The interface style the window is asked to wear: what the setting says, which is not always what is shown (`glassy`).
    pub(super) fn style(&self) -> InterfaceStyle {
        InterfaceStyle::of_glass(self.glass)
    }

    /// A scheme as the window shows it, with the glass when that is on and the terminal's colours 16 to 255 made from the scheme when that is on.
    /// This is the one place a window's `Theme` is made, so the table is made here, once for a theme, and never in a frame.
    pub(super) fn dress(&self, scheme: &Scheme) -> Theme {
        let mut theme = Theme::from_scheme(scheme);
        // Before the glass, which is made from the surfaces the window has, and before the words, which are held to them.
        if !self.tint_with_theme {
            theme = theme.with_neutral_chrome();
        }
        if self.extended_in(scheme.family) {
            theme.term = theme.term.with_extended();
        }
        let theme = if self.glassy() { theme.glassy_with(self.strength()) } else { theme };
        // The words of the window at the contrast the setting asks come last, on the finished theme, so that `normal` is the look as it always was. The colours of a change come after
        // them, since the fill that `high_contrast` lays under a changed line is held to the words that the window then has.
        theme.on(self.backdrop()).with_text_contrast(self.text_contrast).with_diff_colours(self.diff_colours)
    }

    /// What the system draws behind the window now, on Windows: the plan for the style asked for, this build of Windows and what the system says of see-through windows
    /// (`backdrop::chosen`). Solid on every other system.
    pub(super) fn backdrop(&self) -> Backdrop {
        crate::backdrop::chosen(self.style()).backdrop()
    }
}

impl Workspace {
    /// Puts the whole window in another scheme at once: the text of every pane, the conversations, the palette, the
    /// widgets of the library and the glass behind. Nothing is written, which is what lets the picker call it at
    /// every step: it moves colours and asks for one redraw.
    pub(super) fn set_scheme(&mut self, scheme: &Scheme, window: &mut Window, cx: &mut Context<Self>) {
        let began = Instant::now();
        let before = self.theme;
        self.theme = self.look.dress(scheme);
        let theme = self.theme;
        #[cfg(feature = "offscreen")]
        crate::glass_style::note_window(&theme);
        if before != theme {
            self.put_menus_away(window, cx);
        }
        for pane in self.panes.values() {
            pane.view.update(cx, |view, cx| view.set_theme(theme, cx));
            pane.tsp.update(cx, |tsp, cx| tsp.set_theme(theme, cx));
            if let Some(chat) = &pane.chat {
                chat.update(cx, |chat, cx| chat.set_theme(theme, cx));
            }
            if let Some(door) = &pane.omp_sheet {
                door.set_theme(theme, cx);
            }
        }
        self.session.set_palette(&theme.term);
        if let Some(palette) = &self.palette {
            palette.update(cx, |palette, cx| palette.set_theme(theme, cx));
        }
        if let Some(viewer) = &self.viewer {
            viewer.update(cx, |viewer, cx| viewer.set_theme(theme, cx));
        }
        if let Some(gallery) = &self.picture_gallery {
            gallery.update(cx, |gallery, cx| gallery.set_theme(theme, cx));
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
        self.ship_dress(cx);
        self.plugin_dress(cx);
        self.fields_dress(theme, cx);
        // The library has one theme for the whole process, and the menus, the selection of a field and the warnings of every window are drawn with it. Colours that are only tried (the picker, the
        // settings, the sheet) go into it while no other window that has a look of its own is open (`library_is_shared_with_another_look`), and never while one is: that window would wear what was
        // not kept. A window that is dressed again while another one tries colours on leaves it as it is (`hold_library`); what is kept is put in it by `keep_scheme`. A window that is made after
        // colours were tried puts the look that is kept back in it (`library_back_to_saved`).
        let kept_out = self.look.trying_on() && self.library_is_shared_with_another_look(cx);
        if !kept_out {
            theme::library_wears(cx.entity_id(), &theme, cx);
            if theme::library_is_open_to(cx.entity_id(), cx) {
                paint_library(&theme, cx);
            }
        }
        #[cfg(target_os = "macos")]
        crate::macos::set_appearance(window, theme.appearance, theme.tint);
        // Windows: the material and the tone that the system draws behind the window go with the look (Mica is light or dark by the window's own word, which is not the system's).
        #[cfg(windows)]
        crate::backdrop::wear(window, crate::backdrop::chosen(self.look.style()), theme.appearance == Appearance::Dark, theme.tint);
        #[cfg(not(any(target_os = "macos", windows)))]
        let _ = window;
        cx.notify();
        self.look.took = began.elapsed();
    }

    /// The menus that are open are put away when the colours change (b329): each row of one was made with a copy of the colours of the scheme
    /// it was opened in, and a menu kept across the change would be the old scheme's rows on the new scheme's panes. Each is closed as a
    /// click away closes it, and gives the keyboard back; the lists that the views keep (a block's, a message's, a select's) are told in
    /// their own `set_theme`. A scheme that is only tried by the picker closes them too: the picker is the palette, and no menu is open
    /// under it.
    fn put_menus_away(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.close_pane_menu(window, cx);
        self.close_files_menu(window, cx);
        self.close_tab_menu(window, cx);
        self.close_session_menu(window, cx);
    }

    /// The fields that something keeps while it is open are told of the new scheme: the name of a tab (in the strip, in the menu of marks and
    /// in the Sessions card), the name of a new file, the title of a pull request, the query that picks a branch, the words of the find in a
    /// change that is looked at, and the address of the browser.
    /// Each was made in the scheme of its moment and told of nothing, so a window that went from light to dark with one of them open drew its ink
    /// in the old scheme (b304).
    fn fields_dress(&self, theme: Theme, cx: &mut Context<Self>) {
        let ship = &self.files.card.ship;
        let naming = self.files.card.naming_field_here();
        let fields = self
            .renaming
            .iter()
            .map(|renaming| &renaming.field)
            .chain(self.mark_menu.iter().map(|menu| &menu.name))
            .chain(naming.iter())
            .chain(self.files.card.new_entry.iter().map(|entry| &entry.field))
            .chain(ship.sheet.iter().map(|sheet| &sheet.title))
            .chain(ship.branch_menu.iter().map(|menu| &menu.query))
            .chain(self.files.card.peek.iter().filter_map(|peek| peek.find_field()))
            .chain(self.sidebar.foot.iter());
        for field in fields {
            field.update(cx, |field, cx| field.set_theme(theme, cx));
        }
        self.browser_dress(theme, cx);
    }

    /// A scheme was chosen: it is kept, and the other machines and the file follow.
    pub(crate) fn keep_scheme(&mut self, id: &'static str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(scheme) = schemes::find(id) else {
            self.say_no_look(id, cx);
            return;
        };
        self.wear_kept_look(scheme, window, cx);
        self.look.remember(scheme);
        self.appearance_chosen = true;
        self.touch(cx);
        // The file is written from where all the machines are known; each takes it up from there.
        cx.emit(WorkspaceEvent::Setting(Pick::Theme(ThemeChoice::from_word(scheme.id))));
    }

    /// Whether another window that has a look of its own draws its menus, fields and warnings with the library that this window would paint what it tries on in: the window of an agent that is
    /// out, or the settings window, which is dressed in the look this window keeps. Where what is tried is a look that the settings point at, the settings window wears it as well and is no such window.
    fn library_is_shared_with_another_look(&self, cx: &gpui_kit::App) -> bool {
        super::agent_window::any_open(cx) || (!self.look.in_settings && crate::shell::settings_window::open_handle(cx).is_some())
    }

    /// The window keeps `scheme` as its look: what it only tried on is let go of, and it is dressed in `scheme` unless it wears that look already. That is told by what the look is now and
    /// not by its id: a file saved while the picker was on it has other colours under the id the window wears. A window that wears it already is the usual case (what is kept is what the picker
    /// or the sheet was on), and where that was kept out of the library while another window with a look of its own was open (`set_scheme`), the library is put in the look now: the first
    /// time it moves for it.
    pub(super) fn wear_kept_look(&mut self, scheme: &Scheme, window: &mut Window, cx: &mut Context<Self>) {
        let was_trying = self.look.trying_on();
        self.look.settle();
        if self.look.dress(scheme) != self.theme {
            self.set_scheme(scheme, window, cx);
        } else if was_trying && theme::library_is_open_to(cx.entity_id(), cx) {
            paint_library(&self.theme, cx);
        }
    }

    /// A row of the picker that is no look to keep was chosen: what is wrong with it is said, and nothing is changed.
    fn say_no_look(&mut self, id: &'static str, cx: &mut Context<Self>) {
        // The row of a file that has a mistake and no look from before is no look to keep: what is wrong in it is said again.
        if let Some(mistake) = theme::custom::mistake_of(id) {
            self.say_here_error(tr_f!("{}.toml: {}", mistake.stem, mistake.text), cx);
        } else if let Some(gone) = self.look.known.iter().find(|known| known.id == id) {
            // A row that was chosen in the moment between the file going and the picker being told: nothing is changed, and it is said why.
            self.say_here(format!("{}.", gone_words(&[gone])), true, cx);
        }
    }

    /// A look was picked for one side of the pair, in `Change light theme...` or `Change dark theme...` (b3360): that side of the file is written, as the
    /// row of the side in Settings writes it (Cursio's own look of the side is no word at all), and nothing more is: the look of this window is its own and
    /// is not put on here, whatever the system is in. A window that follows the system and is on that side wears the look when the file is taken up
    /// (`follow_system`); where it will not change, that is said, so that the pick is not taken for one that did nothing.
    pub(crate) fn keep_pair_side(&mut self, side: Appearance, id: &'static str, cx: &mut Context<Self>) {
        let Some(scheme) = schemes::find(id) else {
            self.say_no_look(id, cx);
            return;
        };
        let choice = if scheme.id == schemes::default_for(side).id {
            ThemeChoice::Auto
        } else {
            match ThemeChoice::from_word(scheme.id) {
                // A look that the list of words does not know is said by its id, as Settings says it.
                ThemeChoice::Auto => ThemeChoice::Scheme(scheme.id),
                word => word,
            }
        };
        let light = side == Appearance::Light;
        let follows = self.follows_the_system();
        let said = match (follows, light) {
            // On the side that the window is on now, it changes: that is the word.
            (true, _) if side == system_appearance(cx) => None,
            (true, true) => Some(tr_f!("{look} is kept for when the system is light.", look = scheme.name)),
            (true, false) => Some(tr_f!("{look} is kept for when the system is dark.", look = scheme.name)),
            (false, true) => Some(tr_f!("{look} is kept for when the system is light. This window does not follow the system, so it stays as it is.", look = scheme.name)),
            (false, false) => Some(tr_f!("{look} is kept for when the system is dark. This window does not follow the system, so it stays as it is.", look = scheme.name)),
        };
        if let Some(said) = said {
            self.say_here(said, false, cx);
        }
        // The file is written from where all the machines are known; each takes it up from there, and the window that follows the system wears it.
        cx.emit(WorkspaceEvent::Setting(if light { Pick::ThemeLight(choice) } else { Pick::ThemeDark(choice) }));
    }

    /// Opens the picker of schemes, on the one in use.
    pub fn open_themes(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.palette.is_some() {
            self.close_palette(window, cx);
        }
        let entries = theme_rows();
        let (current, theme) = (self.kept_scheme(), self.theme);
        let palette = cx.new(|cx| Palette::themes(entries, current, theme, window, cx));
        self.show_palette(palette, window, cx);
    }

    /// Opens the picker of looks for one side of the pair (`Change light theme...`, `Change dark theme...`), on the look that side has now. What is chosen
    /// in it is that side's (`keep_pair_side`); moving over the rows shows the look in this window as it does in the picker of the window's own look, and
    /// leaving without a choice puts the window back.
    pub fn open_themes_for(&mut self, side: Appearance, window: &mut Window, cx: &mut Context<Self>) {
        if self.palette.is_some() {
            self.close_palette(window, cx);
        }
        let entries = theme_rows();
        let (current, theme) = (self.config.theme_pair().scheme(side).id, self.theme);
        let palette = cx.new(|cx| Palette::themes_for(entries, current, side, theme, window, cx));
        self.show_palette(palette, window, cx);
    }

    /// The picker moved onto a scheme (with the keys, by typing, or by pointing at it): the window shows it. Nothing is saved
    /// until it is chosen, and the scheme that was in use is kept for Escape.
    pub(super) fn preview_scheme(&mut self, id: &'static str, window: &mut Window, cx: &mut Context<Self>) {
        self.preview_look(id, false, window, cx);
    }

    /// `preview_scheme`, for a look that the picker (`in_settings` false) or the settings (true, `try_choice`) moved onto: the settings window wears what they point at, and what the picker
    /// moves onto is shown in this window alone (`library_is_shared_with_another_look`).
    fn preview_look(&mut self, id: &'static str, in_settings: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(scheme) = schemes::find(id) else {
            // A row of a file that has a mistake has no look to show: the window shows the one that was in use, as it does for a search that
            // matches no look.
            if let Some(before) = self.look.before_scheme()
                && self.theme.scheme != before.id
            {
                self.set_scheme(before, window, cx);
            }
            return;
        };
        self.look.try_on(self.theme.scheme);
        self.look.in_settings = in_settings;
        self.look.hold_library(cx.entity_id(), &self.theme, cx);
        if self.theme.scheme != scheme.id {
            self.set_scheme(scheme, window, cx);
        }
    }

    /// The picker was left without a choice: the scheme that was in use comes back. Where that look is gone (its file was taken away while the
    /// picker was open) the window goes where it goes when the look it wears is taken away (`relook`): Cursio's own look of the system's family,
    /// and not the one that was only being tried on, which nobody chose.
    pub(super) fn end_preview(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let began = self.look.began_with();
        let back = self.look.put_back(self.theme.scheme);
        self.return_library(cx);
        if let Some(scheme) = back {
            self.set_scheme(scheme, window, cx);
        } else if began.is_some_and(|began| began != self.theme.scheme && schemes::find(began).is_none()) {
            self.set_scheme(schemes::default_for(system_appearance(cx)), window, cx);
        } else if let Some(scheme) = began.and_then(schemes::find).filter(|scheme| self.look.dress(*scheme) != self.theme) {
            // The picker ends on the look it began with, whose file was saved while it was tried on (`relook` leaves a window that tries a look on as it is, and dresses the others):
            // the window wears the look as the list says it now, and so does the library, which the window that was dressed meanwhile was not let paint.
            self.set_scheme(scheme, window, cx);
        }
    }

    /// This window let go of the library (the picker was put away, the editor closed): a window that is still trying colours on has the library back in its colours, which
    /// the colours that this one tried were painted over while it held the library above that one. Nothing is painted where no other window tries colours on, for the window
    /// that let go is dressed in what it goes back to next, which paints the library for it.
    pub(super) fn return_library(&mut self, cx: &mut Context<Self>) {
        if let Some(colours) = theme::library_released(cx.entity_id(), cx) {
            paint_library(&colours, cx);
        }
    }

    /// The settings are pointed at a look of the rows of the theme: the window wears it for as long as the pointer or the keys stay there, as it wears a look
    /// that the picker moves onto, and `untry_choice` puts back what it wore. `choice` is read as the setting is, so Auto is the look of the side the system
    /// is on. Nothing is saved: a pick of the look in the settings is `choose_theme`, which keeps what is worn.
    pub fn try_choice(&mut self, choice: ThemeChoice, window: &mut Window, cx: &mut Context<Self>) {
        let scheme = choice.scheme_in(system_appearance(cx), self.config.theme_pair());
        self.preview_look(scheme.id, true, window, cx);
    }

    /// The settings are not pointed at any look now: the look the window wore before one was tried on is back. Nothing happens where none was tried.
    pub fn untry_choice(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.end_preview(window, cx);
    }

    /// The window lets go of the library's theme while it still tries colours on, as every window did before there was a hold: for the tests that show what the hold is for.
    #[cfg(test)]
    pub(crate) fn let_go_of_library(&mut self) {
        self.look.library = None;
    }

    /// What is saved as the look: the scheme that is in use, and not one the picker is only trying.
    pub(super) fn kept_scheme(&self) -> &'static str {
        self.look.kept(self.theme.scheme)
    }

    /// The looks were read again (a file of the folder of looks that a person writes was saved, made or taken away): the window wears what
    /// it is meant to wear as the list says it now. A look that was edited is put on again with its new colours; one whose file is gone
    /// leaves the window in the default of its family; one whose file has a mistake is the look as it was, for the list keeps that one.
    /// The picker, while it tries a look on, is left as it is: what Escape puts back is read from the list when it does. Its ROWS are not:
    /// a picker that is open is given the list as it is now, a look that was written or saved is in it and one that was taken away is not.
    /// A look that went is named when the window wore it or the picker was open, which are the two places that a person was looking at it.
    pub(crate) fn relook(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let gone: Vec<&'static Scheme> = self.look.known.iter().filter(|known| schemes::find(known.id).is_none()).collect();
        self.look.known = schemes::all();
        let picker = self.reread_picker(cx);
        let wore = gone.iter().any(|known| known.id == self.theme.scheme || known.id == self.look.kept(self.theme.scheme));
        let mut back = None;
        if !self.look.trying_on() {
            let scheme = self.theme_choice().scheme(system_appearance(cx));
            if self.look.dress(scheme) != self.theme {
                self.set_scheme(scheme, window, cx);
                back = Some(scheme.name);
            }
        }
        if !gone.is_empty() && (wore || picker) {
            let said = match back.filter(|_| wore) {
                Some(own) => tr_f!("{}. The window is back in {own}.", gone_words(&gone), own = own),
                None => format!("{}.", gone_words(&gone)),
            };
            self.say_here(said, false, cx);
        }
    }

    /// The picker of looks, when it is open, is given the rows of the list as it is now. True when it was open.
    fn reread_picker(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(palette) = self.palette.clone().filter(|palette| palette.read(cx).is_themes()) else {
            return false;
        };
        let entries = theme_rows();
        palette.update(cx, |palette, cx| palette.reread_looks(entries, cx));
        true
    }

    /// The window lets the desktop show through, or stops. The setting is the same wherever it came from.
    pub fn set_glass(&mut self, on: bool, window: &mut Window, cx: &mut Context<Self>) {
        if self.look.glass == on {
            return;
        }
        self.look.glass = on;
        if theme::glass_blurs() {
            window.set_background_appearance(if crate::access::glass_on(on) {
                WindowBackgroundAppearance::Blurred
            } else {
                WindowBackgroundAppearance::Transparent
            });
        }
        self.dress_again(window, cx);
    }

    /// The scheme the window wears now, as a value: the colours that the editor of a scheme is trying on (they are in no list of looks, so the id they are worn under finds
    /// nothing), else the look of the list that the id names, else Cursio's own look of the family the window is in.
    fn worn_scheme(&self) -> Scheme {
        self.look
            .colours_worn(self.theme.scheme)
            .or_else(|| schemes::find(self.theme.scheme).copied())
            .unwrap_or_else(|| *schemes::default_for(self.theme.appearance))
    }

    /// The scheme that a window made now (a computer that is reached, a window taken out for an agent, the settings window: `kept_theme`) is dressed in: the look this window keeps, never one that is only being tried
    /// on here by the picker, the settings or the editor. A new window has no way back from colours that were not its own to begin with, since what it was before is not in it.
    pub(crate) fn scheme_for_a_new_window(&self) -> &'static Scheme {
        schemes::find(self.kept_scheme()).unwrap_or_else(|| schemes::default_for(self.theme.appearance))
    }

    /// The colours this window wears when nothing is only tried on it: what it wears now, or, while the picker, the settings or the editor of a scheme is trying colours on, the look it
    /// began with, dressed as it is dressed. A window that is made beside this one and is no part of it, the settings window, is drawn in these and not in the colours that are tried.
    pub(crate) fn kept_theme(&self) -> Theme {
        if self.look.trying_on() { self.look.dress(self.scheme_for_a_new_window()) } else { self.theme }
    }

    /// The colours the settings window is told to wear whenever something dresses it again (a setting changed, the system turned, the display's switches moved): the look this window keeps,
    /// dressed as it is dressed now, so that the change is in them and what the picker or the sheet only tries on is not. While the settings themselves point at a look (`try_choice`) the
    /// settings window is the one that tries, and wears what this window wears.
    pub(crate) fn theme_for_the_settings_window(&self) -> Theme {
        if self.look.in_settings { self.theme } else { self.kept_theme() }
    }

    /// A window beside this one is about to draw its menus, fields and warnings with the library, which colours that were only tried may have been painted on (`library_back_to_saved`):
    /// the library goes back to `saved`, which is the look that is kept. The window that tries goes on wearing what it tries.
    pub(crate) fn put_library_back_in(saved: &Theme, cx: &mut gpui_kit::App) {
        library_back_to_saved(saved, cx);
    }

    /// The picker moves onto the look `id`, as the palette does at each row it reaches, for the tests of the shell, which cannot reach it.
    #[cfg(all(test, feature = "offscreen"))]
    pub(crate) fn preview_for_test(&mut self, id: &'static str, window: &mut Window, cx: &mut Context<Self>) {
        self.preview_scheme(id, window, cx);
    }

    /// The window is dressed again in the scheme it wears, as the style, the glass and what the system says of transparency now make it (`access`): the colours, the fills and, on
    /// Windows, the material behind the window.
    pub fn dress_again(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let scheme = self.worn_scheme();
        self.set_scheme(&scheme, window, cx);
    }

    /// The terminals' colours 16 to 255 are made from the look, or are xterm's again, for the dark looks and for the light ones (`extended_palette`, `extended_palette_dark`,
    /// `extended_palette_light`; b3499). The setting is the same wherever it came from, and when the family of the look in use is the one that moved, the window is dressed again in
    /// the scheme it wears, which makes the table (or drops it) for every pane, the server and the miniatures. The word of the other family is kept for the day the window goes to a
    /// look of it, and moves nothing now.
    pub fn set_extended_palettes(&mut self, dark: bool, light: bool, window: &mut Window, cx: &mut Context<Self>) {
        if self.look.extended_palette == [dark, light] {
            return;
        }
        let worn = self.look.extended_in(self.theme.appearance);
        self.look.extended_palette = [dark, light];
        if self.look.extended_in(self.theme.appearance) == worn {
            return;
        }
        let scheme = self.worn_scheme();
        self.set_scheme(&scheme, window, cx);
    }

    /// The window's colours are shown in the screen's own gamut or matched as sRGB (`display_p3`). Nothing is dressed again: the colours are the same numbers, and what the Mac does
    /// with them is changed on the window's layer; the window is drawn once more so that the next frame is matched the new way.
    pub fn set_display_p3(&mut self, on: bool, window: &mut Window, cx: &mut Context<Self>) {
        if self.look.display_p3 == on {
            return;
        }
        self.look.display_p3 = on;
        #[cfg(target_os = "macos")]
        crate::macos::set_display_p3(window, on);
        window.refresh();
        cx.notify();
    }

    /// The words of the window are at this contrast (`text_contrast`, b2025): the window is dressed again in the scheme it wears, so that the colours of the whole window, the
    /// settings and the miniatures included, are made again at once. The text of a pane is the terminal's and does not move.
    pub fn set_text_contrast(&mut self, contrast: crate::config::TextContrast, window: &mut Window, cx: &mut Context<Self>) {
        if self.look.text_contrast == contrast {
            return;
        }
        self.look.text_contrast = contrast;
        let scheme = self.worn_scheme();
        self.set_scheme(&scheme, window, cx);
    }

    /// The colours of the look are on the surfaces of the window or are not (`tint_with_theme`, b3480): the window is dressed again in the scheme it wears, so that the whole window, the
    /// settings and the miniatures included, are made again at once. The panes and the terminals are the look's either way and do not move.
    pub fn set_tint_with_theme(&mut self, on: bool, window: &mut Window, cx: &mut Context<Self>) {
        if self.look.tint_with_theme == on {
            return;
        }
        self.look.tint_with_theme = on;
        let scheme = self.worn_scheme();
        self.set_scheme(&scheme, window, cx);
    }

    /// A change is drawn in these colours (`diff_colours`): the window is dressed again in the scheme it wears, as `set_text_contrast` does, so that the Thread, the lists of changes and the
    /// settings are made again at once. Nothing else of the look moves.
    pub fn set_diff_colours(&mut self, choice: crate::config::DiffColours, window: &mut Window, cx: &mut Context<Self>) {
        if self.look.diff_colours == choice {
            return;
        }
        self.look.diff_colours = choice;
        let scheme = self.worn_scheme();
        self.set_scheme(&scheme, window, cx);
    }

    /// The desktop shows through the Glass by this amount (`glass_amount`): the window is dressed again in the scheme it wears, as `set_glass` does, so that the fills of the whole window are made
    /// again at once. A window that is not glass keeps the amount for when it is.
    pub fn set_glass_amount(&mut self, amount: crate::config::GlassAmount, window: &mut Window, cx: &mut Context<Self>) {
        if self.look.glass_amount == amount {
            return;
        }
        self.look.glass_amount = amount;
        if self.look.glassy() {
            self.dress_again(window, cx);
        }
    }

    /// The window wears this style (`set_glass`, from the word the file or the settings gave).
    pub fn set_interface_style(&mut self, style: InterfaceStyle, window: &mut Window, cx: &mut Context<Self>) {
        self.set_glass(style.is_glass(), window, cx);
    }

    /// The palette command that was the switch of the first translucent window: the other of the two styles, saved as a pick of the style
    /// (both keys, equal) like the cards of the settings.
    pub(super) fn toggle_glass(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let style = InterfaceStyle::of_glass(!self.look.glass);
        self.keep_style(style, window, cx);
    }

    /// A style was chosen: it is worn at once and kept, and the other machines and the file follow.
    pub(crate) fn keep_style(&mut self, style: InterfaceStyle, window: &mut Window, cx: &mut Context<Self>) {
        self.set_interface_style(style, window, cx);
        cx.emit(WorkspaceEvent::Setting(Pick::InterfaceStyle(style)));
    }

    /// Opens the page of the two interface styles, on the one that is worn.
    pub fn open_styles(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.palette.is_some() {
            self.close_palette(window, cx);
        }
        let worn = self.look.style();
        let entries = InterfaceStyle::ALL.iter().map(|style| Entry::style(*style, *style == worn)).collect();
        let theme = self.theme;
        let palette = cx.new(|cx| Palette::styles(entries, worn, theme, window, cx));
        self.show_palette(palette, window, cx);
    }

    /// What `describe` says of the look, for tests: the scheme, the colour programs are told is the background, the
    /// glass, what the last change of scheme cost, how big and how dense the interface is, the style of the head of a pane and where the terminals'
    /// colours 16 to 255 come from.
    pub(super) fn look_report(&self) -> String {
        let bg = self.theme.term.bg;
        let how_big = format!(
            "interface: {}%, {}\npane style: {}\n256 colours: {}\n",
            crate::scale::percent(),
            crate::scale::density().word(),
            crate::design::pane_style().word(),
            if self.theme.term.extended.is_some() { "made from the look" } else { "xterm's own" }
        );
        format!(
            "look: {} ({}), terminal background #{:02x}{:02x}{:02x}, glass {}, last change {} us\ninterface style: {}\n",
            self.theme.scheme,
            self.theme.appearance.name(),
            bg.r,
            bg.g,
            bg.b,
            match (self.look.glass, theme::glass_supported(), crate::access::reduce_transparency()) {
                (true, true, false) => "on",
                (true, true, true) => "asked for, which Reduce transparency turns off",
                (true, false, _) => "asked for, which this build cannot show",
                (false, ..) => "off",
            },
            self.look.took.as_micros(),
            self.look.style().word(),
        ) + &how_big
    }
}

/// The library's one theme is painted in the colours of `theme`, and what is tuned to them (the controls, the scrollbars) with it.
fn paint_library(theme: &Theme, cx: &mut gpui_kit::App) {
    theme::apply_component_theme(theme, cx);
    crate::controls::tune(cx);
    theme::sync_scrollbar_motion(cx);
}

/// A window is made while another tries colours on (the picker, the settings, the editor of a scheme). With no other window open what is tried was painted on the library (`Workspace::set_scheme`), and the
/// new window, which draws its menus, fields and warnings with it, would wear colours that nobody kept. The library goes back to `saved`, the colours of the new window, which are the look that is kept, before
/// that window is drawn. The window that tries goes on wearing what it tries; what it tries next is kept out of the library now that another window is open (`agent_window::any_open`), so Esc leaves
/// the library as it is and Enter, which keeps the look, puts it in. Nothing is painted where no window tries colours on, for the library is in the kept look already.
pub(super) fn library_back_to_saved(saved: &Theme, cx: &mut gpui_kit::App) {
    if theme::library_falls_back_to(saved, cx) {
        paint_library(saved, cx);
    }
}

/// What the system is in, as the window reads it: the family that a look that is `auto` or that is gone falls back to.
fn system_appearance(cx: &gpui_kit::App) -> Appearance {
    match cx.window_appearance() {
        gpui_kit::WindowAppearance::Dark | gpui_kit::WindowAppearance::VibrantDark => Appearance::Dark,
        _ => Appearance::Light,
    }
}

/// How many looks are named when some went at once: the rest are counted.
const GONE_NAMED: usize = 2;

/// The words for looks whose files were taken away, by the names the picker had for them (without a full stop: the caller ends the sentence).
fn gone_words(gone: &[&Scheme]) -> String {
    let names: Vec<&str> = gone.iter().take(GONE_NAMED).map(|scheme| scheme.name).collect();
    match gone.len() {
        0 => String::new(),
        1 => tr_f!("The look {} is gone: its file is no longer in the folder of looks", names[0]),
        2 => tr_f!("The looks {} and {} are gone: their files are no longer in the folder of looks", names[0], names[1]),
        more => tr_f!("The looks {}, {} and {} more are gone: their files are no longer in the folder of looks", names[0], names[1], more - GONE_NAMED),
    }
}

/// The rows of the picker of looks: every look of the list, and for each file of looks written by hand that has a mistake in it
/// a word on the row of the look it was (it is kept as it was) or a row of its own, with the line and the column.
pub(super) fn theme_rows() -> Vec<Entry> {
    let mut entries: Vec<Entry> = schemes::all().iter().map(Entry::scheme).collect();
    for mistake in theme::custom::mistakes() {
        // The line and the column come first: a narrow picker cuts a row at its end, and the file is the row's own title already.
        let said = mistake.text.clone();
        let own = mistake.id.and_then(|id| entries.iter_mut().find(|entry| entry.choice == Choice::Scheme(id)));
        match own {
            Some(entry) if mistake.kept => entry.detail = Some(tr_f!("{said}; the look is as it was ({}.toml)", mistake.stem, said = said)),
            _ => entries.push(Entry {
                // A name that is no id (capitals, a space) is no word to choose a look by: its row has the id of no look, and choosing it
                // says the mistake again.
                choice: Choice::Scheme(mistake.id.unwrap_or("")),
                title: mistake.stem.clone(),
                detail: Some(said),
                keywords: format!("theme colour color scheme mistake {}", mistake.stem),
                urgent: false,
                tint: None,
                show: Show::Nothing,
                copy: None,
                logo: None,
            }),
        }
    }
    entries
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Ids of three schemes of the catalog, whatever it holds: two of one family and a third.
    fn three() -> [&'static str; 3] {
        let all = schemes::all();
        let first = &all[0];
        let same = all.iter().find(|scheme| scheme.id != first.id && scheme.family == first.family).expect("two schemes of a family");
        let other = all.iter().find(|scheme| scheme.id != first.id && scheme.id != same.id).expect("a third scheme");
        [first.id, same.id, other.id]
    }

    fn look_in(id: &'static str) -> Look {
        Look::new(schemes::find(id).expect("a scheme of the catalog"), false)
    }

    #[test]
    fn escape_puts_back_the_scheme_the_picker_began_with_whatever_it_tried_on_in_between() {
        let [began, second, third] = three();
        let mut look = look_in(began);
        // The picker moves over two schemes: each time the window is told to wear the one under the keys, and the scheme it
        // wears at that moment is what `preview_scheme` hands to `try_on`.
        look.try_on(began);
        look.try_on(second);
        assert_eq!(look.kept(third), began, "what would be saved is what the window began with, not what is on it");
        assert_eq!(look.put_back(third).map(|scheme| scheme.id), Some(began));
        // The picker is over: nothing is left to put back, and what is worn is the scheme of the window again.
        assert!(look.put_back(began).is_none());
        assert_eq!(look.kept(began), began);
    }

    #[test]
    fn a_scheme_that_is_chosen_stays_and_closing_the_picker_puts_nothing_back() {
        let [began, chosen, _] = three();
        let mut look = look_in(began);
        look.try_on(began);
        // Enter: `keep_scheme` settles first, then the palette closes and asks to put back.
        look.settle();
        assert!(look.put_back(chosen).is_none());
        assert_eq!(look.kept(chosen), chosen);
    }

    #[test]
    fn moving_back_onto_the_scheme_the_picker_began_with_leaves_nothing_to_put_back() {
        let [began, tried, _] = three();
        let mut look = look_in(began);
        look.try_on(began);
        // On `tried` the window wears it; back on the first row it wears `began` again, and Escape has nothing to change.
        look.try_on(tried);
        assert!(look.put_back(began).is_none());
    }

    #[test]
    fn a_picker_that_tried_nothing_on_has_nothing_to_put_back() {
        let [began, ..] = three();
        let mut look = look_in(began);
        assert!(look.put_back(began).is_none());
        assert_eq!(look.kept(began), began);
    }

    #[test]
    fn trying_a_scheme_on_does_not_change_where_the_key_for_light_and_dark_goes() {
        let [began, tried, _] = three();
        let family = schemes::find(began).unwrap().family;
        let mut look = look_in(began);
        look.try_on(began);
        look.try_on(tried);
        let _ = look.put_back(tried);
        assert_eq!(look.scheme_of(family).id, began, "only a scheme that is kept is the one its family goes back to");
        // Kept, it is: `keep_scheme` remembers it.
        look.remember(schemes::find(tried).unwrap());
        assert_eq!(look.scheme_of(family).id, tried);
    }

    /// Colours of the kind that the editor of a scheme tries on: those of a scheme of the catalog, under an id that no list of looks has.
    fn typed_like(id: &'static str) -> Scheme {
        Scheme { id: "(editing)", name: "Editing", ..*schemes::find(id).expect("a scheme of the catalog") }
    }

    #[test]
    fn colours_that_the_editor_tries_are_kept_with_the_way_back_and_found_by_the_id_they_are_worn_under() {
        let [began, other, _] = three();
        let mut look = look_in(began);
        let colours = typed_like(other);
        look.try_colours_on(began, &colours);
        assert_eq!(look.colours_worn(colours.id), Some(colours), "a window that is dressed again finds them under the id it wears");
        assert_eq!(look.colours_worn(other), None, "and a window that is in another look is not taken for one that wears them");
        assert_eq!(look.kept(colours.id), began, "what would be saved is still the look the window began with");
        // Typing goes on: the way back is the first one still, and the colours are the last that were tried.
        let later = typed_like(began);
        look.try_colours_on(colours.id, &later);
        assert_eq!(look.kept(later.id), began);
        assert_eq!(look.colours_worn(later.id), Some(later));
        assert_eq!(look.put_back(later.id).map(|scheme| scheme.id), Some(began));
        assert_eq!(look.colours_worn(later.id), None, "put back, nothing of them is kept");
    }

    #[test]
    fn settling_forgets_the_colours_that_were_tried_and_a_window_that_tried_none_has_none() {
        let [began, other, _] = three();
        let mut look = look_in(began);
        assert_eq!(look.colours_worn("(editing)"), None);
        look.try_colours_on(began, &typed_like(other));
        look.settle();
        assert_eq!(look.colours_worn("(editing)"), None, "what the window settled on is a look of the list, and these colours are not it");
        assert_eq!(look.kept("(editing)"), "(editing)");
    }

    #[test]
    fn the_family_a_window_keeps_is_the_one_of_the_look_it_began_with_while_colours_are_only_tried() {
        let (dark, light) = (schemes::default_for(Appearance::Dark).id, schemes::default_for(Appearance::Light).id);
        let mut look = look_in(dark);
        assert_eq!(look.kept_family(Appearance::Dark), Appearance::Dark, "nothing is tried: it is the family that is worn");
        assert_eq!(look.kept_family(Appearance::Light), Appearance::Light);
        // The editor tries colours of the light family on a window that began in a dark look: what is worn is light, and what the window keeps is still dark.
        look.try_colours_on(dark, &typed_like(light));
        assert_eq!(look.kept_family(Appearance::Light), Appearance::Dark);
        // Settled, what is worn is the window's own again.
        look.settle();
        assert_eq!(look.kept_family(Appearance::Light), Appearance::Light);
        // A look that the list no longer has says nothing of its family: what is worn stands in for it.
        look.try_on("no-such-look");
        assert_eq!(look.kept_family(Appearance::Light), Appearance::Light);
    }
}

#[cfg(all(test, feature = "offscreen"))]
#[path = "extended_palette_tests.rs"]
mod extended_palette_tests;

#[cfg(all(test, feature = "offscreen"))]
#[path = "extended_palette_family_tests.rs"]
mod extended_palette_family_tests;
