//! The strips and the gutter ticks of the TSP cards (`tsp_cards`): what the window draws of the nodes that an agent in a terminal pane tells on
//! `OSC 7770`. The cards, their session and their parser are the engine's and draw nothing.

use crate::tsp_cards::{Card, NodeStatus};
use crate::design::{Form, Shaped, Surface as _};
use crate::probe;
use crate::view::{TerminalView, TerminalViewEvent};
use alacritty_terminal::grid::Dimensions;
use gpui_kit::{
    AnyElement, ClipboardItem, Context, FontWeight, InteractiveElement, IntoElement, MouseButton, MouseDownEvent,
    ParentElement, SharedString, Styled, div, prelude::FluentBuilder, px,
};

impl TerminalView {
    /// Toggles the collapsed state of a TSP node card by `id`.
    pub fn toggle_tsp_node(&mut self, id: &str, cx: &mut Context<Self>) {
        self.terminal.update(cx, |terminal, cx| {
            terminal.tsp_mut().toggle_collapsed(id);
            cx.notify();
        });
        cx.notify();
    }

    /// Copies the output of a TSP node (`ToolRun`, `Thinking`, `Compact`) to the clipboard.
    pub fn copy_tsp_node_output(&mut self, id: &str, cx: &mut Context<Self>) {
        let text = self.terminal.read(cx).tsp_node_output(id);
        if let Some(text) = text {
            let chars = text.chars().count();
            cx.write_to_clipboard(ClipboardItem::new_string(text));
            cx.emit(TerminalViewEvent::Copied(chars));
            cx.notify();
        }
    }

    /// Projects active `tsp::Node` items (`TaskRun`, `Subtask`, `ToolRun`, `Thinking`, `Plan`, `Compact`) anchored to
    /// their terminal rows into collapsible native header strips/cards on the terminal gutter/overlay.
    /// Zero-cost when `terminal.tsp()` has no nodes or `terminal.tsp_cards` is disabled.
    pub fn tsp_cards_view(&mut self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let (enabled, empty) = {
            let terminal = self.terminal.read(cx);
            (terminal.tsp_cards, terminal.tsp().is_empty())
        };
        if !enabled || empty {
            if self.had_tsp_cards {
                probe::forget_named("tsp-card-");
                probe::forget_named("tsp-gutter-");
                self.had_tsp_cards = false;
            }
            return Vec::new();
        }
        let cell_h = f32::from(self.geometry.cell.height);
        if cell_h < 1.0 {
            return Vec::new();
        }
        probe::forget_named("tsp-card-");
        probe::forget_named("tsp-gutter-");
        self.had_tsp_cards = true;

        let visible = {
            let terminal = self.terminal.read(cx);
            let (offset, rows, history) = {
                let term = terminal.term.lock();
                (
                    term.grid().display_offset() as i32,
                    term.screen_lines() as i32,
                    term.grid().history_size(),
                )
            };
            terminal.tsp().visible_cards(offset, rows, history)
        };

        let theme = self.theme;
        let mut laid = Vec::new();

        for (at, row, card) in visible {
            let top = row as f32 * cell_h;
            let status_color = match card.status {
                // accent: owed — a running card's status is told in the accent until it has a tone of its own
                NodeStatus::Running => theme.accent,
                NodeStatus::Done => theme.text_dim,
                NodeStatus::Error => theme.danger,
                NodeStatus::Canceled => theme.warn,
            };

            // Gutter tick anchored to the node's terminal row (styled like OSC 133 command blocks).
            let gutter_id = card.id.clone();
            let mark = div()
                .w(px(4.0))
                .h(px((cell_h - 4.0).max(2.0)))
                .shaped(Form::Round)
                .bg(status_color);
            let gutter = div()
                .id(("tsp-gutter", at))
                .absolute()
                .left(px(-8.0))
                .top(px(top))
                .w(px(8.0))
                .h(px(cell_h))
                .flex()
                .items_center()
                .justify_center()
                .cursor_pointer()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _: &MouseDownEvent, _, cx| {
                        cx.stop_propagation();
                        this.toggle_tsp_node(&gutter_id, cx);
                    }),
                )
                .child(mark);
            laid.push(probe::named(gutter, move || format!("tsp-gutter-{at}")).into_any_element());

            // Header strip/card anchored to the node's terminal row.
            laid.push(self.render_tsp_card(at, card, top, cell_h, status_color, cx));
        }

        laid
    }

    fn render_tsp_card(
        &self,
        at: usize,
        card: Card,
        top: f32,
        cell_h: f32,
        status_color: gpui_kit::Hsla,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = self.theme;
        let h = (cell_h - 3.0).max(15.0);
        let pill = |text: String, color: gpui_kit::Hsla, bold: bool| {
            div()
                .h(px(h))
                .px(px(6.0))
                .flex()
                .items_center()
                .shaped(Form::Chip)
                .bg(theme.overlay)
                .edge(&theme, crate::design::Tone::Floating)
                .text_size(px(11.0))
                .text_color(color)
                .when(bold, |d| d.font_weight(FontWeight::SEMIBOLD))
                .child(SharedString::from(text))
        };

        let kind_prefix = match card.kind {
            "tool" => "tool",
            "subtask" => "agent",
            "plan" => "plan",
            "thinking" => "think",
            "compact" => "compact",
            _ => "task",
        };

        let head_label = if card.kind == "plan" || card.kind == "thinking" || card.kind == "compact" {
            card.title.clone()
        } else {
            format!("{kind_prefix}: {}", card.title)
        };

        let copy_id = card.id.clone();
        let collapse_id = card.id.clone();
        let collapse_word = if card.collapsed { "Expand" } else { "Collapse" };
        let show_stop = card.kind == "task" && card.status.is_running();

        let strip = div()
            .id(("tsp-card", at))
            .absolute()
            .right(px(8.0))
            .top(px(top + 1.5))
            .flex()
            .items_center()
            .gap(px(4.0))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(pill(head_label, theme.text, true))
            .child(pill(card.badge.clone(), status_color, false))
            .when_some(card.elapsed.clone(), |row, elapsed| {
                row.child(pill(elapsed, theme.text_dim, false))
            })
            .when(!card.collapsed, |row| {
                row.when_some(card.detail.clone(), |row, detail| {
                    row.child(pill(detail, theme.text_dim, false))
                })
            })
            .when(card.can_copy, |row| {
                let btn = pill("Copy output".to_string(), theme.text_dim, false)
                    .id(("tsp-card-copy", at))
                    .cursor_pointer()
                    .hover(|s| s.bg(theme.pill_hover).text_color(theme.text))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _: &MouseDownEvent, _, cx| {
                            cx.stop_propagation();
                            this.copy_tsp_node_output(&copy_id, cx);
                        }),
                    );
                row.child(probe::named(btn, move || format!("tsp-card-copy-{at}")))
            })
            .when(show_stop, |row| {
                let btn = pill("Stop".to_string(), theme.danger, false)
                    .id(("tsp-card-stop", at))
                    .cursor_pointer()
                    .hover(|s| s.bg(theme.pill_hover))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _: &MouseDownEvent, _, cx| {
                            cx.stop_propagation();
                            this.terminal.update(cx, |terminal, cx| {
                                terminal.stop(cx);
                            });
                        }),
                    );
                row.child(probe::named(btn, move || format!("tsp-card-stop-{at}")))
            })
            .child({
                let btn = pill(collapse_word.to_string(), theme.text_dim, false)
                    .id(("tsp-card-collapse", at))
                    .cursor_pointer()
                    .hover(|s| s.bg(theme.pill_hover).text_color(theme.text))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _: &MouseDownEvent, _, cx| {
                            cx.stop_propagation();
                            this.toggle_tsp_node(&collapse_id, cx);
                        }),
                    );
                probe::named(btn, move || format!("tsp-card-collapse-{at}"))
            });

        probe::named(strip, move || format!("tsp-card-{at}")).into_any_element()
    }
}
