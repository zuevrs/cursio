//! The line that a plugin puts under the field of a Thread (`composer.line`, b2607): DATA that the window was given (words, an icon, a tone, a tip and a command), drawn in the strip
//! under the field after what the Thread says of itself, in the quiet ink of that strip, and never anything that the plugin drew. A plugin that runs has at most one; the window hands
//! the Threads the lines of the plugins that run (`workspace::plugin_places`), and none while it shows another Computer.
//!
//! The shape follows the line of the subscription beside it (`limits_strip`): ONE dim line of 11 points at the height of the strip's chips, with no box at rest, and the same rule for the
//! empty Thread, which has none: the field stands alone there, and the line that a plugin sets a moment after the window opened must not be what moves it. A line that has a command is a
//! button (a stop of the Tab key; a press is `ChatEvent::PluginAction`, so the window runs the plugin's command for this pane and nothing is typed or sent for the person); one that has
//! none is words with a tooltip. The words are cut to what the strip has room for and the tooltip has them whole; a line is never drawn with a picture.

use super::*;
use crate::design::{Form, Shaped};

/// The most of the strip that one line may take: a longer one is cut with an ellipsis (its tooltip has the words whole), so that the chips of the strip never lose their room to it.
const LINE_MAX: f32 = 360.0;

/// What the scripts call a line: `chat-plugin-line-ID`.
const PROBE: &str = "chat-plugin-line-";

/// A line that a plugin put under the field of a Thread, as the window tells the chat of it: whose it is, what it says (cut for the strip), what its tooltip says, its picture, how it
/// looks and what a press runs.
#[derive(Clone, Debug, PartialEq)]
pub struct PluginLine {
    pub plugin: String,
    /// The name of the plugin, which the tooltip says the line is whose.
    pub plugin_name: String,
    pub words: String,
    /// What the tooltip says: the plugin's `tip`, or else the words.
    pub tip: String,
    pub icon: Option<&'static str>,
    pub look: crate::rail::Look,
    /// The plugin's command that a press runs for this pane; none for a line that is only said.
    pub command: Option<String>,
}

impl PluginLine {
    /// What the scripts call it: `ctl chat-plugin-line-ID`.
    pub fn probe(&self) -> String {
        format!("{PROBE}{}", self.plugin)
    }
}

impl ChatView {
    /// The lines that plugins put under the field: the window tells them when the plugins change, when a plugin changes its line and when the chat is made.
    pub fn set_plugin_lines(&mut self, lines: Vec<PluginLine>, cx: &mut Context<Self>) {
        if self.plugin_lines != lines {
            self.plugin_lines = lines;
            cx.notify();
        }
    }

    /// The lines as the chips that close the strip under the field, in the order of the plugins. None while the Thread is empty (see the top of this file), and the name of a line that
    /// is not drawn is let go of, so that a script does not find a box that is not there.
    pub(super) fn plugin_line_chips(&mut self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        forget_named(PROBE);
        if self.plugin_lines.is_empty() || self.states.read(cx).fresh(cx) {
            return Vec::new();
        }
        let theme = self.theme;
        let quiet = dim(theme);
        let bare = theme.pill_hover.opacity(0.0);
        let mut chips = Vec::with_capacity(self.plugin_lines.len());
        for (at, line) in self.plugin_lines.iter().enumerate() {
            // The words are in the strip's own ink unless the plugin chose a tone, and then in the ink that a word of that tone is read in (`rail_ui::word_tone`, never a dot's colour).
            let ink = match line.look {
                crate::rail::Look::Idle => quiet,
                look => crate::rail_ui::word_tone(look, &theme),
            };
            let body = div()
                .min_w_0()
                .flex()
                .items_center()
                .gap(px(S1))
                .children(line.icon.map(|icon| glyph(icon, crate::controls::ICON_SMALL, ink)))
                .child(div().min_w_0().truncate().child(SharedString::from(line.words.clone())));
            let tip = widgets::tip_with(line.tip.clone(), tr_f!("Plugin \u{b7} {name}", name = line.plugin_name), theme);
            let chip = match line.command.clone() {
                Some(command) => {
                    let plugin = line.plugin.clone();
                    let look = ButtonCustomVariant::new(cx).color(bare).foreground(ink).hover(theme.pill_hover).active(crate::design::press(&theme));
                    let button = Button::new(("chat-plugin-line-button", at))
                        .custom(look)
                        .compact()
                        .with_size(Size::XSmall)
                        .min_w_0()
                        .max_w(px(LINE_MAX))
                        .h(px(CHIP))
                        .px(px(S2))
                        .shaped(Form::Chip)
                        .text_size(px(META))
                        .tab_stop(true)
                        .key_context(crate::controls::stop_context(format!("{PROBE}{plugin}")))
                        .on_click(cx.listener(move |_, _: &ClickEvent, _, cx| {
                            cx.emit(ChatEvent::PluginAction { plugin: plugin.clone(), action: command.clone() });
                        }))
                        .child(body);
                    div().id(("chat-plugin-line", at)).min_w_0().max_w(px(LINE_MAX)).flex().tooltip(tip).child(button)
                }
                None => div()
                    .id(("chat-plugin-line", at))
                    .min_w_0()
                    .max_w(px(LINE_MAX))
                    .h(px(CHIP))
                    .px(px(S2))
                    .flex()
                    .items_center()
                    .text_size(px(META))
                    .text_color(ink)
                    .tooltip(tip)
                    .child(body),
            };
            chips.push(named(chip, || line.probe()).into_any_element());
        }
        chips
    }
}
