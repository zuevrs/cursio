//! The group `Allowed` of the fold of the page of one agent (`agent_page`): what the agent's own rules let it do without asking, and what Cursio itself was told to allow for the Thread in front.
//!
//! It only reads, except for Cursor Agent's rules. The agent's rules are counted from its own settings file where the card holds the place (`PermissionRules`: Claude Code, Cursor Agent, Antigravity; the file is opened by the row
//! of the group `Files`) and listed one by one behind a fold that the person opens, each with what it answers and in the words that are safe to show (`agent_sheet::permissions`: a command is told
//! by its plain words, so a secret in it is not on the page); Claude Code's `sandbox.enabled` and Antigravity's `enableTerminalSandbox` are a row where the file sets them. The agent's own screen
//! changes them (`vendors::own_screen`: Claude Code's `/permissions`, Gemini's `/policies`); where the card holds no place the line says
//! `Not read yet` and where the agent lists them, and never an empty list that could be taken for none. Nothing in a vendor's service is revoked. For Cursor Agent the fold lists the rules of its
//! two lists, one line each with the kind that the rule itself says, and `Remove` takes that rule out of that list of its own file, by the one writer of the sheet (`agent_sheet::rules`,
//! `agent_sheet::write::forget_rule`), with an `Undo`; every other agent's rules are listed and never written. `Forget` is for what Cursio kept, one kind of
//! call that `Always allow` answered for the rest of a Thread, which is then asked about again.

use super::*;
use crate::agent_sheet::permissions::SANDBOX_KEYS;
use crate::agent_sheet::rules::{self, Listed as RulesListed, Rule, RuleList};
use crate::agent_sheet::{Facts, FileFact, FileState, Permission};
use crate::vendors::own_screen::Way;
use crate::vendors::settings_sheet::KeyKind;

/// The frame's name in the page and in a search.
pub(in crate::settings_ui) const FRAME_ALLOWED: (&str, &str) = (
    tr_const!("Allowed"),
    "allowed allow always permission permissions rules deny denied ask first forget approve approvals policy policies",
);

/// The fold that lists the agent's own rules one by one, under their row.
const RULES_TITLE: &str = tr_const!("The rules, one by one");
const RULES_ABOUT: &str = tr_const!("As its settings file lists them");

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
pub(in crate::settings_ui) struct Own {
    /// At the right: how many the file allows and denies in the card's words, `None set`, or `Not read yet`.
    pub value: String,
    /// Under the title: where the rules are, or why they are not read and where the agent lists them.
    pub says: String,
    /// The line is a fault: the file is there and cannot be read.
    pub fault: bool,
    /// The word of the agent's own screen that lists them.
    pub screen: Option<&'static str>,
    /// Where the file is, as the page names it (`~/.claude/settings.json`): empty where the card holds no place for the rules. The group `Files` says it with the file's own row.
    pub place: String,
}

/// The agent's own rules as the page says them, or none where nothing is known of them and so nothing is said. `file` and `facts` are what the page read of the agent's settings.
pub(in crate::settings_ui) fn own_of(vendor: VendorId, file: Option<&FileFact>, facts: Option<&Facts>) -> Option<Own> {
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
        return Some(Own { value: tr!("Not read yet").to_string(), says, fault: false, screen, place: String::new() });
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
    Some(Own { value, says, fault, screen, place: label })
}

/// The words of a kind of call with the first letter in capitals, as a line of the page begins.
fn capital(words: &str) -> String {
    let mut chars = words.chars();
    chars.next().map(|first| first.to_uppercase().chain(chars).collect()).unwrap_or_default()
}

/// What the person's own file says of the sandbox, in the card's words (`On`, `Off`), where the file sets the key and the card has one.
fn sandbox_of(data: &Data) -> Option<String> {
    data.facts.as_ref()?.settings.iter().find(|setting| SANDBOX_KEYS.contains(&setting.key.id))?.shown.clone()
}

impl SettingsView {
    /// What the Thread in front was told to allow, as the shell takes it when the window opens and when a door of a Thread asks for the page of its agent. None where no Thread is in front.
    pub fn agent_page_allowed(&mut self, held: Option<(VendorId, Vec<(String, String)>)>, cx: &mut Context<Self>) {
        self.catalogue.allowed.held = held;
        cx.notify();
    }

    /// The group `Allowed` of the page of `data`'s agent: its own rules on one row, and a row for each kind of call that the Thread in front was told to allow for its session, each with
    /// `Forget`. Nothing where there is nothing to say of either.
    pub(super) fn more_allowed_rows(&self, data: &Data, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let vendor = data.vendor;
        let own = own_of(vendor, data.file.as_ref(), data.facts.as_ref());
        let kinds = self.catalogue.allowed.of(vendor);
        let mut lines: Vec<AnyElement> = Vec::new();
        if let Some(own) = &own {
            lines.push(self.allowed_own_row(vendor, own, cx));
        }
        if let Some(shown) = sandbox_of(data) {
            lines.push(self.allowed_sandbox_row(&shown));
        }
        lines.extend(self.allowed_rules_fold(data, cx));
        if !kinds.is_empty() {
            let count = self.more_value("agent-page-allowed-cursio-value", kinds.len().to_string());
            let head = self.more_row_tipped(tr!("Always allowed in this Thread"), self.more_hint(tr!("Cursio answers these asks for you until the Thread ends")), count);
            lines.push(self.more_line("agent-page-allowed-cursio", head));
            lines.push(self.more_note("agent-page-allowed-scope", tr!("After you choose Forget, the agent asks again in this Thread. Project accounts stay the same.")));
            lines.extend(kinds.iter().map(|(key, words)| self.allowed_kind_line(key, words, cx)));
        }
        lines
    }

    /// The row of the agent's own rules: what the file says or that they are not read, with the agent's own screen to change them. Beside that button the words have only the line under the
    /// title, so the count is said there; with no button the value stands at the right and the line says where the rules are.
    fn allowed_own_row(&self, vendor: VendorId, own: &Own, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let manage = own.screen.map(|word| self.customize_manage_as(vendor.spec(), word, "agent-page-allowed", Kind::Secondary, cx));
        let ink = if own.fault { theme.warn } else { theme.text_dim };
        // The rules are in the agent's settings file, and that file has its row and its `Open file` in the group `Files`: this row says that, and never says the path or the button twice. A fault
        // (the file is there and cannot be read) is said here too, in its own colour.
        let (value, says) = match (manage.is_some(), own.fault) {
            (false, true) => (Some(own.value.clone()), own.says.clone()),
            (false, false) if !own.place.is_empty() => (Some(own.value.clone()), tr!("In its settings file").to_string()),
            (false, false) => (Some(own.value.clone()), own.says.clone()),
            (true, true) => (None, own.says.clone()),
            (true, false) => (None, own.value.clone()),
        };
        let control = div()
            .flex()
            .items_center()
            .gap(px(controls::SM))
            .children(value.map(|value| self.more_value("agent-page-allowed-own-value", value)))
            .children(manage);
        let row = Row { detail_name: Some("agent-page-allowed-own-says"), ..self.more_row(tr!("Its own rules"), Some((SharedString::from(says), ink)), control) };
        self.more_line("agent-page-allowed-own", row)
    }

    /// The row `Sandbox`: the key that says whether the agent's commands run inside one (`SANDBOX_KEYS`) as the person's own settings file holds it, read and never written. It stands only where that file sets the key: an unset key may be set for a
    /// project in a file that this page does not read, so a row that said `Not set` could say what is not true.
    fn allowed_sandbox_row(&self, shown: &str) -> AnyElement {
        let value = self.more_value("agent-page-allowed-sandbox-value", shown.to_string());
        let row = self.more_row_tipped(tr!("Sandbox"), self.more_hint(tr!("In its settings file")), value);
        self.more_line("agent-page-allowed-sandbox", row)
    }

    /// The fold `The rules, one by one` under the row of the agent's own rules: shut, one row with a chevron; open, a line for each rule that the file's table holds (what it answers and the rule in
    /// the words that are safe to show, `agent_sheet::permissions`), and a note for what the page does not list or leaves out of a rule. For the agent whose rules the page takes out (`rules::takes_out`)
    /// the lines are the rules of its two lists, each with `Remove`; for every other agent the fold only reads. What the last press of `Remove` did stands under the fold with its `Undo`, shut or open.
    fn allowed_rules_fold(&self, data: &Data, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let theme = self.theme;
        let vendor = data.vendor;
        let editable = rules::takes_out(vendor) && !matches!(data.rules, RulesListed::Nothing);
        let read = data.facts.as_ref().filter(|facts| !facts.permissions.is_empty());
        let mut lines: Vec<AnyElement> = Vec::new();
        if editable || read.is_some() {
            let open = self.expanded_advanced.contains(ADVANCED_AGENT_RULES);
            let toggle: Flip = Rc::new(cx.listener(move |this, _: &ClickEvent, window, cx| this.toggle_advanced(ADVANCED_AGENT_RULES, window, cx)));
            let chevron = glyph(if open { assets::CHEVRON_UP } else { assets::CHEVRON_DOWN }, controls::ICON, theme.text_dim);
            let row = self.more_row_tipped(tr!(RULES_TITLE), self.more_hint(tr!(RULES_ABOUT)), chevron);
            lines.push(self.more_line("settings-advanced-agent-rules", Row { flip: Some(toggle), ..row }));
            if open {
                if editable {
                    lines.extend(self.allowed_listed_rules(data, cx));
                } else if let Some(facts) = read {
                    lines.extend(self.allowed_read_rules(facts));
                }
            }
        }
        if rules::takes_out(vendor) {
            lines.extend(self.agent_page_rules_said(vendor, cx));
        }
        lines
    }

    /// The lines of an open fold for an agent whose rules the page only reads: a line for each rule that its table holds, how many more there are, and what a `…` stands for.
    fn allowed_read_rules(&self, facts: &Facts) -> Vec<AnyElement> {
        let mut lines: Vec<AnyElement> = facts.permissions.iter().enumerate().map(|(at, rule)| self.allowed_rule_line(at, rule)).collect();
        lines.extend(self.allowed_rules_notes(facts.permissions_more, facts.permissions.iter().any(|rule| rule.reduced)));
        lines
    }

    /// The notes under a list of rules: how many more the file holds than the page lists, and what a `…` in a rule stands for.
    fn allowed_rules_notes(&self, more: usize, reduced: bool) -> Vec<AnyElement> {
        let mut notes = Vec::new();
        if more > 0 {
            let words = tr_n!(more, "{n} more rule in its settings file", "{n} more rules in its settings file", n = more);
            notes.push(self.more_note("agent-page-rules-more", words));
        }
        if reduced {
            notes.push(self.more_note("agent-page-rules-left-out", tr!("A … stands for words that may be a secret: the file has them")));
        }
        notes
    }

    /// One rule of the agent's own file: what it answers, quiet, at the left, and the rule in the font of the terminal.
    fn allowed_rule_line(&self, at: usize, rule: &Permission) -> AnyElement {
        let theme = self.theme;
        let mono = SharedString::from(self.config.font.family.clone());
        let line = div()
            .w_full()
            .flex_none()
            .px(px(controls::MD))
            .py(px(controls::XS))
            .flex()
            .items_center()
            .gap(px(controls::XL))
            .child(div().flex_none().w(px(104.0)).truncate().text_size(px(12.0)).text_color(theme.text_dim).child(rule.answer.word()))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_size(px(controls::SETTING_TITLE))
                    .text_color(theme.text)
                    .font_family(mono)
                    .child(SharedString::from(rule.rule.clone())),
            );
        named(line, move || format!("agent-page-rule-{at}")).into_any_element()
    }

    /// The rules of the lists of the agent's own file, in the open fold, for the agent whose rules the page takes out (`rules::takes_out`): the allowed ones and then the denied ones,
    /// each list under its name, each rule one line in the words that are safe to show. A file that reads and is not what the editor takes a rule out of says why and lists none, and
    /// more rules than a page lists say how many are left to the file.
    fn allowed_listed_rules(&self, data: &Data, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let vendor = data.vendor;
        let mut lines: Vec<AnyElement> = Vec::new();
        match &data.rules {
            RulesListed::Nothing => {}
            RulesListed::Unlisted(words) => lines.push(self.more_note("agent-page-rules-not-listed", *words)),
            RulesListed::Rules { rules, more } => {
                for list in RuleList::BOTH {
                    let of_list: Vec<&Rule> = rules.iter().filter(|rule| rule.list == list).collect();
                    if of_list.is_empty() {
                        continue;
                    }
                    lines.push(self.more_note(format!("agent-page-rules-{}", list.key()), list.caption()));
                    lines.extend(of_list.into_iter().enumerate().map(|(at, rule)| self.allowed_listed_rule_line(vendor, at, rule, cx)));
                }
                lines.extend(self.allowed_rules_notes(*more, rules.iter().any(|rule| rule.reduced)));
            }
        }
        lines
    }

    /// One rule of a list: the kind that the rule says (`Shell`, `Read`, `Write`, `Mcp`: the agent's own word, as the file spells it) in quiet words, the rule in the font of the terminal in the words
    /// that are safe to show (`agent_sheet::permissions`), and `Remove` where the rule is a string that can be taken out by what it says, whole, as the file has it. The line is known to a script by its
    /// list and its place in it and never by what the rule says.
    fn allowed_listed_rule_line(&self, vendor: VendorId, at: usize, rule: &Rule, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let name = format!("agent-page-rule-{}-{at}", rule.list.key());
        let remove = rule.removable.then(|| {
            let remove_name = format!("{name}-remove");
            let (list, text) = (rule.list, rule.text.clone());
            named(
                widgets::button(SharedString::from(remove_name.clone()), tr!("Remove"), Kind::Quiet, theme).on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    cx.stop_propagation();
                    this.agent_page_forget_rule(vendor, list, text.clone(), cx);
                })),
                move || remove_name,
            )
        });
        let mono = SharedString::from(self.config.font.family.clone());
        let kind = rule.kind.clone().map(|kind| div().flex_none().text_size(px(12.0)).text_color(theme.text_dim).child(SharedString::from(kind)));
        let line = div()
            .w_full()
            .flex_none()
            .min_h(px(crate::scale::row_height(crate::scale::Row::Setting)))
            .px(px(controls::MD))
            .py(px(crate::scale::row_pad(crate::scale::Row::Setting)))
            .flex()
            .items_center()
            .gap(px(controls::XL))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .items_center()
                    .gap(px(controls::SM))
                    .children(kind)
                    .child(div().min_w_0().truncate().text_size(px(13.0)).text_color(theme.text).font_family(mono).child(SharedString::from(rule.shown.clone()))),
            )
            .children(remove.map(|remove| div().flex_none().child(remove)));
        named(line, move || name).into_any_element()
    }

    /// One kind of call that Cursio answers for the Thread: what it is in words, and `Forget`, after which the Thread asks about it again. Nothing is sent to the agent.
    fn allowed_kind_line(&self, key: &str, words: &str, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let name = format!("agent-page-allowed-{}", crate::probe::slug(key, || "kind".to_string()));
        let forget_name = format!("{name}-forget");
        let key = key.to_string();
        let forget = named(
            widgets::button(SharedString::from(forget_name.clone()), tr!("Forget"), Kind::Quiet, theme)
                .tab_stop(true)
                .key_context(controls::stop_context(SharedString::from(forget_name.clone())))
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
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
        // The sides, the height and the gap of a row of the kit, with the words of the kind where its title would be.
        let line = div()
            .w_full()
            .flex_none()
            .min_h(px(crate::scale::row_height(crate::scale::Row::Setting)))
            .px(px(controls::MD))
            .py(px(crate::scale::row_pad(crate::scale::Row::Setting)))
            .flex()
            .items_center()
            .gap(px(controls::XL))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_size(px(controls::SETTING_TITLE))
                    .text_color(theme.text)
                    .when(command.is_some(), |said| said.font_family(mono))
                    .child(SharedString::from(said)),
            )
            .child(div().flex_none().child(forget));
        named(line, move || name).into_any_element()
    }

    /// The lines of the frame for a script and a test: the agent's own rules (`allowed own: VALUE | SAYS`, then `screen WORD` where the line has one) and the kinds
    /// that the Thread in front allowed (`allowed thread: KEY | WORDS`).
    pub(super) fn agent_page_allowed_describe(&self, data: &Data) -> String {
        let mut out = String::new();
        if let Some(own) = own_of(data.vendor, data.file.as_ref(), data.facts.as_ref()) {
            let screen = own.screen.map(|word| format!(" | screen {word}")).unwrap_or_default();
            out.push_str(&format!("    allowed own: {} | {}{screen}\n", own.value, own.says));
        }
        if let Some(shown) = sandbox_of(data) {
            out.push_str(&format!("    allowed sandbox: {shown}\n"));
        }
        // The rules one by one are listed where the fold is open, as they are drawn: for the agent whose rules the page takes out, their list, their kind and whether they have `Remove`, and for the
        // others what each answers; and never what a rule says beyond the words that are safe to show (a rule is the person's, and a script is told no more than it needs).
        if self.expanded_advanced.contains(ADVANCED_AGENT_RULES) {
            match &data.rules {
                RulesListed::Unlisted(_) if rules::takes_out(data.vendor) => out.push_str("    allowed rules: not listed\n"),
                RulesListed::Rules { rules, more } if rules::takes_out(data.vendor) => {
                    for rule in rules {
                        let remove = if rule.removable { "remove" } else { "none" };
                        out.push_str(&format!("    allowed rule: {} | {} | {remove}\n", rule.list.key(), rule.kind.as_deref().unwrap_or("-")));
                    }
                    if *more > 0 {
                        out.push_str(&format!("    allowed rules more: {more}\n"));
                    }
                }
                _ => {
                    for rule in data.facts.iter().flat_map(|facts| &facts.permissions) {
                        out.push_str(&format!("    allowed rule: {} | {}\n", rule.answer.name(), rule.rule));
                    }
                }
            }
        }
        for (key, words) in self.catalogue.allowed.of(data.vendor) {
            out.push_str(&format!("    allowed thread: {key} | {words}\n"));
        }
        out
    }
}
