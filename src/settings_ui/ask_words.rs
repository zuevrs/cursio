//! The block of the Agents page's fold `More` that holds the words of the two asks of the Changes view that are put on the agent's line for you to read and send: `Commit`, and the ask that opens the pull
//! request or brings it up to date (the table `[prompts]`, the keys `git_commit` and `git_pull_request`, which `workspace::git_asks` reads; the other four asks of the table are the file's alone). A text
//! area for each, with `Use` and `Reset` under it. What is typed is written when the keyboard leaves the text area and when `Use` is pressed (Return begins a new line here, so it cannot be the key), trimmed and
//! cut at `config::ASK_WORDS_MOST` letters (`Pick::CommitAsk`, `Pick::PullRequestAsk`); an empty text takes the key out (an empty key is a fault of the file), and the ask has Cursio's own words again.

use super::*;
use crate::config::ASK_WORDS_MOST;
use crate::whole_letters::WholeLetters as _;
use gpui_kit::component::input::{InputEvent, Textarea, TextareaState};

/// What a search lists the block as, and the title it has.
pub(in crate::settings_ui) const ASK_WORDS: &str = tr_const!("Commit and pull request asks");

/// What the search of Settings is matched against for the block, beside its title.
pub(in crate::settings_ui) const ASK_WORDS_WORDS: &str = "commit pull request asks words wording sentence message title description branch base git agent line own template";

/// What the block says of itself, under its title: whose words they are, how many there may be, and what stands for the project's own. The number is the one that the text areas keep
/// (`ASK_WORDS_MOST`); a test holds the two together.
pub(in crate::settings_ui) const ASK_WORDS_ABOUT: &str = tr_const!(
    "Put on the agent's line by Commit and the pull request ask, up to 1,000 characters each. {branch} and {base} are filled in. Empty: Cursio's own words."
);

const COMMIT_LABEL: &str = tr_const!("Commit");
const PULL_REQUEST_LABEL: &str = tr_const!("Pull request");

/// What a text area says while it is empty.
pub(in crate::settings_ui) const COMMIT_PLACEHOLDER: &str = tr_const!("For example: Commit {branch} in small steps, with the ticket number first.");
pub(in crate::settings_ui) const PULL_REQUEST_PLACEHOLDER: &str = tr_const!("For example: Open a pull request for {branch} into {base}. Keep the description short.");

/// How tall a text area is: three lines to begin with, and it grows to eight before it scrolls.
const LINES: (usize, usize) = (3, 8);

/// The two asks that the block has the words of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::settings_ui) enum Ask {
    Commit,
    PullRequest,
}

impl Ask {
    pub(in crate::settings_ui) const BOTH: [Ask; 2] = [Ask::Commit, Ask::PullRequest];

    /// The key of the table `[prompts]` that says its words.
    fn key(self) -> &'static str {
        match self {
            Ask::Commit => "git_commit",
            Ask::PullRequest => "git_pull_request",
        }
    }

    /// Its name, over its text area.
    fn label(self) -> &'static str {
        match self {
            Ask::Commit => COMMIT_LABEL,
            Ask::PullRequest => PULL_REQUEST_LABEL,
        }
    }

    /// What its text area says while it is empty.
    fn placeholder(self) -> &'static str {
        match self {
            Ask::Commit => COMMIT_PLACEHOLDER,
            Ask::PullRequest => PULL_REQUEST_PLACEHOLDER,
        }
    }

    /// The names that the scripts and the tests find its parts by.
    pub(in crate::settings_ui) fn field_name(self) -> &'static str {
        match self {
            Ask::Commit => "ask-commit-field",
            Ask::PullRequest => "ask-pull-request-field",
        }
    }

    fn use_name(self) -> &'static str {
        match self {
            Ask::Commit => "ask-commit-use",
            Ask::PullRequest => "ask-pull-request-use",
        }
    }

    fn clear_name(self) -> &'static str {
        match self {
            Ask::Commit => "ask-commit-clear",
            Ask::PullRequest => "ask-pull-request-clear",
        }
    }

    /// What the settings pick for it: the words, or none at all.
    fn pick(self, words: String) -> Pick {
        match self {
            Ask::Commit => Pick::CommitAsk(words),
            Ask::PullRequest => Pick::PullRequestAsk(words),
        }
    }

    /// What the file says of it: its words, or nothing.
    fn said(self, config: &Config) -> &str {
        config.prompts.get(self.key()).unwrap_or("")
    }
}

/// The two text areas of the block, made once with the view, and what listens to them.
pub(in crate::settings_ui) struct Asks {
    commit: Entity<TextareaState>,
    pull_request: Entity<TextareaState>,
    _listening: [Subscription; 2],
}

impl Asks {
    pub(in crate::settings_ui) fn new(config: &Config, window: &mut Window, cx: &mut Context<SettingsView>) -> Asks {
        let (commit, heard_commit) = field(Ask::Commit, config, window, cx);
        let (pull_request, heard_pull_request) = field(Ask::PullRequest, config, window, cx);
        Asks { commit, pull_request, _listening: [heard_commit, heard_pull_request] }
    }

    /// The text area of an ask.
    pub(in crate::settings_ui) fn state(&self, ask: Ask) -> &Entity<TextareaState> {
        match ask {
            Ask::Commit => &self.commit,
            Ask::PullRequest => &self.pull_request,
        }
    }
}

/// The state of a text area: it starts with what the file says, and listens for what is typed, and for the keyboard leaving.
fn field(ask: Ask, config: &Config, window: &mut Window, cx: &mut Context<SettingsView>) -> (Entity<TextareaState>, Subscription) {
    let state = cx.new(|cx| TextareaState::new(window, cx).scroll_bounce(false).auto_grow(LINES.0, LINES.1).submit_on_enter(false).placeholder(tr!(ask.placeholder())));
    state.update(cx, |state, cx| state.set_value(ask.said(config).to_string(), window, cx));
    let listening = cx.subscribe_in(&state, window, move |this: &mut SettingsView, _, event: &InputEvent, window, cx| match event {
        InputEvent::Change => this.ask_changed(ask, window, cx),
        // The keyboard went out of the text area: what was typed is kept, as `Use` keeps it.
        InputEvent::Blur => this.save_ask(ask, cx),
        _ => {}
    });
    (state, listening)
}

impl SettingsView {
    /// The block: its title and sentence, and for each of the two asks its name over a text area, with `Use` and `Reset` under it.
    pub(super) fn ask_words_block(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        let mut block = div().flex_none().flex().flex_col().gap(px(controls::MD)).child(self.block_title(tr!(ASK_WORDS), tr!(ASK_WORDS_ABOUT)));
        for ask in Ask::BOTH {
            block = block.child(self.ask_words_part(ask, window, cx));
        }
        block
    }

    /// One ask's part of the block: its name, the text area, and under it `Use` and `Reset`.
    fn ask_words_part(&self, ask: Ask, window: &Window, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let state = self.asks.state(ask);
        let focus = Focusable::focus_handle(state, cx);
        let rest = if focus.is_focused(window) { controls::FieldState::Focused } else { controls::FieldState::Rest };
        let well = named(
            controls::field_well(&theme, rest)
                .id(ask.field_name())
                .h_auto()
                .items_start()
                .py(px(controls::SM))
                .relative()
                .min_w_0()
                .cursor_text()
                .on_mouse_down(MouseButton::Left, move |_: &MouseDownEvent, window, cx| {
                    window.focus(&focus, cx);
                    cx.stop_propagation();
                })
                .child(div().flex_1().min_w_0().whole_letters_of(state).child(Textarea::new(state).xsmall().appearance(false).bordered(false).text_size(px(12.5)).line_height(px(18.0)))),
            || ask.field_name().to_string(),
        );
        let buttons = div()
            .flex()
            .items_center()
            .gap(px(controls::SM))
            .child(named(
                widgets::button(ask.use_name(), tr!("Use"), Kind::Secondary, theme).on_click(cx.listener(move |this, _: &ClickEvent, window, cx| this.use_ask(ask, window, cx))),
                || ask.use_name().to_string(),
            ))
            .child(named(
                widgets::button(ask.clear_name(), tr!("Reset"), Kind::Quiet, theme).on_click(cx.listener(move |this, _: &ClickEvent, window, cx| this.clear_ask(ask, window, cx))),
                || ask.clear_name().to_string(),
            ));
        div().flex_none().flex().flex_col().gap(px(controls::SM)).child(self.lead(tr!(ask.label()))).child(well).child(buttons)
    }

    /// Whether the keyboard is in one of the two text areas (a key that it is typed with is not the page's).
    pub(super) fn in_ask_words(&self, window: &Window, cx: &gpui_kit::App) -> bool {
        Ask::BOTH.into_iter().any(|ask| Focusable::focus_handle(self.asks.state(ask), cx).is_focused(window))
    }

    /// What was typed is more than the area keeps: it is cut at the last whole letter within the most (`graphemes::head`), and the page is drawn again.
    fn ask_changed(&mut self, ask: Ask, window: &mut Window, cx: &mut Context<Self>) {
        let state = self.asks.state(ask).clone();
        let text = state.read(cx).value().to_string();
        if text.chars().count() > ASK_WORDS_MOST {
            let kept = crate::graphemes::head(&text, ASK_WORDS_MOST).to_string();
            state.update(cx, |state, cx| state.set_value(kept, window, cx));
        }
        cx.notify();
    }

    /// The pick that what is typed in the text area of `ask` comes to, where it is not what the file says already: the one `Use` makes.
    fn ask_owed(&self, ask: Ask, cx: &gpui_kit::App) -> Option<Pick> {
        let typed = config::ask_words_of(&self.asks.state(ask).read(cx).value());
        (typed != config::ask_words_of(ask.said(&self.config))).then(|| ask.pick(typed))
    }

    /// The picks of both text areas that are owed to the file (`typed_picks` asks for them when the window goes).
    pub(super) fn asks_owed(&self, cx: &gpui_kit::App) -> Vec<Pick> {
        Ask::BOTH.into_iter().filter_map(|ask| self.ask_owed(ask, cx)).collect()
    }

    /// What was typed is written, where it is not what the file says already.
    fn save_ask(&mut self, ask: Ask, cx: &mut Context<Self>) {
        if let Some(pick) = self.ask_owed(ask, cx) {
            self.pick(pick, cx);
        }
    }

    /// `Use`: what was typed is the words of the ask; the keyboard goes back to the page.
    fn use_ask(&mut self, ask: Ask, window: &mut Window, cx: &mut Context<Self>) {
        self.save_ask(ask, cx);
        window.focus(&self.focus, cx);
    }

    /// `Reset`: no words of the person's own, and the ask has Cursio's again.
    fn clear_ask(&mut self, ask: Ask, window: &mut Window, cx: &mut Context<Self>) {
        self.asks.state(ask).update(cx, |state, cx| state.set_value(String::new(), window, cx));
        window.focus(&self.focus, cx);
        if !config::ask_words_of(ask.said(&self.config)).is_empty() {
            self.pick(ask.pick(String::new()), cx);
        }
        cx.notify();
    }

    /// Types into the text area of an ask, in place of what was there, and tells what listens as typing does. Only the window tests type into it: no script step names these fields, so it is not built into
    /// the app (a method nobody calls there is a fault of `clippy -D warnings`).
    #[cfg(all(test, feature = "offscreen"))]
    pub(in crate::settings_ui) fn type_ask_words(&mut self, ask: Ask, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        // A text area is typed in where it is seen: its fold is open.
        self.open_more();
        self.asks.state(ask).update(cx, |state, cx| {
            state.set_value(String::new(), window, cx);
            state.replace(text.to_string(), window, cx);
        });
        self.ask_changed(ask, window, cx);
    }
}
