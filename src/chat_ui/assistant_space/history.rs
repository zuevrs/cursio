//! Search only the conversations and tasks that this assistant's page is already allowed to show.
use super::*;

impl ChatView {
    pub(in crate::chat_ui) fn prepare_history_search(&mut self, shown: bool, window: &mut Window, cx: &mut Context<Self>) {
        if !shown || self.assistant_page.tab != PageTab::History {
            self.assistant_page.search = None;
        } else if self.assistant_page.search.is_none() {
            let field = cx.new(|cx| Field::new(tr!("Search Threads and tasks"), self.theme, WORDS, window, cx));
            cx.subscribe(&field, |_, _, _: &FieldEvent, cx| cx.notify()).detach();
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
        let input = field.clone();
        let row = div()
            .id("assistant-history-search")
            .w_full().mt(px(S2)).px(px(S2)).h(px(LINE_LEAST))
            .flex().items_center().gap(px(S2))
            .child(glyph(assets::SEARCH, crate::controls::ICON, theme.text_faint))
            .child(div().flex_1().min_w_0().child(field.clone()))
            .when(!field.read(cx).text().is_empty(), |row| row.child(named(button, || "assistant-history-clear".to_string())))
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

    /// A task can point back only to its recorded caller, never to a similar title or to the current Thread by default.
    pub(super) fn history_hits(&self, space: &Space, words: &[String], cx: &mut Context<Self>) -> Vec<AnyElement> {
        let matches = |title: &str, agent: &str| {
            let haystack = crate::fold::lower(&format!("{title} {agent}"));
            words.iter().all(|word| haystack.contains(word))
        };
        let mut rows = Vec::new();
        let mut linked = std::collections::HashSet::new();
        for (index, chat) in space.chats.iter().enumerate() {
            let found = matches(&chat.title, &chat.agent);
            let mut work = Vec::new();
            for (at, task) in space.tasks.iter().enumerate() {
                if task.caller.as_deref() == Some(chat.binding.as_str()) && !chat.binding.is_empty() && (found || matches(&task.title, &task.executor)) {
                    linked.insert(at);
                    work.push(self.worker_hit(at, task, cx));
                }
            }
            if found || !work.is_empty() {
                let talk = self.chat_line(format!("assistant-history-chat-{index}"), chat, cx);
                rows.push(div().w_full().flex().flex_col().child(talk).child(div().pl(px(MARK + S2)).flex().flex_col().children(work)).into_any_element());
            }
            if rows.len() == crate::assistant_space::MOST {
                break;
            }
        }
        let tasks: Vec<_> = space.tasks.iter().enumerate().filter(|(at, task)| !linked.contains(at) && matches(&task.title, &task.executor))
            .map(|(at, task)| self.worker_hit(at, task, cx)).collect();
        let mut sections = Vec::new();
        for (title, items) in [(tr!("Threads"), rows), (tr!("Tasks"), tasks)] {
            if !items.is_empty() {
                sections.push(div().w_full().flex().flex_col().gap(px(S2)).child(part_title(self.theme, title)).child(lines(self.theme, items)).into_any_element());
            }
        }
        if sections.is_empty() {
            sections.push(self.nothing_words(tr!("No matches")));
        }
        sections
    }

    fn worker_hit(&self, at: usize, task: &Task, cx: &mut Context<Self>) -> AnyElement {
        let mark = stand_mark(task.stand, &task.key, self.theme);
        let status = format!("{} · {}", task.executor, task.stand.words());
        self.page_line(format!("assistant-history-task-{at}"), Some(mark), task.title.clone(), Some((status, colour(task.ink(), self.theme))), Some(task.go.clone()), cx)
    }
}
