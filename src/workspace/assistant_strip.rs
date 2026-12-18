//! The assistants at the foot of the tab list: ONE quiet line for each assistant that is in use, between the rows of the tabs and the standing agents, which it is made like (`standing_strip`, `list_limits`):
//! the assistant's mark, its name, and at the right how it stands. A press opens its Thread, or brings back the one that is open (`talk_to_assistant`); a press on the one whose Thread is in front goes back
//! to the place before it. A right press opens its menu (`Edit...`, `Put away`).
//!
//! HOW IT STANDS is what every row of the window says with the same marks (`rail::Look`): a ring that turns while its agent works, a dot that asks for the person, a dot that says it finished and a red one
//! that says it failed. Where its agent cannot be used the right of the row says the one thing to do about it (`Sign in`, `Install it`) in the ink of a warning, and a press does that thing.
//!
//! WHEN IT IS THERE: only where the person has made an assistant, never in the window of another Computer (the assistants are this Mac's), and at most `MOST` lines, in the order of the names; the others are
//! behind one line that opens the list. The strip is as tall as its lines (`height`) and takes nothing where there are none, so nothing of the list moves for a person who has none.

use super::assistants::{look_of, next_words};
use super::list_limits::{LINE, TOP, WORDS};
use super::sidebar::FOOT_SIDE;
use super::*;
use crate::assistants::agent::Next;
use crate::assistants::id::AssistantId;
use crate::assistants::lines::{Line, Pulse};
use crate::design::{self, Form, Tone};
use crate::rail_ui;

/// How many assistants the strip names: the first of them in the order of the names. A person who has more finds the rest in the list that the last line opens.
pub(super) const MOST: usize = 4;

/// How many rows the strip has for `lines` assistants: each of the first `MOST`, and one that opens the list for the rest.
fn rows_for(lines: usize) -> usize {
    lines.min(MOST) + usize::from(lines > MOST)
}

/// How tall the strip is for `lines` assistants: nothing where there are none.
pub(super) fn height(lines: usize) -> f32 {
    match rows_for(lines) {
        0 => 0.0,
        rows => TOP + rows as f32 * LINE,
    }
}

/// How wide the mark at the left of a row is: where the ring that turns and the dots stand in the same box as the mark of an idle one, so that nothing moves when a row changes.
const MARK: f32 = 12.0;
/// How large the dot of a row that asks, finished or failed is.
const DOT: f32 = 7.0;
/// How wide the room is that a row keeps at its end for the `...` that its menu opens.
const MORE: f32 = 20.0;
/// How much more readily the word at the right of a twin's row gives up its width than the name does (the way `chat_ui/newroom.rs` orders what gives way): all of it goes before any of the name.
const RIGHT_GIVES_FIRST: f32 = 1_000.0;

impl Workspace {
    /// The strip under the tabs: a line for each of `lines`, named `side-assistants` and, for each, `side-assistant-NAME`. None where there is no line, and then no name is left behind.
    pub(super) fn assistant_strip(&self, lines: &[Line], cx: &mut Context<Self>) -> Option<gpui_kit::AnyElement> {
        if lines.is_empty() {
            return None;
        }
        let mut rows: Vec<gpui_kit::AnyElement> = lines.iter().take(MOST).map(|line| self.assistant_row(line, cx)).collect();
        if lines.len() > MOST {
            rows.push(self.assistant_more_row(lines.len() - MOST, cx));
        }
        let strip = div().flex_none().w_full().px(px(FOOT_SIDE)).pt(px(TOP)).flex().flex_col().children(rows);
        Some(probe::named(strip, || "side-assistants".to_string()).into_any_element())
    }

    /// The mark at the left of a row: the assistant's own while it is quiet, and the look of the rail's rows while its Thread is at work, asks for the person, is done or failed.
    fn assistant_mark(&self, pulse: Pulse, stem: &str) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let look = look_of(pulse);
        let inside = match pulse {
            Pulse::Quiet => glyph(assets::BOT, controls::ICON_SMALL, theme.text_faint).into_any_element(),
            Pulse::Working => widgets::spinner(MARK - 1.0, rail_ui::tone(look, &theme), SharedString::from(format!("{stem}-working"))),
            Pulse::Waiting | Pulse::Done | Pulse::Failed => widgets::dot(rail_ui::tone(look, &theme), DOT).into_any_element(),
        };
        div().flex_none().w(px(MARK)).h(px(MARK)).flex().items_center().justify_center().child(inside).into_any_element()
    }

    /// One line of the strip.
    fn assistant_row(&self, line: &Line, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let stem = format!("side-assistant-{}", line.id.as_str());
        let look = look_of(line.pulse);
        // What is said at the right: what to do where the agent cannot be used, else how the Thread stands where that is news, else the agent that it talks with.
        let (right, ink) = match (&line.repair, line.pulse) {
            (Some(blocked), _) => (next_words(blocked.next).to_string(), theme.warn),
            (None, Pulse::Quiet) => (line.agent.clone(), theme.text_faint),
            (None, _) => (look.word().to_string(), rail_ui::word_tone(look, &theme)),
        };
        // Two assistants of one name are told apart by whose they are.
        let twin = line.twin;
        let whose = twin.then(|| super::assistants::whose_words(line.reach, &line.place));
        let title = match &whose {
            Some(whose) => format!("{} \u{b7} {whose}", line.name),
            None => line.name.clone(),
        };
        // What a script presses it by: the name, with whose it is where two share one.
        let named = format!("side-assistant-{}", probe::slug(&title, || "assistant".to_string()));
        let tip = {
            let mut said = vec![tr_f!("Opens its Thread with {agent}", agent = line.agent)];
            if let Some(blocked) = &line.repair {
                said.insert(0, super::assistants::why_words(&blocked.why, &line.agent));
            }
            said.join(". ")
        };
        let (id, repair) = (line.id.clone(), line.repair.as_ref().map(|blocked| blocked.next));
        let (menu_id, revision) = (line.id.clone(), line.revision);
        // The `...` that opens the same menu as a right press does, shown while the pointer is on the row: where the menu is, and that it is there, is no secret of the right button. Its room is
        // kept at rest, so that nothing of the row moves when it comes.
        let more = {
            let (more_id, button) = (line.id.clone(), SharedString::from(format!("{stem}-more")));
            let button = controls::small_button(button, assets::MORE, theme)
                .on(Tone::Ground)
                .tip_said(tr!("More"), None)
                .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                    cx.stop_propagation();
                    this.open_assistant_menu(more_id.clone(), revision, event.position(), window, cx);
                }));
            let held = div()
                .flex_none()
                .w(px(MORE))
                .h(px(LINE))
                .flex()
                .items_center()
                .justify_end()
                .opacity(0.0)
                .group_hover(stem.clone(), |style| style.opacity(1.0))
                .child(button);
            let slug = probe::slug(&title, || "assistant".to_string());
            probe::named(held, move || format!("assistant-more-{slug}"))
        };
        let row = div()
            .id(SharedString::from(stem.clone()))
            .group(stem.clone())
            .w_full()
            .h(px(LINE))
            .flex()
            .items_center()
            .gap(px(design::SM))
            .shaped(Form::Control)
            .cursor_pointer()
            .map(|row| crate::controls::fade_fill(row, design::hover(&theme, Tone::Ground)))
            .child(self.assistant_mark(line.pulse, &stem))
            // Where two share one name, what tells them apart is the last thing a narrow row gives up: the word at the right gives way first, then the name, cut at its end, and whose it is stays whole.
            .child(
                div()
                    .min_w_0()
                    .flex()
                    .overflow_hidden()
                    .text_size(px(WORDS))
                    .text_color(theme.text_dim)
                    .map(|words| if twin { words.flex_grow(1.0).flex_shrink(1.0) } else { words.flex_1() })
                    .child(div().min_w_0().truncate().child(SharedString::from(line.name.clone())))
                    .children(whose.map(|whose| div().flex_none().whitespace_nowrap().child(SharedString::from(format!(" \u{b7} {whose}"))))),
            )
            .child(
                div()
                    .max_w(px(96.0))
                    .truncate()
                    .text_size(px(WORDS))
                    .text_color(ink)
                    .map(|label| if twin { label.flex_grow(0.0).flex_shrink(RIGHT_GIVES_FIRST).min_w_0() } else { label.flex_none() })
                    .child(SharedString::from(right)),
            )
            .child(more)
            .tooltip(widgets::tip_with(title, tip, theme))
            .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                cx.stop_propagation();
                match repair {
                    Some(next) => this.assistant_press_repair(&id, next, window, cx),
                    None => {
                        this.assistants.asked_at = Some(event.position());
                        this.talk_to_assistant(id.as_str(), window, cx);
                        this.assistants.asked_at = None;
                    }
                }
            }))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                    cx.stop_propagation();
                    this.open_assistant_menu(menu_id.clone(), revision, event.position, window, cx);
                }),
            );
        // A stop of the Tab key, pressed by Return and Space as by a click: the rows of the assistants are reached and opened from the keyboard.
        let handle = self.assistants.stop_of(line.id.as_str(), cx);
        let row = controls::key_stop(row, &handle, named.clone(), &theme);
        probe::named(row, move || named).into_any_element()
    }

    /// The last line, where there are more assistants than the strip names: it opens the list of all of them.
    fn assistant_more_row(&self, more: usize, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let words = tr_f!("{count} more\u{2026}", count = more);
        let row = div()
            .id("side-assistants-more")
            .w_full()
            .h(px(LINE))
            .flex()
            .items_center()
            .gap(px(design::SM))
            .shaped(Form::Control)
            .cursor_pointer()
            .map(|row| crate::controls::fade_fill(row, design::hover(&theme, Tone::Ground)))
            .child(div().flex_none().w(px(MARK)))
            .child(div().flex_1().min_w_0().truncate().text_size(px(WORDS)).text_color(theme.text_faint).child(SharedString::from(words)))
            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                cx.stop_propagation();
                this.open_assistant_list(window, cx);
            }));
        let handle = self.assistants.stop_of("more", cx);
        let row = controls::key_stop(row, &handle, "side-assistants-more", &theme);
        probe::named(row, || "side-assistants-more".to_string()).into_any_element()
    }

    /// A press on a row whose agent cannot be used: the one thing to do about it.
    fn assistant_press_repair(&mut self, id: &AssistantId, next: Next, window: &mut Window, cx: &mut Context<Self>) {
        let key = self.assistants_seen().snapshot.get(id).map(|one| one.talks.agent.clone()).unwrap_or_default();
        self.assistant_repair(id, next, &key, window, cx);
    }

    /// The menu of a row: change it, make another like it, or put it away. `revision` is what it was when the row was drawn: a change from somewhere else meanwhile is refused and said.
    pub(super) fn open_assistant_menu(&mut self, id: AssistantId, revision: u64, at: gpui_kit::Point<gpui_kit::Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        let (theme, this) = (self.theme, cx.entity().downgrade());
        let popup = crate::controls::build_menu(window, cx, Some(240.0), move |menu, _, _| {
            let (notes, notes_id) = (this.clone(), id.clone());
            let (edit, like, put) = (this.clone(), this.clone(), this.clone());
            let (edit_id, like_id, put_id) = (id.clone(), id.clone(), id.clone());
            menu.min_w(px(180.0))
                .item(
                    crate::controls::menu_item(move |_, _| {
                        let look = controls::MenuLook { icon: Some(assets::PENCIL), ..Default::default() };
                        probe::named(controls::menu_line(tr!("Edit\u{2026}"), look, true, theme), || "assistant-menu-edit".to_string())
                    })
                    .on_click(move |_, window, cx| {
                        edit.update(cx, |this, cx| {
                            this.close_tab_menu(window, cx);
                            this.open_assistant_sheet(Some(edit_id.clone()), window, cx);
                        })
                        .ok();
                    }),
                )
                .item(
                    crate::controls::menu_item(move |_, _| {
                        let look = controls::MenuLook { icon: Some(assets::BOOK), ..Default::default() };
                        probe::named(controls::menu_line(tr!("Decisions"), look, true, theme), || "assistant-menu-decisions".to_string())
                    })
                    .on_click(move |_, window, cx| {
                        notes.update(cx, |this, cx| {
                            this.close_tab_menu(window, cx);
                            this.open_assistant_notes(notes_id.clone(), super::assistant_notes::View::Decisions, window, cx);
                        })
                        .ok();
                    }),
                )
                .item(
                    crate::controls::menu_item(move |_, _| {
                        let look = controls::MenuLook { icon: Some(assets::PLUS), ..Default::default() };
                        probe::named(controls::menu_line(tr!("Make another like it\u{2026}"), look, true, theme), || "assistant-menu-like".to_string())
                    })
                    .on_click(move |_, window, cx| {
                        like.update(cx, |this, cx| {
                            this.close_tab_menu(window, cx);
                            this.open_assistant_sheet_like(like_id.clone(), window, cx);
                        })
                        .ok();
                    }),
                )
                .item(
                    crate::controls::menu_item(move |_, _| {
                        let look = controls::MenuLook { icon: Some(assets::ARCHIVE), ..Default::default() };
                        probe::named(controls::menu_line(tr!("Put away"), look, true, theme), || "assistant-menu-put-away".to_string())
                    })
                    .on_click(move |_, window, cx| {
                        put.update(cx, |this, cx| {
                            this.close_tab_menu(window, cx);
                            this.archive_assistant(&put_id, revision, cx);
                        })
                        .ok();
                    }),
                )
        });
        self.show_tab_menu("assistant-menu", None, at, popup, window, cx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_strip_is_as_tall_as_its_rows_and_takes_no_room_where_there_are_none() {
        assert_eq!(height(0), 0.0, "nothing of the list moves for a person who has none");
        assert_eq!(height(1), TOP + LINE);
        assert_eq!(height(MOST), TOP + MOST as f32 * LINE);
        assert_eq!(height(MOST + 1), TOP + (MOST + 1) as f32 * LINE, "the rest are one line that opens the list");
        assert_eq!(height(MOST + 40), height(MOST + 1), "the strip does not grow with the number of assistants");
    }
}
