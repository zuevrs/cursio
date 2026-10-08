//! The settings: the choices that are made often, as switches and steppers.
//! Each one is written to `config.toml` as it is made (the rest of the file
//! stays as the user wrote it) and is in effect at once. What is not here is
//! in the file, which is one click away.

use crate::agent_sense;
use crate::config::{self, Config, RailShow, RailSide, ThemeChoice};
use crate::config_edit::Pick;
use crate::field::Field;
use crate::theme::Theme;
use crate::workspace::{round_button, soft_shadow};
use crate::assets;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AppContext as _, ClickEvent, Context, Div, Entity, EventEmitter, FocusHandle, Focusable,
    InteractiveElement, IntoElement, KeyDownEvent, MouseButton, MouseDownEvent, ParentElement,
    Render, SharedString, Stateful, StatefulInteractiveElement, Styled, Window, div, px, white,
};

/// What the settings ask of the window.
pub enum SettingsEvent {
    /// A setting was changed: it is to be written, and put into effect.
    Pick(Pick),
    /// The file is to be opened in an editor.
    OpenFile,
    Close,
}

impl EventEmitter<SettingsEvent> for SettingsView {}

/// The sizes the text can be, and the steps between.
pub const TEXT_SIZES: (f32, f32) = (9.0, 32.0);
/// The seconds an answer can wait to be taken back.
pub const UNDO_SECONDS: (f32, f32) = (0.0, 5.0);
const UNDO_STEP: f32 = 0.5;

const WIDTH: f32 = 580.0;
/// The row under the field of the programs, where a refused name is told.
const NOTE_HEIGHT: f32 = 16.0;

pub struct SettingsView {
    focus: FocusHandle,
    /// What the file says now: what the controls show.
    config: Config,
    /// The theme that is in use, which the keyboard may have chosen: it is
    /// what the controls show, rather than what the file says.
    chosen: ThemeChoice,
    theme: Theme,
    /// What went wrong with the last change, if something did.
    problem: Option<String>,
    program: Entity<Field>,
    /// A program that was typed is not a name that can be followed.
    bad_name: bool,
}

impl SettingsView {
    pub fn new(config: &Config, theme: Theme, chosen: ThemeChoice, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let program = cx.new(|cx| Field::new("A program, like my-agent", theme, 13.0, cx));
        let view = SettingsView {
            focus: cx.focus_handle(),
            config: config.clone(),
            chosen,
            theme,
            problem: None,
            program,
            bad_name: false,
        };
        window.focus(&view.focus, cx);
        view
    }

    /// The file says this now.
    pub fn show(&mut self, config: &Config, chosen: ThemeChoice, cx: &mut Context<Self>) {
        self.config = config.clone();
        self.chosen = chosen;
        self.problem = None;
        cx.notify();
    }

    /// A change could not be made; this says why.
    pub fn fail(&mut self, problem: String, cx: &mut Context<Self>) {
        self.problem = Some(problem);
        cx.notify();
    }

    pub fn set_theme(&mut self, theme: Theme, cx: &mut Context<Self>) {
        if self.theme.appearance != theme.appearance {
            self.theme = theme;
            self.program.update(cx, |field, cx| field.set_theme(theme, cx));
            cx.notify();
        }
    }

    /// Types into the field of the programs, as an input method would.
    pub fn type_text(&mut self, text: &str, cx: &mut Context<Self>) {
        self.program.update(cx, |field, cx| field.type_text(text, cx));
    }

    pub fn take_keyboard(&self, window: &mut Window, cx: &mut gpui_kit::App) {
        window.focus(&self.focus, cx);
    }

    /// What the settings say, for tests.
    pub fn describe(&self) -> String {
        let config = &self.config;
        format!(
            "settings: open\n  theme: {:?}\n  text size: {}\n  copy on select: {}\n  option as meta: {}\n  visual bell: {}\n  notifications: {}\n  rail: {:?} on the {:?}, undo {} s\n  agents: {}\n{}",
            self.chosen,
            config.font.size,
            config.terminal.copy_on_select,
            config.terminal.option_as_meta,
            config.terminal.visual_bell,
            config.notifications.enabled,
            config.rail.show,
            config.rail.side,
            config.rail.undo,
            config.agent_programs.join(", "),
            self.problem.as_ref().map(|problem| format!("  problem: {problem}\n")).unwrap_or_default(),
        )
    }

    fn pick(&mut self, pick: Pick, cx: &mut Context<Self>) {
        self.problem = None;
        cx.emit(SettingsEvent::Pick(pick));
    }

    /// Adds what is typed in the field to the programs that are followed.
    fn add_program(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let typed = self.program.read(cx).text().trim().to_string();
        if typed.is_empty() {
            return;
        }
        if !agent_sense::teachable(&typed) {
            self.bad_name = true;
            cx.notify();
            return;
        }
        self.bad_name = false;
        self.program.update(cx, |field, cx| field.clear(cx));
        window.focus(&self.focus, cx);
        self.pick(Pick::Track(typed), cx);
    }

    fn key_down(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let typing = self.program.read(cx).focus.is_focused(window);
        match event.keystroke.key.as_str() {
            "escape" => {
                if typing && !self.program.read(cx).text().is_empty() {
                    self.bad_name = false;
                    self.program.update(cx, |field, cx| field.clear(cx));
                } else {
                    cx.emit(SettingsEvent::Close);
                }
                cx.stop_propagation();
            }
            "enter" if typing => {
                self.add_program(window, cx);
                cx.stop_propagation();
            }
            _ => {}
        }
    }

    // ---- the controls ------------------------------------------------------

    fn switch(&self, id: &'static str, on: bool, pick: fn(bool) -> Pick, cx: &mut Context<Self>) -> Stateful<Div> {
        let theme = self.theme;
        div()
            .id(id)
            .w(px(38.0))
            .h(px(22.0))
            .flex_none()
            .flex()
            .items_center()
            .px(px(2.0))
            .rounded_full()
            .cursor_pointer()
            .bg(if on { theme.accent } else { theme.text_faint })
            .when(on, |track| track.justify_end())
            .child(
                div()
                    .size(px(18.0))
                    .rounded_full()
                    .bg(white())
                    .shadow(soft_shadow(gpui_kit::black().opacity(0.25), 3.0)),
            )
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.pick(pick(!on), cx)))
    }

    /// Choices of which one is the one, as words in a pill.
    fn segments<T: Copy + PartialEq + 'static>(
        &self,
        id: &'static str,
        options: &[(&'static str, T)],
        current: T,
        pick: fn(T) -> Pick,
        cx: &mut Context<Self>,
    ) -> Div {
        let theme = self.theme;
        div()
            .flex_none()
            .flex()
            .items_center()
            .gap(px(2.0))
            .p(px(2.0))
            .rounded_full()
            .bg(theme.chip)
            .children(options.iter().enumerate().map(|(ix, (label, value))| {
                let (value, active) = (*value, *value == current);
                div()
                    .id((id, ix))
                    .h(px(24.0))
                    .px(px(12.0))
                    .flex()
                    .items_center()
                    .rounded_full()
                    .cursor_pointer()
                    .text_size(px(12.0))
                    .font_weight(gpui_kit::FontWeight::MEDIUM)
                    .when(active, |segment| {
                        segment
                            .bg(theme.pill_active)
                            .border_1()
                            .border_color(theme.pill_active_border)
                            .text_color(theme.text)
                            .shadow(soft_shadow(theme.card_shadow, 4.0))
                    })
                    .when(!active, |segment| {
                        segment.text_color(theme.text_dim).hover(|style| style.bg(theme.pill_hover))
                    })
                    .child(*label)
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.pick(pick(value), cx)))
            }))
    }

    /// A number that goes up and down by a step.
    fn stepper(
        &self,
        id: &'static str,
        shown: String,
        down: Option<Pick>,
        up: Option<Pick>,
        cx: &mut Context<Self>,
    ) -> Div {
        let theme = self.theme;
        let button = |which: usize, label: &'static str, pick: Option<Pick>, cx: &mut Context<Self>| {
            let live = pick.is_some();
            div()
                .id((id, which))
                .size(px(26.0))
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .rounded_full()
                .bg(theme.chip)
                .text_size(px(15.0))
                .text_color(if live { theme.text } else { theme.text_faint })
                .when(live, |button| button.cursor_pointer().hover(|style| style.bg(theme.pill_hover)))
                .child(label)
                .when_some(pick, |button, pick| {
                    button.on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.pick(pick.clone(), cx)))
                })
        };
        div()
            .flex_none()
            .flex()
            .items_center()
            .gap(px(6.0))
            .child(button(0, "\u{2212}", down, cx))
            .child(
                div()
                    .w(px(54.0))
                    .flex()
                    .justify_center()
                    .text_size(px(13.0))
                    .font_weight(gpui_kit::FontWeight::MEDIUM)
                    .text_color(theme.text)
                    .child(SharedString::from(shown)),
            )
            .child(button(1, "+", up, cx))
    }

    fn row(&self, title: &'static str, detail: Option<&'static str>, control: impl IntoElement) -> Div {
        let theme = self.theme;
        div()
            .min_h(px(42.0))
            .py(px(5.0))
            .flex()
            .items_center()
            .gap(px(16.0))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(1.0))
                    .child(
                        div()
                            .text_size(px(13.5))
                            .font_weight(gpui_kit::FontWeight::MEDIUM)
                            .text_color(theme.text)
                            .child(title),
                    )
                    .when_some(detail, |column, detail| {
                        column.child(div().text_size(px(11.5)).text_color(theme.text_faint).child(detail))
                    }),
            )
            .child(control)
    }

    fn section(&self, title: &'static str) -> Div {
        div()
            .pt(px(14.0))
            .pb(px(0.0))
            .text_size(px(11.0))
            .font_weight(gpui_kit::FontWeight::SEMIBOLD)
            .text_color(theme_faint(self.theme))
            .child(title.to_uppercase())
    }

    fn rule(&self) -> Div {
        div().h(px(1.0)).bg(self.theme.card_border)
    }

    fn programs(&self, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let listed = &self.config.agent_programs;
        let chips: Vec<_> = listed.iter().enumerate().map(|(ix, program)| {
            let forget = program.clone();
            div()
                .flex_none()
                .h(px(26.0))
                .pl(px(11.0))
                .pr(px(4.0))
                .flex()
                .items_center()
                .gap(px(4.0))
                .rounded_full()
                .bg(theme.chip)
                .text_size(px(12.5))
                .text_color(theme.text)
                .child(SharedString::from(program.clone()))
                .child(
                    round_button(("forget-agent", ix), assets::CLOSE, theme, 18.0).on_click(cx.listener(
                        move |this, _: &ClickEvent, _, cx| this.pick(Pick::Forget(forget.clone()), cx),
                    )),
                )
        }).collect();
        let field = self.program.clone();
        div()
            .py(px(8.0))
            .flex()
            .flex_col()
            .gap(px(10.0))
            .child(
                div()
                    .text_size(px(11.5))
                    .text_color(theme.text_faint)
                    .child(
                        "Cursio follows the coding agents it knows by name. Programs you add here are \
                         followed too, in the rail and in notifications. Cursio also offers to track \
                         a program that looks like an agent.",
                    ),
            )
            .when(!listed.is_empty(), |column| {
                column.child(div().flex().flex_wrap().gap(px(6.0)).children(chips))
            })
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .child(
                        div()
                            .id("program-field")
                            .flex_1()
                            .min_w_0()
                            .h(px(30.0))
                            .px(px(12.0))
                            .flex()
                            .items_center()
                            .rounded_full()
                            .bg(theme.chip)
                            .border_1()
                            .border_color(if self.bad_name { theme.danger } else { gpui_kit::transparent_black() })
                            .cursor_text()
                            .on_mouse_down(MouseButton::Left, {
                                let focus = self.program.read(cx).focus.clone();
                                move |_: &MouseDownEvent, window, cx| {
                                    window.focus(&focus, cx);
                                    cx.stop_propagation();
                                }
                            })
                            .child(div().flex_1().min_w_0().child(field)),
                    )
                    .child(
                        self.text_button("add-program", "Add", true).on_click(cx.listener(
                            |this, _: &ClickEvent, window, cx| this.add_program(window, cx),
                        )),
                    ),
            )
            // A row of its own under the field, so that nothing moves when a
            // name is refused.
            .child(
                div()
                    .h(px(NOTE_HEIGHT))
                    .px(px(12.0))
                    .text_size(px(11.5))
                    .text_color(theme.danger)
                    .when(self.bad_name, |row| {
                        row.child("That is not the name of a program: letters, digits and - _ . + only.")
                    }),
            )
    }

    fn text_button(&self, id: &'static str, label: &'static str, primary: bool) -> Stateful<Div> {
        let theme = self.theme;
        div()
            .id(id)
            .h(px(30.0))
            .px(px(16.0))
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .rounded_full()
            .cursor_pointer()
            .text_size(px(12.5))
            .font_weight(gpui_kit::FontWeight::MEDIUM)
            .when(primary, |this| this.bg(theme.accent).text_color(white()).hover(|style| style.opacity(0.88)))
            .when(!primary, |this| {
                this.bg(theme.chip).text_color(theme.text_dim).hover(|style| style.bg(theme.pill_hover))
            })
            .child(label)
    }
}

fn theme_faint(theme: Theme) -> gpui_kit::Hsla {
    theme.text_faint
}

impl Focusable for SettingsView {
    fn focus_handle(&self, _: &gpui_kit::App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for SettingsView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme;
        let viewport = window.viewport_size();
        let height = (f32::from(viewport.height) * 0.9).min(740.0);
        let config = self.config.clone();
        let size = config.font.size;
        let undo = config.rail.undo;
        let place = crate::install::shown(&config::config_path());

        let theme_choice = self.segments(
            "theme",
            &[("Auto", ThemeChoice::Auto), ("Light", ThemeChoice::Light), ("Dark", ThemeChoice::Dark)],
            self.chosen,
            Pick::Theme,
            cx,
        );
        let text_size = self.stepper(
            "size",
            format!("{size:.0} pt"),
            (size - 1.0 >= TEXT_SIZES.0).then_some(Pick::FontSize(size - 1.0)),
            (size + 1.0 <= TEXT_SIZES.1).then_some(Pick::FontSize(size + 1.0)),
            cx,
        );
        let copy = self.switch("copy-on-select", config.terminal.copy_on_select, Pick::CopyOnSelect, cx);
        let meta = self.switch("option-as-meta", config.terminal.option_as_meta, Pick::OptionAsMeta, cx);
        let bell = self.switch("visual-bell", config.terminal.visual_bell, Pick::VisualBell, cx);
        let notifications = self.switch("notifications", config.notifications.enabled, Pick::Notifications, cx);
        let show = self.segments(
            "rail-show",
            &[("Auto", RailShow::Auto), ("Always", RailShow::Always), ("Never", RailShow::Never)],
            config.rail.show,
            Pick::RailShow,
            cx,
        );
        let side = self.segments(
            "rail-side",
            &[("Left", RailSide::Left), ("Right", RailSide::Right)],
            config.rail.side,
            Pick::RailSide,
            cx,
        );
        let undo_stepper = self.stepper(
            "undo",
            if undo <= 0.0 { "Off".to_string() } else { format!("{undo:.1} s") },
            (undo - UNDO_STEP >= UNDO_SECONDS.0).then_some(Pick::RailUndo(undo - UNDO_STEP)),
            (undo + UNDO_STEP <= UNDO_SECONDS.1).then_some(Pick::RailUndo(undo + UNDO_STEP)),
            cx,
        );
        let programs = self.programs(cx);
        let mono = SharedString::from(config.font.family.clone());

        let body = div()
            .id("settings-body")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .px(px(24.0))
            .pb(px(10.0))
            .flex()
            .flex_col()
            .child(self.section("Appearance"))
            .child(self.row("Theme", Some("Auto follows the system when Cursio opens"), theme_choice))
            .child(self.rule())
            .child(self.row("Text size", Some("What every pane uses, and \u{2318}0 goes back to"), text_size))
            .child(self.section("Terminal"))
            .child(self.row("Copy on select", Some("What the mouse selects is copied as soon as you let go"), copy))
            .child(self.rule())
            .child(self.row("Option as Meta", Some("Option sends Escape-prefixed keys, as shells expect"), meta))
            .child(self.rule())
            .child(self.row("Visual bell", Some("The pane flashes when a program rings the bell"), bell))
            .child(self.section("Agents"))
            .child(self.row("Notifications", Some("Tell you when an agent waits for you, or a command ends"), notifications))
            .child(self.rule())
            .child(self.row("Rail", Some("The pill with your agents at the edge of the screen"), show))
            .child(self.rule())
            .child(self.row("Rail side", None, side))
            .child(self.rule())
            .child(self.row("Take an answer back for", Some("An answer picked on the card waits, and Esc takes it back"), undo_stepper))
            .child(self.section("Programs that are agents"))
            .child(programs);

        div()
            .id("settings")
            .key_context("Settings")
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .occlude()
            .flex()
            .justify_center()
            .items_start()
            .pt(px((f32::from(viewport.height) * 0.05).max(24.0)))
            .bg(theme.scrim)
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::key_down))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|_, _: &MouseDownEvent, _, cx| cx.emit(SettingsEvent::Close)),
            )
            .child(
                div()
                    .w(px(WIDTH))
                    .max_w(gpui_kit::relative(0.94))
                    .h(px(height))
                    .flex()
                    .flex_col()
                    .overflow_hidden()
                    .rounded(px(18.0))
                    .bg(theme.overlay)
                    .border_1()
                    .border_color(theme.overlay_border)
                    .shadow(soft_shadow(gpui_kit::black().opacity(0.28), 48.0))
                    // A click inside is not a click on the scrim; it takes the
                    // keyboard back from the field.
                    .on_mouse_down(MouseButton::Left, cx.listener(|this, _: &MouseDownEvent, window, cx| {
                        window.focus(&this.focus, cx);
                        cx.stop_propagation();
                    }))
                    .child(
                        div()
                            .h(px(58.0))
                            .flex_none()
                            .pl(px(24.0))
                            .pr(px(14.0))
                            .flex()
                            .items_center()
                            .gap(px(10.0))
                            .child(
                                div()
                                    .flex_1()
                                    .text_size(px(16.0))
                                    .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                                    .text_color(theme.text)
                                    .child("Settings"),
                            )
                            .child(
                                round_button("settings-close", assets::CLOSE, theme, 28.0)
                                    .on_click(cx.listener(|_, _: &ClickEvent, _, cx| cx.emit(SettingsEvent::Close))),
                            ),
                    )
                    .child(div().h(px(1.0)).flex_none().bg(theme.overlay_border))
                    .child(body)
                    .child(div().h(px(1.0)).flex_none().bg(theme.overlay_border))
                    .when_some(self.problem.clone(), |card, problem| {
                        card.child(
                            div()
                                .flex_none()
                                .px(px(24.0))
                                .py(px(8.0))
                                .max_h(px(90.0))
                                .overflow_hidden()
                                .text_size(px(11.5))
                                .text_color(theme.danger)
                                .child(SharedString::from(problem)),
                        )
                    })
                    .child(
                        div()
                            .h(px(54.0))
                            .flex_none()
                            .px(px(24.0))
                            .flex()
                            .items_center()
                            .gap(px(12.0))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .overflow_hidden()
                                    .whitespace_nowrap()
                                    .text_ellipsis()
                                    .font_family(mono)
                                    .text_size(px(11.0))
                                    .text_color(theme.text_faint)
                                    .child(SharedString::from(place)),
                            )
                            .child(
                                self.text_button("open-config", "Open config.toml", false)
                                    .on_click(cx.listener(|_, _: &ClickEvent, _, cx| cx.emit(SettingsEvent::OpenFile))),
                            ),
                    ),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_steps_stay_inside_what_is_allowed() {
        assert!(TEXT_SIZES.0 < TEXT_SIZES.1 && UNDO_SECONDS.0 < UNDO_SECONDS.1);
        // Zero is where the undo is off, and a step lands on it.
        assert_eq!(UNDO_SECONDS.0 % UNDO_STEP, 0.0);
    }

}
