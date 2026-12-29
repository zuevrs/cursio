//! Search only the conversations and tasks that this assistant's page is already allowed to show.
mod collection;
mod run;
pub(super) use run::{dated_status, preview, status, summary};
mod transfer;
mod context;
pub use transfer::Transfer;
pub(crate) use transfer::excerpt as transfer_excerpt;
mod pages;
mod records;
mod scope;
use scope::Scope;

impl Scope {
    fn includes(self, task: &Task) -> bool {
        self.accepts(task.stand == Stand::Done, matches!(task.stand, Stand::Blocked | Stand::Failed))
    }
}

mod navigation;
pub(super) use navigation::Navigation;
use super::*;
use crate::assistant_space::messages::saved;
use std::sync::{Arc, atomic::{AtomicBool, Ordering}};

pub(super) struct Results {
    key: Arc<saved::Key>,
    stop: Arc<AtomicBool>,
    ready: Option<saved::Answer>,
    pages: pages::Pages<saved::Cursor>,
    _task: gpui_kit::Task<()>,
}

impl Drop for Results {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}


fn belongs(caller: Option<&str>, binding: &str) -> bool {
    !binding.is_empty() && caller == Some(binding)
}

/// Change direction only after deduplication, limiting and assignment of navigation indices.
fn ordered<T>(mut rows: Vec<T>, oldest: bool) -> Vec<T> {
    if oldest {
        rows.reverse();
    }
    rows
}

fn conversation(key: &str) -> Option<&str> {
    key.strip_prefix("began-").or_else(|| key.strip_prefix("ended-")).filter(|id| !id.is_empty())
}

#[derive(Default)]
struct Numbers<'a> {
    ids: std::collections::BTreeMap<&'a str, usize>,
    collisions: std::collections::HashSet<String>,
}

impl<'a> Numbers<'a> {
    fn record(&mut self, binding: &'a str) {
        if !binding.is_empty() {
            let next = self.ids.len() + 1;
            self.ids.entry(binding).or_insert(next);
        }
    }

    fn number(&self, binding: &str) -> Option<usize> {
        self.ids.get(binding).copied().filter(|_| self.ids.len() > 1)
    }
}

impl Numbers<'_> {
    fn title(&self, title: &str, binding: &str) -> String {
        match self.number(binding) {
            Some(n) if title == tr!("Thread") || self.collisions.contains(&crate::fold::lower(title)) => format!("{title} {n}"),
            _ => title.to_owned(),
        }
    }
}

fn numbers(space: &Space) -> Numbers<'_> {
    let mut ids = Numbers::default();
    let mut titles = std::collections::HashSet::new();
    for chat in &space.chats {
        if !titles.insert(crate::fold::lower(chat.title.trim())) {
            ids.collisions.insert(crate::fold::lower(chat.title.trim()));
        }
    }
    for event in space.events.iter().rev() {
        if let Some(binding) = conversation(&event.key) {
            ids.record(binding);
        }
    }
    for chat in &space.chats {
        ids.record(&chat.binding);
    }
    ids
}

fn recency(space: &Space, oldest: bool, pin_current: bool) -> Vec<usize> {
    let events = space.events.iter().filter_map(|event| conversation(&event.key).map(|id| (id, event.at)));
    let work = space.tasks.iter().chain(&space.older_tasks).filter_map(|task| task.caller.as_deref().map(|id| (id, task.at)));
    collection::groups(space.chats.iter().enumerate().map(|(index, chat)| {
        (index, chat.binding.as_str(), chat.here, chat.at)
    }), events.chain(work), oldest, pin_current)
}

fn heading(chat: &Chat, ids: &Numbers<'_>) -> String {
    let title = chat.title.trim();
    let safe = if collection::metadata(title).is_none() || title == chat.binding { tr!("Thread") } else { title };
    let title = ids.title(safe, &chat.binding);
    if chat.here {
        format!("{} · {title}", tr!("This one"))
    } else if chat.retired {
        format!("{} · {title}", tr!("Earlier Thread"))
    } else {
        title
    }
}

impl ChatView {
    fn chat_detail(space: &Space, chat: &Chat, work: &[(usize, &Task)]) -> String {
        let count = work.len();
        let mut context = Vec::new();
        let lead = run::lead(work);
        if let Some(at) = chat.at.filter(|at| *at > 0 && lead.is_none_or(|task| task.at < *at)) {
            context.push(when(at));
        }
        if count > 0 {
            context.push(format!("{} {count}", tr!("Tasks")));
        }
        if let Some(task) = lead {
            let detail = run::detail(task, space, &[]);
            context.insert(0, if task.title.trim().is_empty() || task.title == chat.title || task.title == task.key {
                detail
            } else {
                format!("{detail} · {}", task.title.trim())
            });
        }
        context.extend([&chat.project, &chat.agent].into_iter()
            .filter_map(|s| collection::metadata(s)).map(str::to_owned));
        context.join(" · ")
    }

    pub(super) fn focus_history(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.set_space_tab(PageTab::History, cx);
        self.prepare_history_search(true, window, cx);
        if let Some(field) = &self.assistant_page.search {
            let focus = field.read(cx).focus.clone();
            window.focus(&focus, cx);
        }
    }

    pub(in crate::chat_ui) fn prepare_history_search(&mut self, shown: bool, window: &mut Window, cx: &mut Context<Self>) {
        if !shown || self.assistant_page.tab != PageTab::History {
            self.assistant_page.saved_search.borrow_mut().take();
            self.assistant_page.history_keys.get_mut().context = None;
            if self.assistant_page.search.take().is_some() {
                self.assistant_page.history_keys.get_mut().reset();
                self.assistant_page.history_scroll.set_offset(gpui_kit::Point::default());
            }
        } else if self.assistant_page.search.is_none() {
            let field = cx.new(|cx| Field::new(tr!("Search Threads, tasks and messages"), self.theme, WORDS, window, cx));
            let query = &self.assistant_page.history_keys.get_mut().query;
            if !query.is_empty() {
                field.update(cx, |field, cx| field.preset(query, window, cx));
            }
            cx.subscribe(&field, |this, field, _: &FieldEvent, cx| {
                if this.assistant_page.search.as_ref() != Some(&field) {
                    return;
                }
                let query = field.read(cx).text().to_owned();
                let keys = this.assistant_page.history_keys.get_mut();
                if keys.query == query {
                    return;
                }
                keys.query = query;
                this.assistant_page.saved_search.get_mut().take();
                this.assistant_page.history_keys.get_mut().reset();
                this.assistant_page.folded_history.clear();
                this.assistant_page.history_scroll.set_offset(gpui_kit::Point::default());
                cx.notify();
            }).detach();
            self.assistant_page.search = Some(field);
        }
    }

    fn change_history_scope(&mut self, scope: Scope, window: &mut Window, cx: &mut Context<Self>) {
        let page = &mut self.assistant_page;
        let keys = page.history_keys.get_mut();
        keys.scope = scope;
        keys.reset();
        page.saved_search.get_mut().take();
        page.folded_history.clear();
        page.history_scroll.set_offset(gpui_kit::Point::default());
        if let Some(field) = &page.search {
            window.focus(&field.read(cx).focus.clone(), cx);
        }
        cx.notify();
    }

    pub(super) fn history_bar(&self, field: &Entity<Field>, space: &Space, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let clear = field.clone();
        let button = crate::controls::small_button("assistant-history-clear", assets::CLOSE, theme)
            .tip_said(tr!("Clear"), None)
            .on_click(move |_: &ClickEvent, window, cx| {
                cx.stop_propagation();
                clear.update(cx, |field, cx| field.clear(window, cx));
                window.focus(&clear.read(cx).focus.clone(), cx);
            });
        let oldest = self.assistant_page.oldest_first;
        let label = if oldest { tr!("Oldest first") } else { tr!("Newest first") };
        let direction = crate::controls::chip("assistant-history-order", label, theme)
            .icon(if oldest { assets::CHEVRON_UP } else { assets::CHEVRON_DOWN })
            .on_mouse_down(gpui_kit::MouseButton::Left, |_, window, _| window.prevent_default())
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                cx.stop_propagation();
                let page = &mut this.assistant_page;
                page.oldest_first = !page.oldest_first;
                page.history_keys.get_mut().reset();
                page.history_scroll.set_offset(gpui_kit::Point::default());
                cx.notify();
            }));
        let scope = self.assistant_page.history_keys.borrow().scope;
        let label = match scope {
            Scope::All => tr!("All"),
            Scope::Threads => tr!("Threads"),
            Scope::Unfinished => tr!("Unfinished"),
            Scope::Errors => tr!("Errors"),
        };
        let filter = crate::controls::chip("assistant-history-scope", label, theme)
            .selected(scope != Scope::All)
            .on_mouse_down(gpui_kit::MouseButton::Left, |_, window, _| window.prevent_default())
            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                cx.stop_propagation();
                this.change_history_scope(scope.next(), window, cx);
            }));
        let picking = self.assistant_page.history_keys.borrow().context.is_some();
        let input = field.clone();
        let row = div()
            .id("assistant-history-search")
            .w_full().mt(px(S2)).px(px(S2)).h(px(LINE_LEAST))
            .flex().items_center().gap(px(S2))
            .child(glyph(assets::SEARCH, crate::controls::ICON, theme.text_faint))
            .child(div().flex_1().min_w_0().overflow_hidden().child(field.clone()))
            .when(!field.read(cx).text().is_empty(), |row| row.child(named(button, || "assistant-history-clear".to_string())))
            .on_click({
                let focus = field.read(cx).focus.clone();
                move |_: &ClickEvent, window, cx| window.focus(&focus, cx)
            })
            .on_key_down(cx.listener(move |this, event: &KeyDownEvent, window, cx| {
                match event.keystroke.key.as_str() {
                    "escape" if picking => this.cancel_context(cx),
                    "enter" | "up" | "down" if picking => {},
                    "escape" if input.read(cx).text().is_empty() && scope != Scope::All => {
                        this.change_history_scope(Scope::All, window, cx);
                    }
                    "escape" if input.read(cx).text().is_empty() => window.focus(&this.focus, cx),
                    "escape" => input.update(cx, |field, cx| field.clear(window, cx)),
                    key @ ("home" | "end") if input.read(cx).text().is_empty() && event.keystroke.modifiers == Default::default() => {
                        this.result_key(key, window, cx);
                    }
                    key @ ("enter" | "down" | "up") if event.keystroke.modifiers == Default::default() => {
                        this.result_key(key, window, cx);
                    }
                    "enter" => {},
                    _ => return,
                }
                cx.stop_propagation();
            }));
        let options = div().w_full().flex().flex_wrap().gap(px(S1))
            .when(!picking, |row| row.child(named(filter, || "assistant-history-scope".to_string())))
            .child(named(direction, || "assistant-history-order".to_string()));
        let search = div().w_full().flex().flex_col().child(named(row, || "assistant-history-search".to_string())).child(options);
        if !picking && space.transfers.is_empty() {
            return search.into_any_element();
        }
        div().w_full().flex().flex_col().child(search).child(self.context_bar(space, cx)).into_any_element()
    }

    /// The bounded activity feed is not the inventory of readable Threads.
    pub(super) fn history_rows(&self, space: &Space, cx: &mut Context<Self>) -> Vec<AnyElement> {
        if self.assistant_page.history_keys.borrow().scope != Scope::All {
            return self.history_hits(space, &[], cx);
        }
        self.begin_results();
        let mut rows = Vec::new();
        let ids = numbers(space);
        let mut shown = std::collections::HashSet::new();
        let mut groups = records::by_caller(space.tasks.iter(), |task| task.caller.as_deref());
        let mut events = std::collections::HashMap::new();
        for (at, event) in space.events.iter().enumerate() {
            if let Some(binding) = conversation(&event.key) {
                events.entry(binding).or_insert(at);
            }
        }
        for index in recency(space, self.assistant_page.oldest_first, true) {
            let chat = &space.chats[index];
            let binding = chat.binding.as_str();
            shown.insert(binding);
            let name = events.get(binding).map_or_else(
                || format!("assistant-space-chat-{index}"),
                |at| format!("assistant-space-event-{at}"),
            );
            let work = groups.remove(binding).unwrap_or_default();
            let detail = Self::chat_detail(space, chat, &work);
            let talk = self.result_line(name, heading(chat, &ids), detail, dim(self.theme), Go::Conversation(chat.binding.clone()), cx);
            rows.push(if work.is_empty() { talk } else { self.history_group(binding, talk, work, space, cx) });
        }
        let task_keys: std::collections::HashSet<_> = space.tasks.iter().map(|task| task.key.as_str()).collect();
        let mut seen = std::collections::HashSet::new();
        for (index, task) in ordered(space.tasks.iter().enumerate().collect(), self.assistant_page.oldest_first) {
            if task.caller.as_deref().is_none_or(|id| id.is_empty() || !shown.contains(id)) && seen.insert(task.key.as_str()) {
                rows.push(self.worker_hit(index, task, space, cx));
            }
        }
        for (at, event) in ordered(space.events.iter().enumerate().collect(), self.assistant_page.oldest_first) {
            if conversation(&event.key).is_some_and(|id| shown.contains(id)) {
                continue;
            }
            if let Go::Task(key) = &event.go
                && (task_keys.contains(key.as_str()) || !seen.insert(key.as_str())) {
                continue;
            }
            let mut line = event.clone();
            if let Some(binding) = conversation(&event.key) {
                line.what = ids.title(&event.what, binding);
            }
            if line.go == Go::Nowhere {
                let detail = if line.at > 0 { format!("{} · {}", line.how, when(line.at)) } else { line.how };
                rows.push(self.result_line(format!("assistant-space-event-{at}"), line.what, detail,
                    colour(line.ink, self.theme), Go::Nowhere, cx));
            } else {
                rows.push(self.event_line(format!("assistant-space-event-{at}"), &line, cx));
            }
        }
        rows
    }

    pub(crate) fn still_shows_history_hit(&self, key: &Arc<saved::Key>) -> bool {
        self.space_is_up() && !self.assistant_page.settings && self.evidence.proof.is_none()
            && self.assistant_page.tab == PageTab::History && self.assistant_page.saved_search.borrow().as_ref().is_some_and(|page| {
            crate::assistant_space::messages::same_read(&page.key, key) && page.ready.as_ref().is_some_and(|answer| !answer.hits.is_empty())
        })
    }

    fn message_hits(&self, space: &Space, words: &[String], cx: &mut Context<Self>) -> Vec<AnyElement> {
        if words.is_empty() {
            self.assistant_page.saved_search.borrow_mut().take();
            return Vec::new();
        }
        let Some(search) = self.assistant_page.messages.as_ref() else {
            self.assistant_page.saved_search.borrow_mut().take();
            return Vec::new();
        };
        let Some(request) = search(words, cx) else {
            self.assistant_page.saved_search.borrow_mut().take();
            return vec![self.nothing_words(tr!("Some messages are unavailable"))];
        };
        let job = request.job;
        if job.key.threads.is_empty() {
            self.assistant_page.saved_search.borrow_mut().take();
        } else if self.assistant_page.saved_search.borrow().as_ref().is_none_or(|old| old.key != job.key || old.pages.reload) {
            let mut pages = self.assistant_page.saved_search.borrow().as_ref()
                .filter(|old| old.key == job.key).map(|old| old.pages.clone()).unwrap_or_default();
            let start = pages.start();
            let key = job.key.clone();
            let stop = job.stop.clone();
            let task = cx.spawn(async move |this, cx| {
                cx.background_executor().timer(std::time::Duration::from_millis(180)).await;
                let wanted = job.key.clone();
                let worker = Arc::new(job);
                let read = worker.clone();
                let hits = cx.background_executor().spawn(async move { read.run_from(start) }).await;
                let sources = Arc::new(hits.hits.iter().filter_map(|hit| hit.target.saved.clone()).collect::<Vec<_>>());
                let current = this.update(cx, |this, cx| {
                    let slot = this.assistant_page.saved_search.get_mut();
                    let Some(page) = slot.as_mut().filter(|page| crate::assistant_space::messages::same_read(&page.key, &wanted)) else { return false };
                    let found = !hits.hits.is_empty() || hits.next.is_some();
                    page.ready = Some(hits);
                    cx.notify();
                    found
                });
                if !matches!(current, Ok(true)) {
                    return;
                }
                // A switch made outside this window need not send a field event.
                loop {
                    cx.background_executor().timer(std::time::Duration::from_secs(2)).await;
                    if worker.stop.load(Ordering::Relaxed) {
                        break;
                    }
                    let check = worker.clone();
                    let files = sources.clone();
                    if cx.background_executor().spawn(async move {
                        check.still_allowed() && files.iter().all(|place| place.unchanged())
                    }).await {
                        continue;
                    }
                    let _ = this.update(cx, |this, cx| {
                        if let Some(page) = this.assistant_page.saved_search.get_mut().as_mut().filter(|page| crate::assistant_space::messages::same_read(&page.key, &wanted)) {
                            page.ready = Some(saved::Answer::unavailable());
                            cx.notify();
                        }
                    });
                    break;
                }
            });
            *self.assistant_page.saved_search.borrow_mut() = Some(Results { key, stop, pages, ready: None, _task: task });
        }
        let mut pending = false;
        let mut missing = false;
        let shown = self.assistant_page.saved_search.borrow();
        let mut saved_hits = &[][..];
        if let Some(page) = &*shown {
            if let Some(hits) = &page.ready {
                missing = hits.missing;
                saved_hits = hits.hits.as_slice();
            } else {
                pending = true;
            }
        }
        let ids = numbers(space);
        let hits = crate::assistant_space::messages::combined(request.hits, saved_hits);
        let order = recency(space, self.assistant_page.oldest_first, false);
        let hits = hits.collect::<Vec<_>>();
        let targets = collection::destinations(order.into_iter().map(|index| {
            let chat = &space.chats[index];
            (index, chat.binding.as_str(), chat.here)
        }), hits.iter().map(|hit| hit.target.binding.as_str()));
        let mut rows = Vec::new();
        for (index, at) in targets {
            let hit = &hits[index];
            let chat = &space.chats[at];
            let owner = heading(chat, &ids);
            let ago = chat.at.filter(|at| *at > 0).map(when).unwrap_or_else(|| collection::metadata(&chat.agent).unwrap_or_default().to_owned());
            let speaker = if hit.from_user { tr!("You") } else { tr!("Agent") };
            let label = if ago.is_empty() {
                format!("{speaker} · {owner}")
            } else {
                format!("{speaker} · {owner} · {ago}")
            };
            rows.push(self.result_line(format!("assistant-history-message-{index}"), hit.snippet.clone(), label,
                self.theme.text_faint, Go::Message(hit.target.clone()), cx));
        }
        if pending {
            rows.push(self.nothing_words(tr!("Searching")));
        } else if missing {
            let retry = crate::controls::chip("assistant-history-retry", tr!("Try again"), self.theme)
                .on_mouse_down(gpui_kit::MouseButton::Left, |_, window, _| window.prevent_default())
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                    cx.stop_propagation();
                    this.turn_history_page(pages::Turn::Retry, cx);
                }));
            rows.push(self.nothing_words(tr!("Some messages are unavailable")));
            rows.push(named(retry, || "assistant-history-retry".to_string()).into_any_element());
        }
        if let Some(page) = shown.as_ref()
            && let Some(answer) = &page.ready
            && (page.pages.destination(pages::Turn::Back, None).is_some() || answer.next.is_some()) {
            let mut controls = div().flex().items_center().gap(px(S2));
            for (name, label, turn) in [
                ("assistant-history-back", tr!("Back"), pages::Turn::Back),
                ("assistant-history-next", tr!("Next"), pages::Turn::Next),
            ] {
                if page.pages.destination(turn, answer.next).is_some() {
                    let button = crate::controls::chip(name, label, self.theme)
                        .on_mouse_down(gpui_kit::MouseButton::Left, |_, window, _| window.prevent_default())
                        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                            cx.stop_propagation();
                            this.turn_history_page(turn, cx);
                        }));
                    controls = controls.child(named(button, move || name.to_string()));
                }
            }
            rows.push(controls.into_any_element());
        }
        rows
    }

    fn turn_history_page(&mut self, turn: pages::Turn, cx: &mut Context<Self>) {
        let state = &mut self.assistant_page;
        let Some(page) = state.saved_search.get_mut().as_mut() else { return };
        let Some(answer) = page.ready.as_ref() else { return };
        if page.pages.turn(turn, answer.next) {
            page.stop.store(true, Ordering::Relaxed);
            page.ready = None;
            state.history_keys.get_mut().reset();
            state.history_scroll.set_offset(gpui_kit::Point::default());
            cx.notify();
        }
    }

    /// A task can point back only to its recorded caller, never to a similar title or to the current Thread by default.
    pub(super) fn history_hits(&self, space: &Space, words: &[String], cx: &mut Context<Self>) -> Vec<AnyElement> {
        self.begin_results();
        let scope = self.assistant_page.history_keys.borrow().scope;
        let matches = |title: &str, agent: &str| records::contains(words, &[title, agent]);
        let tasks = space.tasks.iter().chain(&space.older_tasks);
        let mut groups = if scope == Scope::Threads {
            std::collections::HashMap::new()
        } else {
            records::by_caller(tasks.clone(), |task| task.caller.as_deref())
        };
        let task_matches = |task: &Task| {
            let status = run::status(task, space);
            let report = space.reports.get(&task.key).map_or("", String::as_str);
            records::contains(words, &[&task.title, &task.executor, status, task.stand.words(), report])
        };
        let mut rows = Vec::new();
        let ids = numbers(space);
        let mut linked = std::collections::HashSet::new();
        let oldest = self.assistant_page.oldest_first;
        for index in recency(space, oldest, false) {
            let chat = &space.chats[index];
            let title = heading(chat, &ids);
            let context = [&chat.agent, &chat.project].into_iter()
                .filter_map(|s| collection::metadata(s)).collect::<Vec<_>>();
            let found = matches(&title, &context.join(" "));
            if scope == Scope::Threads {
                if found {
                    let detail = Self::chat_detail(space, chat, &[]);
                    rows.push(self.result_line(format!("assistant-history-chat-{index}"), title, detail,
                        dim(self.theme), Go::Conversation(chat.binding.clone()), cx));
                }
                continue;
            }
            let mut work = groups.remove(chat.binding.as_str()).unwrap_or_default();
            work.retain(|(at, task)| scope.includes(task) && (found || task_matches(task)) && linked.insert(*at));
            if (found && scope == Scope::All) || !work.is_empty() {
                let name = format!("assistant-history-chat-{index}");
                let detail = Self::chat_detail(space, chat, &work);
                let go = Go::Conversation(chat.binding.clone());
                // Keep the caller clickable, but let Return land directly on a matching task.
                let talk = self.result_line(name, title, detail, dim(self.theme), go, cx);
                if !found || scope != Scope::All {
                    self.assistant_page.history_keys.borrow_mut().exclude_caller();
                }
                if work.is_empty() {
                    rows.push(talk);
                } else {
                    rows.push(self.history_group(&chat.binding, talk, work, space, cx));
                }
            }
        }
        let tasks = if scope == Scope::Threads {
            Vec::new()
        } else {
            ordered(tasks.enumerate().collect(), oldest).into_iter()
                .filter(|(at, task)| scope.includes(task) && !linked.contains(at) && task_matches(task))
                .map(|(at, task)| self.worker_hit(at, task, space, cx)).collect()
        };
        let mut decisions = Vec::new();
        let mut runs = Vec::new();
        if scope != Scope::Threads {
            let activity = space.events.iter().chain(&space.older_activity).enumerate();
            for (at, event) in ordered(activity.collect(), oldest) {
                let (section, label, name) = if event.key.starts_with("rule-") && event.go == Go::Decisions {
                    (&mut decisions, tr!("Decisions"), "decision")
                } else if event.key.starts_with("run-") {
                    (&mut runs, tr!("Background"), "run")
                } else {
                    continue;
                };
                let decision = space.memory_hits.result(&event.key);
                let topic = decision.map_or("", |(_, _, name)| name);
                if !scope.accepts(!matches!(event.ink, Ink::Warn | Ink::Bad), event.ink == Ink::Bad)
                    || !records::contains(words, &[&event.what, &event.how, label, topic]) {
                    continue;
                }
                let detail = if event.at == 0 { event.how.clone() } else { format!("{} · {}", event.how, when(event.at)) };
                let go = decision.map_or_else(|| event.go.clone(), |(key, revision, _)| Go::Decision { key: key.to_owned(), revision });
                let detail = if topic.is_empty() { detail } else { format!("{topic} · {detail}") };
                section.push(self.result_line(format!("assistant-history-{name}-{at}"), event.what.clone(), detail,
                    colour(event.ink, self.theme), go, cx));
            }
        }
        let messages = if matches!(scope, Scope::All | Scope::Threads) {
            self.message_hits(space, words, cx)
        } else {
            self.assistant_page.saved_search.borrow_mut().take();
            Vec::new()
        };
        let mut sections = Vec::new();
        for (title, items) in [(tr!("Threads"), rows), (tr!("Tasks"), tasks), (tr!("Decisions"), decisions), (tr!("Background"), runs), (tr!("Messages"), messages)] {
            if !items.is_empty() {
                sections.push(div().w_full().flex().flex_col().gap(px(S2)).child(part_title(self.theme, title)).child(lines(self.theme, items)).into_any_element());
            }
        }
        if sections.is_empty() {
            sections.push(self.nothing_words(tr!("No matches")));
        }
        sections
    }

    fn history_group(&self, binding: &str, talk: AnyElement, work: Vec<(usize, &Task)>, space: &Space, cx: &mut Context<Self>) -> AnyElement {
        let searching = self.assistant_page.history_keys.borrow().scope != Scope::All || self.assistant_page.search.as_ref()
            .is_some_and(|field| !model_search::words_of(field.read(cx).text()).is_empty());
        // The idle collection opens on demand. A new search reveals the matching workers.
        let folded = if searching {
            self.assistant_page.folded_history.contains(binding)
        } else {
            !self.assistant_page.history_keys.borrow().expanded.contains(binding)
        };
        let icon = if folded { assets::CHEVRON_RIGHT } else { assets::CHEVRON_DOWN };
        let name = format!("assistant-history-toggle-{binding}");
        let key = binding.to_owned();
        let toggle = crate::controls::small_button(SharedString::from(name.clone()), icon, self.theme)
            .on_mouse_down(gpui_kit::MouseButton::Left, |_, window, _| window.prevent_default())
            .tip_said(if folded { tr!("Show") } else { tr!("Hide") }, None)
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                cx.stop_propagation();
                let hidden = if searching {
                    &mut this.assistant_page.folded_history
                } else {
                    &mut this.assistant_page.history_keys.get_mut().expanded
                };
                if !hidden.remove(&key) {
                    hidden.insert(key.clone());
                }
                this.assistant_page.history_keys.get_mut().reset();
                cx.notify();
            }));
        let head = div().w_full().flex().items_center()
            .child(named(toggle, || name))
            .child(div().flex_1().min_w_0().child(talk));
        div().w_full().flex().flex_col().child(head)
            .children((!folded).then(|| div().pl(px(MARK + S2)).flex().flex_col()
                .children(ordered(work, self.assistant_page.oldest_first).into_iter().map(|(at, task)| self.worker_hit(at, task, space, cx)).collect::<Vec<_>>())))
            .into_any_element()
    }

    fn worker_hit(&self, at: usize, task: &Task, space: &Space, cx: &mut Context<Self>) -> AnyElement {
        let words = model_search::words_of(&self.assistant_page.history_keys.borrow().query);
        let status = run::detail(task, space, &words);
        let line = self.result_line(format!("assistant-history-task-{at}"), task.title.clone(), status, colour(task.ink(), self.theme), Self::task_press(task, space), cx);
        let line = self.with_task_report(line, task, space, format!("assistant-history-report-{at}"), cx);
        let Some(row) = space.transfers.get(&task.key).filter(|row| row.source_project == row.project).cloned() else { return line };
        let owner = self.assistant_page.target.clone();
        let name = format!("assistant-history-draft-{at}");
        let button = crate::controls::chip(SharedString::from(name.clone()), tr!("Add to draft"), self.theme)
            .on_mouse_down(gpui_kit::MouseButton::Left, |_, window, _| window.prevent_default())
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                cx.stop_propagation();
                if this.space_is_up() && this.space_view().tab == PageTab::History
                    && settings::same_owner(&owner, &this.assistant_page.target)
                    && this.space_given(false, cx).is_some_and(|given| settings::same_owner(&owner, &given.target)) {
                    cx.emit(ChatEvent::AssistantSpace(Act::DraftResult(vec![row.clone()])));
                }
            }));
        div().w_full().flex().items_center().gap(px(S2))
            .child(div().min_w_0().flex_1().child(line))
            .child(named(button, || name)).into_any_element()
    }

    pub(crate) fn transfer_editing(&self) -> bool {
        self.edit_session.is_some() || self.editing.is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::{belongs, conversation, ordered, Numbers};

    #[test]
    fn direction_preserves_group_ownership_and_original_targets() {
        let groups = vec![(7, vec![4, 2]), (11, vec![]), (15, vec![9])];
        let flip = |rows: Vec<(usize, Vec<usize>)>| ordered(rows, true).into_iter()
            .map(|(target, tasks)| (target, ordered(tasks, true))).collect::<Vec<_>>();
        assert_eq!(flip(groups.clone()), [(15, vec![9]), (11, vec![]), (7, vec![2, 4])]);
        assert_eq!(flip(flip(groups.clone())), ordered(groups, false));
    }

    #[test]
    fn lifecycle_pairs_share_identity_even_when_one_start_is_missing() {
        let mut ids = Numbers::default();
        for key in ["began-a-b", "ended-a-b", "ended-", "task-a-b"] {
            if let Some(id) = conversation(key) {
                ids.record(id);
            }
        }
        assert_eq!(ids.number("a-b"), None);
        ids.record(conversation("ended-b").unwrap());
        assert_ne!(ids.number("a-b"), ids.number("b"));
        assert_eq!(ids.number("a-b"), Some(1));
        assert_eq!(ids.number("b"), Some(2));
        assert_eq!(ids.number(""), None);
    }

    #[test]
    fn history_groups_only_exact_nonempty_callers() {
        let callers = [Some("first"), None, Some("second"), Some("first"), Some("")];
        let indices = |binding: &str| callers.iter().enumerate()
            .filter_map(|(at, caller)| belongs(*caller, binding).then_some(at)).collect::<Vec<_>>();
        assert_eq!(indices("first"), [0, 3]);
        assert_eq!(indices("second"), [2]);
        assert!(indices("").is_empty());
        assert!(indices("First").is_empty());
    }
}
