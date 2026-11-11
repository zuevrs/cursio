use super::*;

/// What the pill over the field says that the agent is doing, in the two parts it is set in: the first word, which is the verb
/// (`Reading`, `Searching`, `Editing`) and shimmers while motion is wanted, and the rest of it.
pub(super) fn doing_parts(doing: &str) -> (&str, &str) {
    let doing = doing.trim();
    match doing.split_once(char::is_whitespace) {
        Some((verb, rest)) => (verb, rest.trim_start()),
        None => (doing, ""),
    }
}

impl ChatView {
    /// The frame of the Thread. `Render::render` (`undrawable.rs`) asks for it inside the guard that catches a panic of the drawing: a Thread that cannot be
    /// drawn is a card with Reload, and the window goes on (`build156_when_things_go_away`, D4).
    pub(super) fn draw(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme;
        // This draw gives the platform the field's input handler, so a letter no longer has to be put in by hand (`letter_on_words`).
        self.letters_by_hand = false;
        // Controls that only some rows have are made again by the rows that are drawn now, and are not known where they were.
        forget_named("chat-unqueue-");
        forget_named("chat-send-now-");
        forget_named("chat-goal-");
        forget_named("chat-subagent-tree-stop-");
        forget_named("queue-up-");
        forget_named("queue-down-");
        forget_named("queue-edit-");
        forget_named("queue-send-now-");
        forget_named("queue-remove-");
        forget_named("queue-more-");
        forget_named("chat-send-now-");
        forget_named("chat-find-");
        forget_named("chat-retry");
        forget_named("chat-error-");
        forget_named("chat-note-");
        forget_named("msg-");
        forget_named("user-file-");
        forget_named("chat-copy-");
        forget_named("chat-footer-");
        forget_named("chat-code-");
        forget_named("chat-block-lines-");
        forget_named("chat-call-");
        forget_named("chat-rule-");
        forget_named("chat-prose-");
        forget_named("chat-heading-");
        forget_named("chat-quote-");
        forget_named("chat-list-");
        forget_named("chat-bullet-");
        forget_named("chat-web-place-");
        forget_named("chat-tool-");
        forget_named("chat-verb-");
        forget_named("chat-fold-");
        forget_named("chat-thought-");
        forget_named("chat-visual-");
        forget_named("chat-earlier");
        forget_named("turn-undo-");
        forget_named("undo-");
        forget_named("chat-hunk-accept-");
        forget_named("chat-hunk-reject-");
        forget_named("turn-changes-");
        forget_named("turn-keep-all-");
        forget_named("turn-revert-");
        forget_named("revert-");
        forget_named("turn-open-changes-");
        forget_named("chat-file-");
        forget_named("chat-context-");
        forget_named("chat-ask-");
        forget_named("chat-answered-");
        forget_named("chat-drift-");
        forget_named("chat-suggest-");
        forget_named("chat-stop-spinner");
        forget_named("chat-sticky-");
        forget_named("chat-todos-");
        forget_named("chat-todo-");
        forget_named("chat-subagents-");
        forget_named("chat-subagent-");
        forget_named("chat-latest");
        forget_named("chat-said-");
        forget_named("chat-edit-");
        forget_named("chat-edits-more-");
        forget_named("offer-");
        forget_named("omp-");
        // The chips of the settings and the rows of their menus are named by the id that the agent gave the setting (`effort`, `thinking`,
        // `reasoning_effort`, or none, for the chip of an agent that says nothing of its options), and the model's chip has its name and how
        // much it thinks in it: a level that the chip does not say any more, or a mode that the agent no longer has, is not where it was.
        forget_named("chat-setting-");
        forget_named("chat-model-");
        // The card of the effort row, beside those rows: its box and the stops are drawn only while the card is open.
        forget_named("chat-effort-");
        forget_named("chat-opt-");
        // The words, the dot, the note and the brain of the rows of those menus (`chat-menu-mode-plan-note`): they go with the menu, as its rows do.
        forget_named("chat-menu-");
        forget_named("chat-reconnecting-line");
        forget_named("chat-retry-line");
        // The one line after the last row of a Thread at work: its box, its verb and what it says are drawn again in each frame (`live_line`).
        forget_named("chat-live-");
        forget_named("chat-new-line");
        // The card of a side (`side`), which is drawn over the pane while one is open: all its names begin with this.
        forget_named("chat-side");
        // The row over the field of the empty Thread (`newroom`): its words and its door are drawn only while the field stands in the middle.
        for name in ["chat-new-agent", "chat-new-folder", "chat-new-where", "chat-starting"] {
            forget_named(name);
        }
        // The start screen of the empty Thread (`start_grid`): the grid and each tile are drawn only while the Thread has it in its room.
        forget_named("chat-start-");
        // Back at the end of the conversation, there is nothing in it that was not seen.
        if self.unread > 0 && !self.list.read(cx).is_scrolled_up() {
            self.unread = 0;
        }
        let view = cx.entity().downgrade();
        // A pane under 200 points has no room for the row, the field and the rows of the list: the Thread says so and offers `Zoom pane` (`give_up`).
        if self.narrow_class() == narrow::Class::Tiny {
            return self.give_up_view(&view, cx);
        }
        let terminal = self.terminal.clone();
        let mono = self.mono.clone();
        let (covered, hides) = (self.states.read(cx).covers(cx), self.states.read(cx).hides_the_list(cx));
        // A list of offers over the room of a Thread that began anew cuts its mark in half where it is tall (a pi Thread's, which has the most
        // commands, at 760 points of window): while one is open that room is left out, and it is there again when the list goes.
        let room_under_offers = self.offering.is_some() && self.states.read(cx).fresh(cx);
        self.address(window, cx);
        let restarting = self.restarting;
        // `agent_up`: the agent can be asked for what it has (the chips of the bar). `usable`: the field takes words, which are held for the agent where it
        // is still on its way (`held`).
        let (who, cwd, (agent_up, usable), nothing, starting, working, hints) = terminal
            .read(cx)
            .chat()
            .map(|log| {
                (
                    log.who.clone(),
                    log.cwd.clone(),
                    {
                        let agent_up = (log.ready || restarting) && !log.over;
                        (agent_up, agent_up || (chat_states::takes_words_while_starting(log) && !log.over))
                    },
                    log.ready && !log.over && log.items.is_empty(),
                    !log.ready && !log.over && log.items.is_empty() && log.asked().is_none(),
                    log.working.is_some(),
                    (!log.commands.is_empty(), self.local),
                )
            })
            .unwrap_or_default();
        // The line of a silent start may carry the row of the card about a version that is known not to work: it is looked at once for each start.
        if starting {
            self.look_for_known_bad(cx);
        } else if self.silent_bad != SilentBad::Unasked {
            self.silent_bad = SilentBad::Unasked;
        }
        let preparing = terminal.read(cx).chat().and_then(|log| log.preparing.as_ref().map(|(_, secs)| *secs));
        // The field stands in the middle of the pane while the Thread has nothing said in it or its agent is starting (see `newroom`).
        let plain_fresh = self.states.read(cx).plain_fresh(cx);
        let wants_middle = self.wants_middle(cx);

        // The answer that is being written comes into view by whole words, at a pace that follows the stream (see `reveal`).
        self.reveal_frame(cx);
        // The end of the list glides in its box while the reader follows it and motion is wanted (see `glide`).
        self.find_end(cx);
        // While a turn is at work the end of the list rests above the card, with room under it, and the room goes when the turn ends (see `rest`).
        let up = self.list.read(cx).is_scrolled_up();
        let following = self.list.read(cx).is_following_tail();
        let room = self.room_now(working, up, following, window);
        // The message that was sent has come to its line (the move of `page`): the list is put to stand on it before the rows are laid out.
        if let Some((owner, margin)) = self.rest.page.take_settle() {
            // The room of this frame was worked out from the answer as far as it was in view: what is left of it comes into view now, so that the next
            // frame sees the whole answer and says whether it outgrows the room (`reveal_ends_at_settle`). The list is put on the message after it.
            self.reveal_ends_at_settle(cx);
            self.reveal_inset(owner, S4 - margin, cx);
        }
        // The page gave the end to the follow in this frame (the answer outgrew the room under it): the list is put to the end, and follows it,
        // before the rows are laid out, so that no frame is drawn with the end out of the box.
        if self.rest.page.take_hand_over() {
            self.list.update(cx, |list, cx| list.scroll_to_end(cx));
        }
        // A glide of the list to a message that a key between messages went to (`prompt_walk`): the list is taken the part of the way that the time says,
        // before the rows are laid out, and put at the message to the last bit when the time is up.
        self.glide_walk(window, cx);
        // Where the two keys would go, for a scripted run to read (`prompt_walk`): the rows of the last frame, so it is the place that the keys will act from.
        #[cfg(feature = "offscreen")]
        {
            crate::probe::forget_exact("chat-prompt-prev");
            crate::probe::forget_exact("chat-prompt-next");
            self.say_the_ways(cx);
        }
        // The line after the last row that says what the agent does now, and the room that it keeps under the row where the rest keeps none (see
        // `live_line`). A frame is asked for while it comes, changes its words or moves the room, unless the clock is stepped by hand.
        // The card of the wait for a session says nothing for its first `quiet_start::LOADING_AFTER` (build240): the frame that draws it is asked for when that
        // is over. The line of a start has its own wait (`live_line::START_AFTER`), counted from the beginning of the start (`began_ago`), and the room and the
        // pill that need that line to have come (`line_up`) come with it.
        if self.loading_is_young(cx) {
            self.wake_for_loading(window, cx);
        }
        let laid = {
            let term = terminal.read(cx);
            // The agent at work, or the agent on its way up: one line for both, under the last row (`live_line::start_facts`).
            let facts = term
                .chat()
                .and_then(|log| live_line::facts_for_frame(log, term.reconnecting || term.lost, covered, term.chat_command()))
                .map(|facts| facts.began_ago(term.start_age()));
            // A turn that failed and is sent again by itself says so in the line (`build53_retry_after_failure`).
            let tries = term.chat().and_then(|log| log.retrying);
            self.live.lay_with(facts.as_ref(), tries, live_line::clock(), widgets::moves())
        };
        if laid.frames && !widgets::step_mode() && !self.still {
            window.request_animation_frame();
        }
        let room = self.room_for_rows(room.max(laid.room), window);
        // The line of the start has come (`COME_AFTER`): where there is no row to hang it under, the room or the pill says it in the same frames.
        let line_up = laid.line.is_some();
        let live = laid.line;
        let marks = self.rest.marks.clone();
        let has_todos = self.todos_at(cx) == strip::TodosAt::Drawer;
        // In a pane that is narrower than the column and twice the strip's reach, the words stop short of the strip at the left, which stands in
        // the edge and never over them; the right edge is the scroll bar's and gives up nothing (`history_rail::gutter`).
        let gutter = self.rail.read(cx).gutter();
        // How far the column stands from the Thread's edge: 16 where there is room, 8 in a Small pane (`narrow::margin`), for the rows, the sticky head and the field alike.
        let margin = self.column_margin();
        // Where the foot of what sticks to the top is drawn in this frame, for the rows to be cut at where the pane is see-through (`cursor::below_stand`).
        let foot = cursor::Foot::default();
        let rows = {
            let (terminal, view, mono) = (terminal.clone(), view.clone(), mono.clone());
            let unread = self.unread;
            let scrolled_up = self.list.read(cx).is_scrolled_up();
            // While the earlier rows are left out, the first row of the list is the way to them and the items are the rows after it.
            let (built, earlier) = (self.from, chat_msgs::earlier(self.from));
            let seen = self.spans.clone();
            let jump = ButtonCustomVariant::new(cx)
                // accent: press — the jump-to-latest button fill
                .color(theme.accent)
                .foreground(theme.on_fill)
                // accent: press — the jump-to-latest button hover fill
                .hover(mix(theme.accent, gpui_kit::white(), 0.14))
                // accent: press — the jump-to-latest button pressed fill
                .active(mix(theme.accent, gpui_kit::black(), 0.14));
            let live_rows = live.clone();
            // The last item that has a row (a message that waits and a question that waits have none: `list_slots::parked`, `waits`): the end of its last row is
            // where the conversation ends for the eye, and the line and the room under the end of the list belong to that row (as the box of the glide does, `glide::tail`).
            let drawn_item = last_drawn(&self.slots);
            // The view's own handle for the guard of the rows, taken before `row_at` takes the other one.
            let guard = view.clone();
            // The row at `at`, and whether it is the end of the last item that has a row.
            let row_at = move |at: usize, window: &mut Window, cx: &mut App| -> (AnyElement, bool) {
                if built > 0 && at == 0 {
                    return (earlier_row(earlier, theme, &view), false);
                }
                let idx = at - usize::from(built > 0);
                let entry = view
                    .read_with(cx, |this, _| this.rows.get(idx).copied())
                    .ok()
                    .flatten()
                    .or_else(|| chat_msgs::item_at(at, built).map(|ix| RowEntry { ix, part: 0, parts_len: 1, sig: 0 }));
                let Some(entry) = entry else {
                    return (div().into_any_element(), false);
                };
                let ends = drawn_item.is_some_and(|item| entry.ix == item && entry.part + 1 == entry.parts_len);
                if entry.parts_len > 1 {
                    let is_end = entry.part + 1 == entry.parts_len;
                    let part = cursor::recorded_part(
                        said_part_row(entry.ix, entry.part, entry.parts_len, theme, &mono, &view, window, cx),
                        entry.ix,
                        is_end,
                        &seen,
                        &view,
                    );
                    // The line hangs under the row INSIDE the box of the glide, so that it goes up with the row (see `live_line::hang`).
                    return (glide::tail(live_line::hang(part, ends, live_rows.as_ref(), theme, &view, cx), entry, at, &view, cx), ends);
                }
                let item = terminal.read(cx).chat().and_then(|log| log.items.get(entry.ix)).cloned();
                match item {
                    Some(item) => {
                        let row = cursor::recorded(row(&item, entry.ix, theme, &mono, &view, window, cx), entry.ix, &seen, &view);
                        (glide::tail(live_line::hang(row, ends, live_rows.as_ref(), theme, &view, cx), entry, at, &view, cx), ends)
                    }
                    None => (div().into_any_element(), false),
                }
            };
            let foot = foot.clone();
            let row_marks = marks.clone();
            let moves = widgets::moves();
            let sent_room = self.rest.page.owns_the_end();
            // While the way back to the latest is up, the foot of the list lets go of the rows over clear ground that the way back stands on: a soft band of the
            // pane's colour where the pane is solid, and rows cut above that ground (`cursor::above_foot`, as `below_stand` cuts them under the stand) where it
            // is see-through, for nothing of the Thread's own can be painted in the colour of such a pane.
            let see_through = theme.pane_is_see_through();
            let rise: std::rc::Rc<std::cell::Cell<f32>> = Default::default();
            let rows_rise = rise.clone();
            MessageScroller::new("chat-list", self.list.clone(), move |at, window, cx| {
                // The last row takes the height that a bar took from the foot of the list in this very frame from its room, so that no row moves (see `rest`).
                // A row that cannot be made is caught here: the Thread says so in a card and the window goes on (`undrawable::guard_row`).
                let (row, ends) = undrawable::guard_row(&guard, cx, |cx| row_at(at, window, cx));
                let row = rest::under(row, if ends { row_marks.room_under(room, moves) } else { 0.0 }, sent_room);
                if see_through { cursor::above_foot(cursor::below_stand(row, &foot), &rows_rise) } else { row }
            })
            .jump_button(self.pill_allowed())
            .with_foot(super::scroller::Foot { ground: (!see_through).then(|| pane(theme)), rise })
            // Each row brings the room above it (see `slots`), and stands in a column of its own that is as wide as a line
            // is read at ease (`COLUMN`), in the middle of a pane that is wider.
            .with_row_style(StyleRefinement::default().pb(px(0.0)).pl(px(margin + gutter)).pr(px(margin)))
            .with_list_padding(px(S4 + if has_todos { TODOS_ROOM } else { 0.0 }), px(S5))
            .with_log_room(room)
            .with_jump_button_label("Back to the latest")
            // The pill comes up and goes down over `Tempo::LEAVE`; where motion is not wanted it is there or not.
            .with_jump_button_transition(if widgets::moves() { widgets::Tempo::LEAVE.time } else { Duration::ZERO })
            .with_jump_button_renderer(move |button| {
                let button = button
                    .custom(jump)
                    // A pill that a hand presses is a stop of the Tab key too: it is the way back to the latest when the list was scrolled up.
                    .tab_stop(true)
                    .key_context(crate::controls::stop_context("chat-latest"))
                    // The pill stands over the rows of the list, over the box of one of his messages too, and a press on it is its own: under it
                    // that box would open the message for editing and take the keyboard from the field. A wheel goes on to the list.
                    .block_mouse_except_scroll()
                    // accent: press — the jump-to-latest pill fill
                    .bg(theme.accent)
                    // accent: press — the jump-to-latest pill edge
                    .border_color(theme.accent)
                    .text_color(theme.on_fill)
                    .rounded_full()
                    .h(px(PILL + 2.0))
                    .px(px(S3))
                    // Clear of the pills that stand on the top edge of the field, which reach up into the list by half their height.
                    .mb(px(S2))
                    .text_size(px(META))
                    .label(if unread > 0 { format!("{unread} new") } else { "Latest".to_string() });
                if scrolled_up {
                    named(named(button, || "chat-latest".to_string()), move || format!("chat-latest-{unread}"))
                } else {
                    button
                }
            })
        };

        let has_waiting_queue = !working
            && self
                .terminal
                .read(cx)
                .chat()
                .is_some_and(|log| log.items.iter().any(|item| matches!(item, Item::User { queued: true, .. })));
        let sending = (!self.empty || !self.files.is_empty() || has_waiting_queue) && usable;
        // While the agent works or waits to be answered and there is nothing to send, the button is the way to stop it, as Escape is.
        // The question to sign in is no turn of the agent's to stop: nothing runs while it waits, and a stop square there asked what it would stop
        // (build240, his A712); the arrow is the muted one, as in a Thread that has nothing written.
        let busy = working || terminal.read(cx).chat().is_some_and(|log| log.asked().is_some_and(|ask| !ask.shape.sign_in));
        let as_stop = busy && !sending;
        // A stop that this window asked for is over with the turn it stopped.
        if !busy {
            self.stop_asked = false;
        }
        let clip = (self.local && usable).then(|| {
            named(
                round_button("chat-attach", assets::PLUS, theme, slots::HEIGHT)
                    .stop("chat-attach")
                    .tooltip(widgets::tip("Attach files", None, None, theme))
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.pick_files(cx))),
                || "chat-attach".to_string(),
            )
        });
        let clip = clip.map(|clip| named(clip, || "chat-attach-menu".to_string()));
        // Dictation is the window's: a tap on the button listens, and the words are typed where the keyboard is.
        let voice = usable.then(|| {
            named(
                round_button("chat-voice", assets::MIC, theme, slots::HEIGHT)
                    .stop("chat-voice")
                    .tooltip(widgets::tip("Dictate", None, None, theme))
                    .on_click(|_: &ClickEvent, _, _| crate::summon::send(crate::summon::Command::Dictate)),
                || "chat-voice".to_string(),
            )
        });
        let files = self.files_row(cx);
        // What the card is in this frame: one row, or the stacked card that it was before the row (`field::shape`, from what is written,
        // what is attached and what the bar measured last).
        let shape = self.settle_shape(files.is_some(), window, cx);
        let action = {
            let lit = sending || as_stop;
            // The button is muted when there is nothing to send and in the accent when there is: it changes from one to the other, not in a
            // blink. Send is a little smaller at the moment it becomes lit, and grows to its size.
            self.morph = self.morph.look(lit, as_stop);
            let epoch = self.morph.epoch;
            // A lit button is the colour of the words with the ground of the pane for its arrow; pointed at and pressed it goes away from the
            // arrow, not towards it, so that the arrow is read on every fill it has.
            let (lit_hover, lit_press) = crate::controls::deep_states(theme.text, pane(theme));
            // The surface that the button has at rest: a step from the card towards the ink, which is seen in Dark and in Light.
            let at_rest = mix(theme.chip, theme.text, 0.07);
            let colours_of = |lit: bool, as_stop: bool| {
                if as_stop {
                    // Stop keeps the surface that Send has at rest (the card's own tone would show no button in Light) and takes the ink of the
                    // theme: nothing in the window is heavier than the answer it stops.
                    widgets::Colours { fill: at_rest, text: theme.text, hover: theme.pill_hover, press: crate::design::press(&theme) }
                } else {
                    widgets::Colours {
                        fill: if lit { theme.text } else { at_rest },
                        text: if lit { pane(theme) } else { dim(theme) },
                        hover: if lit { lit_hover } else { theme.pill_hover },
                        press: if lit { lit_press } else { crate::design::press(&theme) },
                    }
                }
            };
            let colours = colours_of(lit, as_stop);
            forget_named(if as_stop { "chat-send" } else { "chat-stop" });
            forget_named("chat-stop-spinner");
            if as_stop {
                // Stop is the round button that Send is, with the stop square in it and no word, in the same place and of the same size: one
                // button that changes into the other (the working indicator is the edge of the transcript's: no second spinner here).
                let from = colours_of(self.morph.from_lit, false);
                let button = self.stop_button(colours, from, epoch, cx);
                named(div().flex_none().size(px(SEND)).flex().items_center().justify_center().child(button), || "chat-stop".to_string())
            } else {
                // Send is the arrow at the size of a button's picture.
                let id = "chat-send";
                let button = div()
                    .id(id)
                    .relative()
                    .size(px(SEND))
                    .flex_none()
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded_full()
                    .bg(colours.fill)
                    .cursor_pointer()
                    .hover(move |style| style.bg(colours.hover))
                    .active(move |style| style.bg(colours.press))
                    .on_mouse_down(MouseButton::Left, |_, window, cx| {
                        window.prevent_default();
                        gpui_kit::component::global_state::GlobalState::suppress_text_selection(cx);
                    })
                    .child(glyph(assets::SEND, crate::controls::ICON, colours.text));
                // What the keys do now is what the tip and the button's name say (`send_ways`: `Send`, or `Queue` and `Steer` while a turn is at
                // work). With no turn at work they are the two rows and the arrow that this button has always had.
                let facts = self.send_facts(cx);
                let ways = send_ways::ways(facts);
                let tip = send_ways::tip(facts);
                let rows: Vec<widgets::TipRow> = tip.rows.into_iter().map(|(words, key)| (SharedString::from(words), key.map(SharedString::from))).collect();
                // A screen reader is told what a press does: the button has no word of its own, only the arrow.
                let button = button.role(gpui_kit::Role::Button).aria_label(ways.plain.word());
                // One stop for both: it is the same button that changes into the other, and the keyboard stays on it while it does.
                let button = crate::controls::key_stop(button, &self.stop_handle("chat-send-stop", cx), id, &theme)
                    .tooltip(widgets::tip_rows_of(rows, tip.hint.map(SharedString::from), theme))
                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.send(window, cx)));
                // Only a button that changed fades; the first one is as it is.
                let from = colours_of(self.morph.from_lit, false);
                let faded = if epoch == 0 {
                    button.into_any_element()
                } else {
                    widgets::eased(widgets::moves(), button, ("chat-send-fill", epoch as usize), widgets::Dur::FAST, move |button, time| {
                        button.bg(mix(from.fill, colours.fill, widgets::settle(time))).size(px(widgets::scaled(SEND, SEND_FROM, time)))
                    })
                };
                named(div().flex_none().size(px(SEND)).flex().items_center().justify_center().child(faded), move || id.to_string())
            }
        };
        // The text stands `field::SIDE` from the edge of the card: what the kit leaves at the side of its smallest textarea is part of that
        // (`field::text_inset`; in the one row the text is put by the bar, which has its own room round it).
        let input = div()
            .min_w_0()
            .px(px(field::text_inset(shape)))
            .key_context(if self.offering.is_some() { "Composer Offering" } else { "Composer" })
            .on_action(cx.listener(|this, _: &OfferUp, _, cx| this.offer_step(-1, cx)))
            .on_action(cx.listener(|this, _: &OfferDown, _, cx| this.offer_step(1, cx)))
            .on_action(cx.listener(|this, _: &OfferAccept, window, cx| this.offer_accept(None, window, cx)))
            .on_action(cx.listener(|this, _: &OfferClose, _, cx| this.offer_close(cx)))
            .on_action(cx.listener(|this, _: &crate::actions::OpenPromptHistory, window, cx| {
                if !this.open_history_by_key(window, cx) {
                    cx.propagate();
                }
            }))
            // The keys that bring back what was sent, and the paste of a picture, are asked before the
            // field is: it would move its caret, or take the paste for words, once they got to it.
            .capture_action(cx.listener(|this, _: &MoveUp, window, cx| {
                if this.recall_step(true, window, cx) {
                    cx.stop_propagation();
                }
            }))
            .capture_action(cx.listener(|this, _: &MoveDown, window, cx| {
                if this.recall_step(false, window, cx) {
                    cx.stop_propagation();
                }
            }))
            .capture_action(cx.listener(|this, _: &Escape, window, cx| {
                // When Escape was pressed before, if it did nothing: only two that did nothing, one soon after the other, are a double Escape.
                let before = this.last_escape.take();
                // The bar over a selection is up: Escape takes it away, and does not stop the agent.
                if this.close_selection_bar(window, cx) {
                    cx.stop_propagation();
                    return;
                }
                if this.recall_leave(cx) {
                    cx.stop_propagation();
                    return;
                }
                // The box that edits his message is open: Escape closes it, and does not stop the agent.
                if this.editing.is_some() {
                    this.close_edit(Some(window), cx);
                    cx.stop_propagation();
                    return;
                }
                // The card over the row of chips is open: Escape shuts it, and does not stop the agent.
                if this.foot_close(cx) {
                    cx.stop_propagation();
                    return;
                }
                if this.empty && this.terminal.read(cx).chat().is_some_and(|log| log.working.is_some() || log.asked().is_some()) {
                    this.stop(cx);
                    cx.stop_propagation();
                    return;
                }
                // Escape twice on an empty field of an omp Thread is its rewind (`doubleEscapeAction`). The first one stays what it was: nothing.
                if this.empty && this.is_omp_thread(cx) {
                    let now = widgets::now();
                    if omp_sheets::escape_twice(before, now) {
                        if this.open_rewind_by_key(window, cx) {
                            cx.stop_propagation();
                        }
                    } else {
                        this.last_escape = Some(now);
                    }
                }
            }))
            .capture_action(cx.listener(|this, _: &Paste, window, cx| {
                if this.paste_picture(window, cx) {
                    cx.stop_propagation();
                }
            }))
            // Backspace at the start of the field takes back the chip of an earlier Thread, before the field would do nothing with it.
            .capture_action(cx.listener(|this, _: &Backspace, _, cx| {
                if this.take_back_thread(cx) {
                    cx.stop_propagation();
                }
            }))
            .on_action(cx.listener(|this, _: &crate::actions::PasteAsText, window, cx| this.paste_as_text(window, cx)))
            .on_action(cx.listener(|_, _: &crate::actions::CopySelection, window, cx| {
                window.dispatch_action(Box::new(gpui_kit::component::input::Copy), cx);
            }))
            .on_action(cx.listener(|_, _: &crate::actions::PasteClipboard, window, cx| {
                window.dispatch_action(Box::new(Paste), cx);
            }))
            .on_action(cx.listener(|_, _: &crate::actions::SelectAllText, window, cx| {
                window.dispatch_action(Box::new(gpui_kit::component::input::SelectAll), cx);
            }))
            // The smallest size is the one that has nothing above and below the text; the line is `field::LINE`, not the kit's 20 points.
            .child(
                Textarea::new(&self.composer)
                    .appearance(false)
                    .bordered(false)
                    .disabled(!usable)
                    .xsmall()
                    .text_size(px(PROSE))
                    .line_height(px(field::LINE)),
            );
        let input = named(input, || "chat-input".to_string());
        // What goes along the bottom control bar of the composer, with no rule above it (the field is one card): the `+` attachment
        // button, the model and the setting chips (mode, effort) on the left, and the ring of the context, the voice and the Send/Stop
        // button on the right, one row of 28 point controls (`slots`). Nothing in it is made smaller to fit, and nothing wraps: what the
        // room is too short for is listed behind the overflow, the send and the model last, so that no label is cut short in a narrow pane.
        // In the one row the text is the bar's own control, between the `+` and the chips; in the stacked card it stands over the bar, with
        // nothing above the bar (the text has its own room over it) and `field::BOTTOM` under, as the numbers of `field.rs` say.
        let one_row = shape == field::Shape::OneRow;
        let (inside, stacked_text) = if one_row { (Some(self.row_text(input, usable, cx)), None) } else { (None, Some(input)) };
        let bar = self.bar(clip.map(IntoElement::into_any_element), voice.map(IntoElement::into_any_element), action.into_any_element(), inside, agent_up && !working, cx);
        let bottom = div().w_full().min_w_0().px(px(field::SIDE_CONTROLS)).when(!one_row, |this| this.pb(px(field::BOTTOM))).child(bar);
        // What is going on, and the chips of the plan, the queued follow-ups and the changes, stand on the top edge of the composer card in one line,
        // the strip with the branch and the ring under it, and the prompt that is being answered, with the drawer of to-dos
        // under it, sticks to the top of the list.
        // A Thread that is kept as a picture has no strip of the find that was open (`still`).
        let finding = if self.still { None } else { self.find_bar(cx) };
        let todos = self.todos_drawer(cx);
        let sticky = self.sticky_card(cx);
        let history_rail = history_rail::draw(self, has_todos, cx);
        let selection = self.selection_menu(window, cx);
        // What asks the user something is one card over the field, and nothing else stands there while it is open: not the line on the card's edge (the
        // working line, and the chips of the plan, the agents that run, what waits in the queue, what is offered to the message, the changes, the branch
        // and the server: `foot_chips`).
        let asking = self.ask_dock(window, cx);
        let status = self.edge(covered, wants_middle, line_up, cx);
        let footer = self.footer_bar(cx);
        // The chips of the line stand in for a card of the conversation (the plan's while the agent works, the changes' once it has ended) and watch
        // whether the card is in sight: the first to say which card it is, is the one that is asked.
        self.spans.borrow_mut().unwatch();
        self.watch_end(cx);
        // A conversation whose program ended has no field: a band stands where it was, with the line that says how it ended and the way on (see
        // `chat_states::ended`). It is as wide as the card was and as high as the card is at rest (the one row where the pane has the room for it), and
        // what is round the card (the line on its edge, the line under it) stays, so that the list above it does not move where its line and its buttons
        // stand in one row.
        let band_height = field::rest_height(self.row.rest);
        let band = self.states.update(cx, |states, cx| states.band(false, band_height, cx));
        // The working line and the chips of the row are ONE line on the card's top edge, half over it, the working line first (`foot_chips`): it is no part of
        // the flow, so nothing moves when a chip comes or goes, and it stands in the same place whatever it holds.
        let over = self.foot(asking.is_some(), working, band.is_none(), status, window, cx);
        // The list of what can be named stands 8 points over what is highest over the card, which is the line: half of it is over the card, so the list
        // clears that half and not only the card.
        let lift = if over.line.is_some() { CHIP / 2.0 } else { 0.0 };
        // Where the field stands: in the middle of the pane, or at the foot, where a list of offers that would reach over the head puts it.
        let middle = self.field_stands(wants_middle, lift) == newroom::Stand::Middle;
        let offers = self.offers_list(lift, cx);
        // The composer is one card, as thin as Cursor's: its fill and the edge of the design, with no tint of the mode. While the keyboard
        // has the field, a ring of one point in the text's colour takes the edge's place, and fades in and out. It is an overlay of its own,
        // so that it takes no room: nothing inside the card moves for the edge, the ring, nor the outline of a file dragged over it.
        let ringed = field::ring_shown(self.focus.is_focused(window), window.last_input_was_keyboard());
        if ringed != self.ring.0 {
            self.ring = (ringed, self.ring.1 + 1);
        }
        // The box that edits his message has its ring while the keyboard is in its words (the rows are drawn after this, and read it).
        let in_words = self.editing.as_ref().is_some_and(|edit| gpui_kit::Focusable::focus_handle(&edit.field, cx).is_focused(window));
        if let Some(edit) = self.editing.as_mut() {
            edit.keyed = in_words;
        }
        let epoch = self.ring.1;
        let (rest, ring) = composer_border_colors(self.active_mode_tone(cx), theme);
        let (from, to) = if ringed { (rest, ring) } else { (ring, rest) };
        // The text over the bar, in the stacked card; the one row has the text in its bar, and no area of its own over it.
        let top_area = stacked_text.map(|input| {
            div()
                .w_full()
                .min_w_0()
                .flex()
                .flex_col()
                .pt(px(field::TOP))
                .pb(px(field::GAP))
                .children(files.map(|files| div().px(px(field::SIDE)).child(files)))
                .child(input)
                // The text is one line thin and the card is not: a click on what is round the text (above it, between it and the controls)
                // gives the field the focus, as a click on the card does in Cursor, where the whole card is the field.
                .when(usable, |this| {
                    this.cursor_text().on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _: &gpui_kit::MouseDownEvent, window, cx| window.focus(&this.focus, cx)),
                    )
                })
        });
        // The card is a panel (14): all four of its corners are round, for nothing docks to its top any more (the plan, the queued lines and the roster
        // of the agents are cards over the row of chips).
        let radius = design::R_PANEL;
        let outline = div()
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .rounded(px(radius))
            .border_1()
            .border_color(to)
            // A file that is dragged over the field is outlined, the whole of it, in the colour that says where it will go.
            // accent: transient — the edge a file dragged over the field makes
            .when(self.local, |this| this.drag_over::<ExternalPaths>(move |style, _, _, _| style.border_color(theme.accent).border_2()));
        // Known by name while it is drawn, so that a script can see that the keyboard has the field.
        let outline = if ringed { named(outline, || "chat-ring".to_string()) } else { outline };
        let outline = if epoch == 0 {
            outline.into_any_element()
        } else {
            widgets::eased(widgets::moves(), outline, ("chat-ring", epoch as usize), widgets::Dur::FAST, move |outline, time| {
                outline.border_color(mix(from, to, widgets::settle(time)))
            })
        };
        // What is in the card is one box of its own, as high as its content whatever the card is held at while it goes from one shape to the other;
        // the edge after it is as big as the card. The card's listener (`field_row`) reads both.
        let inside = div().w_full().min_w_0().flex_none().flex().flex_col().children(top_area).child(bottom);
        let field = div()
            .w_full()
            .min_w_0()
            // Never thinner than an empty field is: the one row of 44, and a line of text over a row of the controls where the card is
            // stacked, which has more than a row to hold.
            .min_h(px(field::rest_height(shape)))
            .relative()
            .flex()
            .flex_col()
            .rounded(px(radius))
            .bg(field_ground(theme))
            .when(self.local, |this| {
                this.on_drop(cx.listener(|this, dropped: &ExternalPaths, window, cx| this.drop_paths(dropped.paths(), window, cx)))
            })
            .child(inside)
            .child(outline)
            .on_children_prepainted(self.card_listener());
        // Known by name, so that a script can see that what is in the field stays in it (the lint of the layout reads it).
        let field = named(field, || "chat-field".to_string());
        // A change of shape that what is written made (`settle_shape`) is a move of the card's height and not a jump of it by 36 points.
        let field = self.field_glide(field);
        // The field is what had the keyboard, and it is not drawn while the band stands in its place: a window with nothing focused hears no
        // Tab (the root hears it from a focus that is inside), so the keyboard goes to the band, and back to the field when it returns.
        let band_focus = self.states.read(cx).band_focus();
        if band.is_some() && self.focus.is_focused(window) {
            window.focus(&band_focus, cx);
        } else if band.is_none() && band_focus.is_focused(window) {
            window.focus(&self.focus, cx);
        }
        let field = match band {
            Some(band) => band,
            None => field,
        };
        // An omp that died in the middle of a turn and was opened again: one quiet strip over the field with the way to go on (`continue_where.rs`, D5).
        let continuing = self.continue_strip(asking.is_some(), cx);
        let composer = in_column(
            div()
                .flex()
                .flex_col()
                .children(asking)
                .children(continuing)
                // What stands on the card: the line of the working line and the chips, which hold what the strips held, on its top edge and out of the flow, and the
                // list of offers, which is as wide as the card and ends 8 points over the top of what is highest over it. The glide of the field
                // (`newroom::slide`) takes the place of the field from this box. The card that a chip has open is before the field in the tree, so that its stops of
                // the Tab key stay before the field's, as the row's were; the line is after it, so that its lower half lies over the card.
                .child(
                    self.card_known(
                        div()
                            .w_full()
                            .min_w_0()
                            .relative()
                            .flex()
                            .flex_col()
                            .children(offers)
                            .child(div().w_full().min_w_0().relative().flex().flex_col().children(over.card).child(field).children(over.line))
                            .when(middle, |this| this.child(self.anchor_mark())),
                    ),
                )
                // Under the card, with no card of its own: where the session is, what it is given, how full its context is.
                .children(footer),
        )
        // How tall the composer is, for the window to put a note over it (`field_room`).
        .on_children_prepainted(self.foot_listener(middle, lift))
        .flex_none()
        // The strip's gutter moves the whole column, the field and what stands under it with the rows: one left edge for the boxes of the Thread.
        .pl(px(margin + gutter))
        .pr(px(margin))
        .pb(px(S2));

        // What hangs under the field in the middle of the pane: the starters (not while a list of offers is open over the field), or the line
        // of the start. A Thread that began anew keeps its room in the box of the list, as it was.
        let hanging = plain_fresh && middle && self.offering.is_none();
        let states_in_list = !plain_fresh && !room_under_offers;
        if !hanging && !states_in_list {
            forget_named("chat-state-");
        }
        let agentless = self.terminal.read(cx).chat().is_some_and(|log| log.agentless);
        // The start screen (`start_grid`): a grid of tiles laid over the room above the field, or, where the pane has no room for that, the quiet row of marks over the
        // starters. It is drawn while the Thread has the field in the middle and nothing is open over it.
        let start = self.start_screen(hanging && !self.a_sheet_is_up(), window, cx);
        let (start_over, start_under) = match start {
            Some(start_grid::Start::Over(grid)) => (Some(grid), None),
            Some(start_grid::Start::Under(row)) => (None, Some(row)),
            None => (None, None),
        };
        let hang = if hanging {
            // Where the quiet row is drawn the starters hang one gap lower, and where it is not they hang as they did.
            let starters = self.states.clone().into_any_element();
            let told = hints.0;
            Some(match start_under {
                // An agent that told its commands has no starters (the slash lists what can be asked): the row stands alone, with no gap under it.
                Some(tiles) if told => tiles,
                Some(tiles) => div().w_full().flex().flex_col().gap(px(S2)).child(tiles).child(starters).into_any_element(),
                None => starters,
            })
        } else if agentless {
            (starting && !covered && middle).then(|| cards::agentless_view(self.machine.as_deref(), theme))
        } else {
            (starting && !covered && middle && line_up).then(|| {
                let terminal = self.terminal.read(cx);
                starting_view(&who, terminal.chat_command(), self.local, theme, preparing, self.silent_bad.words(), terminal.start_age())
            })
        };
        // The creature of the corner: only in a plain empty Thread with its field in the middle, its agent up and no sheet over it.
        let (composer, hang, creature) = mascot::paint::room(self, plain_fresh && middle && !starting && self.omp_sheet.is_none() && self.agent_sheet.is_none() && self.picker_sheet.is_none(), composer, hang, window, cx);
        // The field of glyphs behind the room: in a plain empty Thread whose agent is up, wherever the field stands (a list of offers that puts it at the
        // foot does not take the background away: it would dissolve and begin again each time a slash is typed). A sheet over the pane does: it covers the
        // room, and the field would be painted under it for nothing.
        let backdrop = glyph_field::paint::room(self, plain_fresh && !starting && self.omp_sheet.is_none() && self.agent_sheet.is_none() && self.picker_sheet.is_none(), &who, window, cx);
        let placed = self.field_placed(middle, composer, hang, lift, window, cx);
        named(
            div()
                .size_full()
                .min_h_0()
                .flex()
                .flex_col()
                .children(backdrop)
                .children(creature)
                // words-allow: A key context of the keymap (a permission waits for Tab), never read as words; the bindings name it
                .key_context(selection::key_context(if self.ask.permit { "Chat Permit" } else { "Chat" }, self.bar_is_up()))
                // Quote's key, which is bound in the context of a bar that is up and nowhere else (`app.rs`): the bar's button, from the keyboard.
                .on_action(cx.listener(|this, _: &selection::QuoteSelection, window, cx| this.quote_by_key(window, cx)))
                // The keys between the person's messages, bound in this context only: the field's own `⌘↑` and `⌘↓` are in a deeper one and win when it has the keyboard.
                .on_action(cx.listener(|this, _: &crate::actions::ThreadPreviousPrompt, window, cx| this.walk_by_key(Toward::Previous, window, cx)))
                .on_action(cx.listener(|this, _: &crate::actions::ThreadNextPrompt, window, cx| this.walk_by_key(Toward::Next, window, cx)))
                // Copy, while a bar is up, is the words that it holds. A field with the keyboard takes the key and does nothing with it when
                // it has no selection of its own, so the window's copy would never be asked: it is asked here, before the field is.
                .capture_action(cx.listener(|this, _: &gpui_kit::component::input::Copy, window, cx| {
                    let taken = this.copy_by_key(window, cx);
                    // Control and C is the copy on Windows, and the stop of the agent where there is nothing to copy (on a Mac it is the stop alone, below).
                    #[cfg(windows)]
                    let taken = taken || this.stop_by_copy_key(window, cx);
                    if taken {
                        cx.stop_propagation();
                    }
                }))
                // Command-F, Command-G and Shift-Command-G are the window's find of a terminal; with the keyboard in the chat they are the
                // chat's own (asked before the window is: the one that stops it takes it).
                .capture_action(cx.listener(|this, _: &OpenFind, window, cx| {
                    this.find_by_key(window, cx);
                    cx.stop_propagation();
                }))
                .capture_action(cx.listener(|this, _: &FindNext, _, cx| {
                    if this.find.is_open() {
                        this.find_step(true, cx);
                        cx.stop_propagation();
                    }
                }))
                .capture_action(cx.listener(|this, _: &FindPrevious, _, cx| {
                    if this.find.is_open() {
                        this.find_step(false, cx);
                        cx.stop_propagation();
                    }
                }))
                .capture_action(cx.listener(|this, _: &crate::actions::ContextMenu, window, cx| {
                    if this.open_focused_msg_context_menu(window, cx) {
                        cx.stop_propagation();
                    }
                }))
                // With the field empty and the start screen drawn, the arrows move the ring over its tiles and Return picks the tile that has it. They are asked before the
                // field is (and before the history of what was sent, which an empty new Thread has none of): once they got to it the arrows would move a caret that is nowhere.
                .capture_action(cx.listener(|this, _: &gpui_kit::component::input::MoveLeft, window, cx| {
                    if this.start_step(start_grid::Dir::Left, window, cx) {
                        cx.stop_propagation();
                    }
                }))
                .capture_action(cx.listener(|this, _: &gpui_kit::component::input::MoveRight, window, cx| {
                    if this.start_step(start_grid::Dir::Right, window, cx) {
                        cx.stop_propagation();
                    }
                }))
                .capture_action(cx.listener(|this, _: &MoveUp, window, cx| {
                    if this.start_step(start_grid::Dir::Up, window, cx) {
                        cx.stop_propagation();
                    }
                }))
                .capture_action(cx.listener(|this, _: &MoveDown, window, cx| {
                    if this.start_step(start_grid::Dir::Down, window, cx) {
                        cx.stop_propagation();
                    }
                }))
                .capture_action(cx.listener(|this, enter: &gpui_kit::component::input::Enter, window, cx| {
                    if !enter.secondary && !enter.shift && this.start_return(window, cx) {
                        cx.stop_propagation();
                    }
                }))
                // Ctrl-C stops the agent, as it does on the screen of the program; the field has no use for it.
                .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                    let keys = &event.keystroke;
                    let plain = !keys.modifiers.control && !keys.modifiers.platform && !keys.modifiers.alt && !keys.modifiers.shift;
                    // A letter while the keyboard is on the words of a message goes to the field, and the keyboard goes with it.
                    if this.letter_on_words(keys, window, cx) {
                        cx.stop_propagation();
                        return;
                    }
                    // The bar over a selection is up: Escape takes it away wherever the keyboard is in the chat (a press that selected has put it in
                    // the words that were pressed), and stops there: it is not the stop of the agent.
                    if keys.key == "escape" && plain && this.close_selection_bar(window, cx) {
                        cx.stop_propagation();
                        return;
                    }
                    // The box that edits his message is open: Escape closes it wherever the keyboard is in the chat, and stops there.
                    if keys.key == "escape" && plain && this.editing.is_some() {
                        this.close_edit(Some(window), cx);
                        cx.stop_propagation();
                        return;
                    }
                    // The keyboard is on a button or a row of the conversation (a stop of the Tab key): Escape is one step back, to the field,
                    // and it is not the stop of the agent yet.
                    if keys.key == "escape" && plain && this.step_back_to_field(window, cx) {
                        cx.stop_propagation();
                        return;
                    }
                    // The panel of the strip at the side is up (the pointer is on it): Escape shuts it, and stops there, as it is not the stop.
                    if keys.key == "escape" && plain && this.rail.update(cx, |rail, cx| rail.shut(cx)) {
                        cx.stop_propagation();
                        return;
                    }
                    // Escape, with nothing written, lets go of the question that waits; it is the card's own key when the card has the
                    // keyboard, and this is the field's (see `ask_dock`).
                    if keys.key == "escape" && plain && this.empty && this.terminal.read(cx).chat().is_some_and(|log| log.asked().is_some()) {
                        this.ask_act(ask_card::Act::Skip, window, cx);
                        cx.stop_propagation();
                        return;
                    }
                    // A permission waits and the keyboard is not in its card: Tab brings it there (`app.rs` leaves Tab to the chat while one
                    // waits), at the primary button, or at the first for Shift-Tab. The card's own keys go on from there.
                    if keys.key == "tab"
                        && !keys.modifiers.control
                        && !keys.modifiers.platform
                        && !keys.modifiers.alt
                        && this.ask.permit
                        && !this.ask.focus.contains_focused(window, cx)
                        && this.ask_take_keyboard(keys.modifiers.shift, window, cx)
                    {
                        cx.stop_propagation();
                        return;
                    }
                    // Escape stops it too, when there is nothing written that it would be taken for.
                    let escape = keys.key == "escape"
                        && plain
                        && this.empty
                        && this.terminal.read(cx).chat().is_some_and(|log| log.working.is_some() || log.asked().is_some());
                    let interrupt = keys.key == "c" && keys.modifiers.control && !keys.modifiers.platform && !keys.modifiers.alt;
                    if escape || interrupt {
                        this.stop(cx);
                        cx.stop_propagation();
                    }
                    // Option-Command-L opens the plan over the field, or shuts it (Option-Command-P is the tab's pin).
                    if keys.key == "l" && keys.modifiers.platform && keys.modifiers.alt && !keys.modifiers.control && !keys.modifiers.shift {
                        this.toggle_strip(cx);
                        cx.stop_propagation();
                    }
                    // Control-1..9 (or Option-1..9) picks a row of the question that waits without leaving the field.
                    if (keys.modifiers.control || keys.modifiers.alt)
                        && !keys.modifiers.platform
                        && !keys.modifiers.shift
                        && let Some(digit) = keys.key.as_bytes().first().copied().filter(|_| keys.key.len() == 1 && (b'1'..=b'9').contains(&keys.key.as_bytes()[0]))
                    {
                        let at = (digit - b'1') as usize;
                        if this.ask_reaches(at, cx) {
                            this.ask.draft.keys = true;
                            this.ask_act(ask_card::Act::Row(at), window, cx);
                            cx.stop_propagation();
                        }
                    }
                    // Option-H hides the card of the question that waits, and shows it again (`ask_card::HIDE`); with no question it is the key of a letter.
                    if keys.key == "h" && keys.modifiers.alt && !keys.modifiers.control && !keys.modifiers.platform && !keys.modifiers.shift && this.ask_toggle_shut(window, cx) {
                        cx.stop_propagation();
                    }
                }))
                .child(
                    div()
                        .flex_1()
                        .min_h_0()
                        .relative()
                        .flex()
                        .flex_col()
                        // The pinned chip has a line above the list (see `pins_chip`), so that it covers none of it.
                        .when(!hides, |this| {
                            this.children(finding).child(
                                named(div().flex_1().min_h_0().relative(), || "chat-transcript".to_string())
                                    // A selection, in what the agent said or in his words, is finished where the pointer is let go.
                                    .on_mouse_up(gpui_kit::MouseButton::Left, cx.listener(|this, event: &gpui_kit::MouseUpEvent, window, cx| this.look_at_selection(event.position, window, cx)))
                                    .child(cursor::top_of_list(&self.spans))
                                    .child(rest::card_mark(&marks, &view))
                                    .child(rows)
                                    .child(cursor::end_of_list(&self.spans, &view))
                                    .child(history_rail)
                                    // The message that is being answered sticks to the top, with the drawer of to-dos docked under it. What
                                    // they stand on is the pane's own ground from the top of the list to their foot, with the eight points of
                                    // air over them and the four between them in it: the list scrolls under all of that, and a half line of
                                    // the answer must not show in the air over the card (T2-8). Where the pane is see-through (the glass lets the
                                    // desktop through, and a card that is only a part of itself, as in every plain look, lets the window under it
                                    // through) a solid ground would show as a square round the card: there the stand has no fill and the rows are
                                    // cut at its foot instead (`cursor::below_stand`), which hides the same rows and leaves the pane as it is.
                                    .when(sticky.is_some() || todos.is_some(), |this| {
                                        let stand = div().flex().flex_col().gap(px(S1)).pt(px(S2)).children(sticky).children(todos);
                                        let stand = if theme.pane_is_see_through() { stand.child(cursor::foot_mark(&foot)) } else { stand.bg(pane(theme)) };
                                        this.child(
                                            in_column(named(stand, || "chat-sticky-ground".to_string())).absolute().top_0().left_0().right_0().pl(px(margin + gutter)).pr(px(margin)),
                                        )
                                    }),
                            )
                        })
                        .when(nothing && !covered, |this| this.child(greeting(&who, &cwd, hints, theme)))
                        .when(states_in_list, |this| this.child(self.states.clone()))
                        .when(middle, |this| this.child(self.top_mark()))
                        .children(start_over),
                )
                .child(rest::pane_mark(&marks, &view))
                .children(placed)
                .children(selection)
                .children(self.msg_menu_layer(cx))
                .children(self.small_menu_layer(cx))
                .children(self.omp_sheet.as_ref().map(|open| open.sheet.clone()))
                .children(self.agent_sheet.as_ref().map(|open| open.sheet.clone()))
                .children(self.picker_sheet.as_ref().map(|open| open.sheet.clone()))
                .children(self.side_card()),
            || "chat".to_string(),
        )
    }
}
