//! The programs of Codex's `hooks.json` that Codex skips (`codex_hooks::Skipped`), drawn under the open row of their event with the command of each as the file says it and a
//! Trust. Codex runs a hook only once it was told to trust it, a new or changed one is skipped and a Thread says nothing of that, so a person who set a hook up and sees it never run
//! has no other place to look than Codex's own `/hooks`. The adapter's `_codex/hooks/list` cannot be the source: it lists only the hooks that the client itself passes at startup
//! (`air-extensions.md`, "Hook trust"), never the ones of a person's files. So the card reads the file as `codex_hooks` does, and a press writes what Codex's own screen writes at its
//! `t trust`: the `trusted_hash` of that hook under Codex's own name for it, in Codex's `config.toml` and nowhere else (`vendors::codex::codex_trust_hooks`).
//!
//! Nothing is trusted that was not shown: a press asks for the key and the hash that the card had, and the writer leaves a hook that is not what it was.

use super::*;
use crate::codex_hooks::Trust;
use crate::customize::HookToTrust;
use crate::vendors::codex::Trusted;
use std::path::PathBuf;

/// The longest a program is shown, in characters, cut whole (`graphemes::head`): a person who trusts a command reads what it does, so this is far more than a line holds, and the box
/// shows it in as many lines as it needs, never more than `LINES`.
const MOST_COMMAND: usize = 400;
/// The lines the box of a program has at the most.
const LINES: usize = 3;

/// The program as the box shows it: at most `LINES` lines and `MOST_COMMAND` characters, cut whole and ended with an ellipsis where something is left, a control character that a
/// terminal would act on put as a space.
pub(super) fn shown_command(command: &str) -> String {
    let lines: Vec<&str> = command.lines().collect();
    let mut text = lines.iter().take(LINES).copied().collect::<Vec<_>>().join("\n");
    let mut cut = lines.len() > LINES;
    if text.chars().count() > MOST_COMMAND {
        text = crate::graphemes::head(&text, MOST_COMMAND).to_string();
        cut = true;
    }
    let text: String = text.chars().map(|letter| if letter.is_control() && letter != '\n' && letter != '\t' { ' ' } else { letter }).collect();
    if cut { format!("{text}\u{2026}") } else { text }
}

/// What one press asks of the writer: a hook file and the config beside it, and the key and hash of each hook of it to trust.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Ask {
    pub file: PathBuf,
    pub config: PathBuf,
    pub hooks: Vec<(String, String)>,
}

/// The asks that trust each of `hooks`, one for each file they are in.
pub(super) fn asks_of(hooks: &[&HookToTrust]) -> Vec<Ask> {
    let mut asks: Vec<Ask> = Vec::new();
    for one in hooks {
        let pair = (one.skipped.key.clone(), one.skipped.hash.clone());
        match asks.iter_mut().find(|ask| ask.file == one.file && ask.config == one.config) {
            Some(ask) => ask.hooks.push(pair),
            None => asks.push(Ask { file: one.file.clone(), config: one.config.clone(), hooks: vec![pair] }),
        }
    }
    asks
}

/// What the card says once the press is done: the line, and whether it is a fault. A hook that was not what it was shown is not trusted, and the line says so.
pub(super) fn said_after(done: &Result<Trusted, String>) -> (String, bool) {
    match done {
        Ok(Trusted { told: 1, gone: 0 }) => (tr!("Codex trusts it now. A Codex that is open runs it from its next session").to_string(), false),
        Ok(Trusted { told, gone: 0 }) => (tr_f!("Codex trusts {count} programs now. A Codex that is open runs them from its next session", count = told), false),
        Ok(Trusted { told: 0, .. }) => (tr!("That program is not what it was when this was drawn, so Codex was told nothing. Look at it again").to_string(), true),
        Ok(Trusted { told, gone }) => (tr_n!(*gone, "Codex trusts {told} of them now; {n} changed since this was drawn and was left alone", "Codex trusts {told} of them now; {n} changed since this was drawn and were left alone", told = told), true),
        Err(problem) => (tr_f!("Codex was not told: {problem}", problem = problem), true),
    }
}

impl SettingsView {
    /// The programs of `event` that Codex skips, as the list was last read.
    pub(super) fn customize_skipped_of(&self, event: &str) -> Vec<&HookToTrust> {
        self.customize.shelf.list().map(|list| list.hooks_to_trust.iter().filter(|one| one.skipped.event == event).collect()).unwrap_or_default()
    }

    /// The card under the open row of a hook event: what Codex skips there, and what the last press said. None for any other row and where there is nothing to say.
    pub(super) fn customize_trust_card(&self, row: &Thing<'_>, cx: &mut Context<Self>) -> Option<Div> {
        if row.kind != Sort::Hooks {
            return None;
        }
        let theme = self.theme;
        let skipped = self.customize_skipped_of(&row.name);
        let said = self.customize.trust_said.clone();
        if skipped.is_empty() && said.is_none() {
            return None;
        }
        let mono = SharedString::from(self.config.font.family.clone());
        let event = crate::probe::slug(&row.name, || "event".to_string());
        let place = skipped.first().map(|one| crate::install::shown(&one.file));
        // The name of the card and where the file is, on one line of ONE size (`name_and_rest`): the weight and the quiet ink tell them apart.
        let head = (!skipped.is_empty()).then(|| {
            div().w_full().px(px(controls::MD)).pt(px(controls::SM)).flex().child(
                crate::workspace::name_and_rest::name_and_rest(
                    12.0,
                    controls::SM,
                    (SharedString::from(tr!("Codex skips these until you trust them")), theme.text, gpui_kit::FontWeight::MEDIUM),
                    place.map(|place| (SharedString::from(place), theme.text_faint)),
                    ("customize-trust-head", 0),
                )
                .flex_1(),
            )
        });
        let lines: Vec<AnyElement> = skipped
            .iter()
            .enumerate()
            .map(|(at, one)| {
                let id = format!("customize-trust-{event}-{}", at + 1);
                let row_id = format!("customize-trust-{event}-row-{}", at + 1);
                let asks = asks_of(&[*one]);
                let status = if one.skipped.trust == Trust::Changed { tr!("Changed") } else { tr!("New") };
                let command = shown_command(&one.skipped.command);
                let mut button = widgets::button(SharedString::from(id.clone()), tr!("Trust"), widgets::Kind::Quiet, theme)
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.customize_trust(asks.clone(), cx)));
                // What it does is said where it is pressed: the program runs as the person, each time the event happens, and the hash is what Codex is told.
                button.interactivity().tooltip(widgets::tip_with(
                    tr!("Tell Codex to trust it").to_string(),
                    tr_f!("Codex then runs this program with your permissions each time {event} happens. Hash {hash}", event = one.skipped.event, hash = crate::graphemes::head(&one.skipped.hash, 15)),
                    theme,
                ));
                named(
                    div()
                        .w_full()
                        .px(px(controls::MD))
                        .py(px(controls::XS))
                        .flex()
                        .items_start()
                        .gap(px(controls::MD))
                        .child(div().w(px(56.0)).flex_none().pt(px(controls::SM)).text_size(px(12.0)).text_color(theme.warn).child(status))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .px(px(controls::MD))
                                .py(px(controls::SM))
                                .shaped(Form::Control)
                                .tone(&theme, Tone::Sunken)
                                .font_family(mono.clone())
                                .text_size(px(12.0))
                                .line_height(px(17.0))
                                .text_color(theme.text)
                                .line_clamp(LINES)
                                .child(SharedString::from(command)),
                        )
                        .child(div().flex_none().pt(px(2.0)).child(named(button, {
                            let id = id.clone();
                            move || id
                        }))),
                    // Its own name, never the button's: a script that clicks `customize-trust-EVENT-N` must press the Trust and not the middle of the row.
                    move || row_id,
                )
                .into_any_element()
            })
            .collect();
        let about = (!skipped.is_empty()).then(|| {
            div()
                .w_full()
                .px(px(controls::MD))
                .text_size(px(12.0))
                .line_height(px(17.0))
                .text_color(theme.text_faint)
                .child(tr!("Codex runs a program you trust with your permissions. Its own /hooks lists them too"))
        });
        let all = (skipped.len() > 1).then(|| {
            let asks = asks_of(&skipped);
            let id = format!("customize-trust-{event}-all");
            named(
                widgets::button(SharedString::from(id.clone()), tr_f!("Trust all {count}", count = skipped.len()), widgets::Kind::Quiet, theme)
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.customize_trust(asks.clone(), cx))),
                move || id,
            )
        });
        let said = said.map(|(words, bad)| {
            named(
                div().w_full().px(px(controls::MD)).text_size(px(12.0)).line_height(px(17.0)).text_color(if bad { theme.danger } else { theme.text_dim }).child(SharedString::from(words)),
                || "customize-trust-said".to_string(),
            )
        });
        Some(named(
            div()
                .w_full()
                .flex()
                .flex_col()
                .gap(px(controls::XS))
                .pb(px(controls::XS))
                .children(head)
                .children(lines)
                .children(about)
                .children(all.map(|button| div().w_full().px(px(controls::SM)).flex().items_center().child(button)))
                .children(said),
            move || format!("customize-trust-{event}"),
        ))
    }

    /// A press on Trust: the hooks that were shown are written for, off the window's thread, and the list is read again when it is done.
    pub(super) fn customize_trust(&mut self, asks: Vec<Ask>, cx: &mut Context<Self>) {
        self.customize.trust_said = None;
        self.customize.trust_task = Some(cx.spawn(async move |this, cx| {
            let done = cx
                .background_executor()
                .spawn(async move {
                    let mut total = Trusted { told: 0, gone: 0 };
                    for ask in asks {
                        let one = crate::vendors::codex::codex_trust_hooks(&ask.file, &ask.config, &ask.hooks)?;
                        total = Trusted { told: total.told + one.told, gone: total.gone + one.gone };
                    }
                    Ok::<Trusted, String>(total)
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.customize.trust_task = None;
                this.customize.trust_said = Some(said_after(&done));
                this.customize_changed();
                cx.notify();
            });
        }));
        cx.notify();
    }

    /// What the card of the open row says, for tests.
    pub(super) fn customize_trust_describe(&self, row: &str) -> String {
        let mut out = String::new();
        for one in self.customize_skipped_of(row) {
            let word = if one.skipped.trust == Trust::Changed { "changed" } else { "new" };
            out.push_str(&format!("  customize trust: {} {word} {:?}\n", one.skipped.event, one.skipped.command));
        }
        if let Some((words, bad)) = &self.customize.trust_said {
            out.push_str(&format!("  customize trust said: {}{words}\n", if *bad { "! " } else { "" }));
        }
        out
    }
}
