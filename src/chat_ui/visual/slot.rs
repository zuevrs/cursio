//! The place in a message where a block that a plugin draws stands. A block is the code of a fence whose language a running plugin draws (`plugin_host::blocks`): the card is the block as its source until
//! the plugin has drawn it, and then the drawing, with the source always one press away (`Source`, `Preview`), the exact source always one press from the clipboard, and nothing of the plugin's
//! able to take either away. Where the plugin has not drawn it (it is not asked yet, it is slow, it fell, it is gone, the block is half written or too long) the card is the block of code that
//! it always was, with one quiet line that says why it is no more.
//!
//! The card has no part of the renderer that it stands in: what it needs of its holder is `Host` (the choice of source or drawing, the keyboard stops, the way to wake a row, the lines of code, the
//! file to keep), so the Thread's Markdown holds it with `ChatHost`, and whatever else shows an answer of the agent (the message that a plugin presents, `custom_message` of omp) holds it with a host of
//! its own. What a card is made of is `Block`, which is the language, the source as it was written, a number that tells it from the other cards of its holder, and how whole the block is.

use super::*;
use crate::design::{Form, Shaped};
use std::rc::Rc;

/// How whole a block is, as its holder knows it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Whole {
    /// The fence was closed: the block is said, and may be asked of its plugin.
    Closed,
    /// The agent is still saying it: it is its source.
    Writing,
    /// The answer is over and the fence was never closed: what is there is a part of a block, and is never given to a plugin as one.
    Unclosed,
}

/// A block in a card.
pub(crate) struct Block<'a> {
    /// The word after the fence, as it was written.
    pub lang: &'a str,
    /// The source, exactly as the fence held it: what is shown as code, what is copied and what is kept.
    pub code: &'a str,
    /// What tells this card from the other cards of its holder.
    pub id: usize,
    pub whole: Whole,
}

/// What a card shows of a block.
pub(crate) enum Show {
    /// What the plugin drew.
    Drawn(Arc<fence::Drawn>),
    /// The source, and the few words that say why it is not more.
    Code(String),
}

impl Show {
    /// What the head says after the language.
    fn about(&self) -> String {
        match self {
            Show::Drawn(drawn) => tr_f!("drawn by {plugin}", plugin = drawn.plugin),
            Show::Code(why) => why.clone(),
        }
    }
}

/// What a block is now: the plugin's drawing, or the code with the reason. A block that is whole is asked of its plugin here, once (`fence::look`), and `watcher` is the card, told when the answer is
/// known; a block that is half written is never asked.
pub(crate) fn show(whole: Whole, lang: &str, code: &str, watcher: Option<fence::Watcher>) -> Show {
    match whole {
        Whole::Writing => return Show::Code(tr!("writing\u{2026}").to_string()),
        Whole::Unclosed => return Show::Code(tr!("not closed").to_string()),
        Whole::Closed => {}
    }
    match fence::look(lang, code, watcher) {
        None => Show::Code(tr!("No plugin draws this").to_string()),
        Some((_, fence::Look::Drawn(drawn))) => Show::Drawn(drawn),
        Some((plugin, fence::Look::Waiting)) => Show::Code(tr_f!("{plugin} is drawing\u{2026}", plugin = plugin)),
        Some((plugin, fence::Look::Failed(why))) => Show::Code(match why {
            fence::Why::Long => tr!("Too long to draw").to_string(),
            fence::Why::Late => tr_f!("{plugin} did not answer in time", plugin = plugin),
            fence::Why::Plugin => tr_f!("{plugin} could not draw this", plugin = plugin),
        }),
    }
}

/// What a card needs of whatever holds it.
pub(crate) trait Host {
    /// Whether the person turned the card to its source.
    fn is_source(&self, id: usize, cx: &App) -> bool;
    /// What a press on `Source` (true) or `Preview` (false) does: the holder keeps the choice and measures the row again.
    fn picker(&self, id: usize) -> Rc<dyn Fn(bool, &mut App)>;
    /// The stop of the Tab key called `name`: the same handle from one frame to the next.
    fn stop(&self, name: &str, cx: &App) -> FocusHandle;
    /// The card of this id as something that the book can wake when its block is known: the row of it is measured again and drawn.
    fn watcher(&self, id: usize) -> Option<fence::Watcher>;
    /// The lines of the source, in the holder's own way of showing code.
    fn lines(&self, lang: &str, code: &str, id: usize, theme: Theme, mono: &SharedString, cx: &App) -> AnyElement;
    /// What a press on `Save` does: asks where to keep the bytes, and keeps them.
    fn saver(&self) -> Rc<dyn Fn(String, Vec<u8>, &mut App)>;
}

/// The card of a block: a head with the language and what the block is, `Source` and `Preview`, the copy of the source and its save; under it the source or the drawing. `chat-visual-N` is the card,
/// `chat-visual-source-N` and `chat-visual-preview-N` the two choices, `chat-visual-copy-N` and `chat-visual-save-N` the ways to keep it, `chat-visual-plugin-N` the drawing.
pub(crate) fn card(block: &Block, host: &dyn Host, theme: Theme, mono: &SharedString, cx: &App) -> AnyElement {
    let (id, dim) = (block.id, dim(theme));
    let shown = show(block.whole, block.lang, block.code, host.watcher(id));
    let drawable = matches!(shown, Show::Drawn(_));
    let source = !drawable || host.is_source(id, cx);
    let title = block.lang.trim().to_string();
    let why_not = match &shown {
        Show::Code(why) => why.clone(),
        Show::Drawn(_) => String::new(),
    };

    let segment = |slug: &'static str, label: &'static str, chosen: bool, enabled: bool, tip: String, want_source: bool| {
        let pick = host.picker(id);
        let name = format!("chat-visual-{}-{id}", if want_source { "source" } else { "preview" });
        let element = div().id((slug, id));
        let element = if enabled { crate::controls::key_stop(element, &host.stop(&name, cx), name.clone(), &theme) } else { element };
        named(
            element
                .flex_none()
                .h(px(PILL - 6.0))
                .px(px(S2))
                .flex()
                .items_center()
                .shaped(Form::Chip)
                .text_size(px(THREAD_META))
                .font_weight(if chosen { crate::theme::medium() } else { FontWeight::NORMAL })
                .text_color(if chosen { theme.text } else if enabled { dim } else { theme.text_faint })
                .when(chosen, |this| this.bg(theme.pill_active))
                .when(enabled && !chosen, |this| crate::controls::fade_fill(this.cursor_pointer(), theme.pill_hover))
                .tooltip(widgets::tip_with(label.to_string(), tip, theme))
                .on_click(move |_: &ClickEvent, _, cx| {
                    if enabled {
                        pick(want_source, cx);
                    }
                })
                .child(label),
            move || name.clone(),
        )
    };
    let source_pill = segment("visual-source", tr!("Source"), source, true, tr!("What was written").to_string(), true);
    let preview_pill = segment(
        "visual-preview",
        tr!("Preview"),
        !source,
        drawable,
        if drawable { tr_f!("The {} as it is drawn", title.to_lowercase()) } else { why_not.clone() },
        false,
    );
    let save = {
        let (keep, name, bytes) = (host.saver(), "block.txt".to_string(), block.code.as_bytes().to_vec());
        let stop = format!("chat-visual-save-{id}");
        named(
            crate::controls::fade_fill(
                crate::controls::key_stop(div().id(("visual-save", id)), &host.stop(&stop, cx), stop.clone(), &theme)
                    .flex_none()
                    .h(px(PILL - 6.0))
                    .px(px(S2))
                    .flex()
                    .items_center()
                    .shaped(Form::Chip)
                    .text_size(px(THREAD_META))
                    .text_color(dim)
                    .cursor_pointer(),
                theme.pill_hover,
            )
            .tooltip(widgets::tip_with(tr!("Save").to_string(), tr_f!("Keep {save_name} as a file", save_name = name), theme))
            .on_click(move |_: &ClickEvent, _, cx| keep(name.clone(), bytes.clone(), cx))
            .child(tr!("Save")),
            move || stop.clone(),
        )
    };
    let copy = named(
        div().flex_none().child(Clipboard::new(SharedString::from(format!("copy-visual-{id}"))).value(SharedString::from(block.code.to_string())).tooltip(tr!("Copy the source"))),
        move || format!("chat-visual-copy-{id}"),
    );

    let head = div()
        .w_full()
        .h(px(30.0))
        .px(px(S3))
        .flex()
        .items_center()
        .gap(px(S2))
        .border_b_1()
        .border_color(theme.outline_of(block_ground(theme)))
        .text_size(px(THREAD_META))
        .text_color(dim)
        .child(glyph(assets::ZAP, 12.0, dim))
        .child(div().flex_1().min_w_0().truncate().child(SharedString::from(format!("{title} \u{b7} {}", shown.about()))))
        .child(div().flex_none().flex().items_center().gap(px(S1)).child(source_pill).child(preview_pill))
        .child(copy)
        .child(save);
    let ground = block_ground(theme);
    let body = match (&shown, source) {
        (Show::Drawn(drawn), false) => named(div().w_full().child(crate::tsp_view::draw_static(&drawn.doc, theme, mono, cx)), move || format!("chat-visual-plugin-{id}")).into_any_element(),
        _ => host.lines(block.lang, block.code, id, theme, mono, cx),
    };
    if source || !drawable {
        forget_named(&format!("chat-visual-plugin-{id}"));
    }
    let card = div().w_full().flex().flex_col().shaped(Form::Card).bg(ground).border_1().border_color(theme.outline_of(ground)).overflow_hidden().child(head).child(body);
    named(card, move || format!("chat-visual-{id}")).into_any_element()
}

/// The Thread's own holder of a card: its choice of source or drawing, its keyboard stops, its rows, its lines of code and its file dialog.
pub(crate) struct ChatHost<'a> {
    pub view: &'a WeakEntity<ChatView>,
}

impl Host for ChatHost<'_> {
    fn is_source(&self, id: usize, cx: &App) -> bool {
        self.view.read_with(cx, |this, _| this.is_open(&format!("visual-{id}-source"), false)).unwrap_or(false)
    }

    fn picker(&self, id: usize) -> Rc<dyn Fn(bool, &mut App)> {
        let view = self.view.clone();
        Rc::new(move |source, cx| {
            view.update(cx, |this, cx| this.show_visual(id, source, cx)).ok();
        })
    }

    fn stop(&self, name: &str, cx: &App) -> FocusHandle {
        self.view.read_with(cx, |this, cx| this.stop_handle(name, cx)).unwrap_or_else(|_| cx.focus_handle())
    }

    fn watcher(&self, id: usize) -> Option<fence::Watcher> {
        Some(chat_watcher(self.view, row_of_part(id)))
    }

    fn lines(&self, lang: &str, code: &str, id: usize, theme: Theme, mono: &SharedString, cx: &App) -> AnyElement {
        let inside = code_inside(lang, code, id, theme, mono, self.view, cx);
        div().w_full().flex().flex_col().child(inside.lines).children(inside.foot).into_any_element()
    }

    fn saver(&self) -> Rc<dyn Fn(String, Vec<u8>, &mut App)> {
        let view = self.view.clone();
        Rc::new(move |name, bytes, cx| {
            view.update(cx, |this, cx| this.save_visual(name, bytes, cx)).ok();
        })
    }
}

/// A card of a Thread's row, as the book wants it: when the block is known the row is measured again (a drawing is not as high as its source) and drawn.
pub(super) fn chat_watcher(view: &WeakEntity<ChatView>, row: usize) -> fence::Watcher {
    let owner = view.entity_id();
    let view = view.clone();
    fence::Watcher::new(
        owner,
        row,
        Rc::new(move |wake, cx| {
            view.update(cx, |this, cx| {
                if wake == fence::Wake::Measure {
                    this.remeasure_message(row, cx);
                }
                cx.notify();
            })
            .ok();
        }),
    )
}

/// Whether the block `id` of the Thread is the last of an answer that ends inside a fence that was never closed.
fn is_unclosed(id: usize, view: &WeakEntity<ChatView>, cx: &App) -> bool {
    let (row, at) = (row_of_part(id), (id >> 20) & 0xFF_FFFF);
    view.read_with(cx, |this, _| this.said_blocks.map().borrow().get(&row).is_some_and(|said| said.ends_open && at + 1 == said.blocks.len())).unwrap_or(false)
}

/// The card of a block of the Thread's Markdown: `writing` is the block at the end of the answer that is being said.
#[allow(clippy::too_many_arguments)]
pub(super) fn chat_card(lang: &str, code: &str, id: usize, writing: bool, theme: Theme, mono: &SharedString, view: &WeakEntity<ChatView>, cx: &App) -> AnyElement {
    let whole = if writing {
        Whole::Writing
    } else if is_unclosed(id, view, cx) {
        Whole::Unclosed
    } else {
        Whole::Closed
    };
    card(&Block { lang, code, id, whole }, &ChatHost { view }, theme, mono, cx)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chat_ui::visual::fence::{Provider, Via};
    use std::cell::RefCell;

    /// A book in which one plugin of code draws `kanban`, and the asks that the window made of it.
    fn a_plugin_draws_kanban() -> Rc<RefCell<Vec<fence::Ask>>> {
        let asked: Rc<RefCell<Vec<fence::Ask>>> = Rc::default();
        let sink = asked.clone();
        let _ = fence::install(vec![Provider { lang: "kanban".into(), plugin: "boards".into(), via: Via::Code }], Rc::new(move |ask| sink.borrow_mut().push(ask)));
        asked
    }

    fn code_words(shown: Show) -> String {
        match shown {
            Show::Code(words) => words,
            Show::Drawn(_) => panic!("the block is code"),
        }
    }

    fn a_drawing() -> crate::tsp::Native {
        crate::tsp::panel::news(&serde_json::json!({ "k": "text", "p": { "text": "drawn" } })).expect("a document that a panel takes")
    }

    #[test]
    fn a_block_that_is_half_said_or_never_closed_is_code_with_its_reason_and_is_asked_of_nobody() {
        let asked = a_plugin_draws_kanban();
        assert_eq!(code_words(show(Whole::Writing, "kanban", "todo: a", None)), tr!("writing\u{2026}"));
        assert_eq!(code_words(show(Whole::Unclosed, "kanban", "todo: a", None)), tr!("not closed"));
        assert!(asked.borrow().is_empty(), "a part of a block is not asked of a plugin as a block");
    }

    #[test]
    fn a_whole_block_is_asked_once_and_is_drawn_when_the_plugin_has_answered() {
        let asked = a_plugin_draws_kanban();
        let source = "todo: a\n\tdoing: b \n";
        assert_eq!(code_words(show(Whole::Closed, "kanban", source, None)), "boards is drawing\u{2026}");
        assert_eq!(code_words(show(Whole::Closed, "kanban", source, None)), "boards is drawing\u{2026}");
        let asks = asked.borrow();
        assert_eq!(asks.len(), 1, "the plugin is asked once, however often the block is looked at");
        assert_eq!((asks[0].plugin.as_str(), asks[0].lang.as_str(), asks[0].code.as_str()), ("boards", "kanban", source), "with the source exactly as it was written");
        let id = asks[0].id;
        drop(asks);
        fence::answered(id, Some(a_drawing()), None);
        match show(Whole::Closed, "kanban", source, None) {
            Show::Drawn(drawn) => assert_eq!(drawn.plugin, "boards"),
            Show::Code(words) => panic!("the block is drawn: {words}"),
        }
        assert_eq!(asked.borrow().len(), 1, "and what was drawn is not asked again");
    }

    #[test]
    fn a_block_whose_plugin_fell_or_is_gone_or_which_is_too_long_is_code_and_says_so() {
        let asked = a_plugin_draws_kanban();
        show(Whole::Closed, "kanban", "bad", None);
        let id = asked.borrow()[0].id;
        fence::answered(id, None, Some("it fell".to_string()));
        assert_eq!(code_words(show(Whole::Closed, "kanban", "bad", None)), "boards could not draw this");
        let long = "x".repeat(crate::plugin_host::blocks::SOURCE_MOST + 1);
        assert_eq!(code_words(show(Whole::Closed, "kanban", &long, None)), tr!("Too long to draw"));
        assert_eq!(asked.borrow().len(), 1, "a source that is too long is asked of nobody");
        assert_eq!(code_words(show(Whole::Closed, "gantt", "plan: a", None)), tr!("No plugin draws this"), "nor one that no plugin draws");
        let _ = fence::install(Vec::new(), Rc::new(|_| {}));
        assert_eq!(code_words(show(Whole::Closed, "kanban", "bad", None)), tr!("No plugin draws this"), "a plugin that went draws nothing");
    }
}
