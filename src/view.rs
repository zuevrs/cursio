//! The view of one terminal: keyboard, mouse, clipboard and input-method
//! handling around the element that paints the screen.

use crate::actions::{ClearScreen, CopySelection, PasteClipboard, SelectAllText};
use crate::element::TerminalElement;
use crate::findbar::{FindBar, FindEvent};
use crate::history;
use crate::keys;
use crate::links::{self, Link};
use crate::mouse::{self, Action as MouseAction, Button};
use crate::procinfo::is_shell;
use crate::suggest::{self, Effect, Suggestion, Typing};
use crate::terminal::Terminal;
use crate::theme::Theme;
use alacritty_terminal::grid::Scroll;
use alacritty_terminal::index::{Column, Line, Point as GridPoint, Side};
use alacritty_terminal::selection::SelectionType;
use alacritty_terminal::term::TermMode;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AppContext as _, App, Bounds, BoxShadow, ClipboardItem, Context, Entity, EventEmitter, ExternalPaths,
    FocusHandle, InteractiveElement, IntoElement, KeyDownEvent, ModifiersChangedEvent, MouseButton,
    MouseDownEvent, MouseMoveEvent, MouseUpEvent, ParentElement, Pixels, Point, Render, ScrollDelta,
    ScrollWheelEvent, SharedString, Size, Styled, Subscription, UTF16Selection, Window, div, point,
    px,
};
use std::ops::Range;
use std::sync::Arc;

/// Where the terminal was last painted, so that pointer positions can be
/// turned into cells.
#[derive(Clone, Copy, Default)]
pub struct Geometry {
    pub bounds: Bounds<Pixels>,
    pub cell: Size<Pixels>,
}

pub enum TerminalViewEvent {
    /// The user clicked into this pane.
    Focused,
    /// The find bar was closed; this is what it was looking for.
    FindClosed(String),
    /// The user typed into the pane: an answer to whatever it was asking.
    Typed,
    /// What was selected went to the clipboard: how many characters.
    Copied(usize),
}

impl EventEmitter<TerminalViewEvent> for TerminalView {}

pub struct TerminalView {
    pub terminal: Entity<Terminal>,
    pub focus: FocusHandle,
    pub theme: Theme,
    pub font_size: Pixels,
    pub font_family: SharedString,
    pub option_as_meta: bool,
    /// Whether a selection is copied the moment the mouse lets go of it.
    pub copy_on_select: bool,
    /// Whether the rest of a command is shown, in grey, after what is typed at
    /// a prompt.
    pub suggest: bool,
    /// The commands that were run, which the rest of a command is taken from.
    pub history: Option<Arc<history::Cache>>,
    /// The line that is being typed at a prompt, and where it began.
    typing: Typing,
    pub geometry: Geometry,
    /// Text an input method is composing and has not committed yet.
    pub marked_text: Option<String>,
    /// The bar for finding text in this pane, while it is open.
    pub find: Option<Entity<FindBar>>,
    find_events: Option<Subscription>,
    /// The link under the pointer while ⌘ is held.
    pub hover_link: Option<Link>,
    pointer: Option<Point<Pixels>>,

    selecting: bool,
    reported_button: Option<Button>,
    last_reported_cell: Option<(usize, usize)>,
    scroll_remainder: f32,
    _subscriptions: Vec<Subscription>,
}

impl TerminalView {
    pub fn new(
        terminal: Entity<Terminal>,
        theme: Theme,
        font_size: Pixels,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let focus = cx.focus_handle();
        let subscriptions = vec![
            cx.observe(&terminal, |_, _, cx| cx.notify()),
            cx.on_focus(&focus, window, |this, _, cx| {
                this.terminal.read(cx).focus_changed(true);
                cx.emit(TerminalViewEvent::Focused);
                cx.notify();
            }),
            cx.on_blur(&focus, window, |this, _, cx| {
                this.terminal.read(cx).focus_changed(false);
                cx.notify();
            }),
        ];
        TerminalView {
            terminal,
            focus,
            theme,
            font_size,
            font_family: SharedString::from(
                std::env::var("CURSIO_FONT").unwrap_or_else(|_| "Menlo".to_string()),
            ),
            option_as_meta: std::env::var("CURSIO_OPTION_AS_META").as_deref() != Ok("0"),
            copy_on_select: true,
            suggest: true,
            history: None,
            typing: Typing::default(),
            geometry: Geometry::default(),
            marked_text: None,
            find: None,
            find_events: None,
            hover_link: None,
            pointer: None,
            selecting: false,
            reported_button: None,
            last_reported_cell: None,
            scroll_remainder: 0.0,
            _subscriptions: subscriptions,
        }
    }

    pub fn set_theme(&mut self, theme: Theme, cx: &mut Context<Self>) {
        self.theme = theme;
        self.terminal.update(cx, |terminal, _| terminal.palette = theme.term);
        if let Some(bar) = &self.find {
            bar.update(cx, |bar, cx| bar.set_theme(theme, cx));
        }
        cx.notify();
    }

    // ---- finding text ----------------------------------------------------

    /// Opens the bar for finding text, or moves the keyboard to it when it is
    /// open. What is selected becomes the thing to look for; without a
    /// selection, `remembered` is what was looked for last.
    pub fn open_find(&mut self, remembered: &str, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(bar) = &self.find {
            bar.update(cx, |bar, cx| bar.focus(window, cx));
            return;
        }
        let query = self
            .terminal
            .read(cx)
            .selection_text()
            .filter(|text| !text.contains('\n') && text.chars().count() <= 200)
            .unwrap_or_else(|| remembered.to_string());
        let terminal = self.terminal.clone();
        let theme = self.theme;
        let bar = cx.new(|cx| FindBar::new(terminal, theme, &query, window, cx));
        self.find_events = Some(cx.subscribe_in(
            &bar,
            window,
            |this, _, event: &FindEvent, window, cx| match event {
                FindEvent::Close => this.close_find(window, cx),
                FindEvent::Changed => cx.notify(),
            },
        ));
        self.find = Some(bar);
        cx.notify();
    }

    pub fn close_find(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(bar) = self.find.take() else {
            return;
        };
        self.find_events = None;
        let query = bar.read(cx).query().to_string();
        window.focus(&self.focus, cx);
        cx.emit(TerminalViewEvent::FindClosed(query));
        cx.notify();
    }

    /// Types into the find bar when it has the keyboard; whether it did is
    /// the answer.
    pub fn type_into_find(&mut self, text: &str, window: &Window, cx: &mut Context<Self>) -> bool {
        match &self.find {
            Some(bar) if bar.read(cx).has_focus(window, cx) => {
                bar.update(cx, |bar, cx| bar.type_text(text, cx));
                true
            }
            _ => false,
        }
    }

    /// Types as an input method does, into the program: for tests.
    pub fn type_input(&mut self, text: &str, cx: &mut Context<Self>) {
        self.note_text(text, cx);
        self.terminal.read(cx).input(text.as_bytes().to_vec());
        cx.notify();
    }

    /// Goes to the next match, if the bar is open: toward older text, or
    /// toward newer. Whether it was open is the answer.
    pub fn find_step(&mut self, older: bool, cx: &mut Context<Self>) -> bool {
        match &self.find {
            Some(bar) => {
                bar.update(cx, |bar, cx| bar.step(older, cx));
                true
            }
            None => false,
        }
    }

    // ---- links -----------------------------------------------------------

    fn link_under(&self, position: Point<Pixels>, cx: &App) -> Option<Link> {
        let (column, row) = self.cell_at(position, cx);
        let terminal = self.terminal.read(cx);
        let term = terminal.term.lock();
        let offset = term.grid().display_offset() as i32;
        links::link_at(&term, GridPoint::new(Line(row as i32 - offset), Column(column)))
    }

    /// Looks under the pointer for a link, which is only offered while ⌘ is
    /// held, so that plain clicks and selecting never go to one by accident.
    fn update_link(&mut self, command: bool, cx: &mut Context<Self>) {
        let link = match self.pointer {
            Some(position) if command => self.link_under(position, cx),
            _ => None,
        };
        if link != self.hover_link {
            self.hover_link = link;
            cx.notify();
        }
    }

    fn modifiers_changed(
        &mut self,
        event: &ModifiersChangedEvent,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.update_link(event.modifiers.platform, cx);
    }

    pub fn set_font_size(&mut self, size: Pixels, cx: &mut Context<Self>) {
        self.font_size = size;
        cx.notify();
    }

    fn mode(&self, cx: &App) -> TermMode {
        self.terminal.read(cx).mode()
    }

    /// The zero-based column and row under a window position, clamped to the
    /// grid.
    fn cell_at(&self, position: Point<Pixels>, cx: &App) -> (usize, usize) {
        let (cols, rows) = self.terminal.read(cx).size();
        let relative_x = f32::from(position.x - self.geometry.bounds.origin.x);
        let relative_y = f32::from(position.y - self.geometry.bounds.origin.y);
        let cell_w = f32::from(self.geometry.cell.width).max(1.0);
        let cell_h = f32::from(self.geometry.cell.height).max(1.0);
        let col = (relative_x / cell_w).floor().max(0.0) as usize;
        let row = (relative_y / cell_h).floor().max(0.0) as usize;
        (
            col.min(cols as usize - 1),
            row.min(rows as usize - 1),
        )
    }

    /// The grid point under a window position and which half of the cell the
    /// pointer is in, which decides whether a selection includes that cell.
    fn grid_point(&self, position: Point<Pixels>, cx: &App) -> (GridPoint, Side) {
        let (col, row) = self.cell_at(position, cx);
        let offset = self.terminal.read(cx).term.lock().grid().display_offset() as i32;
        let cell_w = f32::from(self.geometry.cell.width).max(1.0);
        let into_cell =
            f32::from(position.x - self.geometry.bounds.origin.x) - col as f32 * cell_w;
        let side = if into_cell > cell_w / 2.0 {
            Side::Right
        } else {
            Side::Left
        };
        (
            GridPoint::new(Line(row as i32 - offset), Column(col)),
            side,
        )
    }

    fn report(&self, action: MouseAction, position: Point<Pixels>, modifiers: &gpui_kit::Modifiers, cx: &App) {
        let (col, row) = self.cell_at(position, cx);
        let terminal = self.terminal.read(cx);
        if let Some(bytes) = mouse::encode(action, col, row, modifiers, terminal.mode()) {
            terminal.write(bytes);
        }
    }

    fn key_down(&mut self, event: &KeyDownEvent, _window: &mut Window, cx: &mut Context<Self>) {
        let keystroke = &event.keystroke;
        let modifiers = &keystroke.modifiers;
        let mode = self.mode(cx);

        // Shift with a paging key scrolls the history instead of going to the
        // program, unless the program has its own screen.
        if modifiers.shift
            && !modifiers.control
            && !modifiers.alt
            && !modifiers.platform
            && !mode.contains(TermMode::ALT_SCREEN)
        {
            let scroll = match keystroke.key.as_str() {
                "pageup" => Some(Scroll::PageUp),
                "pagedown" => Some(Scroll::PageDown),
                "home" => Some(Scroll::Top),
                "end" => Some(Scroll::Bottom),
                _ => None,
            };
            if let Some(scroll) = scroll {
                self.terminal.read(cx).scroll(scroll);
                cx.notify();
                cx.stop_propagation();
                return;
            }
        }

        // The rest of a command that is shown in grey is taken with → (or End,
        // or Ctrl-F, or Ctrl-E, as in fish), or a word of it with ⌥→ (⌥F).
        let key = keystroke.key.as_str();
        let plain = !modifiers.control && !modifiers.alt && !modifiers.platform && !modifiers.shift;
        let only_control = modifiers.control && !modifiers.alt && !modifiers.platform && !modifiers.shift;
        let only_alt = modifiers.alt && !modifiers.control && !modifiers.platform && !modifiers.shift;
        let all = (plain && matches!(key, "right" | "end")) || (only_control && matches!(key, "f" | "e"));
        let by_word = only_alt && matches!(key, "right" | "f");
        if all || by_word {
            let found = {
                let terminal = self.terminal.read(cx);
                let term = terminal.term.lock();
                self.suggestion_for(&term, cx)
            };
            if let Some(found) = found {
                let text = if by_word { suggest::first_word(&found.text) } else { found.text.as_str() };
                self.terminal.read(cx).input(text.as_bytes().to_vec());
                cx.emit(TerminalViewEvent::Typed);
                cx.stop_propagation();
                return;
            }
        }

        if let Some(bytes) = keys::encode(keystroke, mode, self.option_as_meta) {
            self.note_key(keystroke, cx);
            self.terminal.read(cx).input(bytes);
            cx.emit(TerminalViewEvent::Typed);
            cx.stop_propagation();
        }
    }

    // ---- the rest of a command ---------------------------------------------

    /// Whether what is in front is a shell with a prompt: not a program with a
    /// screen of its own. (Not for use while the screen is locked: it locks it.)
    fn at_prompt(&self, cx: &App) -> bool {
        self.at_prompt_with(self.mode(cx), cx)
    }

    /// The same, with the mode of a screen that is already in hand.
    fn at_prompt_with(&self, mode: TermMode, cx: &App) -> bool {
        self.terminal.read(cx).process.as_deref().is_none_or(is_shell) && !mode.contains(TermMode::ALT_SCREEN)
    }

    /// Where the cursor is on the screen.
    fn cursor(&self, cx: &App) -> GridPoint {
        self.terminal.read(cx).term.lock().grid().cursor.point
    }

    /// A key goes to the shell: what it does to the line that is being typed.
    fn note_key(&mut self, keystroke: &gpui_kit::Keystroke, cx: &App) {
        if !self.suggest {
            return;
        }
        let modifiers = &keystroke.modifiers;
        let effect = Effect::of(&keystroke.key, modifiers.control, modifiers.alt, modifiers.platform);
        self.typing = if self.at_prompt(cx) { self.typing.key(effect, self.cursor(cx)) } else { Typing::Fresh };
    }

    /// Text goes to the shell, typed or pasted.
    fn note_text(&mut self, text: &str, cx: &App) {
        if !self.suggest {
            return;
        }
        self.typing = if !self.at_prompt(cx) {
            Typing::Fresh
        } else if text.contains(['\n', '\r']) {
            // A paste of lines runs them.
            Typing::Fresh
        } else {
            self.typing.typed(self.cursor(cx))
        };
    }

    /// The rest of a command that could follow what is typed at the prompt of
    /// the screen `term`, which is what the shell in the pane is showing.
    pub fn suggestion_for<T: alacritty_terminal::event::EventListener>(
        &self,
        term: &alacritty_terminal::term::Term<T>,
        cx: &App,
    ) -> Option<Suggestion> {
        // The screen is locked by whoever asks: it is not locked again here.
        if !self.suggest || !self.at_prompt_with(*term.mode(), cx) {
            return None;
        }
        let cache = self.history.as_ref()?;
        // The shell that is there: its own commands are the ones that count.
        let name = self.terminal.read(cx).process.clone().unwrap_or_else(crate::pty::shell_name);
        let kind = history::Kind::of(&name).or_else(|| cache.is_there().then_some(history::Kind::Zsh))?;
        suggest::suggest(term, self.typing, &cache.commands(kind))
    }

    /// The rest of a command that is shown now in grey, for tests.
    pub fn hint_now(&self, cx: &App) -> Option<String> {
        let terminal = self.terminal.read(cx);
        let term = terminal.term.lock();
        self.suggestion_for(&term, cx).map(|found| found.text)
    }

    fn mouse_down(&mut self, event: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if !self.focus.is_focused(window) {
            window.focus(&self.focus, cx);
        }
        let button = match event.button {
            MouseButton::Left => Button::Left,
            MouseButton::Middle => Button::Middle,
            MouseButton::Right => Button::Right,
            _ => return,
        };

        // ⌘-click opens a link, even in a program that takes the mouse.
        if button == Button::Left && event.modifiers.platform
            && let Some(link) = self.link_under(event.position, cx) {
                links::open(&link.uri, cx);
                return;
            }

        let mode = self.mode(cx);
        // Shift hands the mouse back to the terminal for selecting.
        if mode.intersects(TermMode::MOUSE_MODE) && !event.modifiers.shift {
            self.report(MouseAction::Press(button), event.position, &event.modifiers, cx);
            self.reported_button = Some(button);
            self.last_reported_cell = Some(self.cell_at(event.position, cx));
            return;
        }

        if button == Button::Left {
            let kind = match event.click_count {
                0 | 1 if event.modifiers.alt => SelectionType::Block,
                0 | 1 => SelectionType::Simple,
                2 => SelectionType::Semantic,
                _ => SelectionType::Lines,
            };
            let (point, side) = self.grid_point(event.position, cx);
            self.terminal.read(cx).begin_selection(kind, point, side);
            self.selecting = true;
            cx.notify();
        } else if button == Button::Middle {
            self.paste_text(cx);
        }
    }

    pub fn mouse_moved(&mut self, event: &MouseMoveEvent, _window: &mut Window, cx: &mut Context<Self>) {
        let inside = self.geometry.bounds.contains(&event.position);
        self.pointer = inside.then_some(event.position);
        self.update_link(event.modifiers.platform && event.pressed_button.is_none(), cx);

        if self.selecting && event.pressed_button == Some(MouseButton::Left) {
            let (point, side) = self.grid_point(event.position, cx);
            let bounds = self.geometry.bounds;
            let terminal = self.terminal.read(cx);
            // Dragging past the top or bottom edge scrolls the history.
            if event.position.y < bounds.origin.y {
                terminal.scroll(Scroll::Delta(1));
            } else if event.position.y > bounds.origin.y + bounds.size.height {
                terminal.scroll(Scroll::Delta(-1));
            }
            terminal.update_selection(point, side);
            cx.notify();
            return;
        }

        let mode = self.mode(cx);
        if !mode.intersects(TermMode::MOUSE_MODE) || event.modifiers.shift {
            return;
        }
        let inside = self.geometry.bounds.contains(&event.position);
        if !inside && self.reported_button.is_none() {
            return;
        }
        let cell = self.cell_at(event.position, cx);
        if self.last_reported_cell == Some(cell) {
            return;
        }
        self.last_reported_cell = Some(cell);
        self.report(
            MouseAction::Motion(self.reported_button),
            event.position,
            &event.modifiers,
            cx,
        );
    }

    pub fn mouse_released(&mut self, event: &MouseUpEvent, _window: &mut Window, cx: &mut Context<Self>) {
        if self.selecting && event.button == MouseButton::Left {
            self.selecting = false;
            // A click that selected nothing copies nothing: the clipboard
            // keeps what it had.
            if self.copy_on_select {
                self.copy_selection(cx);
            }
            cx.notify();
        }
        if let Some(button) = self.reported_button.take() {
            self.report(MouseAction::Release(button), event.position, &event.modifiers, cx);
            self.last_reported_cell = None;
        }
    }

    fn scroll_wheel(&mut self, event: &ScrollWheelEvent, _window: &mut Window, cx: &mut Context<Self>) {
        let cell_h = f32::from(self.geometry.cell.height).max(1.0);
        let lines = match event.delta {
            ScrollDelta::Lines(delta) => delta.y,
            ScrollDelta::Pixels(delta) => f32::from(delta.y) / cell_h,
        };
        self.scroll_remainder += lines;
        let whole = self.scroll_remainder.trunc();
        self.scroll_remainder -= whole;
        let count = whole as i32;
        if count == 0 {
            return;
        }

        let mode = self.mode(cx);
        let up = count > 0;
        if mode.intersects(TermMode::MOUSE_MODE) && !event.modifiers.shift {
            let action = if up {
                MouseAction::WheelUp
            } else {
                MouseAction::WheelDown
            };
            for _ in 0..count.unsigned_abs() {
                self.report(action, event.position, &event.modifiers, cx);
            }
        } else if mode.contains(TermMode::ALT_SCREEN) && mode.contains(TermMode::ALTERNATE_SCROLL) {
            // Programs with their own screen but no mouse support (less)
            // still scroll with the wheel: it becomes arrow keys.
            let arrow: &[u8] = match (up, mode.contains(TermMode::APP_CURSOR)) {
                (true, true) => b"\x1bOA",
                (true, false) => b"\x1b[A",
                (false, true) => b"\x1bOB",
                (false, false) => b"\x1b[B",
            };
            let terminal = self.terminal.read(cx);
            for _ in 0..count.unsigned_abs() {
                terminal.write(arrow);
            }
        } else {
            self.terminal.read(cx).scroll(Scroll::Delta(count));
            cx.notify();
        }
        cx.stop_propagation();
    }

    /// Files dropped on the terminal arrive as their paths, quoted for the
    /// shell, as if pasted.
    fn drop_paths(&mut self, paths: &ExternalPaths, window: &mut Window, cx: &mut Context<Self>) {
        let mut text = paths
            .paths()
            .iter()
            .map(|path| shell_quote(&path.to_string_lossy()))
            .collect::<Vec<_>>()
            .join(" ");
        if text.is_empty() {
            return;
        }
        text.push(' ');
        window.focus(&self.focus, cx);
        self.note_text(&text, cx);
        self.terminal.read(cx).paste(&text);
    }

    fn copy(&mut self, _: &CopySelection, _window: &mut Window, cx: &mut Context<Self>) {
        self.copy_selection(cx);
    }

    /// Puts what is selected on the clipboard, and says so to whoever holds
    /// the view. Nothing selected, nothing copied.
    pub fn copy_selection(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(text) = self.terminal.read(cx).selection_text() else {
            return false;
        };
        let chars = text.chars().count();
        cx.write_to_clipboard(ClipboardItem::new_string(text));
        cx.emit(TerminalViewEvent::Copied(chars));
        true
    }

    fn paste(&mut self, _: &PasteClipboard, _window: &mut Window, cx: &mut Context<Self>) {
        self.paste_text(cx);
    }

    fn paste_text(&mut self, cx: &mut Context<Self>) {
        if let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) {
            self.note_text(&text, cx);
            self.terminal.read(cx).paste(&text);
        }
    }

    fn select_all(&mut self, _: &SelectAllText, _window: &mut Window, cx: &mut Context<Self>) {
        self.terminal.read(cx).select_all();
        cx.notify();
    }

    fn clear(&mut self, _: &ClearScreen, _window: &mut Window, cx: &mut Context<Self>) {
        self.terminal.read(cx).clear_screen();
        cx.notify();
    }
}

impl Render for TerminalView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme;
        div()
            .size_full()
            .relative()
            .key_context("Terminal")
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::key_down))
            .on_modifiers_changed(cx.listener(Self::modifiers_changed))
            .on_action(cx.listener(Self::copy))
            .on_action(cx.listener(Self::paste))
            .on_action(cx.listener(Self::select_all))
            .on_action(cx.listener(Self::clear))
            .on_mouse_down(MouseButton::Left, cx.listener(Self::mouse_down))
            .on_mouse_down(MouseButton::Middle, cx.listener(Self::mouse_down))
            .on_mouse_down(MouseButton::Right, cx.listener(Self::mouse_down))
            .on_scroll_wheel(cx.listener(Self::scroll_wheel))
            .on_drop(cx.listener(Self::drop_paths))
            .child(TerminalElement::new(cx.entity(), self.focus.clone()))
            // Where a link leads is shown before it is followed, as a browser
            // does: what the text says and where it goes can differ.
            .when_some(self.hover_link.as_ref(), |this, link| {
                this.child(
                    div()
                        .absolute()
                        .left(px(0.0))
                        .bottom(px(-4.0))
                        .max_w(gpui_kit::relative(0.8))
                        .px(px(9.0))
                        .py(px(4.0))
                        .rounded(px(8.0))
                        .bg(theme.overlay)
                        .border_1()
                        .border_color(theme.overlay_border)
                        .shadow(vec![BoxShadow {
                            color: gpui_kit::black().opacity(0.12),
                            offset: point(px(0.0), px(2.0)),
                            blur_radius: px(8.0),
                            spread_radius: px(0.0),
                            inset: false,
                        }])
                        .whitespace_nowrap()
                        .overflow_hidden()
                        .text_ellipsis()
                        .text_size(px(11.5))
                        .text_color(theme.text_dim)
                        .child(SharedString::from(link.uri.clone())),
                )
            })
    }
}

/// Text typed on the keyboard arrives here, as do dead-key and
/// input-method compositions, which is what lets Cyrillic and CJK work.
impl gpui_kit::EntityInputHandler for TerminalView {
    fn text_for_range(
        &mut self,
        _range: Range<usize>,
        _adjusted: &mut Option<Range<usize>>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<String> {
        None
    }

    fn selected_text_range(
        &mut self,
        _ignore_disabled_input: bool,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        Some(UTF16Selection {
            range: 0..0,
            reversed: false,
        })
    }

    fn marked_text_range(
        &self,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<Range<usize>> {
        self.marked_text
            .as_ref()
            .map(|text| 0..text.encode_utf16().count())
    }

    fn unmark_text(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        if self.marked_text.take().is_some() {
            cx.notify();
        }
    }

    fn replace_text_in_range(
        &mut self,
        _range: Option<Range<usize>>,
        text: &str,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.marked_text = None;
        self.note_text(text, cx);
        self.terminal.read(cx).input(text.to_owned().into_bytes());
        cx.notify();
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        _range: Option<Range<usize>>,
        new_text: &str,
        _new_selected_range: Option<Range<usize>>,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.marked_text = (!new_text.is_empty()).then(|| new_text.to_owned());
        cx.notify();
    }

    fn bounds_for_range(
        &mut self,
        _range: Range<usize>,
        element_bounds: Bounds<Pixels>,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        // Where the input method's candidate window should appear: at the
        // cursor.
        let terminal = self.terminal.read(cx);
        let (row, col) = {
            let term = terminal.term.lock();
            let cursor = term.grid().cursor.point;
            let offset = term.grid().display_offset() as i32;
            ((cursor.line.0 + offset).max(0) as usize, cursor.column.0)
        };
        let cell = self.geometry.cell;
        Some(Bounds::new(
            gpui_kit::point(
                element_bounds.origin.x + cell.width * col as f32,
                element_bounds.origin.y + cell.height * row as f32,
            ),
            cell,
        ))
    }

    fn character_index_for_point(
        &mut self,
        _point: Point<Pixels>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<usize> {
        None
    }
}

/// Quotes text for a POSIX shell; plain paths stay as they are.
fn shell_quote(text: &str) -> String {
    let plain = !text.is_empty()
        && text
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '/' | '.' | '_' | '-' | '+' | ',' | ':' | '@' | '%' | '='));
    if plain {
        text.to_string()
    } else {
        format!("'{}'", text.replace('\'', "'\\''"))
    }
}

#[cfg(test)]
mod tests {
    use super::shell_quote;

    #[test]
    fn paths_are_quoted_only_when_needed() {
        assert_eq!(shell_quote("/usr/local/bin"), "/usr/local/bin");
        assert_eq!(shell_quote("/Users/me/My Files/a.txt"), "'/Users/me/My Files/a.txt'");
        assert_eq!(shell_quote("it's"), "'it'\\''s'");
        assert_eq!(shell_quote(""), "''");
    }
}
