//! The card of a first Thread that has to fetch something before it can start (`pack_adapter_first_start_offline_1203`, the owner's A1223d: the first Claude Thread began to
//! download "the Claude SDK" with no word on screen, there was no network, and it ended in an error).
//!
//! It stands where the quiet line of a start stands (under the field in the middle of the pane, `render`), from the moment `cursio acp` says what it is about to fetch
//! (`Event::Fetching`, before a byte has come) until the agent says hello, and it says three things: what is happening (`Preparing Claude Code's Thread`), what is fetched and how
//! big it is (the whole of the agent's program where there is none of the person's own, only the small part where there is one), and how far it has come, with `Stop`. Nothing in
//! it is a state of the agent: no word of failure, and the wait is never called an end while the program that fetches is alive; the end is the person's `Stop` or the failure that
//! the band tells (`thread_states::adapter_words`).

use super::*;
use crate::design::{self, Form, Shaped, Tone};
use gpui_kit::RenderOnce;
use gpui_kit::component::button::{Button, ButtonCustomVariant};
use gpui_kit::component::Size;

/// The height of a button of the cards of a Thread (`chat_states::BUTTON`): `Stop` is a button of the same hand as `Try again` under the failure that may follow it.
const BUTTON: f32 = 28.0;

/// What the card is told: who the Thread is with, what is about to be fetched, and how far it has come.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Fetch {
    pub(super) who: String,
    /// The agent's own program is among what is fetched (nothing of the person's stands in its place).
    pub(super) whole: bool,
    /// About how many megabytes come over the line in all.
    pub(super) mb: u32,
    /// The seconds that the fetch has gone on (`Event::Preparing`), none before the first count came.
    pub(super) secs: Option<u32>,
    /// How much of the package has come (`adapters::fetched_so_far`), once it is worth telling.
    pub(super) bytes: Option<u64>,
    /// For how many seconds the folder of the install has stood as it is (`adapters::idle_for`), where an install of Cursio's own goes on: a fetch of an agent's launcher has no folder to look at.
    pub(super) idle: Option<u32>,
}

/// The size of the whole fetch, as the card says it: `about 197 MB`, in whole megabytes, for it is a guess and `about 12.0 MB` claims more than the card knows (what has come is
/// counted to a tenth, `how_far`).
fn size_of(mb: u32) -> String {
    crate::transfer::megabytes(u64::from(mb) << 20).replace(".0 ", " ")
}

/// The title: what is going on, in the agent's name.
pub(super) fn title(who: &str) -> String {
    let who = if who.trim().is_empty() { tr!("The agent") } else { who.trim() };
    tr_f!("Preparing {agent}\u{2019}s Thread", agent = who)
}

/// What is fetched, and why it is: said once, before the fetch has gone far. The title names the agent, so the words do not. Where the person's own program is used only the small part
/// of the Thread comes, and the sentence says which program runs; where there is none the copy that the Thread brings is said to be a copy, with its size, so that nobody wonders what 200 MB is.
pub(super) fn what_is_fetched(who: &str, whole: bool, mb: u32) -> String {
    let who = if who.trim().is_empty() { tr!("The agent") } else { who.trim() };
    // A launcher that no card of ours knows says no size: it is fetching what that agent runs.
    if mb == 0 {
        return tr!("Downloading what the Thread needs, once.").to_string();
    }
    let size = size_of(mb);
    if whole {
        tr_f!("Not found on this computer: downloading a copy, about {size}, once.", size = size)
    } else {
        tr_f!("Downloading about {size}, once. It runs the {agent} you already have.", size = size, agent = who)
    }
}

/// A size stays with its unit: `197 MB` is never broken between its number and `MB` (the Russian words have the same `MB`), which a narrow pane did (`about 197` over `MB, once.`).
/// Done where the card is drawn and not in the words themselves, which stay as the tables and the tests have them.
fn with_units(text: &str) -> String {
    crate::chat_states::keep_last_two(&text.replace(" MB", "\u{a0}MB"))
}

/// How far the fetch has come, in one quiet line: the time that has gone by and what has arrived, from the first moment that is worth telling. Digits of one width, so that the
/// line changes where it stands and moves nothing beside it. From the first minute (`adapters::STILL_FROM`) the line says that the download is still going and keeps the seconds of
/// its time (`adapters::install_time`): npm goes on for a quarter of an hour behind this card when the network does not answer, and a line that only said `Downloading` and `1m` stood
/// still for a minute at a time.
pub(super) fn how_far(fetch: &Fetch) -> String {
    let Some(secs) = fetch.secs.filter(|secs| *secs >= crate::adapters::COUNT_FROM) else {
        return tr!("Downloading\u{2026}").to_string();
    };
    let span = crate::adapters::install_time(secs);
    let still = secs >= crate::adapters::STILL_FROM;
    let line = match fetch.bytes.filter(|bytes| *bytes >= (1 << 20) && fetch.mb > 0) {
        Some(bytes) => {
            let (done, size) = (crate::transfer::megabytes(bytes), size_of(fetch.mb));
            if still {
                tr_f!("Still downloading\u{2026} {span}, {done} of about {size}", span = span, done = done, size = size)
            } else {
                tr_f!("Downloading\u{2026} {span}, {done} of about {size}", span = span, done = done, size = size)
            }
        }
        None if still => tr_f!("Still downloading\u{2026} {span}", span = span),
        None => tr_f!("Downloading\u{2026} {span}", span = span),
    };
    // A folder that has stood as it is for a minute says that nothing has come in that time, so that a fetch that sits is told as one that sits and not only as a long one.
    match fetch.idle.filter(|idle| *idle >= crate::adapters::STILL_FROM) {
        Some(idle) => tr_f!("{line}, nothing new for {idle}", line = line, idle = crate::adapters::install_time(idle)),
        None => line,
    }
}

/// How much of the whole has come, from 0 to 1, for the thin line under the words. None until the size of what has come is worth telling: a line that sat at nothing says nothing.
pub(super) fn share(fetch: &Fetch) -> Option<f32> {
    let bytes = fetch.bytes.filter(|bytes| *bytes >= (1 << 20))?;
    if fetch.mb == 0 {
        return None;
    }
    let whole = u64::from(fetch.mb) << 20;
    // npm writes more than it downloads (a package's tarball and the files it holds), so what is on the disk may pass the size said: the line stops short of the end, which is the
    // end of the wait and not of the count.
    Some((bytes as f32 / whole as f32).clamp(0.0, 0.97))
}

/// The card, with the press of `Stop` handled by `stop`.
pub(super) fn start_card(fetch: Fetch, theme: Theme, stop: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> AnyElement {
    StartCard { fetch, theme, stop: std::rc::Rc::new(stop) }.into_any_element()
}

/// What a press of `Stop` runs. Shared, because the card is built again on every frame and the press has to outlive each build.
type OnStop = std::rc::Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

#[derive(IntoElement)]
struct StartCard {
    fetch: Fetch,
    theme: Theme,
    stop: OnStop,
}

impl RenderOnce for StartCard {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = self.theme;
        let dim = dim(theme);
        let fetch = &self.fetch;
        let face = match crate::mark::auto_logo(&fetch.who) {
            Some(logo) => widgets::Face::Logo(logo),
            None => widgets::Face::Initials(crate::rail::monogram(&fetch.who)),
        };
        let stop = self.stop.clone();
        // A pill that can be seen on the card: the step below the card's own (`Tone::Sunken`), as the buttons of the band that stands over the field are. In the card's own step it was words only.
        let look = ButtonCustomVariant::new(cx)
            .color(design::fill(&theme, Tone::Sunken))
            .foreground(theme.text)
            .hover(design::hover(&theme, Tone::Sunken))
            .active(design::pressed(&theme, Tone::Sunken));
        let button = Button::new("chat-fetch-stop")
            .label(tr!("Stop"))
            .custom(look)
            .with_size(Size::Small)
            .h(px(BUTTON))
            .px(px(S3))
            .shaped(Form::Control)
            .text_size(px(ROW))
            .font_weight(FontWeight::MEDIUM)
            .tab_stop(true)
            .key_context(crate::controls::stop_context("chat-fetch-stop"))
            .on_click(move |event: &ClickEvent, window, cx| stop(event, window, cx));
        // The thin line under the words: what has come of what is said, once it is worth telling. It is the one moving thing in the card, and says nothing the words do not.
        let line = share(fetch).map(|share| {
            named(
                div()
                    .w_full()
                    .h(px(3.0))
                    .shaped(Form::Round)
                    .bg(theme.outline_of(theme.field_ground()))
                    .child(div().h_full().w(gpui_kit::relative(share)).shaped(Form::Round).bg(theme.working())),
                || "chat-fetch-line".to_string(),
            )
        });
        named(
            div()
                .w_full()
                .max_w(px(460.0))
                .flex()
                .flex_col()
                .gap(px(S2))
                .p(px(S4))
                .shaped(Form::Panel)
                .tone(&theme, Tone::Raised)
                .edge(&theme, Tone::Raised)
                // `Stop` is on the first row, with the title: the block that this card hangs from (under the field) takes no room, so in a pane that is too low for the whole card (two panes
                // stacked, a short window) the foot of the card is clipped, and what a person must always reach is the way to end the wait, not the count.
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(S3))
                        .child(
                            div()
                                .min_w_0()
                                .flex()
                                .items_center()
                                .gap(px(S2))
                                .child(widgets::disc(20.0, crate::mark::auto_rgb(&fetch.who), face, None, theme))
                                .child(named(
                                    div().min_w_0().font_weight(FontWeight::MEDIUM).text_size(px(PROSE)).text_color(theme.text).child(SharedString::from(title(&fetch.who))),
                                    || "chat-fetch-title".to_string(),
                                )),
                        )
                        .child(div().flex_none().child(named(button, || "chat-fetch-stop".to_string()))),
                )
                // The last two words of a text stay together and a size stays with its unit (`with_units`): in a narrow pane `once.` and the unit of `197 MB` were left alone on a line.
                .child(named(
                    div().min_w_0().text_size(px(ROW)).text_color(dim).child(SharedString::from(with_units(&what_is_fetched(&fetch.who, fetch.whole, fetch.mb)))),
                    || "chat-fetch-words".to_string(),
                ))
                .children(line)
                .child(named(
                    div().min_w_0().text_size(px(META)).text_color(dim).font_features(motion::tabular()).child(SharedString::from(with_units(&how_far(fetch)))),
                    || "chat-fetch-count".to_string(),
                )),
            || "chat-fetch".to_string(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chat::{ChatLog, Event, Hearing, Next};

    fn fetch(whole: bool, secs: Option<u32>, bytes: Option<u64>) -> Fetch {
        Fetch { who: "Claude Code".into(), whole, mb: if whole { 197 } else { 12 }, secs, bytes, idle: None }
    }

    #[test]
    fn the_card_says_what_is_fetched_how_big_and_how_far_it_has_come() {
        // The title names the agent (and a Thread that does not know it yet is named for what it is); the words say, with the size, whether the agent's own program is fetched (nothing of the
        // person's stands in its place) or only what its Thread needs and the person's own program runs.
        assert!(title("Claude Code").contains("Claude Code"), "{}", title("Claude Code"));
        assert!(!title("  ").trim().is_empty() && !title("  ").contains("  "), "{}", title("  "));
        let whole = what_is_fetched("Claude Code", true, 197);
        assert!(whole.contains("197 MB") && !whole.contains("12 MB"), "{whole}");
        let lean = what_is_fetched("Claude Code", false, 12);
        // MENDED to the new fact (the criticism of the pack, rule 8): the size said is a whole number of megabytes, `12 MB`, not `12.0 MB`.
        assert!(lean.contains("12 MB") && !lean.contains("12.0") && lean.matches("Claude Code").count() == 1 && lean != whole, "{lean}");
        let unknown = what_is_fetched("Claude Code", true, 0);
        assert!(!unknown.contains("MB"), "a launcher whose size nobody knows says none: {unknown}");
        // Nothing of how far it has come before the third second, then the time, then what has arrived of what was said: digits that the card keeps in one place.
        let early = how_far(&fetch(true, None, None));
        assert_eq!(how_far(&fetch(true, Some(2), Some(5 << 20))), early, "the first seconds say no number");
        let timed = how_far(&fetch(true, Some(14), None));
        assert!(timed.contains("14s") && !timed.contains("MB"), "{timed}");
        assert_eq!(how_far(&fetch(true, Some(14), Some(100 << 10))), timed, "a first hundred kilobytes is no news");
        let far = how_far(&fetch(true, Some(41), Some(8 << 20)));
        assert!(far.contains("41s") && far.contains("8.0 MB") && far.contains("197 MB"), "{far}");
    }

    #[test]
    fn a_size_stays_with_its_unit_and_the_last_two_words_stay_together() {
        let words = what_is_fetched("Claude Code", true, 197);
        let kept = with_units(&words);
        assert_eq!(kept.replace('\u{a0}', " "), words, "only spaces that do not break were put in");
        assert!(kept.contains("197\u{a0}MB") && !kept.contains("197 MB"), "{kept:?}");
        assert!(kept.ends_with("MB,\u{a0}once."), "the last two words stay together: {kept:?}");
        let count = with_units(&how_far(&fetch(true, Some(41), Some(8 << 20))));
        assert!(count.contains("8.0\u{a0}MB") && count.contains("197\u{a0}MB") && !count.contains(" MB"), "{count:?}");
    }

    #[test]
    fn the_line_under_the_words_is_none_until_something_has_come_and_never_reaches_the_end_before_the_wait_is_over() {
        assert_eq!(share(&fetch(true, Some(9), None)), None);
        assert_eq!(share(&fetch(true, Some(9), Some(10 << 10))), None, "below a megabyte says nothing");
        let half = share(&fetch(true, Some(30), Some(98 << 20))).expect("a share");
        assert!((half - 98.0 / 197.0).abs() < 0.01, "{half}");
        // npm writes more than it downloads: what is on the disk may pass the size that was said, and the line stops short of the end, which is the end of the wait.
        assert_eq!(share(&fetch(false, Some(30), Some(40 << 20))), Some(0.97));
    }

    #[test]
    fn the_count_changes_its_head_once_at_the_first_minute_and_goes_on_with_the_seconds() {
        // npm gives a network that does not answer a quarter of an hour: from the first minute the line says that the download is still going, and its seconds go on (b5911). The head (what comes
        // before the ellipsis) is told from the rest, and no word of it is pinned.
        let head = |line: &str| line.split('\u{2026}').next().unwrap_or("").to_string();
        let stalled = crate::adapters::STILL_FROM;
        for bytes in [None, Some(8u64 << 20)] {
            let at = |secs: u32| how_far(&fetch(true, Some(secs), bytes));
            assert_eq!(head(&at(3)), head(&at(stalled - 1)), "the head is one head up to the minute");
            assert_eq!(head(&at(stalled)), head(&at(125)), "and from the minute on it is another one that stays");
            assert_eq!(head(&at(stalled)), head(&at(900)));
            assert_ne!(head(&at(stalled - 1)), head(&at(stalled)), "the minute changes it");
            assert_ne!(at(61), at(62), "the seconds go on after the minute");
            assert!(at(75).contains(&crate::adapters::install_time(75)), "{}", at(75));
        }
        // What has come stays beside the time, as before the minute.
        let late = how_far(&fetch(true, Some(125), Some(8 << 20)));
        assert!(late.contains(&crate::transfer::megabytes(8 << 20)) && late.contains(&size_of(197)), "{late}");
        // The words of the first seconds are the words of a Thread that has been told nothing yet.
        assert_eq!(head(&how_far(&fetch(true, None, None))), head(&how_far(&fetch(true, Some(3), None))));
    }

    #[test]
    fn what_a_start_is_about_to_fetch_is_kept_for_the_card_until_the_agent_says_hello_and_is_no_part_of_the_conversation() {
        let mut log = ChatLog::default();
        log.apply(Event::Reset);
        log.apply(Event::Fetching { mb: 197, whole: true });
        log.apply(Event::Preparing { who: "Claude Code".into(), secs: 4 });
        assert_eq!(log.fetching, Some((197, true)));
        assert_eq!(log.who, "Claude Code", "the card has the agent's name before the agent says who it is");
        assert!(log.items.is_empty(), "it is no row of the Thread");
        log.apply(Event::Hello { who: "Claude Code".into(), cwd: "/w".into(), ready: true, session: None });
        assert_eq!(log.fetching, None, "the first hello ends it");
        assert_eq!(log.preparing, None);

        // A window that is told it before the conversation begins takes it and asks for nothing more; one that waits for the program to begin again takes nothing, as it takes nothing else.
        let mut hearing = Hearing::default();
        assert_eq!(hearing.hear(&Event::Fetching { mb: 12, whole: false }), Next::Take);
    }
}
