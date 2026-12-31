//! Consent stays with the person. The picker can start a window immediately,
//! but a whole display still needs the controller's exact picture approved.

use super::screen_choose::target;
use super::foot_card::{FootCard, Sign, Way};
use super::*;
use crate::glimpse::Glimpse;
use crate::screen::attended_ui as share;
use gpui_kit::{Image, ImageFormat};
use std::cell::RefCell;
use std::sync::Arc;

/// What a window or a screen is called to the person: the app and the title of a window (the chip's label), the name of the screen for a whole screen.
pub(super) fn scope_words(scope: &share::Scope) -> String {
    match scope {
        share::Scope::Window { app, title, .. } => {
            let label = target::label(&Glimpse::new(app, title, None).label());
            if label.is_empty() { tr!("a window").to_string() } else { label }
        }
        share::Scope::Display { name, .. } if name.trim().is_empty() => tr!("the whole screen").to_string(),
        share::Scope::Display { name, .. } => target::label(name),
    }
}

/// The question that the card asks, with who and what in it: `Show Notes to Codex?` for a window of Notes, with the window's title after the app.
fn question_words(preview: &share::Preview) -> String {
    let agent = preview.recipient.agent.as_str();
    match &preview.scope {
        share::Scope::Window { .. } => tr_f!("Show {what} to {agent}?", what = scope_words(&preview.scope), agent = agent),
        share::Scope::Display { .. } => tr_f!("Share {what} with {agent}?", what = scope_words(&preview.scope), agent = agent),
    }
}

/// Whether the card is a warning and not only a fact: a whole screen is, because it is more than the person may have in mind when they chose it. What a window is allowed is said in its notes.
pub(super) fn warns(preview: &share::Preview) -> bool {
    preview.notes.contains(&share::Note::WholeDisplay)
}

pub(super) use share::WindowAccess as Access;

pub(super) fn share_and_talk_words() -> &'static str {
    tr!("Share & Talk")
}

pub(super) fn share_and_talk(theme: Theme) -> Button {
    let button = widgets::button("screen-share-and-talk", share_and_talk_words(), widgets::Kind::Quiet, theme)
        .icon(Icon::empty().path(assets::MIC));
    named(button, || "screen-share-and-talk".into())
}

pub(super) fn access_control(active: Access, agent: &str, theme: Theme, change: impl Fn(Access, &mut App) + 'static) -> Div {
    use gpui_kit::component::switch::Switch;
    let change = std::rc::Rc::new(change);
    let acting = active.acts();
    let mut track = crate::controls::segmented(theme);
    for (access, id, label, tip) in [
        (Access::Act, "chat-screen-act", tr!("Act"), format!("{} · {}. {}", tr!("Visual"),
            tr_f!("{agent} can control this window", agent = agent), note_words(share::Note::PicturesLeave, agent))),
        (Access::Watch, "chat-screen-watch", tr!("Watch only"), note_words(share::Note::ViewOnly, agent)),
    ] {
        let change = change.clone();
        let segment = crate::controls::segment(id, label, access.acts() == acting, theme)
            .tooltip(widgets::tip_of(tip, None, theme))
            .on_click(move |_, _, cx| {
                cx.stop_propagation();
                if access.acts() != acting { change(access, cx); }
            });
        track = track.child(named(segment, move || id.to_string()));
    }
    let (id, label, tip, on, off) = if acting {
        ("chat-screen-ask-risky", tr!("Ask before risky actions"), tr!("When off, risky actions are blocked.").to_string(),
            Access::Act, Access::ActBlockRisk)
    } else {
        ("chat-screen-point", tr!("Point"), tr_f!("{agent} can mark this window", agent = agent), Access::Point, Access::Watch)
    };
    let toggle = Switch::new(id).small().checked(active == on).accessibility_label(label)
        .on_click(move |checked, _, cx| {
            cx.stop_propagation();
            change(if *checked { on } else { off }, cx);
        });
    let setting = div().id("screen-access-setting").flex().items_center().gap(px(6.0))
        .text_size(px(12.0)).text_color(theme.text_dim).tooltip(widgets::tip_of(tip, None, theme))
        .when(acting, |row| row.child(tr!("Visual")).child("·")).child(label).child(named(div().child(toggle), move || id.to_owned()));
    div().w_full().flex().flex_wrap().items_center().justify_between().gap(px(6.0)).child(track).child(setting)
}

pub(super) fn note_words(note: share::Note, agent: &str) -> String {
    match note {
        share::Note::WholeDisplay => tr!("Entire display").to_string(),
        share::Note::ViewOnly => tr_f!("{agent} can watch without controlling the window", agent = agent),
        share::Note::WorksOneWindow => tr_f!("{agent} needs approval to control this window", agent = agent),
        share::Note::PicturesLeave => tr_f!("Images go to {agent} and its model provider", agent = agent),
        share::Note::PasswordsManual => tr!("Passwords are always typed by you.").to_string(),
    }
}

/// Keep untrusted window titles out of the compact controls.
pub(super) fn app_name(scope: &share::Scope) -> String {
    match scope {
        share::Scope::Window { app, .. } => {
            let name = target::label(app);
            if name.is_empty() { tr!("Window").to_string() } else { name }
        }
        share::Scope::Display { .. } => tr!("Entire display").to_string(),
    }
}

/// The most that the picture of a screen takes of its card, in points: wide enough to tell what is on it, low enough to leave the Thread its room.
const PICTURE_WIDE: f32 = 240.0;
const PICTURE_HIGH: f32 = 150.0;

/// The width of the picture of a screen on its card, in points, and its proportions: as large as `PICTURE_WIDE` by `PICTURE_HIGH` has room for. The column cuts the width where it is narrower, and the
/// proportions bring the height with it.
fn picture_box(width: u32, height: u32) -> (f32, f32) {
    let (width, height) = (width.max(1) as f32, height.max(1) as f32);
    let scale = (PICTURE_WIDE / width).min(PICTURE_HIGH / height);
    ((width * scale).max(1.0), width / height)
}

thread_local! {
    /// The picture that the card shows, made into an image once, for the word that names it: a card is drawn at every frame, and its bytes are decoded once and not at each.
    static SHOWN: RefCell<Option<(String, Arc<Image>)>> = const { RefCell::new(None) };
}

/// What the card kept of the picture is let go of: no card shows it any more, and the bytes of a screen are kept no longer than the person is asked about them. What was made of them (the note
/// of the picture, its decoded pixels, its texture and the entry that GPUI holds them by) is given back once the frame that no longer draws it is done, and not whenever the room of pictures
/// runs short some day.
fn let_go_of_the_picture(window: &Window, cx: &mut App) {
    let held = SHOWN.with(|shown| shown.borrow_mut().take());
    if let Some((_, image)) = held {
        window.defer(cx, move |window, cx| crate::picture_cache::let_go_of_this(&image, window, cx));
    }
}

/// The image of the picture that the card shows, made once for each picture.
fn image_of(picture: &share::Picture) -> Arc<Image> {
    SHOWN.with(|shown| {
        let mut shown = shown.borrow_mut();
        if let Some((id, image)) = shown.as_ref()
            && *id == picture.id
        {
            return image.clone();
        }
        let image = Arc::new(Image::from_bytes(ImageFormat::Png, picture.png.to_vec()));
        *shown = Some((picture.id.clone(), image.clone()));
        image
    })
}

/// The picture of the screen that the card asks about: what the agent would be shown, for the person's eyes alone, in a box of its own proportions and fitted into it. Where it turns out not to be a
/// picture the box says so in words.
fn picture_view(picture: &share::Picture, theme: Theme) -> AnyElement {
    let (width, ratio) = picture_box(picture.width, picture.height);
    let dim = dim(theme);
    let words = move || div().size_full().flex().items_center().justify_center().text_size(px(THREAD_META)).text_color(dim).child(tr!("The picture could not be drawn")).into_any_element();
    let source = crate::picture_cache::source_of_bytes(&image_of(picture));
    let frame = div().w(px(width)).max_w(relative(1.0)).aspect_ratio(ratio).flex_none().child(super::pictures::laid_over(source, words));
    named(frame, || "chat-screen-picture".to_string()).into_any_element()
}

/// Keep the action and risk classification shared with the controller prompts.
pub(super) fn question(ask: &share::Ask, agent: &str) -> screen_ask::Asked {
    let mut prompt = screen_ask::question(ask, agent);
    prompt.says = match ask.kind {
        share::AskKind::Work if !ask.target.action.is_empty() => screen_ask::step_words(&ask.target),
        share::AskKind::Work => tr!("You can take control back anytime.").to_string(),
        share::AskKind::Target => screen_ask::step_words(&ask.target),
        share::AskKind::Risky(_) => tr_f!("This step only — {step}", step = screen_ask::step_words(&ask.target)),
        share::AskKind::Manual(share::Manual::Password) => note_words(share::Note::PasswordsManual, agent),
        share::AskKind::Manual(share::Manual::Protected) => prompt.says,
    };
    prompt
}

/// The card that asks the person about the agent's next step, or for the right to work: what the step is, and the two answers, which are the person's own yes or no. The Voice screen puts the same
/// card under its picture (`voice_screen`).
pub(super) fn asking_card(theme: Theme, ask: share::Ask, agent: &str, cx: &mut Context<ChatView>) -> FootCard {
    #[cfg(target_os = "macos")]
    if matches!(&ask.kind, share::AskKind::Target) && crate::screen::attended_mac::review::awaiting_panel_answer() {
        // Activating the Thread takes the keyboard away from the reviewed
        // control. Only the nonactivating strip owns this confirmation.
        return FootCard::new(theme, "chat-screen-card", Sign::Info, tr!("Review this step in the floating bar"))
            .said(tr_f!("Next step for {agent} — {step}", agent = agent, step = screen_ask::step_words(&ask.target)));
    }
    let said = question(&ask, agent);
    let generation = share::with(|ui| ui.control_stamp().0);
    let declined = ask.clone();
    let (no, yes) = if said.by_hand { (tr!("Skip"), tr!("Done")) } else { (tr!("Don't allow"), tr!("Allow")) };
    let refuse = Way::new("chat-screen-refuse", no, cx.listener(move |this, _: &ClickEvent, window, cx| this.answer_share(generation, &declined, false, window, cx)));
    let allow = Way::new("chat-screen-allow", yes, cx.listener(move |this, _: &ClickEvent, window, cx| this.answer_share(generation, &ask, true, window, cx)));
    let allow = if said.warns { allow.danger() } else { allow.main() };
    let sign = if said.warns { Sign::Warn } else if said.by_hand { Sign::Edit } else { Sign::Info };
    FootCard::new(theme, "chat-screen-card", sign, said.title).said(said.says).said_warns(said.warns).ways([refuse, allow])
}

/// What this Thread's card is about: a share that is asked about, one that starts, a question that a share that goes on puts to the person, or a share that is over.
enum Shown {
    Preview(share::Preview, u64),
    Starting(share::Preview),
    Asking(share::Ask, String),
    Over(share::Ended),
}

impl ChatView {
    pub(super) fn can_share_and_talk(&self, cx: &App) -> bool {
        self.local && !self.call_is_on() && self.dictation.is_none() && self.voice_menu_agent(cx).is_some()
    }


    /// The card of this Thread's share over the field: the preview that says who gets what (`Share` or `Cancel`), the start (`Cancel` only: the controller has not answered), a question
    /// about the agent's next step, and the plain statement that a share is over (`Dismiss`). Nothing where this Thread holds no share, and nothing before a controller is connected. It is the card
    /// of the foot that it is, so that a conversation that stands at once can take it into its own frame (`render`).
    pub(super) fn screen_card(&mut self, window: &Window, cx: &mut Context<Self>) -> Option<FootCard> {
        if !share::connected() {
            let_go_of_the_picture(window, cx);
            return None;
        }
        let owner = self.share_owner(cx);
        // Where the middle of the Voice screen is up it asks the question under its picture, and the foot has the strip of the conversation alone.
        let voiced = self.voice_middle_state(cx).is_some();
        let (shown, let_go) = share::with(|ui| {
            if !ui.is_of(&owner) {
                // No Thread holds a share: nothing is shown of a screen any more. Where another Thread holds it, its card may be drawn in another pane of this very frame, and is left to it.
                return (None, ui.owner().is_none());
            }
            let shown = match ui.step() {
                share::Step::Preview(preview) => Some(Shown::Preview(preview.clone(), ui.access_stamp())),
                share::Step::Starting(preview) => Some(Shown::Starting(preview.clone())),
                share::Step::Live(live) => live.asking.clone().filter(|_| !voiced).map(|ask| Shown::Asking(ask, live.agent.clone())),
                // Keep the end reason for the controller. Only failures need a card.
                share::Step::Ended(ended) => screen_ask::over_warns(&ended.why).then(|| Shown::Over(ended.clone())),
                share::Step::Idle => None,
            };
            // The picture is kept only while this card is the one that shows it: a share that starts, goes on without a question or is over holds none.
            let let_go = !matches!(&shown, Some(Shown::Preview(preview, _)) if preview.picture.is_some());
            (shown, let_go)
        });
        if let_go {
            let_go_of_the_picture(window, cx);
        }
        let shown = shown?;
        let theme = self.theme;
        let card = match shown {
            Shown::Preview(preview, stamp) => {
                let agent = preview.recipient.agent.clone();
                let cancel = Way::new("chat-screen-cancel", tr!("Cancel"), cx.listener(|this, _: &ClickEvent, window, cx| this.press_share(share::Intent::Cancel, window, cx)));
                // The press that follows the picture is the yes to it, and says so: the first press only asked for the picture.
                let go_words = tr!("Share");
                let session = self.share_generation(cx);
                let recipient = agent.clone();
                let start = move |this: &mut ChatView, talk: bool, window: &mut Window, cx: &mut Context<ChatView>| {
                    let owner = this.share_owner(cx);
                    let current = share::with(|ui| {
                        ui.is_of(&owner) && ui.access_stamp() == stamp && ui.call_of(&owner).is_none_or(|id| Some(id) == this.screen_call())
                    });
                    if current && this.attended_agent(cx).is_some() && this.share_generation(cx) == session && this.share_agent(cx).as_ref() == Some(&recipient) {
                        if talk && !this.can_share_and_talk(cx) { return }
                        this.press_share(share::Intent::Share, window, cx);
                        if talk && share::with(|ui| ui.is_of(&owner) && matches!(ui.step(), share::Step::Starting(_) | share::Step::Live(_))) {
                            this.converse(true, cx);
                        }
                    }
                };
                let mut ways = vec![cancel];
                if !preview.scope.is_display() && self.can_share_and_talk(cx) {
                    let both = start.clone();
                    ways.push(Way::new("screen-share-and-talk", share_and_talk_words(), cx.listener(move |this, _: &ClickEvent, window, cx| {
                        both(this, true, window, cx);
                    })));
                }
                ways.push(Way::new("chat-screen-go", go_words, cx.listener(move |this, _: &ClickEvent, window, cx| {
                    start(this, false, window, cx);
                })).main());
                let sign = if warns(&preview) { Sign::Warn } else { Sign::Info };
                let mut card = FootCard::new(theme, "chat-screen-card", sign, question_words(&preview))
                    .note(if preview.scope.is_display() { note_words(share::Note::WholeDisplay, &agent) } else { tr!("Watch").to_string() })
                    .ways(ways);
                // The picture of the screen, once the station has made it for the person: the press that follows it is the yes to it.
                if let Some(picture) = &preview.picture {
                    card = card.field(picture_view(picture, theme));
                }
                card
            }
            Shown::Starting(preview) => {
                let cancel = Way::new("chat-screen-cancel", tr!("Cancel"), cx.listener(|this, _: &ClickEvent, window, cx| this.press_share(share::Intent::Stop, window, cx)));
                let title = tr_f!("Preparing {what} for {agent}", what = app_name(&preview.scope), agent = preview.recipient.agent);
                FootCard::new(theme, "chat-screen-card", Sign::Working, title).ways([cancel])
            }
            Shown::Asking(ask, agent) => asking_card(theme, ask, &agent, cx),
            Shown::Over(ended) => {
                let (title, says) = screen_ask::over(&ended);
                let dismiss = Way::new("chat-screen-dismiss", tr!("Dismiss"), cx.listener(|this, _: &ClickEvent, window, cx| this.dismiss_share(window, cx))).main();
                let mut ways = vec![dismiss];
                // Retry always opens a fresh list and never reuses a failed ticket.
                if self.local && self.attended_agent(cx).is_some()
                    && let Some(agent) = self.share_agent(cx)
                    && share::with(|ui| ui.can_reselect(&owner, &agent))
                {
                    let picker = self.screen_picker(agent, cx);
                    ways.push(Way::new("chat-screen-reselect", tr!("Show a window"), cx.listener(move |this, event: &ClickEvent, window, cx| {
                        let owner = this.share_owner(cx);
                        let (available, generation) = share::with(|ui| (ui.can_reselect(&owner, &picker.agent), ui.control_stamp().0));
                        if available && this.attended_agent(cx).is_some()
                            && picker.current(this.share_agent(cx).as_deref(), this.share_generation(cx), this.screen_call(), generation)
                        {
                            if picker.call.is_some() {
                                this.call_screen_open(picker.agent.clone(), super::screen_share::Stand::Free, event.position(), window, cx);
                            } else {
                                this.header_share(event.position(), window, cx);
                            }
                        }
                    })));
                }
                if cfg!(target_os = "macos") && matches!(ended.why, share::EndWhy::Refused(_) | share::EndWhy::Lost(_)) {
                    ways.push(Way::new("chat-screen-recover", tr!("Open macOS permissions"), cx.listener(|_, _: &ClickEvent, _, cx| {
                        cx.emit(ChatEvent::OpenPermissions);
                    })));
                }
                FootCard::new(theme, "chat-screen-card", Sign::Warn, title).said(says).said_warns(true).ways(ways)
            }
        };
        Some(card.width(self.foot_width()))
    }
}


#[cfg(test)]
mod access_tests {
    use super::Access;

    #[test]
    fn switching_to_a_display_never_carries_window_authority() {
        for level in [Access::Watch, Access::Point, Access::Act, Access::ActBlockRisk] {
            assert_eq!(level.for_scope(true), Access::Watch);
            assert_eq!(level.for_scope(false), level);
        }
    }
}
