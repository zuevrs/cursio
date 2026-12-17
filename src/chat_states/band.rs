//! The band over the field of a Thread whose agent program has ended: what `ended` says of how it ended, drawn as one line with the way on. The words and the
//! facts behind it (`Ended`, `Why`, which button a dead end has) are `thread_states::ended`; this is the part that draws them (`States::band`).

use super::*;
use super::ended::*;
use crate::probe::forget_exact;
use crate::design::{Form, Lit, Shaped};

/// The name that a script presses `Install in a terminal` by for this agent: the one of the Agents page and of the first screen
/// (`agent-install-terminal-ID`, the id being the slug of the card's name).
pub fn install_probe_of(who: &str, command: Option<&str>) -> Option<String> {
    let name = ended::vendor_of(who, command)?.spec().display_name;
    Some(format!("agent-install-terminal-{}", crate::probe::slug(name, String::new)))
}

/// How wide, in points, a sentence of the band runs before it breaks to a second line.
const LINE_MEASURE: f32 = 560.0;

/// What the card of the field drew, which is not drawn while the band stands in its place: a script must not find it where it was.
const FIELD_PROBES: [&str; 4] = ["chat-field", "chat-input", "chat-ring", "chat-edge"];

impl States {
    /// The folder of this Thread when it is gone: the folder its agent said it works in, on this computer, that is no folder of the disk any more while the pane stands somewhere
    /// else. A pane whose folder is not there is started where the server is (`pty::spawn` leaves it out), so the agent that is asked for its session there stops at once with a
    /// code and a line that only the screen of the pane has, and the band told `stopped (exit code 2)` and no more (b2246). A pane whose place is not known says nothing: it may
    /// stand in the folder that is said, and a folder that a script names need not be one.
    pub(super) fn folder_gone(&self, cx: &App) -> Option<std::path::PathBuf> {
        if !self.local {
            return None;
        }
        let terminal = self.terminal.read(cx);
        // A program that ended before it said a word has said no folder: the one its pane was asked to start in is where the Thread was meant to work, and where that is no folder the pane
        // stood somewhere else and the program stopped at once (`asked_folder_gone`).
        if let Some(folder) = asked_folder_gone(terminal.asked_in.as_deref(), terminal.program_spoke()) {
            return Some(folder);
        }
        let folder = terminal.chat().and_then(ChatLog::folder)?;
        let elsewhere = terminal.cwd.as_ref().is_some_and(|shell| *shell != folder);
        (elsewhere && !folder.is_dir()).then_some(folder)
    }

    /// Whether a message typed in this Thread resumes it (b2415): the band stands (the program ended, or its start was given up on) and the folder it works in is there to go back
    /// to. The field then stands under the band and takes words, and the band's button, pressed with no message, is the other way on. Where the program is not installed, the
    /// Thread did not open, or its folder is gone, a message would only meet the same end again, and the band stands alone.
    pub(crate) fn resumes_on_message(&self, cx: &App) -> bool {
        let terminal = self.terminal.read(cx);
        if terminal.chat().is_some_and(did_not_open) {
            return false;
        }
        terminal.ended().is_some_and(|ended| ended.why != Why::NotInstalled) && self.folder_gone(cx).is_none()
    }

    /// The band that stands where the field was, when the Thread's program has ended: the line, and the way on. The window draws it in
    /// the field's place (`chat_ui`), as wide as the field is and no lower than `room` (the field at rest), with whatever is round the
    /// field staying round it, so that the list above does not move. Where a message resumes the Thread (`resumes_on_message`, b2415) the
    /// field stands under it instead, and the list gives way by the band.
    pub(crate) fn band(&mut self, room: f32, cx: &mut Context<Self>) -> Option<AnyElement> {
        // What a band that is gone drew is not there any more (the card and its controls: `chat-ended` and `chat-ended-...`).
        forget_named("chat-ended");
        let terminal = self.terminal.read(cx);
        // A Thread that never opened or whose program is not installed says so in one card of the room (`failed`): a band over the field
        // would say it a second time.
        if terminal.chat().is_some_and(did_not_open) {
            return None;
        }
        let ended = terminal.ended()?;
        if ended.why == Why::NotInstalled {
            return None;
        }
        FIELD_PROBES.iter().for_each(|name| forget_exact(name));
        let who = terminal.chat().map(|log| log.who.clone()).unwrap_or_default();
        let session = terminal.session().map(str::to_string);
        let command = terminal.chat_command().map(str::to_string);
        let details = terminal.chat().map(ended_details_in).unwrap_or_default();
        let Look { theme, red, dim, .. } = self.look;
        let said = terminal.chat().map(|log| super::failure_of(log).0).unwrap_or_default();
        let line = match self.folder_gone(cx).filter(|_| ended.why == Why::Stopped) {
            Some(folder) => folder_gone_line(&folder),
            // A start that the agent refused says what it said in plain words where a row knows it, and its own words are behind `Details`.
            None if ended.why == Why::Refused => refused_line(&who, &said),
            // A pane that could not be started says why in the words that the server gave it.
            None if ended.why == Why::NotStarted => not_started_line(&who, terminal.chat().and_then(not_started_in)),
            None => stopped_line(&who, &ended, &details),
        };
        // The person's own Stop of a fetch is no alarm: the dot is the quiet one.
        let alarming = ended.why != Why::NotReady(crate::adapters::Reason::Stopped) && (ended.code.is_some_and(|code| code != 0) || ended.why.is_a_start());
        let missing = command.as_deref().is_some_and(|command| terminal.screen_program_missing(&who, command));
        let mut buttons: Vec<AnyElement> = Vec::new();
        let mut ways = start_buttons(DeadEnd::Stopped, &who, &said, false, missing, false, self.local);
        old_program_way(&mut ways, ended.why, &who, command.as_deref(), self.local);
        if ended.why.is_a_start() {
            ways.push(DeadEndButton::CloseTab);
        }
        for button in ways {
            match button {
                DeadEndButton::ResumeThread => {
                    // A start that was given up on, or whose adapter could not be put on the computer, has nothing to resume: it is tried again (the same press, the same probe).
                    let label = if ended.why.is_a_start() { tr!(words::TRY_AGAIN) } else { tr!("Resume Thread") };
                    buttons.push(self.button_of(Tone::Sunken, "chat-ended-resume", label, Way::Resume(session.clone()), cx));
                }
                DeadEndButton::OpenInTerminal => {
                    buttons.push(self.button_of(Tone::Sunken, "chat-ended-terminal", tr!(words::OPEN_IN_TERMINAL), Way::Terminal, cx));
                }
                DeadEndButton::OpenAgents => {
                    buttons.push(self.button_of(Tone::Sunken, "chat-ended-open-agents", tr!(words::OPEN_AGENTS), Way::OpenAgents, cx));
                }
                DeadEndButton::CloseTab => {
                    buttons.push(self.button_of(Tone::Sunken, "chat-ended-close", tr!(crate::row_verbs::CLOSE_TAB), Way::CloseTab, cx));
                }
                DeadEndButton::TryAgain
                | DeadEndButton::ShowInstall
                | DeadEndButton::ContinueInCopy
                | DeadEndButton::InstallInTerminal
                | DeadEndButton::NewThread => {}
            }
        }
        // A program of the person's own that is too old for the Thread (`Reason::OldProgram`) has the agent's own line to update it, typed into a new tab and not run, and it is the first
        // way, for it is what a person is to do before `Try again` can succeed: Cursio never updates a program of theirs.
        if ended.why == Why::NotReady(crate::adapters::Reason::OldProgram)
            && self.local
            && let Some(line) = update_line_for(&who, command.as_deref())
        {
            buttons.insert(0, self.button_of(Tone::Sunken, "chat-ended-update", tr!("Update in Terminal"), Way::TypeInstall(line.to_string()), cx));
        }
        // A program whose launcher found no Node.js (`stopped_line` says so) has the line that puts it there, where Homebrew is, typed into a new tab and not run: it is the first way, for neither
        // `Resume Thread` nor the agent's own screen can pass before Node.js is there.
        if let Some(line) = node_way(&ended, &details, self.local) {
            buttons.insert(0, self.button_of(Tone::Sunken, "chat-ended-install-node", tr!("Install Node.js in a terminal"), Way::TypeInstall(line.to_string()), cx));
        } else if node_page_way(&ended, &details, self.local) {
            // Where there is no Homebrew to type the line of, the one step is the official page, as the card of a Thread whose `npx` is gone has it.
            buttons.insert(0, self.button_of(Tone::Sunken, "chat-ended-open-node", tr!("Open nodejs.org"), Way::OpenNodePage, cx));
        }
        let toggle = (!details.is_empty()).then(|| {
            named(
                div()
                    .id("chat-ended-fold")
                    .cursor_pointer()
                    .text_size(px(META))
                    .text_color(dim)
                    .lit_shaped(&theme, Lit::Link)
                    .child(details_trigger(self.open, theme.text_faint))
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                        this.open = !this.open;
                        cx.notify();
                    })),
                || "chat-ended-details".to_string(),
            )
            .into_any_element()
        });
        buttons.extend(toggle);
        // Under the words that `Details` opened, the quiet word that copies them: the line of the band and the program's words go on the clipboard in one press, to send on (the card of a start that did not
        // open has the same word, beside its `Details`). It is not in the row of the buttons, where a fourth word would push the band to a second row in a pane that has room for three.
        let shown = (self.open && !details.is_empty()).then(|| {
            let copied = details_to_copy(&line, &details);
            let copy = named(
                div()
                    .id("chat-ended-copy")
                    .cursor_pointer()
                    .text_size(px(META))
                    .text_color(dim)
                    .lit_shaped(&theme, Lit::Link)
                    .child(SharedString::from(self.copy_word()))
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.copy_details(copied.clone(), cx))),
                || "chat-ended-copy-details".to_string(),
            );
            let words = named(
                div()
                    .w_full()
                    .p(px(S2))
                    .shaped(Form::Chip)
                    .tone(&theme, Tone::Sunken)
                    // What the program said, as it said it, in one text that a drag selects: the same as the card's own Details.
                    .child(crate::controls::said_words(&details.join("\n"), self.mono.clone(), META - 0.5, 16.0, dim)),
                || "chat-ended-detail-lines".to_string(),
            );
            // Beside it, where the failure is a connection that does not work, the word that opens the help for it (`connection_help`).
            let help = crate::connection_help::trouble::from_ended(ended.why).map(|_| self.help_link("chat-ended-help", cx));
            div().w_full().flex().flex_col().items_start().gap(px(S2)).child(words).child(div().flex().items_center().gap(px(S3)).child(copy).children(help))
        });
        // Only S2 above and below, and less where the row that the field is at rest is lower than the buttons and S2 on both sides make (the one row is 40 and the buttons 28, so 6). Where
        // the line and the buttons stand in one row (a pane of about 540 points and more) the band is as high as the row that the field is at rest, and the list above does not move; where
        // the buttons wrap under the line the two rows take more than the 40 of the row, and the list above gives way once by what the second row takes (`window_tests/field_edges.rs` says
        // the numbers).
        let across = ((room - BUTTON) / 2.0).clamp(0.0, S2);
        let card = div()
            .id("chat-ended-card")
            .track_focus(&self.focus)
            .w_full()
            .min_w_0()
            .min_h(px(room))
            .px(px(S4))
            .py(px(across))
            .flex()
            .flex_wrap()
            .items_center()
            .content_center()
            .gap_x(px(S3))
            .gap_y(px(S2))
            .shaped(Form::Panel)
            // The fill and the line that the field has, where the field was: the band is a card of the Thread like the others.
            .pocket(&theme, false)
            .child(
                named(
                    div()
                        // The line takes the width that its words ask for (`flex: 1 1 auto`), so that the buttons stay beside it only where the whole sentence fits in one row with them and go under it
                        // where it would be squeezed into four short lines (a start that failed has three buttons and `Details`, and a sentence of a hundred letters).
                        .flex_auto()
                        .min_w(px(160.0))
                        .flex()
                        .items_start()
                        .gap(px(S2))
                        .text_size(px(ROW))
                        .font_weight(crate::theme::medium())
                        .text_color(theme.text)
                        .child(super::reason_dot(if alarming { red } else { theme.text_faint }))
                        // A sentence runs about 75 letters before it breaks, and its last two words stay together, so that a sentence of two lines does not leave one word alone on the second
                        // (`Codex could not be downloaded: ... then try` and `again` under it, in a band as wide as the field).
                        .child(div().min_w_0().max_w(px(LINE_MEASURE)).child(SharedString::from(keep_last_two(&line)))),
                    || "chat-ended-line".to_string(),
                ),
            )
            .child(div().max_w_full().flex().flex_wrap().items_center().gap(px(S2)).children(buttons))
            .children(shown);
        Some(named(card, || "chat-ended".to_string()).into_any_element())
    }
}
