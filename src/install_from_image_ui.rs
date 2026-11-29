//! The small window of the install from a disk image (`install_from_image` decides and does; this shows).
//!
//! It is a window of its own and nothing of the workspace is made: one big icon of Cursio, a headline, and under it a bar and one quiet line while the app is copied
//! (`Copying to Applications – 42 %`), or, where the install cannot go on by itself, the reason in one sentence and one or two buttons. It takes the look of the Welcome screen
//! (the type, the ink and the corner of its family), Light or Dark as the system says, and a fixed size: its words change under the headline and nothing else moves.
//!
//! What is shown is `Shown`, made from each `Event` of the installer by `shown` alone, so every state has one picture and one test that does not need a window. The
//! installer runs on a thread of its own (`install_from_image::drive`); its events reach the window over a channel, and what a button says goes back the same way. A window that is
//! closed asks the installer to stop, and ends the program when the installer has put the half of a copy away.
//!
//! In a run that a script drives (`CURSIO_SCRIPT`, a build that has pictures) `script` is the tiny driver of this window: it can wait for what the window says, show a state by hand, press a
//! button, take a picture and write what the window says into a file.

use crate::design::{Form, Shaped};
use crate::install_from_image::{self as install, Already, Answer, Event, Image, Outcome, Real, Stuck, var};
use crate::scale::px;
use crate::theme::{self, Appearance, Theme};
use crate::widgets::{self, Kind};
use futures::StreamExt as _;
use gpui_kit::{
    AppContext as _, Bounds, ClickEvent, Context, Div, FontWeight, Image as Picture, ImageFormat, ImageSource, IntoElement, KeyBinding, ObjectFit, ParentElement, Render, SharedString, StyledImage as _, Styled,
    TitlebarOptions, Window, WindowBackgroundAppearance, WindowBounds, WindowKind, WindowOptions, div, img, point, size,
};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

#[cfg(feature = "offscreen")]
mod script;
#[cfg(test)]
mod tests;

/// The size of the window, in points: narrow and fixed, so that a state that has more to say does not move the icon or the headline.
const WIDTH: f32 = 340.0;
const HEIGHT: f32 = 252.0;
/// The icon: the side of its plate, in points (the picture is drawn larger than that, as the plate has a clear margin of 100 in 1024 round it).
const ICON: f32 = 76.0;
const PLATE_SHARE: f32 = 824.0 / 1024.0;
/// The bar: wide enough to read as a bar and narrower than the window, with a full round end.
const BAR_WIDTH: f32 = 232.0;
const BAR_HEIGHT: f32 = 6.0;
/// How long the window stays after the copy has been opened, so that the app's own window is up before this one goes: a window that went at the moment `open` returned would leave the screen empty.
const DWELL: Duration = Duration::from_millis(1500);

/// What a button of the window asks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ask {
    TryAgain,
    OpenFromImage,
}

impl Ask {
    fn answer(self) -> Answer {
        match self {
            Ask::TryAgain => Answer::TryAgain,
            Ask::OpenFromImage => Answer::OpenFromImage,
        }
    }

    /// The name that a script presses the button by.
    fn name(self) -> &'static str {
        match self {
            Ask::TryAgain => "try-again",
            Ask::OpenFromImage => "open-from-image",
        }
    }

    fn label(self) -> &'static str {
        match self {
            Ask::TryAgain => tr!("Try again"),
            Ask::OpenFromImage => tr!("Open from the disk image"),
        }
    }
}

/// What the window shows: the headline, the quiet line under it, the bar (how full, none where the window asks something) and the buttons.
#[derive(Clone, Debug, PartialEq)]
pub struct Shown {
    pub headline: String,
    pub line: String,
    pub bar: Option<f32>,
    pub asks: Vec<Ask>,
    /// The line says that something went wrong.
    pub problem: bool,
}

impl Shown {
    /// What the window says before the installer has told it anything, and after a button was pressed and until the installer says what comes next.
    pub fn starting() -> Shown {
        Shown { headline: tr!("Installing Cursio").to_string(), line: String::new(), bar: Some(0.0), asks: Vec::new(), problem: false }
    }

    /// Everything the window says, in one text: what a script waits for.
    pub fn text(&self) -> String {
        format!("{}\n{}", self.headline, self.line)
    }
}

/// How many bytes, as a person reads it: in megabytes below a thousand of them and in gigabytes after, as the Finder counts (a thousand, not 1024). What is needed is told rounded up and what
/// is free rounded down, so that a line never promises more room than there is.
pub fn size_words(bytes: u64, round_up: bool) -> String {
    let megabytes = bytes as f64 / 1_000_000.0;
    let whole = if round_up { megabytes.ceil() } else { megabytes.floor() }.max(if round_up { 1.0 } else { 0.0 }) as u64;
    if whole < 1000 {
        let n = whole.to_string();
        return tr_f!("{n} MB", n = n);
    }
    let tenths = bytes as f64 / 100_000_000.0;
    let n = format!("{:.1}", if round_up { tenths.ceil() } else { tenths.floor() } / 10.0);
    tr_f!("{n} GB", n = n)
}

/// What the window shows for an event of the installer.
pub fn shown(event: &Event) -> Shown {
    match event {
        Event::Copying { done, total, in_home } => {
            // A bar that says 100 while the last things are still being done (the old copy taken away, a program looked for) is a bar that lied: it stops at 99 until the copy is opened.
            let percent = install::percent(*done, *total).min(99);
            let line = if *in_home { tr_f!("Copying to your Applications folder – {percent} %", percent = percent) } else { tr_f!("Copying to Applications – {percent} %", percent = percent) };
            let fraction = if *total == 0 { 0.0 } else { (*done as f64 / *total as f64).clamp(0.0, 0.99) as f32 };
            Shown { headline: tr!("Installing Cursio").to_string(), line, bar: Some(fraction), asks: Vec::new(), problem: false }
        }
        Event::Opening { already, in_home } => {
            let line = match (already, in_home) {
                (None, false) => tr!("Installed in Applications").to_string(),
                (None, true) => tr!("Installed in your Applications folder").to_string(),
                (Some(Already::Same), false) => tr!("It is in Applications already").to_string(),
                (Some(Already::Same), true) => tr!("It is in your Applications folder already").to_string(),
                (Some(Already::Newer(version)), false) => tr_f!("Cursio {version} is in Applications already", version = version),
                (Some(Already::Newer(version)), true) => tr_f!("Cursio {version} is in your Applications folder already", version = version),
            };
            Shown { headline: tr!("Opening Cursio").to_string(), line, bar: Some(1.0), asks: Vec::new(), problem: false }
        }
        Event::Stuck(stuck) => stuck_shown(stuck),
    }
}

fn stuck_shown(stuck: &Stuck) -> Shown {
    let (headline, line, asks) = match stuck {
        Stuck::Running { .. } => (tr!("Cursio is open"), tr!("Quit it, then try again. Nothing was changed.").to_string(), vec![Ask::TryAgain, Ask::OpenFromImage]),
        Stuck::NoRoom { needed, free, .. } => (
            tr!("Not enough room"),
            tr_f!("Cursio needs {needed} free, and this Mac has {free}.", needed = size_words(*needed, true), free = size_words(*free, false)),
            vec![Ask::TryAgain, Ask::OpenFromImage],
        ),
        Stuck::NoPlace => (
            tr!("Cursio could not be installed"),
            tr!("Neither Applications nor your Applications folder can be written to.").to_string(),
            vec![Ask::TryAgain, Ask::OpenFromImage],
        ),
        Stuck::Failed { why } => (tr!("Cursio could not be installed"), tr_f!("Copying failed: {why}", why = why), vec![Ask::TryAgain, Ask::OpenFromImage]),
        Stuck::OpenFailed { why } => (tr!("Cursio is installed"), tr_f!("macOS could not open it: {why}", why = why), vec![Ask::TryAgain, Ask::OpenFromImage]),
    };
    Shown { headline: headline.to_string(), line, bar: None, asks, problem: !matches!(stuck, Stuck::Running { .. }) }
}

/// The window.
struct InstallerView {
    theme: Theme,
    shown: Shown,
    icon: Arc<Picture>,
    answers: std::sync::mpsc::Sender<Answer>,
    stop: Arc<AtomicBool>,
    /// The installer has ended its work and the window waits for the app that it opened to come up.
    over: bool,
    /// A script is showing states by hand, and what the installer says is not shown.
    by_hand: bool,
}

impl InstallerView {
    fn take(&mut self, event: Event, cx: &mut Context<Self>) {
        if !self.by_hand {
            self.shown = shown(&event);
            cx.notify();
        }
    }

    /// A button was pressed (by a hand or by a script): the installer is told, and the window goes back to working until it says what comes next.
    fn press(&mut self, ask: Ask, cx: &mut Context<Self>) {
        if !self.shown.asks.contains(&ask) {
            return;
        }
        let _ = self.answers.send(ask.answer());
        self.shown = Shown::starting();
        self.by_hand = false;
        cx.notify();
    }

    /// The window is closed, or Quit was asked: the installer is asked to stop, and the window stays until it has put away what it had made (`false`), unless it has nothing to put away (`true`).
    fn close_asked(&mut self) -> bool {
        if self.over {
            return true;
        }
        self.stop.store(true, Ordering::SeqCst);
        let _ = self.answers.send(Answer::Close);
        false
    }

    fn bar(&self, fraction: f32) -> Div {
        let theme = self.theme;
        div()
            .w(px(BAR_WIDTH))
            .h(px(BAR_HEIGHT))
            .shaped(Form::Round)
            .overflow_hidden()
            .bg(theme.text.opacity(0.12))
            .child(div().h_full().w(px(BAR_WIDTH * fraction.clamp(0.0, 1.0))).shaped(Form::Round).bg(theme.text.opacity(0.6)))
    }

    fn ask_button(&self, ask: Ask, kind: Kind, cx: &mut Context<Self>) -> impl IntoElement {
        widgets::button(SharedString::from(format!("install-{}", ask.name())), ask.label(), kind, self.theme)
            .on_click(cx.listener(move |view, _: &ClickEvent, _, cx| view.press(ask, cx)))
    }
}

impl Render for InstallerView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme;
        let whole = ICON / PLATE_SHARE;
        let margin = (whole - ICON) / 2.0;
        let shown = self.shown.clone();
        let below = match shown.bar {
            Some(fraction) => div()
                .flex()
                .flex_col()
                .items_center()
                .child(div().mt(px(16.0)).child(self.bar(fraction)))
                .child(div().mt(px(10.0)).h(px(17.0)).text_size(px(12.0)).text_color(theme.text_dim).child(SharedString::from(shown.line.clone()))),
            None => div()
                .flex()
                .flex_col()
                .items_center()
                .child(
                    div()
                        .mt(px(6.0))
                        .max_w(px(WIDTH - 56.0))
                        .text_size(px(12.5))
                        .line_height(px(17.0))
                        .text_center()
                        .text_color(if shown.problem { theme.danger } else { theme.text_dim })
                        .child(SharedString::from(shown.line.clone())),
                )
                .child(
                    div().mt(px(16.0)).flex().items_center().gap(px(8.0)).children(
                        shown.asks.iter().enumerate().map(|(at, ask)| self.ask_button(*ask, if at == 0 { Kind::Primary } else { Kind::Secondary }, cx).into_any_element()),
                    ),
                ),
        };
        div()
            .size_full()
            .bg(theme.ground)
            .flex()
            .flex_col()
            .items_center()
            .pt(px(36.0))
            .px(px(28.0))
            .child(
                div()
                    .relative()
                    .flex_none()
                    .w(px(ICON))
                    .h(px(ICON))
                    .child(img(ImageSource::Image(self.icon.clone())).absolute().top(px(-margin)).left(px(-margin)).w(px(whole)).h(px(whole)).object_fit(ObjectFit::Contain)),
            )
            .child(
                div()
                    .mt(px(14.0))
                    .text_size(px(17.0))
                    .line_height(px(22.0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(theme.text)
                    .child(SharedString::from(shown.headline.clone())),
            )
            .child(below)
    }
}

/// The picture of the icon, as the Dock gets it (the light artwork, which is the one that Finder shows in the window of the image).
fn icon_picture() -> Arc<Picture> {
    let bytes = crate::dock_icon::tile_pictures(crate::config::AppIconArt::Light).into_iter().next().unwrap_or(&[]);
    Arc::new(Picture::from_bytes(ImageFormat::Png, bytes.to_vec()))
}

/// The window's options: a fixed size, the traffic lights of a window that only closes, a ground of its own that is not see-through.
fn window_options(bounds: Bounds<gpui_kit::Pixels>, scripted: bool) -> WindowOptions {
    WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        titlebar: Some(TitlebarOptions { title: None, appears_transparent: true, traffic_light_position: Some(point(gpui_kit::px(14.0), gpui_kit::px(14.0))) }),
        focus: !scripted,
        show: true,
        kind: WindowKind::Normal,
        is_resizable: false,
        is_minimizable: false,
        window_background: WindowBackgroundAppearance::Opaque,
        app_id: Some("cursio".into()),
        ..Default::default()
    }
}

/// Runs the installer for `image` and its window; the program ends here, with the code that it ends with.
pub fn run(image: Image) -> i32 {
    let scripted = var("CURSIO_SCRIPT").is_some();
    // What is read of the person's own file is its words for the window (the language, the pair of looks, how much motion): the file is never written.
    let config = crate::config::Config::load().0;
    let (events_tx, mut events_rx) = futures::channel::mpsc::unbounded::<Event>();
    let (done_tx, mut done_rx) = futures::channel::mpsc::unbounded::<Outcome>();
    let (answers_tx, answers_rx) = std::sync::mpsc::channel::<Answer>();
    let stop = Arc::new(AtomicBool::new(false));
    let worker = std::thread::Builder::new().name("install-from-image".into()).spawn({
        let stop = stop.clone();
        move || {
            let outcome = install::drive(&Real, &image, &answers_rx, &stop, &mut |event| {
                let _ = events_tx.unbounded_send(event);
            });
            let _ = done_tx.unbounded_send(outcome);
        }
    });
    if let Err(error) = worker {
        eprintln!("cursio: cannot start the install: {}", crate::io_words::why(&error));
        return 1;
    }
    let application = crate::harness::application(scripted).with_assets(crate::assets::Assets);
    application.run(move |cx| {
        gpui_kit::init(cx);
        crate::access::start(config.reduce_motion);
        widgets::follow_the_system(cx);
        if !widgets::moves() {
            cx.set_reduce_motion(true);
        }
        let system = match cx.window_appearance() {
            gpui_kit::WindowAppearance::Dark | gpui_kit::WindowAppearance::VibrantDark => Appearance::Dark,
            _ => Appearance::Light,
        };
        let look = Theme::from_scheme(crate::config::ThemeChoice::Auto.scheme_in(system, config.theme_pair()));
        theme::apply_component_theme(&look, cx);
        crate::controls::tune(cx);
        theme::sync_scrollbar_motion(cx);
        cx.bind_keys([KeyBinding::new("cmd-q", crate::actions::Quit, None), KeyBinding::new("cmd-w", crate::actions::Quit, None)]);

        let bounds = Bounds::centered(None, size(gpui_kit::px(WIDTH), gpui_kit::px(HEIGHT)), cx);
        let opened = theme::open_window(window_options(bounds, scripted), cx, |window, cx| {
            let view = cx.new(|_| InstallerView { theme: look, shown: Shown::starting(), icon: icon_picture(), answers: answers_tx, stop, over: false, by_hand: false });
            window.on_window_should_close(cx, {
                let view = view.downgrade();
                move |_, cx| view.update(cx, |view, _| view.close_asked()).unwrap_or(true)
            });
            view
        });
        let (window, view) = match opened {
            Ok(opened) => opened,
            Err(error) => {
                eprintln!("cursio: could not open the window of the install: {error:#}");
                cx.quit();
                return;
            }
        };
        cx.on_action({
            let view = view.clone();
            move |_: &crate::actions::Quit, cx| {
                if view.update(cx, |view, _| view.close_asked()) {
                    cx.quit();
                }
            }
        });
        if !scripted {
            cx.activate(true);
        }
        cx.spawn({
            let view = view.clone();
            async move |cx| {
                while let Some(event) = events_rx.next().await {
                    view.update(cx, |view, cx| view.take(event, cx));
                }
            }
        })
        .detach();
        cx.spawn({
            let view = view.clone();
            async move |cx| {
                let Some(outcome) = done_rx.next().await else { return };
                view.update(cx, |view, _| view.over = true);
                match outcome {
                    Outcome::Opened => {
                        if !scripted {
                            cx.background_executor().timer(DWELL).await;
                        }
                    }
                    Outcome::OpenFromImage => {
                        if let Err(error) = install::open_from_image() {
                            eprintln!("cursio: cannot start the app from the disk image: {}", crate::io_words::why(&error));
                        }
                    }
                    Outcome::Closed => {}
                }
                if !scripted {
                    cx.update(|cx| cx.quit());
                }
            }
        })
        .detach();
        #[cfg(feature = "offscreen")]
        if let Some(path) = var("CURSIO_SCRIPT") {
            script::start(path.into(), window, view, cx);
        }
        let _ = (window, scripted);
    });
    0
}
