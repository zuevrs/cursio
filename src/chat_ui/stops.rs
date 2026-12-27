//! The stops of the Tab key that the conversation makes for itself: a row or a word that a click opens (the `more` of an error, a file of
//! the card of what changed, the send button) is a plain element, which the keyboard cannot reach until it has a focus handle that lives
//! from one frame to the next. The buttons of the library keep theirs; these are kept here, by name.

use super::*;

/// What the pointer is on (a diagram that was pressed) stands first in the menu of a message; the group of the lines that copy has the number that `msg_menu_group` gives `Copy`.
const MSG_MENU_POINTER: u8 = 0;
const MSG_MENU_COPY: u8 = 2;
/// The group of the lines that carry the message on: a fork, a review, the quote into the Thread, and the Automation that is drafted from it.
const MSG_MENU_ON: u8 = 3;

/// The group of the menu of a message that a line stands in (`None` is `Edit message`): what is done with the message now (edit it, say it now), what is copied of it, what carries it
/// on (a fork, a review, the quote into the Thread), and last, apart, the line that takes the Thread back to it (`controls::grouped` draws the one line between two groups).
fn msg_menu_group(action: Option<crate::chat_msgs::Action>) -> u8 {
    use crate::chat_msgs::Action;
    match action {
        None | Some(Action::SendNow) => 1,
        Some(Action::Copy) => MSG_MENU_COPY,
        Some(Action::Fork | Action::Review | Action::AddToThread) => MSG_MENU_ON,
        Some(Action::Revert) => 4,
    }
}

/// The item that the stop called `name` was asked for by its number, for the stops that a row makes for itself (`msg-row-12`, `tool-open-12`, `thought-open-12`, `chat-fold-12`, and the
/// handle that says the keyboard is among the words of a row, which has `#group` after the name). None for the Thread's own stops (the send button, the bar of the find) and for those that
/// are named by a call's id: they stay.
pub(super) fn item_of_stop(name: &str) -> Option<usize> {
    let name = name.strip_suffix("#group").unwrap_or(name);
    ["msg-row-", "tool-open-", "thought-open-", "chat-fold-"].iter().find_map(|prefix| name.strip_prefix(prefix)).and_then(|rest| rest.parse().ok())
}

/// The word that the window puts in the key context of its root while Escape has something of the window's own to put away before it is the agent's (the tabs that are chosen, a list or a strip
/// that was brought). The field of a Thread is asked for Escape before the window's own handlers hear the key; with this word in the context it leaves the key to them, and the press that
/// meant "let go of these" does not stop the agent that works.
pub(crate) const WINDOW_ESCAPE: &str = stringify!(WindowEscape);

/// Whether the window that holds the Thread has something of its own for Escape to put away first (`WINDOW_ESCAPE`).
pub(super) fn window_has_the_escape(window: &Window) -> bool {
    window.context_stack().iter().any(|context| context.contains(WINDOW_ESCAPE))
}

impl ChatView {
    /// Lets go of the stops of the rows that are above the item `from`: those rows are not built, and a stop is made again, by its name, where its row is built (`stop_handle`).
    pub(super) fn let_go_of_stops_above(&self, from: usize) {
        self.stops.borrow_mut().retain(|name, _| item_of_stop(name).is_none_or(|at| at >= from));
    }

    /// The focus handle of the stop called `name`, made on the first ask and the same on every later one, so that the keyboard stays on
    /// the stop while the rows are drawn again. The name is what a script and `controls::stop_here` call the stop.
    pub(crate) fn stop_handle(&self, name: &str, cx: &App) -> FocusHandle {
        let mut stops = self.stops.borrow_mut();
        // The handle is there in every frame but the first: it is found by the name that is given, and no string is made for it.
        if let Some(handle) = stops.get(name) {
            return handle.clone();
        }
        stops.entry(name.to_string()).or_insert_with(|| cx.focus_handle().tab_stop(true)).clone()
    }

    /// A handle that is no stop and is only there to say that the keyboard is among what is under it: the words that show where the pointer
    /// is on a row (`group_hover`) show where the keyboard is on it as well (`in_focus`), as `cards::pointed_fade` does for a message.
    pub(super) fn group_handle(&self, name: &str, cx: &App) -> FocusHandle {
        self.stops.borrow_mut().entry(format!("{name}#group")).or_insert_with(|| cx.focus_handle()).clone()
    }

    /// Takes the keyboard back to the field to write in, from a stop of the conversation that it was on: Escape is one step back, and the
    /// field is where it came from. False where the keyboard is not on a stop of ours (the field has it, a card that asks has it, a menu
    /// is open: those have an Escape of their own), so that the key goes on to whoever may use it.
    pub(super) fn step_back_to_field(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(here) = crate::controls::stop_here(window) else { return false };
        if self.focus.contains_focused(window, cx) || self.ask.focus.contains_focused(window, cx) {
            return false;
        }
        // On an arrow or the close of the bar of the find, Escape shuts the bar, as it does from the bar's own field: it is what the
        // keyboard opened, and `close_find` gives the keyboard back to the field. (The button that opened the bar is in the pane's head now,
        // and is no stop of the Thread.)
        if self.find.is_open() && here.starts_with("chat-find-") {
            self.close_find(window, cx);
            return true;
        }
        window.focus(&self.focus, cx);
        cx.notify();
        true
    }

    pub(crate) fn follow_source(&self, ix: usize, cx: &App) -> Option<crate::assistant_tasks::follow::FollowSource> {
        if self.space_is_up() || self.editing.is_some() || self.composing.get() || self.delegate_pending(cx) {
            return None;
        }
        let target = self.assistant_page.target.as_ref()?;
        let owner = self.space_owner()?;
        if target.assistant.as_str() != owner {
            return None;
        }
        let terminal = self.terminal.read(cx);
        let log = terminal.chat()?;
        let now = chat_msgs::Now::of(log);
        if !now.open || now.busy || log.asked().is_some() || chat_msgs::in_flight(log, ix) {
            return None;
        }
        let (words, report) = match log.items.get(ix)? {
            Item::Said(words) => (words, None),
            Item::Report { state: crate::wire::AgentState::Done, task_key: Some(key), said, .. } => (said, Some(key.clone())),
            _ => return None,
        };
        if words.trim().is_empty() {
            return None;
        }
        Some(crate::assistant_tasks::follow::FollowSource {
            owner: owner.to_owned(),
            scope: terminal.draft_scope()?.to_owned(),
            profile: self.resume_draft_owner(cx)?,
            binding: target.binding.as_deref()?.to_owned(),
            project: target.project.as_str().to_owned(),
            thread: terminal.session()?.to_owned(),
            item: ix,
            revision: crate::sha256::hex(words.as_bytes()),
            report,
        })
    }

    pub(crate) fn draft_follow(&mut self, source: &crate::assistant_tasks::follow::FollowSource, window: &mut Window, cx: &mut Context<Self>) {
        if !self.follow_source(source.item, cx).is_some_and(|now| source.accepts(&now)) {
            self.quiet_once(&super::plugin_acts::message_changed_words(), cx);
            return;
        }
        let Some(item) = self.terminal.read(cx).chat().and_then(|log| log.items.get(source.item)) else { return };
        let words = match item {
            Item::Said(words) => words,
            Item::Report { said, .. } => said,
            _ => return,
        };
        let quote = chat_msgs::quote(words);
        if !self.composer.read(cx).value().ends_with(&quote) {
            self.add_text(&quote, window, cx);
        }
        window.focus(&self.focus, cx);
    }

    /// Opens the right-click / `ContextMenu` menu for the message at `ix` if it has actions.
    pub(super) fn open_msg_menu(
        &mut self,
        ix: usize,
        at: gpui_kit::Point<gpui_kit::Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // A press on a diagram has its card tell the row (`visual::take_press`), whatever the message has besides: the menu has a line for it.
        let diagram = super::visual::take_press(at);
        let follow = self.follow_source(ix, cx).filter(|source| source.report.is_none());
        let Some((actions, can_edit, request, markdown, range, automate)) = self.terminal.read(cx).chat().and_then(|log| {
            let item = log.items.get(ix)?;
            let now = chat_msgs::Now::of(log);
            let mut actions = chat_msgs::actions(item, chat_msgs::in_flight(log, ix), now);
            // The same `Ask an agent to review…` that the strip under the answer has (`cards::strip_facts`).
            if cards::turn_end(&log.items, log.history, !now.busy, ix).is_some_and(|end| self.review_is_offered(log, end)) {
                actions.push(Action::Review);
            }
            // And the `Add to the Thread` that the button under a finished answer of a side has, in the same place after Copy (`cards::strip_facts`).
            self.offer_add_to_thread(&mut actions, item, chat_msgs::in_flight(log, ix), cx);
            let can_edit = matches!(item, Item::User { .. }) && edit_box::editable(item, &now);
            // The turn that failed has a door to the id of its request in the menu of each of its messages, or says that the service gave none.
            let request = chat_msgs::request_line(&log.items, ix, |at| log.author_of(at), crate::limits::now());
            // What the agent said has a second form of Copy, the Markdown it wrote it in; the first form is the words as the window shows them.
            let markdown = chat_msgs::copy_markdown(item).is_some();
            // A message begins a range of messages to copy, and ends one that was begun (`range_copy.rs`).
            let range = self.range_offers(item);
            // The message that the person typed can be the first draft of an Automation (`automate.rs`); what an agent said, and the prompt of another agent, cannot.
            let automate = automate::automation_words(item).is_some();
            (follow.is_some() || !actions.is_empty() || can_edit || diagram.is_some() || request.is_some() || range.from || automate).then_some((actions, can_edit, request, markdown, range, automate))
        }) else {
            return;
        };
        if self.msg_menu.is_none() {
            self.msg_menu_return_focus = window.focused(cx);
        }
        // The lines that running plugins add for the whole of this message (`plugin_acts`): none for a thought, a call, a message that is still being written, or a Thread of another computer.
        let plugin_lines = self.message_act_lines(ix, cx);
        // The menu stays open while the Thread goes on: a line is run on the message as it stands now only if it is the one the menu was opened over (`pick_message_act`).
        let seen = self.message_mark(ix, cx);
        let (theme, view) = (self.theme, cx.entity().downgrade());
        let popup = crate::controls::build_menu(window, cx, None, move |mut menu, _, _| {
            menu = menu.min_w(px(196.0));
            // The lines go in the group they belong to (`msg_menu_group`); `controls::grouped` draws the one line between two groups.
            let mut lines: Vec<(u8, gpui_kit::component::menu::PopupMenuItem)> = Vec::new();
            if let Some(super::visual::Pressed { source, figure }) = diagram {
                let on = view.clone();
                lines.push((
                    MSG_MENU_POINTER,
                    crate::controls::menu_item(move |_, _| {
                        named(
                            crate::controls::menu_line(super::visual::copy_source_words(super::visual::Visual::Mermaid), crate::controls::MenuLook::default(), true, theme),
                            move || format!("msg-menu-diagram-source-{ix}"),
                        )
                    })
                    .on_click(move |_, window, cx| {
                        on.update(cx, |this, cx| this.close_msg_menu(window, cx)).ok();
                        cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string(source.clone()));
                    }),
                ));
                // A diagram that is drawn can be copied as the picture that it is, too (`diagram_image`).
                if let Some(figure) = figure {
                    let on = view.clone();
                    lines.push((
                        MSG_MENU_POINTER,
                        crate::controls::menu_item(move |_, _| {
                            named(
                                crate::controls::menu_line(tr!("Copy diagram as image"), crate::controls::MenuLook::default(), true, theme),
                                move || format!("msg-menu-diagram-image-{ix}"),
                            )
                        })
                        .on_click(move |_, window, cx| {
                            on.update(cx, |this, cx| this.close_msg_menu(window, cx)).ok();
                            super::diagram_image::copy_diagram(figure.clone(), on.clone(), cx);
                        }),
                    ));
                }
            }
            if can_edit {
                let on = view.clone();
                lines.push((
                    msg_menu_group(None),
                    crate::controls::menu_item(move |_, _| {
                        named(
                            crate::controls::menu_line(tr!("Edit message"), crate::controls::MenuLook::default(), true, theme),
                            move || format!("msg-menu-edit-{ix}"),
                        )
                    })
                    .on_click(move |_, window, cx| {
                        on.update(cx, |this, cx| {
                            this.msg_menu = None;
                            this.msg_menu_return_focus = None;
                            this.open_edit(ix, window, cx);
                        })
                        .ok();
                    }),
                ));
            }
            if let Some(source) = follow.clone() {
                let on = view.clone();
                lines.push((
                    MSG_MENU_ON,
                    crate::controls::menu_item(move |_, _| {
                        named(
                            crate::controls::menu_line(tr!("Follow up"), crate::controls::MenuLook::default(), true, theme),
                            move || format!("msg-menu-follow-{ix}"),
                        )
                    })
                    .on_click(move |_, window, cx| {
                        on.update(cx, |this, cx| {
                            this.close_msg_menu(window, cx);
                            cx.emit(ChatEvent::FollowItem(source.clone()));
                        }).ok();
                    }),
                ));
            }
            for action in actions {
                let (name, label) = (action.name(), action.label());
                let on = view.clone();
                lines.push((
                    msg_menu_group(Some(action)),
                    crate::controls::menu_item(move |_, _| {
                        named(
                            crate::controls::menu_line(label, crate::controls::MenuLook::default(), true, theme),
                            move || format!("msg-menu-{name}-{ix}"),
                        )
                    })
                    .on_click(move |_, window, cx| {
                        on.update(cx, |this, cx| {
                            this.close_msg_menu(window, cx);
                        })
                        .ok();
                        cards::do_action(&on, action, ix, at, window, cx);
                    }),
                ));
            }
            if let Some(mark) = seen.filter(|_| range.from) {
                let on = view.clone();
                lines.push((
                    MSG_MENU_ON,
                    crate::controls::menu_item(move |_, _| {
                        named(
                            crate::controls::menu_line(tr!("Make an assistant\u{2026}"), crate::controls::MenuLook::default(), true, theme),
                            move || format!("msg-menu-assistant-{ix}"),
                        )
                    })
                    .on_click(move |_, window, cx| {
                        on.update(cx, |this, cx| {
                            this.close_msg_menu(window, cx);
                            this.assistant_from_message(ix, mark, cx);
                        })
                        .ok();
                    }),
                ));
            }
            // The draft of an Automation from the person's own message stands with the lines that carry it on. It opens the form in the settings, and saves nothing.
            if automate {
                let on = view.clone();
                lines.push((
                    MSG_MENU_ON,
                    crate::controls::menu_item(move |_, _| {
                        named(
                            crate::controls::menu_line(tr!("Make an automation\u{2026}"), crate::controls::MenuLook::default(), true, theme),
                            move || format!("msg-menu-automate-{ix}"),
                        )
                    })
                    .on_click(move |_, window, cx| {
                        on.update(cx, |this, cx| {
                            this.close_msg_menu(window, cx);
                            this.automate_message(ix, cx);
                        })
                        .ok();
                    }),
                ));
            }
            // The second form of Copy stands right under the first, in the group of the lines that copy.
            if markdown {
                let on = view.clone();
                lines.push((
                    MSG_MENU_COPY,
                    crate::controls::menu_item(move |_, _| {
                        named(
                            crate::controls::menu_line(tr!("Copy as Markdown"), crate::controls::MenuLook::default(), true, theme),
                            move || format!("msg-menu-copy-markdown-{ix}"),
                        )
                    })
                    .on_click(move |_, window, cx| {
                        on.update(cx, |this, cx| {
                            this.close_msg_menu(window, cx);
                            this.copy_message_as(ix, chat_msgs::CopyForm::Markdown, cx);
                        })
                        .ok();
                    }),
                ));
            }
            // A run of messages is copied as Markdown by picking its two ends from their menus, in either order: the card that shows it comes once both are picked (`range_copy.rs`).
            if range.from {
                let on = view.clone();
                lines.push((
                    MSG_MENU_COPY,
                    crate::controls::menu_item(move |_, _| {
                        named(
                            crate::controls::menu_line(tr!("Copy range from here\u{2026}"), crate::controls::MenuLook::default(), true, theme),
                            move || format!("msg-menu-range-from-{ix}"),
                        )
                    })
                    .on_click(move |_, window, cx| {
                        on.update(cx, |this, cx| {
                            this.close_msg_menu(window, cx);
                            this.range_from(ix, cx);
                        })
                        .ok();
                    }),
                ));
            }
            if range.to {
                let on = view.clone();
                lines.push((
                    MSG_MENU_COPY,
                    crate::controls::menu_item(move |_, _| {
                        named(
                            crate::controls::menu_line(tr!("Copy range to here\u{2026}"), crate::controls::MenuLook::default(), true, theme),
                            move || format!("msg-menu-range-to-{ix}"),
                        )
                    })
                    .on_click(move |_, window, cx| {
                        on.update(cx, |this, cx| {
                            this.close_msg_menu(window, cx);
                            this.range_to(ix, cx);
                        })
                        .ok();
                    }),
                ));
            }
            // The id of the request that failed: the line that copies it with what goes with it, or, where the service gave none, a line that says so and cannot be pressed.
            if let Some(request) = request {
                let words = request.words();
                match request.copies().map(str::to_string) {
                    Some(text) => {
                        let on = view.clone();
                        lines.push((
                            MSG_MENU_COPY,
                            crate::controls::menu_item(move |_, _| {
                                named(crate::controls::menu_line(words, crate::controls::MenuLook::default(), true, theme), move || format!("msg-menu-copy-request-id-{ix}"))
                            })
                            .on_click(move |_, window, cx| {
                                on.update(cx, |this, cx| this.close_msg_menu(window, cx)).ok();
                                cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string(text.clone()));
                            }),
                        ));
                    }
                    None => {
                        lines.push((
                            MSG_MENU_COPY,
                            crate::controls::menu_item(move |_, _| {
                                named(crate::controls::menu_line(words, crate::controls::MenuLook::default(), false, theme), move || format!("msg-menu-no-request-id-{ix}"))
                            })
                            .disabled(true),
                        ));
                    }
                }
            }
            // What a plugin adds stands with the lines that carry the message on (a fork, a review), after them, and takes the place of none.
            for line in plugin_lines {
                let (on, label) = (view.clone(), line.label.clone());
                let name = format!("msg-menu-plugin-{}-{}-{ix}", line.offer.provider.plugin, line.offer.provider.id);
                lines.push((
                    MSG_MENU_ON,
                    crate::controls::menu_item(move |_, _| {
                        let name = name.clone();
                        named(crate::controls::menu_line(label.clone(), crate::controls::MenuLook::default(), true, theme), move || name)
                    })
                    .on_click(move |_, window, cx| {
                        on.update(cx, |this, cx| {
                            this.close_msg_menu(window, cx);
                            this.pick_message_act(&line, ix, None, seen, cx);
                        })
                        .ok();
                    }),
                ));
            }
            crate::controls::grouped(menu, lines)
        });
        let let_go = cx.subscribe_in(&popup, window, |this, _, _: &gpui_kit::DismissEvent, window, cx| {
            this.close_msg_menu(window, cx);
        });
        let focus = gpui_kit::Focusable::focus_handle(&popup, cx);
        window.focus(&focus, cx);
        window.defer(cx, {
            let focus = focus.clone();
            move |window, cx| {
                if !focus.is_focused(window) {
                    window.focus(&focus, cx);
                }
            }
        });
        self.msg_menu = Some(MsgMenu {
            at: (f32::from(at.x), f32::from(at.y)),
            popup,
            light_first: std::cell::Cell::new(false),
            _let_go: let_go,
        });
        cx.notify();
    }

    /// Shuts the menu of a message and gives the keyboard back to where it was when the menu opened. A stop of a row that is no longer drawn (the list
    /// draws only the rows in sight, and the menu may have been opened over one that was scrolled out of it since) is no place that a key can reach,
    /// so the keyboard goes to the field instead and does not stay on a handle that no frame knows (`b486`).
    pub(super) fn close_msg_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.msg_menu.take().is_some() {
            match self.msg_menu_return_focus.take() {
                Some(focus) => {
                    window.focus(&focus, cx);
                    if self.is_a_stop(&focus) && crate::controls::stop_here(window).is_none() {
                        window.focus(&self.focus, cx);
                    }
                }
                None => window.focus(&self.focus, cx),
            }
            cx.notify();
        }
    }

    /// Whether `handle` is one of the stops that the conversation made for itself (`stop_handle`), as against the field or a place outside the Thread.
    pub(super) fn is_a_stop(&self, handle: &FocusHandle) -> bool {
        self.stops.borrow().values().any(|stop| stop == handle)
    }

    /// Opens the context menu of the focused message in the thread when `ContextMenu` (`Shift-F10` / `Menu`) is pressed on it;
    /// returns `true` if a message stop had the keyboard and handled the key.
    pub(super) fn open_focused_msg_context_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(stop) = crate::controls::stop_here(window) else {
            return false;
        };
        let ix = stop
            .strip_prefix("msg-row-")
            .or_else(|| stop.strip_prefix("msg-copy-"))
            .or_else(|| stop.strip_prefix("msg-revert-"))
            .or_else(|| stop.strip_prefix("msg-fork-"))
            .or_else(|| stop.strip_prefix("msg-send-now-"))
            .and_then(|s| s.parse::<usize>().ok());
        let Some(ix) = ix else {
            return false;
        };
        let probe_name = if crate::probe::drawn_of(&stop).is_some() {
            stop
        } else if crate::probe::drawn_of(&format!("msg-box-{ix}")).is_some() {
            format!("msg-box-{ix}")
        } else {
            format!("chat-said-{ix}")
        };
        let spot = crate::probe::context_menu_at(&probe_name, (120.0, 120.0), window);
        self.open_msg_menu(ix, spot, window, cx);
        // The keyboard opened it, so a line is lit for Enter to take and for the arrows to go on from (`msg_menu_layer` lights it).
        if let Some(menu) = &self.msg_menu {
            menu.light_first.set(true);
        }
        true
    }

    pub(super) fn msg_menu_layer(&self, window: &mut Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        let menu = self.msg_menu.as_ref()?;
        // The popup takes a key only once it stands in a frame that was drawn (a key goes to the node that has the keyboard in the frame on the screen, and a menu that was just opened is in
        // none), so the first line is lit by one key that is sent when this frame is over.
        if menu.light_first.replace(false) {
            let focus = gpui_kit::Focusable::focus_handle(&menu.popup, cx);
            window.defer(cx, move |window, cx| {
                if focus.is_focused(window) {
                    window.dispatch_action(Box::new(gpui_kit::base::actions::SelectDown), cx);
                }
            });
        }
        let this = cx.entity();
        let away: widgets::MenuDismiss = std::rc::Rc::new(move |window, cx| {
            this.update(cx, |this, cx| this.close_msg_menu(window, cx));
        });
        Some(crate::controls::popup_layer("msg-menu", &menu.popup, menu.at, away))
    }
}
