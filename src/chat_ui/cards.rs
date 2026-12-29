use super::narrow::Class;
use super::*;
use crate::acp::computer_load::is_busy;
use crate::vendors::own_files::{is_agents_own, is_agents_own_by_words};
use gpui_kit::RenderOnce;
use crate::design::{Form, Lit, Shaped};

#[inline(never)]
fn truncated_notice(words: SharedString, ink: gpui_kit::Hsla) -> AnyElement {
    div().min_w_0().truncate().text_color(ink).child(words).into_any_element()
}

/// What the conversation shows before anything is said: who it is with (its face, its name, the folder it works in), and the two
/// things that are worth knowing about the field.
pub(super) fn greeting(who: &str, cwd: &str, (commands, files): (bool, bool), theme: Theme) -> AnyElement {
    let dim = dim(theme);
    let name = if who.is_empty() { tr!("The agent").to_string() } else { who.to_string() };
    let face = match crate::mark::auto_logo(who) {
        Some(logo) => widgets::Face::Logo(logo),
        None => widgets::Face::Initials(crate::rail::monogram(who)),
    };
    let home = crate::os_paths::home_var().map(|home| home.to_string_lossy().into_owned()).filter(|home| !home.is_empty());
    let folder = match home {
        Some(home) if cwd == home => "~".to_string(),
        Some(home) if cwd.strip_prefix(&home).is_some_and(|rest| rest.starts_with(crate::os_paths::separators())) => format!("~{}", crate::os_paths::with_slashes(&cwd[home.len()..])),
        _ => cwd.to_string(),
    };
    let reach = match (commands, files) {
        (true, true) => Some(tr!("/ for commands, @ for files")),
        (true, false) => Some(tr!("/ for commands")),
        (false, true) => Some(tr!("@ for files")),
        (false, false) => None,
    };
    div()
        .absolute()
        .inset_0()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(px(S2))
        .px(px(S5))
        .child(widgets::disc(36.0, crate::mark::auto_rgb(who), face, None, theme))
        .child(div().text_size(px(16.0)).font_weight(crate::theme::medium()).text_color(theme.text).child(SharedString::from(name)))
        .when(!folder.is_empty(), |this| {
            this.child(div().max_w_full().truncate().text_size(px(META)).text_color(dim).child(SharedString::from(folder)))
        })
        .child(
            div()
                .mt(px(S2))
                .flex()
                .flex_col()
                .items_center()
                .gap(px(S1))
                .text_size(px(META))
                .text_color(dim)
                .child(tr!("Write below."))
                .children(reach),
        )
        .into_any_element()
}

/// A value that is cut where it is long, with an ellipsis, for a chip: between whole clusters, never inside a family of emoji or a letter
/// with its accents (`graphemes::head`).
pub(super) fn short(value: &str, most: usize) -> String {
    if value.chars().count() > most {
        let mut cut = crate::graphemes::head(value, most.saturating_sub(1)).to_string();
        cut.push('\u{2026}');
        cut
    } else {
        value.to_string()
    }
}

/// What stands under the field while the agent is starting and nothing is said yet (the field is already in the middle of the pane, so
/// that it does not jump when the agent is up): that it is on its way up, in one quiet line, which counts its seconds once the start is a long one
/// (`starting_words_at`: `Starting omp… 14s`). When the agent has said nothing for `silent_after` (what its card calls a typical start), one more quiet
/// line stands under that one with what is known of why (`silent_words`); the spinner stays, and the line goes with the first word of the agent, as the
/// first line does. It is not a state of the Thread: nothing in it gives up on the agent.
#[allow(clippy::too_many_arguments)]
pub(super) fn starting_view(
    who: &str,
    command: Option<&str>,
    local: bool,
    theme: Theme,
    preparing: Option<u32>,
    bad: Option<&'static str>,
    so_far: SoFar,
    printed: Option<String>,
    stop: Option<OnStopWaiting>,
    screen: Option<OnStopWaiting>,
) -> AnyElement {
    Starting {
        who: who.to_string(),
        command: command.map(str::to_string),
        local,
        theme,
        preparing,
        bad,
        already: so_far.already,
        slow_shell: so_far.slow_shell,
        awaiting: so_far.awaiting,
        up: so_far.up,
        goes_back: so_far.goes_back,
        beat: so_far.beat,
        printed,
        stop,
        screen,
    }
    .into_any_element()
}

/// What a press of `Stop waiting` runs. Shared, because the line is built again on every frame and the press has to outlive each build.
pub(super) type OnStopWaiting = std::rc::Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// How long a start has gone on when its line offers `Stop waiting`: the first start of most agents ends well inside it, and one that is still going on is one the person may want to be
/// done with, whatever its card says a typical start is (the engine gives up on its own at 30 s, and for the agents whose first start is long at two minutes). It is the door of the page of a
/// session that opens too (`wait_ladder::DOOR_AT`): one start has one clock.
pub(super) const STOP_WAITING_FROM: Duration = crate::wait_ladder::DOOR_AT;

/// Whether the line of a start that has gone on for `waited` offers `Stop waiting`: from `STOP_WAITING_FROM`, where no fetch card has its own Stop (`preparing`) and the program that the press is told to is up (`up`,
/// `Terminal::program_is_up`: known by its own first word as well as by the notes of this computer, so that a Computer far away has the door too). A start that waits for the shell has none, and a press would be typed into it.
pub(super) fn offers_stop_waiting(waited: Duration, preparing: bool, up: bool) -> bool {
    waited >= STOP_WAITING_FROM && !preparing && up
}

/// Whether the line of a start that has gone on for `waited` offers `Open in Terminal` beside `Stop waiting`, from the same second (`STOP_WAITING_FROM`, which is where the ladder gives a start its ways,
/// `Wait::Starting`): where no fetch card has its own Stop and where the agent has a screen of its own where it runs (`has_screen`). It does not wait for the program to be up: a shell that is slow to
/// start, which keeps the program from being up, is the very thing that the screen of the Thread shows, and the line names that Terminal as the place to look (`silent_words_for`), so the way there
/// stands beside the words.
pub(super) fn offers_terminal(waited: Duration, preparing: bool, has_screen: bool) -> bool {
    waited >= STOP_WAITING_FROM && !preparing && has_screen
}

/// What the start has gone through before this frame: how long it has gone on (`Terminal::start_age`) and whether the shell that starts the agent was slow
/// (`Terminal::slow_shell`), which the line under `Starting` says (`SLOW_SHELL`).
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct SoFar {
    pub(super) already: Duration,
    pub(super) slow_shell: bool,
    /// What the start waits for now, by the notes of the pane (`Terminal::awaiting`): none where they are not on this computer.
    pub(super) awaiting: Option<crate::switch_timeline::Awaiting>,
    /// The program that a press is told to is up (`Terminal::program_is_up`).
    pub(super) up: bool,
    /// The Thread goes back to a session (`Terminal::thread_goes_back_to`): what it waits for at the session is to open that one and not to begin one.
    pub(super) goes_back: bool,
    /// The beat of the Thread draws the view each second while this wait goes on (`ChatView::beat_draws_the_wait`), which is each change of a count of seconds: the line asks for no look of its own then, as one
    /// look in a second is enough, and two of them were two frames of the window in each second for as long as the start lasted.
    pub(super) beat: bool,
}

/// What is known of the version of the program that a Thread's agent starts, for the line of a silent start (`known_bad`, A3): not asked yet,
/// being asked (off the thread that draws), or told. It starts again with each start of the agent.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum SilentBad {
    #[default]
    Unasked,
    Looking,
    Told(Option<&'static str>),
}

impl SilentBad {
    /// The words of the row that covers the version, once they are known.
    pub(super) fn words(self) -> Option<&'static str> {
        match self {
            SilentBad::Told(words) => words,
            SilentBad::Unasked | SilentBad::Looking => None,
        }
    }

    /// The state once the look at the program's version came back with `words`: told, when the start that asked is still the one that waits for the answer. A start that is over
    /// has put it back to `Unasked` (`render`), and an answer that comes after that is of a start that is gone: the next start asks for itself.
    pub(super) fn answered(self, words: Option<&'static str>) -> SilentBad {
        match self {
            SilentBad::Looking => SilentBad::Told(words),
            other => other,
        }
    }
}

impl ChatView {
    /// Asks, once for each start of the agent and off the thread that draws, whether its program is in a window of versions that its card knows not
    /// to work (`VendorSpec::known_bad`), so that the line of a silent start can say so (`silent_words_for`). Only an agent whose card has a row is
    /// asked, which is pi's alone today: no other program is started for this. What the program said is kept for the file it was
    /// (`catalogue::known_bad_in`), so it is nearly always a look at a file and long done when the wait for the line is over.
    pub(super) fn look_for_known_bad(&mut self, cx: &mut Context<Self>) {
        if self.silent_bad != SilentBad::Unasked {
            return;
        }
        // The file of versions that are known not to work is looked at when it is due, off this thread (`known_bad_file`).
        crate::known_bad_file::refresh_soon();
        let card = {
            let terminal = self.terminal.read(cx);
            let Some(log) = terminal.chat() else { return };
            let program: Vec<String> =
                terminal.chat_command().and_then(crate::agents::acp_command_of).map(|own| own.split_whitespace().map(str::to_string).collect()).unwrap_or_default();
            crate::vendors::acp_vendor(&program, &log.who, false).filter(|card| crate::catalogue::has_known_bad(card))
        };
        let Some(card) = card else {
            self.silent_bad = SilentBad::Told(None);
            return;
        };
        self.silent_bad = SilentBad::Looking;
        cx.spawn(async move |this, cx| {
            let words = cx.background_executor().spawn(async move { crate::catalogue::known_bad_in(card) }).await;
            let _ = this.update(cx, |this, cx| {
                this.silent_bad = this.silent_bad.answered(words);
                cx.notify();
            });
        })
        .detach();
    }
}

/// What stands under the field of a Thread that has no agent (`ChatLog::agentless`): the one step, as a chip (`empty_steps`, `ThreadNoAgent`), for nothing is starting and a line that only
/// names where to go is a line that cannot be pressed. The field already says that none was found (`shut_field_words`), so nothing here says it again. The chip does what the last line of the
/// list of a Thread's agents does (`agent_list::ADD_AGENT`: the Agents page of Settings, where the whole catalogue is).
pub(super) fn agentless_view(theme: Theme, cx: &mut Context<ChatView>) -> AnyElement {
    let pair = crate::empty_steps::pair(crate::empty_steps::Empty::ThreadNoAgent);
    let place = crate::controls::next_step(crate::controls::Room::Panel, "", &theme).flush().on(Tone::Ground).named(pair.place);
    // Where the table has no step for the place, it stands with no chip: a missing way on is a smaller fault than a Thread that ends.
    let Some(step) = pair.step else { return place.into_any_element() };
    place
        .action(
            step.name,
            crate::i18n::text(step.label),
            step.icon,
            pair.keys(),
            cx.listener(|_, _: &ClickEvent, _, cx| cx.emit(ChatEvent::PickAgent { id: super::agent_list::ADD_AGENT.to_string(), alt: false })),
        )
        .into_any_element()
}

/// The words of the line that says the agent is starting, wherever a Thread draws it: the empty room under a field that stands in the middle
/// (`Starting`), and the pill over a field that stands at the foot (`ChatView::edge`, b50). One place for them, so that the line is the same.
#[cfg(test)]
pub(super) fn starting_words(who: &str) -> String {
    starting_words_for(who, None)
}

/// The same line with what the start is waiting for named (fix105, `w8`): while the agent's adapter is put on this computer for the first
/// time (`Event::Preparing`) it says so (`adapters::preparing_line`, which the card of a switch uses too), with the time that has gone by
/// once it is worth telling, and no longer than that; any other wait is `Starting`.
pub(super) fn starting_words_for(who: &str, preparing: Option<u32>) -> String {
    match preparing {
        Some(secs) => crate::adapters::preparing_line(who, secs),
        None if who.is_empty() => tr!("Starting the agent\u{2026}").to_string(),
        None => tr_f!("Starting {who}\u{2026}", who = who),
    }
}

/// What the line of a start says over the Thread's own old words, which a Thread that comes back from the agent's screen shows while the agent loads the session (`ChatLog::preview_is_old`,
/// fix471): the rows were left before the person went to the screen, and what the person did there is what the agent is reading now.
pub(super) fn screen_words_for(who: &str) -> String {
    let who = if who.is_empty() { tr!("the agent") } else { who };
    tr_f!("Reading what {who} did on its screen", who = who)
}

/// From how long into a start the line counts its seconds (fix209): before it a start is only a start, and a counter that reads `2s` is noise. The line itself
/// comes at `live_line::START_AFTER`, the same six seconds (fix478, his A998d), and its count is of the start and not of its own first frame, so it is drawn with its
/// count from the first frame it has: `Starting omp… 6s`. The value did not change; the two meet. The page of a session that opens counts from the same second (`wait_ladder::COUNT_AT`).
pub(super) const COUNT_FROM: Duration = crate::wait_ladder::COUNT_AT;

/// From how long into the start the count begins, and the line comes with it, for an agent whose card says that its FIRST start is long (`long_start_card`: dsh and Hermes Agent, whose launchers take about
/// a minute): the first second, so that a person who waits a minute is shown from the beginning that the seconds are being counted and the start is not stuck. Every other card keeps its six quiet
/// seconds (his A998d: a start that is no longer than the starts of his own window says nothing at all). Before this a long start was as quiet as any other for six seconds.
pub(super) const LONG_COUNT_FROM: Duration = Duration::from_secs(1);

/// Whether the card names a first start that is long as the agent's usual one: `initialize_within_secs` (the wait that a slow start is given) and a `typical_start_secs` that is longer than the common one. The second half
/// is what keeps a card that says only that a start MAY be slow from the line and the words of a long start. Antigravity's is that card: its start answers in 1 to 4 s on a quiet computer, so a line from the first second would
/// come and go at the third (his A998d), and the words `The first start takes about a minute` would say what no recorded start of it did; dsh and Hermes Agent do take about a minute.
pub(super) fn names_a_long_start(card: &crate::vendors::VendorSpec) -> bool {
    card.initialize_within_secs.is_some() && card.typical_start_secs > crate::vendors::DEFAULT_TYPICAL_START_SECS
}

/// When the count of a start begins, and its line comes, for the agent of this card: `LONG_COUNT_FROM` where the card names a long first start (`names_a_long_start`), else `COUNT_FROM`.
/// An agent that has no card is a start like any other.
pub(super) fn count_from_of(card: Option<&crate::vendors::VendorSpec>) -> Duration {
    if card.is_some_and(names_a_long_start) { LONG_COUNT_FROM } else { COUNT_FROM }
}

/// `count_from_of` for the agent that a Thread names (`who`, and `command` where it has not said who it is), found as `long_start_card` finds it. The page of a session that opens asks it too, so
/// that the one wait has one clock whether it is a new Thread's start or the open of a session.
pub(crate) fn count_from_for(who: &str, command: Option<&str>) -> Duration {
    count_from_of(crate::vendors::acp_vendor(&program_words(command), who, false))
}

/// `starting_words_for` with the seconds that the start has gone on once it is a long one: `Starting omp… 14s` from `from` on (`count_from_of`: six seconds, one for a card that names a long first start),
/// written as the live line writes `· 40s` of a turn (`elapsed::took_secs`), so that a start that takes long reads as progress and not as a standstill. The first
/// install of an adapter (`preparing`) has its own count and keeps it. `waited` is the time of the Thread's own run of frames of the line (`Silent::since`).
pub(super) fn starting_words_from(who: &str, preparing: Option<u32>, waited: Duration, from: Duration) -> String {
    let words = starting_words_for(who, preparing);
    if preparing.is_some() || waited < from {
        return words;
    }
    format!("{words} {}", crate::elapsed::took_secs(waited.as_secs()))
}

/// `starting_words_from` for the cards that keep the six quiet seconds, which is every card but those that name a long first start: what the tests say the common start by.
#[cfg(test)]
pub(super) fn starting_words_at(who: &str, preparing: Option<u32>, waited: Duration) -> String {
    starting_words_from(who, preparing, waited, COUNT_FROM)
}

/// The card of the agent whose first start is long, when the Thread's agent is one, so that a person who reads `Starting Hermes Agent… 14s` is told it is not stuck: where the card names a start
/// that takes long (`VendorSpec::initialize_within_secs`: the launcher of Hermes Agent syncs a new data root before it answers, 20 to 82 s) the first start takes about as long as the card's own
/// number of seconds (`typical_start_secs`), told in minutes by `first_start_words`. None for an agent whose card says nothing of a long start (`names_a_long_start`). `command` finds the card as the clock of a start finds it.
fn long_start_card(who: &str, command: Option<&str>) -> Option<&'static crate::vendors::VendorSpec> {
    crate::vendors::acp_vendor(&program_words(command), who, false).filter(|card| names_a_long_start(card))
}

/// Which Thread said the long first start of each agent in this run of the app: the card's key, and the view that drew the line. The words say what a FIRST start is, so a person is told once, by the
/// first Thread of the agent that waits as long as the count says; that Thread says them for as long as its start goes on (they come back with its frames), and the Threads of the same agent that
/// follow have the count alone (b4958: the second Thread of a day was told `The first start takes about a minute` too, under the count of every start that went past 6 seconds).
#[derive(Default)]
struct SaidLong(std::collections::HashMap<&'static str, gpui_kit::EntityId>);

impl gpui_kit::Global for SaidLong {}

/// Whether the Thread drawn by `view` is the one that says the long first start of the agent with this card `key`: the first to ask says it, and is the only one that does.
fn says_long_first_start(key: &'static str, view: gpui_kit::EntityId, cx: &mut App) -> bool {
    *cx.default_global::<SaidLong>().0.entry(key).or_insert(view) == view
}

/// What a start that has gone on past `COUNT_FROM` says under its count, for an agent whose card names a long start (`long_start_card`): the card's own reason where it has one (`slow_start_reason`), which is
/// true of every start of that agent and so is said by every Thread of it; else the words of a FIRST start, which only the first Thread of the run says (`first_to_say`, asked only then).
fn long_start_line(card: &crate::vendors::VendorSpec, first_to_say: impl FnOnce() -> bool) -> Option<String> {
    match card.acp_quirks.slow_start_reason() {
        Some(reason) => Some(tr!(reason).to_string()),
        None => first_to_say().then(|| first_start_words(card.typical_start_secs)),
    }
}

/// `The first start takes about a minute.` for a start of `typical` seconds, and the same in the window's own way of saying a time (`2m`) for a longer one.
pub(super) fn first_start_words(typical: u64) -> String {
    let minutes = typical.saturating_add(30) / 60;
    if minutes <= 1 {
        tr!("The first start takes about a minute.").to_string()
    } else {
        tr_f!("The first start takes about {time}.", time = crate::elapsed::span(minutes.saturating_mul(60)))
    }
}

/// When, counted from the line's first frame, it is next different from what is drawn at `waited`: when its count begins, then at each change of
/// the count (every second to ten minutes, which `took_secs` tells to the second, and every minute after), and when the wait for the second line ends,
/// whichever is first. A line has no clock of its own and the spinner asks for no frame where motion is off, so the card asks for a look at that moment (unless the beat of the Thread draws the view each second: `SoFar::beat`).
/// `counts` is false while the adapter is being put on this computer (that line is told its seconds by the server).
pub(super) fn next_look_from(waited: Duration, after: Duration, counts: bool, from: Duration) -> Option<Duration> {
    let secs = waited.as_secs();
    let count = counts.then(|| match secs {
        _ if waited < from => from,
        0..600 => Duration::from_secs(secs + 1),
        _ => Duration::from_secs((secs / 60 + 1) * 60),
    });
    [count, (waited < after).then_some(after)].into_iter().flatten().filter(|at| *at > waited).min()
}

/// `next_look_from` for the cards that keep the six quiet seconds (`starting_words_at`).
#[cfg(test)]
pub(super) fn next_look(waited: Duration, after: Duration, counts: bool) -> Option<Duration> {
    next_look_from(waited, after, counts, COUNT_FROM)
}

/// What the field says while the agent is not up (build89, `s3`): who it connects to, by the name its card gives it (`Claude`, `Codex`; its own
/// name where it has no card). The card is found by the agent's own command in the line that began the Thread, as the window finds it for the
/// clock of a start, and then by what the agent said it is, so `Claude Agent 0.2.1` is `Claude` too. An agent that has not said who it is yet is
/// named by `--name` in that line, and with nothing to go by it is `the agent`.
pub(super) fn connecting_words(who: &str, command: Option<&str>) -> String {
    let said = if who.trim().is_empty() { command.and_then(chat_states::who_of_command).unwrap_or_default() } else { who.to_string() };
    let said = said.trim();
    let words: Vec<String> = command.and_then(crate::agents::acp_command_of).map(|line| line.split_whitespace().map(str::to_string).collect()).unwrap_or_default();
    let name = crate::accounts::product_for_command(&words, said)
        .map(|product| product.spec().chip_label)
        .or_else(|| crate::vendors::by_name(said).map(|vendor| vendor.spec().chip_label))
        .unwrap_or(said);
    if name.is_empty() { tr!("Connecting to the agent").to_string() } else { tr_f!("Connecting to {name}", name = name) }
}

/// What the shut field of a Thread says while its agent is not up: who it connects to (`connecting_words`), and where no agent was found (`ChatLog::agentless`) that none was, for there
/// is nothing that it connects to (b3986); the line under the field (`agentless_view`) says only where to get one.
pub(super) fn shut_field_words(agentless: bool, who: &str, machine: Option<&str>, command: Option<&str>) -> String {
    if agentless {
        return crate::controls::no_agent_found(crate::controls::AgentKind::Thread, host_of(machine));
    }
    connecting_words(who, command)
}

/// Where a Thread is, as the sentences that say where an agent was looked for have it: on the Computer it is on, else on this Mac.
fn host_of(machine: Option<&str>) -> crate::controls::Host<'_> {
    match machine {
        Some(name) => crate::controls::Host::Computer(name),
        None => crate::controls::Host::ThisMac,
    }
}

/// How long an agent that is starting may say nothing before the line under `Starting` says what is known of why: what its card calls a typical start
/// (`VendorSpec::typical_start_secs`: omp 45 s, whose session comes 14 to 17 s after the request on a loaded Mac, the others 20 s; fix209), and the
/// default of the cards for an agent that has none. `CURSIO_SILENT_START_MS` (milliseconds) says it for every agent: a script that drives the window
/// cannot wait that long for a line, as it cannot wait for the light scheme (`CURSIO_LIGHT_AFTER_MS`). A test does not set it: it moves the clock
/// (`widgets::advance_clock`).
fn silent_after(who: &str, command: Option<&str>) -> Duration {
    static SCRIPT: std::sync::OnceLock<Option<String>> = std::sync::OnceLock::new();
    let said = SCRIPT.get_or_init(|| std::env::var("CURSIO_SILENT_START_MS").ok());
    silent_after_of(said.as_deref(), typical_start_of(who, command))
}

/// What the card of the agent calls a typical start (`VendorSpec::typical_start_secs`), found as `silent_words_for` finds the card: by the agent's own
/// command in the line that began the Thread, and then by what the agent said it is.
fn typical_start_of(who: &str, command: Option<&str>) -> Duration {
    let card = crate::vendors::acp_vendor(&program_words(command), who, false);
    Duration::from_secs(card.map_or(crate::vendors::DEFAULT_TYPICAL_START_SECS, |card| card.typical_start_secs))
}

/// The words of the agent's own command (what follows the `--` of `cursio acp` in the line that began the Thread), none for a Thread with no line.
fn program_words(command: Option<&str>) -> Vec<String> {
    command.and_then(crate::agents::acp_command_of).map(|own| own.split_whitespace().map(str::to_string).collect()).unwrap_or_default()
}

/// The wait that a script's `CURSIO_SILENT_START_MS` says, when it says a number of milliseconds; else `typical`, the wait of the agent's card.
pub(super) fn silent_after_of(ms: Option<&str>, typical: Duration) -> Duration {
    ms.and_then(|ms| ms.trim().parse::<u64>().ok()).map_or(typical, Duration::from_millis)
}

/// Whether the run takes pictures that must be the same every time (`widgets::deterministic_clock`): nothing is drawn there because time went
/// by, so a golden picture of a starting Thread never gets the count of seconds or the second line.
fn steady() -> bool {
    #[cfg(feature = "offscreen")]
    {
        widgets::deterministic_clock()
    }
    #[cfg(not(feature = "offscreen"))]
    {
        false
    }
}

/// What the line says of a busy Mac: `The Mac is busy (load 16)`, the load as a whole number, the way `uptime` words it.
pub(super) fn busy_words(load: f64) -> String {
    tr_f!("The Mac is busy (load {})", load.round() as u64)
}

#[cfg(test)]
thread_local! {
    /// The load and the cores that a test says this Mac has. None, the default, is a Mac that says nothing: a pin of the line's words must not depend on how many
    /// compilers were running on the machine that ran it.
    static LOAD_IN_TEST: std::cell::Cell<Option<(f64, usize)>> = const { std::cell::Cell::new(None) };
}

/// Puts the Mac's load back to saying nothing when the test that set it ends, also when an assertion of it fails.
#[cfg(test)]
pub(super) struct LoadInTest;

#[cfg(test)]
impl Drop for LoadInTest {
    fn drop(&mut self) {
        LOAD_IN_TEST.with(|cell| cell.set(None));
    }
}

/// Makes this thread's Mac have the one-minute load `load` on `cores` cores until the guard goes.
#[cfg(test)]
pub(super) fn load_in_test(load: f64, cores: usize) -> LoadInTest {
    LOAD_IN_TEST.with(|cell| cell.set(Some((load, cores))));
    LoadInTest
}

/// The one-minute load of this Mac and its cores, none where the system does not say (a call that fails, and Windows, which keeps no such number) and none in
/// a run that takes pictures that must be the same every time (`steady`): a picture never has the load of the machine that drew it in it.
fn load_now() -> Option<(f64, usize)> {
    #[cfg(test)]
    {
        LOAD_IN_TEST.with(std::cell::Cell::get)
    }
    #[cfg(not(test))]
    {
        if steady() {
            return None;
        }
        crate::acp::computer_load::machine_load()
    }
}

/// The clause of the line of a silent start that says the Mac is busy, when it is: the load of this Mac is the reason that is known of a start of an agent that runs here.
fn busy_clause(local: bool) -> Option<String> {
    let (load, cores) = load_now().filter(|_| local)?;
    is_busy(load, cores).then(|| busy_words(load))
}

/// What the line under `Starting` says when the agent has said nothing for `silent_after`: the row of the agent's card that covers the version of
/// its program (`bad`, from `VendorSpec::known_bad`: an old pi, or the one Gemini CLI that was seen to run no hooks over ACP), else the words of the card where it knows why it would be silent whatever the
/// version (`silent_start_note`: OpenCode with no provider), and else what is true of every agent, with the way to its Terminal where it has one
/// (`Product::has_screen`: where it has none the line names no door that is not there). An agent that a
/// launcher starts (`npx`, `bunx` ...) may only be fetching what it runs, which its own screen says from 30 s (`Engine::tick`), so the line
/// puts one clause before the door: `npx may still be downloading it.` (b107). A Mac that is busy (`is_busy`) says so in one more clause after it, for an agent
/// that runs on it. `command` is the pane's command, as a Thread keeps it (the
/// agent's own program is what follows the `--` of `cursio acp`), for an agent that is known by its program and not by the name it was given.
fn silent_words_for(who: &str, command: Option<&str>, local: bool, bad: Option<&str>) -> String {
    // A version that is known not to work says what is wrong and what to do, and nothing of a download.
    if let Some(words) = bad {
        return words.to_string();
    }
    let program = program_words(command);
    let card = crate::vendors::acp_vendor(&program, who, false);
    if let Some(note) = card.and_then(|card| card.acp_quirks.silent_start_note()) {
        return note.to_string();
    }
    let product = product_of(card, who);
    // The engine's own test of a launcher (`Engine::launcher`: the first word of the agent's command, `asked::fetches`), named as `fetches` reads it.
    let download = program
        .first()
        .filter(|first| crate::asked::fetches(first))
        .map(|first| format!(" {}", tr_f!("{launcher} may still be downloading it.", launcher = crate::os_paths::last_part(first))))
        .unwrap_or_default();
    let busy = busy_clause(local).map(|words| format!(" {words}.")).unwrap_or_default();
    if has_screen_of(product, local) {
        tr_f!("It has not answered yet.{download}{busy} Its Terminal may show why.", download = download, busy = busy)
    } else {
        tr_f!("It has not answered yet.{download}{busy}", download = download, busy = busy)
    }
}

/// The product that an agent is, by the card of its program or by the name it was given.
fn product_of(card: Option<&'static crate::vendors::VendorSpec>, who: &str) -> Option<crate::sessions::Product> {
    card.and_then(|card| crate::sessions::Product::named(card.display_name)).or_else(|| crate::sessions::Product::named(who))
}

fn has_screen_of(product: Option<crate::sessions::Product>, local: bool) -> bool {
    product.is_some_and(|product| product.has_screen(local))
}

/// Whether the agent has a screen of its own where it runs (`Product::has_screen`), as its line names it: where it has none the line names no door to it and offers none.
pub(super) fn has_screen(who: &str, command: Option<&str>, local: bool) -> bool {
    let program = program_words(command);
    has_screen_of(product_of(crate::vendors::acp_vendor(&program, who, false), who), local)
}

/// `silent_words_for` with no version told: the words of the card's quirk where it has one, and what is true of every agent.
#[cfg(test)]
fn silent_words(who: &str, command: Option<&str>, local: bool) -> String {
    silent_words_for(who, command, local, None)
}

/// The Thread's line of the start: the line that says it, and under it the line of its silence once there is one.
#[derive(IntoElement)]
struct Starting {
    who: String,
    command: Option<String>,
    local: bool,
    theme: Theme,
    /// The seconds that the first-time install of the agent's adapter has taken, while it is going on (`ChatLog::preparing`).
    preparing: Option<u32>,
    /// The row of the agent's card that covers the version of its program, when the card has one and the program is in its window.
    bad: Option<&'static str>,
    /// How long the start had gone on before this line was first drawn: the line does not come for the first `live_line::START_AFTER` (build240), and
    /// its count and its wait for a word are of the start, not of the line, so they begin where the start is and not at the moment the line comes.
    already: Duration,
    /// The shell that starts the agent was slow (`SLOW_SHELL`): the line under the first says so as soon as that is known, and it is no state of the agent.
    slow_shell: bool,
    /// The line that the agent's program printed last (`ChatLog::printing`): said under the count once the count begins, and under the line of a first-time install (Hermes Agent's dependency
    /// sync), so that a start that is quiet shows that something goes on.
    printed: Option<String>,
    /// What the start waits for now (`SoFar::awaiting`), said under the count once it begins.
    awaiting: Option<crate::switch_timeline::Awaiting>,
    /// The program that a press is told to is up (`SoFar::up`).
    up: bool,
    goes_back: bool,
    /// The beat of the Thread draws the view each second (`SoFar::beat`): the line asks for no look of its own.
    beat: bool,
    /// The way out of a start that goes on (`STOP_WAITING_FROM`): none where the program that would be told is not up (`offers_stop_waiting`).
    stop: Option<OnStopWaiting>,
    /// The way to the agent's own screen beside it (`offers_terminal`).
    screen: Option<OnStopWaiting>,
}

/// A run of frames that the line of the start was drawn in (a keyed state lasts as long as the frames follow each other, and the line is not
/// drawn once the agent is up, or the Thread is covered by a state): when it began, and the moment, counted from it, that a look is already asked for.
struct Silent {
    since: Instant,
    looked: Duration,
}

impl RenderOnce for Starting {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = self.theme;
        let first = |words: String, doors: Vec<AnyElement>| {
            // The words are set in digits of one width, so that the count that a long start has (`Starting omp… 14s`) changes where it stands, a second at a time, and moves nothing
            // beside it; it is plain text and rolls no more.
            let words = named(div().min_w_0().font_features(motion::tabular()).child(SharedString::from(words)), || "chat-starting-words".to_string());
            let spinner = widgets::spinner(crate::controls::ICON_SMALL, theme.working(), "chat-starting");
            let line = div().flex().gap(px(S2)).text_size(px(THREAD_ROW)).text_color(dim(theme));
            named(
                if doors.is_empty() {
                    line.items_center().child(spinner).child(words)
                } else {
                    // The ways out go to a line of their own under the words where they do not all stand beside them (a narrow pane, a long word of the language), and the words keep
                    // their own width: a Thread of 380 points had them in one column, a word to a line, between two doors.
                    line.items_start()
                        .child(div().h(px(PILL)).flex().items_center().child(spinner))
                        .child(div().min_w_0().flex().flex_wrap().items_center().gap_x(px(S2)).gap_y(px(S1)).child(words).children(doors))
                },
                || "chat-starting".to_string(),
            )
        };
        // The line under the first, set in under the words of the first (the spinner's width and the gap after it), not under the spinner.
        let under = |words: String| {
            named(
                div().pl(px(crate::controls::ICON_SMALL + S2)).text_size(px(THREAD_META)).text_color(dim(theme)).child(SharedString::from(held_together(words))),
                || "chat-starting-silent".to_string(),
            )
        };
        let stacked = |line: Div, under: Div| div().flex().flex_col().gap(px(S1)).child(line).child(under).into_any_element();
        // What the agent printed last goes at the foot of the lines of the wait, from the moment the count begins (`printed_words`); it is told of the agent and not of the time that went by, so a picture that takes no count has none of it.
        let from = count_from_for(&self.who, self.command.as_deref());
        let printed_under = |element: AnyElement| match self.printed.as_deref().filter(|line| !line.trim().is_empty()) {
            Some(line) => div()
                .flex()
                .flex_col()
                .gap(px(S1))
                .child(element)
                .child(named(
                    div().pl(px(crate::controls::ICON_SMALL + S2)).text_size(px(THREAD_META)).text_color(dim(theme)).child(SharedString::from(printed_words(line))),
                    || "chat-starting-printed".to_string(),
                ))
                .into_any_element(),
            None => element,
        };
        let printed = |waited: Duration, element: AnyElement| if waited >= from { printed_under(element) } else { element };
        // A slow shell is a fact of the start and not of the time that went by: a picture that takes no count and no silent line has it.
        let slow = self.slow_shell && self.preparing.is_none();
        if steady() {
            let line = first(starting_words_for(&self.who, self.preparing), Vec::new());
            return if slow { stacked(line, under(tr!(SLOW_SHELL).to_string())) } else { line.into_any_element() };
        }
        let now = widgets::now();
        let already = self.already;
        let state = window.use_keyed_state("chat-starting-silent", cx, move |_, _| Silent { since: now.checked_sub(already).unwrap_or(now), looked: Duration::ZERO });
        // While the agent's adapter is put on this computer for the first time the line above says so, with the seconds, and the agent has not been started: it is
        // not silent, and the install's own time is not counted against it (b865). Its wait for a word begins when the install is over.
        if self.preparing.is_some() {
            state.update(cx, |silent, _| *silent = Silent { since: now, looked: Duration::ZERO });
            let line = first(starting_words_for(&self.who, self.preparing), Vec::new());
            // An agent that says it is getting itself ready and whose card knows why its start is long (`slow_start_reason`: Hermes Agent sets up the dependencies of a data root that has none, which took minutes) says it under
            // that line too, so that the seconds do not read as a hang. The first install of an adapter that Cursio makes (`pi`) has no such card and keeps the line alone.
            // What the agent printed last stands under both: a dependency sync that goes on for minutes is the start that most needs the one sign of life (`Event::Printing` is told while the install lasts too).
            return printed_under(match long_start_card(&self.who, self.command.as_deref()).and_then(|card| card.acp_quirks.slow_start_reason()) {
                Some(reason) => stacked(line, under(tr!(reason).to_string())),
                None => line.into_any_element(),
            });
        }
        let waited = now.saturating_duration_since(state.read(cx).since);
        let after = silent_after(&self.who, self.command.as_deref());
        // `Stop waiting`, at the end of the line, once the start has gone on past `STOP_WAITING_FROM`, where `offers_stop_waiting` says (the program that the press is told to is up, and no fetch card
        // has its own Stop). The line is drawn again each second, so the door comes in the frame after the tenth.
        let stop = self
            .stop
            .clone()
            .filter(|_| offers_stop_waiting(waited, self.preparing.is_some(), self.up))
            .map(|stop| stop_waiting_button(theme, stop, cx));
        // And the agent's own screen beside it, from the same second, whether the program is up or not (`offers_terminal`).
        let screen = self
            .screen
            .clone()
            .filter(|_| offers_terminal(waited, self.preparing.is_some(), has_screen(&self.who, self.command.as_deref(), self.local)))
            .map(|open| start_terminal_button(theme, open, cx));
        let line = first(starting_words_from(&self.who, self.preparing, waited, from), stop.into_iter().chain(screen).collect());
        // What the start waits for, from the moment its count begins: a slow shell is the fact that says it already, and a silent agent's own line begins by saying that it has not answered.
        let awaiting = self.awaiting.filter(|awaiting| !(slow && *awaiting == crate::switch_timeline::Awaiting::Shell)).map(|awaiting| (awaiting, awaiting_words(&self.who, awaiting, self.goes_back)));
        // The line is different from what is drawn at a few moments (when its count begins, at each change of it, at the end of the wait), and no one
        // else asks for a frame then (the spinner does not where motion is off): look again at the next one, once, when none is asked for already. Where the beat of the Thread draws the view each second
        // (`SoFar::beat`) the next second is one of its own, and the line asks for none.
        if let Some(at) = next_look_from(waited, after, self.preparing.is_none(), from)
            && !self.beat
            && state.read(cx).looked <= waited
        {
            state.update(cx, |silent, _| silent.looked = at);
            // A little after it, so that the clock has gone past it when the line is looked at.
            let (view, left) = (window.current_view(), at - waited + Duration::from_millis(50));
            cx.spawn(async move |cx| {
                cx.background_executor().timer(left).await;
                cx.update(|cx| cx.notify(view));
            })
            .detach();
        }
        // A start that the card calls long (`long_start_card`) says so under the count from the moment the count begins, so that the seconds do not read as a hang; it is told of the
        // agent and not of the time that went by, so a picture that takes no count has none of it.
        // A card that knows why its agent's start is long says it in every Thread; the words of a FIRST start are said only by the first Thread of the agent that waits this long (`long_start_line`); the next has the count alone.
        let long = long_start_card(&self.who, self.command.as_deref())
            .filter(|_| waited >= from)
            .and_then(|card| long_start_line(card, || says_long_first_start(card.key, window.current_view(), cx)));
        if waited < after {
            return printed(
                waited,
                match (slow, long) {
                    (true, _) => stacked(line, under(tr!(SLOW_SHELL).to_string())),
                    (false, Some(long)) => stacked(line, under(long)),
                    (false, None) => match awaiting.filter(|_| waited >= from) {
                        Some((_, words)) => stacked(line, under(words)),
                        None => line.into_any_element(),
                    },
                },
            );
        }
        let silent = silent_words_for(&self.who, self.command.as_deref(), self.local, self.bad);
        let silent = match long {
            Some(long) => format!("{long} {silent}"),
            None => silent,
        };
        // The agent's own silence says that it has not answered, which is what waiting for its answer to `initialize` is: only the stages after that add something to it.
        let silent = match awaiting {
            Some((awaiting, words)) if awaiting != crate::switch_timeline::Awaiting::Agent => format!("{words} {silent}"),
            _ => silent,
        };
        let under_words = under_late(slow, self.up, &self.who, self.command.as_deref(), self.local, silent);
        printed(waited, stacked(line, under(under_words)))
    }
}

/// The `Stop waiting` of the line of a start (`STOP_WAITING_FROM`): a pill of the Thread's own shape, as the Stop of a wait for a failed turn to be sent again is, which ends the wait the way the
/// engine ends it when its own time runs out, with the card of a Thread that did not start and the ways on from it.
fn stop_waiting_button(theme: Theme, stop: OnStopWaiting, cx: &App) -> AnyElement {
    named(
        error_button(Button::new("chat-start-stop").label(tr!(chat_states::words::STOP_WAITING)), theme, cx)
            .key_context(crate::controls::stop_context("chat-start-stop"))
            .on_click(move |event: &ClickEvent, window, cx| stop(event, window, cx)),
        || "chat-start-stop".to_string(),
    )
    .into_any_element()
}

/// The `Open in Terminal` of the line of a start, beside its `Stop waiting` (`offers_terminal`): the pill that the card of a failed start has, which takes the Thread to the agent's own screen at its session.
fn start_terminal_button(theme: Theme, open: OnStopWaiting, cx: &App) -> AnyElement {
    named(
        error_button(Button::new("chat-start-terminal").label(tr!("Open in Terminal")), theme, cx).on_click(move |event: &ClickEvent, window, cx| open(event, window, cx)),
        || "chat-start-terminal".to_string(),
    )
    .into_any_element()
}

/// What the line under `Starting` says the start waits for (`Terminal::awaiting`), once the count has begun: the stage of the start that the notes of the pane say it has got to. `goes_back` is
/// whether the Thread was asked for a session that was kept, whose opening is waited for, and not for a new one.
pub(super) fn awaiting_words(who: &str, awaiting: crate::switch_timeline::Awaiting, goes_back: bool) -> String {
    use crate::switch_timeline::Awaiting;
    let who = if who.trim().is_empty() { tr!("the agent") } else { who.trim() };
    match awaiting {
        Awaiting::Shell => tr_f!("Waiting for the shell to start {who}.", who = who),
        Awaiting::Agent => tr_f!("Waiting for {who} to answer.", who = who),
        Awaiting::Session if goes_back => tr_f!("Waiting for {who} to open the session.", who = who),
        Awaiting::Session => tr_f!("Waiting for {who} to begin a session.", who = who),
        Awaiting::Replay => tr_f!("Reading the earlier messages from {who}.", who = who),
    }
}

/// What the line under `Starting` says when the shell that starts the agent was slow to start (`Terminal::slow_shell`, told by the server's notes: the wait for the
/// shell gave up with its echo still on): the line that starts the agent is read by the shell only once it has got through its startup files, so the agent
/// starts late whatever it does. It is a fact of the start from the moment it is known, before the wait for the agent's first word is over.
pub(super) const SLOW_SHELL: &str = tr_const!("Your shell is slow to start.");

/// What the line of the start says of the last line that the agent's program printed (`Event::Printing`): the program's own words, which are not translated.
pub(super) fn printed_words(line: &str) -> String {
    tr_f!("It last printed: {line}", line = line.trim())
}

/// The words under `Starting` once the wait for the agent's first word is over (`silent`, from `silent_words_for`): with a slow shell what is known of why the
/// start takes long goes first, since the agent has not been started at all while the shell is not through, and the agent's own silence follows it.
pub(super) fn under_starting(slow_shell: bool, silent: String) -> String {
    if slow_shell { format!("{} {silent}", tr!(SLOW_SHELL)) } else { silent }
}

/// What stands under the first line of a start once the wait for the agent's first word is over: the silent agent's words (`silent`), with the sentence of a slow shell first (`under_starting`), and where the shell
/// is slow and the program is not up (`Terminal::program_is_up`), the words of the shell alone (`shell_words`): a shell that is not through has not started the agent, and what the agent has not answered is no fact yet.
pub(super) fn under_late(slow: bool, up: bool, who: &str, command: Option<&str>, local: bool, silent: String) -> String {
    if slow && !up { shell_words(who, command, local) } else { under_starting(slow, silent) }
}

/// What the line under `Starting` says once the wait for the agent's first word is over where the shell that starts the agent is not through (`slow_shell`) and the program that it runs is not up:
/// the agent has not been started, so `It has not answered yet` would be said of an agent that does not exist, and so would a launcher's download. What is known is that the shell is slow, that a Mac that is busy
/// says so (`busy_clause`), and that the Terminal of the Thread, where the agent has one (`has_screen`), shows the shell getting through its startup files.
pub(super) fn shell_words(who: &str, command: Option<&str>, local: bool) -> String {
    let busy = busy_clause(local).map(|words| format!(" {words}.")).unwrap_or_default();
    if has_screen(who, command, local) {
        tr_f!("Your shell is slow to start.{busy} The Terminal may show why.", busy = busy)
    } else {
        format!("{}{busy}", tr!(SLOW_SHELL))
    }
}

/// A command that a sentence names is read, and typed, as one thing, so the wrap of the line must not break it at its spaces: the spaces of every card's line to sign in with that has any are held together by the no-break
/// space (b4751: the note of OpenCode ended a line with `opencode auth` and began the next with `login.`). Only what is drawn is changed: the words as the card has them, and as a script is told them (`silent_describe`), are not.
fn held_together(words: String) -> String {
    crate::vendors::all().iter().map(|id| id.spec().sign_in).filter(|line| line.contains(' ')).fold(words, |words, line| words.replace(line, &line.replace(' ', "\u{a0}")))
}

impl ChatView {
    /// What the line under `Starting` says if the agent stays silent (`silent_words`), for the `chat` step of a script and for a test: the
    /// words are the agent's and the card's, whether the wait is over or not, and there are none while the Thread is not starting. A shell that was
    /// slow to start has its sentence first (`under_starting`), and that sentence alone is what is drawn until the wait for the agent is over.
    pub fn silent_describe(&self, cx: &App) -> Option<String> {
        let terminal = self.terminal.read(cx);
        let log = terminal.chat()?;
        let starting = !log.ready && !log.over && log.items.is_empty() && log.asked().is_none();
        let slow = terminal.slow_shell() && log.preparing.is_none();
        starting.then(|| {
            let silent = silent_words_for(&log.who, terminal.chat_command(), self.local, self.silent_bad.words());
            under_late(slow, terminal.program_is_up(), &log.who, terminal.chat_command(), self.local, silent)
        })
    }

    /// What the line of the start says now (`starting_words_for`), for the `chat` step of a script and for a test: `Starting X`, or the first
    /// install of the agent's adapter named while it goes on (fix105). None while the Thread is not starting (a Thread that replays what it
    /// had has rows and is starting all the same: the line over its field says so).
    pub fn starting_describe(&self, cx: &App) -> Option<String> {
        let log = self.terminal.read(cx).chat()?;
        let starting = !log.ready && !log.over && log.asked().is_none();
        starting.then(|| starting_words_for(&log.who, log.preparing.as_ref().map(|(_, secs)| *secs)))
    }

    /// Whether the room of this Thread says nothing of the wait for a session yet (`quiet_start::loading_is_young`): the agent is on its way up and the pane
    /// was asked for it less than `LOADING_AFTER` ago, so that a session that comes at once shows nothing at all.
    pub(super) fn loading_is_young(&self, cx: &App) -> bool {
        let terminal = self.terminal.read(cx);
        terminal.chat().is_some_and(|log| crate::quiet_start::loading_is_young(crate::chat_states::takes_words_while_starting(log), terminal.start_age()))
    }

    /// Asks for the frame that draws what the quiet kept back, once for each start: at the moment the quiet is over (`quiet_start::until_loading`), and a
    /// little after it, so that the clock has gone past it when the frame is drawn. A start that says nothing draws no frame by itself, and the quiet
    /// would end for nobody to see until something else moved. The Thread and the room that its states draw are asked, as the line of a silent
    /// start asks for its own (`Starting`).
    pub(super) fn wake_for_loading(&self, window: &mut Window, cx: &mut Context<Self>) {
        let woken = window.use_keyed_state("chat-quiet-wake", cx, |_, _| false);
        if *woken.read(cx) {
            return;
        }
        woken.update(cx, |woken, _| *woken = true);
        let left = crate::quiet_start::until_loading(self.terminal.read(cx).start_age()) + Duration::from_millis(50);
        let states = self.states.clone();
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(left).await;
            let _ = this.update(cx, |_, cx| {
                states.update(cx, |_, cx| cx.notify());
                cx.notify();
            });
        })
        .detach();
    }
}

/// The words on a chip. They give way before the chip is pushed out of its row: where it has become narrower than they are they are cut
/// with an ellipsis, on the one line that they are on.
pub(super) fn chip_words(text: impl Into<SharedString>) -> Div {
    chip_words_inner(text.into())
}

#[inline(never)]
fn chip_words_inner(text: SharedString) -> Div {
    // Raised by the x-height (`field::x_lift`), so that the middle of the letters stands on the axis of the controls beside it (the owner's A909c).
    div().min_w_0().truncate().pb(px(2.0 * field::x_lift(META))).child(text)
}

/// The words of the chip of a model that another model of the agent has the name of: its name, and after it where it comes from (`GPT-5 · Azure OpenAI`,
/// from `model_menu::chip_route`). The two are boxes of their own in one row, so that where the chip is narrower than they are the NAME gives way first, cut at
/// its end, and the route that tells the model from its twin keeps its place; only a route that is wider than the chip by itself is cut, in its middle. Where
/// there is room the row is as wide as the two words are and reads as one text.
pub(super) fn routed_words(name: impl Into<SharedString>, route: &str) -> Div {
    div()
        .flex()
        .min_w_0()
        .overflow_hidden()
        .child(chip_words(name))
        .child(named(chip_words(format!(" \u{b7} {route}")).flex_none().max_w_full().text_ellipsis_middle(), || "chat-model-route".to_string()))
}

/// The command of a failed run as the chip of its suggestion says it: the one line that it begins with (a heredoc is many), cut at
/// `SUGGESTION_COMMAND` characters, and an ellipsis where there was more than that line.
pub(super) fn suggestion_command(cmd: &str) -> String {
    let cmd = cmd.trim();
    let first = cmd.lines().next().unwrap_or_default().trim();
    let cut = short(first, SUGGESTION_COMMAND);
    if cut.ends_with('\u{2026}') || cmd.lines().count() < 2 { cut } else { format!("{cut}\u{2026}") }
}

/// What each of the suggested files is called on its chip: the name of the file, and where another has the same name as much of the
/// folders before it as tells them apart (`src/chat.rs` and `docs/chat.rs`), which is the shortest tail of the path that no other path
/// has too. A file that stands at the root next to one of the same name in a folder is the bare name, and the other has its folder.
pub(super) fn chip_labels(paths: &[String]) -> Vec<String> {
    use std::path::Component;
    let parts: Vec<Vec<&str>> = paths
        .iter()
        .map(|path| {
            Path::new(path)
                .components()
                .filter_map(|part| match part {
                    Component::Normal(name) => name.to_str(),
                    _ => None,
                })
                .collect()
        })
        .collect();
    let tail = |at: usize, count: usize| parts[at][parts[at].len().saturating_sub(count)..].join("/");
    (0..paths.len())
        .map(|at| {
            if parts[at].is_empty() {
                return paths[at].clone();
            }
            let most = parts[at].len();
            let count = (1..=most).find(|&count| (0..paths.len()).all(|other| other == at || tail(other, count) != tail(at, count)));
            tail(at, count.unwrap_or(most))
        })
        .collect()
}

/// How many characters of the name of a suggested file its chip shows: a longer name is cut in its middle, since the end of a name (its
/// extension, the last word of it) is as telling as its start.
const SUGGESTION_NAME: usize = 40;

/// What a suggested file is called on its chip: `label` (see `chip_labels`), cut in the middle where it is longer than a chip has room for.
pub(super) fn suggestion_name(label: &str) -> String {
    crate::facts::cut_middle(label, SUGGESTION_NAME)
}

/// What the tooltip of a suggested file's chip says: what a press does, and under it the file and that nothing is said by it (the one thing
/// that a ghost must not leave open: an offer that looks like an attachment is taken for one that was sent).
pub(super) fn file_chip_tip(path: &str) -> (&'static str, String) {
    (tr!("Add to your message"), tr_f!("{path} \u{b7} not sent until you press Send", path = path))
}

/// The same for the chip of the command that failed last: what it was and how it ended, and that nothing is said by it.
pub(super) fn error_chip_tip(command: &str, code: Option<i32>) -> (&'static str, String) {
    let ended = match code {
        Some(code) => tr_f!("{command} exited with {code}", command = command, code = code),
        None => tr_f!("{command} failed", command = command),
    };
    (tr!("Add to your message"), tr_f!("{ended} \u{b7} not sent until you press Send", ended = ended))
}

/// The small marker that says of a chip that what it names is on, or that the mode edits without asking: a quiet dot before the words, in
/// the colour of the words under it, and no fill of another colour. Named `chat-opt-{id}-mark`.
pub(super) fn chip_mark(id: &str, theme: Theme) -> Div {
    let id = id.to_string();
    named(widgets::dot(theme.text_dim, CHIP_MARK), move || format!("chat-opt-{id}-mark"))
}

/// What stands before the words of the chip of the mode.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ModeLead {
    /// Nothing: a mode that asks before it changes anything, or cannot, is plain words like any other chip.
    Nothing,
    /// The small quiet marker: it makes the edits that are asked of it without asking about each.
    Mark,
    /// The shield, with the colour of a warning on the chip (`mode_chip_look`): it does what it likes.
    Shield,
}

/// What the chip of the mode with this value and this name wears before its words, by how freely the agent acts in it (`risk_of`).
pub(super) fn mode_lead(value: &str, name: &str) -> ModeLead {
    match risk_of(value, name) {
        Risk::Careful => ModeLead::Nothing,
        Risk::Edits => ModeLead::Mark,
        Risk::Free => ModeLead::Shield,
    }
}

/// How much the model thinks, as the chip of the model says it after the model's name: the agent's own word for the level with a
/// capital, and nothing where the menu says there is no level to choose (an omp model that is not marked as reasoning has an Off and an
/// Auto and no more: the chip must not say `Thinking off` of a model that does not think).
pub(super) fn level_words(control: &chat_options::ModelControl) -> Option<String> {
    if control.levels_note.is_some() {
        return None;
    }
    let mut level = control.level.as_deref()?.chars();
    let first = level.next()?;
    Some(first.to_uppercase().chain(level).collect())
}

/// How freely the agent acts in a mode, as the chip of the mode says it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Risk {
    /// It asks before it changes anything, or it cannot: the way of the default, of planning and of reading only.
    Careful,
    /// It makes the edits that are asked of it, and asks for the rest.
    Edits,
    /// It does what it likes without asking.
    Free,
}

/// How freely the agent acts in the mode with this value and this name. The agents word it as they like (`bypassPermissions`,
/// `acceptEdits`, `plan`, `read-only`, `workspace-write`, `full-access`), so it is the words that tell; a mode that is not known by
/// them is taken to be careful, which is what a chip that says nothing alarming should mean when nothing is known.
///
/// `dontAsk` (Claude's "Don't Ask": "deny if not pre-approved") is NOT among the words of `Free` since b190: that mode never asks because
/// it refuses what it was not told it may do, so it is the most careful one there is, and a shield with the colour of a warning on it
/// told a person the opposite of what the mode does. What leaves an agent free is worded by the agents as `bypass`, `full access`,
/// `yolo`, `never ask` or `no approval`, and those stay.
pub(super) fn risk_of(value: &str, name: &str) -> Risk {
    let words = format!("{value} {name}").to_lowercase().replace(['-', '_'], " ");
    let has = |any: &[&str]| any.iter().any(|word| words.contains(word));
    if has(&["bypass", "full access", "danger", "yolo", "auto approve", "accept all", "allow all", "never ask", "no approval"]) {
        Risk::Free
    } else if has(&["accept edits", "acceptedits", "auto edit", "autoedit", "workspace write", "auto accept"])
        || words.split(|ch: char| !ch.is_ascii_alphanumeric()).any(|word| word == "auto")
    {
        Risk::Edits
    } else {
        Risk::Careful
    }
}

/// Whether the chip of the composer's mode says risk. Only one kind has a colour on its chip, the one that says risk (`Free`, chosen by the table of the access levels: `access_entry`); every
/// other is the one neutral look of the chips of the bar (`mode_chip_look`), and `mode_lead` says what else a chip wears.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ModeTone {
    /// Every mode that is not left to do what it likes (`Default`, `Plan Mode`, `Don't Ask`).
    Quiet,
    /// Leave to do what it likes without asking (see `Risk::Free`): the colour of a warning, filled, so that it is not missed.
    Free,
}

impl ModeTone {
    /// Every tone, for a test to go through them.
    #[cfg(test)]
    pub(super) const ALL: [ModeTone; 2] = [ModeTone::Quiet, ModeTone::Free];

    /// The colour of the tone, which its chip is tinted with: the colour of a warning for the mode that does what it likes, and none for
    /// every other, which are plain words like any chip of the bar (the hues that told the kinds apart, Ask green, Plan yellow, Spec cyan,
    /// Debug red and Edit in the accent, were five colours on one chip for what the words say already).
    pub(super) fn hue(self, theme: Theme) -> Option<gpui_kit::Hsla> {
        match self {
            ModeTone::Free => Some(theme.warn),
            ModeTone::Quiet => None,
        }
    }
}

/// How the chip of a mode looks: the ink of its words, its fill, and its fill when it is pointed at. It is the look of every chip of the
/// card's row (the quiet ink of the model's how-much-it-thinks, no fill at rest and the wash of the pointer under it) except the mode that does what it likes, which has the colour of a warning. The words
/// are fitted to the stronger of the two fills that can lie under them (`legible_on`), so that they are read in every scheme, at rest and
/// when pointed at.
pub(super) fn mode_chip_look(tone: ModeTone, theme: Theme) -> (gpui_kit::Hsla, gpui_kit::Hsla, gpui_kit::Hsla) {
    let ground = field_ground(theme);
    match tone.hue(theme) {
        None => (theme.text_dim, theme.pill_hover.opacity(0.0), theme.pill_hover),
        Some(hue) => (legible_on(hue, over(hue.opacity(0.24), ground), theme), hue.opacity(0.14), hue.opacity(0.24)),
    }
}

/// What the chip after the model says of the plan: the words (`limits::left_words`), what resting the pointer on it says
/// (`limits::left_tip`), and whether it is in the tone of a warning, which it is from nine in ten used: the rail's `Level::Danger`, the
/// one level of its colours that this takes (the chip is quiet until the plan is nearly gone). A press on it, and on the row of the plan in the model's menu, opens the card
/// of what the agent told (`controls::limits_card`), so the chip holds what that card is made of: what was said, and how long ago.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct LeftChip {
    pub(super) words: String,
    pub(super) tip: String,
    pub(super) danger: bool,
    /// What the agent told of each window, for the card.
    pub(super) said: crate::limits::Said,
    /// The agent's name as it told it to the Thread, for the card's head and its mark.
    pub(super) who: String,
    /// What the agent told, as it told it (its windows, the plan as its own file words it, and when): the card that the chip opens is made of it afresh at each frame by the clock, so that a window that
    /// has reset while the card is open is not drawn and the age is the age now (`limits_card::Fallback`). None where only the words of it are known.
    pub(super) told: Option<crate::limits::Limits>,
    /// The account that the Thread runs on, as its program told it (`ChatLog::account_told`): the card that the chip opens is of that account, and stays what it held when the account in use moves on to
    /// another (`limits_card::Fallback::account`). None where the program told nothing of it.
    pub(super) account: Option<String>,
}

/// The chip for what an agent has told of its plan, which is none where it has told nothing. It knows neither who told nor when: `setup_with` says.
pub(super) fn left_chip(said: Option<&crate::limits::Said>) -> Option<LeftChip> {
    let said = said?;
    let danger = crate::rail::Level::of(crate::limits::tightest(said)?) == crate::rail::Level::Danger;
    Some(LeftChip { words: crate::limits::left_words(said)?, tip: crate::limits::left_tip(said)?, danger, said: said.clone(), who: String::new(), told: None, account: None })
}

/// The ink and the fill of that chip: quiet words on no fill, as every chip of the card's row has them, and where the plan is nearly gone the colour that
/// the bars of the rail have for that (`limit_tone`) on a faint fill of the same, with the words fitted to be read on it.
pub(super) fn left_chip_look(danger: bool, theme: Theme) -> (gpui_kit::Hsla, gpui_kit::Hsla) {
    if !danger {
        return (theme.text_dim, theme.pill_hover.opacity(0.0));
    }
    let fill = theme.danger.opacity(0.14);
    (legible_on(theme.danger, over(fill, field_ground(theme)), theme), fill)
}

/// A command that failed, as the field offers to add it: the words of the command, and the code it ended with where the tool said one.
pub(super) type FailedRun = (String, Option<i32>);

/// What the field remembers of a failed command that was turned away or taken, so that it is not offered again: the command and its code.
pub(super) fn error_key(cmd: &str, code: Option<i32>) -> String {
    format!("err:{cmd}:{}", code.map_or_else(String::new, |code| code.to_string()))
}

/// The failed command that the field offers to add to the message, which is the latest one that nothing has mended. The tools are read from
/// the last: the first that did not fail (it is done, still at work, or was stopped) ends the search, because the agent went on from whatever
/// broke before it and that is old news. A call that was refused before it ran (it failed with no code and printed nothing: a wrong argument,
/// an unknown tool) never was a command that ended, so it is not offered, and a tool that failed and is no command (a read) is no error to
/// add; the search goes past both, since the command before them is still the last that broke. The code is the tool's own, or none.
pub(super) fn offered_error(items: &[Item]) -> Option<FailedRun> {
    for tool in items.iter().rev().filter_map(|item| if let Item::Tool(tool) = item { Some(tool) } else { None }) {
        if tool.state != chat::ToolState::Failed {
            return None;
        }
        let code = tool.details.iter().find_map(|detail| if let chat::Detail::Exit(code) = detail { Some(*code) } else { None });
        let printed = tool.details.iter().chain(&tool.whole).any(|detail| matches!(detail, chat::Detail::Output(_)));
        let ran = code.is_some() || printed;
        if !ran || (tool.kind != "execute" && code.is_none()) {
            continue;
        }
        let (_, said) = chat_tools::words(tool, tool.state);
        let command = if said.trim().is_empty() { tool.title.trim() } else { said.trim() };
        if !command.is_empty() {
            return Some((command.to_string(), code));
        }
    }
    None
}

/// How many different names `derive_suggestions` asks the disk about, in one look, whether the file that a call named is there. The calls are read from the last,
/// and an agent on another computer, or whose files were taken away since, names files that are not there: with no end to the asking, the look
/// went back over ALL the calls of the turn on every update of the Thread, two or three `stat`s a call, and at 6,000 rows it was half of what
/// the main thread did (b453). The files of the last 24 names are the recent ones; what lies behind them is not looked for.
const MOST_LOOKS: usize = 24;

/// How many times at the most the calls name a file in one look, the same name over again or not: an agent that asks again and again for one file that is not there is
/// one name, and must not make the look go back over all the calls of the turn either.
const MOST_NAMED: usize = 8 * MOST_LOOKS;

/// Whether `candidate`, a path that a call named, is a file that is there: where the file is is `file_named`, the rule that every chip of the files that the field offers is drawn and pressed by. The disk is not asked about a
/// share or a device of Windows that the folder is not on, nor about a path that is not whole where there is no folder: the path is what an agent wrote, and to ask is to go to the network with the name of the person (and to
/// wait for it, on the thread of the window).
pub(super) fn is_a_file_here(candidate: &str, cwd: Option<&Path>) -> bool {
    file_named(candidate, cwd).is_some_and(|whole| whole.is_file())
}

/// The files that the calls of `log` named and that `is_file` says are there, newest first and three at the most. `is_file` is told every name that the look would ask the disk about, and is told
/// no more than `MOST_LOOKS` different ones (nor `MOST_NAMED` in all).
fn named_files(log: &chat::ChatLog, is_file: &mut dyn FnMut(&str) -> bool) -> Vec<String> {
    // The agent's own files are told from a relative path by the folder as a path of the disk, not by the words (`~/proj`) that the Thread says (b760 and b724 met in r175).
    let own_folder = super::govern::folder_of(&log.cwd);
    let (named, different) = (std::cell::Cell::new(0usize), std::cell::Cell::new(0usize));
    let seen = std::cell::RefCell::new(std::collections::HashSet::<String>::new());
    let mut ask = |candidate: &str| {
        named.set(named.get() + 1);
        if seen.borrow_mut().insert(candidate.to_string()) {
            different.set(different.get() + 1);
        }
        is_file(candidate)
    };
    // One file may be named by its whole path and by the end of it (`src/a.rs`, with the slash that an agent writes on any system). The end is told by the folders and the name, not by the letters of the
    // words, so that it is the end of the path where the system's slash is the other one (`Path::ends_with`).
    let same_file = |a: &str, b: &str| {
        a == b
            || (Path::new(a).file_name() == Path::new(b).file_name()
                && (a.ends_with(b) || b.ends_with(a) || Path::new(a).ends_with(b) || Path::new(b).ends_with(a)))
    };
    let mut files: Vec<String> = Vec::new();
    for item in log.items.iter().rev() {
        let Item::Tool(tool) = item else { continue };
        // What this call has been asked about already: its file is both a detail and the first word of what the row says.
        let mut asked: Vec<&str> = Vec::new();
        for detail in &tool.details {
            if let Detail::File(path) = detail {
                let p = path.trim();
                // The agent's own files (its plan, its notes) are not what a person is offered to attach again: told by the words of the path alone (`is_agents_own_by_words`), because this is asked of every name
                // that the calls mention, at every update of the Thread, and a folder on a share that is slow would hold the update a blink for each of them.
                if files.len() < 3 && !p.is_empty() && !is_agents_own_by_words(p, &own_folder) && !files.iter().any(|existing| same_file(existing, p)) {
                    asked.push(p);
                    if ask(p) {
                        files.push(p.to_string());
                    }
                }
            }
        }
        if matches!(tool.kind.as_str(), "read" | "edit" | "write") && files.len() < 3 {
            let (_, said) = chat_tools::words(tool, tool.state);
            let token = said
                .split_whitespace()
                .next()
                .unwrap_or_default()
                .trim_matches(|c: char| matches!(c, '`' | '\'' | '"' | ',' | ';'));
            // A place in the file after its name (`:12`, `:12:3`) is left out: the first colon that is not the one of a drive (`C:\proj\a.rs:12`).
            let clean = token[..crate::os_paths::position_colon(token).unwrap_or(token.len())].trim();
            if !clean.is_empty()
                && (clean.contains('.') || crate::os_paths::looks_like_a_path(clean))
                && !is_agents_own_by_words(clean, &own_folder)
                && !asked.contains(&clean)
                && !files.iter().any(|existing| same_file(existing, clean))
                && ask(clean)
            {
                files.push(clean.to_string());
            }
        }
        if files.len() >= 3 || different.get() >= MOST_LOOKS || named.get() >= MOST_NAMED {
            break;
        }
    }
    files
}

/// Extracts up to 3 recent file paths from the chat transcript, and the failed command that is still worth adding (`offered_error`).
///
/// The disk is asked ONCE for all the names that the calls offer, the places of the look together (`files_there`): the calls are read twice, the first time for the names, with no file known to be there, and the
/// second for the files, which are then known. A path that is not whole is below the folder of the Thread and below no other (`file_named`), so a Thread whose folder is gone or was never said offers no file that
/// is only known by its name.
pub(super) fn derive_suggestions(log: &chat::ChatLog) -> (Vec<String>, Option<FailedRun>) {
    // The folder as a path of the disk, from the home that `procinfo::home` says (a test pins its own): the words are `~/proj`, no path (`ChatLog::folder`).
    let base = log.folder();
    let mut names: Vec<String> = Vec::new();
    named_files(log, &mut |candidate| {
        if !names.iter().any(|named| named == candidate) {
            names.push(candidate.to_string());
        }
        false
    });
    if names.is_empty() {
        return (Vec::new(), offered_error(&log.items));
    }
    let listed: Vec<&str> = names.iter().map(String::as_str).collect();
    let known: std::collections::HashMap<&str, bool> = listed.iter().copied().zip(files_there(&listed, base.as_deref())).collect();
    let files = named_files(log, &mut |candidate| known.get(candidate).copied().unwrap_or(false));
    (files, offered_error(&log.items))
}

/// What the field says before anything is written in it: what it is for, and what can be asked for while writing (the files of the
/// project, where the agent is on this computer; the commands that the agent has). A narrow Thread says less, so that the words are whole
/// and never end in the middle of a letter at the card's edge (`build158`): the class is the pane's, so a `Wide` one says all of them (its Thread is
/// 394 points or more), a `Medium` one the files and not the commands (the longest words are 280 points and need a Thread of about 332, and a
/// Medium pane holds Threads from 254), and a `Small` or `Tiny` one only what the field is for.
pub(super) fn hint_words(commands: bool, files: bool, class: Class) -> String {
    match (files && class >= Class::Medium, commands && class >= Class::Wide) {
        (false, false) => tr!("Ask anything").to_string(),
        (true, false) => tr!("Ask anything, @ for files").to_string(),
        (false, true) => tr!("Ask anything, / for commands").to_string(),
        (true, true) => tr!("Ask anything, @ for files, / for commands").to_string(),
    }
}

/// What the empty field says by what the Thread is doing: the words of a follow-up input, which says how the next message goes. The first message of a
/// Thread keeps `hint_words` (what the field is for, and what can be asked for while writing). After it: while the agent works and the message is taken
/// into the turn (`steers`: `send_ways`, the key that steers), `Steer without interrupting`; at rest, and while the agent works and the message would
/// only wait for the turn to end, `Send follow-up`. `history` is whether a message of the person's is in the Thread already.
///
/// The words stay whole, by the class that `hint_words` keeps them whole by (`ChatView::hint_class` says which class the room allows): a class under
/// Medium has the short forms, `Steer` and `Follow up`, which are the longest that the narrowest row holds (`tests/field_words.rs` measures them).
pub(super) fn field_words(history: bool, working: bool, steers: bool, commands: bool, files: bool, class: Class) -> String {
    let whole = class >= Class::Medium;
    match (working, steers) {
        (true, true) if whole => tr!("Steer without interrupting").to_string(),
        (true, true) => tr!("Steer").to_string(),
        (true, false) => follow_up_words(whole),
        (false, _) if history => follow_up_words(whole),
        (false, _) => hint_words(commands, files, class),
    }
}

/// The words of a message that goes after another: whole, or the short form of a narrow field.
fn follow_up_words(whole: bool) -> String {
    if whole { tr!("Send follow-up").to_string() } else { tr!("Follow up").to_string() }
}

/// The face of an agent: its logo when it is a program that is known, else its letters.
pub(super) fn agent_face(who: &str) -> widgets::Face {
    match crate::mark::auto_logo(who) {
        Some(logo) => widgets::Face::Logo(logo),
        None => widgets::Face::Initials(crate::rail::monogram(who)),
    }
}

/// How wide the list of a setting's own chip may be in the Thread of `view`: the pane's room where the pane is under 300 points (`model_menu::room_of`), as the
/// model's menu and the lists beside its rows are held to it (`build160_thread_narrow_rest` item 8, b973); none for any other pane, and for one that no frame has
/// measured yet. Read when the list is built, which is when it opens.
fn menu_room(view: &WeakEntity<ChatView>, cx: &App) -> Option<f32> {
    model_menu::room_of(view.upgrade().and_then(|chat| chat.read(cx).rest.marks.pane_span()))
}

/// `menu_room`, and where the pane is wide enough not to give one (300 points and more) the window less the margin that a menu keeps from each of its sides. A note on ONE line makes a menu
/// as wide as its words up to the widest it may be, so in a window narrower than that (a pane of 300 points in a window of 350) the menu would stand out of it where a note that wrapped never did.
fn menu_room_in(view: &WeakEntity<ChatView>, window: &Window, cx: &App) -> Option<f32> {
    menu_room(view, cx).or_else(|| Some(f32::from(window.bounds().size.width) - 2.0 * crate::controls::SM))
}

/// The menu of an option that has none of its own (the sandbox, how the agent asks, Fast mode, what an agent adds), which says each thing
/// once. A choice among values has its name at the head and, under it, what the option is for in the agent's words (`OtherControl::note`,
/// the one head note); then its values, the one that is in use checked, each with a note of its own only where the agent gave it one that
/// is not the option's and not another row's (`chat_options::notes_of`), on one line and cut short where it is long. A plain on/off is one
/// row, a switch with the option's own words and what it is for under them. A value is named `chat-setting-{id}-{value}` for a script to
/// choose it by, and the row of a switch `chat-setting-{id}-switch`. In a pane under 300 points the menu is as wide as the pane's room at most (`menu_room`).
/// (The model has a menu of its own with how much it thinks in it and Fast mode, `model_menu`, and the mode has the one of its kind, `mode_menu`.)
#[inline(never)]
pub(super) fn other_menu(
    control: &chat_options::OtherControl,
    live: LiveTheme,
    view: &WeakEntity<ChatView>,
) -> impl Fn(PopupMenu, &mut Window, &mut Context<PopupMenu>) -> PopupMenu + 'static {
    let control = control.clone();
    let view = view.clone();
    move |mut menu, _, cx| {
        let room = menu_room(&view, cx);
        let look = mode_rows::look_for(&view, cx);
        menu = menu.min_w(px(model_menu::within(260.0, room))).max_w(px(model_menu::within(OTHER_MENU_MAX, room))).max_h(px(360.0)).scrollable(true);
        match &control.kind {
            chat_options::OtherKind::Switch { .. } => {
                if let Some(row) = switch_row(&view, &control, live.clone()) {
                    menu = menu.item(row);
                }
            }
            chat_options::OtherKind::Values if !control.rows.is_empty() => {
                menu = menu.item(PopupMenuItem::label(SharedString::from(control.name.clone())));
                if let Some(note) = &control.note {
                    menu = menu.item(head_note(&control.id, note, room, live.clone()));
                }
                for row in &control.rows {
                    menu = menu.item(value_item(&view, &control.id, &row.value, &row.title, row.note.as_deref().unwrap_or(""), row.current, room, look, live.clone()));
                }
            }
            chat_options::OtherKind::Values => {}
        }
        menu
    }
}

/// What an option is for, under its name at the head of its menu: small, in the faint colour, as long as it is on as many lines, and no
/// row (it cannot be chosen). It is told how wide it may be, as the notes of the other menus are (`note_item`): the menu's widest, or the pane's `room`
/// in a pane under 300 points (`menu_room`). Named `chat-menu-{id}-note`.
pub(super) fn head_note(id: &str, note: &str, room: Option<f32>, live: LiveTheme) -> PopupMenuItem {
    let (key, note) = (format!("chat-menu-{id}-note"), SharedString::from(note.to_string()));
    crate::controls::menu_item(move |_, _| {
        let theme = live.get();
        // The least width of text that wraps is all of its words as one line, clamped by the widest the note may be: the list puts a `flex_1()` with `min-width: auto` round an
        // element row, so the note floored the list at its widest, 276 points, in a Thread of 226. Told the room's width it is never wider than the list (b995).
        let words = div()
            .w_full()
            .min_w_0()
            .max_w(px(model_menu::within(OTHER_MENU_MAX, room) - MENU_ROW_AROUND))
            .text_size(px(META))
            .line_height(px(MENU_SMALL_LINE))
            .text_color(theme.text_faint)
            .child(note.clone());
        named(words, {
            let key = key.clone();
            move || key.clone()
        })
    })
    .disabled(true)
}

/// The row of an option that is a plain on/off, for the menu that has it (the list of the option's own chip and behind the three dots): how it is now, and for a click the other of its two values.
/// An option of another kind has none.
pub(super) fn switch_row(view: &WeakEntity<ChatView>, control: &chat_options::OtherControl, live: LiveTheme) -> Option<PopupMenuItem> {
    let chat_options::OtherKind::Switch { on, on_value, off_value } = &control.kind else { return None };
    Some(switch_item(view, control, *on, if *on { off_value } else { on_value }, live))
}

/// The row of an option that is a plain on/off: its name on one line and, under it, what it is for in the agent's words (said here once,
/// and not again by an On and an Off), and at the right a switch that shows how it is now. A click on the row sends the other value
/// (`next`) and shuts the menu, as a click on any row does. Named `chat-setting-{id}-switch`, its parts `chat-menu-{id}-switch-title`,
/// `-note` and `-track`.
pub(super) fn switch_item(view: &WeakEntity<ChatView>, control: &chat_options::OtherControl, on: bool, next: &str, live: LiveTheme) -> PopupMenuItem {
    let (view, id, next) = (view.clone(), control.id.clone(), next.to_string());
    crate::controls::menu_item(switch_element(control, on, live)).on_click(move |_, _, cx| {
        // A switch (Fast mode and the like) is said by its own row and by `/fast`; the Thread keeps no note of it from here.
        view.update(cx, |this, cx| this.set(id.clone(), next.clone(), None, cx)).ok();
    })
}

/// What the row of a switch draws, without the menu's item round it (`switch_item`).
pub(super) fn switch_element(control: &chat_options::OtherControl, on: bool, live: LiveTheme) -> impl Fn(&mut Window, &mut App) -> Div + 'static {
    let key = format!("chat-setting-{}-switch", control.id);
    let stem = format!("chat-menu-{}-switch", control.id);
    let (title, note) = (SharedString::from(control.name.clone()), control.note.clone().map(SharedString::from));
    move |_, _| {
        let theme = live.get();
        let title = named(div().text_size(px(MENU_WORDS)).line_height(px(MENU_WORDS_LINE)).text_color(theme.text).child(title.clone()), {
            let stem = stem.clone();
            move || format!("{stem}-title")
        });
        let note = note.clone().map(|note| {
            let stem = stem.clone();
            named(
                div().w_full().min_w_0().max_w(px(OTHER_MENU_MAX - MENU_ROW_AROUND - SWITCH_W - S2)).text_size(px(META)).line_height(px(MENU_SMALL_LINE)).text_color(theme.text_dim).child(note),
                move || format!("{stem}-note"),
            )
        });
        let track = named(switch_look(on, theme).mt(px((MENU_WORDS_LINE - SWITCH_H) / 2.0)), {
            let stem = stem.clone();
            move || format!("{stem}-track")
        });
        let row = div()
            .w_full()
            .min_h(px(MENU_ROW))
            .py(px(S1))
            .flex()
            .items_start()
            .gap(px(S2))
            .text_color(theme.text)
            .child(div().flex_1().min_w_0().flex().flex_col().child(title).children(note))
            .child(track);
        named(row, {
            let key = key.clone();
            move || key.clone()
        })
    }
}

/// A switch as Settings draws the small one, for a row that is clicked as a whole: a well with a lit thumb at its left where it is off, the
/// deep accent with a white thumb at its right where it is on (`design` and `theme::library_colors`: what is on is the accent made deep).
pub(super) fn switch_look(on: bool, theme: Theme) -> Div {
    let thumb = SWITCH_H - 2.0 * SWITCH_INSET;
    let track = div().flex_none().w(px(SWITCH_W)).h(px(SWITCH_H)).shaped(Form::Switch).p(px(SWITCH_INSET)).flex().items_center();
    if on {
        track.bg(theme.pick).justify_end().child(widgets::dot(theme.on_pick, thumb))
    } else {
        track.bg(theme.sunken).child(widgets::dot(theme.text_faint, thumb))
    }
}

/// The menu of the mode. Each value is a row of the kit of cards (`mode_rows`): the picture of its kind (the agent's card says which mode is which kind, `vendors::mode_look`; a
/// mode it does not name is a quiet dot) and its name on one line, and under the name, in the same column, as far as the agent has words for it, what it means in small print on
/// ONE line, cut with an ellipsis where it is longer than the menu has room for: the menu is as wide as its longest note takes (`MODE_MENU_MIN` to `MODE_MENU_MAX`, and as wide as
/// the pane's room at most in a pane under 300 points, and as the window leaves it: `menu_room_in`).
/// It has no title: the chip says what it is. A value is named `chat-setting-{id}-{value}`, as it is in every menu of a setting.
#[inline(never)]
pub(super) fn mode_menu(
    control: &chat_options::ModeControl,
    live: LiveTheme,
    view: &WeakEntity<ChatView>,
) -> impl Fn(PopupMenu, &mut Window, &mut Context<PopupMenu>) -> PopupMenu + 'static {
    let control = control.clone();
    let view = view.clone();
    move |mut menu, window, cx| {
        let room = menu_room_in(&view, window, cx);
        menu = menu.min_w(px(model_menu::within(MODE_MENU_MIN, room))).max_w(px(model_menu::within(MODE_MENU_MAX, room))).max_h(px(360.0)).scrollable(true);
        // What kind each mode is comes from the agent's card (`mode_rows::look_for`), read once when the menu opens.
        let look = mode_rows::look_for(&view, cx);
        for row in &control.rows {
            menu = menu.item(mode_item(&view, &control.id, row, look, room, live.clone()));
        }
        menu
    }
}

/// The colour of the dot before a mode in its menu: what the chip of the mode says by its lead (`mode_lead`). A mode that asks has a dot
/// that is not seen (its place is kept, so that the names stand in one line), one that edits without asking has the quiet marker of its
/// chip, and one that does what it likes the colour of a warning.
pub(super) fn mode_dot(value: &str, name: &str, theme: Theme) -> gpui_kit::Hsla {
    match mode_lead(value, name) {
        ModeLead::Nothing => gpui_kit::transparent_black(),
        ModeLead::Mark => theme.text_dim,
        ModeLead::Shield => theme.warn,
    }
}

/// A value of the mode, as a row of the kit of cards (`mode_rows`): a picture of its kind before its name (a dot where the agent's card names none), the name on one line
/// and under it what the agent says it means. The lead is in the middle of the line of the name, not of the row; the note begins where the name does and is as wide as the menu
/// lets it be (it is told how wide, as the note under the levels is: see `note_item`). The parts are `chat-menu-{id}-{value}-dot` (the lead), `-title` and `-note`: under
/// `chat-menu-`, which the chat forgets when it is drawn (see `render`), so that a shut menu leaves no box of its parts, and not under `chat-setting-`, which is the
/// rows' (a script counts the rows of a menu by that beginning).
pub(super) fn mode_item(view: &WeakEntity<ChatView>, id: &str, row: &chat_options::ModeRow, look: crate::vendors::ModeLook, room: Option<f32>, live: LiveTheme) -> PopupMenuItem {
    let (view, id) = (view.clone(), id.to_string());
    let current = row.current;
    let value = row.value.clone();
    let called = chat::setting_notes::Called { what: chat::setting_notes::WHAT_MODE, title: row.title.clone() };
    let elem = mode_rows::mode_row_element(&id, row, look, room, live);
    crate::controls::menu_item(elem)
        .checked(current)
        .on_click(move |_, _, cx| {
            view.update(cx, |this, cx| this.set(id.clone(), value.clone(), Some(called.clone()), cx)).ok();
        })
}

/// A value in the menu of a setting that has none of its own: its words, and in small print under them what the agent says it means (one
/// line, cut short where it is long: it never runs against the edge of the menu, see `value_note`), a check where it is the one in use, and
/// `chat-setting-{id}-{value}` for a script to choose it by. A click asks the agent to change the setting `id` to it. `room` is the pane's room
/// for a menu in a pane under 300 points (`menu_room`), none for any other. The sandbox and the approval of an agent are rows of the kit of cards with the picture of the
/// kind that the card names for the value (`mode_rows::value_row_element`, `look`), as the mode's rows are; every other setting keeps its plain words.
#[allow(clippy::too_many_arguments)]
pub(super) fn value_item(view: &WeakEntity<ChatView>, id: &str, value: &str, title: &str, note: &str, current: bool, room: Option<f32>, look: crate::vendors::ModeLook, live: LiveTheme) -> PopupMenuItem {
    let key = format!("chat-setting-{}-{}", id, crate::probe::slug(value, || "value".to_string()));
    let (view, id, value) = (view.clone(), id.to_string(), value.to_string());
    // A note that says what the title says is no note; the one that is, is cut once here and not at every frame.
    let note = (!note.is_empty() && note != title).then(|| value_note(note, room));
    if mode_rows::says_how_far(&id) {
        let element = mode_rows::value_row_element(&id, &value, title, note, look, room, live);
        return crate::controls::menu_item(element).checked(current).on_click(move |_, _, cx| {
            view.update(cx, |this, cx| this.set(id.clone(), value.clone(), None, cx)).ok();
        });
    }
    let title = title.to_string();
    crate::controls::menu_item(move |_, _| {
        let theme = live.get();
        let column = div()
            .w_full()
            .flex()
            .flex_col()
            .gap(px(1.0))
            .text_color(theme.text)
            .child(div().text_size(px(12.5)).text_color(theme.text).truncate().child(SharedString::from(title.clone())))
            .when_some(note.clone(), |this, note| {
                this.child(div().w_full().min_w_0().text_size(px(11.0)).text_color(theme.text_dim).truncate().child(SharedString::from(note)))
            });
        named(column, {
            let key = key.clone();
            move || key.clone()
        })
    })
    .checked(current)
    .on_click(move |_, _, cx| {
        // The values of the other settings (the sandbox, the approval ...) leave no note in the Thread: only the model, how much it thinks, its window and the mode do.
        view.update(cx, |this, cx| this.set(id.clone(), value.clone(), None, cx)).ok();
    })
}

/// What a value's note says under its words in the list of an option (`value_item`): on ONE line, cut with an ellipsis between whole clusters where it is long
/// (`short`: `MENU_NOTE_WORDS` letters), and in a pane under 300 points cut again to what the room of the pane holds beside the padding of a row and the place of its
/// check (`newroom::menus::on_one_line`): a line that does not wrap is as wide as it is and the list could not hold it in a room that is narrower (b995).
pub(super) fn value_note(note: &str, room: Option<f32>) -> String {
    let note = short(note, MENU_NOTE_WORDS);
    match room {
        Some(room) => newroom::menus::on_one_line(&note, model_menu::within(OTHER_MENU_MAX, Some(room)) - MENU_ROW_AROUND),
        None => note,
    }
}

/// A value in the list of the model, of how much it thinks or of the window, on ONE line: its name at 12.5, a brain after it where the
/// model thinks (the agent's own say, `ModelRow::thinks`), and what the agent says it means as the tooltip of the row, never a second
/// line. The row is as high as every row of a menu is, whatever is said of it. Named `chat-setting-{id}-{value}`, and its parts
/// `chat-menu-{id}-{value}-title` and `-brain` (forgotten with the menu: see `mode_item`), for a script to choose it by. It is drawn in
/// `live` on every frame.
#[cfg(test)]
pub(super) fn choice_row_element(
    id: &str,
    value: &str,
    title: &str,
    tip: Option<&str>,
    thinks: bool,
    live: LiveTheme,
) -> impl Fn(&mut Window, &mut App) -> gpui::Stateful<Div> + 'static {
    choice_row_marked(id, value, title, tip, thinks, model_marks::Lead::Nothing, None, None, live)
}

/// What a row says on a line of its own under its name where another row of its list has the same name (`model_menu::repeats`): the words that tell it from
/// that row, the name that a script reads them by (`chat-menu-{id}-{value}-id`) and their ink. The line has the whole width of the row, so a name that takes the
/// row as far as it goes leaves the second text its own line to be said on (b1889: three rows of one long name were three rows with nothing to tell them apart).
#[derive(Clone)]
pub(super) struct SecondLine {
    pub(super) words: SharedString,
    pub(super) probe: String,
    pub(super) ink: gpui::Hsla,
}

/// What a model's row says at its right end, on the line of its name: the levels of effort that the agent says the model has (`Low to Max`, `chat_options::ModelRange`), at the size of a second
/// text and in the ink that is read to choose by. The room it takes is taken off the name's (`model_menu::side_row`), so a long name is cut before it, and the name that a script reads it by is
/// `chat-menu-{id}-{value}-efforts`.
#[derive(Clone)]
pub(super) struct Trailing {
    pub(super) words: SharedString,
    pub(super) probe: String,
    pub(super) ink: gpui::Hsla,
}

/// The same row with the mark of the company that made the model (`model_marks`) before its name, where there is one: a logo of the one-colour
/// set, drawn in the dim ink of the window so that it follows the theme as a glyph does, and named `chat-menu-{id}-{value}-mark-{company}` (and
/// `chat-model-mark-{company}` for a script that only wants to know the company is there). A row of a list that has marks and has none of its own
/// keeps the empty place of one, so that the names stand in one column; a row of a list with no marks is the row as it was. A row that has a `second` text is
/// two lines, the name and under it that text, with the mark at the left and the brain after the name; every other row is the one line it always was. A row that has a `trailing` text says it
/// at its right end on the line of the name (the levels of a model, `Trailing`), whatever else the row has.
#[allow(clippy::too_many_arguments)]
pub(super) fn choice_row_marked(
    id: &str,
    value: &str,
    title: &str,
    tip: Option<&str>,
    thinks: bool,
    lead: model_marks::Lead,
    second: Option<SecondLine>,
    trailing: Option<Trailing>,
    live: LiveTheme,
) -> impl Fn(&mut Window, &mut App) -> gpui::Stateful<Div> + 'static {
    let slug = crate::probe::slug(value, || "value".to_string());
    let key = format!("chat-setting-{id}-{slug}");
    // The parts are named for the setting they are in as well as for the value: a level of `default` is not the model `default`.
    let stem = format!("chat-menu-{id}-{slug}");
    let (title, tip) = (SharedString::from(title.to_string()), tip.map(str::to_string));
    move |_, _| {
        let theme = live.get();
        let lead = match lead {
            model_marks::Lead::Mark(provider, logo) => {
                let (stem, company) = (stem.clone(), provider.key());
                // The mark of the company is a picture beside words: the small size of the ladder.
                let drawn = div()
                    .flex_none()
                    .size(px(crate::controls::ICON_SMALL))
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(glyph(logo, crate::controls::ICON_SMALL, theme.text_dim));
                Some(named(named(drawn, move || format!("{stem}-mark-{company}")), move || format!("chat-model-mark-{company}")).into_any_element())
            }
            model_marks::Lead::Place => Some(div().flex_none().size(px(crate::controls::ICON_SMALL)).into_any_element()),
            model_marks::Lead::Nothing => None,
        };
        let words = named(div().min_w_0().text_size(px(MENU_WORDS)).text_color(theme.text).truncate().child(title.clone()), {
            let stem = stem.clone();
            move || format!("{stem}-title")
        });
        let brain = named(div().flex_none().size(px(BRAIN_SIZE)).child(glyph(BRAIN, crate::controls::ICON_SMALL, theme.text_faint)), {
            let stem = stem.clone();
            move || format!("{stem}-brain")
        });
        let row = div()
            .id(SharedString::from(key.clone()))
            .w_full()
            .min_h(px(MENU_ROW))
            .flex()
            .items_center()
            .gap(px(S2 - 2.0))
            .text_color(theme.text)
            .children(lead);
        let row = match second.clone() {
            Some(SecondLine { words: said, probe, ink }) => {
                let first = div().min_w_0().flex().items_center().gap(px(S2 - 2.0)).child(words).when(thinks, |this| this.child(brain));
                let under = named(div().min_w_0().truncate().text_size(px(META)).line_height(px(MENU_SMALL_LINE)).text_color(ink).child(said), move || probe.clone());
                row.child(div().min_w_0().flex().flex_col().py(px(S1 / 2.0)).child(first).child(under))
            }
            None => row.child(words).when(thinks, |this| this.child(brain)),
        };
        let row = match trailing.clone() {
            // The room that the line has left is a spacer's, so that the levels stand against the right end of the row: a star after them (`model_stars::with_star`) asks for the room by an
            // auto margin too, and two such margins would share it and leave the levels half way.
            Some(Trailing { words: said, probe, ink }) => row
                .child(div().flex_1().min_w_0())
                .child(named(div().flex_none().text_size(px(META)).text_color(ink).child(said), move || probe.clone())),
            None => row,
        };
        let row = row.when_some(tip.clone(), |this, tip| this.tooltip(widgets::tip_of(tip, None, theme)));
        named(row, {
            let key = key.clone();
            move || key.clone()
        })
    }
}

/// A label among the rows of a menu (the name of a group of models, the label of the levels): small, in the faint colour, on the line of a
/// row, and no row: it is not lit when it is pointed at, the arrows go over it and a click on it does nothing. Named `key`.
pub(super) fn quiet_label(words: &str, key: String, live: LiveTheme) -> PopupMenuItem {
    crate::controls::menu_item(quiet_label_element(words, key, live)).disabled(true)
}

/// The element closure of a quiet label in a menu, drawn in `live` on every frame.
pub(super) fn quiet_label_element(words: &str, key: String, live: LiveTheme) -> impl Fn(&mut Window, &mut App) -> Div + 'static {
    let words = SharedString::from(words.to_string());
    move |_, _| {
        let theme = live.get();
        named(div().w_full().text_size(px(META)).text_color(theme.text_faint).child(words.clone()), {
            let key = key.clone();
            move || key.clone()
        })
    }
}

/// A line of small print among the values of a menu that is not one of them and cannot be chosen: what the agent does not say, in
/// Cursio's words. It is as long as it is, on as many lines: the menu is at most 340 pt wide and its rows keep 44 pt of that for their
/// padding and the place of a check, so the words are told how wide they may be, or a line that is a little too long for the menu is
/// not wrapped but cut off at its edge.
pub(super) fn note_item(note: &str, live: LiveTheme) -> PopupMenuItem {
    let note = note.to_string();
    crate::controls::menu_item(move |_, _| {
        let theme = live.get();
        let words = div()
            .w_full()
            .min_w_0()
            .max_w(px(MODEL_MENU_MAX - MENU_ROW_AROUND))
            .text_size(px(META))
            .line_height(px(MENU_SMALL_LINE))
            .text_color(theme.text_faint)
            .child(SharedString::from(note.clone()));
        named(words, || "chat-model-levels-note".to_string())
    })
    .disabled(true)
}

/// A file that a turn changed, as the card at the end of the turn lists it: where it is, how many lines went in and how many came out of
/// it in all the changes of the turn, and what the changes were.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Edited {
    pub(super) path: String,
    pub(super) added: usize,
    pub(super) removed: usize,
    pub(super) lines: Vec<Detail>,
}

#[cfg(test)]
thread_local! {
    /// How many files of the list `turn_edits` makes were looked at to find where a path stands in it, for a test to count (`tests::big_turn`):
    /// a path is found with one look, and not by comparing it with every file that comes before it.
    pub(super) static FILES_LOOKED_AT: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// Where the turn that ends before `end` begins. After a footer it is the row after the FIRST message of the person that came after that footer and is not waiting for its turn: a message that the
/// person sends into a turn that is at work and that the agent takes in is a part of that turn (`chat::run_of`), and what the agent did before it is what the card at the end lists and what the
/// checkpoint of the turn, which was taken when the first message began it, puts back. A turn that the agent goes on with by itself has no message after the footer before it: it begins there, and
/// is not the turn that the footer ended. Where no footer comes before it (the first turn of a Thread, or one that follows what was told again from a session, which has none) the turn begins after
/// the last message of the person that is not waiting for its turn. The end of the items stands for the end of a turn too, and the footer that is last of them is that turn's own.
pub(super) fn turn_start(items: &[Item], end: usize) -> usize {
    let before = if end >= items.len() && matches!(items.last(), Some(Item::Footer { .. })) { items.len() - 1 } else { end };
    match items[..before].iter().rposition(|item| matches!(item, Item::Footer { .. })) {
        Some(footer) => {
            let from = footer + 1;
            items[from..end].iter().position(|item| matches!(item, Item::User { queued: false, .. })).map_or(from, |at| from + at + 1)
        }
        None => items[..end].iter().rposition(|item| matches!(item, Item::User { queued: false, .. })).map_or(0, |at| at + 1),
    }
}

/// Whether the turn that the footer at `footer` ends changed a file the card at its end would list: `!turn_counts(..).is_empty()` and `!turn_edits(..).is_empty()` without the lists. The
/// window asks it in every frame for each end of a turn in sight, and a turn of two thousand changes answered by the first of them: what the lists cost (a walk over the whole turn, a copy of
/// every line of it, a look at each path) was a third of a frame in a Thread of one long turn.
pub(super) fn turn_touches_files(items: &[Item], footer: usize, cwd: &str) -> bool {
    let end = footer.min(items.len());
    items[turn_start(items, end)..end].iter().any(|item| {
        let Item::Tool(tool) = item else { return false };
        tool.details.iter().any(|detail| {
            let Detail::File(path) = detail else { return false };
            #[cfg(test)]
            FILES_LOOKED_AT.with(|looks| looks.set(looks.get() + 1));
            !is_agents_own(path, cwd)
        })
    })
}

/// How many files of the folder `root` the card at the end of the turn that the footer at `footer` ends lists, counted as `turn_counts` counts them, and no more than `most`: the walk stops when
/// that many are found, so that a turn whose edits changed all the files it changed is not read to its end. A path is read from `cwd` where it is not whole, and where either is not known a file is
/// taken to lie in the folder (the slots are made with no folder of the Thread, `list_slots::end_is_bare`).
pub(super) fn turn_listed_up_to(items: &[Item], footer: usize, cwd: &str, root: &str, most: usize) -> usize {
    let end = footer.min(items.len());
    let mut listed: std::collections::HashSet<&str> = std::collections::HashSet::new();
    for item in &items[turn_start(items, end)..end] {
        let Item::Tool(tool) = item else { continue };
        for detail in &tool.details {
            if let Detail::File(path) = detail
                && !is_agents_own(path, cwd)
                && lies_under(root, cwd, path)
                && listed.insert(path.as_str())
                && listed.len() >= most
            {
                return listed.len();
            }
        }
    }
    listed.len()
}

/// Whether the file `path` of a tool lies in the folder `root` of the checkpoints. A relative path is read from `cwd`; a file whose place cannot be told is taken to lie there.
fn lies_under(root: &str, cwd: &str, path: &str) -> bool {
    let path = std::path::Path::new(path);
    if root.is_empty() {
        return true;
    }
    if path.is_absolute() {
        return path.starts_with(root);
    }
    cwd.is_empty() || std::path::Path::new(cwd).join(path).starts_with(root)
}

/// `turn_edits` for the rows of a Thread, kept until they change (`Rows::memo_for`): the card of an end of a turn in sight is asked for in every frame, and a long turn was walked and its
/// lines copied in each of them. What is handed on is shared and is not to be changed.
pub(super) fn turn_edits_kept(rows: &crate::chat::filed_rows::Rows, footer: usize, cwd: &str) -> std::sync::Arc<Vec<Edited>> {
    rows.memo_for(TURN_EDITS, (footer, cwd.to_string()), |items| turn_edits(items, footer, cwd))
}

/// The name under which `turn_edits_kept` asks the rows.
const TURN_EDITS: &str = "turn_edits";

/// The files that the turn which the footer at `footer` ends changed, in the order they were first changed: a file that was changed
/// more than once is one, with the lines of all the changes. What a change shows of itself is what the agent told (a long change is cut,
/// see `Detail::Cut`, which counts the lines it leaves out), so the counts are of the lines that were told. A file that is the agent's own
/// (the plan that its Plan mode writes into its home folder, `vendors::own_files`) is not the person's work: it is not here, and `cwd`, the
/// folder of the Thread, is what a relative path is told under.
pub(super) fn turn_edits(items: &[Item], footer: usize, cwd: &str) -> Vec<Edited> {
    let end = footer.min(items.len());
    let start = turn_start(items, end);
    let mut files: Vec<Edited> = Vec::new();
    // Where each file stands in `files`, so that a path is found with one look: the card is made again at every frame it is in sight, and a
    // search of the files so far for each path took about 3 ms of a frame at 2,000 files (the same index as `turn_counts` keeps).
    let mut place: HashMap<&str, usize> = HashMap::new();
    for item in &items[start..end] {
        let Item::Tool(tool) = item else { continue };
        let mut at: Option<usize> = None;
        for detail in &tool.details {
            match detail {
                // The lines that come after the agent's own file are its lines: `at` is none, so that none is put on the file before it.
                Detail::File(path) if is_agents_own(path, cwd) => at = None,
                Detail::File(path) => {
                    #[cfg(test)]
                    FILES_LOOKED_AT.with(|looks| looks.set(looks.get() + 1));
                    let found = *place.entry(path.as_str()).or_insert_with(|| {
                        files.push(Edited { path: path.clone(), added: 0, removed: 0, lines: Vec::new() });
                        files.len() - 1
                    });
                    at = Some(found);
                    files[found].lines.push(detail.clone());
                }
                Detail::Added(_) | Detail::Removed(_) | Detail::Same(_) | Detail::Skip(_) | Detail::More(_) | Detail::Cut { .. } => {
                    if let Some(file) = at.and_then(|at| files.get_mut(at)) {
                        match detail {
                            Detail::Added(_) => file.added += 1,
                            Detail::Removed(_) => file.removed += 1,
                            // The words of a cut that left whole files out are of no file that is named: the lines of those are not put on this one.
                            Detail::Cut { added, removed, files: 0 } => (file.added, file.removed) = (file.added + added, file.removed + removed),
                            _ => {}
                        }
                        file.lines.push(detail.clone());
                    }
                }
                _ => {}
            }
        }
    }
    files
}

/// What `turn_edits` tells of each file without the lines that it copies: where the file is, how many lines went in and how many came
/// out, the same files in the same order. It is what tells, at every change of the conversation, whether the card at the end of a
/// turn is as it was: a look at the turn, and no copy of what a long diff shows. The agent's own files are left out as in `turn_edits`.
pub(super) fn turn_counts<'a>(items: &'a [Item], footer: usize, cwd: &str) -> Vec<(&'a str, usize, usize)> {
    let end = footer.min(items.len());
    let start = turn_start(items, end);
    let mut files: Vec<(&str, usize, usize)> = Vec::new();
    let mut place: HashMap<&str, usize> = HashMap::new();
    for item in &items[start..end] {
        let Item::Tool(tool) = item else { continue };
        let mut at: Option<usize> = None;
        for detail in &tool.details {
            match detail {
                Detail::File(path) if is_agents_own(path, cwd) => at = None,
                Detail::File(path) => {
                    at = Some(*place.entry(path.as_str()).or_insert_with(|| {
                        files.push((path.as_str(), 0, 0));
                        files.len() - 1
                    }));
                }
                Detail::Added(_) => {
                    if let Some(at) = at {
                        files[at].1 += 1;
                    }
                }
                Detail::Removed(_) => {
                    if let Some(at) = at {
                        files[at].2 += 1;
                    }
                }
                Detail::Cut { added, removed, files: 0 } => {
                    if let Some(at) = at {
                        files[at].1 += added;
                        files[at].2 += removed;
                    }
                }
                _ => {}
            }
        }
    }
    files
}
/// What is done about a turn that did not end well: the same message is said again.
pub(super) fn retry_button(theme: Theme, view: &WeakEntity<ChatView>, cx: &App) -> AnyElement {
    retry_button_as(false, theme, view, cx)
}

/// `retry_button`, filled as the one thing to do (`primary`, `error_look`) where it is the first way out of the card of a failed turn (`failure_ways`).
pub(super) fn retry_button_as(primary: bool, theme: Theme, view: &WeakEntity<ChatView>, cx: &App) -> AnyElement {
    let view = view.clone();
    // The one chain of every button of a way out (`error_button_as`): it gives the filled one its fill as well as its ink, where the kit alone laid the fill at a fifth of its
    // strength and left the words of `Try again` (the ink of a filled pill) on a washed ground, 2.3 to 1.
    named(
        error_button_as(Button::new("chat-retry").label(tr!(chat_states::words::TRY_AGAIN)), primary, theme, cx)
            .key_context(crate::controls::stop_context("chat-retry"))
            .on_click(move |_: &ClickEvent, _, cx| {
                // The card of a failed turn has done what it was for once the question is said (`error_card`), so the view is drawn again at once.
                view.update(cx, |this, cx| {
                    this.retry(cx);
                    cx.notify();
                })
                .ok();
            }),
        || "chat-retry".to_string(),
    )
    .into_any_element()
}

/// What is done about a turn that the person stopped, besides saying the same message again (b2045): `Continue` goes on from where the agent
/// stopped. The press is the one of the strip that offers it where a restart cut a turn (`ChatView::continue_after_stop`: the agent is told `continue`, and checks
/// whether its last step finished before it goes on); only its place is new, the last `Stopped` line, beside `Try again`. It is the same raised button, with the
/// sign of a play before its word. Named `chat-stopped-continue`.
pub(super) fn continue_button(theme: Theme, view: &WeakEntity<ChatView>, cx: &App) -> AnyElement {
    continue_button_named("chat-stopped-continue", theme, view, cx)
}

/// `continue_button` under the name of the line that has it: the way out of a failed turn that wrote something has the same button, `chat-failed-continue` (b3290), so that a script
/// tells the two lines apart.
pub(super) fn continue_button_named(name: &'static str, theme: Theme, view: &WeakEntity<ChatView>, cx: &App) -> AnyElement {
    continue_button_as(name, false, theme, view, cx)
}

/// `continue_button_named`, filled as the one thing to do (`primary`, `error_look`) where it is the main way out of the card of a failed turn (`failure_ways`).
pub(super) fn continue_button_as(name: &'static str, primary: bool, theme: Theme, view: &WeakEntity<ChatView>, cx: &App) -> AnyElement {
    let view = view.clone();
    named(
        error_button_as(
            Button::new(name).icon(Icon::empty().path(assets::PLAY)).label(SharedString::from(tr!(chat_states::words::CONTINUE).to_string())),
            primary,
            theme,
            cx,
        )
        .key_context(crate::controls::stop_context(name))
            .on_click(move |_: &ClickEvent, _, cx| {
                view.update(cx, |this, cx| this.continue_after_stop(cx)).ok();
            }),
        move || name.to_string(),
    )
    .into_any_element()
}

/// A button of an error row as `retry_button` is: the same raised step of the pane, the same size, nothing that it does yet.
pub(super) fn error_button(button: Button, theme: Theme, cx: &App) -> Button {
    error_button_as(button, false, theme, cx)
}

/// What an error row's pill is filled with: the raised step of the pane or, for the first way out of the card of a failed turn, the fill and the ink of the primary button
/// (`design::primary`), the one bright pill that Cursor's own card has for its one way on (b2587).
fn error_look(primary: bool, theme: &Theme, cx: &App) -> ButtonCustomVariant {
    if primary {
        let fills = crate::design::primary(theme);
        return ButtonCustomVariant::new(cx).color(fills.fill).foreground(fills.ink).hover(fills.hover).active(fills.pressed);
    }
    ButtonCustomVariant::new(cx)
        .color(crate::design::fill(theme, crate::design::Tone::Raised))
        .foreground(theme.text)
        .hover(theme.pill_hover)
        .active(crate::design::press(theme))
}

/// `error_button`, filled as the one thing to do where `primary` (see `error_look`). The kit lays the colour of a custom button on what is under it at a fifth of its
/// strength, so the fill of the one thing to do is given to the button itself as well, and its ink reads on it (it was a washed pill with ink of 1.5 to 1 in Light); the
/// pointed and pressed fills are the variant's, and the kit draws them as they are given (`widgets::on_picked` does the same for a button on a picked card).
pub(super) fn error_button_as(button: Button, primary: bool, theme: Theme, cx: &App) -> Button {
    let look = error_look(primary, &theme, cx);
    let button = pill_shape(button.custom(look)).tab_stop(true);
    if primary { button.bg(crate::design::primary(&theme).fill) } else { button }
}

/// The shape of every pill of a card of the Thread: `PILL` (24) high, the corner of a chip, `S3` at each side of its words, the Thread's small size of words. `Try again` and `Continue` of a failed
/// turn and the three answers of a permission (`Allow`, `Reject`, `Always allow`) are this one shape; what tells them apart is rank, and rank is the fill alone (filled, a step lit, bare).
pub(super) fn pill_shape(button: Button) -> Button {
    button.compact().with_size(Size::XSmall).h(px(PILL)).px(px(S3)).shaped(Form::Chip).text_size(px(THREAD_META))
}

/// The mark of a turn that failed and its ink: the danger tone, and the amber of waiting where it is a limit, which ends by itself or another agent goes on with
/// (`workspace::limit_mark`, the dot and the ring of the pane say the same). Nothing else of a failure is red.
pub(super) fn failure_mark(words: &str, theme: Theme) -> (&'static str, gpui_kit::Hsla) {
    let (icon, danger) = ended(How::Failed, theme);
    if crate::accounts::is_rate_limit_error(chat_states::clean_error_words(words)) { (icon, theme.waiting) } else { (icon, danger) }
}

/// What the newest failed turn says of itself and what can be done about it, for the card over the field (`ChatView::error_card`).
pub(super) struct FailureWays {
    /// The sentence, the ways out as the words know them, and what the program said (`chat_states::plain_error_for`).
    pub(super) plain: chat_states::Plain,
    /// The buttons of the ways out, the first one first.
    pub(super) buttons: Vec<AnyElement>,
    /// `Copy request ID` as a quiet word, where the service gave an id, and `Copy details` where it gave none and the view has a foot to hold it: the press copies the id (if any) with what
    /// goes with it (`chat_msgs::failure_copy`), which has the secrets taken out.
    pub(super) copy_id: Option<AnyElement>,
}

/// The ways out of the newest failed turn, drawn: `Try again`, `Switch model`, `Switch account` or `Sign in`, and the other agent that a limit can be got round with.
/// The first way out is what the failure asks for; where it has a second (a refusal of the agent's provider) it is drawn the same way, after the first. Where the
/// service gave an id of the request, `Copy request ID` is a quiet word that goes at the left of the foot. It is asked while the view is being drawn (the card
/// stands in the foot), so what it needs of the view is read off `this` and never through the view's handle, which cannot be read then.
#[allow(clippy::too_many_arguments)]
#[inline(never)]
pub(super) fn failure_ways(this: &ChatView, ix: usize, words: &str, who: &str, model_setting: Option<chat::Setting>, theme: Theme, view: &WeakEntity<ChatView>, cx: &App) -> FailureWays {
    let next_profile = this.account_to_switch_to(who, cx).map(|p| p.profile);
    // Where no account of the agent is ready, a limit may be got round with another agent that is (`continue_with`): asked of the window for a limit only.
    // A refusal of the agent's provider (`engine::own_log`) is asked the same for its second way out: another agent that is ready.
    let clean = chat_states::clean_error_words(words);
    let next = if next_profile.is_none() && (crate::accounts::is_rate_limit_error(clean) || crate::vendors::own_log::words_of(clean).is_some()) {
        this.next_agent(cx)
    } else {
        None
    };
    let local = this.local;
    let plain = chat_states::plain_here(chat_states::plain_error_for(words, next_profile.as_deref(), next.as_ref().map(|next| next.vendor), crate::limits::now()), who, local);
    let request_id = chat_states::extract_request_id(clean);
    let mut action_els: Vec<AnyElement> = Vec::new();
    // The first way out and, where the failure has one (a refusal of the agent's provider), the second, drawn the same way and in that order.
    // A way to sign in that the agent has is its own screen; an agent with none to go to (one that Cursio does not know, dsh with no
    // `tui` profile) says only what happened, and offers the retry that every line has. Two ways that come to the same are one button.
    let mut offered: Vec<chat_states::Action> = Vec::new();
    // Whether `Try again` is among the ways out: `Continue` goes beside it, and beside no other way (b3290).
    let mut tries_again = false;
    for action in [plain.action.clone(), plain.also.clone()].into_iter().flatten() {
        let action = chat_states::action_here(action, who, local);
        if !offered.contains(&action) {
            offered.push(action);
        }
    }
    // Keep the terminal door and offer the local profile picker for a managed account.
    if local && offered.contains(&chat_states::Action::SignIn) {
        if let Some(product) = crate::sessions::Product::named(who).filter(|product| crate::accounts::PRODUCTS.contains(product)) {
            let settings = chat_states::Action::AgentSettings(product.spec().id);
            if !offered.contains(&settings) {
                offered.push(settings);
            }
        }
    }
    // A press on `Sign in` has gone to sign in, in the agent's own screen or on its page in Settings: what is left is to say the turn again, so `Try again` is offered now, ahead of the sign-in, and `Continue`
    // where the turn had written something. Before the press it is not offered, for it cannot pass until the sign-in is done (b5339).
    let signing_in = this.sign_in_asked.as_ref().is_some_and(|(at, said)| *at == ix && said == words);
    if signing_in
        && !offered.contains(&chat_states::Action::TryAgain)
        && offered.iter().any(|action| matches!(action, chat_states::Action::SignIn | chat_states::Action::AgentSettings(_)))
    {
        offered.insert(0, chat_states::Action::TryAgain);
    }
    // A turn that had written something is gone on from where the agent stopped (`Continue`), which is the one thing to do and the last of the buttons, where the foot puts the main one; `Try again` says the message
    // once more from the beginning and is the raised one beside it.
    let wrote = this.terminal.read(cx).chat().is_some_and(|log| super::failed_continue::wrote_something(&log.items, ix));
    let continues = wrote && offered.contains(&chat_states::Action::TryAgain);
    for action in offered {
        let label = action.label();
        // The first way out is the one thing to do and is the bright pill (`error_look`) unless `Continue` is; the second is the raised pill it was.
        let first = action_els.is_empty() && !continues;
        match action {
            chat_states::Action::SwitchModel => {
                // The menu is the one of the chip of the model: the models that the agent has, without how much it thinks. An agent that
                // has no model to choose has nothing to pick from, and the line then offers what every line does.
                let settings: Vec<chat::Setting> = model_setting.clone().into_iter().collect();
                match chat_options::footer(who, &settings).model.filter(|control| !control.rows.is_empty()) {
                    Some(control) => {
                        let live = this.card_theme.clone();
                        let chip = error_button_as(Button::new(("chat-error-model", ix)).label(label), first, theme, cx)
                            .key_context(crate::controls::stop_context("chat-error-model"))
                            .dropdown_caret(true)
                            .dropdown_framed(Anchor::BottomLeft, model_menu::list_menu(model_menu::Part::Model, &control, live, view));
                        action_els.push(named(div().flex_none().child(chip), || "chat-error-model".to_string()).into_any_element());
                    }
                    None => {
                        tries_again = true;
                        action_els.push(retry_button_as(first, theme, view, cx));
                    }
                }
            }
            chat_states::Action::SwitchAccount { profile } => {
                let view = view.clone();
                action_els.push(
                    named(
                        error_button_as(Button::new(("chat-error-switch-account", ix)).label(label), first, theme, cx).key_context(crate::controls::stop_context("chat-error-switch-account")).on_click(move |_: &ClickEvent, _, cx| {
                            view.update(cx, |this, cx| this.switch_account_and_carry_on(profile.clone(), cx)).ok();
                        }),
                        || "chat-error-switch-account".to_string(),
                    )
                    .into_any_element(),
                );
            }
            chat_states::Action::SignIn => {
                let expected_owner = this.login_owner(cx);
                let (view, said) = (view.clone(), words.to_string());
                action_els.push(
                    named(
                        error_button_as(Button::new(("chat-error-sign-in", ix)).label(label), first, theme, cx).key_context(crate::controls::stop_context("chat-error-sign-in")).on_click(move |_: &ClickEvent, _, cx| {
                            // The card offers `Try again` from now on: the person is gone to sign in, and what is left is to say the turn again.
                            view.update(cx, |this, cx| {
                                if this.login_owner(cx) != expected_owner {
                                    return;
                                }
                                this.remember_login(cx);
                                this.sign_in_asked = Some((ix, said.clone()));
                                cx.emit(ChatEvent::OpenTerminal);
                                cx.notify();
                            })
                            .ok();
                        }),
                        || "chat-error-sign-in".to_string(),
                    )
                    .into_any_element(),
                );
            }
            // What was said is longer than the model takes, and the same would be refused again: the way on is a new session of the agent in this pane, with the summary of this Thread
            // in its field, so that what the work was need not be told again (`new_thread_with_summary`).
            chat_states::Action::NewThread => {
                let view = view.clone();
                action_els.push(
                    named(
                        error_button_as(Button::new(("chat-error-new-thread", ix)).label(label), first, theme, cx).key_context(crate::controls::stop_context("chat-error-new-thread")).on_click(move |_: &ClickEvent, _, cx| {
                            view.update(cx, |this, cx| this.new_thread_with_summary(cx)).ok();
                        }),
                        || "chat-error-new-thread".to_string(),
                    )
                    .into_any_element(),
                );
            }
            // The limit line's own way on: the list of agents' choice for the agent that is ready, which goes on in this pane with the old messages
            // above `Continued with ...` (`Workspace::pick_agent`).
            chat_states::Action::ContinueWith(_) => {
                let (view, id) = (view.clone(), next.as_ref().map(|next| next.id.clone()).unwrap_or_default());
                action_els.push(
                    named(
                        error_button_as(Button::new(("chat-limit-continue", ix)).label(label), first, theme, cx).key_context(crate::controls::stop_context("chat-limit-continue")).on_click(move |_: &ClickEvent, _, cx| {
                            view.update(cx, |_, cx| cx.emit(ChatEvent::PickAgent { id: id.clone(), alt: false })).ok();
                        }),
                        || "chat-limit-continue".to_string(),
                    )
                    .into_any_element(),
                );
            }
            // The sign-in of an agent whose own screen a Thread cannot open is done on its page in Settings, Agents, which opens over this Thread (`Shell::open_agent_settings`).
            chat_states::Action::AgentSettings(vendor) => {
                let expected_owner = this.login_owner(cx);
                let (view, said) = (view.clone(), words.to_string());
                action_els.push(
                    named(
                        error_button_as(Button::new(("chat-error-agent-settings", ix)).label(label), first, theme, cx).key_context(crate::controls::stop_context("chat-error-agent-settings")).on_click(move |_: &ClickEvent, _, cx| {
                            // As `Sign in` does: the card offers `Try again` once the person has gone to sign in on that page.
                            view.update(cx, |this, cx| {
                                if this.login_owner(cx) != expected_owner {
                                    return;
                                }
                                this.remember_login(cx);
                                this.sign_in_asked = Some((ix, said.clone()));
                                cx.emit(ChatEvent::AgentSettings(vendor));
                                cx.notify();
                            })
                            .ok();
                        }),
                        || "chat-error-agent-settings".to_string(),
                    )
                    .into_any_element(),
                );
            }
            chat_states::Action::TryAgain => {
                tries_again = true;
                action_els.push(retry_button_as(first, theme, view, cx));
            }
        }
    }
    // A failed turn that had written something also offers `Continue`, as the line of a stopped turn does: `Try again` says the message once more from the beginning, and `Continue` goes on from
    // where the agent stopped (`continue_after_stop`). A turn that wrote nothing has nothing to go on from, and a failure whose way out is another one (a limit, an account) has none of it.
    if tries_again && wrote {
        action_els.push(continue_button_as("chat-failed-continue", continues, theme, view, cx));
    }
    // The limit line's second, quiet action (b2064): `Resume at 18:40` asks the window to go on by itself when the limit resets, and once it is asked for the line reads
    // `Resuming at 18:40 · Cancel` in the place of its buttons (`resume_at.rs`). Read off `this`, as the rest of this function is: the view cannot be read while it draws.
    match this.resume_line(ix, cx) {
        Some(resume_at::Line::Offer { at, resets_at }) => action_els.push(resume_at::offer_button(ix, &at, resets_at, theme, this, view, cx)),
        Some(resume_at::Line::Armed { at }) => {
            action_els.clear();
            action_els.push(resume_at::armed_line(ix, &at, theme, this, view, cx));
        }
        None => {}
    }
    // The press copies the id with what goes with it (`chat_msgs::failure_copy`), read when it is pressed: the time that it says is the time of the copy.
    // Where the service gave no id the card's foot has the same quiet word as `Copy details`, so that every failure has its words to send on; the line of a turn in a side list (no foot) keeps what it had.
    // The word is `Copied` for a moment after the press, as it is on the buttons of a plan and of a message (`copy_failure`); the box is as wide as the widest of the two words.
    let (copy_name, copy_words) = if request_id.is_some() {
        ("chat-error-copy-request-id", chat_states::words::COPY_REQUEST_ID)
    } else {
        ("chat-error-copy-details", chat_states::words::COPY_DETAILS)
    };
    let copied = says_copied(this.copied, ix, widgets::now());
    let copy_id = (request_id.is_some() || this.draws_foot.get()).then(|| {
        let (raw, agent, view) = (words.to_string(), who.to_string(), view.clone());
        named(
            super::undo::quiet_of(("chat-error-copy-id", ix), &[tr!(copy_words), tr!("Copied")], usize::from(copied), dim(theme))
                .key_context(crate::controls::stop_context(copy_name))
                .on_click(move |_: &ClickEvent, _, cx| {
                    let text = crate::chat_msgs::failure_copy(&raw, &agent, crate::limits::now());
                    view.update(cx, |this, cx| this.copy_failure(ix, text, cx)).ok();
                }),
            || copy_name.to_string(),
        )
        .into_any_element()
    });
    FailureWays { plain, buttons: action_els, copy_id }
}

impl ChatView {
    /// `Copy request ID` and `Copy details` on the card of the failed turn at `ix`: `text` goes to the clipboard and the button says `Copied` for a moment (`COPIED`), as the buttons of a plan and
    /// of a message do. `copied` holds the row and the time; the card reads it as it is drawn, and the word goes back when the time is up.
    pub(super) fn copy_failure(&mut self, ix: usize, text: String, cx: &mut Context<Self>) {
        cx.write_to_clipboard(ClipboardItem::new_string(text));
        self.copied = Some((ix, widgets::now()));
        cx.notify();
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(COPIED).await;
            this.update(cx, |this, cx| {
                if this.copied.is_some_and(|(_, since)| widgets::now().saturating_duration_since(since) >= COPIED) {
                    this.copied = None;
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }
}

/// Whether the copy that the button of the row `ix` made still says so at `now`: `copied` is the row of the last copy and the time it was made (`ChatView::copied`), and the word stays
/// for `COPIED`. A copy of another row says nothing here.
pub(super) fn says_copied(copied: Option<(usize, Instant)>, ix: usize, now: Instant) -> bool {
    copied.is_some_and(|(at, since)| at == ix && now.saturating_duration_since(since) < COPIED)
}

/// The cross of the card over the field that has the way out of a failed turn: the card goes away for that failure and is there again for the next one
/// (`ChatView::dismiss_error`). A quiet round-cornered square, as the cross of every card is. Named `chat-error-card-dismiss`.
pub(super) fn dismiss_error_button(ix: usize, theme: Theme, view: &WeakEntity<ChatView>, cx: &App) -> AnyElement {
    let view = view.clone();
    let mut button = icon_button(("chat-error-card-dismiss", ix), assets::CLOSE, theme, cx).on_click(move |_: &ClickEvent, _, cx| {
        view.update(cx, |this, cx| this.dismiss_error(ix, cx)).ok();
    });
    button.interactivity().tooltip(widgets::tip(tr!("Dismiss"), None, None, theme));
    named(button, || "chat-error-card-dismiss".to_string()).into_any_element()
}

/// The word that opens what the program said of a failure, or shuts it: `more` and `less`, in the quiet ink. The line of the turn and the card over the field
/// each have one, with the name of its own, and both flip the same `err-N` of the turn, so the two say the same. `handle` is the word's stop of the Tab key
/// (`ChatView::stop_handle`), which the caller asks of the view because the card is drawn while the view is being drawn and cannot be read through its handle.
#[inline(never)]
pub(super) fn failure_more(ix: usize, name: &'static str, handle: FocusHandle, expanded: bool, theme: Theme, view: &WeakEntity<ChatView>) -> AnyElement {
    let view = view.clone();
    let label = tr!(if expanded { chat_states::words::LESS } else { chat_states::words::MORE });
    let toggle = div()
        .id((name, ix))
        .flex_none()
        .h(px(PILL))
        .min_w(px(PILL))
        .flex()
        .items_center()
        .cursor_pointer()
        .shaped(Form::Chip)
        .text_size(px(THREAD_META))
        .text_color(dim(theme))
        .lit_shaped(&theme, Lit::Link)
        .child(label)
        .on_click(move |_: &ClickEvent, _, cx| {
            view.update(cx, |this, cx| this.toggle(&format!("err-{ix}"), ix, cx)).ok();
        });
    named(crate::controls::key_stop(toggle, &handle, format!("{name}-{ix}"), &theme), move || format!("{name}-{ix}")).into_any_element()
}

/// How many lines of what the program said the card shows before it cuts them and offers `more`.
pub(super) const ERROR_TEXT_LINES: usize = 3;
/// How high a line of what the program said is drawn, in points.
pub(super) const ERROR_TEXT_LINE: f32 = 18.0;
/// How high what the program said grows when it is open: it scrolls inside the card past that.
pub(super) const ERROR_TEXT_MOST: f32 = 200.0;
/// The widest that a glyph of the mono font is, in ems, for counting lines: over the 0.6 that the fonts of the window have, so that a text is never counted shorter than it is.
const MONO_EM: f32 = 0.64;

/// Whether what the program said takes more lines than the card shows (`ERROR_TEXT_LINES`) where its words are `width` points wide. It is a rule of the words and
/// the width, not a measure of the layout, as `user_fold` is, so that `more` is the same in every frame; it counts at the widest glyph, so a text that is cut
/// always has its `more`.
pub(super) fn details_need_more(details: &str, width: f32) -> bool {
    lines_over(details, width, MONO_EM)
}

/// The widest that a glyph of the window's own face is, in ems: the 0.6 that `MONO_EM` stands over.
const SENTENCE_EM: f32 = 0.6;

/// `details_need_more` for a sentence that is drawn in the window's own face (`chat_states::reads_as_a_sentence`), whose glyphs are narrower than the mono font's: counted at
/// the widest that the face has, so that a sentence that fits in its three lines has no `more` that would open nothing.
pub(super) fn sentence_needs_more(details: &str, width: f32) -> bool {
    lines_over(details, width, SENTENCE_EM)
}

/// Whether `details` take more than `ERROR_TEXT_LINES` lines in `width` points where a glyph is at most `em` ems wide.
fn lines_over(details: &str, width: f32, em: f32) -> bool {
    let per_line = ((width / (em * (THREAD_META - 0.5))).floor() as usize).max(1);
    details.trim_end().lines().map(|line| line.chars().count().div_ceil(per_line).max(1)).sum::<usize>() > ERROR_TEXT_LINES
}

/// The way out of the failed turn at `ix` for its own line, where the view has no foot to hold the card over its field (the card of a side lists rows only): the
/// same buttons as the card has, drawn after the line. None for a Thread, which has the card, and for a turn that is not the newest failed one.
pub(super) fn line_ways(ix: usize, words: &str, theme: Theme, view: &WeakEntity<ChatView>, cx: &App) -> Option<FailureWays> {
    view.read_with(cx, |this, cx| {
        let log = this.terminal.read(cx).chat()?;
        if this.draws_foot.get() || log.retry().is_none_or(|retry| retry.row != ix) {
            return None;
        }
        let model_setting = log.settings.iter().find(|s| s.category == "model" || s.id == "model").cloned();
        Some(failure_ways(this, ix, words, log.author_of(ix), model_setting, theme, view, cx))
    })
    .ok()
    .flatten()
}

/// One line in the transcript for a turn that failed: a mark of the danger tone, what happened in plain words (`chat_states::plain_error`) and how long the turn
/// ran. What the program said is behind `more`. It has no button: the way out of the newest failed turn is the card over the field (`failure_ways`,
/// `ChatView::error_card`), and an older error keeps its line as the newest does; only a view with no foot to hold the card has its way out on the line (`ways`,
/// `line_ways`). While the card is up (`carded`) it carries the failure whole (the sentence, how long the turn ran, what the program said), so the line says none of it and keeps its
/// place and the buttons that come with the pointer (b3988); it says it where there is no card (the cross put it away, or the view has none). Nothing is red but the mark, and the
/// mark of a limit is the amber of waiting (`failure_mark`).
#[allow(clippy::too_many_arguments)]
#[inline(never)]
pub(super) fn turn_error_line(
    ix: usize,
    words: &str,
    secs: u64,
    again: bool,
    carded: bool,
    ways: Option<FailureWays>,
    expanded: bool,
    actions: AnyElement,
    theme: Theme,
    mono: &SharedString,
    view: &WeakEntity<ChatView>,
    cx: &App,
) -> AnyElement {
    // The card over the field carries the failure while it stands: its sentence, how long the turn ran and what the program said behind its `more`. The line keeps its place, with the
    // buttons and the time of the answer that fade in with the pointer, and says none of it a second time (b3988); where the card is away it says all of it.
    if carded {
        let line = named(div().w_full().min_h(px(24.0)).flex().items_center().child(actions), move || format!("chat-error-line-{ix}"));
        return div().w_full().flex().flex_col().gap(px(S1)).child(line).into_any_element();
    }
    // The sentence and what was said do not depend on who could go on with what: that is the card's (`failure_ways`). The sentence names the servers of an agent that has some of its
    // own, as the card's does, and the agent is the one that said the row.
    let who = view.read_with(cx, |this, cx| this.terminal.read(cx).chat().map(|log| log.author_of(ix).to_string())).ok().flatten().unwrap_or_default();
    let plain = crate::thread_states::reach::named_plain(chat_states::plain_error_for(words, None, None, crate::limits::now()), &who);
    let (icon, danger) = failure_mark(words, theme);
    let more = (!plain.details.is_empty()).then(|| {
        let handle = view.read_with(cx, |this, cx| this.stop_handle(&format!("chat-error-more-{ix}"), cx)).unwrap_or_else(|_| cx.focus_handle());
        failure_more(ix, "chat-error-more", handle, expanded, theme, view)
    });
    let line = named(
        div()
            .w_full()
            .min_h(px(24.0))
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(S2))
            .text_size(px(THREAD_META))
            // The mark and the sentence wrap as one: a sentence longer than the room goes on under its own first line, beside the mark, and
            // the mark is never left alone on a line (a long first sentence in a narrow pane).
            .child(
                div()
                    .min_w_0()
                    .max_w_full()
                    .flex()
                    .items_center()
                    .gap(px(S2))
                    .child(div().flex_none().child(glyph(icon, 12.0, danger)))
                    .child(named(div().min_w_0().text_color(if again { theme.text } else { dim(theme) }).child(SharedString::from(plain.line)), move || format!("chat-error-says-{ix}")))
                    // How long the turn ran before it failed, in the quiet colour after the sentence (b2035): `after 3m 12s`. Named `chat-error-after-N`.
                    .children(chat_states::after_words(secs).map(|after| named(div().flex_none().text_color(dim(theme)).child(SharedString::from(after)), move || format!("chat-error-after-{ix}")))),
            )
            .children(more)
            .children(ways.into_iter().flat_map(|ways| ways.buttons.into_iter().chain(ways.copy_id)))
            .child(actions),
        move || format!("chat-error-line-{ix}"),
    );
    // What the program said, as it said it, under the line, where the card over the field is not carrying it.
    let said = (expanded && !plain.details.is_empty()).then(|| {
        named(
            div()
                .w_full()
                .pl(px(S4 + S1))
                .text_size(px(THREAD_META - 0.5))
                .text_color(dim(theme))
                .font_family(mono.clone())
                .child(SharedString::from(plain.details)),
            move || format!("chat-error-details-{ix}"),
        )
    });
    div().w_full().flex().flex_col().gap(px(S1)).child(line).children(said).into_any_element()
}

/// How long a button that copied says so.
pub(super) const COPIED: Duration = widgets::Dur::CONFIRM;
/// How big the buttons under a message are.
pub(super) const STRIP: f32 = 24.0;
/// How big the button that sends or stops is: the one round button, which Send and Stop both are, so that it does not move or change its
/// size when one becomes the other. It is as big as every control of the card's row (`field::CONTROLS`), and its disc fills it (`field::SEND_CIRCLE`).
pub(super) const SEND: f32 = field::CONTROLS;
/// How much of that size it is at the moment that it becomes the other.
pub(super) const SEND_FROM: f32 = 0.92;

/// `controls::key_stop` for the field's round control (the Send arrow, the microphone in its place and Stop). The disc fills the whole of the box that holds the keyboard, and the ring of
/// `key_stop`, just inside the edge of that box, was painted under the disc, so nobody saw where Tab stood. Where a key put the keyboard on the control (`ring`), the ring is a layer of its
/// own laid just OUTSIDE the disc, as on the primary button of a permission card (`ask_card::permit_ring`); the layer takes no room, so the box of the control is the same with the ring and without it.
pub(super) fn disc_stop(element: gpui::Stateful<Div>, handle: &gpui_kit::FocusHandle, name: impl Into<SharedString>, theme: &Theme, ring: bool) -> gpui::Stateful<Div> {
    disc_stop_inner(element, handle, name.into(), theme, ring)
}

#[inline(never)]
fn disc_stop_inner(element: gpui::Stateful<Div>, handle: &gpui_kit::FocusHandle, name: SharedString, theme: &Theme, ring: bool) -> gpui::Stateful<Div> {
    let theme = *theme;
    let stop = crate::controls::key_stop(element, handle, name, &theme).focus_visible(|style| style);
    if !ring {
        forget_named("chat-disc-ring");
        return stop;
    }
    let width = crate::controls::focus_ring(&theme).first().map_or(px(0.0), |edge| edge.spread_radius);
    let layer = div().absolute().top(-width).left(-width).right(-width).bottom(-width).shaped(Form::Round).shadow(crate::controls::focus_ring(&theme));
    stop.child(named(layer, || "chat-disc-ring".to_string()))
}

/// How much of the ink the plate under the disc is, over the field's own ground: Cursor's submit button (`PromptInputSubmitButton`) has two plates and no other fill, 6 per
/// cent where there is nothing to send (its `disabled` and `busy`) and 8 where the agent works (its `stop`). The picture on a muted plate is the ink at 36 per cent.
const REST_PLATE: f32 = 0.06;
const RUN_PLATE: f32 = 0.08;
const REST_GLYPH: f32 = 0.36;

/// What the round Send and Stop button is made of in `theme`: the colours of its fill and of the arrow or the square, at rest, under the pointer and pressed.
/// The disc is loud only where pressing it does the main thing: `lit` is a Send with words to send (the ink, with the ground of the pane for its arrow) or the
/// microphone that stands in its place (his A959); not lit is the plate that a field with nothing to send has, `REST_PLATE` of the ink over the field with the arrow at `REST_GLYPH`
/// of it. `as_stop` is the Stop while the agent works: a light circle in the ink with the square cut out of it, as the follow-up input of Cursor has it (his A964d, and its code:
/// a filled `stop-circle` on the 8 per cent plate), so the square is the plate seen through the circle and nothing else is drawn under it. The Thread's field and the field of a
/// side's card both ask this, so that the one button is one look.
pub(super) fn send_colours(theme: Theme, lit: bool, as_stop: bool) -> widgets::Colours {
    let ground = field_ground(theme);
    if as_stop {
        // Nothing in the window is heavier than the answer it stops: the circle is the ink, as a lit Send is, and the square is the plate, which reads on the ink in every look.
        // The states of the circle are worked out against the ground of the field, as they were when the square was the ground itself (`pressable` goes towards the ink that has a good deal to spare
        // and away from the one that has not): against the plate, which is a little lighter than the ground, Nord's circle, which is already as light as an ink goes, had no way to go and rest,
        // pointed at and pressed were one tone. The square is read on every one of them all the same (`stop_look`).
        let square = mix(ground, theme.text, RUN_PLATE);
        let (hover, press) = crate::controls::deep_states(theme.text, ground);
        return widgets::Colours { fill: theme.text, text: square, hover, press };
    }
    // A lit button is the colour of the words with the ground of the pane for its arrow; pointed at and pressed it goes away from the
    // arrow, not towards it, so that the arrow is read on every fill it has.
    let (lit_hover, lit_press) = crate::controls::deep_states(theme.text, pane(theme));
    let plate = mix(ground, theme.text, REST_PLATE);
    widgets::Colours {
        fill: if lit { theme.text } else { plate },
        text: if lit { pane(theme) } else { mix(plate, theme.text, REST_GLYPH) },
        hover: if lit { lit_hover } else { theme.pill_hover },
        press: if lit { lit_press } else { crate::design::press(&theme) },
    }
}

/// The square of a Stop that is on its way (`colours` are the Stop's): halfway between the square and the circle it stands on, so that it is seen to have been
/// heard and no longer asks to be pressed. The ink that the muted words have (`dim`) was the quiet one on the grey circle and is not on a light one.
pub(super) fn stopping_ink(colours: &widgets::Colours) -> gpui_kit::Hsla {
    mix(colours.text, colours.fill, 0.55)
}

/// The place of the footer that ends the turn which the message at `ix` is the last answer of: the first footer after it, with no
/// other answer and no message that was sent in between. None for what is not an answer, for an answer that the agent goes on from, and
/// for one whose turn is not over.
///
/// What was told again from the history of a session that was gone back to (the first `history` items, `ChatLog::history`) has no footer: a
/// turn lived there ends where the next message of the person's begins, and the last of them where the replay ends (the rule of `chat::run_of`,
/// the one rule of which turn a row is of, as `chat::told_run_end`). For such an answer it is the place of that last row that is said, since a
/// turn that no footer was there to end is no less over for the strip: the Thread that comes back from the agent's own screen is the Thread
/// that left (build225 item 1: a turn that was lived here had the buttons for good and the time under its last answer, and the same turn told
/// again had neither). Nothing in a replay says that the last turn of it is over; where nothing was lived after it, the agent's being quiet
/// does (`idle`: nothing at work and nothing asked, `chat_msgs::Now::busy`), read again at every frame, so a turn that goes on on the agent's
/// side is never closed by it.
pub(super) fn turn_end(items: &[Item], history: usize, idle: bool, ix: usize) -> Option<usize> {
    if !matches!(items.get(ix), Some(Item::Said(_))) {
        return None;
    }
    let told = history.min(items.len());
    if ix < told {
        let end = chat::told_run_end(items, told, ix);
        if items[ix + 1..=end].iter().any(|item| matches!(item, Item::Said(_))) {
            return None;
        }
        if end + 1 < told {
            return Some(end);
        }
        // The last turn that was told: what is lived after it, up to a footer, is the rest of it (the agent was at work in it when the session was
        // loaded, and says its end), and where nothing was, the agent's being quiet is what says that it is over.
        for (at, item) in items.iter().enumerate().skip(told) {
            match item {
                Item::Footer { .. } => return Some(at),
                Item::Said(_) => return None,
                Item::User { queued: false, .. } => return Some(end),
                _ => {}
            }
        }
        return idle.then_some(end);
    }
    for (at, item) in items.iter().enumerate().skip(ix + 1) {
        match item {
            Item::Footer { .. } => return Some(at),
            Item::Said(_) | Item::User { queued: false, .. } => return None,
            _ => {}
        }
    }
    None
}

/// Whether the message at `ix` is the last that the agent said in the last turn that is over. The buttons under it no longer stand for good
/// (his A933g: they come with the pointer under every answer, and a picture of the foot row showed `copy`, `fork` and the time all the time under
/// this one); what still reads this is the signature of the answer's rows (`code_blocks::build_rows_range`).
///
/// A turn with a footer is over at it, and it is the last of them when no footer comes after (`last_footer`). The last turn that was told again
/// from a session has no footer: it is the last turn that is over while it is the end of what was told (`turn_end` says whether it is over) and no
/// footer of a turn lived after it comes later; that turn's own footer is the last then.
pub(super) fn closes_last_turn(items: &[Item], history: usize, last_footer: Option<usize>, idle: bool, ix: usize) -> bool {
    let Some(end) = turn_end(items, history, idle, ix) else {
        return false;
    };
    if matches!(items[end], Item::Footer { .. }) {
        return last_footer == Some(end);
    }
    let told = history.min(items.len());
    end + 1 == told && last_footer.is_none_or(|footer| footer < told)
}

/// What the buttons of a message need to know of the conversation, read once for the buttons under an answer (`message_strip`) and
/// for the corner of his message (`message_corner`).
pub(super) struct StripFacts {
    pub(super) actions: Vec<Action>,
    pub(super) copied: bool,
    /// The answer has no buttons at all: the agent went on to work right after it (`list_slots::work_follows`), and the line of copy is under the answer that ends the turn.
    pub(super) lineless: bool,
    pub(super) focus: FocusHandle,
    pub(super) confirm: Option<Vec<String>>,
    pub(super) stamp: Option<String>,
    /// The moment that the stamp says: the strip under an answer says it as how long ago (`Ago`, `rows::ago_words`) and its card says the date (`when::dated_words`).
    pub(super) stamped_at: Option<SystemTime>,
    /// How long the turn that the stamp ends took, in seconds, for the title of the stamp (b2499: the closed lines say what was done and the time of the whole turn is
    /// here): the footer's, where the turn has one. A turn that was told again from a session's history has none, and its stamp has no title.
    pub(super) worked: Option<u64>,
    pub(super) asking: Option<Preview>,
    /// What the question under the message goes on to do: the arrow back, or the edit box that is open on it.
    pub(super) then: Then,
    /// A press on his message opens the box that edits it (`edit_box::editable`).
    pub(super) can_edit: bool,
    /// His message is the one that the turn which runs answers (`chat_msgs::turn_runs`): its corner has an arc, which Stop takes the place of under the pointer (b3262).
    pub(super) running: bool,
    /// What the eye of `Ask an agent to review…` says while a review of this turn goes (`Reviewing with Codex`): the eye carries the mark that tells work and these words as its tip. None where
    /// no review of the turn goes.
    pub(super) reviewing: Option<String>,
    /// What the session can do from this message, as the window says it (`branch_ways`): the tips of `Fork from here` and `Go back to here` say before the press when it is a summary. None where
    /// no window says.
    pub(super) ways: Option<crate::chat_branch::Ways>,
    /// What the question under the message says of how the Thread is taken back, where that is not the agent's own rewind: the line under the files that would change.
    pub(super) back_note: Option<&'static str>,
}

/// What the conversation says of the message at `ix` for its buttons; None where there is no conversation to read.
pub(super) fn strip_facts(ix: usize, item: &Item, view: &WeakEntity<ChatView>, cx: &App) -> Option<StripFacts> {
    let by_user = matches!(item, Item::User { .. });
    view.read_with(cx, |this, cx| {
        let log = this.terminal.read(cx).chat()?;
        let actual = log.items.get(ix).unwrap_or(item);
        let mut actions = chat_msgs::actions(actual, chat_msgs::in_flight(log, ix), chat_msgs::Now::of(log));
        // A side's rows are drawn by a view of their own that the window does not listen to, and `Fork from here` is heard by the window alone (`ChatEvent::ForkFrom`,
        // `workspace/forms.rs`): a button under a side's answer would do nothing, so a side has none (b2676). What it offers an answer is Copy and `Add to the Thread`.
        if this.thread_beside().is_some() {
            actions.retain(|action| *action != Action::Fork);
        }
        // What the session cannot do from here is not offered (`chat_branch`): a branch the window could not make, and an arrow that it would have to refuse after the rows were cut.
        let ways = this.ways_at(ix, cx);
        if let Some(ways) = &ways {
            if ways.fork.is_err() {
                actions.retain(|action| *action != Action::Fork);
            }
            if ways.back.is_err() {
                actions.retain(|action| *action != Action::Revert);
            }
        }
        let copied = says_copied(this.copied, ix, widgets::now());
        let focus = this.strips.borrow_mut().entry(ix).or_insert_with(|| cx.focus_handle()).clone();
        let confirm = this.revert_confirm.as_ref().and_then(|(at, _, conflicts)| (*at == ix).then(|| conflicts.clone()));
        // What the user said is stamped with the time it was sent; what the agent said, with the time its turn ended.
        let idle = !chat_msgs::Now::of(log).busy;
        let end_of_turn = turn_end(&log.items, log.history, idle, ix);
        // `Ask an agent to review…` is the window's to add (what it offers is the agents that are ready): under the last answer of a turn that is over and changed a file or
        // said code, where the window gave this Thread a way to list them.
        if end_of_turn.is_some_and(|end| this.review_is_offered(log, end)) {
            actions.push(Action::Review);
        }
        // `Add to the Thread` is the window's to add as well: it is the Thread beside the side that takes the words, and only a view of a side's rows knows which. It
        // stands right after Copy, under a finished answer, while that Thread is at rest. The menu of the answer has the same line (`open_msg_menu`).
        this.offer_add_to_thread(&mut actions, actual, chat_msgs::in_flight(log, ix), cx);
        let stamped = if by_user { Some(ix) } else { end_of_turn };
        // A thing that was told again from the session's own history shows the time that the session's file gave it, and none where it gave none.
        // The last row of a turn that was told again is no footer, so the file gave no time to its end: the answer has its own (never the moment that
        // the window loaded it, which only what is said in the window is stamped with).
        let told_answer = !by_user && end_of_turn.is_some() && ix < log.history.min(log.items.len());
        let stamped_at = stamped
            .and_then(|at| this.stamps.get(&at).copied().or_else(|| log.told_time(at)))
            .or_else(|| if told_answer { log.told_time(ix) } else { None });
        let stamp = stamped_at.map(|at| clock_words(at, when::wall(), &crate::sessions::utc_offset));
        let worked = if by_user {
            None
        } else {
            end_of_turn.and_then(|end| match log.items.get(end) {
                Some(Item::Footer { secs, .. }) => Some(super::list_slots::footer_secs(*secs)),
                _ => None,
            })
        };
        let asking = this.revert_ask.as_ref().filter(|ask| ask.ix == ix).map(|ask| ask.preview.clone());
        let then = match this.revert_ask.as_ref().filter(|ask| ask.ix == ix) {
            Some(ask) => ask.then,
            None if this.editing.as_ref().is_some_and(|edit| edit.ix == ix) => Then::Send,
            None => Then::Revert,
        };
        // The pencil is a way back as well (what is said again goes to the session as a new turn after the cut), so it is offered where the arrow is.
        let can_edit = by_user && edit_box::editable(actual, &chat_msgs::Now::of(log)) && ways.as_ref().is_none_or(|ways| ways.back.is_ok());
        let over = !by_user && this.slots.get(ix).is_some_and(|slot| slot.over);
        let lineless = over && super::list_slots::work_follows(&log.items, log.history, &this.slots, ix);
        let running = by_user && chat_msgs::turn_runs(log, ix);
        let reviewing = if actions.contains(&Action::Review) { this.review_going_at(ix, cx) } else { None };
        let back_note = ways.and_then(|ways| ways.back.ok()).and_then(crate::chat_branch::Way::back_note);
        Some(StripFacts { actions, copied, lineless, focus, confirm, stamp, stamped_at, worked, asking, then, can_edit, running, reviewing, ways, back_note })
    })
    .ok()
    .flatten()
}

/// The time under an answer, in Cursor's words: how long ago the answer was said (`Just now`, `5m ago`, `3h ago`, `2d ago`: `rows::ago_words`), quiet, right after the last
/// button. The pointer at rest on it brings a card with the date, in the person's own clock (`when::dated_words`), and under it how long the turn took (`Worked for 6m 34s`)
/// where that is known (b2499: the lines of the work say what was done, and the time of the whole turn is said here, where it is looked for). The label changes at a minute,
/// an hour, a day, and a window at rest draws no frame then, so the one wake that the next change needs is asked for here, once for each change (`rows::ago_next`):
/// the label is read from the clock again when that frame comes.
#[derive(IntoElement)]
struct Ago {
    ix: usize,
    at: SystemTime,
    worked: Option<u64>,
    theme: Theme,
}

impl RenderOnce for Ago {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let Ago { ix, at, worked, theme } = self;
        let gone = when::wall().duration_since(at).map_or(0, |gone| gone.as_secs());
        // What was asked for is remembered with the moment it counts from, so that a frame that is drawn for another reason asks for nothing.
        let asked = window.use_keyed_state(("msg-ago-wake", ix), cx, |_, _| (SystemTime::UNIX_EPOCH, 0_u64));
        let next = rows::ago_next(gone);
        if *asked.read(cx) != (at, next) {
            asked.update(cx, |asked, _| *asked = (at, next));
            // A little after the change, so that the clock has gone past it when the frame is drawn.
            let (view, left) = (window.current_view(), Duration::from_secs(next.saturating_sub(gone)) + Duration::from_millis(50));
            cx.spawn(async move |cx| {
                cx.background_executor().timer(left).await;
                cx.update(|cx| cx.notify(view));
            })
            .detach();
        }
        let ink = legible_on(theme.text_dim, pane(theme), theme);
        let title = when::dated_words(at, &crate::sessions::utc_offset);
        let mut words = div().id(("msg-stamp", ix)).flex_none().ml(px(S1)).text_size(px(THREAD_META)).text_color(ink).child(SharedString::from(rows::ago_words(gone)));
        // The card stands over the label, centred on it, as Cursor's does: set from the pointer it fell on the card of the changed files under the label, and where `tip_spot` puts a card
        // for an element near the Thread's left edge, at its side, it covered the end of the line above.
        let anchor = widgets::Anchor::default().beside(widgets::TipSide::Above);
        match worked {
            Some(secs) => anchor.hang(words.interactivity(), widgets::tip_with(title, rows::worked_words(secs), theme)),
            None => anchor.hang(words.interactivity(), widgets::tip_of(title, None, theme)),
        }
        named(words.child(anchor.mark()), move || format!("msg-time-{ix}"))
    }
}

/// The picture on the button of an action: Copy shows a tick for a moment after it copied.
pub(super) fn action_icon(action: Action, copied: bool) -> &'static str {
    match action {
        Action::Copy if copied => assets::CHECK,
        Action::Copy => assets::COPY,
        Action::Revert => assets::UNDO,
        Action::Fork => assets::GIT_BRANCH,
        Action::SendNow => assets::PLAY,
        Action::Review => assets::EYE,
        Action::AddToThread => assets::PASTE,
    }
}

/// What the button of an action does when it is pressed, for the message at `ix`; `at` is where the press was (the list of `Ask an agent to review…` opens there).
pub(super) fn do_action(view: &WeakEntity<ChatView>, action: Action, ix: usize, at: gpui_kit::Point<gpui_kit::Pixels>, window: &mut Window, cx: &mut App) {
    view.update(cx, |this, cx| match action {
        Action::Copy => this.copy_message(ix, cx),
        Action::Revert => this.begin_revert(ix, window, cx),
        Action::Fork => this.fork_message(ix, cx),
        Action::SendNow => this.send_now_message(ix, cx),
        Action::Review => this.open_review_menu(ix, at, window, cx),
        Action::AddToThread => this.add_to_thread(ix, window, cx),
    })
    .ok();
}

/// What shows where the pointer is on a message (`on`) or the keyboard is among its buttons: `line`, faded in over `COME` (100 ms) when the pointer comes and out over the same when it goes,
/// where a style that the library lit by the hover of a group flashed it. The line stays in the layout and in the tab order, so that nothing moves when it shows and the keyboard can
/// reach it (an element that is not drawn is no stop of the keyboard): it is faded, and not drawn late. The keyboard among the buttons shows them at once. Where motion is not wanted the line
/// is there or not in the frame that the pointer comes or goes. `id` is the fade's own, which the kit keeps from one frame to the next.
pub(super) fn pointed_fade(id: gpui_kit::ElementId, on: bool, line: gpui_kit::Stateful<Div>, window: &mut Window, cx: &mut App) -> AnyElement {
    pointed_fade_with(id, on, line, true, window, cx)
}

/// `pointed_fade`, where `among` says what the keyboard shows the line by: anywhere in what the line stands within (`in_focus`, for the rows of the Thread), or on the line itself
/// (`focus`). A line that stands inside the field of words, which holds the keyboard whenever a person writes, is shown by the second: by the first it would be lit all the time.
pub(super) fn pointed_fade_with(id: gpui_kit::ElementId, on: bool, line: gpui_kit::Stateful<Div>, among: bool, window: &mut Window, cx: &mut App) -> AnyElement {
    // The kit's transition runs on the wall clock, which a run that steps its motion by hand (`CURSIO_MOTION=step`) cannot step: there the line is there or not at once, as
    // a picture of such a run wants it (of how things end up).
    let time = if widgets::moves() && !widgets::step_mode() { widgets::Tempo::COME.time } else { Duration::ZERO };
    let shown = gpui_kit::base::motion::transition(id, if on { 1.0_f32 } else { 0.0 }, gpui_kit::base::motion::Transition::new(time), window, cx);
    let line = line.opacity(shown);
    let line = if among { line.in_focus(|style| style.opacity(1.0)) } else { line.focus(|style| style.opacity(1.0)) };
    crate::probe::with_opacity(shown, (0.0, 0.0), line)
}

/// The line of the buttons under an answer, faded in over `COME` (100 ms) when the pointer comes onto the message and out
/// over the same when it leaves (F14); the last answer of a turn that is over has it too (his A933g). `on` is whether the pointer is on the message, as the Thread holds it (`ChatView::strip_hover`);
/// the keyboard among the buttons shows them at once, as it did. Where motion is not wanted the line is there or not in the frame that the pointer comes or goes (`pointed_fade`).
#[derive(IntoElement)]
struct Pointed {
    ix: usize,
    on: bool,
    line: gpui_kit::Stateful<Div>,
}

impl RenderOnce for Pointed {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        pointed_fade(("chat-strip-fade", self.ix).into(), self.on, self.line, window, cx)
    }
}

impl ChatView {
    /// The pointer is on the column of the message at `ix` (`here`) or has left it: the buttons under the message fade in or out (`Pointed`). Only one message has it at a
    /// time, and a message that says it has left when the pointer is on another one changes nothing.
    pub(super) fn set_strip_hover(&mut self, ix: usize, here: bool, cx: &mut Context<Self>) {
        let next = if here {
            Some(ix)
        } else if self.strip_hover == Some(ix) {
            None
        } else {
            return;
        };
        if self.strip_hover != next {
            self.strip_hover = next;
            cx.notify();
        }
    }
}

/// A clear layer of the size of a message's column that tells the Thread whether the pointer is on the message (`ChatView::strip_hover`), for the buttons under it that fade
/// in with the pointer (`Pointed`). It paints nothing and takes no press: its hitbox is a normal one, which everything over or under it keeps hearing through, and it
/// stands first in the column, where the column's own box is. What it says is compared with what the Thread holds at every frame and at every move of the pointer, so a row
/// that was rebuilt, or scrolled away and back while the pointer was somewhere else, is never left lit.
pub(super) fn pointer_here(ix: usize, view: &WeakEntity<ChatView>) -> AnyElement {
    let view = view.clone();
    let check = {
        let view = view.clone();
        std::rc::Rc::new(move |here: bool, cx: &mut App| {
            if view.read_with(cx, |this, _| (this.strip_hover == Some(ix)) != here).unwrap_or(false) {
                view.update(cx, |this, cx| this.set_strip_hover(ix, here, cx)).ok();
            }
        })
    };
    gpui_kit::canvas(
        |bounds, window, _| window.insert_hitbox(bounds, gpui_kit::HitboxBehavior::Normal),
        move |_, hitbox, window, cx| {
            // At this frame, told once it is drawn (the library's own hover does the same), and at every move after it.
            let here = hitbox.is_hovered(window);
            if view.read_with(cx, |this, _| (this.strip_hover == Some(ix)) != here).unwrap_or(false) {
                let check = check.clone();
                window.defer(cx, move |_, cx| check(here, cx));
            }
            window.on_mouse_event(move |_: &gpui_kit::MouseMoveEvent, phase, window, cx| {
                if phase.bubble() {
                    check(hitbox.is_hovered(window), cx);
                }
            });
        },
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
    .into_any_element()
}

/// The buttons under what the agent said: copy and fork (`chat_msgs::actions` says which a message has now). They are in the
/// row all the time, so that nothing moves when they show: they are faded in while the pointer is over the message (`Pointed`) or
/// the keyboard is among them, under every answer (his A933g: the last answer of a turn that is over had them for good, and now keeps only
/// the room), and stay while a question is under the message. A script knows each as
/// `msg-NAME-N`, N being the place of the message among the items; the copy is also `chat-copy-N`, the name that the copy at the end of a
/// turn had. The copy is the first of the buttons and the strip starts at the column, so that the buttons of every message stand at one x;
/// the time that its turn ended is quiet, right after the last button (one cluster at the left, not a column away at the other edge). What the user
/// said has its buttons in the corner of its box instead (`user_row`).
pub(super) fn message_strip(ix: usize, item: &Item, theme: Theme, view: &WeakEntity<ChatView>, cx: &App) -> Option<AnyElement> {
    let StripFacts { actions, copied, lineless, focus, confirm, stamped_at, worked, asking, then, reviewing, ways, back_note, .. } = strip_facts(ix, item, view, cx)?;
    // The sentence that the agent went on from to work has no line of buttons under it (`list_slots::work_follows`).
    if actions.is_empty() || lineless {
        return None;
    }
    let buttons: Vec<AnyElement> = actions
        .into_iter()
        .enumerate()
        .map(|(n, action)| {
            let (name, label, about) = (action.name(), action.label(), action.about_in(ways.as_ref()));
            let on = view.clone();
            // While a review of the turn goes, the eye carries the mark that tells work in the place of its picture, and says what goes on where it said `Ask an agent to review…`.
            let going = if action == Action::Review { reviewing.clone() } else { None };
            let icon = if going.is_some() { assets::BLANK } else { action_icon(action, copied) };
            let button = round_button(("msg-action", ix * 8 + n), icon, theme, STRIP).stop(format!("msg-{name}-{ix}"));
            let button = match &going {
                Some(words) => button.tooltip(widgets::tip_of(words.clone(), None, theme)),
                None => button.tooltip(widgets::tip(label, about, None, theme)),
            };
            let button = button.on_click(move |event: &ClickEvent, window, cx| do_action(&on, action, ix, event.position(), window, cx));
            let button = named(button, move || format!("msg-{name}-{ix}"));
            // The copy under an answer is the one copy that there is for it now, and has the name of the one at the end of the turn.
            let button = if action == Action::Copy { named(button, move || format!("chat-copy-{ix}")) } else { button };
            let lit = action == Action::Copy && copied;
            // The mark lies over the button, in its middle, and takes no press: the button under it is the eye that opens the list as ever.
            let mark = going.map(|_| {
                div().absolute().top_0().left_0().size_full().flex().items_center().justify_center().child(crate::work_motion::mark(crate::work_motion::Place::Review, crate::work_motion::Size::Tile, true, theme.working(), crate::work_motion::Beat::own(("msg-review-mark", ix))))
            });
            div().relative().flex_none().shaped(Form::Round).when(lit, |this| this.bg(theme.pill_active)).child(button).children(mark).into_any_element()
        })
        .collect();
    // The time is quiet words, and no button: it stands right after the last button, so that the strip is ONE cluster at the left (copy, the other buttons, the
    // time) and not the buttons at the left with the time a column away at the other edge (R07; Synara and MonoCode keep their icons and their time together).
    // It says how long ago the answer was said, and its card says the date and how long the turn took (`Ago`).
    let time = stamped_at.map(|at| Ago { ix, at, worked, theme }.into_any_element());
    // While a question is under the message, its buttons stay in sight.
    let questions = revert_questions(ix, confirm, asking, then, back_note, theme, view);
    // The line is a row of the answer's own, under its last line and always in the flow, so that the room for it is there whether the pointer is on the answer or not and no
    // row that comes after the answer takes it away or lies over it: the row after an answer is a step from this room, as it is from any row (`STRIP_HANG` is how far under the
    // answer's bottom edge the foot of the line stands).
    let line = div().id(("msg-strip", ix)).track_focus(&focus).w_full().h(px(STRIP)).mt(px(-S2 - (STRIP - STRIP_HANG)));
    let line = named(line, move || format!("msg-strip-{ix}"));
    let line = line
        .flex()
        .items_center()
        .gap(px(2.0))
        .children(buttons)
        .when(copied, |this| this.child(div().px(px(S1)).text_size(px(THREAD_META)).text_color(theme.text_faint).child(tr!("Copied"))))
        .children(time);
    // While a question is under the message its buttons stay in sight; under every answer, the last of a turn that is over too (his A933g), they fade in with the
    // pointer (`Pointed`, which the layer over the message's column, `pointer_here`, tells).
    match questions {
        Some(questions) => Some(div().w_full().flex().flex_col().child(line).child(questions).into_any_element()),
        None => {
            let on = view.read_with(cx, |this, _| this.strip_hover == Some(ix)).unwrap_or(false);
            Some(Pointed { ix, on, line }.into_any_element())
        }
    }
}

/// Where the corner of his message stands: the box's own padding is `S3` at the right and `S2` at the bottom, and a button is round and holds
/// a picture of half its size, so the picture ends where the words end (the button is 6 points from the box's edge) and the middle of the
/// button is the middle of the last line of the words.
pub(super) const CORNER_RIGHT: f32 = S3 - (STRIP - STRIP / 2.0) / 2.0;
pub(super) const CORNER_BOTTOM: f32 = S2 - (STRIP - PROSE * PROSE_LINE) / 2.0;

/// A round button of the corner of his message: what `widgets::round_button` is, but on the lit tone of the box and not of the pane's, so
/// the tone it takes while it is pointed at is the one more step (`design::pressed`) that the arrow of the sticky card takes. It is a
/// stop of the keyboard: the corner is shown when the keyboard is among its buttons.
pub(super) fn corner_button(id: (&'static str, usize), icon: &'static str, theme: Theme, cx: &App) -> Button {
    let pointed = user_box::pointed(&theme);
    let look = ButtonCustomVariant::new(cx).color(gpui_kit::transparent_black()).foreground(dim(theme)).hover(pointed).active(pointed);
    Button::new(id)
        .icon(Icon::empty().path(icon))
        // The library draws the picture at three quarters of the size it is given: this makes it half of the button.
        .with_size(Size::Size(px(STRIP * 2.0 / 3.0)))
        .shaped(Form::Press)
        .size(px(STRIP))
        .p_0()
        .cursor_pointer()
        .tab_stop(true)
        .custom(look)
}

/// The Stop of the corner of his message (b3262): a button of the same look as `corner_button`, with the one square that stops anything in it (`controls::stop_mark`), as the Stop of the field has.
pub(super) fn corner_stop_button(id: (&'static str, usize), theme: Theme, cx: &App) -> Button {
    let pointed = user_box::pointed(&theme);
    let look = ButtonCustomVariant::new(cx).color(gpui_kit::transparent_black()).foreground(dim(theme)).hover(pointed).active(pointed);
    Button::new(id).shaped(Form::Press).size(px(STRIP)).p_0().cursor_pointer().tab_stop(true).custom(look).child(crate::controls::stop_mark(dim(theme)))
}

/// How far the words fade out under the left edge of the ground of the corner: half a step, so that the last word of a line that ends before the corner is not washed.
const CORNER_FADE: f32 = S2;

/// What lies under the corner of his message: the box's own fill, whole, with the words fading out into it at its left. The corner stands over the end of the last line of his words, which keep no
/// room for it (the box is its words and its padding, 16 points over a line's height, wherever the words end), so it carries its own ground to be read on. It is the fill that the card has at rest, and
/// the one the pointer lights it with where the card is lit by the pointer (a message that can be edited): the layer follows the card through its group.
#[derive(Clone)]
pub(super) struct Backing {
    fade: (gpui_kit::Hsla, gpui_kit::Hsla),
    lit_fade: (gpui_kit::Hsla, gpui_kit::Hsla),
    lights: bool,
    group: SharedString,
}

impl Backing {
    /// The layer: a fade and the whole fill, side by side, filling whatever box it is given.
    fn layer(&self) -> Div {
        let (from, to) = self.fade;
        let (lit_from, lit_to) = self.lit_fade;
        let edge = div().flex_none().w(px(CORNER_FADE)).h_full().bg(gpui_kit::linear_gradient(90.0, gpui_kit::linear_color_stop(from, 0.0), gpui_kit::linear_color_stop(to, 1.0)));
        let whole = div().flex_1().h_full().bg(to);
        let (edge, whole) = if self.lights {
            let (for_edge, for_whole) = (self.group.clone(), self.group.clone());
            (
                edge.group_hover(for_edge, move |style| style.bg(gpui_kit::linear_gradient(90.0, gpui_kit::linear_color_stop(lit_from, 0.0), gpui_kit::linear_color_stop(lit_to, 1.0)))),
                whole.group_hover(for_whole, move |style| style.bg(lit_to)),
            )
        } else {
            (edge, whole)
        };
        div().flex().child(edge).child(whole)
    }

    /// The ground of the buttons and the time: as wide as they are, the fade to its left and the box's padding to its right.
    fn under_line(&self) -> Div {
        self.layer().absolute().top_0().bottom_0().left(px(-CORNER_FADE)).right(px(-CORNER_RIGHT))
    }

    /// The ground of the place of the arc or the Stop (the last of the corner, `STRIP` wide): there at rest, as the arc is.
    fn under_slot(&self) -> Div {
        self.layer().absolute().top_0().bottom_0().right(px(-CORNER_RIGHT)).w(px(CORNER_FADE + STRIP + CORNER_RIGHT))
    }
}

/// The corner of his message as the row sets it (`message_corner`): `line` is faded in with the pointer as the buttons under an answer are (`Pointed`), and `fades` says whether it is: a question under the
/// message keeps it in sight. `on` is whether the pointer is on the message, as the Thread holds it (`ChatView::strip_hover`).
#[derive(IntoElement)]
pub(super) struct Corner {
    ix: usize,
    on: bool,
    pub(super) fades: bool,
    line: gpui_kit::Stateful<Div>,
    /// The Stop of the turn that this message starts, where that turn runs (`StripFacts::running`): it stands in the corner's last place, under the arc that says the turn goes on.
    stop: Option<AnyElement>,
    backing: Backing,
    theme: Theme,
}

impl RenderOnce for Corner {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let line = if self.fades { pointed_fade(("chat-corner-fade", self.ix).into(), self.on, self.line, window, cx) } else { self.line.into_any_element() };
        match self.stop {
            // The arc is there at rest, and not with the pointer as the buttons are; the pointer on the message turns it into Stop (`user_state::running_slot`, b3262).
            // The ground of the arc's place is the first child, so that the buttons that come with the pointer are over it and not under it.
            Some(stop) => div()
                .relative()
                .flex()
                .items_center()
                .justify_end()
                .gap(px(2.0))
                .child(self.backing.under_slot())
                .child(line)
                .child(user_state::running_slot(self.ix, self.on, stop, self.theme, window, cx))
                .into_any_element(),
            None => line,
        }
    }
}

/// The corner of his message: the time that he said it, quiet (a rest on it brings the whole date, `when::dated_words`), and the buttons of it (`chat_msgs::actions`), at the right. It lies over the end of the last
/// line of his words, with a ground of its own (`Backing`), and takes no room from them: the box is as tall as its words and its padding with or without it. It is
/// faded in over `COME` (100 ms) while the pointer is over the message (`Pointed`, which `pointer_here` tells) or the keyboard is among its buttons, on every message (his A933g: it was there for good on the
/// one that began the last turn that is over), out over the same when the pointer goes, and stays while a question is under the message. Where motion is not wanted it is there or not in the frame that the pointer
/// comes or goes. No frame and no fill but the tone that a button takes while it is pointed at. A press on a button is its own: it does not open or cut the box under it.
pub(super) fn message_corner(ix: usize, facts: &StripFacts, has_questions: bool, theme: Theme, view: &WeakEntity<ChatView>, cx: &App) -> Corner {
    // The corner is on the box, which is a lit step of its own in every scheme: its quiet words and the tone of a lit button follow it.
    let theme = user_box::corner_theme(theme);
    let pointed = user_box::pointed(&theme);
    let buttons = facts.actions.iter().copied().enumerate().map(|(n, action)| {
        let (name, label, about) = (action.name(), action.label(), action.about_in(facts.ways.as_ref()));
        let on = view.clone();
        let mut button = corner_button(("msg-action", ix * 8 + n), action_icon(action, facts.copied), theme, cx).key_context(crate::controls::stop_context(format!("msg-{name}-{ix}"))).on_click(move |event: &ClickEvent, window, cx| {
            cx.stop_propagation();
            do_action(&on, action, ix, event.position(), window, cx);
        });
        button.interactivity().tooltip(widgets::tip(label, about, None, theme));
        let button = named(button, move || format!("msg-{name}-{ix}"));
        let lit = action == Action::Copy && facts.copied;
        div().flex_none().shaped(Form::Round).when(lit, |this| this.bg(pointed)).child(button).into_any_element()
    });
    let time = facts.stamped_at.zip(facts.stamp.clone()).map(|(moment, stamp)| {
        let mut at = div().id(("msg-sent-time", ix)).flex_none().mr(px(S1)).text_size(px(THREAD_META)).text_color(dim(theme)).child(SharedString::from(stamp));
        // Rested on, it says the whole date with its year, as the time under an answer does (`Ago`): the corner is a line of a few letters (`Yesterday, 14:53`), and the card is the day.
        let anchor = widgets::Anchor::default();
        anchor.hang(at.interactivity(), widgets::tip_of(when::dated_words(moment, &crate::sessions::utc_offset), None, theme));
        named(at.child(anchor.mark()), move || format!("msg-time-{ix}")).into_any_element()
    });
    let backing = Backing { fade: user_box::fade(&theme), lit_fade: user_box::fade_lit(&theme), lights: facts.can_edit, group: SharedString::from(format!("msg-card-{ix}")) };
    let corner = div()
        .id(("msg-corner", ix))
        .track_focus(&facts.focus)
        .relative()
        .h(px(STRIP))
        .flex()
        .items_center()
        .justify_end()
        .gap(px(2.0))
        .child(backing.under_line())
        .children(time)
        .children(buttons);
    let on = view.read_with(cx, |this, _| this.strip_hover == Some(ix)).unwrap_or(false);
    // The turn that this message starts runs: the Stop that is the same button as the field's (`press_stop`, with the words of its look), made once and shown where the arc was.
    let stop = facts.running.then(|| {
        let (door, words) = (view.clone(), view.read_with(cx, |this, cx| this.stop_look(cx).words()).unwrap_or(tr!("Stop")));
        let mut button = corner_stop_button(("msg-stop-button", ix), theme, cx).tab_stop(false).on_click(move |_: &ClickEvent, _, cx| {
            cx.stop_propagation();
            door.update(cx, |this, cx| this.press_stop(cx)).ok();
        });
        button.interactivity().tooltip(widgets::tip(words, None, None, theme));
        named(button, move || format!("msg-stop-{ix}")).into_any_element()
    });
    Corner { ix, on, fades: !has_questions, line: corner, stop, backing, theme }
}

/// What stands under a message while taking it back is asked about or is in the way: what git says that putting the files back would
/// change (`revert_bar`) and, where dirty files would be overwritten, the pill that asks whether to go on. None when nothing is asked.
pub(super) fn revert_questions(ix: usize, confirm: Option<Vec<String>>, asking: Option<Preview>, then: Then, note: Option<&'static str>, theme: Theme, view: &WeakEntity<ChatView>) -> Option<AnyElement> {
    let bar = asking.map(|preview| revert_bar(ix, &preview, then, note, theme, view));
    let pill = confirm.map(|conflicts| revert_pill(ix, &conflicts, then, theme, view));
    (bar.is_some() || pill.is_some()).then(|| div().w_full().flex().flex_col().children(bar).children(pill).into_any_element())
}

/// The way on of the pill that asks about dirty files (`revert-confirm-N`): it overwrites them and puts the files back, which is Undo (T3-10);
/// under the edit box it goes on to send the edited words after it.
pub(super) fn overwrite_words(then: Then) -> &'static str {
    if then == Then::Send { tr!("Overwrite & send") } else { tr!("Overwrite & undo") }
}

/// The way on of the question under a message (`msg-revert-yes-N`): putting files back is Undo, as the card that ends a turn says it (`Undo all`);
/// the message's own arrow says "Go back to here" (T3-10). Under the edit box it says what else it does.
pub(super) fn undo_words(then: Then) -> &'static str {
    if then == Then::Send { tr!("Undo files and send") } else { tr!("Undo") }
}

/// What the pill of a revert says of the dirty files that going on would overwrite: the one that conflicts, by its name, or how many there are.
pub(super) fn dirty_words(conflicts: &[String]) -> String {
    if conflicts.len() == 1 {
        tr_f!("Dirty file conflicts: {}", conflicts[0])
    } else {
        tr_n!(conflicts.len(), "{shown} dirty file would be overwritten", "{shown} dirty files would be overwritten", shown = crate::diff::thousands(conflicts.len()))
    }
}

/// The last line of the list of files that taking the conversation back would change, when the list is cut: `and 12 more`.
pub(super) fn and_more_words(more: usize) -> String {
    tr_f!("and {shown} more", shown = crate::diff::thousands(more))
}

/// The pill that says which dirty files would be overwritten by taking the conversation back (`revert-confirm-N` goes on and overwrites
/// them, `revert-cancel-N` lets it be). Under the edit box (`then` is `Then::Send`) going on says the edited words after it.
pub(super) fn revert_pill(ix: usize, conflicts: &[String], then: Then, theme: Theme, view: &WeakEntity<ChatView>) -> AnyElement {
    let on_confirm = view.clone();
    let on_cancel = view.clone();
    let summary = dirty_words(conflicts);
    div()
        .mt(px(S1))
        .px(px(S2))
        .py(px(S1))
        .shaped(Form::Card)
        .bg(theme.warn.opacity(0.12))
        .border_1()
        .border_color(theme.warn.opacity(0.32))
        .flex()
        .items_center()
        .justify_between()
        .gap(px(S2))
        .text_size(px(THREAD_META))
        .child(truncated_notice(SharedString::from(summary), theme.warn))
        .child(
            div()
                .flex_none()
                .flex()
                .items_center()
                .gap(px(S1))
                .child(named(
                    div()
                        .id(("revert-confirm", ix))
                        .px(px(S2))
                        .py(px(2.0))
                        .shaped(Form::Chip)
                        .bg(theme.warn.opacity(0.22))
                        .text_color(theme.text)
                        .cursor_pointer()
                        .map(|button| crate::controls::fade_fill_over(button, theme.warn.opacity(0.22), theme.warn.opacity(0.34)))
                        .on_click(move |_: &ClickEvent, window, cx| {
                            on_confirm
                                .update(cx, |this, cx| match then {
                                    Then::Revert => this.revert_to_here(ix, true, window, cx),
                                    Then::Send => this.edit_answer(ix, true, true, window, cx),
                                })
                                .ok();
                        })
                        .child(overwrite_words(then)),
                    move || format!("revert-confirm-{ix}"),
                ))
                .child(named(
                    div()
                        .id(("revert-cancel", ix))
                        .px(px(S2))
                        .py(px(2.0))
                        .shaped(Form::Chip)
                        .bg(theme.pill_hover)
                        .text_color(theme.text_dim)
                        .cursor_pointer()
                        .on_click(move |_: &ClickEvent, _, cx| {
                            on_cancel
                                .update(cx, |this, cx| {
                                    this.revert_confirm = None;
                                    cx.notify();
                                })
                                .ok();
                        })
                        .child(tr!("Cancel")),
                    move || format!("revert-cancel-{ix}"),
                )),
        )
        .into_any_element()
}

/// The question under a message whose revert was asked for (`msg-revert-confirm-N`): what putting the files back would change as git said it
/// ("Undo 3 files (+12 -5)", or "Files already match this checkpoint"), the first of the files with the lines each would take and give,
/// the way to go on (`msg-revert-yes-N`, once git has said) and the way to let it be (`msg-revert-cancel-N`). Under the edit box
/// (`then` is `Then::Send`) it has a button between the two, which says the words and leaves the files (`msg-revert-keep-N`), and the way on
/// says what it does in its words: "Undo files and send". The way on is "Undo" under a message that is only taken back: the card has the
/// words of the one that ends a turn (`Undo all`), for the same thing, putting the files back (T3-10); the message's own arrow says "Go back to here".
pub(super) fn revert_bar(ix: usize, preview: &Preview, then: Then, note: Option<&'static str>, theme: Theme, view: &WeakEntity<ChatView>) -> AnyElement {
    let (words, tone, files, ready) = match preview {
        Preview::Reading => (tr!("Checking what would change\u{2026}").to_string(), dim(theme), &[][..], false),
        Preview::Ready(files) if files.is_empty() => (crate::chat_checkpoint::preview_words(files), dim(theme), &[][..], true),
        Preview::Ready(files) => (crate::chat_checkpoint::preview_words(files), theme.warn, &files[..], true),
        Preview::Failed(why) => (tr_f!("The files that would change are not known: {why}", why = why), theme.warn, &[][..], true),
    };
    let button = |id: &'static str, label: &'static str, fill: gpui_kit::Hsla, hover: gpui_kit::Hsla, ink: gpui_kit::Hsla, live: bool| {
        let on = view.clone();
        let button = div()
            .id((id, ix))
            .px(px(S2))
            .py(px(2.0))
            .shaped(Form::Chip)
            .bg(fill)
            .text_color(ink)
            .when(!live, |this| this.opacity(0.45))
            .when(live, |this| {
                crate::controls::fade_fill_over(this.cursor_pointer(), fill, hover).on_click(move |_: &ClickEvent, window, cx| {
                    on.update(cx, |this, cx| match id {
                        "msg-revert-yes" => this.confirm_revert(window, cx),
                        "msg-revert-keep" => this.keep_files_and_send(window, cx),
                        _ => this.cancel_revert(cx),
                    })
                    .ok();
                })
            })
            .child(label);
        named(button, move || format!("{id}-{ix}"))
    };
    let shown = files.iter().take(REVERT_FILES_SHOWN);
    let more = files.len().saturating_sub(REVERT_FILES_SHOWN);
    let list = (!files.is_empty()).then(|| {
        div()
            .w_full()
            .min_w_0()
            .flex()
            .flex_col()
            .text_size(px(THREAD_META))
            .text_color(dim(theme))
            .children(shown.map(|(path, added, removed)| {
                div()
                    .w_full()
                    .flex()
                    .items_center()
                    .gap(px(S2))
                    .child(div().min_w_0().flex_1().truncate().child(SharedString::from(path.clone())))
                    .child(counts_line((*added, *removed), S2, theme, None))
            }))
            .when(more > 0, |this| this.child(div().child(SharedString::from(and_more_words(more)))))
    });
    let bar = div()
        .mt(px(S1))
        .px(px(S2))
        .py(px(S1))
        .shaped(Form::Card)
        .bg(theme.warn.opacity(0.12))
        .border_1()
        .border_color(theme.warn.opacity(0.32))
        .flex()
        .flex_col()
        .gap(px(S1))
        .text_size(px(THREAD_META))
        .child(
            div()
                .w_full()
                .flex()
                // Three buttons do not fit beside the words in a narrow pane, and a row of buttons that has no room does not wrap them: they
                // go under the words, at the right.
                .when(then == Then::Send, |row| row.flex_col().gap(px(S1)))
                .when(then == Then::Revert, |row| row.items_center().justify_between().gap(px(S2)))
                .child(truncated_notice(SharedString::from(words), tone))
                .child(
                    div()
                        .flex_none()
                        .when(then == Then::Send, |buttons| buttons.self_end())
                        .flex()
                        .items_center()
                        .gap(px(S1))
                        .child(button(
                            "msg-revert-yes",
                            undo_words(then),
                            theme.warn.opacity(0.22),
                            theme.warn.opacity(0.34),
                            theme.text,
                            ready,
                        ))
                        .children((then == Then::Send).then(|| button("msg-revert-keep", tr!("Keep files and send"), theme.pill_hover, crate::design::press(&theme), theme.text, true)))
                        .child(button("msg-revert-cancel", tr!("Cancel"), theme.pill_hover, crate::design::press(&theme), theme.text_dim, true)),
                ),
        )
        .children(list)
        // Where the agent cannot take its own session back, the way on starts a new one from a summary: it is said here, before the way on is pressed.
        .children(note.map(|words| named(div().w_full().min_w_0().text_color(dim(theme)).child(words), move || format!("msg-revert-note-{ix}"))));
    named(bar, move || format!("msg-revert-confirm-{ix}")).into_any_element()
}

/// How many of the files that a revert would change are named in its question before the rest are counted.
pub(super) const REVERT_FILES_SHOWN: usize = 5;

/// The small round button of a row of a card that holds a glyph and nothing else (the three dots that open a menu, the cross that takes a message back): no outline, a
/// tone under it while the pointer is on it.
pub(super) fn icon_button(id: (&'static str, usize), icon: &'static str, theme: Theme, cx: &App) -> Button {
    let look = ButtonCustomVariant::new(cx).color(gpui_kit::transparent_black()).foreground(theme.text_faint).hover(theme.pill_hover).active(crate::design::press(&theme));
    Button::new(id)
        .custom(look)
        .compact()
        .with_size(Size::XSmall)
        .h(px(PILL))
        .w(px(PILL))
        .px(px(0.0))
        .shaped(Form::Press)
        .tab_stop(true)
        .key_context(crate::controls::stop_context(format!("{}-{}", id.0, id.1)))
        .child(glyph(icon, crate::controls::ICON_SMALL, theme.text_faint))
}

/// A press can arrive after a new conversation or another row has taken this place.
pub(super) struct QueueTarget {
    pub(super) owner: crate::send_policy::Who,
    pub(super) id: Option<u64>,
    pub(super) local: bool,
    pub(super) files: Vec<String>,
}

impl QueueTarget {
    fn current(&self, view: &ChatView, place: usize, text: &str, cx: &App) -> bool {
        if self.owner != view.who_now(cx) || !view.still_waits_at(place, text, &self.files, cx) {
            return false;
        }
        let local = view.first_held(cx).is_some_and(|first| place >= first);
        self.local == local && (local || self.id == view.queue_names(cx).get(place).and_then(|fact| fact.as_ref()).map(|fact| fact.id))
    }
}

enum QueuePress {
    SendNow,
    TakeBack,
}

#[inline(never)]
fn queue_button(button: Button, press: QueuePress, place: usize, text: String, target: std::rc::Rc<QueueTarget>, view: &WeakEntity<ChatView>) -> Button {
    let view = view.clone();
    button.on_click(move |_: &ClickEvent, _, cx| {
        view.update(cx, |this, cx| {
            if target.current(this, place, &text, cx) {
                match press {
                    QueuePress::SendNow => this.queue_send_now(place, text.clone(), cx),
                    QueuePress::TakeBack => { this.unqueue(place, text.clone(), cx); }
                }
            }
        }).ok();
    })
}

/// The one thing that a message that waits offers: to be said now. The agent is asked to stop what it is doing, and this goes first;
/// the other messages stay where they are. A quiet word of the card (`thread_card::action`) that stands at the right of the line, not a button with an outline.
/// Where the agent takes the message into the turn that is at work (`tip` is `None`) the word is `Steer`, which is what it does; where the turn is stopped and the message
/// starts a new one it is `Send now`, and the tip says so.
pub(super) fn send_now_button(
    id: (&'static str, usize),
    place: usize,
    text: String,
    target: std::rc::Rc<QueueTarget>,
    tip: Option<&'static str>,
    theme: Theme,
    view: &WeakEntity<ChatView>,
) -> AnyElement {
    let n = id.1;
    let button = thread_card::action(id, format!("{}-{n}", id.0), if tip.is_none() { tr!("Steer") } else { tr!("Send now") }, dim(theme));
    let mut btn = queue_button(button, QueuePress::SendNow, place, text, target, view);
    if let Some(tip) = tip {
        btn.interactivity().tooltip(widgets::tip(tip, None, None, theme));
    }
    named(btn, move || format!("{}-{n}", id.0)).into_any_element()
}

/// The quiet cross of a message that waits: it is taken back out of the queue and not told to the agent (`ChatView::unqueue`, what `Take it back` in the menu of the row does).
pub(super) fn take_back_button(n: usize, place: usize, text: String, target: std::rc::Rc<QueueTarget>, theme: Theme, view: &WeakEntity<ChatView>, cx: &App) -> AnyElement {
    let button = icon_button(("queue-take-back", n), assets::CLOSE, theme, cx);
    let mut btn = queue_button(button, QueuePress::TakeBack, place, text, target, view);
    btn.interactivity().tooltip(widgets::tip(tr!("Take it back"), None, None, theme));
    named(btn, move || format!("queue-take-back-{n}")).into_any_element()
}

/// What the menu on a row of the queue offers besides "Send now": to change the words (they go back to the field), to go before the
/// message above or after the one below, to be picked to be combined with the lines next to it (or put out of the pick), to be split where it is a combination, or to be taken back out of the queue. `n` is the row, `place` its place among those that wait. The
/// messages from `first_held` on wait for the agent to come up (`held`) and are moved among themselves, never into the engine's own queue; `join` is
/// what the program called the line and how it stands in the pick (`view_strips::queue_join`), none for a line that is not told by name.
#[allow(clippy::too_many_arguments)]
#[inline(never)]
pub(super) fn queue_menu(
    n: usize,
    place: usize,
    total: usize,
    first_held: usize,
    text: String,
    target: std::rc::Rc<QueueTarget>,
    side: bool,
    join: Option<super::view_strips::queue_join::MenuJoin>,
    view: &WeakEntity<ChatView>,
) -> impl Fn(PopupMenu, &mut Window, &mut Context<PopupMenu>) -> PopupMenu + 'static {
    let view = view.clone();
    move |mut menu, _, _| {
        let files = &target.files;
        let mut rows = vec![(tr!("Edit"), "queue-edit")];
        // The group of a row: the engine's queue ends where the messages that wait for the agent begin (the keys of the lines, Shift-Up and Shift-Down, go by the same rule).
        if super::view_strips::queue_walk::moved_to(place, false, total, first_held).is_some() {
            rows.push((tr!("Move up"), "queue-up"));
        }
        if super::view_strips::queue_walk::moved_to(place, true, total, first_held).is_some() {
            rows.push((tr!("Move down"), "queue-down"));
        }
        if let Some(join) = join {
            rows.push((if join.picked { tr!("Unselect") } else { tr!("Select") }, "queue-select"));
            if join.parts >= 2 {
                rows.push((tr!("Split apart"), "queue-split"));
            }
        }
        // The line becomes a question on the side where the Thread may have one and the line carries no files (the side's field takes words).
        if side && files.is_empty() {
            rows.push((tr!("Move to side"), "queue-side"));
        }
        rows.push((tr!("Take it back"), "queue-remove"));
        for (label, name) in rows {
            let (view, text, files, target) = (view.clone(), text.clone(), files.clone(), target.clone());
            menu = menu.item(
                crate::controls::menu_item(move |_, _| {
                    named(div().w_full().min_h(px(crate::controls::MENU_ROW)).flex().items_center().text_size(px(12.5)).child(label), move || format!("{name}-{n}"))
                })
                    .on_click(move |_, window, cx| {
                        view.update(cx, |this, cx| {
                            // The menu stays open for as long as it is read, and the queue goes on under it: a line that is not at its place any more is left alone.
                            if !target.current(this, place, &text, cx) {
                                return;
                            }
                            match name {
                                "queue-edit" => this.queue_edit(place, text.clone(), files.clone(), window, cx),
                                "queue-up" => this.queue_move(place, place - 1, cx),
                                "queue-down" => this.queue_move(place, place + 1, cx),
                                "queue-side" => this.queue_to_side(place, text.clone(), window, cx),
                                "queue-select" => {
                                    if let Some(join) = join {
                                        this.queue_pick_id(join.id, super::view_strips::queue_join::How::Toggle, cx);
                                    }
                                }
                                "queue-split" => {
                                    if let Some(join) = join {
                                        this.queue_split(join.id, join.edited, cx);
                                    }
                                }
                                _ => {
                                    this.unqueue(place, text.clone(), cx);
                                }
                            }
                        })
                        .ok();
                        if matches!(name, "queue-select" | "queue-split") {
                            ChatView::queue_card_stays(cx, &view);
                        }
                    }),
            );
        }
        menu
    }
}

/// What the head of the card of a turn's changes says when it is rested on: a press opens the diff of every file that is listed, or puts them all away (b3598).
const SHOW_EVERY_FILE: &str = tr_const!("Show the changes of every file");
const HIDE_EVERY_FILE: &str = tr_const!("Hide the changes of every file");

/// The card at the end of a turn that changed files, as Cursor draws it: a head that says `12 files changed` (nothing counted beside it: the fold line above the answer says how many lines
/// were added and taken away), with `Undo all`, `Keep all` and `Review` at its right in the quiet ink; a row for each file (`turn::card_rows`: up to five files are all listed, and more than
/// that the first four and a row, `Show 8 more`, that lists the rest where they are, the card growing from it (`motion::reveal` over `thread_card::EASE`, and where motion is not wanted the
/// card is as it ends up); a card opened up to `MOST_EDITED` ends with words that say where the others are). A row is the file's own picture (`files_list::icon_small_of`, the small size of the one family of
/// the Files tree and of the offers of the field), its name and the figures of what was added and taken away; a press on it shows what was changed in it, the whole path is said in a card at its
/// side when it is rested on, and what `FileWays` has (`Open file`, `Copy path`) shows over the end of its name. `Undo all` takes the turn's changes back (what `Revert Turn` was and what the
/// checkpoint line's `Undo` was, `turn::checkpoint_yields`: one way back, not two) and `Keep all` keeps them. It is the Thread's card of the answer's end (`thread_card::ThreadCard` on its
/// `Seat::Turn`, whose measures are Cursor's own): the frame, the pitch of the rows, the sizes of the words and the quiet words are the card's, and this function says only what is in them. The
/// card does not fold: what the turn did is in sight. A press on its head opens the diff of every file that is listed, or puts them all away when each is open (`ChatView::toggle_all`, b3598).
pub(super) fn edits_card(ix: usize, files: &[Edited], theme: Theme, mono: &SharedString, view: &WeakEntity<ChatView>, cx: &App) -> AnyElement {
    use thread_card::{Head, Row, Seat, ThreadCard};
    let seat = Seat::Turn;
    let dim = dim(theme);
    let more_key = format!("edits-more-{ix}");
    let (more_open, moving) = view.read_with(cx, |this, _| this.disclosure(&more_key, false, thread_card::EASE)).unwrap_or((false, None));
    // What the card stands at is one answer (`undo::Standing`): its words and its two buttons are read from it, and so are the presses of them.
    let standing = view.read_with(cx, |this, cx| this.turn_standing(ix, cx)).unwrap_or(undo::Standing::Open);
    let (keep_view, revert_view, review) = (view.clone(), view.clone(), view.clone());
    let kept = standing == undo::Standing::Kept;
    let ground = seat.ground(theme);
    // The mark of the row that says what is left unsaid, and its words, are a step under the quiet ink (`Row::faint`).
    let faint = legible_on(theme.text_dim, ground, theme);
    // The rows of the card that a press opens are stops of the keyboard, each with a handle that is kept from frame to frame (`stops`).
    let stop_of = |name: &str| view.read_with(cx, |this, cx| this.stop_handle(name, cx)).unwrap_or_else(|_| cx.focus_handle());
    // What can be done is quiet words (`thread_card::action`, the card's one shape of them), each known by the name that a script presses it with and by the name that it was
    // known by before (`turn-open-changes-N`, `turn-revert-N`, `turn-keep-all-N`).
    let review = named(
        named(
            named(
                thread_card::action(("review", ix), format!("turn-open-changes-{ix}"), tr!("Review"), dim).on_click(move |_: &ClickEvent, _, cx| {
                    review.update(cx, |_, cx| cx.emit(ChatEvent::Review)).ok();
                }),
                move || format!("chat-review-{ix}"),
            ),
            move || format!("turn-open-changes-{ix}"),
        ),
        move || format!("turn-edits-open-{ix}"),
    )
    .into_any_element();
    let undo = named(
        named(
            div().child(match standing {
                undo::Standing::PutBack => thread_card::said(("turn-revert", ix), tr!("Undone"), red(theme)).into_any_element(),
                // The files are being read and put back: the word of it stands where the button was, and there is no second press to make.
                undo::Standing::Putting => thread_card::said(("turn-revert", ix), tr!("Undoing\u{2026}"), dim).into_any_element(),
                undo::Standing::Open | undo::Standing::Kept => thread_card::action(("turn-revert", ix), format!("turn-revert-{ix}"), tr!("Undo all"), dim)
                    .on_click(move |_: &ClickEvent, window, cx| {
                        revert_view.update(cx, |this, cx| this.revert_turn_changes(ix, window, cx)).ok();
                    })
                    .into_any_element(),
            }),
            move || format!("turn-revert-{ix}"),
        ),
        move || format!("turn-edits-revert-{ix}"),
    )
    .into_any_element();
    let keep = named(
        named(
            thread_card::action(("turn-keep", ix), format!("turn-keep-all-{ix}"), if kept { tr!("Kept") } else { tr!("Keep all") }, if kept { green(theme) } else { dim }).on_click(move |_: &ClickEvent, _, cx| {
                keep_view.update(cx, |this, cx| this.keep_turn_changes(ix, cx)).ok();
            }),
            move || format!("turn-keep-all-{ix}"),
        ),
        move || format!("turn-edits-keep-{ix}"),
    )
    .into_any_element();

    let dirs = cursor::dirs_shown(&files.iter().map(|file| file.path.as_str()).collect::<Vec<_>>());
    // The first rows are there at once; the rest come when the row that lists them is pressed, and go the same way (`glide`).
    let first = turn::card_rows(files.len(), false, MOST_EDITED);
    let listed = turn::card_rows(files.len(), true, MOST_EDITED);
    // The press on the head opens the diff of every file that is listed, or puts them all away when each is open.
    let diff_keys: Vec<String> = (0..if more_open { listed.shown } else { first.shown }).map(|at| format!("edit-{ix}-{at}")).collect();
    let all_open = !diff_keys.is_empty() && view.read_with(cx, |this, _| diff_keys.iter().all(|key| this.is_open(key, false))).unwrap_or(false);
    let (all_view, head_name) = (view.clone(), format!("turn-edits-head-{ix}"));
    let row_of = |at: usize| -> Row {
        let file = &files[at];
        let key = format!("edit-{ix}-{at}");
        let diff = view.read_with(cx, |this, _| this.is_open(&key, false)).unwrap_or(false);
        let name_of_file = crate::os_paths::last_part(&file.path).to_string();
        // The picture that the Files tree gives the same name, in the quiet ink of the row.
        let sign = glyph(crate::files_list::icon_small_of(&name_of_file, false), crate::controls::ICON_SMALL, dim);
        let toggle = view.clone();
        let name = format!("chat-edit-{ix}-{at}");
        // The two buttons at the row's right (his A959): they come with the pointer on the row and the keyboard on it or on them. The group is the one the row names itself by.
        let ways = FileWays {
            ix,
            at,
            path: file.path.clone(),
            group: SharedString::from(format!("edited-{}-row", ix * 1000 + at)),
            row_stop: stop_of(&name),
            ink: legible_on(theme.ok, ground, theme),
            theme,
            view: view.clone(),
        };
        let row = Row::new(("edited", ix * 1000 + at))
            .sign(sign)
            // The name is always in sight; the folder, which is only there where two files have the same name, gives way to it.
            .folder(&dirs[at])
            .name(name_of_file)
            .figures(if file.added == 0 && file.removed == 0 && file.lines.iter().any(Detail::is_ends_only) {
                // A file whose line ends alone changed has no figures, and a row without them would say that it did not change: the row says what did.
                div().flex_none().text_size(px(thread_card::FIGURE)).text_color(dim).child(SharedString::from(tr!("line ends only")))
            } else {
                thread_card::figures((file.added, file.removed), seat, theme, mono)
            })
            .over([ways.into_any_element()])
            // The whole path of the file, as the agent said it, in a card at the row's side.
            .path(file.path.clone())
            .lit(diff)
            .press(move |_: &ClickEvent, _, cx| {
                let key = key.clone();
                toggle.update(cx, |this, cx| this.toggle(&key, ix, cx)).ok();
            })
            .stop(stop_of(&name), name.clone())
            .name_mark(format!("chat-changed-name-{ix}-{at}"))
            .mark(name);
        if diff {
            let body = div().w_full().px(px(S2)).pb(px(S2)).child(details_most(&file.lines, MOST_DETAIL, theme, mono));
            row.under(named(body, move || format!("chat-edit-diff-{ix}-{at}")))
        } else {
            row
        }
    };
    let glided = if more_open || moving.is_some() { listed.shown.saturating_sub(first.shown) } else { 0 };
    // The row that lists the rest is the last of the rows, with the look of a file's row (its height, its tone under the pointer, a quiet picture where the file's is); once the rest is
    // listed, what is left past the cap is words, since only `Review` has them.
    let more = if more_open { listed.more } else { first.more };
    let more_row = more.map(|more| {
        if more_open {
            // Words and no thing: no mark stands before them, but the room that a mark has does, so that they begin where the names of the files above them begin (b3795).
            return Row::new(("edits-left", ix)).sign(div()).name(turn::more_words(more)).faint().name_mark(format!("chat-edits-more-left-{ix}"));
        }
        let toggle = view.clone();
        let key = more_key.clone();
        let name = format!("chat-edits-more-{ix}");
        Row::new(("edits-more", ix))
            .sign(glyph(assets::MORE, crate::controls::ICON_SMALL, faint))
            .name(turn::show_more_words(more))
            .faint()
            .press(move |_: &ClickEvent, _, cx| {
                let key = key.clone();
                toggle.update(cx, |this, cx| this.toggle(&key, ix, cx)).ok();
            })
            .stop(stop_of(&name), name.clone())
            .mark(name)
    });
    let undo_line = undo::footer_line(ix, theme, view, cx).map(|line| div().w_full().px(px(seat.measures().side)).pb(px(S1)).child(line));
    // Nothing is left to keep of what was put back, and nothing is kept while the files are being put back: the card has no `Keep all` then (b4840).
    let ways: Vec<AnyElement> = if standing.offers_ways() { vec![undo, keep, review] } else { vec![undo, review] };
    let head = Head::new(("edits", ix), turn::changed_words(files.len()))
        .actions(ways)
        .press(
            move |_: &ClickEvent, _, cx| {
                all_view.update(cx, |this, cx| this.toggle_all(&diff_keys, ix, cx)).ok();
            },
            widgets::tip(tr!(if all_open { HIDE_EVERY_FILE } else { SHOW_EVERY_FILE }), None, None, theme),
        )
        .stop(stop_of(&head_name), head_name.clone())
        .title_mark(format!("turn-title-{ix}"))
        .lead_mark(format!("turn-changes-{ix}"))
        .mark(head_name);
    ThreadCard::new(seat, theme)
        .named(format!("chat-turn-edits-{ix}"))
        .head(head)
        .parts(undo_line)
        .rows((0..first.shown).map(&row_of))
        .glide((first.shown..first.shown + glided).map(&row_of), moving, ("edits-more-reveal", ix))
        .rows(more_row)
        .element()
}

/// The two buttons at the right of a changed file's row on the card at the end of a turn (his A959, `P7`): `Open file`, which shows the file as a press on a path of the Thread does (the
/// window's Files, `ChatView::open_said_path`; none where the agent is on another computer, for the file is not on this one), and `Copy path`, the path from the folder the agent works
/// in, which is a check for a moment once it is copied. They stand over the end of the file's name and take no room of the row's (`thread_card::Row::over`), they keep their boxes and their places in the Tab order all the time, and their pictures are drawn while the pointer is on the row,
/// the keyboard is on the row or on one of them, and while a copy that was done shows its check (`code_blocks::come_with`). A script knows them as `chat-changed-open-N-M` and
/// `chat-changed-copy-N-M`, N being the place of the card among the items and M the file's place on it. There is no `Load Diff`: a press on the row shows what changed in it.
#[derive(IntoElement)]
struct FileWays {
    ix: usize,
    at: usize,
    path: String,
    group: SharedString,
    row_stop: FocusHandle,
    ink: gpui_kit::Hsla,
    theme: Theme,
    view: WeakEntity<ChatView>,
}

impl RenderOnce for FileWays {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let FileWays { ix, at, path, group, row_stop, ink, theme, view } = self;
        let n = ix * 1000 + at;
        let (local, root) = view.read_with(cx, |this, cx| (this.local, this.agent_root(cx))).unwrap_or((false, None));
        let stop_of = |name: String, cx: &App| view.read_with(cx, |this, cx| this.stop_handle(&name, cx)).unwrap_or_else(|_| cx.focus_handle());
        let open_stop = local.then(|| stop_of(format!("chat-changed-open-{ix}-{at}"), cx));
        let copy_stop = stop_of(format!("chat-changed-copy-{ix}-{at}"), cx);
        let copied = window.use_keyed_state(("chat-changed-copied", n), cx, |_, _| None::<std::time::Instant>);
        let done = code_blocks::copy_is_up(&copied, cx);
        let shown = {
            let stops: Vec<&FocusHandle> = [&row_stop].into_iter().chain(open_stop.iter()).chain([&copy_stop]).collect();
            code_blocks::come_with(&group, &stops, done, window)
        };
        // The row's own wash stands under the buttons, so that the end of the name is not read through them: it comes with their pictures (the group's hover, or at once where the keyboard is on
        // them or a copy that was done keeps its check in sight).
        let wash = crate::design::hover_over(&theme, thread_card::Seat::Turn.ground(theme));
        let wash_now = shown.as_ref() == crate::controls::NO_GROUP;
        let open = open_stop.as_ref().map(|stop| {
            let (asked, said) = (view.clone(), path.clone());
            let button = crate::controls::icon_button(("chat-changed-open", n), assets::OPEN, theme)
                .tip(tr!("Open file"), None)
                .shown_with(shown.clone())
                .track_focus(stop)
                .tab_stop(true)
                .key_context(crate::controls::stop_context(format!("chat-changed-open-{ix}-{at}")))
                .focus_visible(move |style| style.shadow(crate::design::focus_ring(&theme)))
                .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
                .on_click(move |_: &ClickEvent, _, cx| {
                    // The press is the button's own: it does not open or shut the diff under the row.
                    cx.stop_propagation();
                    asked.update(cx, |this, cx| this.open_said_path(&said, cx)).ok();
                });
            named(div().flex_none().child(button), move || format!("chat-changed-open-{ix}-{at}"))
        });
        if open.is_none() {
            forget_named(&format!("chat-changed-open-{ix}-{at}"));
        }
        // What is copied is the path from the folder of the agent, as the card says it: a path that is not inside that folder, or that is said from it already, is copied as it is.
        let relative = root.as_ref().and_then(|root| crate::os_paths::inside(&path, &root.to_string_lossy())).unwrap_or(&path).to_string();
        let copy = code_blocks::CopyButton { id: ("chat-changed-copy", n).into(), name: format!("chat-changed-copy-{ix}-{at}"), tip: tr!("Copy path"), text: relative, ink }
            .element(&copy_stop, shown, &copied, theme, cx);
        // The buttons stand over the end of the name (`Row::over`) and take no room of the row's: the figures stand at its end whether they show or not.
        div()
            .flex_none()
            .flex()
            .items_center()
            .gap(px(S1))
            .pl(px(S1))
            .shaped(Form::Chip)
            .when(wash_now, move |this| this.bg(wash))
            .when(!wash_now, move |this| this.group_hover(group, move |style| style.bg(wash)))
            .children(open)
            .child(named(div().flex_none().child(copy), move || format!("chat-changed-copy-{ix}-{at}")))
    }
}

/// The chip of a file that is a card: the card in a box of its own, known by `id`. A picture has no card (`media_row::thumbnail` is its chip).
pub(super) fn file_chip(card: Attachment, id: (&'static str, usize)) -> gpui_kit::Stateful<Div> {
    div().id(id).flex_none().child(card)
}

/// A file, as a card: what kind it is, and where it is when it is rested on. What it weighs in the message that it goes along with is a
/// badge beside its name (see `weight_words`), so that the weight is seen before the message is sent. A picture is not a card but a
/// thumbnail with no words (`media_row::look_of` tells which, and `media_row::thumbnail` draws it): it is never given here. `called` is
/// what a text that was pasted is named by its place among the files of the message (`paste_chip::names`); another file is not named by it.
pub(super) fn file_card(path: &str, called: Option<&str>, size: Option<u64>, lines: Option<usize>, id: (&'static str, usize), theme: Theme) -> Attachment {
    if let Some(kind) = context::kind_of_file(path, &context_dir()) {
        let words = CardWords::read(path, kind);
        return words.card(kind, path, called, (size, lines), id, theme);
    }
    plain_file_card(path, (size, lines), id, theme)
}

fn plain_file_card(path: &str, (size, lines): Weight, id: (&'static str, usize), theme: Theme) -> Attachment {
    let name = media_row::name_on_chip(path, None);
    let extension = Path::new(path).extension().map(|extension| extension.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
    let media = AttachmentMedia::new().child(glyph(crate::files_list::icon_of(path, false, false), crate::controls::ICON, theme.text_dim));
    let kind = if extension.is_empty() { tr!("File").to_string() } else { extension.to_ascii_uppercase() };
    attachment_card(name, path.to_string(), media, kind, size, lines, id, theme)
}

/// What an `@` mention read for the message (the changes, the terminal, a folder, a page, a symbol), as a card like a file's: the
/// picture of its kind, its name, and what it weighs. It is the file that was written for it that goes along.
pub(super) fn context_card(pill: &context::Pill, path: &str, size: Option<u64>, lines: Option<usize>, id: (&'static str, usize), theme: Theme) -> Attachment {
    let under = match pill.kind {
        context::Kind::Review => super::review_chip::sent_words(path).map(|(_, under)| under),
        context::Kind::Quote => super::thread_refs::quote::sent_words(path).map(|words| words.under),
        context::Kind::Citation => super::thread_refs::cite::sent_words(path).map(|words| words.under),
        _ => None,
    };
    draw_context_card(pill, path, (size, lines), under, id, theme)
}

fn draw_context_card(pill: &context::Pill, path: &str, (size, lines): Weight, under: Option<String>, id: (&'static str, usize), theme: Theme) -> Attachment {
    // The lines and the size of an earlier Thread's block mean nothing to a person (the block is made, not written): the card says its name and
    // what it is, and the badge that would take room from the name is not there.
    // The same for an element that was picked on a page: its words are a record that the program made, and the card says its name.
    // The same for a review: its words are what the program told the agent, and the card says its name and how many comments it holds.
    // The same for a window that a key took the picture of: its words are the names that the program wrote, and the card says them.
    // The same for a quote: its words are the passage with a line that says whose it is, and the card says the Thread it came from.
    // The same for a citation: its file is the record of the passage, the comment and the place, and the card says the first words of the passage and of the comment.
    let (size, lines) =
        if matches!(pill.kind, context::Kind::Thread | context::Kind::Annotation | context::Kind::Review | context::Kind::Window | context::Kind::Quote | context::Kind::Citation) { (None, None) } else { (size, lines) };
    let media = AttachmentMedia::new().child(glyph(pill.kind.icon(), crate::controls::ICON, theme.text_dim));
    // An annotation is called by what it is and its number (`Annotation 2`), which says its kind already: the element it stands for is in its tip.
    // A review is called `Review`, and what stands under its name is how many comments it holds and in how many files (`review_chip::under`).
    let under = match pill.kind {
        context::Kind::Annotation => String::new(),
        context::Kind::Review | context::Kind::Quote | context::Kind::Citation => under.unwrap_or_default(),
        // Words from a Terminal say that they are, and that their lines are no longer in it once a press has found that.
        context::Kind::Excerpt => super::view_excerpt::under(path, pill),
        _ => kind_under(pill),
    };
    attachment_card(pill.label.clone(), context_tip(pill, path), media, under, size, lines, id, theme)
}

/// What a pill says when it is rested on: what it stands for where it knows (an element: the first lines of its words), and where its file
/// is kept else. A chip that was sent is called by its kind and says `Element · PATH`.
pub(super) fn context_tip(pill: &context::Pill, path: &str) -> String {
    pill.tip.clone().unwrap_or_else(|| format!("{} \u{b7} {path}", pill.kind.title()))
}

/// What the small print of a pill names first: its kind, unless the pill is called by its kind already. That is what a chip of a message
/// that was sent is, since the label it had in the field is not kept in the message: `Element` over `Element` said it twice.
pub(super) fn kind_under(pill: &context::Pill) -> String {
    if pill.label == pill.kind.title() { String::new() } else { pill.kind.title().to_string() }
}

/// The card of anything that goes along with a message: its media, its name, and under it what kind it is and what it weighs. Where there
/// is nothing to say under the name, the card is that one line, in the middle of the height that every card has.
#[allow(clippy::too_many_arguments)]
pub(super) fn attachment_card(name: String, tip: String, media: AttachmentMedia, kind: String, size: Option<u64>, lines: Option<usize>, id: (&'static str, usize), theme: Theme) -> Attachment {
    // Known to a script by its card's name and `-weight-` and its place, and by the words that it says (as `probe::slug` writes them): `-name-`
    // is the name with its badge, `-about-` the column of text and is there only where there is a small print under the name.
    let badge = weight_words(size, lines).map(|words| {
        named(
            div()
                .flex_none()
                .px(px(S1 + 1.0))
                .shaped(Form::Chip)
                .bg(theme.pill_active)
                .text_size(px(10.0))
                .line_height(relative(1.5))
                .text_color(dim(theme))
                .child(SharedString::from(words)),
            move || format!("{}-weight-{}", id.0, id.1),
        )
    });
    let (name, about) = (SharedString::from(name), SharedString::from(about_words(&kind, size, lines)));
    let said = name.clone();
    let title = named(
        div().max_w_full().min_w_0().flex().items_center().gap(px(S1)).child(AttachmentTitle::new(name)).children(badge),
        move || format!("{}-name-{}-{}", id.0, id.1, crate::probe::slug(&said, || "card".to_string())),
    );
    let content = AttachmentContent::new().child(title);
    let content = if about.is_empty() {
        content
    } else {
        let said = about.clone();
        named(content.description(AttachmentDescription::new(about)), move || format!("{}-about-{}-{}", id.0, id.1, crate::probe::slug(&said, || "card".to_string())))
    };
    Attachment::new()
        .id(id)
        .with_size(Size::XSmall)
        .when(!tip.is_empty(), |card| card.tooltip(SharedString::from(tip)))
        .media(media)
        .content(content)
}

/// What a file weighs in the message that it goes along with, as the badge beside its name says it: its lines, when they were counted
/// (`140 lines`), else its size (`12 KB`); nothing when neither is known (a file of the project that was sent a while ago is not looked
/// at again; what the window kept for a message is, once: see `kept_info`).
pub(super) fn weight_words(size: Option<u64>, lines: Option<usize>) -> Option<String> {
    match (lines, size) {
        (Some(lines), _) => Some(tr_n!(lines, "{shown} line", "{shown} lines", shown = crate::diff::thousands(lines))),
        (None, Some(bytes)) => Some(crate::figures::size_words(bytes)),
        (None, None) => None,
    }
}

/// The small print under the name of a file: what kind it is, and its size where the badge says its lines instead. A card whose name is
/// its kind already gives no kind (`""`, see `kind_under`): what is left is the size, or nothing, which the card does not draw.
pub(super) fn about_words(kind: &str, size: Option<u64>, lines: Option<usize>) -> String {
    match (size, lines) {
        (Some(bytes), Some(_)) if kind.is_empty() => crate::figures::size_words(bytes),
        (Some(bytes), Some(_)) => format!("{kind} \u{b7} {}", crate::figures::size_words(bytes)),
        _ => kind.to_string(),
    }
}

type Weight = (Option<u64>, Option<usize>);

/// The readers for special cards can also open files. Bring their text back with the weight so that a cold
/// tooltip or description cannot put that work back in the frame. The key binding and Terminal state stay live.
#[derive(Default)]
struct CardWords {
    label: Option<String>,
    tip: Option<String>,
    under: Option<String>,
    excerpt_run: bool,
}

impl CardWords {
    fn read(path: &str, kind: context::Kind) -> Self {
        use super::context::Kind;
        let mut words = Self::default();
        match kind {
            Kind::Thread | Kind::Annotation => {
                let read = if kind == Kind::Thread { super::thread_refs::sent_words(path) } else { super::annotation_chip::sent_words(path) };
                if let Some((label, tip)) = read {
                    words.label = Some(label);
                    words.tip = tip;
                }
            }
            Kind::Quote => {
                if let Some(read) = super::thread_refs::quote::sent_words(path) {
                    (words.label, words.tip, words.under) = (Some(read.label), Some(read.tip), Some(read.under));
                }
            }
            Kind::Citation => {
                if let Some(read) = super::thread_refs::cite::sent_words(path) {
                    (words.label, words.tip, words.under) = (Some(read.label), Some(read.tip), Some(read.under));
                }
            }
            Kind::Excerpt => {
                if let Some(read) = super::view_excerpt::sent_words(path) {
                    words.label = Some(read.label);
                    words.tip = Some(read.tip);
                    words.excerpt_run = crate::excerpt::record_of(path).is_some_and(|record| record.run.is_some());
                }
            }
            Kind::Review => {
                if let Some((tip, under)) = super::review_chip::sent_words(path) {
                    (words.tip, words.under) = (Some(tip), Some(under));
                }
            }
            Kind::Window => {
                if let Some((label, tip)) = super::window_chip::sent_words(path) {
                    (words.label, words.tip) = (Some(label), Some(tip));
                }
            }
            Kind::Paste => words.tip = paste_chip::preview(path),
            _ => {}
        }
        words
    }

    fn excerpt_tip(&self, path: &str) -> Option<String> {
        let tip = self.tip.as_ref()?;
        let last = if crate::excerpt::is_lost(path) {
            tr!(crate::excerpt::NOT_IN_THE_TERMINAL).to_string()
        } else if self.excerpt_run {
            match crate::keymap::live::hint("go-back") {
                Some(chord) => tr_f!("Press to show it in the Terminal \u{b7} {chord} comes back", chord = chord),
                None => tr!("Press to show it in the Terminal").to_string(),
            }
        } else {
            return Some(tip.clone());
        };
        let (head, _) = tip.rsplit_once("\n\n")?;
        Some(format!("{head}\n\n{last}"))
    }

    fn card(&self, kind: context::Kind, path: &str, called: Option<&str>, weight: Weight, id: (&'static str, usize), theme: Theme) -> Attachment {
        let label = self.label.clone().unwrap_or_else(|| kind.title().to_string());
        let mut pill = context::Pill { kind, label, tip: self.tip.clone() };
        match kind {
            context::Kind::Paste => return paste_chip::paste_card(called.unwrap_or(kind.title()), context_tip(&pill, path), weight.0, weight.1, id, theme),
            context::Kind::Excerpt => pill.tip = self.excerpt_tip(path),
            context::Kind::Quote if id.0 == "user-file" => {
                if let Some(tip) = &mut pill.tip {
                    let way = match crate::keymap::live::hint("go-back") {
                        Some(chord) => tr_f!("Press to show where it was said \u{b7} {chord} comes back", chord = chord),
                        None => tr!("Press to show where it was said").to_string(),
                    };
                    tip.push_str("\n\n");
                    tip.push_str(&way);
                }
            }
            _ => {}
        }
        draw_context_card(&pill, path, weight, self.under.clone(), id, theme)
    }
}

#[derive(Default)]
pub(super) struct KeptInfo {
    pub(super) weight: Weight,
    words: CardWords,
}

impl KeptInfo {
    pub(super) fn excerpt_label(&self) -> Option<String> {
        self.words.label.clone()
    }

    pub(super) fn excerpt_tip(&self, path: &str) -> Option<String> {
        self.words.excerpt_tip(path)
    }

    fn bytes(&self, path: &str) -> usize {
        let text = [&self.words.label, &self.words.tip, &self.words.under];
        path.len() + std::mem::size_of::<Self>() + text.into_iter().flatten().map(String::capacity).sum::<usize>()
    }

    fn read(path: &str, kind: context::Kind) -> Self {
        let weight = read_weight(Path::new(path)).map_or((None, None), |(size, lines)| (Some(size), lines));
        Self { weight, words: CardWords::read(path, kind) }
    }
}

const MOST_KEPT_WEIGHTS: usize = 256;
const KEPT_BYTES: usize = 1 << 20;
const KEPT_READS: usize = 4;

type Readers = HashSet<WeakEntity<ChatView>>;

struct CachedInfo {
    info: Arc<KeptInfo>,
    used: u64,
}

#[derive(Default)]
struct KeptCache {
    ready: HashMap<Arc<str>, CachedInfo>,
    clock: u64,
    bytes: usize,
    reading: HashMap<Arc<str>, Readers>,
    retry: Readers,
}

impl KeptCache {
    // A hit is one lookup. Find the least recently used entry only when a new one needs its room.
    fn get(&mut self, path: &str) -> Option<Arc<KeptInfo>> {
        let cached = self.ready.get_mut(path)?;
        self.clock += 1;
        cached.used = self.clock;
        Some(cached.info.clone())
    }

    // Bound the retained payload (including paths and preview allocations) and the number of table slots
    // separately. An unreadable attachment still has a cache entry, so it cannot keep waking the view.
    fn insert(&mut self, path: Arc<str>, mut info: KeptInfo) {
        if info.bytes(&path) > KEPT_BYTES {
            info.words = CardWords::default();
        }
        let bytes = info.bytes(&path);
        if bytes > KEPT_BYTES {
            return;
        }
        if let Some(previous) = self.ready.remove(&path) {
            self.bytes -= previous.info.bytes(&path);
        }
        while self.ready.len() >= MOST_KEPT_WEIGHTS || self.bytes + bytes > KEPT_BYTES {
            let Some((old, _)) = self.ready.iter().min_by_key(|(_, entry)| entry.used) else { break };
            let old = old.clone();
            if let Some(removed) = self.ready.remove(&old) {
                self.bytes -= removed.info.bytes(&old);
            }
        }
        self.bytes += bytes;
        self.clock += 1;
        self.ready.insert(path, CachedInfo { info: Arc::new(info), used: self.clock });
    }

    // Only keep paths for running jobs. At capacity, wake the view when a slot opens and let the next
    // frame ask for what is still visible. Fast scrolling cannot leave a queue of obsolete reads.
    fn request(&mut self, path: &str, view: &WeakEntity<ChatView>) -> Option<Arc<str>> {
        if let Some(waiting) = self.reading.get_mut(path) {
            waiting.insert(view.clone());
            return None;
        }
        if self.reading.len() >= KEPT_READS {
            self.retry.insert(view.clone());
            return None;
        }
        let path: Arc<str> = path.into();
        self.reading.insert(path.clone(), HashSet::from([view.clone()]));
        Some(path)
    }

    fn finish(&mut self, path: Arc<str>, info: KeptInfo) -> Readers {
        let mut views = self.reading.remove(&path).unwrap_or_default();
        views.extend(self.retry.drain());
        // A paste may have supplied its exact count while the file was being read.
        if !self.ready.contains_key(&path) {
            self.insert(path, info);
        }
        views
    }
}

std::thread_local! {
    static KEPT: RefCell<KeptCache> = RefCell::new(KeptCache::default());
}

pub(super) fn kept_info(path: &str, view: &WeakEntity<ChatView>, cx: &App) -> Option<Arc<KeptInfo>> {
    let kind = context::kind_of_file(path, &context_dir())?;
    if path.len() > KEPT_BYTES - std::mem::size_of::<KeptInfo>() {
        return None;
    }
    KEPT.with(|cache| {
        let mut cache = cache.borrow_mut();
        if let Some(info) = cache.get(path) {
            return Some(info);
        }
        let path = cache.request(path, view)?;
        cx.spawn(async move |cx| {
            let file = path.clone();
            let info = cx.background_executor().spawn(async move { KeptInfo::read(&file, kind) }).await;
            let views = KEPT.with(|cache| cache.borrow_mut().finish(path, info));
            for view in views {
                view.update(cx, |_, cx| cx.notify()).ok();
            }
        }).detach();
        None
    })
}

pub(super) fn kept_card(path: &str, called: Option<&str>, id: (&'static str, usize), theme: Theme, view: &WeakEntity<ChatView>, cx: &App) -> Attachment {
    let Some(kind) = context::kind_of_file(path, &context_dir()) else {
        return plain_file_card(path, (None, None), id, theme);
    };
    match kept_info(path, view, cx) {
        Some(info) => info.words.card(kind, path, called, info.weight, id, theme),
        None => CardWords::default().card(kind, path, called, (None, None), id, theme),
    }
}

/// A paste supplies both its preview and its count before the next frame, even above the disk threshold.
pub(super) fn note_weight(path: &str, size: u64, lines: Option<usize>) {
    // The sole caller, paste_chip::keep, has just put the preview in its cache.
    let words = CardWords { tip: paste_chip::preview(path), ..Default::default() };
    KEPT.with(|cache| cache.borrow_mut().insert(path.into(), KeptInfo { weight: (Some(size), lines), words }));
}

/// Drive a completed lookup without a window for the file and paste tests.
#[cfg(test)]
pub(super) fn loaded_info(path: &str) -> Option<Arc<KeptInfo>> {
    let kind = context::kind_of_file(path, &context_dir())?;
    KEPT.with(|cache| {
        let mut cache = cache.borrow_mut();
        if !cache.ready.contains_key(path) {
            cache.insert(path.into(), KeptInfo::read(path, kind));
        }
        cache.get(path)
    })
}

#[cfg(test)]
pub(super) fn kept_weight(path: &str) -> Weight {
    loaded_info(path).map_or((None, None), |info| info.weight)
}

/// Count only small files, including one exactly at the limit. Bound the read even if the file grows after stat.
fn read_weight(path: &Path) -> Option<(u64, Option<usize>)> {
    use std::io::Read as _;
    let size = std::fs::metadata(path).ok().filter(|meta| meta.is_file())?.len();
    if size > COUNT_LINES_UP_TO {
        return Some((size, None));
    }
    let mut bytes = Vec::with_capacity(size as usize);
    let file = std::fs::File::open(path).ok()?;
    file.take(COUNT_LINES_UP_TO + 1).read_to_end(&mut bytes).ok()?;
    if bytes.len() as u64 > COUNT_LINES_UP_TO {
        return Some((std::fs::metadata(path).ok()?.len(), None));
    }
    Some((bytes.len() as u64, lines_in(&bytes)))
}

#[cfg(test)]
mod kept_tests {
    use super::*;

    #[test]
    fn only_four_distinct_files_can_be_in_flight_and_a_busy_view_can_retry() {
        let view = WeakEntity::new_invalid();
        let mut cache = KeptCache::default();
        for at in 0..KEPT_READS {
            let path = at.to_string();
            assert!(cache.request(&path, &view).is_some());
            assert!(cache.request(&path, &view).is_none());
        }
        let other = WeakEntity::new_invalid();
        assert!(cache.request("0", &other).is_none());
        assert!(cache.request("later", &view).is_none());
        assert_eq!(cache.reading.len(), KEPT_READS);
        assert_eq!(cache.reading["0"].len(), 2);
        assert!(cache.retry.contains(&view));
        assert_eq!(cache.finish("0".into(), KeptInfo::default()), HashSet::from([view.clone(), other]));
        assert!(cache.retry.is_empty());
        assert!(cache.request("later", &view).is_some());
    }

    #[cfg(feature = "offscreen")]
    #[gpui_kit::test]
    fn a_cold_frame_does_no_read_and_the_next_frame_sees_the_answer(cx: &mut gpui_kit::TestAppContext) {
        let view = WeakEntity::new_invalid();
        let file = crate::testkit::scratch::Scratch::at(context_dir().join(format!("diff-cold-{}.diff", std::process::id())));
        let path = file.to_str().unwrap();
        std::fs::create_dir_all(context_dir()).unwrap();
        cx.update(|cx| {
            assert!(kept_info(path, &view, cx).is_none());
            assert!(kept_info(path, &view, cx).is_none());
            KEPT.with(|cache| {
                let cache = cache.borrow();
                assert!(cache.reading.contains_key(path));
                assert!(!cache.ready.contains_key(path));
            });
            // The file did not exist in the frame. Only a deferred reader can see these bytes.
            std::fs::write(path, b"a\nb").unwrap();
        });
        cx.run_until_parked();
        std::fs::remove_file(path).unwrap();
        cx.update(|cx| assert_eq!(kept_info(path, &view, cx).unwrap().weight, (Some(3), Some(2))));
    }

    #[test]
    fn inserting_past_the_limit_keeps_the_other_entries_and_replacing_one_does_not_evict_another() {
        let mut cache = KeptCache::default();
        for at in 0..=MOST_KEPT_WEIGHTS {
            cache.insert(at.to_string().into(), KeptInfo::default());
        }
        assert_eq!(cache.ready.len(), MOST_KEPT_WEIGHTS);
        assert!(!cache.ready.contains_key("0"));
        for at in 1..=MOST_KEPT_WEIGHTS {
            assert!(cache.ready.contains_key(at.to_string().as_str()));
        }
        let bytes = cache.bytes;
        cache.insert("1".into(), KeptInfo::default());
        assert_eq!((cache.ready.len(), cache.bytes), (MOST_KEPT_WEIGHTS, bytes));
    }

    #[test]
    fn scrolling_back_and_forth_only_reloads_the_part_that_did_not_fit() {
        let mut cache = KeptCache::default();
        let beyond = 64;
        let paths: Vec<_> = (0..MOST_KEPT_WEIGHTS + beyond).map(|at| at.to_string()).collect();
        for path in &paths {
            cache.insert(path.as_str().into(), KeptInfo::default());
        }
        for reverse in [true, false] {
            let mut missed = 0;
            for at in 0..paths.len() {
                let path = &paths[if reverse { paths.len() - 1 - at } else { at }];
                if cache.get(path).is_none() {
                    missed += 1;
                    cache.insert(path.as_str().into(), KeptInfo::default());
                }
            }
            assert_eq!(missed, beyond);
        }
    }

    #[test]
    fn preview_storage_is_bounded_and_late_reads_cannot_replace_the_count_from_a_paste() {
        let mut cache = KeptCache::default();
        for path in ["one", "two", "three"] {
            let words = CardWords { tip: Some("a".repeat(KEPT_BYTES / 2)), ..Default::default() };
            cache.insert(path.into(), KeptInfo { weight: (Some(19), Some(2)), words });
            assert!(cache.bytes <= KEPT_BYTES);
            assert_eq!(cache.ready.len(), 1);
        }
        cache.finish("three".into(), KeptInfo::default());
        assert_eq!(cache.ready["three"].info.weight, (Some(19), Some(2)));
        assert_eq!(cache.bytes, cache.ready["three"].info.bytes("three"));
    }

    #[test]
    fn the_line_limit_includes_the_last_byte_and_counts_only_text() {
        let file = crate::testkit::scratch::Scratch::new("kept-weight");
        let mut bytes = vec![b'x'; COUNT_LINES_UP_TO as usize];
        bytes[1] = b'\n';
        std::fs::write(file.path(), &bytes).unwrap();
        assert_eq!(read_weight(file.path()), Some((COUNT_LINES_UP_TO, Some(2))));
        bytes.push(b'\n');
        std::fs::write(file.path(), &bytes).unwrap();
        assert_eq!(read_weight(file.path()), Some((COUNT_LINES_UP_TO + 1, None)));
        std::fs::write(file.path(), b"x\0\n").unwrap();
        assert_eq!(read_weight(file.path()), Some((3, None)));
        std::fs::write(file.path(), b"").unwrap();
        assert_eq!(read_weight(file.path()), Some((0, Some(0))));
    }
}

mod suggest_path;
pub(super) use suggest_path::{file_named, files_there};
#[cfg(test)]
mod suggest_path_tests;
#[cfg(test)]
mod hostile_tests;
#[cfg(test)]
mod chip_words_tests;
#[cfg(test)]
mod silent_words_tests;
#[cfg(test)]
mod busy_words_tests;
#[cfg(test)]
mod long_start_tests;
