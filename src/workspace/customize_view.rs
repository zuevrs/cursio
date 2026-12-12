//! Customize View (build127): the one menu that dresses the window, as Rex has it: the colour scheme, the style of the tabs and of the
//! panes, the interface, and which button of the bar and of a pane's head is drawn. A right press on the free part of the bar, a line in the
//! bar's `...` menu, the View menu, the palette and Settings all open it.
//!
//! The menu is a list of lines that is DATA (`lines`, from `Facts`) and a thin drawing of it (`open_customize_level`), so that what each
//! list says is tested without a window. A list opens in the place of the menu, under the same hand, as "Move to" does in a pane's menu; a
//! press on a button's line shows or hides it and the list stays, with its ticks as they are now, while the bar or the head changes
//! behind it. What is hidden is saved as the person's own list (`bar_buttons_hidden`, `pane_buttons_hidden`); `Reset` takes the key out
//! of the file, which is the calm set again.
//!
//! The head itself (the mark, the name, the folder and the close button) stays on every pane, and the list says so in its own words. The
//! switch between a Thread and the agent's screen is a line of the list since `build133` t5, and the calm set hides it. A right press on a button of the bar or of a head has one line, `Hide this button`.

use super::*;
use crate::chrome_buttons::{self, Hidden, Place};
use crate::config::{InterfaceStyle, PaneStyle, TabsHide, TabsLayout, TabsPlace, ThemeChoice};
use crate::config_edit::Pick;
use gpui_kit::WeakEntity;

/// Which list of the menu is open.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Level {
    Top,
    ColorScheme,
    TabStyle,
    PaneStyle,
    InterfaceStyle,
    TabButtons,
    PaneButtons,
}

impl Level {
    /// The words of the line that opens it, and of its caption.
    fn words(self) -> &'static str {
        match self {
            Level::Top => tr!("Customize view"),
            Level::ColorScheme => tr!("Color scheme"),
            Level::TabStyle => tr!("Tab list"),
            Level::PaneStyle => tr!("Pane style"),
            Level::InterfaceStyle => tr!("Interface style"),
            Level::TabButtons => tr!("Tab buttons"),
            Level::PaneButtons => tr!("Pane buttons"),
        }
    }

    /// The name a script knows the line that opens it by.
    fn key(self) -> &'static str {
        match self {
            Level::Top => "customize-view",
            Level::ColorScheme => "customize-color-scheme",
            Level::TabStyle => "customize-tab-style",
            Level::PaneStyle => "customize-pane-style",
            Level::InterfaceStyle => "customize-interface-style",
            Level::TabButtons => "customize-tab-buttons",
            Level::PaneButtons => "customize-pane-buttons",
        }
    }
}

/// How big the text is made by a line of the interface list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum TextSize {
    Bigger,
    Smaller,
    Actual,
}

/// What a line does.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Do {
    /// Goes into a list.
    Open(Level),
    /// Goes back to the first list.
    Back,
    Scheme(&'static str),
    /// Opens the picker of schemes, as the palette's `Change theme...` does.
    ChangeTheme,
    /// Where the tabs stand, as the View menu's `Tabs` and the row `Tab position` of Settings say it.
    TabsPlace(TabsPlace),
    /// Whether the list of the tabs hides when it is not in use.
    TabsHide(TabsHide),
    PaneStyle(PaneStyle),
    /// System, Light or Dark.
    Appearance(ThemeChoice),
    Glass(InterfaceStyle),
    Text(TextSize),
    /// Shows a button that is hidden, or hides one that is shown.
    Toggle(Place, String),
    /// Takes the saved list of one place out of the file: the calm set is what is left.
    Reset(Place),
    /// A line of words that does nothing.
    Note,
}

/// A line of a list: its words, the name a script knows it by, what it does, and how it stands.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Line {
    pub key: String,
    pub label: String,
    pub what: Do,
    /// `Some(true)` is a tick, `Some(false)` the empty place where a tick stands, `None` no such column.
    pub tick: Option<bool>,
    /// The line opens a list: a chevron ends it.
    pub opens: bool,
    /// What the line says faintly after its words: how things stand now.
    pub note: Option<String>,
    pub keys: Option<String>,
    pub enabled: bool,
    /// A hairline stands before the line.
    pub rule: bool,
}

impl Line {
    fn new(key: impl Into<String>, label: impl Into<String>, what: Do) -> Line {
        Line { key: key.into(), label: label.into(), what, tick: None, opens: false, note: None, keys: None, enabled: true, rule: false }
    }

    fn ticked(mut self, on: bool) -> Line {
        self.tick = Some(on);
        self
    }

    fn with_keys(mut self, row: &str) -> Line {
        if !row.is_empty() {
            self.keys = crate::keymap::live::hint(row).map(str::to_string);
        }
        self
    }

    /// A line of words that does nothing and is not pointed at: a caption or a foot.
    fn said(key: impl Into<String>, label: impl Into<String>) -> Line {
        Line { enabled: false, ..Line::new(key, label, Do::Note) }
    }
}

/// What the lines are made from: how things stand in the window.
#[derive(Clone, Debug)]
pub(super) struct Facts {
    /// The scheme in use, and the ones there are (id and name).
    pub scheme: &'static str,
    pub schemes: Vec<(&'static str, &'static str)>,
    pub tabs: TabsLayout,
    /// Where the tabs stand: the layout above, and the edge that the layout has.
    pub place: TabsPlace,
    pub tabs_hide: TabsHide,
    pub pane_style: PaneStyle,
    pub theme: ThemeChoice,
    pub style: InterfaceStyle,
    /// What a person has hidden in each place now (the calm set when the file says nothing).
    pub bar: Hidden,
    pub pane: Hidden,
    /// The buttons that plugins put in the head of the pane in front: the name of the button and what a line says of it.
    pub plugins: Vec<(String, String)>,
}

/// The word of a place of the tabs: the one that Settings and the View menu say.
fn place_words(place: TabsPlace) -> &'static str {
    match place {
        TabsPlace::Top => tr!("Top"),
        TabsPlace::Bottom => tr!("Bottom"),
        TabsPlace::Left => tr!("Left"),
        TabsPlace::Right => tr!("Right"),
    }
}

/// What the tabs are as the line of the tab style says it: where they stand, and that the list hides when it is not in use. `Hidden` is a way of hiding too (his A1046b).
fn tab_style_words(place: TabsPlace, hide: TabsHide) -> String {
    if hide.hides() { tr_f!("{place}, hides when not in use", place = place_words(place)) } else { place_words(place).to_string() }
}

fn pane_style_words(style: PaneStyle) -> &'static str {
    match style {
        PaneStyle::Comfortable => tr!("Comfortable"),
        PaneStyle::Compact => tr!("Compact"),
    }
}

fn style_words(style: InterfaceStyle) -> &'static str {
    match style {
        InterfaceStyle::Glass => tr!("Glass"),
        InterfaceStyle::Classic => tr!("Classic"),
    }
}

/// The word of the place a list of buttons is for, in the probe names of its lines.
fn place_word(place: Place) -> &'static str {
    match place {
        Place::Bar => "bar",
        Place::Pane => "pane",
    }
}

/// The lines of one list, in the order they are shown. The first list has the others; each of them starts with the way back.
pub(super) fn lines(level: Level, facts: &Facts) -> Vec<Line> {
    let back = || Line::new("customize-back", tr!("\u{2039}  Customize view"), Do::Back);
    let scheme_name = facts.schemes.iter().find(|(id, _)| *id == facts.scheme).map_or("", |(_, name)| *name);
    match level {
        Level::Top => {
            let opens = |level: Level, note: Option<String>| Line { opens: true, note, ..Line::new(level.key(), level.words(), Do::Open(level)) };
            // Only the buttons that the list beneath offers are counted: a door that moved into the list of tabs has no row to turn it back on (`chrome_buttons::offered`).
            let vertical = facts.tabs == TabsLayout::Vertical;
            let hidden_count = |place: Place, hidden: &Hidden| {
                let count = chrome_buttons::offered(place, vertical).filter(|button| !button.opt_in && hidden.has(button.id)).count();
                (count > 0).then(|| tr_f!("{count} hidden", count = count))
            };
            vec![
                Line::said("customize-title", tr!("Customize view")),
                Line::new("customize-change-theme", tr!("Change theme…"), Do::ChangeTheme),
                opens(Level::ColorScheme, Some(scheme_name.to_string())),
                opens(Level::TabStyle, Some(tab_style_words(facts.place, facts.tabs_hide))),
                opens(Level::PaneStyle, Some(pane_style_words(facts.pane_style).to_string())),
                opens(Level::InterfaceStyle, Some(style_words(facts.style).to_string())),
                Line { rule: true, ..opens(Level::TabButtons, hidden_count(Place::Bar, &facts.bar)) },
                opens(Level::PaneButtons, hidden_count(Place::Pane, &facts.pane)),
            ]
        }
        Level::ColorScheme => {
            let mut lines = vec![back(), Line::said("customize-title", Level::ColorScheme.words())];
            lines.extend(
                facts.schemes.iter().map(|(id, name)| Line::new(format!("customize-scheme-{id}"), *name, Do::Scheme(id)).ticked(*id == facts.scheme)),
            );
            lines
        }
        Level::TabStyle => {
            let mut lines = vec![back(), Line::said("customize-title", Level::TabStyle.words())];
            let places = [("top", TabsPlace::Top), ("bottom", TabsPlace::Bottom), ("left", TabsPlace::Left), ("right", TabsPlace::Right)];
            lines.extend(places.into_iter().map(|(word, place)| Line::new(format!("customize-tabs-{word}"), place_words(place), Do::TabsPlace(place)).ticked(facts.place == place)));
            // Whether the list hides is its own choice, at any place: `Hidden` is one of the ways it hides (his A1046b), so the line stays ticked for it, and a press on it
            // says `On hover` when it is not ticked and `Always shown` when it is.
            let hides = facts.tabs_hide.hides();
            let then = if hides { TabsHide::Never } else { TabsHide::Auto };
            lines.push(Line { rule: true, ..Line::new("customize-tabs-hides", tr!("Hides when not in use"), Do::TabsHide(then)).ticked(hides) });
            lines
        }
        Level::PaneStyle => vec![
            back(),
            Line::said("customize-title", Level::PaneStyle.words()),
            Line::new("customize-pane-comfortable", tr!("Comfortable"), Do::PaneStyle(PaneStyle::Comfortable)).ticked(facts.pane_style == PaneStyle::Comfortable),
            Line::new("customize-pane-compact", tr!("Compact"), Do::PaneStyle(PaneStyle::Compact)).ticked(facts.pane_style == PaneStyle::Compact),
        ],
        Level::InterfaceStyle => vec![
            back(),
            Line::said("customize-title", Level::InterfaceStyle.words()),
            Line::new("customize-interface-system", tr!("System"), Do::Appearance(ThemeChoice::Auto)).ticked(facts.theme == ThemeChoice::Auto),
            Line::new("customize-interface-light", tr!("Light"), Do::Appearance(ThemeChoice::Light)).ticked(facts.theme == ThemeChoice::Light),
            Line::new("customize-interface-dark", tr!("Dark"), Do::Appearance(ThemeChoice::Dark)).ticked(facts.theme == ThemeChoice::Dark),
            Line { rule: true, ..Line::new("customize-interface-glass", tr!("Glass"), Do::Glass(InterfaceStyle::Glass)).ticked(facts.style == InterfaceStyle::Glass) },
            Line::new("customize-interface-classic", tr!("Classic"), Do::Glass(InterfaceStyle::Classic)).ticked(facts.style == InterfaceStyle::Classic),
            Line { rule: true, ..Line::new("customize-interface-bigger", tr!("Text size: bigger"), Do::Text(TextSize::Bigger)).with_keys("bigger-text") },
            Line::new("customize-interface-smaller", tr!("Text size: smaller"), Do::Text(TextSize::Smaller)).with_keys("smaller-text"),
            Line::new("customize-interface-actual", tr!("Text size: actual"), Do::Text(TextSize::Actual)),
        ],
        Level::TabButtons | Level::PaneButtons => {
            let place = if level == Level::TabButtons { Place::Bar } else { Place::Pane };
            let hidden = if place == Place::Bar { &facts.bar } else { &facts.pane };
            // The vertical layout has no row for the Sessions and the Projects: the list of tabs holds both doors, there is no button to hide
            // (`build297_sessions_in_the_list`, his A857). The strip has a row for the clock of the Sessions (`build_horizontal_sessions_door`, his A983c) and none for the Projects:
            // its chip is the scope's, nobody's to hide (`build311_horizontal_project_chip`). What a person hid of the Sessions stays in the file, and hides the clock when the tabs go along the top.
            let vertical = facts.tabs == TabsLayout::Vertical;
            let mut lines = vec![back(), Line::said("customize-title", level.words())];
            for button in chrome_buttons::offered(place, vertical) {
                lines.push(
                    Line::new(format!("customize-button-{}", button.id), button.words, Do::Toggle(place, button.id.to_string()))
                        .ticked(!hidden.has(button.id))
                        .with_keys(button.key),
                );
            }
            // The buttons that plugins put in the head, which are the head's own to hide as well.
            if place == Place::Pane {
                for (id, words) in &facts.plugins {
                    lines.push(Line::new(format!("customize-button-{id}"), words.clone(), Do::Toggle(place, id.clone())).ticked(!hidden.has(id)));
                }
            }
            // A list with nothing hidden is a choice too (`pane_buttons_hidden = []` is what a person who turned everything on has in the file, and the
            // calm set is what a file with no key means): the line says it beside Reset, in the faint words that the first list uses for `2 hidden`.
            let nothing_hidden = chrome_buttons::offered(place, vertical).all(|button| button.opt_in || !hidden.has(button.id))
                && (place == Place::Bar || facts.plugins.iter().all(|(id, _)| !hidden.has(id)));
            lines.push(Line {
                rule: true,
                note: nothing_hidden.then(|| tr!("Everything shown").to_string()),
                ..Line::new(format!("customize-reset-{}", place_word(place)), tr!("Reset"), Do::Reset(place))
            });
            lines.push(Line::said(
                format!("customize-stays-{}", place_word(place)),
                if place == Place::Bar {
                    tr!("The list of all tabs and the \u{22ef} menu stay")
                } else {
                    tr!("The mark, name, folder and close stay on every pane")
                },
            ));
            lines
        }
    }
}

/// The set of one place with a button shown or hidden: what a press on its line writes.
pub(super) fn toggled(hidden: &Hidden, id: &str) -> Hidden {
    hidden.with(id, !hidden.has(id))
}

impl Workspace {
    /// What the lines are made from now.
    pub(super) fn customize_facts(&self, cx: &gpui_kit::App) -> Facts {
        let plugins = self
            .tabs
            .get(self.active)
            .map(|tab| self.pane_plugin_buttons(tab.focused, cx))
            .unwrap_or_default()
            .iter()
            .map(|button| (button.pane_probe(), format!("{} \u{b7} {}", button.title, button.plugin_name)))
            .collect();
        Facts {
            scheme: self.kept_scheme(),
            schemes: crate::theme::schemes::all().iter().map(|scheme| (scheme.id, scheme.name)).collect(),
            tabs: self.config.tabs,
            place: TabsPlace::of(&self.config),
            tabs_hide: self.config.tabs_hide,
            pane_style: self.config.pane_style,
            theme: self.config.theme,
            style: self.look.style(),
            bar: self.config.bar_buttons(),
            pane: self.config.pane_buttons(),
            plugins,
        }
    }

    /// What `describe` says of the buttons, for a script: the names of what is hidden in the bar and in a head now, in the order of the list
    /// that is kept, or `none`.
    pub(super) fn buttons_report(&self) -> String {
        let say = |hidden: Hidden| if hidden.written().is_empty() { "none".to_string() } else { hidden.written().join(", ") };
        format!("bar buttons hidden: {}\npane buttons hidden: {}\n", say(self.config.bar_buttons()), say(self.config.pane_buttons()))
    }

    /// Opens Customize View where a right press, or the button, asked for it.
    pub(super) fn open_customize_view(&mut self, at: gpui_kit::Point<gpui_kit::Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        self.open_customize_level(Level::Top, at, window, cx);
    }

    /// Where a menu opens when no pointer says: under the right end of the bar, by the `...` (`top` is where a menu of the bar begins, `bar_menu_y`: over it where the bar stands at the foot).
    fn customize_default_at(window: &Window, top: gpui_kit::Pixels) -> gpui_kit::Point<gpui_kit::Pixels> {
        let width = crate::scale::viewport(window).width;
        gpui_kit::point(width - crate::scale::px(40.0), top)
    }

    /// Opens it at the right end of the bar, where there is no pointer to say (the View menu, the palette).
    pub(super) fn open_customize_default(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let at = Self::customize_default_at(window, self.bar_menu_y(window));
        self.open_customize_view(at, window, cx);
    }

    /// The View menu's line, and the same menu as the right press on the bar's free part.
    pub(super) fn on_customize_view(&mut self, _: &CustomizeView, window: &mut Window, cx: &mut Context<Self>) {
        self.open_customize_default(window, cx);
    }

    /// One of the two lists of buttons, for the row `Buttons` of Settings (the settings window stays where it is and the first window comes forward, `Shell::show_in_main`): the list of the bar's
    /// buttons or of the pane head's, where Customize View would have opened it.
    pub(crate) fn open_customize_buttons(&mut self, place: Place, window: &mut Window, cx: &mut Context<Self>) {
        let at = Self::customize_default_at(window, self.bar_menu_y(window));
        self.open_customize_level(if place == Place::Bar { Level::TabButtons } else { Level::PaneButtons }, at, window, cx);
    }

    /// The listener of a right press on the free part of the bar: it opens Customize View at the pointer.
    pub(super) fn customize_on_right_press(&self, cx: &mut Context<Self>) -> impl Fn(&MouseDownEvent, &mut Window, &mut gpui_kit::App) + 'static {
        cx.listener(|this, event: &MouseDownEvent, window, cx| {
            cx.stop_propagation();
            this.open_customize_view(event.position, window, cx);
        })
    }

    /// The listener of a right press on a button of the bar or of a head: a menu of one line, `Hide this button`. A button that cannot be
    /// hidden has none (the press goes on to what it did before).
    pub(super) fn hide_on_right_press(&self, id: &str, cx: &mut Context<Self>) -> impl Fn(&MouseDownEvent, &mut Window, &mut gpui_kit::App) + 'static {
        let id: String = id.into();
        cx.listener(move |this, event: &MouseDownEvent, window, cx| {
            if !chrome_buttons::can_hide(&id) {
                return;
            }
            cx.stop_propagation();
            this.open_hide_menu(id.clone(), event.position, window, cx);
        })
    }

    /// The menu of one line under a button that was pressed with the right hand.
    fn open_hide_menu(&mut self, id: String, at: gpui_kit::Point<gpui_kit::Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        let (theme, this) = (self.theme, cx.entity().downgrade());
        let place = chrome_buttons::button(&id).map_or(Place::Pane, |button| button.place);
        let popup = PopupMenu::build(window, cx, move |mut menu, _, _| {
            menu = menu.min_w(px(200.0));
            let this = this.clone();
            let id = id.clone();
            menu.item(
                crate::controls::menu_item(move |_, _| {
                    let row = controls::menu_line(tr!("Hide this button"), controls::MenuLook { icon: Some(assets::EYE), ..Default::default() }, true, theme);
                    probe::named(row, || "customize-hide-this".to_string())
                })
                .on_click(move |_, window, cx| {
                    let id = id.clone();
                    this.update(cx, |this, cx| this.hide_button(place, &id, window, cx)).ok();
                }),
            )
        });
        self.show_tab_menu("customize-menu", None, at, popup, window, cx);
    }

    /// A button was hidden from its own menu: the menu goes, and the set is saved.
    fn hide_button(&mut self, place: Place, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.sidebar.menu = None;
        self.focus_current(window, cx);
        let hidden = if place == Place::Bar { self.config.bar_buttons() } else { self.config.pane_buttons() };
        self.save_buttons(place, Some(hidden.with(id, true).written().to_vec()), cx);
        cx.notify();
    }

    /// The set of one place was changed: it is written in the file, and takes effect at once, as the settings do it.
    fn save_buttons(&mut self, place: Place, ids: Option<Vec<String>>, cx: &mut Context<Self>) {
        let pick = if place == Place::Bar { Pick::BarButtons(ids) } else { Pick::PaneButtons(ids) };
        cx.emit(WorkspaceEvent::Setting(pick));
    }

    /// Opens one list of the menu, from how things stand now.
    pub(super) fn open_customize_level(&mut self, level: Level, at: gpui_kit::Point<gpui_kit::Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        let facts = self.customize_facts(cx);
        self.show_customize_level(level, at, &facts, window, cx);
    }

    /// Draws one list of the menu from `facts`, in the place of the menu that is open, under the same hand.
    fn show_customize_level(&mut self, level: Level, at: gpui_kit::Point<gpui_kit::Pixels>, facts: &Facts, window: &mut Window, cx: &mut Context<Self>) {
        let rows = lines(level, facts);
        let (theme, this) = (self.theme, cx.entity().downgrade());
        // A list of schemes is longer than a window may be: the menu is as tall as the window lets it be and its rows scroll.
        // The room is under the place of the menu, or over it where the menu rises from the row of a bar at the foot (`menu_stands`).
        let (placed, rises) = self.menu_stands(at, window);
        let room = if rises.is_some() { crate::scale::design(f32::from(placed.y)) } else { f32::from(crate::scale::viewport(window).height) - f32::from(at.y) };
        let most = (room - 24.0).clamp(160.0, 520.0);
        let popup = PopupMenu::build(window, cx, move |mut menu, _, _| {
            menu = menu.min_w(px(300.0)).max_h(px(most)).scrollable(true);
            for line in rows.iter().cloned() {
                if line.rule {
                    menu = menu.separator();
                }
                menu = menu.item(line_item(line, level, at, this.clone(), theme));
            }
            menu
        });
        self.show_tab_menu("customize-menu", None, at, popup, window, cx);
    }

    /// Does what a line of the menu says. A line that goes into a list, or shows or hides a button, keeps the menu; the others close it.
    fn customize_do(&mut self, what: Do, level: Level, at: gpui_kit::Point<gpui_kit::Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        match what {
            Do::Open(next) => return self.open_customize_level(next, at, window, cx),
            Do::Back => return self.open_customize_level(Level::Top, at, window, cx),
            Do::Note => return,
            Do::Toggle(place, id) => {
                let mut facts = self.customize_facts(cx);
                let now = toggled(if place == Place::Bar { &facts.bar } else { &facts.pane }, &id);
                self.save_buttons(place, Some(now.written().to_vec()), cx);
                // The file is written after this returns: the ticks are told from what was just chosen, and the list stays where it was.
                if place == Place::Bar { facts.bar = now } else { facts.pane = now }
                self.show_customize_level(level, at, &facts, window, cx);
                return;
            }
            Do::Reset(place) => {
                let mut facts = self.customize_facts(cx);
                self.save_buttons(place, None, cx);
                let calm = Hidden::of(place, None);
                if place == Place::Bar { facts.bar = calm } else { facts.pane = calm }
                self.show_customize_level(level, at, &facts, window, cx);
                return;
            }
            _ => {}
        }
        self.sidebar.menu = None;
        self.focus_current(window, cx);
        match what {
            Do::Scheme(id) => self.keep_scheme(id, window, cx),
            Do::ChangeTheme => self.open_themes(window, cx),
            Do::TabsPlace(place) => {
                // The place is written as Settings writes it; a list that a swipe put away comes back with it, as it does for the palette's two layouts.
                cx.emit(WorkspaceEvent::Setting(Pick::TabsPlace(place)));
                if place.layout() == TabsLayout::Vertical {
                    self.bring_back_the_list(cx);
                }
            }
            Do::TabsHide(hide) => cx.emit(WorkspaceEvent::Setting(Pick::TabsHide(hide))),
            Do::PaneStyle(style) => cx.emit(WorkspaceEvent::Setting(Pick::PaneStyle(style))),
            Do::Appearance(choice) => cx.emit(WorkspaceEvent::Setting(Pick::Theme(choice))),
            Do::Glass(style) => self.keep_style(style, window, cx),
            Do::Text(size) => self.run_command(
                match size {
                    TextSize::Bigger => Command::Bigger,
                    TextSize::Smaller => Command::Smaller,
                    TextSize::Actual => Command::ActualSize,
                },
                window,
                cx,
            ),
            Do::Open(_) | Do::Back | Do::Note | Do::Toggle(..) | Do::Reset(_) => {}
        }
        cx.notify();
    }
}

/// A line of a list, as the library draws it: a tick or its empty place, the words, how things stand, the keys, and for a line that goes
/// into a list a mark that it does.
fn line_item(line: Line, level: Level, at: gpui_kit::Point<gpui_kit::Pixels>, this: WeakEntity<Workspace>, theme: Theme) -> PopupMenuItem {
    let Line { key, label, what, tick, opens, note, keys, enabled, .. } = line;
    let caption = matches!(what, Do::Note);
    crate::controls::menu_item(move |_, _| {
        let name = key.clone();
        if caption {
            // A caption or a foot is quiet words and not a row: they start where the words of the lines under them start.
            let words = div().flex_none().text_size(px(11.0)).text_color(theme.text_faint).child(SharedString::from(label.clone()));
            return probe::named(words, move || name.clone()).into_any_element();
        }
        let icon = tick.map(|on| if on { assets::CHECK } else { assets::BLANK });
        let look = controls::MenuLook { icon, keys: keys.clone().map(Into::into), ..Default::default() };
        let row = controls::menu_line(label.clone(), look, enabled, theme)
            .children(note.clone().map(|note| div().flex_none().text_size(px(11.5)).text_color(theme.text_faint).child(SharedString::from(note))))
            .when(opens, |row| row.child(glyph(assets::CHEVRON_RIGHT, controls::ICON_SMALL, theme.text_dim)));
        probe::named(row, move || name.clone()).into_any_element()
    })
    .disabled(!enabled)
    .on_click(move |_, window, cx| {
        let what = what.clone();
        this.update(cx, |this, cx| this.customize_do(what, level, at, window, cx)).ok();
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn facts() -> Facts {
        Facts {
            scheme: "dark",
            schemes: vec![("dark", "Cursio Dark"), ("light", "Cursio Light"), ("dracula", "Dracula")],
            tabs: TabsLayout::Horizontal,
            place: TabsPlace::Top,
            tabs_hide: TabsHide::Never,
            pane_style: PaneStyle::Comfortable,
            theme: ThemeChoice::Auto,
            style: InterfaceStyle::Classic,
            bar: Hidden::calm(Place::Bar),
            pane: Hidden::calm(Place::Pane),
            plugins: Vec::new(),
        }
    }

    fn keys(lines: &[Line]) -> Vec<&str> {
        lines.iter().map(|line| line.key.as_str()).collect()
    }

    /// The facts of a window whose tabs are in the list.
    fn vertical() -> Facts {
        Facts { tabs: TabsLayout::Vertical, place: TabsPlace::Left, ..facts() }
    }

    /// What a line of the first list says beside its words, found by the name of the line: the lists of buttons count what is hidden there.
    fn note_of(list: &[Line], key: &str) -> Option<String> {
        list.iter().find(|line| line.key == key).unwrap_or_else(|| panic!("{key} is not a line of the list")).note.clone()
    }

    fn ticked(lines: &[Line]) -> Vec<&str> {
        lines.iter().filter(|line| line.tick == Some(true)).map(|line| line.key.as_str()).collect()
    }

    #[test]
    fn the_first_list_holds_the_six_lists_in_rex_order_and_says_how_each_stands() {
        let top = lines(Level::Top, &facts());
        assert_eq!(
            keys(&top),
            [
                "customize-title",
                "customize-change-theme",
                "customize-color-scheme",
                "customize-tab-style",
                "customize-pane-style",
                "customize-interface-style",
                "customize-tab-buttons",
                "customize-pane-buttons"
            ]
        );
        // b3181 (rule 8): `Change Theme…` stands first, as it does in Rex's Customize View; the old pins of the words of the lines and of how each list stands
        // (`Horizontal`, `Comfortable`, `Classic`) were look pins that the new line and the place words broke, and are deleted: the scheme in use and the counts of what is
        // hidden are logic and are kept. The head's calm set hides five since `build133` t5 (zoom, the two splits, picture in picture and the switch), and the bar's three
        // since design36 (his A735: the new task, the Board and the tab layout button of the list's head; the eye of the list is a funnel that is drawn whenever the list is,
        // `build149` had hid it too): mended to the new fact (rule 8). Mended again by fix417 (his A852): a new task and the layout button are no buttons, so the calm bar
        // hides the board alone.
        assert_eq!(note_of(&top, "customize-color-scheme").as_deref(), Some("Cursio Dark"), "the scheme in use");
        assert_eq!((note_of(&top, "customize-tab-buttons").as_deref(), note_of(&top, "customize-pane-buttons").as_deref()), (Some("1 hidden"), Some("5 hidden")));
        assert_eq!(top[1].what, Do::ChangeTheme, "the line that opens the picker of schemes");
        assert!(!top[1].opens && top[1].enabled, "it is a line that does something and not a list");
        assert!(top.iter().skip(2).all(|line| line.opens && matches!(line.what, Do::Open(_))));
        assert_eq!(top.iter().filter(|line| line.rule).map(|line| line.key.as_str()).collect::<Vec<_>>(), ["customize-tab-buttons"], "a line sets the two lists of buttons apart");
        assert!(!top[0].enabled, "the caption is words, not a row");
    }

    #[test]
    fn nothing_hidden_says_nothing_hidden() {
        let all = Facts { bar: Hidden::default(), pane: Hidden::default(), ..facts() };
        let top = lines(Level::Top, &all);
        assert_eq!((note_of(&top, "customize-tab-buttons"), note_of(&top, "customize-pane-buttons")), (None, None));
    }

    #[test]
    fn every_list_but_the_first_starts_with_the_way_back_and_its_caption() {
        for level in [Level::ColorScheme, Level::TabStyle, Level::PaneStyle, Level::InterfaceStyle, Level::TabButtons, Level::PaneButtons] {
            let list = lines(level, &facts());
            assert_eq!((list[0].key.as_str(), &list[0].what), ("customize-back", &Do::Back), "{level:?}");
            assert_eq!((list[1].key.as_str(), list[1].label.as_str()), ("customize-title", level.words()), "{level:?}");
        }
    }

    #[test]
    fn the_scheme_in_use_has_the_tick() {
        let list = lines(Level::ColorScheme, &facts());
        assert_eq!(keys(&list)[2..], ["customize-scheme-dark", "customize-scheme-light", "customize-scheme-dracula"]);
        assert_eq!(ticked(&list), ["customize-scheme-dark"]);
        let other = lines(Level::ColorScheme, &Facts { scheme: "dracula", ..facts() });
        assert_eq!(ticked(&other), ["customize-scheme-dracula"]);
        assert_eq!(list[3].what, Do::Scheme("light"));
    }

    /// b3181 (rule 8): the list has the four places of Settings and the View menu in place of `Horizontal`, `Vertical` and `Vertical, hides when not in use`, and whether the list hides
    /// is a line of its own that is ticked at any place. The old test pinned the three words of the old lines (look pins, deleted with them) and which of the three was ticked
    /// for a layout and a hide (logic, kept here for the four places).
    #[test]
    fn the_tab_style_has_the_four_places_with_one_tick_and_a_line_for_hiding() {
        let at = |place, hide| {
            let list = lines(Level::TabStyle, &Facts { place, tabs_hide: hide, ..facts() });
            ticked(&list).into_iter().map(str::to_string).collect::<Vec<_>>()
        };
        assert_eq!(at(TabsPlace::Top, TabsHide::Never), ["customize-tabs-top"]);
        assert_eq!(at(TabsPlace::Bottom, TabsHide::Never), ["customize-tabs-bottom"]);
        assert_eq!(at(TabsPlace::Left, TabsHide::Never), ["customize-tabs-left"]);
        assert_eq!(at(TabsPlace::Right, TabsHide::Never), ["customize-tabs-right"]);
        assert_eq!(at(TabsPlace::Top, TabsHide::Auto), ["customize-tabs-top", "customize-tabs-hides"], "the strip hides as the list does (his A1039f)");
        assert_eq!(at(TabsPlace::Left, TabsHide::Hidden), ["customize-tabs-left", "customize-tabs-hides"], "`Hidden` is a way of hiding too");
        let list = lines(Level::TabStyle, &facts());
        let whats: Vec<&Do> = list[2..].iter().map(|line| &line.what).collect();
        assert_eq!(
            whats,
            [&Do::TabsPlace(TabsPlace::Top), &Do::TabsPlace(TabsPlace::Bottom), &Do::TabsPlace(TabsPlace::Left), &Do::TabsPlace(TabsPlace::Right), &Do::TabsHide(TabsHide::Auto)],
            "a press on a place picks it; the line for hiding picks the other end of what it is"
        );
        let hiding = lines(Level::TabStyle, &Facts { tabs_hide: TabsHide::Hidden, ..facts() });
        assert_eq!(hiding.last().map(|line| &line.what), Some(&Do::TabsHide(TabsHide::Never)), "ticked, a press lets the list stay");
        assert!(list.last().is_some_and(|line| line.rule), "a hairline sets the line for hiding apart from the places");
    }

    #[test]
    fn the_pane_style_is_only_what_the_pane_style_has() {
        let list = lines(Level::PaneStyle, &facts());
        assert_eq!(keys(&list)[2..], ["customize-pane-comfortable", "customize-pane-compact"]);
        assert_eq!(ticked(&list), ["customize-pane-comfortable"]);
        assert_eq!(ticked(&lines(Level::PaneStyle, &Facts { pane_style: PaneStyle::Compact, ..facts() })), ["customize-pane-compact"]);
    }

    #[test]
    fn the_interface_list_has_system_light_dark_the_two_styles_and_the_size_of_text() {
        let list = lines(Level::InterfaceStyle, &facts());
        assert_eq!(
            keys(&list)[2..],
            [
                "customize-interface-system",
                "customize-interface-light",
                "customize-interface-dark",
                "customize-interface-glass",
                "customize-interface-classic",
                "customize-interface-bigger",
                "customize-interface-smaller",
                "customize-interface-actual"
            ]
        );
        assert_eq!(ticked(&list), ["customize-interface-system", "customize-interface-classic"]);
        let dark_glass = lines(Level::InterfaceStyle, &Facts { theme: ThemeChoice::Dark, style: InterfaceStyle::Glass, ..facts() });
        assert_eq!(ticked(&dark_glass), ["customize-interface-dark", "customize-interface-glass"]);
        let a_scheme = lines(Level::InterfaceStyle, &Facts { theme: ThemeChoice::Scheme("dracula"), ..facts() });
        assert_eq!(ticked(&a_scheme), ["customize-interface-classic"], "a scheme that was chosen by name is none of the three");
        assert_eq!(list[7].what, Do::Text(TextSize::Bigger));
        assert!(list[7].keys.is_some(), "the line says the key of bigger text");
    }

    #[test]
    fn a_list_of_buttons_has_a_tick_for_each_that_is_drawn_and_none_for_what_is_hidden() {
        let list = lines(Level::TabButtons, &facts());
        let toggles: Vec<&str> = list.iter().filter(|line| matches!(line.what, Do::Toggle(..))).map(|line| line.key.as_str()).collect();
        // Mended to the new fact (design36, his A735, rule 8): the eye of the list that `build149` made a line here (`side-eye`, after the layout button) is a funnel that
        // is drawn whenever the list is, no choice, so it has no line; the calm bar hides the board, which is a line that is not ticked. Mended again by fix417 (his A852,
        // rule 8): the layout button and a new task are no buttons, so they have no line. Mended again by `build311_horizontal_project_chip` (his A912a and A914c, rule 8): the strip
        // draws no clock and its chip names the scope and is no button to hide, so the strip's list had the four rows that the list's has. MENDED again to the new fact
        // (`build_horizontal_sessions_door`, his A983c, rule 8): the clock is the strip's button again and the person's to hide, so its row stands first; the chip still has none. MENDED
        // again to the new fact (b3344, rule 8): the strip has the eye of the card of what the agents do, a bar button like the search, so its row stands after the search's and is ticked.
        assert_eq!(
            toggles,
            [
                "customize-button-sessions",
                "customize-button-new-tab",
                "customize-button-palette",
                "customize-button-bar-activity",
                "customize-button-bar-board",
                "customize-button-files"
            ]
        );
        assert_eq!(
            ticked(&list),
            ["customize-button-sessions", "customize-button-new-tab", "customize-button-palette", "customize-button-bar-activity", "customize-button-files"],
            "the calm bar hides the board"
        );
        let none = Facts { bar: Hidden::default(), ..facts() };
        assert_eq!(ticked(&lines(Level::TabButtons, &none)).len(), 6);
        let pane = lines(Level::PaneButtons, &facts());
        assert_eq!(ticked(&pane), ["customize-button-chat-find-open"], "the calm head keeps its find and hides what arranges panes");
    }

    #[test]
    fn what_is_always_there_is_not_a_line_to_hide_and_the_list_says_so() {
        for level in [Level::TabButtons, Level::PaneButtons] {
            let list = lines(level, &facts());
            for line in &list {
                if let Do::Toggle(_, id) = &line.what {
                    assert!(chrome_buttons::can_hide(id), "{id} cannot be hidden and has a line");
                }
            }
            assert!(keys(&list).iter().all(|key| !["customize-button-bar-more", "customize-button-pane-move", "customize-button-pane-close"].contains(key)));
        }
        let pane = lines(Level::PaneButtons, &facts());
        let foot = pane.last().unwrap();
        // Mended to the new fact (`build133` t5, rule 8): the switch is a line of the list, so the foot no longer says it stays.
        assert_eq!(foot.label, "The mark, name, folder and close stay on every pane");
        assert!(!foot.enabled);
        assert!(!lines(Level::TabButtons, &facts()).last().unwrap().label.is_empty());
    }

    #[test]
    fn the_last_line_before_the_foot_is_reset_and_a_plugins_button_is_a_line_like_the_others() {
        let with = Facts { plugins: vec![("pane-plugin-notes-open".to_string(), "Open notes \u{b7} Notes".to_string())], ..facts() };
        let pane = lines(Level::PaneButtons, &with);
        let plugin = pane.iter().find(|line| line.key == "customize-button-pane-plugin-notes-open").expect("the plugin's button has a line");
        assert_eq!(plugin.tick, Some(true));
        assert_eq!(plugin.what, Do::Toggle(Place::Pane, "pane-plugin-notes-open".to_string()));
        let reset = &pane[pane.len() - 2];
        assert_eq!((reset.key.as_str(), reset.label.as_str(), &reset.what), ("customize-reset-pane", "Reset", &Do::Reset(Place::Pane)));
        assert!(reset.rule);
        let hidden = Facts { pane: Hidden::saved(&["pane-plugin-notes-open".to_string()]), ..with };
        let again = lines(Level::PaneButtons, &hidden);
        assert_eq!(again.iter().find(|line| line.key == "customize-button-pane-plugin-notes-open").unwrap().tick, Some(false));
        let bar = lines(Level::TabButtons, &facts());
        assert_eq!(bar[bar.len() - 2].key, "customize-reset-bar");
    }

    #[test]
    fn a_press_on_a_line_flips_that_one_button_and_keeps_the_rest_as_the_file_had_it() {
        let hidden = Hidden::saved(&["bar-board".to_string(), "a-button-of-a-later-cursio".to_string()]);
        let shown = toggled(&hidden, "bar-board");
        assert!(!shown.has("bar-board"));
        assert_eq!(shown.written(), ["a-button-of-a-later-cursio"]);
        let hid = toggled(&shown, "files");
        assert_eq!(hid.written(), ["a-button-of-a-later-cursio", "files"]);
        assert_eq!(toggled(&hid, "files"), shown);
    }

    #[test]
    fn every_line_has_one_name_in_the_whole_menu_and_the_words_a_person_reads() {
        let mut seen = std::collections::HashSet::new();
        for level in [Level::Top, Level::ColorScheme, Level::TabStyle, Level::PaneStyle, Level::InterfaceStyle, Level::TabButtons, Level::PaneButtons] {
            for line in lines(level, &facts()) {
                assert!(line.key.starts_with("customize-"), "{}", line.key);
                assert!(!line.key.contains(char::is_whitespace), "{}", line.key);
                if line.key != "customize-back" && line.key != "customize-title" {
                    assert!(seen.insert(line.key.clone()), "{} is in two lists", line.key);
                }
                for banned in ["workspace", "rig", "chat"] {
                    assert!(!line.label.to_ascii_lowercase().split_whitespace().any(|word| word == banned), "{:?}", line.label);
                }
            }
        }
    }

    #[test]
    fn the_switch_has_a_line_with_its_key_and_the_calm_head_leaves_it_unticked() {
        let pane = lines(Level::PaneButtons, &facts());
        let line = pane.iter().find(|line| line.key == "customize-button-pane-switch").expect("the switch has a line in the head's list");
        assert_eq!((line.label.as_str(), line.tick), ("Switch Thread and Terminal", Some(false)), "the calm head hides it");
        assert_eq!(line.what, Do::Toggle(Place::Pane, "pane-switch".to_string()));
        assert!(line.keys.is_some(), "the line says the key of the switch, as the zoom's line says its own");
        let shown = Facts { pane: Hidden::default(), ..facts() };
        let again = lines(Level::PaneButtons, &shown);
        assert_eq!(again.iter().find(|line| line.key == "customize-button-pane-switch").unwrap().tick, Some(true), "with nothing hidden it is drawn");
        // It stands among the head's buttons in the table's order, after the picture in picture and not alone at the end.
        let order: Vec<&str> = again.iter().filter(|line| matches!(line.what, Do::Toggle(..))).map(|line| line.key.as_str()).collect();
        // Mended to the new fact (the pencil that names the pane and the one that makes a Terminal new): their rows stand last, tools that are off until they are turned on (`Button::opt_in`).
        assert_eq!(
            order,
            [
                "customize-button-chat-find-open",
                "customize-button-pane-zoom",
                "customize-button-pane-split-right",
                "customize-button-pane-split-down",
                "customize-button-pane-float",
                "customize-button-pane-switch",
                "customize-button-pane-rename",
                "customize-button-pane-reset"
            ]
        );
    }

    #[test]
    fn a_list_with_nothing_hidden_says_everything_shown_beside_reset_and_no_other_list_does() {
        let note = |level: Level, facts: &Facts| {
            let list = lines(level, facts);
            list.into_iter().find(|line| line.key.starts_with("customize-reset-")).expect("a list of buttons ends with Reset").note
        };
        let none = Facts { bar: Hidden::default(), pane: Hidden::default(), ..facts() };
        for level in [Level::TabButtons, Level::PaneButtons] {
            assert_eq!(note(level, &none).as_deref(), Some("Everything shown"), "{level:?}: a saved empty list is a choice, and the list says so");
            assert_eq!(note(level, &facts()), None, "{level:?}: the calm set is what a file with no key means, and is no such choice");
        }
        let one = Facts { pane: Hidden::saved(&["pane-zoom".to_string()]), ..facts() };
        assert_eq!(note(Level::PaneButtons, &one), None, "one hidden button is not everything shown");
        // A button that a plugin put in the head and the person hid counts too: the table's own buttons are all shown and the list is still not everything.
        let plugin = Facts {
            plugins: vec![("pane-plugin-notes-open".to_string(), "Open notes \u{b7} Notes".to_string())],
            pane: Hidden::saved(&["pane-plugin-notes-open".to_string()]),
            ..facts()
        };
        assert_eq!(note(Level::PaneButtons, &plugin), None, "a hidden plugin button is a hidden button");
    }

    /// R10 (`build297_sessions_in_the_list`, his A857, the study `research95`): the Tab buttons list of the vertical layout has no row for the Sessions and the Projects, which moved
    /// into the list of tabs (their buttons are drawn only where the bar holds them: the strip, a list put away). The new tab, the search, the Board and the files stay, with
    /// their ticks as they were; the horizontal layout has the same four since `build311_horizontal_project_chip` and the clock's row besides since `build_horizontal_sessions_door`
    /// (the test above), and the pane's list is the same in both.
    #[test]
    fn the_vertical_layouts_tab_buttons_have_no_row_for_what_moved_into_the_list() {
        let list = lines(Level::TabButtons, &vertical());
        let toggles: Vec<&str> = list.iter().filter(|line| matches!(line.what, Do::Toggle(..))).map(|line| line.key.as_str()).collect();
        assert_eq!(toggles, ["customize-button-new-tab", "customize-button-palette", "customize-button-bar-board", "customize-button-files"]);
        assert_eq!(ticked(&list), ["customize-button-new-tab", "customize-button-palette", "customize-button-files"], "the calm bar hides the board, as it did");
        for moved in ["sessions", "projects-chip"] {
            assert!(!keys(&list).contains(&format!("customize-button-{moved}").as_str()), "{moved} has no row where the list holds the door");
        }
        let pane = |facts: &Facts| lines(Level::PaneButtons, facts).into_iter().map(|line| (line.key, line.tick)).collect::<Vec<_>>();
        assert_eq!(pane(&vertical()), pane(&facts()), "the head of a pane has every one of its rows in both layouts: nothing of it moved");
        // The way back and the caption, the Reset line and the foot are the list's own and stay.
        assert_eq!((list[0].key.as_str(), list[1].key.as_str()), ("customize-back", "customize-title"));
        assert_eq!(list[list.len() - 2].key, "customize-reset-bar");
        assert!(!list.last().unwrap().enabled, "the foot is words");
    }

    /// What the first list says is hidden is what the list beneath it offers: a hidden Sessions or Projects of the saved file is no row in the vertical layout and is not
    /// counted there, and (since `build311_horizontal_project_chip`) the Projects are counted nowhere: the word stays in the file. MENDED to the new fact
    /// (`build_horizontal_sessions_door`, his A983c, rule 8): a hidden Sessions is counted where the tabs go along the top, for the clock has its row there.
    #[test]
    fn the_first_list_counts_only_the_buttons_that_its_list_offers() {
        let saved = Hidden::saved(&["sessions".to_string(), "projects-chip".to_string(), "bar-board".to_string()]);
        let note = |layout| note_of(&lines(Level::Top, &Facts { tabs: layout, bar: saved.clone(), ..facts() }), "customize-tab-buttons");
        assert_eq!(note(TabsLayout::Horizontal).as_deref(), Some("2 hidden"), "the clock and the Board have a row to turn them back on along the top, the old chip has none");
        assert_eq!(note(TabsLayout::Vertical).as_deref(), Some("1 hidden"), "only the Board has a row to turn it back on");
        let moved = Hidden::saved(&["sessions".to_string(), "projects-chip".to_string()]);
        assert_eq!(note_of(&lines(Level::Top, &Facts { tabs: TabsLayout::Vertical, bar: moved.clone(), ..facts() }), "customize-tab-buttons"), None, "nothing that is offered is hidden");
    }

    /// A vertical window whose file hides only what moved is `Everything shown` for the list it has, and a person who goes back to the strip finds the clock unticked there
    /// (`build311_horizontal_project_chip` took both rows out of the strip; MENDED to the new fact by `build_horizontal_sessions_door`, his A983c, rule 8: the clock has its row
    /// again, and the old chip, which is the scope's now, has none).
    #[test]
    fn a_vertical_list_with_only_what_moved_hidden_says_everything_shown_and_the_strip_has_the_clock_unticked() {
        let moved = Hidden::saved(&["sessions".to_string(), "projects-chip".to_string()]);
        let note = |layout| {
            let list = lines(Level::TabButtons, &Facts { tabs: layout, bar: moved.clone(), ..facts() });
            list.into_iter().find(|line| line.key == "customize-reset-bar").expect("Reset").note
        };
        assert_eq!(note(TabsLayout::Vertical).as_deref(), Some("Everything shown"));
        assert_eq!(note(TabsLayout::Horizontal), None, "the clock is hidden in the strip, which has its row");
        let strip = lines(Level::TabButtons, &Facts { bar: moved, ..facts() });
        let unticked: Vec<&str> = strip.iter().filter(|line| line.tick == Some(false)).map(|line| line.key.as_str()).collect();
        assert_eq!(unticked, ["customize-button-sessions"], "the clock is the one row that the old words turn off along the top");
    }
}
