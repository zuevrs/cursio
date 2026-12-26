//! Search only the conversations and tasks that this assistant's page is already allowed to show.
use super::*;
use crate::assistant_space::messages::saved;
use std::sync::{Arc, atomic::{AtomicBool, Ordering}};

pub(super) struct Results {
    key: Arc<saved::Key>,
    stop: Arc<AtomicBool>,
    ready: Option<saved::Answer>,
    _task: gpui_kit::Task<()>,
}

impl Drop for Results {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}


/// Keep the original indices for navigation and probes even when a group is folded.
fn related<'a>(tasks: &'a [Task], binding: &str) -> Vec<(usize, &'a Task)> {
    tasks.iter().enumerate().filter(|(_, task)| belongs(task.caller.as_deref(), binding)).collect()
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
struct Numbers<'a>(std::collections::BTreeMap<&'a str, usize>);

impl<'a> Numbers<'a> {
    fn record(&mut self, binding: &'a str) {
        if !binding.is_empty() {
            let next = self.0.len() + 1;
            self.0.entry(binding).or_insert(next);
        }
    }

    fn number(&self, binding: &str) -> Option<usize> {
        self.0.get(binding).copied().filter(|_| self.0.len() > 1)
    }
}

impl Numbers<'_> {
    fn title(&self, title: &str, binding: &str) -> String {
        match self.number(binding) {
            Some(n) if title == tr!("Thread") => format!("{title} {n}"),
            _ => title.to_owned(),
        }
    }
}

fn numbers(space: &Space) -> Numbers<'_> {
    let mut ids = Numbers::default();
    for event in space.events.iter().rev() {
        if event.what == tr!("Thread") {
            if let Some(binding) = conversation(&event.key) {
                ids.record(binding);
            }
        }
    }
    for chat in &space.chats {
        if chat.title == tr!("Thread") {
            ids.record(&chat.binding);
        }
    }
    ids
}

impl ChatView {
    fn history_chat(&self, name: String, chat: &Chat, ids: &Numbers<'_>, cx: &mut Context<Self>) -> AnyElement {
        let mut line = chat.clone();
        line.title = ids.title(&chat.title, &chat.binding);
        self.chat_line(name, &line, cx)
    }

    pub(in crate::chat_ui) fn prepare_history_search(&mut self, shown: bool, window: &mut Window, cx: &mut Context<Self>) {
        if !shown || self.assistant_page.tab != PageTab::History {
            self.assistant_page.saved_search.borrow_mut().take();
            if self.assistant_page.search.take().is_some() {
                self.assistant_page.history_scroll.set_offset(gpui_kit::Point::default());
            }
        } else if self.assistant_page.search.is_none() {
            let field = cx.new(|cx| Field::new(tr!("Search Threads and tasks"), self.theme, WORDS, window, cx));
            self.assistant_page.folded_history.clear();
            cx.subscribe(&field, |this, _, _: &FieldEvent, cx| {
                this.assistant_page.saved_search.get_mut().take();
                this.assistant_page.folded_history.clear();
                this.assistant_page.history_scroll.set_offset(gpui_kit::Point::default());
                cx.notify();
            }).detach();
            self.assistant_page.search = Some(field);
        }
    }

    pub(super) fn history_bar(&self, field: &Entity<Field>, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let clear = field.clone();
        let button = crate::controls::small_button("assistant-history-clear", assets::CLOSE, theme).on_click(move |_: &ClickEvent, window, cx| {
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
                page.history_scroll.set_offset(gpui_kit::Point::default());
                cx.notify();
            }));
        let input = field.clone();
        let row = div()
            .id("assistant-history-search")
            .w_full().mt(px(S2)).px(px(S2)).h(px(LINE_LEAST))
            .flex().items_center().gap(px(S2))
            .child(glyph(assets::SEARCH, crate::controls::ICON, theme.text_faint))
            .child(div().flex_1().min_w_0().child(field.clone()))
            .when(!field.read(cx).text().is_empty(), |row| row.child(named(button, || "assistant-history-clear".to_string())))
            .child(named(direction, || "assistant-history-order".to_string()))
            .on_key_down(cx.listener(move |this, event: &KeyDownEvent, window, cx| {
                match event.keystroke.key.as_str() {
                    "escape" if input.read(cx).text().is_empty() => window.focus(&this.focus, cx),
                    "escape" => input.update(cx, |field, cx| field.clear(window, cx)),
                    "enter" => (),
                    _ => return,
                }
                cx.stop_propagation();
            }));
        named(row, || "assistant-history-search".to_string()).into_any_element()
    }

    /// Place each group at its newest event. The start of a long conversation can fall outside the event limit.
    pub(super) fn history_rows(&self, space: &Space, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let mut rows = Vec::new();
        let ids = numbers(space);
        let mut shown = std::collections::HashSet::new();
        let mut seen_tasks = std::collections::HashSet::new();
        for (at, event) in space.events.iter().enumerate() {
            let parent = match &event.go {
                Go::Conversation(binding) => Some(binding.as_str()),
                Go::Task(key) => {
                    if !seen_tasks.insert(key.as_str()) {
                        continue;
                    }
                    space.tasks.iter().find(|task| task.key == *key).and_then(|task| task.caller.as_deref())
                }
                _ => None,
            };
            let name = format!("assistant-space-event-{at}");
            if let Some(binding) = parent {
                if let Some(chat) = space.chats.iter().find(|chat| belongs(Some(binding), &chat.binding)) {
                    let work = related(&space.tasks, binding);
                    if !work.is_empty() {
                        if shown.insert(binding) {
                            let talk = self.history_chat(name, chat, &ids, cx);
                            rows.push(self.history_group(binding, talk, work, cx));
                        }
                        continue;
                    }
                }
            }
            if let Some(binding) = conversation(&event.key).filter(|_| event.what == tr!("Thread")) {
                let mut line = event.clone();
                line.what = ids.title(&event.what, binding);
                rows.push(self.event_line(name, &line, cx));
            } else {
                rows.push(self.event_line(name, event, cx));
            }
        }
        for (index, chat) in space.chats.iter().enumerate() {
            if shown.insert(chat.binding.as_str()) {
                let work = related(&space.tasks, &chat.binding);
                if !work.is_empty() {
                    let talk = self.history_chat(format!("assistant-space-chat-{index}"), chat, &ids, cx);
                    rows.push(self.history_group(&chat.binding, talk, work, cx));
                }
            }
        }
        // The task and event lists have independent limits.
        for (index, task) in space.tasks.iter().enumerate() {
            if !task.caller.as_deref().is_some_and(|id| shown.contains(id)) && seen_tasks.insert(task.key.as_str()) {
                rows.push(self.worker_hit(index, task, cx));
            }
        }
        ordered(rows, self.assistant_page.oldest_first)
    }

    pub(crate) fn still_shows_history_hit(&self, key: &Arc<saved::Key>) -> bool {
        self.assistant_page.tab == PageTab::History && self.assistant_page.saved_search.borrow().as_ref().is_some_and(|page| {
            crate::assistant_space::messages::same_read(&page.key, key) && page.ready.as_ref().is_some_and(|answer| !answer.hits.is_empty())
        })
    }

    fn message_hits(&self, space: &Space, words: &[String], cx: &mut Context<Self>) -> Vec<AnyElement> {
        let Some(request) = self.assistant_page.messages.as_ref().and_then(|search| search(words, cx)) else {
            self.assistant_page.saved_search.borrow_mut().take();
            return Vec::new();
        };
        let job = request.job;
        if job.key.threads.is_empty() {
            self.assistant_page.saved_search.borrow_mut().take();
        } else if self.assistant_page.saved_search.borrow().as_ref().is_none_or(|old| old.key != job.key) {
            let key = job.key.clone();
            let stop = job.stop.clone();
            let task = cx.spawn(async move |this, cx| {
                cx.background_executor().timer(std::time::Duration::from_millis(180)).await;
                let wanted = job.key.clone();
                let worker = Arc::new(job);
                let read = worker.clone();
                let hits = cx.background_executor().spawn(async move { read.run() }).await;
                let current = this.update(cx, |this, cx| {
                    let slot = this.assistant_page.saved_search.get_mut();
                    let Some(page) = slot.as_mut().filter(|page| crate::assistant_space::messages::same_read(&page.key, &wanted)) else { return false };
                    let found = !hits.hits.is_empty();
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
                    let check = worker.clone();
                    if cx.background_executor().spawn(async move { check.still_allowed() }).await {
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
            *self.assistant_page.saved_search.borrow_mut() = Some(Results { key, stop, ready: None, _task: task });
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
        let mut rows: Vec<_> = hits.enumerate().map(|(index, hit)| {
            let title = space.chats.iter().find(|chat| chat.binding == hit.target.binding).map(|chat| chat.title.as_str()).unwrap_or(tr!("Thread"));
            let title = ids.title(title, &hit.target.binding);
            let title = title.as_str();
            let source = hit.target.saved.as_ref().map(|place| place.session.as_str());
            let label = match source {
                Some(id) => format!("{} · {}", crate::graphemes::head(title, 32), crate::graphemes::tail(id, 8)),
                None => crate::graphemes::head(title, 40).to_string(),
            };
            self.page_line(format!("assistant-history-message-{index}"), None, hit.snippet, Some((label, self.theme.text_faint)), Some(Go::Message(hit.target)), cx)
        }).collect();
        rows = ordered(rows, self.assistant_page.oldest_first);
        if pending {
            rows.push(self.nothing_words(tr!("Searching")));
        } else if missing && rows.is_empty() {
            rows.push(self.nothing_words(tr!("Unavailable")));
        }
        rows
    }

    /// A task can point back only to its recorded caller, never to a similar title or to the current Thread by default.
    pub(super) fn history_hits(&self, space: &Space, words: &[String], cx: &mut Context<Self>) -> Vec<AnyElement> {
        let matches = |title: &str, agent: &str| {
            let haystack = crate::fold::lower(&format!("{title} {agent}"));
            words.iter().all(|word| haystack.contains(word))
        };
        let mut rows = Vec::new();
        let ids = numbers(space);
        let mut linked = std::collections::HashSet::new();
        for (index, chat) in space.chats.iter().enumerate() {
            let found = matches(&ids.title(&chat.title, &chat.binding), &chat.agent);
            let mut work = related(&space.tasks, &chat.binding);
            work.retain(|(at, task)| (found || matches(&task.title, &task.executor)) && linked.insert(*at));
            if found || !work.is_empty() {
                let binding = &chat.binding;
                let talk = self.history_chat(format!("assistant-history-chat-{index}"), chat, &ids, cx);
                if work.is_empty() {
                    rows.push(talk);
                } else {
                    rows.push(self.history_group(binding, talk, work, cx));
                }
            }
            if rows.len() == crate::assistant_space::MOST {
                break;
            }
        }
        let tasks: Vec<_> = space.tasks.iter().enumerate().filter(|(at, task)| !linked.contains(at) && matches(&task.title, &task.executor))
            .map(|(at, task)| self.worker_hit(at, task, cx)).collect();
        let oldest = self.assistant_page.oldest_first;
        let rows = ordered(rows, oldest);
        let tasks = ordered(tasks, oldest);
        let mut sections = Vec::new();
        for (title, items) in [(tr!("Threads"), rows), (tr!("Tasks"), tasks), (tr!("Messages"), self.message_hits(space, words, cx))] {
            if !items.is_empty() {
                sections.push(div().w_full().flex().flex_col().gap(px(S2)).child(part_title(self.theme, title)).child(lines(self.theme, items)).into_any_element());
            }
        }
        if sections.is_empty() {
            sections.push(self.nothing_words(tr!("No matches")));
        }
        sections
    }

    fn history_group(&self, binding: &str, talk: AnyElement, work: Vec<(usize, &Task)>, cx: &mut Context<Self>) -> AnyElement {
        let folded = self.assistant_page.folded_history.contains(binding);
        let icon = if folded { assets::CHEVRON_RIGHT } else { assets::CHEVRON_DOWN };
        let name = format!("assistant-history-toggle-{binding}");
        let key = binding.to_owned();
        let toggle = crate::controls::small_button(SharedString::from(name.clone()), icon, self.theme)
            .tip_said(if folded { tr!("Show") } else { tr!("Hide") }, None)
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                cx.stop_propagation();
                let hidden = &mut this.assistant_page.folded_history;
                if !hidden.remove(&key) {
                    hidden.insert(key.clone());
                }
                cx.notify();
            }));
        let head = div().w_full().flex().items_center()
            .child(named(toggle, || name))
            .child(div().flex_1().min_w_0().child(talk));
        div().w_full().flex().flex_col().child(head)
            .children((!folded).then(|| div().pl(px(MARK + S2)).flex().flex_col()
                .children(ordered(work, self.assistant_page.oldest_first).into_iter().map(|(at, task)| self.worker_hit(at, task, cx)).collect::<Vec<_>>())))
            .into_any_element()
    }

    fn worker_hit(&self, at: usize, task: &Task, cx: &mut Context<Self>) -> AnyElement {
        let mark = stand_mark(task.stand, &task.key, self.theme);
        let status = format!("{} · {}", task.executor, task.stand.words());
        self.page_line(format!("assistant-history-task-{at}"), Some(mark), task.title.clone(), Some((status, colour(task.ink(), self.theme))), Some(task.go.clone()), cx)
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
