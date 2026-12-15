//! `Find an agent`: the list of the registry of the Agent Client Protocol project (the agents that speak it), in Settings, Agents under the list of
//! agents (`build122`, his answer A of `first_hour`). It is a card with one row, which is shut: nothing is read until a person presses `Open`
//! (never when the page opens). Then ONE file is read, out of the way of the window (`acp_registry::look`: a copy that is less than a day old is
//! read instead and nothing is asked), and the card shows a search field and a row for each agent: its name, one line of what it is, what starts
//! it in the dim face of a command, and two buttons, `Add` and `Homepage`. A row whose command an agent of the list has already says `Added` and has no button.
//!
//! `Add` only FILLS the form of an agent of your own (its name and its line; never the variables) and puts the keyboard in it: the person reads
//! what is there and saves it with that form's own `Add`, or does not. Nothing is saved, started, downloaded or installed here. What the registry
//! says is text of a stranger: it is shown as text, cut whole and with no control sign (`acp_registry`), and a command is one quoted line.

use super::*;
use crate::acp_registry::{self, How, Look, Row, Source, Why};

/// What the section is called: its row's name, what a search finds it by, and what it says of itself.
pub(in crate::settings_ui) const FIND_AGENT: &str = tr_const!("Find an agent");
pub(in crate::settings_ui) const FIND_AGENT_ABOUT: &str = tr_const!("The agent registry. Opening it reads one file from the internet.");
/// What the button that opens the list says of it where it is pressed, and not in a paragraph of the card.
const FIND_AGENT_SAYS: &str = tr_const!("Nothing is downloaded or run; Add fills in the form.");
pub(in crate::settings_ui) const FIND_AGENT_WORDS: &str =
    "find agent registry official search list add agents available npx uvx client acp internet network read file new more own custom homepage added";

/// Under this width of the window the two buttons of a row go under its words, as the page of the plugins does at its own width.
const STACK_BELOW: f32 = 480.0;
/// The most rows that are drawn at once; what is typed narrows the rest.
const SHOWN_AT_MOST: usize = 30;

/// What the card shows.
pub(in crate::settings_ui) enum Shown {
    /// The row alone. This is how the page opens, and nothing has been asked.
    Closed,
    /// The file is being read.
    Reading,
    /// What the look came to: rows, or the reason that there are none.
    Read(Look),
}

/// What the section remembers between frames.
pub(in crate::settings_ui) struct Find {
    pub(in crate::settings_ui) shown: Shown,
    /// What is typed to narrow the rows.
    pub(in crate::settings_ui) search: Entity<Field>,
    /// Where the file comes from and where its copy lies: the official address and Cursio's own data folder, unless a test says others.
    source: Option<Source>,
    cache: Option<std::path::PathBuf>,
    _task: Option<Task<()>>,
}

impl Find {
    pub(in crate::settings_ui) fn new(theme: Theme, window: &mut Window, cx: &mut Context<SettingsView>) -> Find {
        let search = field(tr!("Search agents\u{2026}"), theme, window, cx);
        // The rows are narrowed as the words are typed, so the page is drawn again when they change.
        cx.subscribe(&search, |_, _, _: &FieldEvent, cx| cx.notify()).detach();
        Find { shown: Shown::Closed, search, source: None, cache: None, _task: None }
    }
}

/// Why nothing new came, in the words of the card: what happened, and what to do where there is one thing to do. Only `NoNetwork` says that there is no network: a server that answered
/// with an error, one that did not answer in time and one whose certificate was not taken are a network that is there.
fn why_words(why: Why) -> String {
    match why {
        Why::NoNetwork => tr!("No network").to_string(),
        Why::TooBig => tr!("The list is too big to read").to_string(),
        Why::Unreadable => tr!("The list could not be read").to_string(),
        Why::Refused => tr!("The server of the list answered with an error; try again later").to_string(),
        Why::TooSlow => tr!("The server of the list did not answer in time; try again").to_string(),
        // A clock that is far off makes every certificate one that has run out or has not begun, and that is the one cause that a person can mend: the step is the one that the look for an update gives.
        Why::NotSecure => {
            let step = if cfg!(target_os = "macos") { crate::update_check::now::CHECK_THE_CLOCK } else { crate::update_check::now::TRY_AGAIN };
            format!("{}. {}", tr!("The certificate of the list's server was not accepted"), tr!(step))
        }
    }
}

fn agents_count(count: usize) -> String {
    tr_n!(count, "{n} agent", "{n} agents")
}

/// The line under the rows: how many agents there are, how old the file is, and why it is not newer.
fn foot_words(look: &Look) -> String {
    let count = agents_count(look.registry.rows.len());
    let left_out = look.registry.skipped;
    let count = if left_out > 0 { tr_f!("{count} and {left_out} that could not be read", count = count, left_out = left_out) } else { count };
    let age = crate::elapsed::ago(look.age.unwrap_or_default());
    match look.trouble {
        None => tr_f!("{count}. Read {age}.", count = count, age = age),
        Some(why) => tr_f!("{count}. A copy read {age}. {}.", why_words(why), count = count, age = age),
    }
}

impl SettingsView {
    /// A test's section: this source and this place for the copy, in place of the official address and the data folder.
    #[cfg(all(test, feature = "offscreen"))]
    #[cfg(unix)]
    pub(in crate::settings_ui) fn find_stand_in(&mut self, source: Source, cache: std::path::PathBuf) {
        self.catalogue.find.source = Some(source);
        self.catalogue.find.cache = Some(cache);
    }

    /// The row's button: opens the list (and asks, or reads the copy), or puts it away.
    fn find_toggle(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if matches!(self.catalogue.find.shown, Shown::Closed) {
            self.find_read(cx);
        } else {
            self.find_close(window, cx);
        }
    }

    /// Reads the file, out of the way of the window. This is the one place that asks.
    fn find_read(&mut self, cx: &mut Context<Self>) {
        let find = &mut self.catalogue.find;
        find.shown = Shown::Reading;
        let (source, cache) = (find.source.clone(), find.cache.clone());
        find._task = Some(cx.spawn(async move |this, cx| {
            let look = cx
                .background_executor()
                .spawn(async move {
                    let source = source.unwrap_or_else(Source::official);
                    let cache = cache.unwrap_or_else(acp_registry::cache_path);
                    acp_registry::look(&source, &cache, crate::update_check::now(), &acp_registry::platform())
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.catalogue.find.shown = Shown::Read(look);
                cx.notify();
            });
        }));
        cx.notify();
    }

    fn find_close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let find = &mut self.catalogue.find;
        find.shown = Shown::Closed;
        find._task = None;
        find.search.update(cx, |field, cx| field.clear(window, cx));
        window.focus(&self.focus, cx);
        cx.notify();
    }

    /// The row of the registry that has this id, as the card shows it now.
    fn find_row_of(&self, id: &str) -> Option<&Row> {
        match &self.catalogue.find.shown {
            Shown::Read(look) => look.registry.rows.iter().find(|row| row.id == id),
            _ => None,
        }
    }

    /// Add: the form of an agent of your own is opened and FILLED with this row's name and line, and the keyboard is put in it. Nothing is saved.
    fn find_add(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(row) = self.find_row_of(id).cloned() else { return };
        // The form is in the fold, More: it is open, or the keyboard would be sent to a field that is not drawn.
        self.open_more();
        self.catalogue_open_form(window, cx);
        let page = &self.catalogue;
        page.name.update(cx, |field, cx| field.preset(&row.form_name(), window, cx));
        page.line.update(cx, |field, cx| field.preset(&row.line(), window, cx));
        // What the registry may say about variables is never put in the form: a person names those.
        page.env.update(cx, |field, cx| field.preset("", window, cx));
        self.bring_into_sight(Page::Agents, "catalogue-add-name");
        cx.notify();
    }

    /// Whether an agent that is in the list starts what this row starts.
    fn find_is_added(&self, row: &Row) -> bool {
        self.catalogue.merged.entries.iter().any(|entry| row.is_known_by(&entry.command))
    }

    /// Whether the keyboard is in the search field.
    pub(super) fn find_has_keyboard(&self, window: &Window, cx: &App) -> bool {
        matches!(self.catalogue.find.shown, Shown::Read(_)) && self.catalogue.find.search.read(cx).focus.is_focused(window)
    }

    /// Escape in the search field empties it; with nothing in it, it is for the settings.
    pub(super) fn find_escape(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let search = self.catalogue.find.search.clone();
        if search.read(cx).text().is_empty() {
            return false;
        }
        search.update(cx, |field, cx| field.clear(window, cx));
        true
    }

    // ---- what is drawn ---------------------------------------------------------------------------

    /// The whole section: a row that says what the list is and opens and shuts it, and, while it is open, under it the search, the rows of the registry and a line that says how many and how old.
    /// They are lines of the card of the fold, not a card of their own.
    pub(super) fn find_items(&self, window: &Window, cx: &mut Context<Self>) -> Vec<Item> {
        let theme = self.theme;
        let stacked = f32::from(crate::scale::viewport(window).width) < STACK_BELOW;
        let open = !matches!(self.catalogue.find.shown, Shown::Closed);
        let mut open_button = widgets::button("agents-find-open", if open { tr!("Close") } else { tr!("Open") }, Kind::Secondary, theme)
            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.find_toggle(window, cx)));
        open_button.interactivity().tooltip(widgets::tip(if open { tr!("Close the list") } else { tr!("Open the list") }, Some(tr!(FIND_AGENT_SAYS)), None, theme));
        let button = named(open_button, || "agents-find-open".to_string());
        let about = (tr!(FIND_AGENT_ABOUT).to_string(), theme.text_dim);
        let head = self.action_row(tr!(FIND_AGENT), Some(about), FIND_AGENT_WORDS, button);
        vec![self.row_over_lines("agents-find", tr!(FIND_AGENT), FIND_AGENT_WORDS, head, self.find_rows(stacked, window, cx))]
    }

    /// What is under the row that opens the card, while it is open.
    fn find_rows(&self, stacked: bool, window: &Window, cx: &mut Context<Self>) -> Vec<Div> {
        let theme = self.theme;
        let line = |name: &'static str, text: String, color: Hsla| {
            named(
                div().flex_none().px(px(controls::MD)).py(px(controls::SM)).text_size(px(12.0)).line_height(px(17.0)).text_color(color).child(SharedString::from(text)),
                move || name.to_string(),
            )
        };
        let look = match &self.catalogue.find.shown {
            Shown::Closed => return Vec::new(),
            Shown::Reading => return vec![div().child(line("agents-find-says", tr!("Reading the list\u{2026}").to_string(), theme.text_dim))],
            Shown::Read(look) => look,
        };
        // Nothing to list: no network, a file that is too big or is no registry, and no old copy to show. The list of agents made by hand above is
        // as it was, and this is one quiet line.
        let Some(why) = look.trouble.filter(|_| look.registry.rows.is_empty()) else {
            return self.find_listed(look, stacked, window, cx);
        };
        vec![div().child(line("agents-find-says", why_words(why), theme.text_dim))]
    }

    fn find_listed(&self, look: &Look, stacked: bool, window: &Window, cx: &mut Context<Self>) -> Vec<Div> {
        let theme = self.theme;
        let search = self.text_box("agents-find-search", &self.catalogue.find.search, false, window, cx);
        let typed = self.catalogue.find.search.read(cx).text().to_string();
        let found = acp_registry::narrowed(&look.registry.rows, &typed);
        let mut rows = vec![div().flex_none().px(px(controls::MD)).pb(px(controls::SM)).child(search)];
        for row in found.iter().take(SHOWN_AT_MOST) {
            rows.push(self.find_row(row, self.find_is_added(row), stacked, cx));
        }
        let quiet = |name: &'static str, text: String| {
            div().child(named(
                div().flex_none().px(px(controls::MD)).py(px(controls::SM)).text_size(px(12.0)).line_height(px(17.0)).text_color(theme.text_dim).child(SharedString::from(text)),
                move || name.to_string(),
            ))
        };
        if found.is_empty() {
            rows.push(quiet("agents-find-none", tr!("No agent has these words in it").to_string()));
        } else if found.len() > SHOWN_AT_MOST {
            rows.push(quiet("agents-find-more", tr_f!("The first {shown} of {}: type to narrow the list", found.len(), shown = SHOWN_AT_MOST)));
        }
        rows.push(quiet("agents-find-foot", foot_words(look)));
        rows
    }

    /// One agent of the registry in one row: what it is called and says, what starts it, and `Add` and `Homepage` (or the word `Added`).
    fn find_row(&self, row: &Row, added: bool, stacked: bool, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let id = row.id.clone();
        let one_line = || div().overflow_hidden().whitespace_nowrap().text_ellipsis();
        let words = div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .gap(px(2.0))
            .child(named(
                one_line().text_size(px(13.5)).font_weight(gpui_kit::FontWeight::MEDIUM).text_color(theme.text).child(SharedString::from(row.name.clone())),
                {
                    let id = id.clone();
                    move || format!("agents-find-name-{id}")
                },
            ))
            .when(!row.about.is_empty(), |words| words.child(one_line().text_size(px(12.0)).text_color(theme.text_dim).child(SharedString::from(row.about.clone()))))
            .child(named(
                one_line()
                    .font_family(SharedString::from(self.config.font.family.clone()))
                    .text_size(px(12.0))
                    .text_color(theme.text_dim)
                    .child(SharedString::from(row.line())),
                {
                    let id = id.clone();
                    move || format!("agents-find-command-{id}")
                },
            ))
            // A program is not fetched by the agent's own command: the person brings it, and the row says so.
            .when(row.how == How::Binary, |words| {
                let id = id.clone();
                words.child(named(
                    one_line().text_size(px(12.0)).text_color(theme.text_dim).child(SharedString::from(tr_f!(
                        "Needs {} on {} first",
                        row.command.first().cloned().unwrap_or_default(),
                        tr!(crate::os_words::system_words(tr_const!("your Mac")))
                    ))),
                    move || format!("agents-find-needs-{id}"),
                ))
            });
        let homepage = (!row.homepage.is_empty()).then(|| {
            let url = row.homepage.clone();
            self.catalogue_button("agents-find-homepage", &id, tr!("Homepage"), Kind::Quiet, cx, move |_, _, _, cx| cx.open_url(&url))
        });
        let add = if added {
            named(div().flex_none().px(px(controls::SM)).text_size(px(12.0)).text_color(theme.text_dim).child(tr!("Added")), {
                let id = id.clone();
                move || format!("agents-find-added-{id}")
            })
            .into_any_element()
        } else {
            self.catalogue_button("agents-find-add", &id, tr!("Add"), Kind::Secondary, cx, |this, id, window, cx| this.find_add(id, window, cx))
        };
        let buttons = div().flex_none().flex().items_center().gap(px(controls::SM)).children(homepage).child(add);
        let line = self.list_row().when(stacked, |line| line.flex_col().items_start()).child(words).child(buttons);
        div().flex_none().child(named(line, move || format!("agents-find-row-{id}")))
    }

    /// What the section says, for the scripts and for the tests.
    pub(super) fn find_describe(&self, cx: &App) -> String {
        match &self.catalogue.find.shown {
            Shown::Closed => "  find: closed\n".to_string(),
            Shown::Reading => "  find: reading\n".to_string(),
            Shown::Read(look) => {
                let typed = self.catalogue.find.search.read(cx).text().to_string();
                let mut out = format!(
                    "  find: {} agents, {} left out, {}, {}\n",
                    look.registry.rows.len(),
                    look.registry.skipped,
                    // The seconds as a number, for a script to read: a time that a person reads is `crate::elapsed::ago`.
                    match look.age {
                        Some(age) => format!("age {age}"),
                        None => "no file".to_string(),
                    },
                    match look.trouble {
                        Some(why) => why_words(why),
                        None if look.asked => "asked".to_string(),
                        None => "not asked".to_string(),
                    }
                );
                out.push_str(&format!("  find search: {typed:?}\n"));
                for row in acp_registry::narrowed(&look.registry.rows, &typed) {
                    out.push_str(&format!("  find row {}: {} -- {} [{}]\n", row.id, row.name, row.line(), if self.find_is_added(row) { "Added" } else { "Add" }));
                }
                out
            }
        }
    }
}

#[cfg(test)]
mod language_tests;
#[cfg(test)]
mod tests {
    use super::*;

    /// The words of the machinery that a person who never used Cursio has not met: the card says list, and keeps the rest for its tooltip and its search words.
    const MACHINERY: [&str; 6] = ["registry", "adapter", "npx", "uvx", "acp", "protocol"];

    #[test]
    fn the_card_says_list_where_it_is_read_and_has_the_long_sentence_on_the_button() {
        let reasons = [Why::NoNetwork, Why::TooBig, Why::Unreadable, Why::Refused, Why::TooSlow, Why::NotSecure].map(why_words);
        for text in [FIND_AGENT.to_string(), FIND_AGENT_SAYS.to_string()].into_iter().chain(reasons) {
            let low = text.to_lowercase();
            assert!(MACHINERY.iter().all(|word| !low.contains(word)), "{text}");
        }
        // What Cursio does and does not do with the list is said where the button is pressed.
        // MENDED to the new words: the promise itself stays pinned, since a card that stopped saying that nothing is downloaded or run would tell a person less than it does.
        assert!(FIND_AGENT_SAYS.contains("Nothing is downloaded or run"), "{FIND_AGENT_SAYS}");
        // The search still finds the card by the words a developer types (registry, npx, acp): they are not on the page.
        assert!(["registry", "npx", "acp"].iter().all(|word| FIND_AGENT_WORDS.contains(word)));
    }
}
