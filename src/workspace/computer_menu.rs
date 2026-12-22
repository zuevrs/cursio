//! The menu of a computer's heading in the list of the tabs (his A1065a, `b3339`): a right press on the name of a computer that is not this Mac opens it. Rex's host header offers
//! five things, and each has its place here by what the app can do: try to reach the computer again (the words and the state are the chip's own: `Reconnect now` while it is picked
//! up again, `Try again` for one that waits for a person or could not be reached, `Retry now` for a link that is up and does not answer), log in by hand where ssh can ask (the line of
//! the Computers page's `Set up in a Terminal tab`, typed in a Terminal tab of this Mac), its line in the Settings, Disconnect (the entry stays, `computers_disconnected`, b4147) and Remove. While ssh waits for an answer (`ssh_ask`: the card of its
//! question may have been put away) the menu has a row that brings the card back, after the try again. A row that has nothing to do in the state of the
//! computer is not drawn: a computer that answers has no try again, one that is being reached has none either (the try is on), and the ssh line is offered only where ssh has to ask a
//! person something (`Needs::asks_by_hand`: a login, a host key that was never trusted). This Mac's own heading has no menu: it is not a computer to reach, edit or remove.

use super::sidebar::says;
use super::*;
use crate::machines::Status;
use crate::remote::Needs;
use gpui_kit::{AnyElement, relative};

/// How wide the menu is when it carries the reason that a computer in trouble is in (`why_block`): fixed, so that a reason that is long wraps and does not widen the menu.
const WHY_WIDTH: f32 = 264.0;
/// How wide what is in a row of it is: the menu pads its rows by 4 points and a row pads what is in it by 8 points, each side.
const WHY_INNER: f32 = WHY_WIDTH - 24.0;
/// The most lines of the reason that the menu shows: the advice of a refused login runs to six at its width, ten with what a Windows computer adds, and nothing is cut before that. What is cut ends in an
/// ellipsis, so that a line is never just clipped.
const WHY_LINES: usize = 10;
/// How far over the point that was pressed on a heading the popover's lower edge stands when it opens over the heading (`rises`): the mirror of `sidebar::WHY_BELOW`, so that the heading stays in view
/// under it as it does above it.
const WHY_ABOVE: f32 = 14.0;
/// What the size of the popover is made of, in points (measured from the drawn menu): a line of the reason (11.5 points at 1.4, a little over 16), a row, and the rest (the title, the paddings and the two rules).
const WHY_LINE_HEIGHT: f32 = 16.0;
const WHY_ROW_HEIGHT: f32 = 32.0;
const WHY_REST: f32 = 56.0;
/// How many letters of the reason a line of the menu holds, a few fewer than it does, so that the guess of the height is rather over than under.
const WHY_LINE_CHARS: usize = 38;

/// How tall the popover will be for this reason and this many rows. The menu is laid out only after it has been put somewhere, so which side of its heading it opens on is decided from this guess.
pub(super) fn popover_height(body: &str, rows: usize) -> f32 {
    let lines = body.chars().count().div_ceil(WHY_LINE_CHARS).min(WHY_LINES);
    WHY_LINE_HEIGHT * lines as f32 + WHY_ROW_HEIGHT * rows as f32 + WHY_REST
}

/// Whether the popover opens over its heading and not under it: `opens_at` is the line it would hang from under the heading (`sidebar::under_heading`), `window_height` the window's, `height` its guessed
/// height. It goes over only where what lies under is too little for it and what lies over is more, so that a window too short on both sides has it where there is more room.
pub(super) fn rises(opens_at: f32, window_height: f32, height: f32) -> bool {
    let below = window_height - opens_at;
    let above = opens_at - super::sidebar::WHY_BELOW - WHY_ABOVE;
    below < height && above > below
}

/// What the popover says above the rows of a computer that is in trouble: the words of its heading in their ink, and the reason under them (`sidebar::says`).
#[derive(Clone, Debug, PartialEq)]
pub(super) struct ComputerWhy {
    pub(super) title: String,
    pub(super) ink: says::Ink,
    pub(super) body: String,
}

/// The top of the popover: the title in the ink of how bad it is, and the reason, quiet, under it. It is no row to press, so the menu draws it disabled.
fn why_block(why: &ComputerWhy, theme: Theme) -> AnyElement {
    let title = probe::named(
        div().text_size(px(12.5)).font_weight(crate::theme::medium()).text_color(why.ink.of(&theme)).child(SharedString::from(why.title.clone())),
        || "computer-menu-why-title".to_string(),
    );
    let body = (!why.body.is_empty()).then(|| {
        probe::named(
            div().text_size(px(11.5)).line_height(relative(1.4)).text_color(theme.text_dim).line_clamp(WHY_LINES).text_ellipsis().child(SharedString::from(why.body.clone())),
            || "computer-menu-why-body".to_string(),
        )
    });
    probe::named(
        div().w(px(WHY_INNER)).py(px(controls::XS)).flex().flex_col().gap(px(controls::XS)).child(title).children(body),
        || "computer-menu-why".to_string(),
    )
    .into_any_element()
}

/// A row of the menu, in the order the menu has them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ComputerRow {
    /// Try to reach the computer now: its chip's own button where the chip has one, and the try again of one that could not be reached.
    Again,
    /// Log in to it once where ssh can ask what it needs: the line is typed into a new Terminal tab of this Mac and the Return is the person's.
    SetUp,
    /// Its line in the Computers page of Settings, open.
    Edit,
    /// Let it go and take it off the list: what runs there carries on.
    Remove,
    /// Answer what ssh asks while the computer is reached: the card of the question, which was put away, comes back (`ssh_ask`).
    Answer,
    /// Let it go and keep its entry: the list of the tabs has it under `Disconnected` with a `Connect`, and what runs there carries on (`computers_disconnected`, b4147).
    Disconnect,
}

impl ComputerRow {
    /// What the row says. The words of the first row are the chip's, for how the computer stands.
    pub(super) fn words(self, status: Status) -> &'static str {
        match self {
            ComputerRow::Again => match status {
                Status::Reconnecting(_) => tr!("Reconnect now"),
                Status::Ready => tr!("Retry now"),
                _ => tr!("Try again"),
            },
            ComputerRow::SetUp => tr!("Set up in a Terminal tab"),
            ComputerRow::Edit => tr!("Edit in Settings"),
            ComputerRow::Remove => tr!("Remove"),
            ComputerRow::Answer => tr!("Answer what ssh asks"),
            ComputerRow::Disconnect => tr!("Disconnect"),
        }
    }

    fn icon(self) -> &'static str {
        match self {
            ComputerRow::Again => assets::RELOAD,
            ComputerRow::SetUp => assets::TERMINAL,
            ComputerRow::Edit => assets::SETTINGS,
            ComputerRow::Remove => assets::TRASH,
            ComputerRow::Answer => assets::CHAT,
            ComputerRow::Disconnect => assets::PLUG,
        }
    }

    /// The name that a script presses the row by.
    pub(super) fn probe_name(self) -> &'static str {
        match self {
            ComputerRow::Again => "computer-menu-again",
            ComputerRow::SetUp => "computer-menu-set-up",
            ComputerRow::Edit => "computer-menu-edit",
            ComputerRow::Remove => "computer-menu-remove",
            ComputerRow::Answer => "computer-menu-answer",
            ComputerRow::Disconnect => "computer-menu-disconnect",
        }
    }
}

/// The need that the words on the chip of a computer that waits for a person came from (`Condition::Stuck` says `Needs::short`).
pub(super) fn needs_of_short(short: &str) -> Option<Needs> {
    Needs::of_short(short)
}

/// Whether what is wrong with the computer is something that ssh asks a person (a login, a host key never trusted), so that typing its line in a Terminal tab mends it.
/// A link that waits for a person says why in the words of its chip; one that could not be reached the first time says nothing of why (`Status::Failed`), and the shell
/// told the model (`Machines::is_by_hand`).
pub(super) fn asks_by_hand(status: Status, failed_by_hand: bool) -> bool {
    match status {
        Status::Stuck(short) => needs_of_short(short).is_some_and(Needs::asks_by_hand),
        Status::Failed => failed_by_hand,
        _ => false,
    }
}

/// The rows of the menu of a computer that stands so (`quiet`: its link is up and has not answered for a few seconds), and whether ssh has to ask a person something (`asks`, and
/// the line to type exists).
pub(super) fn computer_rows(status: Status, quiet: bool, asks: bool) -> Vec<ComputerRow> {
    let again = match status {
        Status::Reconnecting(_) | Status::Stuck(_) | Status::Failed => true,
        Status::Ready => quiet,
        // The try is on.
        Status::Connecting => false,
    };
    let set_up = asks && matches!(status, Status::Stuck(_) | Status::Failed);
    // A computer of the list is held, so it takes `Disconnect` in every state of its link: the table of `machines::presence` says which verbs a state takes.
    let disconnect = crate::machines::presence::Presence::of(Some(status), false).can(crate::machines::presence::Verb::Disconnect);
    [again.then_some(ComputerRow::Again), set_up.then_some(ComputerRow::SetUp), Some(ComputerRow::Edit), disconnect.then_some(ComputerRow::Disconnect), Some(ComputerRow::Remove)]
        .into_iter()
        .flatten()
        .collect()
}

/// The rows of `computer_rows` with the one that answers ssh in them when ssh is waiting (`asking`): after the try again, before everything else, since what waits is what is
/// asked for first.
pub(super) fn with_answer(mut rows: Vec<ComputerRow>, asking: bool) -> Vec<ComputerRow> {
    if asking {
        let at = rows.iter().position(|row| *row == ComputerRow::Again).map_or(0, |again| again + 1);
        rows.insert(at, ComputerRow::Answer);
    }
    rows
}

impl Workspace {
    /// Whether the file has an entry for the computer called `name` that a line can be typed for (`remote::setup_line`): the place that ssh would read as an option, or one that has a space in it, has none.
    pub(super) fn has_setup_line(&self, name: &str) -> bool {
        self.config.machines.iter().find(|spec| spec.name == name).and_then(crate::remote::setup_line).is_some()
    }

    /// The rows that the menu of the computer at `ix` has now, or none for This Mac and a place that is no computer.
    pub(super) fn computer_menu_rows(&self, ix: usize, cx: &gpui_kit::App) -> Vec<ComputerRow> {
        let machines = self.machines.read(cx);
        let Some(chip) = machines.chips.get(ix).filter(|chip| chip.is_remote()) else { return Vec::new() };
        let name = chip.name.as_ref();
        let has_line = self.has_setup_line(name);
        let asks = has_line && asks_by_hand(chip.status, machines.is_by_hand(name));
        with_answer(computer_rows(chip.status, machines.is_quiet(name), asks), machines.is_asking(name))
    }

    /// What the popover of the computer at `ix` says above its rows: what the heading says and why (`sidebar::says`), or none for a computer that is well, one that is only being reached and This Mac.
    pub(super) fn computer_why(&self, ix: usize, cx: &gpui_kit::App) -> Option<ComputerWhy> {
        let machines = self.machines.read(cx);
        let chip = machines.chips.get(ix).filter(|chip| chip.is_remote())?;
        let name = chip.name.as_ref();
        let (quiet, told) = (machines.is_quiet(name), machines.told_of(name));
        let says = says::says(true, chip.status, quiet, told.as_deref()).filter(|says| says.explains)?;
        // The link itself knows how long it has been broken and carries the advice of a need that no waiting mends.
        let link = crate::session::links_now().into_iter().find(|row| row.computer.as_deref() == Some(name));
        let said = link.as_ref().and_then(|row| match &row.condition {
            crate::session::Condition::Stuck { said, .. } => Some(said.as_str()),
            _ => None,
        });
        let body = says::reason_of(chip.status, quiet, told.as_deref(), said, link.as_ref().map(|row| row.held));
        let title = match chip.status {
            Status::Reconnecting(tries) => tr_f!("Reconnecting (try {tries})", tries = tries),
            _ => says.words,
        };
        Some(ComputerWhy { title, ink: says.ink, body })
    }

    /// Opens the menu of the computer at `ix` where it was asked for (a right press on its heading, or a press on its sign or its words where it is in trouble).
    pub(super) fn open_computer_menu(&mut self, ix: usize, at: gpui_kit::Point<gpui_kit::Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        let rows = self.computer_menu_rows(ix, cx);
        let Some(status) = self.machines.read(cx).chips.get(ix).map(|chip| chip.status) else { return };
        if rows.is_empty() {
            return;
        }
        let why = self.computer_why(ix, cx);
        let height = why.as_ref().map(|why| popover_height(&why.body, rows.len()));
        let (theme, this) = (self.theme, cx.entity().downgrade());
        let popup = crate::controls::build_menu(window, cx, None, move |mut menu, _, _| {
            menu = if why.is_some() { menu.min_w(px(WHY_WIDTH)).max_w(px(WHY_WIDTH)) } else { menu.min_w(px(236.0)) };
            if let Some(why) = why.clone() {
                menu = menu.item(crate::controls::menu_item(move |_, _| why_block(&why, theme)).disabled(true)).separator();
            }
            for row in rows {
                if row == ComputerRow::Remove {
                    menu = menu.separator();
                }
                let line_this = this.clone();
                menu = menu.item(
                    crate::controls::menu_item(move |_, _| {
                        let look = controls::MenuLook { icon: Some(row.icon()), destructive: row == ComputerRow::Remove, ..Default::default() };
                        probe::named(controls::menu_line(row.words(status), look, true, theme), move || row.probe_name().to_string())
                    })
                    .on_click(move |_, window, cx| {
                        line_this.update(cx, |this, cx| this.computer_menu_do(ix, row, window, cx)).ok();
                    }),
                );
            }
            menu
        });
        self.show_tab_menu("computer-menu", None, at, popup, window, cx);
        // A heading low in a window that has no room for the popover under it would have the window's edge push it up over the heading it explains: it opens over the heading instead, its lower edge there.
        if height.is_some_and(|height| rises(f32::from(at.y), f32::from(window.viewport_size().height), height))
            && let Some(menu) = self.sidebar.menu.as_mut()
        {
            menu.at = (f32::from(at.x), f32::from(at.y) - super::sidebar::WHY_BELOW - WHY_ABOVE);
            menu.rises = Some(gpui_kit::Anchor::BottomLeft);
        }
    }

    /// `Disconnect` of the menu of a computer and of the palette (b4147): the list of the disconnected with the name on it is asked of the shell, which writes the file and lets the computer go as
    /// removing it does (what runs there carries on). Its entry stays, and the list of the tabs has it under `Disconnected` with a `Connect`.
    pub(super) fn disconnect_computer(&mut self, name: &str, cx: &mut Context<Self>) {
        let told = tr_f!("Disconnected {name}: what runs there carries on", name = name);
        cx.emit(WorkspaceEvent::Setting(Pick::ComputersDisconnected(crate::machines::presence::list_after(&self.config.computers_disconnected, name, crate::machines::presence::Verb::Disconnect))));
        self.say_here(told, false, cx);
    }

    /// A row of the menu of the computer at `ix` was picked: the menu goes and the row is done. Each row is a thing that the window already knows how to ask for: the chip's try
    /// again, the typed line of the Computers page, its line opened in the Settings, and the forgetting that the page's own button does.
    pub(super) fn computer_menu_do(&mut self, ix: usize, row: ComputerRow, window: &mut Window, cx: &mut Context<Self>) {
        self.sidebar.menu = None;
        self.focus_current(window, cx);
        let Some(name) = self.machines.read(cx).chips.get(ix).filter(|chip| chip.is_remote()).map(|chip| chip.name.to_string()) else {
            cx.notify();
            return;
        };
        match row {
            ComputerRow::Again => self.machines.update(cx, |machines, cx| machines.reconnect(ix, cx)),
            ComputerRow::SetUp => self.machines.update(cx, |machines, cx| machines.set_up(ix, cx)),
            ComputerRow::Answer => self.machines.update(cx, |machines, cx| machines.answer(ix, cx)),
            ComputerRow::Edit => cx.emit(WorkspaceEvent::ComputerDo(name, crate::settings_ui::Computing::Show)),
            ComputerRow::Disconnect => self.disconnect_computer(&name, cx),
            ComputerRow::Remove => self.forget_computer(&name, cx),
        }
        cx.notify();
    }

    /// `Remove` of the menu of a computer and of the palette (b5107): the computer is taken off the list of the file, and a connection that is open is ended, what runs there carries on. The file is written
    /// first and the connection ended after: when this window is the computer's own, ending the connection takes the window's subscription with it, and what it said after that would not be heard.
    pub(super) fn forget_computer(&mut self, name: &str, cx: &mut Context<Self>) {
        let told = tr_f!("Removed {name}: what runs there carries on", name = name);
        cx.emit(WorkspaceEvent::Setting(Pick::ForgetMachine(name.to_string())));
        let open = self.machines.read(cx).chips.iter().position(|chip| chip.is_remote() && chip.name.as_ref() == name);
        if let Some(ix) = open {
            self.machines.update(cx, |machines, cx| machines.close(ix, cx));
        }
        self.say_here(told, false, cx);
    }
}
