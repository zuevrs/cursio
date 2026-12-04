//! The frame `Allowed` of the page of one agent (`agent_page`): what the agent's own rules let it do without asking, and what Cursio itself was told to allow for the Thread in front.
//!
//! It only reads. The agent's rules are counted from its own settings file where the card holds the place (`PermissionRules`: Claude Code, Cursor Agent, Antigravity), with `Open file` to read them
//! and the agent's own screen to change them (`vendors::own_screen`: Claude Code's `/permissions`, Gemini's `/policies`); where the card holds no place the line says `Not read yet` and where the
//! agent lists them, and never an empty list that could be taken for none. Nothing in a vendor's service is revoked and nothing of an agent's own is written: `Forget` is for what Cursio kept,
//! one kind of call that `Always allow` answered for the rest of a Thread, which is then asked about again.

use super::*;
use crate::agent_sheet::{Facts, FileFact, FileState};
use crate::vendors::own_screen::Way;
use crate::vendors::settings_sheet::KeyKind;

/// The frame's name in the page and in a search.
pub(in crate::settings_ui) const FRAME_ALLOWED: (&str, &str) = (
    tr_const!("Allowed"),
    "allowed allow always permission permissions rules deny denied ask first forget approve approvals policy policies",
);

/// What the Thread in front was told to allow for its session, with the agent that Thread is of: the page of that agent lists it. Taken when the window opens and when a door of a Thread asks for
/// the page of its agent, as what the Thread holds is (`agent_page_thread`).
#[derive(Default)]
pub(in crate::settings_ui) struct Told {
    held: Option<(VendorId, Vec<(String, String)>)>,
}

impl Told {
    /// The kinds of call that the Thread in front allowed, as their keys and their words, where it is a Thread of `vendor`.
    pub(in crate::settings_ui) fn of(&self, vendor: VendorId) -> &[(String, String)] {
        match &self.held {
            Some((held, kinds)) if *held == vendor => kinds,
            _ => &[],
        }
    }

    fn forget(&mut self, key: &str) {
        if let Some((_, kinds)) = &mut self.held {
            kinds.retain(|(held, _)| held != key);
        }
    }
}

/// How an agent's own rules stand, as their line says it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Own {
    /// At the right: how many the file allows and denies in the card's words, `None set`, or `Not read yet`.
    pub value: String,
    /// Under the title: where the rules are, or why they are not read and where the agent lists them.
    pub says: String,
    /// The line is a fault: the file is there and cannot be read.
    pub fault: bool,
    /// The file that holds the rules, where it can be opened.
    pub file: Option<std::path::PathBuf>,
    /// The word of the agent's own screen that lists them.
    pub screen: Option<&'static str>,
    /// Where the file is, as the page names it (`~/.claude/settings.json`): said in the tip of `Open file`, as the line has no room for a path beside its buttons.
    pub place: String,
}

/// The agent's own rules as the page says them, or none where nothing is known of them and so nothing is said. `file` and `facts` are what the page read of the agent's settings.
pub(super) fn own_of(vendor: VendorId, file: Option<&FileFact>, facts: Option<&Facts>) -> Option<Own> {
    let card = vendor.spec();
    let key = card.settings_sheet.and_then(|sheet| sheet.keys.iter().find(|key| key.kind == KeyKind::PermissionRules));
    let (screen, thread) = (card.own_screen.allowed.on_screen(), if let Way::Thread(word) = card.own_screen.allowed { Some(word) } else { None });
    let Some(key) = key else {
        // The card holds no place for the rules. Either the agent's own screen lists them, or a Thread answers a word of its own for them, or nothing is known and nothing is said.
        let says = match (screen, thread) {
            (Some(word), _) => tr_f!("{word} on its own screen lists them", word = word),
            (None, Some(word)) => tr_f!("In a Thread, type {word}", word = word),
            (None, None) => return None,
        };
        return Some(Own { value: tr!("Not read yet").to_string(), says, fault: false, file: None, screen, place: String::new() });
    };
    let place = file.map(|file| file.label.clone()).unwrap_or_default();
    let label = place.clone();
    let (value, says, fault) = match file.map(|file| &file.state) {
        Some(FileState::Found { .. }) => {
            let counted = facts.and_then(|facts| facts.settings.iter().find(|setting| setting.key.id == key.id)).and_then(|setting| setting.shown.clone());
            (counted.unwrap_or_else(|| tr!("Not set").to_string()), place, false)
        }
        Some(FileState::Missing) => (tr!("Not set").to_string(), tr_f!("{place} is not there yet", place = place), false),
        Some(FileState::Unreadable(why)) => (tr!("Not read yet").to_string(), format!("{place} \u{b7} {why}"), true),
        None => (tr!("Not read yet").to_string(), String::new(), false),
    };
    // Where the agent's own screen lists them, the line says the word to type there beside where the file is.
    let says = match (screen, says.is_empty()) {
        (Some(word), true) => tr_f!("{word} on its own screen lists them", word = word),
        (Some(word), false) => format!("{says} \u{b7} {}", tr_f!("{word} on its own screen lists them", word = word)),
        (None, _) => says,
    };
    let file = facts.is_some_and(|facts| facts.can_open_file()).then(|| file.map(|file| file.path.clone())).flatten();
    Some(Own { value, says, fault, file, screen, place: label })
}

/// The words of a kind of call with the first letter in capitals, as a line of the page begins.
fn capital(words: &str) -> String {
    let mut chars = words.chars();
    chars.next().map(|first| first.to_uppercase().chain(chars).collect()).unwrap_or_default()
}

impl SettingsView {
    /// What the Thread in front was told to allow, as the shell takes it when the window opens and when a door of a Thread asks for the page of its agent. None where no Thread is in front.
    pub fn agent_page_allowed(&mut self, held: Option<(VendorId, Vec<(String, String)>)>, cx: &mut Context<Self>) {
        self.catalogue.allowed.held = held;
        cx.notify();
    }

    /// The frame `Allowed` of the page of `data`'s agent: its own rules on one line, and a line for each kind of call that the Thread in front was told to allow for its session, each with
    /// `Forget`. None where there is nothing to say of either.
    pub(super) fn frame_allowed(&self, data: &Data, cx: &mut Context<Self>) -> Option<Item> {
        let vendor = data.vendor;
        let own = own_of(vendor, data.file.as_ref(), data.facts.as_ref());
        let kinds = self.catalogue.allowed.of(vendor);
        if own.is_none() && kinds.is_empty() {
            return None;
        }
        let mut lines: Vec<AnyElement> = Vec::new();
        if let Some(own) = &own {
            lines.push(self.allowed_own_line(vendor, own, cx));
        }
        if !kinds.is_empty() {
            lines.push(self.agent_page_line(
                "agent-page-allowed-cursio".to_string(),
                tr!("Always allowed in this Thread"),
                Some(kinds.len().to_string()),
                Some((tr!("Cursio answers these asks for you until the Thread ends").to_string(), self.theme.text_dim)),
            ));
            lines.extend(kinds.iter().map(|(key, words)| self.allowed_kind_line(key, words, cx)));
        }
        Some(self.agent_page_frame_bare(tr!(FRAME_ALLOWED.0), FRAME_ALLOWED.1, "allowed", lines))
    }

    /// The line of the agent's own rules: what the file says or that they are not read, with `Open file` and the agent's own screen to change them. Beside buttons the words have only the line under
    /// the title, so the count is said there and where the file is and which word lists them are said by the buttons; with no button the value stands at the right and the line says the way.
    fn allowed_own_line(&self, vendor: VendorId, own: &Own, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let open = own.file.clone().map(|path| {
            let mut button = widgets::button("agent-page-allowed-open-file", tr!("Open file"), Kind::Quiet, theme)
                .on_click(cx.listener(move |_, _: &ClickEvent, _, _| crate::files::open(&path, crate::files::Open::Text)));
            if !own.place.is_empty() {
                button.interactivity().tooltip(widgets::tip_with(tr!("Open file").to_string(), own.place.clone(), theme));
            }
            named(button, || "agent-page-allowed-open-file".to_string())
        });
        let manage = own.screen.map(|word| self.customize_manage(vendor.spec(), word, "agent-page-allowed", cx));
        let ink = if own.fault { theme.warn } else { theme.text_dim };
        let (value, says) = match (open.is_some() || manage.is_some(), own.fault) {
            (false, _) => (Some(own.value.clone()), own.says.clone()),
            (true, true) => (None, own.says.clone()),
            (true, false) => (None, own.value.clone()),
        };
        let line = self
            .agent_page_line_div("agent-page-allowed-own", tr!("Its own rules"), value, Some((says, ink)))
            .children(open.map(|button| div().flex_none().child(button)))
            .children(manage.map(|button| div().flex_none().child(button)));
        named(line, || "agent-page-allowed-own".to_string()).into_any_element()
    }

    /// One kind of call that Cursio answers for the Thread: what it is in words, and `Forget`, after which the Thread asks about it again. Nothing is sent to the agent.
    fn allowed_kind_line(&self, key: &str, words: &str, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let name = format!("agent-page-allowed-{}", crate::probe::slug(key, || "kind".to_string()));
        let forget_name = format!("{name}-forget");
        let key = key.to_string();
        let forget = named(
            widgets::button(SharedString::from(forget_name.clone()), tr!("Forget"), Kind::Quiet, theme).on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                this.catalogue.allowed.forget(&key);
                cx.emit(SettingsEvent::ForgetAllowed(key.clone()));
                cx.notify();
            })),
            move || forget_name,
        );
        // A command is said as it is typed, in the font of the terminal and without the marks that the chip of a Thread puts round it; a kind in words begins a sentence.
        let command = words.strip_prefix('`').and_then(|rest| rest.strip_suffix('`'));
        let said = command.map_or_else(|| capital(words), str::to_string);
        let mono = SharedString::from(self.config.font.family.clone());
        let line = div()
            .flex_none()
            .min_h(px(crate::scale::row_height(crate::scale::Row::Listed)))
            .px(px(controls::MD))
            .py(px(crate::scale::row_pad(crate::scale::Row::Listed)))
            .flex()
            .items_center()
            .gap(px(controls::MD))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_size(px(13.0))
                    .text_color(theme.text)
                    .when(command.is_some(), |said| said.font_family(mono))
                    .child(SharedString::from(said)),
            )
            .child(div().flex_none().child(forget));
        named(line, move || name).into_any_element()
    }

    /// The lines of the frame for a script and a test: the agent's own rules (`allowed own: VALUE | SAYS`, then `open file` and `screen WORD` where the line has them) and the kinds
    /// that the Thread in front allowed (`allowed thread: KEY | WORDS`).
    pub(super) fn agent_page_allowed_describe(&self, data: &Data) -> String {
        let mut out = String::new();
        if let Some(own) = own_of(data.vendor, data.file.as_ref(), data.facts.as_ref()) {
            let open = if own.file.is_some() { " | open file" } else { "" };
            let screen = own.screen.map(|word| format!(" | screen {word}")).unwrap_or_default();
            out.push_str(&format!("    allowed own: {} | {}{open}{screen}\n", own.value, own.says));
        }
        for (key, words) in self.catalogue.allowed.of(data.vendor) {
            out.push_str(&format!("    allowed thread: {key} | {words}\n"));
        }
        out
    }
}
