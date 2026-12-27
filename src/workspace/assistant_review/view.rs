use super::*;
use crate::controls;
use crate::design;

fn scope_of(one: &Decision) -> String {
    match &one.reach {
        Reach::Agent { agent } => tr_f!("Only for {agent}", agent = agent),
        Reach::Project => tr!("All agents in this Project").to_string(),
    }
}

fn decision_text(one: &Decision) -> gpui_kit::AnyElement {
    div().flex().flex_col().flex_none().min_w_0()
        .children(one.text.split('\n').map(|line| div().child(SharedString::from(line.to_string())))).into_any_element()
}

fn origin_of(one: &Decision, linked: bool) -> String {
    let mut facts = vec![scope_of(one)];
    facts.push(match &one.source {
        None => tr!("Written here").to_string(),
        Some(_) if !linked => tr!("Source unavailable").to_string(),
        Some(source) => {
            let origin = super::super::assistant_proposal::provenance::public_title(&source.title).unwrap_or(tr!("Thread"));
            let mut label = format!("{} · {} · {}", tr!("Source"), source.agent, origin);
            if let Some(message) = source.message {
                label.push_str(&format!(" #{message}"));
            }
            label
        }
    });
    facts.join(" · ")
}

fn comparison<'a>(card: &'a Review, key: &str) -> Option<&'a Candidate> {
    card.rows.get(*card.positions.get(key)?)
}

fn location(card: &Review, one: &Decision, linked: bool) -> String {
    let source = origin_of(one, linked);
    match &card.topics {
        None => format!("{} · {source}", tr!("Topic unavailable")),
        Some(groups) => {
            let topic = groups.get(one.id.as_str()).map(String::as_str).unwrap_or(tr!("Ungrouped"));
            format!("{topic} · {source}")
        }
    }
}

pub(super) fn reason(row: &Candidate) -> &'static str {
    if row.peer.is_none() { return tr!("Age limit reached") }
    if row.similar { tr!("Possible conflict") } else { tr!("Repeated wording") }
}

fn facts_of(row: &Candidate, card: &Review, linked: bool) -> String {
    let now = card.now;
    let one = &row.note;
    let mut facts = vec![
        crate::elapsed::ago(now.saturating_sub(one.changed.max(one.made)))
    ];
    facts.push(format!("v{}", one.revision));
    if row.sleeping { facts.push(tr!("Snoozed").to_string()); }
    if row.reviewed { facts.push(tr!("Reviewed").to_string()); }
    if row.due && row.aged {
        let days = now.saturating_sub(one.changed.max(one.made)) / age::DAY;
        facts.push(tr_f!("Unchanged for {days} full days", days = days));
    }
    if row.peer.is_some() { facts.push(reason(row).to_string()); }
    if row.on_overview { facts.push(tr!("On overview").to_string()); }
    if pinned(one) { facts.push(tr!("Pinned").to_string()); }
    if one.required { facts.push(tr!("Required").to_string()); }
    facts.push(location(card, one, linked));
    facts.join(" · ")
}

impl Workspace {
    pub(in crate::workspace) fn render_assistant_review(
        &mut self,
        (width, height): (f32, f32),
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<gpui_kit::AnyElement> {
        let Some(card) = &self.review else {
            probe::forget_named("assistant-review");
            return None;
        };
        let owners = self.assistants_seen();
        if self.space_tie(card.pane, cx).as_ref() != Some(&card.tie)
            || owners.snapshot.get(&card.tie.assistant).is_none_or(|owner| owner.revision != card.revision)
            || Anchor::check(&owners.snapshot, &card.tie.assistant, &card.tie.project).is_err()
        {
            self.review_unavailable(window, cx);
            return None;
        }
        let theme = self.theme;
        let mut button = |id: &str, label: &'static str, primary: bool, action: Action| {
            let kind = if primary { widgets::Kind::Primary } else { widgets::Kind::Quiet };
            let identity = card.identity.clone();
            self.notes_button(format!("assistant-review-{id}"), label, kind, cx, move |this, window, cx| {
                if this.review.as_ref().is_some_and(|current| std::rc::Rc::ptr_eq(&current.identity, &identity)) {
                    this.review_act(action, window, cx);
                }
            })
        };
        let can_open = |one: &Decision| approval::linked(&owners.snapshot, one);
        let location = |one: &Decision| location(card, one, can_open(one));
        let offer_location = |one: &Decision| format!("v{} · {}", one.revision, location(one));
        let facts = |row: &Candidate| facts_of(row, card, can_open(&row.note));
        let mut body = Vec::new();
        let mut foot = Vec::new();
        if card.failed {
            body.push(Self::notes_line(tr!("Memory changed or couldn’t be saved. Reload to review it again.").to_string(), theme.text));
            foot.push(button("topics", tr!("Memory"), false, Action::Topics));
            foot.push(button("reload", tr!("Reload"), true, Action::Reload));
        } else if let Some(Action::Offer(i)) = card.asking {
            let one = card.offers.get(i)?;
            body.push(Self::notes_line(tr!("Use this proposal for future work?").to_string(), theme.text));
            body.push(Self::notes_line(offer_location(one), theme.text_dim));
            body.push(decision_text(one));
            foot.push(button("back", tr!("Back"), false, Action::Back));
            if can_open(one) {
                body.push(button("offer-source", tr!("Open Thread"), false, Action::OfferSource(i)));
            }
            if flaggable(one) {
                foot.push(button("reject", tr!("Reject"), false, Action::Reject(i)));
                if approval::available_origin(&owners.snapshot, one) {
                    foot.push(button("accept", tr!("Accept"), true, Action::Accept(i)));
                } else {
                    foot.push(button("reload", tr!("Reload"), true, Action::Reload));
                }
            }
            if card.prefs.stale_offer(one, card.now) {
                body.push(Self::notes_line(tr!("Stale proposal. Renewing keeps it pending.").to_string(), theme.warn));
                if flaggable(one) {
                    body.push(button("renew", tr!("Renew proposal"), false, Action::Renew(i)));
                }
            } else if flaggable(one) {
                body.push(button("stale", tr!("Mark stale"), false, Action::FlagOffer(i)));
            }
            body.push(button("delay-offer", tr!("Snooze for a day"), false, Action::DelayOffer(i)));
        } else if let Some(Action::Restore(i)) = card.asking {
            let one = card.retired.get(i)?;
            body.push(Self::notes_line(tr!("Restore this decision for future work in its original scope?").to_string(), theme.text));
            body.push(Self::notes_line(location(one), theme.text_dim));
            body.push(decision_text(one));
            foot.push(button("back", tr!("Back"), false, Action::Back));
            foot.push(button("confirm-restore", tr!("Restore"), true, Action::Restore(i)));
        } else if card.batch.confirming {
            let count = card.batch.count();
            let conflict = retire::conflict(&card.batch, &card.rows);
            if card.batch.retiring {
                body.push(Self::notes_line(tr_f!("Retire {count} checked decisions from future work?", count = count), theme.text));
                body.push(Self::notes_line(tr!("Earlier Threads keep their history. Restore retired decisions here at any time.").to_string(), theme.text_dim));
            } else {
                body.push(Self::notes_line(tr_f!("Keep {count} checked versions until they change?", count = count), theme.text));
            }
            if conflict {
                body.push(Self::notes_line(tr!("Uncheck the matching copy you want to keep before retiring the others.").to_string(), theme.warn));
            }
            for (i, row) in card.rows.iter().enumerate().filter(|(i, _)| card.batch.contains(*i)) {
                if card.batch.retiring {
                    body.push(Self::notes_line(tr!("Retire").to_string(), theme.text));
                }
                body.push(Self::notes_line(facts(row), theme.text_dim));
                body.push(probe::named(div().flex_none().child(decision_text(&row.note)),
                    move || format!("assistant-review-preview-{i}")).into_any_element());
                if let Some((key, _)) = &row.peer {
                    if let Some(copy) = comparison(card, key) {
                        let heading = if card.batch.retiring { tr!("Stays active") } else { reason(row) };
                        body.push(Self::notes_line(heading.to_string(), theme.text));
                        body.push(Self::notes_line(facts(copy), theme.text_dim));
                        body.push(decision_text(&copy.note));
                    }
                }
            }
            foot.push(button("back", tr!("Back"), false, Action::Back));
            if card.batch.retiring {
                if !conflict {
                    foot.push(button("confirm-retire", tr!("Retire selection"), true, Action::Retire));
                }
            } else {
                if !conflict {
                    foot.push(button("retire", tr!("Retire…"), false, Action::PreviewRetire));
                }
                foot.push(button("mark", tr!("Mark reviewed"), true, Action::Mark));
            }
        } else if let Some(i) = card.selected {
            let one = &card.rows[i].note;
            body.push(Self::notes_line(facts(&card.rows[i]), theme.text_dim));
            body.push(div().flex().flex_col().flex_none().min_w_0().text_color(theme.text)
                .children(one.text.lines().map(|line| div().child(SharedString::from(line.to_string())))).into_any_element());
            if let Some((key, _)) = &card.rows[i].peer
                && let Some(copy) = comparison(card, key)
            {
                body.push(Self::notes_line(facts(copy), theme.text_dim));
                body.push(decision_text(&copy.note));
            }
            if can_open(one) {
                body.push(button("source", tr!("Open Thread"), false, Action::Source(i)));
            }
            if !one.before.is_empty() {
                body.push(Self::notes_line(tr!("Previous versions").to_string(), theme.text));
                for earlier in &one.before {
                    body.push(Self::notes_line(crate::elapsed::ago(card.now.saturating_sub(earlier.at)), theme.text_dim));
                    body.push(Self::notes_line(earlier.text.clone(), theme.text));
                }
            }
            if matches!(card.asking, Some(Action::Keep)) {
                body.push(Self::notes_line(tr!("Keep marks this version as reviewed until it changes.").to_string(), theme.text_dim));
                foot.push(button("cancel", tr!("Cancel"), false, Action::Back));
                foot.push(button("confirm-keep", tr!("Keep"), true, Action::Keep));
            } else if matches!(card.asking, Some(Action::Forget)) {
                body.push(Self::notes_line(tr!("Forget this decision? Existing Threads keep their history.").to_string(), theme.text_dim));
                foot.push(button("cancel", tr!("Cancel"), false, Action::Back));
                foot.push(button("confirm", tr!("Forget"), true, Action::Forget));
            } else {
                foot.push(button("back", tr!("Back"), false, Action::Back));
                if !one.required && !pinned(one) {
                    foot.push(button("forget", tr!("Forget"), false, Action::Ask));
                }
                if card.rows[i].due {
                    body.push(button("later", tr!("Snooze for a day"), false, Action::Later));
                }
                if card.rows[i].reviewed || card.rows[i].sleeping {
                    foot.push(button("reopen", tr!("Review again"), true, Action::Reopen));
                } else {
                    foot.push(button("keep", tr!("Keep"), true, Action::AskKeep));
                }
            }
        } else {
            let (daily, threshold) = card.prefs.setting(card.tie.project.as_str());
            body.push(button("topics", tr!("Review topic files"), false, Action::Topics));
            let visible = |one: &Decision| card.all || !card.prefs.asleep(one, card.now);
            let mut offers = card.offers.iter().enumerate().filter(|(_, one)| visible(one)).peekable();
            if offers.peek().is_some() {
                body.push(Self::notes_line(tr!("Proposals").to_string(), theme.text));
                for (i, one) in offers {
                    body.push(Self::notes_line(offer_location(one), theme.text_dim));
                    body.push(decision_text(one));
                    if card.prefs.stale_offer(one, card.now) {
                        body.push(Self::notes_line(tr!("Stale proposal").to_string(), theme.warn));
                    }
                    body.push(button(&format!("offer-{i}"), tr!("Review"), false, Action::AskOffer(i)));
                }
            } else if card.rows.is_empty() || (!card.all && !card.rows.iter().any(|row| row.due)) {
                body.push(Self::notes_line(tr!("No decisions need review in this Project.").to_string(), theme.text));
            }
            if !card.all && (card.rows.iter().any(|row| !row.due) || card.offers.iter().any(|one| !visible(one))) {
                body.push(button("all", tr!("Review other decisions"), false, Action::Toggle));
            } else if card.all {
                body.push(button("due", tr!("Show flagged decisions"), false, Action::Toggle));
            }
            let mut group = None;
            for (i, candidate) in card.rows.iter().enumerate().filter(|(_, row)| row.due || card.all) {
                let one = &candidate.note;
                let heading = if !candidate.due { tr!("Other decisions") }
                    else { reason(candidate) };
                if group != Some(heading) {
                    let title = if candidate.due && candidate.peer.is_none() {
                        tr_f!("Review after {days} full days", days = threshold)
                    } else {
                        heading.to_string()
                    };
                    body.push(Self::notes_line(title, theme.text));
                    group = Some(heading);
                }
                let mut actions = div().flex().flex_wrap().gap(px(controls::MD));
                if candidate.due {
                    let checked = card.batch.contains(i);
                    let label = if checked { tr!("Uncheck") } else { tr!("Check") };
                    actions = actions.child(button(&format!("check-{i}"), label, checked, Action::Check(i)));
                }
                let mut row = div().flex().flex_col().flex_none().gap(px(design::XS)).p(px(design::SM)).bg(design::wash(&theme))
                    .child(Self::notes_line(facts(candidate), theme.text_dim))
                    .child(div().truncate().child(SharedString::from(one.text.clone())));
                if let Some((key, text)) = &candidate.peer {
                    if let Some(copy) = comparison(card, key) {
                        row = row.child(Self::notes_line(location(&copy.note), theme.text_dim));
                    }
                    row = row.child(Self::notes_line(text.clone(), theme.text_dim));
                }
                body.push(row.child(actions.child(button(&format!("open-{i}"), tr!("Review"), false, Action::Open(i)))).into_any_element());
            }
            if !card.retired.is_empty() {
                body.push(Self::notes_line(tr!("Retired decisions").to_string(), theme.text));
                for (i, one) in card.retired.iter().enumerate() {
                    body.push(Self::notes_line(location(one), theme.text_dim));
                    body.push(decision_text(one));
                    body.push(button(&format!("restore-{i}"), tr!("Restore"), false, Action::AskRestore(i)));
                }
            }
            let label = if daily { tr!("Automatic review on") } else { tr!("Automatic review off") };
            let mut schedule = div().flex().flex_wrap().gap(px(controls::MD))
                .child(button("daily", label, daily, Action::Daily));
            if daily {
                let interval = card.prefs.interval(card.tie.project.as_str());
                for (days, words) in [(1, tr!("Every 24 hours")), (7, tr!("Every 7 days")), (14, tr!("Every 14 days")), (30, tr!("Every 30 days"))] {
                    let key = if days == 7 { "interval".to_owned() } else { format!("interval-{days}") };
                    let act = if days == 7 { Action::Weekly } else { Action::Interval(days) };
                    schedule = schedule.child(button(&key, words, interval == days, act));
                }
            }
            if daily {
                let current = card.prefs.interval(card.tie.project.as_str());
                if ![1, 7, 14, 30].contains(&current) {
                    body.push(Self::notes_line(tr_f!("Days between reviews · {n}", n = current), theme.text));
                }
                if current > 1 {
                    schedule = schedule.child(button("interval-less", tr!("One day less"), false, Action::Interval(current - 1)));
                }
                if current < 365 {
                    schedule = schedule.child(button("interval-more", tr!("One day more"), false, Action::Interval(current + 1)));
                }
            }
            body.push(schedule.flex_none().into_any_element());
            body.push(Self::notes_line(tr!("Local checks catch up after sleep or restart.").to_string(), theme.text_dim));
            body.push(Self::notes_line(card.prefs.summary(card.tie.project.as_str(), card.now), theme.text));
            body.push(Self::notes_line(tr!("Flag decisions by age in this Project").to_string(), theme.text));
            let mut ages = div().flex().flex_wrap().gap(px(controls::MD));
            for (days, label) in [(3, tr!("3 days")), (5, tr!("5 days")), (7, tr!("7 days")), (14, tr!("14 days")), (0, tr!("Never"))] {
                ages = ages.child(button(&format!("days-{days}"), label, days == threshold, Action::Days(days)));
            }
            body.push(ages.flex_none().into_any_element());
            body.push(Self::notes_line(tr!("Mark proposals stale after").to_string(), theme.text));
            let retention = card.prefs.retention(card.tie.project.as_str());
            let mut periods = div().flex().flex_wrap().gap(px(controls::MD));
            for (days, label) in [(1, tr!("Daily")), (7, tr!("7 days")), (30, tr!("30 days")), (90, tr!("90 days")), (0, tr!("Never"))] {
                periods = periods.child(button(&format!("retention-{days}"), label, retention == days, Action::Retention(days)));
            }
            if ![0, 1, 7, 30, 90].contains(&retention) {
                body.push(Self::notes_line(tr_f!("Days until flagged · {n}", n = retention), theme.text));
            }
            if retention > 1 {
                periods = periods.child(button("retention-less", tr!("One day less"), false, Action::Retention(retention - 1)));
            }
            if retention < 365 {
                periods = periods.child(button("retention-more", tr!("One day more"), false, Action::Retention(retention + 1)));
            }
            body.push(periods.flex_none().into_any_element());
            body.push(Self::notes_line(tr!("Similar decisions can still appear. Nothing is removed automatically.").to_string(), theme.text_dim));
            let count = card.batch.count();
            let total = card.rows.iter().filter(|row| row.due).count();
            if total > 0 {
                foot.push(Self::notes_line(tr_f!("Checked {count} of {total}", count = count, total = total), theme.text));
            }
            if count > 0 {
                foot.push(button("preview", tr!("Review selection"), true, Action::Preview));
            } else {
                foot.push(button("reload", tr!("Refresh"), false, Action::Reload));
            }
        }
        foot.push(self.notes_button("assistant-review-close".into(), tr!("Close"), widgets::Kind::Quiet, cx, |this, window, cx| {
            this.close_review(window, cx);
        }));
        let wide = (width - 24.0).clamp(1.0, 480.0);
        let room = (height - 24.0).max(1.0);
        let scroll = div().id(if card.batch.retiring {
            "assistant-review-retire-list"
        } else if card.batch.confirming {
            "assistant-review-preview"
        } else if card.asking.is_some() || card.selected.is_some() {
            "assistant-review-detail"
        } else {
            "assistant-review-list"
        }).flex().flex_col().min_h_0().gap(px(controls::MD))
            .overflow_y_scroll().max_h(px((room - 140.0).clamp(64.0, 440.0))).children(body);
        let frame = anatomy::sheet_frame(&theme).absolute().top(px(((height - 580.0) / 2.0).max(12.0)))
            .left(px((width - wide) / 2.0)).w(px(wide)).max_h(px(room)).min_h_0()
            .p(px(anatomy::SHEET_PAD)).gap(px(controls::MD)).occlude()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(anatomy::head(&theme, tr!("Tidy up memory"), [anatomy::sub(theme.text_dim).truncate().child(SharedString::from(card.name.clone()))]))
            .child(probe::named(scroll, || "assistant-review-list".to_string()))
            .child(anatomy::foot(foot).flex_wrap().flex_none());
        Some(div().id("assistant-review-layer").key_context(modes::ASSISTANT_NOTES).absolute().top_0().left_0().size_full()
            .occlude().track_focus(&card.focus)
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                cx.stop_propagation();
                if event.keystroke.key == "escape" && !event.is_held {
                    if this.review.as_ref().is_some_and(|card| card.batch.confirming || card.selected.is_some() || card.asking.is_some()) {
                        this.review_act(Action::Back, window, cx);
                    } else {
                        this.close_review(window, cx);
                    }
                }
            }))
            .on_mouse_down(MouseButton::Left, cx.listener(|this, _: &MouseDownEvent, window, cx| this.close_review(window, cx)))
            .child(controls::mount(probe::named(frame, || "assistant-review".to_string()), "assistant-review"))
            .into_any_element())
    }
}
